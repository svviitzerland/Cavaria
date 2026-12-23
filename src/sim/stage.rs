//! The stage: one small scheduler for everything the Kin do that is not work. Antics, kindness,
//! rows, making up, naps, grief and an hour at the water are all scenes, written as data
//! (assets/data/scenes.ron) and played from the same few rules.
//!
//! - Only in a natural pause: whoever is cast had nothing to do or was sitting down, and a call
//!   for help, danger or an order ends the scene at once.
//! - Never crowded: one scheduled scene at a time, a random quiet after it, and now and then a
//!   long one. Nothing that was shown lately is shown again.
//! - Decided here, drawn there: the simulation picks who, where and what comes of it, moves the
//!   bodies and tells every screen with one `Fx::Scene`. Each screen reads the same data file
//!   for the poses, the words and the things in hand (gfx/acts.rs).
use super::body::DT;
use super::clime::{Falls, STRETCH};
use super::db::{Ai, ItemId, TileId, find_item, item_def, tile};
use super::feel::Dress;
use super::game::{Fx, Game, Sfx};
use super::kin::{SKILLS, Task, Trait};
use super::life::{Dice, Tired};
use super::mobs::Mob;
use super::passing::SNOWED;
use super::path::{self, P};
use super::rng::hash2;
use super::world::FULL;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Everything a body can be seen doing outside of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Do {
    Argue,
    Balance,
    Bandage,
    Bow,
    Cheer,
    Clap,
    Cough,
    Cower,
    Cry,
    Dance,
    Doze,
    Drink,
    Duck,
    Eat,
    Fall,
    Fish,
    Fists,
    Flex,
    HighFive,
    HoldArm,
    HoldBelly,
    HoldChest,
    Hop,
    Hug,
    Juggle,
    Kneel,
    Laugh,
    Limp,
    Listen,
    Look,
    March,
    Mourn,
    Nap,
    Nod,
    Offer,
    Panic,
    Peek,
    Pet,
    Point,
    Reach,
    Read,
    Reel,
    RubArms,
    RubEyes,
    Salute,
    Shake,
    Shiver,
    Shout,
    Shove,
    Shrug,
    Sit,
    Slump,
    Sneeze,
    Sniff,
    Spin,
    Stack,
    Stare,
    Startle,
    Stretch,
    Stumble,
    Sulk,
    Sweep,
    Take,
    Throw,
    Tiptoe,
    Tug,
    Wager,
    WarmHands,
    Wave,
    Whisper,
    Whistle,
    WipeBrow,
    Wobble,
    Yawn,
    /// Stands and follows with the eyes somebody who is going.
    Behold,
    // against the weather
    Stamp,
    BlowHands,
    Fan,
    Pant,
    Dress,
    /// Hand against hand, over a stump.
    Wrestle,
    /// A hand over the shoulder, down the back and nearly there.
    Scratch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Kind {
    Antic,
    Kind,
    Row,
    Peace,
    Grief,
    After,
    Nap,
    Shore,
    Direct,
}

/// What must hold for a scene to fit the moment. 0 is who starts it, 1 the other.
#[derive(Clone, Debug, Deserialize)]
pub(super) enum When {
    Surface,
    Under,
    Rain,
    Dry,
    Windy,
    Snowy,
    Cold,
    Night,
    Day,
    Dawn,
    Evening,
    Fire,
    Room,
    Fed,
    Happy,
    Tired,
    Scared,
    Friends,
    HasKind,
    OtherHungry,
    OtherTired,
    OtherSad,
    /// The other is cold: night, frost or rain.
    OrNightCold,
    Grieving,
    Grave,
    Water,
    Player,
    PlayerJumps,
    /// A harmless creature. It holds still for as long as somebody is busy with it.
    Critter,
    /// `flower`, `mushroom` or `stump`, which is anything low and round to put an elbow on.
    Near(String),
    /// Rain that has gathered on level ground (clime.rs).
    Puddle,
    Stock(String),
    StockFood,
    Trait(Trait),
    /// The air is hot where they stand.
    Hot,
    /// Winter is coming, and everybody gets ready for it.
    Lean,
}

/// What comes of a scene; numbers name people in the cast.
#[derive(Clone, Debug, Deserialize)]
pub(super) enum End {
    Spirits(usize, i32),
    Rest(usize, i32),
    Food(usize, i32),
    Chill(usize, i32),
    Fond(usize, i32),
    Hurt(usize, i32),
    /// A little practice in a skill, by its index.
    Skill(usize, usize),
    /// One of the best meals in the Stores for this person.
    Feed(usize),
    Bond(i32),
    /// A creature close by takes offence and bolts.
    Critter,
    /// Something turned up: it goes in the Stores, with a line for the chronicle if there is one.
    Find(String, u32, String),
    Fish(u8),
    Grudge(String),
    FellOut,
    MadeUp,
    Deed(usize),
    Calm(usize),
    Heal(usize),
}

#[derive(Debug, Deserialize)]
pub struct Beat {
    pub w: usize,
    pub t: f32,
    pub s: f32,
    pub d: Do,
    #[serde(default)]
    pub say: Vec<String>,
    #[serde(default, deserialize_with = "some")]
    pub go: Option<f32>,
    #[serde(default)]
    pub run: bool,
    #[serde(default)]
    pub prop: String,
    #[serde(default)]
    pub back: bool,
}
/// Lets the data say `go: 2.0` instead of `go: Some(2.0)`.
fn some<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f32>, D::Error> {
    f32::deserialize(d).map(Some)
}

#[derive(Debug, Deserialize)]
pub struct Scene {
    pub name: String,
    pub kind: Kind,
    pub cast: usize,
    when: Vec<When>,
    w: f32,
    #[serde(default = "two")]
    rest: f32,
    /// Played beside the thing that `when` asks for, this many tiles ahead of person 0.
    #[serde(default, deserialize_with = "some")]
    pub by: Option<f32>,
    /// Tiles from person 0 to the next.
    #[serde(default = "arm")]
    apart: f32,
    pub beats: Vec<Beat>,
    pub(super) end: Vec<(f32, End)>,
    /// Seconds from first to last.
    #[serde(skip)]
    pub len: f32,
}
fn two() -> f32 {
    2.0
}
fn arm() -> f32 {
    1.35
}
impl Scene {
    /// How far to each side anyone goes.
    fn span(&self) -> (f32, f32) {
        let at = (0..self.cast).map(|w| self.slot(w));
        let go = self.beats.iter().filter_map(|b| b.go);
        at.chain(go).fold((0.0, 0.0), |(a, b), x| (a.min(x), b.max(x)))
    }
    /// Where person `w` stands to begin with, from person 0. At the water everyone else keeps
    /// to the dry side.
    fn slot(&self, w: usize) -> f32 {
        let s = [0.0, self.apart, -self.apart][w.min(2)];
        if self.kind == Kind::Shore { -s } else { s }
    }
    /// The thing it is played beside, and how many tiles ahead of person 0 that is.
    pub fn about(&self) -> Option<(&str, f32)> {
        let name = self.when.iter().find_map(|w| match w {
            When::Fire => Some("campfire"),
            When::Near(n) => Some(n.as_str()),
            When::Critter => Some("critter"),
            When::Puddle => Some("puddle"),
            _ => None,
        });
        name.zip(self.by)
    }
    /// The beat person `w` is in at `t`, the last to have begun.
    pub fn beat(&self, w: usize, t: f32) -> Option<&Beat> {
        self.beats.iter().filter(|b| b.w == w && b.t <= t && t < b.t + b.s).max_by(|a, b| a.t.total_cmp(&b.t))
    }
}

pub fn scenes() -> &'static [Scene] {
    static S: OnceLock<Vec<Scene>> = OnceLock::new();
    S.get_or_init(|| {
        let mut v: Vec<Scene> = ron::from_str(include_str!("../../assets/data/scenes.ron"))
            .unwrap_or_else(|e| panic!("scenes.ron: {e}"));
        for s in &mut v {
            s.len = s.beats.iter().map(|b| b.t + b.s).fold(0.0, f32::max);
        }
        v
    })
}
pub fn scene_named(name: &str) -> Option<usize> {
    scenes().iter().position(|s| s.name == name)
}

