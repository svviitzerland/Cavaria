//! What the Kin make of words people type (talk.rs). Whoever is close and has a free moment turns to
//! look, and one or two answer, each in their own way, when the words are any they know
//! (assets/data/heard.ron). An answer is a scene for one (scenes.ron, `Direct`): every screen shows
//! the same, and it ends at once when there is work or danger.
use super::ails;
use super::game::Game;
use super::kin::{Task, Trait};
use super::stage::{scene_named, scenes};
use super::tales::short;
use glam::Vec2;
use serde::Deserialize;
use std::sync::OnceLock;

/// How far words carry, across and up or down, in tiles.
const EAR: Vec2 = Vec2::new(14.0, 7.0);
/// How far a call for help does.
const CRY: f32 = 24.0;
/// Heads that turn, and the most who answer.
const HEADS: usize = 5;
const MOST: usize = 2;
/// Seconds until heads turn again for words that mean nothing to them, and until the stage goes on
/// after an answer.
const AGAIN: f32 = 8.0;
const AFTER: f32 = 9.0;
/// From here on somebody who was asked to comes closer, in tiles.
const CLOSER: f32 = 4.0;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
enum About {
    #[default]
    Any,
    Name,
    Help,
    Morning,
    Night,
    Feeling,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum Feel {
    Poorly,
    Grieving,
    Hungry,
    Tired,
    Cold,
    Low,
    Glad,
    Well,
}
#[derive(Debug, Deserialize)]
struct Row {
    #[serde(default)]
    about: About,
    #[serde(default)]
    words: Vec<String>,
    does: Vec<String>,
    #[serde(default)]
    first: String,
    #[serde(default)]
    odd: String,
    #[serde(default)]
    own: Vec<(Trait, String)>,
}
#[derive(Debug, Deserialize)]
struct Heard {
    rows: Vec<Row>,
    feels: Vec<(Feel, Vec<String>)>,
}
fn heard() -> &'static Heard {
    static H: OnceLock<Heard> = OnceLock::new();
    H.get_or_init(|| {
        ron::from_str(include_str!("../../assets/data/heard.ron"))
            .unwrap_or_else(|e| panic!("heard.ron: {e}"))
    })
}

/// Somebody who will turn, or answer, in a moment.
#[derive(Clone, Debug)]
struct Due {
    at: u64,
    id: u32,
    /// Where the voice came from.
    from: Vec2,
    does: Does,
}
#[derive(Clone, Copy, Debug)]
enum Does {
    /// Turns there and looks for so many seconds.
    Look(f32),
    /// Answers a row.
    Speak(usize),
}
/// What was heard lately. Never saved: all of it is over in a few seconds.
#[derive(Clone, Debug, Default)]
pub struct Ears {
    due: Vec<Due>,
    /// The last two who answered, and the scenes they did it with.
    last: Vec<(u32, usize)>,
    /// Who has answered what today.
    today: (u32, Vec<(u32, usize)>),
    /// Tick from which heads turn again.
    turn: u64,
}

/// The words of a line, bare.
fn bare(s: &str) -> Vec<String> {
    let s = s.to_lowercase().replace(['’', '\''], "");
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect()
}
/// The row a line is about: the one with the longest words in it.
fn means(said: &[String]) -> Option<usize> {
    let has = |w: &String| {
        let w = bare(w);
        said.windows(w.len()).any(|s| s == w).then_some(w.iter().map(String::len).sum::<usize>())
    };
    let rows = heard().rows.iter().enumerate();
    let best = rows.filter_map(|(i, r)| r.words.iter().filter_map(has).max().map(|n| (n, i)));
    best.max_by_key(|(n, i)| (*n, std::cmp::Reverse(*i))).map(|b| b.1)
}
fn about(what: About) -> usize {
    heard().rows.iter().position(|r| r.about == what).expect("heard.ron has it")
}

