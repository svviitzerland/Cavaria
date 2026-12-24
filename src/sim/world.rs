//! Tile grid, liquids, loose ground and everything else that is "the mountain".
use super::db::{BiomeDef, BiomeId, Loose, Needs, TileId, biome_def, db, tile, tile_def};
use super::rng::hash2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Height of one region. The mountain has no width, no bottom and no top: regions sit side by
/// side and one above another. Rows 0 to `H` are band 0, all that v0.1.0 had.
pub const H: i32 = 800;
/// How far the ground goes, in tiles from (0, 0), every way: a whole number of regions, and close to
/// the last place where an `f32` still tells one pixel from the next. Walking there takes a day and a
/// half without a rest. What lies beyond is firm on every side.
pub const EDGE: i32 = 1_048_000;
/// A region by its column and band. Band 0 holds the surface, 1 and on lie under it, -1 and up
/// are sky.
pub type Rk = (i32, i32);
/// The region a tile is in.
pub fn region_of(x: i32, y: i32) -> Rk {
    (x.div_euclid(R), y.div_euclid(H))
}
/// Is this region part of the world at all?
pub fn exists((r, b): Rk) -> bool {
    (-EDGE / R..EDGE / R).contains(&r) && (-EDGE / H..EDGE / H).contains(&b)
}
/// How near an edge between bands somebody must be for the next one to be kept ready. It is made
/// in the background from more than twice as far. A long fall covers 30 tiles a second. Upwards a
/// view is enough.
const BAND_KEEP: i32 = 240;
const SKY_KEEP: i32 = 48;
/// How far a region is from a spot, in columns and in rows.
pub fn region_off(k: Rk, (x, y): (i32, i32)) -> (i32, i32) {
    let (top, bottom) = (k.1 * H, k.1 * H + H);
    ((k.0 - x.div_euclid(R)).abs(), (top - y).max(y - bottom + 1).max(0))
}
/// Ground a player far away needs a copy of, and ground they still keep one of if they had it.
pub fn wants(k: Rk, at: (i32, i32)) -> bool {
    let (c, r) = region_off(k, at);
    c <= 1 && r < BAND_KEEP
}
pub fn holds(k: Rk, at: (i32, i32)) -> bool {
    let (c, r) = region_off(k, at);
    c <= 3 && r < BAND_KEEP * 2
}
/// Folded regions kept whole, nearest to people first. Those further off are made again from the
/// seed when somebody comes back, and only what differs from that is remembered, so a world stays
/// small in memory and on disk however far its people have been.
const VISITED: usize = 64;
/// Width of one region.
pub const R: i32 = 200;
pub const FULL: u8 = 100;
const LAVA_BIT: u8 = 0x80;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlaceKind {
    Hearth,
    Seal,
    LastSeal,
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
    /// Several rooms of a fallen house, one over another.
    Ruin,
    /// A mine nobody works now: rails, props and a lift that can be mended.
    Works,
    /// A buried bridge with a watch house in the middle.
    Bridge,
    /// A vault whose bars open when its stones have all heard a Call.
    CallVault,
    /// A vault whose bars open when its stones are all lit.
    LightVault,
    /// A hollow where something huge sleeps on its hoard.
    Sleeper,
    /// A watchtower on the surface. From the top you see far.
    Tower,
    /// A floating stone with a house or a nest on it.
    Loft,
}
impl PlaceKind {
    /// Kept even when the land around it is let go.
    pub fn lasting(self) -> bool {
        matches!(self, PlaceKind::Hearth | PlaceKind::Seal | PlaceKind::LastSeal | PlaceKind::Hold)
    }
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
impl Place {
    /// An empty spot in the list: out of the world, and found, so nobody looks for it.
    fn gap() -> Place {
        Place { name: String::new(), kind: PlaceKind::Bones, x: -(1 << 28), y: -(1 << 28), r: 0, found: true }
    }
    pub fn is_gap(&self) -> bool {
        self.x == -(1 << 28)
    }
    /// Squared distance to a spot. Two places can be a million tiles apart.
    pub fn off(&self, x: i32, y: i32) -> i64 {
        (i64::from(self.x) - i64::from(x)).pow(2) + (i64::from(self.y) - i64::from(y)).pow(2)
    }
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
            Omen::Ringing => ("The Ringing Years", "Noise carries further, and the deep stirs sooner."),
            Omen::LooseEarth => ("Loose Earth", "Ceilings fall easily, but the veins run rich."),
            Omen::LongNights => ("The Long Nights", "Nights last longer."),
            Omen::Plenty => ("A Year of Plenty", "More beasts, more berries, more wanderers."),
            Omen::ThinVeil => ("The Thin Veil", "The Hush rises more often, and leaves more behind."),
            Omen::Starfall => ("Starfall", "Bright quartz is everywhere. The deep stirs sooner."),
        }
    }
}

