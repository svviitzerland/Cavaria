//! A passing on screen (sim/passing.rs keeps the clock). They lie on their back with their hands
//! folded, their lantern beside them. A white soul comes up out of them, and it is still them,
//! hat and all. It looks at those who are there, goes to whoever it was fond of, and comes apart
//! into what its land is made of: petals, snow, sparks, drifting seeds. Where they come down
//! something opens, and some of it stays. The lantern goes out last.
//!
//! All of it is worked out from the clock and their seed, so every screen shows the same.
use super::acts::{Cue, More};
use super::anim::Face;
use super::arrive::{Pose, STAND, arc, smooth};
use super::atlas::Atlas;
use super::camera::PX;
use super::canvas::mix;
use super::flora::turf::{Sprout, paints};
use super::fx::Effects;
use super::light::Lamp;
use super::renderer::Look;
use super::rest::{BED, HEAD_AT, Lying, REACH, RIM, Sheet, Spirit};
use super::scene::{Frame, dark_at};
use crate::sim::body::DT;
use crate::sim::db::{ItemId, TileId, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::kin::{Kin, Trait};
use crate::sim::passing::{Ground, Times, Way, ground_at, grounds, sunk, times, wild};
use crate::sim::rng::hash2;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The middle of a soul over its floor when it stands before somebody, and its belt under that, in
/// pixels.
const MID: f32 = 7.2;
const HIP: f32 = 2.6;
/// From there up to the top of the hat, and down to where its train ends.
const HEAD: f32 = 17.0;
const TRAIN: f32 = 18.0;
/// Where its middle is while it still lies in the body, seen from the middle of that.
const IN_THEM: Vec2 = vec2(HEAD_AT + 8.0, -6.0);
/// Hands folded, back and front.
const FOLD: [f32; 2] = [-0.95, -0.8];
/// How long the small flowers may go on after the rest, in seconds.
const AFTER: f32 = 13.0;

/// How a soul says goodbye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Last {
    Wave,
    Bow,
    Hat,
    Turn,
    Still,
}

/// A bit of light on its way down, and when it comes to rest.
struct Mote {
    from: Vec2,
    to: Vec2,
    start: f32,
    len: f32,
    /// How far it goes up first, in pixels.
    hop: f32,
    turn: f32,
    color: [u8; 3],
    big: bool,
}
/// Where something will open, if there is soil, and what.
struct Bud {
    at: Vec2,
    soil: bool,
    art: &'static [String],
    stem: usize,
}
/// Something small that opens where a mote came down, and closes again.
struct Open {
    at: Vec2,
    art: &'static [String],
    /// How many times more its lowest row stands under it.
    stem: usize,
    from: f32,
    till: f32,
    flip: bool,
}

/// What the place has to do with it, found out once.
struct Place {
    ground: &'static Ground,
    /// Which way they look (the head lies the other way), how far along they come to lie, how
    /// high (a bed), and how far they sink to the floor.
    dir: f32,
    along: f32,
    bed: f32,
    drop: f32,
    wet: bool,
    /// Out in the wind.
    open: bool,
    /// The lantern, seen from where they lie.
    lantern: Vec2,
    /// How far the middle of the soul rises over the floor, where it goes to from there, and how
    /// much further up it can go at the end.
    rise: f32,
    to: Option<Vec2>,
    up: f32,
    /// The side somebody is on, to be looked at.
    eyes: f32,
    motes: Vec<Mote>,
    opens: Vec<Open>,
    /// When the first light reaches each thing that will stay.
    reached: Vec<f32>,
}

/// One passing being shown.
pub struct Rite {
    pub who: Kin,
    pub t: f32,
    pub times: Times,
    pub seed: u32,
    visit: Option<Vec2>,
    grow: Vec<((i32, i32), TileId)>,
    /// Where they died, in tiles.
    pub at: Vec2,
    last: Last,
    /// Taken in bed or where they sat, not struck down on their face.
    quiet: bool,
    /// Their build.
    more: More,
    place: Option<Place>,
    /// This screen's own person, who wakes at home: the light goes there and nothing ends.
    pub home: Option<f32>,
    /// How many pixels further up the soul goes than the place has it. For a film.
    pub climb: f32,
    /// How many pixels above the floor they lie, where the snow is deep. For a film.
    pub lift: f32,
}

/// A soul at one moment.
struct Soul {
    /// Its middle, in pixels.
    mid: Vec2,
    pose: Pose,
    face: f32,
    look: Face,
    /// The hat, lifted off the head.
    hat: Vec2,
    /// How clearly it is there, and how far it has come apart.
    solid: f32,
    apart: f32,
}

/// Free height over a spot on the floor, in pixels.
fn headroom(w: &World, c: Vec2) -> f32 {
    let y = (c.y / PX - 0.1).floor() as i32;
    let free = |n: &i32| [-6.0, 6.0].iter().all(|d| !w.solid(((c.x + d) / PX).floor() as i32, y - n));
    (0..5).take_while(free).count() as f32 * PX
}
/// The top of the ground at column `x` near row `y`, in pixels, and whether things grow there by
/// themselves. Over water it is the water.
fn ground_line(w: &World, x: f32, y: i32) -> Option<(f32, bool)> {
    let gx = (x / PX).floor() as i32;
    if sunk(w, gx, y) {
        let top = (0..14).map(|d| y - d).find(|gy| w.liquid(gx, gy - 1).0 == 0)?;
        let level = f32::from(w.liquid(gx, top).0) / 127.0;
        return (!w.solid(gx, top - 1)).then_some(((top as f32 + 1.0 - level) * PX, true));
    }
    let row = (-4..=6).map(|d| y + d).find(|gy| w.solid(gx, gy + 1) && !w.solid(gx, *gy))?;
    Some(((row + 1) as f32 * PX, wild(w, gx, row + 1) && w.liquid(gx, row).0 == 0))
}

