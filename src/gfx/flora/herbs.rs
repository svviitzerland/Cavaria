//! What grows and lies on the ground: high grass, ferns, low bushes, flowers, stones, fallen twigs. Mere looks, low and
//! behind everybody. Only high grass and wildflowers that the world has are things to take, and those stand out.
use super::grow::{dice, lerp};
use super::sheet::{Dab, rgb, smooth};
use super::sod::{Bed, Blade, Ground, Guest, Lie, between, lit};
use super::sorts::{Bloom, Flower, Herb, Plant};
use crate::sim::rng::Rng;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::TAU;

/// Art pixels a plant may reach beyond the columns the grass is taken from.
const REACH: i32 = 8;

/// Everything on one tile and what reaches over from beside it.
pub fn grow(bed: &mut Bed) {
    if bed.sod.ground != Ground::Other {
        meadow(bed);
        for (i, p) in bed.land.plants.iter().enumerate() {
            plants(bed, p, 100 + i as i32 * 8);
        }
        for (i, f) in bed.land.flowers.iter().enumerate() {
            flowers(bed, f, 200 + i as i32 * 8);
        }
    }
    let cols = bed.columns();
    for x in cols.start.div_euclid(16)..=cols.end.div_euclid(16) {
        match bed.lie(x * 16) {
            Lie::Level(Guest::Grass) => tall(bed, x),
            Lie::Level(Guest::Flower) => wild(bed, x),
            _ => {}
        }
    }
}

/// High grass, in wide patches, and a single blade between them.
fn meadow(bed: &mut Bed) {
    let m = bed.land.meadow;
    for c in bed.columns() {
        let Lie::Level(guest) = bed.lie(c) else { continue };
        let much = smooth(1.0 - m.share - 0.12, 1.0 - m.share + 0.12, bed.wave(c, 97, 60));
        // Little of it where something stands.
        let much = if guest == Guest::Thing { 0.0 } else { much };
        for row in 0..2 {
            let salt = 61 + row * 3;
            if bed.die(c, salt) > 0.07 + 0.55 * much {
                continue;
            }
            let k = (0.35 + 0.65 * much) * (0.42 * bed.rich(c) + 0.58 * bed.die(c, salt + 1) + 0.12);
            let hue = bed.hue(c, bed.die(c, salt + 2)).map(|v| v * (0.80 + 0.14 * row as f32));
            let bow = bed.die(c, salt + 2) * 1.5 - 0.75;
            bed.blade(Blade { at: c, root: 0, high: lerp(m.low, m.high, k), bow, z: row as f32 * 7.0, hue });
        }
    }
}

/// High grass that can be cut: a full tuft, higher than all around it.
fn tall(bed: &mut Bed, x: i32) {
    let r = &mut dice(bed.sod.seed ^ x as u32, 7);
    for k in 0..26 {
        let off = (r.f() + r.f() + r.f()) / 3.0 * 2.0 - 1.0;
        let high = bed.land.meadow.tuft * r.range(0.62, 1.0) * (1.0 - 0.45 * off.abs());
        let at = x * 16 + 8 + (off * 8.5).round() as i32;
        let hue = bed.hue(at, r.f()).map(|v| v * (0.86 + 0.01 * k as f32));
        bed.blade(Blade {
            at,
            root: 0,
            high,
            bow: off * 0.75 + r.range(-0.25, 0.25),
            z: 9.0 + k as f32 * 0.05,
            hue,
        });
    }
}

/// Wildflowers that can be picked: larger and brighter than those that are only there to be seen.
fn wild(bed: &mut Bed, x: i32) {
    let r = &mut dice(bed.sod.seed ^ x as u32, 8);
    let own = bed.wither(rgb(*r.pick(&bed.land.wild)), 0.8);
    for k in 0..r.int(3, 6) {
        let at = x * 16 + 3 + k * 3 + r.int(0, 2);
        let (high, bow) = (r.range(7.0, 13.0), r.range(-0.35, 0.35));
        let hue = bed.hue(at, 1.0);
        let z = 10.0 + k as f32;
        bed.blade(Blade { at, root: 0, high, bow, z, hue });
        let top = (at + (0.5 + bow * high * 0.5).floor() as i32, high as i32);
        for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, 1), (0, -1), (-1, 1), (1, 1), (0, 2)] {
            let heart = (dx, dy) == (0, 0);
            let own = if heart { rgb([250, 226, 130]) } else { own * if dy < 0 { 0.78 } else { 1.0 } };
            let beam = lit(vec3(dx as f32 * 0.4, 0.5, 0.7), 1.0);
            bed.dot(top.0 + dx, top.1 + dy, Dab { z: z + 0.5, own, beam, face: Vec2::ZERO, beat: 1 });
        }
        // Leaves at the foot.
        for (side, up) in [(-1, 1), (1, 2)] {
            for d in 1..3 {
                let beam = lit(vec3(side as f32 * 0.4, 0.7, 0.5), 0.7);
                let own = between(hue, 0.6);
                bed.dot(at + side * d, up + d / 2, Dab { z, own, beam, face: Vec2::ZERO, beat: 1 });
            }
        }
    }
}

