//! The rope that brings somebody home (sim/aims.rs): from the hands of whoever pulls, round the corners on the way, to the
//! hands of whoever hangs on it.
use super::angling::cord;
use super::atlas::Atlas;
use super::camera::PX;
use super::fx::Effects;
use super::scene::Frame;
use crate::sim::game::{Game, tile_center};
use glam::{Vec2, vec2};

/// Two strands, a light one and the one in its shadow.
const STRANDS: [[u8; 3]; 2] = [[206, 168, 112], [128, 92, 56]];

pub struct Rope {
    pub by: u32,
    pub who: u32,
    /// The tiles it runs over, from below.
    pub way: Vec<(i32, i32)>,
    pub t: f32,
    pub secs: f32,
}

/// The bends of a taut rope: from `end` always straight on to the furthest point of the way in sight, and last to `top`.
fn bends(g: &Game, end: Vec2, way: &[(i32, i32)], top: Vec2) -> Vec<Vec2> {
    let near = |p: &(i32, i32)| tile_center(p.0, p.1).distance_squared(end);
    let at = (0..way.len()).min_by(|a, b| near(&way[*a]).total_cmp(&near(&way[*b]))).unwrap_or(0);
    let ahead: Vec<Vec2> = way.iter().skip(at + 1).map(|p| tile_center(p.0, p.1)).chain([top]).collect();
    let (mut v, mut n) = (vec![end], 0);
    while n < ahead.len() {
        let here = v[v.len() - 1];
        let far = (n..ahead.len()).rev().find(|k| g.world.sees(here.x, here.y, ahead[*k].x, ahead[*k].y));
        n = far.unwrap_or(n) + 1;
        v.push(ahead[n - 1]);
    }
    v
}

impl Frame {
    /// Every rope in use, behind the hands that hold it.
    pub(super) fn ropes(&mut self, g: &Game, at: &Atlas, fx: &Effects, between: f32) {
        for r in &fx.life.ropes {
            let who = |id: u32| g.kin.iter().find(|k| k.id == id);
            let (Some(a), Some(b)) = (who(r.by), who(r.who)) else { continue };
            let top = a.body.shown(between) + vec2(f32::from(a.facing) * 0.4, -0.5);
            let end = b.body.shown(between) - vec2(0.0, 0.9);
            // It gives a little between two pulls.
            let sag = ((r.t * std::f32::consts::TAU).cos() + 1.0) * 0.8;
            for w in bends(g, end, &r.way, top).windows(2) {
                for (n, c) in STRANDS.into_iter().enumerate() {
                    let off = vec2(n as f32, 0.0);
                    cord(&mut self.world, at, w[0] * PX + off, w[1] * PX + off, sag, c);
                }
            }
        }
    }
}
