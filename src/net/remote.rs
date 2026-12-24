//! A player's side of a connection: join a server, send controls, and keep a copy of the world
//! up to date from what the server says. Headless, so the server's tests and bots use it as well
//! as the game.
//!
//! - **Prediction.** Your own person moves here at once, by the same movement code the server
//!   runs. Each tick of controls is numbered; the server says which number it has used last and
//!   where that left you. If that differs from what was guessed, the guess is rewound to the
//!   server's word and the controls it has not used yet are played again. What that moves on
//!   screen is eased away over a few frames rather than snapped.
//! - **Interpolation.** Everyone else is drawn a little in the past (`DELAY`), between two updates
//!   that have both arrived, so they glide at 20 updates a second. When updates are late they
//!   carry on along their last speed for a moment, then wait.
//! - **Staying connected.** Both sides say something every second. Silence for `TIMEOUT` means the
//!   link is gone; then this reconnects by itself, with backoff, using the session token the
//!   server gave on joining, so it gets the same Kin and pack back.
use super::wire::{self, Pad, Tick};
use super::{
    Answer, Down, HEARTBEAT, MAX_DOWN, MORE_MARK, MORE_TABLES, OLDEST, PADS_MAX, PROTOCOL, Refusal,
    ServerStatus, TIMEOUT, Up, decode, find_more, of_later, read_frame,
};
use crate::sim::arrive::Arriving;
use crate::sim::body::DT;
use crate::sim::game::{Cmd, Fx, Game, Sfx};
use crate::sim::inv::Stores;
use crate::sim::kin::Kin;
use crate::sim::nature::Line;
use crate::sim::pack;
use crate::sim::player::{Input, Motion};
use crate::sim::save;
use glam::Vec2;
use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, BufWriter, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long joining may take, including receiving the world.
const JOIN_WAIT: Duration = Duration::from_secs(30);
/// How long finding and reaching a server may take.
const REACH_WAIT: Duration = Duration::from_secs(5);
/// How far in the past others are drawn, in ticks: two sending steps, so one late update is
/// covered.
const DELAY: f64 = 6.0;
/// How far past the last update others may be carried along their speed, in ticks.
const COAST: f64 = 9.0;
/// Reconnecting gives up after this long.
const GIVE_UP: Duration = Duration::from_mins(1);
/// Controls kept for replaying, at most (two seconds of ticks).
const PENDING_MAX: usize = 120;
/// A guess this close to the server's word is left alone, in tiles.
const CLOSE: f32 = 0.02;
/// Marks a read error that is the server's fault rather than the network's.
const BROKEN: &str = "unreadable: ";
/// Corrections larger than this jump at once instead of easing, in tiles.
const SNAP: f32 = 3.0;
/// Ticks a blow shown ahead of the server waits for the server's copy of it.
const SHOWN_FOR: u32 = 120;
/// Ticks a crack shown ahead of the server outranks the server's older word.
const DUG_FOR: u32 = 45;

/// Why joining (or asking about) a server did not work. Shown to players in a word or two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinError {
    /// Nothing answered at that address; the detail says what the system said.
    Unreachable(String),
    VersionMismatch {
        server: String,
        protocol: u16,
    },
    Full,
    NameTaken,
    /// The name is empty, too long, or uses characters other than letters, digits and spaces.
    BadName,
    /// The world on the server has ended.
    Ended,
    Cancelled,
    Other(String),
}
impl std::fmt::Display for JoinError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JoinError::Unreachable(d) => write!(f, "Cannot reach the server ({d})."),
            JoinError::VersionMismatch { server, protocol } => {
                f.write_str(&super::mismatch(server, *protocol))
            }
            JoinError::Full => write!(f, "The server is full."),
            JoinError::NameTaken => write!(f, "Someone with that name is already playing."),
            JoinError::BadName => {
                write!(f, "Names use letters, digits and spaces, up to {} long.", super::NAME_MAX)
            }
            JoinError::Ended => write!(f, "That world has ended."),
            JoinError::Cancelled => write!(f, "Cancelled."),
            JoinError::Other(d) => write!(f, "{d}"),
        }
    }
}
impl From<Refusal> for JoinError {
    fn from(r: Refusal) -> Self {
        match r {
            Refusal::Version { server, protocol } => JoinError::VersionMismatch { server, protocol },
            Refusal::Full => JoinError::Full,
            Refusal::NameTaken => JoinError::NameTaken,
            Refusal::BadName => JoinError::BadName,
            Refusal::Ended => JoinError::Ended,
            Refusal::Other(s) => JoinError::Other(s),
        }
    }
}
impl JoinError {
    /// Whether trying again later could work.
    fn passing(&self) -> bool {
        matches!(
            self,
            JoinError::Unreachable(_) | JoinError::Other(_) | JoinError::NameTaken | JoinError::Full
        )
    }
}

/// Session tokens the servers gave, by address and name, so joining again (by hand or after a
/// dropped link) takes over the old session instead of being told the name is taken.
fn tokens() -> &'static Mutex<HashMap<(String, String), u64>> {
    static T: OnceLock<Mutex<HashMap<(String, String), u64>>> = OnceLock::new();
    T.get_or_init(Mutex::default)
}
fn token_key(addr: &str, name: &str) -> (String, String) {
    (addr.trim().to_lowercase(), name.trim().to_lowercase())
}
fn token_for(addr: &str, name: &str) -> u64 {
    let t = tokens().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    t.get(&token_key(addr, name)).copied().unwrap_or(0)
}
fn keep_token(addr: &str, name: &str, token: u64) {
    let mut t = tokens().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    t.insert(token_key(addr, name), token);
    if let Some(p) = KEPT.get() {
        let all: Vec<(&String, &String, u64)> = t.iter().map(|((a, n), t)| (a, n, *t)).collect();
        if let Ok(s) = ron::to_string(&all) {
            let _ = save::write_private(p, s.as_bytes());
        }
    }
}
/// Where the tokens are kept from one run to the next. Only the game itself sets it.
static KEPT: OnceLock<PathBuf> = OnceLock::new();
/// Keeps the tokens in a file from now on, and reads those already there. A server knows its
/// keepers by them, also after the game was closed.
pub fn keep_tokens_in(path: PathBuf) {
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let old: Vec<(String, String, u64)> = ron::from_str(&old).unwrap_or_default();
    let mut t = tokens().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    for (addr, name, token) in old {
        t.entry((addr, name)).or_insert(token);
    }
    let _ = KEPT.set(path);
}
/// Milliseconds since this program started, for pings.
fn now_ms() -> u32 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u32
}

