//! The crickets close by. The meadow far off is a recording, dark and even (`amb_night`). These few sit in
//! the grass around the listener: each has a place, a height and a pace of its own, plays for a while and
//! rests for longer. They fall silent when somebody walks up to them.
use super::{Audio, Voice};
use glam::{Vec2, vec2};

/// How many of them there are.
pub const CLOSE: usize = 5;
/// Nobody plays with a stranger nearer than this, in tiles.
const SHY: f32 = 4.0;

#[derive(Clone, Copy, Default)]
pub struct Cricket {
    at: Vec2,
    hz: f32,
    pace: f32,
    /// Chirps until it rests, and seconds until the next one.
    left: u32,
    wait: f32,
}

impl Audio {
    /// `night` is how much there is to hear of them, 0 to 1.
    pub(super) fn meadow(&mut self, dt: f32, night: f32) {
        for i in 0..CLOSE {
            let mut c = self.crickets[i];
            c.wait -= dt;
            if c.wait <= 0.0 {
                if c.left == 0 || night < 0.05 || c.at.distance(self.ear) < SHY {
                    // After a rest somebody begins in another place.
                    let r = &mut self.rng;
                    let side = if r.f() < 0.5 { -1.0 } else { 1.0 };
                    c = Cricket {
                        at: self.ear + vec2(side * r.range(5.0, 15.0), r.range(-1.0, 1.0)),
                        hz: r.range(2150.0, 2650.0),
                        pace: r.range(0.6, 1.05),
                        left: r.range(7.0, 24.0) as u32,
                        wait: r.range(14.0, 50.0),
                    };
                } else {
                    c.left -= 1;
                    c.wait = c.pace * self.rng.range(0.96, 1.06);
                    self.chirp(&c, night);
                }
            }
            self.crickets[i] = c;
        }
    }
    /// Four soft strokes of the wing, each a little louder than the last.
    fn chirp(&mut self, c: &Cricket, night: f32) {
        for k in 0..4 {
            let k = k as f32;
            let stroke = Voice {
                freq: c.hz * (1.0 + 0.004 * k),
                to: c.hz * 0.99,
                atk: 0.012,
                dec: 0.055,
                vol: 0.055 * night * (0.55 + 0.15 * k),
                delay: k * 0.041,
                wet: 0.3,
                ..Default::default()
            };
            self.at(c.at, stroke);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::Sound;

    /// Ten minutes in the grass, `walk` tiles a second: when somebody chirped, in seconds.
    fn listen(night: f32, walk: f32) -> Vec<f32> {
        let mut a = Audio::recorder();
        let mut when = vec![];
        for i in 0..12_000 {
            a.ear.x += walk * 0.05;
            let before = a.crickets;
            a.meadow(0.05, night);
            for s in std::mem::take(a.log.as_mut().expect("recording")) {
                let Sound::Tone(v) = s else { panic!("a cricket is no recording") };
                assert!((2000.0..2800.0).contains(&v.freq) && v.vol < 0.05, "soft and not shrill");
                when.push(i as f32 * 0.05);
            }
            for (old, new) in before.iter().zip(&a.crickets) {
                // Whoever has just chirped had nobody beside it.
                assert!(new.left >= old.left || old.at.distance(a.ear) >= SHY);
            }
        }
        when.dedup();
        when
    }

    #[test]
    fn they_come_and_go() {
        let when = listen(1.0, 0.0);
        let in_ten = |t: usize| when.iter().filter(|w| (**w as usize) / 10 == t).count();
        let (busy, quiet) = ((0..60).map(in_ten).max(), (0..60).filter(|t| in_ten(*t) == 0).count());
        println!("{} chirps, at most {busy:?} in ten seconds, {quiet} of 60 without any", when.len());
        assert!(when.len() > 200, "a summer night has crickets");
        assert!((4..40).contains(&quiet), "{quiet} of 60 quiet moments");
        assert!(busy < Some(50), "never a wall of them: {busy:?}");
        assert!(listen(0.0, 0.0).is_empty(), "none by day or in winter");
        assert!(!listen(1.0, 2.0).is_empty(), "somebody walks through the grass");
    }
}
