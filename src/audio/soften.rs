//! Makes a recording kinder to the ear, once, on load. What is heard a thousand times a day must not hiss,
//! bite or click. So a take is played a little slower, freed of its thin edge, laid on the wood, earth or
//! rock that took the blow, and its peaks are pressed down until it is round. How much of each, the table
//! in `bank.rs` says for every group.
use super::adpcm::Clip;
use super::bank::loudest;
use super::meter::Ear;
use std::f32::consts::{FRAC_PI_2, TAU};

/// How the takes of one group are softened.
#[derive(Clone, Copy)]
pub struct Soft {
    /// Played at this speed. What hisses becomes a rustle when it is lower.
    pub speed: f32,
    /// What lies above so many Hz fades, by 12 dB for each octave.
    pub cut: f32,
    /// So many dB less around 3 kHz, where the ear is hurt most easily.
    pub bite: f32,
    /// What rings along.
    pub body: &'static [Tone],
    /// The most that a peak may stand above the loudest 50 ms, in dB. 0 leaves them as they are.
    pub crest: f32,
    /// Milliseconds in which the sound opens.
    pub ease: f32,
}

/// A tone in what was struck.
pub struct Tone {
    pub hz: f32,
    /// Seconds in which it falls to a third.
    pub secs: f32,
    /// How loud it is beside the recording.
    pub share: f32,
}

/// A filter of the second order: what it takes of the sound, and what it gives back of its own.
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
}
impl Filter {
    fn new(b: [f32; 3], a: [f32; 3]) -> Self {
        Filter { b: b.map(|v| v / a[0]), a: [a[1] / a[0], a[2] / a[0]] }
    }
    /// Lets through what is below.
    fn low(hz: f32, rate: f32) -> Self {
        let (s, c) = (TAU * hz.min(rate * 0.45) / rate).sin_cos();
        let q = s * std::f32::consts::FRAC_1_SQRT_2;
        Self::new([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + q, -2.0 * c, 1.0 - q])
    }
    /// Takes away or adds in a wide bow around a place.
    fn bow(hz: f32, db: f32, rate: f32) -> Self {
        let (s, c) = (TAU * hz / rate).sin_cos();
        let (q, k) = (s / 1.6, 10f32.powf(db / 40.0));
        Self::new([1.0 + q * k, -2.0 * c, 1.0 - q * k], [1.0 + q / k, -2.0 * c, 1.0 - q / k])
    }
    /// Rings at one place, as long as it takes to die away.
    fn ring(hz: f32, secs: f32, rate: f32) -> Self {
        let k = (-1.0 / (secs * rate)).exp();
        Self::new([1.0, 0.0, -1.0], [1.0, -2.0 * k * (TAU * hz / rate).cos(), k * k])
    }
    fn run(&self, s: &mut [f32]) {
        let mut held = [0.0f32; 2];
        for v in s {
            let x = *v;
            *v = self.b[0] * x + held[0];
            held = [self.b[1] * x - self.a[0] * *v + held[1], self.b[2] * x - self.a[1] * *v];
        }
    }
}

/// Presses down whatever stands more than `crest` dB above the loudest 50 ms. The level moves in steps of a
/// millisecond with a smooth way between them, before the peak as well as after it, so no edge is cut.
fn press(c: &mut Clip, crest: f32) {
    let top = loudest(c) * 10f32.powf(crest / 20.0);
    let step = (c.rate as usize / 1000).max(1);
    let near = |v: &[f32], i: usize| i.saturating_sub(2)..(i + 3).min(v.len());
    let hold: Vec<f32> =
        c.data.chunks(step).map(|p| (top / p.iter().fold(1e-9f32, |m, v| m.max(v.abs()))).min(1.0)).collect();
    let hold: Vec<f32> =
        (0..hold.len()).map(|i| hold[near(&hold, i)].iter().copied().fold(1.0, f32::min)).collect();
    let hold: Vec<f32> = (0..hold.len())
        .map(|i| {
            let part = &hold[near(&hold, i)];
            part.iter().sum::<f32>() / part.len() as f32
        })
        .collect();
    for (i, v) in c.data.iter_mut().enumerate() {
        let at = ((i as f32 + 0.5) / step as f32 - 0.5).max(0.0);
        let (a, k) = (at as usize, at.fract());
        *v *= hold[a] + (hold[(a + 1).min(hold.len() - 1)] - hold[a]) * k;
    }
}

/// Softens one take. Something that is struck also opens and closes; a loop goes on.
pub fn soften(c: &mut Clip, how: &Soft, looped: bool) {
    c.rate = (c.rate as f32 * how.speed) as u32;
    let rate = c.rate as f32;
    Filter::low(how.cut, rate).run(&mut c.data);
    if how.bite > 0.0 {
        Filter::bow(3000.0, -how.bite, rate).run(&mut c.data);
    }
    let dry = c.clone();
    for t in how.body {
        let mut tone = dry.clone();
        Filter::ring(t.hz, t.secs, rate).run(&mut tone.data);
        let k = t.share * loudest(&dry) / loudest(&tone).max(1e-9);
        c.data.iter_mut().zip(&tone.data).for_each(|(v, t)| *v += t * k);
    }
    if how.crest > 0.0 {
        press(c, how.crest);
        // Once more, because what was pressed is less loud than before.
        press(c, how.crest);
    }
    if !looped {
        let bow = |k: f32| (k.min(1.0) * FRAC_PI_2).sin().powi(2);
        let (n, open) = (c.data.len() as f32, how.ease * 0.001 * rate);
        for (i, v) in c.data.iter_mut().enumerate() {
            let i = i as f32;
            *v *= bow((i + 1.0) / open.max(1.0)) * bow((n - i) / (n * 0.35));
        }
    }
}

/// The loudest 50 ms as the ear weighs them.
pub fn heard(c: &Clip) -> f32 {
    let mut ear = Ear::default();
    loudest(&Clip { rate: c.rate, data: c.data.iter().map(|v| ear.hear(*v) as f32).collect() })
}
