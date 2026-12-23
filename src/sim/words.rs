//! Commands somebody types after a slash: the table (`assets/data/commands.ron`), the reader, and
//! what fits next. The line on the screen, the world and the server's console all ask the same
//! reader, so what is offered while one types is what is understood when it is sent.
//!
//! A line is `/word what how-many who`. Names are typed as people see them, in any case, and their
//! beginning is enough while only one thing fits: the longest name that fits is taken, then a
//! number, then a player. What the commands do is in `orders.rs`.
use super::db::{Ai, ItemId, Station, db, item_def};
use super::game::Game;
use super::kin::Role;
use super::season::Season;
use super::tales::short;
use serde::Deserialize;
use std::sync::OnceLock;

/// What a command takes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Item,
    /// An item that can be made, by hand or by the Kin.
    Made,
    Count,
    /// How far, for a place that is a direction.
    Far,
    Player,
    Kin,
    Work,
    Season,
    Weather,
    Hour,
    Place,
    Creature,
    Command,
    /// Anybody's name, playing or not.
    Name,
    Switch,
    /// The rest of the line.
    Words,
}
/// Who may use a command.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum May {
    Anyone,
    Keeper,
    Server,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Hour {
    Dawn,
    Noon,
    Dusk,
    Night,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Sky {
    Clear,
    Rain,
    Snow,
    Storm,
    Fog,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Spot {
    Home,
    Surface,
    East,
    West,
    Down,
    /// By a player, as `Game::someones` counts them.
    By(usize),
}

/// One command.
#[derive(Clone, Debug, Deserialize)]
pub struct Row {
    pub word: String,
    /// Other words for the same.
    #[serde(default)]
    pub also: Vec<String>,
    #[serde(default)]
    pub needs: Vec<Kind>,
    /// What may be left out. It comes after what is needed.
    #[serde(default)]
    pub can: Vec<Kind>,
    pub who: May,
    pub help: String,
    pub say: String,
}
impl Row {
    fn slots(&self) -> Vec<Kind> {
        self.needs.iter().chain(&self.can).copied().collect()
    }
    /// How it is typed: "/give what [how many] [who]".
    pub fn usage(&self) -> String {
        let needs = self.needs.iter().map(|k| format!(" {}", k.grey()));
        let can = self.can.iter().map(|k| format!(" [{}]", k.grey()));
        format!("/{}{}", self.word, needs.chain(can).collect::<String>())
    }
}
/// One thing with a name of its own: what it is, the name, what it does.
type Known<T> = Vec<(T, String, String)>;
#[derive(Debug, Deserialize)]
pub struct Table {
    pub rows: Vec<Row>,
    hours: Known<Hour>,
    skies: Known<Sky>,
    places: Known<Spot>,
    same: Vec<String>,
}
pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        ron::from_str(include_str!("../../assets/data/commands.ron"))
            .unwrap_or_else(|e| panic!("commands.ron: {e}"))
    })
}

impl Kind {
    /// The grey word behind the caret, for what comes next.
    pub fn grey(self) -> &'static str {
        match self {
            Kind::Item | Kind::Made => "what",
            Kind::Count => "how many",
            Kind::Far => "how far",
            Kind::Player | Kind::Name => "who",
            Kind::Kin => "which Kin",
            Kind::Work => "what work",
            Kind::Season => "which season",
            Kind::Weather => "what weather",
            Kind::Hour => "what hour",
            Kind::Place => "where",
            Kind::Creature => "what creature",
            Kind::Command => "command",
            Kind::Switch => "on or off",
            Kind::Words => "your words",
        }
    }
    /// What is said when nothing has the name that was typed.
    fn nothing(self) -> &'static str {
        match self {
            Kind::Made => "Nothing you can make is",
            Kind::Player | Kind::Name => "Nobody here is",
            Kind::Kin => "No Kin is",
            Kind::Work => "No work is",
            Kind::Season => "No season is",
            Kind::Weather => "No weather is",
            Kind::Hour => "No hour is",
            Kind::Place => "No place is",
            Kind::Creature => "No creature is",
            Kind::Command => "No command is",
            _ => "No item is",
        }
    }
}

/// Something typed and understood.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Item(ItemId),
    /// By its item: the recipe is chosen by what is at hand.
    Made(ItemId),
    Count(u32),
    /// A player, as `Game::someones` counts them.
    Player(usize),
    Kin(u32),
    Work(Role),
    Season(Season),
    Weather(Sky),
    Hour(Hour),
    Place(Spot),
    Creature(u16),
    Command(usize),
    Switch(bool),
    Words(String),
}
/// A whole line, understood.
#[derive(Clone, Debug)]
pub struct Read {
    pub row: &'static Row,
    pub args: Vec<Arg>,
}
impl Read {
    pub fn count(&self) -> Option<u32> {
        self.args.iter().find_map(|a| if let Arg::Count(n) = a { Some(*n) } else { None })
    }
    pub fn player(&self) -> Option<usize> {
        self.args.iter().find_map(|a| if let Arg::Player(i) = a { Some(*i) } else { None })
    }
    pub fn words(&self) -> &str {
        self.args
            .iter()
            .find_map(|a| if let Arg::Words(s) = a { Some(s.as_str()) } else { None })
            .unwrap_or("")
    }
}

/// Who types: somebody who plays (named as `Game::persons` does), or the server's own console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    One(Option<usize>),
    Server,
}

/// What the line on the screen shows while somebody types.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Help {
    /// Everything that fits where the typing is, the best first.
    pub list: Vec<Fit>,
    /// What comes next, in grey behind the caret. Empty when nothing does.
    pub next: &'static str,
    /// What is wrong with the line so far, if anything is.
    pub wrong: Option<String>,
}
/// One thing that fits.
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    /// As people see it: "/give", "Copper Pick".
    pub name: String,
    /// One short line of what it does.
    pub what: String,
    /// Things show their picture.
    pub icon: Option<ItemId>,
    /// The whole line once this is taken.
    pub line: String,
}

