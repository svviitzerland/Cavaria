//! The rooms the band plays in: a warm wooden hall, and a small wooden room for those who sit close.
//!
//! A sound comes back from single walls first, each time from another side and in another colour.
//! Then it is broken up into thousands of small ones, which go round between sixteen walls until
//! they have died away, the high tones first.

use super::band::{BLOCK, Block, Noise, gain};
use std::f32::consts::{PI, TAU};

const WALLS: usize = 16;
type Row = [f32; WALLS];

/// A first echo: ms after the sound, level in dB, side (-1 left, 1 right), and the Hz between which it comes back.
type Echo = (f32, f32, f32, [f32; 2]);

/// How a room is built.
pub struct Plan {
    echoes: [Echo; 8],
    /// The tail: ms before it begins, its level in dB, and the Hz between which it takes a sound in.
    wait: f32,
    tail: f32,
    takes: [f32; 2],
    /// Ms over which each step scatters a sound.
    scatter: [f32; 4],
    /// Ms from wall to wall.
    ways: Row,
    /// What the deepest tones lose in a second, in dB, and how much more that is well above so many Hz.
    ebb: f32,
    more: [(f32, f32); 3],
}

/// A wooden concert hall for quiet music. A sound has fallen by 60 dB after 2.6 s at 250 Hz, 2.2 s at 1 kHz, 1.3 s at 4 kHz.
pub const HALL: Plan = Plan {
    echoes: [
        (15.7, -8.0, 0.2, [180.0, 5200.0]),
        (21.3, -8.5, -0.85, [140.0, 4300.0]),
        (27.9, -9.5, 0.75, [150.0, 3800.0]),
        (33.1, -10.0, -0.3, [220.0, 2700.0]),
        (39.7, -10.5, 0.4, [160.0, 3200.0]),
        (45.1, -11.5, -0.95, [180.0, 2400.0]),
        (52.3, -12.5, 0.9, [200.0, 2100.0]),
        (59.9, -13.5, -0.1, [220.0, 1800.0]),
    ],
    wait: 23.0,
    tail: 0.0,
    takes: [110.0, 7000.0],
    scatter: [5.9, 16.3, 37.1, 71.9],
    ways: [
        47.9, 53.3, 58.1, 63.7, 67.1, 72.7, 78.9, 83.3, 88.7, 94.1, 99.7, 106.3, 112.1, 118.9, 127.3, 134.7,
    ],
    ebb: 85.9,
    more: [(26.0, -64.5), (930.0, 9.8), (11_391.0, 156.1)],
};

pub const ROOM: Plan = Plan {
    echoes: [
        (3.9, -9.0, -0.6, [250.0, 6500.0]),
        (5.3, -9.5, 0.7, [250.0, 6000.0]),
        (6.7, -10.0, 0.1, [300.0, 4800.0]),
        (8.3, -11.0, -0.9, [220.0, 4400.0]),
        (10.1, -11.5, 0.85, [260.0, 4000.0]),
        (12.7, -12.5, -0.3, [240.0, 3400.0]),
        (15.1, -13.5, 0.4, [280.0, 3000.0]),
        (18.7, -15.0, -0.7, [300.0, 2600.0]),
    ],
    wait: 5.0,
    tail: 0.0,
    takes: [170.0, 7500.0],
    scatter: [1.3, 3.1, 7.1, 13.7],
    ways: [9.1, 9.9, 10.7, 11.9, 12.7, 13.7, 14.9, 15.7, 16.9, 18.1, 19.3, 20.9, 22.1, 23.9, 25.3, 27.1],
    ebb: 327.3,
    more: [(25.0, -190.8), (1904.0, 61.1), (12_770.0, 529.2)],
};

