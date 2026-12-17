//! Game audio: sound effects, generative music and the Kin's songs, sent to the sound card.
pub mod synth;

use crate::sim::db::{BiomeDef, Timbre, tile_def};
use crate::sim::game::{Fx, Sfx};
use crate::sim::rng::Rng;
use crate::sim::songs::{Song, melody};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use glam::Vec2;
use std::sync::mpsc::{Receiver, Sender, channel};
use synth::{Bus, Synth, Voice, Wave};

enum Msg {
    Play(Voice),
    Space(f32),
    Volumes([f32; 3]),
    Stop(Bus),
}

/// Seconds per beat of a song. A line is 16 beats.
pub const BEAT: f32 = 0.42;
pub const LINE: f32 = BEAT * 16.0;

/// Slow-changing facts the music reacts to.
pub struct Mood<'a> {
    pub biome: &'a BiomeDef,
    pub stir: f32,
    pub danger: bool,
    pub night: bool,
    /// 0 tight tunnel .. 1 huge cave.
    pub space: f32,
    pub hush: f32,
}

pub struct Audio {
    tx: Sender<Msg>,
    /// Keeps the device stream alive; dropping it silences the game.
    _stream: Option<cpal::Stream>,
    /// Records voices instead of playing them, for tests and tools.
    pub log: Option<Vec<Voice>>,
    rng: Rng,
    pub ear: Vec2,
    root: f32,
    scale: [i32; 5],
    bar_t: f32,
    bar: u32,
    beat_t: f32,
    beat: u32,
    step_flip: bool,
}

pub fn pitch(semi: i32) -> f32 {
    110.0 * 2f32.powf(semi as f32 / 12.0)
}

