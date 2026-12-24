//! Fishing on screen: how the angler stands, the line under tension, and the fish itself, a dark
//! shape under the water that shows its mood before anything is written about it.
use super::acts::{Hands, More};
use super::anim::{Act, Face};
use super::arrive::{Pose, STAND, smooth};
use super::atlas::Atlas;
use super::camera::PX;
use super::fish::{Swim, body, fish, paint, seen};
use super::icefish;
use super::renderer::{Batch, Look};
use super::scene::{Frame, Rig};
use super::signs::{Hooked, Pool, Sign};
use crate::sim::db::{ItemId, item};
use crate::sim::fishing::{Mood, surface};
use crate::sim::game::Game;
use crate::sim::guests::Cast;
use crate::sim::icefish::Bite;
use glam::{Vec2, vec2};
use std::f32::consts::PI;

/// A rod in somebody's hands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rod {
    /// How far it is bent: straight at 0, and at 1 the tip points at whatever pulls. Below 0 it
    /// trails behind a cast.
    pub bend: f32,
    /// Where the line pulls, in world pixels.
    pub to: Option<Vec2>,
    /// The line is in the water. If not, the float dangles from the tip.
    pub out: bool,
}
impl Default for Rod {
    fn default() -> Self {
        Rod { bend: 0.05, to: None, out: false }
    }
}

/// Pixels from the butt of a rod to its tip, and how many of them are grip.
const LONG: usize = 30;
const GRIP: usize = 8;

/// The dark and the light end of a rod, and how much it glows by itself.
fn blank(id: ItemId) -> ([u8; 3], [u8; 3], f32) {
    match id {
        item::ROD_SILVER => ([104, 128, 152], [210, 232, 244], 0.1),
        item::ROD_EMBER => ([148, 66, 44], [255, 172, 98], 0.45),
        _ => ([112, 74, 46], [232, 190, 130], 0.0),
    }
}

/// The pixels a thin curve runs through, without corners, so it stays one pixel wide.
pub(super) fn trace(curve: &[Vec2]) -> Vec<Vec2> {
    let mut v: Vec<Vec2> = vec![];
    for w in curve.windows(2) {
        let n = ((w[1] - w[0]).length() * 2.0).ceil().clamp(1.0, 400.0) as i32;
        for k in 0..=n {
            let p = w[0].lerp(w[1], k as f32 / n as f32).floor();
            if v.last() == Some(&p) {
                continue;
            }
            if let [.., a, _] = v[..]
                && (p - a).abs() == Vec2::ONE
            {
                v.pop();
            }
            v.push(p);
        }
    }
    v
}

/// The run of a rod from its butt to its tip, a point for every pixel of its length. It bends from
/// where it points to where the line pulls, and the harder the pull the further down.
fn bent(hand: Vec2, dir: f32, bend: f32, to: Option<Vec2>) -> Vec<Vec2> {
    let turn = to.map_or(1.9, |p| {
        let d = p - hand - Vec2::from_angle(dir) * 16.0;
        Vec2::from_angle(-dir).rotate(d).to_angle().clamp(-2.6, 2.6)
    });
    let mut p = hand - Vec2::from_angle(dir) * 5.0;
    let mut v = vec![p];
    for i in 1..=LONG {
        let k = i.saturating_sub(GRIP) as f32 / (LONG - GRIP) as f32;
        p += Vec2::from_angle(dir + turn * bend * k.powf(2.2 - bend.abs() * 0.8));
        v.push(p);
    }
    v
}

