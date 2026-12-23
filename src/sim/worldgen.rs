//! Builds a mountain from a seed, one region at a time, in any order.
//!
//! Worlds made by v0.1.0 keep the generator they were made with for band 0 (`Gen::old`): their
//! unseen country must match the country beside it. Everything newer is behind that flag.
use super::db::{BiomeId, PoolKind, TileId, biome_def, tile, tile_def};
use super::names;
use super::rng::{Rng, hash2, sine};
use super::strata::Feel;
use super::world::{FULL, H, Layer, Omen, Place, PlaceKind, R, Region, Rk, World};
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Cave shape per biome: (x stretch, y stretch, cavern threshold, tunnel width).
fn shape(b: BiomeId) -> (f32, f32, f32, f32) {
    match b {
        BiomeId::Surface => (1.0, 1.0, 0.78, 0.050),
        BiomeId::Rootways => (1.0, 1.1, 0.60, 0.085),
        BiomeId::Chime => (0.9, 0.9, 0.42, 0.075),
        BiomeId::Glowmoss => (0.8, 1.3, 0.40, 0.080),
        BiomeId::Drowned => (0.55, 1.5, 0.36, 0.070),
        BiomeId::Frost => (1.7, 0.6, 0.42, 0.095),
        BiomeId::Ember => (0.6, 1.4, 0.38, 0.080),
        BiomeId::Ossuary => (1.1, 1.1, 0.46, 0.110),
        BiomeId::Hush => (0.6, 0.8, 0.30, 0.090),
        // Long slack curtains, low flat pans, tall narrow aisles, and wide shallow fens.
        BiomeId::Weft => (1.3, 0.45, 0.44, 0.100),
        BiomeId::Salt => (0.45, 1.7, 0.40, 0.060),
        BiomeId::Stonewood => (2.2, 0.5, 0.48, 0.110),
        BiomeId::Rust => (0.5, 1.9, 0.34, 0.085),
    }
}

pub(super) struct Gen {
    pub w: World,
    pub r: i32,
    pub band: i32,
    pub x0: i32,
    pub x1: i32,
    pub y0: i32,
    pub y1: i32,
    /// Ground a v0.1.0 world would have made itself.
    pub old: bool,
    pub rng: Rng,
    cave: FastNoiseLite,
    tunnel: FastNoiseLite,
    pub patch: FastNoiseLite,
}

/// A layer or a stratum, cut to the rows of one region.
pub(super) struct Zone {
    pub top: i32,
    pub bottom: i32,
    /// Which of the five layers; 5 in the Below.
    pub layer: usize,
    /// Level of the Below; 0 above it.
    pub level: i32,
    /// Every biome that may lie in it.
    pub biomes: Vec<BiomeId>,
    pub feel: Feel,
}
impl Zone {
    /// How much of a layer of v0.1.0 this is, by height: counts were set for those.
    pub fn share(&self) -> f32 {
        (self.bottom - self.top) as f32 / 146.0
    }
}

/// What a column of ground has to know while it is made.
struct Column {
    x: i32,
    top: i32,
    climate: u8,
    soil: i32,
}

fn noise(seed: i32, freq: f32, octaves: i32) -> FastNoiseLite {
    let mut n = FastNoiseLite::with_seed(seed);
    n.set_noise_type(Some(NoiseType::OpenSimplex2));
    n.set_frequency(Some(freq));
    n.set_fractal_type(Some(FractalType::FBm));
    n.set_fractal_octaves(Some(octaves));
    n
}

/// Counts below were set for a 400 x 640 stretch of ground; a region is this much of it.
const SHARE: f32 = (R * H) as f32 / (400 * 640) as f32;

/// Random numbers for one region. Work that draws from a `salt` of its own moves nothing in the
/// work after it, so land it has no part in comes out as if it were not there.
pub(super) fn rolls(seed: u64, (r, band): Rk, salt: u64) -> Rng {
    let mix = (i64::from(r) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ (i64::from(band) as u64).wrapping_mul(0xd6e8_feb8_6659_fd93);
    Rng::new(seed ^ mix ^ salt)
}

fn start(plan: World, (r, band): Rk) -> Gen {
    let seed = plan.seed;
    let s = (seed ^ (seed >> 32)) as i32;
    Gen {
        old: band == 0 && plan.old(),
        w: plan,
        r,
        band,
        x0: r * R,
        x1: r * R + R,
        y0: band * H,
        y1: band * H + H,
        rng: rolls(seed, (r, band), 0x51ed),
        cave: noise(s, 0.022, 3),
        tunnel: noise(s.wrapping_add(71), 0.018, 2),
        patch: noise(s.wrapping_add(911), 0.06, 2),
    }
}

/// The number of this generator. Every world keeps the number it was made with
/// (`World::generator`), because far land is saved as what changed against what the seed makes of
/// it: other ground from the same seed would bring all of it back wrong. So the land of a number
/// that has been released never changes. New ground gets the next number here, and worlds with
/// the old one keep the old way of making theirs. What to do is in `docs/DECISIONS.md`, Saves.
pub const GENERATOR: u16 = 1;

type Made = (Region, Vec<Place>);
type Key = (u64, u16, i32, i32, Rk);
/// Ground on its way, and when somebody last asked for it.
type Jobs = Mutex<HashMap<Key, (JoinHandle<Made>, Instant)>>;
/// More than this many at once, and those nobody has asked for in a while are dropped.
const JOBS: usize = 16;
/// Whoever still needs ground asks for it far more often than this.
const FORGOTTEN: Duration = Duration::from_secs(5);
/// Regions being made ahead of time on other threads.
fn jobs() -> &'static Jobs {
    static J: OnceLock<Jobs> = OnceLock::new();
    J.get_or_init(Jobs::default)
}
fn key(w: &World, k: Rk) -> Key {
    (w.seed, w.generator, w.hearth.0, w.below(), k)
}
/// Starts making a region in the background. The result never depends on when this is called.
pub fn prepare(w: &World, k: Rk) {
    let Ok(mut j) = jobs().lock() else { return };
    let now = Instant::now();
    if j.len() > JOBS {
        j.retain(|_, (_, asked)| now.duration_since(*asked) < FORGOTTEN);
    }
    let make = || {
        let plan = w.plan();
        (std::thread::spawn(move || make(plan, k)), now)
    };
    j.entry(key(w, k)).or_insert_with(make).1 = now;
}
/// A region made in the background, once it is done.
pub fn ready(w: &World, k: Rk) -> Option<Made> {
    let mut j = jobs().lock().ok()?;
    if !j.get(&key(w, k))?.0.is_finished() {
        return None;
    }
    j.remove(&key(w, k))?.0.join().ok()
}
pub fn region(w: &World, k: Rk) -> Made {
    let job = jobs().lock().ok().and_then(|mut j| j.remove(&key(w, k)));
    job.and_then(|h| h.0.join().ok()).unwrap_or_else(|| make(w.plan(), k))
}

/// Builds one region. Noise is sampled in world coordinates so neighbours meet without a seam.
/// What has a shape of its own either stays inside the region's borders, or follows from the seed
/// alone, so that every region it crosses draws its own part of the same thing.
fn make(plan: World, k: Rk) -> Made {
    let mut g = start(plan, k);
    g.w.insert(k, Region::empty());
    g.w.fresh.clear();
    if k.1 < 0 {
        g.sky();
    } else {
        if k.1 == 0 {
            g.heights();
        }
        g.ground();
        g.mouths();
        if !g.old {
            g.landforms();
            if k.1 == 0 {
                g.fill_waters();
            }
        }
        g.seals();
        g.ores();
        g.places();
        if k.1 == 0 {
            g.surface_sites();
        }
        g.pools();
        g.loose_ceilings();
        g.decorate();
        if k.1 == 0 {
            if !g.old {
                g.fens();
            }
            g.surface_life();
            if g.is_home() {
                g.hearth();
            }
        }
    }
    let places = std::mem::take(&mut g.w.places);
    (g.w.take_region(k).unwrap_or_else(Region::empty), places)
}