/// The words of a beat, the same on every screen. `@say` and `@reply` come from the row's cause
/// and `@gone` is what the simulation sent along.
pub fn words(b: &Beat, n: usize, seed: u32, why: u8, it: ItemId, text: &str) -> Option<String> {
    let pick = |v: &[String]| {
        (!v.is_empty()).then(|| v[hash2(seed as i32, n as i32 * 7 + 3) as usize % v.len()].clone())
    };
    let w = &super::social::whys()[(why as usize).min(super::social::whys().len() - 1)];
    let s = pick(&b.say)?;
    let s = match s.as_str() {
        "@say" => pick(&w.say)?,
        "@reply" => pick(&w.reply)?,
        "@gone" => text.to_string(),
        _ => s,
    };
    (!s.is_empty()).then(|| s.replace("{it}", &item_def(it).label.to_lowercase()))
}

/// A scene under way.
#[derive(Clone, Debug)]
pub struct Play {
    pub id: u32,
    pub scene: usize,
    pub cast: Vec<u32>,
    /// Seconds since it began; it has not yet while they gather.
    pub t: f32,
    pub begun: bool,
    /// Where person 0 stands and which way the scene faces.
    pub at: Vec2,
    pub dir: i8,
    pub seed: u32,
    pub why: u8,
    pub it: ItemId,
    /// The creature it is about.
    beast: Option<u32>,
    text: String,
    /// Tick by which everyone must be there.
    by: u64,
}

/// The scheduler's memory.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stage {
    /// Scenes shown lately and when, oldest first.
    pub recent: Vec<(String, u64)>,
    /// How many have been shown in this world.
    pub shown: u32,
    #[serde(skip)]
    pub plays: Vec<Play>,
    /// Tick the next may begin.
    #[serde(skip)]
    pub next: u64,
    #[serde(skip)]
    last: Option<(u64, u32)>,
    /// Hops the player made in a row, and the tick of the last.
    #[serde(skip)]
    hops: (u8, u64),
    #[serde(skip)]
    air: bool,
    /// Since when nothing threatens.
    #[serde(skip)]
    calm: u64,
    /// Where one can fish from the bank near home, which way the water is, and the day this was
    /// looked up.
    #[serde(skip)]
    shore: Option<(u32, Option<(P, i8)>)>,
}

/// Seconds of quiet between scheduled scenes on an ordinary day.
const GAP: f32 = 29.0;
/// And never fewer than this from one beginning to the next, however lively the evening, however
/// many they are and however long the way was to where it happens.
const CLOSEST: f32 = 16.0;
/// Seconds of peace before anyone is in the mood.
const SETTLE: u64 = 12 * 60;
/// How far from home they go to fish, in tiles. The pond near home lies within it (waters.rs).
const STROLL: i32 = 130;
/// Tiles looked at for the way there. Over plain land it takes a few hundred.
const WALK: usize = 2000;
/// Tiles of water worth a line.
const POOL: usize = 24;
/// How far a thing may be from somebody who is to play with it, in tiles.
const CLOSE: f32 = 7.0;

impl Game {
    /// Is this person in a scene that has begun?
    pub fn on_stage(&self, id: u32) -> bool {
        self.ext.life.stage.plays.iter().any(|p| p.begun && p.cast.contains(&id))
    }

    /// The one person this creature has eyes for, and where they are: it holds still for them.
    pub(super) fn plays_with(&self, beast: u32) -> Option<f32> {
        let p = self.ext.life.stage.plays.iter().find(|p| p.beast == Some(beast))?;
        self.kin.iter().find(|k| k.id == p.cast[0]).map(|k| k.body.pos.x)
    }

    /// Someone does one thing for a moment, seen on every screen.
    pub fn act(&mut self, id: u32, act: Do, secs: f32) {
        let Some(k) = self.kin.iter().find(|k| k.id == id) else { return };
        self.fx.push(Fx::Act { id, act, secs, at: k.body.pos });
    }

    /// Anything that makes this no time for play: a raid, a tide, a siege, someone down.
    pub fn tense(&self) -> bool {
        self.tide.is_some()
            || self.ext.raid.is_some()
            || self.siege.is_some()
            || self.shatter.is_some()
            || self.ext.rally
            || self.kin.iter().any(|k| k.downed > 0.0)
    }
    /// Something with teeth close to `at`.
    pub(super) fn threatened(&self, at: Vec2) -> bool {
        self.danger_within(at, 16.0)
    }
    fn danger_within(&self, at: Vec2, reach: f32) -> bool {
        self.mobs.iter().any(|m| super::threat::hostile(m) && m.body.center().distance(at) < reach)
    }

    /// In a natural pause: nothing to do, sitting down, chatting or on a stroll.
    pub(super) fn at_ease(&self, i: usize) -> bool {
        let k = &self.kin[i];
        let calm = k.downed <= 0.0
            && !k.asleep
            && k.gear.stance.is_none()
            && k.muted <= 0.0
            && k.hurt <= 0.0
            && !k.climbing
            && (k.carry.is_empty() || k.gear.aid == super::brain::Aid::Break)
            && !self.on_stage(k.id)
            && !self.ext.life.passing.iter().any(|p| p.id == k.id)
            && !self.ext.arrivals.iter().any(|a| a.id == k.id);
        let loose = match k.task {
            Task::Idle if k.follow => k.arrived() && self.beside_leader(k.id, k.body.pos),
            // Not in the blink between two jobs: only once they have looked for work and found none.
            Task::Idle => k.arrived() && (k.wait > 0.3 || !k.gear.stuck.is_empty()),
            Task::Rest | Task::Chat(_) => k.arrived(),
            Task::Walk => k.gear.aid == super::brain::Aid::None && !k.follow,
            _ => false,
        };
        calm && loose && k.food > 25.0
    }
    fn beside_leader(&self, id: u32, at: Vec2) -> bool {
        self.leader_of(id).is_some_and(|p| p.distance(at) < 4.0)
    }

    /// Once a tick: scenes go on, and now and then a new one begins.
    pub(super) fn stage_tick(&mut self) {
        self.watch_hops();
        let mut plays = std::mem::take(&mut self.ext.life.stage.plays);
        let mut over = vec![];
        plays.retain_mut(|p| match self.play_on(p) {
            Go::On => true,
            Go::Cut => {
                if p.begun {
                    self.fx.push(Fx::Cut(p.id));
                }
                false
            }
            Go::Done => {
                over.push(p.clone());
                false
            }
        });
        plays.append(&mut self.ext.life.stage.plays);
        self.ext.life.stage.plays = plays;
        for p in over {
            self.curtain(&p);
        }
        if !self.tick.is_multiple_of(30) {
            return;
        }
        if self.tense() {
            self.ext.life.stage.calm = self.tick;
            return;
        }
        let s = &mut self.ext.life.stage;
        if s.next == 0 {
            s.next = self.tick + 20 * 60;
        }
        if self.tick >= s.next && s.plays.is_empty() && self.tick >= s.calm + SETTLE {
            // Nothing fits just now, or too much has been thought about in this tick already: look
            // again in a few seconds.
            self.ext.brain.limit = Some(self.ext.brain.tick_nodes + super::brain::CAP);
            let ok = !self.thought_out() && self.cue();
            self.ext.brain.limit = None;
            let gap = if ok { self.quiet() } else { 3.0 };
            self.ext.life.stage.next = self.tick + (gap * 60.0) as u64;
        }
    }

