//! The felt piano: an old upright with a strip of felt between hammers and strings, played softly, the lid
//! open, two microphones close above the hammers. Nothing is recorded, all of it is worked out.
//!
//! The way of a tone: a hammer meets the strings through the felt and pushes for some thousandths of a second
//! (`Key::blow`). The strings of a key swing in partials (`Pack`). They hang on one bridge and lean on each
//! other there (`leaning`), so a tone falls fast at first and then lingers. The bridge shakes the wood
//! (`Body`), and the microphones hear the wood. While the pedal is down all other strings answer quietly
//! (`Halo`). Finger, damper, hammer and key bed make small noises of their own in the same wood
//! (`Piano::action`): without them it sounds like a machine at once.

use super::band::{BLOCK, Block, Noise, Note, Voice};
use std::array::from_fn;
use std::f64::consts::{PI, TAU};
use std::ops::{Add, Div, Mul, Sub};

/// Seconds from `note` to the tone. A finger needs its time to press a key, and what is heard of it before the
/// tone belongs to a piano. Who plays it together with others tells it the notes sooner by this much.
pub const EARLY: f32 = 0.04;

/// The lowest key, and how many there are.
const LOW: usize = 21;
const KEYS: usize = 88;
/// Numbers worked on side by side, so that the compiler makes vectors of them.
const LANES: usize = 8;
/// Places along the bridge where strings push on the wood.
const ZONES: usize = 8;
/// Most partials of one key.
const PARTIALS: usize = 56;
/// From newtons at the bridge to samples.
const LOUD: f32 = 0.025;
/// A swing under this many newtons is over.
const GONE: f32 = 2e-4;

/// The piece of wood the board was made of, chosen among thousands for speaking evenly on every key.
const TREE: u32 = 10_463;
/// How each resonance of this board differs between the two microphones: which of ten ways. Found by moving them
/// about until no key stood far to one side or against itself (`tools/place.sh`), for this tree only.
const MICS: &[u8] = b"50604937780798917600457688749234220388792892593149785928245000768246316474579901357971317282125235861612619575155923";
/// How far the strings of one key are apart, in cents.
const APART: f64 = 1.0;
/// How uneven the push of the felt is: its fibres slip on the string.
const ROUGH: f32 = 0.06;
/// How loud finger, felt, damper and key bed are beside the tone. More is closer and more real, but less calm.
const ACTION: f32 = 1.2;
/// Sound that goes through the wood beside its great resonances.
const NEAR: f64 = 0.25;
/// How much of a high resonance depends on where the microphones stand, 0 to 1, and how far they then differ.
const OWN: f64 = 0.8;
const WIDE: f64 = 0.7;
/// How far the one who sets the piano up mends what the wood does unevenly to a partial: 0 not at all, 1 wholly.
const MEND: f64 = 0.6;
/// How strongly the other strings answer with the pedal down, and the short ones at the top, which have no dampers.
const HALO: f64 = 0.42;
const TOP: f64 = 1.05;

/// How the piano was built. Rows of (key, value), what lies between two points is read off a smooth curve.
type Row = [(f32, f32)];
/// Mass of all strings of a key together, and of its hammer, in grams.
const STRINGS: &Row = &[
    (21.0, 170.0),
    (33.0, 90.0),
    (45.0, 30.0),
    (60.0, 11.8),
    (72.0, 6.0),
    (84.0, 3.0),
    (96.0, 1.4),
    (108.0, 0.6),
];
const HAMMER: &Row = &[(21.0, 10.0), (60.0, 8.4), (84.0, 6.6), (108.0, 5.0)];
/// Force that presses the felt together by one millimetre, in newtons.
const FELT: &Row = &[
    (21.0, 20.0),
    (45.0, 34.0),
    (60.0, 60.0),
    (72.0, 160.0),
    (84.0, 800.0),
    (92.0, 2000.0),
    (108.0, 7000.0),
];
/// Where the hammer strikes, as a part of the string.
const SPOT: &Row = &[(21.0, 0.122), (60.0, 0.121), (76.0, 0.108), (90.0, 0.085), (108.0, 0.06)];
/// Seconds until the first partial has fallen by 60 dB: while the strings of a key push the bridge together, and
/// when they push against each other.
const EARLY_FALL: &Row = &[(21.0, 11.3), (33.0, 9.3), (45.0, 6.3), (60.0, 3.85), (84.0, 1.12), (108.0, 0.23)];
const LATE_FALL: &Row = &[(21.0, 20.0), (33.0, 17.3), (60.0, 11.3), (84.0, 3.65), (96.0, 1.6), (108.0, 0.6)];
/// What friction in the wire takes away, for each hertz squared.
const RUB: &Row = &[(21.0, 1.5e-6), (45.0, 9e-7), (60.0, 6e-7), (108.0, 3.5e-7)];
/// Seconds until the damper has silenced a tone by 60 dB.
const DAMP: &Row = &[(21.0, 0.55), (60.0, 0.24), (90.0, 0.14)];
/// How loud the keys are meant to be. The treble of a felt piano is shy.
const WISH: &Row =
    &[(21.0, 1.7), (42.0, 1.41), (60.0, 1.05), (72.0, 0.9), (84.0, 0.475), (96.0, 0.225), (108.0, 0.12)];

/// Reads a row at a key.
fn along(row: &Row, key: f32) -> f64 {
    let i = row.iter().rposition(|p| p.0 <= key).unwrap_or(0).min(row.len() - 2);
    let (a, b) = (row[i], row[i + 1]);
    f64::from(a.1 * (b.1 / a.1).powf(((key - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)))
}

/// A complex number, for working out how strings and wood swing.
#[derive(Clone, Copy)]
struct C(f64, f64);
impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C(self.0 + o.0, self.1 + o.1)
    }
}
impl Sub for C {
    type Output = C;
    fn sub(self, o: C) -> C {
        C(self.0 - o.0, self.1 - o.1)
    }
}
impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}
impl Div for C {
    type Output = C;
    fn div(self, o: C) -> C {
        let q = o.0 * o.0 + o.1 * o.1;
        C((self.0 * o.0 + self.1 * o.1) / q, (self.1 * o.0 - self.0 * o.1) / q)
    }
}
impl C {
    fn times(self, by: f64) -> C {
        C(self.0 * by, self.1 * by)
    }
    fn size(self) -> f64 {
        self.0.hypot(self.1)
    }
    fn turned(angle: f64) -> C {
        C(angle.cos(), angle.sin())
    }
}

