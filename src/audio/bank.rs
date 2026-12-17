//! The recorded sounds in `assets/sounds`, built into the binary and decoded once at startup.
//!
//! Each group holds a few takes of one sound. Every take is levelled on load so that groups sound
//! equally loud, then scaled by the group's level from the table below.
use super::adpcm::{Clip, decode};
use std::sync::OnceLock;

macro_rules! bank {
    ($($g:ident $name:literal [$($i:literal)*] $level:literal;)*) => {
        /// A group of takes of one recorded sound.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum G { $($g),* }
        impl G {
            pub const ALL: &'static [G] = &[$(G::$g),*];
        }
        const FILES: &[(&str, &[(&str, &[u8])], f32)] = &[$(
            ($name, &[$((
                concat!($name, $i),
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sounds/", $name, $i, ".wav")) as &[u8],
            )),*], $level)
        ),*];
    };
}

bank! {
    DirtHit "dirt_hit_" ["0" "1" "2" "3"] 1.0;
    DirtBreak "dirt_break_" ["0" "1" "2"] 1.0;
    Sand "sand_" ["0" "1" "2"] 0.85;
    StoneHit "stone_hit_" ["0" "1" "2" "3" "4"] 0.95;
    StoneBreak "stone_break_" ["0" "1" "2" "3"] 1.0;
    MetalHit "metal_hit_" ["0" "1"] 0.85;
    Chop "chop_" ["0" "1" "2" "3"] 1.0;
    WoodHit "wood_hit_" ["0" "1" "2"] 0.9;
    WoodBreak "wood_break_" ["0" "1" "2"] 1.0;
    TreeCrack "tree_crack" [""] 1.0;
    TreeFall "tree_fall" [""] 1.15;
    Leaves "leaves_" ["0" "1" "2" "3"] 0.7;
    GlassHit "glass_hit_" ["0" "1"] 0.8;
    GlassBreak "glass_break_" ["0" "1"] 0.9;
    StepGrass "step_grass_" ["0" "1" "2"] 0.32;
    StepDirt "step_dirt_" ["0" "1" "2"] 0.34;
    StepStone "step_stone_" ["0" "1" "2"] 0.34;
    StepWood "step_wood_" ["0" "1" "2"] 0.34;
    StepSnow "step_snow_" ["0" "1" "2"] 0.34;
    Land "land" [""] 0.6;
    Splash "splash_" ["0" "1"] 0.75;
    Door "door" [""] 0.7;
    Craft "craft" [""] 0.7;
    Chest "chest" [""] 0.7;
    CaveIn "cave_in" [""] 1.0;
    Boom "boom" [""] 1.6;
    Pickup "pickup" [""] 0.3;
    Thunder "thunder" [""] 1.3;
    Swing "swing_" ["0" "1"] 0.35;
    Flesh "flesh_" ["0" "1"] 0.8;
    Bite "bite_" ["0" "1" "2"] 0.45;
    AmbDay "amb_day" [""] 0.8;
    AmbNight "amb_night" [""] 0.75;
    AmbRain "amb_rain" [""] 1.3;
    AmbWind "amb_wind" [""] 1.0;
    AmbCave "amb_cave" [""] 1.0;
    AmbDrip "amb_drip" [""] 0.8;
    AmbWater "amb_water" [""] 0.9;
}

/// The ambience loops, in the order the mixer keeps them.
pub const AMB: [G; 7] = [G::AmbDay, G::AmbNight, G::AmbRain, G::AmbWind, G::AmbCave, G::AmbDrip, G::AmbWater];

/// Loudness every take is brought to before its group level: the loudest 50 ms of an effect, or the
/// whole of a loop, measured as RMS.
pub const EFFECT_REF: f32 = 0.2;
pub const LOOP_REF: f32 = 0.05;

pub struct Bank {
    pub clips: Vec<Clip>,
    pub names: Vec<&'static str>,
    /// Which group each clip belongs to.
    pub group_of: Vec<G>,
    /// First clip and count, per group.
    ranges: Vec<(u16, u16)>,
}

/// RMS of the loudest 50 ms window.
pub fn loudest(c: &Clip) -> f32 {
    let w = (c.rate as usize / 20).max(1);
    let hop = (w / 5).max(1);
    let mut best = 0.0f32;
    let mut i = 0;
    loop {
        let part = &c.data[i.min(c.data.len())..(i + w).min(c.data.len())];
        if !part.is_empty() {
            best = best.max(part.iter().map(|v| v * v).sum::<f32>() / w as f32);
        }
        if i + w >= c.data.len() {
            break;
        }
        i += hop;
    }
    best.sqrt()
}
pub fn rms(s: &[f32]) -> f32 {
    (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt()
}

impl G {
    pub fn is_loop(self) -> bool {
        AMB.contains(&self)
    }
}

impl Bank {
    fn load() -> Bank {
        let mut b = Bank { clips: vec![], names: vec![], group_of: vec![], ranges: vec![] };
        for (gi, (_, takes, level)) in FILES.iter().enumerate() {
            let g = G::ALL[gi];
            b.ranges.push((b.clips.len() as u16, takes.len() as u16));
            for (name, bytes) in takes.iter() {
                let mut c = decode(bytes).unwrap_or_else(|e| panic!("assets/sounds/{name}.wav: {e}"));
                let have = if g.is_loop() { rms(&c.data) } else { loudest(&c) };
                let k = if g.is_loop() { LOOP_REF } else { EFFECT_REF } * level / have.max(1e-4);
                c.data.iter_mut().for_each(|v| *v *= k);
                b.clips.push(c);
                b.names.push(name);
                b.group_of.push(g);
            }
        }
        b
    }
    /// Clip indices of one group.
    pub fn group(&self, g: G) -> std::ops::Range<usize> {
        let (a, n) = self.ranges[g as usize];
        a as usize..(a + n) as usize
    }
    pub fn first(&self, g: G) -> usize {
        self.ranges[g as usize].0 as usize
    }
}

/// The decoded sounds. The first call decodes everything (a few tens of milliseconds).
pub fn bank() -> &'static Bank {
    static B: OnceLock<Bank> = OnceLock::new();
    B.get_or_init(Bank::load)
}

/// The raw files, for tests.
pub fn files() -> impl Iterator<Item = (&'static str, &'static [u8])> {
    FILES.iter().flat_map(|(_, t, _)| t.iter().copied())
}
