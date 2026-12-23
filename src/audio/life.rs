//! The small sounds of living: laughs, coughs, a sneeze, a sigh. No recordings of these exist, so
//! they are made from a few short voices each, pitched by who makes them, and kept soft. A
//! passing has three quiet moments of its own.
use super::bank::G;
use super::{Audio, Shot, Voice, Wave, pitch, sh};
use crate::gfx::acts::Cue;
use crate::sim::rng::hash2;
use glam::Vec2;

impl Audio {
    /// Plays the cue of a pose, once, where it happens.
    pub fn pose(&mut self, c: Cue, at: Vec2, id: u32) {
        // Everyone has a voice of their own.
        let own = 0.82 + (hash2(id as i32, 61) % 100) as f32 * 0.0045;
        let j = own * self.rng.range(0.96, 1.05);
        let p = Some(at);
        let d = Voice { atk: 0.012, ..Voice::default() };
        let hum = |f: f32, to: f32, vol: f32, dec: f32, delay: f32| Voice {
            wave: Wave::Tri,
            freq: f * j,
            to: to * j,
            vol,
            dec,
            delay,
            cut: 1900.0,
            ..d
        };
        let breath = |vol: f32, atk: f32, dec: f32, cut: f32, delay: f32| Voice {
            wave: Wave::Noise,
            vol,
            atk,
            dec,
            cut,
            delay,
            ..d
        };
        match c {
            Cue::Laugh => {
                for i in 0..4 {
                    let k = i as f32;
                    self.at(at, hum(430.0 - k * 26.0, 330.0 - k * 22.0, 0.05 - k * 0.007, 0.075, k * 0.125));
                }
            }
            Cue::Cough => {
                for i in 0..2 {
                    let t = 0.1 + i as f32 * 0.5 / own;
                    self.at(at, breath(0.075, 0.004, 0.09, 1500.0, t));
                    self.at(at, hum(210.0, 130.0, 0.05, 0.07, t));
                }
            }
            Cue::Sneeze => {
                self.at(at, breath(0.03, 0.3, 0.06, 2600.0, 0.05));
                self.at(at, breath(0.11, 0.004, 0.14, 5200.0, 0.55));
                self.at(at, hum(520.0, 260.0, 0.06, 0.1, 0.54));
            }
            Cue::Yawn => {
                self.at(at, Voice { atk: 0.22, ..hum(260.0, 160.0, 0.035, 0.6, 0.15) });
                self.at(at, breath(0.02, 0.3, 0.5, 1200.0, 0.2));
            }
            Cue::Gasp => {
                self.at(at, breath(0.05, 0.07, 0.05, 3000.0, 0.0));
                self.at(at, hum(420.0, 760.0, 0.045, 0.09, 0.05));
            }
            Cue::Clap => {
                self.at(at, breath(0.09, 0.002, 0.035, 4200.0, 0.36));
                self.at(at, breath(0.05, 0.002, 0.03, 4200.0, 0.72));
            }
            Cue::Sob => {
                for i in 0..2 {
                    self.at(at, hum(360.0, 270.0, 0.03, 0.18, i as f32 * 0.5));
                }
            }
            Cue::Grumble => {
                for i in 0..3 {
                    let k = i as f32;
                    let f = 190.0 + (hash2(id as i32, i) % 60) as f32;
                    self.at(at, hum(f, f * 0.86, 0.045, 0.09, k * 0.14));
                }
            }
            Cue::Call => {
                self.at(at, hum(330.0, 470.0, 0.05, 0.11, 0.0));
                self.at(at, hum(470.0, 400.0, 0.045, 0.16, 0.12));
            }
            Cue::Hum => self.at(at, Voice { atk: 0.1, ..hum(220.0, 196.0, 0.03, 0.5, 0.1) }),
            Cue::Thud => self.rec(p, G::Land, Shot { rate: 1.25, delay: 0.12, ..sh(0.4) }),
            Cue::Brush => {
                for i in 0..3 {
                    self.at(at, breath(0.022, 0.12, 0.12, 2800.0, i as f32 * 0.55));
                }
            }
            Cue::Whistle => {
                for (i, n) in [0, 2, 1].into_iter().enumerate() {
                    let f = pitch(self.deg(n + 12));
                    self.at(
                        at,
                        Voice {
                            freq: f,
                            to: f * 1.02,
                            atk: 0.03,
                            vol: 0.02,
                            dec: 0.16,
                            delay: i as f32 * 0.2,
                            ..d
                        },
                    );
                }
            }
            Cue::Munch => {
                for i in 0..3 {
                    self.at(at, breath(0.035, 0.004, 0.05, 1700.0, 0.2 + i as f32 * 0.24));
                }
            }
            Cue::Sip => self.at(at, breath(0.022, 0.16, 0.05, 3600.0, 0.25)),
            Cue::Breath => {
                self.at(at, breath(0.035, 0.35, 0.7, 900.0, 0.1));
                self.at(at, Voice { atk: 0.3, ..hum(150.0, 110.0, 0.02, 0.8, 0.3) });
            }
            Cue::Rise => {
                // Two slow notes that open upwards, very soft.
                for (i, n) in [4, 7, 9].into_iter().enumerate() {
                    let f = pitch(self.deg(n + (hash2(id as i32, 5) % 3) as i32));
                    let v = Voice {
                        freq: f,
                        atk: 0.5,
                        vol: 0.028,
                        dec: 1.9,
                        wet: 0.8,
                        delay: i as f32 * 0.55,
                        ..d
                    };
                    self.at(at, v);
                }
            }
            Cue::Motes => {
                for i in 0..5 {
                    let n = 14 - i + (hash2(id as i32, 9 + i) % 2) as i32;
                    let f = pitch(self.deg(n));
                    let delay = i as f32 * 0.26 + self.rng.range(0.0, 0.08);
                    let v = Voice {
                        wave: Wave::Fm(2.0, 0.3),
                        freq: f,
                        vol: 0.02,
                        dec: 0.9,
                        wet: 0.8,
                        delay,
                        ..d
                    };
                    self.at(at, v);
                }
            }
        }
    }
}
