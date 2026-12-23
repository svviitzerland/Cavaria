//! Strings with mutes, bowed softly over the fingerboard: violins, violas, cellos and basses, a few of each.
//!
//! Every player is a string of their own, worked out step by step: two waves run from the bow to the bridge and to the
//! finger and back, and the hair holds the string and lets it slip once in every turn. That is why it sounds like a bow and
//! not like an organ. Every player has an own ear, an own vibrato and an own bow. Two players share a stand and the wood of
//! their instruments, a set of fixed resonances. The crowd makes the warmth. The vibrato, running up and down the hills of
//! the wood, makes it live.

use super::band::{BLOCK, Block, Noise, Note, Voice, gain};
use std::f32::consts::{PI, TAU};
use std::ops::{Add, AddAssign, Mul, Sub};

/// A string is worked out once for every sample if there are so many samples in a turn, or else twice.
const FINE: f32 = 220.0;

/// How one kind of instrument is built and held.
struct Build {
    /// Where the bow draws, as a part of the string: far from the bridge when it is light, nearer when it is firm.
    bow: [f32; 2],
    /// How many partials the string lets through, with a light bow and with a firm one.
    partials: [f32; 2],
    /// The tones of the wood that stand alone: Hz, sharpness, dB.
    wood: &'static [[f32; 3]],
    /// Above them they lie close together: the first one and the way to the next, in Hz.
    crowd: [f32; 2],
    /// From here up the mute swallows the sound, Hz.
    mute: f32,
    /// Vibrato: the slowest and the fastest in turns a second, the narrowest and the widest in cents.
    sway: [f32; 4],
}

const VIOLIN: Build = Build {
    bow: [0.16, 0.12],
    partials: [7.0, 16.0],
    wood: &[[276.0, 14.0, 0.0], [395.0, 30.0, -12.0], [448.0, 34.0, 2.0], [548.0, 36.0, 3.0]],
    crowd: [640.0, 70.0],
    mute: 2500.0,
    sway: [5.0, 6.3, 10.0, 22.0],
};
const VIOLA: Build = Build {
    bow: [0.16, 0.12],
    partials: [8.0, 18.0],
    wood: &[[224.0, 14.0, 0.0], [300.0, 30.0, -10.0], [348.0, 30.0, 2.0], [442.0, 34.0, 3.0]],
    crowd: [510.0, 58.0],
    mute: 2100.0,
    sway: [4.9, 6.1, 10.0, 22.0],
};
const CELLO: Build = Build {
    bow: [0.155, 0.115],
    partials: [9.0, 20.0],
    wood: &[[98.0, 12.0, 0.0], [138.0, 25.0, -9.0], [178.0, 26.0, 2.0], [222.0, 30.0, 3.0]],
    crowd: [275.0, 34.0],
    mute: 1600.0,
    sway: [4.8, 5.9, 10.0, 22.0],
};
const BASS: Build = Build {
    bow: [0.15, 0.11],
    partials: [10.0, 20.0],
    wood: &[[61.0, 11.0, 0.0], [103.0, 20.0, 2.0], [168.0, 24.0, 2.0]],
    crowd: [205.0, 26.0],
    mute: 1100.0,
    sway: [4.6, 5.4, 5.0, 11.0],
};

/// No section has more stands, two players at each.
const STANDS: usize = 4;

/// A group of players who read the same line.
struct Part {
    build: &'static Build,
    /// How many players, two to a stand, and where the first and the last stand are, from 0 (left) to 1 (right).
    players: usize,
    place: [f32; 2],
    /// Seconds a bow needs to wake the string, at the softest and at the loudest.
    wake: [f32; 2],
}

const FIRST: Part = Part { build: &VIOLIN, players: 8, place: [0.14, 0.42], wake: [0.6, 0.18] };
const SECOND: Part = Part { build: &VIOLIN, players: 6, place: [0.3, 0.55], wake: [0.6, 0.18] };
const MIDDLE: Part = Part { build: &VIOLA, players: 6, place: [0.52, 0.76], wake: [0.6, 0.2] };
const LOW: Part = Part { build: &CELLO, players: 4, place: [0.68, 0.86], wake: [0.6, 0.2] };
const DEEP: Part = Part { build: &BASS, players: 2, place: [0.74, 0.74], wake: [0.6, 0.25] };

/// How much of a tone's power an ear takes in, by its height: little below 200 Hz, all of it around 2,000.
fn ear(hz: f32) -> f32 {
    let q = hz * hz;
    let bend = |f: f32| q + f * f;
    (1.259 * 12_194.0 * 12_194.0 * q * q / (bend(20.6) * (bend(107.7) * bend(737.9)).sqrt() * bend(12_194.0)))
        .powi(2)
}

/// From 0 to 1 with soft ends.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn mix(a: f32, b: f32, x: f32) -> f32 {
    a + (b - a) * x
}

/// Strings are worked out four at a time, side by side.
const TEAM: usize = 4;

/// One number for each of the four.
#[derive(Clone, Copy, Default)]
#[repr(align(16))]
struct Four([f32; TEAM]);

