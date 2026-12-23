//! What living does to people: bodies that differ and grow with use, tiredness you can see, and
//! the small state every other part of Kin life hangs on (ails.rs, social.rs, stage.rs, asks.rs,
//! passing.rs, fishing.rs).
//!
//! All of it lives in `Ext::life`, so saves from before it open as they are. Most of it changes a
//! step at a time and is kept in bytes: guests receive it with the slow part of the game, and a
//! number that moved every tick would have to be sent every time.
//!
//! Life rolls its own dice. The rest of the world draws from `Game::rng`, and a yawn must never
//! change which ore a mine holds.
use super::brain::{Aid, Situation};
use super::clime::Falls;
use super::db::BiomeId;
use super::game::Game;
use super::kin::{Kin, Task, Trait};
use super::path::{self, P};
use super::rng::hash2;
use glam::vec2;
use serde::{Deserialize, Serialize};

/// Ticks between looks at each Kin's body.
const LOOK: u64 = 60;
/// Seconds of practice at a time, and how good a fighter it makes.
pub(super) const DRILL: f32 = 14.0;
const FAIR: f32 = 3.0;
/// Ticks of work between two breathers, and how many seconds one lasts.
const STINT: u64 = 140 * 60;
pub(super) const BREATHER: f32 = 7.0;
/// The most that use can add to strength, stamina or constitution.
const TRAINED: f32 = 0.20;

/// Dice of their own, seeded from the world.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Dice(u64);
impl Dice {
    pub fn new(seed: u64) -> Dice {
        Dice(seed ^ 0x51AB_1E57)
    }
    pub fn u32(&mut self) -> u32 {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) as u32
    }
    /// Uniform in `0.0..1.0`.
    pub fn f(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    /// An index below `n`, or 0 when `n` is 0.
    pub fn index(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { self.u32() as usize % n }
    }
    /// An index picked by weight; none if nothing weighs anything.
    pub fn weighted(&mut self, w: &[f32]) -> Option<usize> {
        let total: f32 = w.iter().sum();
        if total <= 0.0 {
            return None;
        }
        let mut r = self.f() * total;
        for (i, v) in w.iter().enumerate() {
            r -= v;
            if r < 0.0 && *v > 0.0 {
                return Some(i);
            }
        }
        w.iter().rposition(|v| *v > 0.0)
    }
    /// A byte moved by a part of a step: whole steps always, the rest by chance.
    pub fn nudge(&mut self, v: &mut u8, by: f32, max: u8) {
        let whole = by.trunc();
        let part = f32::from(u8::from(self.chance(by.abs().fract()))) * by.signum();
        *v = (f32::from(*v) + whole + part).clamp(0.0, f32::from(max)) as u8;
    }
}

/// What a body can do, 1 being an ordinary one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Build {
    /// Harm dealt and loads carried.
    pub strength: f32,
    /// Pace, and how long before they tire.
    pub stamina: f32,
    /// How illness takes them, and how they mend.
    pub constitution: f32,
}

/// How tired someone looks, from fresh to worn out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tired {
    #[default]
    Fresh,
    Steady,
    Weary,
    Drowsy,
    WornOut,
}
impl Tired {
    pub fn of(rest: f32) -> Tired {
        match rest {
            r if r >= 62.0 => Tired::Fresh,
            r if r >= 42.0 => Tired::Steady,
            r if r >= 26.0 => Tired::Weary,
            r if r >= 13.0 => Tired::Drowsy,
            _ => Tired::WornOut,
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Tired::Fresh => "Fresh",
            Tired::Steady => "Steady",
            Tired::Weary => "Weary",
            Tired::Drowsy => "Drowsy",
            Tired::WornOut => "Worn out",
        }
    }
    /// How much of their usual pace is left.
    fn pace(self) -> f32 {
        [1.0, 1.0, 0.94, 0.86, 0.76][self as usize]
    }
}

/// Someone missed.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Grief {
    pub name: String,
    pub day: u32,
    pub close: bool,
}

/// What one person did, for their stone and the Kin panel.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Deeds {
    pub nursed: u16,
    pub caught: u16,
    pub kind: u16,
    pub rows: u16,
    pub favours: u16,
}