/// One block of country, `R` tiles wide and `H` high.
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
        let tiles = db().tiles.len();
        let known = r.fg.iter().chain(&r.bg).all(|t| (*t as usize) < tiles);
        (whole && known && r.surface.len() == R as usize).then_some(r)
    }
}

impl Region {
    /// What time and people have made of a region, against the same one fresh from the seed: which
    /// tiles are others now and what they are, and which were seen.
    fn changes(&self, fresh: &Region) -> Vec<u8> {
        let n = self.fg.len();
        let same = |i: usize| {
            self.fg[i] == fresh.fg[i]
                && self.bg[i] == fresh.bg[i]
                && self.meta[i] == fresh.meta[i]
                && self.liq[i] == fresh.liq[i]
        };
        let bits = |f: &dyn Fn(usize) -> bool| -> Vec<u8> {
            (0..n / 8).map(|b| (0..8).fold(0, |a, i| a << 1 | u8::from(f(b * 8 + i)))).collect()
        };
        let mut out = bits(&|i| self.explored[i] > 0);
        out.extend(bits(&|i| !same(i)));
        for layer in [&self.fg, &self.bg, &self.meta, &self.liq] {
            out.extend((0..n).filter(|i| !same(*i)).map(|i| layer[i]));
        }
        lz4_flex::compress_prepend_size(&out)
    }
    /// Puts the changes back on a region fresh from the seed.
    fn change(&mut self, changes: &[u8]) -> Option<()> {
        let raw = lz4_flex::decompress_size_prepended(changes).ok()?;
        let n = self.fg.len();
        let bit = |from: usize, i: usize| raw[from + i / 8] >> (7 - i % 8) & 1;
        if raw.len() < n / 4 {
            return None;
        }
        let at: Vec<usize> = (0..n).filter(|i| bit(n / 8, *i) == 1).collect();
        if raw.len() != n / 4 + at.len() * 4 {
            return None;
        }
        for i in 0..n {
            self.explored[i] = bit(0, i);
        }
        let mut v = raw[n / 4..].iter();
        for layer in [&mut self.fg, &mut self.bg, &mut self.meta, &mut self.liq] {
            at.iter().zip(&mut v).for_each(|(i, b)| layer[*i] = *b);
        }
        Some(())
    }
}

/// The regions of band 0 as saved since v0.1.0, by column, and the seals broken.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Parts {
    pub regions: Vec<(i32, Vec<u8>)>,
    pub woken: Vec<bool>,
}
/// What v0.1.0 had no word for: a part of its own, so older saves simply have none.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Far {
    /// Regions above and below band 0, by column and band.
    pub regions: Vec<(i32, i32, Vec<u8>)>,
    /// What changed in the regions that are not kept whole.
    pub changes: BTreeMap<Rk, Vec<u8>>,
}

/// The regions in memory of one column, from band `base` down.
#[derive(Default)]
struct Column {
    base: i32,
    bands: Vec<Option<Box<Region>>>,
}

/// The mountain has no left or right end and no bottom: regions are made from the seed when
/// somebody comes near, and folded away, compressed, when everybody has left.
pub struct World {
    pub seed: u64,
    /// Which generator makes this world's ground: the number of the day it was made, for good.
    pub generator: u16,
    pub name: String,
    pub climate: u8,
    pub omen: Omen,
    pub layers: Vec<Layer>,
    pub places: Vec<Place>,
    pub hearth: (i32, i32),
    /// Layers whose seal has been broken open.
    pub woken: Vec<bool>,
    hot: Vec<Column>,
    /// Column index of `hot[0]`.
    base: i32,
    /// Which regions are in `hot`.
    ready: BTreeSet<Rk>,
    cold: BTreeMap<Rk, Vec<u8>>,
    /// Countries of an old world worked out so far, west and east.
    lands: [std::cell::RefCell<Vec<u8>>; 2],
    /// Waters of the surface worked out so far, by stretch (waters.rs).
    pub(super) waters: std::cell::RefCell<BTreeMap<i32, Option<super::waters::Water>>>,
    /// Regions no longer kept whole: what sets each apart from what the seed makes of it.
    changes: BTreeMap<Rk, Vec<u8>>,
    /// How the strata under the last layer are dealt out (strata.rs).
    pub(super) deal: super::strata::Deal,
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
    /// The campfires in the loaded ground. Looked for when somebody asks, forgotten when one comes
    /// or goes: everybody asks where home is many times a second.
    fires: std::sync::OnceLock<Vec<(i32, i32)>>,
    pub fresh: Vec<Rk>,
    /// This moment of the year (season.rs). Never saved: it follows from the day.
    pub now: super::season::Now,
    /// Regions newly in memory whose ice has not caught up with the calendar yet (ice.rs).
    pub(super) thawed: BTreeSet<Rk>,
}

