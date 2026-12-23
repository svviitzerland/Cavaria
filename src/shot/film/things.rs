//! Small things that come into the picture on their beat: a ball of snow, a leaf, a hat on its own, eyes in the dark.
//! They are laid over the finished frame, in pixels of the world.
use super::Now;
use super::script::{Thing, between, gone};
use crate::gfx::atlas::Atlas;
use crate::gfx::fx::{Effects, Part};
use crate::gfx::renderer::{Batch, Look};
use crate::sim::rng::hash2;
use glam::{Vec2, vec2};
use std::f32::consts::TAU;

/// What a thing is drawn on, and around whom.
pub struct Sheet<'a> {
    pub at: &'a Atlas,
    pub out: &'a mut Batch,
    pub glow: &'a mut Batch,
    /// The picture in pixels of the world: left, top, right, bottom.
    pub view: [f32; 4],
    pub time: f32,
}

fn hash(i: u32, salt: i32) -> f32 {
    (hash2(i as i32, salt) % 1000) as f32 / 1000.0
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

impl Sheet<'_> {
    fn dot(&mut self, p: Vec2, w: f32, h: f32, c: [u8; 4], glow: f32) {
        let p = p.floor();
        self.out.rect(self.at.white, p.x, p.y, w, h, Look { color: c, glow, ..Default::default() });
    }
    fn rows(&mut self, p: Vec2, art: &[&str], colors: &[(char, [u8; 3])], flip: bool, glow: f32) {
        for (y, row) in art.iter().enumerate() {
            let n = row.chars().count();
            for (x, ch) in row.chars().enumerate() {
                let Some((_, c)) = colors.iter().find(|c| c.0 == ch) else { continue };
                let x = if flip { n - 1 - x } else { x };
                self.dot(p + vec2(x as f32, y as f32), 1.0, 1.0, [c[0], c[1], c[2], 255], glow);
            }
        }
    }
    fn halo(&mut self, c: Vec2, size: f32, color: [u8; 4]) {
        let look = Look { color, ..Default::default() };
        self.glow.rect(self.at.soft, c.x - size * 0.5, c.y - size * 0.5, size, size, look);
    }
}