/// What life has done to one person.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub id: u32,
    /// What use has added to strength, stamina and constitution, of 200.
    pub trained: [u8; 3],
    pub ill: Option<super::ails::Ill>,
    /// Ailments lately over, and the day they ended: nobody catches the same twice in a row.
    pub had: Vec<(u8, u32)>,
    /// Cold and wet, spores breathed, a wound left alone, and sleep owed; each 0..=100.
    pub chill: u8,
    pub spores: u8,
    pub sore: u8,
    pub owed: u8,
    pub grief: Vec<Grief>,
    /// A small habit taken up from someone who is gone: the name of a scene.
    pub habit: String,
    /// What they make of the people who carry a Lantern, -100..=100.
    pub fond: i8,
    pub deeds: Deeds,
    /// The bed they had when last looked at, to notice losing it.
    pub bed: Option<(i32, i32)>,
    /// Running scared since this tick, or 0, and when the last fright ended.
    #[serde(skip)]
    pub scared: u64,
    #[serde(skip)]
    pub shaken: u64,
    /// Picked up after a fall, not yet looked at.
    #[serde(skip)]
    pub fell: bool,
    #[serde(skip)]
    down: bool,
    /// An illness has just taken them.
    #[serde(skip)]
    pub dying: bool,
    /// When they last ate, and how good it was.
    #[serde(skip)]
    pub fed: Option<(u64, f32)>,
    /// What brought them down last, in words.
    #[serde(skip)]
    pub blow: String,
    /// When they were last on stage, so the same person is not always at it.
    #[serde(skip)]
    pub staged: u64,
}

/// Everything about Kin life the world keeps.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Life {
    pub dice: Option<Dice>,
    pub own: Vec<Own>,
    pub stage: super::stage::Stage,
    pub grudges: Vec<super::social::Grudge>,
    pub ask: Option<super::asks::Ask>,
    /// Asks and answers so far, so the next one differs.
    pub asked: Vec<(u8, u32)>,
    /// Tick the next ask may come.
    #[serde(skip)]
    pub next_ask: u64,
    /// Asks in a row that nobody answered. Each makes the wait for the next one longer.
    #[serde(skip)]
    pub unheard: u8,
    pub passing: Vec<super::passing::Passing>,
    pub stones: Vec<super::passing::Stone>,
    pub records: Vec<super::fishing::Record>,
    /// Deaths of illness, and illnesses had and mended, for the story and the tests.
    pub lost: u32,
    /// No new cause makes anyone ill before this tick. What is catching still passes on.
    pub well: u64,
    pub sick: u32,
    pub mended: u32,
}
impl Life {
    pub fn own(&self, id: u32) -> Option<&Own> {
        self.own.iter().find(|o| o.id == id)
    }
    pub fn own_mut(&mut self, id: u32) -> &mut Own {
        let i = self.own.iter().position(|o| o.id == id).unwrap_or_else(|| {
            self.own.push(Own { id, ..Own::default() });
            self.own.len() - 1
        });
        &mut self.own[i]
    }
    pub fn dice(&mut self) -> &mut Dice {
        self.dice.get_or_insert(Dice(0))
    }
}

/// How the air feels to someone (`Game::comfort`). 0 is nothing to speak of, 0.15 makes people
/// shiver or wipe their brow, 0.4 is hard weather, and wet skin adds 0.9.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Comfort {
    pub cold: f32,
    pub hot: f32,
    /// Behind walls and a roof.
    pub snug: bool,
}

/// What someone was born with: a little from chance, a little from their traits. Read from who
/// they are, so it needs no saving and every screen agrees.
pub fn born(id: u32, traits: [Trait; 2]) -> Build {
    let roll = |salt: i32| {
        // Two throws make most people ordinary and a few remarkable.
        let h = hash2(id as i32, salt);
        ((h & 0xFF) as f32 + (h >> 8 & 0xFF) as f32) / 510.0 * 0.36 - 0.18
    };
    let mut b = Build { strength: 1.0 + roll(71), stamina: 1.0 + roll(72), constitution: 1.0 + roll(73) };
    for t in traits {
        match t {
            Trait::Strong => b.strength += 0.16,
            Trait::Nimble => b.stamina += 0.10,
            Trait::Explorer => b.stamina += 0.08,
            Trait::Stubborn => b.constitution += 0.16,
            Trait::Glutton => (b.strength, b.stamina) = (b.strength + 0.05, b.stamina - 0.08),
            Trait::Timid => b.strength -= 0.05,
            Trait::Gloomy => b.constitution -= 0.05,
            Trait::Homebody => b.constitution += 0.05,
            _ => {}
        }
    }
    b
}