/// A name that can be typed.
struct Named {
    name: String,
    /// Its words in small letters, and those of its plural.
    words: Vec<String>,
    many: Vec<String>,
    arg: Arg,
    what: String,
    icon: Option<ItemId>,
}
impl Named {
    fn new(name: impl Into<String>, what: impl Into<String>, arg: Arg) -> Named {
        let name = name.into();
        Named { words: fold(&name), many: vec![], name, arg, what: what.into(), icon: None }
    }
    /// How well typed words fit: 0 the whole name, 1 a beginning of each word of it, 2 of its first
    /// words, 3 of some of them in order. `None` when they do not.
    fn fit(&self, typed: &[String]) -> Option<u8> {
        let one = fits(typed, &self.words);
        if self.many.is_empty() { one } else { one.into_iter().chain(fits(typed, &self.many)).min() }
    }
}
/// Words in small letters without marks: "Miner's Statue" is typed `miners statue` as well.
fn fold(s: &str) -> Vec<String> {
    s.split(|c: char| c.is_whitespace() || c == '-')
        .map(|w| {
            w.chars().filter(|c| c.is_alphanumeric() || *c == '?').flat_map(char::to_lowercase).collect()
        })
        .filter(|w: &String| !w.is_empty())
        .collect()
}
fn fits(typed: &[String], name: &[String]) -> Option<u8> {
    if typed == name {
        return Some(0);
    }
    let begins = |t: &[String], n: &[String]| t.iter().zip(n).all(|(t, n)| n.starts_with(t.as_str()));
    if typed.len() <= name.len() && begins(typed, name) {
        return Some(if typed.len() == name.len() { 1 } else { 2 });
    }
    let mut left = name.iter();
    typed.iter().all(|t| left.any(|n| n.starts_with(t.as_str()))).then_some(3)
}
/// More than one of something: "10 Torches", "10 Copper Ore", "2 Knots of Kin".
pub fn many(name: &str, n: u32) -> String {
    if n == 1 {
        return name.into();
    }
    let end = [" of ", " on "].iter().find_map(|k| name.find(k)).unwrap_or(name.len());
    let (head, tail) = name.split_at(end);
    let last = head.rsplit(' ').next().unwrap_or(head);
    if last.ends_with('s') || last == "Kin" || table().same.iter().any(|s| s == last) {
        return name.into();
    }
    let cut = |k: usize, end: &str| format!("{}{end}{tail}", &head[..head.len() - k]);
    let vowel = |c: Option<char>| c.is_some_and(|c| "aeiou".contains(c));
    if last.ends_with("lf") {
        cut(1, "ves")
    } else if last.ends_with('y') && !vowel(last.chars().rev().nth(1)) {
        cut(1, "ies")
    } else if ["ch", "sh", "x", "z"].iter().any(|e| last.ends_with(e)) {
        cut(0, "es")
    } else {
        cut(0, "s")
    }
}
/// "A", "A and B", "A, B and C".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [a] => a.clone(),
        [a @ .., b] => format!("{} and {b}", a.join(", ")),
    }
}

/// How many letters lie between two words, a swap of neighbours counting as one.
fn apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let same = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + same);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            row.push(d);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}
/// The name closest to words that fit none, and how many of the words were meant for it.
fn nearest<'a>(names: &'a [Named], typed: &[&str]) -> Option<(&'a Named, usize)> {
    let mut best: Option<(usize, usize, &Named)> = None;
    for k in 1..=typed.len().min(LONGEST) {
        let words = fold(&typed[..k].join(" "));
        let said = words.join(" ");
        let long = said.chars().count();
        for n in names {
            let d = apart(&said, &n.words.join(" "));
            let head = n.words.get(..words.len()).map_or(d, |h| apart(&said, &h.join(" ")));
            let d = d.min(head);
            // Every third letter may be wrong, and always one, if any of it is right.
            if d <= (long / 3).max(1) && d < long && best.is_none_or(|b| d < b.0 || d == b.0 && k > b.1) {
                best = Some((d, k, n));
            }
        }
    }
    best.map(|b| (b.2, b.1))
}

/// Most words in any name.
const LONGEST: usize = 6;
/// How many names a question lists.
const NAMED: usize = 3;

/// Somebody who plays, as they are typed.
#[derive(Clone, Debug)]
pub struct Someone {
    pub name: String,
    /// Whose turn it is, or who sits at this screen.
    pub me: bool,
    /// As the server numbers them; none for the first Lantern. Only known on the server.
    pub peer: Option<u32>,
}

/// How reading one thing went.
enum Took {
    /// Understood, with so many words.
    One(Arg, usize),
    /// These names all fit.
    Several(Vec<String>),
    Nothing,
}
/// How far a line can be read.
struct Walk<'a> {
    /// The words of the line, and where each begins.
    words: Vec<(usize, &'a str)>,
    row: Option<&'static Row>,
    args: Vec<Arg>,
    /// What the row takes, how much of that is dealt with, and which was read last.
    slots: Vec<Kind>,
    slot: usize,
    last: Option<Kind>,
    /// The word where the last thing begins.
    from: usize,
    stop: Stop,
}
enum Stop {
    /// All of it is understood.
    End,
    /// These all fit.
    Several(Vec<String>),
    Wrong(String),
}

