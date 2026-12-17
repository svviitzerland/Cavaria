//! Tile grid, liquids, loose ground and everything else that is "the mountain".
use super::db::{BiomeDef, BiomeId, Loose, Needs, TileId, biome_def, tile, tile_def};
use super::rng::hash2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Depth of the world. There is no width.
pub const H: i32 = 800;
/// Width of one region.
pub const R: i32 = 200;
/// Size of worlds made by the first release; they become two regions when loaded.
pub const OLD_W: i32 = 400;
pub const OLD_H: i32 = 640;
pub const FULL: u8 = 100;
const LAVA_BIT: u8 = 0x80;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlaceKind {
    Hearth,
    Bell,
    Heartbell,
    Camp,
    Vault,
    Shrine,
    Lake,
    Gallery,
    Garden,
    Bones,
    /// An abandoned house on the surface.
    Hut,
    /// Where the Dimmers come from.
    Warren,
    /// A village of another clan.
    Hold,
}
/// A named spot worth finding.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Place {
    pub name: String,
    pub kind: PlaceKind,
    pub x: i32,
    pub y: i32,
    pub r: i32,
    pub found: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Layer {
    pub biome: BiomeId,
    pub top: i32,
    pub bottom: i32,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Omen {
    Ringing,
    LooseEarth,
    LongNights,
    Plenty,
    ThinVeil,
    Starfall,
}
impl Omen {
    pub const ALL: [Omen; 6] =
        [Omen::Ringing, Omen::LooseEarth, Omen::LongNights, Omen::Plenty, Omen::ThinVeil, Omen::Starfall];
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Omen::Ringing => ("The Ringing Years", "Noise carries further, and songs are stronger."),
            Omen::LooseEarth => ("Loose Earth", "Ceilings fall easily, but the veins run rich."),
            Omen::LongNights => ("The Long Nights", "Nights last longer, and deeds done in them weigh more."),
            Omen::Plenty => ("A Year of Plenty", "More beasts, more berries, more wanderers."),
            Omen::ThinVeil => ("The Thin Veil", "The Hush rises more often, and leaves more behind."),
            Omen::Starfall => ("Starfall", "Singing quartz is everywhere. The deep stirs sooner."),
        }
    }
}

/// One slice of country, `R` tiles wide and as deep as the world goes.
#[derive(Clone, Serialize, Deserialize)]
pub struct Region {
    fg: Vec<u8>,
    bg: Vec<u8>,
    /// Per-tile state: crop growth, triggered rubble, tree variant.
    meta: Vec<u8>,
    liq: Vec<u8>,
    explored: Vec<u8>,
    surface: Vec<i16>,
}
impl Region {
    pub fn empty() -> Self {
        let n = (R * H) as usize;
        Region {
            fg: vec![0; n],
            bg: vec![0; n],
            meta: vec![0; n],
            liq: vec![0; n],
            explored: vec![0; n],
            surface: vec![60; R as usize],
        }
    }
    fn pack(&self) -> Vec<u8> {
        lz4_flex::compress_prepend_size(&postcard::to_stdvec(self).expect("a region always serialises"))
    }
    fn unpack(b: &[u8]) -> Option<Self> {
        let raw = lz4_flex::decompress_size_prepended(b).ok()?;
        let r: Region = postcard::from_bytes(&raw).ok()?;
        let n = (R * H) as usize;
        let whole = [&r.fg, &r.bg, &r.meta, &r.liq, &r.explored].iter().all(|v| v.len() == n);
        let known = r.fg.iter().chain(&r.bg).all(|t| (*t as usize) < tile::NAMES.len());
        (whole && known && r.surface.len() == R as usize).then_some(r)
    }
}

/// Everything needed to make any part of a mountain, in any order.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Parts {
    pub regions: Vec<(i32, Vec<u8>)>,
    /// Ground level at both edges of a world made before regions existed.
    pub legacy: Option<(i16, i16)>,
    pub woken: Vec<bool>,
}