impl Rite {
    pub fn new(
        who: &Kin,
        garb: Option<ItemId>,
        seed: u32,
        quiet: bool,
        visit: Option<Vec2>,
        grow: &[((i32, i32), TileId)],
    ) -> Rite {
        let mut k = who.clone();
        k.gear.garb = k.gear.garb.or(garb);
        k.reset_task();
        (k.downed, k.hurt, k.muted, k.swing) = (0.0, 0.0, 0.0, 0.0);
        k.climbing = false;
        k.body.vel = Vec2::ZERO;
        k.body.was = k.body.pos;
        if !quiet {
            // Whoever fell lay on their face, and is turned over where they are.
            k.facing = -k.facing;
        }
        let last = match () {
            () if quiet => Last::Still,
            () if k.has(Trait::Booming) || k.has(Trait::Explorer) => Last::Wave,
            () if k.has(Trait::Brave) || k.has(Trait::Strong) => Last::Bow,
            () if k.has(Trait::Cheerful) || k.has(Trait::Clumsy) => Last::Hat,
            () => [Last::Wave, Last::Bow, Last::Hat, Last::Turn][hash2(seed as i32, 91) as usize % 4],
        };
        Rite {
            at: k.body.pos,
            who: k,
            quiet,
            t: 0.0,
            times: times(seed, quiet, visit.is_some()),
            seed,
            visit,
            grow: grow.to_vec(),
            last,
            more: More::default(),
            place: None,
            home: None,
            climb: 0.0,
            lift: 0.0,
        }
    }
    fn roll(&self, n: i32, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (hash2(self.seed as i32, n) % 1000) as f32 / 1000.0
    }

    /// Looks round: where the floor is, how much room there is, and what grows here. `near` is
    /// where the nearest of the living stands.
    fn settle(&mut self, g: &Game, near: Option<f32>) {
        let w = &g.world;
        let (x, y) = self.who.body.tile();
        let holds = |x: i32, y: i32| w.solid(x, y) || w.get(x, y) == tile::PLATFORM;
        let below = (0..14).find(|d| holds(x, y + d + 1)).unwrap_or(0);
        let own = self.home.is_some();
        let drop = if own { 0.0 } else { (((y + below + 1) as f32 - self.at.y) * PX).max(0.0) };
        let y = y + if own { 0 } else { below };
        let bed = w.get(x, y) == tile::BED;
        let mut floor = self.at * PX + vec2(0.0, drop);
        // Level ground from the hat to the boots, not further off than they could roll.
        let free = |gx: i32| holds(gx, y + 1) && !w.solid(gx, y);
        let rough = |along: f32, dir: f32| {
            let at = |d: f32| ((floor.x + along + d * dir) / PX).floor() as i32;
            let steps = (-12..=13).step_by(5).filter(|d| !free(at(*d as f32))).count() * 3;
            steps + usize::from(!free(at(-19.0)))
        };
        let looks = f32::from(self.who.facing);
        let ways =
            [0.0, 4.0, -4.0, 8.0, -8.0, 12.0, -12.0].into_iter().flat_map(|a| [(a, looks), (a, -looks)]);
        let (along, dir) = match (bed, own) {
            (true, _) => (0.0, 1.0),
            (_, true) => (0.0, looks),
            _ => ways.min_by_key(|(a, d)| rough(*a, *d)).unwrap_or((0.0, looks)),
        };
        floor.x += along;
        // At their feet, or wherever there is ground for it.
        let beside = [REACH.1 + 7.0, REACH.0 - 6.0, REACH.1 + 3.0];
        let beside = if bed { [23.0, -34.0, 20.0] } else { beside.map(|d| d * dir) };
        let dx = beside.iter().find(|d| free(((floor.x + **d) / PX).floor() as i32)).copied();
        let dx = dx.unwrap_or(9.0 * dir);
        let bed = if bed { BED } else { 0.0 };
        let room = headroom(w, floor);
        let rise = (26.0 + bed * 0.6).min(room - HEAD).max(9.0);
        let eyes = near.map_or(-dir, |n| if n * PX >= floor.x { 1.0 } else { -1.0 });
        let mut leaves = (floor, rise);
        let to = self.visit.map(|v| {
            // Up to them on this side, about eye to eye.
            let c = v * PX;
            let side = if (c.x - floor.x).abs() > 10.0 { (floor.x - c.x).signum() } else { -eyes };
            let open = |s: f32| headroom(w, c + vec2(s * 15.0, 0.0)) > HEAD + MID;
            let side = if open(side) || !open(-side) { side } else { -side };
            let c = c + vec2(side * 15.0, 0.0);
            let high = (MID + 5.0).min(headroom(w, c) - HEAD).max(MID);
            leaves = (c, high);
            c - vec2(0.0, high)
        });
        let up = (headroom(w, leaves.0) - HEAD - leaves.1).clamp(0.0, self.roll(94, 14.0, 22.0));
        self.place = Some(Place {
            ground: ground_at(g, x, y),
            dir,
            along,
            bed,
            drop,
            wet: sunk(w, x, y),
            open: !sunk(w, x, y) && y <= w.surface_at(x) + 3,
            lantern: vec2(dx, 0.0),
            rise,
            to,
            up,
            eyes,
            motes: vec![],
            opens: vec![],
            reached: vec![],
        });
        if !own {
            self.sow(w, y);
        }
    }

