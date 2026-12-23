//! The recorded sounds in `assets/sounds`, built into the binary and decoded once at startup.
//!
//! Each group holds a few takes of one sound. Every take is softened on load (`soften.rs`) as its row in the
//! table below says, then levelled so that groups sound equally loud, then scaled by the group's level.
use super::adpcm::{Clip, decode};
use super::soften::{Soft, Tone, heard, soften};
use std::sync::OnceLock;

macro_rules! bank {
    ($($g:ident $name:literal [$($i:literal)*] $level:literal: $speed:literal $cut:literal $bite:literal $body:ident $crest:literal $ease:literal;)*) => {
        /// A group of takes of one recorded sound.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum G { $($g),* }
        impl G {
            pub const ALL: &'static [G] = &[$(G::$g),*];
        }
        const FILES: &[(&[(&str, &[u8])], f32, Soft)] = &[$((
            &[$((
                concat!($name, $i),
                include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sounds/", $name, $i, ".wav")) as &[u8],
            )),*],
            $level,
            Soft { speed: $speed, cut: $cut, bite: $bite, body: $body, crest: $crest, ease: $ease },
        )),*];
    };
}

/// What rings along when wood, earth or rock is struck.
const WOOD: &[Tone] = &[
    Tone { hz: 165.0, secs: 0.035, share: 0.3 },
    Tone { hz: 330.0, secs: 0.025, share: 0.25 },
    Tone { hz: 610.0, secs: 0.012, share: 0.1 },
];
const EARTH: &[Tone] = &[Tone { hz: 85.0, secs: 0.04, share: 0.2 }];
const SOIL: &[Tone] = &[Tone { hz: 120.0, secs: 0.03, share: 0.15 }];
const ROCK: &[Tone] =
    &[Tone { hz: 230.0, secs: 0.02, share: 0.15 }, Tone { hz: 520.0, secs: 0.014, share: 0.1 }];
/// A small round drop.
const DROP: &[Tone] =
    &[Tone { hz: 420.0, secs: 0.016, share: 0.7 }, Tone { hz: 840.0, secs: 0.008, share: 0.2 }];
const NONE: &[Tone] = &[];

bank! {
//  group      files          takes                 level  speed cut     bite body  crest ease
    DirtHit    "dirt_hit_"    ["0" "1" "2" "3"]     1.06:  1.0   5000.0  1.0  NONE  8.0   3.0;
    DirtBreak  "dirt_break_"  ["0" "1" "2"]         1.03:  1.0   5000.0  1.0  EARTH 8.0   3.0;
    Sand       "sand_"        ["0" "1" "2"]         0.92:  0.85  3400.0  2.0  SOIL  8.0   6.0;
    StoneHit   "stone_hit_"   ["0" "1" "2" "3" "4"] 1.32:  0.96  4000.0  5.0  ROCK  9.0   2.0;
    StoneBreak "stone_break_" ["0" "1" "2" "3"]     1.25:  0.95  3400.0  4.0  ROCK  9.0   3.0;
    MetalHit   "metal_hit_"   ["0" "1"]             0.95:  0.9   3200.0  5.0  ROCK  8.0   2.0;
    Chop       "chop_"        ["0" "1" "2" "3"]     1.08:  0.98  4000.0  3.0  WOOD  8.5   2.0;
    WoodHit    "wood_hit_"    ["0" "1" "2"]         1.0:   0.94  2800.0  4.0  WOOD  8.0   2.0;
    WoodBreak  "wood_break_"  ["0" "1" "2"]         1.15:  0.95  4000.0  4.0  WOOD  9.0   2.0;
    TreeCrack  "tree_crack"   [""]                  1.05:  0.9   3600.0  4.0  WOOD  10.0  2.0;
    TreeFall   "tree_fall"    [""]                  1.05:  0.92  3200.0  4.0  SOIL  7.0   4.0;
    Leaves     "leaves_"      ["0" "1" "2" "3"]     1.02:  0.85  4200.0  3.0  NONE  11.0  8.0;
    GlassHit   "glass_hit_"   ["0" "1"]             1.0:   0.85  4500.0  5.0  ROCK  9.0   2.0;
    GlassBreak "glass_break_" ["0" "1"]             1.3:   0.88  5500.0  4.0  NONE  10.5  2.0;
    StepGrass  "step_grass_"  ["0" "1" "2"]         0.41:  0.97  4600.0  2.0  NONE  12.0  4.0;
    StepDirt   "step_dirt_"   ["0" "1" "2"]         0.36:  0.93  4000.0  3.0  SOIL  12.0  5.0;
    StepStone  "step_stone_"  ["0" "1" "2"]         0.39:  0.96  5000.0  4.0  SOIL  10.5  2.0;
    StepWood   "step_wood_"   ["0" "1" "2"]         0.36:  1.0   3600.0  2.0  WOOD  11.0  2.0;
    StepSnow   "step_snow_"   ["0" "1" "2"]         0.38:  0.93  4000.0  3.0  SOIL  12.0  5.0;
    Land       "land"         [""]                  0.6:   1.0   2400.0  0.0  EARTH 8.0   4.0;
    Splash     "splash_"      ["0" "1"]             0.75:  0.92  4000.0  4.0  NONE  10.0  4.0;
    Door       "door"         [""]                  0.72:  0.94  3000.0  5.0  WOOD  9.0   2.0;
    Craft      "craft"        [""]                  0.8:   0.95  3000.0  5.0  WOOD  8.5   2.0;
    Chest      "chest"        [""]                  0.66:  0.94  2600.0  4.0  WOOD  8.5   3.0;
    CaveIn     "cave_in"      [""]                  1.1:   1.0   3800.0  2.0  NONE  11.0  1.0;
    Boom       "boom"         [""]                  1.7:   1.0   4200.0  2.0  NONE  12.0  1.0;
    Pickup     "pickup"       [""]                  0.36:  0.8   2200.0  0.0  DROP  7.0   2.0;
    Thunder    "thunder"      [""]                  1.3:   1.0   6000.0  0.0  NONE  0.0   1.0;
    Swing      "swing_"       ["0" "1"]             0.43:  0.65  2300.0  2.0  NONE  8.5   16.0;
    Flesh      "flesh_"       ["0" "1"]             0.75:  0.95  2400.0  2.0  SOIL  8.5   2.0;
    Bite       "bite_"        ["0" "1" "2"]         0.56:  0.97  5600.0  2.0  NONE  12.0  2.0;
    AmbDay     "amb_day"      [""]                  0.75:  0.94  5200.0  4.0  NONE  0.0   0.0;
    AmbNight   "amb_night"    [""]                  0.32:  0.78  3000.0  4.0  NONE  0.0   0.0;
    AmbRain    "amb_rain"     [""]                  1.0:   0.88  2600.0  3.0  NONE  0.0   0.0;
    AmbWind    "amb_wind"     [""]                  0.9:   0.9   2400.0  0.0  NONE  0.0   0.0;
    AmbCave    "amb_cave"     [""]                  1.0:   1.0   3000.0  0.0  NONE  0.0   0.0;
    AmbDrip    "amb_drip"     [""]                  0.8:   0.85  2600.0  3.0  NONE  5.0   0.0;
    AmbWater   "amb_water"    [""]                  1.0:   0.8   2600.0  4.0  NONE  0.0   0.0;
    AmbFire    "amb_fire"     [""]                  0.45:  1.0   4500.0  0.0  NONE  7.0   0.0;
}