impl Game {
    /// Everybody who plays in this world: from the server's list, from what it told this copy, or
    /// just the one person of a world of one.
    pub fn someones(&self) -> Vec<Someone> {
        let voices = &self.ext.talk.voices;
        if !voices.is_empty() {
            let me = |peer: Option<u32>| peer == self.ext.acting;
            return voices
                .iter()
                .map(|v| Someone { name: v.name.clone(), me: me(v.peer), peer: v.peer })
                .collect();
        }
        let mine = self.ext.me.as_ref().map(|m| m.id);
        if !self.ext.seats.is_empty() {
            let one = |s: &super::guests::Seat| Someone {
                name: s.name.clone(),
                me: Some(s.kin) == mine,
                peer: None,
            };
            return self.ext.seats.iter().map(one).collect();
        }
        vec![Someone { name: self.player.name.clone(), me: true, peer: None }]
    }
    /// Whether the person whose turn it is (or who sits at this screen) keeps this world: always in
    /// a world of one, and on a server whoever its owner named.
    pub fn keeps(&self) -> bool {
        let voices = &self.ext.talk.voices;
        if !voices.is_empty() {
            return voices.iter().any(|v| v.peer == self.ext.acting && v.keeper);
        }
        let mine = self.ext.me.as_ref().map(|m| m.id);
        let seats = &self.ext.seats;
        seats.is_empty() || seats.iter().any(|s| Some(s.kin) == mine && s.keeper)
    }
    fn may(&self, by: By, who: May) -> bool {
        match who {
            _ if crate::sim::talk::broken("may") => true,
            May::Anyone => true,
            May::Keeper => by == By::Server || self.keeps(),
            May::Server => by == By::Server,
        }
    }
    /// The commands somebody may use, in the order of the table.
    pub fn commands(&self, by: By) -> impl Iterator<Item = (usize, &'static Row)> {
        table().rows.iter().enumerate().filter(move |(_, r)| self.may(by, r.who))
    }

    /// Everything of a kind that has a name here and now.
    fn names(&self, by: By, kind: Kind) -> Vec<Named> {
        let known = |v: &Known<Hour>| -> Vec<Named> {
            v.iter().map(|(h, n, w)| Named::new(n, w, Arg::Hour(*h))).collect()
        };
        let item = |id: ItemId, what: String, arg: Arg| {
            let d = item_def(id);
            Named { many: fold(&many(&d.label, 2)), icon: Some(id), ..Named::new(&d.label, what, arg) }
        };
        let players = |f: fn(usize) -> Arg| {
            let one = |(i, s): (usize, Someone)| Named::new(s.name, "Plays here.", f(i));
            self.someones().into_iter().enumerate().map(one).collect::<Vec<_>>()
        };
        match kind {
            Kind::Item => {
                let all = 0..db().items.len() as ItemId;
                all.map(|i| item(i, item_def(i).desc.clone(), Arg::Item(i))).collect()
            }
            Kind::Made => {
                let mut out: Vec<Named> = vec![];
                for (i, r) in
                    db().recipes.iter().enumerate().filter(|(i, _)| by == By::Server || self.knows(*i))
                {
                    let arg = Arg::Made(r.out);
                    if out.iter().all(|n| n.arg != arg) {
                        out.push(item(r.out, recipe_line(i), arg));
                    }
                }
                out
            }
            Kind::Player | Kind::Name => players(Arg::Player),
            Kind::Kin => {
                let mine = |k: &&super::kin::Kin| self.seat(k.id).is_none();
                let one =
                    |k: &super::kin::Kin| Named::new(&k.name, sentence(&self.doing(k).0), Arg::Kin(k.id));
                self.kin.iter().filter(mine).map(one).collect()
            }
            Kind::Work => Role::ALL.iter().map(|r| Named::new(r.label(), r.text(), Arg::Work(*r))).collect(),
            Kind::Season => {
                let one = |s: &Season| Named::new(&s.def().name, &s.def().good, Arg::Season(*s));
                Season::ALL.iter().map(one).collect()
            }
            Kind::Weather => {
                table().skies.iter().map(|(s, n, w)| Named::new(n, w, Arg::Weather(*s))).collect()
            }
            Kind::Hour => known(&table().hours),
            Kind::Place => {
                let one = |(s, n, w): &(Spot, String, String)| Named::new(n, w, Arg::Place(*s));
                table().places.iter().map(one).chain(players(|i| Arg::Place(Spot::By(i)))).collect()
            }
            Kind::Creature => {
                let one = |(i, d): (usize, &super::db::CreatureDef)| Named {
                    many: fold(&many(&d.label, 2)),
                    ..Named::new(&d.label, lives(d), Arg::Creature(i as u16))
                };
                db().creatures.iter().enumerate().filter(|(_, d)| comes(d)).map(one).collect()
            }
            Kind::Command => {
                let one = |(i, r): (usize, &'static Row)| {
                    std::iter::once(&r.word).chain(&r.also).map(move |w| Named {
                        words: vec![w.clone()],
                        ..Named::new(slashed(by, &r.word), &r.help, Arg::Command(i))
                    })
                };
                self.commands(by).flat_map(one).collect()
            }
            Kind::Switch => [("On", true), ("Off", false)]
                .iter()
                .map(|(n, on)| Named::new(*n, "", Arg::Switch(*on)))
                .collect(),
            Kind::Count | Kind::Far | Kind::Words => vec![],
        }
    }

    /// What is worth offering: everything but the one who types.
    fn others(&self, by: By, kind: Kind) -> Vec<Named> {
        let all = self.someones();
        let mut out = self.names(by, kind);
        out.retain(|n| !matches!(n.arg, Arg::Player(i) | Arg::Place(Spot::By(i)) if all[i].me));
        out
    }

