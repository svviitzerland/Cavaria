//! Talking. What somebody types reaches the world as it was typed (`Cmd::Say`): words are for
//! everybody, a line that begins with a slash is a command (`words.rs` reads it, `orders.rs` does it).
//! All of it is decided here, so alone, over the test link and on a server it is the same, and a
//! changed client can do no more than an honest one.
//!
//! What somebody hears goes to them alone (`Fx::Said`, `Fx::Answer`, owned by the one it is for), so
//! nothing is sent while nobody talks.
use super::arrive::guest_color;
use super::body::DT;
use super::game::{Fx, Game};
use super::words::By;
use serde::{Deserialize, Serialize};

/// The longest line, in letters.
pub const SAY_MAX: usize = 120;
/// Letters the game's font has beside those of a plain keyboard.
pub const MORE_LETTERS: &str = "\u{2014}·×•…’“”♪→←↑↓é";
/// Lines somebody may send at once, and the seconds until one more is free.
const AT_ONCE: f32 = 6.0;
const EVERY: f32 = 1.2;
/// What the server is called when it speaks.
const SERVER: &str = "Server";

/// How words reach somebody.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// For everybody.
    Aloud,
    /// For you only.
    Quiet,
    /// Your own, said to one other: their name.
    To(String),
    /// From whoever runs the server.
    Server,
}

/// Somebody who plays, as the server has them: what they may do and what they would rather not hear.
#[derive(Clone, Debug, Default)]
pub struct Voice {
    /// The peer they are a guest as; none for the first Lantern.
    pub peer: Option<u32>,
    pub name: String,
    /// May use every command.
    pub keeper: bool,
    /// Their link is down and their place is kept.
    pub away: bool,
    /// Whose words are not for them.
    mutes: Vec<String>,
    /// Lines used up, when that was counted, and whether they were told to wait.
    used: f32,
    at: u64,
    told: bool,
}

impl Voice {
    pub fn new(peer: Option<u32>, name: &str, keeper: bool, away: bool) -> Voice {
        Voice { peer, name: name.into(), keeper, away, ..Voice::default() }
    }
}

/// What only the server can do about a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Send this player away: their peer (none for the first Lantern).
    Kick(Option<u32>),
    Keeper {
        name: String,
        on: bool,
    },
    /// A line for its log.
    Note(String),
    Save,
    Stop,
}

/// Talk and commands. Only `used` is saved.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Talk {
    /// A keeper's command was used in this world. The list of worlds says so.
    pub used: bool,
    /// Everybody who plays on a server. Empty in a world of one, and on a player's copy.
    #[serde(skip)]
    pub voices: Vec<Voice>,
    /// For the server to do, which takes them out.
    #[serde(skip)]
    pub asks: Vec<Ask>,
    /// What the Kin close by heard (hear.rs).
    #[serde(skip)]
    pub ears: super::hear::Ears,
}

