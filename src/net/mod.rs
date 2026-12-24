//! Playing together: the messages a Cavaria server and its players exchange, how they are framed
//! on the wire, and the player's side of a connection (`remote`).
//!
//! The server is authoritative. Players send their controls and interface commands; the server
//! steps the one world and sends back what changed: chunks of ground, the moving things, and the
//! effects to see and hear. The server itself lives in its own repository (Cavaria-Server) and
//! builds this crate without the `client` feature.
//!
//! Wire format: every frame is a 4-byte little-endian length, then one flag byte (0 plain, 1 lz4),
//! then a postcard-encoded `Up` or `Down`. Frames from players are never compressed and are capped
//! at `MAX_UP` bytes, so a server never inflates anything a player sends.
pub mod loopback;
pub mod remote;
pub mod wire;

use crate::sim::game::{Cmd, Fx};
use crate::sim::guests::{Seat, Who};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::time::Duration;
pub use wire::{More, Pad, Patch, Tick};

/// This game's version, as servers and players tell each other: the release being built, or the
/// one in Cargo.toml (build.rs).
pub const VERSION: &str = env!("CAVARIA_IS");
/// Goes up when a message changes in a way older versions cannot read. See docs/NETWORK.md first:
/// new tiles, items, creatures, recipes, effects, commands and extras need no new number.
pub const PROTOCOL: u16 = 4;
/// The oldest protocol this version still speaks. Any two versions whose protocols are both at
/// least the other's oldest play together.
pub const OLDEST: u16 = 4;
/// In the `more` of `Hello`: the mark of the player's tables (`sim::pack::mark`).
pub const MORE_MARK: u16 = 1;
/// In the `more` of `Welcome`: the server's tables, when the player's are others.
pub const MORE_TABLES: u16 = 2;
/// Messages in a row that cannot be read before the other side is taken for broken.
pub const PUZZLES: u32 = 50;
/// The customary port for a Cavaria server.
pub const PORT: u16 = 7777;
/// Largest frame a player may send.
pub const MAX_UP: usize = 64 * 1024;
/// Largest frame a server may send (a whole world on joining), packed or unpacked.
pub const MAX_DOWN: usize = 64 << 20;
/// Longest name a player may give.
pub const NAME_MAX: usize = 24;
/// The world is sent every this many ticks (20 times a second).
pub const SNAP_EVERY: u64 = 3;
/// The slow part of the game (renown, clans, weather, the Kin in full) is looked at every
/// this many ticks, and sent when it changed.
pub const FULL_EVERY: u64 = 120;
/// Most controls a player sends in one frame (they send two ticks at a time, sooner on a press).
pub const PADS_MAX: usize = 8;
/// Each side says something at least this often, so silence means the link is gone.
pub const HEARTBEAT: Duration = Duration::from_secs(1);
/// Silence for this long and the other side is taken to be gone.
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// Frames larger than this are compressed.
const PACK_OVER: usize = 400;

/// From a player to the server. `Hello` stays first, and `protocol` its first field, in every
/// version, so any server can read the version of any player and refuse a mismatch politely.
/// `Status` stays fifth for the same reason: server lists of every version can ask.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Up {
    /// The first message on a connection that means to play. `token` is what the server gave
    /// this name last time (0 for none): with it, a reconnect takes over its old session.
    Hello {
        protocol: u16,
        version: String,
        name: String,
        token: u64,
        more: More,
    },
    /// Controls for ticks `seq`, `seq + 1`, ..., and which hotbar slot is held.
    Input {
        seq: u32,
        sel: u8,
        pads: Vec<Pad>,
    },
    Cmd(Cmd),
    Bye,
    /// Instead of `Hello`: asks how the server is doing, without joining (for server lists).
    Status {
        protocol: u16,
    },
    /// A heartbeat with the sender's clock in milliseconds; answered at once with `Down::Pong`.
    Ping(u32),
}

