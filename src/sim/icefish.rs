//! Fishing through the ice. A line goes through a hole and nowhere else: a float that comes down on closed ice slides
//! over it and lies there. The water below has fish of its own, each with its hour, its place and its way to take the
//! bait, and most of them do it quietly. What is hooked fights under the lid: the rim wears the line, another hole may
//! let the fish out, and a big one does not fit through a small hole until somebody makes it wider.
//!
//! What a screen can work out from the ground it has, it works out by itself (`slide`, `Fight::feel`). Only who has come
//! to the bait has to be told.
use super::body::{Body, DT};
use super::db::{ItemId, ItemKind, item_def, tile, tile_def};
use super::fishing::{Fight, Mood, WINDOW, data};
use super::game::{Fx, Game, Sfx, tile_center};
use super::ice::{DRILL, HOLE_WIDE, is_ice};
use super::kin::{Kin, Task};
use super::nature::Line;
use super::path::P;
use super::rng::hash2;
use super::stage::roll;
use super::world::World;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// What a float keeps of its pace as it comes down on ice, and in each tick after that, and the pace at which it stops.
const SKID: f32 = 0.45;
const GLIDE: f32 = 0.968;
const STOPS: f32 = 0.25;
/// Columns a fish swims aside under ice, and how far off another hole may be for it to find.
pub const ROAM: f32 = 6.5;
/// As near as a fish comes that does not fit through its hole, in tiles of line, and from where it is off again.
const SNAG: f32 = 0.85;
const AWAY: f32 = 1.6;
/// What a second of hard sawing at the rim takes off a line, and how much less a worn out one holds.
const WEAR: f32 = 0.3;
const WORN: f32 = 0.4;
/// How much likelier a leap is with another hole in reach, and how often it is that one a fish makes for.
const TEMPTS: f32 = 2.0;
const OTHER: f32 = 0.6;
/// Ticks between two blows at the rim, and columns a friend gets through in a second.
const BLOW: u64 = 24;
const FRIEND: f32 = 0.25;
/// Ticks between two calls for a friend, while nobody has come.
const CALLS: u64 = 90;
/// Columns a school of small ones is under, and how often in a day it moves on.
const SCHOOL: i32 = 9;
const PASSES: f64 = 9.0;
/// Ticks between two warnings in words.
const WARNS: u64 = 40 * 60;

const FROST: [u8; 3] = [200, 224, 240];