impl Game {
    /// Somebody spoke (`who` as `persons` has them).
    pub(super) fn heard(&mut self, who: Option<usize>, text: &str) {
        let from = self.person(who).0.body.pos;
        let said = bare(text);
        let row = means(&said);
        if row == Some(about(About::Help)) && self.cry_for_help(from) {
            return;
        }
        if self.tense() || self.threatened(from) {
            return;
        }
        let ear = |g: &Game, i: &usize| {
            let off = (g.kin[*i].body.pos - from).abs();
            off.x <= EAR.x && off.y <= EAR.y && g.at_ease(*i) && g.seat(g.kin[*i].id).is_none()
        };
        let mut near: Vec<usize> = (0..self.kin.len()).filter(|i| ear(self, i)).collect();
        near.sort_by(|a, b| {
            let far = |i: &usize| self.kin[*i].body.pos.distance_squared(from);
            far(a).total_cmp(&far(b)).then(self.kin[*a].id.cmp(&self.kin[*b].id))
        });
        // Whoever is called by name answers, and nobody in their place.
        let named = |g: &Game, i: usize| said.contains(&short(&g.kin[i].name).to_lowercase());
        let called = !crate::sim::talk::broken("name") && (0..self.kin.len()).any(|i| named(self, i));
        let row = row.or_else(|| called.then(|| about(About::Name)));
        let mut able: Vec<usize> = if row.is_none() {
            vec![]
        } else {
            near.iter().copied().filter(|i| !called || named(self, *i)).collect()
        };
        // Not the same people twice in a row, unless nobody else is there.
        if !called {
            let last = &self.ext.talk.ears.last;
            able.sort_by_key(|i| last.iter().any(|l| l.0 == self.kin[*i].id));
        }
        let both = able.len() > 1 && self.ext.life.dice().chance(if called { 1.0 } else { 0.6 });
        able.truncate(if both { MOST } else { 1 });
        let tick = self.tick;
        if able.is_empty() && tick < self.ext.talk.ears.turn {
            return;
        }
        let at = |s: f32| tick + (s * 60.0) as u64;
        let mut due = vec![];
        let mut then = 0.6;
        for (i, row) in able.iter().zip(row.into_iter().cycle()) {
            then += self.ext.life.dice().range(0.2, 0.7);
            due.push(Due { at: at(then), id: self.kin[*i].id, from, does: Does::Speak(row) });
            then += 0.7;
        }
        near.retain(|i| !able.contains(i));
        near.truncate(HEADS - able.len());
        for i in able.into_iter().chain(near) {
            // Nobody turns in the same blink as the next, and whoever will answer looks until then.
            let dice = self.ext.life.dice();
            let (turns, secs) = (dice.range(0.12, 0.6), dice.range(1.0, 2.4));
            let id = self.kin[i].id;
            let secs = if due.iter().any(|d| d.id == id) { then + 0.5 } else { secs };
            due.push(Due { at: at(turns), id, from, does: Does::Look(secs) });
        }
        let ears = &mut self.ext.talk.ears;
        ears.turn = at(AGAIN);
        // Newer words go first: whoever was about to answer the last ones now answers these.
        ears.due.retain(|d| due.iter().all(|n| n.id != d.id));
        ears.due.append(&mut due);
    }

    /// Once a tick: whoever heard something turns, or answers.
    pub(super) fn hear_tick(&mut self) {
        if self.ext.talk.ears.due.is_empty() {
            return;
        }
        let tick = self.tick;
        let (now, later) =
            std::mem::take(&mut self.ext.talk.ears.due).into_iter().partition(|d| d.at <= tick);
        self.ext.talk.ears.due = later;
        let now: Vec<Due> = now;
        for d in now {
            let Some(i) = self.kin.iter().position(|k| k.id == d.id) else { continue };
            if self.tense() || !self.at_ease(i) || self.threatened(self.kin[i].body.pos) {
                continue;
            }
            let side = if d.from.x >= self.kin[i].body.pos.x { 1 } else { -1 };
            match d.does {
                Does::Speak(row) => self.speak_back(i, row, side, d.from),
                Does::Look(secs) => {
                    let k = &mut self.kin[i];
                    if k.task == Task::Walk {
                        k.reset_task();
                    }
                    k.facing = side;
                    k.wait = k.wait.max(secs);
                }
            }
        }
    }