    /// Reads one thing of a kind at the start of `words`. `loose` when anything may follow it: then
    /// the best fit counts before the longest.
    fn take(&self, by: By, kind: Kind, words: &[(usize, &str)], loose: bool) -> Took {
        let first = words[0].1;
        if matches!(kind, Kind::Count | Kind::Far) {
            // More than anybody can mean is as good as the most.
            let number = first.chars().all(|c| c.is_ascii_digit());
            return if number {
                Took::One(Arg::Count(first.parse().unwrap_or(u32::MAX)), 1)
            } else {
                Took::Nothing
            };
        }
        let names = self.names(by, kind);
        let mut best: Option<(u8, usize, Vec<&Named>)> = None;
        for k in (1..=words.len().min(LONGEST)).rev() {
            let typed = fold(&words[..k].iter().map(|w| w.1).collect::<Vec<_>>().join(" "));
            // A lone article names nothing, or "The Root Mother" would be whatever begins with "The".
            if typed.is_empty() || typed == ["the"] {
                continue;
            }
            let hits: Vec<(u8, &Named)> =
                names.iter().filter_map(|n| n.fit(&typed).map(|g| (g, n))).collect();
            let Some(top) = hits.iter().map(|h| h.0).min() else { continue };
            if best.as_ref().is_none_or(|b| top < b.0 || crate::sim::talk::broken("longest")) {
                let mut hits: Vec<&Named> = hits.into_iter().filter(|h| h.0 == top).map(|h| h.1).collect();
                hits.dedup_by(|a, b| a.arg == b.arg);
                best = Some((top, k, hits));
            }
            if !loose {
                break;
            }
        }
        match best {
            None => Took::Nothing,
            Some((_, k, hits)) if hits.len() == 1 => Took::One(hits[0].arg.clone(), k),
            Some((_, _, hits)) => Took::Several(hits.iter().map(|n| n.name.clone()).collect()),
        }
    }

