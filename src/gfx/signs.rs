//! What a hooked fish shows of itself without a word: how it holds itself, what the water does over
//! it, how the line hangs and what is heard. Each mood has signs of its own, and they begin a
//! moment before it does, in time to answer.
use super::acts::Cue;
use super::angling::shade;
use super::arrive::smooth;
use super::atlas::Atlas;
use super::renderer::{Batch, Look};
use crate::sim::body::DT;
use crate::sim::fishing::{Fight, Mood, TELL};
use crate::sim::rng::hash2;
use glam::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, PI};

/// Everything is 0 for nothing and 1 for as much as there is, unless said.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sign {
    /// Where the nose points: along, and down.
    pub nose: Vec2,
    /// How widely the tail beats, and how fast in radians a second.
    pub wag: f32,
    pub pace: f32,
    /// Bent like a bow, shaking its head, and rolled on its side.
    pub coil: f32,
    pub shake: f32,
    pub roll: f32,
    /// On the water: a wave that runs with it, white water, and a swelling over it. Rings open
    /// above 0 and close in below 0.
    pub wake: f32,
    pub foam: f32,
    pub swell: f32,
    pub rings: f32,
    /// In the water: bubbles and mud.
    pub air: f32,
    pub mud: f32,
    /// The line hangs loose or quivers, and the rod is dragged down.
    pub loose: f32,
    pub hum: f32,
    pub dig: f32,
}
impl Sign {
    /// `k` of the way from here to `o`.
    fn to(self, o: Sign, k: f32) -> Sign {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Sign {
            nose: self.nose.lerp(o.nose, k),
            wag: m(self.wag, o.wag),
            pace: m(self.pace, o.pace),
            coil: m(self.coil, o.coil),
            shake: m(self.shake, o.shake),
            roll: m(self.roll, o.roll),
            wake: m(self.wake, o.wake),
            foam: m(self.foam, o.foam),
            swell: m(self.swell, o.swell),
            rings: m(self.rings, o.rings),
            air: m(self.air, o.air),
            mud: m(self.mud, o.mud),
            loose: m(self.loose, o.loose),
            hum: m(self.hum, o.hum),
            dig: m(self.dig, o.dig),
        }
    }
}

/// The signs of a mood while it lasts. `side` is where it pulls and `hand` where the angler is.
fn shows(m: Mood, side: f32, hand: f32) -> Sign {
    let n = Sign::default();
    match m {
        // Spent, on its side, slow rings over it.
        Mood::Rest => {
            Sign { nose: vec2(hand, 0.1), wag: 0.2, pace: 3.0, roll: 1.0, rings: 0.7, loose: 0.3, ..n }
        }
        // Stretched out, a wave running with it.
        Mood::Run => Sign { nose: vec2(side, 0.04), wag: 0.45, pace: 26.0, wake: 1.0, hum: 0.6, ..n },
        // Nose down, bubbles behind it, the water closing over the line, the rod dragged down.
        Mood::Dive => {
            Sign { nose: vec2(side * 0.3, 1.0), wag: 0.55, pace: 18.0, air: 1.0, rings: -1.0, dig: 1.0, ..n }
        }
        // Dead weight on the bed in a cloud of mud.
        Mood::Sulk => {
            Sign { nose: vec2(-hand, 0.16), wag: 0.04, pace: 2.0, mud: 1.0, air: 0.3, dig: 0.5, ..n }
        }
        Mood::Jump => Sign { nose: vec2(side, -0.6), wag: 0.7, pace: 20.0, foam: 0.35, loose: 0.3, ..n },
        // White water.
        Mood::Thrash => {
            Sign { nose: vec2(-hand, -0.12), wag: 0.3, pace: 30.0, shake: 1.0, foam: 1.0, hum: 1.0, ..n }
        }
        // Straight at you, and nothing holds the line.
        Mood::Turn => Sign { nose: vec2(hand, 0.0), wag: 0.7, pace: 22.0, wake: 0.8, loose: 1.0, ..n },
    }
}

