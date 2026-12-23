//! The plucked and the bright ones of the band: a nylon guitar, a harp and a celesta.
//!
//! A string is told by its partials: each is a point that turns and shrinks, so it has exactly the height and the length
//! of life it should have, at every rate. How fast a partial dies is worked out from what is known of the string (inner
//! friction, stiffness, air) and from the wood it hangs on: where the body answers strongly, the string gives its strength
//! away faster and is louder. That gives every note its own colour, as on a real instrument.

use super::band::{BLOCK, Block, Noise, Note, Voice, gain};
use std::f32::consts::{PI, TAU};

/// Ways in which a string can shake the wood: the body has its own answer to each.
const WAYS: usize = 4;
type Ways = [f32; WAYS];
type Bus = [[f32; BLOCK]; WAYS];

/// Eight partials side by side.
#[derive(Clone, Copy)]
#[repr(align(32))]
struct Eight {
    re: [f32; 8],
    im: [f32; 8],
    /// The turn in one sample, already shrunk by the loss.
    cos: [f32; 8],
    sin: [f32; 8],
    /// How much a push moves it.
    push: [f32; 8],
    /// The angle of the turn, for bending.
    angle: [f32; 8],
}

impl Eight {
    const NONE: Self =
        Self { re: [0.0; 8], im: [0.0; 8], cos: [0.0; 8], sin: [0.0; 8], push: [0.0; 8], angle: [0.0; 8] };

    /// The turn while the string is bent by a small share of its height.
    fn bent(&self, bend: f32) -> ([f32; 8], [f32; 8]) {
        let (mut c, mut s) = (self.cos, self.sin);
        if bend != 0.0 {
            for i in 0..8 {
                let a = self.angle[i] * bend;
                let b = 1.0 - 0.5 * a * a;
                c[i] = self.cos[i] * b - self.sin[i] * a;
                s[i] = self.sin[i] * b + self.cos[i] * a;
            }
        }
        (c, s)
    }

    fn driven(&mut self, bend: f32, drive: &[f32; BLOCK], out: &mut [[f32; 8]; BLOCK]) {
        let (c, s) = self.bent(bend);
        let (mut re, mut im, push) = (self.re, self.im, self.push);
        for (d, o) in drive.iter().zip(out.iter_mut()) {
            for i in 0..8 {
                let r = re[i] * c[i] - im[i] * s[i] + d * push[i];
                im[i] = re[i] * s[i] + im[i] * c[i];
                re[i] = r;
                o[i] += im[i];
            }
        }
        (self.re, self.im) = (re, im);
    }

    fn free(&mut self, bend: f32, out: &mut [[f32; 8]; BLOCK]) {
        let (c, s) = self.bent(bend);
        let (mut re, mut im) = (self.re, self.im);
        for o in out.iter_mut() {
            for i in 0..8 {
                let r = re[i] * c[i] - im[i] * s[i];
                im[i] = re[i] * s[i] + im[i] * c[i];
                re[i] = r;
                o[i] += im[i];
            }
        }
        (self.re, self.im) = (re, im);
    }

    fn size(&self) -> f32 {
        self.re.iter().chain(&self.im).fold(0.0, |m, v| m.max(v.abs()))
    }
}

/// One partial as it is ordered: height, loss (1/s) and size.
#[derive(Clone, Copy)]
struct Partial {
    hz: f32,
    loss: f32,
    size: f32,
}

/// The partials of one string in one plane, or of one plate, low ones first. The high ones die first and are left out then.
#[derive(Default)]
struct Tones {
    set: Vec<Eight>,
    live: usize,
}

impl Tones {
    fn put(&mut self, parts: &[Partial], rate: f32) {
        self.set.clear();
        self.live = parts.len().div_ceil(8);
        for chunk in parts.chunks(8) {
            let mut e = Eight::NONE;
            for (i, p) in chunk.iter().enumerate() {
                let angle = TAU * p.hz / rate;
                let shrink = (-p.loss / rate).exp();
                let (s, c) = angle.sin_cos();
                (e.cos[i], e.sin[i], e.angle[i]) = (shrink * c, shrink * s, angle);
                // So that a steady push of 1 bends the string by `size`, and it swings as wide when it is let go.
                let (a, b) = (1.0 - e.cos[i], e.sin[i]);
                e.push[i] = p.size * (0.5 * angle).cos() * (a * a + b * b) / b;
            }
            self.set.push(e);
        }
    }

    /// Bent by a steady push of 1, as a finger does before it lets go. Gives the force of all partials together.
    fn draw(&mut self) -> f32 {
        let mut sum = 0.0;
        for e in &mut self.set {
            for i in 0..8 {
                let (a, b) = (1.0 - e.cos[i], e.sin[i]);
                let d = e.push[i] / (a * a + b * b).max(1e-12);
                (e.re[i], e.im[i]) = (a * d, b * d);
                sum += e.im[i];
            }
        }
        sum
    }

    /// The next block, summed up. `drive` is the push, if there still is one.
    fn ring(&mut self, bend: f32, drive: Option<&[f32; BLOCK]>) -> [f32; BLOCK] {
        let mut wide = [[0.0; 8]; BLOCK];
        for e in &mut self.set[..self.live] {
            match drive {
                Some(d) => e.driven(bend, d, &mut wide),
                None => e.free(bend, &mut wide),
            }
        }
        wide.map(|w| (w[0] + w[4]) + (w[1] + w[5]) + (w[2] + w[6]) + (w[3] + w[7]))
    }

    /// Leaves out what nobody hears any more. Numbers that shrink for ever would also cost much time.
    fn tidy(&mut self, floor: f32) {
        for e in &mut self.set[..self.live] {
            for i in 0..8 {
                if e.re[i].abs() + e.im[i].abs() < 0.1 * floor {
                    (e.re[i], e.im[i]) = (0.0, 0.0);
                }
            }
        }
        while self.live > 0 && self.set[self.live - 1].size() < floor {
            self.live -= 1;
        }
    }

    /// Something soft lies on it from now on: `loss` for all, and `high` more for every kHz.
    fn damp(&mut self, loss: f32, high: f32, rate: f32) {
        for e in &mut self.set[..self.live] {
            for i in 0..8 {
                let khz = e.angle[i] * rate / TAU / 1000.0;
                let k = (-(loss + high * khz) / rate).exp();
                e.cos[i] *= k;
                e.sin[i] *= k;
            }
        }
    }
}

/// One way the wood swings: height, how long (Q), what moves it, and how the two microphones hear it (a turn each).
#[derive(Clone, Copy)]
struct Mode {
    hz: f32,
    q: f32,
    take: Ways,
    left: [f32; 2],
    right: [f32; 2],
}

/// How strongly the wood gives way at one height, for a string that shakes it in the given ways: the part in step with
/// the force, which costs the string its strength, and the part out of step, which bends its height a little.
fn gives(modes: &[Mode], hz: f32, ways: &Ways) -> (f32, f32) {
    let w = TAU * hz;
    modes.iter().fold((0.0, 0.0), |(re, im), m| {
        let k: f32 = m.take.iter().zip(ways).map(|(a, b)| a * b).sum();
        let wk = TAU * m.hz;
        let (a, b) = (wk * wk - w * w, w * wk / m.q);
        let d = k * k * w / (a * a + b * b);
        (re + d * b, im + d * a)
    })
}

/// How loud both microphones hear a steady force of 1 at one height (power).
fn heard(modes: &[Mode], hz: f32, ways: &Ways) -> f32 {
    let w = TAU * hz;
    let mut sum = [[0.0f32; 2]; 2];
    for m in modes {
        let k: f32 = m.take.iter().zip(ways).map(|(a, b)| a * b).sum();
        let wk = TAU * m.hz;
        let (a, b) = (wk * wk - w * w, w * wk / m.q);
        let d = -w * w * k / (a * a + b * b);
        let (re, im) = (d * a, -d * b);
        for (o, g) in sum.iter_mut().zip([m.left, m.right]) {
            o[0] += re * g[0] + im * g[1];
            o[1] += im * g[0] - re * g[1];
        }
    }
    sum.iter().map(|o| 0.5 * (o[0] * o[0] + o[1] * o[1])).sum()
}