impl Four {
    #[inline]
    fn each(of: impl Fn(usize) -> f32) -> Self {
        Self(std::array::from_fn(of))
    }
    #[inline]
    fn all(x: f32) -> Self {
        Self([x; TEAM])
    }
    #[inline]
    fn abs(self) -> Self {
        Self::each(|l| self.0[l].abs())
    }
    #[inline]
    fn at_least(self, low: f32) -> Self {
        Self::each(|l| if self.0[l] > low { self.0[l] } else { low })
    }
    #[inline]
    fn sqrt(self) -> Self {
        Self::each(|l| self.0[l].sqrt())
    }
    /// The sign of another.
    #[inline]
    fn like(self, other: Self) -> Self {
        Self::each(|l| self.0[l].copysign(other.0[l]))
    }
}
impl Add for Four {
    type Output = Self;
    #[inline]
    fn add(self, other: Self) -> Self {
        Self::each(|l| self.0[l] + other.0[l])
    }
}
impl Sub for Four {
    type Output = Self;
    #[inline]
    fn sub(self, other: Self) -> Self {
        Self::each(|l| self.0[l] - other.0[l])
    }
}
impl Mul for Four {
    type Output = Self;
    #[inline]
    fn mul(self, other: Self) -> Self {
        Self::each(|l| self.0[l] * other.0[l])
    }
}
impl Mul<f32> for Four {
    type Output = Self;
    #[inline]
    fn mul(self, by: f32) -> Self {
        Self::each(|l| self.0[l] * by)
    }
}
impl AddAssign for Four {
    #[inline]
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

/// Steps worked out in one go. No way on a string is shorter, so all that comes back to the bow meanwhile is known already.
const RUN: usize = 4;
/// Steps a wave is remembered: enough for the lowest E of a bass.
const PAST: usize = 4096;

/// Eight million: a number this great has no part behind the point.
const SHIFT: f32 = 8_388_608.0;

/// The waves that left the bow to one side, for each of the four strings.
struct Way([Vec<f32>; TEAM]);

impl Way {
    /// What comes back to the bow in the next steps from `at` on, after so many steps on the way.
    #[inline]
    fn back(&self, at: usize, long: Four) -> [Four; RUN] {
        // Added to so great a number, the part behind the point falls off.
        let great = long - Four::all(0.5) + Four::all(SHIFT);
        let part = long - (great - Four::all(SHIFT));
        // String by string first, because the steps of one string lie side by side.
        let rows: [Four; TEAM] = std::array::from_fn(|l| {
            let whole = (great.0[l].to_bits() - SHIFT.to_bits()) as usize;
            let past: &[f32; RUN + 1] =
                self.0[l][at.wrapping_sub(whole + 2) % PAST..].first_chunk().unwrap_or(&[0.0; RUN + 1]);
            let (older, newer) = (Four::each(|k| past[k]), Four::each(|k| past[k + 1]));
            newer + (older - newer) * part.0[l]
        });
        std::array::from_fn(|k| Four::each(|l| rows[l].0[k]))
    }
    /// What leaves the bow in these steps. The first ones stand a second time behind the last, so that nobody who reads
    /// has to turn round in the middle.
    #[inline]
    fn put(&mut self, at: usize, new: &[Four; RUN]) {
        let at = at % PAST;
        for (l, past) in self.0.iter_mut().enumerate() {
            let new: [f32; RUN] = std::array::from_fn(|k| new[k].0[l]);
            if let Some(to) = past[at..].first_chunk_mut() {
                *to = new;
            }
            if at == 0 {
                past[PAST..].copy_from_slice(&new);
            }
        }
    }
}

/// What a bow asks of its string at the end of a block.
#[derive(Clone, Copy)]
struct Draw {
    /// Steps a turn, the bow's place on the string, its speed and its weight.
    bow: [f32; 4],
    /// How much of the quick motion the bridge and the finger let through in one step.
    keep: [f32; 2],
    /// What a turn costs, and how unevenly the rosin grips.
    loss: f32,
    rough: f32,
    /// How much of the string is heard.
    open: f32,
}

/// A string that nobody touches.
const REST: Draw = Draw { bow: [99.0, 0.2, 0.0, 0.0], keep: [0.5; 2], loss: 0.0, rough: 0.0, open: 0.0 };

/// Four bowed strings. On each of them two waves run from the bow to the bridge and to the finger and come back upside down, and
/// the hair holds the string and lets it slip once in every turn.
struct Team {
    ways: [Way; 2],
    at: usize,
    state: State,
    /// How each was bowed at the end of the last block.
    last: [Draw; TEAM],
}

/// Where four strings stand in their motion.
#[derive(Clone, Copy, Default)]
struct State {
    /// What the ends have left of the quick motion, and what moves so slowly that nothing is lost of it.
    dull: [Four; 2],
    rest: Four,
    /// How far each string has rolled under the hair, how the rosin grips just now, and whether it slips (1) or not (0).
    roll: [Four; 2],
    grain: Four,
    slips: Four,
    dust: [u32; TEAM],
}

/// How easily a string rolls under the hair, and how easily it gives way in all, by swinging and by rolling.
const TWIST: f32 = 0.4;
const GIVE: f32 = 0.5 + TWIST;

impl Team {
    fn new(seed: u32) -> Self {
        let way = || Way(std::array::from_fn(|_| vec![0.0; PAST + RUN]));
        Self {
            ways: [way(), way()],
            at: 0,
            state: State {
                dust: std::array::from_fn(|l| seed.wrapping_mul(2 * l as u32 + 3) | 1),
                ..State::default()
            },
            last: [REST; TEAM],
        }
    }

    /// One string begins. It already swings a little, in the one good way: both waves are saws, and the corner of the
    /// string passed the bow a part of a turn ago.
    fn wake(&mut self, l: usize, draw: Draw, since: f32) {
        let [turn, place, speed, _] = draw.bow;
        let saw = |x: f32| 0.5 * speed / place * (1.0 - 2.0 * x.rem_euclid(1.0));
        for k in 1..=PAST {
            let (i, ago) = (self.at.wrapping_sub(k) % PAST, k as f32 / turn);
            self.ways[0].0[l][i] = -saw(since + place - ago);
            self.ways[1].0[l][i] = saw(since - ago);
        }
        for way in &mut self.ways {
            way.0[l].copy_within(..RUN, PAST);
        }
        self.last[l] = Draw { open: 0.0, ..draw };
    }