/// Eight swings side by side. Each is a hand that turns and shrinks a little with every sample.
#[derive(Clone)]
struct Eight {
    re: [f32; LANES],
    im: [f32; LANES],
    cos: [f32; LANES],
    sin: [f32; LANES],
}
impl Eight {
    const NONE: Self = Self { re: [0.0; LANES], im: [0.0; LANES], cos: [0.0; LANES], sin: [0.0; LANES] };

    /// Swing `i` falls and turns by this much in a second.
    fn set(&mut self, i: usize, swing: C, rate: f64) {
        let step = C::turned(swing.1 / rate).times((swing.0 / rate).exp());
        (self.cos[i], self.sin[i]) = (step.0 as f32, step.1 as f32);
    }
    /// Where the hands are after one more sample, before anything pushes them.
    #[inline]
    fn next(&self, i: usize, re: f32, im: f32) -> (f32, f32) {
        (re * self.cos[i] - im * self.sin[i], re * self.sin[i] + im * self.cos[i])
    }
    fn most(&self) -> f32 {
        self.re.iter().chain(&self.im).fold(0.0, |m, v| m.max(v.abs()))
    }
    fn hush(&mut self) {
        (self.re, self.im) = ([0.0; LANES], [0.0; LANES]);
    }
}

/// Eight swings of the strings of a key. What they push the bridge with is `re`.
#[derive(Clone)]
struct Pack {
    hands: Eight,
    /// How the blow that is going on moves them, and how one would where the string gives way most.
    push: [[f32; LANES]; 2],
    any: [[f32; LANES]; 2],
    /// What the damper takes away with each sample.
    damp: [f32; LANES],
    partial: [usize; LANES],
    awake: bool,
}
impl Pack {
    const NONE: Self = Self {
        hands: Eight::NONE,
        push: [[0.0; LANES]; 2],
        any: [[0.0; LANES]; 2],
        damp: [0.0; LANES],
        partial: [0; LANES],
        awake: false,
    };

    /// Swings on for a block. `push` is the force of the hammer while it is near, `grip` how hard the damper presses.
    fn ring(&mut self, push: Option<&[f32; BLOCK]>, grip: f32, out: &mut [[f32; LANES]; BLOCK]) {
        let (mut hands, mut re, mut im) = (self.hands.clone(), self.hands.re, self.hands.im);
        if grip > 0.0 {
            for i in 0..LANES {
                let keep = 1.0 - grip * self.damp[i];
                hands.cos[i] *= keep;
                hands.sin[i] *= keep;
            }
        }
        if let Some(push) = push {
            for (out, f) in out.iter_mut().zip(push) {
                for i in 0..LANES {
                    let (x, y) = hands.next(i, re[i], im[i]);
                    re[i] = x + self.push[0][i] * f;
                    im[i] = y + self.push[1][i] * f;
                    out[i] += re[i];
                }
            }
        } else {
            for out in out.iter_mut() {
                for i in 0..LANES {
                    (re[i], im[i]) = hands.next(i, re[i], im[i]);
                    out[i] += re[i];
                }
            }
        }
        (self.hands.re, self.hands.im) = (re, im);
        if push.is_none() && self.hands.most() < GONE {
            self.hands.hush();
            self.awake = false;
        }
    }
}

/// One key with its hammer, its strings and its damper.
struct Key {
    hz: f32,
    /// How fast each partial turns, in radians a second.
    partials: Vec<f32>,
    packs: Vec<Pack>,
    /// Kilograms of the strings and of the hammer, and the stiffness of the felt.
    mass: f32,
    hammer: f32,
    felt: f32,
    /// Where the hammer strikes and how broad its nose is, as parts of the string.
    spot: f32,
    nose: f32,
    /// Between which places of the bridge it stands.
    zone: usize,
    lean: f32,
    /// Evens out what the wood does to it, so that all keys speak alike.
    even: f32,
    /// The highest keys have no dampers.
    damped: bool,
    /// Samples until the finger leaves, and how hard the damper presses now.
    held: i64,
    grip: f32,
    awake: bool,
}

impl Key {
    fn new(k: usize, body: &Body, rate: f64) -> Self {
        let key = (LOW + k) as f32;
        let place = stands(k);
        // No two keys are alike, and every key is always like itself.
        let own = |n: usize| f64::from(Noise::fixed((k * 4096 + n) as u32) * 2.0 - 1.0);
        // Octaves a little wide, as a tuner makes them by ear, and not tuned yesterday.
        let far = f64::from(key - 69.0);
        let cents = far.powi(3) * if far < 0.0 { 1.1e-4 } else { 3.5e-4 } + 1.1 * own(0);
        let hz = 440.0 * ((far + cents / 100.0) / 12.0).exp2();
        let stiff = f64::from((-0.0847 * key - 5.7).exp() + (0.0926 * key - 13.45).exp());
        // How firmly each swing holds the bridge, and its share of the blow. A key with fewer than three strings has
        // instead those swings that go along the board and hardly move it.
        let (strings, hold, share) = match k {
            0..8 => (1.0, [1.0, 0.33, 0.2], [1.0, 0.3, 0.2]),
            8..26 => (2.0, [1.0, 1.0, 0.25], [0.5, 0.5, 0.12]),
            _ => (3.0, [1.0; 3], [1.0 / 3.0; 3]),
        };
        let off: [f64; 3] = from_fn(|i| {
            let any = f64::from(Noise::fixed((k * 97 + i * 31 + 7) as u32)) * 0.7 - 0.35;
            0.8 * ([-0.75, 0.05, 0.8][i] + any)
        });
        let life = 1.0 + 0.15 * own(1);
        let late = 6.91 / along(LATE_FALL, key) / life;
        let early = (6.91 / along(EARLY_FALL, key) / life - late).max(0.02) / strings;
        let (rub, damp) = (along(RUB, key), 6.91 / along(DAMP, key));
        let (mut partials, mut gets) = (vec![], vec![]);
        let mut swings: Vec<(f64, C, C, f64, usize)> = vec![];
        for n in 1..=PARTIALS {
            let (m, own) = (n as f64, |i: usize| own(n * 16 + i));
            let f = m * hz * (1.0 + stiff * m * m).sqrt() * (1.0 + 1.5e-4 * own(0));
            if f > (0.42 * rate).min(7500.0) {
                break;
            }
            let turn = TAU * f;
            let (mend, get) = body.voiced(place, turn);
            partials.push(turn as f32);
            let loss = (late + rub * f * f) * (1.0 + 0.25 * own(1));
            let give = body.gives(place, turn);
            let lean = C(give.0.clamp(0.1, 3.0).sqrt(), give.1.clamp(-1.0, 1.0))
                .times(early / (1.0 + (f / 3000.0).powi(2)));
            // Each string is a little off, and each partial in its own way.
            let alone = from_fn(|i| C(-loss, APART * turn * 5.78e-4 * (off[i] + 0.35 * own(2 + i))));
            let hit = from_fn(|i| share[i] * (1.0 + 0.16 * own(5 + i)));
            let sign = if n % 2 == 0 { 1.0 } else { -1.0 };
            let size = 4.0 * hz * sign * mend * 10f64.powf(0.075 * own(9)) / rate;
            let damp = damp * (0.35 + 1.4 * (m * PI * 0.13).sin().powi(2)) / rate;
            let all = leaning(alone, hold, hit, lean);
            gets.push(get * lasting(&all));
            for (swing, part) in all {
                let any = C(0.0, -size) * part;
                let lives = (100.0 + 20.0 * (any.size() * rate).log10() - 12.0 * m.log2()) / -swing.0;
                swings.push((lives, C(swing.0, swing.1 + turn), any, damp, n));
            }
        }
        // Those that live long stand together, so that whole packs fall asleep early.
        swings.sort_by(|a, b| b.0.total_cmp(&a.0));
        let packs = swings.chunks(LANES).map(|c| {
            let mut p = Pack::NONE;
            for (i, (_, swing, any, damp, n)) in c.iter().enumerate() {
                p.hands.set(i, *swing, rate);
                (p.any[0][i], p.any[1][i]) = (any.0 as f32, any.1 as f32);
                (p.damp[i], p.partial[i]) = (*damp as f32, *n);
            }
            p
        });
        let mut new = Self {
            hz: hz as f32,
            packs: packs.collect(),
            partials,
            mass: along(STRINGS, key) as f32 * 1e-3,
            hammer: along(HAMMER, key) as f32 * 1e-3,
            felt: (along(FELT, key) * 10f64.powf(0.08 * own(2)) * 1e3f64.powf(2.4)) as f32,
            spot: (along(SPOT, key) * (1.0 + 0.03 * own(3))) as f32,
            nose: (0.009 / (0.62 * (262.0 / hz).powf(0.85))) as f32,
            zone: place.0,
            lean: place.1,
            even: 1.0,
            damped: key < 90.0,
            held: 0,
            grip: 0.0,
            awake: false,
        };
        new.even = (along(WISH, key) / new.loudness(&gets, rate as f32)).powf(0.85) as f32;
        new
    }