    /// Seconds of quiet after a scene: never the same twice, sometimes long.
    fn quiet(&mut self) -> f32 {
        let evening = self.time > self.night_start() - 0.12 && !self.is_night();
        let watched = self
            .players()
            .iter()
            .any(|p| self.kin.iter().any(|k| k.downed <= 0.0 && k.body.pos.distance(*p) < 40.0));
        let crowd = (6.0 / self.kin.len().max(1) as f32).clamp(0.65, 1.3);
        let d = self.ext.life.dice();
        let long = if d.chance(0.14) { 2.4 } else { 1.0 };
        let gap = GAP
            * d.range(0.55, 1.65)
            * long
            * crowd
            * if evening { 0.75 } else { 1.0 }
            * if watched { 1.0 } else { 1.7 };
        gap.max(CLOSEST)
    }

    /// A player hopping on the spot is hard not to copy.
    fn watch_hops(&mut self) {
        let up = self
            .persons()
            .into_iter()
            .any(|w| self.person(w).0.body.vel.y < -11.0 && !self.person(w).0.body.wet);
        let (tick, s) = (self.tick, &mut self.ext.life.stage);
        if up && !s.air {
            s.hops = (if tick < s.hops.1 + 100 { s.hops.0.saturating_add(1) } else { 1 }, tick);
            let fresh = !s.recent.iter().any(|r| r.0 == "copy_jump");
            if s.hops.0 >= 3 && fresh && s.next < tick + 25 * 60 {
                s.next = s.next.min(tick + 30);
            }
        }
        s.air = up;
    }

    /// One tick of a scene.
    fn play_on(&mut self, p: &mut Play) -> Go {
        let sc = &scenes()[p.scene];
        let mut who = vec![];
        for id in &p.cast {
            let Some(i) = self.kin.iter().position(|k| k.id == *id) else { return Go::Cut };
            let k = &self.kin[i];
            if k.downed > 0.0 || k.gear.stance.is_some() || k.hurt > 0.0 {
                return Go::Cut;
            }
            who.push(i);
        }
        if self.tick.is_multiple_of(20) && (self.tense() || self.threatened(p.at)) {
            return Go::Cut;
        }
        // Somebody else may have taken an interest in the creature.
        let gone = |id| !self.mobs.iter().any(|m| m.id == id && m.hp > 0.0 && m.anger <= 0.0);
        if p.beast.is_some_and(gone) {
            return Go::Cut;
        }
        if !p.begun {
            if self.tick > p.by {
                return Go::Cut;
            }
            let there = |g: &Game, i: usize| {
                let k = &g.kin[i];
                k.arrived() && k.task == Task::Idle
            };
            for (n, i) in who.iter().enumerate() {
                let near = (self.kin[*i].body.pos - p.at).abs();
                if there(self, *i) && (near.x > 4.0 || near.y > 0.6) {
                    return Go::Cut;
                }
                // Whoever is there first waits for the rest, but not in the way of a meal.
                if there(self, *i) || n == 0 && self.kin[*i].arrived() {
                    self.kin[*i].wait = 0.3;
                }
            }
            if who.iter().all(|i| there(self, *i)) {
                // The look at danger comes only three times a second, and a flyer covers six tiles in
                // between: look again now, with a tile to spare for what moves in this tick.
                if self.tense() || self.danger_within(p.at, 17.0) {
                    return Go::Cut;
                }
                self.begin(p);
            }
            return Go::On;
        }
        let first = p.t;
        p.t += DT;
        if sc.kind == Kind::Shore {
            self.shore_catch(p, first);
        }
        if p.t >= sc.len {
            return Go::Done;
        }
        for (w, i) in who.iter().copied().enumerate() {
            let k = &self.kin[i];
            // Called away: someone gave them something to do.
            if !k.arrived() || k.task != Task::Idle || k.asleep {
                return Go::Cut;
            }
            let moved = sc.beats.iter().filter(|b| b.w == w && b.t <= p.t && b.go.is_some());
            let last = moved.max_by(|a, b| a.t.total_cmp(&b.t));
            let goal = p.at.x + last.and_then(|b| b.go).unwrap_or(sc.slot(w)) * f32::from(p.dir);
            let speed = if last.is_some_and(|b| b.run) { 5.2 } else { 2.3 };
            let now = sc.beat(w, p.t);
            let other = p.cast.get(usize::from(w == 0)).and_then(|id| self.kin.iter().find(|k| k.id == *id));
            let ahead = other.filter(|_| w < 2 || p.cast.len() > 1).map(|o| o.body.pos.x);
            let k = &mut self.kin[i];
            k.wait = 0.3;
            let dx = goal - k.body.pos.x;
            if dx.abs() > 0.06 {
                let m = dx.clamp(-speed * DT, speed * DT);
                k.body.shift(vec2(m, 0.0));
                k.walk += m.abs() * 0.8;
                k.body.vel.x = m / DT;
                k.facing = dx.signum() as i8;
            } else {
                // At the water, whoever holds the rod looks at the water.
                let ahead = ahead.filter(|_| sc.kind != Kind::Shore || w > 0);
                let face = ahead.map_or(p.dir, |x| if x >= k.body.pos.x { 1 } else { -1 });
                k.facing = if now.is_some_and(|b| b.back) { -face } else { face };
            }
        }
        for (n, b) in sc.beats.iter().enumerate() {
            if (b.t >= first && b.t < p.t || first == 0.0 && b.t == 0.0)
                && let Some(i) = who.get(b.w)
                && let Some(say) = words(b, n, p.seed, p.why, p.it, &p.text)
            {
                self.kin[*i].think(say);
            }
            // Whatever makes them jump is right in front of them, and jumps as well.
            if b.t >= first
                && b.t < p.t
                && b.d == Do::Startle
                && let Some(m) = self.mobs.iter_mut().find(|m| Some(m.id) == p.beast)
            {
                m.body.vel = vec2(-3.0 * f32::from(p.dir), -7.5);
                m.facing = -p.dir;
                let at = m.body.center();
                self.fx_at(Sfx::Chatter, at);
            }
        }
        Go::On
    }