    /// Reads a line from the front, as far as it goes.
    fn walk<'a>(&self, by: By, line: &'a str) -> Walk<'a> {
        let mut words: Vec<(usize, &str)> = vec![];
        let mut at = 0;
        for w in line.split(char::is_whitespace) {
            if !w.is_empty() {
                words.push((at, w));
            }
            at += w.len() + line[at + w.len()..].chars().next().map_or(0, char::len_utf8);
        }
        let mut out = Walk {
            words,
            row: None,
            args: vec![],
            slots: vec![],
            slot: 0,
            last: None,
            from: 0,
            stop: Stop::End,
        };
        let Some(&(at, word)) = out.words.first() else { return out };
        // The slash is not part of the word, and the console has none.
        let bare = word.trim_start_matches('/');
        if bare.is_empty() {
            return out;
        }
        out.words[0] = (at + word.len() - bare.len(), bare);
        match self.row(by, bare) {
            Ok(r) => out.row = Some(r),
            Err(stop) => {
                out.stop = stop;
                return out;
            }
        }
        let row = out.row.expect("just found");
        out.slots = row.slots();
        let mut i = 1;
        let mut passed = None;
        while i < out.words.len() && out.slot < out.slots.len() {
            let (kind, rest) = (out.slots[out.slot], &out.words[i..]);
            let last = out.slot + 1 == out.slots.len();
            let took = match kind {
                Kind::Words => Took::One(Arg::Words(line[rest[0].0..].trim_end().into()), rest.len()),
                Kind::Name => {
                    // Whoever it is: all of it, up to an on or off.
                    let end =
                        rest.last().is_some_and(|w| ["on", "off"].contains(&w.1.to_lowercase().as_str()));
                    let k = if end && rest.len() > 1 { rest.len() - 1 } else { rest.len() };
                    let said = rest[..k].iter().map(|w| w.1).collect::<Vec<_>>().join(" ");
                    Took::One(Arg::Words(said), k)
                }
                _ => self.take(by, kind, rest, out.slots.get(out.slot + 1) == Some(&Kind::Words)),
            };
            match took {
                Took::One(arg, k) => {
                    out.args.push(arg);
                    (out.last, out.from) = (Some(kind), i);
                    i += k;
                    passed = None;
                }
                Took::Several(names) => {
                    (out.last, out.from) = (Some(kind), i);
                    out.stop = Stop::Several(names);
                    return out;
                }
                // What may be left out is passed over when more can follow.
                Took::Nothing if out.slot >= row.needs.len() && !last => passed = Some(kind),
                Took::Nothing => {
                    (out.last, out.from) = (Some(kind), i);
                    let alone = self.someones().len() < 2;
                    let kind = passed.filter(|_| alone).unwrap_or(kind);
                    out.stop = Stop::Wrong(self.unknown(by, row, kind, &out.words[i..]));
                    return out;
                }
            }
            out.slot += 1;
        }
        if i < out.words.len() {
            let more = out.words[i..].iter().map(|w| w.1).collect::<Vec<_>>().join(" ");
            out.stop = Stop::Wrong(format!("What is {more} for? {}", like(by, row)));
        }
        out
    }
    /// The command a word means.
    fn row(&self, by: By, word: &str) -> Result<&'static Row, Stop> {
        let word = word.to_lowercase();
        let is = |r: &&Row| r.word == word || r.also.contains(&word);
        if let Some(r) = table().rows.iter().find(is) {
            return match r.who {
                _ if self.may(by, r.who) => Ok(r),
                May::Server => Err(Stop::Wrong("That is typed at the server itself.".into())),
                _ => Err(Stop::Wrong("Only a keeper of this world can do that.".into())),
            };
        }
        let fits: Vec<&Row> = self.commands(by).map(|r| r.1).filter(|r| r.word.starts_with(&word)).collect();
        match fits[..] {
            [r] => Ok(r),
            [] => {
                let names = self.names(by, Kind::Command);
                let near = nearest(&names, &[&word]).map_or(String::new(), |n| format!(" {}?", n.0.name));
                Err(Stop::Wrong(format!("No command is called {word}.{near}")))
            }
            _ => Err(Stop::Several(fits.iter().map(|r| slashed(by, &r.word)).collect())),
        }
    }
    /// What to say about words that are nothing of the kind that belongs there.
    fn unknown(&self, by: By, row: &Row, kind: Kind, words: &[(usize, &str)]) -> String {
        let number = |w: &str| w.chars().all(|c| c.is_ascii_digit());
        if matches!(kind, Kind::Count | Kind::Far) {
            return format!("{} is a number. {}", capital(kind.grey()), like(by, row));
        }
        if number(words[0].1) {
            return format!("The name comes before the number. {}", like(by, row));
        }
        let said: Vec<&str> = words.iter().map(|w| w.1).take_while(|w| !number(w)).collect();
        let names = self.names(by, kind);
        match nearest(&names, &said) {
            Some((n, k)) => format!("{} called {}. {}?", kind.nothing(), said[..k].join(" "), n.name),
            None => format!("{} called {}.", kind.nothing(), said.join(" ")),
        }
    }

    /// The whole of a line, or what is wrong with it.
    pub(super) fn read(&self, by: By, line: &str) -> Result<Read, String> {
        let w = self.walk(by, line);
        match w.stop {
            Stop::Wrong(s) => return Err(s),
            Stop::Several(names) => {
                let more = if names.len() > NAMED { " and more" } else { "" };
                let some = &names[..names.len().min(NAMED)];
                let some = if more.is_empty() { listed(some) } else { some.join(", ") };
                return Err(format!("Several fit: {some}{more}."));
            }
            Stop::End => {}
        }
        let Some(row) = w.row else { return Err(format!("{} lists the commands.", slashed(by, "help"))) };
        if let Some(k) = row.needs.get(w.args.len()) {
            return Err(format!("{}? {}", capital(k.grey()), like(by, row)));
        }
        Ok(Read { row, args: w.args })
    }

    /// Why a line would do nothing, as the world itself would answer it.
    pub fn fault(&self, line: &str) -> Option<String> {
        self.read(By::One(None), line).err()
    }

    /// What fits where the typing is. `line` is what stands before the caret. Words that are no
    /// command need no help.
    pub fn help_typing(&self, line: &str) -> Help {
        let by = By::One(None);
        let mut out = Help::default();
        if !line.starts_with('/') {
            return out;
        }
        let w = self.walk(by, line);
        // The last word can still grow, unless there is a space behind it.
        let open = !line.ends_with(char::is_whitespace);
        let alone = self.someones().len() < 2;
        let more = |slot: usize| {
            let far = |k: &&Kind| {
                **k != Kind::Far
                    || matches!(w.args.last(), Some(Arg::Place(Spot::East | Spot::West | Spot::Down)))
            };
            let who =
                |k: &&Kind| !(alone && **k == Kind::Player && slot >= w.row.map_or(0, |r| r.needs.len()));
            w.slots.get(slot).filter(far).filter(who).copied()
        };
        if let Stop::Wrong(s) = &w.stop {
            out.wrong = Some(s.clone());
        }
        let typed =
            |from: usize| w.words.get(from..).unwrap_or_default().iter().map(|w| w.1).collect::<Vec<_>>();
        let start = |from: usize| w.words.get(from).map_or(line.len(), |w| w.0);
        if w.row.is_none() || w.words.len() == 1 && open {
            // Still at the word itself.
            let names = self.names(by, Kind::Command);
            let line = |n: &Named| {
                let Arg::Command(i) = n.arg else { return n.name.clone() };
                let r = &table().rows[i];
                format!("{}{}", n.name, if r.slots().is_empty() { "" } else { " " })
            };
            out.list = self.offers(&names, &typed(0), line);
            if matches!(w.stop, Stop::End) && w.row.is_some() {
                out.next = more(0).map_or("", Kind::grey);
            }
            return out;
        }
        let ends = matches!(w.stop, Stop::End);
        let next = more(w.slot);
        if ends && !open {
            // What comes next, and whatever may come in its place.
            out.next = next.map_or("", Kind::grey);
            let needs = w.row.map_or(0, |r| r.needs.len());
            let slots = (w.slot..w.slots.len()).take_while(|s| *s == w.slot || *s > needs);
            for s in slots.filter_map(&more) {
                let tail = if w.slots.last() == Some(&s) { "" } else { " " };
                out.list.extend(self.offers(&self.others(by, s), &[], |n| format!("{line}{}{tail}", n.name)));
            }
            return out;
        }
        // The last thing can still become another: what else begins like it.
        let Some(kind) = w.last else { return out };
        if ends {
            out.next = next.map_or("", Kind::grey);
        }
        let head = &line[..start(w.from)];
        let tail = if w.slots.iter().rposition(|k| *k == kind) == Some(w.slots.len() - 1) { "" } else { " " };
        out.list = self.offers(&self.others(by, kind), &typed(w.from), |n| format!("{head}{}{tail}", n.name));
        out
    }
    /// The names that fit what is typed, the best first. When none does, the nearest right one.
    fn offers(&self, names: &[Named], typed: &[&str], line: impl Fn(&Named) -> String) -> Vec<Fit> {
        let words = fold(&typed.join(" "));
        let mut hits: Vec<(u8, &Named)> = if words.is_empty() {
            names.iter().map(|n| (0, n)).collect()
        } else {
            names.iter().filter_map(|n| n.fit(&words).map(|g| (g, n))).collect()
        };
        hits.sort_by_key(|h| h.0);
        if hits.is_empty() {
            hits.extend(nearest(names, typed).map(|n| (0, n.0)));
        }
        let mut out: Vec<Fit> = vec![];
        for (_, n) in hits {
            if out.iter().all(|f| f.name != n.name) {
                out.push(Fit { name: n.name.clone(), what: n.what.clone(), icon: n.icon, line: line(n) });
            }
        }
        out
    }
    /// The Kin a line named.
    pub(super) fn kin_named(&self, r: &Read) -> Option<usize> {
        let id = r.args.iter().find_map(|a| if let Arg::Kin(id) = a { Some(*id) } else { None })?;
        self.kin.iter().position(|k| k.id == id)
    }
}

