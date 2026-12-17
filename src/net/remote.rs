//! A player's side of a connection: join a server, send controls, and keep a copy of the world
//! up to date from what the server says. The copy is never stepped here; the server owns it.
//! Headless, so the server's tests and bots use it as well as the game.
use super::{Down, MAX_DOWN, PROTOCOL, Refusal, ServerStatus, State, Up, decode, read_frame, write_msg};
use crate::sim::colony::Ext;
use crate::sim::game::{Cmd, Game};
use crate::sim::player::Input;
use crate::sim::save;
use glam::Vec2;
use std::collections::HashMap;
use std::io::{BufReader, BufWriter, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long joining may take, including receiving the world.
const JOIN_WAIT: Duration = Duration::from_secs(30);
/// How long finding and reaching a server may take.
const REACH_WAIT: Duration = Duration::from_secs(5);

/// Why joining (or asking about) a server did not work. Shown to players in a word or two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinError {
    /// Nothing answered at that address; the detail says what the system said.
    Unreachable(String),
    VersionMismatch {
        server: String,
        client: String,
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
            JoinError::VersionMismatch { server, client } => {
                write!(f, "The server runs Cavaria {server}; you have {client}.")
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
            Refusal::Version { server, .. } => {
                JoinError::VersionMismatch { server, client: env!("CARGO_PKG_VERSION").into() }
            }
            Refusal::Full => JoinError::Full,
            Refusal::NameTaken => JoinError::NameTaken,
            Refusal::BadName => JoinError::BadName,
            Refusal::Ended => JoinError::Ended,
            Refusal::Other(s) => JoinError::Other(s),
        }
    }
}

/// A joined game: the connection and the world as it stands, seen from the Kin we steer.
pub struct Session {
    pub remote: Remote,
    pub game: Game,
}

pub struct Remote {
    /// The number the server knows us by.
    pub peer: u32,
    out: BufWriter<TcpStream>,
    rx: Receiver<Result<Down, String>>,
    /// Why the connection ended, once it has.
    pub closed: Option<String>,
    /// When the last moving-world update arrived, for smoothing between them.
    pub last_state: Option<Instant>,
    /// Bytes received so far, for measuring.
    pub bytes_in: Arc<AtomicU64>,
    pub bytes_out: u64,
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
    let stream = reach(addr)?;
    let other = |e: std::io::Error| JoinError::Other(e.to_string());
    let mut out = BufWriter::new(stream.try_clone().map_err(other)?);
    write_msg(&mut out, &Up::Status { protocol: PROTOCOL }).and_then(|()| out.flush()).map_err(other)?;
    stream.set_read_timeout(Some(REACH_WAIT)).ok();
    let f = read_frame(&mut BufReader::new(&stream), 64 * 1024, false).map_err(other)?;
    match decode::<Down>(&f).map_err(other)? {
        Down::Status(s) => Ok(s),
        Down::Refused(r) => Err(r.into()),
        _ => Err(JoinError::Other("the server said something unexpected".into())),
    }
}

/// Connects to `addr` ("host:port"; the port defaults to 7777) and joins as `name`. Blocks until
/// the world has arrived; see `join` for a version that does not.
pub fn connect(addr: &str, name: &str) -> Result<Session, JoinError> {
    connect_with(&reach(addr)?, name)
}

fn connect_with(stream: &TcpStream, name: &str) -> Result<Session, JoinError> {
    let name = super::check_name(name).ok_or(JoinError::BadName)?;
    let other = |e: std::io::Error| JoinError::Other(e.to_string());
    let mut out = BufWriter::new(stream.try_clone().map_err(other)?);
    let hello = Up::Hello { protocol: PROTOCOL, version: env!("CARGO_PKG_VERSION").into(), name };
    write_msg(&mut out, &hello).and_then(|()| out.flush()).map_err(other)?;
    stream.set_read_timeout(Some(JOIN_WAIT)).ok();
    let mut input = BufReader::new(stream.try_clone().map_err(other)?);
    let first = read_frame(&mut input, MAX_DOWN, true)
        .map_err(|e| JoinError::Other(format!("the server did not answer: {e}")))?;
    let bytes_in = Arc::new(AtomicU64::new(first.len() as u64));
    let (peer, game) = match decode::<Down>(&first).map_err(other)? {
        Down::Welcome { peer, save } => (peer, save::decode(&save).map_err(JoinError::Other)?),
        Down::Refused(why) => return Err(why.into()),
        _ => return Err(JoinError::Other("the server said something unexpected".into())),
    };
    stream.set_read_timeout(None).ok();
    // Bounded, so a server that floods cannot make us hoard memory: it simply waits on us.
    let (tx, rx) = sync_channel(4096);
    let counter = bytes_in.clone();
    std::thread::spawn(move || {
        loop {
            let got = read_frame(&mut input, MAX_DOWN, true).and_then(|b| {
                counter.fetch_add(b.len() as u64 + 5, Ordering::Relaxed);
                decode::<Down>(&b)
            });
            let end = got.is_err();
            if tx.send(got.map_err(|e| e.to_string())).is_err() || end {
                break;
            }
        }
    });
    let remote = Remote { peer, out, rx, closed: None, last_state: None, bytes_in, bytes_out: 0 };
    Ok(Session { remote, game })
}