    /// Where each bit of its light comes down, and what opens there.
    fn sow(&mut self, w: &World, y: i32) {
        let k = self.times;
        let Some(p) = &self.place else { return };
        let ground = p.ground;
        let body = self.at * PX + vec2(p.along, p.drop);
        let went = self.way(k.apart).map_or(body, |m| m.0);
        // In clumps of one kind, the tallest inside, and never two alike side by side.
        let mut opens: Vec<Bud> = vec![];
        let mut clumps: Vec<(f32, usize)> = vec![];
        for i in 0..24 {
            if opens.len() >= 13 {
                break;
            }
            // Thicker near the middle, and further out as it fills up.
            let r = self.roll(500 + i, -1.0, 1.0);
            let (c, y) = match self.visit {
                Some(v) if i % 2 == 1 => (went, (v.y - 0.1) as i32),
                _ => (body, y),
            };
            let x = c.x + r * r.abs().sqrt() * if i < 4 { 26.0 } else { 46.0 + 3.0 * i as f32 };
            let off = |o: &(f32, usize)| (o.0 - x).abs();
            let next = clumps.iter().min_by(|a, b| off(a).total_cmp(&off(b)));
            if next.is_some_and(|o| off(o) < self.roll(530 + i, 9.0, 15.0)) {
                continue;
            }
            let mut kind = hash2(self.seed as i32, 560 + i) as usize % ground.opens.len();
            if next.is_some_and(|o| o.1 == kind) {
                kind = (kind + 1) % ground.opens.len();
            }
            clumps.push((x, kind));
            let art = &ground.opens[kind];
            let tall = self.roll(590 + i, 2.0, 5.0);
            let (first, mut reach) = (hash2(self.seed as i32, 610 + i) as usize, [0.0; 2]);
            for j in 0..self.roll(620 + i, 1.0, 5.0) as i32 {
                let n = 700 + i * 8 + j;
                let side = (j % 2) as usize;
                if j > 0 {
                    // Each step another one, or they would stand like something planted.
                    reach[side] += art[0].len() as f32 - 1.0 + ((first + j as usize) % 3) as f32;
                }
                let x = (x + if side == 0 { reach[0] } else { -reach[1] }).round();
                let taken = self.grow.iter().any(|g| ((g.0.0 as f32 + 0.5) * PX - x).abs() < 9.0)
                    || opens.iter().any(|o| o.at.x == x);
                if let Some((top, soil)) = ground_line(w, x, y).filter(|_| !taken) {
                    // Out of the grass on a stalk. What lies on the water stays there.
                    let stalk = art.last().is_some_and(|r| r.chars().filter(|c| *c != '.').count() < 3);
                    let less = (f32::from(j.min(3) as u8) * 1.4 + self.roll(n + 200, 0.0, 1.0)) as usize;
                    let stem = if stalk { (tall as usize).saturating_sub(less) } else { 0 };
                    opens.push(Bud { at: vec2(x, top), soil, art, stem });
                }
            }
        }
        let mut motes = vec![];
        let mut fly = |n: i32, to: Vec2, lies: bool| {
            // Some of it comes from the body, which goes to light at the same time.
            let (start, from, hop) = if lies {
                let c =
                    body + vec2(self.roll(n + 1, -12.0, 12.0) * p.dir, self.roll(n + 2, -9.0, -2.0) - p.bed);
                (k.apart + self.roll(n, 0.1, 1.0) * (k.gone - k.apart), c, self.roll(n + 3, 14.0, 26.0))
            } else {
                // It comes loose where the soul has just come apart: from the hem upwards.
                let at = vec2(self.roll(n + 1, -5.0, 5.0), self.roll(n + 2, -15.0, 13.0));
                let when = ((TRAIN - at.y) / 24.0 * 0.8 + 0.5) / 1.9;
                let start = k.apart + when * (k.gone - k.apart);
                let mid = self.way(start.min(k.gone - 0.01)).map_or(went, |m| m.0);
                (start, mid + at, self.roll(n + 3, 3.0, 10.0))
            };
            let len = (k.end - start - self.roll(n + 4, 0.0, 0.3)).max(0.7);
            let colors = &ground.motes;
            motes.push(Mote {
                from,
                to,
                start,
                len,
                hop: hop.min(p.up + 8.0),
                turn: self.roll(n + 5, 0.0, TAU),
                color: colors[hash2(self.seed as i32, n + 6) as usize % colors.len()],
                big: n % 20 < 10,
            });
            start + len
        };
        let mut n = 1000;
        let mut next = || {
            n += 10;
            n
        };
        let mut reached = vec![];
        for ((gx, gy), _) in &self.grow {
            let mut first = f32::MAX;
            for _ in 0..3 {
                let n = next();
                let to = vec2((*gx as f32 + self.roll(n + 7, 0.15, 0.85)) * PX, (gy + 1) as f32 * PX - 1.0);
                let near = (to.x - body.x).abs() < (to.x - went.x).abs();
                first = first.min(fly(n, to, near));
            }
            reached.push(first.min(k.end - 0.5));
        }
        let mut beds = vec![];
        for (i, Bud { at, soil, art, stem }) in opens.into_iter().enumerate() {
            let n = next();
            let near = (at.x - body.x).abs() < (at.x - went.x).abs() || i % 4 == 0;
            let from = fly(n, at - vec2(0.0, 1.0), near);
            if i % 2 == 0 {
                fly(next(), at - vec2(self.roll(n + 8, -5.0, 5.0), 1.0), i % 3 == 0);
            }
            if soil {
                let till = k.end + self.roll(n + 9, 2.0, AFTER - 1.4);
                let flip = hash2(self.seed as i32, n + 8).is_multiple_of(2);
                beds.push(Open { at, art, stem, from, till, flip });
            }
        }
        if let Some(p) = &mut self.place {
            (p.motes, p.opens, p.reached) = (motes, beds, reached);
        }
    }

    /// How far the body has sunk to the floor by now, in pixels.
    fn sunk(&self) -> f32 {
        let Some(p) = &self.place else { return 0.0 };
        let long = (p.drop / 240.0).sqrt() * if p.wet { 4.0 } else { 1.0 };
        p.drop * (self.t / long.clamp(0.05, 0.9)).min(1.0).powi(2)
    }
    /// How brightly their lantern burns. It is the last thing to go.
    fn burns(&self) -> f32 {
        if self.place.as_ref().is_none_or(|p| p.wet) {
            return 1.0 - smooth(self.t / 0.3);
        }
        if let Some(way) = self.home {
            return if way == 0.0 { 1.0 } else { 1.0 - smooth((self.t - 0.7) / 0.3) };
        }
        let left = self.out() - self.t;
        let gutters =
            if left < 1.1 { 0.62 + 0.38 * (self.t * 27.0).sin() * (self.t * 11.0).cos() } else { 1.0 };
        smooth(left / 0.6) * gutters.clamp(0.25, 1.0)
    }
    /// When it goes out.
    fn out(&self) -> f32 {
        self.times.end + 0.45
    }
    /// How much of the body is still there. It goes to light together with the soul.
    pub fn whole(&self) -> f32 {
        if self.home.is_some() {
            return 1.0;
        }
        1.0 - smooth((self.t - self.times.apart - 0.1) / (self.times.gone - self.times.apart))
    }

