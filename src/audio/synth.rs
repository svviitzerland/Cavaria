//! The mixer: a small software synthesiser plus playback of recorded clips and ambience loops, with
//! the score under them.
use super::Msg;
use super::adpcm::Clip;
use super::bank::{AMB, Bank, DRIFT, G, bank};
use super::director::Cue;
use super::score::Score;
use std::f32::consts::{SQRT_2, TAU};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Wave {
    Sine,
    Tri,
    Saw,
    Noise,
    /// Two-operator FM: modulator ratio and depth. Metal, glass, chimes.
    Fm(f32, f32),
    /// A held vowel, 0..=4 for "ah eh ee oh oo".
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

/// One recorded clip, played once.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    /// Index into the bank.
    pub clip: u16,
    pub vol: f32,
    pub pan: f32,
    /// Playback speed; 1 is the recorded pitch.
    pub rate: f32,
    /// Low-pass cutoff in Hz.
    pub cut: f32,
    /// Reverb send.
    pub wet: f32,
    pub delay: f32,
    pub bus: Bus,
}
impl Default for Shot {
    fn default() -> Self {
        Shot { clip: 0, vol: 1.0, pan: 0.0, rate: 1.0, cut: 18000.0, wet: 0.12, delay: 0.0, bus: Bus::Sfx }
    }
}

/// Anything the mixer can be asked to play.
#[derive(Clone, Copy, Debug)]
pub enum Sound {
    Tone(Voice),
    Shot(Shot),
}
impl Sound {
    pub fn delay(&self) -> f32 {
        match self {
            Sound::Tone(v) => v.delay,
            Sound::Shot(s) => s.delay,
        }
    }
    pub fn delay_mut(&mut self) -> &mut f32 {
        match self {
            Sound::Tone(v) => &mut v.delay,
            Sound::Shot(s) => &mut s.delay,
        }
    }
    pub fn bus(&self) -> Bus {
        match self {
            Sound::Tone(v) => v.bus,
            Sound::Shot(s) => s.bus,
        }
    }
}

struct LiveShot {
    s: Shot,
    group: G,
    t: f32,
    pos: f64,
    lp: f32,
    /// Low-pass step, left and right gain: fixed for the clip, so worked out once.
    k: f32,
    gl: f32,
    gr: f32,
    /// Fades to nothing over 15 ms once a newer take of the same sound needs the room.
    dying: bool,
    amp: f32,
}

/// One stretch of an ambience loop, read from somewhere in it.
pub(super) struct Stretch {
    pub pos: f64,
    step: f64,
    vol: f32,
    /// How much of it is over, from 0 to 1, and how much goes by with each sample. In 32 bits the rounding
    /// adds up until a stretch lasts longer than the recording.
    pub t: f64,
    by: f64,
}
impl Stretch {
    /// The longest one, in seconds. A short recording gives shorter ones, so that there is a choice.
    const LONGEST: f32 = 9.0;
    fn secs(c: &Clip) -> f32 {
        (c.data.len() as f32 / c.rate as f32 * 0.6).min(Self::LONGEST)
    }
    /// Three dice from 0 to 1 say how fast it goes, where it begins, and how much softer it is, up to `drift`.
    pub fn new(c: &Clip, rate: f32, drift: f32, [pace, place, soft]: [f32; 3]) -> Self {
        let pace = 0.96 + 0.08 * pace;
        let room = c.data.len() as f32 - Self::secs(c) * pace * c.rate as f32 - 8.0;
        Stretch {
            pos: f64::from(place * room.max(0.0)),
            step: f64::from(c.rate as f32 * pace) / f64::from(rate),
            vol: 1.0 - drift * soft,
            t: 0.0,
            by: 1.0 / (f64::from(rate) * f64::from(Self::secs(c))),
        }
    }
    /// Begins anywhere.
    fn anywhere(c: &Clip, rate: f32, drift: f32, noise: &mut u32) -> Self {
        Self::new(c, rate, drift, std::array::from_fn(|_| f32::midpoint(1.0, rand(noise))))
    }
    /// The next sample. It swells and fades in a bow, and two that are half a stretch apart are always
    /// as loud together.
    pub fn next(&mut self, c: &Clip) -> f32 {
        // In plain steps, because `fract` and a `map` over two places are each a call for every sample.
        let i = self.pos as usize;
        let k = (self.pos - i as f64) as f32;
        let at = |i: usize| c.data.get(i).copied().unwrap_or(0.0);
        let (a, b) = (at(i), at(i + 1));
        let bow = 4.0 * (self.t * (1.0 - self.t)) as f32;
        self.pos += self.step;
        self.t += self.by;
        (a + (b - a) * k) * bow * self.vol
    }
}

