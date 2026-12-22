//! The Below: what lies under the last seal. It is made of strata without end. Everything about
//! one follows from the seed and its number, at the same cost however deep it lies: how thick it
//! is, its biome, its twists, its name and colour, and how hard its creatures hit.
use super::db::{BiomeId, CreatureDef, ItemId, db, item};
use super::rng::hash2;
use super::world::World;
use serde::Deserialize;

/// Mean thickness of a stratum, and how far each border may lie from its even place.
const THICK: i32 = 210;
const WANDER: i32 = 40;
/// Strata between two gates.
pub const PER_GATE: i32 = 4;
/// Seals that close the five layers. The gates of the Below are numbered on from here.
pub const SEALS: usize = 5;

fn one() -> f32 {
    1.0
}

/// How a stratum changes play. In the layers above, everything is as it was.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Feel {
    #[serde(default = "one")]
    pub light: f32,
    #[serde(default = "one")]
    pub loose: f32,
    #[serde(default)]
    pub pools: f32,
    /// Pools are water whatever the biome.
    #[serde(default)]
    pub wet: bool,
    #[serde(default = "one")]
    pub ore: f32,
    #[serde(default = "one")]
    pub hear: f32,
    #[serde(default = "one")]
    pub spawn: f32,
    #[serde(default = "one")]
    pub pull: f32,
    #[serde(default)]
    pub webs: f32,
    #[serde(default)]
    pub vents: f32,
    #[serde(default)]
    pub gutter: bool,
    #[serde(default = "one")]
    pub grow: f32,
    #[serde(default = "one")]
    pub hollow: f32,
}
impl Feel {
    pub const PLAIN: Feel = Feel {
        light: 1.0,
        loose: 1.0,
        pools: 0.0,
        wet: false,
        ore: 1.0,
        hear: 1.0,
        spawn: 1.0,
        pull: 1.0,
        webs: 0.0,
        vents: 0.0,
        gutter: false,
        grow: 1.0,
        hollow: 1.0,
    };
    fn and(self, o: &Feel) -> Feel {
        Feel {
            light: self.light * o.light,
            loose: self.loose * o.loose,
            pools: self.pools + o.pools,
            wet: self.wet || o.wet,
            ore: self.ore * o.ore,
            hear: self.hear * o.hear,
            spawn: self.spawn * o.spawn,
            pull: self.pull * o.pull,
            webs: self.webs + o.webs,
            vents: self.vents + o.vents,
            gutter: self.gutter || o.gutter,
            grow: self.grow * o.grow,
            hollow: self.hollow * o.hollow,
        }
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct Twist {
    pub id: String,
    /// What it does, in one plain line.
    pub line: String,
    pub words: Vec<String>,
    hue: [f32; 3],
    pub feel: Feel,
}
/// Something a gate's Warden can do.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Trick {
    Leap,
    Charge,
    Fire,
    Summon,
    Ring,
    Fan,
    Quake,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Trait {
    pub word: String,
    pub line: String,
    #[serde(default = "one")]
    pub hp: f32,
    #[serde(default = "one")]
    pub dmg: f32,
    #[serde(default = "one")]
    pub speed: f32,
    #[serde(default)]
    pub mends: bool,
    pub moves: Vec<Trick>,
}
#[derive(Debug, Deserialize)]
pub struct Tables {
    pub twists: Vec<Twist>,
    nouns: Vec<(BiomeId, Vec<String>)>,
    pub traits: Vec<Trait>,
    pub bodies: Vec<String>,
}

/// The order in which this mountain hands out biomes and twists. Each is dealt into four hands of
/// three; stratum `k` takes from hand `k % 4`, so the last three strata never had the same.
#[derive(Clone, Copy, Debug)]
pub struct Deal {
    biomes: [BiomeId; 12],
    twists: [u8; 12],
    seed: i32,
}
const DEALT: [BiomeId; 12] = [
    BiomeId::Rootways,
    BiomeId::Chime,
    BiomeId::Glowmoss,
    BiomeId::Drowned,
    BiomeId::Frost,
    BiomeId::Ember,
    BiomeId::Ossuary,
    BiomeId::Hush,
    BiomeId::Weft,
    BiomeId::Salt,
    BiomeId::Stonewood,
    BiomeId::Rust,
];
impl Deal {
    pub fn new(seed: u64) -> Self {
        let seed = (seed ^ (seed >> 32)) as i32;
        let mut d = Deal { biomes: DEALT, twists: std::array::from_fn(|i| i as u8), seed };
        for i in (1..12usize).rev() {
            d.biomes.swap(i, hash2(seed, i as i32 + 71) as usize % (i + 1));
            d.twists.swap(i, hash2(seed, i as i32 + 171) as usize % (i + 1));
        }
        d
    }
    fn roll(&self, k: i32, salt: i32) -> u32 {
        hash2(self.seed ^ k.wrapping_mul(7919), salt)
    }
    fn hand(k: i32, roll: u32) -> usize {
        (k.rem_euclid(4) * 3) as usize + roll as usize % 3
    }
    /// The first twist, and sometimes a second, from the hand furthest from both neighbours.
    fn twists(&self, k: i32) -> [Option<usize>; 2] {
        let first = self.twists[Self::hand(k, self.roll(k, 2))];
        let second = self.twists[Self::hand(k + 2, self.roll(k, 3))];
        // The first strata teach one thing at a time.
        let both = k > 2 && self.roll(k, 4).is_multiple_of(2);
        // Heavier and lighter at once would be neither.
        let same = db().strata.twists[first as usize].feel.pull != 1.0
            && db().strata.twists[second as usize].feel.pull != 1.0;
        [Some(first as usize), (both && !same).then_some(second as usize)]
    }
}

/// One stratum, worked out in full.
#[derive(Clone, Debug)]
pub struct Stratum {
    pub index: i32,
    pub top: i32,
    pub bottom: i32,
    pub biome: BiomeId,
    /// Another biome whose creatures have moved in.
    pub guest: BiomeId,
    pub twists: [Option<usize>; 2],
    pub name: String,
    pub hue: [f32; 3],
}
impl Stratum {
    pub fn lines(&self) -> impl Iterator<Item = &'static str> {
        self.twists.into_iter().flatten().map(|t| db().strata.twists[t].line.as_str())
    }
}

/// The Warden of a gate: a shape and what it can do.
#[derive(Clone, Debug)]
pub struct GateWarden {
    pub body: &'static str,
    pub traits: [&'static Trait; 2],
    pub label: String,
}
impl GateWarden {
    pub fn of(&self, f: impl Fn(&Trait) -> f32) -> f32 {
        self.traits.iter().map(|t| f(t)).product()
    }
    pub fn moves(&self) -> Vec<Trick> {
        let v: Vec<Trick> = self.traits.iter().flat_map(|t| t.moves.iter().copied()).collect();
        // Two traits that only change its body still need an attack.
        if v.is_empty() { vec![Trick::Leap, Trick::Fan] } else { v }
    }
    pub fn line(&self) -> String {
        format!("Watch out: {} and {}.", self.traits[0].line, self.traits[1].line)
    }
}

/// Health and harm at a level of the Below; 0 is everywhere above it. Both rise by the same step
/// every stratum, for ever: a line, not a curve, so nothing blows up at any depth, and a colony
/// that tempers its gear once a stratum stays level with it.
pub fn toughness(n: i32) -> f32 {
    1.0 + 0.10 * n as f32
}
pub fn harm(n: i32) -> f32 {
    1.0 + 0.06 * n as f32
}
/// How much harder rock is to dig.
pub fn hardness(n: i32) -> f32 {
    1.0 + 0.08 * n as f32
}
/// Full health of a creature met at a level. Small creatures of the upper layers have grown up in
/// the dark: at the first stratum all are about a match for the last layer's.
pub fn hp_at(d: &CreatureDef, n: i32) -> f32 {
    if n == 0 || d.dmg <= 0.0 {
        d.hp
    } else if d.boss {
        3000.0 * toughness(n)
    } else {
        (60.0 + d.hp * 0.8) * toughness(n)
    }
}
/// Harm it does with a blow that is worth `dmg` in the data.
pub fn dmg_at(d: &CreatureDef, dmg: f32, n: i32) -> f32 {
    if n == 0 || dmg <= 0.0 {
        dmg
    } else if d.boss {
        36.0 * harm(n)
    } else {
        (16.0 + dmg * 0.6) * harm(n)
    }
}
/// How many of a thing the Below gives where the layers above give one, before chance.
pub fn bounty(n: i32) -> f32 {
    1.0 + 0.125 * n as f32
}

impl World {
    /// The first row of the Below.
    #[inline]
    pub fn below(&self) -> i32 {
        self.layers.last().map_or(i32::MAX, |l| l.bottom)
    }
    /// The first row of stratum `k`.
    pub fn stratum_top(&self, k: i32) -> i32 {
        let wander =
            if k <= 0 { 0 } else { (self.deal.roll(k, 1) % (2 * WANDER as u32 + 1)) as i32 - WANDER };
        self.below() + k * THICK + wander
    }
    /// The stratum a row of the Below is in.
    pub fn stratum_at(&self, y: i32) -> i32 {
        let k = ((y - self.below()) / THICK).max(0);
        if y >= self.stratum_top(k + 1) {
            k + 1
        } else if k > 0 && y < self.stratum_top(k) {
            k - 1
        } else {
            k
        }
    }
    /// 0 in the five layers, then 1 and on with every stratum.
    pub fn level(&self, y: i32) -> i32 {
        if y < self.below() { 0 } else { self.stratum_at(y) + 1 }
    }
    pub fn stratum_biome(&self, k: i32) -> BiomeId {
        self.deal.biomes[Deal::hand(k, self.deal.roll(k, 5))]
    }
    pub fn stratum(&self, k: i32) -> Stratum {
        let t = &db().strata;
        let d = &self.deal;
        let biome = self.stratum_biome(k);
        let twists = d.twists(k);
        let first = &t.twists[twists[0].unwrap_or(0)];
        let pick = |v: &[String], salt: i32| v[d.roll(k, salt) as usize % v.len()].clone();
        let nouns = t.nouns.iter().find(|n| n.0 == biome).map_or(&t.nouns[0].1, |n| &n.1);
        let own = super::db::biome_def(biome).hue;
        // Its own colour: the biome's, leaning to the twist's, and a little to one side.
        let lean = |i: i32| (d.roll(k, 10 + i) % 100) as f32 / 100.0 * 0.12 - 0.06;
        let hue =
            std::array::from_fn(|i| (own[i] * 0.6 + first.hue[i] * 0.4 + lean(i as i32)).clamp(0.04, 0.8));
        Stratum {
            index: k,
            top: self.stratum_top(k),
            bottom: self.stratum_top(k + 1),
            biome,
            guest: d.biomes[Deal::hand(k + 2, d.roll(k, 6))],
            twists,
            name: format!("The {} {}", pick(&first.words, 7), pick(nouns, 8)),
            hue,
        }
    }
    /// How the place around a row changes play.
    pub fn feel(&self, y: i32) -> Feel {
        if y < self.below() {
            return Feel::PLAIN;
        }
        let t = &db().strata.twists;
        self.deal.twists(self.stratum_at(y)).iter().flatten().fold(Feel::PLAIN, |f, i| f.and(&t[*i].feel))
    }
    /// What to call the ground at a spot, and its colour: a layer's biome or a stratum.
    pub fn region_name(&self, x: i32, y: i32) -> (String, [f32; 3]) {
        if y >= self.below() {
            let s = self.stratum(self.stratum_at(y));
            (s.name, s.hue)
        } else {
            let b = self.biome_def_at(x, y);
            (b.label.clone(), b.hue)
        }
    }

