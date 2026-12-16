//! Versioned, compressed, atomic saves.
use super::game::Game;
use std::io;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"CAVR";
const VERSION: u16 = 1;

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
    let raw = postcard::to_stdvec(g).expect("game state always serialises");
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
    if v != VERSION {
        return Err(format!("save version {v}, this build reads {VERSION}"));
    }
    let raw = lz4_flex::decompress_size_prepended(&b[6..]).map_err(|e| e.to_string())?;
    let mut g: Game = postcard::from_bytes(&raw).map_err(|e| e.to_string())?;
    g.refresh();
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
