//! A passing on screen (sim/passing.rs keeps the clock): the last breath, the lantern going out,
//! and a soft white soul that rises, looks round, visits whoever it was fond of, comes apart and
//! sinks into the land. Where it happens, who it was and their seed decide the colour, the way
//! up and the last small gesture, so no two are the same.
use super::acts::{Cue, light_of};
use super::arrive::{Pose, STAND, arc, smooth};
use super::atlas::Atlas;
use super::camera::PX;
use super::fx::Effects;
use super::renderer::Look;
use super::scene::Frame;
use crate::sim::body::DT;
use crate::sim::clime::Falls;
use crate::sim::db::{BiomeId, ItemId, TileId, tile_def};
use crate::sim::game::Game;
use crate::sim::kin::{Kin, Role, Trait};
use crate::sim::passing::{Times, times};
use crate::sim::rng::hash2;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{PI, TAU};

/// How a soul says goodbye.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Last {
    Wave,
    Bow,
    Loop,
    Hop,
    Still,
}

/// One passing being shown.
pub struct Rite {
    pub who: Kin,
    pub t: f32,
    pub times: Times,
    pub seed: u32,
    pub quiet: bool,
    visit: Option<Vec2>,
    grow: Vec<(i32, i32, TileId)>,
    /// Where the body lies.
    pub at: Vec2,
    last: Last,
    /// Where each mote comes down.
    land: Vec<Vec2>,
    color: [u8; 3],
    /// This screen's own person, who wakes at home: the light goes there and nothing ends.
    pub home: Option<f32>,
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
        (k.asleep, k.downed, k.hurt, k.muted, k.swing) = (true, 0.0, 0.0, 0.0, 0.0);
        k.climbing = false;
        k.body.vel = Vec2::ZERO;
        k.body.was = k.body.pos;
        let last = match () {
            () if quiet => Last::Still,
            () if k.has(Trait::Cheerful) || k.has(Trait::Nimble) => Last::Loop,
            () if k.has(Trait::Booming) || k.has(Trait::Explorer) => Last::Wave,
            () if k.has(Trait::Brave) || k.has(Trait::Strong) => Last::Bow,
            () if k.has(Trait::Clumsy) => Last::Hop,
            () => [Last::Wave, Last::Bow, Last::Loop, Last::Hop][hash2(seed as i32, 91) as usize % 4],
        };
        Rite {
            at: k.body.pos,
            who: k,
            t: 0.0,
            times: times(seed, quiet, visit.is_some()),
            seed,
            quiet,
            visit,
            grow: grow.iter().map(|((x, y), t)| (*x, *y, *t)).collect(),
            last,
            land: vec![],
            color: [240, 246, 255],
            home: None,
        }
    }
    fn roll(&self, n: i32, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * (hash2(self.seed as i32, n) % 1000) as f32 / 1000.0
    }

    /// The chest rises once more, and settles.
    pub fn breath(&self) -> f32 {
        let slow = if self.quiet { 1.3 } else { 1.0 };
        1.0 + arc(self.t - 0.15, 0.95 * slow) * 0.09
    }
    /// How brightly the lantern on the pack still burns.
    pub fn lantern(&self) -> f32 {
        let left = 1.0 - smooth((self.t - self.times.dark + 0.55) / 0.55);
        let flicker = if self.t > self.times.dark - 0.5 && (self.t * 23.0).sin() > 0.35 { 0.45 } else { 1.0 };
        left * flicker
    }
    /// When the body is no longer there.
    fn gone(&self) -> f32 {
        self.times.apart + (self.times.end - self.times.apart) * 0.4
    }
    /// How much of the body is still there: it pales to light, then goes.
    pub fn body(&self) -> f32 {
        if self.home.is_some() {
            return 1.0;
        }
        1.0 - smooth((self.t - self.times.visited) / (self.gone() - self.times.visited))
    }

    /// The soul: where its feet are in tiles, how solid it is, which way it looks and how it is
    /// bent.
    pub fn soul(&self) -> Option<(Vec2, f32, f32, Pose)> {
        let (t, k) = (self.t, &self.times);
        if t < k.leave || t > k.apart + 0.25 {
            return None;
        }
        let side = if hash2(self.seed as i32, 92).is_multiple_of(2) { 1.0 } else { -1.0 };
        let face0 = f32::from(self.who.facing);
        let up = smooth((t - k.leave) / (k.risen - k.leave));
        let sway = (t * self.roll(93, 1.7, 2.6)).sin() * 0.14;
        let mut p = self.at + vec2(sway * up, -0.1 - 1.25 * up);
        let mut face = face0;
        let mut pose = STAND;
        // Once round: over one shoulder, over the other.
        if t > k.risen && t < k.looked {
            let u = (t - k.risen) / (k.looked - k.risen);
            face = if u < 0.45 { -face0 } else { face0 };
            pose.nod = 0.22 * arc(u - 0.05, 0.4) + 0.2 * arc(u - 0.5, 0.4);
        }
        if let Some(v) = self.visit
            && t > k.looked
        {
            // A curve over to them, a moment there, and on.
            let u = smooth((t - k.looked) / ((k.visited - k.looked) * 0.62));
            let to = v + vec2(-(v.x - self.at.x).signum() * 0.75, -1.15);
            let from = p;
            p = from.lerp(to, u) - vec2(0.0, (u * PI).sin() * 0.7);
            face = if v.x >= self.at.x { 1.0 } else { -1.0 };
            pose.tilt = 0.25 * (u * PI).sin();
            pose.nod = 0.35 * smooth((t - k.visited + 0.45) / 0.25);
        }
        if t > k.visited {
            // Up, each in their own way, with a last gesture.
            let span = k.apart - k.visited;
            let u = ((t - k.visited) / span).min(1.0);
            let rise = self.roll(94, 1.2, 2.1) * if self.quiet { 0.7 } else { 1.0 };
            p.y -= rise * u * u;
            p.x += side * (u * self.roll(95, 1.5, 4.0)).sin() * 0.45 * u;
            pose.nod *= 1.0 - u;
            match self.last {
                Last::Wave => pose.arms[1] = -2.9 * smooth(u / 0.2) + (t * 13.0).sin() * 0.4,
                Last::Bow => pose.tilt += 0.45 * arc(u - 0.05, 0.75),
                Last::Loop => {
                    let a = smooth(u / 0.9) * TAU;
                    p += vec2(a.sin() * 0.55 * side, a.cos() * 0.5 - 0.5);
                    pose.spin = side * a * 0.12;
                }
                Last::Hop => p.y -= (u * 3.0 * PI).sin().abs() * 0.3 * (1.0 - u),
                Last::Still => {}
            }
        }
        let solid = smooth((t - k.leave) / 0.7) * (1.0 - smooth((t - k.apart) / 0.25));
        Some((p, solid, face, pose))
    }

    /// Every mote now: where, how bright and how big. They burst softly from the soul, circle
    /// once and sink where something will grow.
    pub fn motes(&self) -> Vec<(Vec2, f32, bool)> {
        let k = &self.times;
        if self.t < k.apart || self.land.is_empty() {
            return vec![];
        }
        let from = self.leaves();
        let span = k.end - k.apart;
        self.land
            .iter()
            .enumerate()
            .filter_map(|(n, to)| {
                let i = n as i32;
                let wait = self.roll(200 + i, 0.0, 0.28) * span;
                let u = ((self.t - k.apart - wait) / (span - wait)).clamp(0.0, 1.0);
                if u >= 1.0 {
                    return None;
                }
                let a = self.roll(300 + i, 0.0, TAU);
                let out = vec2(a.cos(), a.sin() * 0.7 - 0.25) * self.roll(400 + i, 0.3, 1.0);
                let open = (u * PI).sin().max(0.0);
                let fall = u * u * (3.0 - 2.0 * u);
                let swirl = vec2((a + u * 6.0).cos(), (a + u * 6.0).sin() * 0.4) * 0.35 * open;
                let p = from.lerp(*to, fall) + out * open + swirl;
                Some((p, (1.0 - smooth((u - 0.86) / 0.14)) * smooth(u / 0.06 + 0.3), n % 3 == 0))
            })
            .collect()
    }
    /// Where the soul is when it comes apart.
    fn leaves(&self) -> Vec2 {
        let then = Rite { t: self.times.apart, who: self.who.clone(), grow: vec![], land: vec![], ..*self };
        then.soul().map_or(self.at, |s| s.0) - vec2(0.0, 0.6)
    }
}