fn open(rx: Receiver<Msg>) -> Option<cpal::Stream> {
    let dev = cpal::default_host().default_output_device()?;
    let conf = dev.default_output_config().ok()?;
    let fmt = conf.sample_format();
    let conf: cpal::StreamConfig = conf.into();
    let ch = conf.channels as usize;
    let mut syn = Synth::new(conf.sample_rate as f32);
    let mut tmp: Vec<f32> = vec![];
    let mut fill = move |frames: usize| -> Vec<f32> {
        for m in rx.try_iter() {
            match m {
                Msg::Play(v) => syn.play(v),
                Msg::Space(s) => syn.space = s,
                Msg::Volumes([m, s, u]) => (syn.master, syn.sfx, syn.music) = (m, s, u),
                Msg::Stop(b) => syn.stop(b),
            }
        }
        tmp.resize(frames * 2, 0.0);
        syn.render(&mut tmp);
        tmp.clone()
    };
    let err = |e| eprintln!("audio: {e}");
    let spread = move |s: &[f32], f: usize, c: usize| match c {
        0 | 1 if ch > 1 => s[f * 2 + c],
        0 => (s[f * 2] + s[f * 2 + 1]) * 0.5,
        _ => 0.0,
    };
    let stream = match fmt {
        cpal::SampleFormat::F32 => dev.build_output_stream(
            conf,
            move |d: &mut [f32], _: &_| {
                let s = fill(d.len() / ch);
                for (i, v) in d.iter_mut().enumerate() {
                    *v = spread(&s, i / ch, i % ch);
                }
            },
            err,
            None,
        ),
        cpal::SampleFormat::I16 => dev.build_output_stream(
            conf,
            move |d: &mut [i16], _: &_| {
                let s = fill(d.len() / ch);
                for (i, v) in d.iter_mut().enumerate() {
                    *v = (spread(&s, i / ch, i % ch) * 32000.0) as i16;
                }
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

impl Audio {
    /// Opens the default device. Without one the game simply runs silent.
    pub fn new() -> Self {
        let (tx, rx) = channel();
        let stream = open(rx);
        if stream.is_none() {
            eprintln!("audio: no usable output device, playing silently");
        }
        Self::with(tx, stream, None)
    }
    /// Collects voices for inspection instead of playing them.
    pub fn recorder() -> Self {
        Self::with(channel().0, None, Some(vec![]))
    }
    fn with(tx: Sender<Msg>, stream: Option<cpal::Stream>, log: Option<Vec<Voice>>) -> Self {
        Audio {
            tx,
            _stream: stream,
            log,
            rng: Rng::new(5),
            ear: Vec2::ZERO,
            root: 0.0,
            scale: [0, 3, 5, 7, 10],
            bar_t: 0.0,
            bar: 0,
            beat_t: 0.0,
            beat: 0,
            step_flip: false,
        }
    }
    fn send(&self, m: Msg) {
        // The receiver is gone when there is no device; staying silent is right.
        let _ = self.tx.send(m);
    }
    pub fn volumes(&self, master: f32, sfx: f32, music: f32) {
        self.send(Msg::Volumes([master, sfx, music]));
    }
    pub fn play(&mut self, v: Voice) {
        if let Some(l) = &mut self.log {
            l.push(v);
        }
        self.send(Msg::Play(v));
    }
    pub fn stop_music(&mut self) {
        self.send(Msg::Stop(Bus::Music));
    }
    /// Plays a voice heard from a place in the world.
    fn at(&mut self, at: Vec2, mut v: Voice) {
        let d = at - self.ear;
        let dist = d.length();
        let g = 1.0 / (1.0 + (dist / 9.0).powi(2));
        if g < 0.03 {
            return;
        }
        v.pan = (v.pan + d.x / 16.0).clamp(-0.85, 0.85);
        v.vol *= g;
        v.cut = v.cut.min(18000.0 / (1.0 + dist * 0.06));
        v.wet = (v.wet + dist * 0.012).min(0.8);
        self.play(v);
    }
    /// Degree of the current layer's pentatonic scale, as semitones above A2.
    fn deg(&self, d: i32) -> i32 {
        self.root as i32 + self.scale[d.rem_euclid(5) as usize] + 12 * d.div_euclid(5)
    }
    fn jitter(&mut self, f: f32) -> f32 {
        f * self.rng.range(0.94, 1.06)
    }

    /// One struck material. The same hit on wood, stone or crystal is a different instrument.
    fn struck(&mut self, at: Vec2, t: Timbre, deg: i32, vol: f32, broke: bool) {
        let f = pitch(self.deg(deg));
        let thud = self.jitter(if broke { 2400.0 } else { 3800.0 });
        let n =
            |vol: f32, dec: f32, cut: f32| Voice { wave: Wave::Noise, vol, dec, cut, ..Default::default() };
        let ring = if broke { 1.6 } else { 1.0 };
        match t {
            Timbre::Soft => {
                self.at(at, n(vol * 0.55, 0.07 * ring, thud * 0.28));
                self.at(
                    at,
                    Voice {
                        freq: f * 0.5,
                        to: f * 0.38,
                        vol: vol * 0.75,
                        dec: 0.13 * ring,
                        ..Default::default()
                    },
                );
                self.at(
                    at,
                    Voice { wave: Wave::Tri, freq: f, vol: vol * 0.16, dec: 0.18, ..Default::default() },
                );
            }
            Timbre::Wood => {
                self.at(at, n(vol * 0.30, 0.03, thud * 0.5));
                self.at(
                    at,
                    Voice {
                        wave: Wave::Fm(1.41, 1.2),
                        freq: f,
                        vol: vol * 0.62,
                        dec: 0.12 * ring,
                        ..Default::default()
                    },
                );
            }
            Timbre::Stone => {
                self.at(at, n(vol * 0.45, 0.035 * ring, thud));
                self.at(
                    at,
                    Voice {
                        wave: Wave::Tri,
                        freq: f * 2.0,
                        vol: vol * 0.38,
                        dec: 0.16 * ring,
                        wet: 0.35,
                        ..Default::default()
                    },
                );
                self.at(at, Voice { freq: f * 0.5, vol: vol * 0.42, dec: 0.09 * ring, ..Default::default() });
            }
            Timbre::Metal => {
                self.at(at, n(vol * 0.22, 0.02, thud * 1.6));
                self.at(
                    at,
                    Voice {
                        wave: Wave::Fm(2.76, 2.4),
                        freq: f * 2.0,
                        vol: vol * 0.40,
                        dec: 0.75 * ring,
                        wet: 0.5,
                        ..Default::default()
                    },
                );
            }
            Timbre::Crystal => {
                self.at(
                    at,
                    Voice {
                        wave: Wave::Fm(3.5, 1.1),
                        freq: f * 4.0,
                        vol: vol * 0.30,
                        dec: 1.2 * ring,
                        wet: 0.7,
                        ..Default::default()
                    },
                );
                self.at(
                    at,
                    Voice { freq: f * 8.0, vol: vol * 0.10, dec: 0.7, wet: 0.8, ..Default::default() },
                );
            }
            Timbre::Glass => {
                self.at(at, n(vol * 0.25, 0.05, 9000.0));
                self.at(
                    at,
                    Voice {
                        wave: Wave::Fm(5.2, 0.8),
                        freq: f * 3.0,
                        vol: vol * 0.32,
                        dec: 0.5 * ring,
                        wet: 0.5,
                        ..Default::default()
                    },
                );
            }
            // The Hush's own matter swallows the blow.
            Timbre::Mute => self.at(at, n(vol * 0.4, 0.06, 260.0)),
        }
    }

    pub fn handle(&mut self, f: &Fx) {
        match f {
            Fx::Strike { at, tile, flow, mine } => {
                let d = tile_def(*tile);
                let v = if *mine { 0.34 } else { 0.14 };
                self.struck(*at, d.timbre, melodic(*flow) + d.note, v, false);
            }
            Fx::Break { at, tile, flow, mine } => {
                let d = tile_def(*tile);
                let v = if *mine { 0.50 } else { 0.18 };
                self.struck(*at, d.timbre, melodic(*flow) + d.note, v, true);
                if d.ore && *mine {
                    // Ore answers with a little arpeggio.
                    for (i, k) in [5, 7, 9].into_iter().enumerate() {
                        let f = pitch(self.deg(melodic(*flow) + k));
                        self.at(
                            *at,
                            Voice {
                                wave: Wave::Fm(3.5, 0.9),
                                freq: f * 2.0,
                                vol: 0.15,
                                dec: 0.9,
                                wet: 0.7,
                                delay: 0.05 + i as f32 * 0.06,
                                ..Default::default()
                            },
                        );
                    }
                }
            }
            Fx::Placed { at, tile } => {
                let d = tile_def(*tile);
                self.struck(*at, d.timbre, d.note, 0.26, false);
            }
            Fx::Ring { at, r, ping: true, .. } => {
                let f = pitch(self.deg(5));
                let v = 0.20 + (r / 60.0).min(0.2);
                self.at(
                    *at,
                    Voice {
                        wave: Wave::Fm(1.0, 0.7),
                        freq: f,
                        vol: v,
                        atk: 0.01,
                        dec: 2.2,
                        wet: 0.9,
                        ..Default::default()
                    },
                );
                self.at(
                    *at,
                    Voice {
                        freq: f * 1.5,
                        vol: v * 0.6,
                        atk: 0.03,
                        dec: 1.8,
                        wet: 0.9,
                        ..Default::default()
                    },
                );
                self.at(
                    *at,
                    Voice {
                        wave: Wave::Vox(0),
                        freq: f,
                        vol: v * 1.1,
                        atk: 0.04,
                        hold: 0.18,
                        dec: 0.7,
                        wet: 0.9,
                        ..Default::default()
                    },
                );
            }
            Fx::Toast { .. } => {}
            Fx::Sound(s, at) => self.effect(*s, *at),
            _ => {}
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
                vol: 0.26,
                dec: 1.1,
                wet: 0.85,
                delay,
                ..Default::default()
            },
        );
    }

    fn effect(&mut self, s: Sfx, at: Vec2) {
        let j = self.rng.range(0.93, 1.07);
        let mut p = |v: Voice| self.at(at, v);
        let d = Voice::default();
        let noise = |vol: f32, dec: f32, cut: f32| Voice { wave: Wave::Noise, vol, dec, cut, ..d };
        match s {
            Sfx::Step | Sfx::Footstep(_) => p(noise(0.10, 0.05, 900.0 * j)),
            Sfx::TreeCrack | Sfx::TreeFall | Sfx::Cast | Sfx::Nibble | Sfx::Taunt => {
                p(noise(0.2, 0.3, 600.0 * j))
            }
            Sfx::Jump => p(Voice { freq: 190.0 * j, to: 330.0, vol: 0.07, dec: 0.11, ..d }),
            Sfx::Land => {
                p(noise(0.16, 0.09, 500.0));
                p(Voice { freq: 95.0, to: 50.0, vol: 0.28, dec: 0.12, ..d });
            }
            Sfx::Swing => p(Voice { atk: 0.04, ..noise(0.09, 0.10, 1700.0 * j) }),
            Sfx::Hurt => {
                p(Voice { wave: Wave::Saw, freq: 230.0, to: 110.0, vol: 0.22, dec: 0.22, cut: 1600.0, ..d });
                p(noise(0.22, 0.10, 1400.0));
            }
            Sfx::MobHurt => {
                p(noise(0.26, 0.07, 1900.0 * j));
                p(Voice { freq: 170.0 * j, to: 85.0, vol: 0.26, dec: 0.10, ..d });
            }
            Sfx::MobDie => {
                p(noise(0.26, 0.28, 1300.0));
                p(Voice { wave: Wave::Tri, freq: 320.0 * j, to: 60.0, vol: 0.26, dec: 0.36, ..d });
            }
            Sfx::Pickup => p(Voice { freq: 620.0 * j, to: 930.0, vol: 0.07, dec: 0.08, ..d }),
            Sfx::Eat => {
                for i in 0..3 {
                    p(Voice { delay: i as f32 * 0.11, ..noise(0.17, 0.06, 1500.0 + i as f32 * 300.0) });
                }
            }
            Sfx::Bow => {
                p(Voice { wave: Wave::Tri, freq: 290.0, to: 150.0, vol: 0.22, dec: 0.15, ..d });
                p(noise(0.10, 0.10, 3500.0));
            }
            Sfx::Horn => {
                for (m, v) in [(1.0, 0.30), (1.5, 0.16), (2.0, 0.12)] {
                    p(Voice {
                        wave: Wave::Saw,
                        freq: 147.0 * m,
                        to: 165.0 * m,
                        vol: v,
                        atk: 0.05,
                        hold: 0.18,
                        dec: 0.5,
                        cut: 1300.0,
                        wet: 0.6,
                        ..d
                    });
                }
            }
            Sfx::Boom => {
                p(Voice { freq: 95.0, to: 26.0, vol: 0.95, dec: 0.9, wet: 0.5, ..d });
                p(noise(0.65, 0.55, 1300.0));
                p(noise(0.30, 1.4, 350.0));
            }
            Sfx::Splash => p(Voice { atk: 0.02, ..noise(0.24, 0.35, 1900.0 * j) }),
            Sfx::Door => {
                p(Voice { wave: Wave::Fm(1.41, 1.5), freq: 150.0 * j, vol: 0.22, dec: 0.12, ..d });
                p(noise(0.10, 0.06, 1200.0));
            }
            Sfx::Craft => {
                for (i, m) in [1.0, 1.25, 1.5].into_iter().enumerate() {
                    p(Voice {
                        wave: Wave::Fm(2.76, 1.4),
                        freq: 440.0 * m,
                        vol: 0.16,
                        dec: 0.4,
                        delay: i as f32 * 0.07,
                        wet: 0.4,
                        ..d
                    });
                }
            }
            Sfx::Deny => p(Voice { wave: Wave::Tri, freq: 150.0, to: 115.0, vol: 0.18, dec: 0.16, ..d }),
            Sfx::Whisper => {
                for i in 0..4 {
                    p(Voice {
                        wave: Wave::Noise,
                        vol: 0.10,
                        atk: 0.09,
                        dec: 0.25,
                        cut: 2600.0 + i as f32 * 900.0,
                        delay: i as f32 * 0.17,
                        wet: 0.8,
                        ..d
                    });
                }
            }
            Sfx::Gong => {
                for (m, v, l) in [
                    (0.5, 0.42, 5.0),
                    (1.0, 0.34, 4.0),
                    (1.19, 0.20, 3.2),
                    (1.5, 0.18, 2.6),
                    (2.0, 0.16, 2.2),
                    (2.67, 0.10, 1.4),
                ] {
                    p(Voice { wave: Wave::Fm(1.4, 0.5), freq: 147.0 * m, vol: v, dec: l, wet: 0.8, ..d });
                }
                p(noise(0.18, 0.08, 2500.0));
            }
            Sfx::Crumble => {
                for i in 0..6 {
                    p(Voice {
                        delay: i as f32 * 0.07 * j,
                        ..noise(0.24, 0.16, 420.0 + (i * 137 % 500) as f32)
                    });
                }
            }
            Sfx::Chatter => {
                for i in 0..5 {
                    p(Voice {
                        wave: Wave::Fm(1.9, 2.0),
                        freq: 800.0 * j + (i % 2) as f32 * 260.0,
                        vol: 0.10,
                        dec: 0.04,
                        delay: i as f32 * 0.06,
                        ..d
                    });
                }
            }
            Sfx::Hum => p(Voice {
                wave: Wave::Vox(4),
                freq: 220.0 * j,
                vol: 0.28,
                atk: 0.06,
                hold: 0.15,
                dec: 0.4,
                wet: 0.6,
                ..d
            }),
            Sfx::Growl => p(Voice {
                wave: Wave::Saw,
                freq: 78.0 * j,
                to: 52.0,
                vol: 0.34,
                atk: 0.06,
                hold: 0.12,
                dec: 0.4,
                cut: 620.0,
                ..d
            }),
            Sfx::Chest => {
                p(Voice { wave: Wave::Fm(1.41, 1.0), freq: 190.0, vol: 0.22, dec: 0.1, ..d });
                p(Voice {
                    wave: Wave::Fm(3.5, 0.8),
                    freq: 880.0,
                    vol: 0.10,
                    dec: 0.5,
                    delay: 0.06,
                    wet: 0.5,
                    ..d
                });
            }
            Sfx::Roar => {
                p(Voice {
                    wave: Wave::Saw,
                    freq: 62.0,
                    to: 38.0,
                    vol: 0.75,
                    atk: 0.15,
                    hold: 0.5,
                    dec: 1.2,
                    cut: 800.0,
                    wet: 0.7,
                    ..d
                });
                p(Voice { atk: 0.2, hold: 0.4, ..noise(0.30, 1.0, 900.0) });
            }
            Sfx::Hymn => {
                for (i, m) in [1.0, 1.5, 2.0, 2.5].into_iter().enumerate() {
                    p(Voice {
                        wave: Wave::Vox(0),
                        freq: 220.0 * m,
                        vol: 0.22,
                        atk: 0.1,
                        hold: 0.4,
                        dec: 1.4,
                        delay: i as f32 * 0.05,
                        wet: 0.9,
                        pan: i as f32 * 0.3 - 0.45,
                        ..d
                    });
                }
            }
        }
    }

    /// Interface clicks; higher for opening, lower for closing.
    pub fn click(&mut self, up: bool) {
        self.play(Voice {
            wave: Wave::Fm(1.41, 0.8),
            freq: if up { 520.0 } else { 390.0 },
            vol: 0.10,
            dec: 0.06,
            wet: 0.1,
            ..Default::default()
        });
    }
    pub fn fanfare(&mut self) {
        for (i, k) in [0, 2, 4, 7].into_iter().enumerate() {
            let f = pitch(self.deg(k + 5));
            self.play(Voice {
                wave: Wave::Fm(2.0, 0.8),
                freq: f * 2.0,
                vol: 0.13,
                dec: 0.9,
                delay: i as f32 * 0.09,
                wet: 0.6,
                bus: Bus::Music,
                ..Default::default()
            });
        }
    }

    /// Sings one line of a song with accompaniment. `choir` adds harmony.
    pub fn sing(&mut self, s: &Song, line: usize, chorus: bool, choir: usize) {
        let scale = s.theme.scale();
        let root = 12 + (s.seed % 5) as i32;
        let st = |d: i32| root + scale[d.rem_euclid(7) as usize] + 12 * d.div_euclid(7);
        let m = |v: Voice| Voice { bus: Bus::Music, wet: 0.5, ..v };
        for (i, n) in melody(s.seed, line, chorus).iter().enumerate() {
            let vowel = ((s.seed >> (i % 13)) as usize + i) % 5;
            let (delay, hold) = (n.at * BEAT, (n.len * BEAT - 0.10).max(0.05));
            let v = m(Voice {
                wave: Wave::Vox(vowel as u8),
                atk: 0.04,
                hold,
                dec: 0.22,
                delay,
                ..Default::default()
            });
            self.play(Voice { freq: pitch(st(n.deg)), vol: 0.46, ..v });
            if chorus || choir > 0 {
                self.play(Voice { freq: pitch(st(n.deg + 2)), vol: 0.17, pan: -0.5, ..v });
            }
            if chorus && choir > 1 {
                self.play(Voice { freq: pitch(st(n.deg - 3)), vol: 0.17, pan: 0.5, ..v });
            }
            if choir > 2 {
                self.play(Voice { freq: pitch(st(n.deg) - 12), vol: 0.16, pan: 0.2, ..v });
            }
        }
        // Plucked chords, a bass and a frame drum.
        let prog: [i32; 4] =
            if chorus { [0, 3, 4, 0] } else { [[0, 4, 5, 3], [0, 3, 0, 4]][(s.seed >> 8 & 1) as usize] };
        for (b, c) in prog.into_iter().enumerate() {
            let t0 = b as f32 * 4.0 * BEAT;
            self.play(m(Voice {
                wave: Wave::Tri,
                freq: pitch(st(c) - 12),
                vol: 0.22,
                dec: 1.4,
                delay: t0,
                cut: 700.0,
                ..Default::default()
            }));
            for (k, o) in [0, 2, 4, 7, 4, 2, 4, 2].into_iter().enumerate() {
                let t = t0 + k as f32 * 0.5 * BEAT;
                self.play(m(Voice {
                    wave: Wave::Fm(2.0, 1.2),
                    freq: pitch(st(c + o)),
                    vol: 0.085,
                    dec: 0.5,
                    delay: t,
                    pan: 0.3,
                    ..Default::default()
                }));
            }
            for k in [0.0, 2.0, 3.0] {
                let loud = if k == 0.0 { 0.34 } else { 0.18 };
                self.play(m(Voice {
                    freq: 105.0,
                    to: 58.0,
                    vol: loud,
                    dec: 0.16,
                    delay: t0 + k * BEAT,
                    ..Default::default()
                }));
            }
        }
    }

    /// Generative ambient score. It falls quiet as the deep starts to listen.
    pub fn tick(&mut self, dt: f32, mood: &Mood, singing: bool) {
        self.scale = mood.biome.scale;
        self.root = mood.biome.root as f32;
        self.send(Msg::Space(mood.space));
        if singing {
            return;
        }
        let m = |v: Voice| Voice { bus: Bus::Music, wet: 0.7, ..v };
        let calm = (1.0 - mood.stir / 70.0).clamp(0.0, 1.0) * (1.0 - mood.hush * 0.8);
        self.bar_t -= dt;
        if self.bar_t <= 0.0 {
            self.bar_t = 6.4;
            self.bar += 1;
            let walk = [0, 3, 1, 4, 0, 2, 3, 1];
            let base = walk[(self.bar % 8) as usize] - if self.bar % 16 > 7 { 2 } else { 0 };
            for (i, o) in [0, 2, 4].into_iter().enumerate() {
                let f = pitch(self.deg(base + o));
                let pan = i as f32 * 0.5 - 0.5;
                self.play(m(Voice {
                    wave: Wave::Saw,
                    freq: f * 1.003,
                    vol: 0.040 * calm,
                    atk: 2.4,
                    hold: 1.8,
                    dec: 4.0,
                    cut: 520.0,
                    pan,
                    ..Default::default()
                }));
                self.play(m(Voice {
                    wave: Wave::Tri,
                    freq: f * 0.998,
                    vol: 0.050 * calm,
                    atk: 2.0,
                    hold: 2.0,
                    dec: 4.0,
                    cut: 900.0,
                    pan: -pan,
                    ..Default::default()
                }));
            }
            // A melody phrase that comes and goes.
            if self.rng.chance(0.75 * calm) {
                let mut d = self.rng.int(4, 8);
                let mut t = self.rng.range(0.0, 0.8);
                for _ in 0..self.rng.int(3, 7) {
                    d = (d + *self.rng.pick(&[-2, -1, -1, 1, 1, 2])).clamp(3, 12);
                    let f = pitch(self.deg(d));
                    let wave = if mood.night { Wave::Fm(3.0, 0.5) } else { Wave::Fm(2.0, 0.9) };
                    let pan = self.rng.range(-0.5, 0.5);
                    self.play(m(Voice {
                        wave,
                        freq: f,
                        vol: 0.075 * calm,
                        dec: 2.2,
                        delay: t,
                        pan,
                        ..Default::default()
                    }));
                    t += *self.rng.pick(&[0.4, 0.4, 0.8, 1.2]);
                }
            }
            // What is left when music goes: a low breath.
            let dread = (mood.stir / 100.0).max(mood.hush * 0.7);
            if dread > 0.35 {
                self.play(m(Voice {
                    wave: Wave::Saw,
                    freq: 41.0,
                    to: 43.5,
                    vol: 0.28 * dread,
                    atk: 2.5,
                    hold: 1.5,
                    dec: 3.5,
                    cut: 190.0,
                    ..Default::default()
                }));
                self.play(m(Voice {
                    wave: Wave::Noise,
                    vol: 0.06 * dread,
                    atk: 2.8,
                    hold: 0.2,
                    dec: 3.0,
                    cut: 420.0,
                    ..Default::default()
                }));
            }
        }
        if mood.danger {
            self.beat_t -= dt;
            if self.beat_t <= 0.0 {
                self.beat_t = 0.32;
                self.beat += 1;
                let pat = [1.0, 0.0, 0.4, 0.5, 0.9, 0.0, 0.6, 0.0];
                let v = pat[(self.beat % 8) as usize];
                if v > 0.0 {
                    self.play(m(Voice {
                        freq: 88.0,
                        to: 44.0,
                        vol: 0.40 * v,
                        dec: 0.2,
                        wet: 0.3,
                        ..Default::default()
                    }));
                }
                if self.beat.is_multiple_of(2) {
                    let d = [0, 0, 1, 0, 3, 0, 2, 1][(self.beat / 2 % 8) as usize];
                    let f = pitch(self.deg(d));
                    self.play(m(Voice {
                        wave: Wave::Saw,
                        freq: f,
                        vol: 0.07,
                        dec: 0.22,
                        cut: 900.0,
                        ..Default::default()
                    }));
                }
            }
        }
    }
    pub fn footstep(&mut self, at: Vec2, t: Timbre) {
        self.step_flip = !self.step_flip;
        self.struck(at, t, self.step_flip as i32, 0.05, false);
    }
}
impl Default for Audio {
    fn default() -> Self {
        Self::new()
    }
}

/// Turns a Flow count into a wandering, rising tune instead of a plain scale.
pub fn melodic(flow: u32) -> i32 {
    let up = (flow / 8).min(5) as i32;
    up + [0, 2, 1, 3, 2, 4, 3, 5][(flow % 8) as usize]
}

/// Renders voices off-line to a WAV file or samples; used by tests and `cavaria sound`.
pub fn bounce(voices: &[Voice], secs: f32) -> Vec<f32> {
    let mut s = Synth::new(48000.0);
    s.space = 0.6;
    let mut v: Vec<Voice> = voices.to_vec();
    v.sort_by(|a, b| a.delay.total_cmp(&b.delay));
    let mut out = vec![0.0; (secs * 48000.0) as usize * 2];
    let (mut i, mut t) = (0, 0.0);
    for block in out.chunks_mut(512 * 2) {
        let dt = block.len() as f32 / 96000.0;
        while i < v.len() && v[i].delay < t + dt {
            s.play(Voice { delay: (v[i].delay - t).max(0.0), ..v[i] });
            i += 1;
        }
        s.render(block);
        t += dt;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::db;
    const ALL: [Sfx; 25] = [
        Sfx::Step,
        Sfx::Jump,
        Sfx::Land,
        Sfx::Swing,
        Sfx::Hurt,
        Sfx::MobHurt,
        Sfx::MobDie,
        Sfx::Pickup,
        Sfx::Eat,
        Sfx::Bow,
        Sfx::Horn,
        Sfx::Boom,
        Sfx::Splash,
        Sfx::Door,
        Sfx::Craft,
        Sfx::Deny,
        Sfx::Whisper,
        Sfx::Gong,
        Sfx::Crumble,
        Sfx::Chatter,
        Sfx::Hum,
        Sfx::Growl,
        Sfx::Chest,
        Sfx::Roar,
        Sfx::Hymn,
    ];
    fn check(name: &str, s: &[f32]) {
        let peak = s.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(s.iter().all(|v| v.is_finite()), "{name} is not finite");
        assert!(peak > 0.01 && peak <= 1.0, "{name} peaks at {peak}");
        let tail = s[s.len() - 4800..].iter().fold(0.0f32, |a, b| a.max(b.abs()));
        assert!(tail < peak, "{name} never dies away");
    }
    #[test]
    fn every_effect_sounds_and_fades() {
        for s in ALL {
            let mut a = Audio::recorder();
            a.effect(s, Vec2::ZERO);
            check(&format!("{s:?}"), &bounce(&a.log.unwrap(), 8.0));
        }
    }
    #[test]
    fn every_material_has_a_voice() {
        for t in &db().tiles {
            let mut a = Audio::recorder();
            a.struck(Vec2::ZERO, t.timbre, 3, 0.4, true);
            check(&t.name, &bounce(&a.log.unwrap(), 6.0));
        }
    }
    #[test]
    fn crowds_do_not_clip() {
        let v: Vec<Voice> = (0..90)
            .map(|i| Voice { freq: 100.0 + i as f32, dec: 1.0, vol: 0.9, ..Default::default() })
            .collect();
        check("crowd", &bounce(&v, 3.0));
    }

    /// Loudness of a piece of audio, ignoring silence at the ends.
    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
    }
    #[test]
    fn mix_is_balanced() {
        use crate::sim::songs::{Deed, DeedKind, weave};
        let biome = &db().biomes[1];
        let mood = Mood { biome, stir: 0.0, danger: false, night: false, space: 0.5, hush: 0.0 };
        // Voices are logged without their start time, so stagger them by hand.
        let mut score = vec![];
        let mut a = Audio::recorder();
        for f in 0..30 * 60 {
            a.tick(1.0 / 60.0, &mood, false);
            for mut v in a.log.as_mut().expect("recording").drain(..) {
                v.delay += f as f32 / 60.0;
                score.push(v);
            }
        }
        let music = rms(&bounce(&score, 30.0)[480_000..]);
        let deeds: Vec<Deed> = [DeedKind::Depth, DeedKind::Rescue]
            .into_iter()
            .map(|kind| Deed {
                id: 1,
                kind,
                who: "Bo".into(),
                what: "Al".into(),
                place: "x".into(),
                n: 5,
                day: 1,
                weight: 2,
            })
            .collect();
        let refs: Vec<&Deed> = deeds.iter().collect();
        let song = weave(&refs, "Bo", 2, 1, &mut Rng::new(3)).expect("a song");
        let mut a = Audio::recorder();
        a.sing(&song, 0, true, 3);
        let singing = rms(&bounce(a.log.as_ref().expect("recording"), LINE));
        let mut a = Audio::recorder();
        for i in 0..20 {
            let before = a.log.as_ref().map_or(0, |l| l.len());
            a.struck(Vec2::ZERO, Timbre::Stone, melodic(i), 0.34, false);
            for v in &mut a.log.as_mut().expect("recording")[before..] {
                v.delay += i as f32 * 0.2;
            }
        }
        let digging = rms(&bounce(a.log.as_ref().expect("recording"), 4.0));
        println!("rms: score {music:.3}, singing {singing:.3}, digging {digging:.3}");
        assert!(music > 0.01 && music < digging, "the score sits under the digging");
        assert!(singing > music * 2.0 && singing < digging * 5.0, "singing stands out without shouting");
    }
}
