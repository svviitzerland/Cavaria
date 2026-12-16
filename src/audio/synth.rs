//! A small software synthesiser. Everything the game plays is made of these voices.
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wave {
    Sine,
    Tri,
    Saw,
    Noise,
    /// Two-operator FM: modulator ratio and depth. Bells, metal, glass.
    Fm(f32, f32),
    /// A sung vowel, 0..=4 for "ah eh ee oh oo".
    Vox(u8),
}

/// Which volume slider a voice follows.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Bus {
    Sfx,
    Music,
}

#[derive(Clone, Copy, Debug)]
pub struct Voice {
    pub wave: Wave,
    pub freq: f32,
    /// Frequency reached at the end of the decay.
    pub to: f32,
    pub atk: f32,
    pub hold: f32,
    pub dec: f32,
    pub vol: f32,
    /// -1 left .. 1 right.
    pub pan: f32,
    /// Low-pass cutoff in Hz.
    pub cut: f32,
    /// Reverb send.
    pub wet: f32,
    pub delay: f32,
    pub bus: Bus,
}
impl Default for Voice {
    fn default() -> Self {
        Voice {
            wave: Wave::Sine,
            freq: 440.0,
            to: 0.0,
            atk: 0.002,
            hold: 0.0,
            dec: 0.2,
            vol: 0.2,
            pan: 0.0,
            cut: 18000.0,
            wet: 0.25,
            delay: 0.0,
            bus: Bus::Sfx,
        }
    }
}

struct Live {
    v: Voice,
    t: f32,
    phase: f32,
    lp: f32,
    /// Band-pass states for the three formants.
    bands: [[f32; 2]; 3],
}

const FORMANTS: [[f32; 3]; 5] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [300.0, 2250.0, 3000.0],
    [500.0, 900.0, 2400.0],
    [340.0, 800.0, 2250.0],
];

const MAX_VOICES: usize = 320;
const LINES: [usize; 4] = [1687, 2053, 2477, 2903];

pub struct Synth {
    rate: f32,
    live: Vec<Live>,
    noise: u32,
    lines: [Vec<f32>; 4],
    at: [usize; 4],
    damp: [f32; 4],
    /// 0 tight tunnel .. 1 cathedral.
    pub space: f32,
    space_now: f32,
    pub master: f32,
    pub sfx: f32,
    pub music: f32,
    limit: f32,
}

impl Synth {
    pub fn new(rate: f32) -> Self {
        let k = rate / 48000.0;
        Synth {
            rate,
            live: Vec::with_capacity(MAX_VOICES),
            noise: 0x1234_5678,
            lines: LINES.map(|n| vec![0.0; ((n as f32 * k) as usize).max(8)]),
            at: [0; 4],
            damp: [0.0; 4],
            space: 0.3,
            space_now: 0.3,
            master: 0.8,
            sfx: 1.0,
            music: 1.0,
            limit: 1.0,
        }
    }
    pub fn play(&mut self, v: Voice) {
        if self.live.len() >= MAX_VOICES {
            // Drop whichever voice is nearest its end.
            let left = |l: &Live| l.v.atk + l.v.hold + l.v.dec - l.t;
            if let Some(i) =
                (0..self.live.len()).min_by(|a, b| left(&self.live[*a]).total_cmp(&left(&self.live[*b])))
            {
                self.live.swap_remove(i);
            }
        }
        self.live.push(Live { v, t: -v.delay, phase: 0.0, lp: 0.0, bands: [[0.0; 2]; 3] });
    }
    /// Fades what is sounding and forgets what was still to come.
    pub fn stop(&mut self, bus: Bus) {
        self.live.retain(|l| l.v.bus != bus || l.t >= 0.0);
        for l in self.live.iter_mut().filter(|l| l.v.bus == bus) {
            l.v.hold = 0.0;
            l.v.dec = l.v.dec.min(0.3);
        }
    }
    pub fn voices(&self) -> usize {
        self.live.len()
    }