/// The mountain has no left or right end: regions are made from the seed when somebody comes near,
/// and folded away, compressed, when everybody has left.
pub struct World {
    pub seed: u64,
    pub name: String,
    pub climate: u8,
    pub omen: Omen,
    pub layers: Vec<Layer>,
    pub places: Vec<Place>,
    pub hearth: (i32, i32),
    pub legacy: Option<(i16, i16)>,
    /// Layers whose seal has been rung open.
    pub woken: Vec<bool>,
    hot: Vec<Option<Box<Region>>>,
    /// Region index of `hot[0]`.
    base: i32,
    cold: BTreeMap<i32, Vec<u8>>,
    /// Partially dug tiles.
    pub damage: HashMap<(i32, i32), f32>,
    /// Tiles to look at next step, as (y, x).
    active: HashSet<(i32, i32)>,
    pub fallen: Vec<(i32, i32, TileId)>,
    pub popped: Vec<(i32, i32, TileId)>,
    /// Trunks that have lost their footing.
    pub toppled: Vec<(i32, i32)>,
    /// Chunks (`CHUNK` tiles square) changed since this was last emptied. Only kept when someone
    /// asks, by setting it to `Some`: a server sends these to its players.
    pub dirty: Option<HashSet<(i32, i32)>>,
    /// Chunks whose ground changed, and regions newly in memory, since the rooms were last looked
    /// at (rooms.rs). Ordered, so the rooms come out the same on every machine.
    pub edits: BTreeSet<(i32, i32)>,
    pub fresh: Vec<i32>,
}

/// Side of a chunk, the unit in which changed ground is sent over the network.
pub const CHUNK: i32 = 16;
/// One chunk of ground as sent over the network: tiles, walls, per-tile state and liquid.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Chunk {
    pub cx: i32,
    pub cy: i32,
    pub fg: Vec<u8>,
    pub bg: Vec<u8>,
    pub meta: Vec<u8>,
    pub liq: Vec<u8>,
}

/// The shape worlds were saved in by the first release. Newer saves leave the grids empty here and
/// keep their regions in `Parts`.
#[derive(Serialize, Deserialize)]
struct Flat {
    seed: u64,
    name: String,
    climate: u8,
    omen: Omen,
    fg: Vec<u8>,
    bg: Vec<u8>,
    meta: Vec<u8>,
    liq: Vec<u8>,
    explored: Vec<u8>,
    surface: Vec<i16>,
    layers: Vec<Layer>,
    places: Vec<Place>,
    hearth: (i32, i32),
}
impl Serialize for World {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Flat {
            seed: self.seed,
            name: self.name.clone(),
            climate: self.climate,
            omen: self.omen,
            fg: vec![],
            bg: vec![],
            meta: vec![],
            liq: vec![],
            explored: vec![],
            surface: vec![],
            layers: self.layers.clone(),
            places: self.places.clone(),
            hearth: self.hearth,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for World {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let f = Flat::deserialize(d)?;
        let mut w = World::empty(f.seed);
        w.layers = f.layers.clone();
        let n = (OLD_W * OLD_H) as usize;
        let grids = [&f.fg, &f.bg, &f.meta, &f.liq, &f.explored];
        let old = grids.iter().all(|v| v.len() == n) && f.surface.len() == OLD_W as usize;
        if old {
            w.adopt(&f);
        } else if !f.fg.is_empty() {
            return Err(serde::de::Error::custom("the world has an unknown size"));
        }
        w.name = f.name;
        w.climate = f.climate;
        w.omen = f.omen;
        w.places = f.places.clone();
        w.hearth = f.hearth;
        Ok(w)
    }
}

impl World {
    pub fn empty(seed: u64) -> Self {
        World {
            seed,
            name: String::new(),
            climate: 0,
            omen: Omen::Plenty,
            layers: vec![],
            places: vec![],
            hearth: (R / 2, 60),
            legacy: None,
            woken: vec![false; 5],
            hot: vec![],
            base: 0,
            cold: BTreeMap::new(),
            damage: HashMap::new(),
            active: HashSet::new(),
            fallen: vec![],
            popped: vec![],
            toppled: vec![],
            dirty: None,
            edits: BTreeSet::new(),
            fresh: vec![],
        }
    }
    /// The same mountain without any ground in it: what the generator starts from.
    pub fn plan(&self) -> World {
        World {
            name: self.name.clone(),
            climate: self.climate,
            omen: self.omen,
            layers: self.layers.clone(),
            hearth: self.hearth,
            legacy: self.legacy,
            ..World::empty(self.seed)
        }
    }

    // ---- regions -------------------------------------------------------------------------------

