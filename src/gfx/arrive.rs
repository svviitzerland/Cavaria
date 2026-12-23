//! Arrivals on screen (sim/arrive.rs has the rules): poses for the Kin rig, the props around
//! them (ember streak, pod, cocoon, dizzy stars) and the bursts when they land. Each arrival
//! follows one fixed timeline from `Fx::Arrive`, so every screen shows the same moment.
use super::fx::{Effects, Part};
use crate::sim::arrive::Style;
use crate::sim::body::DT;
use crate::sim::db::tile_def;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{PI, TAU};

/// One arrival being shown.
pub struct Visit {
    pub id: u32,
    pub style: Style,
    /// Seconds since it began; negative while waiting.
    pub t: f32,
    /// Feet on landing, in tiles.
    pub at: Vec2,
    /// Feet height the fall starts from.
    pub top: f32,
    pub fall: f32,
    pub color: [u8; 3],
    /// A name to pop up on landing, or empty.
    pub tag: String,
}
impl Visit {
    /// Where the feet are now, in tiles: falling like a stone, then on the spot.
    pub fn feet(&self) -> Vec2 {
        if self.t >= self.fall || self.fall <= 0.0 {
            return self.at;
        }
        let k = (self.t / self.fall).max(0.0);
        vec2(self.at.x, self.top + (self.at.y - self.top) * k * k)
    }
    /// When the pod shell or the silk gives way.
    pub fn burst(&self) -> f32 {
        self.fall + self.style.hold()
    }
    pub fn done(&self) -> bool {
        self.t >= self.fall + self.style.after()
    }
}

/// How a figure is bent away from its usual drawing. `limbs` blends the limb angles in, so a
/// pose can ease back to plain walking. Lengths are in pixels, angles in radians, positive
/// leaning forward or swinging a limb back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub hidden: bool,
    /// Raised off the feet.
    pub lift: f32,
    /// Hips and everything above them lowered.
    pub sink: f32,
    /// Upper body moved forward.
    pub lean: f32,
    /// Back and front leg.
    pub legs: [f32; 2],
    /// Back and front arm.
    pub arms: [f32; 2],
    pub limbs: f32,
    /// Whole body tipped forward round the feet.
    pub tilt: f32,
    /// Everything above the hips bent forward over legs that stay where they are.
    pub bend: f32,
    /// Whole body turned round its middle (a flip).
    pub spin: f32,
    pub squash: f32,
    /// Head tipped forward.
    pub nod: f32,
    pub white: f32,
}
impl Default for Pose {
    fn default() -> Self {
        Pose {
            hidden: false,
            lift: 0.0,
            sink: 0.0,
            lean: 0.0,
            legs: [0.0; 2],
            arms: [0.1, -0.15],
            limbs: 0.0,
            tilt: 0.0,
            bend: 0.0,
            spin: 0.0,
            squash: 1.0,
            nod: 0.0,
            white: 0.0,
        }
    }
}
impl Pose {
    fn hidden() -> Self {
        Pose { hidden: true, ..Pose::default() }
    }
    /// `self` eased toward `o` by `k`.
    pub(super) fn to(self, o: Pose, k: f32) -> Pose {
        let m = |a: f32, b: f32| a + (b - a) * k;
        let m2 = |a: [f32; 2], b: [f32; 2]| [m(a[0], b[0]), m(a[1], b[1])];
        Pose {
            hidden: self.hidden,
            lift: m(self.lift, o.lift),
            sink: m(self.sink, o.sink),
            lean: m(self.lean, o.lean),
            legs: m2(self.legs, o.legs),
            arms: m2(self.arms, o.arms),
            limbs: m(self.limbs, o.limbs),
            tilt: m(self.tilt, o.tilt),
            bend: m(self.bend, o.bend),
            spin: m(self.spin, o.spin),
            squash: m(self.squash, o.squash),
            nod: m(self.nod, o.nod),
            white: m(self.white, o.white),
        }
    }
}