    /// How loud a soft blow would be if the microphones got this much of each partial.
    fn loudness(&self, gets: &[f64], rate: f32) -> f64 {
        let force = self.blow(0.9, 1.0, self.spot, rate);
        let one = |(i, (&turn, get)): (usize, (&f32, &f64))| {
            let (mut c, mut s) = (0.0, 0.0);
            for (t, f) in force.iter().enumerate() {
                let at = turn * t as f32 / rate;
                c += f * at.cos();
                s += f * at.sin();
            }
            let hz = f64::from(turn) / TAU;
            // Ears hear little of the deepest tones, and high ones well.
            let ear = 1.0 / (1.0 + (90.0 / hz).powi(2)) * (1.0 + 0.5 / (1.0 + (1500.0 / hz).powi(2)));
            (get * ear * f64::from(4.0 * self.hz * self.comb(i + 1, self.spot) * c.hypot(s) / rate)).powi(2)
        };
        self.partials.iter().zip(gets).enumerate().map(one).sum::<f64>().sqrt()
    }

    /// How a blow at `spot` moves the partial `n`: not at all where that partial stands still.
    fn comb(&self, n: usize, spot: f32) -> f32 {
        let n = n as f32 * std::f32::consts::PI;
        let broad = n * self.nose * 0.5;
        (n * spot).sin() * broad.sin() / broad
    }

    /// The hammer flies at the strings with `speed` (metres a second). Gives the force on them, sample by sample.
    /// They swing away and come back under it, so a deep key gets another blow than a high one, and a loud one is
    /// not only louder but brighter.
    fn blow(&self, speed: f32, soft: f32, spot: f32, rate: f32) -> Vec<f32> {
        const FINE: f32 = 1.0 / 96_000.0;
        let n = self.partials.len();
        let shape: Vec<f32> = (1..=n).map(|n| self.comb(n, spot)).collect();
        let deep: Vec<f32> = shape.iter().zip(&self.partials).map(|(s, w)| s / w).collect();
        let turn: Vec<(f32, f32)> = self.partials.iter().map(|w| (w * FINE).sin_cos()).collect();
        let (mut re, mut im) = (vec![0f32; n], vec![0f32; n]);
        let (mut way, mut fly, mut free) = (0.0, speed, 0);
        let mut force = vec![];
        while force.len() < 1900 && free < 60 {
            let (mut at, mut moves) = (0.0, 0.0);
            for i in 0..n {
                at += deep[i] * im[i];
                moves += shape[i] * re[i];
            }
            // Felt gives back less than it took.
            let press: f32 = way - at;
            let f = press.max(0.0).powf(2.4) * self.felt / soft * (1.0 + 0.7 * (fly - moves)).max(0.0);
            fly -= f / self.hammer * FINE;
            way += fly * FINE;
            let kick = 2.0 / self.mass * f * FINE;
            for i in 0..n {
                let (sin, cos) = turn[i];
                (re[i], im[i]) = (re[i] * cos - im[i] * sin + shape[i] * kick, re[i] * sin + im[i] * cos);
            }
            free = if f > 0.0 { 0 } else { free + 1 };
            force.push(f);
        }
        let step = 1.0 / (FINE * rate);
        let read = |i: usize| {
            let at = i as f32 * step;
            let next = force.get(at as usize + 1).unwrap_or(&0.0);
            force[at as usize] + (next - force[at as usize]) * at.fract()
        };
        (0..(force.len() as f32 / step) as usize).map(read).collect()
    }

    /// Makes the strings ready for a blow at `spot`.
    fn aim(&mut self, spot: f32) {
        let combs: Vec<f32> = (1..=self.partials.len()).map(|n| self.comb(n, spot) * self.even).collect();
        for p in &mut self.packs {
            for i in 0..LANES {
                // The last pack may not be full.
                let c = combs[p.partial[i].max(1) - 1];
                (p.push[0][i], p.push[1][i]) = (p.any[0][i] * c, p.any[1][i] * c);
            }
            p.awake = true;
        }
        self.awake = true;
    }
}

/// Where a key stands on the bridge: after which of the places where strings push, and how far on the way to the next.
fn stands(k: usize) -> (usize, f32) {
    let at = (k * (ZONES - 1)) as f32 / (KEYS - 1) as f32;
    let zone = (at as usize).min(ZONES - 2);
    (zone, at - zone as f32)
}

