//! How loud and how bright something is to the ear: for levelling the recordings, for tests and for tools.

/// Weighs a sound like the ear does (ITU-R BS.1770, at 48 kHz): less of the lowest, more above 2 kHz.
#[derive(Default)]
pub struct Ear([[f64; 4]; 2]);
impl Ear {
    const WEIGHTS: [[f64; 5]; 2] = [
        [
            1.535_124_859_586_97,
            -2.691_696_189_406_38,
            1.198_392_810_852_85,
            -1.690_659_293_182_41,
            0.732_480_774_215_85,
        ],
        [1.0, -2.0, 1.0, -1.990_047_454_833_98, 0.990_072_250_366_21],
    ];
    pub fn hear(&mut self, v: f32) -> f64 {
        let mut v = f64::from(v);
        for ([b0, b1, b2, a1, a2], h) in Self::WEIGHTS.iter().zip(&mut self.0) {
            let out = b0 * v + b1 * h[0] + b2 * h[1] - a1 * h[2] - a2 * h[3];
            *h = [v, h[0], out, h[2]];
            v = out;
        }
        v
    }
}

/// Measures stereo at 48 kHz: loudness in LUFS, silence left out, and how bright it is.
#[derive(Default)]
pub struct Meter {
    ears: [Ear; 2],
    power: f64,
    frames: usize,
    /// Power of every tenth of a second.
    pub parts: Vec<f64>,
    /// What each ear heard last, and the power of all steps from one sample to the next, and of all samples.
    last: [f64; 2],
    steps: f64,
    all: f64,
    pub peak: f32,
}
impl Meter {
    pub fn hear(&mut self, stereo: &[f32]) {
        for frame in stereo.as_chunks::<2>().0 {
            for ((s, ear), last) in frame.iter().zip(&mut self.ears).zip(&mut self.last) {
                let v = ear.hear(*s);
                self.power += v * v / 4800.0;
                self.all += v * v;
                self.steps += (v - *last).powi(2);
                *last = v;
                self.peak = self.peak.max(s.abs());
            }
            self.frames += 1;
            if self.frames.is_multiple_of(4800) {
                self.parts.push(std::mem::take(&mut self.power));
            }
        }
    }
    /// Of the whole, and of its loudest 0.4 seconds.
    pub fn loudness(&self) -> [f32; 2] {
        let blocks: Vec<f64> = self.parts.windows(4).map(|w| w.iter().sum::<f64>() / 4.0).collect();
        let db = |p: f64| -0.691 + 10.0 * p.log10();
        let mean = |floor: f64| {
            let v: Vec<f64> = blocks.iter().copied().filter(|p| db(*p) > floor).collect();
            v.iter().sum::<f64>() / v.len().max(1) as f64
        };
        [mean(db(mean(-70.0)) - 10.0), blocks.iter().copied().fold(0.0, f64::max)].map(|p| db(p) as f32)
    }
    /// The middle of what is heard, in Hz: a pure tone is as bright as it is high.
    pub fn brightness(&self) -> f32 {
        let step = (self.steps / self.all.max(1e-12)).sqrt() / 2.0;
        (step.min(1.0).asin() / std::f64::consts::PI * 48000.0) as f32
    }
}