    #[inline]
    fn at(&self, x: i32, y: i32) -> Option<(&Region, usize)> {
        if !(0..H).contains(&y) {
            return None;
        }
        let r = x.div_euclid(R);
        let g = self.hot.get((r - self.base) as usize)?.as_deref()?;
        Some((g, (y * R + x - r * R) as usize))
    }
    #[inline]
    fn at_mut(&mut self, x: i32, y: i32) -> Option<(&mut Region, usize)> {
        if !(0..H).contains(&y) {
            return None;
        }
        let r = x.div_euclid(R);
        let g = self.hot.get_mut((r - self.base) as usize)?.as_deref_mut()?;
        Some((g, (y * R + x - r * R) as usize))
    }
    pub fn is_hot(&self, r: i32) -> bool {
        self.hot.get((r - self.base) as usize).is_some_and(Option::is_some)
    }
    /// Regions in memory, west to east.
    pub fn hot_regions(&self) -> Vec<i32> {
        (0..self.hot.len() as i32).map(|i| i + self.base).filter(|r| self.is_hot(*r)).collect()
    }
    pub fn insert(&mut self, r: i32, g: Region) {
        if self.hot.is_empty() {
            self.base = r;
        }
        while r < self.base {
            self.hot.insert(0, None);
            self.base -= 1;
        }
        while r >= self.base + self.hot.len() as i32 {
            self.hot.push(None);
        }
        self.hot[(r - self.base) as usize] = Some(Box::new(g));
        self.fresh.push(r);
        // Seals rung while nobody was looking are open here too.
        for i in 0..self.woken.len() {
            if self.woken[i] {
                self.open_seal(i, r * R, r * R + R);
            }
        }
    }
    fn open_seal(&mut self, layer: usize, x0: i32, x1: i32) {
        let Some(l) = self.layers.get(layer).copied() else { return };
        for y in l.bottom - 6..l.bottom + 6 {
            for x in x0..x1 {
                if self.get(x, y) == tile::STILLSTONE {
                    self.put(x, y, tile::WOKENSTONE);
                    self.put_wall(x, y, tile::STONE);
                }
            }
        }
    }
    /// Makes a region real: from memory, from its folded copy, or from the seed.
    pub fn ensure(&mut self, r: i32) {
        if self.is_hot(r) {
            return;
        }
        if let Some(g) = self.cold.remove(&r).and_then(|b| Region::unpack(&b)) {
            self.insert(r, g);
            return;
        }
        let (g, places) = super::worldgen::region(self, r);
        self.insert(r, g);
        self.places.extend(places);
    }
    /// Keeps the country around some points ready, and folds away what is far from all of them.
    pub fn keep_near(&mut self, points: &[i32]) {
        let mut keep: Vec<i32> = vec![];
        for x in points {
            let r = x.div_euclid(R);
            keep.extend([r - 1, r, r + 1]);
            for q in [r - 2, r + 2] {
                if !self.is_hot(q) && !self.cold.contains_key(&q) {
                    super::worldgen::prepare(self, q);
                }
            }
        }
        for r in &keep {
            self.ensure(*r);
        }
        for i in 0..self.hot.len() {
            let r = self.base + i as i32;
            if keep.iter().all(|k| (k - r).abs() > 2)
                && let Some(g) = self.hot[i].take()
            {
                self.cold.insert(r, g.pack());
                let gone = |x: i32| x.div_euclid(R) == r;
                self.active.retain(|c| !gone(c.1));
                self.damage.retain(|c, _| !gone(c.0));
            }
        }
    }
    pub fn take_region(&mut self, r: i32) -> Option<Region> {
        self.hot.get_mut((r - self.base) as usize)?.take().map(|b| *b)
    }
    pub fn parts(&self) -> Parts {
        let mut regions: Vec<(i32, Vec<u8>)> = self.cold.iter().map(|(r, b)| (*r, b.clone())).collect();
        for r in self.hot_regions() {
            if let Some((g, _)) = self.at(r * R, 0) {
                regions.push((r, g.pack()));
            }
        }
        Parts { regions, legacy: self.legacy, woken: self.woken.clone() }
    }
    pub fn set_parts(&mut self, p: Parts) -> Result<(), String> {
        self.legacy = p.legacy;
        self.woken = p.woken;
        self.woken.resize(5, false);
        for (r, b) in p.regions {
            if Region::unpack(&b).is_none() {
                return Err(format!("region {r} is damaged"));
            }
            self.cold.insert(r, b);
        }
        Ok(())
    }
    /// Cuts a world from the first release into regions 0 and 1.
    fn adopt(&mut self, f: &Flat) {
        self.legacy = Some((f.surface[0], f.surface[OLD_W as usize - 1]));
        for r in 0..OLD_W / R {
            let mut g = Region::empty();
            g.fg.fill(tile::STILLSTONE);
            for y in 0..OLD_H {
                let from = (y * OLD_W + r * R) as usize;
                let to = (y * R) as usize;
                let n = R as usize;
                g.fg[to..to + n].copy_from_slice(&f.fg[from..from + n]);
                g.bg[to..to + n].copy_from_slice(&f.bg[from..from + n]);
                g.meta[to..to + n].copy_from_slice(&f.meta[from..from + n]);
                g.liq[to..to + n].copy_from_slice(&f.liq[from..from + n]);
                g.explored[to..to + n].copy_from_slice(&f.explored[from..from + n]);
            }
            let a = (r * R) as usize;
            g.surface.copy_from_slice(&f.surface[a..a + R as usize]);
            self.insert(r, g);
        }
    }
    /// Reads folded regions too, for the map: calls `f(x, y, tile, wall, (liquid, lava))` for seen tiles.
    pub fn survey(&self, r: i32, mut f: impl FnMut(i32, i32, TileId, TileId, (u8, bool), bool)) {
        let thawed;
        let g = match self.at(r * R, 0) {
            Some((g, _)) => g,
            None => match self.cold.get(&r).and_then(|b| Region::unpack(b)) {
                Some(g) => {
                    thawed = g;
                    &thawed
                }
                None => return,
            },
        };
        for (i, _) in g.explored.iter().enumerate().filter(|(_, e)| **e > 0) {
            let l = g.liq[i];
            let (x, y) = (r * R + i as i32 % R, i as i32 / R);
            let sky = y <= i32::from(g.surface[(x - r * R) as usize]);
            f(x, y, g.fg[i], g.bg[i], (l & 0x7f, l & LAVA_BIT != 0), sky);
        }
    }
    /// Every region that exists, in memory or folded away.
    pub fn known_regions(&self) -> Vec<i32> {
        let mut v: Vec<i32> = self.cold.keys().copied().chain(self.hot_regions()).collect();
        v.sort_unstable();
        v
    }
    /// Marks everything loaded as seen (screenshots and tests).
    pub fn reveal_all(&mut self) {
        for r in self.hot_regions() {
            if let Some((g, _)) = self.at_mut(r * R, 0) {
                g.explored.fill(1);
            }
        }
    }
    /// Every loaded tile of a kind.
    pub fn find_all(&self, t: TileId) -> Vec<(i32, i32)> {
        let mut v = vec![];
        for r in self.hot_regions() {
            if let Some((g, _)) = self.at(r * R, 0) {
                let hits = g.fg.iter().enumerate().filter(|(_, f)| **f == t);
                v.extend(hits.map(|(i, _)| (r * R + i as i32 % R, i as i32 / R)));
            }
        }
        v
    }
    pub fn see(&mut self, x: i32, y: i32) {
        if let Some((g, i)) = self.at_mut(x, y) {
            g.explored[i] = 1;
        }
    }
    pub fn set_surface(&mut self, x: i32, y: i32) {
        if let Some((g, i)) = self.at_mut(x, 0) {
            g.surface[i] = y as i16;
        }
    }