/// One word for a number, for the Kin panel.
pub fn grade(v: f32) -> &'static str {
    match v {
        v if v < 0.86 => "slight",
        v if v < 0.96 => "modest",
        v if v < 1.06 => "fair",
        v if v < 1.18 => "good",
        v if v < 1.32 => "great",
        _ => "famous",
    }
}

impl Game {
    /// The body of one person: what they were born with and what use has made of it. Cheap, and
    /// safe to call for anyone, so whoever judges a fight can count on it.
    pub fn build_of(&self, k: &Kin) -> Build {
        let b = born(k.id, k.traits);
        let t = self.ext.life.own(k.id).map_or([0; 3], |o| o.trained);
        let add = |v: f32, t: u8| v + f32::from(t) / 200.0 * TRAINED;
        Build {
            strength: add(b.strength, t[0]),
            stamina: add(b.stamina, t[1]),
            constitution: add(b.constitution, t[2]),
        }
    }

    /// How cold or hot someone feels at `at`: the air there (clime.rs), the room, what they wear
    /// and whether they are wet. Ailments, scenes and the shivering all ask here.
    pub fn comfort(&self, at: P, wet: bool, garb: bool) -> Comfort {
        let w = &self.world;
        let snug = self.ext.rooms.at(at).is_some();
        let open = !snug && at.1 < w.surface_at(at.0) + 4;
        let air = self.warmth(vec2(at.0 as f32 + 0.5, at.1 as f32 + 0.5));
        let mut cold = (-0.25 - air).max(0.0) * 0.77;
        let rain = self.ext.nature.weather.rain;
        if open && rain > 0.3 && w.falls(at.0) == Falls::Rain {
            cold = cold.max(if rain > 0.45 { 0.42 } else { 0.12 });
        }
        if snug {
            cold *= 0.35;
        }
        if garb {
            cold *= 0.75;
        }
        if wet {
            cold += 0.9;
        }
        // Only the land or the deep makes anyone sweat. A fire is welcome at any hour.
        let hot = if open { w.land_warmth(at.0) > 0.3 } else { w.biome_at(at.0, at.1) == BiomeId::Ember };
        let hot = if hot { (air - 0.3).max(0.0) * 0.84 } else { 0.0 };
        Comfort { cold, hot, snug }
    }

    /// How hard Kin `i` hits and digs beside an ordinary body, tired and ill counted. The Strong
    /// trait is left out: the rules that use this already count it.
    pub fn brawn(&self, i: usize) -> f32 {
        let k = &self.kin[i];
        let strong = if k.has(Trait::Strong) { 0.16 } else { 0.0 };
        let b = self.build_of(k).strength - strong;
        let ill = f32::from(self.illness(k.id)) / 100.0;
        (1.0 + (b - 1.0) * 0.8) * (1.0 - ill * 0.35).max(0.6)
    }

    /// How fast someone goes about their work: tired, ill, near a friend or beside someone they
    /// are not speaking to.
    pub fn zeal(&self, i: usize) -> f32 {
        let k = &self.kin[i];
        self.brawn(i) * [1.0, 1.0, 0.95, 0.85, 0.72][self.tired(k) as usize] * self.company(i)
    }

    pub fn tired(&self, k: &Kin) -> Tired {
        Tired::of(k.rest)
    }

    /// Walking pace beside an ordinary, rested body. Low spirits, tiredness and illness do not
    /// pile up: the worst of them counts, so a bad day never becomes a crawl.
    pub(super) fn pace(&self, i: usize) -> f32 {
        let k = &self.kin[i];
        let b = 1.0 + (self.build_of(k).stamina - 1.0) * 0.4;
        let sad = if k.spirits < 20.0 { 0.7 } else { 1.0 };
        let ill = f32::from(self.illness(k.id)) / 100.0;
        // Running for their life or standing up for it, nobody feels their feet.
        let heat = matches!(k.gear.stance, Some((_, at, _)) if self.tick < at + 60);
        let slow = if heat { sad } else { self.tired(k).pace().min(sad).min(1.0 - ill * 0.45) };
        b * slow * if self.racing(k.id) { 1.5 } else { 1.0 }
    }