/// Three swings that would each go `alone` hang on one bridge, which gives way to the sum of them (`lean`). Gives the
/// swings that come of it, and how strongly the bridge feels each after a blow that hits them with `hit`.
fn leaning(alone: [C; 3], hold: [f64; 3], hit: [f64; 3], lean: C) -> [(C, C); 3] {
    let others = |x: C, i: usize| (x - alone[(i + 1) % 3]) * (x - alone[(i + 2) % 3]);
    let sum = |x: C, by: [f64; 3]| (0..3).fold(C(0.0, 0.0), |s, i| s + others(x, i).times(by[i]));
    // The three roots of one equation, all sought at once, each pushed away from the others.
    let far = lean.size() + 0.3;
    let mut root = [
        alone[0] + C(-2.0, 0.1).times(far),
        alone[1] + C(-0.3, 0.6).times(far),
        alone[2] + C(-0.1, -0.7).times(far),
    ];
    let apart = |root: &[C; 3], i: usize| (root[i] - root[(i + 1) % 3]) * (root[i] - root[(i + 2) % 3]);
    for _ in 0..60 {
        for i in 0..3 {
            let x = root[i];
            let left = (x - alone[0]) * others(x, 0) + lean * sum(x, hold.map(|h| h * h));
            root[i] = x - left / apart(&root, i);
        }
    }
    from_fn(|i| (root[i], sum(root[i], from_fn(|j| hold[j] * hit[j])) / apart(&root, i)))
}

/// How strong these swings are together in the first second and a half: a tone that lingers is louder than one that is
/// gone at once.
fn lasting(swings: &[(C, C); 3]) -> f64 {
    const LONG: f64 = 1.5;
    let pair = |(a, b): (&(C, C), &(C, C))| {
        let beat = a.0 + C(b.0.0, -b.0.1);
        let sum = (C::turned(beat.1 * LONG).times((beat.0 * LONG).exp()) - C(1.0, 0.0)) / beat;
        (a.1 * C(b.1.0, -b.1.1) * sum).0 / LONG
    };
    swings.iter().flat_map(|a| swings.iter().map(move |b| (a, b))).map(pair).sum::<f64>().max(0.0).sqrt()
}

/// One resonance of the soundboard: how it swings, its shape along the bridge, how each microphone hears it.
struct Mode {
    swing: C,
    waves: f32,
    start: f32,
    at: f32,
    broad: f32,
    ears: [C; 2],
}
impl Mode {
    /// How much the bridge moves with it at one of the places where strings push.
    fn shape(&self, zone: usize) -> f64 {
        let place = zone as f32 / (ZONES - 1) as f32;
        let local = (-((place - self.at) / self.broad).powi(2)).exp();
        f64::from(1.6 * local * (std::f32::consts::PI * (self.waves * place + self.start)).cos())
    }
    /// And how much it moves under a key, which stands between two of them.
    fn moves(&self, (zone, lean): (usize, f32)) -> f64 {
        self.shape(zone) * f64::from(1.0 - lean) + self.shape(zone + 1) * f64::from(lean)
    }
}

/// Eight of them at work.
struct Wood {
    hands: Eight,
    /// How a push at each place of the bridge moves them.
    from: [[f32; LANES]; ZONES],
    /// What each microphone takes of both parts of a hand.
    ears: [[[f32; LANES]; 2]; 2],
}

/// The strength of the board's sound over frequency: little below its lowest resonance, warm, and falling above.
fn colour(hz: f64) -> f64 {
    let low = (hz / 85.0).powi(2);
    let warm = 1.0 + 0.15 * (-((hz / 230.0).ln() / 0.7).powi(2)).exp();
    let high = 10f64.powf(-0.07 * (hz / 900.0).max(1.0).log2()) / (1.0 + (hz / 4200.0).powi(4)).sqrt();
    low / (1.0 + low) * warm * high
}

/// Resonances of the board for each hertz: many low ones, and further up those that still stand apart.
fn dense(hz: f64) -> f64 {
    0.05 / (1.0 + (hz / 1400.0).powf(1.3))
}

/// The wood of the piano and the two microphones above it.
struct Body {
    modes: Vec<Mode>,
    woods: Vec<Wood>,
    /// Between the great resonances sound also spreads through board and case: every pitch as strong as it came, but
    /// smeared over some hundredths of a second, for each microphone in its own way. A chain of five echoes that
    /// lose nothing does that.
    lines: [[Vec<f32>; 5]; 2],
    long: [[usize; 5]; 2],
    at: usize,
    soft: [f32; 2],
    slow: [f32; 2],
    rate: f64,
}
impl Body {
    /// The share of each echo that goes straight on, and the edges of what this way lets through, in hertz.
    const GIVE: f32 = 0.55;
    const SOFT: f64 = 3500.0;
    const SLOW: f64 = 60.0;

