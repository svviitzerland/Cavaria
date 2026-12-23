//! A small string section with mutes, bowed softly over the fingerboard, and one cello and one viola alone.
//!
//! Every player is a string of their own: the saw of a bowed string with its corner rounded, an own ear, an own
//! vibrato, an own bow that scratches a little. Two players share a stand and the wood of their instruments, a set of
//! fixed resonances. The crowd makes the warmth. The vibrato, running up and down the hills of the wood, makes it live.

use super::band::{BLOCK, Block, Noise, Note, Voice, gain};
use std::f32::consts::{PI, TAU};

/// The strings are worked out at about this many steps a second, whatever the rate of the sound is.
const FINE: f32 = 90_000.0;
/// Steps a wave remembers on its way to the finger and to the bridge: enough for the lowest E of a bass.
const NUT: usize = 4096;
const BRIDGE: usize = 1024;
/// The tones of one wooden body, in rows of eight that are worked out side by side.
const LANES: usize = 8;
const ROWS: usize = 9;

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
    /// The open strings, Hz.
    open: [f32; 4],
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
    open: [196.0, 293.7, 440.0, 659.3],
    mute: 2500.0,
    sway: [5.0, 6.3, 10.0, 22.0],
};
const VIOLA: Build = Build {
    bow: [0.16, 0.12],
    partials: [8.0, 18.0],
    wood: &[[224.0, 14.0, 0.0], [300.0, 30.0, -10.0], [348.0, 30.0, 2.0], [442.0, 34.0, 3.0]],
    crowd: [510.0, 58.0],
    open: [130.8, 196.0, 293.7, 440.0],
    mute: 2100.0,
    sway: [4.9, 6.1, 10.0, 22.0],
};
const CELLO: Build = Build {
    bow: [0.155, 0.115],
    partials: [9.0, 20.0],
    wood: &[[98.0, 12.0, 0.0], [138.0, 25.0, -9.0], [178.0, 26.0, 2.0], [222.0, 30.0, 3.0]],
    crowd: [275.0, 34.0],
    open: [65.4, 98.0, 146.8, 220.0],
    mute: 1600.0,
    sway: [4.8, 5.9, 10.0, 22.0],
};
const BASS: Build = Build {
    bow: [0.15, 0.11],
    partials: [10.0, 20.0],
    wood: &[[61.0, 11.0, 0.0], [103.0, 20.0, 2.0], [168.0, 24.0, 2.0]],
    crowd: [205.0, 26.0],
    open: [41.2, 55.0, 73.4, 98.0],
    mute: 1100.0,
    sway: [4.6, 5.4, 5.0, 11.0],
};

/// A group of players who read the same line.
struct Part {
    build: &'static Build,
    /// How many players, two to a stand, and where the first and the last stand are, from 0 (left) to 1 (right).
    players: usize,
    place: [f32; 2],
    /// Loudness against the others, dB.
    level: f32,
    /// Seconds a bow needs to wake the string, at the softest and at the loudest.
    wake: [f32; 2],
}

const FIRST: Part = Part { build: &VIOLIN, players: 8, place: [0.14, 0.42], level: 0.0, wake: [0.6, 0.18] };
const SECOND: Part = Part { build: &VIOLIN, players: 6, place: [0.3, 0.55], level: 0.0, wake: [0.6, 0.18] };
const MIDDLE: Part = Part { build: &VIOLA, players: 6, place: [0.52, 0.76], level: 0.0, wake: [0.6, 0.2] };
const LOW: Part = Part { build: &CELLO, players: 4, place: [0.68, 0.86], level: 0.0, wake: [0.6, 0.2] };
const DEEP: Part = Part { build: &BASS, players: 2, place: [0.74, 0.74], level: 0.0, wake: [0.6, 0.25] };
const ONE_VIOLA: Part =
    Part { build: &VIOLA, players: 1, place: [0.46, 0.46], level: 0.0, wake: [0.35, 0.1] };
const ONE_CELLO: Part =
    Part { build: &CELLO, players: 1, place: [0.54, 0.54], level: 0.0, wake: [0.35, 0.1] };

/// From 0 to 1 with soft ends.
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
fn mix(a: f32, b: f32, x: f32) -> f32 {
    a + (b - a) * x
}

