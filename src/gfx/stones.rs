//! Natural ground: large calm faces of rock and earth in soft light from above. Every material is one
//! square that joins with itself. It is laid out as a height first and shaded from that, so faces,
//! cracks and colour agree with each other and with the light that falls on them in the world.
use super::canvas::{Canvas, Rgb, mix};
use crate::sim::db::tile::{
    AMBERROCK, ASH, BARKSTONE, CHIMESTONE, CLAY, CLOUDSTONE, DIRT, DROWNSTONE, EMBERROCK, FARMSOIL,
    FROSTSTONE, GRANITE, GRASS, HUSHSTONE, ICE, MOSSLOAM, OBSIDIAN, RUBBLE, RUSTSTONE, SALTSTONE, SAND,
    SANDSTONE, SNOW, STONE, THREADSTONE,
};
use crate::sim::db::{TileId, tile_def};
use crate::sim::rng::hash2;

/// Texels per side: eight tiles.
pub const SIDE: i32 = 128;
const S: f32 = SIDE as f32;

/// One value per texel of the square.
struct Field(Vec<f32>);

impl Field {
    fn new(f: impl Fn(f32, f32) -> f32) -> Self {
        Field((0..SIDE * SIDE).map(|i| f((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5)).collect())
    }
    fn at(&self, x: i32, y: i32) -> f32 {
        self.0[(y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize]
    }
    /// The mean of the square of texels around each one.
    fn blur(&self, r: i32) -> Self {
        let n = (r * 2 + 1) as f32;
        let run = |f: &Field, dx: i32, dy: i32| {
            Field(
                (0..SIDE * SIDE)
                    .map(|i| (-r..=r).map(|k| f.at(i % SIDE + dx * k, i / SIDE + dy * k)).sum::<f32>() / n)
                    .collect(),
            )
        };
        run(&run(self, 1, 0), 0, 1)
    }
}

fn unit(h: u32, k: u32) -> f32 {
    (h >> k & 255) as f32 / 255.0
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Soft noise from 0 to 1 with so many cells across and down.
fn noise(x: f32, y: f32, across: i32, down: i32, seed: i32) -> f32 {
    let (fx, fy) = (x / S * across as f32, y / S * down as f32);
    let (ix, iy) = (fx.floor(), fy.floor());
    let g = |a: i32, b: i32| {
        let h = hash2(
            (ix as i32 + a).rem_euclid(across) + seed * 131,
            (iy as i32 + b).rem_euclid(down) + seed * 17,
        );
        (h & 0xffff) as f32 / 65535.0
    };
    let (sx, sy) = (smooth(fx - ix), smooth(fy - iy));
    let top = g(0, 0) + (g(1, 0) - g(0, 0)) * sx;
    let low = g(0, 1) + (g(1, 1) - g(0, 1)) * sx;
    top + (low - top) * sy
}
/// The noise that bends the outline of the ground and the borders in it (sprite.wgsl): two that change over 8 pixels and
/// two over 2, side by side. 256 pixels across, 128 down, and it goes on past every side.
pub fn grain() -> Vec<[u8; 4]> {
    let at = |i: i32| ((i % (2 * SIDE)) as f32 * 0.5, (i / (2 * SIDE)) as f32);
    let four = |(x, y)| [(32, 1), (32, 2), (128, 3), (128, 4)].map(|(n, k)| noise(x, y, n, n / 2, 90 + k));
    (0..2 * SIDE * SIDE).map(|i| four(at(i)).map(|v| (v * 255.0) as u8)).collect()
}
/// Three sizes of soft noise on top of each other, -1 to 1.
fn rough(x: f32, y: f32, across: i32, down: i32, seed: i32) -> f32 {
    let n = |k: i32| noise(x, y, across * k, down * k, seed + k) - 0.5;
    (n(1) + n(2) * 0.5 + n(4) * 0.25) * 1.15
}

/// Where a spot lies on broken rock.
struct Spot {
    /// Height of the face there, from its own place and lean.
    z: f32,
    /// Texels to the edge of the face, and the way straight in from it.
    inside: f32,
    way: [f32; 2],
    /// The random bits of the face.
    bits: u32,
}
/// Rock broken into faces of uneven size.
struct Faces {
    across: i32,
    down: i32,
    /// Middle, size, height and lean of each.
    list: Vec<([f32; 3], f32, [f32; 2], u32)>,
}
impl Faces {
    /// `lean` tilts faces, `step` sets one before the other.
    fn new(across: i32, down: i32, lean: f32, step: f32, seed: i32) -> Self {
        let list = (0..across * down).map(|i| {
            let h = hash2(i % across + seed * 71, i / across + seed * 37);
            let k = hash2(h as i32, seed);
            let tilt = [(unit(k, 0) - 0.5) * 2.0 * lean, (unit(k, 8) - 0.5) * 2.0 * lean];
            ([unit(h, 0), unit(h, 8), unit(h, 16) * 0.4], (k >> 16 & 3) as f32 / 3.0 * step, tilt, k)
        });
        Faces { across, down, list: list.collect() }
    }
    fn at(&self, x: f32, y: f32) -> Spot {
        let (sx, sy) = (S / self.across as f32, S / self.down as f32);
        let (fx, fy) = (x / sx, y / sy);
        let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
        let (mut top, mut next) = ((f32::MIN, 0usize, [0.0f32; 2]), (f32::MIN, 0usize, [0.0f32; 2]));
        for j in iy - 2..=iy + 2 {
            for i in ix - 2..=ix + 2 {
                let n = (j.rem_euclid(self.down) * self.across + i.rem_euclid(self.across)) as usize;
                let [cx, cy, size] = self.list[n].0;
                let (dx, dy) = (fx - i as f32 - cx, fy - j as f32 - cy);
                let near = (size - dx * dx - dy * dy, n, [dx * sx, dy * sy]);
                if near.0 > top.0 {
                    (next, top) = (top, near);
                } else if near.0 > next.0 {
                    next = near;
                }
            }
        }
        // How fast the lead over the next face shrinks towards the edge between them.
        let slope = [(next.2[0] - top.2[0]) / sx / sx, (next.2[1] - top.2[1]) / sy / sy];
        let fall = slope[0].hypot(slope[1]).max(0.0005);
        let inside = (top.0 - next.0) / fall * 0.5;
        let won = (top.1, top.2[0], top.2[1]);
        let (_, z, tilt, bits) = self.list[won.0];
        Spot { z: z + tilt[0] * won.1 + tilt[1] * won.2, inside, way: slope.map(|s| s / fall), bits }
    }
}

/// A colour so many tones lighter or darker, in half steps. Shadows are a little cooler, lights warmer.
fn tone_of(c: Rgb, shadow: Rgb, tone: f32) -> Rgb {
    let d = (tone.clamp(-4.0, 4.0) * 2.0).round() * 0.5;
    if d < 0.0 { mix(c, shadow, -d * 0.115) } else { mix(c, [255, 240, 214], d * 0.055) }
}
const NIGHT: Rgb = [22, 16, 44];

/// What a texel gets besides the light on its height.
#[derive(Clone, Copy, Default)]
struct Mark {
    /// Tones lighter or darker.
    tone: f32,
    glow: u8,
    tint: Option<Rgb>,
}

/// Shades a height: light from above and a little from the left, shade in hollows and under ledges.
fn shade(col: Rgb, shadow: Rgb, light: f32, z: &Field, mark: impl Fn(i32, i32) -> Mark) -> Canvas {
    let (soft, low) = (z.blur(1), z.blur(5));
    let mut c = Canvas::new(SIDE, SIDE);
    c.wrap = SIDE;
    for y in 0..SIDE {
        for x in 0..SIDE {
            let i = (y * SIDE + x) as usize;
            let up = (soft.at(x, y + 1) - soft.at(x, y - 1)).clamp(-0.6, 0.4);
            let left = (soft.at(x + 1, y) - soft.at(x - 1, y)).clamp(-0.5, 0.4);
            let hollow = (z.at(x, y) - low.at(x, y)).clamp(-1.4, 0.7);
            // What stands out above keeps the light off. It comes a little from the left.
            let over = (2..=9).map(|k| soft.at(x - (k * 2 + 2) / 5, y - k) - soft.at(x, y) - k as f32 * 0.16);
            let under = over.fold(0.0f32, f32::max).min(1.4);
            let m = mark(x, y);
            let tone = light * (up * 2.6 + left * 1.2 + hollow * 0.7 - under * 0.9) + m.tone;
            let t = tone_of(m.tint.unwrap_or(col), shadow, tone);
            c.rgba[i] = [t[0], t[1], t[2], 255];
            c.z[i] = soft.at(x, y) * 0.8;
            c.glow[i] = m.glow;
        }
    }
    c
}

/// How a rock breaks and weathers.
struct Rock {
    /// Faces across and down the square, how much they lean and how far one stands before another.
    faces: (i32, i32),
    lean: f32,
    step: f32,
    /// How far their edges wander, in texels, and how round they are worn.
    warp: f32,
    worn: f32,
    /// How much of the rock is broken into smaller faces, 0 to 1.
    broken: f32,
    /// How many beds lie on each other, and how much they differ in tone.
    beds: i32,
    bed: f32,
    /// Slow patches of lighter and darker stone, and fine unevenness.
    patch: f32,
    fine: f32,
    /// Cracks along the edges: 0 none, 1 everywhere. And how deep.
    cracks: f32,
    groove: f32,
    /// How strongly the light from above models it, and what its shadows drift to.
    light: f32,
    shadow: Rgb,
}

const PLAIN: Rock = Rock {
    faces: (3, 4),
    lean: 0.10,
    step: 1.8,
    warp: 12.0,
    worn: 0.7,
    broken: 0.45,
    beds: 0,
    bed: 0.0,
    patch: 1.0,
    fine: 0.25,
    cracks: 0.35,
    groove: 0.9,
    light: 0.65,
    shadow: NIGHT,
};

/// What the painter of a rock knows of a texel when it colours it.
struct Bit {
    x: f32,
    y: f32,
    /// Light side up, from about -1 to 1.
    up: f32,
    /// On a crack.
    crack: bool,
}

fn rock(col: Rgb, r: &Rock, seed: i32, hue: impl Fn(&Bit) -> Mark) -> Canvas {
    let big = Faces::new(r.faces.0, r.faces.1, r.lean, r.step, seed);
    let small = Faces::new(r.faces.0 * 2 + 1, r.faces.1 * 2 + 1, r.lean, r.step * 0.6, seed + 9);
    let bent =
        |x: f32, y: f32| [x + rough(x, y, 5, 5, seed + 1) * r.warp, y + rough(x, y, 5, 5, seed + 2) * r.warp];
    // Cracks open and close along the edges, and the edges are worn round.
    let mut seen = Vec::with_capacity((SIDE * SIDE) as usize);
    let mut z = vec![];
    for i in 0..SIDE * SIDE {
        let (x, y) = ((i % SIDE) as f32 + 0.5, (i / SIDE) as f32 + 0.5);
        let [u, v] = bent(x, y);
        let (f, s) = (big.at(u, v), small.at(u, v));
        let broken = smooth((noise(x, y, 4, 4, seed + 7) - 1.0 + r.broken) * 5.0);
        let wide = (r.cracks - noise(x, y, 5, 5, seed + 5)) * 7.0;
        // Bending draws some places out. A crack stays as wide there as elsewhere, or it falls apart into dots.
        let drawn = || {
            let to = |[a, b]: [f32; 2]| (a - u) * f.way[0] + (b - v) * f.way[1];
            to(bent(x + 1.0, y)).hypot(to(bent(x, y + 1.0)))
        };
        let crack = wide > 0.0 && f.inside < 4.0 && f.inside < wide.clamp(0.75, 1.1) * drawn();
        // Some edges are worn round, others close without a mark.
        let open = smooth((noise(x, y, 4, 5, seed + 8) - 0.42) * 5.0);
        let worn = (smooth(f.inside / 6.0) + smooth(s.inside / 5.0) * 0.6 * broken - 1.0) * open;
        let fine = rough(x, y, 14, 14, seed + 3) * r.fine;
        z.push(f.z + s.z * broken + worn * r.worn + fine);
        seen.push((crack, f.bits));
    }
    let at = |x: i32, y: i32| seen[(y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize];
    // A crack goes on somewhere. One texel of it alone would be a speck.
    let crack = |x: i32, y: i32| {
        let near = (0..9).filter(|i| at(x + i % 3 - 1, y + i / 3 - 1).0);
        at(x, y).0 && near.count() > 1
    };
    let deep = |i: i32| if crack(i % SIDE, i / SIDE) { r.groove } else { 0.0 };
    let z = Field((0..).zip(z).map(|(i, z)| z - deep(i)).collect());
    shade(col, r.shadow, r.light, &z, |xi, yi| {
        let (x, y) = (xi as f32 + 0.5, yi as f32 + 0.5);
        let (crack, bits) = (crack(xi, yi), at(xi, yi).1);
        let mut tone = (unit(bits, 24) - 0.5) * 0.6 + rough(x, y, 3, 3, seed + 4) * r.patch * 1.3;
        if r.beds > 0 {
            let level = (y + rough(x, y, 3, 3, seed + 6) * 14.0) / S * r.beds as f32;
            let k = unit(hash2((level.floor() as i32).rem_euclid(r.beds), seed), 0) - 0.5;
            tone += k * 2.0 * r.bed;
        }
        let m = hue(&Bit { x, y, up: z.at(xi, yi + 2) - z.at(xi, yi - 2), crack });
        Mark { tone: tone + m.tone - if crack { r.groove } else { 0.0 }, ..m }
    })
}

/// Loose ground: soft lumps, slow patches and a stone here and there.
struct Earth {
    /// Lumps across and down, and how high they are.
    lumps: (i32, i32),
    high: f32,
    patch: f32,
    /// How many of the 64 places for a stone hold one, 0 to 1.
    stones: f32,
    /// Ripples down the square, and how high.
    ripples: (i32, f32),
    light: f32,
    shadow: Rgb,
}

fn earth(col: Rgb, e: &Earth, seed: i32, hue: impl Fn(&Bit) -> Mark) -> Canvas {
    // How far a spot is up a stone, 0 at its foot, and which one.
    let stone = |x: f32, y: f32| {
        let (fx, fy) = (x / 16.0, y / 16.0);
        let mut best = (0.0f32, 0u32);
        for j in fy.floor() as i32 - 1..=fy.floor() as i32 + 1 {
            for i in fx.floor() as i32 - 1..=fx.floor() as i32 + 1 {
                let h = hash2(i.rem_euclid(8) + seed * 53, j.rem_euclid(8) + seed * 29);
                if unit(h, 0) >= e.stones {
                    continue;
                }
                let (r, flat) = (2.0 + unit(h, 16) * unit(h, 16) * 4.5, 0.62 + unit(h, 4) * 0.3);
                let dx = x - (i as f32 + unit(h, 8)) * 16.0;
                let dy = (y - (j as f32 + unit(h, 24)) * 16.0) / flat + dx * (unit(h, 12) - 0.5) * 0.6;
                let up = 1.0 - (dx * dx + dy * dy) / (r * r) - noise(x, y, 32, 32, seed) * 0.3;
                if up > best.0 {
                    best = (up, h);
                }
            }
        }
        best
    };
    let z = Field::new(|x, y| {
        let wave = (y + rough(x, y, 3, 3, seed + 1) * 16.0) / S * e.ripples.0 as f32 * std::f32::consts::TAU;
        let ripple = wave.sin() * e.ripples.1 * noise(x, y, 4, 5, seed + 2);
        let lump = rough(x, y, e.lumps.0, e.lumps.1, seed + 3) * e.high;
        lump + ripple + stone(x, y).0.sqrt() * 1.6
    });
    shade(col, e.shadow, e.light, &z, |xi, yi| {
        let (x, y) = (xi as f32 + 0.5, yi as f32 + 0.5);
        let tone = rough(x, y, 3, 4, seed + 4) * e.patch * 1.5 + rough(x, y, 24, 24, seed + 5) * 0.35;
        let up = z.at(xi, yi + 2) - z.at(xi, yi - 2);
        let (on, bits) = stone(x, y);
        if on > 0.0 {
            let grey = mix(mix(col, [128, 122, 122], 0.45), [70, 62, 66], unit(bits, 20) * 0.35);
            return Mark { tone: 0.6, tint: Some(grey), ..Mark::default() };
        }
        let m = hue(&Bit { x, y, up, crack: false });
        Mark { tone: tone + m.tone, ..m }
    })
}

const SOIL: Earth = Earth {
    lumps: (9, 11),
    high: 1.7,
    patch: 1.0,
    stones: 0.24,
    ripples: (0, 0.0),
    light: 0.7,
    shadow: NIGHT,
};

/// Rock and earth as they lie, not something built.
pub fn natural(t: TileId) -> bool {
    matches!(
        t,
        DIRT | GRASS
            | SAND
            | SNOW
            | ASH
            | CLOUDSTONE
            | MOSSLOAM
            | STONE
            | CLAY
            | GRANITE
            | RUSTSTONE
            | EMBERROCK
            | CHIMESTONE
            | OBSIDIAN
            | FROSTSTONE
            | ICE
            | DROWNSTONE
            | AMBERROCK
            | HUSHSTONE
            | SANDSTONE
            | RUBBLE
            | THREADSTONE
            | SALTSTONE
            | BARKSTONE
    )
}

/// Earth that lies loose. It has no joints, and no hard line where it ends.
pub fn loose(t: TileId) -> bool {
    matches!(t, DIRT | GRASS | SAND | SNOW | ASH | CLOUDSTONE | MOSSLOAM)
}

/// A texel that outshines all around it would glitter alone. It takes the colour of the brightest one beside it.
fn dull(mut c: Canvas) -> Canvas {
    let was = c.rgba.clone();
    let at = |x: i32, y: i32| was[(y.rem_euclid(SIDE) * SIDE + x.rem_euclid(SIDE)) as usize];
    let light = |p: [u8; 4]| f32::from(p[0]) * 0.26 + f32::from(p[1]) * 0.60 + f32::from(p[2]) * 0.14;
    for (x, y) in (0..SIDE * SIDE).map(|i| (i % SIDE, i / SIDE)) {
        let around = (0..9).filter(|k| *k != 4).map(|k| at(x + k % 3 - 1, y + k / 3 - 1));
        let most = around.max_by(|a, b| light(*a).total_cmp(&light(*b))).unwrap_or_default();
        if light(at(x, y)) > light(most) * 1.08 {
            c.rgba[(y * SIDE + x) as usize] = most;
        }
    }
    c
}

/// Paints all of them by tile, shared out over the cores.
pub fn all() -> Vec<Option<Canvas>> {
    let n = crate::sim::db::db().tiles.len();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(vec![None; n]);
    let work = || loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if i >= n {
            break;
        }
        if let Some(c) = paint(i as TileId).map(dull) {
            done.lock().expect("no painter panics")[i] = Some(c);
        }
    };
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(1, usize::from).min(8) {
            s.spawn(work);
        }
    });
    done.into_inner().expect("no painter panics")
}

/// Paints a natural material, or nothing for one that is built.
fn paint(t: TileId) -> Option<Canvas> {
    let col = tile_def(if t == GRASS { DIRT } else { t }).color;
    let seed = i32::from(t);
    let plain = |r: Rock| rock(col, &r, seed, |_| Mark::default());
    let loose = |e: Earth| earth(col, &e, seed, |_| Mark::default());
    let tint = |c: Rgb| Mark { tint: Some(c), ..Mark::default() };
    Some(match t {
        DIRT | GRASS | FARMSOIL => loose(SOIL),
        SAND => {
            loose(Earth { lumps: (4, 7), high: 1.5, stones: 0.02, ripples: (11, 0.4), light: 0.6, ..SOIL })
        }
        // The inside of a drift, in the blue shade that the bright snow on top of it ends in (`turf.ron`).
        SNOW => {
            let e = Earth {
                lumps: (4, 6),
                high: 3.2,
                stones: 0.0,
                ripples: (9, 0.55),
                patch: 0.25,
                light: 0.7,
                shadow: [88, 124, 186],
            };
            earth([165, 188, 225], &e, seed, |_| Mark::default())
        }
        ASH => loose(Earth { lumps: (5, 9), high: 1.6, stones: 0.05, ripples: (9, 0.5), ..SOIL }),
        CLOUDSTONE => loose(Earth {
            lumps: (5, 6),
            high: 5.0,
            stones: 0.0,
            patch: 0.5,
            light: 0.8,
            shadow: [84, 104, 160],
            ..SOIL
        }),
        // Dark loam with cushions of moss, which glimmer a little by themselves.
        MOSSLOAM => {
            let e = Earth { lumps: (7, 8), high: 2.2, stones: 0.08, ..SOIL };
            let loam = mix(col, [66, 74, 84], 0.75);
            earth(loam, &e, seed, |b| {
                let m =
                    noise(b.x, b.y, 4, 5, seed + 9) + noise(b.x, b.y, 20, 20, seed + 8) * 0.3 + b.up * 0.16;
                let moss = smooth((m - 0.66) * 3.2);
                Mark {
                    tone: moss * 0.4,
                    glow: (moss * 36.0) as u8,
                    tint: Some(mix(loam, mix(col, [70, 104, 84], 0.35), moss)),
                }
            })
        }
        STONE => plain(Rock { faces: (2, 3), ..PLAIN }),
        CLAY => plain(Rock {
            faces: (2, 3),
            lean: 0.03,
            step: 0.5,
            beds: 6,
            bed: 0.5,
            cracks: 0.25,
            light: 0.6,
            broken: 0.0,
            ..PLAIN
        }),
        // Massive, with a grain of its own.
        GRANITE => rock(col, &Rock { faces: (3, 2), fine: 0.1, broken: 0.25, ..PLAIN }, seed, |b| Mark {
            tone: (noise(b.x, b.y, 42, 42, seed) - 0.5) * 1.0,
            ..Mark::default()
        }),
        // Flat plates: iron brown, with a bloom of fresh rust in places.
        RUSTSTONE => rock(col, &Rock { faces: (2, 4), beds: 5, bed: 0.3, ..PLAIN }, seed, |b| {
            let bloom =
                smooth((noise(b.x, b.y, 5, 5, seed + 11) + noise(b.x, b.y, 16, 16, seed) * 0.3 - 0.66) * 3.0);
            tint(mix(mix(col, [96, 66, 52], 0.35), [190, 112, 56], bloom * 0.5))
        }),
        // Columns that stood up as the melt cooled.
        EMBERROCK => rock(col, &Rock { faces: (5, 2), warp: 8.0, cracks: 0.45, ..PLAIN }, seed, |b| {
            // Only some cracks are hot, and the heat dies out along them.
            let hot = if b.crack { smooth((noise(b.x, b.y, 2, 2, seed + 12) - 0.52) * 4.0) } else { 0.0 };
            Mark { glow: (hot * 230.0) as u8, tint: Some(mix(col, [96, 28, 20], hot)), tone: hot * 1.4 }
        }),
        CHIMESTONE => plain(Rock {
            faces: (3, 3),
            lean: 0.17,
            step: 0.9,
            warp: 5.0,
            worn: 0.0,
            fine: 0.0,
            cracks: 0.15,
            ..PLAIN
        }),
        OBSIDIAN => plain(Rock {
            faces: (3, 3),
            lean: 0.26,
            step: 0.4,
            warp: 9.0,
            worn: 0.0,
            fine: 0.0,
            cracks: 0.0,
            broken: 0.3,
            patch: 0.4,
            light: 0.7,
            ..PLAIN
        }),
        FROSTSTONE => rock(col, &Rock { faces: (2, 3), worn: 0.3, warp: 8.0, ..PLAIN }, seed, |b| {
            tint(mix(col, [214, 230, 246], smooth(b.up * 1.2 - 0.4) * 0.25))
        }),
        ICE => rock(
            col,
            &Rock {
                faces: (2, 3),
                lean: 0.12,
                step: 0.0,
                worn: 0.0,
                fine: 0.0,
                groove: 0.0,
                broken: 0.2,
                light: 0.6,
                shadow: [36, 70, 130],
                ..PLAIN
            },
            seed,
            |b| Mark { tone: if b.crack { 2.6 } else { 0.0 }, glow: 14, tint: None },
        ),
        DROWNSTONE => plain(Rock {
            faces: (2, 4),
            lean: 0.05,
            worn: 1.2,
            cracks: 0.0,
            beds: 6,
            bed: 0.35,
            broken: 0.25,
            light: 0.55,
            ..PLAIN
        }),
        AMBERROCK => {
            rock(col, &Rock { faces: (2, 3), worn: 1.2, cracks: 0.1, patch: 0.6, ..PLAIN }, seed, |b| {
                let honey = smooth((noise(b.x, b.y, 5, 4, seed + 11) - 0.45) * 2.4);
                tint(mix(col, [214, 138, 52], honey * 0.4))
            })
        }
        HUSHSTONE => plain(Rock {
            faces: (2, 3),
            step: 0.9,
            broken: 0.0,
            cracks: 0.0,
            worn: 0.5,
            light: 0.45,
            patch: 0.5,
            ..PLAIN
        }),
        SANDSTONE => plain(Rock {
            faces: (1, 5),
            lean: 0.03,
            step: 1.2,
            warp: 8.0,
            beds: 13,
            bed: 0.7,
            broken: 0.2,
            cracks: 0.1,
            ..PLAIN
        }),
        RUBBLE => {
            plain(Rock { faces: (6, 7), worn: 1.8, step: 1.2, broken: 0.0, cracks: 0.9, warp: 5.0, ..PLAIN })
        }
        // Skeins laid beside each other and pressed to stone.
        THREADSTONE => rock(
            col,
            &Rock { faces: (1, 6), lean: 0.03, step: 1.0, worn: 1.6, cracks: 0.0, broken: 0.0, ..PLAIN },
            seed,
            |b| {
                let y = b.y + rough(b.x, b.y, 5, 5, seed + 2) * 12.0;
                Mark { tone: (noise(b.x, y, 4, 42, seed + 3) - 0.5) * 2.4, ..Mark::default() }
            },
        ),
        // Beds of old seas, white and rose.
        SALTSTONE => rock(
            col,
            &Rock {
                faces: (3, 3),
                lean: 0.12,
                step: 1.0,
                worn: 0.0,
                warp: 6.0,
                patch: 0.5,
                fine: 0.0,
                ..PLAIN
            },
            seed,
            |b| {
                let y = (b.y + rough(b.x, b.y, 2, 2, seed + 6) * 26.0) / S * 6.0;
                let rose = smooth((y * std::f32::consts::TAU).sin() * 0.8 + 0.2);
                tint(mix(mix(col, [236, 226, 226], 0.2), [196, 146, 146], rose * 0.2))
            },
        ),
        // Bark that turned to stone, plate beside plate.
        BARKSTONE => rock(
            col,
            &Rock { faces: (6, 2), worn: 1.6, warp: 10.0, step: 1.4, broken: 0.3, cracks: 0.5, ..PLAIN },
            seed,
            |b| {
                let x = b.x + rough(b.x, b.y, 5, 5, seed + 1) * 10.0;
                Mark { tone: (noise(x, b.y, 38, 4, seed + 3) - 0.5) * 1.5, ..Mark::default() }
            },
        ),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::db;

    /// Large quiet faces: little contrast, not one bright texel on its own, and no joint where a picture
    /// meets itself. The old pictures had up to 180 such texels in 64 x 64 and four times the contrast.
    #[test]
    fn rock_and_earth_are_calm() {
        let painted = all();
        for (t, d) in db().tiles.iter().enumerate() {
            let Some(c) = &painted[t] else {
                assert!(!natural(t as TileId), "{} has no picture", d.name);
                continue;
            };
            let light = Field::new(|x, y| {
                let c = c.rgba[(y as i32 * SIDE + x as i32) as usize];
                f32::from(c[0]) * 0.26 + f32::from(c[1]) * 0.60 + f32::from(c[2]) * 0.14
            });
            let mean = light.0.iter().sum::<f32>() / light.0.len() as f32;
            let spread = light.0.iter().map(|l| (l - mean).powi(2)).sum::<f32>() / light.0.len() as f32;
            assert!(spread.sqrt() < mean * 0.12, "{}: contrast {:.2}", d.name, spread.sqrt() / mean);
            let around = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];
            let lone = (0..SIDE * SIDE).map(|i| (i % SIDE, i / SIDE)).filter(|(x, y)| {
                let most = around.map(|(a, b)| light.at(x + a, y + b)).into_iter().fold(0.0, f32::max);
                light.at(*x, *y) > most * 1.1
            });
            assert_eq!(lone.count(), 0, "{} has bright dots", d.name);
            // How much changes from one row or column to the next, inside and over the joint.
            let step = |x: i32| -> f32 {
                let both = |k: i32| {
                    (light.at(x, k) - light.at(x - 1, k)).abs() + (light.at(k, x) - light.at(k, x - 1)).abs()
                };
                (0..SIDE).map(both).sum()
            };
            let inside = (1..SIDE).map(step).sum::<f32>() / (SIDE - 1) as f32;
            assert!(step(0) < inside * 2.2, "{} shows where it joins: {} to {inside}", d.name, step(0));
        }
    }
}
