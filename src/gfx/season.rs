//! The looks of the year: the winter coats of creatures, and the Ice Auger in the hand and at work.
use super::atlas::{Atlas, Spr};
use super::canvas::{Canvas, Rgb, mix};
use super::renderer::{Batch, Look};
use crate::sim::rng::hash2;
use crate::sim::season::Now;
use glam::{Vec2, vec2};

/// A creature on the way into its winter coat, `k` of it there already, patch by patch. Outlines, eyes and hooves stay
/// as dark as they are.
pub fn coat(mut c: Canvas, winter: Rgb, k: f32) -> Canvas {
    let lum = |p: &[u8; 4]| f32::from(p[0]) * 0.3 + f32::from(p[1]) * 0.59 + f32::from(p[2]) * 0.11;
    let fur: Vec<f32> = c.rgba.iter().filter(|p| p[3] > 0).map(lum).filter(|l| *l > 70.0).collect();
    let mean = fur.iter().sum::<f32>() / fur.len().max(1) as f32;
    for (i, p) in c.rgba.iter_mut().enumerate().filter(|(_, p)| p[3] > 0) {
        let (x, y) = (i as i32 % c.w, i as i32 / c.w);
        let l = lum(p);
        if l > 45.0 && hash2(x / 3, y / 2 + 40) % 100 < (k * 100.0) as u32 {
            // Light and shade of the old coat, softer on the pale one.
            let shade = 0.80 + 0.20 * (l / mean.max(1.0)).min(1.25);
            let new = winter
                .map(|v| (f32::from(v) * shade * (l / mean.max(1.0)).clamp(0.55, 1.0)).min(255.0) as u8);
            p[..3].copy_from_slice(&new);
        }
    }
    c
}
/// Which coat a creature wears at this moment of the year: 0 the one of summer, 1 patches of both, 2 the one of winter.
/// None of them changes on the same day as its neighbour. Where snow lies all year it is always winter.
pub fn wears(id: u32, now: &Now, snowland: bool) -> usize {
    let own = (hash2(id.cast_signed(), 83) % 100) as f32 / 100.0;
    let k = now.along(&[0.0, 0.0, 0.05, 1.0]) + (own - 0.5) * 0.3;
    if snowland || k > 0.62 { 2 } else { usize::from(k > 0.38) }
}

const WOOD: Rgb = [158, 110, 66];
const DARKWOOD: Rgb = [104, 70, 50];
const CORD: Rgb = [206, 176, 122];
const FLINT: Rgb = [176, 188, 206];

/// Pictures in one turn of the crank, and turns a second.
const TURNS: usize = 8;
const PACE: f32 = 2.2;
pub const PARTS: [&str; TURNS] =
    ["bore_0", "bore_1", "bore_2", "bore_3", "bore_4", "bore_5", "bore_6", "bore_7"];
/// Rows from the top to the knob and to the middle of the crank, and how far out that swings, in
/// pixels.
const KNOB: f32 = 2.4;
const CRANK: (f32, f32) = (9.6, 5.0);
const BORE: (i32, i32) = (20, 26);
/// How deep the screw stands in the ice at first and when it is through.
const BITE: (f32, f32) = (3.5, 12.0);

/// The tool upright, screw down, `turn` of the way round. A bent wooden brace with a knob to lean
/// on, and a screw of flint teeth bound on with cord.
fn bore(turn: f32) -> Canvas {
    let a = turn * std::f32::consts::TAU;
    let (cx, out) = (BORE.0 as f32 * 0.5, a.cos() * CRANK.1);
    let mut c = Canvas::new(BORE.0, BORE.1);
    c.line((cx, 3.0), (cx, 6.4), 1.8, WOOD);
    // The crank comes towards us or goes behind the shaft as it turns.
    let near = a.sin() > 0.0;
    let grip = if near { mix(WOOD, [255, 236, 200], 0.2) } else { mix(WOOD, [30, 20, 40], 0.3) };
    c.line((cx, 6.6), (cx + out, 7.4), 1.7, DARKWOOD);
    c.line((cx + out, 7.4), (cx + out, 11.8), 2.4, grip);
    c.line((cx + out, 11.8), (cx, 12.6), 1.7, DARKWOOD);
    c.line((cx, 12.6), (cx, 24.0), 2.0, DARKWOOD);
    c.rect(cx as i32 - 2, 13, 4, 2, CORD);
    c.oval(cx, KNOB, 3.6, 2.0, mix(WOOD, [255, 236, 200], 0.12));
    let mut c = c.finish(1.2, true);
    // The thread: flint teeth on a helix, only the near half of each turn in sight.
    for k in 0..40 {
        let y = 15.0 + k as f32 * 0.25;
        let r = if y < 21.0 { 4.0 } else { 25.0 - y }.max(0.4);
        let th = y * 1.05 - a;
        if th.sin() < -0.1 {
            continue;
        }
        let x = cx - 0.5 + th.cos() * r;
        let shine = 0.35 + 0.45 * th.sin();
        c.px(x.round() as i32, y as i32, mix([92, 100, 128], [236, 244, 255], shine.clamp(0.0, 1.0)));
        c.px((x - th.cos().signum()).round() as i32, y as i32, mix(FLINT, [70, 74, 100], 0.25));
    }
    c.px(cx as i32, 25, FLINT);
    c
}
pub fn part(name: &str) -> Option<Canvas> {
    let i = PARTS.iter().position(|p| *p == name)?;
    Some(bore(i as f32 / TURNS as f32))
}
/// As it is carried: screw up, like every other tool.
pub fn auger_held() -> Canvas {
    let b = bore(0.0);
    let mut c = Canvas::new(b.w, b.h);
    for y in 0..b.h {
        for x in 0..b.w {
            let (i, j) = ((y * b.w + x) as usize, ((b.h - 1 - y) * b.w + x) as usize);
            (c.rgba[i], c.z[i]) = (b.rgba[j], b.z[j]);
        }
    }
    c
}
/// The icon: laid from the knob at the lower left to the point at the upper right.
pub fn auger_icon() -> Canvas {
    let k = std::f32::consts::FRAC_1_SQRT_2;
    let at = |u: f32, v: f32| (2.4 + (u + v) * k, 13.6 + (v - u) * k);
    let mut c = Canvas::new(16, 16);
    c.line(at(0.0, -2.2), at(0.0, 2.2), 2.4, mix(WOOD, [255, 236, 200], 0.15));
    c.line(at(0.0, 0.0), at(2.6, 0.0), 1.5, WOOD);
    c.line(at(2.6, 0.0), at(3.2, 3.4), 1.5, DARKWOOD).line(at(6.4, 3.4), at(7.0, 0.0), 1.5, DARKWOOD);
    c.line(at(3.0, 3.6), at(6.6, 3.6), 2.2, WOOD);
    c.line(at(7.0, 0.0), at(15.0, 0.0), 1.7, DARKWOOD);
    for u in [8.6, 10.6, 12.6] {
        c.line(at(u - 0.7, -2.1), at(u + 0.7, 2.1), 1.3, FLINT);
    }
    c.line(at(14.6, 0.0), at(16.0, 0.0), 1.2, FLINT);
    c.finish(1.4, true)
}