    /// Kin `i` answers in one of their own ways. Not as one of the last two did, or at least not as
    /// the very last.
    fn speak_back(&mut self, i: usize, row: usize, side: i8, from: Vec2) {
        let r = &heard().rows[row];
        let id = self.kin[i].id;
        let fits = match r.about {
            About::Morning => !self.is_night() && self.time < 0.3,
            About::Night => self.is_night() || self.time > self.night_start() - 0.14,
            _ => true,
        };
        let today = &mut self.ext.talk.ears.today;
        if today.0 != self.day {
            *today = (self.day, vec![]);
        }
        let first = !today.1.contains(&(id, row)) || crate::sim::talk::broken("thanks");
        let mut ways: Vec<&String> = r.does.iter().collect();
        for _ in 1..ways.len() {
            let n = self.ext.life.dice().index(ways.len());
            let w = ways.remove(n);
            ways.push(w);
        }
        ways.splice(0..0, r.own.iter().filter(|o| self.kin[i].has(o.0)).map(|o| &o.1));
        if first && !r.first.is_empty() {
            ways.insert(0, &r.first);
        }
        if !fits {
            ways = vec![&r.odd];
        }
        let at = self.kin[i].body.pos;
        let far = (from.x - at.x).abs() > CLOSER;
        let text = if r.about == About::Feeling { self.feeling(i) } else { String::new() };
        let last = self.ext.talk.ears.last.clone();
        let ways: Vec<usize> = ways.into_iter().filter_map(|w| scene_named(w)).collect();
        for lately in [&last[..], &last[last.len().saturating_sub(1)..]] {
            for n in &ways {
                let goes = scenes()[*n].beats.iter().any(|b| b.go.is_some());
                if goes && !far || !crate::sim::talk::broken("twice") && lately.iter().any(|l| l.1 == *n) {
                    continue;
                }
                if self.play_towards(*n, id, side, &text) {
                    let ears = &mut self.ext.talk.ears;
                    ears.last.push((id, *n));
                    let old = ears.last.len().saturating_sub(MOST);
                    ears.last.drain(..old);
                    if first {
                        ears.today.1.push((id, row));
                    }
                    let (tick, next) = (self.tick, &mut self.ext.life.stage.next);
                    if *next > 0 {
                        *next = (*next).max(tick + (AFTER * 60.0) as u64);
                    }
                    return;
                }
            }
        }
    }

    /// How Kin `i` is, in their words.
    fn feeling(&mut self, i: usize) -> String {
        let k = &self.kin[i];
        let own = self.ext.life.own(k.id);
        let is = |f: Feel| match f {
            Feel::Poorly => self.illness(k.id) >= ails::SHOWS,
            Feel::Grieving => own.is_some_and(|o| !o.grief.is_empty()),
            Feel::Hungry => k.food < 45.0,
            Feel::Tired => k.rest < 40.0,
            Feel::Cold => own.is_some_and(|o| o.chill > 45),
            Feel::Low => k.spirits < 40.0,
            Feel::Glad => k.spirits > 75.0,
            Feel::Well => true,
        };
        let lines = heard().feels.iter().find(|f| is(f.0)).map_or(&[][..], |f| &f.1);
        let n = self.ext.life.dice().index(lines.len());
        lines.get(n).cloned().unwrap_or_default()
    }