/// An ambience loop. It does not go round: each ear hears one stretch after the other from anywhere in the
/// recording, and each fades into the next. So no gust comes back in time, and no evening is like the last.
struct Loop {
    clip: usize,
    gain: f32,
    want: f32,
    ears: [[Stretch; 2]; 2],
    /// Low-pass state of both ears.
    lp: [f32; 2],
}

struct Live {
    v: Voice,
    t: f32,
    phase: f32,
    lp: f32,
    /// Band-pass states for the three formants.
    bands: [[f32; 2]; 3],
    /// Low-pass step, left and right gain and formant coefficients: fixed for the voice, so
    /// worked out once instead of for every sample.
    k: f32,
    gl: f32,
    gr: f32,
    fg: [f32; 3],
}

/// White noise, -1 to 1.
fn rand(noise: &mut u32) -> f32 {
    *noise ^= *noise << 13;
    *noise ^= *noise >> 17;
    *noise ^= *noise << 5;
    *noise as f32 / u32::MAX as f32 * 2.0 - 1.0
}

/// Low-pass step for a cutoff, and the left and right gains for a pan.
fn shape(rate: f32, cut: f32, pan: f32) -> (f32, f32, f32) {
    let dt = 1.0 / rate;
    let k = 1.0 - (-TAU * cut * dt).exp();
    let ang = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (k, ang.cos(), ang.sin())
}

const FORMANTS: [[f32; 3]; 5] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [300.0, 2250.0, 3000.0],
    [500.0, 900.0, 2400.0],
    [340.0, 800.0, 2250.0],
];

const MAX_VOICES: usize = 320;
/// Recorded clips sounding at once, and takes of one group at once.
pub const MAX_SHOTS: usize = 40;
pub const MAX_PER_GROUP: usize = 4;
const LINES: [usize; 4] = [1687, 2053, 2477, 2903];
/// Level of the score with its slider all the way up. With the usual settings a piece is heard
/// near -29 LUFS, 4 dB under the desk of the band: about as loud as the birds, and well under digging.
const SCORE: f32 = 1.8;
/// The share left of it when it steps back.
const BACK: f32 = 0.3;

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
    bank: &'static Bank,
    shots: Vec<LiveShot>,
    loops: Vec<Loop>,
    /// How far under the ground the listener is, 0 to 1, and on which side the fire burns.
    under: f32,
    under_now: f32,
    fire: f32,
    fire_now: f32,
    pub score: Score,
    /// Level of the score: what it follows the slider with, and how far it has stepped back.
    score_now: f32,
    back: bool,
    back_now: f32,
}