/// The last moments of something. `at` is the first frame of the block being played.
struct Ring<T> {
    past: Vec<T>,
    at: usize,
}
impl<T: Copy + Default> Ring<T> {
    fn new(frames: usize) -> Self {
        Ring { past: vec![T::default(); (frames + 3 * BLOCK).next_power_of_two()], at: 0 }
    }
    /// The frame `t` of this block, `back` frames earlier.
    fn get(&self, t: usize, back: usize) -> T {
        self.past[(self.at + t).wrapping_sub(back) & (self.past.len() - 1)]
    }
    /// The same, `ahead` frames later.
    fn put(&mut self, t: usize, ahead: usize) -> &mut T {
        let mask = self.past.len() - 1;
        &mut self.past[(self.at + t + ahead) & mask]
    }
    fn next(&mut self) {
        self.at = (self.at + BLOCK) & (self.past.len() - 1);
    }
}

/// Share by which a filter with its edge at `hz` follows in every frame.
fn follow(hz: f32, rate: f32) -> f32 {
    1.0 - (-TAU * hz / rate).exp()
}
/// A smooth line through four points in a row, `t` of the way from the second to the third.
pub fn between([a, b, c, d]: [f32; 4], t: f32) -> f32 {
    b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))
}
/// Sends what comes from every wall to all walls, equally loud (a Hadamard matrix).
fn mix(v: &mut Row) {
    for half in [8, 4, 2, 1] {
        for pair in v.chunks_exact_mut(2 * half) {
            let (a, b) = pair.split_at_mut(half);
            for (a, b) in a.iter_mut().zip(b) {
                (*a, *b) = (*a + *b, *a - *b);
            }
        }
    }
    for x in v {
        *x *= 0.25;
    }
}

/// A band between two soft edges, sixteen side by side.
#[derive(Clone, Copy)]
struct Band {
    high: Row,
    low: Row,
    deep: Row,
    dull: Row,
}
impl Band {
    fn new(edges: impl Fn(usize) -> [f32; 2], rate: f32) -> Self {
        let edge = |n: usize| std::array::from_fn(|i| follow(edges(i)[n], rate));
        Band { high: edge(1), low: edge(0), deep: [0.0; WALLS], dull: [0.0; WALLS] }
    }
    fn pass(&mut self, v: &mut Row) {
        for i in 0..WALLS {
            self.dull[i] += (v[i] - self.dull[i]) * self.high[i];
            self.deep[i] += (self.dull[i] - self.deep[i]) * self.low[i];
            v[i] = self.dull[i] - self.deep[i];
        }
    }
}

/// Changes the level of everything above `hz`, for every wall by its own measure.
#[derive(Clone, Copy)]
struct Shelf {
    now: Row,
    last: Row,
    fall: Row,
    held: Row,
}
impl Shelf {
    fn new(hz: f32, db: Row, rate: f32) -> Self {
        let edge = (PI * hz.min(0.45 * rate) / rate).tan();
        let part = |n: usize| {
            db.map(|db| {
                let root = gain(db / 2.0);
                let (up, down) = (root / edge, 1.0 / (root * edge));
                [1.0 + up, 1.0 - up, down - 1.0][n] / (1.0 + down)
            })
        };
        Shelf { now: part(0), last: part(1), fall: part(2), held: [0.0; WALLS] }
    }
    fn pass(&mut self, v: &mut Row) {
        for i in 0..WALLS {
            let y = self.now[i] * v[i] + self.held[i];
            self.held[i] = self.last[i] * v[i] + self.fall[i] * y;
            v[i] = y;
        }
    }
}

/// One step that breaks up a sound: every way in is held back by its own time, then goes to all ways out.
struct Scatter {
    past: Ring<Row>,
    late: [usize; WALLS],
    sign: Row,
}

/// The way of an echo to one ear: frames until it is there and level, from the left and from the right.
type Way = [(usize, f32); 2];

