//! A fish as a living body: a spine that bends, filled in pixel by pixel. There are no frames. How
//! it holds itself tells its mood: stretched out and fast, nose down, or on its side and spent.
use super::angling::shade;
use super::atlas::Atlas;
use super::camera::PX;
use super::renderer::{Batch, Look};
use crate::sim::db::{ItemId, item};
use crate::sim::rng::hash2;
use crate::sim::world::{FULL, World};
use glam::{Vec2, vec2};
use std::collections::BTreeMap;

/// Where along the body the outlines below are given, from the nose to the end of the tail.
const AT: [f32; 7] = [0.0, 0.08, 0.22, 0.42, 0.64, 0.84, 1.0];
/// The tail fin begins here.
const TAIL: f32 = 0.85;

/// One kind of fish: its outline over and under the spine in parts of its length, and its colours.
struct Kind {
    up: [f32; 7],
    down: [f32; 7],
    /// Back, flank, belly and fins.
    skin: [[u8; 3]; 4],
    glow: f32,
}
fn kind(id: ItemId) -> Kind {
    let (up, down, skin, glow) = match id {
        item::MUDCAT => (
            [0.03, 0.10, 0.13, 0.12, 0.08, 0.04, 0.09],
            [0.05, 0.10, 0.12, 0.13, 0.08, 0.04, 0.10],
            [[74, 58, 46], [122, 98, 72], [206, 186, 150], [92, 72, 58]],
            0.0,
        ),
        item::GLOWFIN => (
            [0.02, 0.08, 0.15, 0.17, 0.10, 0.04, 0.19],
            [0.02, 0.08, 0.14, 0.17, 0.11, 0.04, 0.19],
            [[34, 40, 72], [58, 70, 112], [150, 190, 210], [110, 250, 230]],
            0.75,
        ),
        item::EMBERLING => (
            [0.02, 0.08, 0.12, 0.13, 0.08, 0.035, 0.15],
            [0.02, 0.07, 0.12, 0.13, 0.08, 0.035, 0.15],
            [[176, 60, 34], [246, 116, 54], [255, 206, 120], [255, 190, 84]],
            0.5,
        ),
        // Slim and all silver.
        item::SMELT => (
            [0.01, 0.05, 0.075, 0.08, 0.06, 0.03, 0.11],
            [0.02, 0.05, 0.075, 0.08, 0.055, 0.03, 0.11],
            [[86, 108, 122], [176, 200, 210], [240, 246, 248], [150, 172, 184]],
            0.0,
        ),
        // A flat head and a body that runs out like an eel.
        item::BURBOT => (
            [0.03, 0.09, 0.10, 0.085, 0.07, 0.05, 0.06],
            [0.05, 0.10, 0.12, 0.10, 0.075, 0.05, 0.06],
            [[58, 60, 44], [112, 106, 72], [206, 196, 158], [74, 74, 54]],
            0.0,
        ),
        // A long snout, and as deep behind as in the middle.
        item::RIME_PIKE => (
            [0.01, 0.035, 0.08, 0.085, 0.085, 0.045, 0.12],
            [0.015, 0.04, 0.08, 0.09, 0.085, 0.045, 0.12],
            [[66, 92, 98], [126, 162, 160], [226, 236, 232], [164, 108, 96]],
            0.0,
        ),
        item::TROUT => (
            [0.01, 0.06, 0.10, 0.115, 0.08, 0.035, 0.12],
            [0.02, 0.06, 0.10, 0.11, 0.07, 0.035, 0.12],
            [[92, 104, 66], [156, 166, 116], [232, 226, 200], [126, 134, 98]],
            0.0,
        ),
        _ => (
            [0.03, 0.11, 0.17, 0.16, 0.10, 0.045, 0.13],
            [0.04, 0.10, 0.15, 0.17, 0.10, 0.045, 0.13],
            [[112, 66, 38], [186, 118, 62], [236, 198, 140], [142, 84, 48]],
            0.0,
        ),
    };
    Kind { up, down, skin, glow }
}