    /// One block: the push of every string on its bridge.
    fn play<const STEPS: usize>(&mut self, draws: &[Draw; TEAM]) -> [Four; BLOCK] {
        // Whatever the bow does moves evenly from the last block's end to this one's.
        let runs = (BLOCK * STEPS / RUN) as f32;
        let last = self.last;
        let was = |of: fn(&Draw) -> f32| Four::each(|l| of(&last[l]));
        let by = |of: fn(&Draw) -> f32, parts: f32| Four::each(|l| (of(&draws[l]) - of(&last[l])) / parts);
        let [mut turn, mut place, mut speed, mut weight] =
            [was(|d| d.bow[0]), was(|d| d.bow[1]), was(|d| d.bow[2]), was(|d| d.bow[3])];
        let [turns, places, speeds, weights] =
            [by(|d| d.bow[0], runs), by(|d| d.bow[1], runs), by(|d| d.bow[2], runs), by(|d| d.bow[3], runs)];
        let (mut open, opens) = (was(|d| d.open), by(|d| d.open, BLOCK as f32));
        let now = |of: fn(&Draw) -> f32| Four::each(|l| of(&draws[l]));
        let keep = [now(|d| d.keep[0]), now(|d| d.keep[1])];
        let lag = [now(|d| 1.0 / d.keep[0]), now(|d| 1.0 / d.keep[1])];
        let (loss, rough) = (now(|d| d.loss), now(|d| d.rough));
        let (spin, slow) = (now(|d| TAU * 5.0 / d.bow[0]), now(|d| TAU * 0.12 / d.bow[0]));
        let share = 1.0 / STEPS as f32;
        let mut s = self.state;
        let mut out = [Four::default(); BLOCK];
        for out in out.chunks_exact_mut(RUN / STEPS) {
            (turn, place, speed, weight) = (turn + turns, place + places, speed + speeds, weight + weights);
            // The ends themselves and the step in which the bow answers are a part of the way.
            let short = place * turn;
            let near = self.ways[0].back(self.at, (short - lag[0]).at_least(RUN as f32));
            let far = self.ways[1].back(self.at, (turn - short - lag[1]).at_least(RUN as f32));
            let soft = speed * 0.6 + Four::all(1e-9);
            let mut new = [[Four::default(); RUN]; 2];
            for (i, out) in out.iter_mut().enumerate() {
                for l in 0..TEAM {
                    let mut d = s.dust[l];
                    d ^= d << 13;
                    d ^= d >> 17;
                    d ^= d << 5;
                    s.dust[l] = d;
                }
                let dust = Four::each(|l| s.dust[l] as i32 as f32 * (1.0 / 2_147_483_648.0));
                s.grain += (dust - s.grain) * 0.6;
                let grip = weight * (rough * s.grain + Four::all(1.0)) * GIVE;
                let mut push = Four::default();
                for k in i * STEPS..(i + 1) * STEPS {
                    push += near[k];
                    s.dull[0] += (near[k] - s.dull[0]) * keep[0];
                    s.dull[1] += (far[k] - s.dull[1]) * keep[1];
                    s.rest += (s.dull[1] - s.rest) * slow;
                    let down = s.dull[1] + (s.rest - s.dull[1]) * loss;
                    // How much faster the hair is than the string would be without it. The hair holds up to a point. Then the
                    // string slips, the less held the faster, and is only caught again when it is slow enough.
                    let ahead = speed + s.dull[0] + down + s.roll[1] * TWIST;
                    let size = ahead.abs();
                    let half = soft + grip * 0.3 - size;
                    let root = half * half - soft * (grip * 0.8 - size) * 4.0;
                    let held = grip * 0.8;
                    s.slips = Four::each(|l| {
                        let caught = root.0[l] < 0.0 || half.0[l] >= 0.0;
                        let still = if caught { 0.0 } else { s.slips.0[l] };
                        if size.0[l] > held.0[l] { 1.0 } else { still }
                    });
                    let free = (root.at_least(0.0).sqrt() - half) * 0.5 * s.slips;
                    let pull = ((size - free) * (1.0 / GIVE)).like(ahead);
                    s.roll = [s.roll[0] + (pull - s.roll[0]) * spin, s.roll[0]];
                    new[0][k] = pull * 0.5 - down;
                    new[1][k] = pull * 0.5 - s.dull[0];
                }
                open += opens;
                *out = push * open * share;
            }
            for (way, new) in self.ways.iter_mut().zip(&new) {
                way.put(self.at, new);
            }
            self.at += RUN;
        }
        self.state = s;
        self.last = *draws;
        out
    }
}

/// Tones of the wood come in rows of eight, two times four side by side.
const ROWS: usize = 6;
const ROW: usize = 2 * TEAM;

/// Eight tones of the wood: how each turns and fades from one sample to the next, how loud it is left and right, and where it
/// stood in the last two samples.
#[derive(Clone, Copy, Default)]
struct Tones {
    turn: [Four; 2],
    fade: [Four; 2],
    ears: [[Four; 2]; 2],
    last: [Four; 2],
    older: [Four; 2],
}

/// The wood of one stand: tones that ring when the strings push them, each heard differently left and right.
struct Body {
    tones: [Tones; ROWS],
    push: [f32; 2],
    /// Above the last tone they lie so close together that they are one slope: what is quicker than that tone, and how much of
    /// it is left.
    top: [Veil; 3],
    slope: f32,
    /// How much of that slope is heard left and right.
    sides: [f32; 2],
}

/// Takes away what is quicker than a given height.
struct Veil {
    by: f32,
    at: f32,
}

impl Veil {
    fn new(hz: f32, rate: f32) -> Self {
        Self { by: 1.0 - (-TAU * hz / rate).exp(), at: 0.0 }
    }
    fn next(&mut self, x: f32) -> f32 {
        self.at += (x - self.at) * self.by;
        self.at
    }
}

impl Body {
    fn new(build: &Build, rate: f32, place: f32, dice: &mut Noise) -> Self {
        let mut body = Self {
            tones: [Tones::default(); ROWS],
            push: [0.0; 2],
            top: [(); 3].map(|()| Veil::new(1.0, rate)),
            slope: 0.0,
            sides: [(1.0 - place).sqrt(), place.sqrt()],
        };
        let tones = Self::tones(build, dice);
        let end = tones.last().map_or(1.0, |t| t[0]);
        body.top = [1.0, 1.0, 1.4].map(|x| Veil::new(x * end, rate));
        body.slope = gain(-6.0 - Self::swallowed(build, end));
        for (k, [hz, q, db, wide]) in tones.into_iter().enumerate() {
            if hz > rate * 0.42 {
                continue;
            }
            let (tones, half, l) = (&mut body.tones[k / ROW], k % ROW / TEAM, k % TEAM);
            let r = (-PI * hz / q / rate).exp();
            tones.turn[half].0[l] = 2.0 * r * (TAU * hz / rate).cos();
            tones.fade[half].0[l] = -r * r;
            // Neighbours push the air in or against each other, so there are valleys between the hills.
            let side = if wide > 0.2 && dice.draw() < 0.0 { -1.0 } else { 1.0 };
            let size = side * gain(db) * (1.0 - r * r) / 2.0;
            for (ear, side) in tones.ears.iter_mut().zip(body.sides) {
                ear[half].0[l] = size * side * (1.0 + wide * dice.draw());
            }
        }
        body
    }

