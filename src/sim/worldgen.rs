//! Builds a whole mountain from a seed.
use super::db::{BiomeId, PoolKind, TileId, biome_def, tile, tile_def};
use super::names;
use super::rng::{Rng, hash2};
use super::world::{FULL, H, Layer, OLD_H, OLD_W, Omen, Place, PlaceKind, R, Region, World};
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

/// Cave shape per biome: (x stretch, y stretch, cavern threshold, tunnel width).
fn shape(b: BiomeId) -> (f32, f32, f32, f32) {
    match b {
        BiomeId::Surface => (1.0, 1.0, 0.78, 0.050),
        BiomeId::Rootways => (1.0, 1.1, 0.60, 0.085),
        BiomeId::Chime => (0.9, 0.9, 0.42, 0.075),
        BiomeId::Glowmoss => (0.8, 1.3, 0.40, 0.080),
        BiomeId::Choir => (0.55, 1.5, 0.36, 0.070),
        BiomeId::Frost => (1.7, 0.6, 0.42, 0.095),
        BiomeId::Ember => (0.6, 1.4, 0.38, 0.080),
        BiomeId::Ossuary => (1.1, 1.1, 0.46, 0.110),
        BiomeId::Hush => (0.6, 0.8, 0.30, 0.090),
    }
}

struct Gen {
    w: World,
    r: i32,
    x0: i32,
    x1: i32,
    rng: Rng,
    cave: FastNoiseLite,
    tunnel: FastNoiseLite,
    patch: FastNoiseLite,
}

fn noise(seed: i32, freq: f32, octaves: i32) -> FastNoiseLite {
    let mut n = FastNoiseLite::with_seed(seed);
    n.set_noise_type(Some(NoiseType::OpenSimplex2));
    n.set_frequency(Some(freq));
    n.set_fractal_type(Some(FractalType::FBm));
    n.set_fractal_octaves(Some(octaves));
    n
}

/// Counts below were tuned on the first release's world; a region is this much of it.
const SHARE: f32 = (R * H) as f32 / (OLD_W * OLD_H) as f32;

fn start(plan: World, r: i32) -> Gen {
    let seed = plan.seed;
    let s = (seed ^ (seed >> 32)) as i32;
    let mix = (i64::from(r) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    Gen {
        w: plan,
        r,
        x0: r * R,
        x1: r * R + R,
        rng: Rng::new(seed ^ mix ^ 0x51ed),
        cave: noise(s, 0.022, 3),
        tunnel: noise(s.wrapping_add(71), 0.018, 2),
        patch: noise(s.wrapping_add(911), 0.06, 2),
    }
}

type Made = (Region, Vec<Place>);
type Jobs = Mutex<HashMap<(u64, i32, i32), JoinHandle<Made>>>;
/// Regions being made ahead of time on other threads.
fn jobs() -> &'static Jobs {
    static J: OnceLock<Jobs> = OnceLock::new();
    J.get_or_init(Jobs::default)
}
fn key(w: &World, r: i32) -> (u64, i32, i32) {
    (w.seed, w.hearth.0, r)
}
/// Starts making a region in the background. The result never depends on when this is called.
pub fn prepare(w: &World, r: i32) {
    let Ok(mut j) = jobs().lock() else { return };
    if j.len() > 12 {
        j.retain(|k, h| k.0 == w.seed && !h.is_finished());
    }
    j.entry(key(w, r)).or_insert_with(|| {
        let plan = w.plan();
        std::thread::spawn(move || make(plan, r))
    });
}
pub fn region(w: &World, r: i32) -> Made {
    let job = jobs().lock().ok().and_then(|mut j| j.remove(&key(w, r)));
    job.and_then(|h| h.join().ok()).unwrap_or_else(|| make(w.plan(), r))
}

/// Builds one region. Noise is sampled in world coordinates so neighbours meet without a seam, and
/// everything with a shape of its own stays inside the region's borders.
fn make(plan: World, r: i32) -> Made {
    let mut g = start(plan, r);
    g.w.insert(r, Region::empty());
    g.heights();
    g.terrain();
    g.caves();
    g.seals();
    g.ores();
    g.places();
    g.surface_sites();
    g.pools();
    g.loose_ceilings();
    g.decorate();
    g.surface_life();
    if g.w.legacy.is_none() && g.is_home() {
        g.hearth();
    }
    if g.w.legacy.is_some() {
        // Old worlds ended here, and a floor is a floor.
        for y in OLD_H - 4..H {
            for x in g.x0..g.x1 {
                g.w.put(x, y, tile::STILLSTONE);
                g.w.set_liquid(x, y, 0, false);
            }
        }
        g.w.places.retain(|p| p.y < OLD_H - 20);
    }
    let places = std::mem::take(&mut g.w.places);
    (g.w.take_region(r).unwrap_or_else(Region::empty), places)
}