    /// How fast rest runs down: work tires, a sit does not, and stamina stretches it.
    pub(super) fn wear(&self, k: &Kin) -> f32 {
        let toil = match k.task {
            Task::Dig(_) | Task::Chop(_) | Task::Build(_) if k.arrived() => 1.1,
            Task::Rest | Task::Eat if k.arrived() => 0.7,
            _ => 1.0,
        };
        toil / self.build_of(k).stamina.max(0.6)
    }

    /// How likely someone with nothing to do is to go and sit by the fire.
    pub(super) fn sits(&self, i: usize) -> f32 {
        let k = &self.kin[i];
        match self.tired(k) {
            _ if self.poorly(i) => 0.9,
            Tired::Fresh | Tired::Steady => 0.08,
            _ => 0.5,
        }
    }

    /// Nothing to do and nobody to talk to: a few minutes with blade, bow or bare hands by the
    /// fire. It makes a fair fighter of anybody, and no more than that.
    pub(super) fn practice(&mut self, i: usize, from: P) -> bool {
        let k = &self.kin[i];
        let fit = k.rest > 45.0 && k.food > 45.0 && k.skills[4] < FAIR && !self.poorly(i);
        let fire = self.campfire_near(from);
        if !fit || self.is_night() || self.tense() || (fire.0 - from.0).abs() > 45 {
            return false;
        }
        let side = if k.id.is_multiple_of(2) { 1 } else { -1 };
        let goal = (fire.0 + side * (7 + (k.id % 5) as i32), fire.1);
        let w = &self.world;
        let near = |p: P| (p.0 - goal.0).abs() <= 2 && (p.1 - goal.1).abs() <= 4;
        let Some(r) = self.way(from, goal, 3000, |p| near(p) && path::spot(w, p.0, p.1)) else {
            return false;
        };
        let k = &mut self.kin[i];
        k.think("Left, right, step back. Again.");
        k.go(r, Task::Walk);
        k.gear.aid = Aid::Drill;
        k.gear.why = "nothing needs doing, and practice never hurt".into();
        true
    }
    /// One more swing at nothing, while the practice lasts.
    pub(super) fn drill(&mut self, i: usize) {
        let k = &mut self.kin[i];
        if k.gear.aid == Aid::Drill && k.task == Task::Idle && self.tick.is_multiple_of(48) {
            k.swing = 1.0;
            k.train(4, 0.02);
        }
    }

    /// Nobody works without a pause. After a good stint with nothing pressing they take a breather
    /// where they are, beside someone who is at ease as well if there is one close by. It is the
    /// time for a word, a stretch or a joke (`stage.rs`), so those do not wait for a day without
    /// work.
    pub(super) fn breather(&mut self, i: usize, from: P, s: Situation) -> bool {
        let (tick, id) = (self.tick, self.kin[i].id);
        let last = &mut self.kin[i].gear.breath;
        if *last == 0 {
            // Not everybody at once, on the first day or when a world is opened.
            *last = (tick + u64::from(id) * 997 % STINT).saturating_sub(STINT / 2).max(1);
        }
        if tick < *last + STINT || s.dusk || s.evening || s.night {
            return false;
        }
        if self.kin[i].follow || self.food_days() < 1.0 || self.tense() || self.trouble_near() {
            return false;
        }
        let mate = (0..self.kin.len())
            .filter(|j| *j != i && self.at_ease(*j))
            .map(|j| self.kin[j].tile())
            .filter(|p| (p.0 - from.0).abs() <= 10 && (p.1 - from.1).abs() <= 4)
            .min_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        let w = &self.world;
        let to = mate.and_then(|m| {
            self.way(from, m, 600, |p| {
                (2..=3).contains(&(p.0 - m.0).abs()) && p.1 == m.1 && path::spot(w, p.0, p.1)
            })
        });
        let k = &mut self.kin[i];
        k.gear.breath = tick;
        k.think(
            ["Five minutes. Then we go on.", "My back wants a word with me.", "That was a good stint."]
                [(tick % 3) as usize],
        );
        k.go(to.unwrap_or_default(), Task::Walk);
        k.gear.aid = Aid::Break;
        k.gear.why = "they have worked a good while and take a breather".into();
        true
    }
    /// Ill enough for others to see it.
    pub(super) fn poorly(&self, i: usize) -> bool {
        self.illness(self.kin[i].id) >= super::ails::SHOWS
    }

