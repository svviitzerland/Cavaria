//! Box-versus-tiles movement shared by the player, creatures, drops and shots.
use super::db::tile_def;
use super::world::{EDGE, World};
use glam::{DVec2, Vec2, dvec2, vec2};
use serde::{Deserialize, Serialize};

pub const GRAVITY: f32 = 42.0;
pub const DT: f32 = 1.0 / 60.0;

/// `pos` is the centre of the feet; y grows downwards; one unit is one tile.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Body {
    pub pos: Vec2,
    pub vel: Vec2,
    pub w: f32,
    pub h: f32,
    pub ground: bool,
    /// -1 or 1 when touching a wall on that side.
    pub wall: i8,
    pub wet: bool,
    pub lava: bool,
    /// Fall speed at the moment of landing this tick, else 0.
    #[serde(skip)]
    pub landed: f32,
    /// Position one tick ago, for smooth drawing between ticks.
    #[serde(skip)]
    pub was: Vec2,
    /// What rounding to an `f32` left out of the last move. Far from home a step is smaller than
    /// the space between two positions, and without this would be lost. Zero near home.
    #[serde(skip)]
    rest: DVec2,
}

/// A place worked out in full, as an `f32` holds it, and what that leaves out. Next to nothing near home.
fn rounded(at: DVec2) -> (Vec2, DVec2) {
    let pos = at.as_vec2();
    (pos, if pos.abs().max_element() > 4096.0 { at - pos.as_dvec2() } else { DVec2::ZERO })
}
/// Adds a small step to a place, and what rounding left out of the last one.
pub fn glide(at: &mut Vec2, rest: &mut DVec2, by: Vec2) {
    (*at, *rest) = rounded(at.as_dvec2() + *rest + by.as_dvec2());
}

#[derive(Clone, Copy, Default)]
pub struct Move {
    pub drop_through: bool,
    pub step_up: bool,
    pub no_clip: bool,
}

impl Body {
    pub fn new(pos: Vec2, w: f32, h: f32) -> Self {
        Body { pos, was: pos, w, h, ..Default::default() }
    }
    /// Where to draw the feet, `k` of the way from the last tick to this one.
    pub fn shown(&self, k: f32) -> Vec2 {
        if self.was.distance(self.pos) > 3.0 { self.pos } else { self.was.lerp(self.pos, k) }
    }
    pub fn center(&self) -> Vec2 {
        self.pos - vec2(0.0, self.h * 0.5)
    }
    pub fn tile(&self) -> (i32, i32) {
        (self.pos.x.floor() as i32, (self.pos.y - 0.1).floor() as i32)
    }
    pub fn overlaps(&self, o: &Body) -> bool {
        (self.pos.x - o.pos.x).abs() * 2.0 < self.w + o.w
            && self.pos.y - self.h < o.pos.y
            && o.pos.y - o.h < self.pos.y
    }
    pub fn dist_to_box(&self, p: Vec2) -> f32 {
        let dx = ((p.x - self.pos.x).abs() - self.w * 0.5).max(0.0);
        let dy = (self.pos.y - self.h - p.y).max(p.y - self.pos.y).max(0.0);
        vec2(dx, dy).length()
    }
    /// Slack at every edge: a thousandth, or half the space between two positions out here.
    fn slack(&self) -> f64 {
        0.001 + f64::from(self.pos.x.abs().max(self.pos.y.abs())) * 3.2e-8
    }
    fn blocked(&self, w: &World, p: DVec2) -> bool {
        let e = self.slack();
        let (half, h) = (f64::from(self.w) * 0.5, f64::from(self.h));
        let (x0, x1) = ((p.x - half + e).floor() as i32, (p.x + half - e).floor() as i32);
        let (y0, y1) = ((p.y - h + e).floor() as i32, (p.y - e).floor() as i32);
        (y0..=y1).any(|y| (x0..=x1).any(|x| w.solid(x, y)))
    }
    pub fn fits(&self, w: &World) -> bool {
        !self.blocked(w, self.pos.as_dvec2())
    }
    /// Is there a platform whose top lies between y0 and y1 under the body?
    fn platform(&self, w: &World, x: f64, y0: f64, y1: f64) -> Option<f64> {
        let e = self.slack();
        let ty = (y1 - e).floor();
        if y0 > ty + 0.01 + e {
            return None;
        }
        let half = f64::from(self.w) * 0.4;
        let (x0, x1) = ((x - half).floor() as i32, (x + half).floor() as i32);
        (x0..=x1).any(|x| tile_def(w.get(x, ty as i32)).platform).then_some(ty)
    }