/// The signs that a mood is coming.
fn tells(m: Mood, side: f32, hand: f32) -> Sign {
    let n = Sign::default();
    match m {
        Mood::Rest => Sign { nose: vec2(hand, 0.1), wag: 0.25, pace: 5.0, roll: 0.6, rings: 0.3, ..n },
        // Turns that way and winds itself up.
        Mood::Run => Sign { nose: vec2(side, 0.0), wag: 0.08, pace: 5.0, coil: 1.0, ..n },
        Mood::Dive => {
            Sign { nose: vec2(side * 0.3, 0.9), wag: 0.3, pace: 10.0, air: 0.5, rings: -0.5, dig: 0.3, ..n }
        }
        Mood::Sulk => Sign { nose: vec2(-hand, 0.4), wag: 0.1, pace: 3.0, mud: 0.4, air: 0.2, dig: 0.3, ..n },
        // Straight up from below, and the water swells over it.
        Mood::Jump => Sign { nose: vec2(side * 0.4, -1.0), wag: 0.8, pace: 26.0, swell: 1.0, ..n },
        Mood::Thrash => {
            Sign { nose: vec2(-hand, -0.1), wag: 0.3, pace: 26.0, shake: 0.6, foam: 0.3, hum: 0.8, ..n }
        }
        Mood::Turn => Sign { nose: vec2(hand, 0.0), wag: 0.4, pace: 10.0, loose: 0.5, wake: 0.25, ..n },
    }
}

/// What the fish on the line shows right now.
pub fn sign(f: &Fight) -> Sign {
    let hand = if f.bank == 0 { -1.0 } else { f32::from(f.bank) };
    let mut now = shows(f.mood, f32::from(f.side), hand);
    if f.mood == Mood::Jump {
        // Up, over and down again.
        now.nose.y = (0.5 - f.left / 0.9) * 2.4;
    }
    let k = f.warns().map_or(0.0, |_| smooth((TELL - f.left) / 0.2));
    now.to(tells(f.next, f32::from(f.then), hand), k)
}

/// The fish on this screen's line, eased from one sign to the next, and its sounds.
#[derive(Default)]
pub struct Hooked {
    pub sign: Sign,
    /// Where the tail is in its beat.
    pub beat: f32,
    /// How far it is in the water again after a leap, 0 to 1.
    pub wet: f32,
    /// A new fish has just been hooked.
    pub fresh: bool,
    seed: u32,
    was: Option<(Mood, bool)>,
    /// Something bigger is on its way up.
    stalked: bool,
    /// Seconds to the next sound of the fish and of the reel.
    next: [f32; 2],
}
impl Hooked {
    /// One tick. `at` is the fish and `hand` the one with the rod.
    pub fn tick(&mut self, f: Option<Fight>, at: Vec2, hand: Vec2, cues: &mut Vec<(Cue, Vec2, u32)>) {
        let Some(f) = f else {
            *self = Hooked { fresh: self.fresh, ..Hooked::default() };
            return;
        };
        let new = self.was.is_none() || self.seed != f.seed;
        self.sign = if new { sign(&f) } else { self.sign.to(sign(&f), 0.2) };
        self.beat += self.sign.pace * DT;
        self.wet = match f.mood {
            Mood::Jump => 0.0,
            _ if new => 1.0,
            _ => (self.wet + DT / 0.35).min(1.0),
        };
        (self.fresh, self.seed) = (self.fresh || new, f.seed);
        let mut say = |c: Cue, p: Vec2| cues.push((c, p, f.seed));
        if f.stalked && !self.stalked {
            say(Cue::Loom, at);
        }
        self.stalked = f.stalked;
        let now = (f.mood, f.warns().is_some());
        if self.was != Some(now) {
            self.was = Some(now);
            let c = match now {
                (_, true) => match f.next {
                    Mood::Jump => Some(Cue::Rush),
                    Mood::Turn => Some(Cue::Slack),
                    Mood::Dive => Some(Cue::Blub),
                    _ => None,
                },
                (Mood::Dive, _) => Some(Cue::Plunge),
                (Mood::Sulk, _) => Some(Cue::Settle),
                _ => None,
            };
            if let Some(c) = c {
                say(c, at);
            }
            self.next[0] = if now.1 { 0.3 } else { 0.0 };
        }
        for n in &mut self.next {
            *n -= DT;
        }
        if self.next[0] <= 0.0 && !now.1 {
            let (c, gap) = match f.mood {
                Mood::Run => (Cue::Drag, 0.24),
                Mood::Thrash => (Cue::Slap, 0.17),
                Mood::Dive => (Cue::Creak, 0.62),
                Mood::Sulk => (Cue::Mutter, 1.5),
                Mood::Rest => (Cue::Lap, 0.95),
                Mood::Turn => (Cue::Flutter, 0.3),
                Mood::Jump => (Cue::Leap, 9.0),
            };
            // The reel and the rod are heard at the hand, the rest where the fish is.
            say(c, if matches!(c, Cue::Drag | Cue::Creak) { hand } else { at });
            self.next[0] =
                gap * (0.85 + 0.3 * (hash2(f.seed as i32, (f.t * 60.0) as i32) % 100) as f32 * 0.01);
        }
        if self.next[1] <= 0.0 && f.reel && f.mood != Mood::Run {
            say(Cue::Reel, hand);
            // It turns slower the harder it goes.
            self.next[1] = 0.09 + 0.14 * f.ten;
        }
    }
}