    /// The middle of the body on the floor by now.
    fn body(&self) -> Vec2 {
        let along = self.place.as_ref().map_or(0.0, |p| p.along);
        let rolled = if self.quiet { 1.0 } else { smooth(self.t / 0.35) };
        self.at * PX + vec2(along * rolled, self.sunk() - self.lift)
    }
    /// How they lie: turned over, the hands come together, one more breath, and they turn pale.
    fn lies(&self) -> Lying {
        let (t, k) = (self.t, &self.times);
        let going = if self.home.is_some() { 0.0 } else { 1.0 };
        Lying {
            dir: self.place.as_ref().map_or(1.0, |p| p.dir),
            // Whoever wakes at home again has not folded them.
            hands: if self.home.is_some() { 0 } else { usize::from(t > 0.42) + usize::from(t > 0.68) },
            breath: (0.3..k.still - 0.1).contains(&t),
            pale: going * 0.5 * smooth((t - k.still) / 1.6),
            light: going * smooth((t - k.apart + 0.8) / 1.2),
            whole: self.whole(),
            high: self.place.as_ref().map_or(0.0, |p| p.bed),
            hat: if self.quiet { 1.0 } else { t / 0.4 },
            lamp: if self.home.is_some() { 1.0 } else { 1.0 - smooth((t - k.still + 0.3) / 0.3) },
            ..Default::default()
        }
    }

    /// Where the middle of the soul is at `t`, in pixels, and how far it is tipped back.
    fn way(&self, t: f32) -> Option<(Vec2, f32)> {
        let (p, k) = (self.place.as_ref()?, &self.times);
        let floor = self.at * PX + vec2(p.along, p.drop);
        let from = floor + vec2(IN_THEM.x * p.dir, IN_THEM.y - p.bed);
        let u = (t - k.leave) / (k.risen - k.leave);
        let up = smooth(u);
        let mut mid = from.lerp(floor - vec2(0.0, p.rise), up);
        let tilt = -FRAC_PI_2 * (1.0 - smooth((u - 0.12) / 0.76));
        if let Some(to) = p.to {
            let w = ((t - k.looked) / ((k.visited - k.looked) * 0.6)).clamp(0.0, 1.0);
            mid = mid.lerp(to, smooth(w)) - vec2(0.0, p.up.min(7.0) * (w * PI).sin());
        }
        let w = ((t - k.visited) / (k.gone - k.visited)).clamp(0.0, 1.0);
        mid.y -= (p.up + self.climb) * w * w;
        let sway = vec2((t * 1.3 + self.roll(93, 0.0, TAU)).sin() * 1.4, (t * 2.1).sin() * 1.1);
        Some((mid + sway * up, tilt))
    }

    /// The soul now. None before it leaves and after it has gone.
    fn soul(&self) -> Option<Soul> {
        let (p, k, t) = (self.place.as_ref()?, &self.times, self.t);
        if self.home.is_some() || t < k.leave || t >= k.gone {
            return None;
        }
        let (mid, tilt) = self.way(t)?;
        let u = (t - k.leave) / (k.risen - k.leave);
        let on = |at: f32, long: f32| smooth((t - at) / long);
        // It comes up by the chest: the head falls back and the arms hang to where they lay.
        let hang = -tilt * 0.85;
        let float = (t * 2.3).sin() * 0.06;
        let loose = [hang + 0.3 + float, hang - 0.34 - float];
        let mut pose = Pose {
            arms: FOLD.map_with(loose, smooth(u / 0.4)),
            nod: -0.42 * arc(u, 1.0),
            tilt,
            limbs: 1.0,
            ..STAND
        };
        let mut face = p.dir;
        // The still moment: down at themselves, then up at whoever is there.
        let turn = k.risen + (k.looked - k.risen) * if p.to.is_some() { 0.7 } else { 0.5 };
        pose.nod += 0.4 * (on(k.risen - 0.2, 0.3) - on(turn - 0.05, 0.25));
        if t > turn {
            face = p.eyes;
        }
        let mut look = if t < k.risen - 0.15 { Face::Shut } else { Face::Open };
        let mut wave = k.looked - 0.25;
        if let (Some(to), Some(v)) = (p.to, self.visit) {
            if t > k.looked {
                face = if v.x * PX >= to.x { 1.0 } else { -1.0 };
            }
            // Leaning into the way there, and then a hand on their shoulder.
            let there = k.looked + (k.visited - k.looked) * 0.5;
            pose.tilt += 0.26 * arc(t - k.looked, there + 0.2 - k.looked);
            let hand = on(there, 0.35) * (1.0 - on(k.visited - 0.1, 0.35));
            pose.arms[1] += (-1.5 - pose.arms[1]) * hand;
            pose.nod += 0.14 * hand;
            wave = k.visited + 0.05;
        }
        // And each in their own way, goodbye.
        let g = t - wave;
        let k1 = smooth(g / 0.3) * (1.0 - smooth((g - 1.15) / 0.3));
        let mut hat = Vec2::ZERO;
        match self.last {
            // With the far hand, clear of the face.
            Last::Wave => pose.arms[0] += (-2.2 + (t * 9.0).sin() * 0.32 - pose.arms[0]) * k1,
            Last::Bow => {
                pose.tilt += 0.36 * k1;
                pose.nod += 0.3 * k1;
                pose.arms[1] += (-0.95 - pose.arms[1]) * k1;
            }
            Last::Hat if g > 0.0 && k1 > 0.0 => {
                let lift = smooth((g - 0.2) / 0.3) * (1.0 - smooth((g - 0.95) / 0.3));
                pose.arms[0] += (-2.45 - 0.1 * lift - pose.arms[0]) * k1;
                pose.nod += 0.12 * lift;
                hat = vec2(1.5, -3.5) * lift;
            }
            Last::Turn if (0.15..0.75).contains(&g) => face = -face,
            Last::Hat | Last::Turn => {}
            Last::Still => {
                pose.arms = pose.arms.map_with([-0.85, -0.75], k1);
                pose.nod += 0.2 * k1;
            }
        }
        if g > 0.1 {
            look = Face::Grin;
        }
        let apart = ((t - k.apart) / (k.gone - k.apart)).clamp(0.0, 1.0);
        Some(Soul { mid, pose, face, look, hat, solid: on(k.leave, 0.55), apart })
    }

