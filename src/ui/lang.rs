//! The languages of the interface. The game thinks and saves in English, and the English text is the
//! key to its translation in `assets/lang/*.ron`. So a language changes nothing in saves or on the
//! wire, and a line nobody has translated yet simply stays English.
//!
//! A whole line is looked up by `Pen` as it is drawn. A line with something in it has named
//! variables and goes through `Lang::fill`, never `format!`: `fill("Renown {level}", ...)`.
//!
//! To add a language: copy `assets/lang/id.ron`, translate the right side, and add it to `FILES`.
use crate::sim::words::many;
use serde::Deserialize;
use std::cell::RefCell;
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

/// How many there are, with English.
pub const COUNT: usize = FILES.len() + 1;

/// One of the languages. The default is English.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Lang(usize);

#[derive(Deserialize)]
struct Table {
    /// What it calls itself.
    name: String,
    /// English to translated, with the same `{variables}` on both sides.
    text: HashMap<String, String>,
    /// Lines the world says with something in them. See `Lang::said`.
    said: HashMap<String, String>,
}

/// A line of the world, cut at its variables.
struct Line {
    key: &'static str,
    /// The text before each variable, and that variable.
    parts: Vec<(&'static str, &'static str)>,
    end: &'static str,
}
impl Line {
    fn of(key: &'static str) -> Line {
        let (mut parts, mut rest) = (vec![], key);
        while let Some((before, after)) = rest.split_once('{') {
            let (name, next) = after.split_once('}').expect("a closed variable");
            parts.push((before, name));
            rest = next;
        }
        Line { key, parts, end: rest }
    }
    /// Whether it has hardly any words of its own.
    fn bare(&self) -> bool {
        let own = self.parts.iter().map(|p| p.0).chain([self.end]);
        own.flat_map(str::chars).filter(|c| c.is_alphabetic()).count() < 6
    }
    /// What stands in its variables, if `s` is this line.
    fn read<'a>(&self, s: &'a str) -> Option<Vec<(&'static str, &'a str)>> {
        let mut rest = s.strip_suffix(self.end)?.strip_prefix(self.parts.first()?.0)?;
        let mut held = vec![];
        for (i, (_, name)) in self.parts.iter().enumerate() {
            let (v, next) = match self.parts.get(i + 1) {
                Some((until, _)) => rest.split_once(until)?,
                None => (rest, ""),
            };
            // A count is a number, and nothing else is.
            let number = v.starts_with(|c: char| c.is_ascii_digit()) && !v.contains(' ');
            if v.is_empty() || is_count(name) && !number {
                return None;
            }
            held.push((*name, v));
            rest = next;
        }
        Some(held)
    }
}

/// The lines of the world, the ones that say most of themselves first.
fn lines() -> &'static [Line] {
    static L: OnceLock<Vec<Line>> = OnceLock::new();
    L.get_or_init(|| {
        let keys: std::collections::BTreeSet<&str> =
            tables().iter().flat_map(|t| t.said.keys().map(String::as_str)).collect();
        let mut all: Vec<Line> = keys.into_iter().map(Line::of).collect();
        let own = |l: &Line| l.end.len() + l.parts.iter().map(|p| p.0.len()).sum::<usize>();
        all.sort_by_key(|l| std::cmp::Reverse(own(l)));
        all
    })
}

