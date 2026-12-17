//! Singing is gone from Cavaria: no songs, no singers, no Cantor, in the code or the data.
//!
//! Some names stay only so old saves still load: `serde(rename` lines, `OLD_TITLE`, the protocol
//! note and the ids of old things (`cantor_drowned`, `heartsong`, `choirstone`, the Choir biome).
use std::path::Path;

fn files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).expect("readable") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs" || x == "ron") {
            out.push(p);
        }
    }
}

#[test]
fn nothing_sings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut all = vec![];
    files(&root.join("src"), &mut all);
    files(&root.join("assets/data"), &mut all);
    let words = [
        "song", "songs", "sing", "sings", "singing", "singer", "singers", "sang", "sung", "cantor", "hymn",
        "hymns", "deed", "deeds", "verse", "lyrics",
    ];
    let kept = ["serde(rename", "OLD_TITLE", "songs gone", "not songs", "cantor_drowned"];
    let mut bad = vec![];
    for p in all {
        let text = std::fs::read_to_string(&p).expect("text");
        for (n, line) in text.lines().enumerate() {
            if kept.iter().any(|k| line.contains(k)) {
                continue;
            }
            let low = line.to_lowercase();
            if let Some(w) = low.split(|c: char| !c.is_ascii_alphabetic()).find(|w| words.contains(w)) {
                let at = p.strip_prefix(root).unwrap_or(&p).display();
                bad.push(format!("{at}:{}: {w:?}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(bad.is_empty(), "singing left in:\n{}", bad.join("\n"));
}