/// The auger at work beside somebody: where its parts are from their feet, in the rig's mirrored
/// space, and how they hold themselves at it.
pub struct Boring {
    /// The top of the ice over the hole, in the picture.
    at: Vec2,
    sunk: f32,
    picture: usize,
    /// One arm leans on the knob, the other goes round with the crank.
    pub back: f32,
    pub arm: f32,
    /// The whole body tipped over it, further as it goes down, and the upper body with it.
    pub lean: f32,
    pub lunge: f32,
}
impl Boring {
    /// `at` is the top of the ice over the hole and `feet` where they stand, in the picture.
    /// `deep` is how far through it is, 0 to 1.
    pub fn new(at: Vec2, feet: Vec2, dir: f32, deep: f32, time: f32) -> Boring {
        let turn = (time * PACE).fract();
        let sunk = BITE.0 + (BITE.1 - BITE.0) * deep.clamp(0.0, 1.0);
        let (lean, lunge) = (0.16 + 0.16 * deep, 2.0);
        let axis = (at.x - feet.x) * dir;
        let top = at.y - feet.y + sunk - BORE.1 as f32;
        let shoulder = vec2(lunge + lean * 10.0, -10.4);
        // Limbs hang straight down at 0 and are raised forwards below it.
        let to = |p: Vec2| -(p.x - shoulder.x).atan2(p.y - shoulder.y);
        let crank = vec2(axis + (turn * std::f32::consts::TAU).cos() * CRANK.1, top + CRANK.0);
        Boring {
            at,
            sunk,
            picture: (turn * TURNS as f32) as usize % TURNS,
            back: to(vec2(axis, top + KNOB + 1.0)),
            arm: to(crank),
            lean,
            lunge,
        }
    }
    /// The tool stands upright whatever the body does. Ice is clear enough to see the screw in it.
    pub fn draw(&self, out: &mut Batch, at: &Atlas, dir: f32) {
        let s: Spr = at.parts[PARTS[self.picture]];
        let over = (f32::from(s.h) - self.sunk).round();
        let (x, y) = ((self.at.x - f32::from(s.w) * 0.5).round(), self.at.y - over);
        for (from, h, alpha) in [(0.0, over, 255), (over, f32::from(s.h) - over, 110)] {
            let part = s.sub(0, from as u16, s.w, h as u16);
            let look = Look { flip: dir < 0.0, color: [255, 255, 255, alpha], ..Default::default() };
            out.rect(part, x, y + from, f32::from(s.w), h, look);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::art;
    use crate::sim::db::db;
    use crate::sim::season::Now;

    #[test]
    fn coats_change_one_by_one_between_autumn_and_spring() {
        let wear = |day: u32| (0..40).map(|id| wears(id, &Now::noon(7, day).0, false)).collect::<Vec<_>>();
        assert!(wear(9).iter().all(|c| *c == 0), "nobody is white in summer");
        assert!(wear(21).iter().all(|c| *c == 2), "everybody is in the depth of winter");
        let mixed = (12..24).map(wear).filter(|v| v.iter().any(|c| *c != v[0])).count();
        assert!(mixed >= 2, "they all change on one day");
        assert_eq!(wears(1, &Now::noon(7, 9).0, true), 2, "in the snowfields it is always winter");
    }

    #[test]
    fn a_winter_coat_is_pale_and_keeps_its_outline() {
        for d in db().creatures.iter().filter(|d| d.coat.is_some()) {
            let lum = |c: &Canvas, dark: bool| {
                let l = |p: &[u8; 4]| f32::from(p[0]) * 0.3 + f32::from(p[1]) * 0.59 + f32::from(p[2]) * 0.11;
                let all: Vec<f32> =
                    c.rgba.iter().filter(|p| p[3] > 0).map(l).filter(|l| (*l < 45.0) == dark).collect();
                all.iter().sum::<f32>() / all.len().max(1) as f32
            };
            let was = art::mob(&d.name, 0);
            let new = coat(art::mob(&d.name, 0), d.coat.unwrap_or_default(), 1.0);
            assert!(lum(&new, false) > 150.0, "{} is as dark as in summer", d.name);
            assert!((lum(&new, true) - lum(&was, true)).abs() < 1.0, "{} has lost its outline", d.name);
        }
    }
}