/// Names of things as they are called when there are several: "Copper Bars" to "Copper Bar".
fn several() -> &'static HashMap<String, &'static str> {
    static M: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    M.get_or_init(|| {
        let d = crate::sim::db::db();
        let all =
            d.items.iter().map(|i| i.label.as_str()).chain(d.creatures.iter().map(|c| c.label.as_str()));
        all.map(|l| (many(l, 2), l)).filter(|(m, l)| m != l).collect()
    })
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

/// Whether a variable holds what somebody or somewhere is called.
fn is_name(v: &str) -> bool {
    v == "who" || v == "name" || v.ends_with("_name")
}

/// Whether a variable holds a number.
fn is_count(v: &str) -> bool {
    v == "n" || v.starts_with("n_")
}

/// Every letter the languages need, for the font.
pub fn letters() -> impl Iterator<Item = char> {
    tables()
        .iter()
        .flat_map(|t| t.text.values().chain(t.said.values()).chain([&t.name]))
        .flat_map(|s| s.chars())
}

impl Lang {
    pub const ENGLISH: Lang = Lang(0);

    /// Its place among all of them, English first.
    pub fn index(self) -> usize {
        self.0
    }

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
    /// The line in this language with its `{variables}` filled in. What goes in is a word of the
    /// game or a list of them, and is looked up too. Only somebody's name is left alone: call that
    /// variable `name`, `who`, or something that ends in `_name`.
    pub fn fill(self, s: &str, with: &[(&'static str, &dyn Display)]) -> String {
        let word = |(name, v): &(&'static str, &dyn Display)| {
            let v = v.to_string();
            (*name, if is_name(name) { v } else { self.words(&v) })
        };
        put(self.tr(s), &with.iter().map(word).collect::<Vec<_>>())
    }
    /// So many of a thing: "3 Planks".
    pub fn amount(self, label: &str, n: u32) -> String {
        if self == Lang::ENGLISH {
            format!("{n} {}", many(label, n))
        } else {
            format!("{n} {}", self.tr(label))
        }
    }
    /// What the world said, in this language. The simulation, which may run on a server of another
    /// version, says whole English sentences. Those with something in them are known by a closed
    /// list of lines, `said` in the language files. What is not on it stays as it is.
    pub fn said(self, s: &str) -> String {
        thread_local!(static SEEN: RefCell<HashMap<(Lang, String), String>> = RefCell::default());
        if self == Lang::ENGLISH {
            return s.to_string();
        }
        // The same lines are drawn frame after frame.
        let key = (self, s.to_string());
        if let Some(to) = SEEN.with_borrow(|m| m.get(&key).cloned()) {
            return to;
        }
        let to = self.known(s, 0).unwrap_or_else(|| s.to_string());
        SEEN.with_borrow_mut(|m| {
            if m.len() > 2000 {
                m.clear();
            }
            m.insert(key, to.clone());
        });
        to
    }
    fn known(self, s: &str, deep: u8) -> Option<String> {
        let t = self.table()?;
        if let Some(to) = t.text.get(s) {
            return Some(to.clone());
        }
        if let Some(to) = several().get(s).and_then(|one| t.text.get(*one)) {
            return Some(to.clone());
        }
        if deep > 3 || !s.contains(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        let read = |l: &Line| {
            let (to, held) = (t.said.get(l.key)?, l.read(s)?);
            let word = |(name, v): (&'static str, &str)| {
                let to = match name {
                    _ if is_name(name) || is_count(name) => None,
                    "season" => Some(self.season(v)),
                    _ => self.known(v, deep + 1),
                };
                // A line of hardly any words of its own is only sure when all in it is known.
                let sure = to.is_some() || is_name(name) || is_count(name) || !l.bare();
                sure.then(|| (name, to.unwrap_or_else(|| v.to_string())))
            };
            Some(put(to, &held.into_iter().map(word).collect::<Option<Vec<_>>>()?))
        };
        if let Some(to) = lines().iter().find_map(read) {
            return Some(to);
        }
        // "a Hill Hare" is known as "Hill Hare", and "spring" as "Spring".
        let bare = ["a ", "an ", "the ", "some "].iter().find_map(|a| s.strip_prefix(a));
        if let Some(to) = bare.and_then(|b| self.known(b, deep + 1)) {
            return Some(to);
        }
        // Lands on the map: "The green woods".
        if let Some(to) = s.strip_prefix("The ").and_then(|b| self.known(b, deep + 1)) {
            return Some(capital(&to).unwrap_or(to));
        }
        if let Some(to) = capital(s).and_then(|c| self.known(&c, deep + 1)) {
            return Some(self.small(to));
        }
        // "3 Planks", "Wood, Stone and Clay", or a few sentences: when each part is known.
        if let Some((n, what)) = s.split_once(' ')
            && n.bytes().all(|b| b.is_ascii_digit())
        {
            return Some(format!("{n} {}", self.known(what, deep + 1)?));
        }
        for by in [". ", ", ", " and "] {
            if s.contains(by) {
                let stop = if by == ". " { "." } else { "" };
                let n = s.split(by).count();
                let one = |(i, p): (usize, &str)| {
                    let whole = if i + 1 < n { format!("{p}{stop}") } else { p.to_string() };
                    self.known(&whole, deep + 1)
                };
                let all: Option<Vec<String>> = s.split(by).enumerate().map(one).collect();
                if let Some(all) = all {
                    return Some(all.join(if by == ". " { " " } else { ", " }));
                }
            }
        }
        None
    }
    /// The line in one of its meanings, for English words with two: "Gear (worn)" is no cogwheel.
    pub fn tr_in<'a>(self, s: &'a str, meaning: &str) -> &'a str {
        let own = self.table().and_then(|t| t.text.get(&format!("{s} ({meaning})")));
        own.map_or_else(|| self.tr(s), String::as_str)
    }
    /// The name of a season. "Spring" by itself is the thing one jumps from.
    pub fn season(self, s: &str) -> String {
        let big = capital(s);
        let name = big.as_deref().unwrap_or(s);
        let own = self.table().and_then(|t| t.text.get(&format!("{name} (season)")));
        match own {
            Some(to) if big.is_some() => self.small(to.clone()),
            Some(to) => to.clone(),
            None if big.is_none() => {
                let to = self.said(s);
                capital(&to).unwrap_or(to)
            }
            None => self.said(s),
        }
    }
    /// With a small first letter. German writes its nouns with a capital wherever they stand.
    fn small(self, s: String) -> String {
        let mut c = s.chars();
        match c.next() {
            Some(f) if self.code() != "de" => f.to_lowercase().chain(c).collect(),
            _ => s,
        }
    }
    /// A word of the game, or a list of them.
    fn words(self, s: &str) -> String {
        let to = self.tr(s);
        if to == s && s.contains(", ") { self.list(s.split(", ")) } else { to.to_string() }
    }
    /// A list of things of the game, each in this language.
    pub fn list<'a>(self, all: impl IntoIterator<Item = &'a str>) -> String {
        all.into_iter().map(|s| self.tr(s)).collect::<Vec<_>>().join(", ")
    }
}

/// With a large first letter, if it has a small one.
fn capital(s: &str) -> Option<String> {
    let c = s.chars().next().filter(|c| c.is_lowercase())?;
    Some(c.to_uppercase().chain(s.chars().skip(1)).collect())
}
/// Puts the values in their places.
fn put(line: &str, with: &[(&str, String)]) -> String {
    let (mut rest, mut out) = (line, String::new());
    while let Some((before, after)) = rest.split_once('{') {
        out.push_str(before);
        let Some((name, next)) = after.split_once('}') else { break };
        let value = with.iter().find(|(n, _)| *n == name);
        debug_assert!(value.is_some(), "{line:?} has no value for {name}");
        out.extend(value.map(|(_, v)| v.as_str()));
        rest = next;
    }
    out + rest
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
        // One English word, two things.
        assert_eq!((id.tr("Spring"), id.season("Spring").as_str()), ("Pegas", "Musim semi"));
        assert_ne!(id.tr("Gear"), id.tr_in("Gear", "worn"));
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
            for (k, v) in t.text.iter().chain(&t.said) {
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
        // What a word means, said after it, is only in the files.
        let plain = |k: &str| {
            k.trim_end_matches(" (season)")
                .trim_end_matches(" (worn)")
                .trim_end_matches(" (job)")
                .trim_end_matches(" (make)")
                .replace('"', "\\\"")
        };
        for ((code, _), t) in FILES.iter().zip(tables()) {
            let gone: Vec<_> =
                t.text.keys().filter(|k| !all.contains(&format!("\"{}\"", plain(k)))).collect();
            assert!(gone.is_empty(), "lang/{code}.ron has lines the game no longer says: {gone:?}");
            // The world puts its lines together, so each sentence is looked for between its variables.
            let there = |s: &str| all.contains(s.trim_matches([' ', '.', ',']));
            let whole =
                |k: &str| k.replace('}', "{").split('{').step_by(2).flat_map(|p| p.split(". ")).all(there);
            let gone: Vec<_> = t.said.keys().filter(|k| !whole(&k.replace('"', "\\\""))).collect();
            assert!(gone.is_empty(), "lang/{code}.ron has lines the world no longer says: {gone:?}");
        }
    }

    /// A line with words in its variables is read back as itself and not as another one.
    #[test]
    fn what_the_world_says_is_known() {
        let mut wrong = vec![];
        for (l, t) in (1..COUNT).map(Lang).zip(tables()) {
            for (k, to) in &t.said {
                let vars = Line::of(k).parts;
                let with: Vec<(&str, String)> = vars
                    .iter()
                    .enumerate()
                    .map(|(i, (_, v))| {
                        let word = ["Wood", "Stone", "Clay", "Coal"][i % 4];
                        let v = *v;
                        (v, if is_count(v) { format!("{}", i + 2) } else { word.to_string() })
                    })
                    .collect();
                let word = |(v, s): &(&'static str, String)| {
                    (*v, if is_name(v) { s.clone() } else { l.tr(s).to_string() })
                };
                let with: Vec<(&'static str, String)> =
                    vars.iter().map(|p| p.1).zip(with).map(|(v, w)| (v, w.1)).collect();
                let want = put(to, &with.iter().map(word).collect::<Vec<_>>());
                let got = l.said(&put(k, &with));
                if got != want {
                    wrong.push(format!("{}: {k:?} is read as {got:?}, not {want:?}", l.code()));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn the_fonts_have_every_letter() {
        let fonts = crate::gfx::atlas::faces();
        let drawn = |c: char| fonts.iter().any(|f| f.lookup_glyph_index(c) != 0);
        let gone: String = letters().filter(|c| *c != ' ' && !drawn(*c)).collect();
        assert!(gone.is_empty(), "no font draws {gone:?}");
    }
}