    /// Everyone is in place: tell every screen, and remember that it was shown.
    fn begin(&mut self, p: &mut Play) {
        let sc = &scenes()[p.scene];
        p.begun = true;
        p.t = 0.0;
        p.at = vec2(p.at.x, self.kin.iter().find(|k| k.id == p.cast[0]).map_or(p.at.y, |k| k.body.pos.y));
        let tick = self.tick;
        for id in &p.cast {
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == *id) {
                k.reset_task();
                k.wait = 0.3;
            }
            self.ext.life.own_mut(*id).staged = tick;
        }
        let s = &mut self.ext.life.stage;
        if sc.kind != Kind::Direct {
            s.next = s.next.max(tick + (CLOSEST * 60.0) as u64);
            s.shown += 1;
            s.recent.push((sc.name.clone(), tick));
            if s.recent.len() > 40 {
                s.recent.remove(0);
            }
        }
        self.fx.push(Fx::Scene {
            n: p.id,
            scene: p.scene as u16,
            cast: p.cast.clone(),
            at: p.at,
            dir: p.dir,
            seed: p.seed,
            why: p.why,
            it: p.it,
            text: p.text.clone(),
        });
    }

    /// Ends whatever scene this person is in.
    pub(super) fn cut_for(&mut self, id: u32) {
        let mut cut = vec![];
        self.ext.life.stage.plays.retain(|p| {
            let hit = p.cast.contains(&id);
            if hit && p.begun {
                cut.push(p.id);
            }
            !hit
        });
        self.fx.extend(cut.into_iter().map(Fx::Cut));
    }

    /// Plays a scene by name with these people, now, where person 0 stands. Whoever is asleep
    /// wakes for it. False if there is no room or someone is busy with something that matters.
    pub fn play_with(&mut self, name: &str, cast: &[u32]) -> bool {
        self.play_facing(name, cast, "", None)
    }
    /// The same with something to say. Whoever is alone in it may be told where to stand, and
    /// which column to look at from there.
    pub(super) fn play_facing(
        &mut self,
        name: &str,
        cast: &[u32],
        text: &str,
        stand: Option<(Vec2, f32)>,
    ) -> bool {
        let Some(n) = scene_named(name) else { return false };
        let on = |g: &Game, id: &u32| g.kin.iter().find(|k| k.id == *id).map(|k| (k.body.pos, k.downed));
        let at: Option<Vec<_>> = cast.iter().map(|id| on(self, id)).collect();
        let Some(at) = at else { return false };
        let far = at.iter().any(|a| a.1 > 0.0 || a.0.distance(at[0].0) > 3.0);
        if far || cast.len() < scenes()[n].cast || cast.iter().any(|id| self.on_stage(*id)) {
            return false;
        }
        let (place, to) = stand.unwrap_or((at[0].0, f32::MAX));
        let side = if at.get(1).map_or(to, |a| a.0.x) >= place.x { 1 } else { -1 };
        let Some(dir) = [side, -side].into_iter().find(|d| self.level(place, *d, &scenes()[n])) else {
            return false;
        };
        for id in cast {
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == *id) {
                k.reset_task();
            }
        }
        self.play_at(n, cast.to_vec(), place, dir, text);
        true
    }
    /// A scene for one, played towards `dir` where they stand. False if there is no room for it.
    pub(super) fn play_towards(&mut self, n: usize, id: u32, dir: i8, text: &str) -> bool {
        let Some(at) = self.kin.iter().find(|k| k.id == id).map(|k| k.body.pos) else { return false };
        let ok = self.level(at, dir, &scenes()[n]);
        if ok {
            self.play_at(n, vec![id], at, dir, text);
        }
        ok
    }
    fn play_at(&mut self, n: usize, cast: Vec<u32>, at: Vec2, dir: i8, text: &str) {
        let mut p = self.new_play(n, cast, at, dir);
        p.text = text.into();
        self.begin(&mut p);
        self.ext.life.stage.plays.push(p);
    }

    fn new_play(&mut self, scene: usize, cast: Vec<u32>, at: Vec2, dir: i8) -> Play {
        let d = self.ext.life.dice();
        let (id, seed) = (d.u32(), d.u32());
        let (why, it) = cast.get(1).and_then(|b| self.between(cast[0], *b)).map_or((0, 0), |g| (g.why, g.it));
        let (by, text) = (self.tick + 14 * 60, String::new());
        Play { id, scene, cast, t: 0.0, begun: false, at, dir, seed, why, it, beast: None, text, by }
    }

    /// Level, open floor for all of a scene.
    fn level(&self, at: Vec2, dir: i8, sc: &Scene) -> bool {
        let (a, b) = sc.span();
        let y = (at.y - 0.1).floor() as i32;
        let d = f32::from(dir);
        let (x0, x1) = ((at.x + a * d).min(at.x + b * d), (at.x + a * d).max(at.x + b * d));
        let snowy = sc.when.iter().any(|w| matches!(w, When::Snowy));
        (x0.floor() as i32..=x1.floor() as i32).all(|x| {
            path::spot(&self.world, x, y)
                && self.world.get(x, y) != tile::DOOR
                && !self.world.solid(x, y)
                && (!snowy || self.snow_underfoot(x, y))
        })
    }
    /// Is there snow to scoop up where somebody stands: snow ground, or what lies on open ground in
    /// winter?
    fn snow_underfoot(&self, x: i32, y: i32) -> bool {
        let w = &self.world;
        let lies = || self.ext.year.snow[usize::from(w.climate_at(x))] > SNOWED;
        w.get(x, y + 1) == tile::SNOW || y + 1 == w.surface_at(x) && lies()
    }

    /// Picks and starts a scene that fits someone's quiet moment. Everybody at ease is asked before it
    /// gives up: a breather is over by the next look, or by the one after it.
    fn cue(&mut self) -> bool {
        let free: Vec<usize> = (0..self.kin.len()).filter(|i| self.at_ease(*i)).collect();
        if free.is_empty() {
            return false;
        }
        let people = self.players();
        let mut w: Vec<f32> = free
            .iter()
            .map(|i| {
                let k = &self.kin[*i];
                let seen = people.iter().any(|p| p.distance(k.body.pos) < 26.0);
                let since = self.tick - self.ext.life.own(k.id).map_or(0, |o| o.staged.min(self.tick));
                (since as f32 / 3600.0).clamp(0.1, 2.5) * if seen { 2.5 } else { 1.0 }
            })
            .collect();
        while let Some(n) = self.ext.life.dice().weighted(&w) {
            w[n] = 0.0;
            if self.cue_for(free[n], &free) {
                return true;
            }
            // Those not asked yet are asked the next time.
            if self.ext.brain.limit.is_some() && self.thought_out() {
                return false;
            }
        }
        false
    }

    /// A scene with Kin `i` in the lead, if one fits.
    fn cue_for(&mut self, i: usize, free: &[usize]) -> bool {
        if self.threatened(self.kin[i].body.pos) {
            return false;
        }
        let near = self.mates(i, free);
        // Nothing for more people than there are: the tries go to what can be played.
        let fits = |s: &Scene| if s.cast > near.len() + 1 { 0.0 } else { self.odds(i, s) };
        let mut odds: Vec<f32> = scenes().iter().map(fits).collect();
        // A few tries: the likeliest may find nobody to play with, or no room.
        for _ in 0..5 {
            let Some(n) = self.ext.life.dice().weighted(&odds) else { return false };
            if self.cast(i, n, &near) {
                return true;
            }
            odds[n] = 0.0;
        }
        false
    }

    /// How well a scene fits Kin `i` now; 0 if it does not.
    fn odds(&self, i: usize, s: &Scene) -> f32 {
        let st = &self.ext.life.stage;
        let last = st.recent.iter().rev().find(|r| r.0 == s.name).map(|r| r.1);
        let rest = (s.rest * super::game::DAY_SECS * 60.0) as u64;
        // The last ten never come again at once, however well they fit; rows and making up may.
        let mends = matches!(s.kind, Kind::Row | Kind::Peace);
        let lately = st.recent.iter().rev().take(10).any(|r| r.0 == s.name) && !mends;
        if s.w <= 0.0 || lately || last.is_some_and(|t| self.tick < t + rest) {
            return 0.0;
        }
        let k = &self.kin[i];
        let own = self.ext.life.own(k.id);
        let habit = own.is_some_and(|o| o.habit == s.name);
        if !s.when.iter().all(|w| self.fits(i, w) || habit && matches!(w, When::Trait(_))) {
            return 0.0;
        }
        let spirits = k.spirits;
        let kind = match s.kind {
            Kind::Antic if spirits < 25.0 || self.illness(k.id) >= super::ails::BED => 0.0,
            Kind::Antic if k.has(Trait::Cheerful) => 1.5,
            Kind::Antic if k.has(Trait::Gloomy) => 0.6,
            Kind::Kind if k.has(Trait::Kindhearted) => 2.4,
            Kind::Kind if spirits < 20.0 => 0.3,
            Kind::Row | Kind::Peace => 3.0,
            Kind::Shore if self.is_night() || spirits < 20.0 => 0.0,
            _ => 1.0,
        };
        let same = st.recent.last().and_then(|r| scene_named(&r.0)).map(|n| scenes()[n].kind);
        let mix = if same == Some(s.kind) && s.kind != Kind::Antic { 0.4 } else { 1.0 };
        // Two together is rarer to come by, and more fun to watch.
        let pair = if s.cast > 1 { 1.9 } else { 1.0 };
        s.w * kind * mix * pair * if habit { 5.0 } else { 1.0 }
    }

    /// Who else is free close to Kin `i`, the nearest first.
    fn mates(&self, i: usize, free: &[usize]) -> Vec<usize> {
        let me = self.kin[i].body.pos;
        let off = |j: usize| (self.kin[j].body.pos - me).abs();
        let near = |j: &usize| *j != i && off(*j).x < 14.0 && off(*j).y < 5.0;
        let mut v: Vec<usize> = free.iter().copied().filter(near).collect();
        v.sort_by(|x, y| off(*x).length().total_cmp(&off(*y).length()));
        v
    }

    /// Finds the rest of the cast and a place, and sends them there.
    fn cast(&mut self, i: usize, n: usize, near: &[usize]) -> bool {
        let sc = &scenes()[n];
        let me = self.kin[i].body.pos;
        let a = self.kin[i].id;
        let from = self.kin[i].tile();
        // Scenes with a place of their own begin with a walk there.
        let mut dir = 0;
        let mut at = from;
        if sc.kind == Kind::Shore {
            let Some((p, d)) = self.bank() else { return false };
            (at, dir) = (p, d);
        } else if sc.when.iter().any(|w| matches!(w, When::Grave)) {
            let Some(p) = self.stone_to_visit(a) else { return false };
            at = p;
        }
        let thing = sc.when.iter().find_map(|w| self.thing(i, w)).zip(sc.by);
        if sc.by.is_some() && thing.is_none() {
            return false;
        }
        let mut cast = vec![i];
        while cast.len() < sc.cast {
            let w = cast.len();
            let Some(j) = near.iter().copied().find(|j| !cast.contains(j) && self.partner(i, *j, w, sc))
            else {
                return false;
            };
            cast.push(j);
        }
        // Beside what it is about, or right where they are.
        let place = |d: i8| match thing {
            Some(((foot, _), by)) => vec2(foot.x - by * f32::from(d), foot.y),
            None => vec2(at.0 as f32 + 0.5, at.1 as f32 + 1.0),
        };
        let to = thing.map_or(cast.get(1).map_or(me.x, |j| self.kin[*j].body.pos.x), |t| t.0.0.x);
        let side = if to >= me.x { 1 } else { -1 };
        let sides = if dir != 0 { vec![dir] } else { vec![side, -side] };
        let Some(d) = sides.into_iter().find(|d| self.level(place(*d), *d, sc)) else { return false };
        dir = d;
        let feet = place(d);
        at.1 = (feet.y - 0.5).floor() as i32;
        let mut ways = vec![];
        for (w, j) in cast.iter().enumerate() {
            let from = self.kin[*j].tile();
            let x = (feet.x + sc.slot(w) * f32::from(dir)).floor() as i32;
            let far = match sc.kind {
                Kind::Shore => WALK,
                Kind::Grief => 5000,
                _ => 700,
            };
            let Some(r) = self.way(from, (x, at.1), far, |p| p == (x, at.1)) else {
                return false;
            };
            ways.push(r);
        }
        let steps = ways.iter().map(Vec::len).max().unwrap_or(0) as u64;
        let ids: Vec<u32> = cast.iter().map(|j| self.kin[*j].id).collect();
        let mut p = self.new_play(n, ids, feet, dir);
        p.by = self.tick + 6 * 60 + steps * 24;
        p.beast = thing.and_then(|t| t.0.1);
        if sc.kind == Kind::Shore {
            p.it = self.shore_fish(at, dir);
        }
        for (j, r) in cast.iter().zip(ways) {
            let k = &mut self.kin[*j];
            if r.is_empty() {
                k.reset_task();
                k.wait = 0.3;
            } else {
                k.go(r, Task::Walk);
            }
        }
        self.ext.life.stage.plays.push(p);
        true
    }

    /// Whether `j` will do as person `w` beside `i` in this scene.
    fn partner(&self, i: usize, j: usize, w: usize, s: &Scene) -> bool {
        let (a, b) = (&self.kin[i], &self.kin[j]);
        let g = self.between(a.id, b.id);
        if w == 2 {
            // Whoever steps between two others had better be kind.
            let kind = s.when.iter().any(|c| matches!(c, When::HasKind));
            return !kind || b.has(Trait::Kindhearted) || b.has(Trait::Cheerful);
        }
        match s.kind {
            Kind::Row => return g.is_some_and(|g| !g.sulk && g.a == a.id),
            Kind::Peace => return g.is_some_and(|g| g.sulk && g.heat <= 34),
            _ => {}
        }
        if g.is_some() || a.bond(b.id) <= -25 {
            return false;
        }
        s.when.iter().all(|c| match c {
            When::Friends => a.bond(b.id) >= 25,
            When::OtherHungry => b.food < 55.0,
            When::OtherTired => self.tired(b) >= Tired::Weary,
            When::OtherSad => b.spirits < 42.0,
            _ => true,
        })
    }

    /// Whether one condition holds for Kin `i`; those about the other person are looked at when
    /// one is sought.
    pub(super) fn fits(&self, i: usize, w: &When) -> bool {
        let k = &self.kin[i];
        let (x, y) = k.tile();
        let nat = &self.ext.nature.weather;
        let top = y <= self.world.surface_at(x) + 3 && self.ext.rooms.at((x, y)).is_none();
        // What the weather is like, whatever they have put on against it.
        let bare = || self.comfort((x, y), Dress { wet: k.body.wet, ..Dress::default() });
        match w {
            When::Surface => top,
            When::Under => y > self.world.surface_at(x) + 12,
            When::Rain => nat.rain > 0.3 && self.world.falls(x) == Falls::Rain,
            When::Dry => nat.rain < 0.3 || !top,
            When::Windy => nat.wind.abs() > 0.35,
            When::Snowy => self.snow_underfoot(x, y),
            When::Cold | When::OrNightCold => bare().cold > 0.05 || self.is_night(),
            When::Hot => bare().hot > 0.12,
            When::Lean => self.before_winter(),
            When::Night => self.is_night(),
            When::Day => !self.is_night() && self.daylight() > 0.7,
            When::Dawn => self.time < 0.09,
            When::Evening => self.time > self.night_start() - 0.16 && self.time < self.night_start() + 0.08,
            When::Fire | When::Near(_) | When::Critter | When::Puddle => self.thing(i, w).is_some(),
            When::Room => self.ext.rooms.at((x, y)).is_some(),
            When::Fed => self
                .ext
                .life
                .own(k.id)
                .and_then(|o| o.fed)
                .is_some_and(|f| self.tick < f.0 + 100 * 60 && f.1 >= 4.0),
            When::Happy => k.spirits > 62.0,
            When::Tired => self.tired(k) >= Tired::Weary,
            When::Scared => {
                self.ext.life.own(k.id).is_some_and(|o| o.shaken > 0 && self.tick < o.shaken + 150 * 60)
            }
            When::Grieving | When::Grave => self.ext.life.own(k.id).is_some_and(|o| !o.grief.is_empty()),
            When::Water => self.ext.life.stage.shore.is_none_or(|s| s.1.is_some() || s.0 != self.day),
            When::Player => self.person_near(k.body.center(), 9.0).is_some(),
            When::PlayerJumps => {
                let h = self.ext.life.stage.hops;
                h.0 >= 2 && self.tick < h.1 + 120 && self.person_near(k.body.center(), 10.0).is_some()
            }
            When::Stock(it) => self.stores.get(find_item(it)) > 0,
            When::StockFood => self.food_days() > 1.5 && self.best_food().is_some(),
            When::Trait(t) => k.has(*t),
            When::Friends | When::HasKind | When::OtherHungry | When::OtherTired | When::OtherSad => true,
        }
    }

    /// The nearest thing that a condition is about, if it is about one: the middle of its foot, and
    /// whose that is if it lives.
    fn thing(&self, i: usize, want: &When) -> Option<(Vec2, Option<u32>)> {
        let at = self.kin[i].body.pos;
        let (x, y) = self.kin[i].tile();
        let close = |p: Vec2| (p.x - at.x).abs() < CLOSE && (p.y - at.y).abs() < 2.5;
        let near = |a: &Vec2, b: &Vec2| a.distance(at).total_cmp(&b.distance(at));
        let of = |is: &dyn Fn(TileId) -> bool| {
            let r = CLOSE as i32;
            let around = (y - 2..=y + 2).flat_map(|b| (x - r..=x + r).map(move |a| (a, b)));
            around
                .filter(|p| is(self.world.get(p.0, p.1)))
                .map(|p| vec2(p.0 as f32 + 0.5, p.1 as f32 + 1.0))
                .min_by(near)
                .map(|p| (p, None))
        };
        match want {
            When::Fire => of(&|t| matches!(t, tile::CAMPFIRE | tile::HEARTH)),
            When::Near(n) if n == "flower" => of(&|t| t == tile::FLOWER),
            When::Near(n) if n == "stump" => of(&|t| matches!(t, tile::STUMP | tile::BARREL)),
            When::Near(_) => of(&|t| matches!(t, tile::MUSHROOM | tile::GLOWCAP)),
            When::Puddle => {
                let all = [-1, 0, 1].into_iter().filter_map(|n| self.world.puddle(x + n * STRETCH));
                let spots = all.map(|p| vec2(p.x, p.y as f32));
                spots.filter(|p| close(*p)).min_by(near).map(|p| (p, None))
            }
            When::Critter => {
                let calm = |m: &&Mob| {
                    m.def().ai == Ai::Graze
                        && m.hp > 0.0
                        && m.anger <= 0.0
                        && m.body.ground
                        && close(m.body.pos)
                };
                let m = self.mobs.iter().filter(calm).min_by(|a, b| near(&a.body.pos, &b.body.pos))?;
                Some((m.body.pos, Some(m.id)))
            }
            _ => None,
        }
    }

    /// Where to fish from near home, looked up once a day, and again when the water there has frozen.
    fn bank(&mut self) -> Option<(P, i8)> {
        if let Some((day, at)) = self.ext.life.stage.shore
            && day == self.day
            && at.is_none_or(|(p, side)| self.casts(p, side.into()))
        {
            return at;
        }
        let w = &self.world;
        let hx = w.hearth.0;
        // The nearest water on either side of home, if there is a way to it.
        let first = |way: i32| {
            (0..STROLL).map(|d| hx + d * way).find_map(|x| {
                let dry = |y: &i32| path::open(w, x, *y) && path::spot(w, x, *y);
                let y = (-3..=3).map(|d| w.surface_at(x) + d).find(dry)?;
                let side = [1, -1].into_iter().find(|s| self.casts((x, y), *s))?;
                Some(((x, y), side as i8))
            })
        };
        let mut banks: Vec<(P, i8)> = [1, -1].into_iter().filter_map(first).collect();
        banks.sort_by_key(|b| (b.0.0 - hx).abs());
        let at = banks.into_iter().find(|b| path::find(w, w.hearth, b.0, WALK, |p| p == b.0).is_some());
        self.ext.life.stage.shore = Some((self.day, at));
        at
    }
    /// Is there open water to cast into from `at`, towards `side`? A puddle is none, nor is closed ice.
    pub(super) fn casts(&self, (x, y): P, side: i32) -> bool {
        let w = &self.world;
        let full = |x: i32, y: i32| matches!(w.liquid(x, y), (a, false) if a >= FULL / 2);
        // What a float meets first on its way down.
        let meets = |x: i32| (0..=4).map(|d| y + d).find(|y| w.solid(x, *y) || full(x, *y));
        let open = |d: i32| meets(x + side * d).filter(|y| !w.solid(x + side * d, *y));
        let wide = |d: i32| open(d).is_some_and(|y| self.pool_size(x + side * d, y, false, POOL) >= POOL);
        // Or a hole in the ice, as far off as a line reaches.
        let hole = |d: i32| open(d).is_some_and(|y| self.opening(x + side * d, y).is_some()) && wide(d);
        !w.solid(x + side, y) && (open(2).is_some() && wide(3) || (2..=4).any(hole))
    }

    /// The scene has ended as it should: whatever comes of it, comes.
    fn curtain(&mut self, p: &Play) {
        let sc = &scenes()[p.scene];
        for (odds, e) in &sc.end {
            if self.ext.life.dice().chance(*odds) {
                self.outcome(p, e);
            }
        }
        for id in &p.cast {
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == *id) {
                // Straight back to whatever needs doing, but at the water nobody is in a hurry.
                k.wait = if sc.kind == Kind::Shore { 1.5 } else { 0.0 };
            }
        }
    }

    fn outcome(&mut self, p: &Play, e: &End) {
        let at = |g: &Game, w: usize| p.cast.get(w).and_then(|id| g.kin.iter().position(|k| k.id == *id));
        let shift = |v: &mut f32, d: i32| *v = (*v + d as f32).clamp(0.0, 100.0);
        let two = (p.cast[0], p.cast.get(1).copied().unwrap_or(p.cast[0]));
        match e {
            End::Spirits(w, d) => {
                if let Some(i) = at(self, *w) {
                    shift(&mut self.kin[i].spirits, *d);
                }
            }
            End::Rest(w, d) => {
                if let Some(i) = at(self, *w) {
                    shift(&mut self.kin[i].rest, *d);
                }
            }
            End::Food(w, d) => {
                if let Some(i) = at(self, *w) {
                    shift(&mut self.kin[i].food, *d);
                }
            }
            End::Feed(w) => {
                if let (Some(i), Some((it, n))) = (at(self, *w), self.best_food()) {
                    self.stores.take(it, 1);
                    self.kin[i].food = (self.kin[i].food + n * 11.0).min(100.0);
                }
            }
            End::Chill(w, d) => {
                if let Some(id) = p.cast.get(*w) {
                    let c = &mut self.ext.life.own_mut(*id).chill;
                    *c = (i32::from(*c) + d).clamp(0, 100) as u8;
                }
            }
            End::Fond(w, d) => {
                if let Some(id) = p.cast.get(*w) {
                    self.warm_to(*id, *d);
                }
            }
            End::Hurt(w, d) => {
                // A nip, never more: nobody goes down over a joke.
                if let Some(i) = at(self, *w)
                    && self.kin[i].hp > *d as f32 * 3.0
                {
                    self.hurt_kin(i, *d as f32, "Nipped by something they were teasing.");
                }
            }
            End::Skill(w, s) => {
                if let Some(i) = at(self, *w) {
                    self.kin[i].train((*s).min(SKILLS.len() - 1), 0.15);
                }
            }
            End::Bond(d) => self.bond_both(two.0, two.1, *d),
            End::Critter => {
                if let Some(m) = self.mobs.iter_mut().find(|m| Some(m.id) == p.beast) {
                    m.body.vel = vec2(f32::from(p.dir) * 5.0, -7.0);
                    m.facing = p.dir;
                    let at = m.body.center();
                    self.fx_at(Sfx::Chatter, at);
                }
            }
            End::Find(it, n, line) => {
                self.stores.add(find_item(it), *n);
                self.say(p.at - vec2(0.0, 1.8), item_def(find_item(it)).label.clone(), [255, 226, 150]);
                if !line.is_empty() {
                    self.chronicle.push((self.day, line.clone(), super::tales::Tone::Wonder));
                }
            }
            // It came ashore in the middle of the scene (landing.rs).
            End::Fish(_) => {}
            End::Grudge(why) => {
                self.grudge(two.1, two.0, why, 0);
            }
            End::FellOut => self.fell_out(two.0, two.1),
            End::MadeUp => self.made_up(two.0, two.1),
            End::Deed(w) => {
                if let Some(id) = p.cast.get(*w) {
                    self.ext.life.own_mut(*id).deeds.kind += 1;
                }
            }
            End::Calm(w) => {
                if let Some(id) = p.cast.get(*w) {
                    self.ext.life.own_mut(*id).shaken = 0;
                }
            }
            End::Heal(w) => {
                if let Some(id) = p.cast.get(*w) {
                    self.ext.life.own_mut(*id).grief.pop();
                }
            }
        }
    }

    /// What someone makes of the people with Lanterns goes up or down.
    pub(super) fn warm_to(&mut self, id: u32, d: i32) {
        let f = &mut self.ext.life.own_mut(id).fond;
        *f = (i32::from(*f) + d).clamp(-100, 100) as i8;
    }

    /// Fear you can read: a double take, what they carry flung down if it slows them, arms up,
    /// a peek from behind someone braver, and the shaking after. Whether to run is decided in
    /// threat.rs; this only shows it.
    pub(super) fn fears(&mut self) {
        for i in 0..self.kin.len() {
            let k = &self.kin[i];
            let (id, tick, at) = (k.id, self.tick, k.body.pos);
            let since = self.ext.life.own(id).map_or(0, |o| o.scared);
            // Out of its sight they still run on for a while: legs do not know it is over.
            let bolting = since > 0 && tick < since + 5 * 60 && k.task == Task::Walk && !k.arrived();
            let afraid = (self.fleeing(i) || bolting) && k.downed <= 0.0;
            if !afraid && since == 0 {
                continue;
            }
            if afraid {
                let home = self.at_home(i, k.tile());
                if since == 0 {
                    self.ext.life.own_mut(id).scared = tick;
                    self.act(id, Do::Startle, 0.45);
                    let load: u32 = self.kin[i].carry.iter().map(|s| s.n).sum();
                    // Only a load worth running lighter for, and never at their own door.
                    if load >= 14 && !home {
                        for s in std::mem::take(&mut self.kin[i].carry) {
                            self.drop_item(at - vec2(0.0, 0.5), s.id, s.n);
                        }
                        self.kin[i].think("Take it! Take the rocks!");
                    }
                } else if (tick - since) % 50 == 28 {
                    let shield = self.kin.iter().any(|o| {
                        o.id != id
                            && o.downed <= 0.0
                            && matches!(o.gear.stance, Some((super::threat::Stance::Fight, ..)))
                            && o.body.pos.distance(at) < 3.0
                    });
                    let act = if shield {
                        Do::Peek
                    } else if home && self.kin[i].arrived() {
                        Do::Cower
                    } else {
                        Do::Panic
                    };
                    self.act(id, act, 0.9);
                }
            } else if self.kin[i].downed > 0.0 {
                self.ext.life.own_mut(id).scared = 0;
            } else {
                let o = self.ext.life.own_mut(id);
                o.scared = 0;
                o.shaken = tick;
                self.act(id, Do::Shiver, 2.2);
                // They will want to tell someone, once it is quiet.
                let s = &mut self.ext.life.stage;
                s.next = s.next.min(tick + 9 * 60).max(tick);
            }
        }
    }
}