/// The ambience loops, in the order the mixer keeps them.
pub const AMB: [G; 8] =
    [G::AmbDay, G::AmbNight, G::AmbRain, G::AmbWind, G::AmbCave, G::AmbDrip, G::AmbWater, G::AmbFire];
/// How much each of them swells and sinks: the share that its softest stretches lose.
pub const DRIFT: [f32; AMB.len()] = [0.25, 0.6, 0.35, 0.6, 0.3, 0.4, 0.4, 0.4];

/// Loudness every take is brought to before its group level: the loudest 50 ms of an effect as the ear
/// weighs it, or the whole of a loop, measured as RMS.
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
        // Every group on a thread of its own, so that the game opens without a wait.
        let groups: Vec<Vec<Clip>> = std::thread::scope(|scope| {
            let work: Vec<_> =
                (0..FILES.len()).map(|i| scope.spawn(move || Self::group_of_takes(i))).collect();
            work.into_iter().map(|w| w.join().expect("a sound that can be read")).collect()
        });
        for (g, ((takes, ..), clips)) in G::ALL.iter().zip(FILES.iter().zip(groups)) {
            b.ranges.push((b.clips.len() as u16, takes.len() as u16));
            b.names.extend(takes.iter().map(|t| t.0));
            b.group_of.extend(takes.iter().map(|_| *g));
            b.clips.extend(clips);
        }
        b
    }
    /// The takes of one group, softened and at their level.
    fn group_of_takes(i: usize) -> Vec<Clip> {
        let (g, (takes, level, how)) = (G::ALL[i], &FILES[i]);
        let ready = |(name, bytes): &(&str, &[u8])| {
            let mut c = decode(bytes).unwrap_or_else(|e| panic!("assets/sounds/{name}.wav: {e}"));
            soften(&mut c, how, g.is_loop());
            let have = if g.is_loop() { rms(&c.data) } else { heard(&c) };
            let k = if g.is_loop() { LOOP_REF } else { EFFECT_REF } * level / have.max(1e-4);
            c.data.iter_mut().for_each(|v| *v *= k);
            c
        };
        takes.iter().map(ready).collect()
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
    FILES.iter().flat_map(|(t, ..)| t.iter().copied())
}