/// How a fish takes the bait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Bite {
    /// The float goes down.
    #[default]
    Tug,
    /// It trembles and stays up.
    Tremble,
    /// It stops bobbing and lies too still.
    Still,
}
impl Bite {
    /// Seconds to strike. The quieter it is, the longer they take over it.
    pub fn window(self) -> f32 {
        [WINDOW, 1.6, 2.6][self as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Hour {
    Day,
    Twilight,
    Night,
}

/// What a fish of the winter water likes: how it bites, and where and when it is about.
#[derive(Debug, Deserialize)]
pub struct Haunt {
    pub bite: Bite,
    hour: Hour,
    /// Least and most rows of water, and columns from the nearest bank.
    deep: (i32, i32),
    out: (i32, i32),
    /// How common it is where all of that is right.
    w: f32,
}
impl Haunt {
    fn fits(&self, hour: Hour, deep: i32, out: i32) -> f32 {
        let within = |v: i32, r: (i32, i32)| (r.0..=r.1).contains(&v);
        let mut k = self.w;
        k *= if hour == self.hour { 1.0 } else { 0.3 };
        k *= if within(deep, self.deep) { 1.0 } else { 0.35 };
        k * if within(out, self.out) { 1.0 } else { 0.5 }
    }
}

/// What the ice does to a fight below it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Under {
    /// Columns the hole is wide, and where another one lies, counted from it. 0 is nowhere near.
    pub wide: u8,
    pub other: i8,
    /// How far the rim has worn the line, 0 to 1.
    pub fray: f32,
    /// It hangs below a hole too small for it, and whether that was said.
    pub stuck: bool,
    told: bool,
    /// The angler hews at the rim with the free hand.
    pub chop: bool,
}

/// The tile a float is in.
pub(super) fn cell(at: Vec2) -> P {
    (at.x.floor() as i32, (at.y + 0.1).floor() as i32)
}

/// One tick of a float that lies on something: it slides on until it has lost its pace. False once there is nothing
/// under it any more.
pub(super) fn slide(w: &World, line: &mut Line) -> bool {
    line.vel.x *= GLIDE;
    if line.vel.x.abs() < STOPS {
        line.vel.x = 0.0;
    }
    let to = line.bobber.x + line.vel.x * DT;
    let (_, y) = cell(line.bobber);
    if w.solid(to.floor() as i32, y - 1) {
        line.vel.x *= -0.4;
    } else {
        line.bobber.x = to;
    }
    w.solid(line.bobber.x.floor() as i32, y)
}
/// The ice a float is fast in, where the hole has closed over it.
pub fn fast(w: &World, line: &Line) -> Option<P> {
    let p = cell(line.bobber);
    is_ice(w.get(p.0, p.1)).then_some(p)
}
/// Does a school pass under this stretch of ice at `t`, in days?
fn school(x: i32, t: f64) -> bool {
    hash2(x.div_euclid(SCHOOL), (t * PASSES).floor() as i32).is_multiple_of(4)
}

impl Line {
    /// How what is at the hook takes the bait.
    pub fn bite(&self) -> Bite {
        let of = |n: u8| data().fish.get(usize::from(n))?.ice.as_ref();
        self.who.and_then(of).map_or(Bite::Tug, |h| h.bite)
    }
    /// How far below its waterline the float rides, in tiles.
    pub(super) fn ride(&self, tick: u64) -> f32 {
        let t = tick as f32;
        let bob = (t * 0.08).sin() * 0.05;
        match self.bite() {
            _ if self.wait >= 0.0 => bob,
            Bite::Tug => bob + 0.35,
            // Never higher than the water lets it.
            Bite::Tremble => (t * 0.9).sin() * 0.06 + 0.02,
            Bite::Still => 0.05,
        }
    }
}

impl Fight {
    /// Looks how wide the hole is and where the next one lies.
    pub(super) fn feel(&mut self, w: &World) {
        if self.under == 0 {
            return;
        }
        let (x, y) = cell(self.hook);
        let wet = |d: i32| !w.solid(x + d, y) && w.liquid(x + d, y).0 >= 20;
        let [west, east] = [-1, 1].map(|s| (1..=HOLE_WIDE).take_while(|d| wet(s * d)).count() as i32);
        self.ice.wide = (1 + west + east) as u8;
        let next = |s: i32, edge: i32| (edge + 2..=ROAM as i32).map(|d| s * d).find(|d| wet(*d));
        let (a, b) = (next(-1, west), next(1, east));
        // The one on the side it is on.
        let other = if self.off < 0.0 { a.or(b) } else { b.or(a) };
        self.ice.other = other.unwrap_or(0) as i8;
    }
    /// Columns of open water it takes to get it out: a big one two, a giant three.
    pub fn needs(&self) -> u8 {
        1 + self.size()
    }
    /// Too big for the hole over it.
    pub fn snags(&self) -> bool {
        self.under > 0 && self.ice.wide < self.needs()
    }
    /// It has hung below a hole too small for it, and whoever holds the rod knows.
    pub fn snagged(&self) -> bool {
        self.snags() && self.ice.told
    }
    /// From then on the right mouse button is for the ice, and never lets go of the line again: the blow after the one
    /// that made the hole wide enough must not cost the fish.
    pub(super) fn keeps_hold(&self) -> bool {
        self.under > 0 && self.ice.told
    }
    /// The tension at which the line goes. The rim wears it down.
    pub fn holds(&self) -> f32 {
        1.0 - WORN * self.ice.fray
    }
    /// How far it swims aside.
    pub(super) fn roams(&self) -> f32 {
        if self.under > 0 { ROAM } else { 4.5 }
    }
    /// How high it comes out of a lid. What does not fit only shows its nose.
    pub(super) fn leaps(&self) -> f32 {
        if self.snags() { 0.2 } else { 1.5 }
    }
    /// How hard the line saws at the rim: when it is tight, and the fish off to a side.
    pub fn saws(&self) -> f32 {
        if self.under == 0 {
            return 0.0;
        }
        let aside = self.off.abs() * (self.dist / self.start).min(1.0) - f32::from(self.ice.wide) * 0.5;
        (aside / 2.0).clamp(0.0, 1.0) * ((self.ten - 0.3) / 0.5).clamp(0.0, 1.0)
    }
    /// The opening it makes for when it wants out, as a place aside: its own hole, or another one, if that is nearer or
    /// it has set its mind on it.
    pub(super) fn way_up(&self) -> f32 {
        let there = f32::from(self.ice.other) / (self.dist / self.start).clamp(0.05, 1.0);
        if self.ice.other == 0 || there.abs() > ROAM {
            return 0.0;
        }
        // The same answer from the moment it shows that it will leap until it is down again.
        let leap = i32::from(self.n) + i32::from(self.mood != Mood::Jump);
        let wants = roll(self.seed, leap * 16 + 8) < OTHER;
        if wants || (self.off - there).abs() < self.off.abs() { there } else { 0.0 }
    }
    /// What another hole near by adds to its wish to leap.
    pub(super) fn tempted(&self) -> f32 {
        if self.under > 0 && self.ice.other != 0 { TEMPTS } else { 0.0 }
    }
    /// What the ice does in a step: the rim wears the line, and a fish too big for its hole stays below it.
    pub(super) fn under_ice(&mut self) {
        self.ice.told |= self.ice.stuck;
        self.ice.fray = (self.ice.fray + self.saws() * WEAR * DT).min(1.0);
        if !self.snags() {
            self.ice.stuck = false;
            return;
        }
        self.dist = self.dist.max(SNAG);
        self.ice.stuck = self.dist <= if self.ice.stuck { AWAY } else { SNAG };
    }
}

impl Game {
    // ---- the float on the ice ------------------------------------------------------------------------------------

    /// A float comes down on ice from above and skids along on top. False on anything else.
    pub(super) fn skids(&mut self, line: &mut Line) -> bool {
        let (x, y) = (line.bobber.x.floor() as i32, line.bobber.y.floor() as i32);
        let t = self.world.get(x, y);
        if !is_ice(t) || self.world.solid(x, y - 1) || line.vel.y <= 0.0 {
            return false;
        }
        line.bobber.y = y as f32;
        line.vel = vec2(line.vel.x * SKID, 0.0);
        self.ext.nature.flight = 0.0;
        self.fx.push(Fx::Strike { at: line.bobber, tile: t, flow: 0, mine: false });
        true
    }
    /// A float that lies on closed ice. Nothing bites through a lid, and once it has come to rest that is said.
    pub(super) fn lie_on(&mut self, mut line: Line) {
        if !slide(&self.world, &mut line) {
            // Over the edge of a hole, and down.
            line.vel = vec2(line.vel.x * 0.25, 1.5);
            self.ext.nature.flight = 0.0;
        } else if line.vel.x == 0.0 && std::mem::replace(&mut self.ext.nature.flight, 1.0) == 0.0 {
            self.say(line.bobber - vec2(0.0, 0.8), "The ice is closed. Make a hole first.", FROST);
        }
        self.ext.nature.line = Some(line);
    }
    /// The hole has skinned over with the float in it: nothing bites until somebody opens it again.
    pub(super) fn frozen_in(&mut self, line: &Line) -> bool {
        let fast = fast(&self.world, line).is_some();
        let told = std::mem::replace(&mut self.ext.nature.flight, f32::from(u8::from(fast)));
        if fast && told == 0.0 {
            self.say(line.bobber - vec2(0.0, 1.0), "The hole froze over. Click to break it.", FROST);
        }
        fast
    }
    /// A click with the float fast in a skin breaks the skin of the whole hole, and the line stays in. Ice that has
    /// grown any thicker only gives the line back.
    pub(super) fn breaks_skin(&mut self, line: &Line) -> bool {
        let Some((x, y)) = fast(&self.world, line).filter(|_| self.ext.nature.floating) else { return false };
        let skin = |x: i32| self.world.get(x, y) == tile::THIN_ICE;
        if !skin(x) {
            self.ext.nature.line = None;
            self.say(line.bobber - vec2(0.0, 1.0), "Frozen fast. Cut the hole open.", FROST);
            return true;
        }
        let mut open = vec![x];
        for s in [-1, 1] {
            let side = (1..=HOLE_WIDE).map(|d| x + s * d);
            open.extend(side.take_while(|x| skin(*x) && self.hole_at(*x, y).is_some()));
        }
        for x in open {
            self.ice_gives(x, y);
        }
        self.player.swing = 1.0;
        if let Some(l) = &mut self.ext.nature.line {
            // They heard that, and need a moment.
            l.wait = l.wait.max(0.0) + 2.0;
        }
        true
    }

    // ---- who comes, and how they bite ----------------------------------------------------------------------------

    fn fish_hour(&self) -> Hour {
        if self.twilight() {
            Hour::Twilight
        } else if self.is_night() {
            Hour::Night
        } else {
            Hour::Day
        }
    }
    /// The fish that live under the ice of a column, by their row in fish.ron, and how much each is about right now.
    pub fn haunts(&self, x: i32) -> Vec<(u8, f32)> {
        let Some((s, _)) = self.world.shore(x) else { return vec![] };
        let (hour, out) = (self.fish_hour(), s.west.min(s.east));
        let small = school(x, self.world.now.t);
        let one = |(n, d): (usize, &super::fishing::FishDef)| {
            let h = d.ice.as_ref()?;
            let many = if small && h.bite == Bite::Tremble { 5.0 } else { 1.0 };
            Some((n as u8, h.fits(hour, s.deep, out) * many))
        };
        data().fish.iter().enumerate().filter_map(one).collect()
    }
    /// The next bite: when, and in a hole in the ice who. The cold makes them slow, and a good place at a good hour
    /// makes up for some of it, which is there for a patient person to find out.
    pub(super) fn next_bite(&mut self, line: &mut Line) {
        line.wait = self.bite_wait(line.bobber, line.lava);
        line.who = None;
        if line.lava || self.ice_hole(line.bobber).is_none() {
            return;
        }
        let mut all = self.haunts(cell(line.bobber).0);
        let best = all.iter().map(|k| k.1).fold(0.0, f32::max);
        line.wait *= if best > 2.0 { 0.5 } else { 1.9 - 0.8 * best.min(1.0) };
        let likes = self.bait().map(|b| b.fan);
        for (n, w) in &mut all {
            if likes == Some(data().fish[usize::from(*n)].id) {
                *w *= 2.5;
            }
        }
        let dice = self.ext.life.dice();
        // Now and then it is one of the fish of the summer, or something that never swam.
        if !dice.chance(0.2) {
            let w: Vec<f32> = all.iter().map(|k| k.1).collect();
            line.who = dice.weighted(&w).map(|i| all[i].0);
        }
    }
    /// Something has the bait. On open water one hears it, under the ice hardly.
    pub(super) fn bites(&mut self, line: &Line) {
        let (n, up) = match line.bite() {
            Bite::Tug => (6, 2.5),
            Bite::Tremble => (2, 0.8),
            Bite::Still => return,
        };
        if line.bite() == Bite::Tug {
            self.fx_at(Sfx::Nibble, line.bobber);
        }
        self.fx.push(Fx::Burst { at: line.bobber, color: [190, 220, 245], n, up });
    }

    // ---- too big for the hole ------------------------------------------------------------------------------------

    /// Is the right mouse button of this person for the ice, and not for letting go of the fish?
    pub(super) fn keeps_hold(&self) -> bool {
        self.ext.nature.line.and_then(|l| l.fight).is_some_and(|f| f.keeps_hold())
    }
    /// One tick of a fight from the side of the ice: how wide the hole is by now, and who makes it wider.
    pub(super) fn below_ice(&mut self, f: &mut Fight) {
        f.feel(&self.world);
        if f.ice.stuck && !std::mem::replace(&mut f.ice.told, true) {
            let at = f.hook - vec2(0.0, 2.4);
            self.say(at, "Too big for the hole! Right mouse to widen it", [255, 226, 150]);
            self.fx_at(Sfx::IceCrack, f.hook);
        }
        if !f.snagged() {
            return;
        }
        // Whoever was busy a moment ago may have a hand free now.
        if f.help == 0 && self.tick.is_multiple_of(CALLS) && !self.helper_comes() {
            self.call_haulers(true);
        }
        let own = if f.ice.chop { self.hews() } else { 0.0 };
        let pace = own + f32::from(f.help) * FRIEND;
        if pace > 0.0 && self.tick.is_multiple_of(BLOW) {
            self.hew(f.hook, pace * BLOW as f32 * DT);
        }
    }
    /// Is somebody on the way to stand behind the angler?
    fn helper_comes(&self) -> bool {
        let me = self.player.body.tile();
        let to = |k: &Kin| k.route.last().is_some_and(|p| (p.0 - me.0).abs() <= 2 && p.1 == me.1);
        self.kin.iter().any(|k| k.task == Task::Walk && !k.arrived() && to(k))
    }
    /// Columns of ice a second with the best thing in the pack, one hand on the rod. Boots will do.
    fn hews(&self) -> f32 {
        let one = |id: ItemId| match item_def(id).kind {
            ItemKind::Auger => 1.0 / DRILL,
            ItemKind::Pick { .. } => 0.35,
            ItemKind::Axe { .. } | ItemKind::Shovel { .. } | ItemKind::Blade { .. } => 0.22,
            _ => 0.0,
        };
        self.player.bag.0.iter().flatten().map(|s| one(s.id)).fold(0.1, f32::max)
    }
    /// Hews at the rim of a hole. `part` of a column goes, and when all of it has, the hole is one wider.
    fn hew(&mut self, hook: Vec2, part: f32) {
        let Some((x, y)) = self.rim(hook) else { return };
        let t = self.world.get(x, y);
        let hard = tile_def(t).hard;
        let d = self.world.damage.entry((x, y)).or_insert(0.0);
        *d += hard * part;
        let through = *d >= hard - 1e-4;
        self.fx.push(Fx::Strike { at: tile_center(x, y), tile: t, flow: 0, mine: false });
        if through {
            let rows = (0..4).take_while(|d| is_ice(self.world.get(x, y + d))).count() as i32;
            for y in (y..y + rows).rev() {
                self.world.set(x, y, tile::AIR);
            }
            self.fx.push(Fx::Break { at: tile_center(x, y), tile: t, flow: 0, mine: false });
            self.ice_opened(x, y);
        }
    }
    /// The column beside a hole that goes next. Nobody loses the ice they stand on.
    fn rim(&self, hook: Vec2) -> Option<P> {
        let (x, y) = cell(hook);
        let edge = |s: i32| (1..=HOLE_WIDE).map(|d| (x + s * d, y)).find(|p| self.world.solid(p.0, p.1));
        let free = |p: &P| {
            let on = |b: &Body| {
                (b.pos.x - p.0 as f32 - 0.5).abs() < 0.5 + b.w * 0.5 && (b.pos.y - p.1 as f32).abs() < 0.6
            };
            let guests = self.ext.guests.iter().any(|g| on(&g.player.body));
            is_ice(self.world.get(p.0, p.1))
                && !(on(&self.player.body) || guests || self.kin.iter().any(|k| on(&k.body)))
        };
        let next = [edge(-1), edge(1)].into_iter().flatten().filter(free);
        next.min_by_key(|p| (p.0 - x).abs())
    }

    // ---- thin ice ------------------------------------------------------------------------------------------------

    /// Ice cracks at `at`, worn by so much of what it takes. Whoever plays and stands there is told in words as well,
    /// while there is time to step back.
    pub(super) fn ice_tells(&mut self, at: Vec2, worn: f32) {
        let on = |b: &Body| (b.pos.x - at.x).abs() < 1.1 && (b.pos.y - at.y).abs() < 0.5;
        let who = on(&self.player.body) || self.ext.guests.iter().any(|g| on(&g.player.body));
        let last = self.ext.year.warned;
        if who && worn < 0.8 && last.is_none_or(|t| self.tick >= t + WARNS) {
            self.ext.year.warned = Some(self.tick);
            self.say(at - vec2(0.0, 2.6), "The ice cracks. Step back!", [255, 214, 150]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::item;
    use crate::sim::fishing::Turned;
    use crate::sim::game::DAY_SECS;
    use crate::sim::inv::Stack;
    use crate::sim::path;
    use crate::sim::player::Input;
    use crate::sim::waters::{Kind as Waters, Water};
    use crate::sim::worldgen::preview;

    /// The pond near home under the ice of midwinter, in the green woods (0) or the snow country (1), the player on its
    /// west bank with a rod, and nobody else about.
    fn frozen(country: u8) -> (Game, Water) {
        let near = |seed: u64| {
            let g = Game::new(seed);
            let h = g.world.hearth.0;
            let all = g.world.waters_near(h - 130, h + 130);
            let k = all.into_iter().find(|k| k.kind == Waters::Pond && k.deep > 3)?;
            Some((g, k))
        };
        let mut land = (1..99).filter(|s| preview(*s).climate == country);
        let (mut g, k) = land.find_map(near).expect("a deep pond near home");
        g.kin.clear();
        g.player.teleport(vec2((k.x - k.half - 2) as f32 + 0.5, k.level as f32 - 1.0));
        g.keep_world();
        g.set_date(21.3);
        g.ext.nature.weather.rain = 0.0;
        g.player.bag.0[0] = Some(Stack { id: item::ROD_SILVER, n: 1 });
        g.player.sel = 0;
        assert!(is_ice(g.world.get(k.x, k.level)), "the pond is open in midwinter");
        (g, k)
    }
    /// Cuts a hole right through the ice of a column.
    fn cut(g: &mut Game, k: &Water, x: i32) {
        for y in k.level..k.level + 4 {
            if is_ice(g.world.get(x, y)) {
                g.break_tile(x, y, 0, true);
            }
        }
    }
    fn click(aim: Vec2) -> Input {
        Input { aim, main: true, main_hit: true, ..Input::default() }
    }
    fn still(aim: Vec2) -> Input {
        Input { aim, ..Input::default() }
    }
    /// One tick, and what was said in it that holds these words.
    fn said(g: &mut Game, i: &Input, words: &str) -> usize {
        g.fx.clear();
        g.step(i);
        g.fx.iter().filter(|f| matches!(f, Fx::Say { text, .. } if text.contains(words))).count()
    }
    /// The player's float in a hole at column `x`.
    fn in_hole(g: &mut Game, k: &Water, x: i32) -> Line {
        cut(g, k, x);
        let aim = vec2(x as f32 + 0.5, k.level as f32 + 0.5);
        g.step(&click(aim));
        (0..60).for_each(|_| g.step(&still(aim)));
        assert!(g.ext.nature.floating, "the float missed the hole");
        g.ext.nature.line.expect("a line")
    }

    #[test]
    fn a_cast_on_closed_ice_slides_and_catches_nothing() {
        let (mut g, k) = frozen(0);
        let aim = vec2((k.x - k.half + 3) as f32 + 0.5, k.level as f32);
        let mut told = said(&mut g, &click(aim), "closed");
        let mut first = None;
        for _ in 0..60 * 30 {
            told += said(&mut g, &still(aim), "closed");
            let l = g.ext.nature.line.expect("it lies there");
            assert!(!g.ext.nature.floating && l.who.is_none());
            if l.vel.y == 0.0 {
                assert_eq!(l.bobber.y, k.level as f32, "on top of the ice and not in it");
                first.get_or_insert(l.bobber.x);
            }
        }
        let l = g.ext.nature.line.expect("a line");
        let slid = l.bobber.x - first.expect("it came down");
        assert!((0.8..7.0).contains(&slid), "it slid {slid} tiles");
        assert_eq!((told, l.vel, g.ext.nature.fished), (1, Vec2::ZERO, 0));
        // A hole made under it takes it in, and so does one in its way.
        cut(&mut g, &k, l.bobber.x.floor() as i32);
        (0..40).for_each(|_| g.step(&still(aim)));
        assert!(g.ext.nature.floating, "it stayed on nothing");
        g.ext.nature.line = None;
        cut(&mut g, &k, k.x - k.half + 5);
        g.step(&click(aim));
        (0..90).for_each(|_| g.step(&still(aim)));
        let x = g.ext.nature.line.expect("a line").bobber.x.floor() as i32;
        assert!(g.ext.nature.floating && x == k.x - k.half + 5, "it slid over the hole to {x}");
    }

    /// The same rules for somebody who plays along, and their screen slides the float by itself.
    #[test]
    fn a_guests_line_goes_through_the_hole_as_well() {
        let (mut g, k) = frozen(0);
        let i = g.add_guest(9);
        let mine = g.player.clone();
        g.ext.guests[i].player = mine;
        let (shut, hole) = (k.x - k.half + 3, k.x - k.half + 6);
        cut(&mut g, &k, hole);
        for (x, floats) in [(shut - 2, false), (hole, true)] {
            let aim = vec2(x as f32 + 0.5, k.level as f32);
            g.ext.guests[i].line = None;
            g.step_with(&Input::default(), &[click(aim)]);
            let mut n = 0;
            while g.ext.guests[i].line.is_some_and(|l| l.vel != Vec2::ZERO) && n < 600 {
                g.step_with(&Input::default(), &[still(aim)]);
                let l = g.ext.guests[i].line.expect("a line");
                if !floats && l.vel.y == 0.0 && l.vel.x != 0.0 {
                    let (mut here, was) = (l, g.world.solid(l.bobber.x.floor() as i32, k.level));
                    assert!(was && slide(&g.world, &mut here), "a screen would drop it");
                }
                n += 1;
            }
            let guest = &g.ext.guests[i];
            assert_eq!(guest.floating, floats, "cast at {x}: {:?}", guest.line);
        }
    }

    #[test]
    fn every_winter_fish_has_an_hour_and_a_place_of_its_own() {
        let winter: Vec<_> = data().fish.iter().filter(|d| d.ice.is_some()).collect();
        assert!(winter.len() >= 3);
        // Whoever comes at the right hour to the right place meets it far more often than anywhere else.
        for d in &winter {
            let h = d.ice.as_ref().expect("a haunt");
            let good = h.fits(h.hour, h.deep.0, h.out.0);
            for hour in [Hour::Day, Hour::Twilight, Hour::Night] {
                for (deep, out) in [(1, 0), (3, 3), (6, 5), (6, 12)] {
                    let there = h.fits(hour, deep, out);
                    assert!(there <= good && there > 0.0);
                    assert!(hour == h.hour || there < good * 0.31, "{:?} by {hour:?}", h.bite);
                }
            }
        }
        // And it shows in a pond: the small ones along the bank by day, the burbot in the middle at night.
        let (mut g, k) = frozen(0);
        let most = |g: &Game, x: i32| {
            let all = g.haunts(x).into_iter();
            all.max_by(|a, b| a.1.total_cmp(&b.1)).map(|h| data().fish[usize::from(h.0)].id)
        };
        g.time = 0.35;
        assert_eq!(most(&g, k.x - k.half + 2), Some(item::SMELT));
        g.time = g.night_start() + 0.12;
        let deep = (k.x - 2..=k.x + 2).max_by_key(|x| k.depth(*x)).expect("a middle");
        assert_eq!(most(&g, deep), Some(item::BURBOT));
    }

    /// A quiet bite moves the float less and lasts longer, and whoever strikes in that time has the fish that showed.
    #[test]
    fn quiet_bites_can_be_read_and_struck() {
        let mut all = vec![];
        for (n, d) in data().fish.iter().enumerate().filter(|f| f.1.ice.is_some()) {
            let (mut g, k) = frozen(0);
            let l = in_hole(&mut g, &k, k.x - 3);
            let at = still(l.bobber);
            g.ext.nature.line = Some(Line { who: Some(n as u8), wait: 0.01, ..l });
            let mut ys = vec![];
            let bite = d.ice.as_ref().expect("a haunt").bite;
            for _ in 0..(bite.window() * 60.0) as i32 - 6 {
                g.step(&at);
                ys.push(g.ext.nature.line.expect("a line").bobber.y);
            }
            assert!(g.ext.nature.line.is_some_and(|l| l.wait < 0.0), "{bite:?} was over early");
            let span = |v: &[f32]| {
                v.iter().fold(f32::MIN, |a, b| a.max(*b)) - v.iter().fold(f32::MAX, |a, b| a.min(*b))
            };
            all.push((bite, span(&ys[2..]), ys[ys.len() / 2]));
            let had = g.player.bag.count(d.id);
            g.step(&click(l.bobber));
            let on = g.ext.nature.line.and_then(|l| l.fight).map(|f| f.def().id);
            // A small one is in the pack when it has come out of the air.
            let mut n = 0;
            while on.is_none() && g.player.bag.count(d.id) == had {
                g.step(&at);
                n += 1;
                assert!(n < 60 * 8, "{bite:?}: struck in time and lost it");
            }
            assert!(on.is_none_or(|id| id == d.id), "{bite:?}: something else was on the hook");
        }
        let of = |b: Bite| *all.iter().find(|a| a.0 == b).expect("such a bite");
        assert!(of(Bite::Still).1 < 0.03, "it lies too still: {all:?}");
        assert!((0.08..0.2).contains(&of(Bite::Tremble).1), "{all:?}");
        assert!(of(Bite::Tug).2 > of(Bite::Tremble).2 + 0.2, "a tug pulls it down: {all:?}");
        assert!(Bite::Still.window() > Bite::Tremble.window() && Bite::Tremble.window() > Bite::Tug.window());
    }

    /// The hole closes around a float that waits. Nothing bites until a click breaks the skin, and the line stays in.
    #[test]
    fn a_hole_skins_over_while_one_waits() {
        let (mut g, k) = frozen(1);
        let x = k.x - 3;
        let l = in_hole(&mut g, &k, x);
        let secs = g.opening(x, k.level).expect("a hole").closes.expect("a line does not keep it open");
        assert!((20.0..400.0).contains(&secs), "{secs}");
        g.ext.nature.line = Some(Line { wait: 5000.0, ..l });
        // Most of that time has gone by already.
        let hole = g.ext.year.holes.iter_mut().find(|h| h.x == x).expect("it is remembered");
        hole.since -= secs * 0.9 / DAY_SECS;
        let (aim, mut told, mut n) = (still(l.bobber), 0, 0.0);
        while !is_ice(g.world.get(x, k.level)) {
            told += said(&mut g, &aim, "froze over");
            n += DT;
            assert!(n < 120.0, "still open after {n} s, {secs} s in all");
        }
        // Fast in the ice: the bite does not come nearer, and that is said once.
        let wait = g.ext.nature.line.expect("a line").wait;
        for _ in 0..60 * 5 {
            told += said(&mut g, &aim, "froze over");
        }
        assert_eq!((g.ext.nature.line.expect("a line").wait, told), (wait, 1));
        g.step(&click(l.bobber));
        (0..30).for_each(|_| g.step(&aim));
        assert!(!is_ice(g.world.get(x, k.level)) && g.ext.nature.floating, "the click broke nothing");
        assert!(g.ext.nature.line.expect("the line stayed in").wait > wait, "and they heard it");
        // Once it is thick no click helps.
        g.world.put(x, k.level, tile::LAKE_ICE);
        g.step(&click(l.bobber));
        assert!(g.ext.nature.line.is_none() && is_ice(g.world.get(x, k.level)));
    }

    /// Something big on the line below a hole, tired and nearly up.
    fn hooked(g: &mut Game, k: &Water, giant: bool) -> (Vec2, u32) {
        let l = in_hole(g, k, k.x - 3);
        let n = data().fish.iter().position(|d| d.id == item::RIME_PIKE).expect("a pike");
        let d = &data().fish[n];
        let kg = if giant { d.giant * 1.1 } else { d.big * 1.2 };
        let mut f = Fight::new(n, kg, 6.0, l.bobber, 5);
        g.lay_lid(&mut f);
        assert!(f.under > 0);
        (f.sta, f.dist, f.mood, f.left) = (0.1, 1.4, Mood::Rest, 2.0);
        g.ext.nature.line = Some(Line { fight: Some(f), ..l });
        (l.bobber, g.ext.nature.fished)
    }
    /// Holds a fish the way someone does who watches the line.
    fn hold(g: &Game, aim: Vec2) -> Input {
        let f = g.ext.nature.line.and_then(|l| l.fight).unwrap_or_default();
        let x = if f.mood == Mood::Run { -f32::from(f.side) } else { 0.0 };
        Input { aim, x, main: f.ten < 0.62 && f.mood != Mood::Jump, ..Input::default() }
    }

    /// Takes chance out of it: the line does not wear and the fish stays tired. Returns how many friends help.
    fn keep(g: &mut Game) -> u8 {
        let Some(f) = g.ext.nature.line.as_mut().and_then(|l| l.fight.as_mut()) else { return 0 };
        (f.ice.fray, f.sta) = (0.0, f.sta.min(0.3));
        f.help
    }
    /// Plays on until the fish is in the pack, and returns how many friends helped. Once out of the water it may fly for a
    /// while.
    fn land_it(g: &mut Game, had: u32, at: Vec2, hew: bool) -> u8 {
        let (mut n, mut gone, mut help) = (0, 0, 0);
        while g.ext.nature.fished == had {
            // The button goes down again and again, whether the fish hangs there just now or not.
            let i = Input { alt: hew, alt_hit: hew && n % 20 == 0, ..hold(g, at) };
            g.step(&i);
            help = help.max(keep(g));
            n += 1;
            gone = if g.ext.nature.line.is_some() { 0 } else { gone + 1 };
            assert!(gone < 60 * 8, "the line went and nothing came of it");
            assert!(n < 60 * 60, "still below the ice after a minute");
        }
        help
    }

    #[test]
    fn a_big_one_does_not_fit_through_a_small_hole() {
        for (giant, tool) in [(false, None), (false, Some(item::PICK_COPPER)), (true, Some(item::ICE_AUGER))]
        {
            let (mut g, k) = frozen(0);
            let (at, had) = hooked(&mut g, &k, giant);
            let wide = |g: &Game| g.opening(k.x - 3, k.level).map_or(0, |o| o.wide);
            let (mut told, mut stuck) = (0, 0);
            for _ in 0..60 * 12 {
                let i = hold(&g, at);
                told += said(&mut g, &i, "Too big");
                stuck += u32::from(g.keeps_hold());
                keep(&mut g);
            }
            assert_eq!((told, wide(&g), g.ext.nature.fished), (1, 1, had), "giant {giant}: it came through");
            assert!(stuck > 60 * 4, "nobody knew for {stuck} ticks");
            // The free hand makes the hole wider, and out it comes.
            g.player.bag.0[1] = tool.map(|id| Stack { id, n: 1 });
            land_it(&mut g, had, at, true);
            assert_eq!(wide(&g), if giant { 3 } else { 2 });
            assert!(g.player.dead <= 0.0 && !g.player.body.wet, "the angler lost the ice under their feet");
        }
    }

    /// A friend who has nothing to do comes and hews at the rim, while the angler only holds the fish.
    #[test]
    fn a_friend_widens_the_hole() {
        let (mut g, k) = frozen(0);
        g.time = 0.35;
        let (at, had) = hooked(&mut g, &k, false);
        g.spawn_kin(g.player.body.pos - vec2(4.0, 0.0));
        let kin = &mut g.kin[0];
        (kin.food, kin.rest, kin.spirits) = (95.0, 95.0, 90.0);
        kin.reset_task();
        kin.wait = 900.0;
        let help = land_it(&mut g, had, at, false);
        assert!(help == 1 && g.opening(k.x - 3, k.level).is_some_and(|o| o.wide == 2));
        assert!(!g.kin[0].body.wet, "the helper went in");
    }

    /// Plays a fish under a hole so many columns wide and says how it ended, how worn the line was, and how near to
    /// another hole it leapt.
    fn play(seed: u32, wide: u8, other: i8, reads: bool) -> (Turned, f32, f32) {
        let n = data().fish.iter().position(|d| d.id == item::RIME_PIKE).expect("a pike");
        let mut f = Fight::new(n, data().fish[n].big * 1.2, 7.0, vec2(0.5, 0.0), seed);
        (f.lid, f.under, f.bank) = (true, 2, -1);
        (f.ice.wide, f.ice.other) = (wide, other);
        let mut near = f32::MAX;
        for t in 0..60 * 150 {
            let out = f.step(1.5);
            if f.mood == Mood::Jump && f.left < 0.5 {
                near = near.min((f.off * (f.dist / f.start).min(1.0) - f32::from(other)).abs());
            }
            if let Some(o) =
                out.filter(|o| matches!(o, Turned::Landed | Turned::Snapped | Turned::Slipped | Turned::Left))
            {
                return (o, f.ice.fray, near);
            }
            let wiggle = if t / 12 % 2 == 0 { 1 } else { -1 };
            (f.reel, f.lean) = match f.mood {
                _ if !reads => (f.ten < 0.85, 0),
                Mood::Jump => (false, 0),
                Mood::Run => (f.ten < 0.6, -f.side),
                Mood::Sulk => (f.ten < 0.7, wiggle),
                _ => (f.ten < 0.7 * f.holds(), 0),
            };
        }
        (Turned::Left, f.ice.fray, near)
    }
    #[test]
    fn the_rim_wears_the_line_and_care_saves_it() {
        let run = |wide: u8, reads: bool| -> (usize, f32) {
            let all: Vec<_> = (0..80).map(|s| play(s * 7 + 1, wide, 0, reads)).collect();
            (
                all.iter().filter(|a| a.0 == Turned::Landed).count(),
                all.iter().map(|a| a.1).sum::<f32>() / all.len() as f32,
            )
        };
        let (good, bad, wider) = (run(2, true), run(2, false), run(4, false));
        println!("landed and worn, with care {good:?}, without {bad:?}, without in a wide hole {wider:?}");
        assert!(good.0 >= 70, "too hard for someone who reads it: {good:?}");
        assert!(bad.0 * 2 < good.0 && bad.1 > good.1 * 2.0, "the rim is no matter: {good:?} {bad:?}");
        assert!(wider.0 > bad.0 + 10, "a wider hole is no help: {bad:?} {wider:?}");
        // In open water there is no rim.
        let mut f = Fight::new(0, 3.0, 6.0, vec2(0.5, 0.0), 3);
        (f.off, f.ten) = (4.0, 0.9);
        assert_eq!((f.saws(), f.holds(), f.snags()), (0.0, 1.0, false));
    }

    #[test]
    fn it_may_come_up_in_another_hole() {
        let near = |other: i8| (0..120).filter(|s| play(s * 3 + 2, 2, other, true).2 < 0.4).count();
        let (four, none) = (near(4), near(0));
        println!(
            "{four} of 120 leapt out of a hole four tiles off, {none} out of their own where there is no other"
        );
        assert!((18..90).contains(&four), "{four}");
        assert!(none > 0, "and out of their own where there is no other");
        // The hole on the side it is on is found on the ground.
        let (mut g, k) = frozen(0);
        let (_, _) = hooked(&mut g, &k, false);
        cut(&mut g, &k, k.x + 1);
        let mut f = g.ext.nature.line.and_then(|l| l.fight).expect("a fight");
        for (off, other) in [(2.0, 4), (-2.0, 4)] {
            f.off = off;
            f.feel(&g.world);
            assert_eq!((f.ice.wide, f.ice.other), (1, other));
        }
    }

    /// The Kin do not cast on closed ice, and a hole in reach of the bank is all they need.
    #[test]
    fn kin_cast_through_a_hole_and_not_on_the_ice() {
        let (mut g, k) = frozen(0);
        let casts = |g: &Game| {
            (k.x - k.half - 4..=k.x - k.half).any(|x| {
                let rows = (-3..=3).map(|d| g.world.surface_at(x) + d);
                let mut dry = rows.filter(|y| path::open(&g.world, x, *y) && path::spot(&g.world, x, *y));
                dry.any(|y| g.casts((x, y), 1))
            })
        };
        assert!(!casts(&g), "they fish on closed ice");
        cut(&mut g, &k, k.x - k.half + 2);
        assert!(casts(&g), "they do not see the hole");
    }
}