    fn new(tree: u32, mics: &[u8], rate: f64) -> Self {
        let mut dice = Noise(tree.wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..8 {
            dice.draw();
        }
        // They keep some distance from each other, as those of a real plate do.
        let mut all = vec![];
        let mut f = 58.0;
        while f < (0.42 * rate).min(7400.0) {
            all.push((f, (1.0 + 0.5 * (f64::from(dice.draw()) + 1.0) * (f / 50.0).sqrt()).min(3.0)));
            f += (1.0 + 0.45 * f64::from(dice.draw())) / dense(f);
        }
        let mut mode = |(n, &(f, waves)): (usize, &(f64, f64))| {
            let broad = (0.3 + 0.9 * f / (f + 400.0)) / dense(f) / 0.9;
            let loss = PI * broad * (1.0 + 0.2 * f64::from(dice.draw()));
            // High ones live in one part of the board only.
            let local = (f / 700.0).min(1.0) as f32;
            let at = 0.5 + 0.5 * dice.draw() * local;
            // Low ones reach both microphones alike, high ones each in its own way.
            let own = OWN * (f * f / (f * f + 550.0 * 550.0)).sqrt();
            let size = colour(f) * (8.0 * loss / dense(f)).sqrt();
            let hand = |long: f32, turn: f32| {
                C::turned(PI * f64::from(turn)).times((1.0 + 0.3 * f64::from(long)) * size)
            };
            let mut any = || hand(dice.draw(), dice.draw());
            let (whole, some) = (any(), any() + any());
            // What both microphones share, and by how much they differ: some of it is where the resonance is at home.
            let middle = whole.times((1.0 - own * own).sqrt()) + some.times(own / 2.0);
            let way = 40 * n + 2 * usize::from(mics.get(n).map_or(0, |way| way - b'0'));
            let steady = |i: usize| Noise::fixed((9000 + way + i) as u32) * 2.0 - 1.0;
            let side =
                middle.times(f64::from((at - 0.5) * 0.9)) + hand(steady(0), steady(1)).times(own * WIDE);
            Mode {
                swing: C(-loss, TAU * f),
                waves: waves as f32,
                start: dice.draw(),
                at,
                broad: 0.9 - 0.45 * local,
                ears: [middle - side, middle + side],
            }
        };
        let modes: Vec<Mode> = all.iter().enumerate().map(&mut mode).collect();
        let wood = |c: &[Mode]| {
            let mut w =
                Wood { hands: Eight::NONE, from: [[0.0; LANES]; ZONES], ears: [[[0.0; LANES]; 2]; 2] };
            for (i, m) in c.iter().enumerate() {
                w.hands.set(i, m.swing, rate);
                for (z, from) in w.from.iter_mut().enumerate() {
                    from[i] = (m.shape(z) / rate) as f32;
                }
                for (ear, m) in w.ears.iter_mut().zip(m.ears) {
                    (ear[0][i], ear[1][i]) = (m.0 as f32, -m.1 as f32);
                }
            }
            w
        };
        let long = [[0.53, 1.13, 1.97, 3.11, 4.73], [0.61, 1.31, 1.79, 3.37, 4.27]];
        Self {
            woods: modes.chunks(LANES).map(wood).collect(),
            modes,
            lines: from_fn(|_| from_fn(|_| vec![0.0; 256])),
            long: long.map(|w: [f64; 5]| w.map(|ms| (ms * 1e-3 * rate) as usize)),
            at: 0,
            soft: [0.0; 2],
            slow: [0.0; 2],
            rate,
        }
    }

    /// How the bridge gives way at a place: the real part takes sound out of the strings, 1 in the mean.
    fn gives(&self, place: (usize, f32), turn: f64) -> C {
        self.modes.iter().fold(C(0.0, 0.0), |sum, m| {
            let much = m.moves(place).powi(2) * 2.0 / dense(m.swing.1 / TAU);
            sum + C(much, 0.0) / C(-m.swing.0, turn - m.swing.1)
        })
    }

    /// What the two microphones hear of a steady push at a place of the bridge.
    fn ears(&self, place: (usize, f32), turn: f64) -> [C; 2] {
        let (one, side) = (C(1.0, 0.0), C(0.0, turn));
        let back = |n: usize| C::turned(-turn * n as f64 / self.rate);
        let pole = |hz: f64| {
            let k = 1.0 - (-TAU * hz / self.rate).exp();
            C(k, 0.0) / (one - back(1).times(1.0 - k))
        };
        let give = C(Self::GIVE.into(), 0.0);
        let near = pole(Self::SOFT) * (one - pole(Self::SLOW));
        from_fn(|i| {
            let along = f64::from(place.0 as f32 + place.1) / (ZONES - 1) as f64;
            let lean = 0.55 * (along - 0.5) * if i == 0 { -1.0 } else { 1.0 };
            let start = near.times(NEAR * (1.0 + lean));
            let spread =
                self.long[i].iter().fold(start, |x, &n| x * (give + back(n)) / (one + give * back(n)));
            self.modes.iter().fold(spread, |sum, m| {
                let (w, e) = (C(0.5 * m.moves(place), 0.0), m.ears[i]);
                sum + e * w / (side - m.swing) + C(e.0, -e.1) * w / (side - C(m.swing.0, -m.swing.1))
            })
        })
    }

    /// Who sets the piano up mends most (in dB) of what the wood does too much or too little to a partial. Gives how
    /// much louder it has to be made, and what the microphones get then.
    fn voiced(&self, place: (usize, f32), turn: f64) -> (f64, f64) {
        let told = self.ears(place, turn).map(|ear| ear.size().powi(2) / 2.0).iter().sum::<f64>().sqrt();
        let mend = (colour(turn / TAU).hypot(NEAR) / told).clamp(0.1, 8.0).powf(MEND);
        (mend, told * mend)
    }

    /// The pushes on every place of the bridge become sound.
    fn play(&mut self, bus: &[[f32; BLOCK]; ZONES], out: &mut Block) {
        for w in &mut self.woods {
            let (mut re, mut im) = (w.hands.re, w.hands.im);
            for (t, out) in out.iter_mut().enumerate() {
                let mut push = [0f32; LANES];
                for (from, bus) in w.from.iter().zip(bus) {
                    for i in 0..LANES {
                        push[i] += from[i] * bus[t];
                    }
                }
                let mut ears = [[0f32; LANES]; 2];
                for i in 0..LANES {
                    let (x, y) = w.hands.next(i, re[i], im[i]);
                    (re[i], im[i]) = (x + push[i], y);
                    ears[0][i] = re[i] * w.ears[0][0][i] + y * w.ears[0][1][i];
                    ears[1][i] = re[i] * w.ears[1][0][i] + y * w.ears[1][1][i];
                }
                out[0] += ears[0].iter().sum::<f32>() * LOUD;
                out[1] += ears[1].iter().sum::<f32>() * LOUD;
            }
            (w.hands.re, w.hands.im) = (re, im);
        }
        let pole = |hz: f64| (1.0 - (-TAU * hz / self.rate).exp()) as f32;
        let (soft, slow, much) = (pole(Self::SOFT), pole(Self::SLOW), NEAR as f32 * LOUD);
        for (t, out) in out.iter_mut().enumerate() {
            let mut near = [0f32; 2];
            for (z, bus) in bus.iter().enumerate() {
                let lean = 0.55 * (z as f32 / (ZONES - 1) as f32 - 0.5);
                near[0] += bus[t] * (1.0 - lean);
                near[1] += bus[t] * (1.0 + lean);
            }
            for i in 0..2 {
                self.soft[i] += (near[i] - self.soft[i]) * soft;
                self.slow[i] += (self.soft[i] - self.slow[i]) * slow;
                let mut x = self.soft[i] - self.slow[i];
                for (line, long) in self.lines[i].iter_mut().zip(self.long[i]) {
                    let old = line[(self.at + 256 - long) % 256];
                    line[self.at] = x - Self::GIVE * old;
                    x = Self::GIVE * line[self.at] + old;
                }
                out[i] += x * much;
            }
            self.at = (self.at + 1) % 256;
        }
    }

    /// Is it silent? Then it forgets the last rest of what it heard.
    fn rest(&mut self) -> bool {
        let still = self.woods.iter().all(|w| w.hands.most() < 1e-7);
        if still {
            self.woods.iter_mut().for_each(|w| w.hands.hush());
            self.lines.iter_mut().flatten().for_each(|l| l.fill(0.0));
            (self.soft, self.slow) = ([0.0; 2], [0.0; 2]);
        }
        still
    }
}

/// Eight partials of strings that nobody plays, but that may swing along.
struct Echo {
    hands: Eight,
    /// How well they hear the bridge.
    ear: [f32; LANES],
    /// The key they belong to. None for the short strings at the top, which are always free.
    key: Option<usize>,
    zone: usize,
}

/// All of them.
struct Halo {
    echoes: Vec<Echo>,
}
impl Halo {
    fn new(keys: &[Key], body: &Body, rate: f64) -> Self {
        let swing = |k: usize, turn: f64, much: f64| {
            let (key, hz) = ((LOW + k) as f32, turn / TAU);
            let late = 6.91 / along(LATE_FALL, key);
            let early = 6.91 / along(EARLY_FALL, key) - late;
            let give = body.gives(stands(k), turn).0.clamp(0.1, 3.0).sqrt();
            let loss = late + 0.25 * early + along(RUB, key) * hz * hz;
            (C(-loss, turn), (2.0 * early * give * much / rate) as f32)
        };
        let echo = |key: Option<usize>, zone: usize, all: &[(C, f32)]| {
            let mut e = Echo { hands: Eight::NONE, ear: [0.0; LANES], key, zone };
            for (i, (swing, ear)) in all.iter().enumerate() {
                e.hands.set(i, *swing, rate);
                e.ear[i] = *ear;
            }
            e
        };
        let turns = |k: usize, most: f32| {
            keys[k].partials.iter().map(|&t| f64::from(t)).take_while(move |t| *t < TAU * f64::from(most))
        };
        let mut echoes: Vec<Echo> = (7..55)
            .map(|k| {
                let all: Vec<_> = turns(k, 2600.0).take(LANES).map(|t| swing(k, t, HALO)).collect();
                echo(Some(k), keys[k].zone, &all)
            })
            .collect();
        let top: Vec<_> =
            (90 - LOW..KEYS).flat_map(|k| turns(k, 6500.0).take(2).map(move |t| (k, t))).collect();
        let top: Vec<_> = top.into_iter().map(|(k, t)| swing(k, t, TOP)).collect();
        echoes.extend(top.chunks(LANES).map(|c| echo(None, ZONES - 2, c)));
        Self { echoes }
    }