/// How loud a note will be, let go with this push: what a player knows of their instrument. A note that rings on is louder
/// than one that is gone at once, so what counts is the first second and a half of the partials in both planes.
fn loudness(modes: &[Mode], planes: [(&[Partial], &Ways); 2], push: &[f32], rate: f32) -> f32 {
    let power = |(p, ways): (&Partial, &Ways)| {
        let turn = TAU * p.hz / rate;
        let (mut re, mut im, mut last) = (0.0, 0.0, 1.0);
        for (i, v) in push.iter().chain(&[0.0]).enumerate() {
            let (s, c) = (turn * i as f32).sin_cos();
            re += (v - last) * c;
            im += (v - last) * s;
            last = *v;
        }
        // The ear hears little below 200 Hz and a bit more above 1.5 kHz.
        let ear = (p.hz * p.hz / (p.hz * p.hz + 40_000.0)).powi(2) * (1.0 + 1.5 * p.hz / (p.hz + 1500.0));
        let rings = (1.0 - (-3.0 * p.loss).exp()) / (3.0 * p.loss);
        (re * re + im * im) * p.size * p.size * heard(modes, p.hz, ways) * ear * rings
    };
    let parts = planes.iter().flat_map(|(parts, ways)| parts.iter().take(14).map(move |p| (p, *ways)));
    parts.map(power).sum::<f32>().sqrt()
}

/// Eight modes of the wood side by side.
#[derive(Clone, Copy)]
#[repr(align(32))]
struct Plank {
    re: [f32; 8],
    im: [f32; 8],
    cos: [f32; 8],
    sin: [f32; 8],
    take: [[f32; 8]; WAYS],
    left: [[f32; 8]; 2],
    right: [[f32; 8]; 2],
}

/// The body: it is moved by changes of force and gives what the microphones hear.
struct Wood {
    planks: Vec<Plank>,
}

impl Wood {
    fn new(modes: &[Mode], loud: f32, rate: f32) -> Self {
        let planks = modes.chunks(8).map(|chunk| {
            let z = [0.0; 8];
            let mut p = Plank { re: z, im: z, cos: z, sin: z, take: [z; WAYS], left: [z; 2], right: [z; 2] };
            for (i, m) in chunk.iter().enumerate().filter(|(_, m)| m.hz < 0.46 * rate) {
                let shrink = (-PI * m.hz / m.q / rate).exp();
                let (s, c) = (TAU * m.hz / rate).sin_cos();
                (p.cos[i], p.sin[i]) = (shrink * c, shrink * s);
                for w in 0..WAYS {
                    p.take[w][i] = m.take[w];
                }
                for k in 0..2 {
                    p.left[k][i] = m.left[k] * loud;
                    p.right[k][i] = m.right[k] * loud;
                }
            }
            p
        });
        Self { planks: planks.collect() }
    }

    fn play(&mut self, bus: &Bus, out: &mut Block) {
        for p in &mut self.planks {
            let (mut re, mut im, cos, sin, take) = (p.re, p.im, p.cos, p.sin, p.take);
            let ([lr, li], [rr, ri]) = (p.left, p.right);
            for (t, o) in out.iter_mut().enumerate() {
                let f = [bus[0][t], bus[1][t], bus[2][t], bus[3][t]];
                let (mut l, mut r) = ([0.0; 8], [0.0; 8]);
                for i in 0..8 {
                    let force = f[0] * take[0][i] + f[1] * take[1][i] + f[2] * take[2][i] + f[3] * take[3][i];
                    let x = re[i] * cos[i] - im[i] * sin[i] + force;
                    im[i] = re[i] * sin[i] + im[i] * cos[i];
                    re[i] = x;
                    l[i] = x * lr[i] + im[i] * li[i];
                    r[i] = x * rr[i] + im[i] * ri[i];
                }
                o[0] += (l[0] + l[4]) + (l[1] + l[5]) + (l[2] + l[6]) + (l[3] + l[7]);
                o[1] += (r[0] + r[4]) + (r[1] + r[5]) + (r[2] + r[6]) + (r[3] + r[7]);
            }
            for i in 0..8 {
                let heard = re[i].abs() + im[i].abs() > 1e-9;
                (p.re[i], p.im[i]) = if heard { (re[i], im[i]) } else { (0.0, 0.0) };
            }
        }
    }

    fn size(&self) -> f32 {
        self.planks.iter().flat_map(|p| p.re.iter().chain(&p.im)).fold(0.0, |m, v| m.max(v.abs()))
    }
}

/// One string in motion: its two planes, the finger that lets it go, and how long it may ring.
#[derive(Default)]
struct Strand {
    key: f32,
    /// How firmly it was struck.
    touch: f32,
    up: Tones,
    side: Tones,
    /// The push of the finger, sample by sample.
    push: Vec<f32>,
    /// Samples since it began.
    age: usize,
    /// Samples until the hand takes it off.
    hold: usize,
    /// Nobody presses it down.
    open: bool,
    /// Which ways of the wood each plane shakes.
    ways: [Ways; 2],
    /// Force on the wood before the finger lets go.
    drawn: [f32; 2],
    /// How far a warm hand bends it, and how much the first swing stretches it, as shares of the height.
    sway: f32,
    stretch: f32,
    /// How much the pull of the stretched string itself moves the wood.
    slant: f32,
    skin: Skin,
}

impl Strand {
    fn bend(&self, rate: f32) -> f32 {
        let t = self.age as f32 / rate;
        let grown = ((t - 0.35) / 0.5).clamp(0.0, 1.0);
        self.sway * grown * grown * (TAU * (4.6 + 0.3 * (t * 0.9).sin()) * t).sin()
            + self.stretch * (-t * 5.0).exp()
    }

    /// Adds its force on the wood to the bus. `last` is where the bus stood one sample before.
    fn ring(&mut self, rate: f32, bus: &mut Bus, last: &mut Ways) {
        let bend = self.bend(rate);
        let mut push = [0.0; BLOCK];
        let drive = (self.age < self.push.len()).then(|| {
            let rest = &self.push[self.age..];
            let n = rest.len().min(BLOCK);
            push[..n].copy_from_slice(&rest[..n]);
            &push
        });
        for (k, tones) in [&mut self.up, &mut self.side].into_iter().enumerate() {
            let mut sum = tones.ring(bend, drive);
            if self.slant > 0.0 && k == 0 {
                for v in &mut sum {
                    *v += self.slant * (*v * *v - self.drawn[0] * self.drawn[0]);
                }
            }
            for w in 0..WAYS {
                let g = self.ways[k][w];
                if g == 0.0 {
                    continue;
                }
                if self.age == 0 {
                    last[w] += g * self.drawn[k];
                }
                for (b, s) in bus[w].iter_mut().zip(&sum) {
                    *b += g * s;
                }
            }
        }
        self.age += BLOCK;
        if (self.age / BLOCK).is_multiple_of(16) {
            self.up.tidy(QUIET);
            self.side.tidy(QUIET);
        }
    }

    fn damp(&mut self, loss: f32, high: f32, rate: f32) {
        self.up.damp(loss, high, rate);
        self.side.damp(loss, high, rate);
        self.hold = usize::MAX;
    }

    /// True once, when the hand comes off.
    fn ends(&mut self) -> bool {
        if self.hold == usize::MAX {
            return false;
        }
        self.hold = self.hold.saturating_sub(BLOCK);
        self.hold == 0
    }

    /// Is it at rest? What its stretched wire still held on the wood goes out of `last` then, so that the wood feels no jerk.
    fn rests(&self, last: &mut Ways) -> bool {
        let still = self.up.live == 0 && self.side.live == 0;
        if still {
            let held = self.slant * self.drawn[0] * self.drawn[0];
            last.iter_mut().zip(self.ways[0]).for_each(|(l, g)| *l += g * held);
        }
        still
    }
}

/// The skin of a finger: it lands on the string, holds it for a moment and slides off.
#[derive(Default)]
struct Skin {
    size: f32,
    land: f32,
    leave: f32,
    band: [f32; 2],
    /// How much of it goes straight into the air, not through the wood.
    air: f32,
    state: [f32; 3],
    /// The string swings along itself too: a short tick, far above the note (Hz).
    along: f32,
    tick: [[f32; 2]; 3],
    age: usize,
}

