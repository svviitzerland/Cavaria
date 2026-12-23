//! Game audio: recorded sounds for the world, ambience loops and a quiet score.
//!
//! Everything physical (digging, steps, trees, water, doors, blows) is a real recording from
//! `assets/sounds`, made kinder to the ear on load (`soften.rs`) and picked by material. The synthesiser is
//! kept for what has no recording: magic, chimes, laughs and the crickets close by. The score is played by
//! a band of its own: felt piano, muted strings, guitar, harp and celesta (`seats.rs`) in one hall
//! (`hall.rs`) at one desk (`desk.rs`), from pages of text (`page.rs`). It is worked out ahead of time
//! (`score.rs`), and `director.rs` decides which piece plays when.
pub mod adpcm;
pub mod band;
pub mod bank;
mod crickets;
pub mod desk;
pub mod director;
pub mod hall;
mod life;
pub mod meter;
pub mod page;
pub mod piano;
pub mod plucked;
pub mod score;
pub mod seats;
mod soften;
pub mod strings;
pub mod synth;
#[cfg(test)]
mod tests;

use crate::sim::arrive::Style;
use crate::sim::db::Timbre;
use crate::sim::db::{BiomeDef, TileId, tile, tile_def};
use crate::sim::game::{Fx, Sfx};
use crate::sim::nature::Weather;
use crate::sim::rng::Rng;
use bank::{AMB, G, bank};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use crickets::{CLOSE, Cricket};
use director::{Cue, Director};
use glam::Vec2;
use std::sync::mpsc::{Receiver, Sender, channel};
pub use synth::{Bus, Shot, Sound, Synth, Voice, Wave};

/// What the game tells the mixer.
#[derive(Clone, Copy)]
pub enum Msg {
    Play(Sound),
    Space(f32),
    Volumes([f32; 3]),
    Stop(Bus),
    Ambience([f32; AMB.len()]),
    /// How far under the ground the listener stands, 0 to 1, and on which side the fire burns, -1 to 1.
    Stand {
        under: f32,
        fire: f32,
    },
    Score(Cue),
    /// The score steps back while this holds.
    Back(bool),
}

/// Slow-changing facts the music and ambience react to.
pub struct Mood<'a> {
    /// The title screen, with its own world behind it.
    pub title: bool,
    pub biome: &'a BiomeDef,
    /// Layer under the ground, 0 for the first.
    pub layer: usize,
    /// What falls here is snow: it is seen, not heard, and the wind carries it.
    pub snow: bool,
    pub stir: f32,
    /// A tide, or something great hunts nearby.
    pub danger: bool,
    /// Something hostile is in sight.
    pub foe: bool,
    /// A raid, a siege or a fall: no time for music.
    pub still: bool,
    /// Share of the day gone, and the share at which night begins.
    pub time: f32,
    pub dusk: f32,
    /// 0 tight tunnel .. 1 huge cave.
    pub space: f32,
    pub hush: f32,
    /// The sky, as the simulation leaves it.
    pub weather: Weather,
    /// Tiles below the ground surface where the listener stands; negative when up in the air.
    pub depth: f32,
    /// 0 no water nearby .. 1 surrounded by it.
    pub water: f32,
    /// Near the Hearth.
    pub home: bool,
    /// The nearest fire: how near it is, 0 to 1, and on which side, -1 to 1.
    pub fire: (f32, f32),
    /// How many birds and crickets there are at this time of the year, 0 to 1.
    pub life: f32,
}

/// How a struck tile sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mat {
    Dirt,
    Sand,
    Snow,
    Leaves,
    Chop,
    Wood,
    Stone,
    Ore,
    Metal,
    Crystal,
    Glass,
    Mute,
}

pub fn material(t: TileId) -> Mat {
    let d = tile_def(t);
    match t {
        tile::SAND => Mat::Sand,
        tile::SNOW => Mat::Snow,
        tile::LEAVES
        | tile::TALLGRASS
        | tile::FLOWER
        | tile::BERRYBUSH
        | tile::SAPLING
        | tile::BARLEY
        | tile::EMBERBLOOM
        | tile::MUSHROOM
        | tile::ROOTS
        | tile::ROPE
        | tile::RUG
        | tile::BANNER
        | tile::PAPERLAMP => Mat::Leaves,
        tile::TRUNK | tile::STUMP => Mat::Chop,
        _ if d.ore => Mat::Ore,
        _ => match d.timbre {
            Timbre::Soft => Mat::Dirt,
            Timbre::Wood => Mat::Wood,
            Timbre::Stone => Mat::Stone,
            Timbre::Metal => Mat::Metal,
            Timbre::Crystal => Mat::Crystal,
            Timbre::Glass => Mat::Glass,
            Timbre::Mute => Mat::Mute,
        },
    }
}

/// The recording for a footstep on a tile, its level and its speed.
fn step_of(t: TileId) -> (G, f32, f32) {
    match material(t) {
        _ if matches!(t, tile::GRASS | tile::MOSSLOAM) => (G::StepGrass, 1.0, 1.0),
        Mat::Dirt => (G::StepDirt, 1.0, 1.0),
        Mat::Leaves => (G::StepGrass, 1.0, 1.05),
        Mat::Sand => (G::Sand, 0.35, 1.2),
        Mat::Snow => (G::StepSnow, 1.0, 1.0),
        Mat::Wood | Mat::Chop => (G::StepWood, 1.0, 1.0),
        Mat::Glass if t == tile::ICE || crate::sim::ice::is_ice(t) => (G::StepStone, 0.9, 1.1),
        _ => (G::StepStone, 1.0, 1.0),
    }
}