    /// The tones of one instrument: Hz, sharpness, dB, and how differently they go left and right.
    fn tones(build: &Build, dice: &mut Noise) -> Vec<[f32; 4]> {
        let mut tones: Vec<[f32; 4]> = build
            .wood
            .iter()
            .map(|&[hz, q, db]| [hz * (1.0 + 0.03 * dice.draw()), q, db + 1.5 * dice.draw(), 0.15])
            .collect();
        let [first, step] = build.crowd;
        let mut hz = first;
        while tones.len() < ROW * ROWS {
            let q = 38.0 + 10.0 * dice.draw();
            tones.push([hz, q, 5.0 * dice.draw() - 5.0 - Self::swallowed(build, hz), 0.6]);
            hz += step * (hz / first).sqrt() * (1.0 + 0.45 * dice.draw());
        }
        tones
    }

    /// What the mute and the wood itself swallow of a tone, dB.
    fn swallowed(build: &Build, hz: f32) -> f32 {
        10.0 * (1.0 + (hz / build.mute).powi(4)).log10() + 2.0 * (hz / build.crowd[0]).log2()
    }

    /// How much of a steady tone comes out, as power, both ears together.
    fn power(&self, hz: f32, rate: f32) -> f32 {
        let (s, c) = (TAU * hz / rate).sin_cos();
        let (s2, c2) = (2.0 * s * c, c * c - s * s);
        let mut sum = [[0.0; 2]; 2];
        for (t, half, l) in self.tones.iter().flat_map(|t| (0..ROW).map(move |k| (t, k / TEAM, k % TEAM))) {
            // (1 - z^-2) / (1 - turn z^-1 - fade z^-2) on the unit circle
            let (turn, fade) = (t.turn[half].0[l], t.fade[half].0[l]);
            let (nr, ni) = (1.0 - c2, s2);
            let (dr, di) = (1.0 - turn * c - fade * c2, turn * s + fade * s2);
            let d = dr * dr + di * di;
            for (e, ear) in sum.iter_mut().zip(t.ears) {
                e[0] += ear[half].0[l] * (nr * dr + ni * di) / d;
                e[1] += ear[half].0[l] * (ni * dr - nr * di) / d;
            }
        }
        sum.iter().flatten().map(|x| x * x).sum()
    }

    /// Adds what is heard when the strings push the wood like this.
    fn play(&mut self, tone: &[f32; BLOCK], out: &mut Block) {
        let push = tone.map(|x| {
            let push = x - self.push[1];
            self.push = [x, self.push[0]];
            push
        });
        let mut ears = [[Four::default(); 2]; BLOCK];
        for t in &mut self.tones {
            let ([turn, fade], [left, right]) = ([t.turn, t.fade], t.ears);
            let ([a, b], [older_a, older_b]) = (&mut t.last, &mut t.older);
            for (ears, push) in ears.iter_mut().zip(push) {
                let push = Four::all(push);
                let now =
                    [push + *a * turn[0] + *older_a * fade[0], push + *b * turn[1] + *older_b * fade[1]];
                (*older_a, *older_b, *a, *b) = (*a, *b, now[0], now[1]);
                ears[0] += now[0] * left[0] + now[1] * left[1];
                ears[1] += now[0] * right[0] + now[1] * right[1];
            }
        }
        for ((o, ears), push) in out.iter_mut().zip(ears).zip(push) {
            let quick = push - self.top[0].next(push);
            let quick = quick - self.top[1].next(quick);
            let top = self.top[2].next(quick) * self.slope;
            for ((o, ear), side) in o.iter_mut().zip(ears).zip(self.sides) {
                *o += ear.0.iter().sum::<f32>() + top * side;
            }
        }
    }

