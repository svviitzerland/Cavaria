//! Which trees there are and where they grow: `assets/data/trees.ron`.
use super::grow::TILE;
use crate::gfx::year::Wear;
use crate::sim::rng::Rng;
use crate::sim::season::LANDS;
use glam::{Vec2, Vec3, vec2};
use serde::Deserialize;
use std::sync::LazyLock;

/// How a kind of tree grows. Pairs are the least and the most, lengths are art pixels.
#[derive(Clone, Debug, Deserialize)]
pub struct Habit {
    /// How far the crown goes beyond its leaf tiles, to the sides and up.
    pub over: (f32, f32),
    /// Between which heights its boughs stand, -1 the lower end of the crown, 1 the upper.
    #[serde(default = "span")]
    pub span: (f32, f32),
    /// Where the crown is widest (0 below, 1 on top), and how pointed it is (0.5 round, 1 a cone on both ends).
    pub waist: f32,
    pub point: f32,
    /// How many boughs, how large one is against half the crown, how many clumps of leaves it carries.
    pub boughs: (f32, f32),
    pub bough: f32,
    pub clumps: f32,
    /// Size of a clump and how flat it is, 1 for a ball.
    pub clump: f32,
    pub flat: f32,
    /// How much of every leaf tile has leaves on it at least.
    pub cover: f32,
    /// How far up the stem goes on through the crown, how high the first boughs leave it (1 where the leaves begin).
    pub leader: f32,
    pub low: f32,
    /// How crooked the wood grows, and how far the tree leans, in tiles.
    pub crook: f32,
    pub lean: f32,
    /// Half the thickness of the stem of a tree of five tiles, and of one of ten.
    pub stem: (f32, f32),
    /// How much light a clump keeps back.
    pub thick: f32,
}

fn span() -> (f32, f32) {
    (-0.8, 0.8)
}

/// How bark lies on the wood.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Skin {
    /// Deep cracks along the stem.
    Cracked,
    /// Smooth, with a few folds.
    Smooth,
    /// White with dark scars.
    Paper,
    /// Plates.
    Plates,
    /// Small scales.
    Scales,
    /// Bleached or burnt wood without bark.
    Bare,
    /// The scars of old fronds, one over the other.
    Rings,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Bark {
    pub skin: Skin,
    /// Its two tones low on the stem and high up.
    pub low: ([u8; 3], [u8; 3]),
    pub high: ([u8; 3], [u8; 3]),
    /// How much moss there is at the foot, and how far more of it hangs from the boughs.
    pub moss: f32,
    #[serde(default)]
    pub beard: f32,
    /// The wood under it, where it is cut.
    pub wood: [u8; 3],
}