pub fn generate(seed: u64) -> World {
    let mut w = head(seed);
    let home = w.hearth.0.div_euclid(R);
    for q in [home - 1, home + 1] {
        prepare(&w, (q, 0));
    }
    for q in [home, home - 1, home + 1] {
        w.ensure((q, 0));
    }
    w
}

/// A glimpse of a seed for the New World screen: everything decided before any ground is made.
#[derive(Clone, Debug)]
pub struct Preview {
    pub seed: u64,
    /// The column of home, in tiles.
    pub home: i32,
    pub name: String,
    pub climate: u8,
    pub omen: Omen,
    /// Ground level and country every `PREVIEW_STEP` tiles across the land around home.
    pub ground: Vec<(i32, u8)>,
    /// Which of those are under water.
    pub wet: Vec<bool>,
}
pub const PREVIEW_STEP: i32 = 4;
pub const PREVIEW_SPAN: i32 = 520;

/// Costs well under a millisecond: no regions are made.
pub fn preview(seed: u64) -> Preview {
    preview_of(&head(seed))
}
/// The same for a world that exists: an old one has the countries of its own time.
pub fn preview_of(w: &World) -> Preview {
    let h = hills(w);
    let spots = || (-PREVIEW_SPAN..=PREVIEW_SPAN).step_by(PREVIEW_STEP as usize).map(|dx| w.hearth.0 + dx);
    let ground = spots().map(|x| (w.banked(x, height(w, &h, x)), w.climate_at(x))).collect();
    let wet = spots().map(|x| w.water_at(x).is_some()).collect();
    let name = w.name.clone();
    Preview { seed: w.seed, home: w.hearth.0, name, climate: w.climate, omen: w.omen, ground, wet }
}

/// The name, climate, omen, layers and home of a mountain, with no ground yet.
fn head(seed: u64) -> World {
    let mut w = World::empty(seed);
    let r = &mut Rng::new(seed);
    w.name = names::world(r);
    w.climate = r.int(0, 3) as u8;
    w.omen = *r.pick(&Omen::ALL);
    let biomes = [
        BiomeId::Rootways,
        *r.pick(&[BiomeId::Chime, BiomeId::Glowmoss, BiomeId::Weft]),
        *r.pick(&[BiomeId::Drowned, BiomeId::Frost, BiomeId::Salt]),
        *r.pick(&[BiomeId::Ember, BiomeId::Ossuary, BiomeId::Rust]),
        BiomeId::Hush,
    ];
    let mut top = 60;
    // Each layer is thicker than the last, and no two mountains agree on by how much.
    for (i, b) in biomes.into_iter().enumerate() {
        let mean = 286 + 21 * i as i32;
        let bottom = top + r.int(mean * 9 / 10, mean * 11 / 10);
        w.layers.push(Layer { biome: b, top, bottom });
        top = bottom;
    }
    // Ground level under the Hearth, so every region agrees on where home is.
    let y = height(&w, &hills(&w), w.hearth.0);
    w.hearth.1 = y - 1;
    w
}

/// What a harder country is made of, or air where it is like everywhere: heath, fen, peaks, ash.
fn land_tile(climate: u8, y: i32, depth: i32, soil: i32) -> (TileId, TileId) {
    let t = match (climate, depth) {
        (4 | 5, 0) => tile::GRASS,
        (4, d) if d < soil => tile::DIRT,
        (5, d) if d < 4 => tile::DIRT,
        (5, d) if d < soil + 4 => tile::CLAY,
        (6, d) if y < 24 && d < 3 => tile::SNOW,
        (6, 0) => tile::GRASS,
        (6, d) if d < 2 => tile::DIRT,
        (6, d) if d < 14 => tile::GRANITE,
        (7, d) if d < 4 => tile::ASH,
        (7, d) if d < soil + 6 => tile::OBSIDIAN,
        _ => tile::AIR,
    };
    let wall = match climate {
        6 => tile::STONE,
        7 => tile::EMBERROCK,
        _ => tile::DIRT,
    };
    (t, wall)
}

pub(super) fn hills(w: &World) -> FastNoiseLite {
    noise(w.seed as i32 ^ 0x55, 0.012, 4)
}
/// Ground level, the same whoever asks. Rows get smaller upwards: high peaks rise past row 0.
pub(super) fn height(w: &World, hills: &FastNoiseLite, x: i32) -> i32 {
    let away = (x - w.hearth.0).abs() as f32;
    // High country further out, long low dunes in the sand, and changes between them eased.
    let wild = |x: i32| match w.climate_at(x) {
        3 => 0.55,
        5 => 0.18,
        _ => 1.0 + (away / 400.0 - 0.4).clamp(0.0, 0.45),
    };
    let wild = (-3..=3).map(|k| wild(x + k * 8)).sum::<f32>() / 7.0;
    let d = (away / 40.0 - 0.35).clamp(0.0, 1.0) * wild;
    let n = hills.get_noise_2d(x as f32, 0.0);
    let h = 60.0 + n * 34.0 * d;
    if w.old() || away < 400.0 {
        return h.clamp(20.0, 110.0) as i32;
    }
    // The high peaks: one great shoulder across the country, broken into crags.
    let high = (-6..=6).filter(|k| w.climate_at(x + k * 16) == 6).count() as f32 / 13.0;
    let crag = (hills.get_noise_2d(x as f32 * 0.32, 900.0) * 0.6 + 0.7).clamp(0.2, 1.2);
    let rise = high * high * (3.0 - 2.0 * high) * 190.0 * crag;
    (h.clamp(20.0, 110.0) - rise).max(-240.0) as i32
}

