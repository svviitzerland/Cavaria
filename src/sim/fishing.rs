//! Fishing. Small fish come up at once, as they always did. A bigger one is a fight: the line has
//! a tension, the fish tires and so do your arms, and all it takes is the mouse button and A and
//! D. Each fish has a character that decides what it likes to do, changes its mind as it goes,
//! and may turn into somebody else half way, so two big ones never play alike.
//!
//! `Fight::step` is a plain function of what is held down, with its own chance rolled from the
//! fish's seed. A guest runs the same function on their own screen, so the line answers at once
//! whatever the connection, and the server decides what is caught.
use super::body::DT;
use super::db::{BiomeId, ItemId, ItemKind, find_item, item, item_def};
use super::game::{Fx, Game, Sfx};
use super::guests::{Cast, Guest};
use super::kin::{Kin, Task};
use super::life::Dice;
use super::nature::Line;
use super::path::P;
use super::player::Input;
use super::stage::{Do, Kind, Play, roll, scenes};
use super::tales::{Tone, short};
use super::world::{FULL, World};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Seconds to strike once something bites.
pub const WINDOW: f32 = 0.8;
/// Seconds without a hand on the rod before a big fish simply leaves.
const PATIENCE: f32 = 7.0;
/// Seconds at full tension before the line goes.
const SNAP: f32 = 0.45;
/// For so many seconds a fish shows what it will do next.
pub const TELL: f32 = 0.6;
/// For so long the shadow of something bigger comes up from below before it takes the fish.
pub const SHADOW: f32 = 1.3;
/// How fast a bolt from the bank tears line off, in tiles a second.
const BOLT: f32 = 8.0;

/// What a hooked fish is up to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mood {
    /// Catching its breath: reel.
    #[default]
    Rest,
    /// Off to one side: lean the other way.
    Run,
    /// Straight down: hold on, reel gently.
    Dive,
    /// Sits on the bottom: wiggle the rod from side to side.
    Sulk,
    /// Out of the water: ease off until it lands.
    Jump,
    /// Shakes its head: short pulls.
    Thrash,
    /// Comes straight at you: reel fast, or it slips the hook.
    Turn,
}
impl Mood {
    pub const ALL: [Mood; 7] =
        [Mood::Rest, Mood::Run, Mood::Dive, Mood::Sulk, Mood::Jump, Mood::Thrash, Mood::Turn];
    /// How hard it pulls, and for how long.
    fn pull(self) -> f32 {
        [0.12, 1.0, 0.95, 0.6, 1.25, 1.05, 0.0][self as usize]
    }
    fn secs(self) -> (f32, f32) {
        [(1.3, 2.6), (1.4, 2.8), (1.4, 2.6), (2.4, 4.2), (0.8, 1.0), (1.0, 1.9), (0.9, 1.5)][self as usize]
    }
    /// What to do about it, in a word or two.
    pub fn tip(self) -> &'static str {
        ["Reel", "Lean away", "Hold on", "Wiggle", "Ease off", "Short pulls", "Reel fast"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Temper {
    Runner,
    Diver,
    Sulker,
    Jumper,
    Trickster,
    Bruiser,
    Dreamer,
}
#[derive(Debug, Deserialize)]
pub struct TemperDef {
    kind: Temper,
    moods: (f32, f32, f32, f32, f32, f32, f32),
    pace: f32,
    pub about: String,
}
#[derive(Debug, Deserialize)]
pub struct FishDef {
    item: String,
    pub min: f32,
    pub big: f32,
    pub giant: f32,
    pub max: f32,
    tempers: Vec<(Temper, f32)>,
    /// At home under the ice, and how it lives there.
    #[serde(default)]
    pub ice: Option<super::icefish::Haunt>,
    #[serde(skip)]
    pub id: ItemId,
}
#[derive(Debug, Deserialize)]
pub struct Bait {
    item: String,
    wait: f32,
    size: f32,
    likes: String,
    #[serde(skip)]
    pub id: ItemId,
    #[serde(skip)]
    pub fan: ItemId,
}
#[derive(Debug, Deserialize)]
pub struct Data {
    pub fish: Vec<FishDef>,
    pub tempers: Vec<TemperDef>,
    pub bait: Vec<Bait>,
    pub landings: Vec<super::landing::Landing>,
}
pub fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let mut d: Data = ron::from_str(include_str!("../../assets/data/fish.ron"))
            .unwrap_or_else(|e| panic!("fish.ron: {e}"));
        for f in &mut d.fish {
            f.id = find_item(&f.item);
        }
        for b in &mut d.bait {
            (b.id, b.fan) = (find_item(&b.item), find_item(&b.likes));
        }
        d
    })
}
pub(super) fn fish_def(it: ItemId) -> Option<(usize, &'static FishDef)> {
    data().fish.iter().enumerate().find(|f| f.1.id == it)
}

/// Pixels from nose to tail of so many kilos of this kind.
pub fn long(d: &FishDef, kg: f32) -> f32 {
    15.0 + 30.0 * ((kg - d.min) / (d.max - d.min)).clamp(0.0, 1.0).sqrt()
}

/// Something out of the ordinary that will happen during a fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Twist {
    #[default]
    None,
    /// Something bigger takes the fish, hook and all.
    Snatch,
    /// It pulls whoever holds the rod into the water.
    Pull,
}

/// A big fish on the line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fight {
    /// Its row in fish.ron, and its weight.
    pub fish: u8,
    pub kg: f32,
    /// The fish's strength left, the line's tension and slack, and your arms; each 0..1.
    pub sta: f32,
    pub ten: f32,
    pub slack: f32,
    pub arms: f32,
    /// Seconds at full tension.
    pub over: f32,
    /// Line out, in tiles, and how much there was to begin with.
    pub dist: f32,
    pub start: f32,
    pub temper: u8,
    pub mood: Mood,
    pub next: Mood,
    /// Seconds of this mood left.
    pub left: f32,
    /// Which way it pulls, and which way it will after this.
    pub side: i8,
    pub then: i8,
    /// On which side of it the angler stands.
    pub bank: i8,
    /// How far it has swum aside, and how deep it is under the surface, in tiles.
    pub off: f32,
    pub deep: f32,
    /// Moods so far, runs from the bank, and the seed of all its choices.
    pub n: u16,
    pub bolts: u8,
    pub seed: u32,
    pub t: f32,
    idle: f32,
    /// What the angler does: reeling, and leaning.
    pub reel: bool,
    pub lean: i8,
    was: i8,
    pub twist: Twist,
    pub changed: bool,
    /// Something bigger is coming up under it and has it when this mood ends.
    pub stalked: bool,
    /// At the bank and about to bolt from it, and the line that bolt still tears off, in tiles.
    pub bolting: bool,
    pub rush: f32,
    /// Friends hauling along.
    pub help: u8,
    /// Where it was hooked.
    pub hook: Vec2,
    /// Hooked through an opening in a solid lid: it stays under, and only shows itself there.
    pub lid: bool,
    /// Rows of that lid below the top of the water: the ice around a hole.
    pub under: u8,
    /// What that ice does to the fight.
    pub ice: super::icefish::Under,
}

/// What a step of a fight brought.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turned {
    /// It does something else now.
    Mood,
    /// It found new strength, and perhaps a new character.
    Second,
    /// Nearly at the bank, and off again.
    Bolt,
    Snatched,
    Pulled,
    Landed,
    Snapped,
    Slipped,
    Left,
}