/// Why a server turned a player away. Never reordered, so older players can read it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Refusal {
    /// The two sides speak different protocols; `server` is the server's game version.
    Version {
        server: String,
        protocol: u16,
    },
    Full,
    /// Someone of that name is already playing.
    NameTaken,
    /// Names are 1 to `NAME_MAX` letters, digits, spaces and `-_'.`.
    BadName,
    /// Never sent any more: no world ends. It keeps its place so the ones after keep theirs.
    Ended,
    Other(String),
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Version { server, protocol } => f.write_str(&mismatch(server, *protocol)),
            Refusal::Full => write!(f, "The server is full."),
            Refusal::NameTaken => write!(f, "Someone with that name is already playing."),
            Refusal::BadName => write!(f, "Names use letters, digits and spaces, up to {NAME_MAX}."),
            Refusal::Ended => write!(f, "This world has ended."),
            Refusal::Other(s) => write!(f, "{s}"),
        }
    }
}
/// Why two versions cannot play together, and who has to do what about it.
pub fn mismatch(server: &str, protocol: u16) -> String {
    let who =
        if protocol > PROTOCOL { "Update your game to join." } else { "The server has to be updated first." };
    format!("Server is v{server}, you have v{VERSION}. {who}")
}
/// What follows a `ServerStatus` since protocol 4. Older players do not read this far.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Reach {
    oldest: u16,
}
/// The answer to `Up::Status` as a frame.
pub fn status_frame(s: &ServerStatus) -> Vec<u8> {
    let mut b = postcard::to_stdvec(&Down::Status(s.clone())).expect("messages always serialise");
    b = postcard::to_extend(&Reach { oldest: OLDEST }, b).expect("messages always serialise");
    let mut out = ((b.len() + 1) as u32).to_le_bytes().to_vec();
    out.push(0);
    out.extend(b);
    out
}
/// What a server answered when asked how it is doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub status: ServerStatus,
    /// The oldest protocol it speaks.
    pub oldest: u16,
    /// How long the answer took, in milliseconds.
    pub ping: u32,
}
impl Answer {
    /// Reads the frame of `status_frame`, or that of an older server, which speaks one protocol only.
    fn read(b: &[u8]) -> io::Result<Answer> {
        let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
        let (m, rest) = postcard::take_from_bytes::<Down>(b).map_err(|e| bad(&e.to_string()))?;
        match m {
            Down::Status(status) => {
                let oldest = postcard::from_bytes::<Reach>(rest).map_or(status.protocol, |r| r.oldest);
                Ok(Answer { status, oldest, ping: 0 })
            }
            Down::Refused(r) => Err(io::Error::other(r.to_string())),
            _ => Err(bad("the server said something unexpected")),
        }
    }
    /// Why this game cannot join it, if it cannot.
    pub fn trouble(&self) -> Option<String> {
        let fits = PROTOCOL >= self.oldest && self.status.protocol >= OLDEST;
        (!fits).then(|| mismatch(&self.status.version, self.status.protocol))
    }
}

/// What a server says about itself to someone who only asks (`Up::Status`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServerStatus {
    /// The world's name.
    pub name: String,
    /// A line from whoever runs the server.
    pub motd: String,
    pub players: u32,
    pub max: u32,
    /// The server's game version and protocol.
    pub version: String,
    pub protocol: u16,
}

/// From the server to a player. `Welcome` and `Refused` stay first and `Status` ninth in every
/// version, so players of any version can read a refusal or a server-list answer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Down {
    /// Accepted: who you are, the token to come back with, and the whole world as a save, seen
    /// from your Kin. `resumed` is true when this took over an earlier session of yours.
    Welcome {
        peer: u32,
        save: Vec<u8>,
        token: u64,
        resumed: bool,
        /// What the server speaks and which version it is.
        protocol: u16,
        version: String,
        more: More,
    },
    Refused(Refusal),
    /// A region of ground, folded, before you get near it.
    Region {
        /// Column and band.
        k: (i32, i32),
        bytes: Vec<u8>,
    },
    /// One sending step: what moved and changed (see `wire::Tick`).
    Tick(Box<Tick>),
    /// The answer to `Up::Ping`, with the player's own clock.
    Pong(u32),
    /// The slow part of the game, as changes to the pieces sent before (see `wire::slow_parts`).
    Full(wire::Slow),
    /// Who is playing, and which Kin each one steers.
    Seats(Vec<Seat>),
    /// The server is going away, and why.
    Bye(String),
    /// The answer to `Up::Status`; the server hangs up after it.
    Status(ServerStatus),
}