/// Column of the shrine of seal `i`: within a region of home, the last layer's right beneath it.
pub fn seal_site(w: &World, i: usize) -> i32 {
    let home = w.hearth.0.div_euclid(R);
    if i == 4 {
        return w.hearth.0;
    }
    if i > 4 {
        let mut r = Rng::new(w.seed ^ (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        return (home + r.int(-1, 2)) * R + r.int(34, R - 34);
    }
    let mut r = Rng::new(w.seed ^ 0o137_021);
    let mut x = 0;
    for _ in 0..=i {
        x = (home + r.int(-1, 2)) * R + r.int(34, R - 34);
    }
    x
}

impl Gen {
    pub fn is_home(&self) -> bool {
        self.band == 0 && (self.x0..self.x1).contains(&self.w.hearth.0)
    }
    /// Is a spot in this region?
    pub fn mine(&self, x: i32, y: i32) -> bool {
        (self.x0..self.x1).contains(&x) && (self.y0..self.y1).contains(&y)
    }
    /// The layers and strata of this region, top to bottom, cut to its rows.
    pub fn zones(&self) -> Vec<Zone> {
        let (y0, y1) = (self.y0, self.y1);
        let mut v = vec![];
        for (i, l) in self.w.layers.iter().enumerate() {
            let (top, bottom) = (l.top.max(y0), l.bottom.min(y1));
            if top >= bottom {
                continue;
            }
            let mut biomes = vec![l.biome];
            if !self.old {
                biomes.extend(l.biome.sisters());
            } else if l.biome.sister() != l.biome {
                biomes.push(l.biome.sister());
            }
            biomes.dedup();
            v.push(Zone { top, bottom, layer: i, level: 0, biomes, feel: Feel::PLAIN });
        }
        let mut y = y0.max(self.w.below());
        while y < y1 {
            let k = self.w.stratum_at(y);
            let bottom = self.w.stratum_top(k + 1).min(y1);
            let (biomes, feel) = (vec![self.w.stratum_biome(k)], self.w.feel(y));
            v.push(Zone { top: y, bottom, layer: 5, level: k + 1, biomes, feel });
            y = bottom;
        }
        v
    }
    /// Seals and gates whose row lies in or near this region: number and row.
    pub fn seals_near(&self) -> Vec<(usize, i32)> {
        let first = if self.y0 < 40 { 0 } else { self.w.seal_under(self.y0 - 40) };
        (first..)
            .map_while(|i| self.w.seal_row(i).map(|r| (i, r)))
            .take_while(|(_, r)| *r < self.y1 + 40)
            .collect()
    }
    /// Sets a tile and empties it of water, if solid.
    pub fn lay(&mut self, x: i32, y: i32, t: TileId) {
        self.w.put(x, y, t);
        self.w.set_liquid(x, y, 0, false);
    }
    fn heights(&mut self) {
        let n = hills(&self.w);
        for x in self.x0..self.x1 {
            let h = self.w.banked(x, height(&self.w, &n, x));
            self.w.set_surface(x, h);
        }
    }

    /// Rock, soil and caves, in one pass: what a cave takes away needs no rock worked out for it,
    /// and most of the time of making ground goes into the noise that decides both.
    fn ground(&mut self) {
        let n = (R * H) as usize;
        let mut biomes = Vec::with_capacity(n);
        (self.y0..self.y1).for_each(|y| self.w.biomes_along(self.x0, y, &mut biomes));
        // Ground level, or for deep regions something far enough above to be no part of this.
        let top = |x| if self.band == 0 { self.w.surface_at(x) } else { -H };
        let columns: Vec<Column> = (self.x0..self.x1)
            .map(|x| Column {
                x,
                top: top(x),
                climate: self.w.climate_at(x),
                soil: 7 + (hash2(x / 3, 7) % 4) as i32,
            })
            .collect();
        let (mut fg, mut bg) = (vec![tile::AIR; n], vec![0; n]);
        let zones = self.zones();
        let mut zone = zones.iter().peekable();
        let mut spots = fg.iter_mut().zip(bg.iter_mut()).zip(biomes);
        for y in self.y0..self.y1 {
            while zone.peek().is_some_and(|z| y >= z.bottom) && zone.len() > 1 {
                zone.next();
            }
            // Strata of the Below meet in a crust: caves of two shapes never cut each other.
            let crust = zone.peek().filter(|z| z.level > 0 && !self.old).map(|z| {
                let k = (y - self.w.stratum_top(z.level - 1)).min(self.w.stratum_top(z.level) - 1 - y);
                ((1.0 - k as f32 / 9.0).max(0.0), z.feel.hollow)
            });
            for (c, ((fg, bg), b)) in columns.iter().zip(&mut spots) {
                if y < c.top {
                    continue;
                }
                let dark = self.hollow(c, y, b, crust);
                let (t, wall) = self.rock(c, y, b, dark.is_none());
                if dark.is_none() {
                    *fg = t;
                }
                // The hearts of great caverns open onto the far dark.
                if y - c.top > 1 && dark != Some(true) {
                    *bg = wall;
                }
            }
        }
        self.w.fill((self.r, self.band), fg, bg);
    }

    /// Whether a cave is here, and if so whether nothing stands behind it. Each noise is asked
    /// only if the ones before have not settled it.
    fn hollow(&self, c: &Column, y: i32, b: BiomeId, crust: Option<(f32, f32)>) -> Option<bool> {
        let (sx, sy, mut open, mut width) = shape(b);
        let x = c.x;
        if !self.old {
            // Dense country and hollow country, on a scale of a few screens.
            // The first digs around home are the same for everyone: neither.
            let out = ((x - self.w.hearth.0).abs() as f32 - 120.0) / 160.0;
            let down = (y - c.top) as f32 / 70.0 - 0.8;
            let wild = if self.band == 0 { out.max(down).clamp(0.0, 1.0) } else { 1.0 };
            if wild > 0.0 {
                let d = self.patch.get_noise_2d(x as f32 * 0.09, y as f32 * 0.11 + 700.0) * wild;
                open -= d * 0.16;
                width *= 1.0 + d * 0.7;
            }
            if let Some((crust, hollow)) = crust {
                open += crust * 0.8 - (hollow - 1.0) * 0.03;
                width *= 1.0 - crust;
            }
        }
        let (fx, fy) = (x as f32 * sx, y as f32 * sy);
        let near = ((y - c.top) as f32 / 26.0).min(1.0);
        let k = self.cave.get_noise_2d(fx, fy) * 1.6;
        let tunnel = |x, y| self.tunnel.get_noise_2d(x, y).abs();
        let cave = k > open + (1.0 - near) * 0.6
            || tunnel(fx + 900.0, fy) < width * near
            || tunnel(fx - 400.0, fy * 1.3 + 500.0) < width * 0.7 * (near - 0.15);
        cave.then_some(k > open + 0.16 && y > c.top + 30)
    }

    /// What the ground is made of at a spot, and the wall behind it. The tile is only worked out
    /// if `solid`.
    fn rock(&self, c: &Column, y: i32, b: BiomeId, solid: bool) -> (TileId, TileId) {
        let &Column { x, top, climate, soil } = c;
        let depth = y - top;
        let base = biome_def(b).stone_id;
        if self.band == 0 && !self.old && depth < 40 && climate > 3 {
            let (t, wall) = land_tile(climate, y, depth, soil);
            if t != tile::AIR {
                return (t, wall);
            }
        }
        let soft = if climate == 3 { tile::SANDSTONE } else { tile::DIRT };
        let wall = if depth < soil { soft } else { base };
        if !solid {
            return (tile::AIR, wall);
        }
        let t = if climate == 3 && depth < 4 {
            tile::SAND
        } else if climate == 3 && depth < soil + 5 {
            tile::SANDSTONE
        } else if depth == 0 {
            if climate == 1 { tile::SNOW } else { tile::GRASS }
        } else if climate == 1 && depth < 3 {
            tile::SNOW
        } else if depth < soil {
            tile::DIRT
        } else {
            let p = self.patch.get_noise_2d(x as f32, y as f32);
            let speckled = || self.cave.get_noise_2d(x as f32 + 3000.0, y as f32 * 1.4) > 0.42;
            match b {
                BiomeId::Surface | BiomeId::Rootways if p > 0.28 => tile::DIRT,
                BiomeId::Surface | BiomeId::Rootways if p < -0.48 => tile::CLAY,
                BiomeId::Surface | BiomeId::Rootways if speckled() => tile::GRANITE,
                BiomeId::Glowmoss if p > 0.42 => tile::CLAY,
                BiomeId::Chime if p > 0.45 => tile::STONE,
                BiomeId::Drowned if p > 0.40 => tile::SAND,
                BiomeId::Frost if p > 0.30 => tile::ICE,
                BiomeId::Frost if p < -0.45 => tile::SNOW,
                BiomeId::Ember if p > 0.45 => tile::OBSIDIAN,
                BiomeId::Ossuary if p > 0.40 => tile::SAND,
                BiomeId::Weft if p > 0.44 => tile::CHIMESTONE,
                BiomeId::Salt if p > 0.42 => tile::SANDSTONE,
                BiomeId::Salt if p < -0.46 => tile::CLAY,
                BiomeId::Stonewood if p > 0.36 => tile::DIRT,
                BiomeId::Stonewood if p < -0.46 => tile::GRANITE,
                BiomeId::Rust if p > 0.38 => tile::CLAY,
                BiomeId::Rust if p < -0.46 => tile::GRANITE,
                _ => base,
            }
        };
        (t, wall)
    }

    /// The ways in from the grass.
    fn mouths(&mut self) {
        if self.band != 0 {
            return;
        }
        // A welcoming way in, not far from the settlement, and more of them out in the country.
        let home = self.w.hearth.0;
        let side = if self.rng.chance(0.5) { 1 } else { -1 };
        if self.is_home() {
            let x = home + side * self.rng.int(26, 34);
            self.mouth(x, side);
        } else {
            let x = self.rng.int(self.x0 + 50, self.x1 - 50);
            // Not into the side of a lake.
            let clear = if side > 0 { (8, 70) } else { (70, 8) };
            let x = if self.old { x } else { self.dry_spot(x, clear, 50).unwrap_or(x) };
            self.mouth(x, side);
        }
    }

    fn mouth(&mut self, at: i32, side: i32) {
        let mut x = at as f32;
        let mut y = self.w.surface_at(x as i32) as f32 - 1.0;
        for i in 0..70 {
            let r = 1.6 + 0.8 * sine((i as f32) * 0.4);
            self.blob(x as i32, y as i32, r);
            x += side as f32 * self.rng.range(-0.2, 1.1);
            y += self.rng.range(0.3, 1.0);
        }
    }

    fn blob(&mut self, cx: i32, cy: i32, r: f32) {
        let n = r.ceil() as i32;
        for y in cy - n..=cy + n {
            for x in cx - n..=cx + n {
                if ((x - cx).pow(2) + (y - cy).pow(2)) as f32 <= r * r {
                    self.w.put(x, y, tile::AIR);
                }
            }
        }
    }

    fn seals(&mut self) {
        for (i, bottom) in self.seals_near() {
            let last = i == 4;
            for x in self.x0..self.x1 {
                let wob = (sine(x as f32 * 0.11) * 1.5) as i32;
                let rows = if last { bottom - 4..bottom } else { bottom - 2 + wob..bottom + 2 + wob };
                for y in rows {
                    self.w.put(x, y, tile::STILLSTONE);
                    if !last {
                        self.w.put_wall(x, y, tile::HUSHSTONE);
                    }
                    if !self.old {
                        self.w.set_liquid(x, y, 0, false);
                    }
                }
            }
            let cx = seal_site(&self.w, i);
            if !(self.x0..self.x1).contains(&cx) {
                continue;
            }
            let floor = if last { bottom - 14 } else { bottom - 8 };
            self.seal_hall(cx, floor, if last { 22 } else { 14 }, if last { 15 } else { 10 });
            if self.mine(cx, floor - 1) {
                let kind = if last { PlaceKind::LastSeal } else { PlaceKind::Seal };
                self.place(kind, cx, floor - 1, if last { 20 } else { 13 });
            }
        }
    }

    fn seal_hall(&mut self, cx: i32, floor: i32, half: i32, high: i32) {
        for dx in -half..=half {
            // A gentle vault.
            let roof = high - (dx * dx) * 4 / (half * half);
            for dy in 0..roof {
                self.w.put(cx + dx, floor - 1 - dy, tile::AIR);
                if !self.old {
                    self.w.set_liquid(cx + dx, floor - 1 - dy, 0, false);
                }
                self.w.put_wall(cx + dx, floor - 1 - dy, tile::BRICK);
            }
            for d in 0..2 {
                self.w.put(cx + dx, floor + d, tile::BRICK);
            }
            self.w.put(cx + dx, floor - 1 - roof, tile::BRICK);
            if dx.abs() == half - 3 {
                (1..roof).for_each(|dy| self.w.put_wall(cx + dx, floor - dy, tile::CHIMESTONE));
                self.w.put(cx + dx, floor - 4, tile::LANTERN);
            }
        }
        self.w.put(cx, floor - 1, tile::SEAL_SHRINE);
    }

    pub fn place(&mut self, kind: PlaceKind, x: i32, y: i32, r: i32) {
        let name = names::place(kind, &mut self.rng);
        self.w.places.push(Place { name, kind, x, y, r, found: false });
    }

    fn ores(&mut self) {
        let rich = if self.w.omen == Omen::LooseEarth { 1.5 } else { 1.0 };
        for l in self.zones() {
            let area = (R * (l.bottom - l.top)) as f32 / 1000.0 * l.feel.ore;
            if l.level > 0 {
                // What tempers gear, found nowhere else, and one ore that has no business here.
                let guest = [tile::COPPER, tile::SILVER, tile::DEEPSTEEL, tile::EMBERGLASS, tile::HEARTSTONE];
                let guest = guest[hash2(l.level, self.w.seed as i32) as usize % 5];
                for (ore, density) in [(tile::HARKSTONE, 0.25), (guest, 0.35)] {
                    for _ in 0..(area * density * rich * 0.62) as i32 {
                        let (x, y) = (self.rng.int(self.x0 + 2, self.x1 - 2), self.rng.int(l.top, l.bottom));
                        self.vein(x, y, ore);
                    }
                }
            }
            // Every sister's veins are scattered over the whole layer, and kept only in their own rock.
            for (b, &(ore, density)) in
                l.biomes.iter().flat_map(|b| biome_def(*b).ore_ids.iter().map(move |o| (*b, o)))
            {
                let star = if ore == tile::QUARTZ && self.w.omen == Omen::Starfall { 2.5 } else { 1.0 };
                for _ in 0..(area * density * rich * star * 0.62) as i32 {
                    let (x, y) = (self.rng.int(self.x0 + 2, self.x1 - 2), self.rng.int(l.top, l.bottom));
                    // Metal lies deeper than coal: nothing a flint pick wants within a short dig of the grass.
                    if tile_def(ore).tier > 0 && self.band == 0 && y < self.w.surface_at(x) + 24 {
                        continue;
                    }
                    if matches!(self.w.biome_at(x, y), BiomeId::Surface) || self.w.biome_at(x, y) == b {
                        self.vein(x, y, ore);
                    }
                }
            }
        }
        if !self.is_home() {
            return;
        }
        // Coal guaranteed close to home, and one seam of copper a proper dig below it.
        // Caves near home are calmer in new worlds, so the way down is quicker: the seam lies deeper.
        let far = if self.old { 28 } else { 32 };
        for (ore, dx, deep) in [(tile::COPPER, -14, far), (tile::COAL, 12, 13), (tile::COAL, -24, 13)] {
            let x = self.w.hearth.0 + dx;
            let y = self.w.surface_at(x) + deep + self.rng.int(0, 6);
            self.vein(x, y, ore);
            self.vein(x + 1, y + 1, ore);
        }
    }

    fn vein(&mut self, mut x: i32, mut y: i32, ore: TileId) {
        for _ in 0..self.rng.int(5, 13) {
            let t = self.w.get(x, y);
            if tile_def(t).solid && t != tile::STILLSTONE && t != tile::BRICK && !tile_def(t).ore {
                self.w.put(x, y, ore);
            }
            match self.rng.int(0, 4) {
                0 => x += 1,
                1 => x -= 1,
                2 => y += 1,
                _ => y -= 1,
            }
        }
    }

    /// Rooms and wonders, spread evenly through each layer.
    fn places(&mut self) {
        for l in self.zones() {
            let li = l.layer;
            if !self.old {
                self.new_places(&l);
                continue;
            }
            let mut kinds = vec![
                PlaceKind::Camp,
                PlaceKind::Vault,
                PlaceKind::Vault,
                PlaceKind::Vault,
                PlaceKind::Shrine,
                PlaceKind::Gallery,
                PlaceKind::Lake,
                PlaceKind::Garden,
                PlaceKind::Vault,
                PlaceKind::Bones,
            ];
            if li == 4 {
                kinds = vec![PlaceKind::Vault, PlaceKind::Vault, PlaceKind::Shrine, PlaceKind::Bones];
            }
            // Half of them in any one region, and always someone to rescue close to home.
            let mut mine = vec![];
            if li == 0 && self.is_home() {
                mine.push(PlaceKind::Camp);
            }
            while mine.len() < if li == 4 { 2 } else { 5 } {
                mine.push(kinds.swap_remove(self.rng.int(0, kinds.len() as i32) as usize));
            }
            let slots = mine.len() as i32;
            let wide = (R - 44) / slots;
            for i in 0..slots {
                let k = mine.swap_remove(self.rng.int(0, mine.len() as i32) as usize);
                for _ in 0..12 {
                    let x = self.x0 + 22 + wide * i + self.rng.int(0, wide);
                    let y = self.rng.int(l.top + 26, l.bottom - 24);
                    if self.w.places.iter().all(|p| (p.x - x).abs() > 22 || (p.y - y).abs() > 20) {
                        self.build_place(k, x, y, self.w.biome_at(x, y));
                        break;
                    }
                }
            }
        }
    }

    /// What stands on the surface of this region.
    fn surface_sites(&mut self) {
        // How many regions from home, and on which side.
        let k = (((self.x0 + R / 2 - self.w.hearth.0) as f32) / R as f32).round() as i32;
        let side = if hash2(self.w.seed as i32, 41) & 1 == 0 { 1 } else { -1 };
        let kind = match k * side {
            0 => return,
            -1 | 1 => PlaceKind::Hut,
            2 | -4 => PlaceKind::Hold,
            -2 | 4 => PlaceKind::Warren,
            _ => match hash2(self.r, self.w.seed as i32) % 10 {
                0..=2 => PlaceKind::Hold,
                3..=5 => PlaceKind::Warren,
                _ => PlaceKind::Hut,
            },
        };
        let x = self.x0 + self.rng.int(40, R - 40);
        // Nobody builds on a crag, and what stands up there would be in the sky's region.
        if !self.old && (-26..=26).any(|d| self.w.surface_at(x + d) < 24) {
            return;
        }
        let kind = if self.old { kind } else { self.new_site(kind, k) };
        // Nobody builds in a lake either.
        let half = match kind {
            PlaceKind::Hold => 27,
            PlaceKind::Warren => 16,
            _ => 10,
        };
        let Some(x) = (if self.old { Some(x) } else { self.dry_spot(x, (half, half), 40) }) else { return };
        if kind == PlaceKind::Tower {
            self.tower(x);
            return;
        }
        let spots = [(x, kind)];
        for (x, kind) in spots {
            let half = match kind {
                PlaceKind::Hold => 24,
                PlaceKind::Warren => 13,
                _ => 7,
            };
            let y = self.w.surface_at(x);
            let ground = self.w.get(x, y);
            let ground = if tile_def(ground).solid { ground } else { tile::DIRT };
            for tx in x - half..=x + half {
                let top = self.w.surface_at(tx);
                (y - 14..y).for_each(|yy| {
                    self.w.put(tx, yy, tile::AIR);
                    self.w.put_wall(tx, yy, 0);
                });
                (y..top.max(y) + 3).for_each(|yy| {
                    self.w.put(tx, yy, if yy == y { ground } else { tile::DIRT });
                });
                self.w.set_surface(tx, y);
            }
            if kind == PlaceKind::Hut {
                self.room(x, y, 4, 4, tile::PLANKS);
                self.roof(x, y - 5, 5);
                let things = [tile::CHEST, tile::CHAIR, tile::BARREL, tile::SHELF];
                for (dx, t) in [-3, -1, 1, 3].into_iter().zip(things) {
                    self.w.put(x + dx, y - if t == tile::SHELF { 3 } else { 1 }, t);
                }
                self.place(kind, x, y - 2, 9);
            } else if kind == PlaceKind::Hold {
                // Three houses around a fire.
                for (dx, w) in [(-15, 4), (15, 4)] {
                    self.house(x + dx, y, w);
                }
                for (dx, t) in [
                    (-8, tile::LAMPPOST),
                    (-5, tile::TABLE),
                    (0, tile::CAMPFIRE),
                    (4, tile::BARREL),
                    (5, tile::BARREL),
                    (8, tile::LAMPPOST),
                    (-22, tile::LAMPPOST),
                    (22, tile::LAMPPOST),
                ] {
                    self.w.put(x + dx, y - 1, t);
                }
                self.place(kind, x, y - 2, 22);
            } else {
                // A palisade around a fire that is never lit, and what they took from others.
                for s in [-1, 1] {
                    for dy in 1..=5 {
                        self.w.put(x + s * 12, y - dy, if dy < 3 { tile::AIR } else { tile::BULWARK });
                        self.w.put_wall(x + s * 12, y - dy, tile::PLANKS);
                    }
                    self.w.put(x + s * 9, y - 1, tile::BARREL);
                    self.w.put(x + s * 6, y - 1, tile::CHEST);
                }
                for dx in -8..=8 {
                    self.w.put(x + dx, y - 6, tile::PLANKS);
                }
                for dx in [-8, 8] {
                    (1..6).for_each(|dy| self.w.put_wall(x + dx, y - dy, tile::PLANKS));
                }
                for dx in [-4, 4] {
                    self.w.put(x + dx, y - 5, tile::BANNER);
                }
                self.w.put(x, y - 1, tile::CAGE);
                self.place(kind, x, y - 2, 15);
            }
        }
    }

    /// A gable whose eaves are `half` tiles out at height `y`.
    fn roof(&mut self, x: i32, y: i32, half: i32) {
        for d in 0..=half {
            for dx in -d..=d {
                self.w.put(x + dx, y - half + d, tile::ROOF);
            }
        }
    }
    /// A house somebody still lives in.
    fn house(&mut self, x: i32, y: i32, half: i32) {
        for dx in -half..=half {
            for dy in 1..=4 {
                let side = dx.abs() == half;
                let t = match dy {
                    1 | 2 if side => tile::DOOR_OPEN,
                    _ if side => tile::PLANKS,
                    _ => tile::AIR,
                };
                self.w.put(x + dx, y - dy, t);
                self.w.put_wall(x + dx, y - dy, tile::PLANKS);
            }
            self.w.put(x + dx, y, tile::PLANKS);
        }
        self.roof(x, y - 5, half + 1);
        self.w.put(x - 2, y - 1, tile::BED);
        self.w.put(x + 2, y - 1, tile::CHAIR);
        self.w.put(x, y - 3, tile::TORCH);
        self.w.put(x + 2, y - 3, tile::SHELF);
    }

    pub fn room(&mut self, cx: i32, floor: i32, half: i32, high: i32, block: TileId) {
        for x in cx - half - 1..=cx + half + 1 {
            for y in floor - high - 1..=floor {
                let edge = x < cx - half || x > cx + half || y < floor - high || y == floor;
                // Ruins have gaps.
                let gap = hash2(x, y).is_multiple_of(7) && y != floor;
                if edge && !gap {
                    self.w.put(x, y, block);
                } else {
                    self.w.put(x, y, tile::AIR);
                }
                self.w.put_wall(x, y, block);
            }
        }
        for y in floor - 2..floor {
            self.w.put(cx - half - 1, y, tile::AIR);
            self.w.put(cx + half + 1, y, tile::AIR);
        }
    }

    pub fn build_place(&mut self, kind: PlaceKind, x: i32, y: i32, biome: BiomeId) {
        let mut r = 9;
        match kind {
            PlaceKind::Camp => {
                self.room(x, y, 5, 4, tile::PLANKS);
                self.w.put(x - 3, y - 1, tile::URN);
                self.w.put(x + 1, y - 1, tile::CAGE);
                self.w.put(x + 4, y - 1, tile::BONES);
                self.w.put(x - 1, y - 4, tile::TORCH);
            }
            PlaceKind::Vault => {
                self.room(x, y, 5, 5, tile::BRICK);
                self.w.put(x, y - 1, tile::CHEST);
                for dx in [-4, -3, 3, 4] {
                    if self.rng.chance(0.7) {
                        self.w.put(x + dx, y - 1, tile::URN);
                    }
                }
                self.w.put(x - 2, y - 3, tile::TORCH);
            }
            PlaceKind::Shrine => {
                self.room(x, y, 4, 6, tile::CHIMESTONE);
                self.w.put(x, y - 1, tile::ECHOSTONE);
                self.w.put(x - 3, y - 1, tile::CRYSTAL);
                self.w.put(x + 3, y - 1, tile::CRYSTAL);
            }
            PlaceKind::Gallery => {
                r = 14;
                self.cavern(x, y, 14, 8);
                // What grows here, and what shines in the ground beneath it.
                let (grows, vein) = match biome {
                    BiomeId::Glowmoss => (tile::GLOWCAP, tile::QUARTZ),
                    BiomeId::Drowned => (tile::GLOWCAP, tile::SILVER),
                    BiomeId::Ember => (tile::EMBERBLOOM, tile::EMBERGLASS),
                    BiomeId::Ossuary => (tile::BONES, tile::AMBER),
                    _ => (tile::CRYSTAL, tile::QUARTZ),
                };
                for dx in -12..=12 {
                    if let Some(f) = self.floor_below(x + dx, y - 2, 12) {
                        if self.rng.chance(0.45) {
                            self.w.put(x + dx, f - 1, grows);
                        }
                        if self.rng.chance(0.3) {
                            self.w.put(x + dx, f, vein);
                        }
                    }
                }
            }
            PlaceKind::Garden => {
                r = 13;
                self.cavern(x, y, 13, 6);
                let plant = match biome {
                    BiomeId::Ember => tile::EMBERBLOOM,
                    BiomeId::Rootways => tile::BERRYBUSH,
                    _ => tile::GLOWCAP,
                };
                for dx in -12..=12 {
                    if let Some(f) = self.floor_below(x + dx, y - 1, 10) {
                        self.w.put(x + dx, f, tile::GRASS);
                        let p = if self.rng.chance(0.4) { plant } else { tile::TALLGRASS };
                        self.w.put(x + dx, f - 1, p);
                    }
                }
            }
            PlaceKind::Lake => {
                r = 15;
                self.cavern(x, y, 16, 7);
                let lava = biome_def(biome).liquid == PoolKind::Lava;
                for dy in 2..=8 {
                    for dx in -17..=17 {
                        if self.w.get(x + dx, y + dy) == tile::AIR {
                            self.w.set_liquid(x + dx, y + dy, FULL, lava);
                        }
                    }
                }
                // Seal leaks so the lake rests.
                for dy in 1..=9 {
                    for dx in -19..=19 {
                        let edge =
                            self.w.get(x + dx, y + dy) == tile::AIR && self.w.liquid(x + dx, y + dy).0 == 0;
                        let wet = [(1, 0), (-1, 0), (0, -1)]
                            .iter()
                            .any(|(a, b)| self.w.liquid(x + dx + a, y + dy + b).0 > 0);
                        if edge && wet && dy > 1 {
                            self.w.put(x + dx, y + dy, biome_def(biome).stone_id);
                        }
                    }
                }
            }
            PlaceKind::Bones => {
                r = 15;
                self.cavern(x, y, 17, 7);
                // Something that was never small: an arched spine, hanging ribs and a skull.
                let arch = |dx: i32| y - 4 + dx * dx / 36;
                for dx in -10..=13i32 {
                    for k in arch(dx)..=arch(dx + 1).max(arch(dx)) {
                        self.w.put(x + dx, k, tile::AMBERROCK);
                    }
                    if dx % 4 == 0 {
                        for k in 1..9 {
                            let bow = dx.signum() * (k * (9 - k) / 10);
                            for w in 0..2 {
                                self.w.put_wall(x + dx + bow + w, arch(dx) + k, tile::AMBERROCK);
                            }
                        }
                    }
                }
                let (sx, sy) = (x - 13, arch(-11));
                for dy in -3..=3i32 {
                    for dx in -4..=3i32 {
                        let jaw = dy == 3 && dx < 1 && dx % 2 == 0;
                        let round = dx * dx * 10 / 16 + dy * dy * 10 / 9 <= 11 && dy < 3;
                        let eye = (-2..=-1).contains(&dx) && (-1..=0).contains(&dy);
                        if eye {
                            self.w.put(sx + dx, sy + dy, tile::AIR);
                            self.w.put_wall(sx + dx, sy + dy, tile::HUSHSTONE);
                        } else if round || jaw {
                            self.w.put(sx + dx, sy + dy, tile::AMBERROCK);
                        }
                    }
                }
                if let Some(f) = self.floor_below(x + 1, y, 12) {
                    self.w.put(x + 1, f - 1, tile::CHEST);
                }
            }
            _ => {}
        }
        self.place(kind, x, y - 2, r);
    }

    pub fn cavern(&mut self, cx: i32, cy: i32, rx: i32, ry: i32) {
        for y in cy - ry - 2..=cy + ry + 2 {
            for x in cx - rx - 2..=cx + rx + 2 {
                let e = ((x - cx) as f32 / rx as f32).powi(2) + ((y - cy) as f32 / ry as f32).powi(2);
                let wob = self.patch.get_noise_2d(x as f32 * 2.0, y as f32 * 2.0) * 0.35;
                if e + wob < 1.0 && self.w.get(x, y) != tile::STILLSTONE {
                    self.w.put(x, y, tile::AIR);
                    if e < 0.55 {
                        self.w.put_wall(x, y, 0);
                    }
                }
            }
        }
    }

    pub fn floor_below(&self, x: i32, y: i32, max: i32) -> Option<i32> {
        (y..y + max).find(|&y| self.w.solid(x, y) && self.w.get(x, y - 1) == tile::AIR)
    }

    /// Fills closed basins so liquids start at rest.
    fn pools(&mut self) {
        for l in self.zones() {
            let b = biome_def(l.biomes[0]);
            let lava = b.liquid == PoolKind::Lava && !l.feel.wet;
            let scale = if self.old { 1.0 } else { l.share() };
            if l.bottom - l.top < 30 {
                continue;
            }
            for _ in 0..((b.pools + l.feel.pools) * 170.0 * SHARE * scale) as i32 {
                let (x, y) = (self.rng.int(self.x0 + 4, self.x1 - 4), self.rng.int(l.top + 20, l.bottom - 6));
                if self.w.get(x, y) != tile::AIR || self.w.liquid(x, y).0 > 0 {
                    continue;
                }
                let mut seen = std::collections::HashSet::from([(x, y)]);
                let mut todo = vec![(x, y)];
                let mut ok = true;
                while let Some((cx, cy)) = todo.pop() {
                    // Nothing may lean on a neighbour that does not exist yet.
                    let edge = cx <= self.x0 || cx >= self.x1 - 1 || cy >= self.y1 - 1;
                    if edge || seen.len() > 420 || self.w.liquid(cx, cy).0 > 0 {
                        ok = false;
                        break;
                    }
                    for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                        if ny >= y && !self.w.solid(nx, ny) && seen.insert((nx, ny)) {
                            todo.push((nx, ny));
                        }
                    }
                }
                let hits_place = self.w.places.iter().any(|p| {
                    p.kind != PlaceKind::Lake
                        && seen.iter().any(|(sx, sy)| (p.x - sx).abs() < p.r && (p.y - sy).abs() < 8)
                });
                if ok && !hits_place {
                    for (px, py) in seen {
                        self.w.set_liquid(px, py, FULL, lava);
                    }
                }
            }
        }
    }

    fn loose_ceilings(&mut self) {
        let n = if self.w.omen == Omen::LooseEarth { 900.0 } else { 330.0 } * SHARE;
        let mut spots: Vec<(i32, i32, i32)> = vec![];
        if self.old {
            spots.push((n as i32, 90, H - 30));
        } else {
            for z in self.zones() {
                let part = (z.bottom - z.top) as f32 / H as f32;
                let top = if self.band == 0 { z.top.max(90) } else { z.top + 3 };
                spots.push(((n * part * z.feel.loose) as i32, top, z.bottom.max(top + 1)));
            }
        }
        let rolls = spots.into_iter().flat_map(|(n, a, b)| (0..n).map(move |_| (a, b)));
        for (a, b) in rolls {
            let (x, y) = (self.rng.int(self.x0 + 4, self.x1 - 4), self.rng.int(a, b));
            if self.w.solid(x, y) && self.w.get(x, y + 1) == tile::AIR {
                for dx in -2..=2i32 {
                    for dy in 0..3 - dx.abs() {
                        let t = self.w.get(x + dx, y - dy);
                        let d = tile_def(t);
                        if d.solid && !d.ore && !matches!(t, tile::STILLSTONE | tile::BRICK | tile::PLANKS) {
                            self.w.put(x + dx, y - dy, tile::RUBBLE);
                        }
                    }
                }
            }
        }
    }

    fn decorate(&mut self) {
        let (y0, y1) = if self.old { (62, H - 5) } else { (self.y0.max(20), self.y1) };
        for y in y0..y1 {
            let feel = if self.old { Feel::PLAIN } else { self.w.feel(y) };
            for x in self.x0..self.x1 {
                if self.w.get(x, y) != tile::AIR || self.band == 0 && y <= self.w.surface_at(x) + 3 {
                    continue;
                }
                if !self.old && self.trim(x, y, &feel) {
                    continue;
                }
                let b = self.w.biome_def_at(x, y);
                let under = self.w.get(x, y + 1);
                let wet = self.w.liquid(x, y).0 > 0;
                if self.w.solid(x, y + 1) && under != tile::BRICK && under != tile::STILLSTONE && !wet {
                    let cluster = self.patch.get_noise_2d(x as f32 * 1.7, y as f32 * 1.7) > 0.05;
                    if !b.floor_ids.is_empty()
                        && self.rng.chance(if cluster { 0.30 } else { 0.06 } * feel.grow)
                    {
                        let t = *self.rng.pick(&b.floor_ids);
                        self.w.put(x, y, t);
                    }
                } else if self.w.solid(x, y - 1)
                    && !matches!(self.w.get(x, y - 1), tile::BRICK | tile::STILLSTONE | tile::RUBBLE)
                    && !b.ceil_ids.is_empty()
                    && self.rng.chance(0.14 * feel.grow)
                {
                    let t = *self.rng.pick(&b.ceil_ids);
                    self.w.put(x, y, t);
                }
                // Soft ground near light plants.
                if b.id == BiomeId::Glowmoss && under == tile::MOSSLOAM && self.rng.chance(0.55) {
                    self.w.put(x, y + 1, tile::GRASS);
                }
            }
        }
    }

    fn surface_life(&mut self) {
        let mut next_tree = self.x0 + 4;
        for x in self.x0 + 2..self.x1 - 4 {
            let y = self.w.surface_at(x);
            if self.w.get(x, y) == tile::AIR || self.w.get(x, y - 1) != tile::AIR {
                continue;
            }
            let home = (x - self.w.hearth.0).abs() < 14;
            let climate = self.w.climate_at(x);
            let site = |p: &Place| {
                matches!(p.kind, PlaceKind::Hut | PlaceKind::Warren | PlaceKind::Hold | PlaceKind::Tower)
                    && (p.x - x).abs() < p.r + 2
            };
            if self.w.places.iter().any(site) {
                continue;
            }
            if climate > 3 {
                self.new_life(x, y, climate, &mut next_tree);
                continue;
            }
            if climate == 3 {
                if x >= next_tree && !home {
                    let high = self.rng.int(2, 5);
                    self.plant(x, y - 1, tile::CACTUS, high);
                    next_tree = x + self.rng.int(6, 20);
                }
                continue;
            }
            if x >= next_tree && !home {
                self.tree(x, y - 1);
                next_tree = x + self.rng.int(3, 11);
            } else if self.rng.chance(0.05) {
                self.plant(x, y - 1, tile::BERRYBUSH, 1);
            } else if self.rng.chance(if climate == 1 { 0.1 } else { 0.55 }) {
                let t = if self.rng.chance(0.2) { tile::FLOWER } else { tile::TALLGRASS };
                self.plant(x, y - 1, t, 1);
            }
        }
    }

    pub fn tree(&mut self, x: i32, base: i32) {
        let h = self.rng.int(5, 11);
        if self.dry(x, base) {
            grow_tree(&mut self.w, x, base, h);
        }
    }
    /// Sets a plant some tiles high, from its lowest one up.
    pub fn plant(&mut self, x: i32, base: i32, t: TileId, high: i32) {
        let shallow = self.dry(x, base - 1);
        if self.dry(x, base) || t == tile::REED && shallow {
            (0..high).for_each(|d| self.w.put(x, base - d, t));
        }
    }
    /// Only reeds stand in water, and only where it is shallow. In v0.1.0 trees did too. What
    /// would grow in water is drawn all the same, so a pool moves nothing beside it.
    fn dry(&self, x: i32, y: i32) -> bool {
        self.old || self.w.liquid(x, y).0 == 0
    }

    fn hearth(&mut self) {
        let cx = self.w.hearth.0;
        let y = self.w.hearth.1 + 1;
        for x in cx - 12..=cx + 12 {
            let top = self.w.surface_at(x);
            for yy in y - 10..y {
                if x.abs_diff(cx) < 12 {
                    self.w.put(x, yy, tile::AIR);
                    self.w.put_wall(x, yy, 0);
                }
            }
            for yy in y..=top.max(y) {
                if !self.w.solid(x, yy) {
                    self.w.put(x, yy, tile::DIRT);
                }
            }
            self.w.put(x, y, if self.w.climate == 1 { tile::SNOW } else { tile::GRASS });
            self.w.set_surface(x, y);
        }
        self.w.put(cx, y - 1, tile::HEARTH);
        self.w.hearth = (cx, y - 1);
        for dx in [-11, -8, 9, 11] {
            self.w.put(cx + dx, y - 1, tile::FLOWER);
        }
        self.w.places.push(Place {
            name: "The First Campfire".into(),
            kind: PlaceKind::Hearth,
            x: cx,
            y: y - 1,
            r: 10,
            found: true,
        });
    }
}

/// Grows a tree whose lowest trunk tile is at `base`: a bare stem and a crown that suits the climate.
pub fn grow_tree(w: &mut World, x: i32, base: i32, h: i32) {
    if (0..h).any(|i| w.solid(x, base - i)) {
        return;
    }
    for i in 0..h {
        w.put(x, base - i, tile::TRUNK);
    }
    let top = base - h;
    for (dx, dy) in crown(w.climate_at(x) == 1, h) {
        if w.get(x + dx, top + dy) == tile::AIR {
            w.put(x + dx, top + dy, tile::LEAVES);
        }
    }
}
/// The leaf tiles of a tree of height `h`, counted from the one on top of its trunk, right and down.
pub fn crown(cold: bool, h: i32) -> impl Iterator<Item = (i32, i32)> {
    let wide = 2.2 + h as f32 * 0.13;
    let inside = move |dx: i32, dy: i32| {
        if cold {
            // A fir: narrow at the tip, skirts below.
            dy >= -2 && dx.abs() <= i32::midpoint(dy, 3) && dy < h - 2
        } else {
            (dx as f32 / wide).powi(2) + (dy as f32 / 2.3).powi(2) <= 1.05
        }
    };
    (-3..=4).flat_map(|dy| (-3..=3).map(move |dx| (dx, dy))).filter(move |(dx, dy)| inside(*dx, *dy))
}
pub fn leaf_color(climate: u8) -> [u8; 3] {
    match climate {
        1 => [196, 214, 226],
        2 => [222, 136, 60],
        4 => [190, 126, 172],
        5 => [132, 150, 72],
        6 => [78, 122, 96],
        7 => [150, 84, 58],
        _ => [92, 154, 76],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    fn count(w: &World, t: TileId) -> usize {
        w.find_all(t).len()
    }

    #[test]
    fn worlds_are_deterministic_varied_and_complete() {
        let a = generate(7);
        assert_eq!(a.parts().0.regions, generate(7).parts().0.regions);
        assert_ne!(a.parts().0.regions, generate(8).parts().0.regions);
        for seed in 1..9 {
            let mut w = generate(seed);
            let bands = w.below().div_euclid(H);
            (0..=bands).for_each(|b| (-1..2).for_each(|r| w.ensure((r, b))));
            assert_eq!(count(&w, tile::SEAL_SHRINE), 5, "seed {seed}");
            assert!(count(&w, tile::CHEST) >= 8);
            assert!(count(&w, tile::CAGE) >= 3, "seed {seed}");
            let (mut air, mut all) = (0, 0);
            for x in -R..R * 2 {
                for y in 130..w.below() {
                    all += 1;
                    air += i32::from(!w.solid(x, y));
                }
            }
            let frac = air as f32 / all as f32;
            assert!((0.12..0.60).contains(&frac), "seed {seed}: {frac}");
            for ore in [tile::COPPER, tile::SILVER, tile::DEEPSTEEL, tile::EMBERGLASS, tile::HEARTSTONE] {
                let n = count(&w, ore);
                assert!(n > 120, "seed {seed}: {} x{n}", tile_def(ore).name);
            }
        }
    }

    #[test]
    fn the_land_goes_on_and_does_not_depend_on_the_way_there() {
        let (mut a, mut b) = (generate(11), generate(11));
        (2..9).for_each(|r| a.ensure((r, 0)));
        (2..9).rev().for_each(|r| b.ensure((r, 0)));
        a.ensure((-40, 0));
        for r in 2..9 {
            for y in (0..H).step_by(7) {
                for x in (r * R..r * R + R).step_by(3) {
                    assert_eq!(a.get(x, y), b.get(x, y), "{x} {y}");
                }
            }
            // Regions meet without a cliff.
            let step = (a.surface_at(r * R) - a.surface_at(r * R - 1)).abs();
            assert!(step < 14, "a {step} tile step at region {r}");
        }
        let kinds: std::collections::HashSet<_> = a.places.iter().map(|p| p.kind as u8).collect();
        assert!(kinds.contains(&(PlaceKind::Hold as u8)) && kinds.contains(&(PlaceKind::Warren as u8)));
        let climates: std::collections::HashSet<u8> = (0..20).map(|k| a.climate_at(k * 200)).collect();
        assert!(climates.len() >= 3, "{climates:?}");
    }

    #[test]
    fn far_country_folds_away_and_comes_back_unchanged() {
        let mut w = generate(12);
        w.set(30, 70, tile::BRICK);
        w.keep_near(&[(5000, 60)]);
        assert!(!w.is_hot((0, 0)));
        assert_eq!(w.hot_regions().len(), 3);
        w.keep_near(&[(30, 60)]);
        assert_eq!(w.get(30, 70), tile::BRICK);
        assert!(w.hot_regions().len() <= 4);
    }

    /// The valleys of these had trees and grass with their feet in the water.
    #[test]
    fn no_tree_stands_in_the_water_of_a_valley() {
        for (seed, r) in [(8, 1), (5, 2), (2, 36)] {
            let mut w = generate(seed);
            w.ensure((r, 0));
            let floor = |x: i32| (x, w.surface_at(x) - 1);
            let wet: Vec<_> = (r * R..r * R + R).map(floor).filter(|c| w.liquid(c.0, c.1).0 > 0).collect();
            assert!(!wet.is_empty(), "seed {seed}: no water in region {r}");
            for (x, y) in wet {
                assert_eq!(w.get(x, y), tile::AIR, "seed {seed}: {x}, {y}");
            }
        }
    }

    #[test]
    fn liquids_start_at_rest() {
        let mut w = generate(3);
        for y in 0..H {
            for x in -R..R * 2 {
                if w.liquid(x, y).0 > 0 {
                    w.wake(x, y);
                }
            }
        }
        (0..40).for_each(|t| w.step(t));
        assert!(w.active_count() < 4000, "{}", w.active_count());
    }

    /// A hash of all the ground of a region.
    fn land(w: &World, (r, b): Rk) -> String {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for y in b * H..b * H + H {
            for x in r * R..r * R + R {
                for b in [w.get(x, y), w.wall(x, y), w.liquid(x, y).0, w.meta(x, y)] {
                    h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
                }
            }
        }
        format!("{h:016x}")
    }

    /// The land of the present number, for good: far land in every save leans on it.
    #[test]
    fn land_of_this_generator_never_changes() {
        let path = format!("{}/tests/fixtures/generator-{GENERATOR}-land.txt", env!("CARGO_MANIFEST_DIR"));
        // Home and beside it, every country, high sky, all layers, and strata far down.
        let near = (-1..=1).flat_map(|r| (-1..4).map(move |b| (r, b)));
        let wide = [-31, -17, -12, -9, -6, -4, 3, 5, 8, 11, 15, 22, 40].map(|r| (r, 0));
        let deep = [(2, 5), (-3, 9), (0, 14), (6, 40), (-5000, 0), (900, 125)];
        let ks: Vec<Rk> = near.chain(wide).chain(deep).collect();
        let mut now = String::new();
        for seed in [3, 17, 990_017] {
            let mut w = generate(seed);
            for k in &ks {
                w.ensure(*k);
                let places = w.places.iter().filter(|p| super::super::world::region_of(p.x, p.y) == *k);
                let (r, b, n) = (k.0, k.1, places.count());
                writeln!(now, "seed {seed} region {r} {b} {} {n}", land(&w, *k)).expect("a string");
            }
        }
        // Only ever writes a file that is not there.
        let Ok(kept) = std::fs::read_to_string(&path) else {
            assert!(std::env::var_os("WRITE_LAND").is_some(), "{path} is missing");
            std::fs::write(&path, now).expect("the notes of this land");
            return;
        };
        let changed: Vec<&str> =
            now.lines().zip(kept.lines()).filter(|(a, b)| a != b).map(|(a, _)| a).collect();
        assert!(
            changed.is_empty() && now.lines().count() == kept.lines().count(),
            "\nThe land of generator {GENERATOR} has changed in {} of {} regions, first:\n  {}\n\
             Saves keep far land as changes against what the seed makes, so in every world already\n\
             saved such land would come back wrong.\n\
             - Not on purpose? Undo it. Nothing in worldgen.rs, landforms.rs or strata.rs, and no\n\
               biome, ore or tile data they read, may alter ground that exists.\n\
             - On purpose, and a release has generator {GENERATOR}? Raise worldgen::GENERATOR, keep the old\n\
               ground for worlds with the old number (World::generator) and this file for its test,\n\
               and write the new file as below.\n\
             - On purpose, and no release has it yet? Delete {path}\n\
               and write it again: WRITE_LAND=1 cargo test --release --lib land_of_this_generator\n\
             See docs/DECISIONS.md, Saves.",
            changed.len(),
            now.lines().count(),
            changed.first().unwrap_or(&""),
        );
    }

    /// Old worlds keep growing the ground they had: v0.1.0 wrote these hashes itself.
    #[test]
    fn land_of_old_worlds_is_what_the_first_release_made() {
        let text = include_str!("../../tests/fixtures/v0.1.0-land.txt");
        let mut w = World::empty(0);
        let mut n = 0;
        for line in text.lines() {
            let f: Vec<&str> = line.split_whitespace().collect();
            let num = |i: usize| f[i].parse::<i32>().unwrap();
            if f[0] == "seed" {
                w = World::empty(f[1].parse().unwrap());
                w.hearth = (num(2), num(3));
                w.climate = num(4) as u8;
                w.omen = *Omen::ALL.iter().find(|o| format!("{o:?}") == f[5]).unwrap();
                for l in line.split(" | ").skip(1) {
                    let l: Vec<&str> = l.split(' ').collect();
                    w.layers.push(Layer {
                        biome: ron::from_str(l[0]).unwrap(),
                        top: l[1].parse().unwrap(),
                        bottom: l[2].parse().unwrap(),
                    });
                }
                assert!(w.old());
                continue;
            }
            let k = (num(1), 0);
            w.ensure(k);
            assert_eq!(land(&w, k), f[2], "seed {} region {}", w.seed, k.0);
            assert_eq!(w.places.iter().filter(|p| p.x.div_euclid(R) == k.0).count(), num(3) as usize);
            n += 1;
        }
        assert_eq!(n, 42);
    }
}