/// Colours of leaves, from old and shaded over grown to young and sunny.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Tones(pub [u8; 3], pub [u8; 3], pub [u8; 3]);
impl Tones {
    pub fn hues(self) -> [Vec3; 3] {
        [self.0, self.1, self.2].map(super::sheet::rgb)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Leaf {
    pub green: Tones,
    /// What they turn to before they fall. None: they stay all year.
    pub turned: Option<Tones>,
    /// The blossom of spring, before and among the first leaves. None: nothing one would see from here.
    #[serde(default)]
    pub blossom: Option<Tones>,
    /// The size of one spray of them, and how ragged it is.
    pub size: (f32, f32),
    pub ragged: f32,
    /// How far thin twigs hang down with them.
    #[serde(default)]
    pub hang: f32,
}

/// What a tree is built like.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Form {
    /// Boughs that divide, with clumps of leaves.
    Crown,
    /// Whorls of branches around one stem.
    Fir,
    /// A bare stem with a head of fronds.
    Palm,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Kind {
    pub name: String,
    pub form: Form,
    pub habit: Habit,
    pub bark: Bark,
    /// None: it is dead.
    pub leaf: Option<Leaf>,
}

/// The trees of a land.
#[derive(Deserialize)]
pub struct Land {
    /// Kinds that grow together. The first one leads, the others come by.
    pub groups: Vec<Vec<String>>,
    /// Its own share of the year: fresh green, turned leaves, bare boughs, snow.
    pub year: [f32; 4],
    /// Stumps that have been there all along are broken trunks here.
    #[serde(default)]
    pub snags: bool,
}

#[derive(Deserialize)]
pub struct Table {
    pub kinds: Vec<Kind>,
    /// By climate.
    pub lands: Vec<Land>,
}
impl Table {
    fn number(&self, name: &str) -> usize {
        self.kinds.iter().position(|k| k.name == name).unwrap_or_else(|| panic!("no tree is called {name}"))
    }
}

pub static TREES: LazyLock<Table> = LazyLock::new(|| {
    let src = include_str!("../../../assets/data/trees.ron");
    ron::from_str(src).unwrap_or_else(|e| panic!("trees.ron: {e}"))
});

/// Bark and leaves of a young tree in this land, the leaves in shade, middle and light. It comes after
/// the first of the trees there that has any.
pub fn young(land: u8) -> ([u8; 3], [[u8; 3]; 3]) {
    let own = &TREES.lands[usize::from(land)];
    let mut kinds = own.groups.iter().flatten().map(|n| &TREES.kinds[TREES.number(n)]);
    let (bark, leaf) = kinds.find_map(|k| Some((k.bark.low.1, k.leaf.as_ref()?))).expect("a leaf");
    let Tones(a, b, c) = leaf.turned.filter(|_| own.year[1] > 0.5).unwrap_or(leaf.green);
    (bark, [a, b, c])
}

/// What the year has done to the trees: fresh green, turned leaves, bare boughs, snow, blossom, in steps from 0 to 16.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Year([u8; 5]);
impl Year {
    /// The share of a land and the season of the world together. Every tree takes its steps at a moment of its own, so
    /// a wood changes tree by tree and is never painted anew all at once.
    pub fn new(land: u8, season: &[Wear; LANDS], seed: u32) -> Self {
        let own = TREES.lands[usize::from(land)].year;
        let to = season[usize::from(land)];
        Self(std::array::from_fn(|i| {
            let late = (seed.rotate_right(i as u32 * 8) & 255) as f32 / 256.0;
            let own = own.get(i).copied().unwrap_or(0.0);
            (own.max(to[i]).clamp(0.0, 1.0) * 16.0 + late).min(16.0) as u8
        }))
    }
    pub fn parts(self) -> [f32; 5] {
        self.0.map(|v| f32::from(v) / 16.0)
    }
}

/// The blossom of the tree in a column of a land, if it is of a kind that blossoms.
pub fn blossom(seed: u64, x: i32, land: u8) -> Option<&'static Tones> {
    TREES.kinds[pick(seed, x, land)].leaf.as_ref()?.blossom.as_ref()
}

/// The kind of the tree in a column of a land. They stand in groups, with a stranger here and there.
pub fn pick(seed: u64, x: i32, land: u8) -> usize {
    const WIDE: i32 = 26;
    let roll = |a: i32, salt: u64| Rng::new(seed ^ u64::from(a as u32) << 20 ^ salt << 56);
    let edge = |cell: i32| cell * WIDE + roll(cell, 1).int(-8, 9);
    let cell = x.div_euclid(WIDE);
    let cell = if x < edge(cell) { cell - 1 } else { cell + i32::from(x >= edge(cell + 1)) };
    let groups = &TREES.lands[usize::from(land)].groups;
    let group = roll(cell, 2).pick(groups);
    let r = roll(x, 3).f();
    let k = if r < 0.56 { 0 } else { ((r - 0.56) / 0.44 * group.len() as f32) as usize };
    TREES.number(&group[k.min(group.len() - 1)])
}

/// The leaf tiles of a tree: nine columns with the stem in the middle, nine rows around the top of the stem.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Crown(pub u128);
impl Crown {
    const SIDE: i32 = 4;
    const ROWS: i32 = 9;
    fn bit(h: i32, dx: i32, up: i32) -> Option<u32> {
        let (c, r) = (dx + Self::SIDE, up - h + 5);
        ((0..=2 * Self::SIDE).contains(&c) && (0..Self::ROWS).contains(&r)).then(|| (r * 9 + c) as u32)
    }
    pub fn has(&self, h: i32, dx: i32, up: i32) -> bool {
        Self::bit(h, dx, up).is_some_and(|b| self.0 >> b & 1 == 1)
    }
    pub fn add(&mut self, h: i32, dx: i32, up: i32) {
        if let Some(b) = Self::bit(h, dx, up) {
            self.0 |= 1 << b;
        }
    }
    /// What the world gives a tree with room all around it.
    pub fn whole(cold: bool, h: i32) -> Self {
        let mut c = Self::default();
        for (dx, dy) in crate::sim::worldgen::crown(cold, h) {
            c.add(h, dx, h - dy);
        }
        c
    }
    /// Its tiles, as columns from the stem and rows over the ground.
    pub fn tiles(&self, h: i32) -> impl Iterator<Item = (i32, i32)> + use<> {
        let bits = self.0;
        (0..9 * Self::ROWS)
            .filter(move |b| bits >> b & 1 == 1)
            .map(move |b| (b % 9 - Self::SIDE, b / 9 + h - 5))
    }
    /// The leaf tile nearest to a place, and how far to go to it.
    fn way(&self, h: i32, p: Vec2) -> ((i32, i32), Vec2) {
        let mut best = ((0, h), Vec2::MAX);
        for (dx, up) in self.tiles(h) {
            let low = vec2(dx as f32 - 0.5, up as f32) * TILE;
            let d = p.clamp(low, low + TILE) - p;
            if d.length_squared() < best.1.length_squared() {
                best = ((dx, up), d);
            }
        }
        best
    }
    pub fn nearest(&self, h: i32, p: Vec2) -> (i32, i32) {
        self.way(h, p).0
    }
    /// How low things may hang from the crown: most of a tile below its lowest leaves.
    pub fn floors(&self, h: i32) -> Floors {
        Floors(std::array::from_fn(|k| {
            let near = |dx: i32| (dx + Self::SIDE - k as i32).abs();
            let lowest = self.tiles(h).min_by_key(|(dx, up)| (near(*dx), *up));
            (lowest.map_or(h, |(_, up)| up) as f32 - 0.9) * TILE
        }))
    }
    /// Pulls a place to at most `far` from the leaf tiles.
    pub fn pull(&self, h: i32, p: Vec3, far: f32) -> Vec3 {
        let (_, d) = self.way(h, p.truncate());
        let long = d.length();
        if long <= far { p } else { p + (d * (1.0 - far / long)).extend(0.0) }
    }
}

/// The lowest a twig may hang, by column of tiles.
#[derive(Clone, Copy, Debug, Default)]
pub struct Floors([f32; 9]);
impl Floors {
    pub fn at(&self, x: f32) -> f32 {
        self.0[((x / TILE).round() as i32 + Crown::SIDE).clamp(0, 8) as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_land_has_its_own_trees_in_groups() {
        for (land, l) in TREES.lands.iter().enumerate() {
            let own: Vec<usize> = l.groups.iter().flatten().map(|n| TREES.number(n)).collect();
            for seed in 1..5 {
                let row: Vec<usize> = (-3000..3000).step_by(6).map(|x| pick(seed, x, land as u8)).collect();
                assert!(row.iter().all(|k| own.contains(k)), "a stranger in land {land}");
                assert!(own.iter().all(|k| row.contains(k)), "a kind of land {land} is missing");
                // In groups, but never one kind for long.
                let same = row.windows(2).filter(|w| w[0] == w[1]).count() as f32 / row.len() as f32;
                assert!((0.3..0.8).contains(&same), "land {land}: {same} stand beside their like");
                let run = row.chunk_by(|a, b| a == b).map(<[usize]>::len).max();
                assert!(run < Some(40), "land {land}: {run:?} of one kind in a row");
            }
        }
        assert_eq!(TREES.lands.len(), usize::from(crate::gfx::terrain::LANDS));
    }

    #[test]
    fn no_kind_stands_in_two_lands() {
        let of =
            |k: &Kind| TREES.lands.iter().filter(|l| l.groups.iter().flatten().any(|n| *n == k.name)).count();
        for k in &TREES.kinds {
            assert_eq!(of(k), 1, "{}", k.name);
        }
    }

    #[test]
    fn some_trees_blossom_and_only_in_spring() {
        let trees = (0..4000).filter(|x| blossom(7, *x, 0).is_some()).count();
        assert!((80..1200).contains(&trees), "{trees} of 4000 columns of the green woods");
        assert!((0..4000).all(|x| blossom(7, x, 3).is_none()), "none in the dunes");
        let wears = |bloom: f32| Year::new(0, &[[0.0, 0.0, 0.0, 0.0, bloom]; LANDS], 5).parts()[4];
        assert_eq!((wears(0.0), wears(1.0)), (0.0, 1.0));
    }
}