    // ---- tiles ---------------------------------------------------------------------------------

    #[inline]
    pub fn inside(_x: i32, y: i32) -> bool {
        (0..H).contains(&y)
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> TileId {
        match self.at(x, y) {
            Some((g, i)) => g.fg[i],
            None if y < 0 => tile::AIR,
            None => tile::STILLSTONE,
        }
    }
    #[inline]
    pub fn wall(&self, x: i32, y: i32) -> TileId {
        self.at(x, y).map_or(0, |(g, i)| g.bg[i])
    }
    #[inline]
    pub fn solid(&self, x: i32, y: i32) -> bool {
        tile_def(self.get(x, y)).solid
    }
    #[inline]
    pub fn opaque(&self, x: i32, y: i32) -> bool {
        tile_def(self.get(x, y)).opaque
    }
    pub fn meta(&self, x: i32, y: i32) -> u8 {
        self.at(x, y).map_or(0, |(g, i)| g.meta[i])
    }
    pub fn set_meta(&mut self, x: i32, y: i32, m: u8) {
        if let Some((g, i)) = self.at_mut(x, y) {
            g.meta[i] = m;
            self.touch(x, y);
        }
    }
    #[inline]
    fn touch(&mut self, x: i32, y: i32) {
        if let Some(d) = &mut self.dirty {
            d.insert((x.div_euclid(CHUNK), y.div_euclid(CHUNK)));
        }
    }
    /// Sets a tile without waking neighbours (world generation).
    pub fn put(&mut self, x: i32, y: i32, t: TileId) {
        if let Some((g, i)) = self.at_mut(x, y) {
            let was = std::mem::replace(&mut g.fg[i], t);
            g.meta[i] = 0;
            self.touch(x, y);
            if was != t {
                self.edits.insert((x.div_euclid(CHUNK), y.div_euclid(CHUNK)));
            }
        }
    }
    pub fn put_wall(&mut self, x: i32, y: i32, t: TileId) {
        if let Some((g, i)) = self.at_mut(x, y) {
            g.bg[i] = t;
            self.touch(x, y);
        }
    }
    /// Sets a tile and lets the surroundings react.
    pub fn set(&mut self, x: i32, y: i32, t: TileId) {
        self.put(x, y, t);
        if tile_def(t).solid {
            self.set_liquid(x, y, 0, false);
        }
        self.damage.remove(&(x, y));
        self.wake(x, y);
    }
    pub fn wake(&mut self, x: i32, y: i32) {
        for dy in -1..=1 {
            for dx in -1..=1 {
                if Self::inside(x + dx, y + dy) {
                    self.active.insert((y + dy, x + dx));
                }
            }
        }
    }
    /// Liquid amount (0..=100) and whether it is lava.
    #[inline]
    pub fn liquid(&self, x: i32, y: i32) -> (u8, bool) {
        let l = self.at(x, y).map_or(0, |(g, i)| g.liq[i]);
        (l & 0x7f, l & LAVA_BIT != 0)
    }
    pub fn set_liquid(&mut self, x: i32, y: i32, amt: u8, lava: bool) {
        if let Some((g, i)) = self.at_mut(x, y) {
            let l = if amt == 0 { 0 } else { amt.min(FULL) | if lava { LAVA_BIT } else { 0 } };
            if g.liq[i] != l {
                g.liq[i] = l;
                self.touch(x, y);
            }
        }
    }
    pub fn biome_at(&self, x: i32, y: i32) -> BiomeId {
        if y < self.surface_at(x) + 12 {
            return BiomeId::Surface;
        }
        let i = self.layer_index(y);
        let Some(l) = self.layers.get(i) else { return BiomeId::Hush };
        // Home keeps its own biome; further out it trades places with its sister, always on one side first.
        let dx = x - self.hearth.0 + ((y as f32 * 0.07).sin() * 9.0) as i32;
        let cell = (dx + 120).div_euclid(240);
        let h = hash2(self.seed as i32 ^ (cell * 7919), i as i32 + 5);
        let side = if hash2(self.seed as i32, i as i32 + 5) & 1 == 0 { 1 } else { -1 };
        let other = match cell {
            0 => false,
            c if c == side => true,
            _ => h & 1 == 0,
        };
        if other { l.biome.sister() } else { l.biome }
    }
    /// Surface country: 0 green wood, 1 snow, 2 red wood, 3 dunes. Home keeps the world's own.
    pub fn climate_at(&self, x: i32) -> u8 {
        let dx = x - self.hearth.0;
        if dx.abs() <= 205 {
            return self.climate;
        }
        // Neighbouring countries always differ: each is one to three steps on from the last.
        let n = (dx.abs() - 205) / 230;
        (0..=n).fold(self.climate, |c, k| {
            (c + 1 + (hash2(k * dx.signum() + 900, self.seed as i32) % 3) as u8) % 4
        })
    }
    pub fn biome_def_at(&self, x: i32, y: i32) -> &'static BiomeDef {
        biome_def(self.biome_at(x, y))
    }
    pub fn layer_index(&self, y: i32) -> usize {
        self.layers.iter().position(|l| y < l.bottom).unwrap_or(self.layers.len() - 1)
    }
    pub fn surface_at(&self, x: i32) -> i32 {
        self.at(x, 0).map_or(60, |(g, i)| i32::from(g.surface[i]))
    }
    /// 0 at the surface, 1 at the bottom of the world.
    pub fn depth01(&self, y: f32) -> f32 {
        ((y - 60.0) / (H as f32 - 60.0)).clamp(0.0, 1.0)
    }
    /// Metres below the Hearth, for display and records.
    pub fn depth_m(&self, y: f32) -> i32 {
        ((y - self.hearth.1 as f32) * 1.5).max(0.0) as i32
    }