pub struct Audio {
    tx: Sender<Msg>,
    /// Keeps the device stream alive; dropping it silences the game.
    _stream: Option<cpal::Stream>,
    /// Records sounds instead of playing them, for tests and tools.
    pub log: Option<Vec<Sound>>,
    rng: Rng,
    pub ear: Vec2,
    /// The five notes that chimes are made of, as half tones above a root, which counts from middle C at 60.
    root: i32,
    scale: [i32; 5],
    bar_t: f32,
    beat_t: f32,
    beat: u32,
    /// The take each group played last, so the next one differs.
    last: Vec<u16>,
    /// How loud each ambience loop is asked to be, in the order of `bank::AMB`.
    pub amb: [f32; AMB.len()],
    /// How far the night is, 0 to 1: everything the hands do is softer then.
    calm: f32,
    crickets: [Cricket; CLOSE],
    flash: f32,
    director: Director,
    /// Seconds until the score comes forward again after a foe was seen.
    foe_t: f32,
}

/// Seconds after the last sight of a foe until the score comes forward again.
const FOE_GONE: f32 = 6.0;
/// The Stir above which the deep breathes. The score steps back for it, and none begins.
const UNEASY: f32 = 35.0;

/// Hertz of a key, counted in half tones with middle C at 60.
pub fn pitch(key: i32) -> f32 {
    440.0 * ((key - 69) as f32 / 12.0).exp2()
}