    fn rest(&mut self) {
        for t in &mut self.tones {
            (t.last, t.older) = Default::default();
        }
    }
}

/// A slow, smooth wander around zero, mostly within one.
struct Wander {
    at: [f32; 2],
    pull: f32,
}

impl Wander {
    /// `hz` tells how quickly it wanders, `tick` how long the time between two looks is.
    fn new(hz: f32, tick: f32, dice: &mut Noise) -> Self {
        Self { at: [dice.draw(), dice.draw()], pull: TAU * hz * tick }
    }
    fn next(&mut self, dice: &mut Noise) -> f32 {
        let push = dice.draw() * (6.0 / self.pull).sqrt();
        self.at[0] += (push - self.at[0]) * self.pull;
        self.at[1] += (self.at[0] - self.at[1]) * self.pull;
        self.at[1]
    }
}

/// A note as it stands in the line.
struct Line {
    note: Note,
    /// The height it comes from and the strength it had there, when it is bound.
    from: Option<(f32, f32)>,
    /// Seconds since it began.
    age: f32,
}

/// A note, those who play it, and their strings.
struct Held {
    line: Line,
    players: Vec<Player>,
    teams: Vec<Team>,
    /// Low strings turn so slowly that they are worked out only once for each sample.
    slow: bool,
}

impl Line {
    /// The strength at `t`, along the swell.
    fn strength(&self, t: f32) -> f32 {
        let [mid, end] = self.note.swell;
        let way = 2.0 * t / self.note.secs;
        let now = mix(mix(self.note.touch, mid, smooth(way)), end, smooth(way - 1.0));
        self.from.map_or(now, |(_, was)| mix(was, now, smooth(t / 0.2)))
    }
    fn key(&self, way: f32) -> f32 {
        self.from.map_or(self.note.key, |(was, _)| mix(was, self.note.key, way))
    }
}

/// One player with a note under the bow.
struct Player {
    dice: Noise,
    /// Not begun yet, bowing, or done with this note.
    awake: bool,
    done: bool,
    /// Vibrato: the place in its turn, turns a second, cents, seconds until it starts.
    sway: f32,
    speed: f32,
    width: f32,
    calm: f32,
    /// How many cents the ear is off, how late they are, and how long they need to slide, to start and to end.
    off: f32,
    late: f32,
    slide: f32,
    wake: f32,
    end: f32,
    /// Seconds until the bow has to turn.
    bow: f32,
    /// What is their own in the tone: loudness, brightness and the bow's place, around 1 and 0.
    own: [f32; 3],
    /// Slow changes: height, loudness, vibrato, firmness. Then the quick ones of a living hand: height, loudness, vibrato.
    wander: [Wander; 7],
}

impl Player {
    fn new(part: &Part, seat: usize, seed: u32, tick: f32) -> Self {
        let mut dice = Noise(seed | 1);
        for _ in 0..8 {
            dice.draw();
        }
        let own = |n: u32| Noise::fixed(seat as u32 * 16 + n + part.players as u32 * 512);
        let [slow, fast, narrow, wide] = part.build.sway;
        let wander = [0.7, 1.1, 0.5, 0.8, 7.0, 6.0, 2.2].map(|hz| Wander::new(hz, tick, &mut dice));
        Self {
            awake: false,
            done: false,
            sway: dice.draw() * PI,
            speed: mix(slow, fast, own(1)) + 0.15 * dice.draw(),
            width: mix(narrow, wide, own(2)),
            calm: 0.0,
            off: 0.0,
            late: 0.0,
            slide: 0.0,
            wake: 0.0,
            end: 0.0,
            bow: 0.0,
            own: [mix(0.85, 1.15, own(3)), mix(0.8, 1.25, own(4)), mix(-0.012, 0.012, own(5))],
            wander,
            dice,
        }
    }

    /// The hands get ready for a note.
    fn begin(&mut self, note: &Note, part: &Part, from: Option<f32>) {
        let mut roll = |a: f32, b: f32| mix(a, b, 0.5 + 0.5 * self.dice.draw());
        self.late = roll(0.0, 0.04);
        self.off = roll(-5.0, 5.0) + roll(-3.0, 3.0);
        self.calm = roll(0.3, 0.7).min(0.35 * note.secs);
        self.wake = (mix(part.wake[0], part.wake[1], note.touch) * roll(0.75, 1.3)).min(0.5 * note.secs);
        self.end = roll(0.4, 0.85).min(0.3 + 0.3 * note.secs);
        if let Some(was) = from {
            self.slide = roll(0.04, 0.09) * (1.0 + 0.06 * (note.key - was).abs());
        } else {
            self.bow = if note.secs < 4.5 { note.secs + 9.0 } else { roll(1.8, 5.0) };
        }
    }