enum Go {
    On,
    Cut,
    Done,
}

/// For tests and the shot tool: starts scene `name` with whoever is needed, regardless of the
/// weather. The Kin are put in place.
impl Game {
    pub fn stage_now(&mut self, name: &str, at: Vec2, dir: i8, it: ItemId) -> bool {
        let Some(n) = scene_named(name) else { return false };
        let sc = &scenes()[n];
        if self.kin.len() < sc.cast {
            return false;
        }
        for w in 0..sc.cast {
            let k = &mut self.kin[w];
            k.reset_task();
            k.body.pos = at + vec2(sc.slot(w) * f32::from(dir), 0.0);
            k.body.vel = Vec2::ZERO;
        }
        let ids: Vec<u32> = self.kin[..sc.cast].iter().map(|k| k.id).collect();
        let mut p = self.new_play(n, ids, at, dir);
        if it != 0 {
            p.it = it;
        }
        p.beast = sc.when.iter().find_map(|w| self.thing(0, w)).and_then(|t| t.1);
        self.begin(&mut p);
        self.ext.life.stage.plays.push(p);
        true
    }
}

/// Names of things in hand that are not items of the pack.
pub fn prop_item(name: &str, it: ItemId) -> Option<ItemId> {
    match name {
        "" | "hat" | "broom" | "book" | "flower" | "stick" | "blanket" | "echo" | "friend" | "boulder"
        | "boot" | "own_pick" => None,
        "@fish" => Some(it),
        n => Some(find_item(n)),
    }
}