/// All plants of one sort: they stand in drifts.
fn plants(bed: &mut Bed, p: &Plant, salt: i32) {
    let (cell, cols) = (p.every, bed.columns());
    for k in (cols.start - REACH).div_euclid(cell) - 1..=(cols.end + REACH).div_euclid(cell) {
        let at = k * cell + (bed.die(k, salt) * cell as f32) as i32;
        if bed.die(k, salt + 1) >= p.share * smooth(0.36, 0.60, bed.wave(at, p.drift, salt + 2)) {
            continue;
        }
        let size = lerp(p.size.0, p.size.1, bed.die(k, salt + 3));
        let half = (size * p.what.half()).ceil() as i32;
        if !bed.room(at - half, at + half) {
            continue;
        }
        let r = &mut dice(bed.sod.seed ^ (salt as u32) << 24, k as u32);
        let green = bed.hue(at, r.f());
        // Stone and dead wood know no year.
        let most = if matches!(p.what, Herb::Stone | Herb::Twig | Herb::Briar) { 0.0 } else { 0.7 };
        let own = p.hue.map_or(green, |t| t.hues().map(|v| bed.wither(v, most)));
        match p.what {
            Herb::Fern => fern(bed, at, size, own, r),
            Herb::Bush => bush(bed, at, size, own, r),
            Herb::Leaves => leaves(bed, at, size, own, r),
            Herb::Heather => heather(bed, at, size, own, r),
            Herb::Tuft => tuft(bed, at, size, own, r),
            Herb::Stalk => stalk(bed, at, size, own, r),
            Herb::Briar => briar(bed, at, size, own, r),
            Herb::Twig => twig(bed, at, size, own, r),
            Herb::Stone => pebble(bed, (at, 0), vec2(size, size * r.range(0.5, 0.8)), own[1], 3.0),
        }
    }
}

/// A stone, half in the ground. The larger ones wear moss.
pub fn pebble(bed: &mut Bed, (at, up): (i32, i32), r: Vec2, own: Vec3, z: f32) {
    let seed = bed.sod.seed;
    let mossy = r.x > 3.0 && bed.die(at, 41) < bed.land.moss;
    for dx in -(r.x.ceil() as i32)..=r.x.ceil() as i32 {
        let lump = 1.0 - 0.22 * bed.die(at + dx.div_euclid(2), 42);
        for dy in -(r.y.ceil() as i32)..=r.y.ceil() as i32 {
            let p = vec2(dx as f32 / r.x, dy as f32 / (r.y * lump));
            let q = 1.0 - p.length_squared();
            if q < 0.0 || up == 0 && dy < 0 {
                continue;
            }
            let n = vec3(p.x, p.y, q.sqrt());
            let vein = super::sheet::hash(at + dx.div_euclid(2), dy.div_euclid(2) + 60, seed);
            let top = p.y + 0.25 * vein > 0.55;
            let own = if mossy && top { bed.moss(at + dx, dy) } else { own * (0.84 + 0.26 * vein) };
            let d = Dab { z: z + q, own, beam: lit(n, 0.95), face: vec2(p.x, p.y) * 0.7, beat: 0 };
            bed.dot(at + dx, up + dy, d);
        }
    }
}