impl Skin {
    /// Adds it as change of force. `wait` samples pass before the finger lands.
    fn rub(&mut self, noise: &mut Noise, rate: f32, bus: &mut Bus, out: &mut Block) {
        let end = self.leave + 0.075;
        if self.age as f32 / rate > end || self.size == 0.0 {
            return;
        }
        let k = self.band.map(|hz| 1.0 - (-TAU * hz / rate).exp());
        let kh = 1.0 - (-TAU * 6000.0 / rate).exp();
        let louder = self.size * (rate / 48_000.0).sqrt();
        let ticks: [[f32; 3]; 3] = std::array::from_fn(|n| {
            let hz = self.along * (n as f32 + 1.0);
            let shrink = (-PI * hz / 32.0 / rate).exp();
            let (s, c) = (TAU * hz / rate).sin_cos();
            let open = if hz > 0.0 && hz < 0.4 * rate { 0.03 / (1.0 + n as f32) } else { 0.0 };
            [shrink * c, shrink * s, open]
        });
        for i in 0..BLOCK {
            let t = (self.age + i) as f32 / rate;
            let land = if t > self.land {
                (-(t - self.land) / 0.0022).exp() * ((t - self.land) / 0.0006).min(1.0)
            } else {
                0.0
            };
            let off = t - self.leave;
            let slide = if off < 0.0 {
                0.12 * f32::from(u8::from(t > self.land)) + (off / 0.0022).exp()
            } else {
                (-off / 0.0030).exp()
            };
            let n = noise.draw() * louder * (0.30 * land + slide);
            self.state[0] += (n - self.state[0]) * k[1];
            self.state[1] += (self.state[0] - self.state[1]) * k[0];
            let mut v = self.state[0] - self.state[1];
            let rubbed = v;
            for (z, [c, s, open]) in self.tick.iter_mut().zip(&ticks) {
                *z = [z[0] * c - z[1] * s + rubbed * open, z[0] * s + z[1] * c];
                v += z[0];
            }
            bus[0][i] += v;
            bus[1][i] += 0.5 * v;
            // What goes straight from the finger into the air.
            self.state[2] += (n - self.state[2]) * kh;
            let air = (n - self.state[2]) * self.air;
            out[i][0] += air * 0.9;
            out[i][1] += air;
        }
        self.age += BLOCK;
    }
}

/// What is too soft to be heard, next to a usual note of size 1.
const QUIET: f32 = 3e-6;

/// How hard a touch is: 0.5 is 1.
fn force(touch: f32) -> f32 {
    (touch.clamp(0.02, 1.2) / 0.5).powf(1.8)
}

/// Strings that nobody plays, moved by the others through the wood.
struct Echoes {
    strings: Vec<Tones>,
}

impl Echoes {
    fn play(&mut self, moved: &[f32; BLOCK], free: impl Fn(usize) -> bool, bus: &mut [f32; BLOCK]) {
        for (i, s) in self.strings.iter_mut().enumerate() {
            if !free(i) {
                // A hand lies on it.
                for e in &mut s.set {
                    e.re.iter_mut().chain(&mut e.im).for_each(|v| *v *= 0.93);
                }
                continue;
            }
            for (b, v) in bus.iter_mut().zip(s.ring(0.0, Some(moved))) {
                *b += v;
            }
        }
    }
    fn size(&self) -> f32 {
        self.strings.iter().flat_map(|s| &s.set).fold(0.0, |m, e| m.max(e.size()))
    }
}

/// Turns force into change of force, block after block, and remembers where it stood.
fn changes(bus: &mut Bus, last: &mut Ways) {
    for (b, l) in bus.iter_mut().zip(last) {
        for v in b.iter_mut() {
            let now = *v;
            *v = now - *l;
            *l = now;
        }
    }
}

/// A fixed series of small differences, from -1 to 1: no two notes are alike, and every time is the same.
fn differs(count: u32, what: u32) -> f32 {
    Noise::fixed(count.wrapping_mul(16).wrapping_add(what)) * 2.0 - 1.0
}

/// Nothing made of wood is in tune to the last cent: every key of an instrument is off by its own small amount, for good.
fn off_tune(key: f32, what: u32, cents: f32) -> f32 {
    (cents * differs(key.round() as u32 + what, 0) / 1200.0).exp2()
}

/// How flesh lets a string go: it slips, slowly at first, and is gone after a few milliseconds. What is higher than `soft`
/// (Hz) hardly gets into the string that way. `rub` is the skin on the string. The push stands at 1 for `wait` samples.
fn finger(push: &mut Vec<f32>, wait: usize, soft: f32, rub: f32, noise: &mut Noise, rate: f32) {
    push.clear();
    push.resize(wait, 1.0);
    let k = (-TAU * soft / rate).exp();
    let (mut one, mut two, mut a, mut b) = (1.0f32, 1.0f32, 0.0, 0.0);
    let (ka, kb) = (1.0 - (-TAU * 4500.0 / rate).exp(), 1.0 - (-TAU * 900.0 / rate).exp());
    let louder = rub * (rate / 48_000.0).sqrt();
    while two > 1e-4 {
        one *= k;
        let before = two;
        two = one + (two - one) * k;
        a += (noise.draw() - a) * ka;
        b += (a - b) * kb;
        push.push(two + louder * (a - b) * (before - two) / (1.0 - k));
    }
}

// ---------------------------------------------------------------------------------------------------------- the guitar

/// A string of the guitar as measured on good nylon sets: open key, pull (N), weight (kg/m), stiffness (N m2), and what
/// takes its strength: inner friction, friction in bending, air (1/s).
struct Gut {
    key: f32,
    pull: f32,
    weight: f32,
    stiff: f32,
    inner: f32,
    bending: f32,
    air: f32,
}

const fn gut(key: f32, pull: f32, weight: f32, stiff: f32, inner: f32, bending: f32, air: f32) -> Gut {
    Gut { key, pull, weight, stiff, inner, bending, air }
}

const GUITAR: [Gut; 6] = [
    gut(40.0, 71.6, 6.24e-3, 57e-6, 13e-5, 2.0e-2, 2.0),
    gut(45.0, 73.9, 3.61e-3, 40e-6, 15e-5, 2.5e-2, 1.8),
    gut(50.0, 71.2, 1.95e-3, 51e-6, 15e-5, 2.0e-2, 1.8),
    gut(55.0, 58.3, 0.90e-3, 310e-6, 14e-5, 2.0e-2, 1.7),
    gut(59.0, 53.4, 0.52e-3, 160e-6, 40e-5, 2.0e-2, 1.2),
    gut(64.0, 70.3, 0.38e-3, 130e-6, 40e-5, 2.4e-2, 1.5),
];
/// Seconds from the finger's landing to the sound: a note of the guitar speaks that much later than it is told.
pub const LANDS: f32 = 0.009;
/// Free length of a guitar string in metres.
const SCALE: f32 = 0.65;

/// The first modes of a guitar, each with its known shape: height, Q, how it is moved by all strings together, by the outer
/// strings against each other, by a swing along the top, how loud, and how much louder on the left than on the right.
const GUITAR_LOW: [[f32; 7]; 11] = [
    [101.5, 20.0, 1.10, 0.05, 0.12, -1.60, 0.05],
    [190.5, 15.0, 2.30, 0.20, 0.40, 1.00, 0.04],
    [234.0, 20.0, 1.40, 0.25, 0.30, -0.90, -0.10],
    [273.0, 24.0, 0.45, 1.45, 0.55, 0.60, 1.60],
    [338.0, 22.0, 1.00, 0.35, 0.45, 0.70, -0.30],
    [389.0, 25.0, 1.20, 0.30, 0.50, -0.80, 0.25],
    [447.0, 27.0, 0.75, 1.20, 0.45, 0.70, 0.70],
    [506.0, 27.0, 1.10, 0.40, 0.40, 0.75, -0.35],
    [556.0, 29.0, 1.60, 0.35, 0.50, -0.80, 0.20],
    [607.0, 30.0, 1.20, 0.70, 0.40, 0.65, 0.60],
    [652.0, 31.0, 1.40, 0.50, 0.50, -0.55, -0.40],
];

fn guitar_wood() -> Vec<Mode> {
    let mut modes: Vec<Mode> = GUITAR_LOW
        .iter()
        .map(|m| Mode {
            hz: m[0],
            q: m[1],
            take: [m[2], m[3], m[4], 0.0],
            left: [m[5] * (1.0 + 0.5 * m[6]), 0.0],
            right: [m[5] * (1.0 - 0.5 * m[6]), 0.0],
        })
        .collect();
    // Above that the modes stand close and nobody can name them: a fixed series with the right density.
    let (mut hz, mut n) = (652.0f32, 0);
    while hz < 10_500.0 {
        let r = |k: u32| differs(n + 1000, k);
        let gap = 46.0 + 210.0 * ((hz - 2200.0) / 4000.0).clamp(0.0, 1.0);
        hz += gap * (1.0 + 0.45 * r(0));
        let some = |k: u32| r(k).signum() * (0.45 + 0.85 * r(k).abs());
        let loud =
            0.45 * tilt(hz, &[(700.0, 1.5), (1200.0, 2.1), (2800.0, 0.8), (5000.0, -3.0), (10_000.0, -12.0)]);
        // Neighbours push against each other, so there is no hole between them.
        let against = if (n % 2 == 0) == (r(1) > 0.0) { PI } else { 0.0 };
        let (turn, apart) = (against + 0.9 * r(4), (hz / 2500.0).min(1.0) * 1.3 * r(5));
        let (l, r_) = ((turn + apart).sin_cos(), (turn - apart).sin_cos());
        let (gl, gr) = (loud * (1.0 + 0.4 * r(6)), loud * (1.0 - 0.4 * r(6)));
        modes.push(Mode {
            hz,
            q: 34.0 + 8.0 * r(7),
            take: [1.6 * some(1), 1.1 * some(2), 0.7 * some(3), 0.0],
            left: [gl * l.1, gl * l.0],
            right: [gr * r_.1, gr * r_.0],
        });
        n += 1;
    }
    modes
}

