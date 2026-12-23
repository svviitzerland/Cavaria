//! Things the Kin play with in their small scenes, and the puddles they play in: clear enough to
//! be told at a glance. Pictures in letters, a letter a pixel, put on the same small sheet as the
//! figures of rest.rs, so that each has one outline.
use super::acts::Hands;
use super::arrive::smooth;
use super::atlas::Atlas;
use super::camera::PX;
use super::canvas::{Rgb, mix};
use super::renderer::Look;
use super::rest::{Pic, Sheet};
use super::scene::{Frame, Rig};
use crate::sim::clime::STRETCH;
use crate::sim::game::Game;
use glam::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

const BROOM: [&str; 25] = [
    "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...",
    "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...", "..wW...",
    "..wW...", ".rrrrr.", ".yYyYy.", ".yYyYy.", "yYyyYyY", "yYyYyyY", "y.yY.yY",
];
/// A stick that is a sword to whoever holds it, the hand at the left end.
const TWIG: [&str; 5] =
    ["...........ww....", "..........ww.....", "wWWwWWWwWWWWwWWWw", "wwwwwwwwwwwwwwww.", ".....w..........."];
/// A stone with a kind face.
const FRIEND: [&str; 7] =
    ["...sss...", ".sSSSSSs.", "sSSeSSeSs", "sSSeSSeSs", "sSSSSSSSs", ".sSeeeSs.", "..sssss.."];
/// A stone stuck in the ground, and all it was in the end.
const STUCK: [&str; 7] = [
    ".....sSSSs......",
    "...sSSSSSSSs....",
    "..sSSSSsSSSSs...",
    ".sSSSSsSSSSSSs..",
    "sSSSSSSSSSsSSSs.",
    "sSSsSSSSSSSSSSss",
    "dsddSsddsSdSddsd",
];
const PEBBLE: [&str; 3] = [".sS.", "sSSs", ".ss."];
/// A boot upside down.
const BOOT: [&str; 8] =
    ["mmmmmmm.", "BBBBBBBm", "bBBBBBBB", "bBBBBBB.", "bBBB....", "bBBB....", "bBBB....", "LLLL...."];
/// An open book, the reader behind it.
const BOOK: [&str; 7] =
    ["PVVVPVVVP", "PVvVPVvVP", "PVVVPVVVP", "PVvVPVvVP", "PVVVPVVVP", "PPPPPPPPP", "ppppppppp"];
/// A blanket round the shoulders, closed in front.
const WRAP: [&str; 10] = [
    "...PPPPPP...",
    "..PPpPPpPPP.",
    ".PPPpPPpPPPP",
    ".QQQQQQQQQQQ",
    ".PPPpPPpPPPP",
    "PPPPpPPpPPPP",
    "PQQQQQQQQQQQ",
    "PPPPpPPpPPPP",
    "PPPPpPPpPPPP",
    "F.F.F.F.F.F.",
];

fn dye(letter: u8) -> Rgb {
    match letter {
        b'w' => [120, 82, 54],
        b'W' => [186, 138, 88],
        b'r' => [190, 72, 60],
        b'y' => [188, 148, 74],
        b'Y' => [236, 204, 118],
        b's' => [116, 112, 130],
        b'S' => [170, 166, 178],
        b'e' => [38, 30, 48],
        b'd' => [104, 72, 50],
        b'm' => [52, 38, 40],
        b'b' => [92, 58, 40],
        b'B' => [142, 94, 60],
        b'L' => [206, 184, 146],
        b'P' => [190, 70, 80],
        b'p' => [150, 50, 66],
        b'Q' => [236, 200, 140],
        b'F' => [226, 190, 140],
        b'V' => [246, 240, 222],
        b'v' => [150, 140, 134],
        _ => panic!("no colour for the letter {}", letter as char),
    }
}