/// A joined game: the connection and the world as it stands, seen from the Kin we steer.
pub struct Session {
    pub remote: Remote,
    pub game: Game,
}

/// How the connection is doing, for a small line on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Live,
    /// Lost; trying again (this many tries so far).
    Reconnecting(u32),
    Closed(String),
}

/// One TCP connection: frames out through a writer thread (which also sends the heartbeat), and
/// frames in from a reader thread.
struct Conn {
    out: Sender<Vec<u8>>,
    rx: Receiver<Result<Down, String>>,
    stream: TcpStream,
    writer: JoinHandle<()>,
}
/// The longest a goodbye may take, on a line that no longer answers.
const FAREWELL: Duration = Duration::from_millis(400);

struct Rejoin {
    since: Instant,
    tries: u32,
    next: Instant,
    joining: Option<Joining>,
}

pub struct Remote {
    /// The number the server knows us by.
    pub peer: u32,
    addr: String,
    name: String,
    conn: Option<Conn>,
    rejoin: Option<Rejoin>,
    /// Why the connection ended for good, once it has.
    pub closed: Option<String>,
    /// Bytes received and sent so far, for measuring.
    pub bytes_in: Arc<AtomicU64>,
    pub bytes_out: Arc<AtomicU64>,
    /// Round trip to the server, smoothed, in milliseconds.
    rtt: Arc<Mutex<Option<f32>>>,
    /// Number of the next tick of controls.
    seq: u32,
    /// Controls not yet sent, from `seq - batch.len()`.
    batch: Vec<Pad>,
    /// Sent controls the server has not used yet, with where they were guessed to leave us.
    pending: VecDeque<(u32, Pad, Motion)>,
    /// World updates taken so far.
    words: u32,
    /// The server's last word on our motion.
    base: Option<Motion>,
    /// What a correction moved on screen, eased away over a few frames.
    pub offset: Vec2,
    /// Corrections so far, for measuring.
    pub corrections: u32,
    /// The slow part of the game as last received, which the next `Full` patches.
    full: Vec<Vec<u8>>,
    smooth: Smooth,
    last_heard: Instant,
    /// Our own swing timer, run here so blows show at once (`Game::predict_work`).
    work_cd: f32,
    /// Effects of our own blows shown ahead of the server, with the tick of controls that made
    /// them, so the server's copies are left out when they come.
    shown: VecDeque<(Fx, u32)>,
    /// Cracks as the server last told them, and our own blows' cracks shown ahead of it (tile,
    /// damage, tick of controls), kept over the server's older word for a moment.
    cracks: HashMap<(i32, i32), f32>,
    dug: VecDeque<((i32, i32), f32, u32)>,
    /// Without a connection (`loopback`): what would have been sent, for the caller to carry.
    pub outbox: Option<Vec<Up>>,
}

/// "host:port", or "host" for the usual port.
fn reach(addr: &str) -> Result<TcpStream, JoinError> {
    let addr = addr.trim();
    let addr = if addr.rsplit_once(':').is_some_and(|(_, p)| p.parse::<u16>().is_ok()) {
        addr.to_string()
    } else {
        format!("{addr}:{}", super::PORT)
    };
    let to = addr
        .to_socket_addrs()
        .map_err(|e| JoinError::Unreachable(format!("cannot find {addr}: {e}")))?
        .next()
        .ok_or_else(|| JoinError::Unreachable(format!("cannot find {addr}")))?;
    let stream =
        TcpStream::connect_timeout(&to, REACH_WAIT).map_err(|e| JoinError::Unreachable(e.to_string()))?;
    stream.set_nodelay(true).ok();
    Ok(stream)
}

/// Asks a server how it is doing without joining: for server lists. Blocks for up to a few
/// seconds, so call it off the interface thread.
pub fn status(addr: &str) -> Result<ServerStatus, JoinError> {
    ask(addr).map(|a| a.status)
}
/// The same, with what tells whether this game can join it.
pub fn ask(addr: &str) -> Result<Answer, JoinError> {
    let stream = reach(addr)?;
    let asked = Instant::now();
    let other = |e: std::io::Error| JoinError::Other(e.to_string());
    let mut out = BufWriter::new(stream.try_clone().map_err(other)?);
    super::write_msg(&mut out, &Up::Status { protocol: PROTOCOL })
        .and_then(|()| out.flush())
        .map_err(other)?;
    stream.set_read_timeout(Some(REACH_WAIT)).ok();
    let f = read_frame(&mut BufReader::new(&stream), 64 * 1024, false).map_err(other)?;
    let a = Answer::read(&f).map_err(other)?;
    Ok(Answer { ping: asked.elapsed().as_millis() as u32, ..a })
}

/// Connects to `addr` ("host:port"; the port defaults to 7777) and joins as `name`. Blocks until
/// the world has arrived; see `join` for a version that does not.
pub fn connect(addr: &str, name: &str) -> Result<Session, JoinError> {
    connect_with(&reach(addr)?, addr, name, Arc::default())?.enter()
}

/// A server let us in. What is left is to make the world of what it sent.
struct Arrived {
    remote: Remote,
    world: World,
}
enum World {
    Read(Box<Game>),
    /// The server plays by other tables. They count for the whole program, so they are taken up
    /// only by whoever asked to join, when the world on screen is about to go.
    Other {
        tables: Vec<u8>,
        save: Vec<u8>,
    },
}
impl Arrived {
    fn enter(mut self) -> Result<Session, JoinError> {
        let was = crate::sim::db::tables();
        let game = match self.world {
            World::Read(g) => Ok(*g),
            World::Other { tables, save } => pack::adopt(&tables).and_then(|()| save::decode(&save)),
        };
        match game {
            Ok(game) => Ok(Session { remote: self.remote, game }),
            Err(e) => {
                eprintln!("net: {e}");
                pack::back_to(was);
                self.remote.leave();
                Err(JoinError::Other(
                    "This server has things your game cannot show. Update your game.".into(),
                ))
            }
        }
    }
}