pub fn generate(seed: u64) -> World {
    let mut w = head(seed);
    let home = w.hearth.0.div_euclid(R);
    for q in [home - 1, home + 1] {
        prepare(&w, q);
    }
    for q in [home, home - 1, home + 1] {
        w.ensure(q);
    }
    w
}

/// A glimpse of a seed for the New World screen: everything decided before any ground is made.
#[derive(Clone, Debug)]
pub struct Preview {
    pub name: String,
    pub climate: u8,
    pub omen: Omen,
    /// Ground level and country every `PREVIEW_STEP` tiles across the land around home.
    pub ground: Vec<(i32, u8)>,
}
pub const PREVIEW_STEP: i32 = 4;
pub const PREVIEW_SPAN: i32 = 520;

/// Costs well under a millisecond: no regions are made.
pub fn preview(seed: u64) -> Preview {
    let w = head(seed);
    let h = hills(&w);
    let ground = (-PREVIEW_SPAN..=PREVIEW_SPAN)
        .step_by(PREVIEW_STEP as usize)
        .map(|dx| {
            let x = w.hearth.0 + dx;
            (height(&w, &h, x), w.climate_at(x))
        })
        .collect();
    Preview { name: w.name, climate: w.climate, omen: w.omen, ground }
}

/// The name, climate, omen, layers and home of a mountain, with no ground yet.
fn head(seed: u64) -> World {
    let mut w = World::empty(seed);
    let r = &mut Rng::new(seed);
    w.name = names::world(r);
    w.climate = r.int(0, 3) as u8;
    w.omen = *r.pick(&Omen::ALL);
    let mut coin = |a, b| if r.chance(0.5) { a } else { b };
    let biomes = [
        BiomeId::Rootways,
        coin(BiomeId::Chime, BiomeId::Glowmoss),
        coin(BiomeId::Choir, BiomeId::Frost),
        coin(BiomeId::Ember, BiomeId::Ossuary),
        BiomeId::Hush,
    ];
    let mut top = 60;
    for (i, b) in biomes.into_iter().enumerate() {
        let bottom = if i == 4 { H } else { top + r.int(136, 152) };
        w.layers.push(Layer { biome: b, top, bottom });
        top = bottom;
    }
    // Ground level under the Hearth, so every region agrees on where home is.
    let y = height(&w, &hills(&w), w.hearth.0);
    w.hearth.1 = y - 1;
    w
}

fn hills(w: &World) -> FastNoiseLite {
    noise(w.seed as i32 ^ 0x55, 0.012, 4)
}
/// Ground level, the same whoever asks.
fn height(w: &World, hills: &FastNoiseLite, x: i32) -> i32 {
    let away = (x - w.hearth.0).abs() as f32;
    // High country further out, long low dunes in the sand, and changes between them eased.
    let wild = |x: i32| {
        if w.climate_at(x) == 3 { 0.55 } else { 1.0 + (away / 400.0 - 0.4).clamp(0.0, 0.45) }
    };
    let wild = (-3..=3).map(|k| wild(x + k * 8)).sum::<f32>() / 7.0;
    let d = (away / 40.0 - 0.35).clamp(0.0, 1.0) * wild;
    let h = 60.0 + hills.get_noise_2d(x as f32, 0.0) * 34.0 * d;
    let h = match w.legacy {
        Some((_, e)) if (OLD_W..OLD_W + 60).contains(&x) => {
            f32::from(e) + (h - f32::from(e)) * (x - OLD_W) as f32 / 60.0
        }
        Some((e, _)) if (-60..0).contains(&x) => f32::from(e) + (h - f32::from(e)) * -x as f32 / 60.0,
        _ => h,
    };
    h.clamp(20.0, 110.0) as i32
}

/// Where the five bells hang: within a region of home, the last one right beneath it.
pub fn bells(w: &World) -> Vec<(i32, usize)> {
    if w.legacy.is_some() {
        return vec![];
    }
    let mut r = Rng::new(w.seed ^ 0xbe11);
    let home = w.hearth.0.div_euclid(R);
    (0..5)
        .map(|i| {
            let x = (home + r.int(-1, 2)) * R + r.int(34, R - 34);
            (if i == 4 { w.hearth.0 } else { x }, i)
        })
        .collect()
}