    /// `heard` is what moves the bridge, `free` how far the pedal lifts the dampers.
    fn play(&mut self, heard: &[f32; BLOCK], free: f32, keys: &[Key], bus: &mut [[f32; BLOCK]; ZONES]) {
        for e in &mut self.echoes {
            let (open, keep) = match e.key {
                Some(k) => (if keys[k].awake { 0.0 } else { free }, 1.0 - (1.0 - free) * 0.0009),
                None => (1.0, 1.0),
            };
            if open < 0.01 && e.hands.most() < GONE {
                e.hands.hush();
                continue;
            }
            let (mut hands, mut re, mut im, ear) =
                (e.hands.clone(), e.hands.re, e.hands.im, e.ear.map(|v| v * open));
            for i in 0..LANES {
                hands.cos[i] *= keep;
                hands.sin[i] *= keep;
            }
            for (out, h) in bus[e.zone].iter_mut().zip(heard) {
                for i in 0..LANES {
                    (re[i], im[i]) = hands.next(i, re[i], im[i]);
                    re[i] -= ear[i] * h;
                }
                *out += re.iter().sum::<f32>();
            }
            (e.hands.re, e.hands.im) = (re, im);
        }
    }

    fn rest(&mut self) -> bool {
        let still = self.echoes.iter().all(|e| e.hands.most() < GONE);
        if still {
            self.echoes.iter_mut().for_each(|e| e.hands.hush());
        }
        still
    }
}

/// A push or a brush on the wood: finger, felt, key bed, damper, pedal.
struct Knock {
    wait: usize,
    age: usize,
    long: usize,
    /// Newtons of the push, and of the noise in it.
    push: f32,
    hiss: f32,
    soft: f32,
    low: [f32; 3],
    zone: usize,
    lean: f32,
}

/// A hammer on its way to the strings and through them.
struct Blow {
    key: usize,
    wait: usize,
    at: usize,
    force: Vec<f32>,
}

/// The felt piano.
pub struct Piano {
    rate: f32,
    keys: Vec<Key>,
    body: Body,
    halo: Halo,
    blows: Vec<Blow>,
    knocks: Vec<Knock>,
    dice: Noise,
    /// How far the dampers are lifted, where the foot wants them, and the steps of the foot still to come.
    pedal: f32,
    foot: f32,
    steps: Vec<(usize, f32)>,
    quiet: bool,
}

impl Piano {
    pub fn new(rate: f32) -> Self {
        let body = Body::new(TREE, MICS, rate.into());
        let keys: Vec<Key> = (0..KEYS).map(|k| Key::new(k, &body, rate.into())).collect();
        Self {
            rate,
            halo: Halo::new(&keys, &body, rate.into()),
            keys,
            body,
            blows: vec![],
            knocks: vec![],
            dice: Noise(0x2f6e_2b1d),
            pedal: 0.0,
            foot: 0.0,
            steps: vec![],
            quiet: true,
        }
    }

    fn samples(&self, secs: f32) -> usize {
        (secs.max(0.0) * self.rate) as usize
    }

    /// Something soft knocks at the wood near a key for `secs`, with a push and with noise below `hz`.
    fn knock(&mut self, key: usize, wait: usize, secs: f32, push: f32, hiss: f32, hz: f32) {
        self.knocks.push(Knock {
            wait,
            age: 0,
            long: self.samples(secs),
            push: push * ACTION,
            hiss: hiss * ACTION * (self.rate / 48_000.0).sqrt(),
            soft: 1.0 - (-std::f32::consts::TAU * hz / self.rate).exp(),
            low: [0.0; 3],
            zone: self.keys[key].zone,
            lean: self.keys[key].lean,
        });
    }

    /// The small parts of the old action tick: some quiet clicks within `secs`, never the same twice.
    fn rattle(&mut self, key: usize, wait: usize, secs: f32, count: usize, push: f32) {
        for _ in 0..count {
            let mut any = || self.dice.draw() * 0.5 + 0.5;
            let (at, long, hard) = (any() * secs, 0.0007 + 0.0011 * any(), any() * any() * push);
            self.knock(key, wait + self.samples(at), long, hard, 0.0, 1000.0);
        }
    }