impl Effects {
    pub(super) fn passing(&mut self, r: Rite) {
        self.life.cues.push((Cue::Breath, r.at, r.who.id));
        self.life.rites.retain(|o| o.who.id != r.who.id);
        self.life.rites.push(r);
    }

    pub(super) fn rites_tick(&mut self, w: &World) {
        let mut list = std::mem::take(&mut self.life.rites);
        for r in &mut list {
            let was = r.t;
            r.t += DT;
            if r.land.is_empty() {
                let (x, y) = (r.at.x.floor() as i32, (r.at.y - 0.5).floor() as i32);
                r.color = light_of(if w.falls(x) == Falls::Snow && y <= w.surface_at(x) + 3 {
                    BiomeId::Frost
                } else {
                    w.biome_at(x, y)
                });
                let n = if r.quiet { 16 } else { 22 };
                r.land = (0..n)
                    .map(|i| {
                        if let Some((gx, gy, _)) = r.grow.get(i as usize % (r.grow.len() + 1)) {
                            return vec2(*gx as f32 + r.roll(500 + i, 0.2, 0.8), *gy as f32 + 0.95);
                        }
                        let gx = r.at.x + r.roll(600 + i, -3.4, 3.4);
                        let top = (-4..=5).map(|d| y + d).find(|gy| {
                            w.solid(gx.floor() as i32, gy + 1) && !w.solid(gx.floor() as i32, *gy)
                        });
                        vec2(gx, top.unwrap_or(y) as f32 + 0.95)
                    })
                    .collect();
            }
            if r.home.is_some() {
                continue;
            }
            let passed = |x: f32| was < x && r.t >= x;
            if passed(r.times.leave) {
                self.life.cues.push((Cue::Rise, r.at, r.seed));
            }
            // The body turns to light and is gone with a last breath of motes.
            if was < r.gone() && r.t >= r.gone() {
                for _ in 0..16 {
                    let from = r.at + vec2(self.rng.range(-0.9, 0.5), self.rng.range(-0.5, -0.05));
                    let v = vec2(self.rng.range(-0.3, 0.3), self.rng.range(-0.8, -0.2));
                    let life = self.rng.range(0.6, 1.1);
                    self.mote(from, v, life, r.color, 0.8, 0.0);
                }
            }
            if passed(r.times.apart) {
                self.life.cues.push((Cue::Motes, r.at, r.seed));
            }
            // A mote now and then falls from the hem as it goes.
            if let Some((p, a, ..)) = r.soul()
                && (r.t * 7.0).fract() < DT * 7.0
            {
                let v = vec2(self.rng.range(-0.3, 0.3), self.rng.range(0.1, 0.5));
                let from = p + vec2(self.rng.range(-0.25, 0.25), -0.1);
                self.mote(from, v, 0.9 * a + 0.1, r.color, 0.7, 0.0);
            }
        }
        list.retain(|r| r.home.is_some() || r.t < r.times.end);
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
            self.passing(r);
        }
        // The body comes to rest by itself; the picture follows.
        for r in self.life.rites.iter_mut().filter(|r| r.home.is_some()) {
            r.at = g.player.body.pos;
        }
    }
}