/// Rolls that belong to nobody in particular.
pub(super) fn roll(seed: u32, salt: i32) -> f32 {
    let mut d = Dice::new(u64::from(hash2(seed as i32, salt)));
    d.f()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::item;
    use crate::sim::player::Input;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn the_script_reads_and_holds_together() {
        let antics = scenes().iter().filter(|s| s.kind == Kind::Antic).count();
        let together = scenes().iter().filter(|s| s.kind == Kind::Antic && s.cast > 1).count();
        println!("{} scenes, {antics} antics, {together} of them for two or more", scenes().len());
        assert!(antics >= 25);
        let mut names = BTreeSet::new();
        for s in scenes() {
            assert!(names.insert(&s.name), "{} twice", s.name);
            assert!((3.0..11.0).contains(&s.len), "{} lasts {}", s.name, s.len);
            for (n, b) in s.beats.iter().enumerate() {
                assert!(b.w < s.cast, "{} has no person {}", s.name, b.w);
                prop_item(&b.prop, 0);
                for seed in 0..5 {
                    let w = words(b, n, seed, 0, item::PIE, "Bram");
                    assert!(w.is_none_or(|w| !w.contains(['@', '{', ';'])), "{}", s.name);
                }
            }
            for (_, e) in &s.end {
                if let End::Find(it, ..) = e {
                    find_item(it);
                }
            }
            for w in &s.when {
                if let When::Stock(it) = w {
                    find_item(it);
                }
            }
        }
    }

    /// Every new world has a pond near home, and in summer the Kin know a dry place by it with open
    /// water in front, if there is a way to it. Where it stays frozen nobody casts a line onto the
    /// ice, and in winter nowhere.
    #[test]
    fn the_kin_find_the_pond_near_home() {
        use crate::sim::fishing::surface;
        use crate::sim::ice::is_ice;
        let mut open = 0;
        for seed in 1..=12 {
            let mut g = Game::new(seed);
            g.keep_world();
            g.set_date(9.4);
            let hx = g.world.hearth.0;
            let pond = g.world.waters_near(hx - 100, hx + 100)[0];
            if is_ice(g.world.get(pond.x, pond.level)) {
                assert_eq!(g.bank(), None, "seed {seed}: a line on the ice");
                continue;
            }
            let Some((at, side)) = g.bank() else {
                // Some homes have a chasm between them and the pond.
                let w = &g.world;
                let banks =
                    [pond.x - pond.half - 2, pond.x + pond.half + 2].map(|x| (x, w.surface_at(x) - 1));
                let way = banks.iter().any(|b| path::find(w, w.hearth, *b, 20_000, |p| p == *b).is_some());
                assert!(!way, "seed {seed}: no place to fish from at {pond:?}");
                continue;
            };
            open += 1;
            let x = at.0 as f32 + 0.5 + 2.0 * f32::from(side);
            let top = surface(&g.world, vec2(x, at.1 as f32)).map(|y| y - at.1 as f32);
            assert!(top.is_some_and(|y| (0.9..5.0).contains(&y)), "seed {seed}: water {top:?} under {at:?}");
            let stand = path::open(&g.world, at.0, at.1) && path::spot(&g.world, at.0, at.1);
            assert!(stand, "seed {seed}: {at:?} is no place to stand");
            let from = g.kin[0].tile();
            assert!(
                g.way(from, at, WALK, |p| p == at).is_some(),
                "seed {seed}: no way from {from:?} to {at:?}"
            );
            g.set_date(21.3);
            assert_eq!(g.bank(), None, "seed {seed}: a line on the ice in winter");
        }
        assert!(open >= 5, "only {open} open ponds");
    }

    /// Weeks of quiet life: many different scenes, no short repeats, none in danger, and gaps
    /// that are neither a clock nor a crowd.
    #[test]
    fn days_are_never_the_same() {
        let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
        let mut gaps = vec![];
        let (mut shown, mut cut, mut days) = (0, 0, 0);
        for seed in [2, 5, 9] {
            let mut g = super::super::balance::village(seed);
            g.stores.add(item::PIE, 60);
            g.stores.add(item::BERRY, 200);
            for _ in 0..3 {
                let at = g.kin[0].body.pos;
                g.spawn_kin(at);
            }
            let mut last: Option<u64> = None;
            let mut seen: Vec<(u16, u64)> = vec![];
            for _ in 0..36_000 * 6 {
                g.step(&Input::default());
                g.player.hp = 100.0;
                for f in std::mem::take(&mut g.fx) {
                    match f {
                        Fx::Scene { scene, at, .. } if scenes()[scene as usize].kind != Kind::Direct => {
                            assert!(!g.tense() && !g.threatened(at), "a scene in danger");
                            let s = &scenes()[scene as usize];
                            if let Some(t) = last {
                                gaps.push((g.tick - t) as f32 / 60.0);
                            }
                            last = Some(g.tick);
                            if !matches!(s.kind, Kind::Row | Kind::Peace) {
                                assert!(
                                    !seen.iter().rev().take(9).any(|p| p.0 == scene),
                                    "{} again so soon",
                                    s.name
                                );
                            }
                            seen.push((scene, g.tick));
                            *kinds.entry(s.name.clone()).or_insert(0) += 1;
                            shown += 1;
                        }
                        Fx::Cut(_) => cut += 1,
                        _ => {}
                    }
                }
            }
            days += 6;
        }
        gaps.sort_by(f32::total_cmp);
        let at = |q: f32| gaps[((gaps.len() - 1) as f32 * q) as usize];
        let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
        let dev = (gaps.iter().map(|g| (g - mean).powi(2)).sum::<f32>() / gaps.len() as f32).sqrt();
        println!(
            "{shown} scenes in {days} days, {} different, {cut} broken off; gaps: p5 {:.0} s, median {:.0} s, p95 {:.0} s, mean {mean:.0}, spread {dev:.0}",
            kinds.len(),
            at(0.05),
            at(0.5),
            at(0.95)
        );
        println!("{kinds:?}");
        assert!(kinds.len() >= 28, "only {} different scenes", kinds.len());
        assert!(shown / days >= 5, "too quiet: {shown} in {days} days");
        assert!(at(0.05) > 14.0, "crowded: {}", at(0.05));
        assert!(dev > mean * 0.3, "like a clock: {dev} around {mean}");
        let most = kinds.values().max().copied().unwrap_or(0);
        assert!(most * 6 < shown, "one scene takes over: {kinds:?}");
    }

    /// Somebody who has no scene in them just now does not keep the others from theirs: a breather
    /// is short, and the next look comes only seconds later.
    #[test]
    fn one_without_a_scene_does_not_stop_the_others() {
        let mut g = super::super::balance::village(4);
        g.step(&Input::default());
        g.kin.truncate(3);
        g.ext.arrivals.clear();
        let (hx, hy) = g.world.hearth;
        let far = vec2(hx as f32 + 60.5, g.world.surface_at(hx + 60) as f32);
        let spots = [-2.5, 1.5].map(|d| vec2(hx as f32 + d, hy as f32 + 1.0));
        // A beast beside the third, and the player as well, so that they are the likeliest to be asked.
        g.spawn_mob(crate::sim::db::creature("gloamling"), far + vec2(4.0, -1.0), false);
        g.player.teleport(far);
        let mut led = 0;
        for _ in 0..30 {
            g.ext.life.stage = Stage::default();
            for (k, at) in g.kin.iter_mut().zip([spots[0], spots[1], far]) {
                k.reset_task();
                k.wait = 9.0;
                k.body.pos = at;
            }
            assert!(g.threatened(far) && (0..3).all(|i| g.at_ease(i)));
            led += u32::from(g.cue());
        }
        println!("{led} of 30 looks found a scene");
        assert!(led >= 27, "only {led} of 30 looks found a scene");
    }

    #[test]
    fn a_scene_makes_way_for_work_and_danger() {
        let mut g = Game::new(4);
        g.step(&Input::default());
        let at = g.kin[0].body.pos;
        assert!(g.stage_now("high_five_miss", at, 1, 0));
        for _ in 0..30 {
            g.step(&Input::default());
        }
        assert!(g.on_stage(g.kin[0].id));
        let p = g.kin[1].tile();
        g.kin[1].go(vec![p, (p.0 + 1, p.1)], Task::Walk);
        g.fx.clear();
        g.step(&Input::default());
        assert!(!g.on_stage(g.kin[0].id));
        assert!(g.fx.iter().any(|f| matches!(f, Fx::Cut(_))));
    }

    /// A scene about a thing is played right beside it, and where there is no such thing it does not
    /// begin. A creature waits for them, and snow is only thrown where it lies.
    #[test]
    fn a_scene_about_a_thing_is_played_beside_it() {
        let named = |s: &Scene| {
            s.when.iter().any(|w| matches!(w, When::Fire | When::Near(_) | When::Critter | When::Puddle))
        };
        for s in scenes() {
            assert_eq!(named(s), s.by.is_some(), "{}: by goes with the thing in when", s.name);
        }
        let mut g = super::super::balance::village(4);
        g.kin.truncate(3);
        g.ext.arrivals.clear();
        let (hx, _) = g.world.hearth;
        let (x, y) = (hx + 40, g.world.surface_at(hx + 40) - 1);
        for dx in -14..=14 {
            for ty in y - 13..=y {
                g.world.set(x + dx, ty, tile::AIR);
                g.world.set_liquid(x + dx, ty, 0, false);
            }
            g.world.set(x + dx, y + 1, tile::GRASS);
        }
        g.set_date(8.3);
        g.mobs.clear();
        let ready = |g: &mut Game, name: &str| {
            g.ext.life.stage.plays.clear();
            for (n, k) in g.kin.iter_mut().enumerate() {
                k.reset_task();
                k.body.pos = vec2(x as f32 - 2.5 + n as f32, y as f32 + 1.0);
                k.wait = 9.0;
            }
            let (a, b) = (g.kin[0].id, g.kin[1].id);
            g.bond_both(a, b, 60);
            g.cast(0, scene_named(name).unwrap(), &[0, 1, 2])
        };
        for (name, thing) in [
            ("warm_up", tile::CAMPFIRE),
            ("tall_tale", tile::CAMPFIRE),
            ("mushroom_head", tile::MUSHROOM),
            ("flower_loves", tile::FLOWER),
            ("arm_wrestle", tile::STUMP),
        ] {
            assert!(!ready(&mut g, name), "{name} without its thing");
            g.world.set(x + 2, y, thing);
            assert!(ready(&mut g, name), "{name} beside its thing");
            let p = &g.ext.life.stage.plays[0];
            let ahead = (x as f32 + 2.5 - p.at.x) * f32::from(p.dir);
            assert!((ahead - scenes()[p.scene].by.unwrap()).abs() < 0.01, "{name}: {ahead} ahead");
            g.world.set(x + 2, y, tile::AIR);
        }
        assert!(!ready(&mut g, "pet_critter") && !ready(&mut g, "snowball"));
        let i =
            g.spawn_mob(super::super::db::creature("woolback"), vec2(x as f32 + 3.5, y as f32 + 0.4), false);
        (0..30).for_each(|_| g.step(&Input::default()));
        assert!(ready(&mut g, "pet_critter"));
        let at = g.mobs[i].body.pos.x;
        for _ in 0..400 {
            g.step(&Input::default());
        }
        let went = (g.mobs[i].body.pos.x - at).abs();
        assert!(went < 0.6, "it went {went} tiles while it was petted");
        g.world.set(x, y + 1, tile::SNOW);
        assert!(!ready(&mut g, "snowball"), "one snowy tile is not enough for two");
        (-14..=14).for_each(|dx| g.world.set(x + dx, y + 1, tile::SNOW));
        assert!(ready(&mut g, "snowball"));
    }
}