/// Reads the protocol of a greeting without understanding the rest of it, so a player of any
/// version gets a polite refusal. `None` if it is not a greeting at all.
pub fn hello_protocol(b: &[u8]) -> Option<u16> {
    let (variant, rest): (u32, _) = postcard::take_from_bytes(b).ok()?;
    if variant != 0 {
        return None;
    }
    postcard::take_from_bytes::<u16>(rest).ok().map(|p| p.0)
}

/// How many kinds of message there are from a server.
const DOWN_KINDS: u32 = 9;
/// Whether these bytes are a kind of message only later servers send. It is passed over.
fn of_later(b: &[u8]) -> bool {
    postcard::take_from_bytes::<u32>(b).is_ok_and(|(kind, _)| kind >= DOWN_KINDS)
}
/// One thing from the `more` of a message.
pub fn find_more(more: &More, what: u16) -> Option<&[u8]> {
    more.iter().find(|m| m.0 == what).map(|m| m.1.as_slice())
}
/// The server's tables for a player whose own have this mark, if they need them.
pub fn tables_for(more: &More) -> More {
    let theirs = find_more(more, MORE_MARK).and_then(|b| b.try_into().ok()).map(u64::from_le_bytes);
    if theirs == Some(crate::sim::pack::mark()) {
        return vec![];
    }
    vec![(MORE_TABLES, crate::sim::pack::pack().to_vec())]
}

/// Encodes one message as a frame, packed with lz4 when that makes it smaller.
pub fn frame<T: Serialize>(msg: &T) -> Vec<u8> {
    let mut out = postcard::to_extend(msg, vec![0u8; 5]).expect("messages always serialise");
    if out.len() - 5 > PACK_OVER {
        let packed = lz4_flex::compress_prepend_size(&out[5..]);
        if packed.len() < out.len() - 5 {
            out.truncate(5);
            out.extend_from_slice(&packed);
            out[4] = 1;
        }
    }
    let n = (out.len() - 4) as u32;
    out[..4].copy_from_slice(&n.to_le_bytes());
    out
}

/// Reads one frame, refusing anything over `max` bytes before allocating for it. A packed frame
/// is only accepted when `packed` is allowed, and may not unpack past `max` either.
pub fn read_frame(r: &mut impl Read, max: usize, packed: bool) -> io::Result<Vec<u8>> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut head = [0u8; 5];
    r.read_exact(&mut head)?;
    let len = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
    if len == 0 || len > max + 1 {
        return Err(bad("frame too large"));
    }
    let mut buf = vec![0u8; len - 1];
    r.read_exact(&mut buf)?;
    match head[4] {
        0 => Ok(buf),
        1 if packed => {
            let size = buf.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
            if size.is_none_or(|s| s > max) {
                return Err(bad("packed frame too large"));
            }
            lz4_flex::decompress_size_prepended(&buf).map_err(|e| bad(&e.to_string()))
        }
        _ => Err(bad("unknown frame")),
    }
}

pub fn write_msg<T: Serialize>(w: &mut impl Write, msg: &T) -> io::Result<()> {
    w.write_all(&frame(msg))
}
pub fn decode<'a, T: Deserialize<'a>>(b: &'a [u8]) -> io::Result<T> {
    postcard::from_bytes(b).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}