    /// What a soul has for legs: a train of light that narrows to nothing. It reaches down to where
    /// it came from while it rises, and trails after it from then on.
    fn train(&self, s: &Soul, hip: Vec2) -> Sheet {
        let mut sheet = Sheet::new(s.mid);
        let Some(p) = &self.place else { return sheet };
        let (t, k) = (self.t, &self.times);
        let u = (t - k.leave) / (k.risen - k.leave);
        let holds = 1.0 - smooth((u - 0.62) / 0.5);
        let was = self.way(t - 0.22).map_or(s.mid, |m| m.0);
        let lag = (was - s.mid).clamp_length_max(8.0) * smooth(u - 0.6);
        let sway = (t * 2.6 + self.seed as f32 % 6.0).sin() * 2.2;
        let hangs = hip + vec2(sway, TRAIN - 3.0) + lag;
        let from = self.at * PX + vec2(p.along + 1.5 * p.dir, p.drop - p.bed - 6.0);
        let down = Vec2::from_angle(s.face * s.pose.tilt).rotate(vec2(0.0, 1.0));
        // At the very first it lies along their legs.
        let end = hangs.lerp(from, holds).lerp(hip + down * (TRAIN - 3.0), 1.0 - smooth(u / 0.45));
        let bend = hip + down * hip.distance(end) * 0.55 + lag * 0.4 - vec2(sway * 0.5, 0.0);
        for j in 0..=40 {
            let k = j as f32 / 40.0;
            let c = hip.lerp(bend, k).lerp(bend.lerp(end, k), k);
            // Full like a coat at first, then less and less, and never quite still.
            let folds = (k * 8.0 - t * 2.8).sin() * k * (1.0 - k) * 2.2;
            let half = (3.9 * (1.0 - k).powf(0.8) + 1.1 * (k * TAU).sin().max(0.0) + folds).max(0.0) + 0.35;
            for y in (c.y - half).floor() as i32..=(c.y + half) as i32 {
                for x in (c.x - half).floor() as i32..=(c.x + half) as i32 {
                    let q = vec2(x as f32 + 0.5, y as f32 + 0.5);
                    if q.distance(c) <= half {
                        sheet.trails(q, k);
                    }
                }
            }
        }
        sheet
    }

    /// The brow of the soul in pixels, which way it looks, how far it is tipped over, and how clearly it is there.
    pub fn brow(&self) -> Option<(Vec2, f32, f32, f32)> {
        let s = self.soul()?;
        let turned = |v: Vec2, a: f32| Vec2::from_angle(a).rotate(v) * vec2(s.face, 1.0);
        let (tilt, bent) = (s.pose.tilt, s.pose.tilt + s.pose.nod);
        let neck = s.mid.round() + turned(vec2(0.0, HIP), tilt) + turned(vec2(0.6, -8.2), tilt);
        let there = s.solid * (1.0 - s.apart);
        Some((neck + turned(vec2(0.6, -6.4), bent), s.face, s.face * bent, there))
    }

    /// Where those who stand and watch are looking, in pixels.
    pub fn gaze(&self) -> Vec2 {
        if let Some(s) = self.soul() {
            return s.mid - vec2(0.0, 8.0);
        }
        let body = self.body() - vec2(0.0, 5.0);
        let gone = self.way(self.times.gone).filter(|_| self.t > self.times.gone);
        gone.map_or(body, |m| vec2(m.0.x, body.y))
    }

    /// The light of it: their lantern, the soul, and what begins to glow in the ground.
    pub fn lamps(&self) -> Vec<Lamp> {
        let lamp = |c: Vec2, l: [f32; 3], k: f32| {
            (k > 0.01).then(|| Lamp { x: c.x / PX, y: c.y / PX, color: l.map(|v| v * k) })
        };
        let Some(p) = &self.place else { return vec![] };
        let lies = self.body();
        let soul = self.soul().and_then(|s| {
            let l = p.ground.light.map(|v| f32::from(v) / 255.0);
            lamp(s.mid - vec2(0.0, 4.0), l, 0.26 * s.solid * (1.0 - 0.7 * s.apart))
        });
        let stays = self.stays().filter_map(|((x, y), t, k)| {
            let c = vec2(x as f32 + 0.5, y as f32 + 0.6) * PX;
            lamp(c, tile_def(t).light, if self.t < self.times.end { k } else { 0.0 })
        });
        let lantern = lamp(lies + p.lantern - vec2(0.0, 6.0), [0.8, 0.61, 0.37], self.burns());
        stays.chain(lantern).chain(soul).collect()
    }

    /// What takes root for good: where, what, and how much of it is out of the ground, 0 to 1.
    fn stays(&self) -> impl Iterator<Item = Sprout> {
        let reached = self.place.iter().flat_map(|p| &p.reached);
        self.grow
            .iter()
            .zip(reached)
            .map(|((spot, t), from)| (*spot, *t, smooth((self.t - from) / (self.times.end - from).max(0.1))))
    }
    /// The same while it comes up. From then on it is there as anywhere else.
    pub(super) fn sprouts(&self, w: &World) -> impl Iterator<Item = Sprout> {
        let over = self.t > self.times.end + 1.0;
        let bare = |(x, y): (i32, i32)| matches!(w.get(x, y), tile::AIR | tile::TALLGRASS);
        self.stays().filter(move |s| !over && s.2 > 0.0 && bare(s.0))
    }
}

/// Two numbers eased towards two others.
trait Eased {
    fn map_with(self, to: [f32; 2], k: f32) -> [f32; 2];
}
impl Eased for [f32; 2] {
    fn map_with(self, to: [f32; 2], k: f32) -> [f32; 2] {
        [self[0] + (to[0] - self[0]) * k, self[1] + (to[1] - self[1]) * k]
    }
}

impl Mote {
    /// Where it is `u` of its way down, and how it lies in the air, -1 to 1.
    fn at(&self, u: f32, way: Way) -> (Vec2, f32) {
        let d = self.to - self.from;
        let s = u * self.len;
        let up = self.hop * (1.0 - (1.0 - u * 2.6).clamp(0.0, 1.0).powi(2)) * (1.0 - u * u);
        let loose = 1.0 - smooth((u - 0.55) / 0.45);
        let (go, fall, rock) = match way {
            // Rocks from side to side and sinks a little with every turn.
            Way::Petal => (smooth(u), u * u * (1.7 - 0.7 * u), (s * 4.6 + self.turn).sin() * 5.0),
            Way::Flake => (u, u * (0.3 + 0.7 * u), (s * 1.9 + self.turn).sin() * 3.0),
            // Up first, and down in an arc.
            Way::Spark => (1.0 - (1.0 - u) * (1.0 - u), u * u, (s * 9.0 + self.turn).sin()),
            Way::Drift => (smooth(u), smooth(u) * u, (s * 2.7 + self.turn).sin() * 7.0),
        };
        let up = if way == Way::Spark { up * 1.8 } else { up };
        let bob = if way == Way::Drift { (s * 3.9 + self.turn * 2.0).cos() * 4.0 } else { 0.0 };
        let p = self.from + vec2(d.x * go + rock * loose, d.y * fall - up + bob * loose);
        (p, (s * 4.6 + self.turn).cos())
    }
}