/// A curve over height: points of (Hz, dB), straight in octaves between them.
fn tilt(hz: f32, points: &[(f32, f32)]) -> f32 {
    let i = points.iter().position(|p| p.0 > hz).unwrap_or(points.len());
    if i == 0 {
        return gain(points[0].1);
    }
    if i == points.len() {
        return gain(points[i - 1].1);
    }
    let (a, b) = (points[i - 1], points[i]);
    gain(a.1 + (b.1 - a.1) * (hz / a.0).log2() / (b.0 / a.0).log2())
}

/// A nylon guitar, played with the flesh of the finger.
pub struct Guitar {
    rate: f32,
    modes: Vec<Mode>,
    wood: Wood,
    /// What each of the six strings plays, and what is just being stopped.
    strings: [Option<Strand>; 6],
    ending: Vec<Strand>,
    echoes: Echoes,
    last: Ways,
    /// Where the left hand is, in frets, and the string it played last.
    hand: f32,
    near: Option<usize>,
    count: u32,
    noise: Noise,
}

impl Guitar {
    pub fn new(rate: f32) -> Self {
        let modes = guitar_wood();
        let wood = Wood::new(&modes, gain(-28.0), rate);
        let mut me = Self {
            rate,
            modes,
            wood,
            strings: Default::default(),
            ending: Vec::new(),
            echoes: Echoes { strings: Vec::new() },
            last: [0.0; WAYS],
            hand: 2.0,
            near: None,
            count: 0,
            noise: Noise(0x2F6E_2B1D),
        };
        me.echoes.strings = (0..6).map(|s| me.open_echo(s)).collect();
        me
    }

    /// Where a string stands on the bridge, from -1 (low) to 1 (high).
    fn place(s: usize) -> f32 {
        s as f32 / 2.5 - 1.0
    }

    /// Partials of string `s` when it is stopped to sound `hz`: height, loss and share of what the wood takes of it (0 to 1).
    fn partials(
        &self,
        s: usize,
        hz: f32,
        fret: f32,
        ways: &Ways,
        coupling: f32,
        top: f32,
    ) -> Vec<(f32, f32)> {
        let g = &GUITAR[s];
        let length = SCALE * (-fret.max(0.0) / 12.0).exp2();
        let (heavy, stiff) = ((g.pull * g.weight).sqrt(), PI * PI * g.stiff / (g.pull * length * length));
        // The finger behind the fret takes a little more than the nut does.
        let flesh = if fret > 0.5 { (6e-4, 0.8) } else { (0.0, 0.0) };
        let first = (1.0 + stiff).sqrt();
        let (_, off) = gives(&self.modes, hz, ways);
        let mut list = Vec::with_capacity(110);
        for n in 1.. {
            let nn = n as f32;
            let bend = stiff * nn * nn;
            let f = nn * hz * (1.0 + bend).sqrt() / first;
            if f > top || n > 112 {
                break;
            }
            let w = TAU * f;
            let own = (1.6 * (g.inner + flesh.0 + g.bending * bend) + (g.air + flesh.1) / w) / (1.0 + bend);
            let (away, step) = gives(&self.modes, f, ways);
            let k = 2.0 * hz * heavy * coupling;
            // The player tunes by the first partial, so only the others are moved by the wood.
            list.push((f - k * (step - off) / TAU * 0.6, 0.5 * w * own + k * away));
        }
        list
    }

    fn open_echo(&self, s: usize) -> Tones {
        let g = &GUITAR[s];
        let hz = 440.0 * ((g.key - 69.0) / 12.0).exp2() * off_tune(s as f32, 300, 1.3);
        let ways = [1.0, Self::place(s), 0.0, 0.0];
        let list = self.partials(s, hz, 0.0, &ways, 1.0, 2600.0);
        let parts: Vec<Partial> =
            list.iter().map(|&(hz, loss)| Partial { hz, loss: loss + 0.6, size: 1.0 }).collect();
        let mut tones = Tones::default();
        tones.put(&parts, self.rate);
        for (i, p) in parts.iter().enumerate() {
            let (a, b) = gives(&self.modes, p.hz, &ways);
            tones.set[i / 8].push[i % 8] = 2.0 * g.pull / SCALE / self.rate * (a * a + b * b).sqrt() * 0.8;
        }
        tones
    }

    /// The string a guitarist would take: near the hand, and one that is free or at least softer than the new note, so that a
    /// tune rings on over its own accompaniment.
    fn choose(&self, note: &Note) -> usize {
        let cost = |s: usize| {
            let fret = note.key - GUITAR[s].key;
            if s > 0 && fret < -0.5 || fret > 19.5 {
                return 1000.0 + fret.abs();
            }
            let reach = if fret > 0.5 { 0.2 * fret + 0.5 * (fret - self.hand).abs() } else { 0.0 };
            let busy = self.strings[s].as_ref().map_or(0.0, |o| {
                if (o.key - note.key).abs() < 0.5 {
                    -8.0
                } else if o.hold == usize::MAX {
                    0.8
                } else {
                    let left = (o.hold as f32 / self.rate / 2.0).min(1.0);
                    (5.0 + 4.0 * left + 3.0 * (-(o.age as f32) / self.rate).exp())
                        * (o.touch / note.touch.max(0.02)).powi(2).clamp(0.5, 3.0)
                }
            });
            reach + busy
        };
        (0..6).min_by(|&a, &b| cost(a).total_cmp(&cost(b))).unwrap_or(5)
    }
}

impl Voice for Guitar {
    fn note(&mut self, note: &Note, wait: usize) {
        // A bound note stays on the string of the one before it, when the hand can reach it there.
        let reach =
            |s: &usize| self.strings[*s].is_some() && (-0.1..19.0).contains(&(note.key - GUITAR[*s].key));
        let same = self.near.filter(|s| note.bound && reach(s));
        let s = same.unwrap_or_else(|| self.choose(note));
        self.near = Some(s);
        // Where two voices meet on one note the string is plucked once, as firmly as the stronger one asks.
        let hold = |secs: f32| (secs * self.rate) as usize + wait + (LANDS * self.rate) as usize + 1;
        if let Some(old) = self.strings[s].as_mut().filter(|o| {
            (o.key - note.key).abs() < 0.5 && o.touch >= note.touch && (o.age as f32) < 0.04 * self.rate
        }) {
            old.hold = old.hold.max(hold(note.secs));
            return;
        }
        let slur = same.is_some();
        let g = &GUITAR[s];
        let fret = note.key - g.key;
        if fret > 0.5 {
            self.hand += (fret - self.hand) * 0.5;
        }
        self.count += 1;
        let d = |what| differs(self.count, what);
        // A finger of the left hand hammers on or pulls off: softer than a pluck, rounder, and without skin.
        let touch = (note.touch * (1.0 + 0.05 * d(0)) * if slur { 0.72 } else { 1.0 }).clamp(0.02, 1.2);
        // The thumb plays the low strings nearer to the hole and rounder than the fingers play the high ones.
        let thumb = s < 3;
        let length = SCALE * (-fret.max(0.0) / 12.0).exp2();
        let from_bridge = if thumb { 0.175 } else { 0.125 } + 0.014 * d(1);
        let spot = (from_bridge / length).clamp(0.1, 0.42);
        let lean = if thumb { 0.95 } else { 0.85 } + 0.12 * d(2);
        let ways = [[1.0, Self::place(s), 0.0, 0.0], [0.12, 0.0, 1.0, 0.0]];
        // A string pressed to a fret is a hair sharp.
        let hz = note.hz()
            * off_tune(s as f32, 300, 1.3)
            * off_tune(note.key, 400, 1.2)
            * if fret > 0.5 { 1.0005 } else { 1.0 };
        let top = (0.45 * self.rate).min(9500.0);
        let wide = 0.011 / length;
        let swing = |n: usize| {
            let x = n as f32;
            let flesh = (-0.5 * (x * PI * wide * 0.36).powi(2)).exp();
            let comb = (x * PI * spot).sin();
            // A finger is no needle: where it stands on a knot, the string still swings a little.
            2.0 / PI * (comb + 0.14 * comb.signum()) / x * flesh * force(touch)
        };
        let plane = |coupling: f32, off: f32, share: f32| -> Vec<Partial> {
            let list = self.partials(s, hz, fret, &ways[0], coupling, top);
            let parts = list.iter().enumerate();
            parts.map(|(i, &(f, loss))| Partial { hz: f * off, loss, size: swing(i + 1) * share }).collect()
        };
        let mut up = plane(1.0, 1.0, lean.cos());
        let mut side = plane(0.40, 1.0 + (2.2 + 0.8 * d(3)) * 1e-4, lean.sin());
        if let Some(mut old) = self.strings[s].take() {
            old.damp(150.0, 60.0, self.rate);
            self.ending.push(old);
        }
        let mut new = Strand { key: note.key, touch: note.touch, ways, ..Strand::default() };
        // The higher the note, the quicker the finger is gone.
        let soft = if thumb { 850.0 } else { 1250.0 }
            * (hz / 196.0).powf(0.35)
            * (touch / 0.5).powf(0.9)
            * (1.0 + 0.12 * d(4));
        finger(&mut new.push, 0, soft, 0.0, &mut self.noise, self.rate);
        // Notes that the wood gives weakly are played harder, and loud ones softer, but not all the way.
        let even = (0.31 * force(touch)
            / loudness(&self.modes, [(&up, &ways[0]), (&side, &ways[1])], &new.push, self.rate))
        .clamp(0.1, 10.0)
        .powf(0.85);
        up.iter_mut().chain(&mut side).for_each(|p| p.size *= even);
        new.up.put(&up, self.rate);
        new.side.put(&side, self.rate);
        new.drawn = [new.up.draw(), new.side.draw()];
        let lands = (LANDS * self.rate) as usize;
        finger(&mut new.push, wait + lands, soft, 0.25, &mut self.noise, self.rate);
        new.skin = Skin {
            size: 0.042
                * if slur { 0.2 } else { 1.0 }
                * if thumb { 1.25 } else { 1.0 }
                * (touch / 0.5).powf(1.6)
                * (1.0 + 0.4 * d(6)),
            land: wait as f32 / self.rate,
            leave: wait as f32 / self.rate + LANDS,
            band: if thumb { [700.0, 3200.0] } else { [1100.0, 4800.0] },
            air: 0.11,
            along: if thumb { 760.0 } else { 1640.0 } * SCALE / length,
            ..Skin::default()
        };
        new.hold = hold(note.secs);
        new.stretch = 6e-4 * force(touch).min(3.0);
        new.slant = 0.13 / (1.0 + force(touch));
        new.open = fret < 0.5;
        // Only a long note of a melody gets a warm hand, not the notes of a chord.
        let alone = self.strings.iter().flatten().all(|o| o.hold == usize::MAX || o.hold < lands * 8);
        new.sway = if alone && fret > 0.5 && note.secs > 0.8 { 0.0019 * (1.0 + 0.3 * d(5)) } else { 0.0 };
        self.strings[s] = Some(new);
    }

