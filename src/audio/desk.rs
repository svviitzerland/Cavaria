//! A plain stand-in for the band until its own files are here: one soft struck tone that plays the
//! pages in `assets/music`.
use std::f32::consts::{FRAC_PI_4, TAU};

/// Samples in one block, and one block of stereo sound.
pub const BLOCK: usize = 64;
pub type Block = [[f32; 2]; BLOCK];

/// A note: when it begins and how long it rings, in seconds, its height in half tones with 60 for
/// middle C, and how hard it is struck.
#[derive(Clone, Copy)]
pub struct Event {
    at: f32,
    secs: f32,
    key: f32,
    touch: f32,
}

/// A piece, ready to be played.
#[derive(Clone, Default)]
pub struct Piece {
    pub events: Vec<Event>,
    /// Seconds from the beginning to the end of the last bar.
    pub bars: Vec<f32>,
}
impl Piece {
    /// A page is the beats in a minute, then lines of `beat length touch keys`.
    pub fn read(text: &str) -> Result<Piece, String> {
        let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with(';'));
        let number = |s: &str| s.parse::<f32>().map_err(|_| format!("{s} is not a number"));
        let beat = 60.0 / number(lines.next().unwrap_or_default())?;
        let mut events = vec![];
        for l in lines {
            let v = l.split_whitespace().map(number).collect::<Result<Vec<f32>, _>>()?;
            // A chord is rolled a little from below.
            for (i, key) in v.iter().skip(3).enumerate() {
                let (at, secs) = (v[0] * beat + i as f32 * 0.03, v[1] * beat);
                events.push(Event { at, secs, key: *key, touch: v[2] });
            }
        }
        let end = events.iter().map(|n| n.at + n.secs).fold(0.0, f32::max);
        Ok(Piece { events, bars: vec![0.0, end] })
    }
}

struct Tone {
    t: f32,
    secs: f32,
    /// Phase and turns in a frame of the ground tone.
    phase: f32,
    step: f32,
    vol: f32,
    side: [f32; 2],
}

pub struct Band {
    dt: f32,
    piece: Piece,
    /// Seconds since the piece began, and the next note of it.
    t: f32,
    next: usize,
    tones: Vec<Tone>,
}
impl Band {
    pub fn new(rate: f32) -> Self {
        Band { dt: 1.0 / rate, piece: Piece::default(), t: 0.0, next: 0, tones: vec![] }
    }
    pub fn open(&mut self, piece: Piece) {
        (self.piece, self.t, self.next) = (piece, 0.0, 0);
    }
    /// Nothing more comes, and nothing can be heard any more.
    pub fn over(&self) -> bool {
        self.next == self.piece.events.len() && self.tones.is_empty()
    }
    /// The next block, finished.
    pub fn play(&mut self, out: &mut Block) {
        while let Some(n) = self.piece.events.get(self.next).filter(|n| n.at <= self.t) {
            let a = ((n.key - 60.0) / 40.0).clamp(-0.6, 0.6) * FRAC_PI_4 + FRAC_PI_4;
            self.tones.push(Tone {
                t: 0.0,
                secs: n.secs,
                phase: 0.0,
                step: 440.0 * ((n.key - 69.0) / 12.0).exp2() * self.dt,
                vol: n.touch * 0.17,
                side: [a.cos(), a.sin()],
            });
            self.next += 1;
        }
        *out = [[0.0; 2]; BLOCK];
        for frame in out {
            for t in &mut self.tones {
                t.t += self.dt;
                t.phase = (t.phase + t.step).fract();
                let fall = (1.0 - t.t / t.secs).max(0.0);
                // Upper partials are weaker and die sooner.
                let p = t.phase * TAU;
                let wave = p.sin() + (2.0 * p).sin() * 0.3 * fall + (3.0 * p).sin() * 0.12 * fall * fall;
                let v = wave * t.vol * (t.t * 80.0).min(1.0) * fall * fall;
                frame[0] += v * t.side[0];
                frame[1] += v * t.side[1];
            }
        }
        self.t += BLOCK as f32 * self.dt;
        self.tones.retain(|t| t.t < t.secs);
    }
}
