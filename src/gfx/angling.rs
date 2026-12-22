//! Fishing on screen: how the angler stands, the line under tension, and the fish itself, a dark
//! shape under the water that shows its mood before anything is written about it.
use super::acts::More;
use super::anim::{Act, Face};
use super::arrive::{Pose, STAND, smooth};
use super::atlas::Atlas;
use super::renderer::Look;
use super::scene::{Frame, PX};
use crate::sim::db::ItemId;
use crate::sim::fishing::Mood;
use crate::sim::game::Game;
use glam::{Vec2, vec2};
use std::f32::consts::PI;

/// A fish just landed, held up for all to see.
pub struct Banner {
    pub t: f32,
    pub it: ItemId,
    pub kg: f32,
    pub size: u8,
    pub best: bool,
}
impl Banner {
    pub fn long(&self) -> f32 {
        [1.8, 3.4, 4.6][usize::from(self.size.min(2))]
    }
    pub fn done(&self) -> bool {
        self.t > self.long()
    }
}

/// How the person with the rod stands while the line is out.
pub fn stance(g: &Game) -> Option<Act> {
    let l = g.ext.nature.line?;
    if g.player.dead > 0.0 {
        return None;
    }
    let t = g.tick as f32 / 60.0;
    let mut a = Act { more: More::default(), ..Act::default() };
    let Some(f) = l.fight else {
        // Waiting, weight on one leg. A bite brings the rod up.
        let bite = g.ext.nature.floating && l.wait < 0.0;
        let up = if bite { -0.35 } else { (t * 1.1).sin() * 0.05 };
        a.arms = Some(([-0.7, -0.95 + up], 1.0));
        a.pose = Some(Pose { nod: 0.05, limbs: 0.0, lean: if bite { 1.4 } else { 0.0 }, ..STAND });
        a.face = if bite { Face::Big } else { Face::Open };
        return Some(a);
    };
    let pull = f.ten.min(1.0);
    let crank = if f.reel { (t * 17.0).sin() * 0.3 } else { 0.0 };
    let shake = if pull > 0.85 { (t * 41.0).sin() * 0.05 } else { 0.0 };
    // Leaning on the rod shows in the whole body.
    let lean = f32::from(f.lean) * f32::from(g.player.facing);
    a.pose = Some(Pose {
        arms: [-1.1 + crank, -1.05 - pull * 0.55 + shake],
        tilt: -0.05 - 0.24 * pull + lean * 0.14 + shake * 0.4,
        lean: lean * 1.2,
        legs: [0.3 + pull * 0.2, -0.35 - pull * 0.35],
        sink: 0.6 + pull * 1.6,
        limbs: 1.0,
        ..STAND
    });
    a.sweat = (f.arms < 0.55).then(|| (t * (1.6 - f.arms)).fract());
    a.face = if f.arms < 0.2 {
        Face::Pain
    } else if pull > 0.8 {
        Face::Shut
    } else if matches!(f.mood, Mood::Jump) {
        Face::Big
    } else {
        Face::Open
    };
    Some(a)
}

/// Pale line, warm when it is tight, red when it is about to go.
pub fn strain(ten: f32) -> [u8; 3] {
    let mix = |a: [f32; 3], b: [f32; 3], k: f32| -> [u8; 3] {
        std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * k.clamp(0.0, 1.0)) as u8)
    };
    let (calm, warm, hot) = ([206.0, 226.0, 214.0], [250.0, 206.0, 110.0], [255.0, 84.0, 66.0]);
    if ten < 0.7 { mix(calm, warm, (ten - 0.35) / 0.35) } else { mix(warm, hot, (ten - 0.7) / 0.25) }
}

impl Frame {
    /// A line from `tip` to `end`, sagging by `sag` pixels.
    pub(super) fn cord(&mut self, at: &Atlas, tip: Vec2, end: Vec2, sag: f32, c: [u8; 3]) {
        let n = ((end - tip).length() / 1.5).clamp(2.0, 160.0) as i32;
        for k in 0..=n {
            let t = k as f32 / n as f32;
            let p = tip.lerp(end, t) + vec2(0.0, (t * PI).sin() * sag);
            self.world.rect(
                at.white,
                p.x.round(),
                p.y.round(),
                1.0,
                1.0,
                Look { glow: 0.15, ..Look::tint(c) },
            );
        }
    }
    fn bobber(&mut self, at: &Atlas, end: Vec2, hot: bool) {
        let top = if hot { [255, 90, 70] } else { [236, 70, 60] };
        let g = if hot { 0.7 } else { 0.3 };
        self.world.rect(at.white, end.x - 2.0, end.y - 3.0, 4.0, 2.0, Look { glow: g, ..Look::tint(top) });
        self.world.rect(at.white, end.x - 2.0, end.y - 1.0, 4.0, 2.0, Look::tint([240, 236, 225]));
    }

