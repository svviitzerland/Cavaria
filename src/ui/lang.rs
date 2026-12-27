//! The languages of the interface. The game thinks and saves in English, and the English text is the
//! key to its translation in `assets/lang/*.ron`. So a language changes nothing in saves or on the
//! wire, and a line nobody has translated yet simply stays English.
//!
//! A whole line is looked up by `Pen` as it is drawn. A line with something in it has named
//! variables and goes through `Lang::fill`, never `format!`: `fill("Renown {level}", ...)`.
//!
//! To add a language: copy `assets/lang/id.ron`, translate the right side, and add it to `FILES`.
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

/// Its code, as kept in the settings, and its file. English needs none.
const FILES: &[(&str, &str)] = &[
    ("id", include_str!("../../assets/lang/id.ron")),
    ("ru", include_str!("../../assets/lang/ru.ron")),
    ("es", include_str!("../../assets/lang/es.ron")),
    ("pt", include_str!("../../assets/lang/pt.ron")),
    ("de", include_str!("../../assets/lang/de.ron")),
    ("fr", include_str!("../../assets/lang/fr.ron")),
];

/// One of the languages. The default is English.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Lang(usize);

#[derive(Deserialize)]
struct Table {
    /// What it calls itself.
    name: String,
    /// English to translated, with the same `{variables}` on both sides.
    text: HashMap<String, String>,
}

fn tables() -> &'static [Table] {
    static T: OnceLock<Vec<Table>> = OnceLock::new();
    T.get_or_init(|| {
        let read = |(code, src): &(&str, &str)| {
            ron::from_str(src).unwrap_or_else(|e| panic!("lang/{code}.ron: {e}"))
        };
        FILES.iter().map(read).collect()
    })
}

/// Every letter the languages need, for the font.
pub fn letters() -> impl Iterator<Item = char> {
    tables().iter().flat_map(|t| t.text.values().chain([&t.name])).flat_map(|s| s.chars())
}

impl Lang {
    pub const ENGLISH: Lang = Lang(0);

    /// The language with this code. One this version does not know is English.
    pub fn of(code: &str) -> Lang {
        Lang(FILES.iter().position(|(c, _)| *c == code).map_or(0, |i| i + 1))
    }
    pub fn code(self) -> &'static str {
        self.0.checked_sub(1).map_or("en", |i| FILES[i].0)
    }
    pub fn name(self) -> &'static str {
        self.table().map_or("English", |t| t.name.as_str())
    }
    pub fn next(self) -> Lang {
        Lang((self.0 + 1) % (FILES.len() + 1))
    }
    fn table(self) -> Option<&'static Table> {
        tables().get(self.0.checked_sub(1)?)
    }

    /// The line in this language, or as it is.
    pub fn tr(self, s: &str) -> &str {
        self.table().and_then(|t| t.text.get(s)).map_or(s, String::as_str)
    }
    /// The line in this language with its `{variables}` filled in. What goes in is taken as it is:
    /// a name stays a name, and a word of the game goes through `tr` first.
    pub fn fill(self, s: &str, with: &[(&str, &dyn Display)]) -> String {
        let mut rest = self.tr(s);
        let mut out = String::new();
        while let Some((before, after)) = rest.split_once('{') {
            out.push_str(before);
            let Some((name, next)) = after.split_once('}') else { break };
            let value = with.iter().find(|(n, _)| *n == name);
            debug_assert!(value.is_some(), "{s:?} has no value for {name}");
            out.extend(value.map(|(_, v)| v.to_string()));
            rest = next;
        }
        out + rest
    }
    /// A list of things of the game, each in this language.
    pub fn list<'a>(self, all: impl IntoIterator<Item = &'a str>) -> String {
        all.into_iter().map(|s| self.tr(s)).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn lines_are_looked_up_and_filled() {
        let id = Lang::of("id");
        assert_eq!(id.tr("Settings"), "Pengaturan");
        assert_eq!(id.fill("Renown {level}", &[("level", &12)]), "Reputasi 12");
        assert_eq!(Lang::ENGLISH.fill("Renown {level}", &[("level", &12)]), "Renown 12");
        // Somebody called Wood is still Wood, and braces in a name are only letters.
        assert_eq!(id.fill("Talk to {name}", &[("name", &"Wood")]), "Bicara dengan Wood");
        assert_eq!(id.fill("Talk to {name}", &[("name", &"{name}")]), "Bicara dengan {name}");
        assert_eq!(id.list(["Wood", "Stone"]), "Kayu, Batu");
        assert_eq!(id.tr("Nobody translated this."), "Nobody translated this.");
    }

    #[test]
    fn an_unknown_language_is_english() {
        assert_eq!(Lang::of("xx"), Lang::ENGLISH);
        assert_eq!(Lang::of("en"), Lang::ENGLISH);
        let all = std::iter::successors(Some(Lang::ENGLISH), |l| Some(l.next()));
        for l in all.take(FILES.len() + 1) {
            assert_eq!(Lang::of(l.code()), l);
        }
    }

    #[test]
    fn every_line_keeps_its_variables() {
        let vars = |s: &str| -> BTreeSet<String> {
            s.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|(n, _)| n.to_string()).collect()
        };
        for ((code, _), t) in FILES.iter().zip(tables()) {
            for (k, v) in &t.text {
                assert_eq!(vars(k), vars(v), "lang/{code}.ron: {k:?}");
                assert!(!v.trim().is_empty(), "lang/{code}.ron: {k:?} is empty");
            }
        }
    }

    /// An English line that was changed in the game would lose its translation without a word.
    #[test]
    fn every_line_is_still_in_the_game() {
        fn read(dir: &std::path::Path, all: &mut String) {
            for e in std::fs::read_dir(dir).expect("a folder").flatten() {
                let p = e.path();
                if p.is_dir() {
                    read(&p, all);
                } else if p.extension().is_some_and(|x| x == "rs" || x == "ron") && !p.ends_with("lang.rs") {
                    all.push_str(&std::fs::read_to_string(&p).expect("text"));
                }
            }
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut all = String::new();
        read(&root.join("src"), &mut all);
        read(&root.join("assets/data"), &mut all);
        for ((code, _), t) in FILES.iter().zip(tables()) {
            let gone: Vec<_> = t.text.keys().filter(|k| !all.contains(&format!("\"{k}\""))).collect();
            assert!(gone.is_empty(), "lang/{code}.ron has lines the game no longer says: {gone:?}");
        }
    }

    #[test]
    fn the_fonts_have_every_letter() {
        let fonts = crate::gfx::atlas::faces();
        let drawn = |c: char| fonts.iter().any(|f| f.lookup_glyph_index(c) != 0);
        let gone: String = letters().filter(|c| *c != ' ' && !drawn(*c)).collect();
        assert!(gone.is_empty(), "no font draws {gone:?}");
    }
}