/// So many strings are worked out side by side.
const TEAM: usize = 4;
type Four = [f32; TEAM];

/// What a bow asks of its string in one block.
#[derive(Clone, Copy)]
struct Draw {
    /// Steps a turn, the bow's place on the string, its speed and its weight.
    bow: [f32; 4],
    /// How much of the quick motion the bridge and the finger take in one step.
    keep: [f32; 2],
    /// What a turn costs, and how unevenly the rosin grips.
    loss: f32,
    rough: f32,
    /// How much of the string is heard.
    open: f32,
}

/// A string that nobody touches.
const REST: Draw = Draw { bow: [99.0, 0.2, 0.0, 0.0], keep: [0.5; 2], loss: 0.0, rough: 0.0, open: 0.0 };

/// Four bowed strings. On each two waves of motion run from the bow to the finger and to the bridge and come back upside
/// down, and the hair holds the string and lets it slip once in every turn.
struct Team {
    nut: Box<[Four; NUT]>,
    bridge: Box<[Four; BRIDGE]>,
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
    roll: Four,
    grain: Four,
    slips: Four,
    dust: [u32; TEAM],
    /// What is on the way through one step: the waves that come back, the push on the bridge, and the grip of the hair.
    wave: [Four; 4],
    push: Four,
    down: Four,
    ahead: Four,
    half: Four,
    root: Four,
    pull: Four,
}