/// Draws the rod held at `hand`, pointing along `dir` in the rig's mirrored space. `it` is which
/// rod and how far its reel has turned. Returns where the tip is, in world pixels.
pub(super) fn rod(r: &mut Rig, at: &Atlas, hand: Vec2, dir: f32, rod: Rod, it: (ItemId, f32)) -> Vec2 {
    let (dark, pale, glow) = blank(it.0);
    let curve: Vec<Vec2> =
        bent(hand, dir, rod.bend, rod.to.map(|p| r.inside(p))).into_iter().map(|p| r.world(p)).collect();
    let tip = curve[LONG];
    // The grip is two pixels thick, the reel hangs under it and turns.
    let d = Vec2::from_angle(dir);
    let under = vec2(-d.y, d.x);
    for i in 0..GRIP {
        let g = hand + d * (i as f32 - 5.0);
        let c = if i == 0 || i == GRIP - 1 { [74, 56, 48] } else { [150, 104, 70] };
        r.dot(at.white, g, c);
        r.dot(at.white, g + under * 0.9, c.map(|v| v / 4 * 3));
    }
    let reel = hand + d * 3.4 + under * 2.0;
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        let c = if x > y { [220, 226, 236] } else { [136, 144, 164] };
        r.dot(at.white, reel + vec2(x, y), c);
    }
    r.dot(at.white, reel + vec2(0.5, 0.5) + Vec2::from_angle(it.1) * 1.8, [240, 236, 225]);
    // Pale above and dark below, so it reads against bright woods and black rock alike, and thin at the tip.
    let px = trace(&curve[GRIP..]);
    let n = px.len() as f32;
    for (i, p) in px.iter().enumerate().take((n * 0.72) as usize) {
        let next = px[(i + 1).min(px.len() - 1)] - *p;
        let below = if next.y.abs() > next.x.abs() { vec2(-r.dir, 0.0) } else { vec2(0.0, 1.0) };
        r.out.rect(at.white, p.x + below.x, p.y + below.y, 1.0, 1.0, Look::tint(dark.map(|v| v / 2)));
    }
    for (i, p) in px.iter().enumerate() {
        let k = i as f32 / n;
        let c = if k > 0.94 { [250, 244, 230] } else { shade(dark, pale, 0.45 + k) };
        r.out.rect(at.white, p.x, p.y, 1.0, 1.0, Look { glow: glow * k, ..Look::tint(c) });
    }
    tip
}

/// The rod and line of one of the Kin at the water. Something on the hook drags the float about
/// and beats the water white.
pub(super) fn cast(r: &mut Rig, at: &Atlas, h: &Hands, bend: f32) {
    let float = h.float.unwrap_or_else(|| r.world(vec2(30.0, 7.0)));
    let on = smooth((bend - 0.3) / 0.2);
    let drag = vec2((h.time * 3.1).sin() * 5.0 - r.dir * 4.0, (h.time * 21.0).sin() * 0.8 + 1.0) * on;
    let end = float + drag + vec2(0.0, (h.time * 2.0).sin() * 0.6);
    let line = Rod { bend, to: Some(end), out: true };
    let tip = rod(r, at, h.hand, h.arm + PI * 0.5 - 1.15, line, (item::ROD_WOOD, h.time * 9.0 * on));
    cord(r.out, at, tip, end, hang(tip, end, 10.0 * (1.0 - bend * 1.6).max(0.0)), [214, 218, 212]);
    bobber(r.out, at, end.round(), false);
    if on > 0.0 {
        let s = Sign { foam: 0.45 * on, ..Sign::default() };
        let pool =
            Pool { fish: end + vec2(0.0, 4.0), long: 18.0, top: float.y, bed: float.y + 40.0, lid: false };
        super::signs::water(r.out, at, &s, &pool, h.time);
    }
}

/// The same for a film, which says itself where the float is, seen from the feet.
pub(super) fn laid(r: &mut Rig, at: &Atlas, h: &Hands, bend: f32, float: Vec2) {
    let end = r.world(float);
    let line = Rod { bend, to: Some(end), out: true };
    let tip = rod(r, at, h.hand, h.arm + PI * 0.5 - 1.15, line, (item::ROD_WOOD, 0.0));
    cord(r.out, at, tip, end, 5.0 * (1.0 - bend * 1.6).max(0.0), [214, 218, 212]);
    let dip = if bend > 0.3 { (h.time * 21.0).sin() } else { (h.time * 2.0).sin() * 0.6 };
    r.dot(at.white, float + vec2(0.0, dip), [236, 70, 60]);
    r.dot(at.white, float + vec2(0.0, 1.0 + dip), [240, 236, 225]);
}