/// How far the borders between biomes of a layer stand to one side in a row, so none is straight.
fn leaning(y: i32) -> i32 {
    (super::rng::sine(y as f32 * 0.07) * 9.0) as i32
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

/// What a save keeps of the world itself. The ground is kept apart, region by region, in `Parts`.
#[derive(Serialize, Deserialize)]
struct Head {
    seed: u64,
    name: String,
    climate: u8,
    omen: Omen,
    layers: Vec<Layer>,
    places: Vec<Place>,
    hearth: (i32, i32),
}
impl Serialize for World {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Head {
            seed: self.seed,
            name: self.name.clone(),
            climate: self.climate,
            omen: self.omen,
            layers: self.layers.clone(),
            places: self.places.clone(),
            hearth: self.hearth,
        }
        .serialize(s)
    }
}
impl<'de> Deserialize<'de> for World {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let h = Head::deserialize(d)?;
        let mut w = World::empty(h.seed);
        w.name = h.name;
        w.climate = h.climate;
        w.omen = h.omen;
        w.layers = h.layers;
        w.places = h.places;
        w.hearth = h.hearth;
        Ok(w)
    }
}

impl World {
    pub fn empty(seed: u64) -> Self {
        World {
            seed,
            generator: super::worldgen::GENERATOR,
            name: String::new(),
            climate: 0,
            omen: Omen::Plenty,
            layers: vec![],
            places: vec![],
            hearth: (R / 2, 60),
            woken: vec![false; 5],
            hot: vec![],
            base: 0,
            ready: BTreeSet::new(),
            cold: BTreeMap::new(),
            lands: Default::default(),
            waters: std::cell::RefCell::default(),
            changes: BTreeMap::new(),
            deal: super::strata::Deal::new(seed),
            damage: HashMap::new(),
            active: HashSet::new(),
            fallen: vec![],
            popped: vec![],
            toppled: vec![],
            dirty: None,
            edits: BTreeSet::new(),
            fires: std::sync::OnceLock::new(),
            fresh: vec![],
            now: super::season::Now::default(),
            thawed: BTreeSet::new(),
        }
    }
    /// The same mountain without any ground in it: what the generator starts from.
    pub fn plan(&self) -> World {
        World {
            generator: self.generator,
            name: self.name.clone(),
            climate: self.climate,
            omen: self.omen,
            layers: self.layers.clone(),
            hearth: self.hearth,
            ..World::empty(self.seed)
        }
    }

    // ---- regions -------------------------------------------------------------------------------