/// Fronds that rise from one root and bow to the ground, with leaflets on both sides of the rib.
fn fern(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    let n = r.int(5, 8);
    for k in 0..n {
        let a = lerp(-1.40, 1.40, (k as f32 + r.range(0.2, 0.8)) / n as f32);
        let (long, near, young) = (size * r.range(0.82, 1.12), r.range(0.0, 2.0), r.range(-0.22, 0.18));
        let steps = (long * 1.25) as i32 + 1;
        let path = |q: f32| vec2(a.sin() * q, a.cos() * 0.92 * q + 0.36 * (q - 1.55 * q * q)) * long;
        for j in 1..=steps {
            let q = j as f32 / steps as f32;
            let (p, way) = (path(q), (path(q) - path(q - 0.1)).normalize_or_zero());
            // Leaflets stand in rows: every other step is a gap.
            let leaf = if j % 2 == 0 { 0.6 + (1.0 - q).powf(0.7) * size * 0.17 } else { 0.0 };
            for s in -(leaf.round() as i32)..=leaf.round() as i32 {
                let to = p + vec2(-way.y, way.x) * s as f32;
                let n = vec3(way.x * 0.4 - way.y * s as f32 * 0.15, 0.7, 0.55);
                let beam = lit(n.normalize_or_zero(), 0.40 + 0.60 * smooth(0.0, 0.55, q));
                let own = between(hue, 0.30 + 0.50 * q + young + if s == 0 { 0.12 } else { 0.0 });
                let d = Dab { z: 3.0 + near + q * 0.8, own, beam, face: vec2(way.x * 0.3, 0.3), beat: 2 };
                bed.dot(at + to.x.round() as i32, to.y.round() as i32, d);
            }
        }
    }
}

/// A low bush: dark inside, with sprays of leaves that catch the light.
fn bush(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    let (wide, high) = (size, size * r.range(0.95, 1.25));
    let mid = high * 0.46;
    for dx in -(wide as i32)..=wide as i32 {
        for up in 0..high as i32 {
            let p = vec2(dx as f32 / (wide * 0.80), (up as f32 - mid) / (high * 0.44));
            if p.length_squared() + 0.35 * bed.die(at + dx, 70 + up) < 1.0 {
                let d = Dab {
                    z: 3.0,
                    own: between(hue, 0.22),
                    beam: lit(vec3(0.0, 0.2, 0.9), 0.62),
                    face: Vec2::ZERO,
                    beat: 3,
                };
                bed.dot(at + dx, up, d);
            }
        }
    }
    for _ in 0..(wide * high * 0.80) as i32 {
        let (a, far) = (r.range(0.0, TAU), r.f().sqrt());
        let p = vec2(a.cos(), a.sin()) * far;
        let deep = (1.0 - far * far).sqrt();
        let (x, y) = (at + (p.x * wide).round() as i32, (mid + p.y * high * 0.52).round() as i32);
        if y < 0 {
            continue;
        }
        let open = 0.30 + 0.70 * smooth(-0.9, 0.7, p.y + 0.35 * deep);
        let beam = lit(vec3(p.x, p.y, deep), open);
        let own = between(hue, 0.12 + 0.60 * open + r.range(-0.12, 0.18));
        let d = Dab { z: 4.0 + deep * 1.6 + r.range(0.0, 0.9), own, beam, face: p * 0.6, beat: 3 };
        let way = if r.chance(0.5) { 1 } else { -1 };
        for (i, j) in [(0, 0), (way, 0), (0, 1)] {
            bed.dot(x + i, y + j, Dab { own: own * if j == 1 { 1.08 } else { 1.0 }, ..d });
        }
    }
}

/// Broad leaves close to the ground.
fn leaves(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    for k in 0..r.int(4, 8) {
        let a = r.range(-1.25, 1.25);
        let long = size * r.range(0.7, 1.1);
        for j in 0..=long as i32 {
            let q = j as f32 / long;
            let half = ((q * 3.1).sin() * size * 0.20).round() as i32;
            let (x, y) = (a.sin() * long * q, a.cos() * long * 0.8 * q + 0.6 * q);
            for s in -half..=half {
                let own = between(hue, 0.30 + 0.45 * q) * if s == 0 && half > 0 { 1.12 } else { 1.0 };
                let beam = lit(vec3(a.sin() * 0.6, 0.6, 0.5), 0.45 + 0.55 * q);
                let d = Dab { z: 3.5 + k as f32 * 0.3, own, beam, face: vec2(a.sin() * 0.4, 0.3), beat: 2 };
                bed.dot(
                    at + (x + s as f32 * a.cos()).round() as i32,
                    (y - s as f32 * a.sin()).round() as i32,
                    d,
                );
            }
        }
    }
}