/// How far a line may hang between `tip` and a float at `end`: `most`, but never so low that it dips
/// under the water before it gets to the float.
pub(super) fn hang(tip: Vec2, end: Vec2, most: f32) -> f32 {
    most.min((end.y - tip.y).max(0.0) / PI)
}

/// With no line out a short end of it hangs from the tip, float and all, and swings along.
pub(super) fn dangle(out: &mut Batch, at: &Atlas, tip: Vec2, swing: f32) {
    let end = tip + Vec2::from_angle(PI * 0.5 + swing) * 9.0;
    cord(out, at, tip, end, 0.0, [206, 210, 204]);
    bobber(out, at, end.round(), false);
}

/// A line from `tip` to `end`, sagging by `sag` pixels.
pub(super) fn cord(out: &mut Batch, at: &Atlas, tip: Vec2, end: Vec2, sag: f32, c: [u8; 3]) {
    let n = if sag > 0.5 { 14 } else { 1 };
    let curve: Vec<Vec2> = (0..=n)
        .map(|k| {
            let t = k as f32 / n as f32;
            tip.lerp(end, t) + vec2(0.0, (t * PI).sin() * sag)
        })
        .collect();
    for p in trace(&curve) {
        out.rect(at.white, p.x, p.y, 1.0, 1.0, Look { glow: 0.12, ..Look::tint(c) });
    }
}

/// The float, its waterline at `end`.
fn bobber(out: &mut Batch, at: &Atlas, end: Vec2, hot: bool) {
    let end = end + vec2(0.0, 2.0);
    let top = if hot { [255, 90, 70] } else { [236, 70, 60] };
    let g = if hot { 0.7 } else { 0.3 };
    out.rect(at.white, end.x - 1.0, end.y - 5.0, 1.0, 1.0, Look::tint([250, 244, 230]));
    out.rect(at.white, end.x - 2.0, end.y - 4.0, 3.0, 2.0, Look { glow: g, ..Look::tint(top) });
    out.rect(at.white, end.x - 2.0, end.y - 2.0, 3.0, 1.0, Look::tint([240, 236, 225]));
    out.rect(at.white, end.x - 1.0, end.y - 1.0, 1.0, 1.0, Look::tint([214, 206, 190]));
}

/// The throw, from the moment the float flies: the rod whips over, the tip lags behind it, swings
/// through and comes to rest.
fn throw(t: f32) -> Option<Act> {
    if t > 0.8 {
        return None;
    }
    let over = smooth(t / 0.12);
    let rest = smooth((t - 0.26) / 0.5);
    let arm = -2.7 + 2.1 * over - 0.4 * rest;
    let after = (t - 0.12).max(0.0);
    let bend = if over < 1.0 {
        -0.7 * (1.0 - over * over)
    } else {
        0.34 * (-after * 6.0).exp() * (after * 24.0).cos()
    };
    let mut a = Act { arms: Some(([arm + 0.35, arm], 1.0)), ..Act::default() };
    a.pose = Some(Pose {
        tilt: 0.12 * over * (1.0 - rest),
        lean: 1.6 * over * (1.0 - rest),
        legs: [0.25, -0.35 * (1.0 - rest)],
        limbs: 0.0,
        ..STAND
    });
    a.more.rod = Rod { bend: bend + 0.06, to: None, out: true };
    Some(a)
}

