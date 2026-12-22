//! Versioned, compressed, atomic saves: the game, then the regions of band 0, then `Ext` as named
//! fields (RON), so new colony state never breaks a save, then all further ground (`Far`).
use super::colony::Ext;
use super::game::Game;
use super::world::{Far, Parts};
use std::io;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"CAVR";
/// What is written now. 1 was v0.1.0: the same without the last part, `Far`.
const VERSION: u16 = 2;
/// Shown in place of a world that an earlier build saved.
pub const OLD: &str = "This world is from an older version and cannot be opened.";
/// Shown in place of a world whose file is damaged.
pub const DAMAGED: &str = "This world is damaged and cannot be opened.";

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
    let (parts, far) = g.world.parts();
    raw.extend(postcard::to_stdvec(&parts).expect("regions always serialise"));
    let named = ron::to_string(&ext).expect("extras always serialise");
    raw.extend(postcard::to_stdvec(&named).expect("extras always serialise"));
    raw.extend(postcard::to_stdvec(&far).expect("regions always serialise"));
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(lz4_flex::compress_prepend_size(&raw));
    out
}
/// Reads a save. A file from another version, or a damaged one, gives `OLD` or `DAMAGED` and is
/// left alone, so nothing is ever lost by trying.
pub fn decode(b: &[u8]) -> Result<Game, String> {
    if b.len() < 6 || &b[..4] != MAGIC {
        return Err(DAMAGED.into());
    }
    let version = u16::from_le_bytes([b[4], b[5]]);
    if !(1..=VERSION).contains(&version) {
        return Err(OLD.into());
    }
    let raw = lz4_flex::decompress_size_prepended(&b[6..]).map_err(|_| DAMAGED.to_string())?;
    let read = || -> Option<Game> {
        let (mut g, rest): (Game, _) = postcard::take_from_bytes(&raw).ok()?;
        let (parts, rest): (Parts, _) = postcard::take_from_bytes(rest).ok()?;
        let (named, rest): (String, _) = postcard::take_from_bytes(rest).ok()?;
        let far = if version < 2 { Far::default() } else { postcard::from_bytes(rest).ok()? };
        g.world.set_parts(parts, far).ok()?;
        g.ext = ron::from_str(&named).unwrap_or_else(|e| {
            eprintln!("colony extras unreadable, starting them fresh: {e}");
            Ext::default()
        });
        Some(g)
    };
    let mut g = read().ok_or_else(|| DAMAGED.to_string())?;
    // How far the player had fallen is not in the file: they fall from where they are.
    g.player.fall_from = g.player.body.pos.y;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_versions_and_damage_are_refused_plainly() {
        let good = encode(&Game::new(3));
        assert!(decode(&good).is_ok());
        for v in [0u16, 3, VERSION + 1] {
            let mut b = good.clone();
            b[4..6].copy_from_slice(&v.to_le_bytes());
            assert_eq!(decode(&b).err().as_deref(), Some(OLD), "version {v}");
        }
        assert_eq!(decode(b"CAVR\x01\x00garbage").err().as_deref(), Some(DAMAGED));
        assert_eq!(decode(b"nope").err().as_deref(), Some(DAMAGED));
        assert_eq!(decode(&good[..good.len() / 2]).err().as_deref(), Some(DAMAGED));
    }
}