fn connect_with(
    stream: &TcpStream,
    addr: &str,
    name: &str,
    bytes_in: Arc<AtomicU64>,
) -> Result<Arrived, JoinError> {
    let name = super::check_name(name).ok_or(JoinError::BadName)?;
    let other = |e: std::io::Error| JoinError::Other(e.to_string());
    let hello = Up::Hello {
        protocol: PROTOCOL,
        version: super::VERSION.into(),
        name: name.clone(),
        token: token_for(addr, &name),
        more: vec![(MORE_MARK, pack::mark().to_le_bytes().to_vec())],
    };
    let mut w = BufWriter::new(stream.try_clone().map_err(other)?);
    super::write_msg(&mut w, &hello).and_then(|()| w.flush()).map_err(other)?;
    drop(w);
    stream.set_read_timeout(Some(JOIN_WAIT)).ok();
    let mut input = BufReader::with_capacity(64 * 1024, stream.try_clone().map_err(other)?);
    let first = read_frame(&mut input, MAX_DOWN, true)
        .map_err(|e| JoinError::Other(format!("the server did not answer: {e}")))?;
    bytes_in.fetch_add(first.len() as u64 + 5, Ordering::Relaxed);
    let (peer, world, token) = match decode::<Down>(&first).map_err(other)? {
        Down::Welcome { protocol, version, .. } if protocol < OLDEST => {
            return Err(JoinError::VersionMismatch { server: version, protocol });
        }
        Down::Welcome { peer, save, token, more, .. } => {
            let world = match find_more(&more, MORE_TABLES) {
                Some(t) => World::Other { tables: t.to_vec(), save },
                None => World::Read(Box::new(save::decode(&save).map_err(JoinError::Other)?)),
            };
            (peer, world, token)
        }
        Down::Refused(why) => return Err(why.into()),
        _ => return Err(JoinError::Other("the server said something unexpected".into())),
    };
    keep_token(addr, &name, token);
    stream.set_read_timeout(Some(TIMEOUT)).ok();
    stream.set_write_timeout(Some(TIMEOUT)).ok();
    let bytes_out = Arc::new(AtomicU64::new(0));
    let rtt = Arc::new(Mutex::new(None));
    let conn = open(stream, input, &bytes_in, &bytes_out, &rtt).map_err(other)?;
    let remote = Remote {
        peer,
        addr: addr.to_string(),
        name,
        conn: Some(conn),
        rejoin: None,
        closed: None,
        bytes_in,
        bytes_out,
        rtt,
        seq: 1,
        batch: vec![],
        pending: VecDeque::new(),
        words: 0,
        base: None,
        offset: Vec2::ZERO,
        corrections: 0,
        full: vec![],
        smooth: Smooth::default(),
        last_heard: Instant::now(),
        work_cd: 0.0,
        shown: VecDeque::new(),
        cracks: HashMap::new(),
        dug: VecDeque::new(),
        outbox: None,
    };
    Ok(Arrived { remote, world })
}

/// Starts the reader and writer threads of a joined connection.
fn open(
    stream: &TcpStream,
    mut input: BufReader<TcpStream>,
    bytes_in: &Arc<AtomicU64>,
    bytes_out: &Arc<AtomicU64>,
    rtt: &Arc<Mutex<Option<f32>>>,
) -> std::io::Result<Conn> {
    // Bounded, so a server that floods cannot make us hoard memory: it simply waits on us.
    let (tx, rx) = sync_channel(4096);
    let (counter, clock) = (bytes_in.clone(), rtt.clone());
    std::thread::spawn(move || {
        loop {
            let got = read_frame(&mut input, MAX_DOWN, true).and_then(|b| {
                counter.fetch_add(b.len() as u64 + 5, Ordering::Relaxed);
                // News of a kind only later versions have is not for us.
                if of_later(&b) { Ok(None) } else { decode::<Down>(&b).map(Some) }
            });
            let got = match got {
                Ok(None) => continue,
                Ok(Some(m)) => Ok(m),
                Err(e) => Err(e),
            };
            // Pongs are timed here, as they arrive, not when the game next looks.
            if let Ok(Down::Pong(t)) = &got {
                let ms = now_ms().wrapping_sub(*t) as f32;
                let mut r = clock.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                *r = Some(r.map_or(ms, |old| old + (ms - old) * 0.25));
            }
            let end = got.is_err();
            let got = got.map_err(|e| {
                if e.kind() == std::io::ErrorKind::InvalidData {
                    format!("{BROKEN}{e}")
                } else {
                    e.to_string()
                }
            });
            if tx.send(got).is_err() || end {
                break;
            }
        }
    });
    let (out, queue) = channel::<Vec<u8>>();
    let mut w = BufWriter::new(stream.try_clone()?);
    let sent = bytes_out.clone();
    let writer = std::thread::spawn(move || {
        let mut pinged = Instant::now().checked_sub(HEARTBEAT).unwrap_or_else(Instant::now);
        loop {
            let mut frames = match queue.recv_timeout(HEARTBEAT / 2) {
                Ok(f) => vec![f],
                Err(RecvTimeoutError::Timeout) => vec![],
                Err(RecvTimeoutError::Disconnected) => break,
            };
            // Whatever else is waiting goes out in the same write.
            frames.extend(queue.try_iter());
            if pinged.elapsed() >= HEARTBEAT {
                pinged = Instant::now();
                frames.push(super::frame(&Up::Ping(now_ms())));
            }
            let n: usize = frames.iter().map(Vec::len).sum();
            sent.fetch_add(n as u64, Ordering::Relaxed);
            if frames.iter().try_for_each(|f| w.write_all(f)).and_then(|()| w.flush()).is_err() {
                break;
            }
        }
    });
    Ok(Conn { out, rx, stream: stream.try_clone()?, writer })
}