/// How a fish holds itself.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Swim {
    /// Its mouth, in world pixels.
    pub at: Vec2,
    /// Where the nose points: 0 is to the right, down is positive.
    pub nose: f32,
    /// Pixels from nose to tail.
    pub long: f32,
    /// Where in its beat the tail is, and how widely it swings.
    pub beat: f32,
    pub wag: f32,
    /// Bent like a bow, before a dash or in a rage.
    pub curl: f32,
    /// 0 is upright, at 1 it lies on its side with its belly to the light.
    pub roll: f32,
    /// How much of it is lost in what it swims in, and the colour of that. 0 is out in the air.
    pub murk: f32,
    pub deep: [u8; 3],
    /// Where all of it has to stay, in world pixels: left, top, right and bottom. The ground it lies on, or the
    /// water it is in.
    pub bounds: Option<[f32; 4]>,
}

/// The outline at `s` along the body.
fn wide(v: &[f32; 7], s: f32) -> f32 {
    let i = AT.windows(2).position(|w| s <= w[1]).unwrap_or(5);
    let k = ((s - AT[i]) / (AT[i + 1] - AT[i])).clamp(0.0, 1.0);
    v[i] + (v[i + 1] - v[i]) * k * k * (3.0 - 2.0 * k)
}

/// A pixel's colour, and its glow in hundredths.
type Dab = ([u8; 3], u8);
pub(super) type Skin = BTreeMap<(i32, i32), Dab>;

/// Every pixel of the fish by row and column, with its colour and glow.
fn fill(id: ItemId, f: &Swim) -> Skin {
    let k = kind(id);
    let n = (f.long * 2.0).ceil().max(8.0);
    // The back is up whichever way it swims.
    let over = if f.nose.cos() < 0.0 { -1.0 } else { 1.0 };
    let mut p = f.at;
    let mut out = Skin::new();
    for i in 0..=n as i32 {
        let s = i as f32 / n;
        let bend = f.wag * (f.beat - s * 5.0).sin() * 0.95 * s + f.curl * 1.9 * s * over;
        let a = f.nose + bend;
        if i > 0 {
            p -= Vec2::from_angle(a) * f.long / n;
        }
        let down = Vec2::from_angle(a + std::f32::consts::FRAC_PI_2) * over;
        let fin = s > TAIL;
        // The tail folds as it swings, and on its side a fish shows less of its fins.
        let fold = if fin { 0.7 + 0.3 * (f.beat - 4.0).cos().abs() } else { 1.0 };
        let (up, lo) = (wide(&k.up, s) * f.long * fold, wide(&k.down, s) * f.long * fold);
        let back = |from: f32, to: f32, tall: f32| {
            let u = ((s - from) / (to - from)).clamp(0.0, 1.0);
            (u * std::f32::consts::PI).sin() * tall * f.long * (1.0 - f.roll * 0.7)
        };
        let (crest, keel) = (back(0.30, 0.62, 0.075), back(0.58, 0.76, 0.05));
        let mut j = -(up + crest);
        while j <= lo + keel {
            let v = if j < 0.0 { j / up.max(0.5) } else { j / lo.max(0.5) };
            let q = (p + down * j).floor();
            j += 0.5;
            if fin && v.abs() < (s - TAIL) / (1.0 - TAIL) * 0.6 - 0.15 {
                continue;
            }
            let bit = |salt: i32| {
                hash2((s * 24.0) as i32 + salt, (v * 5.0) as i32 + i32::from(id) * 7).is_multiple_of(7)
            };
            let lit = v + f.roll * 1.1;
            let mut c = if fin || v.abs() > 1.05 {
                k.skin[3]
            } else if lit < -0.3 {
                k.skin[0]
            } else if lit < 0.42 {
                k.skin[1]
            } else {
                // Turned to the light a belly gleams, through the water as well.
                shade(k.skin[2], [255, 255, 246], f.roll * 0.5)
            };
            if !fin && lit < 0.1 && s > 0.2 && bit(3) {
                c = shade(c, [30, 26, 30], 0.35);
            }
            if id == item::TROUT && !fin && s > 0.18 && (0.0..0.3).contains(&v) {
                c = shade(c, [232, 140, 150], 0.7);
            }
            let glow = if fin || v.abs() > 1.05 || id == item::EMBERLING {
                k.glow
            } else if lit >= 0.42 {
                f.roll * 0.2
            } else {
                0.0
            };
            let c = shade(c, f.deep, f.murk * (1.0 - glow * 0.7));
            out.insert((q.y as i32, q.x as i32), (c, (glow * 100.0) as u8));
        }
        if i == (0.11 * n) as i32 {
            let eye = (p - down * up * 0.35).floor();
            out.insert((eye.y as i32, eye.x as i32), ([16, 14, 22], 0));
        }
        if id == item::MUDCAT && i == (0.04 * n) as i32 {
            // Whiskers, trailing down from the mouth.
            for w in 0..(f.long * 0.12) as i32 {
                let q = (p + down * (lo + w as f32) - Vec2::from_angle(f.nose) * w as f32 * 0.6).floor();
                out.insert((q.y as i32, q.x as i32), (shade(k.skin[0], f.deep, f.murk), 0));
            }
        }
    }
    out
}