/// How somebody with a rod stands while the line is out, `since` seconds after the throw. `t` is the clock.
pub(super) fn stance(c: &Cast, facing: i8, t: f32, since: f32, s: &Sign) -> Option<Act> {
    let l = c.line?;
    let to = Some(l.bobber * PX);
    let mut a = Act { more: More::default(), ..Act::default() };
    let Some(f) = l.fight else {
        if let Some(a) = throw(since) {
            return Some(a);
        }
        // Waiting, weight on one leg. A bite pulls the tip down, a quiet one hardly.
        let on = c.floats && l.wait < 0.0;
        let bite = on && l.bite() == Bite::Tug;
        a.arms = Some(([-0.75, -1.0 + (t * 1.1).sin() * 0.04], 1.0));
        a.pose = Some(Pose { nod: 0.05, limbs: 0.0, lean: if bite { 1.4 } else { 0.0 }, ..STAND });
        a.face = if bite { Face::Big } else { Face::Open };
        let bend = match l.bite() {
            _ if !on => 0.07 + (t * 1.7).sin() * 0.02,
            Bite::Tug => 0.5 + (t * 29.0).sin() * 0.2,
            Bite::Tremble => 0.15 + (t * 33.0).sin() * 0.05,
            Bite::Still => 0.2,
        };
        a.more.rod = Rod { bend, to, out: true };
        return Some(a);
    };
    let pull = f.ten.min(1.0);
    let crank = if f.reel { (t * 17.0).sin() * 0.3 } else { 0.0 };
    let shake = if pull > 0.85 { (t * 41.0).sin() * 0.05 } else { 0.0 } + (t * 37.0).sin() * 0.07 * s.shake;
    // Leaning on the rod shows in the whole body. A fish going down drags it along, and with a
    // loose line it comes up to take that in.
    let lean = f32::from(f.lean) * f32::from(facing);
    let low = s.dig * 0.42 - s.loose * 0.5;
    a.pose = Some(Pose {
        arms: [-1.1 + crank, -1.05 - pull * 0.55 + low + shake],
        tilt: -0.05 - 0.24 * pull + lean * 0.14 + s.dig * 0.14 + shake * 0.4,
        lean: lean * 1.2 + s.dig * 1.4,
        legs: [0.3 + pull * 0.2, -0.35 - pull * 0.35],
        sink: 0.6 + pull * 1.6 + s.dig * 0.6,
        limbs: 1.0,
        ..STAND
    });
    a.sweat = (f.arms < 0.55).then(|| (t * (1.6 - f.arms)).fract());
    a.face = if f.arms < 0.2 {
        Face::Pain
    } else if s.swell > 0.4 || f.mood == Mood::Jump {
        Face::Big
    } else if pull > 0.8 {
        Face::Shut
    } else {
        Face::Open
    };
    let bend = (0.1 + 0.85 * pull) * (1.0 - s.loose * 0.75) + s.dig * 0.14 + shake * 1.6;
    a.more.rod = Rod { bend: bend.clamp(0.02, 1.0), to, out: true };
    Some(a)
}

/// `a` at 0, `b` at 1.
pub(super) fn shade(a: [u8; 3], b: [u8; 3], k: f32) -> [u8; 3] {
    std::array::from_fn(|i| (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * k.clamp(0.0, 1.0)) as u8)
}

/// Pale line, warm when it is tight, red when it is about to go.
pub fn strain(ten: f32) -> [u8; 3] {
    let (calm, warm, hot) = ([206, 226, 214], [250, 206, 110], [255, 84, 66]);
    if ten < 0.7 { shade(calm, warm, (ten - 0.35) / 0.35) } else { shade(warm, hot, (ten - 0.7) / 0.25) }
}