impl Gen {
    fn is_home(&self) -> bool {
        (self.x0..self.x1).contains(&self.w.hearth.0)
    }
    fn heights(&mut self) {
        let n = hills(&self.w);
        for x in self.x0..self.x1 {
            let h = height(&self.w, &n, x);
            self.w.set_surface(x, h);
        }
    }

    fn terrain(&mut self) {
        for x in self.x0..self.x1 {
            let top = self.w.surface_at(x);
            let climate = self.w.climate_at(x);
            for y in top..H {
                let p = self.patch.get_noise_2d(x as f32, y as f32);
                let depth = y - top;
                let soil = 7 + (hash2(x / 3, 7) % 4) as i32;
                let b = self.w.biome_at(x, y);
                let base = biome_def(b).stone_id;
                let speckled = matches!(b, BiomeId::Surface | BiomeId::Rootways)
                    && self.cave.get_noise_2d(x as f32 + 3000.0, y as f32 * 1.4) > 0.42;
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
                    match b {
                        BiomeId::Surface | BiomeId::Rootways if p > 0.28 => tile::DIRT,
                        BiomeId::Surface | BiomeId::Rootways if p < -0.48 => tile::CLAY,
                        _ if speckled => tile::GRANITE,
                        BiomeId::Glowmoss if p > 0.42 => tile::CLAY,
                        BiomeId::Chime if p > 0.45 => tile::STONE,
                        BiomeId::Choir if p > 0.40 => tile::SAND,
                        BiomeId::Frost if p > 0.30 => tile::ICE,
                        BiomeId::Frost if p < -0.45 => tile::SNOW,
                        BiomeId::Ember if p > 0.45 => tile::OBSIDIAN,
                        BiomeId::Ossuary if p > 0.40 => tile::SAND,
                        _ => base,
                    }
                };
                self.w.put(x, y, t);
                if depth > 1 {
                    let soft = if climate == 3 { tile::SANDSTONE } else { tile::DIRT };
                    self.w.put_wall(x, y, if depth < soil { soft } else { base });
                }
            }
        }
    }

    fn caves(&mut self) {
        for x in self.x0..self.x1 {
            let top = self.w.surface_at(x);
            for y in top..H {
                let (sx, sy, open, width) = shape(self.w.biome_at(x, y));
                let (fx, fy) = (x as f32 * sx, y as f32 * sy);
                let near = ((y - top) as f32 / 26.0).min(1.0);
                let c = self.cave.get_noise_2d(fx, fy) * 1.6;
                let t = self.tunnel.get_noise_2d(fx + 900.0, fy).abs();
                let t2 = self.tunnel.get_noise_2d(fx - 400.0, fy * 1.3 + 500.0).abs();
                let hollow = c > open + (1.0 - near) * 0.6;
                if hollow || t < width * near || t2 < width * 0.7 * (near - 0.15) {
                    self.w.put(x, y, tile::AIR);
                    // The hearts of great caverns open onto the far dark.
                    if c > open + 0.16 && y > top + 30 {
                        self.w.put_wall(x, y, 0);
                    }
                }
            }
        }
        // A welcoming way in, not far from the settlement, and more of them out in the country.
        let home = self.w.hearth.0;
        let side = if self.rng.chance(0.5) { 1 } else { -1 };
        if self.is_home() {
            let x = home + side * self.rng.int(26, 34);
            self.mouth(x, side);
        } else {
            let x = self.rng.int(self.x0 + 50, self.x1 - 50);
            self.mouth(x, side);
        }
    }

    fn mouth(&mut self, at: i32, side: i32) {
        let mut x = at as f32;
        let mut y = self.w.surface_at(x as i32) as f32 - 1.0;
        for i in 0..70 {
            let r = 1.6 + 0.8 * ((i as f32) * 0.4).sin();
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
        let layers = self.w.layers.clone();
        for (i, l) in layers.iter().enumerate() {
            if i < 4 {
                for x in self.x0..self.x1 {
                    let wob = ((x as f32 * 0.11).sin() * 1.5) as i32;
                    for y in l.bottom - 2 + wob..l.bottom + 2 + wob {
                        self.w.put(x, y, tile::STILLSTONE);
                        self.w.put_wall(x, y, tile::HUSHSTONE);
                    }
                }
            }
            let spot = bells(&self.w).into_iter().find(|b| b.1 == i && (self.x0..self.x1).contains(&b.0));
            let Some((cx, _)) = spot else { continue };
            let last = i == 4;
            let floor = if last { H - 14 } else { l.bottom - 8 };
            self.bell_hall(cx, floor, if last { 22 } else { 14 }, if last { 15 } else { 10 });
            self.place(
                if last { PlaceKind::Heartbell } else { PlaceKind::Bell },
                cx,
                floor - 1,
                if last { 20 } else { 13 },
            );
        }
        for x in self.x0..self.x1 {
            for y in H - 4..H {
                self.w.put(x, y, tile::STILLSTONE);
            }
        }
    }

    fn bell_hall(&mut self, cx: i32, floor: i32, half: i32, high: i32) {
        for dx in -half..=half {
            // A gentle vault.
            let roof = high - (dx * dx) * 4 / (half * half);
            for dy in 0..roof {
                self.w.put(cx + dx, floor - 1 - dy, tile::AIR);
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
        self.w.put(cx, floor - 1, tile::BELL);
    }

    fn place(&mut self, kind: PlaceKind, x: i32, y: i32, r: i32) {
        let name = names::place(kind, &mut self.rng);
        self.w.places.push(Place { name, kind, x, y, r, found: false });
    }

    fn ores(&mut self) {
        let rich = if self.w.omen == Omen::LooseEarth { 1.5 } else { 1.0 };
        for l in self.w.layers.clone() {
            let area = (R * (l.bottom - l.top)) as f32 / 1000.0;
            // Both sisters' veins are scattered over the whole layer, and kept only in their own rock.
            let mut kinds = vec![l.biome];
            if l.biome.sister() != l.biome {
                kinds.push(l.biome.sister());
            }
            for (b, &(ore, density)) in
                kinds.iter().flat_map(|b| biome_def(*b).ore_ids.iter().map(move |o| (*b, o)))
            {
                let star = if ore == tile::QUARTZ && self.w.omen == Omen::Starfall { 2.5 } else { 1.0 };
                for _ in 0..(area * density * rich * star * 0.62) as i32 {
                    let (x, y) = (self.rng.int(self.x0 + 2, self.x1 - 2), self.rng.int(l.top, l.bottom));
                    // Metal lies deeper than coal: nothing a flint pick wants within a short dig of the grass.
                    if tile_def(ore).tier > 0 && y < self.w.surface_at(x) + 24 {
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
        for (ore, dx, deep) in [(tile::COPPER, -14, 28), (tile::COAL, 12, 13), (tile::COAL, -24, 13)] {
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
        for (li, l) in self.w.layers.clone().into_iter().enumerate() {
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

    fn room(&mut self, cx: i32, floor: i32, half: i32, high: i32, block: TileId) {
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

    fn build_place(&mut self, kind: PlaceKind, x: i32, y: i32, biome: BiomeId) {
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
                    BiomeId::Choir => (tile::GLOWCAP, tile::SILVER),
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

    fn cavern(&mut self, cx: i32, cy: i32, rx: i32, ry: i32) {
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

    fn floor_below(&self, x: i32, y: i32, max: i32) -> Option<i32> {
        (y..y + max).find(|&y| self.w.solid(x, y) && self.w.get(x, y - 1) == tile::AIR)
    }

    /// Fills closed basins so liquids start at rest.
    fn pools(&mut self) {
        for l in self.w.layers.clone() {
            let b = biome_def(l.biome);
            for _ in 0..(b.pools * 170.0 * SHARE) as i32 {
                let (x, y) = (self.rng.int(self.x0 + 4, self.x1 - 4), self.rng.int(l.top + 20, l.bottom - 6));
                if self.w.get(x, y) != tile::AIR || self.w.liquid(x, y).0 > 0 {
                    continue;
                }
                let mut seen = std::collections::HashSet::from([(x, y)]);
                let mut todo = vec![(x, y)];
                let mut ok = true;
                while let Some((cx, cy)) = todo.pop() {
                    // Nothing may lean on a neighbour that does not exist yet.
                    let edge = cx <= self.x0 || cx >= self.x1 - 1;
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
                        self.w.set_liquid(px, py, FULL, b.liquid == PoolKind::Lava);
                    }
                }
            }
        }
    }

    fn loose_ceilings(&mut self) {
        let n = if self.w.omen == Omen::LooseEarth { 900.0 } else { 330.0 } * SHARE;
        for _ in 0..n as i32 {
            let (x, y) = (self.rng.int(self.x0 + 4, self.x1 - 4), self.rng.int(90, H - 30));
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
        for y in 62..H - 5 {
            for x in self.x0..self.x1 {
                if self.w.get(x, y) != tile::AIR || y <= self.w.surface_at(x) + 3 {
                    continue;
                }
                let b = self.w.biome_def_at(x, y);
                let under = self.w.get(x, y + 1);
                let wet = self.w.liquid(x, y).0 > 0;
                if self.w.solid(x, y + 1) && under != tile::BRICK && under != tile::STILLSTONE && !wet {
                    let cluster = self.patch.get_noise_2d(x as f32 * 1.7, y as f32 * 1.7) > 0.05;
                    if !b.floor_ids.is_empty() && self.rng.chance(if cluster { 0.30 } else { 0.06 }) {
                        let t = *self.rng.pick(&b.floor_ids);
                        self.w.put(x, y, t);
                    }
                } else if self.w.solid(x, y - 1)
                    && !matches!(self.w.get(x, y - 1), tile::BRICK | tile::STILLSTONE | tile::RUBBLE)
                    && !b.ceil_ids.is_empty()
                    && self.rng.chance(0.14)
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
                matches!(p.kind, PlaceKind::Hut | PlaceKind::Warren | PlaceKind::Hold)
                    && (p.x - x).abs() < p.r + 2
            };
            if self.w.places.iter().any(site) {
                continue;
            }
            if climate == 3 {
                if x >= next_tree && !home {
                    (1..=self.rng.int(2, 5)).for_each(|d| self.w.put(x, y - d, tile::CACTUS));
                    next_tree = x + self.rng.int(6, 20);
                }
                continue;
            }
            if x >= next_tree && !home {
                self.tree(x, y - 1);
                next_tree = x + self.rng.int(3, 11);
            } else if self.rng.chance(0.05) {
                self.w.put(x, y - 1, tile::BERRYBUSH);
            } else if self.rng.chance(if climate == 1 { 0.1 } else { 0.55 }) {
                let t = if self.rng.chance(0.2) { tile::FLOWER } else { tile::TALLGRASS };
                self.w.put(x, y - 1, t);
            }
        }
    }

    fn tree(&mut self, x: i32, base: i32) {
        let h = self.rng.int(5, 11);
        grow_tree(&mut self.w, x, base, h);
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
    let cold = w.climate_at(x) == 1;
    for dy in -3..=4i32 {
        for dx in -3..=3i32 {
            let inside = if cold {
                // A fir: narrow at the tip, skirts below.
                dy >= -2 && dx.abs() <= i32::midpoint(dy, 3) && dy < h - 2
            } else {
                let wide = 2.2 + h as f32 * 0.13;
                (dx as f32 / wide).powi(2) + (dy as f32 / 2.3).powi(2) <= 1.05
            };
            if inside && w.get(x + dx, top + dy) == tile::AIR {
                w.put(x + dx, top + dy, tile::LEAVES);
            }
        }
    }
}
pub fn leaf_color(climate: u8) -> [u8; 3] {
    match climate % 3 {
        1 => [196, 214, 226],
        2 => [222, 136, 60],
        _ => [92, 154, 76],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(w: &World, t: TileId) -> usize {
        w.find_all(t).len()
    }

    #[test]
    fn worlds_are_deterministic_varied_and_complete() {
        let a = generate(7);
        assert_eq!(a.parts().regions, generate(7).parts().regions);
        assert_ne!(a.parts().regions, generate(8).parts().regions);
        for seed in 1..9 {
            let w = generate(seed);
            assert_eq!(count(&w, tile::BELL), 5, "seed {seed}");
            assert!(count(&w, tile::CHEST) >= 8);
            assert!(count(&w, tile::CAGE) >= 3, "seed {seed}");
            let (mut air, mut all) = (0, 0);
            for x in -R..R * 2 {
                for y in 130..H {
                    all += 1;
                    air += i32::from(!w.solid(x, y));
                }
            }
            let frac = air as f32 / all as f32;
            assert!((0.12..0.60).contains(&frac), "seed {seed}: {frac}");
            for ore in [tile::COPPER, tile::SILVER, tile::DEEPSTEEL, tile::EMBERGLASS, tile::HEARTSONG] {
                let n = count(&w, ore);
                assert!(n > 120, "seed {seed}: {} x{n}", tile_def(ore).name);
            }
        }
    }

    #[test]
    fn the_land_goes_on_and_does_not_depend_on_the_way_there() {
        let (mut a, mut b) = (generate(11), generate(11));
        (2..9).for_each(|r| a.ensure(r));
        (2..9).rev().for_each(|r| b.ensure(r));
        a.ensure(-40);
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
        w.keep_near(&[5000]);
        assert!(!w.is_hot(0));
        assert_eq!(w.hot_regions().len(), 3);
        w.keep_near(&[30]);
        assert_eq!(w.get(30, 70), tile::BRICK);
        assert!(w.hot_regions().len() <= 4);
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
}