    // ---- seals and gates ------------------------------------------------------------------------

    /// The row a seal closes: the foot of a layer, or of every fourth stratum of the Below.
    pub fn seal_row(&self, i: usize) -> Option<i32> {
        match self.layers.get(i) {
            Some(l) => Some(l.bottom),
            None if self.layers.len() == SEALS => {
                Some(self.stratum_top((i as i32 - SEALS as i32 + 1).saturating_mul(PER_GATE)))
            }
            None => None,
        }
    }
    /// The seal at the foot of whatever a row is in: the next one down.
    pub fn seal_under(&self, y: i32) -> usize {
        if y < self.below() { self.layer_index(y) } else { SEALS + (self.stratum_at(y) / PER_GATE) as usize }
    }
    /// The Warden that comes to a gate. Neighbouring gates never share a shape.
    pub fn gate_warden(&self, seal: usize) -> GateWarden {
        let t = &db().strata;
        let g = seal.saturating_sub(SEALS) as i32;
        let d = &self.deal;
        let n = t.traits.len();
        let a = d.roll(g, 21) as usize % n;
        let b = (a + 1 + d.roll(g, 22) as usize % (n - 1)) % n;
        let shift = d.roll(0, 23) as usize;
        let body = &t.bodies[(shift + g as usize * 2) % t.bodies.len()];
        let traits = [&t.traits[a], &t.traits[b]];
        let label = format!("The {} {} Warden", traits[0].word, traits[1].word);
        GateWarden { body, traits, label }
    }
    /// What a gate asks for: harkstone, and what the strata above it are made of. More at every
    /// gate, in step with what the ground gives.
    pub fn gate_price(&self, seal: usize) -> Vec<(ItemId, u32)> {
        let last = (seal.saturating_sub(SEALS) as i32 + 1) * PER_GATE - 1;
        let more = |n: f32| (n * bounty(last)).round() as u32;
        let mut v = vec![(item::HARKSTONE, more(8.0))];
        for k in [last, last - 2] {
            let id = match self.stratum_biome(k) {
                BiomeId::Rootways => item::GARNET,
                BiomeId::Chime | BiomeId::Surface => item::QUARTZ,
                BiomeId::Glowmoss => item::GLOWDUST,
                BiomeId::Drowned | BiomeId::Frost => item::SAPPHIRE,
                BiomeId::Ember | BiomeId::Hush => item::HEARTSTONE,
                BiomeId::Ossuary => item::AMBER,
                BiomeId::Weft => item::SILK,
                BiomeId::Salt => item::SALT,
                BiomeId::Stonewood => item::RESIN,
                BiomeId::Rust => item::DEEPSTEEL_ORE,
            };
            if v.iter().all(|x| x.0 != id) {
                v.push((id, more(5.0)));
            }
        }
        v
    }
}

pub fn load() -> Tables {
    let t: Tables = ron::from_str(include_str!("../../assets/data/strata.ron"))
        .unwrap_or_else(|e| panic!("strata.ron: {e}"));
    assert_eq!(t.twists.len(), DEALT.len(), "strata.ron: twelve twists are dealt");
    assert!(DEALT.iter().all(|b| t.nouns.iter().any(|n| n.0 == *b)), "strata.ron: every biome has nouns");
    t
}