impl Team {
    fn new(seed: u32) -> Self {
        Self {
            nut: vec![[0.0; TEAM]; NUT].try_into().expect("as long as it says"),
            bridge: Box::new([[0.0; TEAM]; BRIDGE]),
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
        for k in 0..NUT {
            self.nut[self.at.wrapping_sub(k) % NUT][l] = saw(since - k as f32 / turn);
        }
        for k in 0..BRIDGE {
            self.bridge[self.at.wrapping_sub(k) % BRIDGE][l] = -saw(since + place - k as f32 / turn);
        }
        self.last[l] = Draw { open: 0.0, ..draw };
    }

    /// One block: the push of every string on its bridge.
    fn play(&mut self, draws: &[Draw; TEAM], steps: usize) -> [Four; BLOCK] {
        let mut bow: [Four; 4] = std::array::from_fn(|i| std::array::from_fn(|l| self.last[l].bow[i]));
        let by: [Four; 4] =
            std::array::from_fn(|i| std::array::from_fn(|l| (draws[l].bow[i] - bow[i][l]) / BLOCK as f32));
        let mut open: Four = std::array::from_fn(|l| self.last[l].open);
        let more: Four = std::array::from_fn(|l| (draws[l].open - open[l]) / BLOCK as f32);
        let mut now = Now {
            keep: [draws.map(|d| d.keep[0]), draws.map(|d| d.keep[1])],
            loss: draws.map(|d| d.loss),
            spin: draws.map(|d| TAU * 5.0 / d.bow[0]),
            slow: draws.map(|d| TAU * 0.12 / d.bow[0]),
            ..Now::default()
        };
        let lag = now.keep.map(|k| k.map(|k| 1.0 / k));
        let rough = draws.map(|d| d.rough);
        let share = 1.0 / steps as f32;
        let (nut, bridge, state) = (&mut *self.nut, &mut *self.bridge, &mut self.state);
        let mut out = [[0.0; TEAM]; BLOCK];
        for out in &mut out {
            for (bow, by) in bow.iter_mut().zip(&by) {
                for l in 0..TEAM {
                    bow[l] += by[l];
                }
            }
            let [turn, place, speed, weight] = &bow;
            for l in 0..TEAM {
                let mut d = state.dust[l];
                d ^= d << 13;
                d ^= d >> 17;
                d ^= d << 5;
                state.dust[l] = d;
                state.grain[l] += (d as i32 as f32 / i32::MAX as f32 - state.grain[l]) * 0.6;
            }
            now.speed = *speed;
            for l in 0..TEAM {
                now.grip[l] = weight[l] * (1.0 + rough[l] * state.grain[l]) * GIVE;
                now.soft[l] = 0.6 * speed[l] + 1e-9;
                now.part[0][l] = place[l] * turn[l] - lag[0][l];
                now.part[1][l] = (1.0 - place[l]) * turn[l] - lag[1][l];
            }
            for (far, part) in now.far.iter_mut().zip(&mut now.part) {
                for l in 0..TEAM {
                    // Added to so great a number, the part behind the point falls off.
                    let whole = (part[l].max(1.0) - 0.5) + SHIFT;
                    far[l] = whole.to_bits() - SHIFT.to_bits();
                    part[l] = part[l].max(1.0) - (whole - SHIFT);
                }
            }
            let mut sum = [0.0; TEAM];
            for _ in 0..steps {
                step(nut, bridge, self.at, state, &now);
                self.at = self.at.wrapping_add(1);
                for l in 0..TEAM {
                    sum[l] += state.push[l];
                }
            }
            for l in 0..TEAM {
                open[l] += more[l];
                out[l] = sum[l] * open[l] * share;
            }
        }
        self.last = *draws;
        out
    }
}

/// Eight million: a number this great has no part behind the point.
const SHIFT: f32 = 8_388_608.0;

/// The waves on four strings go one step further. Every small loop ends in something written down, because then the
/// compiler works out all four strings at once.
#[inline]
fn step(nut: &mut [Four; NUT], bridge: &mut [Four; BRIDGE], at: usize, state: &mut State, now: &Now) {
    for l in 0..TEAM {
        let i = at.wrapping_sub(now.far[0][l] as usize);
        state.wave[0][l] = bridge[i % BRIDGE][l];
        state.wave[1][l] = bridge[i.wrapping_sub(1) % BRIDGE][l];
        let i = at.wrapping_sub(now.far[1][l] as usize);
        state.wave[2][l] = nut[i % NUT][l];
        state.wave[3][l] = nut[i.wrapping_sub(1) % NUT][l];
    }
    for l in 0..TEAM {
        state.push[l] = state.wave[0][l] + (state.wave[1][l] - state.wave[0][l]) * now.part[0][l];
    }
    for l in 0..TEAM {
        state.dull[0][l] += (state.push[l] - state.dull[0][l]) * now.keep[0][l];
    }
    for l in 0..TEAM {
        let from_nut = state.wave[2][l] + (state.wave[3][l] - state.wave[2][l]) * now.part[1][l];
        state.dull[1][l] += (from_nut - state.dull[1][l]) * now.keep[1][l];
    }
    for l in 0..TEAM {
        state.rest[l] += (state.dull[1][l] - state.rest[l]) * now.slow[l];
    }
    for l in 0..TEAM {
        state.down[l] = state.dull[1][l] + (state.rest[l] - state.dull[1][l]) * now.loss[l];
    }
    // How much faster the hair is than the string would be without it. The hair holds up to a point. Then the string
    // slips, the less held the faster, and is only caught again when it is slow enough.
    for l in 0..TEAM {
        state.ahead[l] = now.speed[l] + state.dull[0][l] + state.down[l] + TWIST * state.roll[l];
    }
    for l in 0..TEAM {
        state.half[l] = now.soft[l] + 0.3 * now.grip[l] - state.ahead[l].abs();
    }
    for l in 0..TEAM {
        state.root[l] =
            state.half[l] * state.half[l] - 4.0 * now.soft[l] * (0.8 * now.grip[l] - state.ahead[l].abs());
    }
    for l in 0..TEAM {
        let caught = if state.root[l] < 0.0 { 0.0 } else { state.slips[l] };
        let caught = if state.half[l] < 0.0 { caught } else { 0.0 };
        state.slips[l] = if state.ahead[l].abs() > 0.8 * now.grip[l] { 1.0 } else { caught };
    }
    for l in 0..TEAM {
        let root = if state.root[l] > 0.0 { state.root[l] } else { 0.0 };
        let free = 0.5 * (root.sqrt() - state.half[l]);
        let free = if state.slips[l] > 0.5 { free } else { 0.0 };
        state.pull[l] = (state.ahead[l].abs() - free) * (1.0 / GIVE);
    }
    for l in 0..TEAM {
        state.pull[l] = state.pull[l].copysign(state.ahead[l]);
    }
    for l in 0..TEAM {
        state.roll[l] += (state.pull[l] - state.roll[l]) * now.spin[l];
    }
    let next = at.wrapping_add(1);
    let to = &mut bridge[next % BRIDGE];
    for l in 0..TEAM {
        to[l] = 0.5 * state.pull[l] - state.down[l];
    }
    let to = &mut nut[next % NUT];
    for l in 0..TEAM {
        to[l] = 0.5 * state.pull[l] - state.dull[0][l];
    }
}

/// All that stays the same for the few steps of one sample.
#[derive(Default)]
struct Now {
    /// The way to the bridge and back and to the finger and back, in whole steps and the part of one.
    far: [[u32; TEAM]; 2],
    part: [Four; 2],
    keep: [Four; 2],
    speed: Four,
    grip: Four,
    /// Speed at which the rosin has lost half its hold.
    soft: Four,
    spin: Four,
    slow: Four,
    loss: Four,
}

/// How easily a string rolls under the hair, and how easily it gives way in all, by swinging and by rolling.
const TWIST: f32 = 0.4;
const GIVE: f32 = 0.5 + TWIST;

/// Some tones of the wood: how each turns and fades from one sample to the next, how loud it is left and right, and where
/// it stood in the last two samples.
#[derive(Clone, Copy, Default)]
struct Tones {
    turn: [f32; LANES],
    fade: [f32; LANES],
    left: [f32; LANES],
    right: [f32; LANES],
    last: [f32; LANES],
    older: [f32; LANES],
}

/// The wood of one stand: tones that ring when the strings push them, each heard differently left and right.
struct Body {
    tones: [Tones; ROWS],
    push: [f32; 2],
    /// What is left of the quickest motion, which no single tone of the wood stands for.
    top: f32,
    bright: f32,
    dim: f32,
}

impl Body {
    fn new(build: &Build, rate: f32, place: f32, dice: &mut Noise) -> Self {
        let mut body = Self {
            tones: [Tones::default(); ROWS],
            push: [0.0; 2],
            top: 0.003,
            bright: 0.0,
            dim: 1.0 - (-TAU * 3500.0 / rate).exp(),
        };
        for (k, [f, q, db, wide]) in Self::tones(build, dice).into_iter().enumerate() {
            if f > rate * 0.42 {
                continue;
            }
            let (tones, l) = (&mut body.tones[k / LANES], k % LANES);
            let r = (-PI * f / q / rate).exp();
            tones.turn[l] = 2.0 * r * (TAU * f / rate).cos();
            tones.fade[l] = -r * r;
            // Neighbours push the air in or against each other, so there are valleys between the hills.
            let side = if wide > 0.2 && dice.draw() < 0.0 { -1.0 } else { 1.0 };
            let size = side * gain(db) * (1.0 - r * r) / 2.0;
            tones.left[l] = size * (1.0 - place).sqrt() * (1.0 + wide * dice.draw());
            tones.right[l] = size * place.sqrt() * (1.0 + wide * dice.draw());
        }
        body
    }