    /// Running from something right now.
    pub fn fleeing(&self, i: usize) -> bool {
        matches!(self.kin[i].gear.stance, Some((super::threat::Stance::Flee, at, _)) if self.tick < at + 60)
    }

    /// Once a tick, after the Kin have moved: life in all its parts.
    pub(super) fn life_tick(&mut self) {
        if self.ext.life.dice.is_none() {
            self.ext.life.dice = Some(Dice::new(self.world.seed));
        }
        for i in 0..self.kin.len() {
            if (self.tick + u64::from(self.kin[i].id) * 13).is_multiple_of(LOOK) {
                self.live(i);
            }
        }
        if self.tick.is_multiple_of(LOOK) {
            self.steered_mend();
        }
        self.fears();
        self.stage_tick();
        self.ask_tick();
        self.passing_tick();
        if self.tick.is_multiple_of(600) {
            self.grief_fades();
            let here: Vec<u32> = self
                .kin
                .iter()
                .chain(&self.ext.me)
                .chain(self.ext.guests.iter().filter_map(|g| g.me.as_ref()))
                .chain(&self.ext.wanderers)
                .map(|k| k.id)
                .collect();
            self.ext.life.own.retain(|o| here.contains(&o.id));
            self.ext.life.grudges.retain(|g| here.contains(&g.a) && here.contains(&g.b));
        }
    }

    /// One Kin, once a second: what they do leaves its mark.
    fn live(&mut self, i: usize) {
        let k = &self.kin[i];
        let (id, task, there, asleep, rest) = (k.id, k.task, k.arrived(), k.asleep, k.rest);
        let down = k.downed > 0.0;
        // An hour of hard work a day builds about a tenth of the whole in ten days.
        let gain = |t: u8, p: f32| p / (1.0 + f32::from(t) * 0.02);
        let life = &mut self.ext.life;
        let mut dice = life.dice.unwrap_or_default();
        let o = life.own_mut(id);
        match task {
            Task::Dig(_) | Task::Chop(_) | Task::Build(_) if there => {
                let by = gain(o.trained[0], 0.035);
                dice.nudge(&mut o.trained[0], by, 200);
            }
            _ if !there && !asleep => {
                let by = gain(o.trained[1], 0.025);
                dice.nudge(&mut o.trained[1], by, 200);
            }
            _ if asleep => {
                let by = gain(o.trained[2], 0.012);
                dice.nudge(&mut o.trained[2], by, 200);
            }
            _ => {}
        }
        // Sleep owed builds only when someone is kept going with nothing left.
        let owed = if asleep {
            -2.5
        } else if rest < 4.0 {
            0.4
        } else if rest > 40.0 {
            -0.3
        } else {
            0.0
        };
        dice.nudge(&mut o.owed, owed, 100);
        o.fell |= o.down && !down;
        o.down = down;
        life.dice = Some(dice);
        if !down {
            self.ail(i);
        }
        self.notice(i);
    }

    /// Plain words for how someone is, when that is what matters most about them now.
    pub(super) fn life_words(&self, k: &Kin) -> Option<(String, &'static str)> {
        if let Some(q) = self.ill(k.id).filter(|q| q.sev >= super::ails::SHOWS) {
            let label = &q.def().label;
            let resting = k.asleep || matches!(k.task, Task::Rest | Task::Sleep | Task::Idle);
            return resting.then(|| (format!("{label}: {}", q.words()), "ill"));
        }
        if k.task == Task::Idle && self.on_stage(k.id) {
            return Some(("Taking a moment".into(), "chat"));
        }
        None
    }

    /// What someone died of, for the chronicle and the stone.
    pub(super) fn last_words(&self, k: &Kin) -> String {
        let own = self.ext.life.own(k.id);
        let last = || k.memories.iter().rev().find(|m| !m.1.starts_with("We lost")).map(|m| m.1.clone());
        let words = match own {
            Some(o) if !o.dying && !o.blow.is_empty() => Some(o.blow.clone()),
            _ => last(),
        };
        words.map_or("Lost in the dark.".into(), |w| w.trim_end_matches('.').to_string() + ".")
    }