/// The three-point landing: back knee down, front foot planted, one fist on the ground and the
/// other arm flung back, head bowed.
const LAND: Pose = Pose {
    hidden: false,
    lift: 0.0,
    sink: 3.4,
    lean: 2.6,
    legs: [1.45, -1.15],
    arms: [2.7, -0.55],
    limbs: 1.0,
    tilt: 0.22,
    bend: 0.0,
    spin: 0.0,
    squash: 1.0,
    nod: 0.45,
    white: 0.0,
};
/// Standing at ease, as the rig draws someone idle.
pub(super) const STAND: Pose = Pose {
    hidden: false,
    lift: 0.0,
    sink: 0.0,
    lean: 0.0,
    legs: [0.0, 0.0],
    arms: [0.1, -0.15],
    limbs: 1.0,
    tilt: 0.0,
    bend: 0.0,
    spin: 0.0,
    squash: 1.0,
    nod: 0.0,
    white: 0.0,
};
/// Arms up, legs apart: "ta-da!".
const TADA: Pose = Pose {
    hidden: false,
    lift: 0.0,
    sink: 0.0,
    lean: 0.0,
    legs: [0.4, -0.4],
    arms: [2.6, -2.6],
    limbs: 1.0,
    tilt: 0.0,
    bend: 0.0,
    spin: 0.0,
    squash: 1.0,
    nod: -0.15,
    white: 0.0,
};

pub(super) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// 0..1..0 over `len` seconds from 0.
pub(super) fn arc(t: f32, len: f32) -> f32 {
    if (0.0..len).contains(&t) { (t / len * PI).sin() } else { 0.0 }
}

/// How someone arriving is drawn now. None once they are themselves again. `moving` cuts the
/// end short when the player already runs off; `flashes` allows the white-hot flash.
pub fn pose(v: &Visit, moving: bool, flashes: bool) -> Option<Pose> {
    let t = v.t;
    if t < 0.0 {
        return Some(Pose::hidden());
    }
    let l = t - v.fall;
    match v.style {
        Style::Hero | Style::Guest => {
            if l < 0.0 {
                // Arms up through the first of the fall, then tuck and one forward flip.
                let k = t / v.fall.max(DT);
                let lift = (v.at.y - v.feet().y) * 16.0;
                let dive = Pose { lift, legs: [0.15, -0.15], arms: [2.9, -2.9], limbs: 1.0, ..STAND };
                let tuck = Pose {
                    lift,
                    sink: 3.0,
                    legs: [-1.2, -1.6],
                    arms: [-0.9, -1.3],
                    limbs: 1.0,
                    nod: 0.3,
                    ..STAND
                };
                let mut p = dive.to(tuck, smooth((k - 0.3) / 0.25));
                p.spin = smooth((k - 0.35) / 0.65) * TAU;
                p.white = if flashes { 0.12 } else { 0.0 };
                return Some(p);
            }
            if moving && l > v.style.hold() {
                return None;
            }
            if l < 0.42 {
                // The impact squashes them flat for an instant, white hot, then they hold.
                let hit = (1.0 - l / 0.1).max(0.0);
                let breathe = (l * 9.0).sin() * 0.3 * (1.0 - hit);
                let white = if flashes { hit * 0.8 } else { 0.0 };
                return Some(Pose { squash: 1.0 - hit * 0.22, sink: LAND.sink + breathe, white, ..LAND });
            }
            // Stand up: the head comes up first, then the rest.
            let k = smooth((l - 0.42) / 0.3);
            let mut p = LAND.to(STAND, k);
            p.nod = LAND.nod * (1.0 - smooth((l - 0.42) / 0.12)) - arc(l - 0.5, 0.25) * 0.15;
            Some(p.to(Pose { limbs: 0.0, ..p }, smooth((l - 0.65) / 0.1)))
        }
        Style::Pod | Style::Cocoon => {
            let b = t - v.burst();
            if b < 0.0 {
                return Some(Pose::hidden());
            }
            if moving && b > 0.3 {
                return None;
            }
            // Out they pop, arms up; a bounce; then a dizzy head shake (pod) or a shake like a
            // wet dog (cocoon) before getting on with it.
            let hop = arc(b, 0.3);
            let start = (1.0 - b / 0.08).max(0.0);
            let mut p = Pose { lift: hop * 10.0, squash: 1.0 + start * 0.15, ..TADA };
            if b > 0.3 {
                let s = b - 0.3;
                let fade = 1.0 - smooth(s / 0.45);
                p = TADA.to(STAND, smooth(s / 0.15));
                p.squash = 1.0 - arc(s, 0.08) * 0.12;
                if v.style == Style::Pod {
                    p.nod = (s * 40.0).sin() * 0.35 * fade;
                    p.tilt = (s * 20.0).sin() * 0.06 * fade;
                } else {
                    p.tilt = (s * 52.0).sin() * 0.14 * fade;
                    p.nod = -(s * 52.0).sin() * 0.2 * fade;
                }
                p.limbs = 1.0 - smooth((s - 0.25) / 0.15);
            }
            Some(p)
        }
        Style::Hop => {
            let up = arc(l, 0.3);
            let squash = 1.0 - arc(l, 0.06) * 0.15 - arc(l - 0.3, 0.08) * 0.12;
            let p = Pose { lift: up * 6.0, squash, ..STAND.to(TADA, up * 0.7) };
            Some(Pose { limbs: up.max(arc(l - 0.3, 0.1)), ..p })
        }
    }
}

