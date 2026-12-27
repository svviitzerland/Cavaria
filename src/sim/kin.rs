//! The Kin: needs, work, fear, friendship. Each always shows what it is thinking.
use super::body::{Body, DT, GRAVITY};
use super::brain::Situation;
use super::colony::{Gear, JOBS};
use super::db::{ItemId, ItemKind, Station, Tool, db, item, item_def, tile, tile_def};
use super::game::{Cmd, Fx, Game, MarkKind, Sfx, tile_center};
use super::inv::Stack;
use super::names;
use super::path::{self, P};
use super::ready::About;
use super::renown::Boon;
use super::tales::{Tale, Tone, short};
use super::threat::Stance;
use super::world::World;

/// Every person, the one you steer included: wide enough to read, short enough for a one-tile
/// tunnel. Whatever a Kin can walk through, so can you.
pub const BODY: (f32, f32) = (0.6, 0.95);
/// Ticks a work spot no way reached is left alone by Kin from the same stretch: 30 seconds.
const UNREACHED_FOR: u64 = 1800;
/// What somebody looks for a plain way to, as bits.
const TO_BED: u8 = 1;
const TO_HOME: u8 = 2;
const TO_STORES: u8 = 4;
/// How many dig in the Kin's own mine at a time.
const MINERS: usize = 2;
/// Fuller than this nobody eats just because they stand at the larder.
const PECKISH: f32 = 65.0;
/// Searches without a way (about ten seconds) before a follower says they cannot reach you.
const LOST: u16 = 40;
/// How far a Kin's blow reaches, counted to a beast's hide as a player's is.
const ARM: f32 = 1.45;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Trait {
    Brave,
    Timid,
    Glutton,
    Cheerful,
    Gloomy,
    Clumsy,
    Strong,
    Nimble,
    Homebody,
    Explorer,
    Stubborn,
    Kindhearted,
    NightOwl,
    Booming,
    Tidy,
    GreenThumb,
}
impl Trait {
    pub const ALL: [Trait; 16] = [
        Trait::Brave,
        Trait::Timid,
        Trait::Glutton,
        Trait::Cheerful,
        Trait::Gloomy,
        Trait::Clumsy,
        Trait::Strong,
        Trait::Nimble,
        Trait::Homebody,
        Trait::Explorer,
        Trait::Stubborn,
        Trait::Kindhearted,
        Trait::NightOwl,
        Trait::Booming,
        Trait::Tidy,
        Trait::GreenThumb,
    ];
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Trait::Brave => ("Brave", "Fights instead of fleeing."),
            Trait::Timid => ("Timid", "Runs early, survives often."),
            Trait::Glutton => ("Glutton", "Eats twice as much, works very happily after."),
            Trait::Cheerful => ("Cheerful", "Spirits recover quickly, and it spreads."),
            Trait::Gloomy => ("Gloomy", "Spirits sink easily."),
            Trait::Clumsy => ("Clumsy", "Things happen near them."),
            Trait::Strong => ("Strong", "Digs and hits harder."),
            Trait::Nimble => ("Nimble", "Walks and climbs faster."),
            Trait::Homebody => ("Homebody", "Rests faster at home, and loves a nice room."),
            Trait::Explorer => ("Explorer", "Walks faster in the deep and is not afraid of the dark."),
            Trait::Stubborn => ("Stubborn", "Very hard to kill."),
            Trait::Kindhearted => ("Kindhearted", "Makes friends easily. Goes back for the fallen."),
            Trait::NightOwl => ("Night Owl", "Needs half the sleep."),
            Trait::Booming => ("Booming", "Cannot whisper. The deep notices."),
            Trait::Tidy => ("Tidy", "Carries more before going to put it away."),
            Trait::GreenThumb => ("Green Thumb", "Plants like them."),
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Role {
    Helper,
    Digger,
    Builder,
    Grower,
    Guard,
}
impl Role {
    pub const ALL: [Role; 5] = [Role::Helper, Role::Digger, Role::Builder, Role::Grower, Role::Guard];
    pub fn label(self) -> &'static str {
        ["Helper", "Digger", "Builder", "Grower", "Guard"][self as usize]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Mark {
    Dig,
    Build(ItemId),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct MarkEntry {
    pub mark: Mark,
    pub by: u32,
    /// Tick before which nobody should try again.
    pub retry: u64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum Task {
    Idle,
    Walk,
    Dig(P),
    Build(P),
    Chop(P),
    Gather(P),
    Plant(P),
    Cook(u16),
    Deposit,
    Eat,
    Sleep,
    /// Resting at home, or at a campfire before there is one.
    Rest,
    Chat(u32),
    Help(u32),
    /// Pick up whatever lies about here and carry it home.
    Fetch(P),
}

pub const SKILLS: [&str; 6] = ["Digging", "Building", "Growing", "Cooking", "Fighting", "Scouting"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Kin {
    pub id: u32,
    pub name: String,
    /// Seed for hair, beard and clothes.
    pub look: u32,
    pub traits: [Trait; 2],
    pub body: Body,
    pub facing: i8,
    pub hp: f32,
    pub food: f32,
    pub rest: f32,
    pub spirits: f32,
    pub role: Role,
    pub follow: bool,
    pub skills: [f32; 6],
    pub task: Task,
    pub route: Vec<P>,
    pub step: usize,
    pub work: f32,
    pub carry: Vec<Stack>,
    pub thought: String,
    pub memories: Vec<(u32, String)>,
    pub bonds: Vec<(u32, i32)>,
    /// How things stand with others: who, friend (true) or feud, and since which day.
    pub ties: Vec<(u32, bool, u32)>,
    /// Seconds dazed after the Hush touched them.
    pub muted: f32,
    /// Seconds left to be rescued.
    pub downed: f32,
    pub bed: Option<P>,
    pub cd: f32,
    pub wait: f32,
    pub hurt: f32,
    pub swing: f32,
    pub walk: f32,
    pub climbing: bool,
    pub asleep: bool,
    pub joined: u32,
    #[serde(skip)]
    pub gear: Gear,
}

/// Ticks after a block during which a digger looks for the next one there before anything else, and
/// how far off that may be.
const STAYS: u64 = 600;
/// How far around a player those who are with them take on what is marked.
const BESIDE: i32 = 16;
const NEXT_TO: i32 = 12;
/// Marks looked at in one think, the nearest first.
const LOOKS: usize = 24;
/// Rest below which somebody goes to bed at night, whatever there is to do of their own accord.
const TIRED: f32 = 40.0;
/// Tiles searched for a way to a spot with a floor. Past that, hanging on will do.
const FLOOR_LOOK: usize = 600;

impl Kin {
    pub fn has(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }
    pub fn max_hp(&self) -> f32 {
        if self.has(Trait::Stubborn) { 95.0 } else { 60.0 }
    }
    pub fn reset_task(&mut self) {
        self.task = Task::Idle;
        self.route.clear();
        self.step = 0;
        self.work = 0.0;
        self.wait = 0.0;
        self.asleep = false;
        self.gear.aid = super::brain::Aid::None;
    }
    pub fn think(&mut self, t: impl Into<String>) {
        self.thought = t.into();
    }
    pub fn train(&mut self, skill: usize, amount: f32) {
        let s = &mut self.skills[skill];
        *s = (*s + amount / (1.0 + *s * 0.7)).min(10.0);
    }
    pub fn tile(&self) -> P {
        self.body.tile()
    }
    pub fn bond(&self, id: u32) -> i32 {
        self.bonds.iter().find(|b| b.0 == id).map_or(0, |b| b.1)
    }
    pub fn add_bond(&mut self, id: u32, d: i32) -> i32 {
        if let Some(b) = self.bonds.iter_mut().find(|b| b.0 == id) {
            b.1 = (b.1 + d).clamp(-100, 100);
            b.1
        } else {
            self.bonds.push((id, d));
            d
        }
    }
    pub fn remember(&mut self, day: u32, what: impl Into<String>) {
        self.memories.push((day, what.into()));
        if self.memories.len() > 8 {
            self.memories.remove(0);
        }
    }
    pub(super) fn carried(&self) -> u32 {
        self.carry.iter().map(|s| s.n).sum()
    }
    pub(super) fn pocket(&mut self, id: ItemId, n: u32) {
        match self.carry.iter_mut().find(|s| s.id == id) {
            Some(s) => s.n += n,
            None => self.carry.push(Stack { id, n }),
        }
    }
    pub fn go(&mut self, route: Vec<P>, task: Task) {
        self.gear.still = 0.0;
        self.gear.ordered = false;
        self.gear.aid = super::brain::Aid::None;
        self.gear.scaffold = None;
        self.gear.goal = None;
        self.gear.duty = None;
        self.gear.care = None;
        self.gear.why.clear();
        self.route = route;
        self.step = 0;
        self.work = 0.0;
        self.task = task;
    }
    pub fn arrived(&self) -> bool {
        self.step >= self.route.len()
    }
}

impl Game {
    pub fn spawn_kin(&mut self, at: Vec2) -> usize {
        let mut name = names::kin(&mut self.rng);
        while self.kin.iter().any(|k| short(&k.name) == short(&name)) {
            name = names::kin(&mut self.rng);
        }
        let a = *self.rng.pick(&Trait::ALL);
        let mut b = *self.rng.pick(&Trait::ALL);
        let clash = |a: Trait, b: Trait| {
            a == b
                || matches!(
                    (a, b),
                    (Trait::Brave, Trait::Timid)
                        | (Trait::Timid, Trait::Brave)
                        | (Trait::Cheerful, Trait::Gloomy)
                        | (Trait::Gloomy, Trait::Cheerful)
                        | (Trait::Homebody, Trait::Explorer)
                        | (Trait::Explorer, Trait::Homebody)
                )
        };
        while clash(a, b) {
            b = *self.rng.pick(&Trait::ALL);
        }
        let skills = std::array::from_fn(|_| self.rng.range(0.0, 2.5));
        let id = self.id();
        let look = self.rng.u32();
        let mut k = Kin {
            id,
            name,
            look,
            traits: [a, b],
            body: Body::new(at, BODY.0, BODY.1),
            facing: 1,
            hp: 60.0,
            food: 80.0,
            rest: 85.0,
            spirits: 70.0,
            role: Role::Helper,
            follow: false,
            skills,
            task: Task::Idle,
            route: vec![],
            step: 0,
            work: 0.0,
            carry: vec![],
            thought: "New day, same mountain.".into(),
            memories: vec![],
            bonds: vec![],
            ties: vec![],
            muted: 0.0,
            downed: 0.0,
            bed: None,
            cd: 0.0,
            wait: 0.0,
            hurt: 0.0,
            swing: 0.0,
            walk: 0.0,
            climbing: false,
            asleep: false,
            joined: self.day,
            gear: Gear { jobs: Role::Helper.jobs(), ..Default::default() },
        };
        k.hp = k.max_hp();
        self.kin.push(k);
        self.kin.len() - 1
    }

    pub fn free_captive(&mut self, x: i32, y: i32) {
        let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
        let i = self.spawn_kin(at);
        let name = self.kin[i].name.clone();
        let day = self.day;
        let who = self.player.name.clone();
        let three = self.kin.iter().filter(|k| k.follow).count() >= 3;
        let k = &mut self.kin[i];
        k.follow = !three;
        k.remember(day, format!("{who} cut me out of the dark."));
        k.think("You came. Somebody came!");
        for s in &mut k.skills {
            *s += 1.5;
        }
        self.stats.rescued += 1;
        self.fx.push(Fx::Ring { at, r: 10.0, color: [1.0, 0.9, 0.7], ping: false });
        self.tell(Tale::Rescue, &who, &name, "", 0);
        self.chronicle.push((day, format!("{name} joined the Kin."), Tone::Home));
        // Whoever is cut free sleeps in the first free bed there is.
        self.kin[i].bed = self.free_bed();
    }

    pub fn revive(&mut self, i: usize) {
        let day = self.day;
        let who = self.player.name.clone();
        let k = &mut self.kin[i];
        k.downed = 0.0;
        k.hp = k.max_hp() * 0.5;
        k.reset_task();
        k.remember(day, format!("{who} picked me up off the stone."));
        k.think("I saw the ceiling of the world. It needs dusting.");
        let (name, at) = (k.name.clone(), k.body.center());
        self.fx.push(Fx::Ring { at, r: 6.0, color: [1.0, 0.9, 0.7], ping: false });
        self.tell(Tale::Downed, &name, "", "", 0);
    }

    pub fn hurt_kin(&mut self, i: usize, dmg: f32, cause: &str) {
        let guard = 1.0 - self.boons.of(Boon::Tough);
        let k = &self.kin[i];
        let gear = self.garb_of(k.gear.garb);
        let grit = self.grit();
        let k = &mut self.kin[i];
        if k.downed > 0.0 {
            return;
        }
        let d = (dmg - gear * 0.6).max(dmg * 0.25) * guard / grit;
        k.hp -= d;
        k.hurt = 0.25;
        k.asleep = false;
        let at = k.body.center();
        let down = k.hp <= 0.0;
        if down {
            k.hp = 0.0;
            k.downed = if k.has(Trait::Stubborn) { 90.0 } else { 50.0 };
            k.reset_task();
            k.think("Help...");
            k.remember(self.day, cause.trim_end_matches('.').to_string());
            // life: what to put on the stone, should it come to that.
            let id = k.id;
            self.ext.life.own_mut(id).blow = cause.to_string();
        }
        let name = k.name.clone();
        self.fx.push(Fx::Number { at: at - vec2(0.0, 0.8), v: d.ceil() as i32, color: [255, 150, 130] });
        self.fx_at(Sfx::MobHurt, at);
        if down {
            let t = self.kin[i].tile();
            let hot = path::lava(&self.world, t.0, t.1);
            // Trouble by the fire is no reason to shun home.
            if (t.0 - self.world.hearth.0).abs() > 30 || (t.1 - self.world.hearth.1).abs() > 14 {
                self.scar(t, if hot { super::mind::Woe::Lava } else { super::mind::Woe::Fall });
            }
        }
        if down {
            self.toast(
                format!("{} is down!", short(&name)),
                format!("{cause} Reach them and press E."),
                [255, 110, 100],
            );
        }
    }

    fn bury(&mut self, i: usize) {
        let k = self.kin.remove(i);
        // life: the last breath, the soul, the stone and what was theirs (passing.rs).
        let cause = self.last_words(&k);
        self.pass_away(&k, &cause);
        let day = self.day;
        for o in &mut self.kin {
            let close = o.bond(k.id) >= 40;
            o.spirits = (o.spirits - if close { 45.0 } else { 18.0 }).max(0.0);
            o.remember(day, format!("We lost {}.", short(&k.name)));
            if close {
                o.think(format!("{} should be here.", short(&k.name)));
            }
        }
        self.director.mourned = Some((k.name.clone(), self.day + 1));
        self.tell(Tale::Death, &k.name, &cause, "", 0);
    }

    /// Followers travel with you (a journey, a seal's breaking) and are seen to arrive beside you.
    pub fn bring_followers(&mut self) {
        let at = self.player.body.pos;
        let mut dx = -0.8;
        let mut came = vec![];
        // Only those who keep up with whoever travelled.
        let mine: Vec<u32> = self.kin.iter().filter(|k| self.leads_now(k.id)).map(|k| k.id).collect();
        for k in self.kin.iter_mut().filter(|k| k.follow && k.downed <= 0.0 && mine.contains(&k.id)) {
            k.body.pos = at + vec2(dx, 0.0);
            if !k.body.fits(&self.world) {
                k.body.pos = at;
            }
            dx += 0.8;
            k.body.vel = Vec2::ZERO;
            k.reset_task();
            came.push(k.id);
        }
        for (n, id) in came.into_iter().enumerate() {
            self.arrive_after(id, super::arrive::Style::Hop, 0.15 * n as f32);
        }
    }

    // ---- marks ---------------------------------------------------------------------------------

    pub fn mark(&mut self, kind: MarkKind, a: P, b: P) {
        let held = self.player.held().filter(|s| item_def(s.id).tile.is_some());
        let mut n = 0;
        for y in a.1.min(b.1)..=a.1.max(b.1) {
            for x in a.0.min(b.0)..=a.0.max(b.0) {
                let t = self.world.get(x, y);
                let mark = match kind {
                    MarkKind::Clear => {
                        self.marks.remove(&(x, y));
                        if self.own_plan((x, y)) {
                            self.plan_refused((x, y));
                        }
                        continue;
                    }
                    MarkKind::Dig => {
                        let d = tile_def(t);
                        if t == tile::AIR || d.hard < 0.0 || n >= 400 {
                            continue;
                        }
                        Mark::Dig
                    }
                    MarkKind::Build => match held {
                        Some(s) if (t == tile::AIR || tile_def(t).frail) && n < 400 => Mark::Build(s.id),
                        _ => continue,
                    },
                };
                self.ext.mind.plans.remove(&(x, y));
                self.marks.insert((x, y), MarkEntry { mark, by: 0, retry: 0 });
                n += 1;
            }
        }
        self.stats.marks += n;
        if n > 0 {
            self.rouse();
            self.fx_at(Sfx::Chest, self.player.body.center());
        }
    }

    /// What was to be dug here is gone, and so is the mark.
    pub(super) fn unmark(&mut self, p: P) {
        if self.marks.get(&p).is_some_and(|m| m.mark == Mark::Dig) {
            self.marks.remove(&p);
        }
    }
    /// Has a player marked something that can be dug right now?
    pub(super) fn digs_wait(&self) -> bool {
        self.marks.iter().any(|(p, m)| {
            m.mark == Mark::Dig
                && m.retry <= self.tick
                && !self.own_plan(*p)
                && self.exposed(p.0, p.1)
                // Open to a sealed pocket only, nobody gets at it: that is nothing to wait for.
                && self.ext.brain.reach.near(*p, 1)
        })
    }

    // ---- tick ----------------------------------------------------------------------------------

    pub(super) fn kin_tick(&mut self) {
        self.ext.brain.tick_nodes = self.ext.brain.nodes.get();
        let ceiling = self.ext.brain.tick_nodes + super::brain::CAP;
        // Put off for want of room in the last tick: they think before anybody else.
        let free = |k: &Kin| k.task == Task::Idle && k.wait <= 0.0 && k.downed <= 0.0;
        let put_off = |k: &&Kin| k.gear.cuts > 0 && k.gear.due && free(k);
        let first = self.kin.iter().filter(put_off).max_by_key(|k| (k.gear.cuts, std::cmp::Reverse(k.id)));
        self.ext.brain.first = first.map(|k| k.id);
        self.reach_tick();
        self.mind_tick();
        self.build_tick();
        self.trek_tick();
        self.hand_out();
        let mut dead = None;
        self.rescue_call();
        self.haul_tick();
        for i in 0..self.kin.len() {
            self.kin_needs(i);
            if self.hangs(self.kin[i].id) {
                continue;
            }
            self.kin_unstick(i);
            self.kin_hazards(i);
            if self.kin[i].downed > 0.0 {
                // Still subject to the ground: the fallen fall, and lava finishes quickly.
                let lava =
                    self.kin[i].body.lava || self.world.liquid(self.kin[i].tile().0, self.kin[i].tile().1).1;
                self.kin[i].downed -= DT * if lava { 6.0 } else { 1.0 };
                if self.kin[i].downed <= 0.0 {
                    dead = Some(i);
                }
                self.rise(i, lava);
                self.kin_move(i);
                continue;
            }
            if self.kin_fight(i) {
                self.kin[i].gear.cuts = 0;
            } else {
                self.ext.brain.limit = Some(ceiling);
                self.kin_think(i);
                self.kin_follow_check(i);
                self.ext.brain.limit = None;
            }
            self.drill(i);
            self.kin_move(i);
            let at_it = self.kin[i].work > 0.25;
            self.kin_work(i);
            // In a fight they keep their beat: strike, step out, look again.
            self.kin[i].gear.fresh = at_it && self.kin[i].task == Task::Idle && !self.tense();
        }
        if let Some(i) = dead {
            self.bury(i);
        }
        if self.tick.is_multiple_of(300) {
            let live: Vec<u32> = self.kin.iter().map(|k| k.id).collect();
            for m in self.marks.values_mut() {
                if m.by != 0 && !live.contains(&m.by) {
                    m.by = 0;
                }
            }
        }
    }

    fn kin_needs(&mut self, i: usize) {
        if (self.tick + i as u64 * 11).is_multiple_of(60) {
            let (x, y) = self.kin[i].tile();
            let dark = !self.lit(x, y);
            if dark && !self.kin[i].gear.dark && self.kin[i].has(Trait::Timid) {
                self.kin[i].think("Too dark. Who is there? Nobody? Good.");
            }
            self.kin[i].gear.dark = dark;
        }
        let mend = self.boons.of(Boon::Mend);
        // A Hall lifts everyone; a home lifts whoever has one.
        let lift = self.best_room(super::rooms::Kind::Hall) * 100.0 + self.boons.of(Boon::Appetite) * 40.0;
        let home = self.kin[i].bed.is_some_and(|b| self.is_home(b));
        // Sleeping in one's own Bedroom rests faster, the more so in a fine one.
        let snug = if home && self.kin[i].asleep {
            let b = self.kin[i].bed.unwrap_or_default();
            let near = self.kin[i].tile();
            if (near.0 - b.0).abs() <= 2 && (near.1 - b.1).abs() <= 1 {
                self.room_here(b, super::rooms::Kind::Bedroom)
                    * if self.kin[i].has(Trait::Homebody) { 1.5 } else { 1.0 }
            } else {
                0.0
            }
        } else {
            0.0
        };
        let cheer = self.kin.iter().any(|k| k.has(Trait::Cheerful));
        // life: stamina and hard work.
        let wear = self.wear(&self.kin[i]);
        let k = &mut self.kin[i];
        let glut = if k.has(Trait::Glutton) { 2.0 } else { 1.0 };
        let owl = if k.has(Trait::NightOwl) { 0.5 } else { 1.0 };
        k.cd -= DT;
        k.wait -= DT;
        k.hurt -= DT;
        k.muted -= DT;
        k.swing = (k.swing - DT * 5.0).max(0.0);
        k.food = (k.food - DT * 0.11 * glut * (1.0 - self.boons.of(Boon::Appetite))).max(0.0);
        if k.asleep {
            k.rest = (k.rest + DT * 0.9 * (1.0 + snug)).min(100.0);
            k.hp = (k.hp + DT * 1.2).min(k.max_hp());
        } else {
            k.rest = (k.rest - DT * 0.10 * owl * wear).max(0.0);
        }
        if k.downed <= 0.0 && k.food > 20.0 {
            // Faster resting, where the hurt go to mend.
            let rest = if k.task == Task::Rest && k.arrived() { 1.5 } else { 0.0 };
            k.hp = (k.hp + DT * (0.5 + rest) * (1.0 + mend)).min(k.max_hp());
        }
        // Spirits drift towards how life is going.
        let mut target: f32 = 55.0 + lift;
        if home {
            target += 14.0;
        } else if k.bed.is_some() {
            target += 6.0;
        }
        if cheer {
            target += 6.0;
        }
        if k.has(Trait::Gloomy) {
            target -= 14.0;
        }
        if k.food < 15.0 {
            target -= 35.0;
        }
        if k.rest < 15.0 {
            target -= 20.0;
        }
        if k.muted > 0.0 {
            target -= 20.0;
        }
        // The dark is the oldest fear; the brave mind it least.
        if k.gear.dark && !k.asleep {
            target -= if k.has(Trait::Timid) {
                25.0
            } else if k.has(Trait::Brave) {
                0.0
            } else {
                8.0
            };
        }
        let rate = if k.has(Trait::Cheerful) && k.spirits < target { 0.5 } else { 0.22 };
        k.spirits += (target.clamp(0.0, 100.0) - k.spirits).signum() * rate * DT;
        k.spirits = k.spirits.clamp(0.0, 100.0);
    }

    /// Handles danger. Returns true when the Kin is busy with it.
    fn kin_fight(&mut self, i: usize) -> bool {
        let at = self.kin[i].body.center();
        let guard = self.kin[i].role == Role::Guard;
        let range = if guard { 11.0 } else { 6.5 };
        let foe = self.pick_foe(i, at, range);
        let Some((j, dist)) = foe else {
            self.kin[i].gear.stance = None;
            return false;
        };
        self.kin[i].asleep = false;
        self.step_out(i, j);
        let home = self.at_home(i, self.kin[i].tile());
        match self.stance(i, j) {
            // Nowhere safer than home: hold on there, and hit back at what comes close.
            Stance::Flee if home => self.in_reach(i, j) && self.strike(i, j, dist),
            Stance::Flee => {
                self.flee(i, j);
                true
            }
            Stance::Kite => {
                self.kite(i, j, dist);
                true
            }
            Stance::Fight => self.strike(i, j, dist),
        }
    }

    /// Nobody has to stand in the jaws of something big to land a blow on it.
    fn in_reach(&self, i: usize, j: usize) -> bool {
        self.mobs[j].body.dist_to_box(self.kin[i].body.center()) < ARM
    }

    /// Fights creature `j`: a blow in reach, an arrow from further off. Guards hold their ground;
    /// the rest close in, those who walk with a player only on what comes near them.
    fn strike(&mut self, i: usize, j: usize, dist: f32) -> bool {
        let at = self.kin[i].body.center();
        let to = self.mobs[j].body.center() - at;
        let (power, bow) = self.kin_arm(i);
        let close = self.in_reach(i, j);
        let k = &mut self.kin[i];
        k.facing = if to.x >= 0.0 { 1 } else { -1 };
        if close && !bow {
            if k.cd <= 0.0 {
                k.cd = super::threat::SWING;
                k.swing = 1.0;
                k.train(4, 0.12);
                k.think("Get away from my kin!");
                self.ext.brain.focus = Some((self.mobs[j].id, self.tick));
                self.hurt_mob(j, power, at, 6.0, true);
            }
            return true;
        }
        self.shoot(i, j);
        // An archer gives ground rather than let anything come close.
        if bow && dist < 4.0 && !self.kin[i].follow {
            self.kite(i, j, dist);
            return true;
        }
        let k = &self.kin[i];
        if k.follow && !bow {
            return self.close_in(i, j);
        }
        // Those sheltering at home stay there during the Hush, and hit back from the doorway.
        let home = self.at_home(i, k.tile()) || k.task == Task::Rest;
        if k.follow || k.role == Role::Guard || bow || home || self.tide.is_some() {
            // A guard faces what they can see. Something behind rock is no reason to starve there.
            let c = self.mobs[j].body.center();
            return k.role == Role::Guard && !k.follow && self.world.sees(at.x, at.y, c.x, c.y);
        }
        // Close in, a fresh way every so often as it moves.
        let foe = self.mobs[j].body.tile();
        let stale = k.route.last().is_none_or(|g| (g.0 - foe.0).abs() + (g.1 - foe.1).abs() > 2);
        if stale && (self.tick + u64::from(k.id)).is_multiple_of(15) {
            let from = k.tile();
            let w = &self.world;
            let rules = path::Rules { max: 800, spent: Some(&self.ext.brain.nodes), ..Default::default() };
            let r = path::route(w, from, foe, &rules, |p, _| {
                (p.0 - foe.0).abs() <= 1 && (p.1 - foe.1).abs() <= 1 && path::footing(w, p.0, p.1)
            });
            if let Some((r, _)) = r {
                let k = &mut self.kin[i];
                k.go(r, Task::Walk);
                k.gear.aid = super::brain::Aid::Defend;
            }
        }
        // Only while on the way to it. Something out of reach, a bat up in the dark or a beast
        // behind rock, must not keep them standing about all day.
        let k = &self.kin[i];
        k.task == Task::Walk && k.gear.aid == super::brain::Aid::Defend
    }

    fn kin_follow_check(&mut self, i: usize) {
        if !self.kin[i].follow {
            return;
        }
        // Whoever they follow: the first Lantern, or the guest who asked them along.
        let Some(pos) = self.leader_of(self.kin[i].id) else { return };
        let me = (pos.x.floor() as i32, (pos.y - 0.1).floor() as i32);
        // While a key turns, the shrine may need them more than the one who turned it.
        let (me, slack) = self.post(me).map_or((me, 4), |shrine| (shrine, 2));
        let p = self.kin[i].tile();
        let d = (me.0 - p.0).abs().max((me.1 - p.1).abs());
        // However far, they walk: a follower is never carried across the mountain. Someone who
        // cannot find a way says so once, then keeps looking, less often.
        let lost = self.kin[i].gear.lost;
        let beat = if lost >= LOST { 120 } else { 15 };
        let stale =
            self.kin[i].route.last().is_none_or(|g| (g.0 - me.0).abs() + (g.1 - me.1).abs() > slack + 2);
        let busy = !matches!(self.kin[i].task, Task::Idle | Task::Walk);
        // Laying a platform or digging through to reach you: let them finish that step.
        let k = &self.kin[i];
        if k.gear.scaffold.is_some() && matches!(k.task, Task::Build(_))
            || k.gear.ordered
                && matches!(k.task, Task::Dig(_))
                && k.gear.scaffold.is_none()
                && d <= BESIDE + 4
            || k.gear.ordered && matches!(k.task, Task::Dig(p) if !self.marks.contains_key(&p))
            || matches!(k.task, Task::Dig(p) | Task::Build(p) if self.marks.contains_key(&p))
                && d <= BESIDE + 4
            || self.after_tool(i) && d < 80
            || k.task == Task::Idle && k.gear.stint > 0 && self.tick < k.gear.stint + 30 && d <= BESIDE
        {
            return;
        }
        if d > slack
            && (!busy && stale || d > 12)
            && (self.tick + u64::from(self.kin[i].id)).is_multiple_of(beat)
        {
            // Farther away needs a wider search; the brain's budget per tick still caps it.
            let max = (d as usize * 120).clamp(2500, 12_000);
            let w = &self.world;
            self.ext.brain.cut.set(false);
            let route = self.way(p, me, max, |q| {
                (q.0 - me.0).abs() <= 2 && (q.1 - me.1).abs() <= 2 && path::beside(w, q, me)
            });
            if let Some(r) = route {
                let k = &mut self.kin[i];
                k.gear.lost = 0;
                k.think(if d > 30 { "On my way to you." } else { "Right behind you." });
                k.go(r, Task::Walk);
                return;
            }
            // No way on foot: lay platforms up the shaft, or dig a way through, as they would
            // to get home.
            let swim = !path::dry(w, me.0, me.1);
            let near = move |g: &Game, q: P, laid: bool| {
                (q.0 - me.0).abs() <= 2
                    && (q.1 - me.1).abs() <= 2
                    && (laid || path::footing(&g.world, q.0, q.1))
                    && (swim || path::dry(&g.world, q.0, q.1))
            };
            let stuck = self.kin[i].gear.lost >= 4;
            if self.build_way(i, p, me, near) || self.dig_out(i, p, me, stuck) {
                let k = &mut self.kin[i];
                k.gear.lost = 0;
                k.think("Making my way up to you.");
            } else if !self.ext.brain.cut.get() {
                let k = &mut self.kin[i];
                k.gear.lost = k.gear.lost.saturating_add(1);
                k.think("I cannot see a way to you.");
                if k.gear.lost == LOST {
                    let name = short(&k.name).to_string();
                    self.toast(
                        format!("{name} cannot reach you"),
                        "They keep looking. A ladder, a platform or a tunnel will help.",
                        [220, 200, 160],
                    );
                }
            }
        }
    }

    /// Thinking is staggered: an idle Kin looks for something to do once every 20 ticks, on its
    /// own beat, and waits a tick when this tick's budget of route searching is spent. So the
    /// cost per tick is bounded whatever the size of the colony.
    fn kin_think(&mut self, i: usize) {
        let k = &self.kin[i];
        let phase = (self.tick + u64::from(k.id) * 7).is_multiple_of(20);
        let idle = matches!(k.task, Task::Idle) && k.wait <= 0.0;
        if idle && (phase || k.gear.due || k.gear.fresh && !self.thought_out()) {
            let turn = self.ext.brain.first.is_none_or(|id| id == k.id);
            if self.thought_out() || !turn {
                self.kin[i].gear.due = true;
                self.ext.brain.waits += 1;
            } else {
                let b = &mut self.ext.brain;
                b.first = None;
                b.thinks += 1;
                b.cut.set(false);
                self.kin[i].gear.due = false;
                if self.kin[i].gear.aid.light() {
                    self.kin[i].gear.aid = super::brain::Aid::None;
                }
                self.kin_decide(i);
                // A search was refused: what came of it may be second best, so think again.
                let k = &mut self.kin[i];
                if self.ext.brain.cut.get() && k.gear.cuts < super::brain::CUTS {
                    k.reset_task();
                    k.gear.due = true;
                    k.gear.cuts += 1;
                    self.ext.brain.waits += 1;
                } else {
                    k.gear.cuts = 0;
                }
            }
        }
        // Rest and chatter stop when a player needs a hand.
        let k = &self.kin[i];
        let loose = matches!(k.task, Task::Rest | Task::Chat(_) | Task::Deposit | Task::Fetch(_))
            || k.gear.aid.light()
            || k.task == Task::Walk && k.gear.aid == super::brain::Aid::None && !k.follow;
        if loose && phase && self.tick.is_multiple_of(3) && self.tide.is_none() && !self.thought_out() {
            let from = self.kin[i].tile();
            let _ = self.aid_player(i, from) || self.answer_alarm(i, from);
        }
    }

    /// What to do next, in steps from the most to the least pressing. The first step that finds
    /// something to do wins.
    fn kin_decide(&mut self, i: usize) {
        let from = self.kin[i].tile();
        let s = self.situation();
        let _ = self.pick_up_fallen(i, from)
            || self.trek_step(i, from)
            || self.sits_tight(i)
            || self.keeps_clear(i, from)
            || self.aid_player(i, from)
            || self.answer_alarm(i, from)
            || self.companion(i, from)
            || self.body_needs(i, from, s)
            || self.indoors(i, from, s)
            || self.crisis(i, from, s)
            || self.get_tool(i, from)
            || self.keep_digging(i, from)
            || self.breather(i, from, s)
            || self.kin[i].role != Role::Guard && self.fetch(i, from, Some(10))
            || self.kin[i].gear.left && !self.marked_near(from) && self.look_around(i, from, s)
            || self.orders(i, from)
            || self.help_player(i, from) && self.clear_stuck(i)
            || s.night && self.kin[i].role == Role::Guard && self.patrol(i, from)
            || self.kin_chores(i, from, s) && self.clear_idle_reason(i)
            || (s.night || s.evening)
                && self.kin[i].rest < 90.0
                && self.tide.is_none()
                && self.go_to_bed(i, from)
            || self.look_around(i, from, s)
            || self.free_time(i, from);
    }

    /// Anyone nearby who needs picking up.
    fn pick_up_fallen(&mut self, i: usize, from: P) -> bool {
        let Some(j) = (0..self.kin.len()).find(|j| {
            *j != i && self.kin[*j].downed > 0.0 && {
                let t = self.kin[*j].tile();
                (t.0 - from.0).abs() + (t.1 - from.1).abs() < 40
            }
        }) else {
            return false;
        };
        let t = self.kin[j].tile();
        let id = self.kin[j].id;
        let mut band: Vec<usize> =
            (0..self.kin.len()).filter(|h| *h != i && self.kin[*h].task == Task::Help(id)).collect();
        band.push(i);
        if self.kin[i].shaken(self.tick, super::threat::BREATH) || !self.can_rescue(&band, t) {
            return false;
        }
        let Some(r) = self.way(from, t, 2500, |p| p == t) else { return false };
        let name = short(&self.kin[j].name).to_string();
        self.kin[i].think(format!("Hold on, {name}!"));
        self.kin[i].go(r, Task::Help(id));
        true
    }

    /// Companions stay by the Lantern bearer and lend a hand there.
    fn companion(&mut self, i: usize, from: P) -> bool {
        if !self.kin[i].follow {
            return false;
        }
        // With somebody is more than behind them: what is marked around them gets done.
        let me = self.leader_of(self.kin[i].id).map(|p| (p.x.floor() as i32, (p.y - 0.1).floor() as i32));
        if let Some(me) = me {
            let near = Some((me, BESIDE));
            if self.mark_work(i, from, true, false, near)
                || self.mark_work(i, from, false, false, near)
                || self.get_tool(i, from)
            {
                return true;
            }
        }
        if !self.help_player(i, from) && !self.wade_out(i, from) {
            self.plead(i);
            let k = &mut self.kin[i];
            k.wait = k.wait.max(0.4);
        }
        true
    }

    /// Nobody waits about in water: out of it and up the bank, unless whoever they follow swims
    /// as well.
    fn wade_out(&mut self, i: usize, from: P) -> bool {
        let w = &self.world;
        if path::dry(w, from.0, from.1) {
            return false;
        }
        let k = &self.kin[i];
        let lead = self
            .leader_of(k.id)
            .filter(|_| k.follow)
            .map(|p| (p.x.floor() as i32, (p.y - 0.1).floor() as i32));
        if lead.is_some_and(|p| !path::dry(w, p.0, p.1)) {
            return false;
        }
        let to = lead.unwrap_or((from.0, from.1 - 4));
        let r = self.way(from, to, 1500, |p| path::spot(w, p.0, p.1)).or_else(|| {
            self.way(from, to, 1500, |p| path::dry(w, p.0, p.1) && path::stands(w, p.0, p.1, true))
        });
        let k = &mut self.kin[i];
        let Some(r) = r else {
            k.wait = 1.5;
            return false;
        };
        k.think("Brr. Out of here.");
        k.go(r, Task::Walk);
        true
    }

    /// Food, mending and sleep, and emptying full pockets.
    fn body_needs(&mut self, i: usize, from: P, s: Situation) -> bool {
        let k = &self.kin[i];
        let (food, rest) = (k.food, k.rest);
        let peckish = if self.kin[i].has(Trait::Glutton) { 55.0 } else { 35.0 };
        if food < peckish
            && self.best_food().is_some()
            && self.walk_home(i, from, Task::Eat, "Is it supper yet?")
        {
            return true;
        }
        // Badly hurt and out in the open: home to mend before anything else.
        let k = &self.kin[i];
        if k.hp < k.max_hp() * 0.4
            && !self.at_home(i, from)
            && self.walk_home(i, from, Task::Rest, "Need to patch up.")
        {
            return true;
        }
        // Work comes first, by night as well. They lie down when they are tired, or have nothing to do.
        let tired = if self.kin[i].role == Role::Guard { 35.0 } else { TIRED };
        // life: asked for something, they make a night of it (kit.rs).
        if (rest < 20.0 || s.night && rest < tired && self.tide.is_none())
            && !self.stays_up(i)
            && self.go_to_bed(i, from)
        {
            return true;
        }
        // life: the ill go to bed, somebody looks in on them, and the cold and the hot see to
        // themselves.
        if self.tide.is_none() && (self.sick_bed(i, from) || self.tend(i, from)) || self.take_cover(i, from) {
            return true;
        }
        self.kin[i].carried() >= self.pockets(&self.kin[i])
            && self.walk_home(i, from, Task::Deposit, "My pockets are full of mountain.")
    }

    pub(super) fn go_to_bed(&mut self, i: usize, from: P) -> bool {
        if self.no_way(i, from, TO_BED) {
            return false;
        }
        // No bed: around a campfire, as in the first days.
        let fire = self.camp_of(from);
        let mut bed = self.claim_bed(i);
        // A long way from their own bed, any bed that stands about unused is good for one night.
        let off = |b: P| (b.0 - from.0).abs() + (b.1 - from.1).abs();
        if bed.is_none_or(|b| off(b) > 60)
            && let Some(b) = self.spare_bed(from, 40, &self.claimed())
            && !self.kin.iter().any(|k| k.task == Task::Sleep && k.route.last().is_some_and(|e| *e == b))
        {
            bed = Some(b);
        }
        let goal = bed.unwrap_or((fire.0 - 4 + (self.kin[i].id % 9) as i32, fire.1));
        let near = if bed.is_some() { 0 } else { 2 };
        let w = &self.world;
        let r = self.way(from, goal, 6000, |p| {
            (p.0 - goal.0).abs() <= near
                && (p.1 - goal.1).abs() <= near
                && (bed.is_some() || path::spot(w, p.0, p.1))
        });
        let Some(r) = r else {
            self.note_no_way(i, from, TO_BED);
            return false;
        };
        let t = match bed {
            Some(b) if self.kin[i].bed != Some(b) => "This bed is free. It will do for tonight.",
            Some(b) if self.is_home(b) => "Home, and my own bed.",
            Some(_) => "A bed. Walls would be nice.",
            None => "The floor by the fire is fine. I am fine.",
        };
        self.kin[i].think(t);
        self.kin[i].go(r, Task::Sleep);
        true
    }

    /// The Hush, a raid, a rally or the end of the day: everyone home, the able to the doors.
    fn crisis(&mut self, i: usize, from: P, s: Situation) -> bool {
        let guard = self.kin[i].role == Role::Guard;
        if s.raid && !guard && self.guard_post(i, from) {
            return true;
        }
        if self.come_in(i, from) {
            return true;
        }
        if self.tide.is_some() && self.stand_by(i, from) {
            return true;
        }
        let spirits = self.kin[i].spirits;
        let home = self.tide.is_some()
            || s.raid && !guard
            || self.ext.rally
            || s.evening && !guard && self.kin[i].rest < TIRED && !self.stays_up(i)
            || spirits < 18.0;
        if home {
            let t = if self.tide.is_some() {
                "Inside! Shut the door!"
            } else if s.raid {
                "Dimmers! Everyone inside!"
            } else if self.ext.rally {
                "Coming, coming!"
            } else if spirits < 18.0 {
                "I do not feel like it today."
            } else {
                "Evening. Home time."
            };
            if self.walk_home(i, from, Task::Rest, t) {
                return true;
            }
        }
        // A larder nearly empty comes before any order.
        self.food_days() < 2.0 && !guard && self.job_forage(i, from)
    }

    /// In a raid the able stand at a door, or by the Hearth on the side the raiders come from;
    /// the hurt and the timid shelter at the fire.
    fn guard_post(&mut self, i: usize, from: P) -> bool {
        let k = &self.kin[i];
        let able = !k.has(Trait::Timid) && k.hp > k.max_hp() * 0.6 && !k.follow;
        if !able || self.kin_arm(i).0 < 8.0 {
            return false;
        }
        let (hx, hy) = self.ext.raid_at.unwrap_or(self.world.hearth);
        let side = self
            .mobs
            .iter()
            .filter(|m| m.raider && m.hp > 0.0)
            .map(|m| (m.body.pos.x - hx as f32).signum() as i32)
            .sum::<i32>()
            .signum();
        let posted = self.kin.iter().filter(|k| k.gear.aid == super::brain::Aid::Defend).count();
        if posted >= 4 {
            return false;
        }
        let door = (hy - 6..=hy + 6)
            .flat_map(|y| (hx - 30..=hx + 30).map(move |x| (x, y)))
            .filter(|p| matches!(self.world.get(p.0, p.1), tile::DOOR | tile::DOOR_OPEN))
            .filter(|p| side == 0 || (p.0 - hx).signum() == side)
            .min_by_key(|p| (p.0 - hx).abs() + (p.1 - hy).abs());
        let post = door.unwrap_or((hx + side * 4, hy));
        let w = &self.world;
        let inside = post.0 - side;
        let r = self.way(from, post, 4000, |p| {
            (p.0 - inside).abs() <= 1 && (p.1 - post.1).abs() <= 1 && path::beside(w, p, post)
        });
        let Some(r) = r else { return false };
        let k = &mut self.kin[i];
        k.think(if door.is_some() { "I'll hold the door." } else { "Not past me, you don't." });
        k.go(r, Task::Walk);
        k.gear.aid = super::brain::Aid::Defend;
        true
    }

    /// The jobs the player switched on, highest priority first.
    fn orders(&mut self, i: usize, from: P) -> bool {
        if self.find_job(i, from) {
            self.kin[i].gear.stuck.clear();
            return true;
        }
        let jobs = self.kin[i].gear.jobs;
        if self.kin[i].role != Role::Guard && jobs[1] > 0 && self.supply(i, from) {
            self.kin[i].gear.stuck.clear();
            return true;
        }
        let why = if self.kin[i].role == Role::Guard {
            String::new()
        } else if jobs.iter().all(|j| *j == 0) {
            "every job is switched off".into()
        } else if self.kin[i].gear.stuck.is_empty() {
            let on: Vec<&str> = JOBS.iter().zip(jobs).filter(|(_, p)| *p > 0).map(|(j, _)| j.0).collect();
            format!("no {} work right now", on.join(" or ").to_lowercase())
        } else {
            self.kin[i].gear.stuck.clone()
        };
        self.kin[i].gear.stuck = why;
        false
    }
    pub(super) fn clear_stuck(&mut self, i: usize) -> bool {
        self.kin[i].gear.stuck.clear();
        true
    }
    /// Busy after all: "nothing to do" no longer holds.
    fn clear_idle_reason(&mut self, i: usize) -> bool {
        if self.kin[i].gear.stuck.starts_with("no ") {
            self.kin[i].gear.stuck.clear();
        }
        true
    }

    /// The one place where a Kin with nothing urgent picks something to do. Short scenes and
    /// pastimes belong here, before `busy_work`.
    /// Nothing asked of them: put things away, tidy, fill the larder, go along with the Lantern
    /// bearer, useful work nearby, a rest now and then, a chat or a stroll.
    fn free_time(&mut self, i: usize, from: P) -> bool {
        if self.wade_out(i, from) {
            return true;
        }
        if self.kin[i].carried() > 0 && self.walk_home(i, from, Task::Deposit, "Putting things away.") {
            return true;
        }
        let guard = self.kin[i].role == Role::Guard;
        if guard && (self.trouble_due() || self.situation().evening) && self.patrol(i, from) {
            return true;
        }
        if !guard && (self.job_fetch(i, from) || self.job_forage(i, from)) {
            return true;
        }
        if self.keep_company(i, from) {
            return true;
        }
        // Nobody stands about: there is always something worth doing nearby.
        if self.busy_work(i, from) {
            self.clear_idle_reason(i);
            return true;
        }
        if guard && self.patrol(i, from) {
            return true;
        }
        // life: the ill and the tired sit down sooner, on guard or not.
        let sit = if guard && !self.poorly(i) { 0.0 } else { self.sits(i) };
        if self.rng.chance(sit) && self.walk_home(i, from, Task::Rest, "A short sit down, then.") {
            return true;
        }
        if self.rng.chance(0.5) && self.practice(i, from) {
            return true;
        }
        self.idle(i, from);
        true
    }

    pub(super) fn exposed(&self, x: i32, y: i32) -> bool {
        [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| !self.world.solid(x + a, y + b))
    }
    /// Tiles where other Kin stand to work, or are on their way to, so no two share one.
    pub(super) fn work_spots(&self) -> Vec<P> {
        self.kin
            .iter()
            .filter(|k| {
                k.downed <= 0.0
                    && (k.gear.aid != super::brain::Aid::None
                        || matches!(
                            k.task,
                            Task::Dig(_)
                                | Task::Chop(_)
                                | Task::Build(_)
                                | Task::Gather(_)
                                | Task::Plant(_)
                                | Task::Cook(_)
                                | Task::Fetch(_)
                        ))
            })
            .map(|k| k.route.last().copied().unwrap_or_else(|| k.tile()))
            .collect()
    }

    /// The longest walk that work at `t` is worth.
    fn worth(&self, from: P, t: P) -> usize {
        let away = |b: P| ((b.0 - t.0).abs() + (b.1 - t.1).abs()) as usize;
        // A room once begun is seen through.
        let site = self.ext.mind.site.as_ref().is_some_and(|s| s.covers(t));
        let asked = site || self.marks.contains_key(&t) && !self.own_plan(t);
        if asked || away(self.base_near(t)) <= 12 { usize::MAX } else { away(from) + 40 }
    }

    pub(super) fn route_beside(&self, from: P, t: P, max: usize) -> Option<Vec<P>> {
        // Rock, trees and marked blocks may be worked hanging on; anything else from a floor.
        let (k, d) = (self.world.get(t.0, t.1), tile_def(self.world.get(t.0, t.1)));
        let grip = d.solid || d.choppable || d.frail || k == tile::AIR || self.marks.contains_key(&t);
        // Searches from the same 8 by 8 stretch to the same spot fail alike. A marked spot is remembered for
        // a moment only, as a way to it is often made by building or digging: just long enough that a
        // think cut short goes on with that, and does not spend its room on the same vain search again.
        let area = (from.0 >> 3, from.1 >> 3);
        let tick = self.tick;
        let marked = self.marks.contains_key(&t);
        if self.ext.brain.unreached.borrow().iter().any(|u| u.0 == t && u.1 == area && u.2 > tick) {
            return None;
        }
        let spots = self.work_spots();
        let w = &self.world;
        // With both feet on something if that can be, and then a block two up is in reach as well.
        // Hanging on to the rock is for what cannot be reached from any floor.
        let high = |p: P| (d.solid || marked) && p.1 - t.1 == 2 && (p.0 - t.0).abs() <= 1;
        let clear = |p: P| path::open(w, p.0, p.1 - 1) && path::open(w, t.0, t.1 + 1);
        let firm = |p: P| {
            let reach = (p.0 - t.0).abs() <= 1 && (p.1 - t.1).abs() <= 1 && p != t || high(p) && clear(p);
            reach
                && !spots.contains(&p)
                && path::stands(w, p.0, p.1, true)
                && (p != (t.0, t.1 - 1) || w.solid(t.0, t.1 + 1))
        };
        let floor = grip
            && (t.1 - 1..=t.1 + 2)
                .flat_map(|y| (t.0 - 1..=t.0 + 1).map(move |x| (x, y)))
                .any(|p| path::open(w, p.0, p.1) && firm(p));
        let r = self.way(from, t, max, |p| {
            // From the floor under it as well, all in one search: a second one for what cannot be
            // reached at all used up the thinking of the whole colony.
            floor && high(p) && firm(p)
                || (p.0 - t.0).abs() <= 1
                && (p.1 - t.1).abs() <= 1
                && p != t
                && !spots.contains(&p)
                // A corner below holds nobody who stops to work: they would only drop and try again.
                && if grip { path::holds(w, p.0, p.1) } else { path::stands(w, p.0, p.1, true) }
                // Standing on the block to dig only when there is floor right under it: digging
                // down goes a step at a time, never into a drop.
                && (p != (t.0, t.1 - 1) || w.solid(t.0, t.1 + 1))
        });
        // It ends on a wall and there is a floor as well: a short look for a way to that.
        let hangs = r.as_ref().and_then(|r| r.last()).is_some_and(|p| !path::stands(w, p.0, p.1, true));
        let better = if hangs && floor { self.way(from, t, FLOOR_LOOK, firm) } else { None };
        // No detour round half the hall for it, though.
        let short = |b: &Vec<P>| r.as_ref().is_some_and(|r| b.len() <= r.len() + 6);
        let r = better.filter(short).or(r);
        // Half a day through the deep to a spot across the valley is no way to go to work, unless
        // a player asked for it or it brings them home.
        let r = r.filter(|r| r.len() <= self.worth(from, t));
        // Remember a real failure, not one refused for the tick's budget.
        if r.is_none() && !self.ext.brain.refused.get() {
            let long = if marked { u64::from(super::brain::CUTS) } else { UNREACHED_FOR };
            self.ext.brain.unreached.borrow_mut().push((t, area, tick + long));
        }
        r
    }
    /// Did this one just look for a way there from here, and find none, before the think was cut?
    fn no_way(&self, i: usize, from: P, what: u8) -> bool {
        let g = &self.kin[i].gear;
        g.cuts > 0 && g.no_way.0 == from && g.no_way.1 & what != 0
    }
    /// There is no plain way: if the think is cut, the next one goes on from there and not from the
    /// start.
    fn note_no_way(&mut self, i: usize, from: P, what: u8) {
        let (refused, known) = (self.ext.brain.refused.get(), self.no_way(i, from, what));
        let g = &mut self.kin[i].gear;
        if g.no_way.0 != from || g.cuts == 0 {
            g.no_way = (from, 0);
        }
        if known || !refused {
            g.no_way.1 |= what;
        }
    }
    /// Goes home: to their own room, or to the nearest campfire before they have one. Putting
    /// things away and eating go to the nearest door to the Stores instead.
    pub(super) fn walk_home(&mut self, i: usize, from: P, task: Task, thought: &str) -> bool {
        let stores = matches!(task, Task::Deposit | Task::Eat);
        let (goal, room) = if stores {
            let s = self.store_near(from);
            (s, self.ext.rooms.of(s).map(|r| r.tiles.clone()))
        } else {
            let h = self.home_of(i);
            (h, self.ext.rooms.of(h).filter(|_| self.kin[i].bed == Some(h)).map(|r| r.tiles.clone()))
        };
        // Around a fire everyone takes a place of their own; in a room, anywhere inside will do.
        let off = if room.is_some() { 0 } else { (self.kin[i].id % 9) as i32 - 4 };
        let goal = (goal.0 + off, goal.1);
        let inside = |p: P| room.as_ref().is_none_or(|t| t.binary_search(&p).is_ok());
        let (rx, ry) = if room.is_some() { (6, 3) } else { (2, 2) };
        let w = &self.world;
        let near = |p: P| {
            (p.0 - goal.0).abs() <= rx && (p.1 - goal.1).abs() <= ry && inside(p) && path::spot(w, p.0, p.1)
        };
        // Looked for from here a moment ago, and there was none: now it is the turn of platforms and
        // picks.
        let what = if stores { TO_STORES } else { TO_HOME };
        let r = if self.no_way(i, from, what) { None } else { self.way(from, goal, 9000, near) };
        if let Some(r) = r {
            self.kin[i].gear.lost = 0;
            self.kin[i].think(thought);
            self.kin[i].go(r, task);
            true
        } else {
            self.note_no_way(i, from, what);
            // Out of a pit or over a gap with platforms if there are any, else through rock.
            let home = |g: &Game, p: P, laid: bool| {
                (p.0 - goal.0).abs() <= 2
                    && (p.1 - goal.1).abs() <= 2
                    && (laid || path::spot(&g.world, p.0, p.1))
            };
            if self.build_way(i, from, goal, home) || self.dig_out(i, from, goal, self.kin[i].gear.lost >= 2)
            {
                return true;
            }
            // Not looked for to the end is not lost: they go on in the next tick.
            if self.ext.brain.cut.get() && self.kin[i].gear.cuts < super::brain::CUTS {
                return false;
            }
            // Never strand anyone: others come for them (aims.rs), and where nobody can, home calls
            // them back after a while. Counted apart from `work`, which any chat or stroll at the
            // bottom of a chasm starts again.
            let k = &mut self.kin[i];
            k.think("I cannot find the way home.");
            k.gear.lost = k.gear.lost.saturating_add(1);
            k.wait = 2.0;
            if k.gear.lost > super::aims::LOST {
                if self.waits_for_help(i) {
                    self.kin[i].think("I will sit here and keep the light on. Somebody will come.");
                    return false;
                }
                let k = &mut self.kin[i];
                k.gear.lost = 0;
                // To their own room or the first fire: the nearest fire may be an old camp at the
                // bottom of the same hole.
                let bed = self.kin[i].bed.filter(|b| self.is_home(*b));
                let h = bed.unwrap_or(self.world.hearth);
                let k = &mut self.kin[i];
                k.body.pos = vec2(h.0 as f32 + 0.5, h.1 as f32 + 1.0);
                k.reset_task();
                self.fx_at(Sfx::Welcome, vec2(h.0 as f32, h.1 as f32));
            }
            false
        }
    }

    /// The nearest bed around `at` that belongs to nobody, wherever a player put it.
    fn spare_bed(&self, at: P, within: i32, taken: &[P]) -> Option<P> {
        let off = |p: &P| (p.0 - at.0).abs() + (p.1 - at.1).abs();
        let beds = self.world.find_among(tile::BED..=tile::BED).into_iter().map(|b| (b.0, b.1));
        // Beds in huts nobody has found and in a Hold are not for them.
        let foreign = &self.ext.rooms.waiting;
        beds.filter(|p| off(p) <= within && !taken.contains(p) && !foreign.contains(p))
            .min_by_key(|p| (off(p), *p))
    }

    pub(super) fn claim_bed(&mut self, i: usize) -> Option<P> {
        if let Some(b) = self.kin[i].bed {
            // A bed in a room is home. A bed out in the open is kept only until a room has one.
            if self.world.get(b.0, b.1) == tile::BED && (self.is_home(b) || self.free_bed().is_none()) {
                return Some(b);
            }
            self.kin[i].bed = None;
        }
        let (hx, hy) = self.world.hearth;
        let taken = self.claimed();
        // A free bed in a room, nearest to where they are: a home. Failing that, any bed near
        // the first campfire, as in the first days.
        let at = self.kin[i].tile();
        let roomed = self
            .ext
            .rooms
            .list
            .iter()
            .filter(|r| r.kind == super::rooms::Kind::Bedroom)
            .flat_map(|r| r.beds.iter().copied())
            .filter(|b| !taken.contains(b))
            .min_by_key(|b| ((b.0 - at.0).abs() + (b.1 - at.1).abs(), b.0, b.1));
        let b = match roomed {
            Some(b) => b,
            None => self.spare_bed((hx, hy), 160, &taken)?,
        };
        self.kin[i].bed = Some(b);
        let name = self.kin[i].name.clone();
        let day = self.day;
        let home = roomed.is_some();
        self.kin[i].remember(day, if home { "I have a home of my own." } else { "I was given a bed." });
        self.kin[i].spirits = (self.kin[i].spirits + if home { 25.0 } else { 10.0 }).min(100.0);
        if home {
            self.tell(Tale::Home, &name, "", "", 0);
        }
        Some(b)
    }

    pub fn best_food(&self) -> Option<(ItemId, f32)> {
        self.stores
            .iter()
            .filter_map(|(i, _)| match item_def(i).kind {
                ItemKind::Food { nourish, .. } if i != item::BARLEY => Some((i, nourish)),
                _ => None,
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
    }
    pub fn food_days(&self) -> f32 {
        let total: f32 = self
            .stores
            .iter()
            .map(|(i, n)| match item_def(i).kind {
                ItemKind::Food { nourish, .. } => nourish * n as f32,
                _ => 0.0,
            })
            .sum();
        total * 11.0 / (self.kin.len().max(1) as f32 * 66.0)
    }

    fn find_job(&mut self, i: usize, from: P) -> bool {
        if self.kin[i].role == Role::Guard {
            return false;
        }
        // Highest priority first; equal priorities in the order of the Kin panel.
        let jobs = self.kin[i].gear.jobs;
        let mut order: Vec<usize> = (0..jobs.len()).filter(|j| jobs[*j] > 0).collect();
        order.sort_by_key(|j| std::cmp::Reverse(jobs[*j]));
        self.kin[i].gear.stuck.clear();
        order.into_iter().any(|j| match j {
            0 => self.job_mark(i, from, true, false),
            1 => self.job_mark(i, from, false, false),
            2 => self.job_grow(i, from),
            3 => self.job_order(i, from) || self.job_cook(i, from),
            _ => self.job_chop(i, from) || self.job_fetch(i, from),
        })
    }

    /// How many others are at work in the Kin's own mine, or on their way there.
    fn at_the_mine(&self, id: u32) -> usize {
        let Some(m) = self.ext.mind.mine else { return 0 };
        let near = |p: P| (p.0 - m.at.0).abs() + (p.1 - m.at.1).abs() <= 14;
        let there = |k: &&Kin| {
            near(k.tile()) || matches!(k.task, Task::Dig(p) | Task::Build(p) if near(p) && self.side_plan(p))
        };
        self.kin.iter().filter(|k| k.id != id && k.downed <= 0.0 && !k.asleep).filter(there).count()
    }

    /// Whoever has begun on what a player marked stays with it while there is more of it close by.
    /// Loose things, a torch somewhere and other jobs wait until it is done. Hunger, sleep, danger,
    /// full pockets and a breather long overdue do not.
    fn keep_digging(&mut self, i: usize, from: P) -> bool {
        let (k, tick) = (&self.kin[i], self.tick);
        let at_it = k.gear.stint > 0 && tick < k.gear.stint + STAYS;
        let rested = tick < k.gear.breath + super::life::STINT * 3 / 2;
        if !at_it || !rested || k.role == Role::Guard || k.gear.jobs[0] == 0 {
            return false;
        }
        if self.mark_work(i, from, true, false, Some((from, NEXT_TO))) {
            return true;
        }
        // Somebody is in the way of the next one, or it cannot be taken from this side: a moment's
        // patience, and not off to something else.
        let id = self.kin[i].id;
        let soon = self.marks.iter().any(|(p, m)| {
            m.mark == Mark::Dig
                && (tick..tick + 60).contains(&m.retry)
                && (p.0 - from.0).abs() <= NEXT_TO
                && (p.1 - from.1).abs() <= NEXT_TO
                && !self.own_plan(*p)
                && !self.kin.iter().any(|k| k.id != id && k.task == Task::Dig(*p))
        });
        if soon {
            self.kin[i].wait = 0.2;
        }
        soon
    }

    /// Marks to dig or to build. The Kin's own mine is `side` work, done when nothing else calls.
    pub(super) fn job_mark(&mut self, i: usize, from: P, dig: bool, side: bool) -> bool {
        self.mark_work(i, from, dig, side, None)
    }

    /// `near`: only what a player marked within so many tiles of a spot, by somebody who is at it
    /// already or walks with them.
    fn mark_work(&mut self, i: usize, from: P, dig: bool, side: bool, near: Option<(P, i32)>) -> bool {
        let id = self.kin[i].id;
        // There is room for two at the end of a gallery. Nobody else walks all the way there.
        if side && self.at_the_mine(id) >= MINERS {
            return false;
        }
        // A mark is somebody's only while they are at it.
        let held: Vec<P> = self
            .kin
            .iter()
            .filter(|k| k.id != id)
            .filter_map(|k| match k.task {
                Task::Dig(p) | Task::Build(p) => Some(k.gear.goal.unwrap_or(p)),
                _ => None,
            })
            .collect();
        let mut c: Vec<((bool, i32), P)> = self
            .marks
            .iter()
            .filter(|(p, m)| !held.contains(p) && m.retry <= self.tick && self.side_plan(**p) == side)
            .filter(|(p, _)| {
                near.is_none_or(|(c, r)| {
                    (p.0 - c.0).abs() <= r && (p.1 - c.1).abs() <= r && !self.own_plan(**p)
                })
            })
            .filter(|(p, m)| match m.mark {
                Mark::Dig => dig && self.exposed(p.0, p.1),
                Mark::Build(_) => !dig,
            })
            .map(|(p, _)| {
                // What a player asked for comes before what the Kin planned themselves.
                let near = (p.0 - from.0).abs() + (p.1 - from.1).abs() - if dig { 0 } else { p.1 / 4 };
                ((self.own_plan(*p), near), *p)
            })
            .collect();
        c.sort_unstable();
        let tick = self.tick;
        // Only looking for a way costs much, so what is out of the question does not count: three
        // blocks nobody has the tool for must not send them away from the fourth.
        let (mut ways, mut spared) = (0, vec![]);
        for (_, p) in c.into_iter().take(LOOKS) {
            let entry = self.marks[&p];
            let own = self.own_plan(p);
            // Each who is better placed is left one block, not the lot.
            if near.is_none()
                && let Some(j) = self.better_than(i, p, (usize::from(!dig), usize::from(!dig)), &spared)
            {
                spared.push(j);
                continue;
            }
            match entry.mark {
                Mark::Dig => {
                    let d = tile_def(self.world.get(p.0, p.1));
                    if self.world.get(p.0, p.1) == tile::AIR {
                        self.marks.remove(&p);
                        continue;
                    }
                    let trunk = tile_def(self.world.get(p.0, p.1)).choppable;
                    let may = if trunk { self.may_chop(p, !own) } else { self.may_dig(p, None, !own) };
                    if let Err(no) = may {
                        if own && no == super::manners::Never::Dark {
                            self.light_plan(p);
                        }
                        self.kin[i].gear.stuck = format!("a marked block waits: {}", no.why());
                        if let Some(m) = self.marks.get_mut(&p) {
                            m.retry = tick + 300;
                        }
                        continue;
                    }
                    let tool = self.kin_tool(i, d.tool);
                    if !d.power(tool).1 {
                        // Theirs to see to, and no reason for anybody else to leave the block.
                        self.lacks(i, d.tool, d.tier);
                        let why = if d.tier > tool.map_or(0, |t| t.2) {
                            format!("{} needs a better {}", d.label, d.tool.label().trim_start_matches("a "))
                        } else {
                            format!(
                                "{} needs {}: give me one, or put one in the Stores",
                                d.label,
                                d.tool.label()
                            )
                        };
                        self.kin[i].think(format!("Need {}.", d.tool.label()));
                        self.kin[i].gear.stuck = why;
                        continue;
                    }
                }
                Mark::Build(it) => {
                    if own && !self.to_spare(it) {
                        if let Some(m) = self.marks.get_mut(&p) {
                            m.retry = tick + 120;
                        }
                        continue;
                    }
                    if self.stores.get(it) == 0 {
                        self.kin[i].think(format!("We are out of {}.", item_def(it).label.to_lowercase()));
                        if let Some(m) = self.marks.get_mut(&p) {
                            m.retry = tick + 300;
                        }
                        continue;
                    }
                    if !self.can_place(it, p.0, p.1, own && self.is_back(p)) {
                        if let Some(m) = self.marks.get_mut(&p) {
                            m.retry = tick + 120;
                        }
                        continue;
                    }
                }
            }
            if ways == 3 {
                break;
            }
            ways += 1;
            match self.route_beside(from, p, 5000) {
                Some(r) => {
                    if let Some(m) = self.marks.get_mut(&p) {
                        m.by = id;
                    }
                    let (t, task) = if dig {
                        ("Dig here, the mark says.", Task::Dig(p))
                    } else {
                        ("A little to the left... there.", Task::Build(p))
                    };
                    self.kin[i].think(t);
                    self.kin[i].go(r, task);
                    self.kin[i].gear.ordered = dig && !own;
                    if own {
                        self.kin[i].gear.why = self.plan_why(p);
                    }
                    return true;
                }
                None if !own && self.build_beside(i, from, p) => return true,
                // Refused for this tick's budget: that says nothing about the way there.
                None if self.ext.brain.cut.get() => return false,
                None => {
                    // Somebody stands where one would have to: that is over in a moment.
                    let full = self
                        .work_spots()
                        .iter()
                        .any(|s| (s.0 - p.0).abs() <= 1 && (s.1 - p.1).abs() <= 2 && *s != from);
                    if let Some(m) = self.marks.get_mut(&p) {
                        m.retry = tick + if full { 45 } else { 600 };
                        m.by = 0;
                    }
                }
            }
        }
        false
    }

    /// Scans tiles around the home nearest to `from` (the first campfire or an outpost) for the
    /// nearest match.
    fn near_home(&self, from: P, r: i32, f: impl Fn(&World, i32, i32) -> bool) -> Option<P> {
        let (hx, hy) = self.base_near(from);
        (hy - 20..hy + 26)
            .flat_map(|y| (hx - r..hx + r).map(move |x| (x, y)))
            .filter(|p| f(&self.world, p.0, p.1))
            .filter(|p| {
                !self
                    .kin
                    .iter()
                    .any(|k| matches!(k.task, Task::Gather(q) | Task::Plant(q) | Task::Chop(q) if q == *p))
            })
            .min_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs())
    }

    pub(super) fn job_grow(&mut self, i: usize, from: P) -> bool {
        if self.food_days() < self.food_want().enough
            && let Some(p) = self.ripe_near(i, from, false)
        {
            match self.way_to_ripe(from, p) {
                Some(r) => {
                    self.kin[i].think("This one is ready. And this one. And mine.");
                    self.remark(i, About::Food);
                    self.kin[i].go(r, Task::Gather(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        if self.stores.get(item::BARLEY) > 0 {
            // Nothing is sown in frozen ground. The seed keeps until spring.
            let soil = self.near_home(from, 60, |w, x, y| {
                w.get(x, y) == tile::FARMSOIL
                    && w.get(x, y - 1) == tile::AIR
                    && !self.frozen_field((x, y - 1))
            });
            if let Some(p) = soil
                && let Some(r) = self.route_beside(from, p, 4000)
            {
                self.kin[i].think("In you go, little one.");
                self.kin[i].go(r, Task::Plant(p));
                return true;
            }
        }
        false
    }

    /// Picks whatever is ripe near home when the larder is not full, whatever their jobs say.
    pub(super) fn job_forage(&mut self, i: usize, from: P) -> bool {
        if self.food_days() > self.food_want().full {
            return false;
        }
        // A few go berry picking, never everybody at once: other work waits too.
        let out = self.kin.iter().filter(|k| matches!(k.task, Task::Gather(_))).count();
        if out >= self.kin.len().div_ceil(3) {
            return false;
        }
        let Some(p) = self.ripe_near(i, from, false) else { return false };
        let Some(r) = self.way_to_ripe(from, p) else {
            self.skip(p);
            return false;
        };
        self.kin[i].think("Nobody asked, but somebody has to.");
        self.remark(i, About::Food);
        self.kin[i].go(r, Task::Gather(p));
        true
    }

    /// The oldest order the Stores can pay for, at a station near home that nobody is already
    /// covering.
    fn job_order(&mut self, i: usize, from: P) -> bool {
        let orders = self.ext.work.clone();
        for (j, left) in orders {
            let busy = self.kin.iter().filter(|k| k.task == Task::Cook(j)).count() as u32;
            let r = &db().recipes[j as usize];
            let Some(t) = r.at.tile() else { continue };
            if busy >= left || !r.needs.iter().all(|(it, n)| self.stores.get(*it) >= *n) {
                continue;
            }
            let Some(k) = self.near_home(from, 60, |w, x, y| w.get(x, y) == t) else { continue };
            let Some(route) = self.route_beside(from, k, 4000) else { continue };
            self.kin[i].think(format!("One {} for the colony.", item_def(r.out).label));
            self.kin[i].go(route, Task::Cook(j));
            return true;
        }
        false
    }

    pub(super) fn job_cook(&mut self, i: usize, from: P) -> bool {
        if self.food_days() > self.food_want().hungry {
            return false;
        }
        let Some(k) = self.near_home(from, 60, |w, x, y| w.get(x, y) == tile::KITCHEN) else { return false };
        let best = db()
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, r)| r.at == Station::Kitchen && r.out != item::FEAST)
            .filter(|(_, r)| r.needs.iter().all(|(it, n)| self.stores.get(*it) >= *n))
            .map(|(j, r)| {
                (j, matches!(item_def(r.out).kind, ItemKind::Food { nourish, .. } if nourish > 5.0))
            })
            .max_by_key(|(_, good)| *good);
        let Some((j, _)) = best else { return false };
        let Some(r) = self.route_beside(from, k, 4000) else { return false };
        self.kin[i].think("A pinch of this. A fistful of that.");
        self.kin[i].go(r, Task::Cook(j as u16));
        true
    }

    fn job_chop(&mut self, i: usize, from: P) -> bool {
        // A fifth of what is wanted goes before other work. The rest is for whoever is free.
        if self.stores.get(item::WOOD) + self.stores.get(item::PLANKS) > self.want(item::WOOD).line / 5 {
            return false;
        }
        // Nobody fells a tree with their fists for long: an axe of their own, or one in the Stores.
        if self.kin_tool(i, Tool::Axe).is_none_or(|t| t.0 != Tool::Axe) {
            self.lacks(i, Tool::Axe, 0);
            self.kin[i].gear.stuck = "trees need an axe: give me one, or put one in the Stores".into();
            return false;
        }
        self.fell_near(i, from)
    }

    /// Wood and anything else lying about near home gets carried in.
    pub(super) fn job_fetch(&mut self, i: usize, from: P) -> bool {
        self.fetch(i, from, None)
    }

    /// Whatever lies about within `near` tiles of a Kin, or anywhere the colony works if `None`,
    /// gets picked up: the wood of a tree just felled, what the Lantern bearer dropped or left
    /// where they fell. One haul after another, then home with the lot.
    pub(super) fn fetch(&mut self, i: usize, from: P, near: Option<i32>) -> bool {
        let (hx, hy) = self.base_near(from);
        let taken: Vec<P> = self
            .kin
            .iter()
            .filter_map(|k| if let Task::Fetch(p) = k.task { Some(p) } else { None })
            .collect();
        let skip = &self.ext.brain.skip;
        let spot = self
            .drops
            .iter()
            .filter(|d| d.age > 2.0 && d.body.ground && !d.body.lava)
            // What a player just dug is theirs to pick up, until they leave it or are done.
            .filter(|d| !self.players_spoils(d.body.center(), d.age) && !self.under_way(&d.body))
            .map(|d| d.body.tile())
            .filter(|p| match near {
                Some(r) => (p.0 - from.0).abs() <= r && (p.1 - from.1).abs() <= r,
                None => (p.0 - hx).abs() < 120 && (p.1 - hy).abs() < 60,
            })
            .filter(|p| !taken.contains(p) && !skip.iter().any(|s| s.0 == *p) && !self.wild(*p))
            .filter(|p| near.is_some() || self.worth_a_trip(*p))
            .min_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        let Some(p) = spot else { return false };
        let w = &self.world;
        let Some(r) = self
            .way(from, p, 4000, |q| {
                (q.0 - p.0).abs() <= 1 && (q.1 - p.1).abs() <= 1 && path::stands(w, q.0, q.1, true)
            })
            .filter(|r| r.len() <= self.worth(from, p))
        else {
            self.skip(p);
            return false;
        };
        let what = self.drops.iter().find(|d| d.body.tile() == p).map(|d| d.id);
        let t = if what == Some(item::WOOD) { "Taking the wood home." } else { "Taking this home." };
        self.kin[i].think(t);
        self.kin[i].go(r, Task::Fetch(p));
        true
    }

    /// Is something lying at `p` worth going out for? Not into the deep caves far from any home,
    /// unless a player has work marked there, and not where things went badly.
    fn worth_a_trip(&self, p: P) -> bool {
        let b = self.base_near(p);
        let deep = p.1 > self.world.surface_at(p.0) + 28 && (b.0 - p.0).abs() + (b.1 - p.1).abs() > 24;
        !self.shunned(p) && (!deep || self.marked_near(p))
    }

    fn idle(&mut self, i: usize, from: P) {
        // Talk to someone close, or stroll.
        let id = self.kin[i].id;
        let other = self
            .kin
            .iter()
            .filter(|o| o.id != id && o.downed <= 0.0 && !o.asleep && !o.follow)
            .filter(|o| (o.tile().0 - from.0).abs() < 9 && (o.tile().1 - from.1).abs() < 4)
            .map(|o| (o.id, o.name.clone()))
            .next();
        // Guards keep watch instead: they stroll about home and look out.
        if let Some((oid, name)) = other
            && self.kin[i].role != Role::Guard
            && self.rng.chance(0.25)
        {
            self.kin[i].think(format!("And then I said to {}...", short(&name)));
            self.kin[i].go(vec![], Task::Chat(oid));
            return;
        }
        // A stroll about home: their room, or the campfire.
        let h = self.home_of(i);
        let goal = (h.0 + self.rng.int(-11, 12), h.1);
        let t = self.muse(i);
        let w = &self.world;
        let room = self.ext.rooms.of(h).map(|r| r.tiles.clone());
        let r = self.way(from, goal, 6000, |p| {
            (p.0 - goal.0).abs() <= 1
                && (p.1 - goal.1).abs() <= 3
                && room.as_ref().is_none_or(|t| t.binary_search(&p).is_ok())
                && path::spot(w, p.0, p.1)
        });
        if r.is_none() && self.dig_out(i, from, h, false) {
            return;
        }
        let k = &mut self.kin[i];
        k.think(t);
        match r {
            Some(r) => k.go(r, Task::Walk),
            None => k.wait = 3.0,
        }
    }

    // ---- moving and working --------------------------------------------------------------------

    fn kin_move(&mut self, i: usize) {
        let nimble = if self.kin[i].has(Trait::Nimble) { 1.3 } else { 1.0 };
        let deep = self.kin[i].has(Trait::Explorer)
            && self.kin[i].body.pos.y > self.world.surface_at(self.kin[i].tile().0) as f32 + 20.0;
        let stride = (1.0 + self.boons.of(Boon::Stride)) * if deep { 1.15 } else { 1.0 };
        // Companions sprint when they fall behind.
        let gap = self.kin[i].body.pos.distance(self.player.body.pos);
        let hurry = if self.kin[i].follow { 1.35 + (gap - 4.0).clamp(0.0, 14.0) * 0.09 } else { 1.0 };
        // life: legs, tiredness, illness and low spirits. None of it counts with a lit keg behind them.
        let blast = !self.ext.works.lit.is_empty() && self.in_blast(self.kin[i].tile());
        let (hurry, sad) = if blast { (1.7, 1.0) } else { (hurry, self.pace(i)) };
        let w = &mut self.world;
        let k = &mut self.kin[i];
        let (x, y) = k.tile();
        if k.arrived() {
            // Settle: fall if nothing holds us, otherwise rest on the tile.
            k.climbing = false;
            let awake = !k.asleep && k.downed <= 0.0;
            // Hands on the rock may hold on to it; anyone else waiting about needs a floor.
            let cling = awake
                && matches!(
                    k.task,
                    Task::Dig(_) | Task::Chop(_) | Task::Build(_) | Task::Plant(_) | Task::Gather(_)
                );
            if path::stands(w, x, y, awake) || cling && path::rests(w, x, y, true) {
                let floor = (y + 1) as f32;
                let d = floor - k.body.pos.y;
                k.body.shift(vec2(0.0, d.clamp(-6.0 * DT, 10.0 * DT)));
                k.body.vel = Vec2::ZERO;
                if !w.solid(x, y + 1) && !tile_def(w.get(x, y + 1)).platform {
                    k.climbing = true;
                }
            } else {
                if k.downed <= 0.0 && (k.asleep || k.task != Task::Idle) {
                    // The ground went: nobody sleeps or rests through that.
                    k.asleep = false;
                    k.reset_task();
                    k.think("Whoa! The floor!");
                }
                // Land first, think after.
                k.wait = k.wait.max(0.4);
                k.body.vel.y = (k.body.vel.y + GRAVITY * DT).min(24.0);
                k.body.vel.x = 0.0;
                let before = k.body.vel.y;
                k.body.step(w, super::body::Move::default());
                // Caught on the lip of a ledge, half over the drop: step onto the side that holds.
                if k.body.ground
                    && let Some(s) = [-1, 1].into_iter().find(|s| path::stands(w, x + s, y, awake))
                {
                    let to = (x + s) as f32 + 0.5;
                    k.body.shift(vec2((to - k.body.pos.x).clamp(-3.0 * DT, 3.0 * DT), 0.0));
                }
                if k.body.landed > 19.0 {
                    let name = k.name.clone();
                    self.hurt_kin(i, (before - 17.0) * 3.0, "Fell a long way.");
                    if self.rng.chance(0.5) {
                        self.tell(Tale::Tumble, &name, "", "", 0);
                    }
                }
            }
            return;
        }
        // On the way but going nowhere: give up on this route and think again.
        if k.gear.at == (x, y) {
            k.gear.still += DT;
        } else {
            k.gear.at = (x, y);
            k.gear.still = 0.0;
        }
        if k.gear.still > 4.0 {
            k.gear.still = 0.0;
            self.ext.brain.stuck += 1;
            k.reset_task();
            k.think("Hm. Not that way.");
            return;
        }
        let next = k.route[k.step];
        let prev = if k.step > 0 { k.route[k.step - 1] } else { (x, y) };
        let hop = path::hop(w, prev, next);
        // The ground may have gone since the route was planned: stop, fall, think again.
        if !path::open(w, next.0, next.1) || !hop && !path::step_ok(w, prev, next) {
            k.reset_task();
            return;
        }
        if w.get(next.0, next.1) == tile::DOOR {
            w.put(next.0, next.1, tile::DOOR_OPEN);
            w.wake(next.0, next.1);
        }
        let target = vec2(next.0 as f32 + 0.5, next.1 as f32 + 1.0);
        if hop {
            // A jump: across at a run, along an arc, and down on the far side.
            let start = vec2(prev.0 as f32 + 0.5, prev.1 as f32 + 1.0);
            let span = target - start;
            let v = 5.4 * nimble * hurry * sad * stride;
            k.body.shift(vec2(span.x.signum() * v * DT, 0.0));
            let f = ((k.body.pos.x - start.x) / span.x).clamp(0.0, 1.0);
            // Over a gap: a long low arc. Up a ledge: up first, so the feet clear its edge.
            let (arc, rise) = if span.x.abs() > 1.5 { (0.9, f) } else { (0.2, (f * 5.0).min(1.0)) };
            k.facing = span.x.signum() as i8;
            k.climbing = false;
            k.walk += v * DT * 0.8;
            k.body.vel = vec2(span.x.signum() * v, 0.0);
            if f >= 1.0 {
                k.body.pos = target;
                k.step += 1;
                k.gear.fall = 0;
            } else {
                k.body.pos.y = start.y + span.y * rise - arc * 4.0 * f * (1.0 - f);
            }
            return;
        }
        let d = target - k.body.pos;
        let on_floor = w.solid(next.0, next.1 + 1);
        k.climbing = !on_floor && d.y <= 0.05 || d.y < -0.3;
        let falling = d.y > 0.3 && !path::grips(w, x, y);
        let v = if falling {
            14.0
        } else if k.climbing {
            3.4
        } else {
            4.6
        } * nimble
            * hurry
            * sad
            * stride
            * if k.body.wet { 0.6 } else { 1.0 };
        let m = v * DT;
        if d.x.abs() > 0.05 {
            k.facing = d.x.signum() as i8;
        }
        k.walk += m * 0.8;
        k.body.vel = d.normalize_or_zero() * v;
        let mut shut = None;
        let mut landed = 0;
        let mut walked = false;
        if d.length() <= m {
            k.body.pos = target;
            k.step += 1;
            walked = k.step == k.route.len() && k.route.len() > 8;
            // A long drop along the way still hurts at the bottom.
            if falling {
                k.gear.fall = k.gear.fall.saturating_add(1);
            } else if path::grips(w, next.0, next.1) {
                landed = std::mem::take(&mut k.gear.fall);
            }
            // Close doors behind us.
            if k.step >= 2 {
                let p = k.route[k.step - 2];
                if w.get(p.0, p.1) == tile::DOOR_OPEN {
                    shut = Some(p);
                }
            }
        } else {
            k.body.shift(d.normalize_or_zero() * m);
        }
        let (a, lava) = w.liquid(x, y);
        let was = k.body.wet;
        k.body.wet = a > 40 && !lava;
        k.body.lava = a > 20 && lava;
        if k.body.wet && !was && k.has(Trait::Clumsy) && self.rng.chance(0.15) {
            let (n, at) = (k.name.clone(), k.body.center());
            self.fx_at(Sfx::Splash, at);
            self.tell(Tale::Swim, &n, "", "", 0);
        }
        // Never on someone still in the doorway.
        if let Some(p) = shut
            && !self.tile_taken(p)
        {
            self.world.put(p.0, p.1, tile::DOOR);
        }
        if landed > 8 {
            self.hurt_kin(i, f32::from(landed - 8) * 6.0, "Fell a long way.");
        }
        if self.kin[i].gear.aid == super::brain::Aid::Trek {
            if self.kin[i].step.is_multiple_of(3) {
                self.trail_torch(i);
            }
        } else if self.kin[i].step.is_multiple_of(2) {
            self.light_in_passing(i);
        }
        if walked {
            let route = std::mem::take(&mut self.kin[i].route);
            self.note_trail(&route);
            self.kin[i].route = route;
        }
    }

    /// A dark spot right beside the way: a torch goes up in passing, and nobody has to come all
    /// this way again for it.
    fn light_in_passing(&mut self, i: usize) {
        let (from, b) = (self.kin[i].tile(), &self.ext.brain);
        let near = |p: &P| (p.0 - from.0).abs() <= 2 && (p.1 - from.1).abs() <= 2;
        let Some(p) = b.dark.iter().chain(&b.trail).copied().find(near) else { return };
        if self.kin[i].follow || self.stores.get(item::TORCH) == 0 {
            return;
        }
        self.ext.brain.dark.retain(|d| *d != p);
        self.ext.brain.trail.retain(|d| *d != p);
        if self.lit(p.0, p.1) || self.site_keeps(p) || !self.can_place(item::TORCH, p.0, p.1, false) {
            return;
        }
        if !self.thrifty() {
            self.stores.take(item::TORCH, 1);
        }
        self.marks.remove(&p);
        self.put_item(item::TORCH, p.0, p.1, false);
        self.kin[i].swing = 1.0;
        self.learn(i, 1, 0.04);
    }

    /// Do they eat something now that they stand at the larder? A bite in passing saves the way
    /// back for one later, but only what they can finish.
    fn fancies_a_bite(&self, i: usize) -> bool {
        let food = self.kin[i].food;
        food < PECKISH && self.best_food().is_some_and(|(_, n)| food + n * 11.0 <= 100.0)
    }

    fn kin_work(&mut self, i: usize) {
        if !self.kin[i].arrived() {
            return;
        }
        let task = self.kin[i].task;
        let at = self.kin[i].body.center();
        let face = |g: &mut Game, p: P| g.kin[i].facing = if p.0 as f32 + 0.5 >= at.x { 1 } else { -1 };
        let delving = self.boons.of(Boon::Dig);
        // life: strength, tiredness, illness and company.
        let zeal = self.zeal(i);
        self.kin[i].work += DT;
        let work = self.kin[i].work;
        match task {
            Task::Idle => {}
            Task::Walk => {
                let aid = self.kin[i].gear.aid;
                match aid {
                    super::brain::Aid::Feed => self.hand_food(i),
                    super::brain::Aid::Tend => self.bandage(i),
                    super::brain::Aid::Haul => self.take_load(i),
                    _ => {}
                }
                self.kin[i].reset_task();
                // A guard at the door stays posted until the raid is over.
                if aid == super::brain::Aid::Defend && self.ext.raid.is_some() || aid.light() {
                    self.kin[i].gear.aid = aid;
                }
                // Somewhere to be, then on. A guard looks out for a moment; a stroll ends in a pause.
                // Whoever comes to a stop in the water, or over it, does not catch their breath there.
                let (x, y) = self.kin[i].tile();
                let wet = [y, y + 1].iter().any(|y| !path::dry(&self.world, x, *y));
                self.kin[i].wait = match aid {
                    _ if wet || self.kin[i].follow => 0.2,
                    super::brain::Aid::Patrol => 1.2,
                    super::brain::Aid::Break => super::life::BREATHER,
                    super::brain::Aid::Drill => super::life::DRILL,
                    super::brain::Aid::Trek
                    | super::brain::Aid::Tend
                    | super::brain::Aid::Haul
                    | super::brain::Aid::Way => 0.2,
                    super::brain::Aid::None => self.rng.range(1.0, 2.5),
                    _ => self.rng.range(2.0, 6.0),
                };
            }
            Task::Dig(p) | Task::Chop(p) => {
                face(self, p);
                let t = self.world.get(p.0, p.1);
                let d = tile_def(t);
                let near = (p.0 - self.kin[i].tile().0).abs() <= 2 && (p.1 - self.kin[i].tile().1).abs() <= 2;
                let tool = self.kin_tool(i, d.tool);
                let (p0, ok) = d.power(tool);
                if t == tile::AIR || d.hard < 0.0 || !ok || !near {
                    if !matches!(self.marks.get(&p).map(|m| m.mark), Some(Mark::Build(_))) {
                        self.marks.remove(&p);
                    }
                    self.kin[i].reset_task();
                    return;
                }
                if self.kin[i].cd > 0.0 {
                    return;
                }
                // The rules are looked at before every blow: a player may have stepped onto it.
                let ordered = self.kin[i].gear.ordered
                    || !self.own_plan(p) && self.marks.get(&p).is_some_and(|m| m.mark == Mark::Dig);
                // Asked for by a player, not only a way they dig for themselves.
                let asked = !self.own_plan(p) && self.marks.contains_key(&p);
                let stand = self.kin[i].tile();
                let may = if d.choppable {
                    self.may_chop(p, ordered)
                } else {
                    self.may_dig(p, Some(stand), ordered)
                };
                if let Err(no) = may {
                    // Only from where they stand: from beside it, it can be dug at once.
                    let here = ordered && no == super::manners::Never::Drop;
                    if let Some(m) = self.marks.get_mut(&p).filter(|m| m.mark == Mark::Dig) {
                        m.retry = self.tick + if here { 30 } else { 600 };
                    }
                    if !here {
                        self.skip(p);
                    }
                    let k = &mut self.kin[i];
                    k.gear.stuck = format!("left a block alone: {}", no.why());
                    k.think("Better not.");
                    k.reset_task();
                    return;
                }
                self.draw_tool(i, d.tool);
                let k = &mut self.kin[i];
                let strong = k.might();
                k.cd = 1.0 / 2.6;
                k.swing = 1.0;
                let power = p0 / 2.6 * (1.0 + k.skills[0] * 0.06) * strong * zeal * (1.0 + delving);
                let loud = if k.has(Trait::Booming) { 0.45 } else { 0.15 };
                let c = tile_center(p.0, p.1);
                let hard = self.world.hard(p.0, p.1, t);
                let dmg = self.world.damage.entry(p).or_insert(0.0);
                *dmg += power;
                let broke = *dmg >= hard;
                self.noise(at, loud, true);
                if !broke {
                    self.fx.push(Fx::Strike { at: c, tile: t, flow: 0, mine: false });
                    return;
                }
                // The Kin pocket what they dig, straight away.
                let n = self.drops.len();
                self.break_tile(p.0, p.1, 0, false);
                for dr in self.drops.drain(n.min(self.drops.len())..).collect::<Vec<_>>() {
                    self.kin[i].pocket(dr.id, dr.n);
                }
                // Under a tree marked down to its foot the stump is still to go.
                if self.world.get(p.0, p.1) != tile::STUMP {
                    self.marks.remove(&p);
                }
                self.learn(i, 0, 0.06);
                let tick = self.tick;
                let k = &mut self.kin[i];
                if asked {
                    k.gear.stint = tick;
                }
                k.reset_task();
                // Stand clear until it is down, rather than walk under it.
                if t == tile::TRUNK {
                    k.wait = 3.5;
                    k.think("Timber!");
                }
                if k.has(Trait::Clumsy) && self.rng.chance(0.01) {
                    let name = self.kin[i].name.clone();
                    if self.world.loosen(p.0, p.1, 7) > 0 {
                        self.fx_at(Sfx::Crumble, c);
                        self.tell(Tale::CaveIn, &name, "", "", 0);
                    }
                }
            }
            Task::Build(p) if self.kin[i].gear.scaffold == Some(p) => {
                face(self, p);
                if work >= 0.35 {
                    self.lay_platform(i, p);
                }
            }
            Task::Build(p) => {
                face(self, p);
                let Some(MarkEntry { mark: Mark::Build(it), .. }) = self.marks.get(&p).copied() else {
                    self.kin[i].reset_task();
                    return;
                };
                if work < 0.45 / (1.0 + self.kin[i].skills[1] * 0.1) {
                    return;
                }
                let back = self.is_back(p);
                if back && tile_def(self.world.get(p.0, p.1)).frail {
                    self.world.set(p.0, p.1, tile::AIR);
                }
                let spare = !self.own_plan(p) || self.to_spare(it);
                let overlap = !back
                    && item_def(it).tile.is_some_and(|t| tile_def(t).solid)
                    && self.kin.iter().any(|k| k.tile() == p && k.downed <= 0.0);
                if overlap || !spare || !self.can_place(it, p.0, p.1, back) {
                    if let Some(m) = self.marks.get_mut(&p) {
                        m.retry = self.tick + 90;
                        m.by = 0;
                    }
                } else if self.stores.get(it) > 0 {
                    if !self.thrifty() {
                        self.stores.take(it, 1);
                    }
                    self.put_item(it, p.0, p.1, back);
                    self.marks.remove(&p);
                    self.learn(i, 1, 0.08);
                    self.kin[i].swing = 1.0;
                }
                self.kin[i].reset_task();
            }
            Task::Gather(p) => {
                face(self, p);
                if work < 0.8 {
                    return;
                }
                let green = u32::from(self.kin[i].has(Trait::GreenThumb));
                let (it, n) = match self.world.get(p.0, p.1) {
                    tile::BARLEY if self.world.meta(p.0, p.1) >= 3 => {
                        self.world.set_meta(p.0, p.1, 0);
                        (item::BARLEY, 3 + green)
                    }
                    tile::BERRYBUSH if self.world.meta(p.0, p.1) == 0 => {
                        self.world.set_meta(p.0, p.1, 1);
                        (item::BERRY, 3 + green)
                    }
                    t @ (tile::MUSHROOM | tile::GLOWCAP) => {
                        self.world.set(p.0, p.1, tile::AIR);
                        (if t == tile::MUSHROOM { item::MUSHROOM } else { item::GLOWCAP }, 1 + green)
                    }
                    _ => (item::BERRY, 0),
                };
                if n > 0 {
                    self.kin[i].pocket(it, n);
                    self.learn(i, 2, 0.1);
                    self.fx_at(Sfx::Pickup, at);
                }
                self.kin[i].reset_task();
            }
            Task::Plant(p) => {
                if work < 0.6 {
                    return;
                }
                if self.world.get(p.0, p.1) == tile::FARMSOIL
                    && self.world.get(p.0, p.1 - 1) == tile::AIR
                    && self.stores.take(item::BARLEY, 1) == 1
                {
                    self.world.set(p.0, p.1 - 1, tile::BARLEY);
                    self.learn(i, 2, 0.1);
                }
                self.kin[i].reset_task();
            }
            Task::Cook(j) => {
                if (work * 2.0) as i32 % 2 == 0 {
                    self.kin[i].swing = 0.6;
                }
                // A Workshop, and the Quick Makers perk, shorten the work.
                let spot = self.kin[i].tile();
                let quick =
                    1.0 + self.room_here(spot, super::rooms::Kind::Workshop) + self.boons.of(Boon::Craft);
                if work * quick < 3.0 {
                    return;
                }
                let r = &db().recipes[j as usize];
                // Made where the recipe says: at its station, or anywhere for handwork.
                let (kx, ky) = self.kin[i].tile();
                let here = r.at.tile().is_none_or(|t| {
                    (ky - 2..=ky + 2).any(|y| (kx - 2..=kx + 2).any(|x| self.world.get(x, y) == t))
                });
                if here && r.needs.iter().all(|(it, n)| self.stores.get(*it) >= *n) {
                    let scrap = self.boons.of(Boon::Scrap);
                    for (it, n) in &r.needs {
                        self.stores.take(*it, *n);
                        // Scrap Savers: a piece of it may be left over.
                        if scrap > 0.0 && *n > 1 && self.rng.chance(scrap) {
                            self.stores.add(*it, 1 + *n / 6);
                        }
                    }
                    let cook = r.at == Station::Kitchen;
                    // A Kitchen room makes meals bigger.
                    let kitchen = if cook { self.room_here(spot, super::rooms::Kind::Kitchen) } else { 0.0 };
                    let extra = u32::from(cook && self.rng.chance(self.kin[i].skills[3] * 0.06))
                        + u32::from(self.rng.chance(kitchen * r.n as f32));
                    if !self.keeps_made(i, r.out, j) {
                        self.stores.add(r.out, r.n + extra);
                    }
                    if let Some(o) = self.ext.work.iter_mut().find(|o| o.0 == j) {
                        o.1 -= 1;
                    }
                    self.ext.work.retain(|o| o.1 > 0);
                    self.learn(i, if cook { 3 } else { 1 }, 0.2);
                    self.fx_at(Sfx::Craft, at);
                    self.kin_made(i, r.out);
                }
                self.kin[i].reset_task();
            }
            Task::Fetch(_) => {
                let me = self.kin[i].body.center();
                let mut got = vec![];
                self.drops.retain(|d| {
                    let near = d.body.center().distance(me) < 2.2;
                    if near {
                        got.push((d.id, d.n));
                    }
                    !near
                });
                for (id, n) in got {
                    self.kin[i].pocket(id, n);
                }
                self.kin[i].reset_task();
            }
            Task::Deposit => {
                for s in std::mem::take(&mut self.kin[i].carry) {
                    self.stores.add(s.id, s.n);
                }
                self.pick_tool(i);
                self.kin[i].reset_task();
                if self.fancies_a_bite(i) {
                    self.kin[i].go(vec![], Task::Eat);
                }
            }
            Task::Eat => {
                if work < 1.5 {
                    return;
                }
                if let Some((it, n)) = self.best_food() {
                    self.stores.take(it, 1);
                    let day = self.day;
                    let k = &mut self.kin[i];
                    k.food = (k.food + n * 11.0).min(100.0);
                    k.spirits = (k.spirits + n).min(100.0);
                    k.think(format!("{}. Good.", item_def(it).label));
                    let name = k.name.clone();
                    self.ate(i, it);
                    self.fx_at(Sfx::Eat, at);
                    if it == item::FEAST {
                        for k in &mut self.kin {
                            k.food = 100.0;
                            k.spirits = 100.0;
                            k.remember(day, "The feast. Oh, the feast.");
                        }
                        self.tell(Tale::Feast, &name, "", "", 0);
                    } else if it == item::MUSHROOM && self.rng.chance(0.05) {
                        self.tell(Tale::BadMushroom, &name, "", "", 0);
                    }
                }
                let more = self.kin[i].food < 70.0 && self.best_food().is_some();
                if more {
                    self.kin[i].work = 0.0;
                } else {
                    self.kin[i].reset_task();
                }
            }
            Task::Sleep => {
                self.kin[i].asleep = true;
                let full = self.kin[i].rest >= 99.0;
                if full || self.tide.is_some() {
                    let dark = self.is_night();
                    self.kin[i].reset_task();
                    self.kin[i].think(if dark {
                        "Slept enough. What is there to do?"
                    } else {
                        "Morning already?"
                    });
                } else if self.gets_up(i) {
                    self.kin[i].reset_task();
                    self.kin[i].think("There is work. Sleep can wait.");
                }
            }
            Task::Rest => {
                // In the shade of a tree somewhere they keep what they carry.
                if !self.kin[i].carry.is_empty() && self.at_home(i, self.kin[i].tile()) {
                    for s in std::mem::take(&mut self.kin[i].carry) {
                        self.stores.add(s.id, s.n);
                    }
                }
                self.kin[i].spirits = (self.kin[i].spirits + DT * 0.8).min(100.0);
                if self.kin[i].muted > 0.0 {
                    self.kin[i].muted -= DT * 4.0;
                }
                // A daytime rest is a short one: there is work to see to.
                let day = self.time < self.night_start() - 0.06 && self.tide.is_none();
                // life: the ill take a longer one, and the cold and the hot stay until it is better.
                let long = if self.poorly(i) {
                    40.0
                } else if day {
                    8.0
                } else {
                    14.0
                };
                let call = (self.tick + u64::from(self.kin[i].id) * 7).is_multiple_of(60)
                    && self.kin[i].hp > self.kin[i].max_hp() * 0.6
                    && self.kin[i].spirits > 25.0
                    && self.ext.raid.is_none()
                    && !self.ext.rally
                    && self.stays_up(i);
                if (work > long || call) && !self.still_mending(i, work) {
                    self.kin[i].reset_task();
                }
            }
            Task::Chat(id) => {
                let Some(j) = self.kin.iter().position(|k| k.id == id) else {
                    self.kin[i].reset_task();
                    return;
                };
                let p = self.kin[j].tile();
                face(self, p);
                if work > 4.0 {
                    self.gossip(i, j);
                    self.kin[i].reset_task();
                    self.kin[i].wait = 2.0;
                }
            }
            Task::Help(id) => {
                if work < 1.5 {
                    return;
                }
                if let Some(j) = self.kin.iter().position(|k| k.id == id && k.downed > 0.0) {
                    let helper = self.kin[i].name.clone();
                    let hid = self.kin[i].id;
                    let day = self.day;
                    let k = &mut self.kin[j];
                    k.downed = 0.0;
                    k.hp = k.max_hp() * 0.4;
                    k.add_bond(hid, 45);
                    k.remember(day, format!("{} came back for me.", short(&helper)));
                    let name = k.name.clone();
                    self.kin[i].add_bond(id, 30);
                    self.tell(Tale::Rescue, &helper, short(&name), "", 0);
                    self.play_with("welcome_back", &[hid, id]);
                } else {
                    // life: not fallen but ill.
                    self.nursed(i, id);
                }
                self.kin[i].reset_task();
            }
        }
    }

    /// Two Kin talk: bonds grow or sour, and sometimes it goes in the chronicle.
    fn gossip(&mut self, i: usize, j: usize) {
        let kind = self.kin[i].has(Trait::Kindhearted) || self.kin[j].has(Trait::Kindhearted);
        let sour = self.kin[i].spirits < 30.0 || self.kin[j].spirits < 30.0;
        let d = if self.rng.chance(if sour { 0.5 } else { 0.1 }) {
            -self.rng.int(8, 22)
        } else {
            self.rng.int(5, 14) + if kind { 5 } else { 0 }
        };
        let (a, b) = (self.kin[i].id, self.kin[j].id);
        let now = self.kin[i].add_bond(b, d);
        self.kin[j].add_bond(a, d);
        self.tie(i, j, now);
        // life: words that cannot be taken back lead to a row.
        if d < -12 {
            self.grudge(b, a, "sharp_words", 0);
        }
        let m = self.kin[i].spirits + d as f32 * 0.4;
        self.kin[i].spirits = m.clamp(0.0, 100.0);
    }

    /// Turns strong feelings into friendships, feuds and reconciliations worth telling.
    pub(super) fn tie(&mut self, i: usize, j: usize, bond: i32) {
        let (a, b) = (self.kin[i].id, self.kin[j].id);
        let old = self.kin[i].ties.iter().find(|t| t.0 == b).copied();
        let friend = match bond {
            50.. => true,
            ..=-30 => false,
            _ => return,
        };
        // Hearts do not turn twice in a few days.
        if old.is_some_and(|t| t.1 == friend || self.day < t.2 + 3) {
            return;
        }
        let day = self.day;
        for (k, other) in [(i, b), (j, a)] {
            self.kin[k].ties.retain(|t| t.0 != other);
            self.kin[k].ties.push((other, friend, day));
        }
        let (na, nb) = (self.kin[i].name.clone(), short(&self.kin[j].name).to_string());
        let why = match (friend, old.is_some()) {
            (true, true) => *self.rng.pick(&[
                "made peace, and nobody mentions the ladle",
                "shook hands, finally",
                "are speaking again, at length",
            ]),
            (true, false) => *self.rng.pick(&[
                "became friends over a pot of stew",
                "became friends on a long climb",
                "found they laugh at the same jokes",
                "became friends, to everyone's surprise",
                "discovered they both hate turnips",
                "became thick as bricks",
            ]),
            (false, true) => *self.rng.pick(&[
                "and this time it is serious",
                "again, over something someone's aunt said",
                "over who saved whom",
            ]),
            (false, false) => *self.rng.pick(&[
                "over a ladle",
                "over who was snoring",
                "over the good pickaxe",
                "over the last of the berries",
                "over the correct name for a rock",
                "over whose turn it was to sweep",
                "over a hat",
            ]),
        };
        let kind = if friend { Tale::Friends } else { Tale::Quarrel };
        self.tell(kind, &na, &nb, why, 0);
        let (ti, tj) = if friend {
            (format!("{nb} is all right."), format!("{} and I get along.", short(&na)))
        } else {
            (format!("I am not speaking to {nb}."), format!("{} knows what they did.", short(&na)))
        };
        self.kin[i].remember(day, ti.clone());
        self.kin[i].think(ti);
        self.kin[j].remember(day, tj);
    }

    /// A passing thought that fits the moment.
    fn muse(&mut self, i: usize) -> String {
        let k = &self.kin[i];
        let mut pool: Vec<String> = [
            "Quiet today. I do not trust it.",
            "Does the mountain sound closer to you?",
            "My knees say rain.",
            "Nice stone, that. Good stone.",
            "I have a good feeling about today.",
            "Who keeps moving my other boot?",
            "The moss has opinions today.",
        ]
        .map(String::from)
        .to_vec();
        let mut add = |on: bool, t: String| {
            if on {
                // Said twice so that what matters now is said more often.
                pool.push(t.clone());
                pool.push(t);
            }
        };
        add(self.marks.is_empty(), "I could dig something, if something were marked.".into());
        add(!self.stats.placed.contains(&tile::KITCHEN), "If we had a kitchen...".into());
        add(k.bed.is_none(), "The ground is fine. I love the ground.".into());
        add(k.food < 35.0, "I could eat a shardback. Shell and all.".into());
        add(k.rest < 30.0, "Five minutes. Just five minutes.".into());
        add(k.spirits > 85.0, "Life is good! Suspiciously good.".into());
        add(k.spirits < 30.0, "What is the point of a hill, anyway?".into());
        add(self.is_night(), "The dark is louder than it used to be.".into());
        add(self.next_tide == self.day, "Can you feel that? It is coming tonight.".into());
        add(k.has(Trait::Brave), "I could take a muffler. One-handed.".into());
        add(k.has(Trait::Timid), "What was that? No, THAT.".into());
        add(k.has(Trait::Tidy), "A place for everything.".into());
        add(k.has(Trait::Explorer), "I wonder what is past the next bend.".into());
        add(k.has(Trait::GreenThumb), "Grow, you lovely weed.".into());
        for (id, friend, _) in &k.ties {
            if let Some(o) = self.kin.iter().find(|o| o.id == *id) {
                let n = short(&o.name);
                add(
                    true,
                    if *friend {
                        format!("I should save some for {n}.")
                    } else {
                        format!("{n} is looking at me. Why?")
                    },
                );
            }
        }
        if let Some(r) = k.bed.and_then(|b| self.ext.rooms.of(b)) {
            add(r.stars >= 2, format!("I do like my room. {} is the word.", r.grade()));
            add(r.stars == 0, "My room could use a rug. And a lamp.".into());
        }
        add(k.bed.is_some_and(|b| self.ext.rooms.of(b).is_none()), "My bed needs walls round it.".into());
        self.rng.pick(&pool).clone()
    }

    /// Used by tests and the demo bot.
    pub fn command_all(&mut self, cmds: impl IntoIterator<Item = Cmd>) {
        for c in cmds {
            self.command(c);
        }
    }
}