    /// Can an object with the given needs stay at x, y?
    pub fn supported(&self, x: i32, y: i32, t: TileId) -> bool {
        let d = tile_def(t);
        let door = |t: TileId| matches!(t, tile::DOOR | tile::DOOR_OPEN);
        let below =
            self.solid(x, y + 1) || (d.frail || t == tile::TORCH) && tile_def(self.get(x, y + 1)).platform;
        match d.needs {
            Needs::Nothing => true,
            Needs::Below if t == tile::CACTUS && self.get(x, y + 1) == tile::CACTUS => true,
            // A doorway of stacked doors stands on its lowest door, open or shut.
            Needs::Below if door(t) && door(self.get(x, y + 1)) => true,
            // Wide things (beds, stations) need more than a single post under their middle.
            Needs::Below if d.wide => {
                let held = |x: i32| self.solid(x, y + 1) || tile_def(self.get(x, y + 1)).platform;
                held(x) && (held(x - 1) || held(x + 1))
            }
            Needs::Below => below || tile_def(self.get(x, y + 1)).platform,
            Needs::Above => self.solid(x, y - 1),
            Needs::Any => {
                below
                    || self.solid(x - 1, y)
                    || self.solid(x + 1, y)
                    || self.wall(x, y) != 0
                    || self.solid(x, y - 1)
            }
        }
    }