/// Tests take one rule out with BREAK to see that they would notice. In the game itself this does nothing.
pub fn broken(what: &str) -> bool {
    cfg!(test) && std::env::var("BREAK").is_ok_and(|b| b == what)
}
/// Seconds that words stay on the screen: long enough to read them, and never for good.
pub fn reading(text: &str) -> f32 {
    (3.2 + text.chars().count() as f32 * 0.048).clamp(4.0, 9.0)
}
/// Whether the game's font has this letter.
pub fn letter(c: char) -> bool {
    (' '..='~').contains(&c) || MORE_LETTERS.contains(c)
}
/// What somebody typed, fit to be shown: no control signs, only letters the font has, no gaps.
/// A letter of another alphabet leaves a mark, so a word never quietly becomes another.
pub fn clean(s: &str) -> String {
    let one = |c: char| match c {
        c if c.is_whitespace() => Some(' '),
        '‘' | '´' => Some('\''),
        c if letter(c) => Some(c),
        c if c.is_alphanumeric() => Some('?'),
        _ => None,
    };
    let s: String = s.chars().filter_map(one).collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Game {
    /// Who plays now, as the server tells it whenever that changes. What it does not know (whom
    /// somebody muted, how much they said) is kept by name.
    pub fn seat_voices(&mut self, now: impl IntoIterator<Item = Voice>) {
        let mut old = std::mem::take(&mut self.ext.talk.voices);
        let keep = |v: Voice| match old.iter().position(|o| o.name == v.name) {
            Some(i) => Voice { peer: v.peer, keeper: v.keeper, away: v.away, ..old.swap_remove(i) },
            None => v,
        };
        self.ext.talk.voices = now.into_iter().map(keep).collect();
    }

    /// A line somebody typed.
    pub(super) fn typed(&mut self, who: Option<usize>, line: &str) {
        match self.heed(who) {
            Heed::Yes => {}
            Heed::Tell => return self.reply(who, "Not so fast. Wait a moment.", false),
            Heed::No => return,
        }
        if !broken("long") && line.chars().count() > SAY_MAX {
            return self.reply(who, &format!("Too long. {SAY_MAX} letters are the most."), false);
        }
        let line = if broken("clean") { line.to_string() } else { clean(line) };
        if line.starts_with('/') {
            match self.obey(By::One(who), &line) {
                Ok(s) if s.is_empty() => {}
                Ok(s) => self.reply(who, &s, true),
                Err(s) => self.reply(who, &s, false),
            }
        } else if !line.is_empty() {
            self.say_aloud(who, &line);
        }
    }
    /// A line typed at the server itself, with or without a slash, and the answer.
    pub fn console(&mut self, line: &str) -> Result<String, String> {
        let line = clean(line);
        if line.is_empty() { Ok(String::new()) } else { self.obey(By::Server, &line) }
    }

    /// Whether somebody still has a line free. Only where others play: nobody floods themselves.
    fn heed(&mut self, who: Option<usize>) -> Heed {
        let (tick, i) = (self.tick, self.voice(who));
        let Some(v) = i.map(|i| &mut self.ext.talk.voices[i]) else {
            return if self.ext.talk.voices.is_empty() { Heed::Yes } else { Heed::No };
        };
        let since = tick.saturating_sub(v.at) as f32 * DT;
        v.used = (v.used - since / EVERY).max(0.0);
        v.at = tick;
        if broken("flood") || v.used + 1.0 <= AT_ONCE {
            (v.used, v.told) = (v.used + 1.0, false);
            return Heed::Yes;
        }
        if std::mem::replace(&mut v.told, true) { Heed::No } else { Heed::Tell }
    }

    /// The voice of a person (named as `persons` does), on a server.
    pub(super) fn voice(&self, who: Option<usize>) -> Option<usize> {
        let peer = who.map(|i| self.ext.guests[i].peer);
        self.ext.talk.voices.iter().position(|v| v.peer == peer)
    }
    /// The person with a voice, unless they went just now.
    pub(super) fn voiced(&self, v: usize) -> Result<Option<usize>, String> {
        let Some(p) = self.ext.talk.voices[v].peer else { return Ok(None) };
        self.guest_index(p).map(Some).ok_or_else(|| "They have just left.".into())
    }
    /// What a person is called here, and their colour: the seat's, as on the tag over their head.
    pub(super) fn known_as(&self, who: Option<usize>) -> (String, u32, [u8; 3]) {
        let (me, own) = match who {
            None => (&self.ext.me, &self.player.name),
            Some(i) => (&self.ext.guests[i].me, &self.ext.guests[i].player.name),
        };
        let id = me.as_ref().map_or(0, |m| m.id);
        let name = self.voice(who).map_or(own, |v| &self.ext.talk.voices[v].name);
        (name.clone(), id, guest_color(id))
    }

    /// Something for one person only: the answer to what they typed.
    pub(super) fn reply(&mut self, who: Option<usize>, text: &str, ok: bool) {
        self.as_person(who, |g| g.fx.push(Fx::Answer { text: text.into(), ok }));
    }
    /// Words from `who` for everybody but those who muted them.
    fn say_aloud(&mut self, who: Option<usize>, text: &str) {
        let said = self.said(who, text, Way::Aloud);
        self.note(format!("{}: {text}", self.known_as(who).0));
        for one in self.listeners() {
            if one == who || self.hears(one, who) {
                self.as_person(one, |g| g.fx.push(said.clone()));
            }
        }
        self.heard(who, text);
    }
    /// Words from `who` for one other only, and the same for themselves to see.
    pub(super) fn say_to(&mut self, who: Option<usize>, to: Option<usize>, text: &str) {
        let other = self.known_as(to).0;
        let (quiet, own) = (self.said(who, text, Way::Quiet), self.said(who, text, Way::To(other)));
        if self.hears(to, who) {
            self.as_person(to, |g| g.fx.push(quiet));
        }
        self.as_person(who, |g| g.fx.push(own));
    }
    fn said(&self, who: Option<usize>, text: &str, way: Way) -> Fx {
        let (name, by, color) = self.known_as(who);
        Fx::Said { by, name, color, text: text.into(), way }
    }
    /// Whether the words of `from` reach `one`: they are here, and did not mute them.
    fn hears(&self, one: Option<usize>, from: Option<usize>) -> bool {
        let v = self.voice(one).map(|v| &self.ext.talk.voices[v]);
        broken("mute") || v.is_none_or(|v| !v.away && !v.mutes.contains(&self.known_as(from).0))
    }
    /// The server speaks to everybody.
    pub(super) fn announce(&mut self, text: &str) {
        for one in self.listeners() {
            let said = Fx::Said {
                by: 0,
                name: SERVER.into(),
                color: [255, 214, 130],
                text: text.into(),
                way: Way::Server,
            };
            self.as_person(one, |g| g.fx.push(said));
        }
    }
    /// Everybody who plays, standing or not.
    fn listeners(&self) -> Vec<Option<usize>> {
        let n = self.ext.talk.voices.len();
        if n == 0 { vec![None] } else { (0..n).filter_map(|v| self.voiced(v).ok()).collect() }
    }

    /// `who` no longer gets the words of a voice, or gets them again. True when it is quiet now.
    pub(super) fn mute(&mut self, who: Option<usize>, other: &str) -> bool {
        let Some(v) = self.voice(who) else { return false };
        let mutes = &mut self.ext.talk.voices[v].mutes;
        if let Some(i) = mutes.iter().position(|m| m == other) {
            mutes.remove(i);
            return false;
        }
        mutes.push(other.into());
        true
    }
}

/// What becomes of a line.
enum Heed {
    Yes,
    /// It is one too many, and they are told so.
    Tell,
    /// It is one too many, and they know.
    No,
}

/// A world on a server with these players: the first has the first Lantern and keeps the world.
#[cfg(test)]
pub(super) fn shared(names: &[&str]) -> Game {
    let mut g = Game::new(7);
    for i in 1..names.len() {
        g.add_guest(i as u32);
    }
    let voice = |(i, n): (usize, &&str)| Voice::new((i > 0).then_some(i as u32), n, i == 0, false);
    g.seat_voices(names.iter().enumerate().map(voice));
    (g.next_tide, g.ext.next_raid) = (99_999, 99_999);
    g.fx.clear();
    g
}
/// Who gets which words of what just happened, as the server sends them: "Ada: Cem> hi" for words
/// to everybody, "Cem>>" for those to one, ">>Cem" for one's own, "Ada = " and "Ada ! " for answers.
#[cfg(test)]
pub(super) fn told(g: &mut Game) -> Vec<String> {
    use super::guests::Who;
    use crate::net::{heard_by, whose};
    let (fx, owned) = (std::mem::take(&mut g.fx), std::mem::take(&mut g.ext.owned));
    let mut out = vec![];
    for v in &g.ext.talk.voices {
        let me = v.peer.map_or(Who::Host, Who::Guest);
        for (i, f) in fx.iter().enumerate() {
            match heard_by(f, whose(&owned, i), me, g.player.body.pos) {
                Some(Fx::Said { name, text, way, .. }) => out.push(match way {
                    Way::Aloud => format!("{}: {name}> {text}", v.name),
                    Way::Quiet => format!("{}: {name}>> {text}", v.name),
                    Way::To(one) => format!("{}: >>{one} {text}", v.name),
                    Way::Server => format!("{}: {name}! {text}", v.name),
                }),
                Some(Fx::Answer { text, ok }) => {
                    out.push(format!("{} {} {text}", v.name, if ok { "=" } else { "!" }));
                }
                _ => {}
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::db::item;
    use super::super::player::Input;
    use super::super::save;
    use super::*;

    #[test]
    fn words_are_for_everybody_and_a_tell_for_one() {
        let mut g = shared(&["Cem", "Ada", "Bo"]);
        g.typed(Some(0), "  Look,   silver!  ");
        assert_eq!(
            told(&mut g),
            ["Cem: Ada> Look, silver!", "Ada: Ada> Look, silver!", "Bo: Ada> Look, silver!"]
        );
        g.typed(Some(0), "/tell bo it is yours");
        assert_eq!(told(&mut g), ["Ada: >>Bo it is yours", "Bo: Ada>> it is yours"]);
        // The same for the first Lantern, both ways.
        g.command(super::super::game::Cmd::Say("/w ada hi".into()));
        assert_eq!(told(&mut g), ["Cem: >>Ada hi", "Ada: Cem>> hi"]);
        g.typed(Some(1), "/tell cem hello");
        assert_eq!(told(&mut g), ["Cem: Bo>> hello", "Bo: >>Cem hello"]);
        g.typed(Some(1), "/tell bo hello");
        assert_eq!(told(&mut g), ["Bo ! That is you."]);
        // Answers are for whoever asked, and so are mistakes.
        g.typed(Some(1), "/gvie torch");
        assert_eq!(told(&mut g), ["Bo ! No command is called gvie."]);
        // The plate over a head needs to know whose it is, and in what colour.
        let bo = g.ext.guests[1].me.as_ref().unwrap().id;
        g.typed(Some(1), "hi");
        let said = g.fx.iter().find(|f| matches!(f, Fx::Said { .. })).unwrap();
        assert!(matches!(said, Fx::Said { by, color, .. } if *by == bo && *color == guest_color(bo)));
        // The server speaks to everybody. Its own log has what was said aloud and nothing else.
        told(&mut g);
        assert_eq!(g.console("say Back in five minutes"), Ok(String::new()));
        assert_eq!(told(&mut g).len(), 3);
        let notes = |g: &mut Game| std::mem::take(&mut g.ext.talk.asks);
        assert_eq!(notes(&mut g), [Ask::Note("Ada: Look, silver!".into()), Ask::Note("Bo: hi".into())]);
        // Somebody who is away gets nothing, and whoever writes to them learns it.
        g.ext.talk.voices[1].away = true;
        g.typed(Some(1), "/tell ada there?");
        assert_eq!(told(&mut g), ["Bo ! Ada is away right now."]);
        g.typed(Some(1), "well");
        assert_eq!(told(&mut g), ["Cem: Bo> well", "Bo: Bo> well"]);
    }

    #[test]
    fn a_muted_player_is_quiet_for_one_only() {
        let mut g = shared(&["Cem", "Ada", "Bo"]);
        g.typed(Some(0), "/mute bo");
        assert_eq!(told(&mut g), ["Ada = You no longer see what Bo writes."]);
        g.typed(Some(1), "psst");
        assert_eq!(told(&mut g), ["Cem: Bo> psst", "Bo: Bo> psst"]);
        g.typed(Some(1), "/tell ada psst");
        assert_eq!(told(&mut g), ["Bo: >>Ada psst"]);
        // It lasts when somebody comes or goes, also over a lost link of their own.
        let again = |peers: [Option<u32>; 3]| {
            let names = ["Cem", "Ada", "Bo"];
            let v = |(peer, n): (Option<u32>, &str)| Voice::new(peer, n, false, false);
            peers.into_iter().zip(names).map(v).collect::<Vec<_>>()
        };
        g.seat_voices(again([None, Some(1), Some(2)]));
        g.typed(Some(1), "still there?");
        assert_eq!(told(&mut g).len(), 2);
        g.typed(Some(0), "/ignore bo");
        assert_eq!(told(&mut g), ["Ada = You see what Bo writes again."]);
        g.typed(Some(1), "hello");
        assert_eq!(told(&mut g).len(), 3);
        g.typed(Some(1), "/mute bo");
        assert_eq!(told(&mut g), ["Bo ! That is you."]);
    }

    #[test]
    fn a_flood_is_stopped_with_one_plain_word() {
        let mut g = shared(&["Cem", "Ada"]);
        let mut said = vec![];
        for i in 0..40 {
            g.typed(Some(0), &format!("line {i}"));
            said.extend(told(&mut g));
        }
        let of = |who: &str, s: &[String]| s.iter().filter(|l| l.starts_with(who)).count();
        assert_eq!((of("Cem", &said), of("Ada", &said)), (AT_ONCE as usize, AT_ONCE as usize + 1));
        assert_eq!(said.last().unwrap(), "Ada ! Not so fast. Wait a moment.");
        // Others are not held up by it.
        g.typed(None, "hush");
        assert_eq!(told(&mut g).len(), 2);
        // Commands count too, or they would be the way around it.
        g.typed(Some(0), "/who");
        assert_eq!(told(&mut g), Vec::<String>::new());
        // A moment later one more is free, and after a while all of them.
        let wait = |g: &mut Game, secs: f32| g.tick += (secs / DT).ceil() as u64;
        wait(&mut g, EVERY);
        g.typed(Some(0), "one");
        assert_eq!(told(&mut g), ["Cem: Ada> one", "Ada: Ada> one"]);
        g.typed(Some(0), "two");
        assert_eq!(told(&mut g), ["Ada ! Not so fast. Wait a moment."]);
        wait(&mut g, EVERY * AT_ONCE);
        for i in 0..AT_ONCE as usize {
            g.typed(Some(0), "again");
            assert_eq!(told(&mut g).len(), 2, "line {i}");
        }
        // Somebody the server does not know of has no say at all.
        g.ext.talk.voices.truncate(1);
        g.typed(Some(0), "hello?");
        assert!(g.fx.iter().all(|f| !matches!(f, Fx::Said { .. } | Fx::Answer { .. })));
        // Alone nobody floods themselves.
        let mut g = Game::new(7);
        for _ in 0..40 {
            g.typed(None, "/where");
        }
        assert_eq!(g.fx.iter().filter(|f| matches!(f, Fx::Answer { ok: true, .. })).count(), 40);
    }

    #[test]
    fn a_line_is_120_letters_the_font_has() {
        assert_eq!(clean("a\tb\u{7}c\u{202e}d\r\n  e "), "a bcd e");
        assert_eq!(clean("caf\u{e9} \u{2019}s \u{20ac}5 \u{1f600} \u{416}\u{416} ñ"), "café ’s 5 ?? ?");
        assert_eq!(clean(" \u{200b}\u{0}\u{1b}[2J "), "[2J");
        assert!(clean(&(0..0x3000).filter_map(char::from_u32).collect::<String>()).chars().all(letter));
        let mut g = shared(&["Cem", "Ada"]);
        let ok = "m".repeat(SAY_MAX);
        g.typed(None, &ok);
        assert_eq!(told(&mut g), [format!("Cem: Cem> {ok}"), format!("Ada: Cem> {ok}")]);
        g.typed(None, &format!("{ok}m"));
        assert_eq!(told(&mut g), ["Cem ! Too long. 120 letters are the most."]);
        for nothing in ["", "   ", "\u{7}\u{200b}", "\n"] {
            g.tick += 600;
            g.typed(None, nothing);
            assert_eq!(told(&mut g), Vec::<String>::new());
        }
        // Words go after a while, however long they are.
        assert!(reading("hi") >= 4.0 && reading(&ok) <= 9.0);
    }

    /// Two machines that run the same world and get the same words stay the same.
    #[test]
    fn same_words_same_result() {
        let run = || {
            let mut g = shared(&["Cem", "Ada"]);
            let lines = [
                (None, "/give torch 20 ada"),
                (Some(0), "Thank you!"),
                (None, "/spawn woolback 3"),
                (None, "/kin 2"),
                (None, "/time dusk"),
                (Some(0), "/give torch"),
                (None, "/weather storm"),
                (None, "/go down 40"),
                (Some(0), "/rally"),
                (None, "/season winter"),
                (None, "/go east 300"),
                (None, "/calm"),
            ];
            for t in 0..900 {
                if t % 70 == 0
                    && let Some((who, line)) = lines.get(t / 70)
                {
                    match who {
                        None => g.command(super::super::game::Cmd::Say((*line).into())),
                        Some(i) => drop(g.guest_command(*i, super::super::game::Cmd::Say((*line).into()))),
                    }
                    assert!(!told(&mut g).is_empty(), "{line}");
                }
                g.step_with(&Input::default(), &[Input::default()]);
                g.fx.clear();
            }
            save::encode(&g)
        };
        let (one, other) = (run(), run());
        assert!(one.iter().eq(&other), "two worlds that differ");
    }

    /// Alone the words still show, and a mark stays on a world where a keeper's command was used.
    #[test]
    fn alone_everything_works_and_leaves_its_mark() {
        let mut g = Game::new(7);
        g.command(super::super::game::Cmd::Say("Anybody here?".into()));
        assert!(
            matches!(&g.fx.last(), Some(Fx::Said { text, way: Way::Aloud, .. }) if text == "Anybody here?")
        );
        let before = g.player.bag.count(item::TORCH);
        for line in ["/help", "/who", "/where", "/rally", "/rally", "/give torhc"] {
            g.command(super::super::game::Cmd::Say(line.into()));
        }
        assert!(!g.ext.talk.used, "what everybody may do is no mark");
        g.command(super::super::game::Cmd::Say("/give torch 10".into()));
        assert_eq!(g.player.bag.count(item::TORCH), before + 10);
        assert!(g.ext.talk.asks.is_empty(), "there is no log to write to");
        let again = save::decode(&save::encode(&g)).expect("reads back");
        assert!(again.ext.talk.used);
    }
}