    /// All that is heard of key and hammer beside the tone. The finger comes first, then the damper leaves the
    /// strings, the hammer is let go, strikes, the key lands on its bed (later for soft notes), and the hammer is caught.
    fn action(&mut self, k: usize, wait: usize, touch: f32, hard: f32, fresh: bool) {
        let mut odd = |size: f32| 1.0 + size * self.dice.draw();
        let (o, p, q) = (odd(0.4), odd(0.4), odd(0.3));
        let at = |secs: f32| wait + self.samples(EARLY + secs);
        let (finger, damper, away, strike) = (at(-EARLY * o.min(1.0)), at(-0.024 * p), at(-0.004), at(0.0));
        let (bed, caught) = (at(0.022 * (1.0 - 0.7 * touch) * q), at(0.034 * o));
        let ticks = strike + self.samples(0.006);
        self.knock(k, finger, 0.0024, 0.16 * p, 0.0, 1000.0);
        self.knock(k, finger, 0.012, 0.0, 0.5, 900.0);
        if fresh && self.pedal < 0.5 {
            self.knock(k, damper, 0.024, 0.0, 0.9 * o, 900.0);
        }
        self.knock(k, away, 0.0009, 0.35 * o, 0.0, 1000.0);
        self.knock(k, strike, 0.0032, 1.3 * hard, 0.0, 1000.0);
        self.knock(k, strike, 0.030, 0.0, 3.5 * hard, 1700.0);
        self.knock(k, bed, 0.0075, 2.2 * hard * p, hard, 500.0);
        self.knock(k, caught, 0.0026, 0.5 * hard * q, 0.0, 1000.0);
        self.rattle(k, ticks, 0.07, 3, 0.9 * hard);
    }

    /// The key comes back: the damper lands on the strings, then the hammer on its rail.
    fn release(&mut self, k: usize) {
        self.knock(k, self.samples(0.02), 0.05, 0.07, 0.8, 700.0);
        self.rattle(k, self.samples(0.03), 0.09, 2, 0.2);
        let back = 0.075 + 0.02 * self.dice.draw();
        self.knock(k, self.samples(back), 0.006, 0.27, 0.18, 500.0);
    }

    /// The foot moves: all dampers leave the strings with a breath, or come down on them.
    fn step(&mut self, wait: usize, down: f32) {
        if down > 0.5 && self.foot <= 0.5 {
            self.knock(20, wait, 0.16, 0.0, 1.6, 260.0);
        } else if down <= 0.5 && self.foot > 0.5 {
            self.knock(30, wait, 0.07, 0.15, 1.4, 400.0);
        }
        self.foot = down;
    }

    /// The strings of all keys that sound push the bridge.
    fn strings(&mut self, bus: &mut [[f32; BLOCK]; ZONES]) {
        let mut push = [0f32; BLOCK];
        let ease = BLOCK as f32 / (0.03 * self.rate);
        for (k, key) in self.keys.iter_mut().enumerate().filter(|(_, k)| k.awake) {
            key.held -= BLOCK as i64;
            let wish = if key.held > 0 || !key.damped { 0.0 } else { (1.0 - self.pedal).powi(2) };
            key.grip += (wish - key.grip).clamp(-3.0 * ease, ease);
            let (mut hit, mut grip) = (false, key.grip);
            for b in self.blows.iter_mut().filter(|b| b.key == k) {
                if !hit {
                    push = [0.0; BLOCK];
                    hit = true;
                }
                if b.wait >= BLOCK {
                    b.wait -= BLOCK;
                    // A hammer that meets strings in motion takes half of that motion away.
                    if b.wait < 2 * BLOCK {
                        grip = 7.0;
                    }
                    continue;
                }
                let n = (BLOCK - b.wait).min(b.force.len() - b.at);
                for (p, f) in push[b.wait..].iter_mut().zip(&b.force[b.at..b.at + n]) {
                    *p += f;
                }
                b.at += n;
                b.wait = 0;
            }
            let mut sum = [[0f32; LANES]; BLOCK];
            key.awake = false;
            for p in key.packs.iter_mut().filter(|p| p.awake) {
                p.ring(hit.then_some(&push), grip, &mut sum);
                key.awake |= p.awake;
            }
            for (t, s) in sum.iter().enumerate() {
                let s: f32 = s.iter().sum();
                bus[key.zone][t] += s * (1.0 - key.lean);
                bus[key.zone + 1][t] += s * key.lean;
            }
        }
        self.blows.retain(|b| b.at < b.force.len());
    }

    /// And so does all that knocks.
    fn noises(&mut self, bus: &mut [[f32; BLOCK]; ZONES]) {
        let dice = &mut self.dice;
        self.knocks.retain_mut(|k| {
            for t in k.wait.min(BLOCK)..BLOCK {
                if k.age >= k.long {
                    return false;
                }
                let u = k.age as f32 / k.long as f32;
                k.age += 1;
                k.low[0] += (dice.draw() - k.low[0]) * k.soft;
                k.low[1] += (k.low[0] - k.low[1]) * k.soft;
                k.low[2] += (k.low[1] - k.low[2]) * k.soft * 0.2;
                let push = (std::f32::consts::PI * u).sin().powi(2) * k.push;
                let hiss = (u * 7.0).min(1.0) * (1.0 - u).powi(2) * k.hiss * (k.low[1] - k.low[2]) * 2.0;
                bus[k.zone][t] += (push + hiss) * (1.0 - k.lean);
                bus[k.zone + 1][t] += (push + hiss) * k.lean;
            }
            k.wait = k.wait.saturating_sub(BLOCK);
            true
        });
    }
}

impl Voice for Piano {
    fn note(&mut self, note: &Note, wait: usize) {
        let k = (note.key.round() as i32 - LOW as i32).clamp(0, KEYS as i32 - 1) as usize;
        // Nobody plays a note twice in the same way.
        let mut odd = |size: f32| 1.0 + size * self.dice.draw();
        let (speed, soft, off) = (odd(0.03), odd(0.1), odd(0.012));
        let speed = speed * 0.3 * 11f32.powf(note.touch.clamp(0.0, 1.2));
        let key = &mut self.keys[k];
        let spot = key.spot * off;
        let mut force = key.blow(speed, soft, spot, self.rate);
        let mut slip = 0.0;
        for f in &mut force {
            slip += (self.dice.draw() - slip) * 0.5;
            *f *= 1.0 + slip * ROUGH;
        }
        key.aim(spot);
        let fresh = key.held <= 0;
        let start = wait + (EARLY * self.rate) as usize;
        key.held = start as i64 + (note.secs * self.rate) as i64;
        self.blows.push(Blow { key: k, wait: start, at: 0, force });
        self.action(k, wait, note.touch.min(1.0), speed.powf(0.8), fresh);
        self.quiet = false;
    }