impl Effects {
    pub(super) fn passing(&mut self, mut r: Rite) {
        if let Some(b) = self.life.build(r.who.id) {
            r.more = b;
        }
        self.life.cues.push((Cue::Breath, r.at, r.who.id));
        self.life.rites.retain(|o| o.who.id != r.who.id);
        self.life.rites.push(r);
    }

    /// Finds out about the place of those who have just begun.
    pub(super) fn settle_rites(&mut self, g: &Game) {
        for r in self.life.rites.iter_mut().filter(|r| r.place.is_none()) {
            let near = |f: &&super::anim::Fig| f.id != r.who.id && f.pos.distance(r.at) < 13.0;
            let far = |f: &super::anim::Fig| f.pos.distance(r.at);
            let near = self.figs.iter().filter(near).min_by(|a, b| far(a).total_cmp(&far(b)));
            r.settle(g, near.map(|f| f.pos.x));
        }
    }

    pub(super) fn rites_tick(&mut self) {
        let mut list = std::mem::take(&mut self.life.rites);
        for r in &mut list {
            let was = r.t;
            r.t += DT;
            let passed = |x: f32| was < x && r.t >= x && r.home.is_none();
            if passed(r.times.leave) {
                self.life.cues.push((Cue::Rise, r.at, r.seed));
            }
            if passed(r.times.apart) {
                self.life.cues.push((Cue::Motes, r.at, r.seed));
            }
        }
        list.retain(|r| r.home.is_some() || r.t < r.times.end + AFTER);
        self.life.rites = list;
    }

    /// This screen's own person, fallen: they lie where they fell until they wake.
    pub(super) fn watch_fall(&mut self, g: &Game) {
        let mine = self.life.rites.iter().any(|r| r.home.is_some());
        if g.player.dead <= 0.0 {
            if mine {
                self.life.rites.retain(|r| r.home.is_none());
            }
            return;
        }
        if let (false, Some(me)) = (mine, &g.ext.me) {
            let mut k = me.clone();
            k.body = g.player.body.clone();
            k.facing = g.player.facing;
            let mut r = Rite::new(&k, None, g.tick as u32, false, None, &[]);
            // With nobody to take up the Lantern, their light goes home ahead of them.
            let alone = g.kin.iter().all(|k| k.downed > 0.0);
            r.home = Some(if alone { (g.world.hearth.0 as f32 - k.body.pos.x).signum() } else { 0.0 });
            if !alone {
                // Only down, like anyone waiting for help, and somebody else takes up the Lantern.
                (r.who.downed, r.who.facing) = (1.0, g.player.facing);
            }
            self.passing(r);
        }
        // The body comes to rest by itself; the picture follows.
        for r in self.life.rites.iter_mut().filter(|r| r.home.is_some()) {
            r.at = g.player.body.pos;
        }
    }
}

/// A colour that lies over what is there, by `a`.
fn cover(c: [u8; 3], a: f32) -> Look {
    let color = [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8];
    Look { color, white: 1.0, ..Default::default() }
}

impl Frame {
    /// Everyone on their way out, drawn after the living.
    pub(super) fn rites(&mut self, g: &Game, at: &Atlas, fx: &Effects) {
        for r in &fx.life.rites {
            let feet = r.body().round();
            let dark = dark_at(g, r.at);
            self.growing(g, at, r, fx.time, dark);
            let Some(p) = &r.place else { continue };
            if r.who.downed > 0.0 {
                self.kin(&r.who, at, fx, g, feet, None, None, None);
            } else if r.whole() > 0.0 {
                let l = r.lies();
                self.lying(at, &r.who, &r.more, feet, &l, fx.time);
                if l.high > 0.0 {
                    self.blanket(at, r.who.tile(), l.breath, l.whole);
                }
            }
            self.last_light(at, r, feet + p.lantern, dark);
            if let Some(way) = r.home {
                if way != 0.0 && r.t > 0.9 {
                    // Out of the lantern, and home.
                    let u = (r.t - 0.9) / 2.7;
                    let q = feet + p.lantern + vec2(way * u * u * 150.0, -7.0 - u * 80.0);
                    self.wisp(at, q, [255, 226, 160], 0.9 * (1.0 - smooth((u - 0.75) / 0.25)), r.t);
                }
                continue;
            }
            if let Some(s) = r.soul() {
                self.soul(at, r, p, &s, dark);
            }
            self.motes(at, r, p, dark);
        }
    }

    /// Their lantern on the ground, and the thread of smoke once it is out.
    fn last_light(&mut self, at: &Atlas, r: &Rite, foot: Vec2, dark: f32) {
        let burns = r.burns();
        let since = if r.home.is_some() { -1.0 } else { r.t - r.out() };
        let whole = 1.0 - smooth((since - 8.0) / 2.0);
        if whole <= 0.0 {
            return;
        }
        let foot = foot.round();
        self.lantern(at, foot, burns, whole);
        if burns > 0.02 {
            let tall = if burns > 0.5 { 3.0 } else { 2.0 };
            let lick = f32::from(i8::from((r.t * 7.0).sin() > 0.5));
            let c = [255, 206, 104];
            let flame = |c: [u8; 3]| Look { glow: burns, ..Look::tint(c) };
            self.world.rect(at.white, foot.x - 1.0, foot.y - 4.0 - tall, 2.0, tall, flame(c));
            self.world.rect(
                at.white,
                foot.x - 1.0 + lick,
                foot.y - 5.0 - tall,
                1.0,
                1.0,
                flame([255, 240, 190]),
            );
            let a = burns * (26.0 + 70.0 * dark);
            self.halo(at.soft, foot - vec2(0.0, 6.0), 34.0, [255, 190, 96, a as u8]);
        }
        // Under water it never burned.
        let smokes = r.place.as_ref().is_none_or(|p| !p.wet);
        if smokes && (0.0..2.0).contains(&since) {
            for i in 0..7 {
                let u = since - i as f32 * 0.12;
                if u > 0.0 {
                    let q = foot + vec2((u * 5.0 + i as f32).sin() * (0.6 + u), -11.0 - u * 13.0);
                    let look = cover([176, 178, 194], 0.5 * (1.0 - u / 2.0) * smooth((2.0 - since) / 0.6));
                    self.glow.rect(at.white, q.x.round(), q.y.round(), 1.0, 1.0, look);
                }
            }
        }
    }