    /// The tones of one instrument: Hz, sharpness, dB, and how differently they go left and right.
    fn tones(build: &Build, dice: &mut Noise) -> Vec<[f32; 4]> {
        let mut tones: Vec<[f32; 4]> = build
            .wood
            .iter()
            .map(|&[hz, q, db]| [hz * (1.0 + 0.03 * dice.draw()), q, db + 1.5 * dice.draw() + 0.0, 0.15])
            .collect();
        // The open strings beside the one that is played ring along, softly.
        for open in build.open {
            for n in 1..=6 {
                let hz = open * n as f32 * (1.0 + 0.0008 * dice.draw());
                let secs = 1.9 / (1.0 + hz / 500.0);
                tones.push([hz, hz * secs * 0.455, -60.0 - 2.0 * n as f32, 0.15]);
            }
        }
        let [first, step] = build.crowd;
        let mut hz = first;
        while tones.len() < LANES * ROWS {
            let mute = 10.0 * (1.0 + (hz / build.mute / 1.0).powi(4)).log10() + 2.0 * (hz / first).log2();
            let q = (38.0 + 10.0 * dice.draw()) * 1.0;
            tones.push([hz, q, -5.0 + 5.0 * dice.draw() - mute, 0.6]);
            hz += step * (hz / first).sqrt() * (1.0 + 0.45 * dice.draw());
        }
        tones
    }

