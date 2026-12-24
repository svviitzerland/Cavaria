//! What the ice adds to a line on screen: it lies over the edge of its hole and never runs through the sheet, it frays
//! where it saws at the rim, and in the dark water below somebody looks at the bait.
use super::angling::{cord, shade, trace};
use super::arrive::smooth;
use super::atlas::Atlas;
use super::camera::PX;
use super::fish::{Swim, fish};
use super::renderer::{Batch, Look};
use super::scene::Frame;
use crate::sim::db::ItemId;
use crate::sim::fishing::{Fight, data};
use crate::sim::game::Game;
use crate::sim::ice::{HOLE_WIDE, is_ice};
use crate::sim::icefish::Bite;
use crate::sim::nature::Line;
use crate::sim::rng::hash2;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::PI;

/// The colour of a shape right under the ice and of one far down, and the rows between the two.
const DIM: [u8; 3] = [24, 50, 64];
const DEEP: [u8; 3] = [8, 20, 30];
const DOWN: f32 = 9.0;
/// Seconds before a bite that somebody comes near.
const COMES: f32 = 7.0;
/// Seconds between two that pass an empty hole.
const EVERY: f32 = 11.0;

/// The ice around a float, in world pixels: the first and last column of the opening it is in, the top of the ice and its
/// underside. Where a float lies on closed ice there is no such column.
struct Rim {
    from: f32,
    to: f32,
    top: f32,
    low: f32,
}
fn rim(w: &World, at: Vec2) -> Option<Rim> {
    let (x, y) = (at.x.floor() as i32, (at.y + 0.1).floor() as i32);
    let rows = |x: i32| (0..4).take_while(|d| is_ice(w.get(x, y + d))).count() as f32;
    let top = y as f32 * PX;
    if w.solid(x, y) {
        return Some(Rim { from: f32::MAX, to: f32::MIN, top, low: top });
    }
    let end = |s: i32| (1..=HOLE_WIDE).find(|d| w.solid(x + s * d, y));
    let (west, east) = (end(-1)?, end(1)?);
    let thick = rows(x - west).max(rows(x + east));
    let (from, to) = ((x - west + 1) as f32 * PX + 1.0, (x + east) as f32 * PX - 2.0);
    (thick > 0.0).then_some(Rim { from, to, top, low: top + thick * PX })
}
impl Rim {
    fn over(&self, x: f32) -> bool {
        (self.from..=self.to).contains(&x)
    }
}
/// The first ground under a point in the water, in world pixels.
fn bed(w: &World, x: f32, y: f32) -> f32 {
    let (x, y) = ((x / PX).floor() as i32, (y / PX).floor() as i32);
    (y..y + 30).find(|y| w.solid(x, *y) && !is_ice(w.get(x, *y))).unwrap_or(y + 30) as f32 * PX
}

/// A line to a float that waits. It sags, but where there is ice under it it lies on that.
pub(super) fn over_ice(
    out: &mut Batch,
    at: &Atlas,
    w: &World,
    (tip, end): (Vec2, Vec2),
    sag: f32,
    c: [u8; 3],
) {
    let Some(r) = rim(w, end / PX) else { return cord(out, at, tip, end, sag, c) };
    let mut curve: Vec<Vec2> = vec![];
    for k in 0..=18 {
        let t = k as f32 / 18.0;
        let mut p = tip.lerp(end, t) + vec2(0.0, (t * PI).sin() * sag);
        if !r.over(p.x) {
            p.y = p.y.min(r.top - 1.0);
        } else if let Some(q) = curve.last().copied().filter(|q| !r.over(q.x)) {
            // Round the corner of the hole, not through it.
            curve.push(vec2(if q.x < r.from { r.from } else { r.to }, r.top - 1.0));
        }
        curve.push(p);
    }
    for p in trace(&curve) {
        out.rect(at.white, p.x, p.y, 1.0, 1.0, Look { glow: 0.12, ..Look::tint(c) });
    }
}