    fn play(&mut self, out: &mut Block) {
        let mut bus: Bus = [[0.0; BLOCK]; WAYS];
        for s in self.strings.iter_mut().flatten().chain(&mut self.ending) {
            s.ring(self.rate, &mut bus, &mut self.last);
            if s.ends() {
                // The left hand lifts. A string that nobody pressed rings on a little longer.
                let soft = if s.open { 0.5 } else { 1.0 };
                s.damp(15.0 * soft, 14.0 * soft, self.rate);
            }
        }
        changes(&mut bus, &mut self.last);
        for s in self.strings.iter_mut().flatten() {
            s.skin.rub(&mut self.noise, self.rate, &mut bus, out);
        }
        let moved = bus[0];
        let strings = &self.strings;
        self.echoes.play(&moved, |i| strings[i].is_none(), &mut bus[0]);
        self.wood.play(&bus, out);
        for s in &mut self.strings {
            if s.as_ref().is_some_and(|s| s.rests(&mut self.last)) {
                *s = None;
            }
        }
        self.ending.retain(|s| !s.rests(&mut self.last));
    }

    fn still(&self) -> bool {
        self.strings.iter().all(Option::is_none)
            && self.ending.is_empty()
            && self.wood.size() < QUIET * 4.0
            && self.echoes.size() < QUIET
    }
}

// ------------------------------------------------------------------------------------------------------------ the harp

/// The strings of a harp at every C from 24 to 108: length (m), heaviness (kg/s), stiffness (share), inner friction, air (1/s).
const HARP: [[f32; 5]; 8] = [
    [1.52, 2.40, 4e-5, 0.8e-4, 1.1],
    [1.36, 1.50, 4e-5, 1.0e-4, 1.3],
    [1.02, 0.85, 9e-5, 3.0e-4, 1.6],
    [0.64, 0.46, 1.3e-4, 3.5e-4, 2.0],
    [0.355, 0.26, 2.2e-4, 4.0e-4, 3.0],
    [0.19, 0.16, 4e-4, 4.5e-4, 5.0],
    [0.10, 0.11, 9e-4, 5e-4, 8.0],
    [0.055, 0.08, 2e-3, 5e-4, 13.0],
];

fn harp_string(key: f32) -> [f32; 5] {
    let x = ((key - 24.0) / 12.0).clamp(0.0, 6.999);
    let (i, f) = (x as usize, x.fract());
    std::array::from_fn(|k| HARP[i][k].powf(1.0 - f) * HARP[i + 1][k].powf(f))
}

/// The sound board of a harp: long and narrow, thin at the high strings. Its modes are waves along the row of strings, a
/// fixed series, chosen among many so that no string sticks out or sits on one side.
fn harp_wood() -> Vec<Mode> {
    let (mut modes, mut hz, mut n) = (Vec::new(), 96.0f32, 0);
    while hz < 10_000.0 {
        let r = |k: u32| differs(n + 45_227, k);
        let gap = 34.0 + 190.0 * ((hz - 1500.0) / 4500.0).clamp(0.0, 1.0);
        hz += gap * (1.0 + 0.4 * r(0));
        let mut take = [0.0; WAYS];
        let main = ((Noise::fixed(n + 119_227) * 4.0) as usize).min(3);
        let main = if hz < 260.0 { n as usize % 2 } else { main };
        for (w, t) in take.iter_mut().enumerate() {
            *t = if w == main { 1.15 + 0.4 * r(1) } else { 0.32 * r(8 + w as u32) };
        }
        let loud = 0.62
            * tilt(
                hz,
                &[
                    (100.0, -8.0),
                    (180.0, -3.5),
                    (500.0, 0.0),
                    (1500.0, 0.0),
                    (2800.0, 0.0),
                    (5000.0, -5.0),
                    (10_000.0, -14.0),
                ],
            );
        let against = if n % 2 == 0 { PI } else { 0.0 };
        let (turn, apart) = (against + 0.9 * r(4), (hz / 1800.0).min(1.0) * 1.4 * r(5));
        let (l, r_) = ((turn + apart).sin_cos(), (turn - apart).sin_cos());
        let (gl, gr) = (loud * (1.0 + 0.45 * r(6)), loud * (1.0 - 0.45 * r(6)));
        modes.push(Mode {
            hz,
            q: 17.0 + 4.0 * r(7) + 6.0 * (hz / 3000.0).min(1.0),
            take,
            left: [gl * l.1, gl * l.0],
            right: [gr * r_.1, gr * r_.0],
        });
        n += 1;
    }
    modes
}

/// A harp: long strings plucked near the middle with the pads of the fingers. Every string rings until a hand lies on it,
/// and the ones nobody plays answer.
pub struct Harp {
    rate: f32,
    modes: Vec<Mode>,
    wood: Wood,
    strings: Vec<Strand>,
    echoes: Echoes,
    /// How the seven pedals stand: half tones up or down for C D E F G A B.
    pedals: [i32; 7],
    last: Ways,
    count: u32,
    noise: Noise,
}

/// Lowest and highest octave of the harp's free strings, and the tones without pedals.
const OCTAVES: std::ops::Range<i32> = 2..8;
const LETTERS: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

impl Harp {
    pub fn new(rate: f32) -> Self {
        let modes = harp_wood();
        let wood = Wood::new(&modes, gain(-26.5), rate);
        let mut me = Self {
            rate,
            modes,
            wood,
            strings: Vec::new(),
            echoes: Echoes { strings: Vec::new() },
            pedals: [1, 0, 0, 1, 0, 0, 0],
            last: [0.0; WAYS],
            count: 0,
            noise: Noise(0x51C3_77A9),
        };
        me.echoes.strings =
            (0..7 * OCTAVES.len()).map(|i| me.free_string(Self::key_of(&me.pedals, i))).collect();
        me
    }

    /// The key of a free string, counted from the lowest.
    fn key_of(pedals: &[i32; 7], string: usize) -> i32 {
        let (octave, letter) = (OCTAVES.start + (string / 7) as i32, string % 7);
        12 * (octave + 1) + LETTERS[letter] + pedals[letter]
    }