    /// How far a sound effectively travels from a to b: rock muffles.
    pub fn sound_distance(&self, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
        let d = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
        let steps = d as i32;
        let mut solid = 0.0;
        for i in 1..steps {
            let t = i as f32 / steps as f32;
            if self.opaque((ax + (bx - ax) * t) as i32, (ay + (by - ay) * t) as i32) {
                solid += 1.0;
            }
        }
        d + solid * 1.3
    }
    /// True when no opaque tile blocks the straight line.
    pub fn sees(&self, ax: f32, ay: f32, bx: f32, by: f32) -> bool {
        let d = ((ax - bx).powi(2) + (ay - by).powi(2)).sqrt();
        let steps = (d * 2.0) as i32;
        (1..steps).all(|i| {
            let t = i as f32 / steps as f32;
            !self.opaque((ax + (bx - ax) * t).floor() as i32, (ay + (by - ay) * t).floor() as i32)
        })
    }

    /// Shakes rubble loose around a loud noise. Returns how many tiles let go.
    pub fn loosen(&mut self, x: i32, y: i32, r: i32) -> u32 {
        let mut n = 0;
        for ty in y - r..=y + r {
            for tx in x - r..=x + r {
                if (tx - x).pow(2) + (ty - y).pow(2) <= r * r
                    && self.get(tx, ty) == tile::RUBBLE
                    && self.meta(tx, ty) == 0
                    && !self.solid(tx, ty + 1)
                {
                    // The whole column above comes with it.
                    let mut cy = ty;
                    while self.get(tx, cy) == tile::RUBBLE {
                        self.set_meta(tx, cy, 1);
                        self.wake(tx, cy);
                        cy -= 1;
                        n += 1;
                    }
                }
            }
        }
        n
    }