/// A flicker that is the same on every screen: 0..1 for the `i`th thing, new `rate` times a second.
fn flick(t: f32, rate: f32, i: i32) -> f32 {
    (hash2((t * rate) as i32, i) % 1000) as f32 * 0.001
}

/// The water around a hooked fish, in world pixels.
pub(super) struct Pool {
    /// The fish and how long it is.
    pub fish: Vec2,
    pub long: f32,
    /// The surface over it and the ground under it.
    pub top: f32,
    pub bed: f32,
    /// It lies under ice: nothing rises out of it.
    pub lid: bool,
}

/// What the water does about the fish in it. `t` is the clock.
pub(super) fn water(out: &mut Batch, at: &Atlas, s: &Sign, pool: &Pool, t: f32) {
    let Pool { fish, long, top, .. } = *pool;
    // Mud from the bed, or what a fish lying deep in open water stirs up around itself.
    let bed = pool.bed.min(fish.y + long * 0.4);
    let (white, pale, body) = ([238, 248, 252], [186, 224, 228], [96, 146, 152]);
    let mut dot = |x: f32, y: f32, w: f32, h: f32, c: [u8; 3]| {
        // Under ice a wave runs flat along the underside.
        let (y, h) = if pool.lid && y < top { (top, h.min(2.0)) } else { (y, h) };
        // By night and in caves it is what one sees of a fish at all.
        out.rect(at.white, x.floor(), y.floor(), w, h, Look { glow: 0.3, ..Look::tint(c) });
    };
    let x = fish.x;
    // It lifts over a fish that comes up from below.
    if s.swell > 0.08 {
        let half = (long * 0.42).round();
        for dx in -half as i32..=half as i32 {
            let u = dx as f32 / half;
            let h = (s.swell * long * 0.24 * (u * FRAC_PI_2).cos().powi(2)).round();
            if h >= 1.0 {
                dot(x + dx as f32, top - h, 1.0, h, body);
                dot(x + dx as f32, top - h, 1.0, 1.0, if u.abs() < 0.4 { white } else { pale });
            }
        }
    }
    // A wave at its nose and a torn trail behind it.
    if s.wake > 0.08 {
        let d = s.nose.x.signum();
        let nose = x + d * 3.0;
        for i in 0..11 {
            let u = i as f32 / 10.0;
            let h = (s.wake * (4.6 - 4.0 * u)).round().max(1.0);
            dot(nose - d * i as f32, top - h, 1.0, h, if i < 3 { white } else { pale });
        }
        for i in 0..(26.0 * s.wake) as i32 {
            let far = 11.0 + i as f32 * 2.4;
            if flick(t, 9.0, i) > 0.22 + far * 0.008 {
                dot(nose - d * far, top - f32::from(i % 3 == 0), 2.0, 1.0, if i < 9 { white } else { pale });
            }
        }
        for i in 0..5 {
            let u = (t * 2.6 + i as f32 * 0.21).fract();
            let p = vec2(
                nose + d * (2.0 + u * (4.0 + i as f32)),
                top - 3.0 - (u * PI).sin() * (4.0 + i as f32 * 1.4),
            );
            dot(p.x, p.y, 1.0, 1.0, white);
        }
    }
    // White water: torn, never the same twice, with drops flying out of it.
    if s.foam > 0.08 {
        let half = long * 0.55 * (0.5 + 0.5 * s.foam);
        for i in 0..(44.0 * s.foam) as i32 {
            let u = flick(t, 14.0, i) * 2.0 - 1.0;
            let h = flick(t, 14.0, i + 100) * 6.0 * (1.0 - u.abs()) * s.foam;
            dot(
                x + u * half,
                top - h,
                1.0 + f32::from(i % 3 == 0),
                1.0,
                if i % 4 == 0 { pale } else { white },
            );
        }
        for i in 0..(12.0 * s.foam) as i32 {
            let u = (t * 1.9 + i as f32 * 0.37).fract();
            let way = (hash2(i, (t * 1.9 + i as f32 * 0.37) as i32) % 200) as f32 * 0.01 - 1.0;
            let y = top - 2.0 - (u * PI).sin() * (8.0 + (i % 4) as f32 * 3.0);
            dot(x + way * (4.0 + u * half), y, 1.0, 1.0, white);
        }
    }
    // Rings that open slowly over a tired fish, or close in where one went down.
    if s.rings.abs() > 0.08 {
        let shut = s.rings < 0.0;
        for i in 0..2 {
            let u = (t * if shut { 1.4 } else { 0.45 } + i as f32 / 2.0).fract();
            let r = if shut { (1.0 - u * u) * 13.0 } else { 3.0 + u * 17.0 };
            let w = if u > 0.7 && !shut { 1.0 } else { 2.0 };
            if s.rings.abs() > 0.25 || i == 0 {
                dot(x - r - w, top - 1.0, w, 1.0, white);
                dot(x + r, top - 1.0, w, 1.0, white);
            }
        }
        if shut {
            // The hole it leaves.
            let deep = (-s.rings * 5.0).round();
            for i in 0..deep as i32 {
                let w = (deep - i as f32) * 1.6;
                dot(x - w * 0.5, top + i as f32, w.round().max(1.0), 1.0, [30, 62, 78]);
            }
        }
    }
    for i in 0..(11.0 * s.air) as i32 {
        let u = (t * 0.85 + i as f32 * 0.271).fract();
        let y = fish.y + (top - fish.y) * u;
        let p = vec2(x + (u * 9.0 + i as f32 * 2.0).sin() * 3.0 + (i % 5) as f32 * 1.6 - 3.0, y);
        let big = 1.0 + f32::from(i % 3 == 0);
        dot(p.x, p.y, big, big, [206, 236, 244]);
    }
    for i in 0..(46.0 * s.mud) as i32 {
        let u = (t * 0.3 + i as f32 * 0.137).fract();
        let way = (hash2(i, 5) % 200) as f32 * 0.01 - 1.0;
        let r = vec2(way * (6.0 + u * long * 0.75), -(u * (5.0 + (i % 6) as f32 * 2.4)));
        let c = shade([126, 96, 62], [80, 74, 66], u);
        if u < 0.86 {
            dot(x + r.x, bed - 1.0 + r.y, 2.0, 1.0 + f32::from(i % 2 == 0), c);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::fishing::{Turned, data};

    /// What a person makes of what they see.
    fn read(s: &Sign) -> (Mood, i8) {
        let side = if s.nose.x > 0.0 { 1 } else { -1 };
        let m = if s.swell > 0.4 || s.nose.y < -0.5 {
            Mood::Jump
        } else if s.foam > 0.25 {
            Mood::Thrash
        } else if s.mud > 0.3 {
            Mood::Sulk
        } else if s.nose.y > 0.6 {
            Mood::Dive
        } else if s.roll > 0.4 {
            Mood::Rest
        } else if s.loose > 0.4 {
            Mood::Turn
        } else {
            Mood::Run
        };
        (m, side)
    }

    /// No two moods look alike, before they come or while they last, whichever side the angler is on.
    #[test]
    fn every_mood_has_signs_of_its_own() {
        for m in Mood::ALL {
            for (side, hand) in [(1, -1), (-1, -1), (1, 1), (-1, 1)] {
                let mut f = Fight::new(0, 3.0, 7.0, Vec2::ZERO, 1);
                (f.mood, f.next, f.left) = (m, m, 1.0);
                (f.side, f.then, f.bank) = (side, side, hand);
                let (saw, way) = read(&sign(&f));
                assert_eq!(saw, m, "while it lasts");
                assert!(m != Mood::Run || way == side, "the way it runs");
                // And three tenths of a second before it begins, out of any other.
                for from in Mood::ALL.into_iter().filter(|o| *o != m) {
                    (f.mood, f.left) = (from, 0.35);
                    let (saw, way) = read(&sign(&f));
                    assert_eq!(saw, m, "coming out of {from:?}");
                    assert!(m != Mood::Run || way == side, "the way it will run");
                }
            }
        }
    }

    /// Two hundred big fish on the line of somebody who goes by the signs alone, a third of a second behind them,
    /// or of somebody who only watches the bar and leans one way all the time: `blind`. How many came ashore, and
    /// how many seconds the middle one took.
    fn two_hundred(blind: Option<i8>) -> (usize, f32) {
        let mut secs = vec![];
        for i in 0..200u32 {
            let n = i as usize % data().fish.len();
            let d = &data().fish[n];
            let mut f = Fight::new(n, d.big * 1.4, 7.0, Vec2::ZERO, i * 7919 + 13);
            f.bank = -1;
            // The signs, whether it is out of the water, and the bar.
            let mut late = std::collections::VecDeque::from(vec![(sign(&f), false, f.ten); 20]);
            let end = (0..60 * 240).find_map(|t| {
                late.push_back((sign(&f), f.mood == Mood::Jump, f.ten));
                let (s, out, ten) = late.pop_front().unwrap_or_default();
                let (m, side) = if out { (Mood::Jump, 0) } else { read(&s) };
                (f.reel, f.lean) = match (blind, m) {
                    (Some(way), _) => (f.ten < 0.72, way),
                    (None, Mood::Jump) => (false, 0),
                    (None, Mood::Rest | Mood::Turn) => (true, 0),
                    (None, Mood::Run) => (ten < 0.72, -side),
                    (None, Mood::Sulk) => (ten < 0.72, [1, -1][t / 14 % 2]),
                    (None, _) => (ten < 0.72, 0),
                };
                f.step(1.0).filter(|e| {
                    matches!(e, Turned::Landed | Turned::Snapped | Turned::Slipped | Turned::Left)
                })
            });
            if end == Some(Turned::Landed) {
                secs.push(f.t);
            }
        }
        secs.sort_by(f32::total_cmp);
        (secs.len(), secs.get(secs.len() / 2).copied().unwrap_or(0.0))
    }

    /// Reading the fish pays: the signs are enough to land nine of ten big ones, and without them a third is lost
    /// or it takes half as long again.
    #[test]
    fn a_big_fish_can_be_landed_by_its_signs_alone() {
        let (won, secs) = two_hundred(None);
        println!("by the signs {won} of 200 big ones, {secs:.1} s");
        assert!(won >= 180, "{won} of 200");
        for way in [-1, 0, 1] {
            let (blind, slow) = two_hundred(Some(way));
            println!("by the bar alone, leaning {way}: {blind} of 200, {slow:.1} s");
            assert!(blind <= 140 || slow > secs * 1.5, "blind is as good: {blind} of 200 in {slow} s");
        }
    }
}