/// Draws one thing as it is now. Places count from the feet of the walker, to the right and up.
pub fn draw(thing: &Thing, n: &Now, s: &mut Sheet) {
    let beat = n.beat;
    let feet = n.feet;
    let from = |x: f32, up: f32| feet + vec2(x, -up);
    match thing {
        Thing::Snowball { at } => {
            let k = (beat - at + 0.7) / 0.7;
            if (0.0..1.0).contains(&k) {
                let far = feet.x - s.view[0] + 8.0;
                let p = from(-far * (1.0 - k) - 3.0, 20.0 + 34.0 * (1.0 - k) * k * 1.6);
                let snow = [('o', [250, 252, 255]), ('.', [204, 220, 240])];
                s.rows(p - vec2(3.0, 3.0), &[" ooo ", "oooo.", "oooo.", "ooo..", " ... "], &snow, false, 0.1);
            }
        }
        Thing::Hat(marks) => {
            let (Some(first), Some(last)) = (marks.first(), marks.last()) else { return };
            if beat < first.0 || beat >= last.0 {
                return;
            }
            let i = marks.iter().rposition(|m| m.0 <= beat).unwrap_or(0);
            let (a, b) = (marks[i], marks[(i + 1).min(marks.len() - 1)]);
            let k = if b.0 > a.0 { (beat - a.0) / (b.0 - a.0) } else { 0.0 };
            let m = |a: f32, b: f32| a + (b - a) * k;
            let p = n.held + vec2(m(a.1, b.1), -m(a.2, b.2));
            let look = Look { rot: m(a.3, b.3), ..Default::default() };
            // The part is drawn round a head: its brim is a little above the middle.
            s.out.at(n.hat.0, p.round(), Look { color: [n.hat.1[0], n.hat.1[1], n.hat.1[2], 255], ..look });
        }
        Thing::Leaf { at, to } => {
            let art = [
                "    r    ",
                " r rrr r ",
                " rrryrrr ",
                "rrrryrrrr",
                " rryyyrr ",
                "  rryrr  ",
                "   rsr   ",
                "    s    ",
            ];
            let colors = [('r', [214, 62, 44]), ('y', [252, 198, 98]), ('s', [122, 62, 42])];
            let came = (beat - at + 1.0).clamp(0.0, 1.0);
            let went = (beat - to).max(0.0);
            if beat < at - 1.0 || went > 1.5 {
                return;
            }
            let away = 1.0 - came;
            let flutter = vec2((away * 9.0).sin() * 9.0, (away * 7.0).cos() * 5.0) * away;
            let p = from(away * 74.0 - went * 95.0, 20.0 + away * 46.0 + went * 30.0) + flutter;
            s.rows(p, &art, &colors, (away * 6.0) as i32 % 2 == 1 || (went * 9.0) as i32 % 2 == 1, 0.0);
        }
        Thing::Butterflies(count) => {
            for i in 0..*count {
                let (a, b) = (hash(i, 3), hash(i, 4));
                // Each has its own stretch of the way and stays there.
                let x = n.start.x
                    + (i as f32 * 5.6 - 5.0 + a * 3.0) * 16.0
                    + (s.time * (0.7 + b * 0.5) + a * TAU).sin() * 20.0;
                let y = n.start.y - 26.0 - b * 34.0 + (s.time * (1.3 + a * 0.6) + b * TAU).sin() * 9.0;
                let open = (s.time * 15.0 + a * 9.0).sin().abs();
                let w = 1.0 + (open * 2.0).round();
                let c = [[255, 250, 236], [255, 212, 92], [150, 196, 255], [255, 160, 110]][i as usize % 4];
                let p = vec2(x, y).floor();
                let c = [c[0], c[1], c[2], 255];
                s.dot(p - vec2(w, 1.0), w, 2.0, c, 0.12);
                s.dot(p + vec2(1.0, -1.0), w, 2.0, c, 0.12);
                s.dot(p - vec2(w - 1.0, -1.0), (w - 1.0).max(1.0), 1.0, c, 0.12);
                s.dot(p + vec2(1.0, 1.0), (w - 1.0).max(1.0), 1.0, c, 0.12);
                s.dot(p - vec2(0.0, 1.0), 1.0, 3.0, [60, 46, 58, 255], 0.0);
            }
        }
        Thing::Fireflies(count) => {
            for i in 0..*count {
                let (a, b) = (hash(i, 7), hash(i, 8));
                let x = n.start.x
                    + (i as f32 * 1.9 - 12.0) * 16.0
                    + (s.time * (0.4 + b * 0.4) + a * TAU).sin() * 22.0;
                let y = n.start.y - 8.0 - b * 62.0 + (s.time * (0.6 + a * 0.5) + b * TAU).sin() * 10.0;
                let lit = smooth((s.time * (0.9 + b * 0.5) + a * TAU).sin() * 1.6);
                if lit > 0.05 {
                    s.dot(vec2(x, y), 1.0, 1.0, [255, 244, 160, (255.0 * lit) as u8], 1.0);
                    s.halo(vec2(x, y).floor() + 0.5, 13.0, [255, 226, 120, (120.0 * lit) as u8]);
                }
            }
        }
        Thing::Eyes { at, x, y } => {
            if beat < *at {
                return;
            }
            // They stay where they are when the walker goes.
            let then = n.start.x + gone(n.gait, *at).0 * 16.0;
            let c = vec2(then + x * 16.0, feet.y - y * 16.0);
            let age = beat - at;
            let blink = if (0.62..0.72).contains(&age) { 0.15 } else { 1.0 };
            let open = (smooth(age / 0.16) * blink * 9.0).round();
            // More dark than a body: broad, with two ears.
            let near = smooth(age / 0.5);
            for y in -26i32..44 {
                let up = (y as f32 - 14.0) / 40.0;
                let half = 30.0 * (1.0 - up * up).max(0.0).sqrt();
                let ear = |x: f32| {
                    (y < -14).then_some((26.0 + y as f32) * 0.45 - (x - 17.0).abs()).filter(|e| *e > 0.0)
                };
                let row = [12, 8, 22, (215.0 * near) as u8];
                s.dot(c + vec2(-half.round(), y as f32), (half * 2.0).round(), 1.0, row, 0.0);
                for x in (4..30).filter(|x| ear(*x as f32).is_some() && *x as f32 > half) {
                    s.dot(c + vec2(x as f32, y as f32), 1.0, 1.0, row, 0.0);
                    s.dot(c + vec2(-1.0 - x as f32, y as f32), 1.0, 1.0, row, 0.0);
                }
            }
            for side in [-1.0f32, 1.0] {
                let e = c + vec2(side * 10.0, 0.0);
                for y in 0..open as i32 {
                    // Round, and cut off by a lid that leans to the middle.
                    let v = (y as f32 + 0.5) / open * 2.0 - 1.0;
                    let half = (5.0 * (1.0 - v * v * 0.75).sqrt()).round();
                    let y = y as f32 - (open * 0.5).floor();
                    s.dot(e + vec2(-half, y), half * 2.0, 1.0, [255, 206, 74, 255], 1.0);
                    if half > 2.0 {
                        s.dot(e + vec2(1.0 - half, y), half, 1.0, [255, 238, 160, 255], 1.0);
                    }
                    s.dot(e + vec2(-3.0, y), 2.0, 1.0, [30, 12, 26, 255], 0.0);
                }
                s.halo(e, 44.0, [255, 190, 70, (80.0 * smooth(age / 0.3)) as u8]);
            }
        }
        Thing::Log { who, reach } => {
            let Some(who) = n.who.get(*who) else { return };
            let marks: Vec<_> = reach.iter().map(|r| (r.0, [r.1])).collect();
            let r = between(&marks, beat, [4.0])[0] * 16.0;
            let full = reach.iter().fold(0.0f32, |m, r| m.max(r.1.abs())) * 16.0;
            let (tip, end) = (who.x + r, who.x - r * 0.24);
            let (x0, x1) = (tip.min(end), tip.max(end));
            let y = who.y - 17.0;
            // Turned towards us it is short, and one sees the wood at its end.
            for (dy, h, c) in [
                (0.0, 1.0, [120, 86, 62]),
                (1.0, 1.0, [178, 130, 88]),
                (2.0, 2.0, [150, 106, 72]),
                (4.0, 1.0, [112, 78, 58]),
                (5.0, 1.0, [70, 48, 44]),
            ] {
                s.dot(vec2(x0, y + dy), (x1 - x0).round(), h, [c[0], c[1], c[2], 255], 0.0);
            }
            for i in 0..5 {
                let k = hash(i, 5) * 0.9 + 0.04;
                s.dot(vec2(x0 + (x1 - x0) * k, y + 2.0), 3.0, 1.0, [104, 72, 56, 255], 0.0);
            }
            let face = 1.0 - (r.abs() / full.max(1.0)).clamp(0.0, 1.0);
            let w = 2.0 + (face * 5.0).round();
            let x = if r >= 0.0 { x1 - w * 0.5 } else { x0 - w * 0.5 };
            s.dot(vec2(x, y), w, 6.0, [214, 172, 118, 255], 0.0);
            s.dot(vec2(x + w * 0.5 - 1.0, y + 2.0), 2.0f32.min(w), 2.0, [166, 122, 82, 255], 0.0);
        }
        Thing::Streaks => {
            let (w, h) = (s.view[2] - s.view[0], s.view[3] - s.view[1]);
            for i in 0..22 {
                let k = (s.time * (1.9 + hash(i, 2)) + hash(i, 1)).fract();
                let p = vec2(s.view[0] + w * hash(i, 6), s.view[3] + 40.0 - (h + 80.0) * k);
                let a = 10 + (hash(i, 9) * 26.0) as u8;
                s.dot(p, 1.0, 16.0 + 26.0 * hash(i, 3), [226, 236, 255, a], 0.2);
            }
        }
        Thing::Name { at, y } => {
            let k = (beat - at) / 0.5;
            if k < 0.0 {
                return;
            }
            let spr = s.at.logo;
            let (w, h) = (f32::from(spr.w), f32::from(spr.h));
            let mid = (s.view[0] + s.view[2]) * 0.5;
            // It comes a little too large and settles.
            let grow =
                1.0 + 0.10 * (1.0 - smooth(k)) - 0.02 * ((k - 1.0) * 6.0).sin() * (1.0 - smooth(k - 1.0));
            let grow = if k > 2.0 { 1.0 } else { grow };
            let (gw, gh) = (w * grow, h * grow);
            let c = vec2(mid, feet.y - y);
            s.halo(c, w * 1.5, [255, 170, 80, (60.0 * smooth(k)) as u8]);
            let look = Look {
                color: [255, 255, 255, (255.0 * smooth(k * 1.6)) as u8],
                glow: 1.0,
                ..Default::default()
            };
            s.out.rect(spr, (c.x - gw * 0.5).round(), (c.y - gh * 0.5).round(), gw, gh, look);
        }
        Thing::Black { to } => {
            if beat < *to {
                let [x0, y0, x1, y1] = s.view;
                s.dot(vec2(x0 - 2.0, y0 - 2.0), x1 - x0 + 6.0, y1 - y0 + 6.0, [0, 0, 0, 255], 0.0);
            }
        }
        Thing::Iris { at, to } => {
            if beat < *at {
                return;
            }
            let [x0, y0, x1, y1] = s.view;
            let c = from(0.0, 15.0);
            let full = (c - vec2(x0, y0)).length().max((c - vec2(x1, y0)).length()) + 4.0;
            // Closing, it waits a moment round the face.
            let k = (beat - at) / (to - at).max(0.1);
            let r = if k < 0.45 {
                full + (19.0 - full) * smooth(k / 0.45)
            } else if k < 0.8 {
                19.0
            } else {
                19.0 * (1.0 - smooth((k - 0.8) / 0.2))
            };
            for y in (y0 as i32 - 2)..=(y1 as i32 + 2) {
                let dy = y as f32 + 0.5 - c.y;
                let half = (r * r - dy * dy).max(0.0).sqrt().round();
                let black = [6, 4, 10, 255];
                s.dot(vec2(x0 - 2.0, y as f32), (c.x - half - x0 + 2.0).max(0.0), 1.0, black, 0.0);
                s.dot(vec2(c.x + half, y as f32), (x1 + 4.0 - c.x - half).max(0.0), 1.0, black, 0.0);
            }
        }
        Thing::Breath | Thing::Puff { .. } => {}
    }
}

