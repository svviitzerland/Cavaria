//! What grows. Trees: each has grown by itself (`flora/grow.rs`), stands in the wind, and topples about its cut when it
//! is felled. Below them the turf and all that is low (`flora/turf.rs`).
pub mod grove;
mod grow;
mod herbs;
pub mod kinds;
mod leaves;
mod paint;
mod sheet;
mod sod;
mod sorts;
pub mod turf;
mod wood;

use super::atlas::Spr;
use super::camera::PX;
use super::renderer::Look;
use super::scene::Frame;
use crate::sim::db::tile;
use crate::sim::game::Game;
use crate::sim::trees::Falling;
use glam::{Vec2, vec2};
use grove::Plot;

/// Art pixels around a picture that its leaves may be blown into.
const SLACK: f32 = 8.0;

impl Frame {
    /// Art pixels the top of a tree of `h` tiles leans this frame.
    fn sway(&self, x: i32, h: i32, time: f32) -> f32 {
        let wind = self.wind;
        let gust = (time * 0.6 + x as f32 * 0.11).sin() * 0.5 + 0.5;
        let s = (time * 1.3 + x as f32 * 0.71).sin() * (0.35 + wind.abs() * 0.8) + wind * (0.8 + gust * 1.4);
        s * (h as f32 / 8.0).min(1.3)
    }

    /// Every tree in the picture, those that stand farther back first.
    pub(super) fn trees(&mut self, view: grove::Area, time: f32) {
        let seen = |x: &i32| *x > view[0] - 7 && *x < view[2] + 7;
        let mut all: Vec<(u32, i32, i32)> = self
            .grove
            .stand
            .iter()
            .filter(|((x, _), _)| seen(x))
            .map(|((x, y), t)| (t.seed % 4, *x, *y))
            .collect();
        all.sort_unstable();
        for (_, x, y) in all {
            let Some(p) = self.grove.plot((x, y)).copied() else { continue };
            let lean = if p.tree.stump { 0.0 } else { self.sway(x, p.tree.h, time) };
            let foot = vec2(x as f32 + 0.5, (y + 1) as f32) * PX;
            // Its last rows reach into the ground, which is drawn over them.
            self.tree(&p, foot, 0.0, i32::from(p.spr.h), lean);
        }
    }

    /// Puts the upper `rows` of a picture so that its foot is at `foot`, turned about that place by `rot`.
    fn tree(&mut self, p: &Plot, foot: Vec2, rot: f32, rows: i32, lean: f32) {
        let rows = rows.min(i32::from(p.spr.h)) as f32;
        let size = vec2(f32::from(p.spr.w), rows) + SLACK * 2.0;
        // From the foot to the middle of the quad, in whole art pixels as long as the tree stands upright.
        let mid = vec2(-p.foot.0 as f32, -p.foot.1 as f32) - SLACK + size * 0.5;
        let c = foot + Vec2::from_angle(rot).rotate(mid);
        let spr = Spr { h: rows as u16, ..p.spr };
        let beat = (p.tree.seed % 628) as f32 * 0.01;
        let foot = f32::from(p.spr.y) + p.foot.1 as f32;
        // Those farther back are a little darker.
        let shade = [222, 236, 247, 255][(p.tree.seed % 4) as usize];
        let look = Look { rot, ..Look::tint([shade; 3]) };
        self.world.tree(spr, c, SLACK, [lean, beat, foot], rows < f32::from(p.spr.h), look);
    }

    /// Trees on their way down: all of it turns together about the cut.
    pub(super) fn falling(&mut self, g: &Game, time: f32) {
        for t in &g.ext.trees {
            self.felled(g, t, time);
        }
    }

    fn felled(&mut self, g: &Game, t: &Falling, time: f32) {
        let (x, y) = (t.at.x.floor() as i32, t.at.y.floor() as i32);
        let Some(((_, base), p)) = self.grove.falling(x) else { return };
        // Before it goes, the trunk creaks and shivers on what is left of its hinge.
        let pre = (1.0 - t.ang / 0.14).clamp(0.0, 1.0);
        let shiver = ((time * 53.0).sin() * 0.6 + (time * 31.0).sin() * 0.4) * 0.022 * pre;
        let rot = t.ang * t.dir + shiver;
        // Only what is above the cut leaves with the tree.
        let cut = (base - y) as f32 * PX + if g.world.get(x, y) == tile::STUMP { STUMP } else { 0.0 };
        let hinge = t.at * PX;
        let up = (base + 1) as f32 * PX - hinge.y;
        let foot = hinge + Vec2::from_angle(rot).rotate(vec2(0.0, up));
        self.tree(&p, foot, rot, p.foot.1 - cut as i32, 0.0);
    }
}

/// Height of a stump, in art pixels.
pub const STUMP: f32 = 8.0;