/// Leaves only what shows of it in this place. Nothing does behind ground or ice, and a shape in the murk is nowhere
/// but in the water, or whatever else it swims in.
pub(super) fn seen(skin: &mut Skin, w: &World, murky: bool) {
    let tile = PX as i32;
    skin.retain(|&(y, x), _| {
        let (cx, cy) = (x.div_euclid(tile), y.div_euclid(tile));
        let level = i32::from(w.liquid(cx, cy).0) * tile / i32::from(FULL);
        if murky { level >= tile - y.rem_euclid(tile) } else { !w.solid(cx, cy) }
    });
}

/// The same, moved until all of it is within its bounds, and how far it was moved.
pub(super) fn body(id: ItemId, f: &Swim) -> (Skin, Vec2) {
    let skin = fill(id, f);
    let Some([left, top, right, bottom]) = f.bounds else { return (skin, Vec2::ZERO) };
    // Its dark edge takes a pixel all round.
    let (mut a, mut b) = (Vec2::MAX, Vec2::MIN);
    for &(y, x) in skin.keys() {
        let p = vec2(x as f32, y as f32);
        (a, b) = (a.min(p - 1.0), b.max(p + 2.0));
    }
    // What does not fit sticks out on both sides.
    let into = |a: f32, b: f32, least: f32, most: f32| match ((least - a).max(0.0), (b - most).max(0.0)) {
        (l, m) if l > 0.0 && m > 0.0 => (l - m) * 0.5,
        (l, m) => l - m,
    };
    let by = vec2(into(a.x, b.x, left, right), into(a.y, b.y, top, bottom)).round();
    if by == Vec2::ZERO {
        return (skin, by);
    }
    let (dx, dy) = (by.x as i32, by.y as i32);
    (skin.into_iter().map(|((y, x), c)| ((y + dy, x + dx), c)).collect(), by)
}