    fn ways(key: f32) -> Ways {
        let u = 0.06 + 0.88 * ((key - 24.0) / 80.0).clamp(0.0, 1.0);
        // The board is thick below and thin above.
        let gives = 0.55 + 0.75 * u;
        std::array::from_fn(|m| gives * ((m as f32 + 1.0) * PI * u).sin())
    }

    fn partials(&self, key: f32, ways: &Ways, coupling: f32, top: f32) -> Vec<(f32, f32)> {
        let [_, heavy, stiff, inner, air] = harp_string(key);
        let hz = 440.0 * ((key - 69.0) / 12.0).exp2() * off_tune(key, 500, 1.8);
        let (_, off) = gives(&self.modes, hz, ways);
        let first = (1.0 + stiff).sqrt();
        let mut list = Vec::with_capacity(96);
        for n in 1..=96 {
            let nn = n as f32;
            let bend = stiff * nn * nn;
            let f = nn * hz * (1.0 + bend).sqrt() / first;
            if f > top {
                break;
            }
            let w = TAU * f;
            let own = (inner + air / w + 0.028 * bend) / (1.0 + bend);
            let (away, step) = gives(&self.modes, f, ways);
            let k = 2.0 * hz * heavy * coupling;
            list.push((f - k * (step - off) / TAU * 0.5, (0.5 * w * own + k * away) * (1.1 + f / 3000.0)));
        }
        list
    }

    fn free_string(&self, key: i32) -> Tones {
        let key = key as f32;
        let ways = Self::ways(key);
        let list = self.partials(key, &ways, 1.0, 2200.0);
        let parts: Vec<Partial> =
            list.iter().take(8).map(|&(hz, loss)| Partial { hz, loss: loss + 0.4, size: 1.0 }).collect();
        let mut tones = Tones::default();
        tones.put(&parts, self.rate);
        let [_, heavy, ..] = harp_string(key);
        for (i, p) in parts.iter().enumerate() {
            let (a, b) = gives(&self.modes, p.hz, &ways);
            // 2 T / L of a string is 4 times its height times its heaviness.
            tones.set[i / 8].push[i % 8] =
                4.0 * parts[0].hz * heavy / self.rate * (a * a + b * b).sqrt() * 1.5;
        }
        tones
    }

    /// Sets the pedals so that this key has a string, as a harpist does, and tunes the free strings with it.
    fn set_pedals(&mut self, key: i32) {
        let class = key.rem_euclid(12);
        let stands = |s: &Self, l: usize| (LETTERS[l] + s.pedals[l]).rem_euclid(12);
        if (0..7).any(|l| stands(self, l) == class) {
            return;
        }
        let step = |l: usize| (class - LETTERS[l] + 6).rem_euclid(12) - 6;
        let Some(letter) =
            (0..7).filter(|&l| step(l).abs() <= 1).min_by_key(|&l| (step(l) - self.pedals[l]).abs())
        else {
            return;
        };
        self.pedals[letter] = step(letter);
        for i in (letter..7 * OCTAVES.len()).step_by(7) {
            let new = self.free_string(Self::key_of(&self.pedals, i));
            let old = &mut self.echoes.strings[i];
            for (o, n) in old.set.iter_mut().zip(&new.set) {
                // The string goes on swinging at its new height.
                (o.cos, o.sin, o.angle, o.push) = (n.cos, n.sin, n.angle, n.push);
            }
        }
    }
}

impl Voice for Harp {
    fn note(&mut self, note: &Note, wait: usize) {
        self.set_pedals(note.key.round() as i32);
        self.count += 1;
        let d = |what| differs(self.count.wrapping_add(50_000), what);
        let touch = (note.touch * (1.0 + 0.05 * d(0))).clamp(0.02, 1.2);
        let hz = note.hz();
        let [length, ..] = harp_string(note.key);
        let ways = Self::ways(note.key);
        let spot = 0.33 + 0.03 * d(1) - 0.05 * ((60.0 - note.key) / 24.0).clamp(0.0, 1.0);
        let wide = 0.014 / length;
        let swing = |n: usize| {
            let x = n as f32;
            let flesh = (-0.5 * (x * PI * wide * 0.36).powi(2)).exp();
            let comb = (x * PI * spot).sin();
            2.0 / PI * (comb + 0.12 * comb.signum()) / x * flesh * force(touch)
        };
        let plane = |coupling: f32, off: f32, share: f32| -> Vec<Partial> {
            let list = self.partials(note.key, &ways, coupling, (0.45 * self.rate).min(8000.0));
            list.iter()
                .enumerate()
                .map(|(i, &(f, loss))| Partial { hz: f + off, loss, size: swing(i + 1) * share })
                .collect()
        };
        // Low strings open like a flower: their two planes start against each other and drift apart.
        let bloom = ((62.0 - note.key) / 20.0).clamp(0.0, 1.0);
        let drift = 0.24 * (1.0 + 0.2 * d(3));
        let mut up = plane(1.0, 0.0, 1.0);
        let mut side = plane(0.25, drift, 0.28 - 0.42 * bloom);
        let mut new = Strand { key: note.key, touch: note.touch, ways: [ways, ways], ..Strand::default() };
        let soft = 1000.0 * (hz / 196.0).powf(0.27) * (touch / 0.5).powf(0.9) * (1.0 + 0.12 * d(4));
        finger(&mut new.push, 0, soft, 0.0, &mut self.noise, self.rate);
        let even = (0.275 * force(touch)
            / loudness(&self.modes, [(&up, &ways), (&side, &ways)], &new.push, self.rate))
        .clamp(0.05, 20.0)
        .powf(0.88);
        up.iter_mut().chain(&mut side).for_each(|p| p.size *= even);
        new.up.put(&up, self.rate);
        new.side.put(&side, self.rate);
        new.drawn = [new.up.draw(), new.side.draw()];
        let lands = (LANDS * self.rate) as usize;
        finger(&mut new.push, wait + lands, soft, 0.15, &mut self.noise, self.rate);
        new.skin = Skin {
            size: 0.036 * (touch / 0.5).powf(1.6) * (1.0 + 0.4 * d(6)),
            land: wait as f32 / self.rate,
            leave: wait as f32 / self.rate + LANDS,
            band: [500.0, 3400.0],
            air: 0.13,
            along: (if note.key < 45.0 { 1400.0 } else { 2150.0 }) / (2.0 * length),
            ..Skin::default()
        };
        new.hold = (note.secs * self.rate) as usize + wait + lands + 1;
        new.stretch = 5e-4 * force(touch).min(3.0) * (hz / 200.0).min(1.0);
        new.slant = 0.42 / (1.0 + force(touch));
        for old in self.strings.iter_mut().filter(|s| (s.key - note.key).abs() < 0.5) {
            old.damp(120.0, 40.0, self.rate);
        }
        // Two hands cannot keep more than this apart, and nobody hears the oldest under the rest.
        if self.strings.len() >= 24 {
            let old = self.strings.iter_mut().filter(|s| s.hold != usize::MAX).max_by_key(|s| s.age);
            if let Some(old) = old {
                old.damp(14.0, 10.0, self.rate);
            }
        }
        self.strings.push(new);
    }

    fn play(&mut self, out: &mut Block) {
        let mut bus: Bus = [[0.0; BLOCK]; WAYS];
        for s in &mut self.strings {
            s.ring(self.rate, &mut bus, &mut self.last);
            if s.ends() {
                s.damp(10.0, 9.0, self.rate);
            }
        }
        changes(&mut bus, &mut self.last);
        for s in &mut self.strings {
            s.skin.rub(&mut self.noise, self.rate, &mut bus, out);
        }
        let moved = bus[0];
        let (strings, pedals) = (&self.strings, &self.pedals);
        // The free string of a note that is played is that note itself.
        let free = |i: usize| strings.iter().all(|s| s.key.round() as i32 != Self::key_of(pedals, i));
        self.echoes.play(&moved, free, &mut bus[0]);
        self.wood.play(&bus, out);
        self.strings.retain(|s| !s.rests(&mut self.last));
    }

    fn still(&self) -> bool {
        self.strings.is_empty() && self.wood.size() < QUIET * 4.0 && self.echoes.size() < QUIET
    }
}

// --------------------------------------------------------------------------------------------------------- the celesta

/// What rings in a steel plate besides its first tone: height against it, how long (s, for a middle plate), how loud.
/// The plate rests on felt where only the first tone stands still, so these are gone almost at once.
const PLATE: [[f32; 3]; 5] =
    [[2.756, 0.20, 0.35], [3.9, 0.08, 0.12], [5.404, 0.16, 0.45], [8.93, 0.07, 0.25], [13.34, 0.05, 0.20]];