    /// What pushes up out of the ground where they went: what stays, as it will stand there, and
    /// the small things that only open for a while.
    fn growing(&mut self, g: &Game, at: &Atlas, r: &Rite, time: f32, dark: f32) {
        let Some(p) = &r.place else { return };
        for (spot, t, k) in r.sprouts(&g.world).filter(|s| !paints(s.1)) {
            let Some((s, c, look)) = self.stands(&g.world, at, spot, t, time) else { continue };
            let h = ((f32::from(s.h) * k).ceil() as u16).clamp(1, s.h);
            let floor = c.y + f32::from(s.h) * 0.5;
            let look = Look { white: 0.8 * (1.0 - k), glow: 0.5 * (1.0 - k), rot: look.rot * k, ..look };
            self.world.at(s.sub(0, 0, s.w, h), vec2(c.x, floor - f32::from(h) * 0.5), look);
        }
        let ink = &grounds().ink;
        for o in &p.opens {
            let k = smooth((r.t - o.from) / 0.6);
            let whole = 1.0 - smooth((r.t - o.till) / 1.2);
            if k <= 0.0 || whole <= 0.0 {
                continue;
            }
            let fresh = 1.0 - smooth((r.t - o.from) / 1.3);
            // Something of the light stays in them.
            let keeps = 0.08 + 0.3 * dark;
            let rows = o.art.iter().chain(std::iter::repeat_n(&o.art[o.art.len() - 1], o.stem));
            let show = ((o.art.len() + o.stem) as f32 * k).ceil() as usize;
            let wide = o.art.iter().map(String::len).max().unwrap_or(1) as f32;
            let sway = ((time * 1.7 + o.at.x * 0.3).sin() * 0.7 + self.wind).clamp(-1.0, 1.0);
            let (mut shines, mut top) = (None, p.ground.light);
            for (y, row) in rows.take(show).enumerate() {
                for (x, ch) in row.chars().enumerate() {
                    let Some(c) = ink.get(&ch) else { continue };
                    let x = if o.flip { wide - 1.0 - x as f32 } else { x as f32 };
                    let lean = if y < 2 && show > 3 { sway.round() } else { 0.0 };
                    let q = o.at + vec2((x - wide * 0.5).round() + lean, y as f32 - show as f32);
                    if (hash2(q.x as i32, q.y as i32) % 100) as f32 / 100.0 >= whole {
                        continue;
                    }
                    let own = if ch.is_uppercase() { 0.85 } else { keeps };
                    shines = shines.or(ch.is_uppercase().then_some(*c));
                    // In the dark even a bare stalk has to be seen.
                    let c = mix(*c, p.ground.light, 0.3 * dark);
                    if y == 0 {
                        top = c;
                    }
                    let look = Look { glow: own + 0.6 * fresh, white: 0.7 * fresh, ..Look::tint(c) };
                    self.world.rect(at.white, q.x, q.y, 1.0, 1.0, look);
                }
            }
            let faint = (6.0 + (hash2(o.at.x as i32, 9) % 10) as f32) * dark;
            let (c, a) = shines.map_or((top, faint), |c| (c, 14.0 + 46.0 * dark));
            self.halo(at.soft, o.at - vec2(0.0, 4.0), 16.0, [c[0], c[1], c[2], (k * whole * a) as u8]);
        }
    }

    /// Its light on the way down.
    fn motes(&mut self, at: &Atlas, r: &Rite, p: &Place, dark: f32) {
        let way = p.ground.way;
        for m in &p.motes {
            let u = (r.t - m.start) / m.len;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let (mut q, flat) = m.at(u, way);
            if p.open {
                q.x += self.wind * 14.0 * (u * PI).sin();
            }
            let q = q.round();
            let shy = if way == Way::Drift { 0.7 + 0.3 * (r.t * 6.0 + m.turn).sin() } else { 1.0 };
            let a = smooth(u / 0.08) * (1.0 - smooth((u - 0.92) / 0.08)) * shy;
            let mut c = mix([255; 3], m.color, smooth(u / 0.5));
            if way == Way::Spark {
                c = mix(c, [120, 40, 34], smooth((u - 0.75) / 0.25));
            }
            let size = match (way, m.big) {
                (Way::Petal, true) => {
                    if flat.abs() > 0.5 {
                        vec2(3.0, 1.0)
                    } else {
                        vec2(2.0, 2.0)
                    }
                }
                (Way::Petal, false) => {
                    if flat > 0.0 {
                        vec2(2.0, 1.0)
                    } else {
                        vec2(1.0, 2.0)
                    }
                }
                (Way::Drift | Way::Flake, true) => vec2(2.0, 2.0),
                (Way::Spark, true) => vec2(1.0, 2.0),
                _ => Vec2::ONE,
            };
            // Against a bright sky a pale thing needs a shadow of its own.
            let shadow = cover(RIM, a * 0.34 * (1.0 - dark));
            self.glow.rect(at.soft, q.x - 4.0, q.y - 4.0, size.x + 8.0, size.y + 8.0, shadow);
            self.glow.rect(at.white, q.x, q.y, size.x, size.y, cover(c, a));
            let round = if m.big { 15.0 } else { 9.0 };
            let a = a * (16.0 + 60.0 * dark);
            self.halo(at.soft, q + size * 0.5, round, [c[0], c[1], c[2], a as u8]);
        }
    }

    /// A plain drop of light with a short tail, at `q` in pixels.
    fn wisp(&mut self, at: &Atlas, q: Vec2, c: [u8; 3], a: f32, t: f32) {
        let q = q.round();
        self.halo(at.soft, q, 34.0, [c[0], c[1], c[2], (a * 120.0) as u8]);
        for i in 0..5 {
            let k = i as f32 / 5.0;
            let o = q + vec2((t * 5.0 - k * 4.0).sin() * 1.5, k * 9.0).round();
            let s = (4.0 - k * 4.0).max(1.0);
            let color = [c[0], c[1], c[2], (a * (1.0 - k) * 255.0) as u8];
            self.glow.rect(at.white, o.x - s * 0.5, o.y, s, s, Look { color, ..Default::default() });
        }
    }