/// A player's chosen name if it is a fair one: 1 to `NAME_MAX` letters, digits, spaces and
/// `-_'.`, trimmed. Anything else is refused rather than quietly changed.
pub fn check_name(s: &str) -> Option<String> {
    let n = s.trim();
    let fair = |c: char| c.is_alphanumeric() || " -_'.".contains(c);
    let len = n.chars().count();
    (1..=NAME_MAX).contains(&len).then_some(())?;
    n.chars().all(fair).then(|| n.to_string())
}
/// Any text from the other side, made safe to print in a log: no control characters, short.
pub fn printable(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(40).collect()
}

/// Effects further than this from a player are not sent to them.
pub const HEARING: f32 = 90.0;

/// Whose effect number `i` is, by ranges that may lie in one another: a guest's hurt inside the
/// world's step is theirs, and so are words said to them inside somebody else's command.
pub fn whose(owned: &[(std::ops::Range<usize>, Who)], i: usize) -> Option<Who> {
    if crate::sim::talk::broken("whose") {
        return None;
    }
    owned.iter().filter(|(r, _)| r.contains(&i)).min_by_key(|(r, _)| r.len()).map(|o| o.1)
}

/// How effect `f` reaches player `me`, standing at `at`: not at all, or as they should get it.
/// `owner` is the person whose doing or misfortune it was (`Game::as_person`), `None` for the
/// world's own. Panels, pickups, hit-stops and what is said are for their owner (the world's go to
/// the first Lantern, who in a world of one is everyone); a shake is the owner's, or everyone's when the
/// world shook; words one's own doing prompts ("Too hard") are for them alone; the rest is
/// heard by anyone near. Only one's own blows are `mine`, as in a world of one.
pub fn heard_by(f: &Fx, owner: Option<Who>, me: Who, at: glam::Vec2) -> Option<Fx> {
    let own = owner == Some(me);
    match f {
        Fx::Open(_) | Fx::Got { .. } | Fx::Stop(_) | Fx::Said { .. } | Fx::Answer { .. } => {
            (owner.unwrap_or(Who::Host) == me).then(|| f.clone())
        }
        Fx::Shake(_) => owner.is_none_or(|o| o == me).then(|| f.clone()),
        Fx::Say { .. } if owner.is_some() && !own => None,
        _ if fx_at(f).is_some_and(|p| p.distance(at) >= HEARING) => None,
        Fx::Strike { at, tile, flow, mine } => {
            Some(Fx::Strike { at: *at, tile: *tile, flow: *flow, mine: *mine && own })
        }
        Fx::Break { at, tile, flow, mine } => {
            Some(Fx::Break { at: *at, tile: *tile, flow: *flow, mine: *mine && own })
        }
        _ => Some(f.clone()),
    }
}
/// Where an effect happens, if it happens somewhere.
pub fn fx_at(f: &Fx) -> Option<glam::Vec2> {
    match f {
        Fx::Strike { at, .. }
        | Fx::Break { at, .. }
        | Fx::Placed { at, .. }
        | Fx::Ring { at, .. }
        | Fx::Burst { at, .. }
        | Fx::Number { at, .. }
        | Fx::Say { at, .. }
        | Fx::Scene { at, .. }
        | Fx::Act { at, .. }
        | Fx::Caught { at, .. }
        | Fx::Haul { at, .. }
        | Fx::Sound(_, at) => Some(*at),
        Fx::Passing { who, .. } => Some(who.body.pos),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_and_big_ones_are_packed() {
        let small = Up::Cmd(Cmd::Rally);
        let f = frame(&small);
        assert_eq!(f[4], 0);
        let back: Up = decode(&read_frame(&mut &f[..], MAX_UP, false).unwrap()).unwrap();
        assert!(matches!(back, Up::Cmd(Cmd::Rally)));
        let big = Down::Region { k: (3, -1), bytes: vec![7; 10_000] };
        let f = frame(&big);
        assert_eq!(f[4], 1);
        assert!(f.len() < 1000, "repetitive data packs small");
        let back: Down = decode(&read_frame(&mut &f[..], MAX_DOWN, true).unwrap()).unwrap();
        assert!(matches!(back, Down::Region { k: (3, -1), ref bytes } if bytes.len() == 10_000));
    }

    #[test]
    fn oversized_and_packed_frames_from_players_are_refused() {
        let mut f = (MAX_UP as u32 + 10).to_le_bytes().to_vec();
        f.extend([0; 16]);
        assert!(read_frame(&mut &f[..], MAX_UP, false).is_err());
        let packed = frame(&Down::Region { k: (0, 0), bytes: vec![1; 4000] });
        assert!(read_frame(&mut &packed[..], MAX_UP, false).is_err(), "players may not send packed frames");
        // A packed frame that claims to unpack into gigabytes is refused before unpacking.
        let mut lie = vec![0u8; 4];
        lie.push(1);
        lie.extend(u32::MAX.to_le_bytes());
        lie.extend([0; 8]);
        let n = (lie.len() - 4) as u32;
        lie[..4].copy_from_slice(&n.to_le_bytes());
        assert!(read_frame(&mut &lie[..], MAX_DOWN, true).is_err());
    }

    #[test]
    fn any_version_of_greeting_shows_its_protocol_and_mismatches_read_plainly() {
        // A greeting of another shape, from some other version, still shows its protocol.
        let mut other = vec![0u8, 9, 5];
        other.extend(b"9.0.0");
        other.push(3);
        other.extend(b"Ada");
        assert_eq!(hello_protocol(&other), Some(9));
        let new = Up::Hello {
            protocol: PROTOCOL,
            version: VERSION.into(),
            name: "Ada".into(),
            token: 9,
            more: vec![],
        };
        assert_eq!(hello_protocol(&postcard::to_stdvec(&new).unwrap()), Some(PROTOCOL));
        assert_eq!(hello_protocol(&postcard::to_stdvec(&Up::Bye).unwrap()), None);
        let r = Refusal::Version { server: "9.0.0".into(), protocol: 9 };
        assert_eq!(
            r.to_string(),
            format!("Server is v9.0.0, you have v{VERSION}. Update your game to join.")
        );
        let old = Refusal::Version { server: "0.2.1".into(), protocol: 3 }.to_string();
        assert!(old.ends_with("The server has to be updated first."), "{old}");
    }

    #[test]
    fn names_are_checked() {
        assert_eq!(check_name("  Ada "), Some("Ada".into()));
        assert_eq!(check_name("Jürgen O'Neil-2"), Some("Jürgen O'Neil-2".into()));
        for bad in ["", "   ", "Ada\u{7}", "<b>", &"x".repeat(NAME_MAX + 1)] {
            assert_eq!(check_name(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_status_tells_who_can_join_and_older_sides_read_it_too() {
        let s = ServerStatus { version: "9.0.0".into(), protocol: PROTOCOL + 3, ..Default::default() };
        let f = status_frame(&s);
        let b = read_frame(&mut &f[..], MAX_UP, false).unwrap();
        // A game from before the second part reads the first.
        assert!(matches!(decode::<Down>(&b).unwrap(), Down::Status(t) if t == s));
        let a = Answer::read(&b).unwrap();
        assert_eq!((a.oldest, a.trouble()), (OLDEST, None), "a later server that still speaks ours");
        let far = Answer { oldest: PROTOCOL + 1, ..a };
        assert!(far.trouble().unwrap().contains("Update your game"));
        // A server from before says only what it speaks.
        let old = Down::Status(ServerStatus { version: "0.2.1".into(), protocol: 3, ..Default::default() });
        let a = Answer::read(&postcard::to_stdvec(&old).unwrap()).unwrap();
        assert_eq!(a.oldest, 3);
        assert!(a.trouble().unwrap().contains("server has to be updated"));
        assert!(of_later(&[40, 1, 2]) && !of_later(&postcard::to_stdvec(&old).unwrap()));
    }
}