impl Frame {
    /// Everyone on their way out, drawn after the living.
    pub(super) fn rites(&mut self, g: &Game, at: &Atlas, fx: &Effects) {
        for r in &fx.life.rites {
            if r.body() > 0.0 {
                self.kin(&r.who, at, fx, g, r.at * PX, None, None, None);
            }
            let (lamp, seed) = (r.lantern(), r.seed);
            if lamp > 0.01 {
                let c = r.at * PX + vec2(f32::from(r.who.facing) * -8.0, -4.0);
                self.halo(at.soft, c, 16.0 + lamp * 14.0, [255, 200, 110, (lamp * 150.0) as u8]);
            }
            if let Some(way) = r.home {
                if way != 0.0 && r.t > 1.0 {
                    let u = (r.t - 1.0) / 2.6;
                    let p = r.at + vec2(way * u * u * 9.0, -0.8 - u * 5.0);
                    self.wisp(at, p, r.color, 0.9 * (1.0 - smooth((u - 0.75) / 0.25)), r.t);
                }
                continue;
            }
            if let Some((p, a, face, pose)) = r.soul() {
                self.soul(at, r, p * PX, a, face, pose);
            }
            for (p, a, big) in r.motes() {
                let q = (p * PX).round();
                let s = if big { 2.0 } else { 1.0 };
                let tw = 0.75 + 0.25 * (fx.time * 9.0 + p.x * 5.0 + seed as f32 % 9.0).sin();
                let c = |k: f32| [r.color[0], r.color[1], r.color[2], (a * tw * k) as u8];
                self.glow.rect(at.white, q.x, q.y, s, s, Look { color: c(255.0), ..Default::default() });
                self.halo(at.soft, q, if big { 12.0 } else { 7.0 }, c(80.0));
            }
            // What is about to grow shows as a faint shape of light just before it does.
            let k = smooth((r.t - r.times.end + 0.7) / 0.7);
            if k > 0.0 {
                for (x, y, t) in &r.grow {
                    if let Some(s) = at.objects[*t as usize].first() {
                        let h = f32::from(s.h) * k;
                        let color = [r.color[0], r.color[1], r.color[2], (k * 120.0) as u8];
                        let (x, y) = (*x as f32 * PX + 8.0 - f32::from(s.w) * 0.5, (*y + 1) as f32 * PX - h);
                        self.glow.rect(*s, x, y, f32::from(s.w), h, Look { color, ..Default::default() });
                    } else {
                        let c = tile_def(*t).color;
                        self.halo(
                            at.soft,
                            vec2(*x as f32 + 0.5, *y as f32 + 0.8) * PX,
                            20.0,
                            [c[0], c[1], c[2], (k * 120.0) as u8],
                        );
                    }
                }
            }
        }
    }