    /// How the string is to be bowed at the end of the next block, or nothing when it is silent.
    fn steer(&mut self, line: &Line, part: &Part, rate: f32, fine: f32, level: f32) -> Option<Draw> {
        let tick = BLOCK as f32 / rate;
        let t = line.age - self.late;
        let fade = (t - line.note.secs) / self.end;
        let bound = line.from.is_some();
        self.done = fade >= 1.0;
        if self.done || t < 0.0 && !bound {
            return None;
        }
        // Whoever is late for a bound note is still on the one before.
        let t = t.max(0.0);
        let dice = &mut self.dice;
        let [height, weight, hand, edge, flutter, tremor, shake] =
            self.wander.each_mut().map(|w| w.next(dice));

        // The left hand: where it is, an ear that is never quite right, and the vibrato.
        let way = if self.slide > 0.0 { smooth(t / self.slide) } else { 1.0 };
        self.sway += TAU * self.speed * (1.0 + 0.05 * hand + 0.06 * shake) * tick;
        if self.sway > PI {
            self.sway -= TAU;
        }
        let still = if bound { 0.35 } else { 0.0 };
        let width =
            self.width * (1.0 + 0.25 * hand + 0.125 * shake) * mix(still, 1.0, smooth((t - self.calm) / 0.7));
        let cents =
            self.off * (0.5 + 0.5 * (-t / 0.4).exp()) + 2.0 * height + flutter + width * self.sway.sin();
        // A firm bow holds the string back and makes it a little flat, so the finger goes a little higher.
        let cents = cents + 2.0 + 4.0 * line.strength(t);
        let hz = 440.0 * ((line.key(way) - 69.0) / 12.0 + cents / 1200.0).exp2();

        // The right hand: it grows into the note, lightens where the bow turns, and lifts the bow at the end.
        self.bow -= tick;
        if self.bow < -0.2 {
            self.bow = 3.6 + 1.4 * self.dice.draw();
        }
        let turn = 1.0 - 0.55 * (-(self.bow / 0.045).powi(2)).exp();
        let start =
            if bound { 1.0 - 0.2 * (way * (1.0 - way) * 4.0) } else { mix(0.15, 1.0, smooth(t / self.wake)) };
        let left = 1.0 - smooth(fade / 0.7);
        let strength = (line.strength(t) * (1.0 + 0.07 * weight + 0.03 * tremor)).max(0.02);
        // A soft touch is not much softer: strings that nobody hears warm nothing.
        let loud = 0.76 * level * self.own[0] * strength.powf(1.2) * start * turn * left;
        let firm = (strength * (start * turn).sqrt() + 0.05 * edge).clamp(0.0, 1.0);

        let place = mix(part.build.bow[0], part.build.bow[1], firm) + self.own[2] + 0.003 * edge;
        let speed = 2.0 * place * loud;
        let scratch = if bound { 1.0 } else { 1.0 + 2.0 * (-t / 0.12).exp() };
        let reach = mix(part.build.partials[0], part.build.partials[1], firm) * self.own[1] * hz;
        Some(Draw {
            bow: [fine / hz, place, speed, speed / place * mix(1.7, 2.3, firm) * left],
            keep: [2.2, 1.0].map(|x| 1.0 - (-TAU * x * reach / fine).exp()),
            loss: 0.07 * (196.0 / hz).sqrt(),
            // Rosin this uneven would make a thick, slow string slip at the wrong time.
            rough: 0.25 * scratch * (hz / 130.0).powf(0.7).min(1.0),
            open: smooth(t / 0.05 + if bound { 1.0 } else { 0.0 }) * (1.0 - smooth(fade)),
        })
    }
}

/// Players of one kind who read the same line.
struct Section {
    part: &'static Part,
    rate: f32,
    stands: Vec<Body>,
    /// What makes every half tone as loud as the others.
    even: Vec<f32>,
    notes: Vec<Held>,
    count: u32,
    /// How loud the last block was, to know when the wood has stopped ringing.
    rest: f32,
}

impl Section {
    fn new(part: &'static Part, rate: f32) -> Self {
        let mut dice = Noise(0x51ed_2701 ^ (part.players as u32 * 7919 + part.build.mute as u32));
        let stands = part.players.div_ceil(2);
        let stands: Vec<Body> = (0..stands)
            .map(|s| {
                let way = if stands > 1 { s as f32 / (stands - 1) as f32 } else { 0.5 };
                Body::new(part.build, rate, mix(part.place[0], part.place[1], way), &mut dice)
            })
            .collect();
        let even = Self::even(part, &stands, rate);
        Self { part, rate, stands, even, notes: Vec::new(), count: 0, rest: 0.0 }
    }

    /// Players listen to themselves: a note that the wood swallows is bowed more. This is how much, for each half tone.
    fn even(part: &Part, stands: &[Body], rate: f32) -> Vec<f32> {
        // What the wood makes of a steady tone, as an ear hears it, thirty times in every half tone from 20 Hz up.
        let wood: Vec<f32> = (0..3240)
            .map(|i| {
                let hz = 20.0 * (i as f32 / 360.0).exp2();
                ear(hz) * stands.iter().map(|b| b.power(hz, rate)).sum::<f32>() / stands.len() as f32
            })
            .collect();
        let firm = 0.35;
        let place = mix(part.build.bow[0], part.build.bow[1], firm);
        let reach = 3.0 * mix(part.build.partials[0], part.build.partials[1], firm);
        let one = |key: usize| {
            let first = 360.0 * (Note::new(key as f32, 0.0, 0.0).hz() / 20.0).log2();
            let power: f32 = (1..60)
                .map(|n| {
                    let n = n as f32;
                    // A bowed string gives every partial its share, but less from the one on that has a knot under the hair.
                    let held = if n * place < 0.75 { 1.0 } else { 0.35 };
                    let size = held / (n * n) * (-(n / reach).powi(2)).exp();
                    // Vibrato and the ears of the players spread it over a third of a half tone.
                    let at = (first + 360.0 * n.log2()).max(5.0) as usize;
                    wood.get(at - 5..at + 6).map_or(0.0, |w| size * w.iter().sum::<f32>() / 11.0)
                })
                .sum();
            (0.01 / power.max(1e-9) / part.players as f32).sqrt()
        };
        (0..128).map(one).collect()
    }

    /// Seconds since the end of the note nearest to `key` that a bound one can go on from.
    fn before(&mut self, key: f32) -> Option<&mut Held> {
        let near = |h: &Held| (h.line.note.key - key).abs();
        self.notes
            .iter_mut()
            .filter(|h| {
                h.line.age > h.line.note.secs - 0.12 && h.line.age < h.line.note.secs + 0.2 && near(h) < 13.0
            })
            .min_by(|a, b| near(a).total_cmp(&near(b)))
    }

    fn note(&mut self, note: &Note, wait: usize) {
        let part = self.part;
        let age = -(wait as f32) / self.rate;
        if note.bound
            && let Some(held) = self.before(note.key)
        {
            let was = (held.line.key(1.0), held.line.strength(held.line.age));
            held.line = Line { note: *note, from: Some(was), age };
            for p in &mut held.players {
                p.begin(note, part, Some(was.0));
            }
            return;
        }
        self.count += 1;
        let tick = BLOCK as f32 / self.rate;
        let players = (0..part.players)
            .map(|seat| {
                let seed = self.count.wrapping_mul(0x9E37_79B9) ^ (seat as u32 + 1).wrapping_mul(0x85eb_ca6b);
                let mut p = Player::new(part, seat, seed, tick);
                p.begin(note, part, None);
                p
            })
            .collect();
        let teams = (0..part.players.div_ceil(TEAM)).map(|t| Team::new(self.count * 64 + t as u32)).collect();
        let slow = self.rate / note.hz() > FINE;
        self.notes.push(Held { line: Line { note: *note, from: None, age }, players, teams, slow });
    }

