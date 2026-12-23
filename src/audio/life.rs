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
            Cue::Reel => {
                self.at(
                    at,
                    Voice { wave: Wave::Fm(3.1, 0.9), freq: 1700.0 * j, vol: 0.016, dec: 0.014, ..d },
                );
            }
            // Line torn off the reel: a buzz.
            Cue::Drag => {
                let v = Voice {
                    wave: Wave::Saw,
                    freq: 196.0 * j,
                    to: 168.0 * j,
                    ..breath(0.03, 0.01, 0.09, 3600.0, 0.0)
                };
                self.at(at, Voice { hold: 0.17, ..v });
                self.at(at, Voice { hold: 0.17, ..breath(0.02, 0.01, 0.09, 6500.0, 0.0) });
            }
            Cue::Creak => {
                for i in 0..2 {
                    let k = i as f32;
                    let f = self.rng.range(78.0, 104.0);
                    let v = Voice {
                        wave: Wave::Saw,
                        freq: f,
                        to: f * 1.22,
                        ..breath(0.05, 0.05, 0.1, 760.0, k * 0.17)
                    };
                    self.at(at, Voice { hold: 0.08, ..v });
                }
            }
            Cue::Plunge => {
                self.at(at, Voice { freq: 156.0 * j, to: 44.0, vol: 0.17, dec: 0.5, ..d });
                self.at(at, breath(0.07, 0.03, 0.4, 480.0, 0.0));
            }
            Cue::Settle => {
                self.at(at, Voice { freq: 88.0 * j, to: 50.0, vol: 0.15, dec: 0.24, ..d });
                self.at(at, breath(0.05, 0.04, 0.5, 340.0, 0.05));
            }
            Cue::Blub => {
                for i in 0..3 {
                    let f = self.rng.range(210.0, 330.0);
                    let delay = i as f32 * 0.09 + self.rng.range(0.0, 0.05);
                    self.at(at, Voice { freq: f, to: f * 2.1, vol: 0.045, dec: 0.06, delay, ..d });
                }
            }
            // Something comes up fast from below.
            Cue::Rush => {
                self.at(at, breath(0.075, 0.46, 0.1, 1500.0, 0.0));
                self.at(at, Voice { freq: 96.0 * j, to: 250.0 * j, atk: 0.4, dec: 0.16, vol: 0.06, ..d });
            }
            Cue::Slap => {
                let rate = self.rng.range(1.35, 1.7);
                self.rec(p, G::Splash, Shot { rate, cut: 7000.0, ..sh(0.34) });
            }
            // The pull is gone.
            Cue::Slack => {
                self.at(at, hum(640.0, 190.0, 0.05, 0.3, 0.0));
                self.at(at, breath(0.03, 0.02, 0.24, 2600.0, 0.0));
            }
            Cue::Flutter => {
                for i in 0..3 {
                    self.at(at, breath(0.022, 0.006, 0.04, 2400.0, i as f32 * 0.075));
                }
            }
            // Out of the water: a sheet of it comes along.
            Cue::Leap => {
                self.rec(p, G::Splash, Shot { rate: 0.85, ..sh(0.5) });
                self.at(at, breath(0.05, 0.02, 0.5, 5200.0, 0.06));
            }
            // Something heavy shifts in the mud.
            Cue::Mutter => {
                self.at(
                    at,
                    Voice {
                        wave: Wave::Tri,
                        freq: 62.0 * j,
                        to: 47.0,
                        ..breath(0.11, 0.08, 0.4, 420.0, 0.0)
                    },
                );
                self.at(at, Voice { freq: 250.0 * j, to: 480.0 * j, vol: 0.03, dec: 0.07, delay: 0.3, ..d });
            }
            // Something far bigger comes up from below.
            Cue::Loom => {
                let v = Voice { wave: Wave::Tri, freq: 41.0, to: 74.0, atk: 0.9, dec: 0.45, vol: 0.2, ..d };
                self.at(at, Voice { cut: 700.0, ..v });
                self.at(at, breath(0.05, 0.95, 0.4, 260.0, 0.0));
            }
            Cue::Lap => {
                self.rec(p, G::Splash, Shot { rate: 0.72, cut: 1300.0, ..sh(0.16) });
            }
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
            Cue::Splash => self.rec(p, G::Splash, Shot { rate: 1.35, ..sh(0.5) }),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::{Sound, bounce, write_wav};
    use crate::gfx::signs::Hooked;
    use crate::sim::body::DT;
    use crate::sim::fishing::{Fight, Mood, Turned};
    use glam::vec2;
    use std::collections::{BTreeMap, BTreeSet};

    /// A fight is heard: every mood has a sound no other has, and the whole of it stays softer
    /// than digging.
    #[test]
    fn a_fight_is_heard_and_never_loud() {
        let mut a = Audio::recorder();
        let mut heard: BTreeMap<u8, BTreeSet<String>> = BTreeMap::new();
        for seed in 1..=12u32 {
            let (mut h, mut f) = (Hooked::default(), Fight::new(3, 9.0, 7.0, Vec2::ZERO, seed));
            f.bank = -1;
            let mut track = vec![];
            for n in 0..60 * 40 {
                f.reel = f.mood != Mood::Jump && f.ten < 0.75;
                f.lean = match f.mood {
                    Mood::Run => -f.side,
                    Mood::Sulk => [1, -1][n / 14 % 2],
                    _ => 0,
                };
                let end = f.step(1.0);
                if matches!(end, Some(Turned::Landed | Turned::Snapped | Turned::Slipped | Turned::Left)) {
                    break;
                }
                let mut cues = vec![];
                h.tick(Some(f), vec2(7.0, 0.0), Vec2::ZERO, &mut cues);
                for (c, at, id) in cues {
                    if !matches!(c, Cue::Reel) && f.warns().is_none() {
                        heard.entry(f.mood as u8).or_default().insert(format!("{c:?}"));
                    }
                    a.pose(c, at, id);
                }
                for mut s in a.log.replace(vec![]).unwrap_or_default() {
                    match &mut s {
                        Sound::Tone(v) => v.delay += n as f32 * DT,
                        Sound::Shot(v) => v.delay += n as f32 * DT,
                    }
                    track.push(s);
                }
            }
            let out = bounce(&track, track.iter().map(Sound::delay).fold(0.0, f32::max) + 1.5);
            if let Ok(dir) = std::env::var("CAVARIA_AUDIO_DUMP") {
                let path = std::path::Path::new(&dir).join(format!("fight{seed}.wav"));
                write_wav(&path, &out, 48000).expect("write wav");
            }
            let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let rms = (out.iter().map(|v| v * v).sum::<f32>() / out.len() as f32).sqrt();
            println!("seed {seed}: {} sounds, peak {peak:.3}, rms {rms:.4}", track.len());
            assert!((0.02..0.7).contains(&peak) && (0.002..0.06).contains(&rms), "{peak} {rms}");
        }
        assert_eq!(heard.len(), Mood::ALL.len(), "{heard:?}");
        for (m, own) in &heard {
            let others: BTreeSet<&String> = heard.iter().filter(|o| o.0 != m).flat_map(|o| o.1).collect();
            assert!(
                own.iter().any(|c| !others.contains(c)),
                "{:?} has no sound of its own: {heard:?}",
                Mood::ALL[*m as usize]
            );
        }
    }
}
