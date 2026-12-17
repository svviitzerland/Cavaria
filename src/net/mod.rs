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
pub mod remote;

use crate::sim::game::{Cmd, Drop, Fx, Game};
use crate::sim::inv::Stores;
use crate::sim::kin::Kin;
use crate::sim::mobs::{Mob, Shot};
use crate::sim::player::{Input, Player};
use crate::sim::world::Chunk;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

/// This game's version, as servers and players tell each other.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Bumped whenever a message changes shape. Both sides must agree exactly.
pub const PROTOCOL: u16 = 1;
/// The customary port for a Cavaria server.
pub const PORT: u16 = 7777;
/// Largest frame a player may send.
pub const MAX_UP: usize = 64 * 1024;
/// Largest frame a server may send (a whole world on joining), packed or unpacked.
pub const MAX_DOWN: usize = 64 << 20;
/// Longest name a player may give.
pub const NAME_MAX: usize = 24;
/// The moving world is sent every this many ticks (20 times a second).
pub const STATE_EVERY: u64 = 3;
/// Everything else (Stores, songs, deeds, clans, weather) is sent every this many ticks.
pub const FULL_EVERY: u64 = 60;
/// Frames larger than this are compressed.
const PACK_OVER: usize = 512;

/// From a player to the server. `Hello` stays first, and `protocol` its first field, in every
/// version, so any server can read the version of any player and refuse a mismatch politely.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Up {
    /// The first message on a connection that means to play.
    Hello {
        protocol: u16,
        version: String,
        name: String,
    },
    /// Controls for the coming tick, and which hotbar slot is held.
    Input {
        input: Input,
        sel: u8,
    },
    Cmd(Cmd),
    Bye,
    /// Instead of `Hello`: asks how the server is doing, without joining (for server lists).
    Status {
        protocol: u16,
    },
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
    /// The world has ended.
    Ended,
    Other(String),
}
impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::Version { server, protocol } => write!(
                f,
                "The server runs Cavaria {server} (protocol {protocol}); you have {} (protocol {PROTOCOL}).",
                env!("CARGO_PKG_VERSION")
            ),
            Refusal::Full => write!(f, "The server is full."),
            Refusal::NameTaken => write!(f, "Someone with that name is already playing."),
            Refusal::BadName => write!(f, "Names use letters, digits and spaces, up to {NAME_MAX}."),
            Refusal::Ended => write!(f, "This world has ended."),
            Refusal::Other(s) => write!(f, "{s}"),
        }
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

/// From the server to a player.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Down {
    /// Accepted: who you are and the whole world as a save, seen from your Kin.
    Welcome {
        peer: u32,
        save: Vec<u8>,
    },
    Refused(Refusal),
    /// A region of ground, folded, before you get near it.
    Region {
        r: i32,
        bytes: Vec<u8>,
    },
    /// Ground that changed.
    Chunks(Vec<Chunk>),
    /// Everything that moves.
    State(Box<State>),
    /// The rest of the game, as postcard plus the named extras (see `full_bytes`).
    Full(Vec<u8>),
    /// Effects to see and hear, in order.
    Fx(Vec<Fx>),
    /// The server is going away, and why.
    Bye(String),
    /// The answer to `Up::Status`; the server hangs up after it.
    Status(ServerStatus),
}

/// The moving part of the world, as one player sees it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub tick: u64,
    pub time: f32,
    pub day: u32,
    pub stir: f32,
    pub player: Player,
    pub kin: Vec<Kin>,
    pub mobs: Vec<Mob>,
    pub drops: Vec<Drop>,
    pub shots: Vec<Shot>,
    pub stores: Stores,
}
impl State {
    pub fn of(g: &Game) -> Self {
        State {
            tick: g.tick,
            time: g.time,
            day: g.day,
            stir: g.stir,
            player: g.player.clone(),
            kin: g.kin.clone(),
            mobs: g.mobs.clone(),
            drops: g.drops.clone(),
            shots: g.shots.clone(),
            stores: g.stores.clone(),
        }
    }
}

/// The game without its ground, in the same shape a save uses: postcard, then `Ext` as RON.
pub fn full_bytes(g: &Game) -> Vec<u8> {
    let mut raw = postcard::to_stdvec(g).expect("game state always serialises");
    let mut ext = g.ext.clone();
    ext.gear = g.kin.iter().map(|k| (k.id, k.gear.clone())).collect();
    let named = ron::to_string(&ext).expect("extras always serialise");
    raw.extend(postcard::to_stdvec(&named).expect("extras always serialise"));
    raw
}

/// Encodes one message as a frame.
pub fn frame<T: Serialize>(msg: &T) -> Vec<u8> {
    let body = postcard::to_stdvec(msg).expect("messages always serialise");
    let (flag, body) =
        if body.len() > PACK_OVER { (1u8, lz4_flex::compress_prepend_size(&body)) } else { (0u8, body) };
    let mut out = Vec::with_capacity(body.len() + 5);
    out.extend(((body.len() + 1) as u32).to_le_bytes());
    out.push(flag);
    out.extend(body);
    out
}

/// Reads one frame, refusing anything over `max` bytes before allocating for it. A packed frame
/// is only accepted when `packed` is allowed, and may not unpack past `max` either.
pub fn read_frame(r: &mut impl Read, max: usize, packed: bool) -> io::Result<Vec<u8>> {
    let bad = |m: &str| io::Error::new(io::ErrorKind::InvalidData, m.to_string());
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    if len == 0 || len > max + 1 {
        return Err(bad("frame too large"));
    }
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf)?;
    match buf[0] {
        0 => {
            buf.remove(0);
            Ok(buf)
        }
        1 if packed => {
            let body = &buf[1..];
            let size = body.get(..4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
            if size.is_none_or(|s| s > max) {
                return Err(bad("packed frame too large"));
            }
            lz4_flex::decompress_size_prepended(body).map_err(|e| bad(&e.to_string()))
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

/// Is this effect only for the person who caused it, rather than everyone nearby?
pub fn personal(f: &Fx) -> bool {
    matches!(f, Fx::Open(_) | Fx::Got { .. } | Fx::Stop(_) | Fx::Shake(_))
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
        | Fx::Sound(_, at) => Some(*at),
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
        let big = Down::Region { r: 3, bytes: vec![7; 10_000] };
        let f = frame(&big);
        assert_eq!(f[4], 1);
        assert!(f.len() < 1000, "repetitive data packs small");
        let back: Down = decode(&read_frame(&mut &f[..], MAX_DOWN, true).unwrap()).unwrap();
        assert!(matches!(back, Down::Region { r: 3, ref bytes } if bytes.len() == 10_000));
    }

    #[test]
    fn oversized_and_packed_frames_from_players_are_refused() {
        let mut f = (MAX_UP as u32 + 10).to_le_bytes().to_vec();
        f.extend([0; 16]);
        assert!(read_frame(&mut &f[..], MAX_UP, false).is_err());
        let packed = frame(&Down::Region { r: 0, bytes: vec![1; 4000] });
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
    fn names_are_checked() {
        assert_eq!(check_name("  Ada "), Some("Ada".into()));
        assert_eq!(check_name("Jürgen O'Neil-2"), Some("Jürgen O'Neil-2".into()));
        for bad in ["", "   ", "Ada\u{7}", "<b>", &"x".repeat(NAME_MAX + 1)] {
            assert_eq!(check_name(bad), None, "{bad:?}");
        }
    }
}
