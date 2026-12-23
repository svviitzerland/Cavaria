//! Versioned, compressed, atomic saves: the game, then the regions of band 0, then `Ext` as named
//! fields (RON), so new colony state never breaks a save, then all further ground (`Far`), then
//! the number of the generator that ground leans on.
use super::colony::Ext;
use super::game::Game;
use super::world::{Far, Parts};
use super::worldgen::GENERATOR;
use std::io;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"CAVR";
/// What is written now. 1 was v0.1.0: the same up to `Ext`.
const VERSION: u16 = 2;
/// Shown in place of a world that a later build saved.
pub const NEWER: &str = "Saved by a newer version. Update Cavaria to open it.";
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
    raw.extend(postcard::to_stdvec(&g.world.generator).expect("a number always serialises"));
    let mut out = MAGIC.to_vec();
    out.extend(VERSION.to_le_bytes());
    out.extend(lz4_flex::compress_prepend_size(&raw));
    out
}
/// Reads a save. A file from a later version, or a damaged one, gives `NEWER` or `DAMAGED` and is
/// left alone, so nothing is ever lost by trying.
pub fn decode(b: &[u8]) -> Result<Game, String> {
    if b.len() < 6 || &b[..4] != MAGIC {
        return Err(DAMAGED.into());
    }
    let version = u16::from_le_bytes([b[4], b[5]]);
    if version == 0 || version > VERSION {
        // No build ever wrote a 0.
        return Err(if version == 0 { DAMAGED } else { NEWER }.into());
    }
    let raw = lz4_flex::decompress_size_prepended(&b[6..]).map_err(|_| DAMAGED.to_string())?;
    let read = || -> Option<(Game, Parts, Far, String, u16)> {
        let (g, rest): (Game, _) = postcard::take_from_bytes(&raw).ok()?;
        let (parts, rest): (Parts, _) = postcard::take_from_bytes(rest).ok()?;
        let (named, rest): (String, _) = postcard::take_from_bytes(rest).ok()?;
        if version < 2 {
            // Its own ground is known by its layers. What it meets from here on is new.
            return Some((g, parts, Far::default(), named, GENERATOR));
        }
        let (far, rest): (Far, _) = postcard::take_from_bytes(rest).ok()?;
        // Development builds wrote no number for a day: that was the first generator.
        let made = if rest.is_empty() { 1 } else { postcard::from_bytes(rest).ok()? };
        Some((g, parts, far, named, made))
    };
    let (mut g, parts, far, named, made) = read().ok_or_else(|| DAMAGED.to_string())?;
    if made > GENERATOR {
        // Its far land would come back wrong.
        return Err(NEWER.into());
    }
    g.world.generator = made;
    g.world.set_parts(parts, far).map_err(|_| DAMAGED.to_string())?;
    g.ext = match ron::from_str(&named) {
        Ok(ext) => ext,
        // A list of choices has grown since: a later build wrote this. Without its extras a colony
        // would lose its tools, packs and renown, and the next save would make that final.
        Err(e) if matches!(e.code, ron::Error::NoSuchEnumVariant { .. }) => return Err(NEWER.into()),
        Err(e) => {
            eprintln!("colony extras unreadable, starting them fresh: {e}");
            Ext::default()
        }
    };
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
/// The same for what is as good as a key, like the tokens that say who somebody is: nobody else on
/// the machine may read it.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}
pub fn load(path: &Path) -> Result<Game, String> {
    decode(&std::fs::read(path).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_versions_and_damage_are_refused_plainly() {
        let good = encode(&Game::new(3));
        assert!(decode(&good).is_ok());
        for (v, says) in [(0, DAMAGED), (VERSION + 1, NEWER), (900, NEWER)] {
            let mut b = good.clone();
            b[4..6].copy_from_slice(&u16::to_le_bytes(v));
            assert_eq!(decode(&b).err().as_deref(), Some(says), "version {v}");
        }
        assert_eq!(decode(b"CAVR\x01\x00garbage").err().as_deref(), Some(DAMAGED));
        assert_eq!(decode(b"nope").err().as_deref(), Some(DAMAGED));
        assert_eq!(decode(&good[..good.len() / 2]).err().as_deref(), Some(DAMAGED));
    }

    /// Extras are read by name, so a later build can add to them. A new name in a list of choices is
    /// the one thing that cannot be read here, and must not cost the colony all the others.
    #[test]
    fn a_choice_from_a_later_build_is_refused_and_not_lost() {
        let mut g = Game::new(3);
        g.ext.life.ask = Some(crate::sim::asks::Ask::default());
        // The extras as they stand in the file, and what comes before and after them.
        let raw = lz4_flex::decompress_size_prepended(&encode(&g)[6..]).expect("unpacks");
        let (_, rest): (Game, _) = postcard::take_from_bytes(&raw).expect("the game comes first");
        let (_, rest): (Parts, _) = postcard::take_from_bytes(rest).expect("then its ground");
        let (named, after): (String, _) = postcard::take_from_bytes(rest).expect("then the extras");
        let ask = named.find("ask:Some(").expect("somebody asks");
        let at = ask + named[ask..].find("want:").expect("an ask wants something") + 5;
        let end = at + named[at..].find([',', '(', ')']).expect("and something follows");
        let later = format!("{}Moonlight{}", &named[..at], &named[end..]);
        let new = postcard::to_stdvec(&later).expect("text serialises");
        let mut b = [MAGIC.as_slice(), &VERSION.to_le_bytes()].concat();
        let before = &raw[..raw.len() - rest.len()];
        b.extend(lz4_flex::compress_prepend_size(&[before, &new, after].concat()));
        assert_eq!(decode(&b).err().as_deref(), Some(NEWER));
    }

    #[test]
    fn a_world_keeps_the_generator_it_was_made_with() {
        let mut g = Game::new(3);
        assert_eq!(g.world.generator, GENERATOR);
        assert_eq!(decode(&encode(&g)).expect("opens").world.generator, GENERATOR);
        // One this build does not know: its far land cannot be made again here.
        g.world.generator = GENERATOR + 1;
        assert_eq!(g.world.plan().generator, GENERATOR + 1);
        assert_eq!(decode(&encode(&g)).err().as_deref(), Some(NEWER));
        // Any it does know stays what it was.
        g.world.generator = GENERATOR - 1;
        assert_eq!(decode(&encode(&g)).expect("opens").world.generator, GENERATOR - 1);
    }
}