    /// Fills interleaved stereo samples.
    pub fn render(&mut self, out: &mut [f32]) {
        let dt = 1.0 / self.rate;
        for frame in out.chunks_exact_mut(2) {
            let (mut l, mut r, mut send) = (0.0f32, 0.0f32, 0.0f32);
            for a in &mut self.live {
                a.t += dt;
                if a.t < 0.0 {
                    continue;
                }
                let v = &a.v;
                let after = a.t - v.atk - v.hold;
                let env = if a.t < v.atk {
                    a.t / v.atk
                } else if after < 0.0 {
                    1.0
                } else {
                    let k = (1.0 - after / v.dec).max(0.0);
                    k * k * k
                };
                let prog = ((a.t - v.atk) / (v.hold + v.dec)).clamp(0.0, 1.0);
                let mut f = if v.to > 0.0 { v.freq + (v.to - v.freq) * prog.sqrt() } else { v.freq };
                if matches!(v.wave, Wave::Vox(_)) {
                    // Vibrato arrives late, as it does when people sing.
                    f *= 1.0 + 0.011 * (a.t * 5.6 * TAU).sin() * (a.t * 2.2).min(1.0);
                }
                a.phase = (a.phase + f * dt).fract();
                let p = a.phase;
                let raw = match v.wave {
                    Wave::Sine => (p * TAU).sin(),
                    Wave::Tri => 1.0 - 4.0 * (p - 0.5).abs(),
                    Wave::Saw => 1.0 - 2.0 * p,
                    Wave::Noise => {
                        self.noise ^= self.noise << 13;
                        self.noise ^= self.noise >> 17;
                        self.noise ^= self.noise << 5;
                        self.noise as f32 / u32::MAX as f32 * 2.0 - 1.0
                    }
                    Wave::Fm(ratio, depth) => {
                        let m = (a.t * f * ratio * TAU).sin() * depth * env;
                        (p * TAU + m).sin()
                    }
                    Wave::Vox(vowel) => {
                        let src = (1.0 - 2.0 * p) * 0.8 + (p * TAU).sin() * 0.4;
                        let mut s = 0.0;
                        for (i, b) in a.bands.iter_mut().enumerate() {
                            let fc = FORMANTS[vowel as usize % 5][i];
                            let g = (2.0 * (std::f32::consts::PI * fc / self.rate).sin()).min(0.9);
                            let q = [0.14, 0.12, 0.10][i];
                            b[0] += g * b[1];
                            let hi = src - b[0] - q * b[1];
                            b[1] += g * hi;
                            s += b[1] * [0.55, 0.30, 0.12][i];
                        }
                        s * 0.26
                    }
                };
                let k = 1.0 - (-TAU * v.cut * dt).exp();
                a.lp += (raw - a.lp) * k;
                let s = a.lp * env * v.vol * if v.bus == Bus::Music { self.music } else { self.sfx };
                let ang = (v.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                l += s * ang.cos();
                r += s * ang.sin();
                send += s * v.wet;
            }
            // Feedback delay network with a Householder mix.
            self.space_now += (self.space - self.space_now) * dt * 1.5;
            let fb = 0.62 + self.space_now * 0.30;
            let tap: [f32; 4] = std::array::from_fn(|i| self.lines[i][self.at[i]]);
            let sum = tap.iter().sum::<f32>() * 0.5;
            for i in 0..4 {
                self.damp[i] += (tap[i] - sum - self.damp[i]) * (0.55 - self.space_now * 0.15);
                let n = self.lines[i].len();
                self.lines[i][self.at[i]] = send * 0.5 + self.damp[i] * fb + 1e-18;
                self.at[i] = (self.at[i] + 1) % n;
            }
            let wet = 0.35 + self.space_now * 0.55;
            l += (tap[0] - tap[2]) * wet;
            r += (tap[1] - tap[3]) * wet;
            // Soft limiter so crowds of sounds never clip.
            let peak = l.abs().max(r.abs()) * self.master;
            let want = if peak > 0.85 { 0.85 / peak } else { 1.0 };
            self.limit += (want - self.limit) * if want < self.limit { 0.2 } else { 0.0002 };
            frame[0] = (l * self.master * self.limit).clamp(-1.0, 1.0);
            frame[1] = (r * self.master * self.limit).clamp(-1.0, 1.0);
        }
        self.live.retain(|a| a.t < a.v.atk + a.v.hold + a.v.dec);
    }
}