    fn play(&mut self, out: &mut Block) {
        let mut tones = [[0.0; BLOCK]; STANDS];
        for Held { line, players, teams, slow } in &mut self.notes {
            let fine = if *slow { self.rate } else { 2.0 * self.rate };
            line.age += BLOCK as f32 / self.rate;
            let k = line.note.key.clamp(0.0, 126.0);
            let level = mix(self.even[k as usize], self.even[k as usize + 1], k.fract());
            for (n, (four, team)) in players.chunks_mut(TEAM).zip(teams).enumerate() {
                let mut draws = team.last.map(|d| Draw { open: 0.0, ..d });
                for (l, p) in four.iter_mut().enumerate() {
                    if let Some(draw) = p.steer(line, self.part, self.rate, fine, level) {
                        draws[l] = draw;
                        if !std::mem::replace(&mut p.awake, true) {
                            team.wake(l, draw, 0.4 + 0.4 * p.dice.draw());
                        }
                    }
                }
                let push = if *slow { team.play::<1>(&draws) } else { team.play::<2>(&draws) };
                for l in 0..four.len() {
                    for (t, p) in tones[usize::midpoint(n * TEAM, l)].iter_mut().zip(&push) {
                        *t += p.0[l];
                    }
                }
            }
        }
        self.notes.retain(|h| h.players.iter().any(|p| !p.done));
        let mut sound = [[0.0; 2]; BLOCK];
        for (body, tone) in self.stands.iter_mut().zip(&tones) {
            body.play(tone, &mut sound);
        }
        self.rest = 0.0;
        for (o, s) in out.iter_mut().zip(sound) {
            *o = [o[0] + s[0], o[1] + s[1]];
            self.rest = self.rest.max(s[0].abs()).max(s[1].abs());
        }
        if self.still() {
            self.stands.iter_mut().for_each(Body::rest);
        }
    }

    fn still(&self) -> bool {
        self.notes.is_empty() && self.rest < 1e-6
    }
}

macro_rules! section {
    ($(#[$doc:meta] $name:ident $part:ident)*) => {$(
        #[$doc]
        pub struct $name(Section);
        impl $name {
            pub fn new(rate: f32) -> Self {
                Self(Section::new(&$part, rate))
            }
        }
        impl Voice for $name {
            fn note(&mut self, note: &Note, wait: usize) {
                self.0.note(note, wait);
            }
            fn play(&mut self, out: &mut Block) {
                self.0.play(out);
            }
            fn still(&self) -> bool {
                self.0.still()
            }
        }
    )*};
}

section! {
    /// Eight violins on the left.
    FirstViolins FIRST
    /// Six violins beside them.
    SecondViolins SECOND
    /// Six violas right of the middle.
    Violas MIDDLE
    /// Four cellos on the right.
    Cellos LOW
    /// Two basses behind them.
    Basses DEEP
}

#[cfg(test)]
mod tests {
    //! What must always be true of the strings.
    use super::super::band::{BLOCK, Block, Note, Voice};
    use super::super::strings::{Basses, Cellos, FirstViolins, SecondViolins, Violas};

    const RATES: [f32; 3] = [32_000.0, 44_100.0, 48_000.0];

    /// Every section with the keys it is asked for in the pieces.
    fn all(rate: f32) -> [(&'static str, std::ops::Range<u8>, Box<dyn Voice>); 5] {
        [
            ("first violins", 57..86, Box::new(FirstViolins::new(rate))),
            ("second violins", 57..81, Box::new(SecondViolins::new(rate))),
            ("violas", 50..78, Box::new(Violas::new(rate))),
            ("cellos", 38..67, Box::new(Cellos::new(rate))),
            ("basses", 28..52, Box::new(Basses::new(rate))),
        ]
    }

    /// Plays notes (seconds, note) and gives what both microphones hear.
    fn play(voice: &mut dyn Voice, notes: &[(f32, Note)], secs: f32, rate: f32) -> Vec<[f32; 2]> {
        let (mut out, mut next) = (Vec::new(), 0);
        while (out.len() as f32) < secs * rate {
            while next < notes.len() && ((notes[next].0 * rate) as usize) < out.len() + BLOCK {
                voice.note(&notes[next].1, ((notes[next].0 * rate) as usize).saturating_sub(out.len()));
                next += 1;
            }
            let mut block: Block = [[0.0; 2]; BLOCK];
            voice.play(&mut block);
            out.extend(block);
        }
        out
    }

    fn loud(x: &[[f32; 2]]) -> f32 {
        10.0 * (x.iter().flatten().map(|v| v * v).sum::<f32>() / x.len() as f32).max(1e-20).log10()
    }

    /// The strength of one height in a piece of sound, dB.
    fn at(x: &[[f32; 2]], hz: f32, rate: f32) -> f32 {
        let n = x.len() as f32;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let i = i as f32;
            let w = (v[0] + v[1]) * (0.5 - 0.5 * (std::f32::consts::TAU * i / n).cos());
            let (s, c) = (std::f64::consts::TAU * f64::from(hz) * f64::from(i) / f64::from(rate)).sin_cos();
            re += w * c as f32;
            im += w * s as f32;
        }
        10.0 * ((re * re + im * im) / n / n).max(1e-20).log10()
    }