/// Joining in the background, so an interface can show "Connecting..." and offer Cancel.
pub struct Joining {
    rx: Receiver<Result<Session, JoinError>>,
    socket: Arc<Mutex<Option<TcpStream>>>,
    cancelled: Arc<AtomicBool>,
}
/// Starts joining `addr` as `name` on a background thread. Poll the result with `Joining::poll`.
pub fn join(addr: &str, name: &str) -> Joining {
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
            connect_with(&s, &name)
        });
        match got {
            Ok(mut s) if stop.load(Ordering::SeqCst) => s.remote.leave(),
            got => {
                let _ = tx.send(got);
            }
        }
    });
    Joining { rx, socket, cancelled }
}
impl Joining {
    /// The outcome, once there is one.
    pub fn poll(&mut self) -> Option<Result<Session, JoinError>> {
        match self.rx.try_recv() {
            Ok(r) => Some(r),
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
        if self.closed.is_some() {
            return;
        }
        let f = super::frame(m);
        self.bytes_out += f.len() as u64;
        if let Err(e) = self.out.write_all(&f).and_then(|()| self.out.flush()) {
            self.closed = Some(format!("lost the server: {e}"));
        }
    }
    pub fn input(&mut self, input: &Input, sel: usize) {
        self.send(&Up::Input { input: input.clone(), sel: sel as u8 });
    }
    pub fn command(&mut self, c: Cmd) {
        self.send(&Up::Cmd(c));
    }
    /// Says goodbye and closes the connection.
    pub fn leave(&mut self) {
        self.send(&Up::Bye);
        self.closed.get_or_insert_with(|| "left".into());
        let _ = self.out.get_ref().shutdown(Shutdown::Both);
    }

    /// Applies everything that has arrived to `g`. Effects are queued on `g.fx` as if the world
    /// had made them here. Returns how many moving-world updates arrived.
    pub fn poll(&mut self, g: &mut Game) -> usize {
        let mut states = 0;
        loop {
            let m = match self.rx.try_recv() {
                Ok(Ok(m)) => m,
                Ok(Err(e)) => {
                    self.closed.get_or_insert(format!("lost the server: {e}"));
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.closed.get_or_insert_with(|| "lost the server".into());
                    break;
                }
            };
            match m {
                Down::Region { r, bytes } => {
                    if let Err(e) = g.world.put_region_bytes(r, &bytes) {
                        eprintln!("net: {e}");
                    }
                }
                Down::Chunks(cs) => {
                    for c in &cs {
                        g.world.put_chunk(c);
                    }
                }
                Down::State(s) => {
                    apply_state(g, *s);
                    self.last_state = Some(Instant::now());
                    states += 1;
                }
                Down::Full(b) => {
                    if let Err(e) = apply_full(g, &b) {
                        eprintln!("net: {e}");
                    }
                }
                Down::Fx(fx) => g.fx.extend(fx),
                Down::Bye(why) => self.closed = Some(why),
                Down::Refused(why) => self.closed = Some(why.to_string()),
                Down::Welcome { .. } | Down::Status(_) => {}
            }
        }
        states
    }
}

/// Puts the moving world in place, remembering where everything was so it can be drawn
/// gliding from there.
pub fn apply_state(g: &mut Game, s: State) {
    let gear: HashMap<u32, _> = g.kin.iter().map(|k| (k.id, k.gear.clone())).collect();
    let kin_at: HashMap<u32, Vec2> = g.kin.iter().map(|k| (k.id, k.body.pos)).collect();
    let mob_at: HashMap<u32, Vec2> = g.mobs.iter().map(|m| (m.id, m.body.pos)).collect();
    let near = |old: Option<&Vec2>, now: Vec2| old.copied().filter(|o| o.distance(now) < 3.0).unwrap_or(now);
    g.tick = s.tick;
    g.time = s.time;
    g.day = s.day;
    g.stir = s.stir;
    g.player = s.player;
    g.kin = s.kin;
    for k in &mut g.kin {
        k.body.was = near(kin_at.get(&k.id), k.body.pos);
        if let Some(gr) = gear.get(&k.id) {
            k.gear = gr.clone();
        }
    }
    g.mobs = s.mobs;
    for m in &mut g.mobs {
        m.body.was = near(mob_at.get(&m.id), m.body.pos);
    }
    let old: Vec<(u16, Vec2)> = g.drops.iter().map(|d| (d.id, d.body.pos)).collect();
    g.drops = s.drops;
    for (i, d) in g.drops.iter_mut().enumerate() {
        let o = old.get(i).filter(|o| o.0 == d.id).map(|o| o.1);
        d.body.was = near(o.as_ref(), d.body.pos);
    }
    g.shots = s.shots;
    g.stores = s.stores;
}

/// Replaces everything but the ground with the server's copy.
pub fn apply_full(g: &mut Game, b: &[u8]) -> Result<(), String> {
    let (mut fresh, rest): (Game, _) = postcard::take_from_bytes(b).map_err(|e| e.to_string())?;
    let (named, _): (String, _) = postcard::take_from_bytes(rest).map_err(|e| e.to_string())?;
    fresh.ext = ron::from_str::<Ext>(&named).map_err(|e| e.to_string())?;
    for (id, gear) in std::mem::take(&mut fresh.ext.gear) {
        if let Some(k) = fresh.kin.iter_mut().find(|k| k.id == id) {
            k.gear = gear;
        }
    }
    let places = std::mem::take(&mut fresh.world.places);
    std::mem::swap(&mut fresh.world, &mut g.world);
    fresh.world.places = places;
    fresh.fx = std::mem::take(&mut g.fx);
    fresh.ext.turrets = std::mem::take(&mut g.ext.turrets);
    // Where things were drawn a moment ago, so they keep gliding.
    let was: HashMap<u32, Vec2> = g.kin.iter().map(|k| (k.id, k.body.was)).collect();
    for k in &mut fresh.kin {
        k.body.was = was.get(&k.id).copied().unwrap_or(k.body.pos);
    }
    *g = fresh;
    g.refresh();
    Ok(())
}