/// Where the stone friend is: on the ground ahead, between the hands, or at the ear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Ground,
    Hands,
    Ear,
}
/// Something of this file that somebody is busy with, and how far along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Toy {
    Broom,
    Twig,
    Friend(Spot),
    /// Stuck in the ground so far ahead, and seconds since it came out.
    Stone(f32, f32),
    Boot(f32),
    Wrap,
    Book,
    /// A flower with this much of its petals left.
    Petals(f32),
    /// A call going out, or coming back.
    Waves(f32, bool),
}

/// Puts a picture down with its point `own` at `to`, both in the space of the figure.
fn put(r: &mut Rig, at: &Atlas, pic: &Pic, own: Vec2, to: Vec2, rot: f32) {
    let to = r.world(to);
    let mut s = Sheet::new(to);
    s.stamp(0, pic, own, (to, rot + r.tilt * r.dir), r.dir, 1.0);
    s.inked(r.out, at, Look { white: r.white, ..Look::default() }, dye);
}

pub(super) fn play(r: &mut Rig, at: &Atlas, toy: Toy, h: &Hands) {
    match toy {
        Toy::Broom => {
            // Its foot goes further than the hands that push it.
            let grip = h.hand + vec2(2.4, -1.0);
            let foot = vec2(grip.x * 2.1 - 6.5, 0.0);
            let lean = (grip - foot).to_angle() + FRAC_PI_2;
            put(r, at, &BROOM, vec2(3.0, 25.0), foot, lean);
        }
        Toy::Twig => {
            let up = h.arm + FRAC_PI_2 - 0.55;
            put(r, at, &TWIG, vec2(1.5, 3.0), h.hand + vec2(0.4, 0.2), up);
        }
        Toy::Friend(spot) => {
            let (to, rot) = match spot {
                Spot::Ground => (vec2(12.0, 0.0), 0.0),
                Spot::Hands => (h.hand.max(h.back) + vec2(3.4, 1.6), (h.time * 2.4).sin() * 0.12),
                Spot::Ear => (h.head + vec2(3.6, 3.4), -0.35),
            };
            put(r, at, &FRIEND, vec2(4.5, 7.0), to, rot);
        }
        Toy::Stone(ahead, out) => {
            if out <= 0.0 {
                let shake = if (h.time * 24.0) as i32 % 2 == 0 { 0.5 } else { -0.5 };
                put(r, at, &STUCK, vec2(8.0, 6.0), vec2(ahead + shake, 1.0), 0.0);
            } else {
                // Up it goes, and that was all there was of it.
                let u = (out / 0.75).min(1.0);
                put(r, at, &PEBBLE, vec2(2.0, 3.0), vec2(ahead, -88.0 * u * (1.0 - u)), u * TAU);
            }
        }
        Toy::Boot(t) => {
            let mid = (h.hand + h.back) * 0.5 + vec2(5.0, -2.0);
            put(r, at, &BOOT, vec2(3.0, 5.0), mid, (t * 14.0).sin() * 0.28);
            for (from, x) in [(0.35, 0.0), (0.8, 1.5), (1.35, -1.0)] {
                let u = t - from;
                if u > 0.0 {
                    let y = (mid.y + 3.0 + 60.0 * u * u).min(-1.0);
                    for (dx, c) in [(0.0, [196, 190, 200]), (1.0, [116, 112, 130])] {
                        r.dot(at.white, vec2(mid.x + x + dx, y), c);
                    }
                }
            }
        }
        Toy::Book => put(r, at, &BOOK, vec2(4.0, 5.0), h.hand.max(h.back) + vec2(4.2, -0.6), 0.22),
        Toy::Wrap => put(r, at, &WRAP, vec2(6.0, 0.0), vec2(0.4, -11.6), 0.0),
        Toy::Petals(left) => {
            let top = h.hand + vec2(1.0, -8.0);
            for y in 0..7 {
                r.dot(at.white, h.hand + vec2(1.0, -(y as f32)), [84, 150, 74]);
                r.dot(at.white, h.hand + vec2(2.0, -(y as f32)), [54, 104, 60]);
            }
            let n = 6;
            let on = (left * n as f32).ceil() as i32;
            for i in 0..n {
                let off = Vec2::from_angle(i as f32 / n as f32 * TAU - FRAC_PI_2) * 2.6;
                // The one just pulled sinks away.
                let fall = ((i + 1) as f32 / n as f32 - left) * n as f32;
                let p = if i < on {
                    top + off
                } else if fall < 1.4 {
                    top + off + vec2((fall * 7.0).sin() * 1.8 + fall * 2.0, fall * 9.0)
                } else {
                    continue;
                };
                for (d, c) in [(vec2(0.0, 0.0), [250, 150, 170]), (vec2(1.0, 0.0), [226, 104, 136])] {
                    r.dot(at.white, p + d, c);
                    r.dot(at.white, p + d + vec2(0.0, 1.0), c);
                }
            }
            for d in [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE] {
                r.dot(at.white, top + d, [255, 220, 104]);
            }
        }
        Toy::Waves(t, home) => {
            // Three arcs, the wider the further off.
            for i in 0..3 {
                let u = (t * 1.9 - i as f32 * 0.24) % 1.5;
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                let k = if home { 1.0 - u } else { u };
                let far = 8.0 + k * 20.0;
                for j in -3..=3 {
                    let p = h.head + vec2(1.0, 0.0) + Vec2::from_angle(j as f32 * 0.17 - 0.12) * far;
                    if !home || (j + i) % 2 == 0 {
                        r.dot(at.white, p, mix([255, 244, 214], [120, 130, 160], k * 0.8));
                    }
                }
            }
        }
    }
}

