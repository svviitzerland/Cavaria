//! What every instrument of the band shares: how a note is told, how an instrument is played, and small tools for sound.

/// Samples in one block. Every instrument works block by block.
pub const BLOCK: usize = 64;
/// One block of stereo sound, left and right.
pub type Block = [[f32; 2]; BLOCK];

/// One note as an instrument is told to play it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Note {
    /// Height in half tones, 60 is middle C. Fractions bend it.
    pub key: f32,
    /// How it begins: 0 hardly there, 0.5 medium soft (the usual), 1 the loudest that is ever played here.
    pub touch: f32,
    /// How long it is held, in seconds.
    pub secs: f32,
    /// For voices that can swell: strength in the middle and at the end, like `touch`. Struck and plucked ones ignore it.
    pub swell: [f32; 2],
    /// Bound to the note before it in the same line: no new start, the tone goes over.
    pub bound: bool,
}

impl Note {
    pub fn new(key: f32, touch: f32, secs: f32) -> Self {
        Self { key, touch, secs, swell: [touch; 2], bound: false }
    }
    pub fn hz(&self) -> f32 {
        440.0 * ((self.key - 69.0) / 12.0).exp2()
    }
}

/// An instrument, or a section of the same ones.
pub trait Voice: Send {
    /// A note begins `wait` samples from now (less than a block).
    fn note(&mut self, note: &Note, wait: usize);
    /// The right pedal of the piano, from 0 (up) to 1 (down). Others do not care.
    fn pedal(&mut self, _down: f32) {}
    /// Adds the next block to `out`: the dry sound, as two microphones close to the instrument hear it.
    fn play(&mut self, out: &mut Block);
    /// Nothing sounds any more, so that `play` may be left out.
    fn still(&self) -> bool;
}

/// White noise from -1 to 1, the same at every start.
#[derive(Clone)]
pub struct Noise(pub u32);
impl Noise {
    pub fn draw(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
    /// A steady value from 0 to 1 for a number, always the same.
    pub fn fixed(n: u32) -> f32 {
        let mut x = n.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
        x ^= x >> 15;
        x = x.wrapping_mul(0x85eb_ca6b);
        x ^= x >> 13;
        x = x.wrapping_mul(0xc2b2_ae35);
        x ^= x >> 16;
        x as f32 / u32::MAX as f32
    }
}

pub fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}
