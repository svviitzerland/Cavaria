//! Builds a whole mountain from a seed.
use super::db::{BiomeId, PoolKind, TileId, biome_def, tile, tile_def};
use super::names;
use super::rng::{Rng, hash2};
use super::world::{FULL, H, Layer, Omen, Place, PlaceKind, W, World};
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType};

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

pub fn generate(seed: u64) -> World {
    let s = (seed ^ (seed >> 32)) as i32;
    let mut g = Gen {
        w: World::empty(seed),
        rng: Rng::new(seed),
        cave: noise(s, 0.022, 3),
        tunnel: noise(s.wrapping_add(71), 0.018, 2),
        patch: noise(s.wrapping_add(911), 0.06, 2),
    };
    g.layout();
    g.terrain();
    g.caves();
    g.seals();
    g.ores();
    g.places();
    g.pools();
    g.loose_ceilings();
    g.decorate();
    g.surface_life();
    g.hearth();
    g.w
}

impl Gen {
    fn layout(&mut self) {
        let r = &mut self.rng;
        self.w.name = names::world(r);
        self.w.climate = r.int(0, 3) as u8;
        self.w.omen = *r.pick(&Omen::ALL);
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
            let bottom = if i == 4 { H } else { top + self.rng.int(100, 116) };
            self.w.layers.push(Layer { biome: b, top, bottom });
            top = bottom;
        }
        let hills = noise(self.w.seed as i32 ^ 0x55, 0.012, 4);
        for x in 0..W {
            // Flat near the middle so the settlement has room.
            let d = ((x - W / 2).abs() as f32 / 40.0 - 0.35).clamp(0.0, 1.0);
            let edge = ((x.min(W - 1 - x)) as f32 / 30.0).min(1.0);
            let h = 60.0 + hills.get_noise_2d(x as f32, 0.0) * 34.0 * d - (1.0 - edge) * 22.0;
            self.w.surface[x as usize] = h as i16;
        }
    }

    fn terrain(&mut self) {
        for x in 0..W {
            let top = self.w.surface_at(x);
            for y in top..H {
                let p = self.patch.get_noise_2d(x as f32, y as f32);
                let depth = y - top;
                let soil = 7 + (hash2(x / 3, 7) % 4) as i32;
                let b = self.w.biome_at(x, y);
                let base = biome_def(b).stone_id;
                let t = if depth == 0 {
                    if self.w.climate == 1 { tile::SNOW } else { tile::GRASS }
                } else if self.w.climate == 1 && depth < 3 {
                    tile::SNOW
                } else if depth < soil {
                    tile::DIRT
                } else {
                    match b {
                        BiomeId::Surface | BiomeId::Rootways if p > 0.28 => tile::DIRT,
                        BiomeId::Surface | BiomeId::Rootways if p < -0.48 => tile::CLAY,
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
                    self.w.put_wall(x, y, if depth < soil { tile::DIRT } else { base });
                }
            }
        }
    }

    fn caves(&mut self) {
        for x in 0..W {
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
        // A welcoming way in, not far from the settlement.
        let side = if self.rng.chance(0.5) { 1 } else { -1 };
        let mut x = (W / 2 + side * self.rng.int(26, 34)) as f32;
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
                for x in 0..W {
                    let wob = ((x as f32 * 0.11).sin() * 1.5) as i32;
                    for y in l.bottom - 2 + wob..l.bottom + 2 + wob {
                        self.w.put(x, y, tile::STILLSTONE);
                        self.w.put_wall(x, y, tile::HUSHSTONE);
                    }
                }
            }
            let last = i == 4;
            let cx = if last { W / 2 } else { self.rng.int(60, W - 60) };
            let floor = if last { H - 14 } else { l.bottom - 8 };
            self.bell_hall(cx, floor, if last { 22 } else { 14 }, if last { 15 } else { 10 });
            self.place(
                if last { PlaceKind::Heartbell } else { PlaceKind::Bell },
                cx,
                floor - 1,
                if last { 20 } else { 13 },
            );
        }
        for x in 0..W {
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
            let area = (W * (l.bottom - l.top)) as f32 / 1000.0;
            for &(ore, density) in &biome_def(l.biome).ore_ids {
                let star = if ore == tile::QUARTZ && self.w.omen == Omen::Starfall { 2.5 } else { 1.0 };
                for _ in 0..(area * density * rich * star * 0.62) as i32 {
                    let (x, y) = (self.rng.int(2, W - 2), self.rng.int(l.top, l.bottom));
                    self.vein(x, y, ore);
                }
            }
        }
        // Copper and coal guaranteed close to home.
        for (ore, dx) in [(tile::COPPER, -14), (tile::COAL, 12), (tile::COPPER, 20), (tile::COAL, -24)] {
            let x = W / 2 + dx;
            let y = self.w.surface_at(x) + self.rng.int(13, 18);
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
            if li == 0 {
                kinds.push(PlaceKind::Camp);
            }
            let slots = kinds.len() as i32;
            for i in 0..slots {
                let k = kinds.swap_remove(self.rng.int(0, kinds.len() as i32) as usize);
                for _ in 0..12 {
                    let x = 18 + (W - 36) * i / slots + self.rng.int(0, (W - 36) / slots);
                    let y = self.rng.int(l.top + 26, l.bottom - 24);
                    if self.w.places.iter().all(|p| (p.x - x).abs() > 22 || (p.y - y).abs() > 20) {
                        self.build_place(k, x, y, l.biome);
                        break;
                    }
                }
            }
        }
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
            for _ in 0..(b.pools * 170.0) as i32 {
                let (x, y) = (self.rng.int(4, W - 4), self.rng.int(l.top + 20, l.bottom - 6));
                if self.w.get(x, y) != tile::AIR || self.w.liquid(x, y).0 > 0 {
                    continue;
                }
                let mut seen = std::collections::HashSet::from([(x, y)]);
                let mut todo = vec![(x, y)];
                let mut ok = true;
                while let Some((cx, cy)) = todo.pop() {
                    if seen.len() > 420 || self.w.liquid(cx, cy).0 > 0 {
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
        let n = if self.w.omen == Omen::LooseEarth { 900 } else { 330 };
        for _ in 0..n {
            let (x, y) = (self.rng.int(4, W - 4), self.rng.int(90, H - 30));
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
            for x in 1..W - 1 {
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
        let mut next_tree = 4;
        for x in 2..W - 2 {
            let y = self.w.surface_at(x);
            if self.w.get(x, y) == tile::AIR || self.w.get(x, y - 1) != tile::AIR {
                continue;
            }
            let home = (x - W / 2).abs() < 14;
            if x >= next_tree && !home {
                self.tree(x, y - 1);
                next_tree = x + self.rng.int(3, 11);
            } else if self.rng.chance(0.05) {
                self.w.put(x, y - 1, tile::BERRYBUSH);
            } else if self.rng.chance(if self.w.climate == 1 { 0.1 } else { 0.55 }) {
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
        let cx = W / 2;
        let y = self.w.surface_at(cx);
        for x in cx - 12..=cx + 12 {
            let top = self.w.surface_at(x);
            for yy in y - 10..y {
                if x.abs_diff(cx) < 12 {
                    self.w.put(x, yy, tile::AIR);
                    self.w.put_wall(x, yy, 0);
                }
            }
            for yy in y..top.max(y) + 1 {
                if !self.w.solid(x, yy) {
                    self.w.put(x, yy, tile::DIRT);
                }
            }
            self.w.put(x, y, if self.w.climate == 1 { tile::SNOW } else { tile::GRASS });
            self.w.surface[x as usize] = y as i16;
        }
        self.w.put(cx, y - 1, tile::HEARTH);
        self.w.hearth = (cx, y - 1);
        for dx in [-11, -8, 9, 11] {
            self.w.put(cx + dx, y - 1, tile::FLOWER);
        }
        self.w.places.push(Place {
            name: "The Hearth".into(),
            kind: PlaceKind::Hearth,
            x: cx,
            y: y - 1,
            r: 10,
            found: true,
        });
    }
}

/// Grows a tree whose lowest trunk tile is at `base`.
pub fn grow_tree(w: &mut World, x: i32, base: i32, h: i32) {
    for i in 0..h {
        if w.solid(x, base - i) {
            return;
        }
        w.put(x, base - i, tile::TRUNK);
    }
    let top = base - h;
    for dy in -2..=2i32 {
        for dx in -2..=2i32 {
            if dx * dx + dy * dy <= 5 && w.get(x + dx, top + dy) == tile::AIR {
                w.put(x + dx, top + dy, tile::LEAVES);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_are_deterministic_varied_and_complete() {
        let a = generate(7);
        assert_eq!(a.fg, generate(7).fg);
        assert_ne!(a.fg, generate(8).fg);
        for seed in 1..9 {
            let w = generate(seed);
            assert_eq!(w.fg.iter().filter(|t| **t == tile::BELL).count(), 5, "seed {seed}");
            assert!(w.fg.iter().filter(|t| **t == tile::CHEST).count() >= 8);
            assert!(w.fg.iter().filter(|t| **t == tile::CAGE).count() >= 4);
            let air = w.fg.iter().skip((70 * W) as usize).filter(|t| !tile_def(**t).solid).count();
            let frac = air as f32 / (W * (H - 70)) as f32;
            assert!((0.12..0.60).contains(&frac), "seed {seed}: {frac}");
            for ore in [tile::COPPER, tile::SILVER, tile::DEEPSTEEL, tile::EMBERGLASS, tile::HEARTSONG] {
                let n = w.fg.iter().filter(|t| **t == ore).count();
                assert!(n > 120, "seed {seed}: {} x{n}", tile_def(ore).name);
            }
        }
    }

    #[test]
    fn liquids_start_at_rest() {
        let mut w = generate(3);
        for y in 0..H {
            for x in 0..W {
                if w.liquid(x, y).0 > 0 {
                    w.wake(x, y);
                }
            }
        }
        (0..40).for_each(|t| w.step(t));
        assert!(w.active_count() < 4000, "{}", w.active_count());
    }
}