    /// One step of liquids, falling ground and support checks. Call at 20 Hz.
    pub fn step(&mut self, tick: u64) {
        if self.active.is_empty() {
            return;
        }
        let mut cells: Vec<(i32, i32)> = self.active.drain().collect();
        // Bottom-up so columns move together; sorted so runs are deterministic.
        cells.sort_unstable_by(|a, b| b.cmp(a));
        let flip = tick.is_multiple_of(2);
        for &(y, x) in &cells {
            let t = self.get(x, y);
            if t != tile::AIR {
                let d = tile_def(t);
                let falls = d.loose == Loose::Sand || d.loose == Loose::Rubble && self.meta(x, y) == 1;
                if falls {
                    let under = self.get(x, y + 1);
                    if under == tile::AIR || tile_def(under).frail {
                        let (l, lava) = self.liquid(x, y + 1);
                        self.put(x, y, tile::AIR);
                        self.put(x, y + 1, t);
                        self.set_meta(x, y + 1, 1);
                        self.set_liquid(x, y + 1, 0, false);
                        self.set_liquid(x, y, l, lava);
                        self.fallen.push((x, y + 1, t));
                        self.wake(x, y);
                        self.wake(x, y + 1);
                        continue;
                    } else if d.loose == Loose::Rubble {
                        self.set_meta(x, y, 0);
                    }
                }
                if d.needs != Needs::Nothing && d.hard >= 0.0 && !self.supported(x, y, t) {
                    self.set(x, y, tile::AIR);
                    self.popped.push((x, y, t));
                }
                if t == tile::TRUNK
                    && !matches!(self.get(x, y + 1), tile::TRUNK | tile::STUMP)
                    && !self.solid(x, y + 1)
                {
                    self.toppled.push((x, y));
                }
                if t == tile::LEAVES && !self.leaf_held(x, y) {
                    self.set(x, y, tile::AIR);
                    self.popped.push((x, y, t));
                }
            }
            self.flow(x, y, flip, tick);
        }
    }

    pub(super) fn leaf_held(&self, x: i32, y: i32) -> bool {
        (-3..=4).any(|dy| (-3..=3).any(|dx| self.get(x + dx, y + dy) == tile::TRUNK))
    }

    fn flow(&mut self, x: i32, y: i32, flip: bool, tick: u64) {
        let (mut a, lava) = self.liquid(x, y);
        if a == 0 {
            return;
        }
        if lava && !tick.is_multiple_of(4) {
            self.active.insert((y, x));
            return;
        }
        let open = |w: &Self, x: i32, y: i32| Self::inside(x, y) && !w.solid(x, y);
        // Opposites meet: obsidian.
        for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            let (b, other) = self.liquid(x + dx, y + dy);
            if b > 0 && other != lava {
                self.set_liquid(x, y, 0, false);
                self.set_liquid(x + dx, y + dy, 0, false);
                self.set(x, y, tile::OBSIDIAN);
                self.popped.push((x, y, tile::OBSIDIAN));
                return;
            }
        }
        let start = a;
        if open(self, x, y + 1) {
            let (b, _) = self.liquid(x, y + 1);
            let m = a.min(FULL - b);
            if m > 0 {
                self.set_liquid(x, y + 1, b + m, lava);
                a -= m;
                self.wake(x, y + 1);
            }
        }
        if a > 0 {
            for dx in if flip { [1, -1] } else { [-1, 1] } {
                if open(self, x + dx, y) {
                    let (b, _) = self.liquid(x + dx, y);
                    if a > b + 1 {
                        let m = (a - b) / 2;
                        self.set_liquid(x + dx, y, b + m, lava);
                        a -= m;
                        self.wake(x + dx, y);
                    }
                }
            }
        }
        if a <= 1 && start <= 2 {
            a = 0; // evaporate dregs so puddles settle
        }
        if a != start {
            self.set_liquid(x, y, a, lava);
            self.wake(x, y);
        }
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    // ---- sharing over the network ---------------------------------------------------------------