/// The corners a line runs round between the tip of the rod and a fish under a lid: over the edge of the hole, round its
/// lower edge, and when the fish is up in another hole, round the edges of that one as well.
pub(super) fn corners(w: &World, f: &Fight, tip: Vec2, end: Vec2) -> Vec<Vec2> {
    let Some(r) = rim(w, f.hook).filter(|r| f.under > 0 && r.from < r.to) else {
        return vec![(f.hook * PX).round()];
    };
    // Straight where it can be, and round what is in its way.
    let meets = |y: f32, a: Vec2, b: Vec2, r: &Rim| {
        let k = ((y - a.y) / (b.y - a.y)).clamp(0.0, 1.0);
        vec2(if k.is_finite() { a.x + (b.x - a.x) * k } else { b.x }.clamp(r.from, r.to), y)
    };
    let upper = meets(r.top, tip, vec2(end.x, end.y.max(r.low)), &r);
    if end.y < r.low && r.over(end.x) {
        return vec![upper];
    }
    let lower = meets(r.low + 1.0, upper, vec2(end.x, end.y.max(r.low + 1.0)), &r);
    let mut v = vec![upper, lower];
    if end.y < r.low
        && let Some(o) = rim(w, vec2(end.x / PX, f.hook.y)).filter(|o| o.from < o.to)
    {
        let edge = if end.x < lower.x { o.to } else { o.from };
        v.extend([vec2(edge, o.low + 1.0), vec2(edge, o.top)]);
    }
    v
}
/// Where the line saws at the rim ice comes off in fine shavings, and the more it has worn the paler it is there.
pub(super) fn shavings(out: &mut Batch, at: &Atlas, p: Vec2, f: &Fight, t: f32) {
    let (saws, worn) = (f.saws(), f.ice.fray);
    for i in 0..(14.0 * saws) as i32 {
        let u = (t * 1.6 + i as f32 * 0.37).fract();
        let way = (hash2(i, (t * 1.6 + i as f32 * 0.37) as i32) % 200) as f32 * 0.01 - 1.0;
        let q = p + vec2(way * (2.0 + u * 7.0), u * u * 13.0 - 1.0);
        out.rect(
            at.white,
            q.x.round(),
            q.y.round(),
            1.0,
            1.0,
            Look { glow: 0.3, ..Look::tint([236, 246, 252]) },
        );
    }
    // Loose threads.
    for i in 0..(worn * 6.0) as i32 {
        let s = if i % 2 == 0 { 1.0 } else { -1.0 };
        let q = p + vec2(s * (1.0 + (i / 2) as f32), (i - 2) as f32 + (t * 9.0 + i as f32).sin());
        out.rect(
            at.white,
            q.x.round(),
            q.y.round(),
            1.0,
            1.0,
            Look { glow: 0.2, ..Look::tint([250, 240, 214]) },
        );
    }
}

/// A fish in the water under the ice whose lower edge is at `low`, its mouth at a point and on its way somewhere. Far
/// off it is a shape in the colour of the deep, and the nearer it comes (`near`, 0 to 1) the better one sees who it is.
fn shadow(
    (out, at, w): (&mut Batch, &Atlas, &World),
    (id, long): (ItemId, f32),
    (mouth, way): (Vec2, Vec2),
    low: f32,
    t: f32,
    near: f32,
) {
    let nose = way.normalize_or(Vec2::X).to_angle();
    let deep = shade(DIM, DEEP, ((mouth.y - low) / (DOWN * PX)).clamp(0.0, 1.0));
    let murk = 0.92 - 0.5 * near;
    let swim = Swim { at: mouth, nose, long, beat: t * 7.0, wag: 0.28, murk, deep, ..Swim::default() };
    fish(out, at, id, &swim, Some(w));
}
/// How long the shadow of a kind is, in pixels, and how many swim together.
fn shape(n: u8) -> Option<(ItemId, f32, i32)> {
    let d = data().fish.get(usize::from(n))?;
    let small = d.ice.as_ref()?.bite == Bite::Tremble;
    Some(if small { (d.id, 12.0, 4) } else { (d.id, 20.0 + d.big * 2.0, 1) })
}