    #[inline]
    fn at(&self, x: i32, y: i32) -> Option<(&Region, usize)> {
        let (r, b) = (x.div_euclid(R), y.div_euclid(H));
        let c = self.hot.get((r - self.base) as usize)?;
        let g = c.bands.get((b - c.base) as usize)?.as_deref()?;
        Some((g, ((y - b * H) * R + x - r * R) as usize))
    }
    #[inline]
    fn at_mut(&mut self, x: i32, y: i32) -> Option<(&mut Region, usize)> {
        let (r, b) = (x.div_euclid(R), y.div_euclid(H));
        let c = self.hot.get_mut((r - self.base) as usize)?;
        let g = c.bands.get_mut((b - c.base) as usize)?.as_deref_mut()?;
        Some((g, ((y - b * H) * R + x - r * R) as usize))
    }
    /// A whole region in memory.
    fn whole(&self, k: Rk) -> Option<&Region> {
        self.at(k.0 * R, k.1 * H).map(|(g, _)| g)
    }
    pub fn is_hot(&self, k: Rk) -> bool {
        self.whole(k).is_some()
    }
    /// Is the ground at this tile in memory?
    pub fn is_hot_at(&self, x: i32, y: i32) -> bool {
        self.at(x, y).is_some()
    }
    /// Regions in memory, west to east and top to bottom.
    pub fn hot_regions(&self) -> Vec<Rk> {
        self.ready.iter().copied().collect()
    }
    pub fn insert(&mut self, k: Rk, g: Region) {
        self.fires = std::sync::OnceLock::new();
        let (r, b) = k;
        if self.ready.is_empty() {
            self.hot.clear();
            self.base = r;
        }
        if r < self.base {
            let more = (self.base - r) as usize;
            self.hot.splice(0..0, (0..more).map(|_| Column::default()));
            self.base = r;
        }
        while r >= self.base + self.hot.len() as i32 {
            self.hot.push(Column::default());
        }
        let c = &mut self.hot[(r - self.base) as usize];
        if c.bands.is_empty() {
            c.base = b;
        }
        if b < c.base {
            c.bands.splice(0..0, (b..c.base).map(|_| None));
            c.base = b;
        }
        while b >= c.base + c.bands.len() as i32 {
            c.bands.push(None);
        }
        c.bands[(b - c.base) as usize] = Some(Box::new(g));
        self.ready.insert(k);
        self.fresh.push(k);
        self.thawed.insert(k);
        // Seals broken while nobody was looking are open here too.
        for i in 0..self.woken.len() {
            if self.woken[i] {
                self.open_seal(i, k);
            }
        }
        self.wake_edges(k);
    }
    /// Water and sand that came to rest against ground that was not there yet move on.
    fn wake_edges(&mut self, (r, b): Rk) {
        let (x0, y0) = (r * R, b * H);
        let rows = (x0..x0 + R).flat_map(|x| [(x, y0 - 1), (x, y0 + H - 1)]);
        let sides = (y0..y0 + H).flat_map(|y| [x0 - 1, x0, x0 + R - 1, x0 + R].map(|x| (x, y)));
        for (x, y) in rows.chain(sides) {
            let uneasy = self.liquid(x, y).0 > 0 && {
                let open = |x: i32, y: i32| {
                    self.at(x, y).is_some() && !self.solid(x, y) && self.liquid(x, y).0 < FULL / 2
                };
                open(x, y + 1) || open(x - 1, y) || open(x + 1, y)
            };
            let sand = y == y0 - 1
                && tile_def(self.get(x, y)).loose == Loose::Sand
                && self.get(x, y + 1) == tile::AIR;
            if uneasy || sand {
                self.wake(x, y);
            }
        }
    }
    /// Remembers that a seal is broken, for ground that is made later.
    pub fn wake_seal(&mut self, seal: usize) {
        if self.woken.len() <= seal {
            self.woken.resize(seal + 1, false);
        }
        self.woken[seal] = true;
    }
    fn open_seal(&mut self, seal: usize, (r, b): Rk) {
        let Some(row) = self.seal_row(seal) else { return };
        for y in (row - 6).max(b * H)..(row + 6).min(b * H + H) {
            for x in r * R..r * R + R {
                if self.get(x, y) == tile::STILLSTONE {
                    self.put(x, y, tile::WOKENSTONE);
                    self.put_wall(x, y, tile::STONE);
                }
            }
        }
    }
    /// Makes a region real: from memory, from its folded copy, or from the seed.
    pub fn ensure(&mut self, k: Rk) {
        if self.is_hot(k) {
            return;
        }
        if let Some(g) = self.cold.remove(&k).and_then(|b| Region::unpack(&b)) {
            self.insert(k, g);
            return;
        }
        let (mut g, places) = super::worldgen::region(self, k);
        if let Some(c) = self.changes.remove(&k) {
            g.change(&c);
        }
        self.insert(k, g);
        self.add_places(places);
    }
    /// Keeps the country around some points ready, and folds away what is far from all of them.
    /// Down and up as well as sideways: the next band is made on another thread long before
    /// anyone reaches it, and joins once they are near.
    pub fn keep_near(&mut self, points: &[(i32, i32)]) {
        let mut keep: BTreeSet<Rk> = BTreeSet::new();
        // Kept if it is in memory already, so nothing is folded and unfolded at every step.
        let mut hold: BTreeSet<Rk> = BTreeSet::new();
        for &(x, y) in points {
            let (r, b) = region_of(x, y);
            let (up, down) = (y - b * H, b * H + H - y);
            let ceiling = if b > 0 { BAND_KEEP } else { SKY_KEEP };
            for (q, far, near) in [(b, 0, 1), (b - 1, up, ceiling), (b + 1, down, BAND_KEEP)] {
                for d in -2..=2i32 {
                    let k = (r + d, q);
                    if !exists(k) {
                        continue;
                    }
                    if far < near && d.abs() < 2 {
                        keep.insert(k);
                    } else if far < near * 2 + 80 && !self.knows(k) {
                        super::worldgen::prepare(self, k);
                    }
                    if far < near * 2 {
                        hold.insert(k);
                    }
                }
            }
        }
        for k in &keep {
            self.ensure(*k);
        }
        for k in self.hot_regions() {
            if !hold.contains(&k) && !keep.contains(&k) {
                self.fold(k);
            }
        }
        self.let_go(points);
    }
    fn fold(&mut self, k: Rk) {
        let Some(g) = self.take_region(k) else { return };
        self.cold.insert(k, g.pack());
        let gone = |x: i32, y: i32| region_of(x, y) == k;
        self.active.retain(|c| !gone(c.1, c.0));
        self.damage.retain(|c, _| !gone(c.0, c.1));
    }
    /// The same for a copy of a world on a server, which sends the ground around its player and
    /// sends it again when they come back (see `holds`).
    pub fn keep_copy(&mut self, at: (i32, i32)) {
        for k in self.hot_regions() {
            if !holds(k, at) {
                self.fold(k);
            }
        }
        self.let_go(&[at]);
    }
    /// Lets go of the ground of folded regions once there are too many, the furthest from everyone
    /// first. Each has to be made again to compare, which happens on another thread.
    fn let_go(&mut self, points: &[(i32, i32)]) {
        if self.cold.len() <= VISITED {
            return;
        }
        let away = |k: &Rk| {
            let here = points.iter().map(|p| region_of(p.0, p.1));
            here.map(|p| (p.0 - k.0).abs() + (p.1 - k.1).abs() * 4).min().unwrap_or(0)
        };
        let mut far: Vec<(i32, Rk)> = self.cold.keys().map(|k| (away(k), *k)).collect();
        far.sort_unstable();
        // A few at a time, so the threads are free for ground somebody is walking towards.
        for (_, k) in far.drain(VISITED..).rev().take(3) {
            super::worldgen::prepare(self, k);
            let Some((fresh, _)) = super::worldgen::ready(self, k) else { continue };
            let Some(g) = self.cold.remove(&k).and_then(|b| Region::unpack(&b)) else { continue };
            self.changes.insert(k, g.changes(&fresh));
            // Its places are made again with it. Those found stay on the map, and so do villages
            // and shrines. Clans know a village by its number in the list, so nothing moves up:
            // the gap waits for the next place made.
            for p in &mut self.places {
                if !p.found && region_of(p.x, p.y) == k && !p.kind.lasting() {
                    *p = Place::gap();
                }
            }
        }
    }
    fn add_places(&mut self, new: Vec<Place>) {
        let mut from = 0;
        for p in new {
            // Land let go and made again has places that were found the first time.
            if self.places.iter().any(|q| (q.x, q.y) == (p.x, p.y)) {
                continue;
            }
            if let Some(i) = self.places[from..].iter().position(Place::is_gap) {
                from += i;
                self.places[from] = p;
            } else {
                from = self.places.len();
                self.places.push(p);
            }
        }
    }
    pub fn take_region(&mut self, (r, b): Rk) -> Option<Region> {
        self.fires = std::sync::OnceLock::new();
        let c = self.hot.get_mut((r - self.base) as usize)?;
        let g = c.bands.get_mut((b - c.base) as usize)?.take().map(|g| *g);
        // A column holds no more than it must: somebody may be a long way down it.
        while c.bands.last().is_some_and(Option::is_none) {
            c.bands.pop();
        }
        let empty = c.bands.iter().take_while(|g| g.is_none()).count();
        c.bands.drain(..empty);
        c.base += empty as i32;
        self.ready.remove(&(r, b));
        g
    }
    /// Gives a region that is being made its rock and its back walls, all at once.
    pub(super) fn fill(&mut self, k: Rk, fg: Vec<u8>, bg: Vec<u8>) {
        if let Some((g, _)) = self.at_mut(k.0 * R, k.1 * H) {
            (g.fg, g.bg) = (fg, bg);
        }
    }
    /// Every region, folded.
    fn folded(&self) -> BTreeMap<Rk, Vec<u8>> {
        let mut all = self.cold.clone();
        for k in self.hot_regions() {
            all.extend(self.whole(k).map(|g| (k, g.pack())));
        }
        all
    }
    pub fn parts(&self) -> (Parts, Far) {
        let mut p = Parts { regions: vec![], woken: self.woken.clone() };
        let mut far = Far { regions: vec![], changes: self.changes.clone() };
        for ((r, b), g) in self.folded() {
            if b == 0 {
                p.regions.push((r, g));
            } else {
                far.regions.push((r, b, g));
            }
        }
        (p, far)
    }
    pub fn set_parts(&mut self, p: Parts, far: Far) -> Result<(), String> {
        self.woken = p.woken;
        if self.woken.len() < 5 {
            self.woken.resize(5, false);
        }
        self.changes = far.changes;
        for (r, b, g) in p.regions.into_iter().map(|(r, g)| (r, 0, g)).chain(far.regions) {
            if !exists((r, b)) || Region::unpack(&g).is_none() {
                return Err(format!("region {r} {b} is damaged"));
            }
            self.cold.insert((r, b), g);
        }
        Ok(())
    }
    /// Reads folded regions too, for the map: calls `f(x, y, tile, wall, (liquid, lava))` for seen tiles.
    pub fn survey(&self, k: Rk, mut f: impl FnMut(i32, i32, TileId, TileId, (u8, bool), bool)) {
        let thawed;
        let g = match self.whole(k) {
            Some(g) => g,
            None => match self.cold.get(&k).and_then(|b| Region::unpack(b)).or_else(|| self.recall(k)) {
                Some(g) => {
                    thawed = g;
                    &thawed
                }
                None => return,
            },
        };
        for (i, _) in g.explored.iter().enumerate().filter(|(_, e)| **e > 0) {
            let l = g.liq[i];
            let (x, y) = (k.0 * R + i as i32 % R, k.1 * H + i as i32 / R);
            let sky = k.1 < 0 || k.1 == 0 && y <= i32::from(g.surface[(x - k.0 * R) as usize]);
            f(x, y, g.fg[i], g.bg[i], (l & 0x7f, l & LAVA_BIT != 0), sky);
        }
    }
    /// Land that was let go, made again to be looked at.
    fn recall(&self, k: Rk) -> Option<Region> {
        let c = self.changes.get(&k)?;
        let (mut g, _) = super::worldgen::region(self, k);
        g.change(c)?;
        Some(g)
    }
    /// Every region somebody has been near: in memory, folded away or let go.
    pub fn known_regions(&self) -> Vec<Rk> {
        let mut v: BTreeSet<Rk> = self.ready.clone();
        v.extend(self.cold.keys().chain(self.changes.keys()));
        v.into_iter().collect()
    }
    /// Regions folded away whole.
    pub fn folded_count(&self) -> usize {
        self.cold.len()
    }
    /// Has this region been made?
    pub fn knows(&self, k: Rk) -> bool {
        self.is_hot(k) || self.cold.contains_key(&k)
    }
    /// Marks everything loaded as seen (screenshots and tests).
    pub fn reveal_all(&mut self) {
        for (r, b) in self.hot_regions() {
            if let Some((g, _)) = self.at_mut(r * R, b * H) {
                g.explored.fill(1);
            }
        }
    }
    /// The campfires in the ground that is loaded.
    pub fn campfires(&self) -> &[(i32, i32)] {
        self.fires.get_or_init(|| self.find_all(tile::CAMPFIRE))
    }
    /// Every loaded tile of a kind.
    pub fn find_all(&self, t: TileId) -> Vec<(i32, i32)> {
        let mut v = vec![];
        for (r, b) in self.hot_regions() {
            if let Some(g) = self.whole((r, b)) {
                // Most rows have none, and asking a whole row at once is many times faster.
                for (y, row) in g.fg.chunks_exact(R as usize).enumerate().filter(|(_, row)| row.contains(&t))
                {
                    let hits = row.iter().enumerate().filter(|(_, f)| **f == t);
                    v.extend(hits.map(|(x, _)| (r * R + x as i32, b * H + y as i32)));
                }
            }
        }
        v
    }
    /// Everything from one id to another in the land that is loaded: a kind of thing that has its ids in a row.
    pub fn find_among(&self, of: std::ops::RangeInclusive<TileId>) -> Vec<(i32, i32, TileId)> {
        let mut v = vec![];
        for (r, b) in self.hot_regions() {
            let Some(g) = self.whole((r, b)) else { continue };
            for (y, row) in g.fg.chunks_exact(R as usize).enumerate() {
                if row.iter().fold(false, |any, t| any | of.contains(t)) {
                    let hits = row.iter().enumerate().filter(|(_, t)| of.contains(t));
                    v.extend(hits.map(|(x, t)| (r * R + x as i32, b * H + y as i32, *t)));
                }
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
        (-EDGE..EDGE).contains(&y)
    }
    #[inline]
    pub fn get(&self, x: i32, y: i32) -> TileId {
        match self.at(x, y) {
            Some((g, i)) => g.fg[i],
            // Sky that is not in memory is open, but past the end of the world there is none.
            None if y < 0 && exists(region_of(x, y)) => tile::AIR,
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
    pub(super) fn touch(&mut self, x: i32, y: i32) {
        if let Some(d) = &mut self.dirty {
            d.insert((x.div_euclid(CHUNK), y.div_euclid(CHUNK)));
        }
    }
    /// Sets a tile without waking neighbours (world generation).
    pub fn put(&mut self, x: i32, y: i32, t: TileId) {
        if let Some((g, i)) = self.at_mut(x, y) {
            let was = std::mem::replace(&mut g.fg[i], t);
            let held = std::mem::take(&mut g.meta[i]);
            self.touch(x, y);
            if was != t {
                if [was, t].contains(&tile::CAMPFIRE) {
                    self.fires = std::sync::OnceLock::new();
                }
                self.edits.insert((x.div_euclid(CHUNK), y.div_euclid(CHUNK)));
            }
            // Ice is the water it was made of, whatever becomes of it (ice.rs).
            if super::ice::is_ice(was) && !super::ice::is_ice(t) {
                self.pour_back(x, y, held);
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
    /// Was this mountain made by v0.1.0? It keeps the thinner layers and the caves it had: only
    /// what lies under the old bottom is new.
    pub fn old(&self) -> bool {
        self.layers.last().is_none_or(|l| l.bottom <= H)
    }
    /// Which 240-wide stretch of a layer a spot is in, counted from home. `lean` is `leaning(y)`.
    fn stretch(&self, x: i32, lean: i32) -> i32 {
        (x - self.hearth.0 + lean + 120).div_euclid(240)
    }
    pub fn biome_at(&self, x: i32, y: i32) -> BiomeId {
        if y < 140 && y < self.surface_at(x) + 12 {
            return BiomeId::Surface;
        }
        if y >= self.below() {
            return self.stratum_biome(self.stratum_at(y));
        }
        self.layer_biome(self.layer_index(y), self.stretch(x, leaning(y)))
    }
    /// The biomes along one row of a region: what `biome_at` says of each tile, in far less time.
    pub(super) fn biomes_along(&self, x0: i32, y: i32, out: &mut Vec<BiomeId>) {
        let whole = (y >= self.below()).then(|| self.stratum_biome(self.stratum_at(y)));
        let (layer, lean) = (self.layer_index(y), leaning(y));
        let mut last = None;
        for x in x0..x0 + R {
            out.push(if y < 140 && y < self.surface_at(x) + 12 {
                BiomeId::Surface
            } else if let Some(b) = whole {
                b
            } else {
                let cell = self.stretch(x, lean);
                match last {
                    Some((c, b)) if c == cell => b,
                    _ => last.insert((cell, self.layer_biome(layer, cell))).1,
                }
            });
        }
    }
    fn layer_biome(&self, i: usize, cell: i32) -> BiomeId {
        let Some(l) = self.layers.get(i) else { return BiomeId::Hush };
        // Home keeps its own biome; further out it trades places with its sisters, always on one side first.
        let h = hash2(self.seed as i32 ^ (cell * 7919), i as i32 + 5);
        let side = if hash2(self.seed as i32, i as i32 + 5) & 1 == 0 { 1 } else { -1 };
        let other = match cell {
            0 => false,
            c if c == side => true,
            _ => h & 1 == 0,
        };
        if !other {
            l.biome
        } else if self.old() {
            l.biome.sister()
        } else {
            let s = l.biome.sisters();
            s[(h >> 8) as usize % s.len()]
        }
    }
    /// Surface country: 0 green wood, 1 snow, 2 red wood, 3 dunes, 4 heath, 5 fen, 6 high peaks,
    /// 7 ash. Home keeps the world's own.
    pub fn climate_at(&self, x: i32) -> u8 {
        let k = self.stretch_at(x);
        let (n, side) = (k.abs() - 1, k.signum());
        match k {
            0 => self.climate,
            _ if self.old() => self.old_climate(n, side),
            _ => self.land(n, side),
        }
    }
    /// Which stretch of the endless land a column is in: 0 at home, 1, 2, .. east of it, -1, -2, .. west.
    pub fn stretch_at(&self, x: i32) -> i32 {
        let dx = x - self.hearth.0;
        if dx.abs() <= 205 { 0 } else { ((dx.abs() - 205) / 230 + 1) * dx.signum() }
    }
    /// The `n`th country out from home on one side. All eight come by in every eight, and none
    /// is like the ones beside it.
    fn land(&self, n: i32, side: i32) -> u8 {
        let salt = self.seed as i32 ^ (side * 5101);
        // The four gentle countries and the four harder ones, each in an order of this world's.
        let order = |hard: bool, i: i32| {
            let mut v = [0u8, 1, 2, 3];
            for i in (1..4usize).rev() {
                v.swap(i, hash2(salt, i as i32 + if hard { 40 } else { 30 }) as usize % (i + 1));
            }
            v[i.rem_euclid(4) as usize] + if hard { 4 } else { 0 }
        };
        // Two gentle ones beside home, then one of each in turn.
        match n {
            0 | 1 => {
                let first = order(false, 0);
                let own = u8::from(first == self.climate);
                order(false, n + i32::from(own))
            }
            _ => order(n % 2 == 0, i32::midpoint(n, i32::from(n % 2 == 1) * 3)),
        }
    }
    /// The countries of v0.1.0: each is one to three steps on from the last, so the way there has
    /// to be walked once. It is remembered.
    fn old_climate(&self, n: i32, side: i32) -> u8 {
        let mut memo = self.lands[usize::from(side > 0)].borrow_mut();
        while memo.len() <= n as usize {
            let c = memo.last().copied().unwrap_or(self.climate);
            let k = memo.len() as i32;
            memo.push((c + 1 + (hash2(k * side + 900, self.seed as i32) % 3) as u8) % 4);
        }
        memo[n as usize]
    }
    /// How far out a column is, in steps of 800 tiles past the gentle country around home.
    /// Creatures and what they guard grow with it, as they do with depth.
    pub fn far(&self, x: i32) -> i32 {
        ((x - self.hearth.0).abs() - 1000).max(0) / 800 + i32::from((x - self.hearth.0).abs() > 1000)
    }
    pub fn biome_def_at(&self, x: i32, y: i32) -> &'static BiomeDef {
        biome_def(self.biome_at(x, y))
    }
    /// First and last rows of every layer or stratum that lies in a band, top to bottom.
    pub fn zone_rows(&self, band: i32) -> Vec<(i32, i32)> {
        let (y0, y1) = (band * H, band * H + H);
        let mut v: Vec<(i32, i32)> = self.layers.iter().map(|l| (l.top, l.bottom)).collect();
        v.retain(|l| l.0 < y1 && l.1 > y0);
        if y1 > self.below() {
            let ks = self.stratum_at(y0.max(self.below()))..=self.stratum_at(y1 - 1);
            v.extend(ks.map(|k| (self.stratum_top(k), self.stratum_top(k + 1))));
        }
        v
    }
    /// The surface of a column, if that ground is in memory.
    pub fn surface_known(&self, x: i32) -> Option<i32> {
        self.at(x, 0).map(|(g, i)| i32::from(g.surface[i]))
    }
    /// Which of the five layers a row is in. Everything below them counts as the last.
    pub fn layer_index(&self, y: i32) -> usize {
        self.layers.iter().position(|l| y < l.bottom).unwrap_or(self.layers.len().max(1) - 1)
    }
    pub fn surface_at(&self, x: i32) -> i32 {
        self.at(x, 0).map_or(60, |(g, i)| i32::from(g.surface[i]))
    }
    /// 0 at the surface, 1 where the Below begins and all the way down.
    pub fn depth01(&self, y: f32) -> f32 {
        ((y - 60.0) / (self.below() as f32 - 60.0)).clamp(0.0, 1.0)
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

    /// Cracks bits of natural ceiling into loose rubble around a spot.
    pub fn shake_loose(&mut self, x: i32, y: i32, r: i32) {
        for ty in y - r..=y + r {
            for tx in x - r..=x + r {
                let t = self.get(tx, ty);
                let d = tile_def(t);
                // Ice lies over water as rock lies over a cave, but no stones come out of it.
                let own = super::manners::made(t) || super::ice::is_ice(t);
                let rock = d.solid && d.hard > 0.0 && !d.ore && !own;
                if rock && !self.solid(tx, ty + 1) && hash2(tx / 2, ty).is_multiple_of(4) {
                    self.set(tx, ty, tile::RUBBLE);
                }
            }
        }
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
        let ice = |w: &Self, x: i32, y: i32| super::ice::is_ice(w.get(x, y));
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
                    // The last bit of water over a pond does not run out over ice at its own height.
                    let rim =
                        b == 0 && a < super::ice::FILM && ice(self, x + dx, y + 1) && !ice(self, x, y + 1);
                    if a > b + 1 && !rim {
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
    pub fn region_bytes(&self, k: Rk) -> Option<Vec<u8>> {
        self.whole(k).map(Region::pack)
    }
    /// Puts a region received from elsewhere in place of whatever was there.
    pub fn put_region_bytes(&mut self, k: Rk, b: &[u8]) -> Result<(), String> {
        let g = Region::unpack(b).filter(|_| exists(k)).ok_or_else(|| format!("region {k:?} is damaged"))?;
        self.cold.remove(&k);
        self.changes.remove(&k);
        self.insert(k, g);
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
        let tiles = db().tiles.len();
        let known = c.fg.iter().chain(&c.bg).all(|t| (*t as usize) < tiles);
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
        self.fires = std::sync::OnceLock::new();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed() -> World {
        let mut w = World::empty(1);
        w.insert((0, 0), Region::empty());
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