/// One plate of the celesta in motion.
struct Plate {
    key: f32,
    /// What both microphones hear alike, and what one hears against the other.
    alike: Tones,
    apart: Tones,
    push: Vec<f32>,
    age: usize,
    hold: usize,
    pan: [f32; 2],
    skin: Skin,
}

impl Plate {
    fn damp(&mut self, loss: f32, rate: f32) {
        self.alike.damp(loss, 0.0, rate);
        self.apart.damp(loss, 0.0, rate);
    }
}

/// A celesta: small hammers of felt fall on steel plates that lie over wooden boxes.
pub struct Celesta {
    rate: f32,
    plates: Vec<Plate>,
    wood: Wood,
    count: u32,
    noise: Noise,
}

fn celesta_wood() -> Vec<Mode> {
    let mode = |n: u32| {
        let r = |k: u32| differs(n + 5000, k);
        let hz = 150.0 * (n as f32 * 0.118 + 0.05 * r(0)).exp();
        let loud = tilt(hz, &[(150.0, -4.0), (300.0, 0.0), (900.0, -2.0), (2500.0, -9.0), (6000.0, -20.0)]);
        let hears = |turn: f32| [loud * turn.cos(), loud * turn.sin()];
        let (turn, apart) = (PI * r(1), 0.7 * r(2));
        Mode {
            hz,
            q: 9.0 + 3.0 * r(3),
            take: [1.0, 0.5 * r(4), 0.0, 0.0],
            left: hears(turn + apart),
            right: hears(turn - apart),
        }
    };
    (0..32).map(mode).collect()
}

/// A blow of felt, `felt` seconds long, as long as it touches. Its sum is 1.
fn blow(wait: usize, felt: f32, rate: f32) -> Vec<f32> {
    let n = (felt * rate) as usize + 2;
    let mut push = vec![0.0; wait];
    push.extend((0..n).map(|i| (PI * (i as f32 + 0.5) / n as f32).sin().powf(1.6)));
    let sum: f32 = push.iter().sum();
    for p in &mut push {
        *p /= sum;
    }
    push
}

/// How much of a blow gets into a tone of this height.
fn through(push: &[f32], hz: f32, rate: f32) -> f32 {
    let (re, im) = push.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, p)| {
        let (s, c) = (TAU * hz * i as f32 / rate).sin_cos();
        (re + p * c, im + p * s)
    });
    (re * re + im * im).sqrt()
}

/// Tones that are struck: a blow leaves each with its size.
fn struck(parts: &[Partial], rate: f32) -> Tones {
    let mut tones = Tones::default();
    tones.put(parts, rate);
    for (i, p) in parts.iter().enumerate() {
        tones.set[i / 8].push[i % 8] = p.size;
    }
    tones
}

impl Celesta {
    pub fn new(rate: f32) -> Self {
        let wood = Wood::new(&celesta_wood(), gain(-20.0), rate);
        Self { rate, plates: Vec::new(), wood, count: 0, noise: Noise(0x7A31_0C5D) }
    }
}

impl Voice for Celesta {
    fn note(&mut self, note: &Note, wait: usize) {
        self.count += 1;
        let d = |what| differs(self.count.wrapping_add(90_000), what);
        // Every plate has its own character, always the same.
        let own = |what: u32| differs(note.key.round() as u32 + 700, what);
        let touch = (note.touch * (1.0 + 0.05 * d(0))).clamp(0.02, 1.2);
        let hz = note.hz() * off_tune(note.key, 600, 1.6);
        let fall = |t60: f32| 6.91 / t60;
        let long = 3.6 * 0.5f32.powf(((note.key - 60.0) / 22.0).max(0.0)) * (1.0 + 0.12 * own(0));
        // The felt stays on the plate for a moment: longer when it falls softly, shorter on the small plates.
        let felt = 0.43e-3 * (60.0 / note.key).powi(2) * (1.35 - 0.7 * touch) * (1.0 + 0.08 * d(1));
        let push = blow(wait, felt, self.rate);
        let loud = 0.05 * force(touch) / through(&push, hz, self.rate);
        // The plate above and the air in its box below swing as one, but part a little: a slow life in the picture. The box
        // takes a moment to speak.
        let box_hz = hz + 0.45 + 0.2 * d(2);
        let mut alike = vec![
            Partial { hz, loss: fall(long), size: loud },
            Partial { hz: box_hz, loss: fall(0.55 * long), size: 0.35 * loud },
            Partial { hz, loss: fall(0.055 + 6.0 / hz), size: -0.5 * loud },
        ];
        let mut apart = vec![
            Partial { hz: box_hz, loss: fall(0.6 * long), size: 0.35 * loud },
            Partial { hz, loss: fall(0.8 * long), size: -(0.21 + 0.14 * own(1)) * loud },
        ];
        for (i, &[height, lives, size]) in PLATE.iter().enumerate() {
            let own = |what: u32| own(2 + 4 * i as u32 + what);
            let f = hz * height * (1.0 + 0.02 * own(0));
            if f < (0.45 * self.rate).min(14_000.0) {
                let loss = fall(lives * (1.0 + 0.4 * own(1)) * (800.0 / hz).powf(0.3));
                alike.push(Partial { hz: f, loss, size: size * loud * (1.0 + 0.6 * own(2)) });
                apart.push(Partial { hz: f, loss, size: 0.5 * size * loud * own(3) });
            }
        }
        for old in self.plates.iter_mut().filter(|p| (p.key - note.key).abs() < 0.5) {
            old.damp(60.0, self.rate);
        }
        let side = ((note.key - 78.0) / 60.0).clamp(-0.4, 0.4);
        let start = wait as f32 / self.rate;
        self.plates.push(Plate {
            key: note.key,
            alike: struck(&alike, self.rate),
            apart: struck(&apart, self.rate),
            push,
            age: 0,
            hold: (note.secs * self.rate) as usize + wait + 1,
            pan: [1.0 - side, 1.0 + side],
            skin: Skin {
                size: 0.06 * force(touch).powf(0.7),
                land: start,
                leave: start + 0.0005,
                band: [1500.0, 5500.0],
                air: 0.08,
                ..Skin::default()
            },
        });
    }

    fn play(&mut self, out: &mut Block) {
        let mut bus: Bus = [[0.0; BLOCK]; WAYS];
        for p in &mut self.plates {
            let mut push = [0.0; BLOCK];
            let falls = p.age < p.push.len();
            if falls {
                for ((v, b), p) in push.iter_mut().zip(&mut bus[0]).zip(&p.push[p.age..]) {
                    *v = *p;
                    // The box answers the blow with a soft knock.
                    *b += 0.04 * p * (1.0 + 0.4 * self.noise.draw());
                }
            }
            let drive = falls.then_some(&push);
            let (alike, apart) = (p.alike.ring(0.0, drive), p.apart.ring(0.0, drive));
            for ((o, s), a) in out.iter_mut().zip(&alike).zip(&apart) {
                o[0] += s * p.pan[0] + a;
                o[1] += s * p.pan[1] - a;
            }
            p.skin.rub(&mut self.noise, self.rate, &mut bus, out);
            p.age += BLOCK;
            if (p.age / BLOCK).is_multiple_of(16) {
                p.alike.tidy(QUIET * 0.05);
                p.apart.tidy(QUIET * 0.05);
            }
            if p.hold != usize::MAX {
                p.hold = p.hold.saturating_sub(BLOCK);
                if p.hold == 0 {
                    p.hold = usize::MAX;
                    p.damp(11.0, self.rate);
                }
            }
        }
        self.wood.play(&bus, out);
        self.plates.retain(|p| p.alike.live > 0);
    }

    fn still(&self) -> bool {
        self.plates.is_empty() && self.wood.size() < QUIET
    }
}

#[cfg(test)]
mod tests {
    //! What must always be true of the plucked ones.
    use super::super::band::{BLOCK, Block, Note, Voice};
    use super::super::plucked::{Celesta, Guitar, Harp};

    const RATES: [f32; 3] = [32_000.0, 44_100.0, 48_000.0];

    fn all(rate: f32) -> [(&'static str, Box<dyn Voice>); 3] {
        [
            ("guitar", Box::new(Guitar::new(rate))),
            ("harp", Box::new(Harp::new(rate))),
            ("celesta", Box::new(Celesta::new(rate))),
        ]
    }

    /// Plays notes (seconds, note) and gives what both microphones hear.
    fn stereo(voice: &mut dyn Voice, notes: &[(f32, Note)], secs: f32, rate: f32) -> Vec<[f32; 2]> {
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

    /// The same, as the sum of both.
    fn play(voice: &mut dyn Voice, notes: &[(f32, Note)], secs: f32, rate: f32) -> Vec<f32> {
        stereo(voice, notes, secs, rate).iter().map(|s| 0.5 * (s[0] + s[1])).collect()
    }

    /// The strength of one height in a piece of sound.
    fn at(x: &[f32], hz: f32, rate: f32) -> f64 {
        let n = x.len() as f64;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let i = i as f64;
            let w = f64::from(*v) * (0.5 - 0.5 * (std::f64::consts::TAU * i / n).cos());
            let (s, c) = (std::f64::consts::TAU * f64::from(hz) * i / f64::from(rate)).sin_cos();
            re += w * c;
            im += w * s;
        }
        (re * re + im * im).sqrt() / n
    }

    fn loud(x: &[f32]) -> f32 {
        10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).max(1e-20).log10()
    }