    fn pedal(&mut self, down: f32) {
        self.steps.push((self.samples(EARLY), down.clamp(0.0, 1.0)));
        self.quiet = false;
    }

    fn play(&mut self, out: &mut Block) {
        while self.steps.first().is_some_and(|s| s.0 < BLOCK) {
            let (wait, down) = self.steps.remove(0);
            self.step(wait, down);
        }
        self.steps.iter_mut().for_each(|s| s.0 -= BLOCK);
        self.pedal += (self.foot - self.pedal) * (1.0 - (-(BLOCK as f32) / (0.022 * self.rate)).exp());
        if self.quiet {
            return;
        }
        for k in 0..KEYS {
            let key = &self.keys[k];
            if key.awake && key.damped && (1..=BLOCK as i64).contains(&key.held) {
                self.release(k);
            }
        }
        let mut bus = [[0f32; BLOCK]; ZONES];
        self.strings(&mut bus);
        self.noises(&mut bus);
        let heard = from_fn(|t| bus.iter().map(|b| b[t]).sum());
        self.halo.play(&heard, self.pedal, &self.keys, &mut bus);
        self.body.play(&bus, out);
        if self.knocks.is_empty() && self.steps.is_empty() && !self.keys.iter().any(|k| k.awake) {
            self.quiet = self.halo.rest() && self.body.rest();
        }
    }

    fn still(&self) -> bool {
        self.quiet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays (second, key, touch, length) and gives the sound of `secs` seconds.
    fn heard(rate: f32, notes: &[(f32, f32, f32, f32)], secs: f32) -> (Piano, Vec<[f32; 2]>) {
        let mut piano = Piano::new(rate);
        let mut sound = vec![];
        while (sound.len() as f32) < secs * rate {
            for n in notes {
                let at = (n.0 * rate) as usize;
                if (sound.len()..sound.len() + BLOCK).contains(&at) {
                    piano.note(&Note::new(n.1, n.2, n.3), at - sound.len());
                }
            }
            let mut block = [[0.0; 2]; BLOCK];
            piano.play(&mut block);
            sound.extend(block);
        }
        (piano, sound)
    }
    fn loud(sound: &[[f32; 2]]) -> f32 {
        let power = sound.iter().flatten().map(|v| v * v).sum::<f32>() / sound.len() as f32;
        10.0 * power.log10()
    }

    #[test]
    fn a_tone_begins_late_rings_and_ends() {
        let (piano, sound) = heard(48_000.0, &[(0.0, 60.0, 0.5, 0.6)], 6.0);
        let part = |from: f32, to: f32| loud(&sound[(from * 48_000.0) as usize..(to * 48_000.0) as usize]);
        assert!(part(0.0, EARLY - 0.002) < part(EARLY, 0.3) - 18.0);
        assert!(part(0.4, 0.6) > part(0.05, 0.2) - 12.0);
        assert!(part(1.2, 1.4) < part(0.05, 0.2) - 45.0);
        assert!(piano.still());
    }

    #[test]
    fn it_plays_the_same_at_every_rate_and_every_time() {
        let notes = [(0.0, 43.0, 0.4, 1.0), (0.3, 66.0, 0.5, 1.0), (0.6, 81.0, 0.4, 1.0)];
        let (_, first) = heard(48_000.0, &notes, 1.5);
        assert_eq!(first, heard(48_000.0, &notes, 1.5).1);
        for rate in [32_000.0, 44_100.0] {
            assert!((loud(&heard(rate, &notes, 1.5).1) - loud(&first)).abs() < 1.0);
        }
    }

    #[test]
    fn neighbours_speak_alike_and_no_key_stands_against_itself() {
        let one = |key: u8| {
            let (_, sound) = heard(32_000.0, &[(0.0, key.into(), 0.4, 1.0)], 0.8);
            let sum = |f: fn(&[f32; 2]) -> f32| sound.iter().map(f).sum::<f32>();
            let (left, right) = (sum(|v| v[0] * v[0]), sum(|v| v[1] * v[1]));
            let (alike, side) = (sum(|v| v[0] * v[1]) / (left * right).sqrt(), 10.0 * (left / right).log10());
            assert!(alike > 0.35 && side.abs() < 7.0, "key {key}: alike {alike}, left {side} dB");
            loud(&sound)
        };
        let all: Vec<f32> = (36..91).map(one).collect();
        for three in all.windows(3) {
            let mean = three.iter().sum::<f32>() / 3.0;
            assert!(three.iter().all(|v| (v - mean).abs() < 4.0), "{three:?}");
        }
    }

    #[test]
    fn a_harder_touch_is_louder_and_nothing_is_wild() {
        for key in [24.0, 45.0, 60.0, 76.0, 100.0] {
            let mut last = -200.0;
            for touch in [0.1, 0.35, 0.6, 0.9, 1.2] {
                let (_, sound) = heard(44_100.0, &[(0.0, key, touch, 0.3)], 0.5);
                // As a page asks for it at most, and twice as strong for the hardest blow there is.
                let most = if touch < 1.0 { 0.7 } else { 1.4 };
                assert!(sound.iter().flatten().all(|v| v.abs() < most), "key {key} at {touch}");
                assert!(loud(&sound) > last + 2.0, "key {key} at {touch}");
                last = loud(&sound);
            }
        }
    }

    #[test]
    fn it_is_in_tune() {
        for (key, rate) in [(45.0, 48_000.0), (57.0, 44_100.0), (69.0, 48_000.0), (81.0, 44_100.0)] {
            let (_, sound) = heard(rate, &[(0.0, key, 0.5, 2.0)], 1.0);
            let turn = std::f32::consts::TAU * Note::new(key, 0.5, 1.0).hz() / rate;
            // How the first partial stands against an exact tone at two moments.
            let stands = |from: f32| {
                let (mut re, mut im) = (0.0, 0.0);
                let long = 0.2 * rate;
                for i in 0..long as usize {
                    let at = i + (from * rate) as usize;
                    let (sin, cos) = (turn * at as f32 % std::f32::consts::TAU).sin_cos();
                    let v = sound[at][0] * (std::f32::consts::PI * i as f32 / long).sin();
                    (re, im) = (re + v * cos, im - v * sin);
                }
                im.atan2(re)
            };
            let far = (stands(0.35) - stands(0.2)) / std::f32::consts::TAU;
            let cents = 1200.0 * (far - far.round()) / 0.15 / Note::new(key, 0.5, 1.0).hz()
                * std::f32::consts::LOG2_E;
            assert!(cents.abs() < 6.0, "key {key} is {cents} cents off");
        }
    }
}