    #[test]
    fn every_section_is_in_tune_and_plays_no_octave() {
        // A string that slips twice in a turn sounds an octave higher: then the odd partials are missing.
        for rate in [44_100.0, 48_000.0] {
            for (name, keys, mut voice) in all(rate) {
                for key in [keys.start + 3, keys.end - 8] {
                    let note = Note::new(key.into(), 0.35, 4.0);
                    let x = play(voice.as_mut(), &[(0.0, note)], 9.0, rate);
                    let x = &x[rate as usize..(4.0 * rate) as usize];
                    // The ears and hands of the players spread a tone, so what counts is the middle of the hill.
                    let hill: Vec<(f32, f32)> = (-15..=15)
                        .map(|c| c as f32 * 3.0)
                        .map(|c| (c, 10f32.powf(at(x, note.hz() * (c / 1200.0).exp2(), rate) / 10.0)))
                        .collect();
                    let whole = hill.iter().map(|h| h.1).sum::<f32>();
                    let middle = hill.iter().map(|h| h.0 * h.1).sum::<f32>() / whole;
                    assert!(middle.abs() < 9.0, "{name} {key} at {rate}: {middle} cents off");
                    let near = |n: f32| {
                        (-4..=4)
                            .map(|c| at(x, n * note.hz() * (c as f32 / 400.0).exp2(), rate))
                            .fold(-200.0, f32::max)
                    };
                    let (odd, even) = (near(1.0).max(near(3.0)).max(near(5.0)), near(2.0).max(near(4.0)));
                    assert!(odd > even - 12.0, "{name} {key} at {rate}: odd {odd} dB, even {even} dB");
                }
            }
        }
    }

    #[test]
    fn sounds_the_same_at_every_rate() {
        for k in 0..5 {
            let level = |rate: f32| {
                // Players are never twice the same, so eight notes tell more than one.
                let (_, keys, mut voice) = all(rate).into_iter().nth(k).unwrap();
                let note =
                    |i: u8| Note { swell: [0.4, 0.2], ..Note::new((keys.start + 3 * i).into(), 0.2, 1.4) };
                let notes: Vec<_> = (0..8).map(|i| (2.0 * f32::from(i), note(i))).collect();
                loud(&play(voice.as_mut(), &notes, 16.0, rate))
            };
            let levels = RATES.map(level);
            assert!(levels.iter().all(|l| (l - levels[2]).abs() < 1.5), "{k}: {levels:?}");
        }
    }

    #[test]
    fn every_time_is_the_same_and_ends_in_silence() {
        for k in 0..5 {
            let run = || {
                let rate = 32_000.0;
                let (name, keys, mut voice) = all(rate).into_iter().nth(k).unwrap();
                assert!(voice.still(), "{name} sounds before it is played");
                let notes: Vec<_> = (0..5)
                    .map(|i| (0.7 * f32::from(i), Note::new((keys.start + 4 * i).into(), 0.5, 1.0)))
                    .collect();
                let x = play(voice.as_mut(), &notes, 8.0, rate);
                assert!(voice.still(), "{name} never ends");
                assert!(x.iter().flatten().all(|v| v.is_finite() && v.abs() < 0.5), "{name} is out of hand");
                x
            };
            assert_eq!(run(), run());
        }
    }

    #[test]
    fn a_bound_note_goes_over_without_a_hole_or_a_click() {
        let rate = 48_000.0;
        for (name, keys, mut voice) in all(rate) {
            let key = f32::from(keys.start) + 9.0;
            let notes = [
                (0.0, Note::new(key, 0.3, 1.5)),
                (1.5, Note { bound: true, ..Note::new(key + 2.0, 0.3, 1.5) }),
            ];
            let x = play(voice.as_mut(), &notes, 3.0, rate);
            let part = |from: f32, to: f32| &x[(from * rate) as usize..(to * rate) as usize];
            let steady = loud(part(0.9, 1.4));
            for i in 0..10 {
                let now = loud(part(1.4 + 0.05 * i as f32, 1.5 + 0.05 * i as f32));
                assert!(now > steady - 8.0, "{name}: a hole of {} dB, {i}", steady - now);
            }
            let step = |x: &[[f32; 2]]| x.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
            assert!(step(part(1.4, 2.0)) < 2.5 * step(part(0.9, 1.4)), "{name} clicks");
        }
    }

    #[test]
    fn a_soft_touch_is_heard_and_a_firm_one_is_louder() {
        for k in 0..5 {
            let level = |touch: f32| {
                let (_, keys, mut voice) = all(32_000.0).into_iter().nth(k).unwrap();
                loud(&play(
                    voice.as_mut(),
                    &[(0.0, Note::new((keys.start + 12).into(), touch, 2.0))],
                    2.0,
                    32_000.0,
                ))
            };
            let levels = [0.12, 0.25, 0.5].map(level);
            assert!(levels.windows(2).all(|w| (4.0..11.0).contains(&(w[1] - w[0]))), "{k}: {levels:?}");
        }
    }

    #[test]
    fn no_key_sticks_out() {
        let rate = 32_000.0;
        // What an ear takes in of the low tones, as two soft slopes.
        let ear = |x: Vec<[f32; 2]>| {
            [107.7, 737.9].iter().fold(x, |x, hz| {
                let (mut slow, by) = ([0.0; 2], 1.0 - (-std::f32::consts::TAU * hz / rate).exp());
                x.into_iter()
                    .map(|v| {
                        slow = [0, 1].map(|e| slow[e] + (v[e] - slow[e]) * by);
                        [v[0] - slow[0], v[1] - slow[1]]
                    })
                    .collect()
            })
        };
        for k in 0..5 {
            let (_, keys, _) = all(rate).into_iter().nth(k).unwrap();
            let one = |key: u8| {
                let (_, _, mut voice) = all(rate).into_iter().nth(k).unwrap();
                let twice = [0.0, 2.0].map(|from| (from, Note::new(key.into(), 0.35, 1.8)));
                loud(&ear(play(voice.as_mut(), &twice, 4.0, rate)))
            };
            let levels: Vec<f32> = keys.map(one).collect();
            for (i, near) in levels.windows(5).enumerate() {
                let mut sorted = near.to_vec();
                sorted.sort_by(f32::total_cmp);
                assert!((near[2] - sorted[2]).abs() < 4.0, "{k}, key {} of the range: {near:?}", i + 2);
            }
        }
    }
}