    /// Moves by velocity for one tick, resolving collisions axis by axis.
    pub fn step(&mut self, w: &World, m: Move) {
        self.landed = 0.0;
        let d = self.vel * DT;
        let mut at = self.pos.as_dvec2() + self.rest;
        if m.no_clip {
            self.settle(at + d.as_dvec2());
            self.sense(w);
            return;
        }
        let e = self.slack();
        let half = f64::from(self.w) * 0.5;
        let n = (d.abs().max_element() / 0.4).ceil().max(1.0);
        let s = (d / n).as_dvec2();
        self.wall = 0;
        let was_ground = self.ground;
        self.ground = false;
        for _ in 0..n as i32 {
            if s.x != 0.0 {
                let p = at + dvec2(s.x, 0.0);
                if self.blocked(w, p) {
                    let up = dvec2(p.x, (at.y - 0.01 - e).floor() - e);
                    let can_step = m.step_up && (was_ground || self.ground) && at.y - up.y < 1.1;
                    if can_step && !self.blocked(w, up) && !self.blocked(w, dvec2(at.x, up.y)) {
                        at = up;
                    } else {
                        self.wall = s.x.signum() as i8;
                        self.vel.x = 0.0;
                        // Sit flush against the wall.
                        let edge =
                            if s.x > 0.0 { (p.x + half).floor() - half } else { (p.x - half).ceil() + half };
                        let flush = dvec2(edge, at.y);
                        if (edge - at.x).abs() < 0.5 && !self.blocked(w, flush) {
                            at = flush;
                        }
                    }
                } else {
                    at = p;
                    // Follow one-tile steps down so slopes feel smooth.
                }
            }
            if s.y != 0.0 && !self.ground {
                let p = at + dvec2(0.0, s.y);
                if s.y > 0.0 {
                    let plat = if m.drop_through { None } else { self.platform(w, at.x, at.y, p.y) };
                    if self.blocked(w, p) || plat.is_some() {
                        let y = plat.unwrap_or((p.y - e).floor());
                        at.y = y.max(at.y.min(y));
                        self.landed = self.vel.y;
                        self.ground = true;
                        self.vel.y = 0.0;
                    } else {
                        at = p;
                    }
                } else if self.blocked(w, p) {
                    // Corner correction: nudge around an edge instead of bonking.
                    let nudge = [0.15, -0.15, 0.3, -0.3]
                        .into_iter()
                        .map(|dx| dvec2(p.x + dx, p.y))
                        .find(|q| !self.blocked(w, *q));
                    match nudge {
                        Some(q) if self.vel.y < -4.0 => at = q,
                        _ => self.vel.y = 0.0,
                    }
                } else {
                    at = p;
                }
            }
        }
        // Being buried (a wall placed or sand fallen on us) pushes up gently.
        if self.blocked(w, at) {
            at.y -= 0.08;
        }
        self.settle(at);
        self.sense(w);
    }
    /// Takes up a position worked out in full, and never leaves the world.
    fn settle(&mut self, at: DVec2) {
        let edge = DVec2::splat(f64::from(EDGE));
        (self.pos, self.rest) = rounded(at.clamp(-edge, edge));
    }
    /// Moves by hand, past whatever is in the way.
    pub fn shift(&mut self, by: Vec2) {
        self.settle(self.pos.as_dvec2() + self.rest + by.as_dvec2());
    }

    fn sense(&mut self, w: &World) {
        let c = self.center();
        let (l, lava) = w.liquid(c.x.floor() as i32, (self.pos.y - self.h * 0.35).floor() as i32);
        self.wet = l > 30 && !lava;
        let (l2, lava2) = w.liquid(c.x.floor() as i32, (self.pos.y - 0.15).floor() as i32);
        self.lava = l2 > 15 && lava2;
    }
    pub fn head_under(&self, w: &World) -> bool {
        let y = self.pos.y - self.h * 0.85;
        let (l, lava) = w.liquid(self.pos.x.floor() as i32, y.floor() as i32);
        !lava && f32::from(l) / 100.0 > 1.0 - y.rem_euclid(1.0)
    }
    pub fn on_rope(&self, w: &World) -> bool {
        let c = self.center();
        let x = c.x.floor() as i32;
        [self.pos.y - 0.1, c.y].iter().any(|y| tile_def(w.get(x, y.floor() as i32)).climb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::tile;

    fn floor() -> World {
        let mut w = World::empty(1);
        w.insert((0, 0), crate::sim::world::Region::empty());
        (0..60).for_each(|x| w.put(x, 20, tile::STONE));
        w
    }
    fn run(b: &mut Body, w: &World, vx: f32, n: usize) {
        for _ in 0..n {
            b.vel.x = vx;
            b.vel.y += GRAVITY * DT;
            b.step(w, Move { step_up: true, ..Default::default() });
        }
    }

    #[test]
    fn falls_lands_steps_up_and_stops_at_walls() {
        let mut w = floor();
        let mut b = Body::new(vec2(5.5, 15.0), 0.7, 1.7);
        run(&mut b, &w, 0.0, 90);
        assert!(b.ground && (b.pos.y - 20.0).abs() < 0.01);
        w.put(8, 19, tile::STONE);
        run(&mut b, &w, 8.0, 24);
        assert!(b.pos.x > 8.0 && (b.pos.y - 19.0).abs() < 0.02, "{:?}", b.pos);
        for y in 16..20 {
            w.put(13, y, tile::STONE);
        }
        run(&mut b, &w, 8.0, 90);
        assert!(b.pos.x < 13.0 && b.wall == 1);
    }
    #[test]
    fn never_tunnels_at_terminal_speed() {
        let w = floor();
        let mut b = Body::new(vec2(5.5, 1.0), 0.7, 1.7);
        b.vel.y = 120.0;
        b.step(&w, Move::default());
        run(&mut b, &w, 0.0, 60);
        assert!((b.pos.y - 20.0).abs() < 0.01);
    }
}