impl Frame {
    /// Below a float in a hole: the line goes on down into the dark to the hook, and somebody comes for the bait, round and
    /// round it and closer each time.
    pub(super) fn below_hole(&mut self, g: &Game, at: &Atlas, l: &Line, end: Vec2, t: f32) {
        let Some(r) = rim(&g.world, l.bobber).filter(|r| r.from < r.to) else { return };
        let bed = bed(&g.world, end.x, r.low);
        let hook = vec2(end.x, (r.low + 22.0).min(bed - 7.0).max(end.y + 5.0)).round();
        cord(&mut self.world, at, end + vec2(0.0, 2.0), hook, 0.0, [118, 140, 146]);
        self.world.rect(
            at.white,
            hook.x - 1.0,
            hook.y,
            2.0,
            2.0,
            Look { glow: 0.2, ..Look::tint([214, 176, 120]) },
        );
        let near = smooth(1.0 - l.wait.max(0.0) / COMES);
        let Some((id, long, many)) = l.who.filter(|_| near > 0.0).and_then(shape) else { return };
        // It turns round where the water ends.
        let (column, row) = ((hook.x / PX).floor() as i32, (hook.y / PX).floor() as i32);
        let open = |s: i32| (1..=5).take_while(|d| g.world.liquid(column + s * d, row).0 > 50).count();
        let [west, east] = [-1, 1].map(|s| open(s) as f32 * PX);
        for i in 0..many {
            let own = i as f32;
            let a = t * (1.5 - near * 0.7) + own * 1.9;
            let far = (1.0 - near) * 70.0 + 4.0 + own * 5.0;
            let aside = a.cos() * far.min(if a.cos() < 0.0 { west } else { east });
            let mut mouth = hook + vec2(aside, a.sin() * far * 0.16 + own * 2.0);
            let mut way = vec2(-a.sin(), a.cos() * 0.16);
            if l.wait < 0.0 && i == 0 {
                (mouth, way) = (hook, vec2(1.0, -0.35));
            }
            mouth.y = mouth.y.clamp(r.low + 5.0, (bed - 4.0).max(r.low + 5.0));
            let kind = (id, long + own % 3.0);
            shadow((&mut self.world, at, &g.world), kind, (mouth, way), r.low, t + own, near);
        }
    }
    /// The big ones of open water, as shapes on their way below (residents.rs). The one on somebody's hook is drawn there.
    pub(super) fn big_ones(&mut self, g: &Game, at: &Atlas) {
        let hooked = |kg: f32| {
            let l = g.ext.nature.line.iter().chain(g.ext.casts.iter().filter_map(|c| c.line.as_ref()));
            l.filter_map(|l| l.fight.as_ref()).any(|f| f.kg == kg)
        };
        for w in &g.ext.waters {
            // Not on any screen from here.
            let far = (vec2(w.at.0 as f32, w.at.1 as f32) - g.player.body.pos).abs();
            if far.x > 110.0 || far.y > 70.0 {
                continue;
            }
            for b in w.big.iter().filter(|b| !hooked(b.kg)) {
                let Some((p, way)) = w.place(&g.world, b, g.tick) else { continue };
                let Some(d) = data().fish.iter().find(|d| d.id == b.it) else { continue };
                let low = crate::sim::fishing::surface(&g.world, p).map_or(p.y, |y| y) * PX;
                let t = g.tick as f32 / 60.0 * 0.6 + (b.seed % 100) as f32;
                let long = crate::sim::fishing::long(d, b.kg);
                shadow((&mut self.world, at, &g.world), (b.it, long), (p * PX, vec2(way, 0.0)), low, t, 0.35);
            }
        }
    }
    /// Whoever stands at an open hole without a line sees who is about there: now and then one passes below.
    pub(super) fn passes_by(&mut self, g: &Game, at: &Atlas) {
        if g.ext.nature.line.is_some() {
            return;
        }
        let t = g.tick as f32 / 60.0;
        let x = g.player.body.pos.x.floor() as i32;
        let row = |x: i32| g.world.shore(x).map(|s| s.0.y).filter(|y| g.opening(x, *y).is_some());
        let Some((x, y)) = [0, 1, -1, 2, -2, 3, -3].iter().find_map(|d| Some((x + d, row(x + d)?))) else {
            return;
        };
        let Some(r) = rim(&g.world, vec2(x as f32 + 0.5, y as f32)) else { return };
        let most = g.haunts(x).into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((id, long, many)) = most.and_then(|k| shape(k.0)) else { return };
        let turn = t / EVERY + (hash2(x, 57) % 10) as f32 * 0.1;
        let u = turn.fract() / 0.5;
        if u > 1.0 {
            return;
        }
        let way = if (turn as i32) % 2 == 0 { 1.0 } else { -1.0 };
        let bed = bed(&g.world, x as f32 * PX, r.low);
        for i in 0..many {
            let own = i as f32;
            let along = (u * 2.0 - 1.0) * 80.0 - own * 9.0;
            let y = (r.low + 9.0 + long * 0.3 + (own * 2.3).sin() * 5.0).min(bed - 5.0);
            let mouth = vec2((r.from + r.to) * 0.5 + along * way, y + (t + own).sin() * 1.5);
            let near = (u * PI).sin() * 0.7;
            shadow(
                (&mut self.world, at, &g.world),
                (id, long),
                (mouth, vec2(way, 0.0)),
                r.low,
                t + own,
                near,
            );
        }
    }
}