    /// The line from the rod tip, and what is at the other end (sim/fishing.rs).
    pub(super) fn fishing_line(&mut self, g: &Game, at: &Atlas, pos: Vec2) {
        let Some(l) = g.ext.nature.line else { return };
        let tip = self.rod_tip.unwrap_or(pos * PX + vec2(f32::from(g.player.facing) * 12.0, -18.0));
        let end = (l.bobber * PX).round();
        let t = g.tick as f32 / 60.0;
        let Some(f) = l.fight else {
            let sag = if g.ext.nature.floating { 10.0 } else { 2.0 };
            self.cord(at, tip, end, sag, [220, 220, 210]);
            let bite = l.wait < 0.0 && g.ext.nature.floating;
            if bite {
                self.halo(at.soft, end, 24.0, [255, 120, 90, 110]);
            }
            self.bobber(at, end, bite);
            return;
        };
        let hum = if f.ten > 0.8 { ((t * 60.0).sin() * 1.2).round() } else { 0.0 };
        let sag = (1.0 - f.ten / 0.4).max(0.0) * 9.0 + f.slack * 12.0;
        if f.lid && f.mood != Mood::Jump {
            // Down through the opening, then along under the lid.
            let edge = (f.hook * PX).round();
            self.cord(at, tip, edge, sag, strain(f.ten));
            self.cord(at, edge, end + vec2(0.0, hum), 0.0, strain(f.ten));
        } else {
            self.cord(at, tip, end + vec2(0.0, hum), sag, strain(f.ten));
        }
        // The fish: bigger the heavier, a shadow while it is under and itself when it leaps.
        let d = f.def();
        let len = 10.0 + 16.0 * ((f.kg - d.min) / (d.max - d.min)).clamp(0.0, 1.0).sqrt();
        let air = f.mood == Mood::Jump;
        let away = if air || f.mood == Mood::Run { f32::from(f.side) } else { (tip.x - end.x).signum() };
        let tail = (t * if f.mood == Mood::Rest { 4.0 } else { 15.0 }).sin();
        let (color, glow) = if air { ([255; 4], 0.25) } else { ([44, 66, 96, 190], 0.0) };
        let mut c = end + vec2(0.0, if air { 0.0 } else { 3.0 });
        if f.mood == Mood::Thrash {
            c += vec2((t * 47.0).sin() * 1.6, (t * 39.0).cos()).round();
        }
        let rot = match f.mood {
            Mood::Jump => {
                let (_, b) = (0.0, 0.95);
                (0.5 - (f.left / b).clamp(0.0, 1.0)) * 1.9 * away
            }
            Mood::Dive => 0.9 * away,
            _ => tail * 0.12,
        };
        let s = len * (1.0 + tail * 0.04);
        self.world.rect(
            at.items[d.id as usize],
            (c.x - s * 0.5).round(),
            (c.y - len * 0.5).round(),
            s,
            len,
            Look { rot, flip: away < 0.0, color, glow, white: 0.0 },
        );
        let white = [226, 240, 250];
        match f.mood {
            Mood::Run | Mood::Turn => {
                // A wake behind it.
                for i in 1..7 {
                    let x = c.x - away * (len * 0.4 + i as f32 * 3.0);
                    let y = end.y - 2.0 + ((t * 12.0 - i as f32).sin() * 0.8).round();
                    let a = 210 - i as u8 * 28;
                    let look = Look { color: [white[0], white[1], white[2], a], ..Default::default() };
                    self.world.rect(at.white, x.round(), y, 2.0, 1.0, look);
                }
            }
            Mood::Sulk => {
                for i in 0..3 {
                    let u = (t * 0.8 + i as f32 * 0.34).fract();
                    let p = c + vec2((i as f32 - 1.0) * 3.0, -u * 14.0);
                    let look =
                        Look { color: [200, 226, 246, (200.0 * (1.0 - u)) as u8], ..Default::default() };
                    self.world.rect(at.white, p.x.round(), p.y.round(), 1.0, 1.0, look);
                }
            }
            _ => {}
        }
        // A hint of what comes next: a flick of light on its flank.
        if f.warns().is_some() {
            let k = smooth(f.left / 0.6);
            self.halo(at.soft, c, len * 2.2, [255, 230, 150, (90.0 * (1.0 - k) + 40.0) as u8]);
        }
        if !air {
            self.bobber(at, end - vec2(0.0, 1.0), f.ten > 0.85);
        }
    }
}