impl Synth {
    pub fn new(rate: f32) -> Self {
        let k = rate / 48000.0;
        let mut noise = 0x1234_5678;
        let mut begin = |g: &G, drift: f32| {
            let clip = bank().first(*g);
            let mut half =
                |t: f64| Stretch { t, ..Stretch::anywhere(&bank().clips[clip], rate, drift, &mut noise) };
            let ears = [[half(0.0), half(0.5)], [half(0.0), half(0.5)]];
            Loop { clip, gain: 0.0, want: 0.0, ears, lp: [0.0; 2] }
        };
        let loops = AMB.iter().zip(DRIFT).map(|(g, drift)| begin(g, drift)).collect();
        Synth {
            rate,
            live: Vec::with_capacity(MAX_VOICES),
            noise,
            lines: LINES.map(|n| vec![0.0; ((n as f32 * k) as usize).max(8)]),
            at: [0; 4],
            damp: [0.0; 4],
            space: 0.3,
            space_now: 0.3,
            master: 0.8,
            sfx: 1.0,
            music: 1.0,
            limit: 1.0,
            bank: bank(),
            shots: Vec::with_capacity(MAX_SHOTS * 2),
            loops,
            under: 0.0,
            under_now: 0.0,
            fire: 0.0,
            fire_now: 0.0,
            score: Score::new(rate),
            score_now: 0.0,
            back: false,
            back_now: 1.0,
        }
    }
    /// For the device: the score is worked out on a thread of its own.
    pub fn live(rate: f32) -> Self {
        Synth { score: Score::live(rate), ..Self::new(rate) }
    }
    /// Does what the game asks for.
    pub fn obey(&mut self, m: Msg) {
        match m {
            Msg::Play(Sound::Tone(v)) => self.play(v),
            Msg::Play(Sound::Shot(s)) => self.shot(s),
            Msg::Space(s) => self.space = s,
            Msg::Volumes([m, s, u]) => (self.master, self.sfx, self.music) = (m, s, u),
            Msg::Stop(b) => self.stop(b),
            Msg::Ambience(a) => self.ambience(a),
            Msg::Stand { under, fire } => (self.under, self.fire) = (under, fire),
            Msg::Score(Cue::Play(p)) => self.score.play(p),
            Msg::Score(Cue::Fade(secs)) => self.score.fade(secs),
            Msg::Back(b) => self.back = b,
        }
    }
    /// Starts a recorded clip. Older takes of the same sound make way, so rapid hits never pile up.
    pub fn shot(&mut self, s: Shot) {
        let Some(group) = self.bank.group_of.get(s.clip as usize).copied() else { return };
        let same = self.shots.iter().filter(|l| !l.dying && l.group == group).count();
        if same >= MAX_PER_GROUP
            && let Some(old) = self
                .shots
                .iter_mut()
                .filter(|l| !l.dying && l.group == group)
                .max_by(|a, b| a.pos.total_cmp(&b.pos))
        {
            old.dying = true;
        }
        if self.shots.iter().filter(|l| !l.dying).count() >= MAX_SHOTS {
            // Whatever has least left to give makes way.
            let clips = &self.bank.clips;
            let left =
                |l: &LiveShot| l.s.vol * (1.0 - l.pos as f32 / clips[l.s.clip as usize].data.len() as f32);
            if let Some(l) =
                self.shots.iter_mut().filter(|l| !l.dying).min_by(|a, b| left(a).total_cmp(&left(b)))
            {
                l.dying = true;
            }
        }
        if self.shots.len() >= MAX_SHOTS * 2 {
            self.shots.swap_remove(0);
        }
        let (k, gl, gr) = shape(self.rate, s.cut, s.pan);
        self.shots.push(LiveShot {
            s,
            group,
            t: -s.delay,
            pos: 0.0,
            lp: 0.0,
            k,
            gl,
            gr,
            dying: false,
            amp: 1.0,
        });
    }
    /// Sets how loud each ambience loop should be; they glide there over a second or two.
    pub fn ambience(&mut self, want: [f32; AMB.len()]) {
        for (l, w) in self.loops.iter_mut().zip(want) {
            l.want = w.clamp(0.0, 2.0);
        }
    }
    /// Recorded clips sounding now.
    pub fn shots(&self) -> usize {
        self.shots.iter().filter(|l| l.t >= 0.0).count()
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
        let (k, gl, gr) = shape(self.rate, v.cut, v.pan);
        let fg = match v.wave {
            Wave::Vox(vowel) => std::array::from_fn(|i| {
                let fc = FORMANTS[vowel as usize % 5][i];
                (2.0 * (std::f32::consts::PI * fc / self.rate).sin()).min(0.9)
            }),
            _ => [0.0; 3],
        };
        self.live.push(Live { v, t: -v.delay, phase: 0.0, lp: 0.0, bands: [[0.0; 2]; 3], k, gl, gr, fg });
    }
    /// Fades what is sounding and forgets what was still to come.
    pub fn stop(&mut self, bus: Bus) {
        self.shots.retain(|l| l.s.bus != bus || l.t >= 0.0);
        self.shots.iter_mut().filter(|l| l.s.bus == bus).for_each(|l| l.dying = true);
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
        // The score comes first, with its own room; everything else is laid over it.
        out.fill(0.0);
        self.score.render(out);
        // Weather is dull when it is heard through the ground.
        self.under_now += (self.under - self.under_now) * (out.len() as f32 * dt).min(1.0);
        self.fire_now += (self.fire - self.fire_now) * (out.len() as f32 * dt * 2.0).min(1.0);
        let (dull, ..) = shape(self.rate, 14000.0 * (1.0 - self.under_now).powi(3) + 420.0, 0.0);
        let (_, fl, fr) = shape(self.rate, 1.0, self.fire_now);
        for frame in out.as_chunks_mut::<2>().0 {
            let back = if self.back { BACK } else { 1.0 };
            self.back_now += (back - self.back_now) * dt * if self.back { 0.9 } else { 0.3 };
            self.score_now += (self.music * SCORE - self.score_now) * dt * 12.0;
            let score = self.score_now * self.back_now;
            let (mut l, mut r, mut send) = (frame[0] * score, frame[1] * score, 0.0f32);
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
                    // Vibrato arrives late, as it does in a held voice.
                    f *= 1.0 + 0.011 * (a.t * 5.6 * TAU).sin() * (a.t * 2.2).min(1.0);
                }
                a.phase = (a.phase + f * dt).fract();
                let p = a.phase;
                let raw = match v.wave {
                    Wave::Sine => (p * TAU).sin(),
                    Wave::Tri => 1.0 - 4.0 * (p - 0.5).abs(),
                    Wave::Saw => 1.0 - 2.0 * p,
                    Wave::Noise => rand(&mut self.noise),
                    Wave::Fm(ratio, depth) => {
                        let m = (a.t * f * ratio * TAU).sin() * depth * env;
                        (p * TAU + m).sin()
                    }
                    Wave::Vox(_) => {
                        let src = (1.0 - 2.0 * p) * 0.8 + (p * TAU).sin() * 0.4;
                        let mut s = 0.0;
                        for (i, b) in a.bands.iter_mut().enumerate() {
                            let g = a.fg[i];
                            let q = [0.14, 0.12, 0.10][i];
                            b[0] += g * b[1];
                            let hi = src - b[0] - q * b[1];
                            b[1] += g * hi;
                            s += b[1] * [0.55, 0.30, 0.12][i];
                        }
                        s * 0.26
                    }
                };
                a.lp += (raw - a.lp) * a.k;
                let s = a.lp * env * v.vol * if v.bus == Bus::Music { self.music } else { self.sfx };
                l += s * a.gl;
                r += s * a.gr;
                send += s * v.wet;
            }
            for a in &mut self.shots {
                a.t += dt;
                if a.t < 0.0 {
                    continue;
                }
                let c = &self.bank.clips[a.s.clip as usize];
                let i = a.pos as usize;
                if i + 1 >= c.data.len() || a.amp <= 0.0 {
                    a.amp = 0.0;
                    continue;
                }
                let fr = (a.pos - i as f64) as f32;
                let raw = c.data[i] + (c.data[i + 1] - c.data[i]) * fr;
                a.pos += f64::from(c.rate) / f64::from(self.rate) * f64::from(a.s.rate);
                if a.dying {
                    a.amp -= dt / 0.015;
                }
                a.lp += (raw - a.lp) * a.k;
                let bus = if a.s.bus == Bus::Music { self.music } else { self.sfx };
                let s = a.lp * a.s.vol * a.amp.max(0.0) * bus;
                l += s * a.gl;
                r += s * a.gr;
                send += s * a.s.wet;
            }
            for (i, a) in self.loops.iter_mut().enumerate() {
                if a.gain < 1e-5 && a.want < 1e-5 {
                    continue;
                }
                a.gain += (a.want - a.gain) * dt * 0.7;
                let c = &self.bank.clips[a.clip];
                let mut heard = [0.0; 2];
                for (ear, v) in a.ears.iter_mut().zip(&mut heard) {
                    for s in ear {
                        *v += s.next(c);
                        if s.t >= 1.0 {
                            *s = Stretch::anywhere(c, self.rate, DRIFT[i], &mut self.noise);
                        }
                    }
                }
                let g = a.gain * self.sfx * 0.75;
                match AMB[i] {
                    // A fire burns in one place, everything else is all around.
                    G::AmbFire => heard = [fl, fr].map(|side| heard[0] * side * SQRT_2),
                    G::AmbDay | G::AmbNight | G::AmbRain | G::AmbWind => {
                        for (v, lp) in heard.iter_mut().zip(&mut a.lp) {
                            *lp += (*v - *lp) * dull;
                            *v = *lp;
                        }
                    }
                    _ => {}
                }
                l += heard[0] * g;
                r += heard[1] * g;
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
            self.limit += (want - self.limit) * if want < self.limit { 0.5 } else { 0.0002 };
            frame[0] = (l * self.master * self.limit).clamp(-1.0, 1.0);
            frame[1] = (r * self.master * self.limit).clamp(-1.0, 1.0);
        }
        self.live.retain(|a| a.t < a.v.atk + a.v.hold + a.v.dec);
        self.shots.retain(|a| a.amp > 0.0);
    }
}