impl Fight {
    pub fn new(fish: usize, kg: f32, start: f32, hook: Vec2, seed: u32) -> Fight {
        let d = &data().fish[fish];
        let w: Vec<f32> = d.tempers.iter().map(|t| t.1).collect();
        let mut dice = Dice::new(u64::from(seed));
        let pick = dice.weighted(&w).map_or(d.tempers[0].0, |n| d.tempers[n].0);
        let temper = data().tempers.iter().position(|t| t.kind == pick).unwrap_or(0) as u8;
        let mut f = Fight {
            fish: fish as u8,
            kg,
            sta: 1.0,
            arms: 1.0,
            ten: 0.3,
            dist: start,
            start,
            temper,
            side: if dice.chance(0.5) { 1 } else { -1 },
            seed,
            hook,
            ..Fight::default()
        };
        // The strike itself: it is off before it knows why.
        f.mood = if f.of().kind == Temper::Dreamer { Mood::Rest } else { Mood::Run };
        f.left = 1.2;
        f.plan();
        f
    }
    pub fn def(&self) -> &'static FishDef {
        &data().fish[(self.fish as usize).min(data().fish.len() - 1)]
    }
    pub fn of(&self) -> &'static TemperDef {
        &data().tempers[(self.temper as usize).min(data().tempers.len() - 1)]
    }
    /// 0 middling, 1 big, 2 a giant.
    pub fn size(&self) -> u8 {
        let d = self.def();
        u8::from(self.kg >= d.big) + u8::from(self.kg >= d.giant)
    }
    /// Pixels from nose to tail, for whoever draws it.
    pub fn long(&self) -> f32 {
        long(self.def(), self.kg)
    }
    /// What the one that takes it from below will weigh.
    fn thief(&self) -> f32 {
        (self.kg * (2.0 + self.rnd(5))).min(self.def().max)
    }
    /// How near that one has come, 1 at its throat, and its length in pixels.
    pub fn shadow(&self) -> Option<(f32, f32)> {
        self.stalked.then(|| ((1.0 - self.left / SHADOW).clamp(0.0, 1.0), long(self.def(), self.thief())))
    }
    /// Strength beside a fish that is just big.
    pub fn power(&self) -> f32 {
        (self.kg / self.def().big).powf(0.5).clamp(0.55, 2.4) * 1.12
    }
    /// About to do something else: the moment to read it.
    pub fn warns(&self) -> Option<Mood> {
        (self.left < TELL && self.next != self.mood).then_some(self.next)
    }
    fn rnd(&self, salt: i32) -> f32 {
        roll(self.seed, i32::from(self.n) * 16 + salt)
    }
    fn choose(&self) -> Mood {
        let m = self.of().moods;
        let mut w = [m.0, m.1, m.2, m.3, m.4, m.5, m.6];
        w[Mood::Jump as usize] += self.tempted();
        // Never the same twice running, and after three hard ones it must breathe.
        w[self.mood as usize] = 0.0;
        if self.sta < 0.4 {
            w[0] += 3.0;
        }
        if self.mood != Mood::Rest && self.n % 4 == 3 {
            return Mood::Rest;
        }
        let total: f32 = w.iter().sum();
        let mut r = self.rnd(1) * total;
        for (i, v) in w.iter().enumerate() {
            r -= v;
            if r < 0.0 {
                return Mood::ALL[i];
            }
        }
        Mood::Rest
    }
    /// Makes up its mind about what comes after this, so that it can show it.
    fn plan(&mut self) {
        self.next = self.choose();
        self.then = if self.rnd(3) < 0.6 { -self.side } else { self.side };
        // With the bank close by there is only one way to run.
        if self.next == Mood::Run && self.then == self.bank && self.dist < 4.0 {
            self.then = -self.bank;
        }
    }
    fn turn_to(&mut self, m: Mood) {
        self.n += 1;
        self.mood = m;
        let (a, b) = m.secs();
        self.left = ((a + (b - a) * self.rnd(2)) / self.of().pace).max(TELL);
        self.side = self.then;
        self.plan();
    }
    /// Where the mood takes it: aside, and up or down. What it is about to do begins early, so
    /// a jump is seen coming.
    fn swim(&mut self) {
        let v = match self.mood {
            Mood::Run => 3.0 * self.sta.max(0.3) * if self.lean == -self.side { 0.5 } else { 1.0 },
            Mood::Jump => 1.4,
            _ => 0.0,
        };
        self.off = (self.off + f32::from(self.side) * v * DT).clamp(-self.roams(), self.roams());
        if self.lid && (self.mood == Mood::Jump || self.warns() == Some(Mood::Jump)) {
            // Only an opening lets it out.
            self.off += (self.way_up() - self.off) * DT * 8.0;
        } else if v == 0.0 {
            self.off -= self.off * DT * 0.5;
        }
        let want = match self.warns().unwrap_or(self.mood) {
            Mood::Jump => 0.15,
            Mood::Thrash => 0.3,
            Mood::Rest => 0.4,
            Mood::Run | Mood::Turn => 0.7,
            Mood::Dive => 3.4,
            Mood::Sulk => 4.4,
        };
        self.deep += (want - self.deep).clamp(-3.4 * DT, 2.6 * DT);
    }

    /// The server's word on a fight this screen has been playing ahead of it. The same fish does
    /// the same things on both sides, so what is ahead here stays unless the two have drifted
    /// apart, and the bars ease over instead of jumping.
    pub fn settle(&mut self, mine: &Fight) {
        if mine.seed != self.seed {
            return;
        }
        let (word, lag) = (*self, mine.t - self.t);
        if mine.n < word.n && lag < 0.1 || !(-0.1..1.2).contains(&lag) {
            (self.reel, self.lean) = (mine.reel, mine.lean);
            return;
        }
        *self = *mine;
        let ease = |a: f32, b: f32| a + (b - a) * 0.25;
        self.sta = ease(mine.sta, word.sta);
        self.arms = ease(mine.arms, word.arms);
        self.dist = ease(mine.dist, word.dist);
        (self.help, self.kg) = (word.help, word.kg);
    }

    /// One tick. `rod` is the rod's power, 1 for the plainest.
    pub fn step(&mut self, rod: f32) -> Option<Turned> {
        self.t += DT;
        self.left -= DT;
        self.swim();
        let p = self.power() / (1.0 + (rod - 1.0) * 0.12) / (1.0 + f32::from(self.help) * 0.12);
        let away = self.mood == Mood::Run && self.lean == -self.side;
        let with = self.mood == Mood::Run && self.lean == self.side;
        let wiggle = self.lean != 0 && self.lean != self.was;
        if self.lean != 0 {
            self.was = self.lean;
        }
        self.idle = if self.reel || self.lean != 0 || self.ice.chop { 0.0 } else { self.idle + DT };
        if self.idle > PATIENCE {
            return Some(Turned::Left);
        }
        // Tension: what the fish pulls and what the arms add.
        let mut pull = self.mood.pull() * p * (0.4 + 0.6 * self.sta);
        if self.mood == Mood::Thrash {
            pull *= 0.8 + 0.5 * (self.t * 17.0 + self.seed as f32 % 7.0).sin().abs();
        }
        let lean = if away {
            0.72
        } else if with {
            1.2
        } else {
            1.0
        };
        // Giving line always saves it, unless you lean the wrong way as well.
        let want = if self.reel { 0.34 + pull * 0.66 } else { (pull * 0.5).min(0.92) } * lean;
        // Nothing pulls a fish through a hole it does not fit.
        let want = if self.ice.stuck && self.reel { want + 0.2 } else { want };
        self.ten += (want - self.ten) * (DT * 3.6);
        self.ten = self.ten.clamp(0.0, 1.05);
        self.over = if self.ten >= self.holds() { self.over + DT } else { (self.over - DT).max(0.0) };
        if self.over > SNAP {
            return Some(Turned::Snapped);
        }
        // Slack: a fish that swims at you shakes the hook if nobody takes up the line.
        let loose = self.mood == Mood::Turn && !self.reel;
        self.slack = (self.slack + if loose { DT * 0.85 } else { -DT * 0.9 }).clamp(0.0, 1.0);
        if self.slack >= 1.0 {
            return Some(Turned::Slipped);
        }
        // Arms tire on a hard pull and come back in a breath.
        let hard = self.reel && self.ten > 0.6;
        self.arms = (self.arms + if hard { -DT * 0.11 } else { DT * 0.16 }).clamp(0.0, 1.0);
        let grip = if self.arms > 0.15 { 1.0 } else { 0.45 };
        // The line comes in, or goes out.
        let reel = if self.reel { 2.7 * grip * (1.0 - pull * 0.6).max(0.12) } else { 0.0 };
        let run = match self.mood {
            // Towards the bank it takes no line.
            Mood::Run if self.side == self.bank => 0.2,
            Mood::Run => 2.4 * p * self.sta * if away { 0.35 } else { 1.0 },
            Mood::Dive => 1.3 * p * self.sta,
            Mood::Turn => -2.0,
            Mood::Sulk => 0.0,
            _ => 0.2,
        };
        let reel = if self.mood == Mood::Sulk { reel * 0.2 } else { reel };
        let rush = self.rush.min(BOLT * DT);
        self.rush -= rush;
        self.dist = (self.dist + rush + (run - reel) * DT).clamp(0.6, self.start + 9.0);
        // The fish tires against the line, and faster when it is turned.
        let mut tire = self.ten * 0.105 / p;
        if away {
            tire *= 1.9;
        }
        if self.mood == Mood::Jump && !self.reel {
            tire = 0.12 / p;
        }
        if self.mood == Mood::Rest {
            tire = if self.reel { 0.03 } else { -0.03 };
        }
        self.under_ice();
        self.sta = (self.sta - tire * DT).clamp(0.0, 1.0);
        if self.mood == Mood::Sulk && wiggle && !self.stalked {
            // It stirs sooner, and still shows first what it will do.
            self.left = (self.left - 0.7).max(self.left.min(TELL));
            self.sta = (self.sta - 0.03).max(0.0);
        }
        if !self.changed && self.sta < 0.5 {
            self.changed = true;
            if self.twist == Twist::Snatch {
                // Something bigger has seen it. There is just time to get it ashore.
                self.stalked = true;
                (self.next, self.left) = (Mood::Dive, SHADOW);
            } else if self.size() > 0 {
                // Half way it thinks better of it, and may go about things quite differently.
                self.sta = (self.sta + 0.12).min(1.0);
                self.temper = (self.rnd(6) * data().tempers.len() as f32) as u8;
                if !self.bolting {
                    self.plan();
                    self.left = self.left.max(TELL);
                }
                return Some(Turned::Second);
            }
        }
        if self.dist <= 0.8 && !self.bolting && self.rush <= 0.0 {
            if self.sta <= 0.35 || self.bolts == 2 {
                return Some(Turned::Landed);
            }
            if !self.stalked {
                // At the bank it gathers itself once more, for all to see.
                self.bolting = true;
                (self.next, self.then, self.left) = (Mood::Run, -self.bank, TELL);
            }
        }
        if self.left <= 0.0 {
            if std::mem::take(&mut self.stalked) {
                self.bolting = false;
                self.kg = self.thief();
                self.sta = 0.8;
                self.turn_to(Mood::Dive);
                return Some(Turned::Snatched);
            }
            if std::mem::take(&mut self.bolting) {
                self.bolts += 1;
                self.rush = 2.5 + self.rnd(7) * 2.0;
                self.then = -self.bank;
                self.turn_to(Mood::Run);
                return Some(Turned::Bolt);
            }
            let to = self.next;
            self.turn_to(to);
            if self.twist == Twist::Pull && self.mood == Mood::Run && self.t > 2.5 {
                self.twist = Twist::None;
                return Some(Turned::Pulled);
            }
            return Some(Turned::Mood);
        }
        None
    }

    /// Where the fish is, from where it was hooked: towards the angler as the line comes in, or
    /// towards the opening in a lid, off to a side on a run, down on a dive and up in the air on a
    /// jump. `top` is the surface or the underside of the lid.
    fn place(&self, hand: Vec2, top: f32) -> Vec2 {
        let out = (self.dist / self.start).clamp(0.0, 1.6);
        let sway = (self.t * 1.7).sin() * 0.35;
        let x = if self.lid {
            self.hook.x + (sway * 0.4 + self.off) * out.min(1.0)
        } else {
            self.hook.x + (hand.x - self.hook.x) * (1.0 - out) * 0.8 + sway + self.off
        };
        if self.mood == Mood::Jump {
            let (a, b) = Mood::Jump.secs();
            let part = (self.left / ((a + b) * 0.5)).clamp(0.0, 1.0);
            // Under a lid it comes up through the opening, and not far out of it.
            let high = if self.lid { f32::from(self.under) + self.leaps() } else { 1.7 };
            return vec2(x, top - high * 4.0 * part * (1.0 - part));
        }
        vec2(x, top + self.deep)
    }
}