    #[test]
    fn in_tune_at_every_rate() {
        for rate in RATES {
            for (name, mut voice) in all(rate) {
                for key in [62.0, 69.0, 76.0] {
                    let note = Note::new(key, 0.5, 3.0);
                    let x = play(voice.as_mut(), &[(0.0, note)], 6.0, rate);
                    let x = &x[(0.2 * rate) as usize..(1.4 * rate) as usize];
                    let cents = (-16..=16).map(|c| c as f32 * 0.5);
                    let best = cents.max_by(|a, b| {
                        at(x, note.hz() * (a / 1200.0).exp2(), rate).total_cmp(&at(
                            x,
                            note.hz() * (b / 1200.0).exp2(),
                            rate,
                        ))
                    });
                    assert!(best.unwrap().abs() < 4.0, "{name} {key} at {rate}: {best:?} cents off");
                }
            }
        }
    }

    #[test]
    fn sounds_the_same_at_every_rate() {
        for k in 0..3 {
            let level = |rate: f32| {
                let (_, mut voice) = all(rate).into_iter().nth(k).unwrap();
                let notes = [57.0, 62.0, 66.0, 73.0].map(|key| (0.1, Note::new(key, 0.45, 2.0)));
                let x = play(voice.as_mut(), &notes, 2.0, rate);
                [loud(&x[(0.1 * rate) as usize..(0.4 * rate) as usize]), loud(&x[(1.0 * rate) as usize..])]
            };
            let (a, b, c) = (level(32_000.0), level(44_100.0), level(48_000.0));
            for i in 0..2 {
                assert!((a[i] - c[i]).abs() < 1.0 && (b[i] - c[i]).abs() < 1.0, "{k}: {a:?} {b:?} {c:?}");
            }
        }
    }

    #[test]
    fn every_time_is_the_same_and_ends_in_silence() {
        let rate = 48_000.0;
        for k in 0..3 {
            let run = || {
                let (name, mut voice) = all(rate).into_iter().nth(k).unwrap();
                assert!(voice.still(), "{name} sounds before it is played");
                let notes: Vec<(f32, Note)> =
                    (0..12).map(|i| (0.2 * i as f32, Note::new(50.0 + 3.0 * i as f32, 0.4, 1.0))).collect();
                let x = play(voice.as_mut(), &notes, 16.0, rate);
                assert!(voice.still(), "{name} never ends");
                assert!(x.iter().all(|v| v.is_finite() && v.abs() < 0.5), "{name} is out of hand");
                assert!(loud(&x[(15.0 * rate) as usize..]) < -110.0, "{name} still hums");
                x
            };
            assert_eq!(run(), run());
        }
    }

    #[test]
    fn six_strings_are_all_there_are() {
        // Seven notes at once: the seventh takes a string from another, and nothing breaks off with a click.
        let rate = 48_000.0;
        let notes: Vec<(f32, Note)> = [40.0, 47.0, 52.0, 56.0, 59.0, 64.0, 68.0]
            .iter()
            .enumerate()
            .map(|(i, k)| (0.3 * i as f32, Note::new(*k, 0.3, 8.0)))
            .collect();
        let x = play(&mut Guitar::new(rate), &notes, 4.0, rate);
        let step = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        let first = step(&x[..(0.3 * rate) as usize]);
        assert!(step(&x) < 3.0 * first, "a step of {} against {first}", step(&x));
    }

    #[test]
    fn the_tune_of_a_guitar_is_not_cut_by_softer_notes() {
        // A4 and G4 ring when E4 comes. The nearest string has the A4 on it: a guitarist takes the string of the soft C4.
        let rate = 32_000.0;
        let hums = |others: &[(f32, Note)]| {
            let notes: Vec<_> = [(0.0, Note::new(69.0, 0.47, 3.2))].iter().chain(others).copied().collect();
            let x = play(&mut Guitar::new(rate), &notes, 2.2, rate);
            20.0 * at(&x[(1.5 * rate) as usize..(2.1 * rate) as usize], 440.0, rate).log10()
        };
        let soft = [(0.01, 53.0, 0.3, 3.2), (0.8, 60.0, 0.25, 2.4)];
        let mut others = soft.map(|(from, key, touch, secs)| (from, Note::new(key, touch, secs))).to_vec();
        others.extend([(0.8, Note::new(67.0, 0.43, 2.4)), (1.2, Note::new(64.0, 0.42, 2.0))]);
        let (alone, together) = (hums(&[]), hums(&others));
        assert!(together > alone - 6.0, "the tune falls from {alone} to {together} dB");
    }

    #[test]
    fn two_voices_on_one_note_of_the_guitar_are_one_pluck() {
        let rate = 32_000.0;
        let level = |notes: &[(f32, Note)]| loud(&play(&mut Guitar::new(rate), notes, 0.5, rate));
        let tune = (0.0, Note::new(57.0, 0.45, 1.0));
        let (alone, both) = (level(&[tune]), level(&[tune, (0.012, Note::new(57.0, 0.22, 1.0))]));
        assert!((alone - both).abs() < 0.5, "{alone} dB alone, {both} dB with the soft voice");
    }

    #[test]
    fn a_harder_touch_is_louder_and_brighter() {
        // Not the celesta: its felt and wood stand out more in a soft note.
        let rate = 48_000.0;
        for k in 0..2 {
            let play_at = |touch: f32| {
                let (_, mut voice) = all(rate).into_iter().nth(k).unwrap();
                let x = play(voice.as_mut(), &[(0.0, Note::new(64.0, touch, 1.0))], 1.0, rate);
                let steps: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
                (loud(&x), loud(&steps) - loud(&x))
            };
            let ((soft, dark), (hard, bright)) = (play_at(0.25), play_at(0.8));
            assert!(hard > soft + 12.0, "{k}: {soft} and {hard}");
            assert!(bright > dark, "{k}: {dark} and {bright}");
        }
    }

    #[test]
    fn a_string_goes_silent_without_a_click() {
        // Every note leaves something on the wood when it ends. That must not jump: a bend of the line that is far sharper than
        // all around it would be heard.
        let rate = 48_000.0;
        for k in 0..3 {
            for key in [45.0, 57.0, 70.0] {
                let (name, mut voice) = all(rate).into_iter().nth(k).unwrap();
                let x = play(voice.as_mut(), &[(0.0, Note::new(key, 0.4, 0.5))], 4.0, rate);
                let bends: Vec<f32> = x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).collect();
                let top =
                    |from: usize| bends[from * 96..(from + 1) * 96].iter().fold(0.0f32, |m, v| m.max(*v));
                for n in (0.6 * rate) as usize / 96..bends.len() / 96 - 1 {
                    let around = top(n - 1).max(top(n + 1)) + 1e-6;
                    assert!(top(n) < 4.0 * around, "{name} {key} clicks after {} s", n as f32 * 96.0 / rate);
                }
            }
        }
    }

    #[test]
    fn no_note_sticks_out_or_stands_against_itself() {
        let rate = 32_000.0;
        for (k, keys) in [(0, 40..80), (1, 33..90), (2, 65..97)] {
            let levels: Vec<f32> = keys
                .map(|key| {
                    let (name, mut voice) = all(rate).into_iter().nth(k).unwrap();
                    let x = stereo(voice.as_mut(), &[(0.0, Note::new(key as f32, 0.4, 0.5))], 0.6, rate);
                    let sum = |f: fn(&[f32; 2]) -> f32| x.iter().map(f).sum::<f32>();
                    let (left, right) = (sum(|v| v[0] * v[0]), sum(|v| v[1] * v[1]));
                    let (alike, side) =
                        (sum(|v| v[0] * v[1]) / (left * right).sqrt(), 10.0 * (left / right).log10());
                    assert!(
                        alike > 0.3 && side.abs() < 8.0,
                        "{name} {key}: sides alike {alike}, {side} dB left"
                    );
                    10.0 * (left + right).log10()
                })
                .collect();
            for three in levels.windows(3) {
                let mean = three.iter().sum::<f32>() / 3.0;
                assert!(three.iter().all(|v| (v - mean).abs() < 5.0), "{k}: {three:?}");
            }
        }
    }
}