    /// For a panel: what use has added, as a share of the most it can.
    pub fn training(&self, id: u32) -> [f32; 3] {
        self.ext.life.own(id).map_or([0.0; 3], |o| o.trained.map(|t| f32::from(t) / 200.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    #[test]
    fn bodies_differ_and_are_read_the_same_everywhere() {
        let all: Vec<Build> = (0..400).map(|id| born(id, [Trait::Brave, Trait::Tidy])).collect();
        let mean = all.iter().map(|b| b.strength).sum::<f32>() / 400.0;
        assert!((mean - 1.0).abs() < 0.02, "an ordinary body is 1, not {mean}");
        let (lo, hi) = all.iter().fold((9.0f32, 0.0f32), |a, b| (a.0.min(b.strength), a.1.max(b.strength)));
        println!("strength of 400 bodies: {lo:.2} to {hi:.2}, mean {mean:.2}");
        assert!(lo < 0.88 && hi > 1.12, "they are all alike: {lo} to {hi}");
        assert_eq!(born(7, [Trait::Strong, Trait::Tidy]), born(7, [Trait::Strong, Trait::Tidy]));
        assert!(
            born(7, [Trait::Strong, Trait::Tidy]).strength > born(7, [Trait::Brave, Trait::Tidy]).strength
        );
    }

    #[test]
    fn strength_shows_in_a_blow_and_tiredness_in_a_step() {
        let mut g = Game::new(3);
        let i = g.spawn_kin(g.player.body.pos);
        g.kin[i].traits = [Trait::Tidy, Trait::Brave];
        let id = g.kin[i].id;
        let weak = g.kin_arm(i).0;
        g.ext.life.own_mut(id).trained = [200; 3];
        assert!(g.kin_arm(i).0 > weak * 1.1, "training shows: {weak} to {}", g.kin_arm(i).0);
        (g.kin[i].rest, g.kin[i].spirits) = (90.0, 80.0);
        let fresh = g.pace(i);
        g.kin[i].rest = 5.0;
        let worn = g.pace(i);
        assert!(worn < fresh * 0.8 && worn > fresh * 0.6, "{fresh} to {worn}");
        // Everything bad at once is no slower than the worst of it.
        g.kin[i].spirits = 5.0;
        assert!(g.pace(i) > fresh * 0.6);
    }

    #[test]
    fn work_builds_a_body_slowly() {
        let mut g = Game::new(4);
        g.step(&Input::default());
        let id = g.kin[0].id;
        for _ in 0..600 * 6 {
            g.kin[0].task = Task::Dig((0, 0));
            g.kin[0].route.clear();
            g.live(0);
        }
        let t = g.training(id)[0];
        println!("six days of digging without a pause: {:.0}% of what training can do", t * 100.0);
        assert!(t > 0.15 && t < 0.9, "{t}");
    }

    /// Far out to either side, with nobody or one person about, a life goes on and may end.
    #[test]
    fn far_from_home_with_nobody_or_one() {
        for x in [-250_000, 240_000] {
            for n in [0, 1] {
                let mut g = Game::new(6);
                g.step(&Input::default());
                g.kin.clear();
                g.next_tide = 99;
                g.player.teleport(vec2(x as f32 + 0.5, 10.0));
                g.keep_world();
                let y = g.world.surface_at(x);
                g.player.teleport(vec2(x as f32 + 0.5, y as f32));
                let at = g.player.body.pos;
                for _ in 0..n {
                    g.spawn_kin(at);
                }
                g.ext.life.next_ask = 1;
                for _ in 0..600 {
                    g.step(&Input::default());
                }
                if n == 1 {
                    let near = g.player.body.pos;
                    assert!(g.stage_now("echo", near, 1, 0));
                    g.sicken(0, 0);
                    for _ in 0..200 {
                        g.step(&Input::default());
                    }
                    g.lay_to_rest(0);
                    for _ in 0..900 {
                        g.step(&Input::default());
                    }
                    // The stone stands by the Hearth, where they are remembered.
                    let stone = g.ext.life.stones.first().expect("a stone stays");
                    assert!((stone.at.0 - g.world.hearth.0).abs() < 60, "the stone lies at {:?}", stone.at);
                    assert!(g.ext.life.passing.is_empty(), "the soul is long gone");
                }
            }
        }
    }
}
