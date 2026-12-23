//! What the ground of every land is like and what grows on it: `assets/data/turf.ron`.
use super::kinds::Tones;
use serde::Deserialize;
use std::sync::LazyLock;

/// Loose ground: snow, sand, ash.
#[derive(Deserialize)]
pub struct Cover {
    /// From its bright top to the shade below.
    pub skin: ([u8; 3], [u8; 3], [u8; 3], [u8; 3]),
    /// How high its drifts lie over the tile, and how fast it gets darker below.
    pub lift: f32,
    pub fade: f32,
    /// How strong the soft shapes in it are.
    pub waves: f32,
    /// How deep it reaches before the plain ground shows.
    pub deep: f32,
}

/// The sorts of small plants, and what lies among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Herb {
    Fern,
    Bush,
    /// Broad leaves close to the ground.
    Leaves,
    Heather,
    /// Long blades from one root: beach grass, sedge.
    Tuft,
    /// Dry stalks of last summer.
    Stalk,
    /// Bare thin twigs.
    Briar,
    Stone,
    /// A fallen branch.
    Twig,
}
impl Herb {
    /// Half its width against its size: so much level ground it wants to either side.
    pub fn half(self) -> f32 {
        match self {
            Herb::Fern => 0.9,
            Herb::Tuft | Herb::Leaves => 0.7,
            Herb::Stalk | Herb::Briar => 0.5,
            Herb::Bush | Herb::Heather | Herb::Stone | Herb::Twig => 1.0,
        }
    }
}

/// How one sort grows in a land.
#[derive(Deserialize)]
pub struct Plant {
    pub what: Herb,
    /// Art pixels from one to the next, and how many of these places are taken where it is common.
    pub every: i32,
    pub share: f32,
    /// How long its drifts are.
    pub drift: i32,
    pub size: (f32, f32),
    /// Its own colours. None: those of the grass.
    #[serde(default)]
    pub hue: Option<Tones>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Bloom {
    Daisy,
    Cup,
    /// Small ones that hang from one side of the stem.
    Nod,
    /// Small flowers all along the stem.
    Spike,
    /// A flat head of many small ones.
    Plate,
    /// White wool.
    Wool,
}
#[derive(Deserialize)]
pub struct Flower {
    pub form: Bloom,
    pub petal: [u8; 3],
    pub eye: [u8; 3],
    pub high: (f32, f32),
    /// The part of the land it takes, and how long its drifts are.
    pub share: f32,
    pub drift: i32,
}

/// The high grass of a land.
#[derive(Clone, Copy, Deserialize)]
pub struct Meadow {
    pub low: f32,
    pub high: f32,
    /// The part of the land it takes.
    pub share: f32,
    /// How high the tufts are that can be cut.
    pub tuft: f32,
}

#[derive(Deserialize)]
pub struct Land {
    pub green: Tones,
    pub dry: Tones,
    pub mossy: [u8; 3],
    /// The dark soil under the turf.
    pub soil: [u8; 3],
    /// How much of the grass is dry in summer.
    pub withered: f32,
    /// The blades of the edge: from the shortest to the longest, and how thick they stand.
    pub short: (f32, f32),
    pub thick: f32,
    /// How far they hang over it.
    pub hang: (f32, f32),
    pub moss: f32,
    pub roots: f32,
    pub pebbles: f32,
    pub meadow: Meadow,
    pub plants: Vec<Plant>,
    #[serde(default)]
    pub flowers: Vec<Flower>,
    /// Colours of the flowers that can be picked.
    pub wild: Vec<[u8; 3]>,
}

#[derive(Deserialize)]
pub struct Table {
    pub earth: [u8; 3],
    pub stone: [u8; 3],
    pub snow: Cover,
    pub sand: Cover,
    pub ash: Cover,
    /// By climate, and a last one for the caves where grass glows.
    pub lands: Vec<Land>,
}

pub static TURF: LazyLock<Table> = LazyLock::new(|| {
    let src = include_str!("../../../assets/data/turf.ron");
    ron::from_str(src).unwrap_or_else(|e| panic!("turf.ron: {e}"))
});