    /// The soul: the person themselves once more, in light. On bright ground the light round
    /// them goes down and a dark rim keeps their shape.
    fn soul(&mut self, at: &Atlas, r: &Rite, p: &Place, s: &Soul, dark: f32) {
        let mid = s.mid.round();
        let turn = |v: Vec2| Vec2::from_angle(s.face * s.pose.tilt).rotate(v);
        let bright = 1.0 - dark;
        // Not all white, or its own shine would run over face and hands.
        let pale = mix(mix([255; 3], p.ground.light, 0.7), [150, 168, 214], 0.26);
        let there = s.solid * (1.0 - 0.3 * s.apart);
        let glow = |c: [u8; 3], k: f32| [c[0], c[1], c[2], (k * there * 255.0) as u8];
        let dim = cover(RIM, there * (0.2 + 0.45 * bright));
        self.glow.rect(at.soft, mid.x - 75.0, mid.y - 70.0, 150.0, 132.0, dim);
        self.halo(at.soft, mid - vec2(0.0, 4.0), 44.0, glow(pale, 0.05 + 0.13 * dark));
        // From the hem upwards it lets go.
        let hem = mid.y + TRAIN;
        let whole = |y: f32| {
            if s.apart > 0.0 { ((hem - y) / 24.0 * 0.8 + 1.0 - s.apart * 1.9).clamp(0.0, 1.0) } else { 1.0 }
        };
        let rim = (0.2 + 0.45 * bright) * (1.0 - smooth(s.apart * 1.4));
        let lines = 1.0 - smooth(s.apart * 2.2);
        let ghost = Spirit {
            pose: s.pose,
            dir: s.face,
            face: s.look,
            hat: s.hat,
            worn: r.more.worn,
            pale,
            there,
            rim,
            lines,
            whole: &whole,
        };
        let hip = mid + turn(vec2(0.0, HIP));
        let lamp = self.spirit(at, &r.who, hip, r.train(s, hip), &ghost);
        self.halo(at.soft, lamp, 15.0, glow([255, 232, 180], 0.55 * (1.0 - s.apart)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::passing::meadow;

    /// Farewells of all sorts in one country, on open ground.
    fn some(g: &mut Game, climate: u8, many: u32) -> Vec<Rite> {
        let at = meadow(g, climate);
        let one = |n: u32| {
            let mut k = g.kin[0].clone();
            (k.body.pos, k.facing) = (at, if n.is_multiple_of(2) { 1 } else { -1 });
            let visit = n.is_multiple_of(3).then_some(at + vec2(4.0, 0.0));
            let mut r = Rite::new(&k, None, n * 7919 + 3, n.is_multiple_of(5), visit, &[]);
            r.settle(g, None);
            r
        };
        (0..many).map(one).collect()
    }

    /// It burns as long as there is anything of them, and then it goes out.
    #[test]
    fn the_lantern_goes_out_last() {
        let mut g = Game::new(8);
        for mut r in some(&mut g, 0, 40) {
            let motes = &r.place.as_ref().expect("it is somewhere").motes;
            let down = motes.iter().map(|m| m.start + m.len).fold(0.0, f32::max);
            assert!(motes.len() > 12 && down <= r.times.end + 0.01, "{} motes until {down}", motes.len());
            let mut lit = 0.0;
            while r.t < r.times.end + 2.0 {
                r.t += DT;
                let left = r.soul().is_some() || r.whole() > 0.0 || r.t < down;
                assert!(!left || r.burns() > 0.2, "seed {}: dark at {}", r.seed, r.t);
                if r.burns() > 0.0 {
                    lit = r.t;
                }
            }
            assert!((0.0..1.0).contains(&(lit - r.times.end)), "seed {}: out at {lit}", r.seed);
        }
    }

    /// What opens where the light comes down is never a row: of three of a kind side by side one
    /// stands higher or further off, clumps are far apart, and there is more than one kind.
    #[test]
    fn nothing_opens_in_a_row() {
        let mut g = Game::new(8);
        for climate in 0..8 {
            for r in some(&mut g, climate, 20) {
                let mut opens: Vec<&Open> = r.place.as_ref().expect("it is somewhere").opens.iter().collect();
                opens.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
                assert!(opens.len() > 7, "country {climate}: only {}", opens.len());
                let same = |a: &Open, b: &Open| std::ptr::eq(a.art, b.art);
                for w in opens.windows(3).filter(|w| same(w[0], w[1]) && same(w[1], w[2])) {
                    let steps = (w[1].at.x - w[0].at.x, w[2].at.x - w[1].at.x);
                    let even = steps.0 == steps.1 && w[0].stem == w[1].stem && w[1].stem == w[2].stem;
                    assert!(!even, "country {climate}, seed {}: a row, {steps:?}", r.seed);
                }
                let gap = |w: &[&Open]| w[1].at.x - w[0].at.x;
                let (lo, hi) =
                    opens.windows(2).map(gap).fold((99.0f32, 0.0f32), |a, g| (a.0.min(g), a.1.max(g)));
                assert!(lo >= 1.0 && hi > lo * 1.8, "country {climate}: {lo} to {hi}");
                assert!(opens.iter().any(|o| !same(o, opens[0])), "country {climate}: all of one kind");
                assert!(opens.iter().all(|o| (o.at.y - r.at.y * PX).abs() < 0.01), "on the ground");
            }
        }
    }

    /// With a wall right beside them on either side they come to lie on the level ground, hat
    /// and boots and all.
    #[test]
    fn they_come_to_lie_on_level_ground() {
        let mut g = Game::new(8);
        for (side, facing) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let at = meadow(&mut g, 0);
            let (x, floor) = (at.x.floor() as i32, at.y as i32);
            for y in floor - 6..floor {
                g.world.set(x + side, y, tile::STONE);
            }
            let mut k = g.kin[0].clone();
            (k.body.pos, k.facing) = (at, facing);
            let mut r = Rite::new(&k, None, 5, false, None, &[]);
            r.settle(&g, None);
            let p = r.place.as_ref().expect("it is somewhere");
            for d in [-19.0, -13.0, -7.0, 0.0, 7.0, 13.0, p.lantern.x * p.dir] {
                let gx = ((at.x * PX + p.along + d * p.dir) / PX).floor() as i32;
                let free = g.world.solid(gx, floor) && !g.world.solid(gx, floor - 1);
                assert!(free, "a wall at {side}, facing {facing}: {d} is in it");
            }
        }
    }
}