/// Joining in the background, so an interface can show "Connecting..." and offer Cancel.
pub struct Joining {
    rx: Receiver<Result<Arrived, JoinError>>,
    socket: Arc<Mutex<Option<TcpStream>>>,
    cancelled: Arc<AtomicBool>,
}
/// Starts joining `addr` as `name` on a background thread. Poll the result with `Joining::poll`.
pub fn join(addr: &str, name: &str) -> Joining {
    join_counting(addr, name, Arc::default())
}
fn join_counting(addr: &str, name: &str, bytes_in: Arc<AtomicU64>) -> Joining {
    let (tx, rx) = sync_channel(1);
    let socket = Arc::new(Mutex::new(None::<TcpStream>));
    let cancelled = Arc::new(AtomicBool::new(false));
    let (addr, name, sock, stop) = (addr.to_string(), name.to_string(), socket.clone(), cancelled.clone());
    std::thread::spawn(move || {
        let got = reach(&addr).and_then(|s| {
            if let Ok(c) = s.try_clone() {
                *sock.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(c);
            }
            if stop.load(Ordering::SeqCst) {
                return Err(JoinError::Cancelled);
            }
            connect_with(&s, &addr, &name, bytes_in)
        });
        match got {
            Ok(mut a) if stop.load(Ordering::SeqCst) => a.remote.leave(),
            got => {
                let _ = tx.send(got);
            }
        }
    });
    Joining { rx, socket, cancelled }
}
impl Joining {
    /// The outcome, once there is one. Call it where the world on screen is stepped: joining a
    /// server of another version changes the tables all of the program plays by.
    pub fn poll(&mut self) -> Option<Result<Session, JoinError>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r.and_then(Arrived::enter)),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(JoinError::Cancelled)),
        }
    }
    /// Gives up: closes the connection if there is one yet. Nothing more will arrive.
    pub fn cancel(self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Some(s) = self.socket.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}