/// A command as it is typed: with its slash, but for the console.
pub(super) fn slashed(by: By, word: &str) -> String {
    if by == By::Server { word.into() } else { format!("/{word}") }
}
fn like(by: By, row: &Row) -> String {
    let say = if by == By::Server { row.say.trim_start_matches('/') } else { &row.say };
    format!("Like this: {say}")
}
pub(super) fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
fn sentence(s: &str) -> String {
    let end = if s.is_empty() || s.ends_with(['.', '!', '?']) { "" } else { "." };
    format!("{}{end}", capital(s))
}
/// "By hand from 1 Wood and 1 Resin."
fn recipe_line(r: usize) -> String {
    let r = &db().recipes[r];
    let needs: Vec<String> =
        r.needs.iter().map(|(i, n)| format!("{n} {}", many(&item_def(*i).label, *n))).collect();
    let at = if r.at == Station::Hand { "By hand".to_string() } else { format!("At the {:?}", r.at) };
    format!("{at} from {}.", listed(&needs))
}
/// Whether a creature can be called by a command. Wardens belong to their seals, great beasts to
/// their lures, sleepers to their hollows and Madam Snuff to nobody.
fn comes(d: &super::db::CreatureDef) -> bool {
    !matches!(d.ai, Ai::Warden | Ai::Giant) && d.name != "madam_snuff"
}
fn lives(d: &super::db::CreatureDef) -> String {
    match d.biomes.first() {
        None => "Comes with others.".into(),
        Some(super::db::BiomeId::Surface) => "Lives on the surface.".into(),
        Some(b) => format!("Lives in the {}.", super::db::biome_def(*b).label.trim_start_matches("The ")),
    }
}
/// The first name people use.
pub(super) fn first_name(k: &super::kin::Kin) -> String {
    short(&k.name).into()
}

#[cfg(test)]
mod tests {
    use super::super::db::{creature, item};
    use super::super::guests::Seat;
    use super::super::rng::Rng;
    use super::super::talk::{letter, shared};
    use super::*;

    const ME: By = By::One(None);

    fn args(g: &Game, line: &str) -> Vec<Arg> {
        g.read(ME, line).unwrap_or_else(|e| panic!("{line}: {e}")).args
    }
    fn wrong(g: &Game, line: &str) -> String {
        g.read(ME, line).err().unwrap_or_else(|| panic!("{line} is understood"))
    }
    #[test]
    fn every_row_of_the_table_is_whole() {
        let t = table();
        let mut seen: Vec<&str> = vec![];
        for r in &t.rows {
            assert!(
                (1..=2).contains(&r.also.len()) || r.also.is_empty(),
                "{}: one or two other words",
                r.word
            );
            for w in std::iter::once(&r.word).chain(&r.also) {
                assert!(!seen.contains(&w.as_str()), "{w} means two things");
                assert!(*w == w.to_lowercase() && !w.contains(' '), "{w}");
                seen.push(w);
            }
            assert!(r.help.chars().count() <= 52, "{}: too long to stand beside its word", r.word);
            assert!(r.needs.len() + r.can.len() <= 3, "{} takes too much", r.word);
            assert!(r.say.starts_with(&format!("/{}", r.word)), "{}: its own example", r.word);
            for text in [&r.help, &r.say] {
                assert!(
                    text.chars().all(letter) && !text.contains(['\u{2014}', ';']) && !text.is_empty(),
                    "{text}"
                );
            }
            assert!(r.help.ends_with('.'), "{}", r.help);
        }
        let known = t
            .hours
            .iter()
            .map(|k| &k.1)
            .chain(t.skies.iter().map(|k| &k.1))
            .chain(t.places.iter().map(|k| &k.1));
        assert_eq!(known.count(), 14);
        // Every example is read, by whom it is for, where there are people it can be about.
        let mut g = shared(&["Cem", "Ada"]);
        g.kin[0].name = "Bram Ashwick".into();
        g.player.bag.add(item::WOOD, 9);
        for r in &t.rows {
            let by = if r.who == May::Server { By::Server } else { ME };
            let read = g.read(by, &r.say).unwrap_or_else(|e| panic!("{}: {e}", r.say));
            assert_eq!(read.row.word, r.word);
        }
    }

    #[test]
    fn names_are_read_as_people_see_them() {
        let g = Game::new(7);
        let pick = Arg::Item(item::PICK_COPPER);
        for line in [
            "/give copper pick",
            "/give cop pick",
            "/GIVE Copper  PICK",
            "/get copper pi",
            "/gi cop pi",
            "give cop pick",
        ] {
            assert_eq!(args(&g, line), std::slice::from_ref(&pick), "{line}");
        }
        let torch = Arg::Item(item::TORCH);
        assert_eq!(args(&g, "/give torch 10"), [torch.clone(), Arg::Count(10)]);
        assert_eq!(args(&g, "/give torches 10"), [torch, Arg::Count(10)]);
        assert_eq!(args(&g, "/give miners statue")[0], args(&g, "/give Miner's Statue")[0]);
        assert_eq!(args(&g, "/give hundred wick 2")[0], args(&g, "/give Hundred-Wick Candle")[0]);
        // The whole name counts before a longer one that begins like it, and the longest that fits
        // before a shorter one.
        assert_eq!(args(&g, "/give stone 5"), [Arg::Item(item::STONE), Arg::Count(5)]);
        assert_eq!(args(&g, "/give ice"), [Arg::Item(item::ICE)]);
        assert_eq!(args(&g, "/give stone b"), args(&g, "/give stone brick"));
        // Titles need not be typed.
        assert_eq!(args(&g, "/spawn listener 2"), [Arg::Creature(creature("listener")), Arg::Count(2)]);
        assert_eq!(args(&g, "/spawn frost wolves 2")[0], args(&g, "/spawn frost wolf")[0]);
        assert_eq!(args(&g, "/season aut"), [Arg::Season(Season::Autumn)]);
        assert_eq!(args(&g, "/go east 200"), [Arg::Place(Spot::East), Arg::Count(200)]);
        let kin = &g.kin[1];
        let first = short(&kin.name).to_lowercase();
        assert_eq!(args(&g, &format!("/job {first} dig")), [Arg::Kin(kin.id), Arg::Work(Role::Digger)]);
        assert_eq!(args(&g, &format!("/come {}", kin.name)), [Arg::Kin(kin.id)]);
        assert_eq!(g.read(ME, "/help give").unwrap().row.word, "help");
        assert!(matches!(args(&g, "/? give")[0], Arg::Command(_)));
    }