    /// A region in memory, folded for sending.
    pub fn region_bytes(&self, r: i32) -> Option<Vec<u8>> {
        self.at(r * R, 0).map(|(g, _)| g.pack())
    }
    /// Puts a region received from elsewhere in place of whatever was there.
    pub fn put_region_bytes(&mut self, r: i32, b: &[u8]) -> Result<(), String> {
        let g = Region::unpack(b).ok_or_else(|| format!("region {r} is damaged"))?;
        self.cold.remove(&r);
        self.insert(r, g);
        Ok(())
    }
    /// The ground of one chunk, if its region is in memory.
    pub fn chunk(&self, cx: i32, cy: i32) -> Option<Chunk> {
        let (x0, y0) = (cx * CHUNK, cy * CHUNK);
        self.at(x0, y0)?;
        let n = (CHUNK * CHUNK) as usize;
        let mut c = Chunk { cx, cy, fg: vec![0; n], bg: vec![0; n], meta: vec![0; n], liq: vec![0; n] };
        for dy in 0..CHUNK {
            for dx in 0..CHUNK {
                if let Some((g, i)) = self.at(x0 + dx, y0 + dy) {
                    let j = (dy * CHUNK + dx) as usize;
                    (c.fg[j], c.bg[j], c.meta[j], c.liq[j]) = (g.fg[i], g.bg[i], g.meta[i], g.liq[i]);
                }
            }
        }
        Some(c)
    }
    /// Writes a received chunk. Unknown tiles and chunks of regions not in memory are refused.
    pub fn put_chunk(&mut self, c: &Chunk) -> bool {
        let n = (CHUNK * CHUNK) as usize;
        let sizes = [&c.fg, &c.bg, &c.meta, &c.liq].iter().all(|v| v.len() == n);
        let known = c.fg.iter().chain(&c.bg).all(|t| (*t as usize) < tile::NAMES.len());
        if !sizes || !known || self.at(c.cx * CHUNK, c.cy * CHUNK).is_none() {
            return false;
        }
        for dy in 0..CHUNK {
            for dx in 0..CHUNK {
                let (x, y) = (c.cx * CHUNK + dx, c.cy * CHUNK + dy);
                if let Some((g, i)) = self.at_mut(x, y) {
                    let j = (dy * CHUNK + dx) as usize;
                    (g.fg[i], g.bg[i], g.meta[i], g.liq[i]) = (c.fg[j], c.bg[j], c.meta[j], c.liq[j]);
                }
            }
        }
        self.edits.insert((c.cx, c.cy));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed() -> World {
        let mut w = World::empty(1);
        w.insert(0, Region::empty());
        for x in 10..=20 {
            w.put(x, 30, tile::STONE);
        }
        for y in 20..=30 {
            w.put(10, y, tile::STONE);
            w.put(20, y, tile::STONE);
        }
        w
    }
    fn total(w: &World) -> u32 {
        (11..20).flat_map(|x| (15..30).map(move |y| (x, y))).map(|(x, y)| u32::from(w.liquid(x, y).0)).sum()
    }

    #[test]
    fn water_settles_level_and_is_nearly_conserved() {
        let mut w = boxed();
        for y in 20..26 {
            w.set_liquid(15, y, FULL, false);
            w.wake(15, y);
        }
        for t in 0..3000 {
            w.step(t);
        }
        let (a, b) = (i32::from(w.liquid(11, 29).0), i32::from(w.liquid(19, 29).0));
        assert!((a - b).abs() <= 12, "{a} {b}");
        assert!(total(&w) > 560, "{}", total(&w));
        assert_eq!(w.active_count(), 0, "liquid must come to rest");
    }
    #[test]
    fn lava_and_water_make_obsidian() {
        let mut w = boxed();
        for x in 11..20 {
            w.set_liquid(x, 29, FULL, true);
        }
        w.set_liquid(15, 22, FULL, false);
        w.wake(15, 22);
        (0..200).for_each(|t| w.step(t));
        assert!((11..20).any(|x| (26..30).any(|y| w.get(x, y) == tile::OBSIDIAN)));
    }
    #[test]
    fn rubble_holds_until_a_noise_shakes_it() {
        let mut w = boxed();
        w.put(15, 22, tile::RUBBLE);
        w.wake(15, 22);
        (0..50).for_each(|t| w.step(t));
        assert_eq!(w.get(15, 22), tile::RUBBLE);
        assert_eq!(w.loosen(14, 23, 5), 1);
        (0..50).for_each(|t| w.step(t));
        assert_eq!(w.get(15, 29), tile::RUBBLE);
    }
    #[test]
    fn torches_pop_without_support() {
        let mut w = boxed();
        w.set(15, 29, tile::TORCH);
        w.step(0);
        assert_eq!(w.get(15, 29), tile::TORCH);
        w.set(15, 30, tile::AIR);
        w.step(1);
        assert_eq!(w.get(15, 29), tile::AIR);
        assert_eq!(w.popped.len(), 1);
    }
}
