//! Versioned, compressed, atomic saves.
use super::colony::Ext;
use super::game::Game;
use super::world::Parts;
use std::io;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"CAVR";
/// 1: one fixed 400 x 640 world. 2: endless regions, and `Ext` after the game.
/// 3: `Ext` as named fields (RON), so new colony, clan and nature state never breaks a save.
const VERSION: u16 = 3;

pub fn dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CAVARIA_DATA") {
        return d.into();
    }
    let home =
        PathBuf::from(std::env::var_os(if cfg!(windows) { "APPDATA" } else { "HOME" }).unwrap_or_default());
    if cfg!(target_os = "macos") {
        home.join("Library/Application Support/Cavaria")
    } else if cfg!(windows) {
        home.join("Cavaria")
    } else {
        home.join(".local/share/cavaria")
    }
}
pub fn slot(n: usize) -> PathBuf {
    dir().join(format!("world{n}.cav"))
}

pub fn encode(g: &Game) -> Vec<u8> {
    let mut raw = postcard::to_stdvec(g).expect("game state always serialises");
    let mut ext = g.ext.clone();
    ext.gear = g.kin.iter().map(|k| (k.id, k.gear.clone())).collect();
    raw.extend(postcard::to_stdvec(&g.world.parts()).expect("regions always serialise"));
    let named = ron::to_string(&ext).expect("extras always serialise");
    raw.extend(postcard::to_stdvec(&named).expect("extras always serialise"));
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(lz4_flex::compress_prepend_size(&raw));
    out
}
pub fn decode(b: &[u8]) -> Result<Game, String> {
    if b.len() < 6 || &b[..4] != MAGIC {
        return Err("not a Cavaria save".into());
    }
    let v = u16::from_le_bytes([b[4], b[5]]);
    if v == 0 || v > VERSION {
        return Err(format!("save version {v}, this build reads up to {VERSION}"));
    }
    let raw = lz4_flex::decompress_size_prepended(&b[6..]).map_err(|e| e.to_string())?;
    let (mut g, rest): (Game, _) = postcard::take_from_bytes(&raw).map_err(|e| e.to_string())?;
    if v >= 2 {
        let (parts, rest): (Parts, _) = postcard::take_from_bytes(rest).map_err(|e| e.to_string())?;
        g.world.set_parts(parts)?;
        g.ext = if v >= 3 {
            let (named, _): (String, _) = postcard::take_from_bytes(rest).map_err(|e| e.to_string())?;
            ron::from_str(&named).unwrap_or_else(|e| {
                eprintln!("colony extras unreadable, starting them fresh: {e}");
                Ext::default()
            })
        } else {
            old_ext(rest)
        };
    } else {
        // The first worlds: the seals already rung stay open in the new country too.
        g.world.woken = g.rung.clone();
        g.world.woken.resize(5, false);
    }
    g.refresh();
    g.ext_fit();
    g.keep_world();
    Ok(g)
}
/// Writes to a temporary file first so a crash never damages the old save.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(tmp, path)
}
pub fn load(path: &Path) -> Result<Game, String> {
    decode(&std::fs::read(path).map_err(|e| e.to_string())?)
}

/// The fields `Ext` had while 0.2 grew, oldest last. Each early 0.2 save is read with the first
/// shape that fits all of its bytes; anything unreadable starts fresh rather than losing the world.
#[derive(serde::Deserialize)]
struct ExtOf<C, N> {
    trees: Vec<super::trees::Falling>,
    felled: u32,
    orders: u32,
    raid: Option<super::colony::Raid>,
    next_raid: u32,
    raids: u32,
    snuff: u32,
    camps: u32,
    loot: Vec<(u32, super::db::ItemId, u32)>,
    wanderers: Vec<super::kin::Kin>,
    rally: bool,
    gear: Vec<(u32, super::colony::Gear)>,
    clans: C,
    nature: N,
}
#[derive(serde::Deserialize)]
struct Clans0 {
    met: Vec<u32>,
}
#[derive(serde::Deserialize)]
struct Nature0 {
    fished: u32,
    giants: u32,
    weather: super::nature::Weather,
    line: Option<super::nature::Line>,
}
impl<C, N> ExtOf<C, N> {
    fn into_ext(
        self,
        clans: impl FnOnce(C) -> super::clans::Clans,
        nature: impl FnOnce(N) -> super::nature::Nature,
    ) -> Ext {
        Ext {
            trees: self.trees,
            felled: self.felled,
            orders: self.orders,
            raid: self.raid,
            next_raid: self.next_raid,
            raids: self.raids,
            snuff: self.snuff,
            camps: self.camps,
            loot: self.loot,
            wanderers: self.wanderers,
            rally: self.rally,
            gear: self.gear,
            clans: clans(self.clans),
            nature: nature(self.nature),
            ..Ext::default()
        }
    }
}
#[allow(clippy::needless_pass_by_value)] // used as a `FnOnce(Nature0) -> Nature` converter
fn nature0(n: Nature0) -> super::nature::Nature {
    super::nature::Nature {
        fished: n.fished,
        giants: n.giants,
        weather: n.weather,
        line: n.line,
        ..Default::default()
    }
}
fn whole<'a, T: serde::Deserialize<'a>>(b: &'a [u8]) -> Option<T> {
    match postcard::take_from_bytes::<T>(b) {
        Ok((t, [])) => Some(t),
        _ => None,
    }
}
fn old_ext(b: &[u8]) -> Ext {
    if let Some(e) = whole::<Ext>(b) {
        return e;
    }
    if let Some(e) = whole::<ExtOf<super::clans::Clans, Nature0>>(b) {
        return e.into_ext(|c| c, nature0);
    }
    if let Some(e) = whole::<ExtOf<Clans0, Nature0>>(b) {
        return e.into_ext(|c| super::clans::Clans { met: c.met, ..Default::default() }, nature0);
    }
    eprintln!("colony extras unreadable, starting them fresh");
    Ext::default()
}