    #[test]
    fn mistakes_are_told_with_the_nearest_right_word() {
        let g = Game::new(7);
        for (line, says) in [
            ("/", "/help lists the commands."),
            ("/gvie torch", "No command is called gvie. /give?"),
            ("/xyzzy", "No command is called xyzzy."),
            ("/give", "What? Like this: /give torch 10"),
            ("/give torhc", "No item is called torhc. Torch?"),
            ("/give torhc 10", "No item is called torhc. Torch?"),
            ("/give coper pick", "No item is called coper pick. Copper Pick?"),
            ("/give xyzzy plugh", "No item is called xyzzy plugh."),
            ("/give 10 torch", "The name comes before the number. Like this: /give torch 10"),
            ("/give torch ten", "How many is a number. Like this: /give torch 10"),
            ("/time nigth", "No hour is called nigth. Night?"),
            ("/calm now", "What is now for? Like this: /calm"),
            ("/time night 5", "What is 5 for? Like this: /time night"),
            ("/weather sunny", "No weather is called sunny."),
            ("/save", "That is typed at the server itself."),
            ("/spawn thunderhog", "No creature is called thunderhog."),
            ("/tell Ada hi", "Nobody here is called Ada hi."),
        ] {
            assert_eq!(wrong(&g, line), says, "{line}");
        }
        let many = wrong(&g, "/give copper");
        assert!(many.starts_with("Several fit: Copper ") && many.ends_with(" and more."), "{many}");
        assert_eq!(wrong(&g, "/s"), "Several fit: /season and /spawn.");
    }

    #[test]
    fn players_are_named_with_anything_behind_them() {
        let g = shared(&["Cem", "Ada", "Bot 1", "Bot 2", "Ada Hill"]);
        let tell = |line: &str| {
            let a = args(&g, line);
            let (Arg::Player(i), Arg::Words(w)) = (&a[0], &a[1]) else { panic!("{a:?}") };
            (g.someones()[*i].name.clone(), w.clone())
        };
        let said = |n: &str, w: &str| (n.to_string(), w.to_string());
        assert_eq!(tell("/tell ada hi there"), said("Ada", "hi there"));
        assert_eq!(tell("/tell bot 2 come here 5"), said("Bot 2", "come here 5"));
        assert_eq!(tell("/w Ada Hill  Hello,  You"), said("Ada Hill", "Hello,  You"));
        assert_eq!(wrong(&g, "/tell bot hi"), "Several fit: Bot 1 and Bot 2.");
        assert_eq!(wrong(&g, "/tell Adda hi"), "Nobody here is called Adda. Ada?");
        assert_eq!(wrong(&g, "/tell ada"), "Your words? Like this: /tell Ada I found silver");
        // What, how many, who. The number may be left out.
        let who = |line: &str| {
            g.read(ME, line).map(|r| (r.count(), r.player().map(|i| g.someones()[i].name.clone())))
        };
        assert_eq!(who("/give torch 10 bot 1"), Ok((Some(10), Some("Bot 1".into()))));
        assert_eq!(who("/give copper pick ada"), Ok((None, Some("Ada".into()))));
        assert_eq!(who("/heal bot 2"), Ok((None, Some("Bot 2".into()))));
        assert_eq!(who("/give torch 10 zed").unwrap_err(), "Nobody here is called zed.");
        assert_eq!(args(&g, "/go bot 1"), [Arg::Place(Spot::By(2))]);
        // At the console the same words do without a slash, and any name may be made a keeper.
        let r = g.read(By::Server, "keeper Dora Lee off").unwrap();
        assert_eq!((r.words(), r.args.last()), ("Dora Lee", Some(&Arg::Switch(false))));
        assert_eq!(g.read(By::Server, "/keeper Bo").unwrap().words(), "Bo");
        assert_eq!(g.read(By::Server, "gvie").unwrap_err(), "No command is called gvie. give?");
    }