/// How far below its float a hook hangs, in tiles.
const HANGS: f32 = 3.0;

/// The way of a line in the water: where it goes in, straight down from there through a lid, and its end.
struct Reach([Vec2; 3]);
impl Reach {
    fn float(at: Vec2) -> Reach {
        let hook = at + vec2(0.0, HANGS);
        // From just over the water, or a float that dips would let go of the ice around it.
        Reach([at - vec2(0.0, 0.5), hook, hook])
    }
    /// The line of somebody whose middle is at `body`, from the tip of their rod.
    fn of(w: &World, l: &Line, body: Vec2) -> Reach {
        let Some(f) = &l.fight else { return Reach::float(l.bobber) };
        if f.lid {
            return Reach([f.hook, f.hook + vec2(0.0, f32::from(f.under) + 0.6), l.bobber]);
        }
        let top = surface(w, l.bobber).unwrap_or(l.bobber.y);
        let tip = body + vec2((l.bobber.x - body.x).signum() * 1.3, -1.1);
        let into = tip.lerp(l.bobber, ((top - tip.y) / (l.bobber.y - tip.y).max(0.1)).clamp(0.0, 1.0));
        Reach([into, into, l.bobber])
    }
    fn through(&self, (x, y): P) -> bool {
        self.0.windows(2).any(|p| {
            let n = (p[0].distance(p[1]) * 4.0).ceil().clamp(1.0, 200.0) as i32;
            (0..=n).any(|i| {
                let q = p[0].lerp(p[1], i as f32 / n as f32);
                (q.x.floor() as i32, q.y.floor() as i32) == (x, y)
            })
        })
    }
}

/// Where a line cast from the bank at `feet` lies: on open water some steps ahead, or closer by when that is
/// all there is.
pub fn floats(w: &World, feet: Vec2, dir: f32) -> Option<Vec2> {
    [4.4, 3.4, 2.4].into_iter().find_map(|far| {
        let x = feet.x + dir * far;
        let top = surface(w, vec2(x, feet.y - 0.5))?;
        let open = (feet.y.floor() as i32 - 1..top.floor() as i32).all(|y| !w.solid(x.floor() as i32, y));
        open.then_some(vec2(x, top))
    })
}

/// The best of its kind so far.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    pub it: ItemId,
    pub kg: f32,
    pub who: String,
    pub day: u32,
    /// How many the colony has landed.
    pub n: u32,
}

/// How fast a cast float falls, in tiles a second squared.
const GRAVITY: f32 = 30.0;

/// The surface of the water at or a little under `p`.
pub fn surface(w: &World, p: Vec2) -> Option<f32> {
    let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
    let mut y = (y..y + 8).find(|y| w.liquid(x, *y).0 > 0)?;
    for _ in 0..40 {
        if w.liquid(x, y - 1).0 == 0 {
            break;
        }
        y -= 1;
    }
    Some(y as f32 + 1.0 - f32::from(w.liquid(x, y).0) / f32::from(FULL))
}

/// Where a hooked fish is, between the banks and above the bed of its water.
fn swims(w: &World, f: &mut Fight, hand: Vec2) -> Vec2 {
    let wet = |x: f32, y: f32| w.liquid(x.floor() as i32, y.floor() as i32).0 >= 20;
    // The surface where it was hooked, or the underside of the lid.
    let top =
        if f.lid { f.hook.y + f32::from(f.under) + 0.6 } else { surface(w, f.hook).unwrap_or(f.hook.y) };
    let p = f.place(hand, top);
    let row = top + 0.3;
    let mut x = f.hook.x;
    let on = (p.x - x).signum() * 0.25;
    while (p.x - x).abs() > 0.25 && wet(x + on, row) {
        x += on;
    }
    if (p.x - x).abs() <= 0.25 {
        x = p.x;
    }
    if p.y <= row {
        return vec2(x, p.y);
    }
    let mut y = row;
    while y < p.y && wet(x, y + 0.25) {
        y += 0.25;
    }
    // On the bed it lies, and does not sink any further into it.
    f.deep -= (p.y - y).max(0.0);
    vec2(x, y.min(p.y))
}

/// One tick of a fight on a screen that only follows it. How it ends, others say.
fn play_on(w: &World, line: &mut Line, hand: Vec2, rod: f32) {
    let Some(f) = &mut line.fight else { return };
    let before = *f;
    f.bank = if hand.x < f.hook.x { -1 } else { 1 };
    f.feel(w);
    if matches!(f.step(rod), Some(Turned::Landed | Turned::Snapped | Turned::Slipped | Turned::Left)) {
        *f = before;
    }
    line.bobber = swims(w, f, hand);
}

/// Weights are told to the gram only when they are small.
pub fn kilos(kg: f32) -> String {
    if kg < 10.0 { format!("{kg:.1} kg") } else { format!("{kg:.0} kg") }
}