impl Remote {
    fn send(&mut self, m: &Up) {
        if self.conn.is_none()
            && let Some(o) = &mut self.outbox
        {
            o.push(m.clone());
            return;
        }
        if let Some(c) = &self.conn
            && c.out.send(super::frame(m)).is_err()
        {
            self.lost("the connection broke");
        }
    }
    /// One tick of controls: our own person moves at once (see the module notes), and the
    /// controls go to the server, two ticks to a frame, or at once when something was pressed.
    pub fn input(&mut self, g: &mut Game, input: &Input, sel: usize) {
        if self.conn.is_none() && self.outbox.is_none() {
            return;
        }
        let pad = self.guess(g, input);
        self.batch.push(pad);
        if self.batch.len() >= 2 || pad.pressed() || self.batch.len() >= PADS_MAX {
            let pads = std::mem::take(&mut self.batch);
            let seq = self.seq.wrapping_sub(pads.len() as u32);
            self.send(&Up::Input { seq, sel: sel.min(255) as u8, pads });
        }
    }
    /// Moves our own person by one tick of controls ahead of the server, and remembers the guess.
    fn guess(&mut self, g: &mut Game, input: &Input) -> Pad {
        let pad = Pad::of(input);
        g.predict(&pad.input());
        for f in g.predict_work(&pad.input(), &mut self.work_cd) {
            if let Fx::Strike { at, .. } = f {
                let p = (at.x.floor() as i32, at.y.floor() as i32);
                if let Some(d) = g.world.damage.get(&p) {
                    self.dug.push_back((p, *d, self.seq));
                }
            }
            self.shown.push_back((f, self.seq));
        }
        while self.shown.front().is_some_and(|s| self.seq.wrapping_sub(s.1) > SHOWN_FOR) {
            self.shown.pop_front();
        }
        // A crack the server never made (a blow it did not take) goes back to its word.
        while let Some(&(p, _, s)) = self.dug.front() {
            if self.seq.wrapping_sub(s) <= DUG_FOR {
                break;
            }
            self.dug.pop_front();
            if !self.dug.iter().any(|d| d.0 == p) {
                match self.cracks.get(&p) {
                    Some(d) => g.world.damage.insert(p, *d),
                    None => g.world.damage.remove(&p),
                };
            }
        }
        g.trees_sway();
        g.guess_casts();
        if self.seq.is_multiple_of(20) {
            g.rooms_now();
        }
        for a in &mut g.ext.arrivals {
            a.t += DT;
        }
        g.ext.arrivals.retain(|a| !a.done());
        // Things that fly or animate on their own keep going between updates.
        for s in &mut g.shots {
            s.fly(1.0);
        }
        for m in &mut g.mobs {
            m.t += DT;
        }
        self.pending.push_back((self.seq, pad, g.player.motion()));
        if self.pending.len() > PENDING_MAX {
            self.pending.pop_front();
        }
        self.seq = self.seq.wrapping_add(1);
        pad
    }
    pub fn command(&mut self, c: Cmd) {
        self.send(&Up::Cmd(c));
    }
    /// Says goodbye and closes the connection.
    pub fn leave(&mut self) {
        self.send(&Up::Bye);
        if let Some(c) = self.conn.take() {
            // The goodbye goes out, and the server hangs up when it has read it. Closing before that can
            // throw the goodbye away, and the server would keep the seat for somebody who left.
            drop(c.out);
            let until = Instant::now() + FAREWELL;
            while !c.writer.is_finished() && Instant::now() < until {
                while c.rx.try_recv().is_ok() {}
                std::thread::sleep(Duration::from_millis(1));
            }
            let _ = c.stream.shutdown(Shutdown::Write);
            while let Ok(Ok(_)) = c.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
                if Instant::now() >= until {
                    break;
                }
            }
            let _ = c.stream.shutdown(Shutdown::Both);
        }
        if let Some(j) = self.rejoin.take().and_then(|r| r.joining) {
            j.cancel();
        }
        self.closed.get_or_insert_with(|| "left".into());
    }
    /// Round trip to the server in milliseconds, once measured.
    pub fn ping(&self) -> Option<u32> {
        self.rtt.lock().unwrap_or_else(std::sync::PoisonError::into_inner).map(|r| r.round() as u32)
    }
    pub fn link(&self) -> Link {
        match (&self.closed, &self.rejoin) {
            (Some(why), _) => Link::Closed(why.clone()),
            (None, Some(r)) => Link::Reconnecting(r.tries),
            (None, None) => Link::Live,
        }
    }
    /// Where the server last said we are (as opposed to where we guess we are).
    pub fn confirmed(&self) -> Option<Vec2> {
        self.base.as_ref().map(|m| m.pos)
    }
    /// Drops the connection without a goodbye, as a network failure would (for tests).
    pub fn break_link(&mut self) {
        if let Some(c) = &self.conn {
            let _ = c.stream.shutdown(Shutdown::Both);
        }
    }

    fn lost(&mut self, why: &str) {
        if self.closed.is_some() {
            return;
        }
        if let Some(c) = self.conn.take() {
            let _ = c.stream.shutdown(Shutdown::Both);
        }
        if self.rejoin.is_none() {
            eprintln!("net: {why}; reconnecting");
            let now = Instant::now();
            self.rejoin = Some(Rejoin { since: now, tries: 0, next: now, joining: None });
        }
    }

    /// Applies everything that has arrived to `g`, and reconnects if the link was lost. Effects
    /// are queued on `g.fx` as if the world had made them here. Returns how many world updates
    /// arrived.
    pub fn poll(&mut self, g: &mut Game) -> usize {
        self.rejoining(g);
        let mut ticks = 0;
        while let Some(c) = &self.conn {
            let m = match c.rx.try_recv() {
                Ok(Ok(m)) => m,
                Ok(Err(e)) if e.starts_with(BROKEN) => {
                    // Nonsense from the server will not get better by asking again.
                    self.closed = Some(format!("The server sent something this game cannot read ({e})."));
                    self.conn = None;
                    break;
                }
                Ok(Err(e)) => {
                    self.lost(&format!("lost the server: {e}"));
                    break;
                }
                Err(TryRecvError::Empty) => {
                    if self.last_heard.elapsed() > TIMEOUT {
                        self.lost("the server went quiet");
                    }
                    break;
                }
                Err(TryRecvError::Disconnected) => {
                    self.lost("lost the server");
                    break;
                }
            };
            self.last_heard = Instant::now();
            ticks += usize::from(self.take(g, m));
        }
        ticks
    }

    /// Applies one message from the server to `g`. True for a world update.
    pub fn take(&mut self, g: &mut Game, m: Down) -> bool {
        match m {
            Down::Region { k, bytes } => {
                if let Err(e) = g.world.put_region_bytes(k, &bytes) {
                    eprintln!("net: {e}");
                }
            }
            Down::Tick(t) => {
                self.apply_tick(g, *t);
                // Ground far behind is folded away here too, however long the journey. Only now, with
                // the server's word on where we are: the ground of a far place comes just ahead of it.
                self.words = self.words.wrapping_add(1);
                if self.words.is_multiple_of(20) {
                    g.world.keep_copy(g.player.body.tile());
                }
                return true;
            }
            Down::Full(p) => {
                if let Err(e) = self.apply_full(g, &p) {
                    eprintln!("net: {e}");
                }
            }
            Down::Seats(s) => g.ext.seats = s,
            Down::Bye(why) => {
                self.closed = Some(why);
                self.conn = None;
            }
            Down::Refused(why) => {
                self.closed = Some(why.to_string());
                self.conn = None;
            }
            Down::Pong(_) | Down::Welcome { .. } | Down::Status(_) => {}
        }
        false
    }

    /// A side with no connection whose messages the caller carries (`net::loopback`).
    pub fn unplugged(peer: u32) -> Remote {
        Remote {
            peer,
            addr: String::new(),
            name: String::new(),
            conn: None,
            rejoin: None,
            closed: None,
            bytes_in: Arc::default(),
            bytes_out: Arc::default(),
            rtt: Arc::default(),
            seq: 1,
            batch: vec![],
            pending: VecDeque::new(),
            words: 0,
            base: None,
            offset: Vec2::ZERO,
            corrections: 0,
            full: vec![],
            smooth: Smooth::default(),
            last_heard: Instant::now(),
            work_cd: 0.0,
            shown: VecDeque::new(),
            cracks: HashMap::new(),
            dug: VecDeque::new(),
            outbox: Some(vec![]),
        }
    }

    /// While the link is down: try again now and then, and take the world back when it works.
    fn rejoining(&mut self, g: &mut Game) {
        let Some(r) = &mut self.rejoin else { return };
        if let Some(j) = &mut r.joining {
            match j.poll() {
                None => return,
                Some(Ok(s)) => {
                    let mut fresh = s.remote;
                    fresh.bytes_out.fetch_add(self.bytes_out.load(Ordering::Relaxed), Ordering::Relaxed);
                    fresh.corrections = self.corrections;
                    fresh.rtt = self.rtt.clone();
                    let fx = std::mem::take(&mut g.fx);
                    *g = s.game;
                    g.fx = fx;
                    *self = fresh;
                    return;
                }
                Some(Err(e)) if !e.passing() => {
                    self.rejoin = None;
                    self.closed = Some(e.to_string());
                    return;
                }
                Some(Err(_)) => r.joining = None,
            }
        }
        if r.since.elapsed() > GIVE_UP {
            self.rejoin = None;
            self.closed = Some("Lost the server.".into());
            return;
        }
        if Instant::now() >= r.next {
            r.tries += 1;
            let wait = Duration::from_millis(250 << r.tries.min(4));
            r.next = Instant::now() + wait;
            r.joining = Some(join_counting(&self.addr, &self.name, self.bytes_in.clone()));
        }
    }

    fn apply_tick(&mut self, g: &mut Game, t: Tick) {
        self.smooth.heard(t.tick);
        let now = t.tick as f64;
        for gr in &t.ground {
            wire::put_ground(&mut g.world, gr);
        }
        for q in &t.kin {
            if let Some(k) = g.kin.iter_mut().find(|k| k.id == q.id) {
                q.apply(k);
                k.body.pos = q.pos();
            }
            self.smooth.kin.entry(q.id).or_default().push(now, q.pos(), f32::from(q.walk) / 1024.0);
        }
        for q in t.mobs {
            let fresh = q.new.as_deref().cloned();
            let i = match g.mobs.iter().position(|m| m.id == q.id) {
                Some(i) => i,
                None => match fresh {
                    Some(m) => {
                        g.mobs.push(m);
                        g.mobs.len() - 1
                    }
                    None => continue,
                },
            };
            q.apply(&mut g.mobs[i]);
            g.mobs[i].body.pos = q.pos();
            self.smooth.mobs.entry(q.id).or_default().push(now, q.pos(), g.mobs[i].t);
        }
        for id in &t.gone {
            g.mobs.retain(|m| m.id != *id);
            self.smooth.mobs.remove(id);
        }
        if let Some(ds) = t.drops {
            let old = std::mem::take(&mut g.drops);
            for (i, d) in ds.iter().enumerate() {
                let same = old.get(i).filter(|o| o.id == d.item);
                let mut body =
                    same.map_or_else(|| crate::sim::body::Body::new(d.pos(), 0.45, 0.45), |o| o.body.clone());
                body.pos = d.pos();
                body.ground = d.ground;
                if same.is_none() {
                    self.smooth.drops.remove(&i);
                }
                self.smooth.drops.entry(i).or_default().push(now, d.pos(), 0.0);
                g.drops.push(crate::sim::game::Drop { body, id: d.item, n: d.n, age: 1.0 });
            }
            self.smooth.drops.retain(|i, _| *i < ds.len());
        }
        if let Some(s) = t.shots {
            g.shots = s.iter().map(wire::ShotQ::shot).collect();
        }
        if let Some(b) = t.stores
            && let Ok(s) = postcard::from_bytes::<Stores>(&b)
        {
            g.stores = s;
            g.stores.fit();
        }
        if let Some(p) = t.player {
            // The server's word on everything but how we move, which is ours to guess.
            let m = g.player.motion();
            let sel = g.player.sel;
            g.player = *p;
            g.player.set_motion(&m);
            g.player.sel = sel;
        }
        if let Some(v) = t.vitals {
            v.apply(&mut g.player);
        }
        if let Some(c) = t.cracks {
            self.cracks = c.iter().map(|&(x, y, d)| ((x, y), f32::from(d) / 64.0)).collect();
            g.world.damage.clone_from(&self.cracks);
            // Our own newest blows stay as shown until the server has caught up with them.
            for (p, d, _) in &self.dug {
                let solid = g.world.solid(p.0, p.1) || g.world.wall(p.0, p.1) != 0;
                let e = g.world.damage.entry(*p).or_insert(0.0);
                if solid && *d > *e {
                    *e = *d;
                }
            }
        }
        if let Some(ts) = t.trees {
            // Trees already falling here keep their swing; new ones start from the server's.
            let old = std::mem::take(&mut g.ext.trees);
            g.ext.trees = ts
                .into_iter()
                .map(|mut n| {
                    if let Some(o) = old.iter().find(|o| o.at.distance(n.at) < 0.01) {
                        (n.ang, n.vel) = (n.ang.max(o.ang), o.vel);
                    }
                    n
                })
                .collect();
        }
        // A fight shown here goes on from where it is.
        let settle = |line: &mut Option<Line>, old: Option<Line>| {
            if let (Some(new), Some(old)) = (line, old)
                && let (Some(f), Some(mine)) = (&mut new.fight, old.fight)
            {
                f.settle(&mine);
                new.bobber = old.bobber;
            }
        };
        if let Some((mut line, floating)) = t.line {
            settle(&mut line, g.ext.nature.line);
            (g.ext.nature.line, g.ext.nature.floating) = (line, floating);
        }
        if let Some(mut casts) = t.casts {
            for c in &mut casts {
                settle(&mut c.line, g.ext.casts.iter().find(|o| o.who == c.who).and_then(|o| o.line));
            }
            g.ext.casts = casts;
        }
        g.tick = t.tick;
        // Our own landing holds the controls there, so the guess here holds them too.
        let me = g.ext.me.as_ref().map(|m| m.id);
        for f in &t.fx {
            if let Fx::Arrive { id, style, at, fall, wait, .. } = f
                && Some(*id) == me
            {
                g.ext.arrivals.retain(|a| a.id != *id);
                let (style, at, fall, t) = (*style, *at, *fall, -wait);
                g.ext.arrivals.push(Arriving { id: *id, style, t, at, fall });
            }
        }
        let fx: Vec<Fx> = t.fx.into_iter().filter(|f| !self.already_shown(f)).collect();
        g.fx.extend(fx);
        self.reconcile(g, t.ack, t.me.map(|m| m.motion()));
    }

    /// Whether `f` is the server's copy of an effect of our own blows already shown here; if so
    /// it is crossed off.
    fn already_shown(&mut self, f: &Fx) -> bool {
        let near = |a: Vec2, b: Vec2| a.distance(b) < 0.6;
        let i = self.shown.iter().position(|(s, _)| match (s, f) {
            (Fx::Strike { at: a, tile: t, .. }, Fx::Strike { at: b, tile: u, mine: true, .. }) => {
                near(*a, *b) && t == u
            }
            (Fx::Sound(Sfx::Swing, a), Fx::Sound(Sfx::Swing, b)) => near(*a, *b),
            _ => false,
        });
        i.and_then(|i| self.shown.remove(i)).is_some()
    }

    /// Checks the guess against the server's word for tick `ack`, and replays from it if they
    /// differ.
    fn reconcile(&mut self, g: &mut Game, ack: u32, me: Option<Motion>) {
        if let Some(m) = me {
            self.base = Some(m);
        }
        let Some(base) = self.base.clone() else { return };
        let guessed = self.pending.iter().find(|p| p.0 == ack).map(|p| p.2.clone());
        self.pending.retain(|p| p.0.wrapping_sub(ack) as i32 > 0);
        let off = |m: &Motion| m.pos.distance(base.pos) + m.vel.distance(base.vel) * DT;
        if guessed.as_ref().is_some_and(|m| off(m) < CLOSE) {
            return;
        }
        if guessed.is_none() && self.pending.is_empty() && off(&g.player.motion()) < CLOSE {
            return;
        }
        let before = g.player.body.pos;
        // The swing is ours to show (see `guess`): a replay moves the body, not the arm.
        let swing = g.player.swing;
        g.player.set_motion(&base);
        for p in &mut self.pending {
            g.predict(&p.1.input());
            p.2 = g.player.motion();
        }
        g.player.swing = swing;
        let moved = before - g.player.body.pos;
        self.offset = if (self.offset + moved).length() < SNAP { self.offset + moved } else { Vec2::ZERO };
        self.corrections += 1;
    }

    /// Patches the slow part of the game and puts it in place, keeping what this side tracks
    /// itself: the ground, our own person and the moving things.
    fn apply_full(&mut self, g: &mut Game, p: &wire::Slow) -> Result<(), String> {
        p.apply(&mut self.full).ok_or("the slow update did not fit")?;
        let (mut fresh, lost) = wire::from_parts(&self.full)?;
        if lost > 0 {
            // Somebody busy with something this game has never heard of stays as they were.
            let old = std::mem::take(&mut g.kin);
            let gone = |k: &Kin| !fresh.kin.iter().any(|f| f.id == k.id);
            let kept: Vec<Kin> = old.iter().filter(|k| gone(k)).take(lost).cloned().collect();
            g.kin = old;
            fresh.kin.extend(kept);
        }
        let places = std::mem::take(&mut fresh.world.places);
        std::mem::swap(&mut fresh.world, &mut g.world);
        fresh.world.places = places;
        fresh.fx = std::mem::take(&mut g.fx);
        fresh.ext.turrets = std::mem::take(&mut g.ext.turrets);
        fresh.ext.seats = std::mem::take(&mut g.ext.seats);
        fresh.ext.arrivals = std::mem::take(&mut g.ext.arrivals);
        // Rooms are found here from our own copy of the world, which stays.
        fresh.ext.rooms = std::mem::take(&mut g.ext.rooms);
        // Kept here between steps: falling trees, our line, and the prompts this player learned.
        fresh.ext.trees = std::mem::take(&mut g.ext.trees);
        fresh.ext.hints = std::mem::take(&mut g.ext.hints);
        (fresh.ext.nature.line, fresh.ext.nature.floating) = (g.ext.nature.line, g.ext.nature.floating);
        fresh.ext.casts = std::mem::take(&mut g.ext.casts);
        fresh.player = g.player.clone();
        fresh.tick = g.tick;
        (fresh.mobs, fresh.drops, fresh.shots) =
            (std::mem::take(&mut g.mobs), std::mem::take(&mut g.drops), std::mem::take(&mut g.shots));
        // Where the Kin were drawn a moment ago, so they keep gliding.
        let was: HashMap<u32, (Vec2, Vec2)> =
            g.kin.iter().map(|k| (k.id, (k.body.pos, k.body.was))).collect();
        for k in &mut fresh.kin {
            if let Some((pos, was)) = was.get(&k.id) {
                if self.smooth.kin.contains_key(&k.id) {
                    k.body.pos = *pos;
                }
                k.body.was = *was;
            } else {
                k.body.was = k.body.pos;
            }
        }
        *g = fresh;
        g.refresh();
        Ok(())
    }

    /// Once a frame: draws everyone else where they were `DELAY` ticks ago, between updates, and
    /// eases away what the last correction moved. `dt` is the frame time.
    pub fn smooth(&mut self, g: &mut Game, dt: f32) {
        self.offset *= (-dt * 12.0).exp();
        if self.offset.length() < 0.002 {
            self.offset = Vec2::ZERO;
        }
        let Some(at) = self.smooth.now() else { return };
        let at = at - DELAY;
        self.smooth.forget(at);
        for k in &mut g.kin {
            if let Some((p, walk)) = self.smooth.kin.get(&k.id).and_then(|t| t.at(at)) {
                (k.body.pos, k.body.was, k.walk) = (p, p, walk);
            }
        }
        for m in &mut g.mobs {
            if let Some((p, _)) = self.smooth.mobs.get(&m.id).and_then(|t| t.at(at)) {
                (m.body.pos, m.body.was) = (p, p);
            }
        }
        for (i, d) in g.drops.iter_mut().enumerate() {
            if let Some((p, _)) = self.smooth.drops.get(&i).and_then(|t| t.at(at)) {
                (d.body.pos, d.body.was) = (p, p);
            }
        }
    }
}