    /// How much of a steady tone comes out, as power, both ears together.
    fn power(&self, hz: f32, rate: f32) -> f32 {
        let (s, c) = (TAU * hz / rate).sin_cos();
        let (s2, c2) = (2.0 * s * c, c * c - s * s);
        let mut sum = [[0.0; 2]; 2];
        for (t, l) in self.tones.iter().flat_map(|t| (0..LANES).map(move |l| (t, l))) {
            // (1 - z^-2) / (1 - turn z^-1 - fade z^-2) on the unit circle
            let (nr, ni) = (1.0 - c2, s2);
            let (dr, di) = (1.0 - t.turn[l] * c - t.fade[l] * c2, t.turn[l] * s + t.fade[l] * s2);
            let d = dr * dr + di * di;
            for (e, ear) in sum.iter_mut().zip([t.left[l], t.right[l]]) {
                e[0] += ear * (nr * dr + ni * di) / d;
                e[1] += ear * (ni * dr - nr * di) / d;
            }
        }
        sum.iter().flatten().map(|x| x * x).sum()
    }

    fn play(&mut self, tone: &[f32; BLOCK], out: &mut Block) {
        // Summed in eight lanes for each ear until the end, or the machine would have to add one after the other.
        let mut ears = [[[0.0; LANES]; 2]; BLOCK];
        let mut push = [0.0; BLOCK];
        for (push, x) in push.iter_mut().zip(tone) {
            *push = x - self.push[1];
            self.push = [*x, self.push[0]];
        }
        for tones in &mut self.tones {
            for ([left, right], push) in ears.iter_mut().zip(push) {
                let mut y = [0.0; LANES];
                for l in 0..LANES {
                    y[l] = push + tones.turn[l] * tones.last[l] + tones.fade[l] * tones.older[l];
                }
                tones.older = tones.last;
                tones.last = y;
                for l in 0..LANES {
                    left[l] += y[l] * tones.left[l];
                    right[l] += y[l] * tones.right[l];
                }
            }
        }
        for ((o, [left, right]), push) in out.iter_mut().zip(ears).zip(push) {
            self.bright += (push - self.bright) * self.dim;
            let top = self.bright * self.top;
            *o = [o[0] + left.iter().sum::<f32>() + top, o[1] + right.iter().sum::<f32>() + top];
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
            width: mix(narrow, wide, own(2)) * 1.0,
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
        let alone = part.players == 1;
        let mut roll = |a: f32, b: f32| mix(a, b, 0.5 + 0.5 * self.dice.draw());
        self.late = if alone { 0.0 } else { roll(0.0, 0.04) };
        self.off = if alone { roll(-3.0, 3.0) } else { roll(-5.0, 5.0) + roll(-3.0, 3.0) };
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
    fn steer(&mut self, line: &Line, part: &Part, rate: f32, level: f32) -> Option<Draw> {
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
        self.sway += TAU * self.speed * (1.0 + 0.05 * hand + 0.0 * 0.12 * shake) * tick;
        if self.sway > PI {
            self.sway -= TAU;
        }
        let still = if bound { 0.35 } else { 0.0 };
        let width = self.width
            * (1.0 + 0.25 * hand + 0.0 * 0.25 * shake)
            * mix(still, 1.0, smooth((t - self.calm) / 0.7));
        let cents = self.off * (0.5 + 0.5 * (-t / 0.4).exp())
            + 2.0 * height
            + 0.0 * flutter
            + width * self.sway.sin();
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
        let strength = (line.strength(t) * (1.0 + 0.07 * weight + 0.0 * tremor)).max(0.02);
        let loud = level * self.own[0] * strength.powf(1.5) * start * turn * left;
        let firm = (strength * (start * turn).sqrt() + 0.05 * edge).clamp(0.0, 1.0);

        let steps = (FINE / rate).round().max(1.0);
        let fine = rate * steps;
        let place = mix(part.build.bow[0], part.build.bow[1], firm) + self.own[2] + 0.003 * edge;
        let speed = 2.0 * place * loud;
        let scratch = if bound { 1.0 } else { 1.0 + 2.0 * (-t / 0.12).exp() };
        let reach = mix(part.build.partials[0], part.build.partials[1], firm) * self.own[1] * hz * 1.0;
        Some(Draw {
            bow: [fine / hz, place, speed, speed / place * mix(1.7, 2.3, firm) * left],
            keep: [2.2, 1.0].map(|x| 1.0 - (-TAU * x * reach / fine).exp()),
            loss: 0.07 * (196.0 / hz).sqrt(),
            rough: 0.22 * scratch,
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

    /// Players listen to themselves: a note that the wood swallows is bowed a little more. This is how loud to play each
    /// half tone.
    fn even(part: &Part, stands: &[Body], rate: f32) -> Vec<f32> {
        // What the wood makes of a steady tone, as an ear hears it, ten times in every half tone from 20 Hz up.
        let wood: Vec<f32> = (0..960)
            .map(|i| {
                let hz = 20.0 * (i as f32 / 120.0).exp2();
                let ear = 1.0 / (1.0 + (90.0 / hz).powi(4)) * (1.0 + (hz / 1500.0).powi(2)).min(2.5);
                ear * stands.iter().map(|b| b.power(hz, rate)).sum::<f32>() / stands.len() as f32
            })
            .collect();
        let one = |key: usize| {
            let first = 120.0 * (Note::new(key as f32, 0.0, 0.0).hz() / 20.0).log2();
            let mut power = 0.0;
            for n in 1..40 {
                let size = (-(n as f32) / 14.0).exp() / n as f32;
                let at = (first + 120.0 * (n as f32).log2()).max(3.0) as usize;
                power += wood.get(at - 3..at + 4).map_or(0.0, |w| size * size * w.iter().sum::<f32>() / 7.0);
            }
            gain(part.level) * (0.01 / power.max(1e-9)).powf(0.4) / (part.players as f32).sqrt()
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
        self.notes.push(Held { line: Line { note: *note, from: None, age }, players, teams });
    }

    fn play(&mut self, out: &mut Block) {
        let mut tones = vec![[0.0; BLOCK]; self.stands.len()];
        let steps = (FINE / self.rate).round().max(1.0) as usize;
        for Held { line, players, teams } in &mut self.notes {
            line.age += BLOCK as f32 / self.rate;
            let k = line.note.key.clamp(0.0, 126.0);
            let level = mix(self.even[k as usize], self.even[k as usize + 1], k.fract());
            for (n, (four, team)) in players.chunks_mut(TEAM).zip(teams).enumerate() {
                let mut draws = team.last.map(|d| Draw { open: 0.0, ..d });
                for (l, p) in four.iter_mut().enumerate() {
                    if let Some(draw) = p.steer(line, self.part, self.rate, level) {
                        draws[l] = draw;
                        if !std::mem::replace(&mut p.awake, true) {
                            team.wake(l, draw, 0.4 + 0.4 * p.dice.draw());
                        }
                    }
                }
                let push = team.play(&draws, steps);
                for l in 0..four.len() {
                    for (t, p) in tones[usize::midpoint(n * TEAM, l)].iter_mut().zip(&push) {
                        *t += p[l];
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
            for body in &mut self.stands {
                for tones in &mut body.tones {
                    (tones.last, tones.older) = ([0.0; LANES], [0.0; LANES]);
                }
            }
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
    /// One viola alone.
    Viola ONE_VIOLA
    /// One cello alone.
    Cello ONE_CELLO
}

/// All of them together: every note goes to those who have it in their best range.
pub struct Strings([Section; 5]);

impl Strings {
    pub fn new(rate: f32) -> Self {
        Self([&DEEP, &LOW, &MIDDLE, &SECOND, &FIRST].map(|part| Section::new(part, rate)))
    }
}

impl Voice for Strings {
    fn note(&mut self, note: &Note, wait: usize) {
        if note.bound
            && let Some(s) = self.0.iter_mut().find_map(|s| s.before(note.key).is_some().then_some(s))
        {
            s.note(note, wait);
            return;
        }
        let who = [40.0, 55.0, 62.0, 69.0].iter().filter(|top| note.key >= **top).count();
        self.0[who].note(note, wait);
    }
    fn play(&mut self, out: &mut Block) {
        for s in self.0.iter_mut().filter(|s| !s.still()) {
            s.play(out);
        }
    }
    fn still(&self) -> bool {
        self.0.iter().all(Section::still)
    }
}