/// How much of the ground under open sky is wet, 0..1, after a while of this much rain.
pub fn wetter(wet: f32, rain: f32, dt: f32) -> f32 {
    let step = if rain > 0.3 { rain * dt / 22.0 } else { -dt / 80.0 };
    (wet + step).clamp(0.0, 1.0)
}

impl Frame {
    /// Rain that has gathered, with the sky in it and rings where drops fall in. `wet` is how full
    /// they are.
    pub(super) fn puddles(&mut self, at: &Atlas, g: &Game, (x0, x1): (i32, i32), wet: f32, time: f32) {
        if wet < 0.12 {
            return;
        }
        let rain = g.ext.nature.weather.rain;
        for n in x0.div_euclid(STRETCH)..=x1.div_euclid(STRETCH) {
            let Some(p) = g.world.puddle(n * STRETCH) else { continue };
            let (mid, floor) = (p.x * PX, p.y as f32 * PX);
            let half = (p.half * PX * smooth(wet / 0.8)).round();
            // Let into the ground, brighter where the sky is in it.
            for (dy, less, c) in [
                (0.0, 1.0, [178, 206, 226]),
                (1.0, 0.0, [106, 146, 184]),
                (2.0, 2.0, [78, 114, 156]),
                (3.0, 6.0, [50, 74, 112]),
            ] {
                let w = half - less;
                if w > 0.0 {
                    self.world.rect(at.white, mid - w, floor + dy, w * 2.0, 1.0, Look::tint(c));
                }
            }
            for i in 0..4 {
                let u = time * 1.7 + i as f32 * 0.27 + p.x;
                let (k, u) = (u.floor(), u.fract());
                if rain > 0.3 && u < 0.5 {
                    let x = mid + ((k * 7.3 + i as f32 * 2.1).sin() * (half - 5.0).max(0.0)).round();
                    let w = 1.0 + (u * 8.0).floor();
                    for s in [-1.0, 1.0] {
                        self.world.rect(at.white, x + s * w, floor, 1.0, 1.0, Look::tint([226, 238, 248]));
                    }
                }
            }
        }
    }
}