/// What a thing throws into the air between two ticks.
pub fn tick(thing: &Thing, was: f32, n: &Now, fx: &mut Effects) {
    let hits = |at: f32| was < at && n.beat >= at;
    let feet = n.feet / 16.0;
    match thing {
        Thing::Snowball { at } if hits(*at) => {
            fx.burst(feet + vec2(-0.1, -1.35), [246, 250, 255], 26, 2.4, 0.0, 7.0);
            fx.burst(feet + vec2(0.1, -1.2), [206, 222, 242], 12, 1.2, 0.0, 5.0);
        }
        Thing::Puff { at, x, y, n: count, color, wide } if hits(*at) => {
            let at = feet + vec2(x / 16.0, -y / 16.0);
            fx.burst(at, [color.0, color.1, color.2], *count, 1.6, 0.0, *wide);
        }
        // Out with every second step.
        Thing::Breath if (n.beat * 0.75).floor() > (was * 0.75).floor() => {
            for i in 0..5u32 {
                let k = hash(i + (n.beat * 8.0) as u32, 21);
                fx.parts.push(Part {
                    pos: feet + vec2(0.62 + k * 0.2, -0.98 - k * 0.12),
                    vel: vec2(n.speed + 1.2 - k, -0.35 - k * 0.5),
                    life: 0.7 + k * 0.5,
                    max: 1.3,
                    size: 2.0,
                    color: [226, 234, 246],
                    glow: 0.0,
                    grav: 0.0,
                    collide: false,
                });
            }
        }
        _ => {}
    }
}