    #[test]
    fn what_fits_next_is_shown_while_one_types() {
        let g = Game::new(7);
        let at = |line: &str| g.help_typing(line);
        let first = |h: &Help| (h.list[0].name.clone(), h.list[0].line.clone());
        assert_eq!(at("hello /give"), Help::default(), "words need no help");
        // A slash shows every command there is for a keeper, none of the server's own.
        let all = at("/");
        let mine = table().rows.iter().filter(|r| r.who != May::Server);
        assert_eq!(
            all.list.iter().map(|f| f.name.clone()).collect::<Vec<_>>(),
            mine.map(|r| format!("/{}", r.word)).collect::<Vec<_>>()
        );
        assert!(all.list.iter().all(|f| f.what.ends_with('.')) && all.wrong.is_none());
        assert_eq!(first(&at("/gi")), ("/give".into(), "/give ".into()));
        assert_eq!(first(&at("/cal")).1, "/calm", "nothing more to type");
        assert_eq!((at("/give").next, at("/give ").next, at("/calm ").next), ("what", "what", ""));
        assert_eq!(at("/give ").list.len(), db().items.len());
        let h = at("/give cop pi");
        assert_eq!(first(&h), ("Copper Pick".into(), "/give Copper Pick ".into()));
        assert_eq!(h.list[0].icon, Some(item::PICK_COPPER));
        // The beginning of several: all of them, and nothing wrong yet.
        for line in ["/give copper", "/give copper "] {
            let h = at(line);
            assert!(h.list.len() > 6 && h.wrong.is_none() && h.next.is_empty(), "{line}: {h:?}");
            assert!(h.list.iter().take(6).all(|f| f.name.starts_with("Copper")));
        }
        // A whole word may still be the beginning of another.
        let h = at("/give stone");
        assert_eq!(h.list[0].name, "Stone");
        assert!(h.list.iter().any(|f| f.name == "Stone Brick"));
        assert_eq!(at("/give torch ").next, "how many");
        // Alone there is nobody to give it to.
        assert_eq!((at("/give torch 10 ").next, at("/give torch 10 ").list.len()), ("", 0));
        assert_eq!((at("/go east ").next, at("/go home ").next), ("how far", ""));
        // A mistake shows at once, and taking the one thing offered mends it.
        let h = at("/give torhc");
        assert_eq!(h.wrong.as_deref(), Some("No item is called torhc. Torch?"));
        assert_eq!(first(&h), ("Torch".into(), "/give Torch ".into()));
        assert_eq!(first(&at("/gvie")), ("/give".into(), "/give ".into()));
        assert_eq!(
            at("/time ").list.iter().map(|f| f.line.clone()).collect::<Vec<_>>(),
            ["/time Dawn", "/time Noon", "/time Dusk", "/time Night"]
        );

        // Together: people are offered where they fit, and a guest is offered what a guest may do.
        let mut g = shared(&["Cem", "Ada", "Bot 1"]);
        let h = g.help_typing("/give torch ");
        assert_eq!(
            (h.next, h.list.iter().map(|f| f.name.as_str()).collect::<Vec<_>>()),
            ("how many", vec!["Ada", "Bot 1"])
        );
        assert_eq!(first(&g.help_typing("/give torch 10 a")), ("Ada".into(), "/give torch 10 Ada".into()));
        assert_eq!(g.help_typing("/give torch 10 ").next, "who");
        assert_eq!(g.help_typing("/tell Ada ").next, "your words");
        assert_eq!(g.help_typing("/tell Ada how are").list, []);
        g.as_person(Some(0), |g| {
            assert!(!g.keeps());
            let list = g.help_typing("/").list;
            assert_eq!(list.len(), table().rows.iter().filter(|r| r.who == May::Anyone).count());
            assert_eq!(
                g.help_typing("/give torch").wrong.as_deref(),
                Some("Only a keeper of this world can do that.")
            );
            assert!(g.help_typing("/tell ").list.iter().all(|f| f.name != "Ada"), "not themselves");
        });
        // On a player's own copy the seats say who plays and what they may do.
        let mut g = Game::new(7);
        let me = g.ext.me.as_ref().unwrap().id;
        let seat = |kin: u32, name: &str| Seat { kin, name: name.into(), ..Seat::default() };
        g.ext.seats = vec![seat(me, "Ada"), seat(99, "Cem")];
        assert!(!g.keeps() && g.help_typing("/tell c").list[0].line == "/tell Cem ");
        g.ext.seats[0].keeper = true;
        assert!(g.keeps() && g.help_typing("/gi").list[0].name == "/give");
    }

    /// Whatever is offered is understood when it is taken, as the very thing that was offered.
    #[test]
    fn everything_offered_can_be_taken() {
        let mut g = shared(&["Cem", "Ada", "Bot 1"]);
        g.stats.crafted = db().recipes.iter().map(|r| r.out).collect();
        let mut n = 0;
        for r in table().rows.iter().filter(|r| r.who != May::Server) {
            let kinds = r.slots();
            let Some(kind) = kinds.first() else { continue };
            let list = g.help_typing(&format!("/{} ", r.word)).list;
            let names = g.names(ME, *kind);
            assert!(!list.is_empty() || matches!(kind, Kind::Count), "/{} offers nothing", r.word);
            for f in list {
                let read = g.read(ME, &f.line);
                let arg = names.iter().find(|k| k.name == f.name).map(|k| k.arg.clone());
                match read {
                    Ok(read) => assert_eq!(read.args.first().cloned(), arg, "{}", f.line),
                    // Only because more has to follow.
                    Err(e) => assert!(r.needs.len() > 1 && e.contains("Like this"), "{}: {e}", f.line),
                }
                n += 1;
            }
        }
        println!("{n} things can be named");
        assert!(n > 400);
    }

    /// No line, however odd, is more than a mistake.
    #[test]
    fn odd_lines_do_no_harm() {
        let mut r = Rng::new(3);
        let g = shared(&["Cem", "Ada", "Jürgen O'Neil-2"]);
        let bits = [
            "/",
            "//",
            "give",
            "tell",
            "go",
            " ",
            "  ",
            "torch",
            "ada",
            "10",
            "-5",
            "99999999999999999999",
            "é",
            "ß",
            "😀",
            "'",
            "-",
            "\u{7}",
            "\u{202e}",
            "jür",
            "on",
            "off",
            "east",
            "½",
            "٣",
            "the",
            "?",
            "K",
            "\t",
            "keeper",
            "make",
            "İ",
        ];
        for _ in 0..4000 {
            let n = r.int(0, 9);
            let line: String =
                (0..n).map(|_| if r.chance(0.5) { " " } else { "" }.to_string() + r.pick(&bits)).collect();
            let line = if r.chance(0.7) { format!("/{line}") } else { line };
            for by in [ME, By::Server] {
                if let Err(e) = g.read(by, &line) {
                    assert!(!e.is_empty());
                }
            }
            let h = g.help_typing(&line);
            assert!(h.list.iter().all(|f| f.line.starts_with('/')), "{line:?}");
        }
        let long = format!("/give {}", "torch ".repeat(2000));
        assert!(g.read(ME, &long).is_err());
    }

    #[test]
    fn many_of_a_thing_have_their_own_word() {
        for (one, more) in [
            ("Torch", "Torches"),
            ("Copper Ore", "Copper Ore"),
            ("Berries", "Berries"),
            ("Knot of Kin", "Knots of Kin"),
            ("Fish on a Stick", "Fish on a Stick"),
            ("Frost Wolf", "Frost Wolves"),
            ("Heath Fox", "Heath Foxes"),
            ("Wayfly", "Wayflies"),
            ("Root Key", "Root Keys"),
            ("Kin", "Kin"),
        ] {
            assert_eq!((many(one, 1).as_str(), many(one, 10).as_str()), (one, more));
        }
        let all: Vec<String> = db().items.iter().map(|i| many(&i.label, 2)).collect();
        println!("{}", all.join(", "));
        println!("{}", db().creatures.iter().map(|d| many(&d.label, 2)).collect::<Vec<_>>().join(", "));
    }
}