/// A cushion of heather: short stems, and blossom on all of them.
fn heather(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    let green = bed.land.green.hues();
    let half = size as i32;
    for dx in -half..=half {
        let round = (1.0 - (dx as f32 / (size + 0.8)).powi(2)).max(0.0).sqrt();
        let high = (size * 0.86 * round * r.range(0.78, 1.12)).max(1.0);
        for up in 0..=high as i32 {
            let q = up as f32 / high;
            let bloom = q > 0.42 + r.range(-0.18, 0.2);
            let own = if bloom {
                between(hue, 0.15 + 0.75 * q + r.range(-0.15, 0.15))
            } else {
                green[0] * (0.7 + 0.5 * q)
            };
            let beam = lit(vec3(dx as f32 / size * 0.7, 0.4 + 0.3 * q, 0.6), 0.35 + 0.65 * q);
            let d = Dab { z: 4.0 + round, own, beam, face: vec2(dx as f32 / size * 0.5, 0.3), beat: 1 };
            bed.dot(at + dx, up, d);
        }
    }
}

/// Long narrow blades from one root that bow over: beach grass, sedge.
fn tuft(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    for k in 0..r.int(11, 18) {
        let (side, long) = (r.f() + r.f() - 1.0, size * r.range(0.65, 1.1));
        let steps = (long * 1.5) as i32;
        for j in 0..=steps {
            let q = j as f32 / steps as f32;
            let x = side * long * (0.35 * q + 0.55 * q * q) + side * 2.0;
            let y = long * (1.0 - 0.35 * side.abs()) * (1.35 * q - 0.55 * (0.6 + side.abs()) * q * q);
            let beam = lit(vec3(side * 0.5, 0.5, 0.7), 0.32 + 0.68 * q);
            let own = between(hue, 0.12 + 0.75 * q);
            let d = Dab {
                z: 4.0 + k as f32 * 0.2,
                own,
                beam,
                face: vec2(side * 0.3, 0.2),
                beat: 1 + (k & 3) as u8,
            };
            bed.dot(at + x.round() as i32, y.round() as i32, d);
        }
    }
}

/// Dry stalks of last summer, with the heads that held the seeds.
fn stalk(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    for _ in 0..r.int(2, 5) {
        let (at, high, bow) = (at + r.int(-4, 5), size * r.range(0.65, 1.1), r.range(-0.4, 0.4));
        bed.blade(Blade { at, root: 0, high, bow, z: 5.0, hue });
        let top = |up: f32| at + (0.5 + bow * high * 0.5 * (up / high) * (up / high)).floor() as i32;
        for (k, up) in [high, high - 2.0, high - 4.0].into_iter().enumerate() {
            let side = [0, 1, -1][k];
            for dx in [side, side * 2] {
                let lie = Dab {
                    z: 6.0,
                    own: hue[0] * 0.85,
                    beam: lit(vec3(0.0, 0.4, 0.8), 0.8),
                    face: Vec2::ZERO,
                    beat: 1,
                };
                bed.dot(top(up) + dx, up as i32, lie);
            }
        }
    }
}

/// Thin bare twigs that fork.
fn briar(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    for _ in 0..r.int(4, 7) {
        let (mut p, mut a) = (vec2(r.range(-2.0, 2.0), 0.0), r.range(-0.9, 0.9));
        let long = size * r.range(0.7, 1.1);
        for j in 0..(long * 1.4) as i32 {
            let q = j as f32 / (long * 1.4);
            if r.chance(0.16) {
                a += if a > 0.0 { -r.range(0.5, 1.0) } else { r.range(0.5, 1.0) };
            }
            p += vec2(a.sin(), a.cos()) * 0.75;
            let own = between(hue, 0.2 + 0.5 * q);
            let d =
                Dab { z: 4.0, own, beam: lit(vec3(a.sin() * 0.5, 0.4, 0.7), 0.8), face: Vec2::ZERO, beat: 4 };
            bed.dot(at + p.x.round() as i32, p.y.round() as i32, d);
        }
    }
}