    /// A plain drop of light with a short tail.
    fn wisp(&mut self, at: &Atlas, p: Vec2, c: [u8; 3], a: f32, t: f32) {
        let q = (p * PX).round();
        self.halo(at.soft, q, 34.0, [c[0], c[1], c[2], (a * 120.0) as u8]);
        for i in 0..5 {
            let k = i as f32 / 5.0;
            let o = q + vec2((t * 5.0 - k * 4.0).sin() * 1.5, k * 9.0).round();
            let s = (4.0 - k * 4.0).max(1.0);
            let color = [c[0], c[1], c[2], (a * (1.0 - k) * 255.0) as u8];
            self.glow.rect(at.white, o.x - s * 0.5, o.y, s, s, Look { color, ..Default::default() });
        }
    }

    /// The soul itself: head and shoulders of light, a hem that trails off, two calm eyes and
    /// the shape of the hat they always wore.
    fn soul(&mut self, at: &Atlas, r: &Rite, p: Vec2, a: f32, face: f32, pose: Pose) {
        // Drawn as light laid over the world, never a flat cut-out: soft enough to see through.
        let c = r.color;
        let rot = face * (pose.tilt + pose.spin);
        let turn = |v: Vec2| Vec2::from_angle(rot).rotate(vec2(v.x * face, v.y));
        let col = |k: f32| [c[0], c[1], c[2], (a * k * 255.0) as u8];
        self.halo(at.soft, p - vec2(0.0, 9.0), 58.0, col(0.13));
        let look = |k: f32, rot: f32| Look { rot, flip: face < 0.0, color: col(k), ..Default::default() };
        // The hem: strands that wave behind, thinner the lower.
        for i in 0..4 {
            let x = i as f32 * 2.0 - 3.0;
            let w = (r.t * 4.2 + i as f32 * 1.4).sin();
            for j in 0..6 {
                let q = p + turn(vec2(x + w * j as f32 * 0.3 - j as f32 * 0.4, -3.0 + j as f32));
                let k = 0.34 * (1.0 - j as f32 / 6.5);
                self.glow.rect(at.white, q.x.round(), q.y.round(), 2.0, 1.0, look(k, 0.0));
            }
        }
        self.glow.at(at.parts["soul"], (p + turn(vec2(0.0, -8.6))).round(), look(0.30, rot));
        for (n, x) in [(0, -2.4), (1, 3.2)] {
            // Little arms, for a wave or folded.
            let ang = pose.arms[n] - if n == 1 { 0.25 } else { 0.0 };
            for j in 1..6 {
                let d = Vec2::from_angle(ang).rotate(vec2(0.0, j as f32 * 1.1));
                let q = p + turn(vec2(x, -9.8) + d);
                self.glow.rect(at.white, q.x.round(), q.y.round(), 2.0, 1.0, look(0.3, 0.0));
            }
        }
        let tip = rot + face * pose.nod;
        let head = (p + turn(vec2(0.8, -15.0 + pose.nod * 2.0))).round();
        self.glow.at(at.parts["soul_head"], head, look(0.38, tip));
        let hat = match r.who.role {
            Role::Grower => "k_straw",
            Role::Guard => "k_helmet",
            Role::Helper => "k_knit",
            _ => "k_hardhat",
        };
        self.glow.at(at.parts[hat], head, look(0.24, tip));
    }
}
impl Rite {
    /// The light it gives: the lantern while it burns, then the soul.
    pub fn lamp(&self) -> Option<super::light::Lamp> {
        let l = self.lantern();
        if l > 0.02 {
            let c = self.at - vec2(0.0, 0.4);
            return Some(super::light::Lamp { x: c.x, y: c.y, color: [0.52 * l, 0.40 * l, 0.26 * l] });
        }
        let (p, a, ..) = self.soul()?;
        let c = self.color.map(|v| f32::from(v) / 255.0 * 0.38 * a);
        Some(super::light::Lamp { x: p.x, y: p.y - 0.6, color: c })
    }
}