/// The server's clock as seen here, and recent places of everything else, for drawing them a
/// little in the past.
#[derive(Default)]
struct Smooth {
    /// When a server tick was heard, and which.
    clock: Option<(Instant, f64)>,
    kin: HashMap<u32, Track>,
    mobs: HashMap<u32, Track>,
    drops: HashMap<usize, Track>,
}
impl Smooth {
    /// The server tick now, estimated: the clock runs on at 60 a second between updates and is
    /// nudged towards each one as it arrives, so jitter does not shake what is drawn.
    fn now(&self) -> Option<f64> {
        self.clock.map(|(t, tick)| tick + t.elapsed().as_secs_f64() / f64::from(DT))
    }
    fn heard(&mut self, tick: u64) {
        let tick = tick as f64;
        let guess = self.now().unwrap_or(tick);
        let err = tick - guess;
        let base = if err.abs() > 30.0 { tick } else { guess + err * 0.1 };
        // Never fall more than a step behind the newest update.
        self.clock = Some((Instant::now(), base.max(tick - 3.0)));
    }
    /// Tracks without news for a long while (gone from sight) stop steering what is drawn.
    fn forget(&mut self, at: f64) {
        let old = |t: &Track| t.s.back().is_none_or(|s| s.0 < at - 120.0);
        self.kin.retain(|_, t| !old(t));
        self.mobs.retain(|_, t| !old(t));
        self.drops.retain(|_, t| !old(t));
    }
}