impl Game {
    /// What is on the hook as bait: the item in the slot after the rod.
    pub fn bait(&self) -> Option<&'static Bait> {
        let s = self.player.bag.0.get(self.player.sel + 1)?.as_ref()?;
        data().bait.iter().find(|b| b.id == s.id)
    }

    /// While a big fish is on, A and D lean on the rod and the button reels. Returns what is left
    /// of the controls for the legs, or nothing if there is no fight.
    pub(super) fn angle(&mut self, input: &Input) -> Option<Input> {
        let f = self.ext.nature.line.as_mut()?.fight.as_mut()?;
        f.reel = input.main;
        f.lean = if input.x > 0.3 {
            1
        } else if input.x < -0.3 {
            -1
        } else {
            0
        };
        // The other hand is free for the ice.
        f.ice.chop = input.alt && f.snagged();
        Some(Input { aim: input.aim, call_hit: input.call_hit, ..Input::default() })
    }
    /// A guest's own screen: the fight goes on without waiting for the server's word.
    pub fn guess_fight(&mut self) {
        let rod = self.rod_power().map_or(1.0, |r| r.1);
        let hand = self.player.body.center();
        if let Some(line) = &mut self.ext.nature.line {
            play_on(&self.world, line, hand, rod);
        }
    }
    /// The lines of the other players go on as well until the next word about them.
    pub fn guess_casts(&mut self) {
        for c in &mut self.ext.casts {
            let Some(line) = &mut c.line else { continue };
            if line.fight.is_some() {
                if let Some(k) = self.kin.iter().find(|k| k.id == c.who) {
                    play_on(&self.world, line, k.body.center(), 1.0);
                }
            } else if c.floats {
                if super::icefish::fast(&self.world, line).is_none() {
                    line.wait -= DT;
                }
            } else if line.vel.y != 0.0 || !super::icefish::slide(&self.world, line) {
                line.vel.y += GRAVITY * DT;
                line.bobber += line.vel * DT;
            }
        }
    }

    pub(super) fn fish(&mut self, input: &Input) {
        if !input.main_hit {
            return;
        }
        let at = self.player.body.center();
        let Some(line) = self.ext.nature.line else {
            if self.ext.nature.coming.is_some() {
                return;
            }
            // Cast in an arc toward the cursor.
            let hand = at + vec2(f32::from(self.player.facing) * 0.5, -0.4);
            let to = input.aim - hand;
            let v = if to.length() < 14.0 {
                // Within reach it comes down where it was meant to, even in a gap one tile wide.
                let t = 0.26 + to.length() * 0.025;
                vec2(to.x / t, to.y / t - GRAVITY * 0.5 * t)
            } else {
                to.normalize_or_zero() * (7.0 + to.length() * 1.1).min(20.0) + vec2(0.0, -5.0)
            };
            self.ext.nature.line = Some(Line { bobber: hand, vel: v, wait: 99.0, ..Line::default() });
            self.ext.nature.floating = false;
            self.ext.nature.flight = 0.0;
            self.fx_at(Sfx::Cast, at);
            self.player.swing = 1.0;
            return;
        };
        if line.fight.is_some() || self.breaks_skin(&line) {
            return;
        }
        self.ext.nature.line = None;
        if !self.ext.nature.floating && line.vel.y == 0.0 {
            // Off the ice again.
            return;
        }
        self.fx_at(Sfx::Splash, line.bobber);
        if !self.ext.nature.floating {
            return;
        }
        if line.wait > 0.0 {
            self.say(at - vec2(0.0, 1.6), "Too soon", [200, 210, 230]);
            return;
        }
        self.hook(line);
    }

    /// Something bit and the strike was in time.
    fn hook(&mut self, line: Line) {
        let at = self.player.body.center();
        let mut what = line.who.map_or_else(|| self.catch(line), |n| data().fish[usize::from(n)].id);
        let bait = self.bait();
        if let Some(b) = bait {
            self.player.bag.take_slot(self.player.sel + 1, 1);
            // Someone came for exactly this. Under the ice that was settled before the bite.
            if line.who.is_none()
                && (fish_def(what).is_some() && b.fan == item::EMBERLING && line.lava
                    || fish_def(what).is_some() && !line.lava && b.fan != item::EMBERLING)
            {
                let lives = self.lives_here(line, b.fan);
                if lives && self.ext.life.dice().chance(0.55) {
                    what = b.fan;
                }
            }
        }
        self.fx.push(Fx::Burst { at: line.bobber, color: [170, 210, 240], n: 14, up: 4.0 });
        let Some((n, d)) = fish_def(what) else {
            self.comes_up(what, 0.0, line);
            return;
        };
        let kg = self.weigh(d, line, bait.map_or(0.0, |b| b.size));
        if kg < d.big * 0.45 {
            self.comes_up(what, kg, line);
            return;
        }
        let mut dice = self.ext.life.dice.unwrap_or_default();
        let reach = line.bobber.distance(at).clamp(3.5, 11.0);
        let start = reach * if kg < d.big { 0.8 } else { 1.0 };
        let mut f = Fight::new(n, kg, start, line.bobber, dice.u32());
        f.twist = match dice.f() {
            r if r < 0.12 && kg < d.giant => Twist::Snatch,
            r if r < 0.30 && kg >= d.big => Twist::Pull,
            _ => Twist::None,
        };
        self.lay_lid(&mut f);
        self.ext.life.dice = Some(dice);
        self.fx_at(Sfx::Nibble, line.bobber);
        if kg >= d.giant {
            // It lets itself be known.
            self.fx.push(Fx::Shake(0.25));
            self.fx.push(Fx::Ring { at: line.bobber, r: 6.0, color: [0.35, 0.55, 0.75], ping: false });
            self.fx_at(Sfx::Growl, line.bobber);
            self.say(line.bobber - vec2(0.0, 1.8), "The water goes dark", [150, 200, 240]);
        } else {
            self.say(at - vec2(0.0, 1.8), f.of().about.clone(), [190, 220, 245]);
        }
        self.ext.nature.line = Some(Line { fight: Some(f), ..line });
        if kg >= d.big {
            self.call_haulers(false);
        }
    }

    /// The pack takes what came up, or the ground does.
    pub(super) fn bring_in(&mut self, what: ItemId, n: u32) {
        let at = self.player.body.center();
        self.ext.nature.fished += 1;
        self.fx.push(Fx::Got { id: what, n });
        self.fx_at(Sfx::Pickup, at);
        let left = self.player.bag.add(what, n);
        self.drop_item(at, what, left);
    }

    /// Writes a catch down. True if it is the biggest of its kind, and not the first ever.
    pub(super) fn record(&mut self, it: ItemId, kg: f32, who: &str) -> bool {
        let new = Record { it, kg, who: who.into(), day: self.day, n: 1 };
        let Some(r) = self.ext.life.records.iter_mut().find(|r| r.it == it) else {
            self.ext.life.records.push(new);
            return fish_def(it).is_some_and(|f| kg >= f.1.big);
        };
        let n = r.n + 1;
        let best = kg > r.kg;
        if best {
            *r = new;
        }
        r.n = n;
        best
    }

    /// How big it is: mostly small, now and then not. Bait, the rod, the hour, rain and deep water
    /// all bring bigger ones, and a puddle holds no giants.
    fn weigh(&mut self, d: &FishDef, line: Line, bait: f32) -> f32 {
        let (x, y) = (line.bobber.x.floor() as i32, line.bobber.y.floor() as i32);
        let pool = self.pool_size(x, y, line.lava, 160);
        let deep = (1..=6).take_while(|d| self.world.liquid(x, y + d).0 >= FULL / 2).count() as f32;
        let power = self.rod_power().map_or(1.0, |r| r.1);
        let mut b = bait + deep * 0.04 + (power - 1.0) * 0.12;
        b += if self.twilight() { 0.15 } else { 0.0 };
        b += if self.ext.nature.weather.rain > 0.3 && self.near_sky() { 0.12 } else { 0.0 };
        let dice = self.ext.life.dice();
        let r = 1.0 - (1.0 - dice.f()).powf(1.0 + b);
        let f = dice.f();
        let cap = match pool {
            0..=29 => 0.62,
            30..=79 => 0.955,
            _ => 1.0,
        };
        let within = |a: f32, b: f32| a + (b - a) * f * f;
        match r.min(cap) {
            r if r < 0.70 || pool < 12 => within(d.min, d.big * 0.44),
            r if r < 0.88 => within(d.big * 0.45, d.big),
            r if r < 0.978 => within(d.big, d.giant),
            _ => within(d.giant, d.max),
        }
    }

    /// Friends nearby with nothing better to do come running for a big one.
    /// `sure`: they are needed now, and not only for the fun of it.
    pub(super) fn call_haulers(&mut self, sure: bool) {
        let at = self.player.body.pos;
        let me = self.player.body.tile();
        if self.tense() || !sure && !self.ext.life.dice().chance(0.6) {
            return;
        }
        let mut near: Vec<usize> = (0..self.kin.len())
            .filter(|i| self.at_ease(*i) && self.kin[*i].body.pos.distance(at) < 22.0)
            .collect();
        near.sort_by(|a, b| {
            self.kin[*a].body.pos.distance(at).total_cmp(&self.kin[*b].body.pos.distance(at))
        });
        let mut taken = vec![me];
        // At a hole in the ice they stay behind the angler: the far rim may have to go.
        let hole = self.ext.nature.line.and_then(|l| l.fight).filter(|f| f.under > 0).map(|f| f.hook.x);
        let ahead = hole.map_or(0, |x| if x < at.x { -1 } else { 1 });
        for (n, i) in near.into_iter().take(2).enumerate() {
            let w = &self.world;
            let from = self.kin[i].tile();
            let r = self.way(from, me, 2500, |p| {
                (p.0 - me.0).abs() <= 1 + n as i32
                    && p.1 == me.1
                    && (p.0 - me.0) * ahead <= 0
                    && !taken.contains(&p)
                    && super::path::spot(w, p.0, p.1)
            });
            if let Some(r) = r {
                taken.push(r.last().copied().unwrap_or(from));
                let say = ["Hold on! I am coming!", "Do not let go! I will hold YOU!"][n % 2];
                self.kin[i].go(r, Task::Walk);
                self.kin[i].think(say);
            }
        }
    }
    /// Those who came stay and pull. Returns how many.
    fn haulers(&mut self) -> u8 {
        let at = self.player.body.pos;
        let (tick, dir) = (self.tick, self.player.facing);
        let mut n = 0;
        let mut pull = vec![];
        for k in &mut self.kin {
            let here = (k.body.pos.x - at.x).abs() < 2.6 && (k.body.pos.y - at.y).abs() < 0.6;
            if n < 2 && here && k.arrived() && k.task == Task::Idle && k.downed <= 0.0 && !k.asleep {
                n += 1;
                k.wait = k.wait.max(0.3);
                k.facing = dir;
                if (tick + u64::from(k.id) * 11).is_multiple_of(66) {
                    pull.push(k.id);
                }
            }
        }
        for id in pull {
            self.act(id, Do::Tug, 1.1);
        }
        n
    }

    pub(super) fn rod_power(&self) -> Option<(ItemId, f32)> {
        let s = self.player.held()?;
        match item_def(s.id).kind {
            ItemKind::Rod(p) => Some((s.id, p)),
            _ => None,
        }
    }

    /// Whether this kind can be met in this water.
    fn lives_here(&self, line: Line, it: ItemId) -> bool {
        let (x, y) = (line.bobber.x as i32, line.bobber.y as i32);
        let deep = self.world.layer_index(y) >= 2;
        match it {
            item::EMBERLING => line.lava,
            item::GLOWFIN => {
                matches!(self.world.biome_at(x, y), BiomeId::Glowmoss | BiomeId::Chime | BiomeId::Drowned)
            }
            item::DEEPFISH => deep || self.world.biome_at(x, y) == BiomeId::Drowned,
            item::TROUT => {
                self.world.biome_at(x, y) == BiomeId::Surface && matches!(self.world.climate_at(x), 0 | 2)
            }
            item::SMELT | item::BURBOT | item::RIME_PIKE => self.ice_hole(line.bobber).is_some(),
            _ => true,
        }
    }

    /// What one of the Kin brings up from the bank at `at`.
    pub(super) fn shore_fish(&mut self, at: P, dir: i8) -> ItemId {
        let water = vec2((at.0 + i32::from(dir) * 2) as f32 + 0.5, at.1 as f32 + 1.5);
        let line = Line { bobber: water, ..Line::default() };
        let kinds = [
            item::TROUT,
            item::MUDCAT,
            item::GLOWFIN,
            item::DEEPFISH,
            item::SMELT,
            item::BURBOT,
            item::RIME_PIKE,
        ];
        let w: Vec<f32> = kinds
            .iter()
            .map(|k| if self.lives_here(line, *k) { if *k == item::MUDCAT { 1.0 } else { 2.0 } } else { 0.0 })
            .collect();
        self.ext.life.dice().weighted(&w).map_or(item::MUDCAT, |n| kinds[n])
    }
    /// The hour when fish are hungriest: around dawn and dusk.
    pub(super) fn twilight(&self) -> bool {
        let (t, n) = (self.time, self.night_start());
        !(0.08..=0.95).contains(&t) || (t > n - 0.08 && t < n + 0.03)
    }

    /// What comes up depends on the water, the rod and luck.
    pub(super) fn catch(&mut self, line: Line) -> ItemId {
        let power = self.rod_power().map_or(1.0, |r| r.1);
        if line.lava {
            return *self.rng.pick(&[item::EMBERLING, item::EMBERLING, item::EMBERLING, item::OBSIDIAN]);
        }
        let luck = self.luck();
        let r = self.rng.f();
        if r < 0.08 + luck * 0.04 {
            return item::CRATE;
        }
        if r < 0.095 + luck * 0.05 + power * 0.003 {
            return item::OLD_MAP;
        }
        if self.rng.chance(0.10 / power) {
            return item::OLD_BOOT;
        }
        let (x, y) = (line.bobber.x as i32, line.bobber.y as i32);
        let biome = self.world.biome_at(x, y);
        let deep = self.world.layer_index(y) >= 2;
        let f = self.rng.f();
        match biome {
            BiomeId::Glowmoss | BiomeId::Chime => {
                if f < 0.7 {
                    item::GLOWFIN
                } else {
                    item::MUDCAT
                }
            }
            BiomeId::Drowned => {
                if f < 0.8 {
                    item::DEEPFISH
                } else {
                    item::GLOWFIN
                }
            }
            _ if deep => {
                if f < 0.7 {
                    item::DEEPFISH
                } else {
                    item::MUDCAT
                }
            }
            BiomeId::Surface if matches!(self.world.climate_at(x), 0 | 2) && f < 0.6 => item::TROUT,
            _ => item::MUDCAT,
        }
    }

    /// Does a fish fight on a line of anybody through this column? That keeps a hole in the ice open (ice.rs). A line
    /// that only waits does not: the hole skins over around it.
    pub(super) fn line_in(&self, x: i32) -> bool {
        let guests = self.ext.guests.iter().filter_map(|g| g.line);
        guests.chain(self.ext.nature.line).any(|l| {
            // A fish hooked through a lid swims about under it, and the line still runs down through the opening.
            l.fight.is_some_and(|f| (if f.lid { f.hook } else { l.bobber }).x.floor() as i32 == x)
        })
    }
    /// Whose lines run through this spot of the water, or of the ice on it: the people who play and the Kin who
    /// fish, by the figure they are. A line keeps a hole in the ice open (ice.rs).
    pub fn lines_through(&self, spot: P) -> Vec<u32> {
        let w = &self.world;
        let id = |k: &Option<Kin>| k.as_ref().map_or(0, |k| k.id);
        let own = |l: Line| (id(&self.ext.me), Reach::of(w, &l, self.player.body.center()));
        let guest = |g: &Guest| Some((id(&g.me), Reach::of(w, &g.line?, g.player.body.center())));
        // On a guest's screen the others are known by what is told of them.
        let cast = |c: &Cast| {
            let k = self.kin.iter().find(|k| k.id == c.who)?;
            Some((c.who, Reach::of(w, &c.line?, k.body.center())))
        };
        let kin = |p: &Play| {
            let fishes = p.begun && scenes()[p.scene].kind == Kind::Shore;
            let at = floats(w, p.at, f32::from(p.dir)).filter(|_| fishes)?;
            Some((*p.cast.first()?, Reach::float(at)))
        };
        let players = self.ext.nature.line.map(own).into_iter();
        let players = players.chain(self.ext.guests.iter().filter_map(guest));
        let all = players.chain(self.ext.casts.iter().filter_map(cast));
        let all = all.chain(self.ext.life.stage.plays.iter().filter_map(kin));
        all.filter(|l| l.1.through(spot)).map(|l| l.0).collect()
    }
    /// A gap with water in it, or right under it.
    fn gap(&self, x: i32, y: i32) -> bool {
        !self.world.solid(x, y) && (self.world.liquid(x, y).0 >= 20 || self.world.liquid(x, y + 1).0 >= 20)
    }
    /// Tells a fight what lies over the water it was hooked in.
    pub(super) fn lay_lid(&self, f: &mut Fight) {
        f.lid = self.lidded(f.hook);
        f.under = self.ice_hole(f.hook).map_or(0, |o| o.thick as u8);
    }
    /// The hole in the ice that a float at `at` lies in.
    pub(super) fn ice_hole(&self, at: Vec2) -> Option<super::ice::Opening> {
        self.opening(at.x.floor() as i32, at.y.floor() as i32)
    }
    /// Whether the water at `at` lies under a lid, open only here: any gap one tile wide, or a hole
    /// in the ice.
    fn lidded(&self, at: Vec2) -> bool {
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        // The lid is level with the water in the opening, or one above it.
        [y - 1, y].iter().any(|y| self.world.solid(x - 1, *y) && self.world.solid(x + 1, *y))
            || self.ice_hole(at).is_some()
    }

    /// Counts connected cells of the same liquid, up to a cap.
    pub fn pool_size(&self, x: i32, y: i32, lava: bool, cap: usize) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![(x, y)];
        while let Some((x, y)) = todo.pop() {
            if seen.len() >= cap || seen.contains(&(x, y)) {
                continue;
            }
            let (a, l) = self.world.liquid(x, y);
            if a < 10 || l != lava {
                continue;
            }
            seen.insert((x, y));
            todo.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
        seen.len()
    }

    /// Seconds until a bite: the rod, bait, rain, the hour, the water and the Angler charm.
    pub(super) fn bite_wait(&mut self, at: Vec2, lava: bool) -> f32 {
        let power = self.rod_power().map_or(1.0, |r| r.1);
        let size = self.pool_size(at.x.floor() as i32, at.y.floor() as i32, lava, 300);
        let mut p = power * (size as f32 / 100.0).clamp(0.45, 1.0);
        if self.twilight() {
            p *= 1.3;
        }
        if self.ext.nature.weather.rain > 0.3 && self.near_sky() {
            p *= 1.2;
        }
        if self.player.charm(super::db::Charm::Angler) {
            p *= 1.5;
        }
        let bait = self.bait().map_or(1.0, |b| b.wait);
        (self.rng.range(5.0, 25.0) / p * bait).max(1.2)
    }

    pub(super) fn line_tick(&mut self) {
        self.coming_tick();
        let Some(mut line) = self.ext.nature.line else { return };
        let me = self.player.body.center();
        let rod = self.rod_power();
        if rod.is_none() || self.player.dead > 0.0 || line.bobber.distance(me) > 30.0 {
            self.ext.nature.line = None;
            return;
        }
        let (bx, by) = (line.bobber.x.floor() as i32, line.bobber.y.floor() as i32);
        if !self.ext.nature.floating {
            if line.vel.y == 0.0 {
                self.lie_on(line);
                return;
            }
            self.ext.nature.flight += DT;
            line.vel.y += GRAVITY * DT;
            line.bobber += line.vel * DT;
            let (a, lava) = self.world.liquid(bx, by);
            if a >= 20 {
                if lava && rod.is_some_and(|r| r.0 != item::ROD_EMBER) {
                    self.ext.nature.line = None;
                    self.fx.push(Fx::Burst { at: line.bobber, color: [255, 140, 60], n: 10, up: 3.0 });
                    self.say(me - vec2(0.0, 1.6), "The line burnt through", [255, 170, 120]);
                    return;
                }
                // Down through an opening it stays under the opening, and does not drift off
                // below the lid.
                let back = bx - line.vel.x.signum() as i32;
                if let Some(x) = [bx, back].into_iter().find(|x| !self.world.solid(*x, by - 1)) {
                    line.bobber.x = line.bobber.x.clamp(x as f32 + 0.1, x as f32 + 0.9);
                }
                line.vel = Vec2::ZERO;
                line.lava = lava;
                self.next_bite(&mut line);
                self.ext.nature.floating = true;
                self.fx_at(Sfx::Splash, line.bobber);
                self.fx.push(Fx::Burst { at: line.bobber, color: [170, 210, 240], n: 8, up: 2.0 });
            } else if self.world.solid(bx, by)
                && let Some(x) = [bx, bx - 1, bx + 1].into_iter().find(|x| self.gap(*x, by))
            {
                // On the rim of an opening: it tips over the edge.
                line.bobber = vec2(x as f32 + 0.5, by as f32 + 0.1);
                line.vel = vec2(0.0, 3.0);
            } else if (self.world.solid(bx, by) || self.ext.nature.flight > 3.0) && !self.skids(&mut line) {
                self.ext.nature.line = None;
                self.fx.push(Fx::Burst { at: line.bobber, color: [200, 190, 170], n: 4, up: 1.0 });
                return;
            }
            self.ext.nature.line = Some(line);
            return;
        }
        if line.fight.is_some() {
            self.fight_on(line, rod.map_or(1.0, |r| r.1));
            return;
        }
        if self.frozen_in(&line) {
            return;
        }
        // Floating: ride the top of the water. A float that trembles may be a hair above it.
        let (_, mut y) = super::icefish::cell(line.bobber);
        let by = y;
        while self.world.liquid(bx, y - 1).0 > 0 && y > by - 4 {
            y -= 1;
        }
        let (a, _) = self.world.liquid(bx, y);
        if a == 0 {
            self.ext.nature.line = None;
            return;
        }
        let before = line.wait;
        line.wait -= DT;
        if before > 0.0 && line.wait <= 0.0 {
            self.bites(&line);
        }
        if line.wait < -line.bite().window() {
            self.say(line.bobber - vec2(0.0, 1.0), "It got away", [200, 210, 230]);
            self.next_bite(&mut line);
        }
        let level = y as f32 + 1.0 - f32::from(a) / f32::from(FULL);
        line.bobber.y = level + 0.05 + line.ride(self.tick);
        self.ext.nature.line = Some(line);
    }

    /// One tick of a fight, and what comes of it.
    fn fight_on(&mut self, mut line: Line, rod: f32) {
        let Some(mut f) = line.fight else { return };
        let me = self.player.body.center();
        f.help = self.haulers();
        // Something bit back, or they chose to let go.
        if self.player.freshly_hurt() {
            self.ext.nature.line = None;
            self.say(me - vec2(0.0, 1.6), "You let go", [200, 210, 230]);
            return;
        }
        self.player.facing = if line.bobber.x >= me.x { 1 } else { -1 };
        f.bank = if me.x < f.hook.x { -1 } else { 1 };
        self.below_ice(&mut f);
        let out = f.step(rod);
        line.bobber = swims(&self.world, &mut f, me);
        line.fight = Some(f);
        self.ext.nature.line = Some(line);
        let Some(out) = out else { return };
        let above = line.bobber - vec2(0.0, 2.6);
        match out {
            Turned::Mood => {
                if matches!(f.mood, Mood::Jump | Mood::Thrash | Mood::Run) {
                    self.fx_at(Sfx::Splash, line.bobber);
                    let n = 6 + 8 * u32::from(f.mood == Mood::Jump);
                    self.fx.push(Fx::Burst { at: line.bobber, color: [190, 224, 246], n, up: 4.0 });
                }
            }
            // It has found its strength again, or bolts from the bank: the water says so.
            Turned::Second | Turned::Bolt => {
                self.fx_at(Sfx::Splash, line.bobber);
                self.fx.push(Fx::Burst { at: line.bobber, color: [214, 236, 250], n: 18, up: 6.0 });
            }
            Turned::Snatched => {
                self.say(above, "Something bigger took it", [255, 170, 120]);
                self.fx.push(Fx::Shake(0.3));
                self.fx_at(Sfx::Growl, line.bobber);
            }
            Turned::Pulled => {
                let mut m = self.player.motion();
                m.vel = vec2((line.bobber.x - me.x).signum() * 9.0, -7.0);
                (m.dash_t, m.ground) = (0.3, false);
                self.player.set_motion(&m);
                self.say(me - vec2(0.0, 1.6), "It pulls you in!", [255, 214, 130]);
            }
            Turned::Landed => {
                self.ext.nature.line = None;
                self.comes_up(f.def().id, f.kg, line);
            }
            Turned::Snapped | Turned::Slipped | Turned::Left => {
                self.ext.nature.line = None;
                let text = match out {
                    Turned::Snapped if f.ice.fray > 0.4 => "The ice cut the line",
                    Turned::Snapped => "The line snapped",
                    Turned::Slipped => "It shook the hook",
                    _ => "It swam off",
                };
                self.say(above, text, [200, 210, 230]);
                self.fx_at(Sfx::Splash, line.bobber);
                // Nothing is lost but the fish, and it leaves a story behind.
                if f.size() == 2 {
                    let who = short(&self.player.name).to_string();
                    let what = &item_def(f.def().id).label;
                    let tale = format!("{who} lost a {what} THIS big. Nobody believes it.");
                    self.chronicle.push((self.day, tale, Tone::Mishap));
                }
            }
        }
    }

    /// Now and then the line comes up with somebody else's on it.
    pub(super) fn tangled(&mut self, line: Line) -> bool {
        let theirs = self
            .ext
            .guests
            .iter()
            .filter_map(|g| g.line)
            .any(|l| l != line && l.bobber.distance(line.bobber) < 4.0);
        let kin = self.ext.life.stage.plays.iter().any(|p| {
            let shore = scenes()[p.scene].kind == Kind::Shore;
            p.begun && shore && p.at.distance(self.player.body.pos) < 9.0
        });
        (theirs || kin) && self.ext.life.dice().chance(0.5)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::sim::db::tile;

    /// How someone fishes: reads the fish and does what it asks, or just holds the button.
    fn fight(f: Fight, clever: bool, rod: f32) -> (Turned, Fight, Vec<Mood>, f32) {
        let mut f = f;
        let mut moods = vec![f.mood];
        // A person sees a thing about a fifth of a second late.
        let mut late = std::collections::VecDeque::from(vec![(f.mood, 1i8, 0.3f32); 13]);
        for n in 0..60 * 120 {
            late.push_back((f.mood, f.side, f.ten));
            let (mood, side, ten) = late.pop_front().unwrap_or_default();
            (f.reel, f.lean) = if clever {
                let reel = match mood {
                    Mood::Jump => false,
                    Mood::Rest | Mood::Turn => true,
                    _ => ten < 0.72,
                };
                let lean = match mood {
                    Mood::Run => -side,
                    Mood::Sulk => {
                        if n / 14 % 2 == 0 {
                            1
                        } else {
                            -1
                        }
                    }
                    _ => 0,
                };
                (reel, lean)
            } else {
                (true, 0)
            };
            match f.step(rod) {
                Some(Turned::Mood | Turned::Bolt | Turned::Second | Turned::Snatched) => moods.push(f.mood),
                Some(Turned::Pulled) | None => {}
                Some(end) => return (end, f, moods, f.t),
            }
        }
        panic!("it never ends: {f:?}");
    }
    fn fish(i: u32, part: f32) -> Fight {
        let n = i as usize % data().fish.len();
        let d = &data().fish[n];
        let kg = if part < 1.0 {
            d.big * (0.5 + part * 0.5)
        } else if part < 2.0 {
            d.big + (d.giant - d.big) * (part - 1.0)
        } else {
            d.giant * 1.1
        };
        Fight::new(n, kg, 7.0, Vec2::ZERO, i * 7919 + 13)
    }

    /// Deep water holds bigger fish than shallow water. The dice are the same for both.
    #[test]
    fn deep_water_brings_bigger_fish() {
        let mean = |deep: i32| {
            let mut g = Game::new(5);
            let (x0, top) = (g.world.hearth.0 + 20, 8);
            for x in x0 - 1..=x0 + 40 {
                for y in top - 2..=top + 8 {
                    let wet = (x0..x0 + 40).contains(&x) && (top..top + deep).contains(&y);
                    g.world.set(x, y, if wet || y < top { tile::AIR } else { tile::STONE });
                    g.world.set_liquid(x, y, if wet { FULL } else { 0 }, false);
                }
            }
            let at = vec2(x0 as f32 + 20.5, top as f32 + 0.1);
            let line = Line { bobber: at, ..Line::default() };
            g.ext.life.dice = Some(Dice::new(9));
            let d = &data().fish[0];
            let kg: Vec<f32> = (0..4000).map(|_| g.weigh(d, line, 0.0)).collect();
            let big = kg.iter().filter(|k| **k >= d.big).count();
            (kg.iter().sum::<f32>() / 4000.0, big)
        };
        let (low, deep) = (mean(1), mean(7));
        println!("one row deep {low:?}, seven rows deep {deep:?}: mean weight and big ones in 4000");
        assert!(deep.0 > low.0 * 1.04 && deep.1 > low.1 + low.1 / 10, "{low:?} {deep:?}");
    }

    #[test]
    fn a_big_one_can_be_landed_by_reading_it() {
        for (name, part, least, most) in
            [("middling", 0.5, 0.85, 14.0), ("big", 1.4, 0.7, 40.0), ("giant", 2.0, 0.5, 60.0)]
        {
            let (mut won, mut held, mut secs) = (0, 0, vec![]);
            let mut ends = std::collections::BTreeMap::new();
            for i in 0..200 {
                let (end, _, _, t) = fight(fish(i, part), true, 1.0);
                *ends.entry(format!("{end:?}")).or_insert(0) += 1;
                if end == Turned::Landed {
                    won += 1;
                    secs.push(t);
                }
                held += u32::from(fight(fish(i, part), false, 1.0).0 == Turned::Landed);
            }
            secs.sort_by(f32::total_cmp);
            let mid = secs[secs.len() / 2];
            println!(
                "{name}: {won} of 200 landed by reading the fish, {held} by just holding the button; {:.0} to {:.0} s, median {mid:.0}; {ends:?}",
                secs[secs.len() / 20],
                secs[secs.len() * 19 / 20]
            );
            assert!(f64::from(won) / 200.0 >= least, "{name}: {won} of 200");
            assert!(mid < most, "{name} takes {mid} s");
            if part >= 1.0 {
                assert!(held * 2 < won, "{name}: holding the button is as good: {held}");
            }
        }
    }

    #[test]
    fn no_two_big_fish_play_alike() {
        let mut seen: Vec<Vec<Mood>> = vec![];
        let mut turned = 0;
        for i in 0..100 {
            // The same kind and the same weight every time.
            let f = Fight::new(3, 9.0, 7.0, Vec2::ZERO, i * 31 + 5);
            let (_, end, moods, _) = fight(f, true, 1.0);
            turned += u32::from(end.temper != f.temper);
            seen.push(moods);
        }
        let mut firsts: Vec<Vec<Mood>> = seen.iter().map(|m| m.iter().copied().take(6).collect()).collect();
        firsts.sort_by_key(|m| m.iter().map(|x| *x as u8).collect::<Vec<_>>());
        firsts.dedup();
        println!(
            "100 fights with one kind of fish: {} different openings, {turned} changed character half way",
            firsts.len()
        );
        assert!(firsts.len() > 60, "{}", firsts.len());
    }

    /// Whatever a fish does next, it has shown for the full time before: also when it bolts from the bank, finds
    /// new strength half way or is about to be taken by something bigger.
    #[test]
    fn nothing_comes_without_its_sign() {
        let mut seen = std::collections::BTreeMap::new();
        for i in 0..400 {
            let mut f = fish(i, 1.1);
            f.bank = -1;
            // The sign that is up, and for how many ticks.
            let (mut up, mut n) = (None, 0);
            let mut dark = 0;
            for t in 0..60 * 60 {
                f.reel = f.mood != Mood::Jump && f.ten < 0.75;
                f.lean = if f.mood == Mood::Sulk { [1, -1][t / 14 % 2] } else { 0 };
                let was = f.mood;
                let out = f.step(1.0);
                let tells = |n: i32| (n as f32 + 2.0) * DT >= TELL;
                match out {
                    Some(Turned::Snatched) => {
                        assert!((dark as f32 + 2.0) * DT >= SHADOW, "a shadow of {dark} ticks");
                    }
                    Some(Turned::Bolt) => assert!(up == Some((Mood::Run, 1)) && tells(n), "{up:?} for {n}"),
                    Some(Turned::Landed | Turned::Snapped | Turned::Slipped | Turned::Left) => break,
                    _ => {}
                }
                if f.mood != was {
                    assert!(
                        up.is_some_and(|u: (Mood, i8)| u.0 == f.mood) && tells(n),
                        "{up:?} for {n}, {out:?}"
                    );
                    *seen.entry(format!("{out:?}")).or_insert(0) += 1;
                }
                let sign = f.warns().map(|m| (m, f.then));
                n = if sign == up { n + 1 } else { 0 };
                up = sign;
                dark = if f.shadow().is_some() { dark + 1 } else { 0 };
            }
        }
        println!("changes of mood, each with its sign: {seen:?}");
        for w in ["Bolt", "Snatched", "Mood"] {
            assert!(seen.keys().any(|k| k.contains(w)), "{w} never happened: {seen:?}");
        }
    }

    /// Everybody's line is found where it runs: the player's, a guest's, one that a guest's screen only knows of,
    /// and a Kin's.
    #[test]
    fn every_line_is_found_where_it_runs() {
        let (mut g, x0, top) = at_the_pond(7);
        let line = |x: i32| Line {
            bobber: vec2((x0 + x) as f32 + 0.5, top as f32 + 0.1),
            wait: 5.0,
            ..Line::default()
        };
        let me = g.ext.me.as_ref().map_or(0, |k| k.id);
        assert!((0..12).all(|x| g.lines_through((x0 + x, top)).is_empty()), "nobody fishes");
        g.ext.nature.line = Some(line(7));
        for y in 0..3 {
            assert_eq!(g.lines_through((x0 + 7, top + y)), [me], "{y} down");
        }
        assert!(g.lines_through((x0 + 6, top)).is_empty() && g.lines_through((x0 + 7, top + 5)).is_empty());
        // Two through one spot.
        let i = g.add_guest(3);
        g.ext.guests[i].line = Some(line(7));
        let guest = g.ext.guests[i].me.as_ref().map_or(0, |k| k.id);
        assert_eq!(g.lines_through((x0 + 7, top)), [me, guest]);
        // A fish on it: from the hand to where that is.
        let mut hooked = Line { bobber: vec2(x0 as f32 + 8.5, top as f32 + 3.5), ..line(8) };
        hooked.fight = Some(Fight::new(1, 5.0, 7.0, hooked.bobber, 3));
        g.ext.nature.line = Some(hooked);
        g.ext.guests[i].line = None;
        let all: Vec<P> = (0..12)
            .flat_map(|x| (0..5).map(move |y| (x0 + x, top + y)))
            .filter(|p| !g.lines_through(*p).is_empty())
            .collect();
        assert!(all.contains(&(x0 + 8, top + 3)) && all.len() >= 4, "{all:?}");
        assert!(all.iter().all(|p| p.0 > x0 + 1), "it goes in where it crosses the surface: {all:?}");
        // Somebody else's, on the screen of a guest.
        g.ext.nature.line = None;
        let other = g.kin[0].id;
        g.ext.casts = vec![Cast { who: other, rod: item::ROD_WOOD, line: Some(line(3)), floats: true }];
        assert_eq!(g.lines_through((x0 + 3, top + 1)), [other]);
        g.ext.casts.clear();
        // A Kin on the bank.
        assert!(g.stage_now("shore_catch", vec2(x0 as f32 - 0.5, top as f32), 1, item::TROUT));
        g.step(&Input::default());
        let theirs: Vec<u32> = (0..12).flat_map(|x| g.lines_through((x0 + x, top))).collect();
        assert_eq!(theirs.len(), 1, "one line of one Kin");
        assert!(g.kin.iter().any(|k| k.id == theirs[0]));
    }

    #[test]
    fn letting_go_costs_nothing() {
        let mut f = fish(3, 1.5);
        let mut end = None;
        while end.is_none_or(|e| matches!(e, Turned::Mood)) {
            end = f.step(1.0);
        }
        assert!(matches!(end, Some(Turned::Left | Turned::Slipped)), "{end:?}");
        assert!(f.t < PATIENCE + 1.0);
    }

    /// A bank with a pond in front of it, on a clear morning, and the player at its edge.
    pub(in crate::sim) fn at_the_pond(seed: u64) -> (Game, i32, i32) {
        use crate::sim::db::tile;
        use crate::sim::world::FULL;
        let mut g = Game::new(seed);
        (g.day, g.time, g.next_tide) = (4, 0.3, 99);
        // Open water all year, wherever home lies.
        g.ext.year.still = true;
        g.now_fit();
        g.ext.nature.weather.rain = 0.0;
        g.ext.life.next_ask = u64::MAX;
        let x0 = g.world.hearth.0 + 12;
        let top = g.world.surface_at(x0);
        for x in x0 - 14..=x0 + 16 {
            for y in top - 12..top + 9 {
                let pond = (x0..x0 + 12).contains(&x) && y < top + 5;
                g.world.set(x, y, if y < top || pond { tile::AIR } else { tile::STONE });
                g.world.set_liquid(x, y, if pond && y >= top { FULL } else { 0 }, false);
            }
        }
        g.player.teleport(vec2(x0 as f32 - 0.5, top as f32));
        g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_SILVER, n: 1 });
        g.player.sel = 0;
        while g.kin.len() < 5 {
            g.spawn_kin(vec2(x0 as f32 - 6.0, top as f32));
        }
        for (i, k) in g.kin.iter_mut().enumerate() {
            k.body.pos = vec2(x0 as f32 - 3.5 - i as f32 * 1.5, top as f32);
            (k.food, k.rest, k.follow) = (90.0, 95.0, i % 2 == 0);
            k.reset_task();
        }
        (g, x0, top)
    }
    /// Counts how long each of them has stood about in water, and fails when it is a second.
    fn nobody_wades(g: &Game, wet: &mut [u32], when: &str) {
        for (k, n) in g.kin.iter().zip(wet) {
            let (x, y) = k.tile();
            let idle = matches!(k.task, Task::Idle | Task::Rest | Task::Chat(_)) && k.arrived();
            *n = if idle && !super::super::path::dry(&g.world, x, y) { *n + 1 } else { 0 };
            assert!(*n < 60, "{when}: {} stands in water, {:?}, \"{}\"", k.name, k.task, k.thought);
        }
    }

    /// Whoever keeps an angler company, comes to haul or has nothing to do stays on the bank.
    #[test]
    fn nobody_waits_in_the_water_beside_an_angler() {
        for seed in [7u64, 11, 21] {
            let (mut g, x0, top) = at_the_pond(seed);
            let mut wet = vec![0; g.kin.len()];
            let aim = vec2(x0 as f32 + 6.0, top as f32);
            g.step(&Input { aim, main: true, main_hit: true, ..Input::default() });
            for n in 0..60 * 60 {
                // Something big takes it after a while, and again once that is over.
                if n % 1200 == 400
                    && let Some(line) = &mut g.ext.nature.line
                {
                    line.fight = Some(Fight::new(1, data().fish[1].big * 1.4, 7.0, line.bobber, 5 + n));
                    g.call_haulers(false);
                }
                let f = g.ext.nature.line.and_then(|l| l.fight);
                let cast = g.ext.nature.line.is_none() && n % 60 == 0;
                let reel = f.is_some_and(|f| f.ten < 0.7 && f.mood != Mood::Jump);
                g.step(&Input { aim, main: reel || cast, main_hit: cast, ..Input::default() });
                g.fx.clear();
                // Whoever has to fight does so where they stand, in the water too.
                g.mobs.clear();
                nobody_wades(&g, &mut wet, &format!("seed {seed}, {} s", n / 60));
            }
        }
    }

    /// A run goes the way the fish has shown, and no fish leaves its water or sinks into the bed.
    #[test]
    fn a_hooked_fish_goes_where_it_shows_and_stays_in_its_water() {
        let (mut g, x0, top) = at_the_pond(7);
        g.kin.clear();
        let aim = vec2(x0 as f32 + 6.0, top as f32);
        let (mut runs, mut true_ones, mut deep) = (0, 0, 0.0f32);
        for seed in 0..60u32 {
            let hook = vec2(x0 as f32 + 6.0, top as f32 + 0.3);
            let fight = Some(Fight::new(1, data().fish[1].big * 1.4, 6.5, hook, seed * 97 + 1));
            g.ext.nature.line = Some(Line { bobber: hook, fight, ..Line::default() });
            g.ext.nature.floating = true;
            // The run it is on: which one, which way it showed before, and where it began.
            let (mut run, mut shown) = (None, 0);
            for _ in 0..60 * 40 {
                let Some((f, p)) = g.ext.nature.line.and_then(|l| l.fight.map(|f| (f, l.bobber))) else {
                    break;
                };
                let (l, r) = (x0 as f32, x0 as f32 + 12.0);
                assert!(
                    p.x > l - 0.5 && p.x < r + 0.5,
                    "seed {seed}: {p} is out of {l} to {r}, {:?}",
                    f.mood
                );
                assert!(p.y < top as f32 + 5.0, "seed {seed}: {p} is in the bed, {:?}", f.mood);
                deep = deep.max(p.y - top as f32);
                if f.mood != Mood::Run {
                    shown = if f.warns() == Some(Mood::Run) { f.then } else { 0 };
                }
                match run {
                    None if f.mood == Mood::Run => run = Some((f.n, shown, p.x)),
                    Some((n, way, x)) if n != f.n => {
                        // Against the bank there is nowhere to go.
                        if way != 0 && x > l + 2.5 && x < r - 2.5 {
                            runs += 1;
                            true_ones += u32::from((p.x - x) * f32::from(way) > 0.5);
                        }
                        run = None;
                    }
                    _ => {}
                }
                // Nobody holds against a run, so it goes where it wants to. A bolt from the bank
                // comes without a sign.
                let main = f.ten < 0.8 && !matches!(f.mood, Mood::Jump | Mood::Run);
                g.step(&Input { main, aim, ..Input::default() });
                g.fx.clear();
            }
            g.ext.nature.line = None;
        }
        println!("{true_ones} of {runs} runs went the way they were shown, down to {deep:.1} tiles");
        assert!(runs > 20 && true_ones * 10 >= runs * 9, "{true_ones} of {runs}");
        assert!(deep > 3.0, "they go down to the bed: {deep}");
    }

    /// Those who follow swim when their leader swims, and come out of the water after them.
    #[test]
    fn a_follower_swims_along_and_comes_out_again() {
        let (mut g, x0, top) = at_the_pond(7);
        g.kin.truncate(1);
        g.kin[0].follow = true;
        g.player.bag.0[0] = None;
        let swims = |g: &Game| {
            let (x, y) = g.kin[0].tile();
            !super::super::path::dry(&g.world, x, y)
        };
        // Out in the middle of the pond, held there.
        let mut along = 0;
        for _ in 0..60 * 15 {
            g.player.teleport(vec2(x0 as f32 + 8.5, top as f32 + 1.5));
            g.step(&Input::default());
            along += u32::from(swims(&g));
        }
        assert!(along > 60 * 5, "stayed on the bank while their leader swam: {along} ticks in the water");
        // Back on the bank.
        g.player.teleport(vec2(x0 as f32 - 0.5, top as f32));
        let mut wet = vec![0; 1];
        for n in 0..60 * 20 {
            g.step(&Input::default());
            nobody_wades(&g, &mut wet, &format!("{} s after coming out", n / 60));
        }
        assert!(!swims(&g), "{:?} \"{}\"", g.kin[0].task, g.kin[0].thought);
        assert!((g.kin[0].body.pos.x - g.player.body.pos.x).abs() < 5.0, "came out, but not to their leader");
    }

    /// Someone who ends up in the water with nothing to do walks out of it.
    #[test]
    fn whoever_is_left_in_the_water_walks_out() {
        let (mut g, x0, top) = at_the_pond(11);
        let mut wet = vec![0; g.kin.len()];
        for (i, k) in g.kin.iter_mut().enumerate() {
            k.body.pos = vec2(x0 as f32 + 2.5 + i as f32 * 2.0, top as f32 + 4.0);
            k.follow = i == 0;
            k.reset_task();
        }
        // One of them was on the way somewhere, and the way ends there.
        g.kin[1].go((4..7).map(|d| (x0 + d, top + 4)).collect(), Task::Walk);
        for n in 0..60 * 20 {
            g.step(&Input::default());
            g.mobs.clear();
            nobody_wades(&g, &mut wet, &format!("{} s", n / 60));
        }
    }

    /// A hole one tile wide in a lid of ice: cast in, wait, hook, fight and land.
    #[test]
    fn a_line_goes_through_a_hole_in_the_ice() {
        use crate::sim::db::tile;
        use crate::sim::world::FULL;
        for (seed, away) in [(11u64, 2), (12, 4), (13, 7)] {
            let mut g = Game::new(seed);
            g.kin.clear();
            g.time = 0.3;
            g.next_tide = 99;
            // A lid of its own, and no frost to add to it.
            g.ext.year.still = true;
            g.now_fit();
            let x0 = g.world.hearth.0 + 30;
            let top = g.world.surface_at(x0) - 12;
            for x in x0 - 6..=x0 + 21 {
                for y in top - 8..top + 7 {
                    g.world.set(x, y, tile::AIR);
                    g.world.set_liquid(x, y, 0, false);
                }
                g.world.set(x, top + 7, tile::STONE);
                g.world.set(x, top, if x < x0 || x > x0 + 15 { tile::STONE } else { tile::ICE });
                for y in top + 1..top + 7 {
                    if x < x0 || x > x0 + 15 {
                        g.world.set(x, y, tile::STONE);
                    } else {
                        g.world.set_liquid(x, y, FULL, false);
                    }
                }
            }
            let hole = x0 + away;
            g.world.set(hole, top, tile::AIR);
            g.player.teleport(vec2(x0 as f32 - 0.5, top as f32));
            g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_SILVER, n: 1 });
            g.player.sel = 0;
            let aim = vec2(hole as f32 + 0.5, top as f32 + 0.5);
            let still = Input { aim, ..Input::default() };
            let pull = Input { aim, main: true, main_hit: true, ..Input::default() };
            g.step(&pull);
            for _ in 0..60 {
                g.step(&still);
            }
            assert!(g.ext.nature.floating, "the float missed a hole {away} tiles off");
            let line = g.ext.nature.line.unwrap();
            assert_eq!(line.bobber.x.floor() as i32, hole);
            // The whole water counts, not the opening.
            let (x, y) = (hole, line.bobber.y.floor() as i32);
            assert!(g.pool_size(x, y, false, 300) >= 90, "{}", g.pool_size(x, y, false, 300));
            assert!(g.lidded(line.bobber));
            // A big one takes it, and comes up through the hole.
            let mut f = Fight::new(0, data().fish[0].big * 1.2, 6.0, line.bobber, 5);
            f.lid = true;
            g.ext.nature.line = Some(Line { wait: 0.0, fight: Some(f), ..line });
            let had = g.ext.nature.fished;
            let mut n = 0;
            while let Some(f) = g.ext.nature.line.and_then(|l| l.fight) {
                let reel = f.ten < 0.75 && f.mood != Mood::Jump;
                let lean = match f.mood {
                    Mood::Run => -f32::from(f.side),
                    Mood::Sulk => {
                        if n / 12 % 2 == 0 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    _ => 0.0,
                };
                g.step(&Input { aim, main: reel, x: lean, ..Input::default() });
                if let Some(l) = g.ext.nature.line
                    && l.fight.is_some_and(|f| f.mood != Mood::Jump)
                {
                    assert!(l.bobber.y > top as f32 + 1.0, "the fish is in the ice at {}", l.bobber);
                }
                n += 1;
                assert!(n < 60 * 60);
            }
            assert!(g.ext.nature.fished > had, "nothing was landed through the hole");
        }
    }

    /// A pond that froze over: the float lies in a hole, and what bites there fights under the ice,
    /// however thick it is and however wide the hole.
    #[test]
    fn what_bites_in_a_hole_fights_below_the_ice() {
        use crate::sim::waters::Kind;
        use crate::sim::{ice::is_ice, worldgen::preview};
        // The green woods, and the snow country, where ice is thickest.
        for (country, wide) in [(0u8, 1), (0, 3), (1, 1)] {
            let seed = (1..99).find(|s| preview(*s).climate == country).expect("such a country");
            let mut g = Game::new(seed);
            g.kin.clear();
            let h = g.world.hearth.0;
            let k = g.world.waters_near(h - 130, h + 130).into_iter().find(|k| k.kind == Kind::Pond);
            let k = k.expect("a pond near home");
            g.player.teleport(vec2((k.x - k.half - 2) as f32 + 0.5, k.level as f32 - 1.0));
            g.keep_world();
            g.set_date(21.3);
            let thick = (0..5).take_while(|d| is_ice(g.world.get(k.x, k.level + d))).count();
            for (x, y) in (k.x..k.x + wide).flat_map(|x| (0..5).map(move |d| (x, k.level + d))) {
                if is_ice(g.world.get(x, y)) {
                    g.break_tile(x, y, 0, true);
                }
            }
            g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_SILVER, n: 1 });
            g.player.sel = 0;
            let aim = vec2(k.x as f32 + wide as f32 * 0.5, k.level as f32 + 0.5);
            g.step(&Input { aim, main: true, main_hit: true, ..Input::default() });
            for _ in 0..60 {
                g.step(&Input { aim, ..Input::default() });
            }
            assert!(g.ext.nature.floating, "the float missed the hole in country {country}");
            let line = g.ext.nature.line.expect("a line");
            let hole = line.bobber.x.floor() as i32;
            assert!((k.x..k.x + wide).contains(&hole));
            let mut f = Fight::new(0, data().fish[0].big * 1.2, 6.0, line.bobber, 5);
            g.lay_lid(&mut f);
            assert!(f.lid && usize::from(f.under) == thick, "{thick} rows of ice, {f:?}");
            g.ext.nature.line = Some(Line { wait: 0.0, fight: Some(f), ..line });
            for n in 0..60 * 20 {
                let Some(l) = g.ext.nature.line else { break };
                let Some(f) = l.fight else { break };
                let at = (l.bobber.x.floor() as i32, l.bobber.y.floor() as i32);
                assert!(!is_ice(g.world.get(at.0, at.1)), "the fish is in the ice at {}", l.bobber);
                let runs = !g.lines_through((hole, line.bobber.y.floor() as i32)).is_empty();
                assert!(runs && g.ice_hole(line.bobber).is_some(), "the hole froze over");
                g.step(&Input { aim, main: f.ten < 0.7 && n % 9 < 6, ..Input::default() });
            }
        }
    }
}