/// Draws the fish. In the air it has the dark edge everything in the world has, under the water it is a shape
/// in the murk.
pub(super) fn fish(out: &mut Batch, at: &Atlas, id: ItemId, f: &Swim, w: Option<&World>) {
    let (mut skin, _) = body(id, f);
    if let Some(w) = w {
        seen(&mut skin, w, f.murk > 0.0);
    }
    paint(out, at, &skin, f.murk);
}
pub(super) fn paint(out: &mut Batch, at: &Atlas, skin: &Skin, murk: f32) {
    if murk <= 0.0 {
        for &(y, x) in skin.keys() {
            for (dy, dx) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
                if !skin.contains_key(&(y + dy, x + dx)) {
                    let q = vec2((x + dx) as f32, (y + dy) as f32);
                    out.rect(at.white, q.x, q.y, 1.0, 1.0, Look::tint([26, 22, 32]));
                }
            }
        }
    }
    // Neighbours of one colour go out as one strip.
    let mut run: Option<((i32, i32), i32, Dab)> = None;
    let mut put = |r: ((i32, i32), i32, Dab)| {
        let ((y, x), n, (c, g)) = r;
        let look = Look { glow: f32::from(g) / 100.0, ..Look::tint(c) };
        out.rect(at.white, x as f32, y as f32, n as f32, 1.0, look);
    };
    for (&(y, x), &c) in skin {
        match &mut run {
            Some(((ry, rx), n, rc)) if *ry == y && *rx + *n == x && *rc == c => *n += 1,
            _ => {
                if let Some(r) = run.replace(((y, x), 1, c)) {
                    put(r);
                }
            }
        }
    }
    if let Some(r) = run {
        put(r);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::tile;
    use crate::sim::fishing::data;

    /// A shape under water shows in the water and nowhere else: not over the bank, the bed or the ice, nor over the
    /// surface. One in the air is only hidden by what is solid.
    #[test]
    fn a_shape_shows_only_in_the_water() {
        let mut w = World::empty(1);
        w.insert((0, 0), crate::sim::world::Region::empty());
        for x in 0..8 {
            w.put(x, 8, tile::SAND);
            w.set_liquid(x, 7, FULL, false);
            w.set_liquid(x, 6, 50, false);
        }
        w.put(3, 7, tile::SAND);
        w.put(6, 6, tile::LAKE_ICE);
        let tile = PX as i32;
        for (x, y) in [(3, 7), (2, 7), (5, 8), (6, 6), (2, 6), (4, 5)] {
            let mouth = vec2((x * tile) as f32 + 9.0, (y * tile) as f32 + 6.0);
            let f = Swim { at: mouth, long: 26.0, murk: 0.8, ..Swim::default() };
            let all = fill(item::MUDCAT, &f);
            let show = |murky: bool| {
                let mut s = all.clone();
                seen(&mut s, &w, murky);
                s
            };
            let cell = |p: &(i32, i32)| (p.1.div_euclid(tile), p.0.div_euclid(tile));
            for p in show(true).keys() {
                let (cx, cy) = cell(p);
                assert!(
                    cy == 7 && cx != 3 || cy == 6 && cx != 6 && p.0.rem_euclid(tile) >= 8,
                    "{x} {y}: {p:?}"
                );
            }
            assert!(show(false).keys().all(|p| !w.solid(cell(p).0, cell(p).1)));
            assert!(
                (x, y) != (2, 7) || show(true).len() > all.len() / 3,
                "nothing is left of it in the water"
            );
        }
    }

    /// However it bends and turns it stays one body of about the same size, and on its side it
    /// shows its pale belly.
    /// However it turns and beats about, no pixel of it is in the ground or in the bank, and none is cut off there.
    #[test]
    fn a_fish_stays_out_of_the_ground() {
        for d in &data().fish {
            for i in 0..200 {
                let t = i as f32;
                let free = Swim {
                    at: vec2(100.0 + t % 17.0, 40.0 + t % 30.0),
                    nose: t * 0.37,
                    long: 20.0 + t % 26.0,
                    beat: t * 0.9,
                    wag: 0.6,
                    curl: (t * 0.21).sin() * 0.5,
                    ..Swim::default()
                };
                let (on, by) = body(d.id, &Swim { bounds: Some([90.0, f32::MIN, f32::MAX, 50.0]), ..free });
                assert!(on.keys().all(|p| p.0 < 49 && p.1 > 90), "in the ground: {free:?}");
                assert_eq!(on.len(), fill(d.id, &free).len());
                assert!(by.x >= 0.0 && by.y <= 0.0, "moved by {by}");
            }
        }
    }

    #[test]
    fn a_fish_stays_whole_and_shows_its_belly() {
        for d in &data().fish {
            let size = |f: &Swim| fill(d.id, f).len() as f32;
            let calm = Swim { at: vec2(100.0, 60.0), long: 32.0, murk: 0.4, ..Swim::default() };
            let whole = size(&calm);
            assert!(whole > 120.0, "{whole}");
            for i in 0..60 {
                let t = i as f32;
                let f = Swim {
                    nose: t * 0.7,
                    beat: t * 1.3,
                    wag: (t * 0.37).sin().abs(),
                    curl: (t * 0.23).sin(),
                    ..calm
                };
                let s = fill(d.id, &f);
                assert!(
                    (0.6..1.5).contains(&(s.len() as f32 / whole)),
                    "{} of {whole} pixels, {f:?}",
                    s.len()
                );
                // From the nose every pixel can be reached over its neighbours.
                let mut seen = std::collections::BTreeSet::new();
                let mut todo: Vec<(i32, i32)> = s.keys().take(1).copied().collect();
                while let Some((y, x)) = todo.pop() {
                    if s.contains_key(&(y, x)) && seen.insert((y, x)) {
                        todo.extend((-1..=1).flat_map(|a| (-1..=1).map(move |b| (y + a, x + b))));
                    }
                }
                assert!(seen.len() * 10 > s.len() * 9, "{} of {} hang together, {f:?}", seen.len(), s.len());
            }
            let pale = |roll: f32| {
                let s = fill(d.id, &Swim { roll, ..calm });
                s.values().map(|(c, _)| c.iter().map(|v| u32::from(*v)).sum::<u32>()).sum::<u32>() as f32
                    / s.len() as f32
            };
            assert!(pale(1.0) > pale(0.0) * 1.15, "{} to {}", pale(0.0), pale(1.0));
        }
    }
}