/// Recent places of one thing: (server tick, place, animation phase).
#[derive(Default)]
struct Track {
    s: VecDeque<(f64, Vec2, f32)>,
}
impl Track {
    fn push(&mut self, tick: f64, p: Vec2, anim: f32) {
        // Updates only come when something changed: one that stood still until now stood
        // still until just before this.
        if let Some(&(t, q, a)) = self.s.back() {
            if tick <= t {
                self.s.clear();
            } else if tick - t > 2.0 * super::SNAP_EVERY as f64 + 0.5 {
                self.s.push_back((tick - super::SNAP_EVERY as f64, q, a));
            }
        }
        // Animation phases wrap; keep them counting up so they blend.
        let anim = match self.s.back() {
            Some(&(_, _, a)) => a + (anim - a.rem_euclid(64.0) + 32.0).rem_euclid(64.0) - 32.0,
            None => anim,
        };
        self.s.push_back((tick, p, anim));
        while self.s.len() > 8 {
            self.s.pop_front();
        }
    }
    /// Where it was at server tick `t`: between two updates, carried on a little past the last.
    fn at(&self, t: f64) -> Option<(Vec2, f32)> {
        let first = self.s.front()?;
        if t <= first.0 {
            return Some((first.1, first.2));
        }
        for w in self.s.iter().zip(self.s.iter().skip(1)) {
            let ((t0, p0, a0), (t1, p1, a1)) = (w.0, w.1);
            if t <= *t1 {
                let k = ((t - t0) / (t1 - t0)) as f32;
                return Some((p0.lerp(*p1, k), a0 + (a1 - a0) * k));
            }
        }
        let n = self.s.len();
        let &(t1, p1, a1) = self.s.back()?;
        let speed = if n >= 2 {
            let &(t0, p0, _) = &self.s[n - 2];
            if (p1 - p0).length() > 4.0 { Vec2::ZERO } else { (p1 - p0) / (t1 - t0) as f32 }
        } else {
            Vec2::ZERO
        };
        let over = (t - t1).min(COAST) as f32;
        Some((p1 + speed * over, a1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offline() -> Remote {
        let mut r = Remote::unplugged(1);
        r.outbox = None;
        r
    }

    /// A remote on a wire whose other end the test holds.
    fn wired() -> (Remote, Sender<Result<Down, String>>) {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(door.local_addr().unwrap()).unwrap();
        let (tx, rx) = channel();
        let writer = std::thread::spawn(|| {});
        (Remote { conn: Some(Conn { out: channel().0, rx, stream, writer }), ..offline() }, tx)
    }

    /// The ground of a far place comes just ahead of the word that we are there, and is never sent
    /// twice. However long the line holds the two apart, it is still here when the word comes.
    #[test]
    fn ground_sent_ahead_of_a_journey_stays() {
        let mut here = Game::new(5);
        let home = here.world.hearth;
        let mut server = save::decode(&save::encode(&here)).unwrap();
        let (mut r, down) = wired();
        let (mut sent, far) = (wire::Sent::default(), (40, 6_000));
        let k = crate::sim::world::region_of(far.0, far.1);
        server.world.ensure(k);
        let mut word = |server: &mut Game| {
            server.tick += 3;
            down.send(Ok(Down::Tick(Box::new(sent.tick(server, 0))))).unwrap();
        };
        word(&mut server);
        down.send(Ok(Down::Region { k, bytes: server.world.region_bytes(k).unwrap() })).unwrap();
        for _ in 0..120 {
            r.poll(&mut here);
        }
        server.player.teleport(Vec2::new(40.5, 6_001.0));
        word(&mut server);
        r.poll(&mut here);
        assert_eq!(here.player.body.tile().1, 6_000);
        assert!(here.world.is_hot_at(far.0, far.1), "the ground has gone again");
        assert!(here.world.is_hot_at(home.0, home.1));
        // What is far behind is folded away within seconds.
        (0..60).for_each(|_| word(&mut server));
        r.poll(&mut here);
        assert!(here.world.is_hot_at(far.0, far.1) && !here.world.is_hot_at(home.0, home.1));
    }

    #[test]
    fn prediction_converges_after_a_correction() {
        let mut here = Game::new(5);
        let mut server = save::decode(&save::encode(&here)).unwrap();
        let mut r = offline();
        let walk = Input { x: 1.0, ..Default::default() };
        // Twenty ticks walking right, guessed here; the server has used ten of them, but
        // something (a shove) moved it half a tile further than the guess knew.
        for _ in 0..20 {
            r.guess(&mut here, &walk);
        }
        for _ in 0..10 {
            server.predict(&Pad::of(&walk).input());
        }
        server.player.body.pos.x += 0.5;
        let before = here.player.body.pos;
        r.reconcile(&mut here, 10, Some(server.player.motion()));
        assert_eq!(r.corrections, 1);
        // The guess is now the server's word plus the ten ticks it has not used yet.
        for _ in 0..10 {
            server.predict(&Pad::of(&walk).input());
        }
        let (now, truth) = (here.player.body.pos, server.player.body.pos);
        assert!(now.distance(truth) < 1e-2, "replayed to {now}, the server will say {truth}");
        // On screen it does not jump: the half tile is eased away over a few frames.
        assert!((r.offset - (before - now)).length() < 1e-4 && r.offset.length() > 0.3);
        for _ in 0..30 {
            r.smooth(&mut here, 1.0 / 60.0);
        }
        assert!(r.offset.length() < 0.01, "eased away: {}", r.offset);
        // A guess that matches the server is left alone.
        let fine = here.player.motion();
        r.guess(&mut here, &walk);
        let next = here.player.motion();
        r.reconcile(&mut here, 21, Some(next.clone()));
        assert_eq!(r.corrections, 1, "no correction when the guess was right: {fine:?}");
    }

    #[test]
    fn tracks_blend_between_updates_and_coast_briefly() {
        let mut t = Track::default();
        t.push(0.0, Vec2::new(0.0, 0.0), 0.0);
        t.push(3.0, Vec2::new(3.0, 0.0), 1.0);
        let (p, a) = t.at(1.5).unwrap();
        assert!((p.x - 1.5).abs() < 1e-4 && (a - 0.5).abs() < 1e-4);
        // Past the newest update it carries on, but not for ever.
        assert!((t.at(6.0).unwrap().0.x - 6.0).abs() < 1e-4);
        assert!((t.at(100.0).unwrap().0.x - (3.0 + COAST as f32)).abs() < 1e-4);
        // Standing still since tick 3, then moving at 30: it waits until just before.
        t.push(30.0, Vec2::new(6.0, 0.0), 1.0);
        assert!((t.at(20.0).unwrap().0.x - 3.0).abs() < 1e-4);
        // Phases that wrap round still blend forwards.
        let mut w = Track::default();
        w.push(0.0, Vec2::ZERO, 63.5);
        w.push(3.0, Vec2::ZERO, 0.5);
        assert!((w.at(1.5).unwrap().1 - 64.0).abs() < 1e-3);
    }

    #[test]
    fn the_clock_follows_the_server_smoothly() {
        let mut s = Smooth::default();
        s.heard(600);
        assert!((s.now().unwrap() - 600.0).abs() < 1.0);
        s.heard(606);
        let n = s.now().unwrap();
        assert!((603.0..=607.0).contains(&n), "{n}");
        s.heard(5000);
        assert!((s.now().unwrap() - 5000.0).abs() < 1.0, "a big jump resets the clock");
    }
}