pub struct Room {
    /// What was sent here. Later frames wait for their time.
    sent: Ring<[f32; 2]>,
    /// Of the first echoes the ways to both ears, one after the other.
    echoes: [Way; WALLS],
    colour: Band,
    wait: usize,
    tail: f32,
    takes: Band,
    scatter: [Scatter; 4],
    walls: Ring<Row>,
    ways: Row,
    /// The walls sway a little, so that no tone finds one it can ring with: turn, turns in a block and reach.
    sway: [[f32; 3]; WALLS],
    ebb: Row,
    more: [Shelf; 3],
    /// What the two ears hear differently in the deep. It is taken out.
    apart: f32,
    deep: f32,
    /// Blocks since something came in.
    idle: usize,
    rest: usize,
}

/// Most frames that a sound may be sent ahead of its time, in seconds.
pub const AHEAD: f32 = 0.05;
/// Far below hearing. It keeps the filters from counting ever smaller numbers, which is slow.
const TINY: f32 = 1e-18;
/// How far a swaying wall bends a tone, as a share of its height.
const BEND: f32 = 0.0003;

impl Room {
    pub fn new(plan: &Plan, rate: f32) -> Self {
        let frames = |ms: f32| (ms * rate / 1000.0).round();
        let chance = |n: usize| Noise::fixed(n as u32);
        let ways = plan.ways.map(|ms| prime(frames(ms) as usize) as f32);
        let step = |s: usize| Scatter {
            past: Ring::new(frames(plan.scatter[s]) as usize),
            late: std::array::from_fn(|i| {
                (frames(plan.scatter[s]) * (i as f32 + chance(97 * s + i)) / WALLS as f32) as usize
            }),
            sign: std::array::from_fn(|i| if chance(500 + 97 * s + i) < 0.5 { -1.0 } else { 1.0 }),
        };
        // An echo from the left comes sooner to the left ear, and sooner from what sits on the left.
        let echo = |n: usize| {
            let ((ms, db, side, _), ear) = (plan.echoes[n / 2], if n.is_multiple_of(2) { -1.0 } else { 1.0 });
            [-1.0, 1.0].map(|from: f32| {
                let late = ms * (1.0 - 0.13 * side * from) - 0.3 * side * ear;
                (frames(late) as usize, gain(db - 6.0 + 3.5 * side * ear + 2.0 * side * from))
            })
        };
        let more = |s: usize| Shelf::new(plan.more[s].0, ways.map(|w| -plan.more[s].1 * w / rate), rate);
        Room {
            sent: Ring::new(frames(100.0 + 1000.0 * AHEAD) as usize),
            echoes: std::array::from_fn(echo),
            colour: Band::new(|n| plan.echoes[n / 2].3, rate),
            wait: frames(plan.wait) as usize,
            tail: gain(plan.tail),
            takes: Band::new(|_| plan.takes, rate),
            scatter: std::array::from_fn(step),
            walls: Ring::new(ways[WALLS - 1] as usize + BLOCK),
            ways,
            sway: std::array::from_fn(|i| {
                let hz = 0.11 + 0.035 * i as f32;
                let reach = if i % 2 == 0 { BEND * rate / (TAU * hz) } else { 0.0 };
                [chance(900 + i), hz * BLOCK as f32 / rate, reach]
            }),
            ebb: ways.map(|w| gain(-plan.ebb * w / rate)),
            more: std::array::from_fn(more),
            apart: 0.0,
            deep: follow(170.0, rate),
            idle: usize::MAX / 2,
            rest: (110.0 / (plan.ebb + plan.more[0].1) * rate) as usize / BLOCK,
        }
    }
    /// Sends a block here, to be heard so many frames from now.
    pub fn send(&mut self, sound: &Block, level: f32, ahead: usize) {
        self.idle = 0;
        for (t, s) in sound.iter().enumerate() {
            let to = self.sent.put(t, ahead);
            to[0] += s[0] * level;
            to[1] += s[1] * level;
        }
    }
    /// Adds what the room gives back in this block.
    pub fn play(&mut self, out: &mut Block) {
        self.idle += 1;
        if self.idle > self.rest {
            return;
        }
        let mut rows = self.arrive();
        for (t, (row, out)) in rows.iter_mut().zip(out).enumerate() {
            self.first(t, out);
            for shelf in &mut self.more {
                shelf.pass(row);
            }
            let new = self.enter(t);
            row.iter_mut().zip(self.ebb).for_each(|(r, e)| *r *= e);
            let ears = EARS.map(|signs| {
                let mut four = [0.0; 4];
                for i in 0..WALLS {
                    four[i % 4] += (row[i] + new[i]) * signs[i];
                }
                four[0] + four[1] + four[2] + four[3]
            });
            mix(row);
            row.iter_mut().zip(new).for_each(|(r, n)| *r += n);
            *self.walls.put(t, 0) = *row;
            let half = (ears[0] - ears[1]) * 0.5;
            self.apart += (half - self.apart) * self.deep;
            out[0] += (ears[0] - self.apart) * self.tail;
            out[1] += (ears[1] + self.apart) * self.tail;
        }
        self.walls.next();
        self.scatter.iter_mut().for_each(|s| s.past.next());
        self.sent.next();
        // The frames furthest ahead are the oldest: they begin anew.
        for t in 0..BLOCK {
            let far = self.sent.past.len() / 2;
            *self.sent.put(t, far) = [0.0; 2];
        }
    }
    /// What comes from every wall during this block.
    fn arrive(&mut self) -> [Row; BLOCK] {
        let mut rows = [[0.0; WALLS]; BLOCK];
        for (i, [turn, speed, reach]) in self.sway.iter_mut().enumerate() {
            if *reach == 0.0 {
                let back = self.ways[i] as usize;
                for (t, row) in rows.iter_mut().enumerate() {
                    row[i] = self.walls.get(t, back)[i];
                }
                continue;
            }
            let from = self.ways[i] + *reach * (TAU * *turn).sin();
            *turn = (*turn + *speed).fract();
            let step = (self.ways[i] + *reach * (TAU * *turn).sin() - from) / BLOCK as f32;
            for (t, row) in rows.iter_mut().enumerate() {
                let back = from + step * t as f32;
                let (n, part) = (back as usize, back.fract());
                row[i] = between([n - 1, n, n + 1, n + 2].map(|n| self.walls.get(t, n)[i]), part);
            }
        }
        rows
    }
    /// The first echoes.
    fn first(&mut self, t: usize, out: &mut [f32; 2]) {
        let from = |(back, level): (usize, f32), side: usize| self.sent.get(t, back)[side] * level;
        let mut row = self.echoes.map(|[l, r]| from(l, 0) + from(r, 1) + TINY);
        self.colour.pass(&mut row);
        for pair in row.as_chunks::<2>().0 {
            out[0] += pair[0];
            out[1] += pair[1];
        }
    }
    /// What comes in new, broken up.
    fn enter(&mut self, t: usize) -> Row {
        let new = self.sent.get(t, self.wait);
        let mut row = std::array::from_fn(|i| new[i % 2] * 0.353_553 + TINY);
        self.takes.pass(&mut row);
        for s in &mut self.scatter {
            *s.past.put(t, 0) = row;
            row = std::array::from_fn(|i| s.past.get(t, s.late[i])[i] * s.sign[i]);
            mix(&mut row);
        }
        row
    }
}

/// How the two ears hear the walls. Every wall counts for one ear only, so the room is wide. The signs are such
/// that `mix` sends what one ear hears on to the other: no ear hears the same thing twice after one way.
const EARS: [Row; 2] = {
    let mut ears = [[0.0; WALLS]; 2];
    let mut i = 0;
    while i < WALLS {
        let turned = (i ^ (i & i >> 1) ^ (i >> 2 & i >> 3)) & 1 == 1;
        ears[(i ^ i >> 1 ^ i >> 2 ^ i >> 3) & 1][i] = if turned { -0.5 } else { 0.5 };
        i += 1;
    }
    ears
};

/// The next prime number, so that the ways share no factor.
fn prime(from: usize) -> usize {
    let whole = |n: &usize| (2..=n.isqrt()).all(|d| !n.is_multiple_of(d));
    (from..2 * from).find(whole).unwrap_or(from)
}