fn open(rx: Receiver<Msg>) -> Option<cpal::Stream> {
    let dev = cpal::default_host().default_output_device()?;
    let conf = dev.default_output_config().ok()?;
    let fmt = conf.sample_format();
    let conf: cpal::StreamConfig = conf.into();
    let ch = conf.channels as usize;
    let mut syn = Synth::live(conf.sample_rate as f32);
    // Reused for every buffer: the sound thread never allocates while playing.
    let mut tmp: Vec<f32> = vec![];
    let mut fill = move |frames: usize, out: &mut dyn FnMut(&[f32])| {
        for m in rx.try_iter() {
            syn.obey(m);
        }
        tmp.resize(frames * 2, 0.0);
        syn.render(&mut tmp);
        out(&tmp);
    };
    let err = |e| eprintln!("audio: {e}");
    let spread = move |s: &[f32], f: usize, c: usize| match c {
        0 | 1 if ch > 1 => s[f * 2 + c],
        0 => f32::midpoint(s[f * 2], s[f * 2 + 1]),
        _ => 0.0,
    };
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev.build_output_stream(
            conf,
            move |d: &mut [f32], _: &_| {
                fill(d.len() / ch, &mut |s| {
                    for (i, v) in d.iter_mut().enumerate() {
                        *v = spread(s, i / ch, i % ch);
                    }
                });
            },
            err,
            None,
        ),
        cpal::SampleFormat::I16 => dev.build_output_stream(
            conf,
            move |d: &mut [i16], _: &_| {
                fill(d.len() / ch, &mut |s| {
                    for (i, v) in d.iter_mut().enumerate() {
                        *v = (spread(s, i / ch, i % ch) * 32000.0) as i16;
                    }
                });
            },
            err,
            None,
        ),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn sh(vol: f32) -> Shot {
    Shot { vol, ..Default::default() }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}
/// 0 under the open sky .. 1 a dozen tiles down.
fn under(m: &Mood) -> f32 {
    smooth((m.depth - 3.0) / 10.0)
}
/// How much of the day has gone by between two moments, 0 to 1.
fn gone(m: &Mood, from: f32, to: f32) -> f32 {
    smooth((m.time - from) / (to - from))
}
/// 0 by day .. 1 from soon after dark until the first light.
fn night(m: &Mood) -> f32 {
    gone(m, m.dusk - 0.02, m.dusk + 0.05) - gone(m, 0.94, 0.97)
}

/// What each ambience loop should be doing for a mood, in the order of `bank::AMB`.
pub fn ambience(m: &Mood) -> [f32; AMB.len()] {
    let w = &m.weather;
    let under = under(m);
    let deep = ((m.depth - 12.0) / 160.0).clamp(0.0, 1.0);
    let sky = 1.0 - under;
    let rain = w.rain.clamp(0.0, 1.0);
    let high = ((-m.depth - 6.0) / 24.0).clamp(0.0, 1.0);
    // Few of them live where snow falls.
    let life = m.life.clamp(0.0, if m.snow { 0.2 } else { 1.0 });
    let life = sky * life * (1.0 - rain * 0.8) * if w.storm { 0.2 } else { 1.0 };
    // The birds go to rest one by one before dark, and after a quiet moment the crickets begin.
    let birds = 1.0 - gone(m, m.dusk - 0.06, m.dusk + 0.01) + gone(m, 0.955, 0.985);
    let crickets = night(m);
    // Rain is still faintly heard just under the ground.
    let roof = (sky + 0.15 * (1.0 - (m.depth / 30.0).clamp(0.0, 1.0))).min(1.0);
    let (snow, rain) = if m.snow { (rain, 0.0) } else { (0.0, rain) };
    // A winter without birds is not silent: the wind is always there.
    let bare = (1.0 - m.life.clamp(0.0, 1.0)) * 0.12;
    let wind = sky
        * (high * 0.9
            + w.wind.abs() * 0.35
            + if w.storm { 0.6 } else { 0.0 }
            + rain * 0.15
            + snow * 0.25
            + bare);
    let quiet = 1.0 - m.hush * 0.6;
    [
        life * birds,
        life * crickets,
        rain * roof,
        wind.min(1.2),
        under * (0.55 + 0.45 * deep),
        under * (0.25 + 0.75 * deep) * (0.6 + 0.4 * m.space),
        m.water.clamp(0.0, 1.0),
        smooth(m.fire.0),
    ]
    .map(|v| v * quiet)
}

impl Audio {
    /// Opens the default device. Without one the game simply runs silent.
    pub fn new() -> Self {
        // Decode the recordings before the device starts asking for samples.
        bank();
        let (tx, rx) = channel();
        let stream = open(rx);
        if stream.is_none() {
            eprintln!("audio: no usable output device, playing silently");
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self::with(tx, stream, None, now.map_or(5, |d| d.as_nanos() as u64))
    }
    /// Collects sounds for inspection instead of playing them.
    pub fn recorder() -> Self {
        Self::with(channel().0, None, Some(vec![]), 5)
    }
    /// Without a device: whatever it would have been told comes out of the other end.
    pub fn piped() -> (Self, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Self::with(tx, None, None, 5), rx)
    }
    /// The seed is for the score, which may take another course every time the game is opened.
    fn with(tx: Sender<Msg>, stream: Option<cpal::Stream>, log: Option<Vec<Sound>>, seed: u64) -> Self {
        Audio {
            tx,
            _stream: stream,
            log,
            rng: Rng::new(5),
            ear: Vec2::ZERO,
            root: 57,
            scale: [0, 3, 5, 7, 10],
            bar_t: 0.0,
            beat_t: 0.0,
            beat: 0,
            last: vec![u16::MAX; G::ALL.len()],
            amb: [0.0; AMB.len()],
            calm: 0.0,
            crickets: Default::default(),
            flash: 0.0,
            director: Director::new(seed),
            foe_t: 0.0,
        }
    }
    fn send(&self, m: Msg) {
        // The receiver is gone when there is no device; staying silent is right.
        let _ = self.tx.send(m);
    }
    pub fn volumes(&mut self, master: f32, sfx: f32, music: f32) {
        self.send(Msg::Volumes([master, sfx, music]));
        // Less than what the slider shows as 1% is off.
        let cue = self.director.turn(music >= 0.005);
        self.cue(cue);
    }
    fn cue(&self, c: Option<Cue>) {
        if let Some(c) = c {
            self.send(Msg::Score(c));
        }
    }
    fn out(&mut self, s: Sound) {
        if let Some(l) = &mut self.log {
            l.push(s);
        }
        self.send(Msg::Play(s));
    }
    pub fn play(&mut self, v: Voice) {
        self.out(Sound::Tone(v));
    }
    /// Another world, or the title screen: what belonged to the old one fades out.
    pub fn travel(&mut self) {
        self.send(Msg::Stop(Bus::Music));
        let cue = self.director.travel();
        self.cue(cue);
    }
    /// Something the score must not play over.
    pub fn hush(&mut self) {
        let cue = self.director.hush(3.5);
        self.cue(cue);
    }
    /// The game stands still under a menu; what plays plays on.
    pub fn wait(&mut self, dt: f32) {
        self.director.wait(dt);
    }
    /// Loudness, pan, cutoff and reverb for a sound heard from a place in the world; None when too far.
    fn place(&self, at: Vec2) -> Option<(f32, f32, f32, f32)> {
        let d = at - self.ear;
        let dist = d.length();
        let g = 1.0 / (1.0 + (dist / 9.0).powi(2));
        (g >= 0.03).then(|| (g, d.x / 16.0, 18000.0 / (1.0 + dist * 0.06), dist * 0.012))
    }
    /// Plays a voice heard from a place in the world.
    fn at(&mut self, at: Vec2, mut v: Voice) {
        let Some((g, pan, cut, wet)) = self.place(at) else { return };
        v.pan = (v.pan + pan).clamp(-0.85, 0.85);
        v.vol *= g;
        v.cut = v.cut.min(cut);
        v.wet = (v.wet + wet).min(0.8);
        self.play(v);
    }
    /// A take from a group, never the one it played last.
    fn take(&mut self, g: G) -> u16 {
        let r = bank().group(g);
        let n = r.len();
        let last = self.last[g as usize];
        let mut i = r.start + (self.rng.f() * n as f32) as usize % n;
        if n > 1 && i as u16 == last {
            i = r.start + (i - r.start + 1 + (self.rng.f() * (n - 1) as f32) as usize % (n - 1)) % n;
        }
        self.last[g as usize] = i as u16;
        i as u16
    }
    /// Plays a recording, slightly varied in pitch, level and colour, from a place in the world or everywhere.
    fn rec(&mut self, at: Option<Vec2>, g: G, mut s: Shot) {
        s.clip = self.take(g);
        s.rate *= self.rng.range(0.94, 1.06);
        s.vol *= self.rng.range(0.85, 1.0) * (1.0 - 0.2 * self.calm);
        s.cut = s.cut.min(self.rng.range(4500.0, 12000.0) * (1.0 - 0.5 * self.calm));
        if let Some(p) = at {
            let Some((gain, pan, cut, wet)) = self.place(p) else { return };
            s.pan = (s.pan + pan).clamp(-0.85, 0.85);
            s.vol *= gain;
            s.cut = s.cut.min(cut);
            s.wet = (s.wet + wet).min(0.8);
        }
        self.out(Sound::Shot(s));
    }

    /// A blow on a material, or the moment it gives way.
    fn hit(&mut self, at: Vec2, m: Mat, v: f32, broke: bool) {
        let p = Some(at);
        let two = |a, b| if broke { b } else { a };
        match m {
            Mat::Dirt => self.rec(p, two(G::DirtHit, G::DirtBreak), sh(v)),
            Mat::Sand => {
                self.rec(p, G::Sand, sh(v));
                if broke {
                    self.rec(p, G::DirtBreak, Shot { cut: 1800.0, ..sh(v * 0.35) });
                }
            }
            Mat::Snow => {
                self.rec(p, G::StepSnow, sh(v * 1.8));
                self.rec(p, G::StepSnow, Shot { rate: 0.85, delay: 0.035, ..sh(v * 1.2) });
                if broke {
                    self.rec(p, G::DirtHit, Shot { rate: 1.1, cut: 900.0, ..sh(v * 0.4) });
                }
            }
            Mat::Leaves => self.rec(p, G::Leaves, sh(v * if broke { 1.2 } else { 0.8 })),
            Mat::Chop => {
                self.rec(p, G::Chop, sh(v));
                if broke {
                    self.rec(p, G::WoodBreak, Shot { delay: 0.04, ..sh(v * 0.6) });
                }
            }
            Mat::Wood => self.rec(p, two(G::WoodHit, G::WoodBreak), sh(v)),
            Mat::Stone => self.rec(p, two(G::StoneHit, G::StoneBreak), sh(v)),
            Mat::Ore => {
                self.rec(p, two(G::StoneHit, G::StoneBreak), sh(v));
                self.rec(p, G::MetalHit, Shot { rate: 1.15, ..sh(v * 0.22) });
            }
            Mat::Metal => {
                self.rec(p, G::MetalHit, sh(v));
                if broke {
                    self.rec(p, G::StoneBreak, sh(v * 0.5));
                }
            }
            Mat::Crystal => {
                self.rec(p, two(G::GlassHit, G::GlassBreak), Shot { rate: 0.9, ..sh(v * 0.75) });
                self.rec(p, two(G::StoneHit, G::StoneBreak), Shot { rate: 1.2, ..sh(v * 0.5) });
            }
            Mat::Glass => self.rec(p, two(G::GlassHit, G::GlassBreak), sh(v)),
            // The Hush's own matter swallows the blow.
            Mat::Mute => {
                self.rec(p, two(G::DirtHit, G::DirtBreak), Shot { rate: 0.7, cut: 500.0, ..sh(v * 0.6) });
            }
        }
    }
    /// The tool bounces off something it cannot break.
    fn clank(&mut self, at: Vec2, v: f32) {
        self.rec(Some(at), G::MetalHit, Shot { rate: 0.62, cut: 1400.0, ..sh(v * 0.7) });
        self.rec(Some(at), G::DirtHit, Shot { rate: 0.8, cut: 700.0, ..sh(v * 0.5) });
    }
    /// A block set down.
    fn thud(&mut self, at: Vec2, m: Mat) {
        let p = Some(at);
        match m {
            Mat::Dirt | Mat::Sand | Mat::Snow | Mat::Leaves | Mat::Mute => {
                self.rec(p, G::Land, Shot { rate: 1.15, ..sh(0.55) });
                self.rec(p, G::DirtHit, Shot { cut: 1500.0, ..sh(0.25) });
            }
            Mat::Wood | Mat::Chop => self.rec(p, G::WoodHit, Shot { rate: 0.85, cut: 4000.0, ..sh(0.45) }),
            Mat::Stone | Mat::Ore => {
                self.rec(p, G::StoneHit, Shot { rate: 0.8, cut: 3500.0, ..sh(0.4) });
                self.rec(p, G::Land, sh(0.3));
            }
            Mat::Metal => {
                self.rec(p, G::MetalHit, Shot { rate: 0.9, cut: 5000.0, ..sh(0.3) });
                self.rec(p, G::Land, sh(0.25));
            }
            Mat::Crystal | Mat::Glass => {
                self.rec(p, G::GlassHit, Shot { rate: 0.9, ..sh(0.3) });
                self.rec(p, G::Land, sh(0.2));
            }
        }
    }

    pub fn handle(&mut self, f: &Fx) {
        match f {
            Fx::Strike { at, tile, mine, .. } => {
                let v = if *mine { 0.9 } else { 0.35 };
                if *tile == tile::STILLSTONE {
                    self.clank(*at, v);
                } else {
                    self.hit(*at, material(*tile), v, false);
                }
            }
            Fx::Break { at, tile, mine, .. } => {
                let v = if *mine { 1.0 } else { 0.4 };
                self.hit(*at, material(*tile), v, true);
            }
            Fx::Placed { at, tile } => self.thud(*at, material(*tile)),
            Fx::Ring { at, r, ping: true, .. } => {
                // A Call is magic: a soft FM chime.
                let f = pitch(self.deg(5));
                let v = 0.10 + (r / 60.0).min(0.1);
                let d = Voice { atk: 0.01, wet: 0.9, ..Default::default() };
                self.at(*at, Voice { wave: Wave::Fm(1.0, 0.7), freq: f, vol: v, dec: 2.2, ..d });
                self.at(*at, Voice { freq: f * 1.5, vol: v * 0.5, atk: 0.03, dec: 1.8, ..d });
            }
            Fx::Sound(s, at) => {
                // The great sounds stand alone.
                if matches!(s, Sfx::Gong | Sfx::Roar | Sfx::Horn) && self.place(*at).is_some() {
                    self.hush();
                }
                self.effect(*s, *at);
            }
            Fx::Arrive { style, at, fall, wait, .. } => self.arrival(*style, *at, *fall, *wait),
            _ => {}
        }
    }

    /// Someone arriving (sim/arrive.rs): the whole cue is laid out at once, with delays, so it
    /// keeps time with the picture without the world sending more. Kept soft: it happens often.
    fn arrival(&mut self, style: Style, at: Vec2, fall: f32, wait: f32) {
        let d = Voice { delay: wait, ..Voice::default() };
        let p = Some(at);
        let land = wait + fall;
        match style {
            Style::Hero | Style::Guest => {
                // A rising whoosh as the ember drops, then a deep thump and a skitter of stones.
                let rush =
                    Voice { wave: Wave::Noise, vol: 0.05, atk: fall * 0.9, dec: 0.12, cut: 2400.0, ..d };
                self.at(at, rush);
                let glide = (fall * 0.8).max(0.05);
                let whistle = Voice {
                    wave: Wave::Tri,
                    freq: 1100.0,
                    to: 320.0,
                    vol: 0.025,
                    atk: 0.03,
                    dec: glide,
                    ..d
                };
                self.at(at, whistle);
                let boom = Voice { freq: 92.0, to: 38.0, vol: 0.2, dec: 0.45, delay: land, ..d };
                self.at(at, boom);
                self.rec(p, G::Land, Shot { rate: 0.7, delay: land, ..sh(0.9) });
                self.rec(p, G::DirtHit, Shot { rate: 0.8, cut: 2200.0, delay: land + 0.03, ..sh(0.35) });
                if style == Style::Guest {
                    let chime =
                        Voice { wave: Wave::Fm(2.0, 0.4), freq: 660.0, vol: 0.05, dec: 0.6, wet: 0.6, ..d };
                    self.at(at, Voice { delay: land + 0.12, ..chime });
                    self.at(at, Voice { freq: 990.0, delay: land + 0.2, ..chime });
                }
            }
            Style::Pod => {
                // A falling whistle, a plop and a bounce, a crack, then a cheerful pop.
                let whistle = Voice {
                    wave: Wave::Tri,
                    freq: 1300.0,
                    to: 600.0,
                    vol: 0.02,
                    atk: 0.02,
                    dec: fall.max(0.1),
                    ..d
                };
                self.at(at, whistle);
                self.rec(p, G::Land, Shot { rate: 1.35, delay: land, ..sh(0.55) });
                self.rec(p, G::Land, Shot { rate: 1.7, delay: land + 0.2, ..sh(0.25) });
                let crack = land + Style::Pod.hold();
                self.rec(p, G::WoodHit, Shot { rate: 1.9, cut: 6000.0, delay: crack - 0.18, ..sh(0.18) });
                self.rec(p, G::WoodBreak, Shot { rate: 1.8, cut: 6000.0, delay: crack, ..sh(0.3) });
                let pop = Voice { freq: 320.0, to: 900.0, vol: 0.06, dec: 0.09, delay: crack + 0.02, ..d };
                self.at(at, pop);
            }
            Style::Cocoon => {
                // Silk rustles as it wobbles, then tears open.
                for i in 0..3 {
                    let r = Voice { wave: Wave::Noise, vol: 0.03, atk: 0.04, dec: 0.08, cut: 3200.0, ..d };
                    self.at(at, Voice { delay: wait + i as f32 * 0.14, ..r });
                }
                let tear = wait + Style::Cocoon.hold();
                self.at(at, Voice { wave: Wave::Noise, vol: 0.06, dec: 0.18, cut: 5000.0, delay: tear, ..d });
                self.at(at, Voice { freq: 280.0, to: 820.0, vol: 0.06, dec: 0.1, delay: tear + 0.02, ..d });
            }
            Style::Hop => {
                self.rec(p, G::StepDirt, Shot { rate: 1.1, delay: wait, ..sh(0.45) });
                self.rec(p, G::Land, Shot { rate: 1.3, delay: wait + 0.3, ..sh(0.35) });
            }
        }
    }

    /// Ore hidden in the rock answers a Call after the ring has reached it.
    pub fn answer(&mut self, at: Vec2, note: i32, delay: f32) {
        let f = pitch(self.deg(note + 10));
        self.at(
            at,
            Voice {
                wave: Wave::Fm(3.5, 1.0),
                freq: f,
                vol: 0.12,
                dec: 1.1,
                wet: 0.85,
                delay,
                ..Default::default()
            },
        );
    }

    fn effect(&mut self, s: Sfx, at: Vec2) {
        let j = self.rng.range(0.93, 1.07);
        let p = Some(at);
        let d = Voice::default();
        let noise = |vol: f32, dec: f32, cut: f32| Voice { wave: Wave::Noise, vol, dec, cut, ..d };
        match s {
            Sfx::Step => self.rec(p, G::StepDirt, sh(1.0)),
            Sfx::Footstep(t) => {
                let (g, v, rate) = step_of(t);
                self.rec(p, g, Shot { rate, ..sh(v) });
                // The foot rolls: the toes follow the heel, softer and never quite alike.
                let (delay, rate) = (self.rng.range(0.05, 0.085), rate * self.rng.range(1.0, 1.15));
                self.rec(p, g, Shot { rate, delay, ..sh(v * 0.35) });
            }
            Sfx::Jump => self.rec(p, G::StepDirt, Shot { rate: 1.1, cut: 3000.0, ..sh(0.6) }),
            Sfx::Land => self.rec(p, G::Land, sh(1.0)),
            Sfx::Swing => self.rec(p, G::Swing, sh(1.0)),
            Sfx::Hurt => self.rec(p, G::Flesh, sh(1.0)),
            Sfx::MobHurt => self.rec(p, G::Flesh, Shot { rate: 1.1, ..sh(0.85) }),
            Sfx::MobDie => {
                self.rec(p, G::Flesh, Shot { rate: 0.85, ..sh(0.9) });
                self.rec(p, G::Land, Shot { rate: 0.8, delay: 0.16, ..sh(0.8) });
            }
            // Small things and bigger ones.
            Sfx::Pickup => {
                let rate = self.rng.range(0.9, 1.14);
                self.rec(p, G::Pickup, Shot { rate, ..sh(1.0) });
            }
            Sfx::Eat => {
                for i in 0..3 {
                    self.rec(p, G::Bite, Shot { delay: i as f32 * 0.13, ..sh(1.0) });
                }
            }
            Sfx::Bow => {
                // A bowstring: no recording, so a short plucked twang and the arrow's whoosh.
                self.at(at, Voice { wave: Wave::Tri, freq: 210.0 * j, to: 150.0, vol: 0.10, dec: 0.12, ..d });
                self.rec(p, G::Swing, Shot { rate: 1.25, ..sh(0.7) });
            }
            Sfx::Horn => {
                for (m, v) in [(1.0, 0.16), (1.5, 0.08), (2.0, 0.06)] {
                    self.at(
                        at,
                        Voice {
                            wave: Wave::Saw,
                            freq: 147.0 * m,
                            to: 165.0 * m,
                            vol: v,
                            atk: 0.05,
                            hold: 0.18,
                            dec: 0.5,
                            cut: 1100.0,
                            wet: 0.6,
                            ..d
                        },
                    );
                }
            }
            Sfx::Boom => self.rec(p, G::Boom, sh(1.0)),
            Sfx::Splash => self.rec(p, G::Splash, sh(1.0)),
            Sfx::Door => self.rec(p, G::Door, sh(1.0)),
            Sfx::Craft => self.rec(p, G::Craft, sh(1.0)),
            Sfx::Chest => self.rec(p, G::Chest, sh(1.0)),
            Sfx::Deny => self.rec(p, G::WoodHit, Shot { rate: 0.6, cut: 900.0, ..sh(0.5) }),
            Sfx::Whisper => {
                for i in 0..4 {
                    self.at(
                        at,
                        Voice {
                            wave: Wave::Noise,
                            vol: 0.06,
                            atk: 0.09,
                            dec: 0.25,
                            cut: 2600.0 + i as f32 * 900.0,
                            delay: i as f32 * 0.17,
                            wet: 0.8,
                            ..d
                        },
                    );
                }
            }
            Sfx::Gong => {
                for (m, v, l) in
                    [(0.5, 0.2, 5.0), (1.0, 0.16, 4.0), (1.19, 0.1, 3.2), (1.5, 0.08, 2.6), (2.0, 0.07, 2.2)]
                {
                    self.at(
                        at,
                        Voice { wave: Wave::Fm(1.4, 0.5), freq: 147.0 * m, vol: v, dec: l, wet: 0.8, ..d },
                    );
                }
                self.rec(p, G::MetalHit, Shot { rate: 0.5, cut: 2500.0, ..sh(0.4) });
            }
            Sfx::Crumble => self.rec(p, G::CaveIn, sh(1.0)),
            Sfx::Chatter => {
                for i in 0..5 {
                    self.at(
                        at,
                        Voice {
                            wave: Wave::Fm(1.9, 2.0),
                            freq: 800.0 * j + (i % 2) as f32 * 260.0,
                            vol: 0.06,
                            dec: 0.04,
                            delay: i as f32 * 0.06,
                            ..d
                        },
                    );
                }
            }
            Sfx::Growl => self.at(
                at,
                Voice {
                    wave: Wave::Saw,
                    freq: 78.0 * j,
                    to: 52.0,
                    vol: 0.24,
                    atk: 0.06,
                    hold: 0.12,
                    dec: 0.4,
                    cut: 520.0,
                    ..d
                },
            ),
            Sfx::Roar => {
                self.at(
                    at,
                    Voice {
                        wave: Wave::Saw,
                        freq: 62.0,
                        to: 38.0,
                        vol: 0.5,
                        atk: 0.15,
                        hold: 0.5,
                        dec: 1.2,
                        cut: 700.0,
                        wet: 0.7,
                        ..d
                    },
                );
                self.at(at, Voice { atk: 0.2, hold: 0.4, ..noise(0.18, 1.0, 900.0) });
            }
            Sfx::Welcome => {
                // A warm chord of soft chimes: someone home, a friend made.
                for (i, m) in [1.0, 1.25, 1.5, 2.0].into_iter().enumerate() {
                    self.at(
                        at,
                        Voice {
                            wave: Wave::Fm(2.0, 0.6),
                            freq: 330.0 * m,
                            vol: 0.09,
                            atk: 0.01,
                            hold: 0.1,
                            dec: 1.4,
                            delay: i as f32 * 0.09,
                            wet: 0.9,
                            pan: i as f32 * 0.3 - 0.45,
                            ..d
                        },
                    );
                }
            }
            Sfx::TreeCrack => self.rec(p, G::TreeCrack, sh(1.0)),
            Sfx::TreeFall => {
                self.rec(p, G::TreeFall, sh(1.0));
                self.rec(p, G::Land, Shot { rate: 0.55, cut: 600.0, delay: 0.3, ..sh(1.1) });
            }
            // The rod whips through the air.
            Sfx::Cast => self.rec(p, G::Swing, Shot { rate: 0.8, ..sh(1.2) }),
            // A fish tugs the float: a small plip.
            Sfx::Nibble => self.rec(p, G::Splash, Shot { rate: 1.6, cut: 5000.0, ..sh(0.35) }),
            Sfx::Taunt => self.laugh(at),
            // Ice taking a load: a long low groan with a tick of glass in it.
            Sfx::IceCreak => {
                let (freq, to) = (92.0 * j, 58.0 * j);
                self.at(
                    at,
                    Voice {
                        wave: Wave::Saw,
                        freq,
                        to,
                        vol: 0.13,
                        atk: 0.05,
                        hold: 0.1,
                        dec: 0.45,
                        cut: 620.0,
                        wet: 0.7,
                        ..d
                    },
                );
                self.rec(p, G::GlassHit, Shot { rate: 0.6, cut: 2200.0, wet: 0.5, ..sh(0.5) });
            }
            // A crack running through it: sharp, then ringing away over the lake.
            Sfx::IceCrack => {
                self.rec(p, G::GlassHit, Shot { rate: 0.85, wet: 0.5, ..sh(1.1) });
                self.rec(p, G::StoneHit, Shot { rate: 1.3, delay: 0.02, ..sh(0.5) });
                self.at(
                    at,
                    Voice {
                        wave: Wave::Fm(1.7, 1.2),
                        freq: 940.0 * j,
                        to: 210.0,
                        vol: 0.1,
                        dec: 0.32,
                        cut: 4200.0,
                        wet: 0.9,
                        ..d
                    },
                );
            }
            // Teeth of flint shaving ice, a turn at a time.
            Sfx::Auger => {
                self.rec(p, G::StepSnow, Shot { rate: 1.35, ..sh(1.5) });
                self.rec(p, G::StoneHit, Shot { rate: 0.7, cut: 1800.0, delay: 0.03, ..sh(0.16) });
            }
            // Ice at a flame, or a drop on it.
            Sfx::Fizz => self.at(at, Voice { atk: 0.03, hold: 0.06, ..noise(0.05, 0.35, 6200.0) }),
        }
    }

    /// The villain's laugh: breathy "ha" syllables falling in pitch.
    fn laugh(&mut self, at: Vec2) {
        let base = self.rng.range(150.0, 175.0);
        for i in 0..5 {
            let t = i as f32 * 0.15 + self.rng.range(0.0, 0.02);
            let f = base * (1.0 - i as f32 * 0.05);
            let d = Voice { delay: t, wet: 0.4, ..Default::default() };
            self.at(at, Voice { wave: Wave::Noise, vol: 0.05, atk: 0.008, dec: 0.06, cut: 2600.0, ..d });
            self.at(
                at,
                Voice {
                    wave: Wave::Vox(0),
                    freq: f,
                    to: f * 0.9,
                    vol: 0.20,
                    atk: 0.015,
                    hold: 0.05,
                    dec: 0.08,
                    ..d
                },
            );
        }
    }

    /// One stroke of work in a crafting view: a mallet on wood, a hammer on hot metal, a stir of
    /// the pot, a beat of the loom. Heard as if close by, not placed in the world.
    pub fn work(&mut self, s: crate::sim::db::Station, k: u32) {
        use crate::sim::db::Station as S;
        let up = 1.0 + (k % 3) as f32 * 0.04;
        match s {
            S::Hand => self.rec(None, G::Leaves, Shot { rate: 1.2, ..sh(0.45) }),
            S::Workbench => self.rec(None, G::WoodHit, Shot { rate: up, cut: 5000.0, ..sh(0.55) }),
            S::Forge => {
                self.rec(None, G::MetalHit, Shot { rate: 0.9 * up, ..sh(0.5) });
                self.rec(None, G::Land, Shot { rate: 1.3, cut: 1200.0, ..sh(0.2) });
            }
            S::Kitchen => self.rec(None, G::Splash, Shot { rate: 1.5 * up, cut: 2500.0, ..sh(0.25) }),
            S::Loom => self.rec(None, G::WoodHit, Shot { rate: 1.6 * up, cut: 3000.0, ..sh(0.3) }),
        }
    }

    /// Interface clicks: a knuckle on wood with a short warm note in it, higher for opening, lower for
    /// closing, and always in tune with what plays.
    pub fn click(&mut self, up: bool) {
        let (note, rate) = if up { (4, 1.4) } else { (2, 1.2) };
        self.rec(None, G::WoodHit, Shot { rate, cut: 2200.0, wet: 0.05, ..sh(0.125) });
        let freq = pitch(self.deg(note));
        self.play(Voice { freq, atk: 0.006, dec: 0.18, vol: 0.022, wet: 0.1, ..Default::default() });
    }
    /// A fingertip on the same wood as the menu selection moves.
    pub fn hover(&mut self) {
        self.rec(None, G::WoodHit, Shot { rate: 1.9, cut: 2200.0, wet: 0.05, ..sh(0.05) });
    }
    pub fn fanfare(&mut self) {
        for (i, k) in [0, 2, 4, 7].into_iter().enumerate() {
            let f = pitch(self.deg(k + 5));
            self.play(Voice {
                wave: Wave::Fm(2.0, 0.8),
                freq: f * 2.0,
                vol: 0.06,
                dec: 0.9,
                delay: i as f32 * 0.09,
                wet: 0.6,
                bus: Bus::Music,
                ..Default::default()
            });
        }
    }
    /// Key of a degree of the scale that chimes are in now.
    fn deg(&self, d: i32) -> i32 {
        self.root + self.scale[d.rem_euclid(5) as usize] + 12 * d.div_euclid(5)
    }

    /// Ambience follows the place and the weather, and the director has a look at the moment.
    pub fn tick(&mut self, dt: f32, mood: &Mood) {
        self.send(Msg::Space(mood.space));
        self.amb = ambience(mood);
        self.send(Msg::Ambience(self.amb));
        self.send(Msg::Stand { under: under(mood), fire: mood.fire.1 });
        self.calm = night(mood);
        self.meadow(dt, self.amb[1]);
        let w = mood.weather;
        if w.storm && self.flash > 0.0 && (w.flash <= 0.0 || w.flash > self.flash + 0.5) {
            // Thunder rolls in after the flash, muffled under the ground.
            let under = (mood.depth / 12.0).clamp(0.0, 1.0);
            let delay = self.rng.range(0.2, 1.6);
            let cut = 18000.0 * (1.0 - under) + 500.0;
            self.rec(None, G::Thunder, Shot { delay, cut, wet: 0.3, ..sh(1.0 - under * 0.6) });
        }
        self.flash = w.flash;
        let cue = self.director.tick(dt, mood);
        self.cue(cue);
        // Chimes are in the scale of the layer, the deeper the lower. While a piece plays they take
        // its notes, as near to those as can be, so a Call never sounds against the music.
        (self.root, self.scale) = (mood.biome.root, mood.biome.scale);
        if let Some(t) = self.director.tune() {
            self.root += (t.root - self.root + 6).rem_euclid(12) - 6;
            self.scale = t.scale;
        }
        let uneasy = !mood.title && (mood.foe || mood.stir > UNEASY);
        self.foe_t = if uneasy { FOE_GONE } else { (self.foe_t - dt).max(0.0) };
        self.send(Msg::Back(self.foe_t > 0.0));
        let m = |v: Voice| Voice { bus: Bus::Music, wet: 0.7, ..v };
        self.bar_t -= dt;
        if self.bar_t <= 0.0 {
            self.bar_t = 6.4;
            // What is left when music goes: a low breath as the deep stirs.
            let dread = (mood.stir / 100.0).max(mood.hush * 0.7);
            if dread * 100.0 > UNEASY {
                self.play(m(Voice {
                    wave: Wave::Saw,
                    freq: 41.0,
                    to: 43.5,
                    vol: 0.14 * dread,
                    atk: 2.5,
                    hold: 1.5,
                    dec: 3.5,
                    cut: 190.0,
                    ..Default::default()
                }));
            }
        }
        if mood.danger {
            // A slow war drum for tides and sieges.
            self.beat_t -= dt;
            if self.beat_t <= 0.0 {
                self.beat_t = 0.48;
                self.beat += 1;
                let v = [1.0, 0.0, 0.0, 0.5, 0.8, 0.0, 0.0, 0.0][(self.beat % 8) as usize];
                if v > 0.0 {
                    self.play(m(Voice {
                        freq: 88.0,
                        to: 44.0,
                        vol: 0.18 * v,
                        dec: 0.2,
                        wet: 0.3,
                        ..Default::default()
                    }));
                }
            }
        }
    }
}
impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

/// Renders sounds off-line to stereo samples at 48 kHz; used by tests and tools.
pub fn bounce(sounds: &[Sound], secs: f32) -> Vec<f32> {
    bounce_with(sounds, [0.0; AMB.len()], secs)
}
/// Like `bounce`, with ambience loops held at the given levels.
pub fn bounce_with(sounds: &[Sound], amb: [f32; AMB.len()], secs: f32) -> Vec<f32> {
    let mut s = Synth::new(48000.0);
    s.space = 0.6;
    s.ambience(amb);
    let mut v: Vec<Sound> = sounds.to_vec();
    v.sort_by(|a, b| a.delay().total_cmp(&b.delay()));
    let mut out = vec![0.0; (secs * 48000.0) as usize * 2];
    let (mut i, mut t) = (0, 0.0);
    for block in out.chunks_mut(512 * 2) {
        let dt = block.len() as f32 / 96000.0;
        while i < v.len() && v[i].delay() < t + dt {
            let mut x = v[i];
            *x.delay_mut() = (x.delay() - t).max(0.0);
            match x {
                Sound::Tone(x) => s.play(x),
                Sound::Shot(x) => s.shot(x),
            }
            i += 1;
        }
        s.render(block);
        t += dt;
    }
    out
}

/// Writes 16-bit stereo PCM, for listening to or analysing a bounce.
pub fn write_wav(path: &std::path::Path, stereo: &[f32], rate: u32) -> std::io::Result<()> {
    let n = stereo.len() as u32 * 2;
    let mut b = Vec::with_capacity(44 + n as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + n).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    for v in [16u32, 1 | 2 << 16, rate, rate * 4, 4 | 16 << 16] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(b"data");
    b.extend_from_slice(&n.to_le_bytes());
    for s in stereo {
        b.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    std::fs::write(path, b)
}