    /// Words for help with something to fear close by: whoever can hold their own comes, as when a
    /// Kin cries out (threat.rs).
    fn cry_for_help(&mut self, from: Vec2) -> bool {
        let foe = |m: &&super::mobs::Mob| super::threat::hostile(m) && m.body.center().distance(from) < CRY;
        let near = |m: &&super::mobs::Mob| m.body.center().distance_squared(from);
        let foe = self.mobs.iter().filter(foe).min_by(|a, b| near(a).total_cmp(&near(b)));
        let Some(at) = foe.map(|m| m.body.tile()) else { return false };
        self.ext.brain.alarm = (!crate::sim::talk::broken("cry")).then_some((at, self.tick));
        // Whoever stands about hears it now, not when they are done with doing nothing.
        for i in 0..self.kin.len() {
            if self.at_ease(i) && self.kin[i].body.pos.distance(from) < CRY {
                self.kin[i].wait = 0.0;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::brain::Aid;
    use super::super::db::{creature, tile};
    use super::super::game::{Cmd, Fx};
    use super::super::kin::Role;
    use super::super::player::Input;
    use super::super::stage::Kind;
    use super::super::talk::{letter, shared};
    use super::super::{body::DT, save};
    use super::*;
    use glam::vec2;

    /// A quiet noon on level ground: Kin with nothing to do a step from one another, and the first
    /// Lantern beside them.
    fn idle(mut g: Game, n: usize) -> Game {
        (g.next_tide, g.ext.next_raid) = (99_999, 99_999);
        g.step(&Input::default());
        g.time = 0.2;
        let (hx, y) = (g.world.hearth.0, g.world.hearth.1 - 24);
        for x in hx - 24..=hx + 24 {
            for up in 0..6 {
                g.world.set(x, y - up, tile::AIR);
            }
            g.world.set(x, y + 1, tile::STONE);
        }
        let at = vec2(hx as f32 + 0.5, y as f32 + 1.0);
        while g.kin.len() < n {
            g.spawn_kin(at);
        }
        g.kin.truncate(n);
        g.player.body.pos = at;
        for (i, k) in g.kin.iter_mut().enumerate() {
            k.reset_task();
            k.wait = 900.0;
            k.traits = [Trait::Tidy, Trait::Strong];
            (k.food, k.rest, k.spirits, k.hp, k.hurt) = (90.0, 90.0, 60.0, k.max_hp(), 0.0);
            k.carry.clear();
            k.facing = 1;
            k.body.pos = at + vec2(2.0 + i as f32 * 1.4, 0.0);
        }
        g
    }
    /// Who answered how in the next seconds. Whoever has answered would go and look for work: here nobody finds any.
    fn after(g: &mut Game, secs: f32) -> Vec<(u32, String)> {
        let mut out = vec![];
        for _ in 0..(secs / DT) as u32 {
            for k in g.kin.iter_mut().filter(|k| k.task == Task::Idle) {
                k.wait = k.wait.max(1.0);
            }
            g.step(&Input::default());
            for f in std::mem::take(&mut g.fx) {
                if let Fx::Scene { scene, cast, .. } = f {
                    out.push((cast[0], scenes()[scene as usize].name.clone()));
                }
            }
        }
        out.retain(|a| a.1.starts_with("hear_"));
        out
    }
    /// Says a line to Kin who have nothing to do.
    fn say(g: &mut Game, line: &str) -> Vec<(u32, String)> {
        for k in &mut g.kin {
            k.reset_task();
            k.wait = 900.0;
        }
        g.command(Cmd::Say(line.into()));
        after(g, 7.0)
    }

    /// What keeps each of them from answering, for a test that failed.
    fn why(g: &Game) -> String {
        let one = |(i, k): (usize, &super::super::kin::Kin)| {
            let off = k.body.pos - g.player.body.pos;
            format!("\n{i}: ease {} {:?} wait {:.1} off {off}", g.at_ease(i), k.task, k.wait)
        };
        let kin: String = g.kin.iter().enumerate().map(one).collect();
        format!("{kin}\ntense {} near {}", g.tense(), g.threatened(g.player.body.pos))
    }

    #[test]
    fn every_word_is_known_and_every_answer_can_be_played() {
        let mut used = vec![];
        for (i, r) in heard().rows.iter().enumerate() {
            for w in &r.words {
                assert_eq!(means(&bare(&format!("Oh, {}!", w.to_uppercase()))), Some(i), "{w}");
            }
            assert!(r.does.len() > 1, "{:?}: the same every time", r.words);
            let own = r.own.iter().map(|o| &o.1);
            for s in r.does.iter().chain([&r.first, &r.odd]).chain(own).filter(|s| !s.is_empty()) {
                let sc = &scenes()[scene_named(s).unwrap_or_else(|| panic!("{s} is no scene"))];
                assert!(sc.kind == Kind::Direct && sc.cast == 1 && sc.len < 5.5, "{s}");
                used.push(s);
            }
        }
        for s in scenes().iter().filter(|s| s.name.starts_with("hear_")) {
            assert!(used.contains(&&s.name), "nobody ever sees {}", s.name);
            assert!(s.beats.iter().flat_map(|b| &b.say).all(|w| w.chars().all(letter)), "{}", s.name);
        }
        for line in ["this ship is high", "a thankless fool", "goodnights", ""] {
            assert_eq!(means(&bare(line)), None, "{line}");
        }
    }

    #[test]
    fn one_or_two_answer_and_never_as_the_last_did() {
        let mut g = idle(Game::new(7), 6);
        let mut last: Vec<(u32, String)> = vec![];
        let mut many = [0; 3];
        for _ in 0..20 {
            let got = say(&mut g, "Hello everybody!");
            assert!((1..=2).contains(&got.len()), "{got:?}{}", why(&g));
            many[got.len()] += 1;
            for (i, a) in got.iter().enumerate() {
                assert!(last.iter().all(|l| l.0 != a.0), "the same people: {last:?}, then {got:?}");
                let before = if i > 0 { got.get(i - 1) } else { last.last() };
                assert!(before.is_none_or(|b| b.1 != a.1), "the same way: {last:?}, then {got:?}");
            }
            last = got;
        }
        assert!(many[1] > 1 && many[2] > 3, "{many:?}");
        // Heads turn to whoever speaks, a few and not at one blink.
        assert!(g.kin.iter().filter(|k| k.facing == -1).count() >= 4);
        // Words that mean nothing to them only make them look, and not for every word.
        after(&mut g, 2.0);
        g.kin.iter_mut().for_each(|k| k.facing = 1);
        assert_eq!(say(&mut g, "The third vein is deeper."), []);
        let turned = g.kin.iter().filter(|k| k.facing == -1).count();
        assert!((3..=HEADS).contains(&turned), "{turned}");
        g.kin.iter_mut().for_each(|k| k.facing = 1);
        assert_eq!(say(&mut g, "Much deeper."), []);
        assert!(g.kin.iter().all(|k| k.facing == 1));
        // Out of earshot.
        g.player.body.pos.x -= 16.0;
        assert_eq!(say(&mut g, "Hello?"), []);
    }

    #[test]
    fn a_name_calls_one_and_nobody_answers_in_their_place() {
        let mut g = idle(Game::new(7), 6);
        let (id, at) = (g.kin[4].id, g.kin[4].body.pos.x);
        let name = short(&g.kin[4].name).to_string();
        let mut ways = vec![];
        for _ in 0..4 {
            let got = say(&mut g, &format!("{}, a word?", name.to_uppercase()));
            assert!(got.len() == 1 && got[0].0 == id, "{got:?}{}", why(&g));
            ways.push(got[0].1.clone());
        }
        assert!(ways.windows(2).all(|w| w[0] != w[1]), "{ways:?}");
        assert!(ways.iter().any(|w| w == "hear_come") && g.kin[4].body.pos.x < at - 1.5, "{ways:?}");
        // With a hello it is a hello, still from them.
        let got = say(&mut g, &format!("hi {name}"));
        assert!(got.len() == 1 && got[0] == (id, "hear_there_you_are".into()), "{got:?}");
        // At work they do not hear it, and nobody else feels meant.
        g.kin[4].task = Task::Sleep;
        g.kin[4].asleep = true;
        g.command(Cmd::Say(format!("hi {name}")));
        assert_eq!(after(&mut g, 2.0), []);
    }

    #[test]
    fn thanks_are_good_for_once_a_day() {
        let mut g = idle(Game::new(7), 1);
        let was = g.kin[0].spirits;
        assert_eq!(say(&mut g, "Terima kasih!")[0].1, "hear_glad");
        let now = g.kin[0].spirits;
        // Five for the thanks, less what spirits drift back in those seconds.
        assert!(now > was + 3.0, "{was} {now}");
        for _ in 0..4 {
            let got = say(&mut g, "thanks, thanks");
            assert_eq!(got.len(), 1, "{got:?}{}", why(&g));
        }
        assert!(g.kin[0].spirits < now + 1.0, "words alone make nobody happy for ever");
    }

    #[test]
    fn a_call_for_help_brings_whoever_can_fight() {
        let mut g = idle(Game::new(7), 3);
        assert!(["hear_where", "hear_with_what"].contains(&say(&mut g, "help")[0].1.as_str()));
        g.kin[2].role = Role::Guard;
        // Too far off for anybody to notice it by themselves.
        let at = g.player.body.pos - vec2(20.0, 0.0);
        g.spawn_mob(creature("gloamling"), at, false);
        for k in &mut g.kin {
            k.gear.stance = None;
        }
        g.command(Cmd::Say("Tolong!".into()));
        let mut came = false;
        for _ in 0..60 {
            g.step(&Input::default());
            came |= g.kin.iter().any(|k| k.gear.aid == Aid::Defend);
        }
        assert!(came, "nobody comes");
        assert!(g.fx.iter().all(|f| !matches!(f, Fx::Scene { .. })), "no time to chat");
    }

    /// The same words at the same moment, the same answers, whoever says them.
    #[test]
    fn the_same_words_are_heard_the_same() {
        let run = || {
            let mut g = idle(shared(&["Cem", "Ada"]), 5);
            g.ext.guests[0].player.body.pos = g.kin[4].body.pos + vec2(3.0, 0.0);
            let got: Vec<_> = ["hello", "how are you?", "makasih!", "wkwkwk"]
                .into_iter()
                .flat_map(|w| {
                    g.guest_command(0, Cmd::Say(w.into()));
                    let mut out = vec![];
                    for _ in 0..500 {
                        g.step_with(&Input::default(), &[Input::default()]);
                        for f in std::mem::take(&mut g.fx) {
                            if let Fx::Scene { scene, cast, dir, .. } = f {
                                out.push((cast[0], scene, dir));
                            }
                        }
                    }
                    out
                })
                .collect();
            (got, save::encode(&g))
        };
        let (one, other) = (run(), run());
        assert!(one.0.len() > 3 && one.0.iter().all(|a| a.2 == 1), "{:?}", one.0);
        assert!(one.0 == other.0 && one.1.iter().eq(&other.1));
    }
}