/// Dizzy stars over a newcomer's head: how many to draw and how far round they are.
pub fn dizzy(v: &Visit) -> Option<f32> {
    let s = v.t - v.burst() - 0.3;
    (v.style == Style::Pod && (0.0..0.5).contains(&s)).then_some(s)
}

impl Effects {
    pub(super) fn arrive(&mut self, v: Visit) {
        self.arrivals.retain(|a| a.id != v.id);
        self.arrivals.push(v);
    }
    /// The arrival of Kin `id`, if one is showing.
    pub fn visit(&self, id: u32) -> Option<&Visit> {
        self.arrivals.iter().find(|v| v.id == id)
    }

    /// Advances arrivals one tick: trails while falling, bursts at the moments things happen.
    pub(super) fn arrivals_tick(&mut self, w: &World) {
        let mut i = 0;
        while i < self.arrivals.len() {
            let (was, style, fall) = {
                let v = &mut self.arrivals[i];
                v.t += DT;
                (v.t - DT, v.style, v.fall)
            };
            let v = &self.arrivals[i];
            let (now, at, color, feet) = (v.t, v.at, v.color, v.feet());
            let crossed = |m: f32| was < m && now >= m;
            let near = self.ear.map_or(1.0, |e| 1.0 - ((e.distance(at) - 8.0) / 24.0).clamp(0.0, 1.0));
            match style {
                Style::Hero | Style::Guest => {
                    if now >= 0.0 && now < fall {
                        self.trail(feet - vec2(0.0, 0.5), color);
                    }
                    if crossed(fall) {
                        self.impact(w, at, color, near);
                        let tag = std::mem::take(&mut self.arrivals[i].tag);
                        if !tag.is_empty() {
                            self.word(at - vec2(0.0, 2.0), tag, color, 2.6, true);
                        }
                    }
                }
                Style::Pod => {
                    if now >= 0.0 && now < fall && self.rng.chance(0.4) {
                        self.puff(feet - vec2(0.0, 1.2), [220, 214, 200], 1, 0.4);
                    }
                    if crossed(fall) {
                        self.dust(w, at, 7, 4.0);
                        self.ring(at - vec2(0.0, 0.2), 1.6, [0.9, 0.86, 0.8], false);
                        self.trauma = (self.trauma + 0.12 * near).min(1.3);
                    }
                    let b = fall + style.hold();
                    if crossed(b) {
                        self.shards(at - vec2(0.0, 0.5), color, 12);
                        self.sparkle(at - vec2(0.0, 0.8), [255, 236, 170], 6);
                        self.ring(at - vec2(0.0, 0.5), 2.2, [1.0, 0.95, 0.8], false);
                    }
                }
                Style::Cocoon => {
                    if now > 0.0 && now < style.hold() && self.rng.chance(0.25) {
                        let x = self.rng.range(-0.4, 0.4);
                        self.puff(at - vec2(x, 0.9), color, 1, 0.2);
                    }
                    if crossed(style.hold()) {
                        self.shards(at - vec2(0.0, 0.7), color, 18);
                        self.sparkle(at - vec2(0.0, 0.8), [255, 236, 190], 5);
                        self.ring(at - vec2(0.0, 0.6), 2.6, [0.95, 0.95, 1.0], false);
                    }
                }
                Style::Hop => {
                    if crossed(0.0) {
                        self.ring(at - vec2(0.0, 0.1), 2.0, [1.0, 0.8, 0.45], false);
                    }
                    if crossed(0.3) {
                        self.dust(w, at, 4, 2.5);
                    }
                }
            }
            if self.arrivals[i].done() {
                self.arrivals.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Embers shed by a falling figure.
    fn trail(&mut self, at: Vec2, color: [u8; 3]) {
        let glow = if self.flashes { 1.0 } else { 0.5 };
        for _ in 0..2 {
            let life = self.rng.range(0.25, 0.5);
            let hot = self.rng.chance(0.4);
            self.parts.push(Part {
                pos: at + vec2(self.rng.range(-0.3, 0.3), self.rng.range(-0.5, 0.3)),
                vel: vec2(self.rng.range(-1.2, 1.2), self.rng.range(-3.0, -0.5)),
                life,
                max: life,
                size: if self.rng.chance(0.4) { 2.0 } else { 1.0 },
                color: if hot { [255, 246, 214] } else { color },
                glow,
                grav: -2.0,
                collide: false,
            });
        }
    }

    /// The landing: a dust ring along the ground, sparks, a dark puff from the little crater,
    /// a shock ring and a shake that fades with distance.
    fn impact(&mut self, w: &World, at: Vec2, color: [u8; 3], near: f32) {
        self.dust(w, at, 18, 8.0);
        let n = if self.flashes { 14 } else { 6 };
        let glow = if self.flashes { 1.0 } else { 0.4 };
        for _ in 0..n {
            let a = self.rng.range(PI * 1.1, PI * 1.9);
            let s = self.rng.range(6.0, 13.0);
            let life = self.rng.range(0.25, 0.55);
            self.parts.push(Part {
                pos: at - vec2(0.0, 0.2),
                vel: vec2(a.cos() * s, a.sin() * s),
                life,
                max: life,
                size: 1.0,
                color: if self.rng.chance(0.5) { [255, 240, 200] } else { color },
                glow,
                grav: 34.0,
                collide: true,
            });
        }
        for _ in 0..8 {
            let life = self.rng.range(0.5, 0.9);
            let c = self.rng.range(0.8, 1.1);
            self.parts.push(Part {
                pos: at + vec2(self.rng.range(-0.6, 0.6), -0.2),
                vel: vec2(self.rng.range(-1.5, 1.5), self.rng.range(-2.2, -0.8)),
                life,
                max: life,
                size: 2.0,
                color: [(92.0 * c) as u8, (78.0 * c) as u8, (70.0 * c) as u8],
                glow: 0.0,
                grav: -0.5,
                collide: false,
            });
        }
        let c = color.map(|v| f32::from(v) / 255.0);
        self.ring(at - vec2(0.0, 0.3), 4.0, c, false);
        self.trauma = (self.trauma + 0.5 * near).min(1.3);
    }

    /// Dust thrown sideways along the ground, the colour of what is underfoot.
    pub(super) fn dust(&mut self, w: &World, at: Vec2, n: u32, speed: f32) {
        let under = w.get(at.x.floor() as i32, (at.y + 0.2).floor() as i32);
        let base = if w.solid(at.x.floor() as i32, (at.y + 0.2).floor() as i32) {
            tile_def(under).color
        } else {
            [170, 150, 130]
        };
        for k in 0..n {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let life = self.rng.range(0.35, 0.7);
            let shade = self.rng.range(0.85, 1.25);
            self.parts.push(Part {
                pos: at + vec2(side * self.rng.range(0.1, 0.5), -0.1),
                vel: vec2(side * self.rng.range(0.4, 1.0) * speed, -self.rng.range(0.3, 2.0)),
                life,
                max: life,
                size: if self.rng.chance(0.5) { 2.0 } else { 1.0 },
                color: base.map(|c| (f32::from(c) * shade).min(255.0) as u8),
                glow: 0.0,
                grav: 7.0,
                collide: true,
            });
        }
    }

    /// Soft puffs that hang and drift up.
    pub(super) fn puff(&mut self, at: Vec2, color: [u8; 3], n: u32, life: f32) {
        for _ in 0..n {
            let l = life * self.rng.range(0.8, 1.3);
            self.parts.push(Part {
                pos: at + vec2(self.rng.range(-0.25, 0.25), 0.0),
                vel: vec2(self.rng.range(-0.4, 0.4), -self.rng.range(0.2, 0.8)),
                life: l,
                max: l,
                size: 2.0,
                color,
                glow: 0.0,
                grav: 0.0,
                collide: false,
            });
        }
    }

    /// Bits of shell or silk flung out.
    fn shards(&mut self, at: Vec2, color: [u8; 3], n: u32) {
        for _ in 0..n {
            let a = self.rng.range(PI * 1.05, PI * 1.95);
            let s = self.rng.range(3.0, 7.5);
            let life = self.rng.range(0.4, 0.8);
            let shade = self.rng.range(0.75, 1.05);
            self.parts.push(Part {
                pos: at + vec2(self.rng.range(-0.3, 0.3), self.rng.range(-0.3, 0.3)),
                vel: vec2(a.cos() * s, a.sin() * s),
                life,
                max: life,
                size: if self.rng.chance(0.5) { 2.0 } else { 1.0 },
                color: color.map(|c| (f32::from(c) * shade).min(255.0) as u8),
                glow: 0.0,
                grav: 24.0,
                collide: true,
            });
        }
    }

    /// A few bright specks: the "ta-da".
    pub(super) fn sparkle(&mut self, at: Vec2, color: [u8; 3], n: u32) {
        let glow = if self.flashes { 1.0 } else { 0.4 };
        for _ in 0..n {
            let a = self.rng.range(0.0, TAU);
            let life = self.rng.range(0.3, 0.55);
            self.parts.push(Part {
                pos: at,
                vel: Vec2::from_angle(a) * self.rng.range(2.0, 4.0),
                life,
                max: life,
                size: 1.0,
                color,
                glow,
                grav: 0.0,
                collide: false,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::{Fx, Game};

    fn arrive(fx: &mut Effects, style: Style, wait: f32) {
        let f = Fx::Arrive {
            id: 7,
            style,
            at: vec2(10.5, 40.0),
            top: 28.0,
            fall: 0.5,
            wait,
            color: [255, 176, 84],
            tag: "Tam".into(),
        };
        fx.handle(&f);
    }

    #[test]
    fn every_arrival_plays_out_and_ends_with_few_particles() {
        let g = Game::new(3);
        for style in [Style::Hero, Style::Guest, Style::Pod, Style::Cocoon, Style::Hop] {
            let mut fx = Effects::default();
            arrive(&mut fx, style, 0.3);
            let v = fx.visit(7).expect("showing");
            assert!(pose(v, false, true).is_some_and(|p| p.hidden), "{style:?} hidden while waiting");
            let mut seen = false;
            let mut most = 0;
            for _ in 0..60 * 3 {
                fx.tick(&g.world);
                most = most.max(fx.parts.len());
                if let Some(v) = fx.visit(7) {
                    seen |= pose(v, false, true).is_some_and(|p| !p.hidden);
                }
            }
            assert!(seen, "{style:?} is drawn at some point");
            assert!(fx.arrivals.is_empty(), "{style:?} ends");
            assert!(most < 200, "{style:?} used {most} particles");
        }
    }

    #[test]
    fn falling_figures_come_down_and_land_on_their_spot() {
        let mut fx = Effects::default();
        arrive(&mut fx, Style::Hero, 0.0);
        let g = Game::new(3);
        let mut last = 0.0;
        for _ in 0..30 {
            fx.tick(&g.world);
            let v = fx.visit(7).expect("showing");
            let y = v.feet().y;
            assert!(y >= last - 1e-4 && y <= v.at.y + 1e-4);
            last = y;
            if v.t >= v.fall {
                assert!((y - v.at.y).abs() < 1e-4);
                // Running off cuts the end short once control is back.
                fx.arrivals[0].t = v.fall + 0.3;
                assert!(pose(&fx.arrivals[0], true, true).is_none());
                return;
            }
        }
        panic!("never landed");
    }

    #[test]
    fn without_flashes_nothing_goes_white() {
        let mut fx = Effects::default();
        fx.flashes = false;
        arrive(&mut fx, Style::Hero, 0.0);
        let g = Game::new(3);
        for _ in 0..60 {
            fx.tick(&g.world);
            if let Some(p) = fx.visit(7).and_then(|v| pose(v, false, fx.flashes)) {
                assert!(p.white <= 0.0);
            }
        }
    }
}