/// A fallen branch with what is left of its side twigs.
fn twig(bed: &mut Bed, at: i32, size: f32, hue: [Vec3; 3], r: &mut Rng) {
    let (slope, side) = (r.range(-0.10, 0.10), if r.chance(0.5) { 1.0 } else { -1.0 });
    let half = size as i32;
    for dx in -half..=half {
        let q = (dx as f32 * side / size + 1.0) * 0.5;
        let y = (1.0 + slope * dx as f32 + 0.8 * (q * 5.0).sin()).max(0.0) as i32;
        let thick = if q < 0.6 { 2 } else { 1 };
        for k in 0..thick {
            let light = if k == thick - 1 { 0.9 } else { 0.45 };
            let own = between(hue, 0.3 + 0.4 * bed.die(at + dx.div_euclid(3), 43));
            let d = Dab { z: 3.0, own, beam: lit(vec3(0.0, 0.7, 0.6), light), face: vec2(0.0, 0.4), beat: 0 };
            bed.dot(at + dx, y + k, d);
        }
        if q > 0.3 && dx.rem_euclid(5) == 2 {
            for j in 1..r.int(2, 5) {
                let d = Dab {
                    z: 2.9,
                    own: hue[1],
                    beam: lit(vec3(0.3, 0.4, 0.8), 0.7),
                    face: Vec2::ZERO,
                    beat: 0,
                };
                bed.dot(at + dx + (j as f32 * 0.7 * side) as i32, y + thick + j - 1, d);
            }
        }
    }
}

/// Flowers of one sort, many together, few around them.
fn flowers(bed: &mut Bed, f: &Flower, salt: i32) {
    const CELL: i32 = 5;
    let cols = bed.columns();
    let [_, turned, bare, bloom] = bed.year();
    let open = (0.4 + 0.6 * bloom) * (1.0 - bare.max(turned));
    for k in (cols.start - 6).div_euclid(CELL)..=(cols.end + 6).div_euclid(CELL) {
        let at = k * CELL + (bed.die(k, salt) * CELL as f32) as i32;
        let much = smooth(1.0 - f.share - 0.10, 1.0 - f.share + 0.14, bed.wave(at, f.drift, salt + 1));
        if bed.die(k, salt + 2) >= 0.62 * much * open || !bed.room(at - 2, at + 2) {
            continue;
        }
        let high = lerp(f.high.0, f.high.1, 0.4 * bed.rich(at) + 0.6 * bed.die(k, salt + 3));
        let bow = bed.die(k, salt + 4) * 0.9 - 0.45;
        let z = 6.0 + bed.die(k, salt + 5) * 2.0;
        let hue = bed.hue(at, 1.0);
        bed.blade(Blade { at, root: 0, high, bow, z, hue });
        let bend = |up: f32| at + (0.5 + bow * high * 0.5 * (up / high) * (up / high)).floor() as i32;
        let (petal, eye) = (rgb(f.petal) * (0.90 + 0.16 * bed.die(k, salt + 6)), rgb(f.eye));
        let mut put = |c: i32, up: i32, own: Vec3, shade: f32| {
            let beam = lit(vec3(0.0, 0.6, 0.75), shade);
            bed.dot(c, up, Dab { z: z + 0.5, own, beam, face: Vec2::ZERO, beat: 1 + (at & 3) as u8 });
        };
        let (x, y) = (bend(high), high as i32);
        match f.form {
            Bloom::Daisy => {
                for (i, j) in [(-1, 0), (1, 0), (0, 1)] {
                    put(x + i, y + j, petal, 1.0);
                }
                put(x, y, eye, 1.0);
            }
            Bloom::Cup => {
                put(x, y, petal * 0.86, 0.8);
                put(x + 1, y, petal * 0.86, 0.8);
                put(x, y + 1, petal, 1.0);
                put(x + 1, y + 1, eye, 1.0);
            }
            Bloom::Nod => {
                for (i, d) in [(1, 1), (-1, 2), (1, 4)] {
                    put(bend(high - d as f32) + i, y - d, petal, 0.9);
                    put(bend(high - d as f32) + i, y - d - 1, eye, 0.7);
                }
            }
            Bloom::Spike => {
                for d in 0..(high * 0.55) as i32 {
                    let side = if d % 2 == 0 { 1 } else { -1 };
                    let own = petal.lerp(eye, d as f32 / (high * 0.55));
                    put(
                        bend(high - d as f32) + if d == 0 { 0 } else { side },
                        y - d,
                        own,
                        1.0 - 0.05 * d as f32,
                    );
                }
            }
            Bloom::Plate => {
                for i in -2..=2_i32 {
                    put(x + i, y + i32::from(i.abs() < 2), petal, 1.0);
                }
                put(x - 1, y, eye, 0.7);
                put(x + 1, y, eye, 0.7);
            }
            Bloom::Wool => {
                for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1), (0, -1)] {
                    put(x + i, y + j, petal, if j < 0 { 0.7 } else { 1.0 });
                }
            }
        }
    }
}
