//! Versioned, compressed, atomic saves.
use super::colony::Ext;
use super::game::Game;
use super::world::Parts;
use std::io;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"CAVR";
/// 1: one fixed 400 x 640 world. 2: endless regions, and `Ext` after the game.
const VERSION: u16 = 2;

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
    raw.extend(postcard::to_stdvec(&ext).expect("extras always serialise"));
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
        let (ext, _): (Ext, _) = postcard::take_from_bytes(rest).map_err(|e| e.to_string())?;
        g.world.set_parts(parts)?;
        g.ext = ext;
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