impl Frame {
    /// The line of somebody whose feet are at `pos`, from the tip of the rod that was just drawn, and what is at
    /// the other end (sim/fishing.rs).
    pub(super) fn fishing_line(&mut self, g: &Game, at: &Atlas, c: &Cast, pos: Vec2, h: &Hooked) {
        let Some(l) = c.line else { return };
        let ahead = if l.bobber.x < pos.x { -12.0 } else { 12.0 };
        let tip = self.rod_tip.take().unwrap_or(pos * PX + vec2(ahead, -18.0));
        // Beside ice the water stands lower, and so does what floats on it.
        let low = if c.floats { super::ice::dip(&g.world, l.bobber) } else { 0.0 };
        let end = l.bobber * PX + vec2(0.0, low);
        let t = g.tick as f32 / 60.0;
        let Some(f) = l.fight else {
            let sag = hang(tip, end, if c.floats { 10.0 } else { 2.0 });
            let on = l.wait < 0.0 && c.floats;
            let bite = on && l.bite() == Bite::Tug;
            // Something noses at the bait before it bites.
            let nose = if (0.0..1.8).contains(&l.wait) && l.bite() != Bite::Still {
                (l.wait * 9.0).sin().max(0.6) * 2.0 - 1.2
            } else {
                0.0
            };
            let shiver = if on && l.bite() == Bite::Tremble { (t * 47.0).sin() * 1.3 } else { 0.0 };
            let end = (end + vec2(shiver, nose)).round();
            if c.floats {
                self.below_hole(g, at, &l, end, t);
            }
            icefish::over_ice(&mut self.world, at, &g.world, (tip, end), sag, [220, 220, 210]);
            if bite {
                self.halo(at.soft, end, 24.0, [255, 120, 90, 110]);
            }
            bobber(&mut self.world, at, end, bite);
            return;
        };
        let s = &h.sign;
        let top = surface(&g.world, l.bobber).unwrap_or(l.bobber.y);
        let x = l.bobber.x.floor() as i32;
        let bed =
            (top as i32..top as i32 + 40).find(|y| g.world.liquid(x, *y).0 == 0).unwrap_or(top as i32 + 40);
        let (top, bed) = (top * PX + low, bed as f32 * PX);
        // Lava hides whatever lies in it, so there the fish is a shape of light.
        let out = if l.lava { &mut self.glow } else { &mut self.world };
        let long = f.long();
        let deep = ((end.y - top) / PX).max(0.0);
        // It stays between the banks, over the bed and, unless it leaps, under the surface or the ice.
        let roof = if f.lid { (f.hook.y + f32::from(f.under) + 0.6) * PX } else { top };
        let row = (roof / PX + 0.3).floor() as i32;
        let shore = |way: i32| (1..5).take_while(|d| g.world.liquid(x + way * d, row).0 >= 20).count() as f32;
        let over = if f.mood == Mood::Jump { f32::MIN } else { roof - long * (1.0 - smooth(h.wet)) };
        let x = x as f32;
        let bounds = Some([(x - shore(-1)) * PX, over, (x + 1.0 + shore(1)) * PX, bed]);
        let swim = Swim {
            at: end,
            nose: s.nose.to_angle(),
            long,
            beat: h.beat,
            wag: s.wag,
            curl: s.coil * 0.6 + s.shake * (t * 43.0).sin() * 0.8,
            roll: s.roll,
            murk: if end.y < top - 2.0 { 0.0 } else { ((0.5 + deep * 0.12) * (1.0 - s.roll * 0.8)).min(0.8) },
            deep: if l.lava { [255, 226, 160] } else { [26, 48, 76] },
            bounds,
        };
        let (mut skin, by) = body(f.def().id, &swim);
        seen(&mut skin, &g.world, swim.murk > 0.0);
        let end = end + by;
        super::signs::water(out, at, s, &Pool { fish: end, long, top, bed, lid: f.lid }, t);
        // Tight it runs straight, and loose it hangs in a belly down to the water.
        let sag = (1.0 - f.ten / 0.4).max(0.0) * 7.0 + (f.slack * 8.0).max(s.loose * 16.0);
        let hum = (t * 71.0).sin() * (s.hum * 1.3 + f32::from(f.ten > 0.8));
        let c = strain(f.ten);
        let mut from = tip;
        if f.lid && (l.bobber.y > f.hook.y + 0.2 || (l.bobber.x - f.hook.x).abs() > 1.5) {
            // Down through the opening, then along under the lid.
            for (i, p) in icefish::corners(&g.world, &f, tip, end).into_iter().enumerate() {
                cord(&mut self.world, at, from, p, if i == 0 { sag } else { 0.0 }, c);
                from = p;
                if i == 1 {
                    icefish::shavings(&mut self.world, at, p, &f, t);
                }
            }
        }
        cord(&mut self.world, at, from, end, sag + hum, c);
        // The float has slid up the line to where that enters the water.
        let along = |k: f32| from.lerp(end, k) + vec2(0.0, (k * PI).sin() * sag);
        let k = (5..=19).map(|k| 1.0 - k as f32 * 0.02).chain((0..30).map(|k| 0.6 - k as f32 * 0.02));
        let float = k.map(along).find(|p| p.y < top + 1.0).unwrap_or(from.lerp(end, 0.9));
        bobber(&mut self.world, at, float.round(), f.ten > 0.85);
        let out = if l.lava { &mut self.glow } else { &mut self.world };
        if let Some((near, long)) = f.shadow() {
            // Far bigger, and only a shape: it comes up from the deep of the open water, its nose at the other.
            let way = vec2(f32::from(f.bank), -1.4).normalize();
            let far = long * 0.2 + (1.0 - smooth(near)) * 70.0;
            let mouth = end - way * far;
            let shape = Swim {
                at: vec2(mouth.x, mouth.y.min(bed - long * 0.2)),
                nose: way.to_angle(),
                long,
                beat: t * 13.0,
                wag: 0.4,
                murk: 0.97 - 0.25 * near,
                deep: if l.lava { [255, 236, 190] } else { [14, 24, 42] },
                ..Swim::default()
            };
            fish(out, at, f.def().id, &shape, Some(&g.world));
        }
        paint(out, at, &skin, swim.murk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_thin_curve_is_unbroken_and_never_thick() {
        for sag in [0.0, 3.0, 12.0, 40.0] {
            for end in [vec2(90.0, 31.0), vec2(-40.0, 3.0), vec2(2.0, 70.0), vec2(33.0, -33.0)] {
                let curve: Vec<Vec2> = (0..=14)
                    .map(|k| end * (k as f32 / 14.0) + vec2(0.0, (k as f32 / 14.0 * PI).sin() * sag))
                    .collect();
                let v = trace(&curve);
                assert!(v.windows(2).all(|w| (w[1] - w[0]).abs().max_element() == 1.0), "a gap: {v:?}");
                assert!(v.windows(3).all(|w| (w[2] - w[0]).abs() != Vec2::ONE), "a corner: {v:?}");
            }
        }
    }

    /// A line that waits meets the water at its float and not before.
    #[test]
    fn a_waiting_line_stays_out_of_the_water() {
        for end in [vec2(70.0, 12.0), vec2(110.0, 30.0), vec2(-60.0, 20.0), vec2(50.0, 3.0)] {
            let sag = hang(Vec2::ZERO, end, 10.0);
            for k in 0..=100 {
                let t = k as f32 / 100.0;
                let y = end.y * t + (t * PI).sin() * sag;
                assert!(y <= end.y + 0.51, "{y} is under the float at {end}");
            }
        }
    }

    /// The harder the pull, the more of the rod gives way and the nearer the tip points at the fish.
    #[test]
    fn a_rod_bends_towards_what_pulls() {
        for (dir, fish) in [(-1.1, vec2(110.0, 30.0)), (-1.6, vec2(40.0, 60.0)), (-0.8, vec2(150.0, 2.0))] {
            let off = |bend: f32| {
                let v = bent(vec2(6.0, -12.0), dir, bend, Some(fish));
                (v[LONG] - v[LONG - 1]).angle_to(fish - v[LONG]).abs()
            };
            let all: Vec<f32> = [0.0, 0.25, 0.5, 0.75, 1.0].map(off).to_vec();
            assert!(all.windows(2).all(|w| w[1] < w[0]), "{all:?}");
            assert!(all[0] > 0.7 && all[4] < 0.45, "{all:?}");
            // The hand end holds still.
            let grip = |bend: f32| bent(vec2(6.0, -12.0), dir, bend, Some(fish))[GRIP];
            assert!(grip(1.0).distance(grip(0.0)) < 0.1);
        }
    }
}
