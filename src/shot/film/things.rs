//! Small things that come into the picture on their beat: a ball of snow, a leaf, a hat on its own, eyes in the dark,
//! and whatever is painted in letters in `art.ron`.
//! They are laid over the finished frame, in pixels of the world.
use super::Now;
use super::script::{Art, On, Thing, along, between, gone};
use crate::gfx::atlas::Atlas;
use crate::gfx::fx::{Effects, Part};
use crate::gfx::renderer::{Batch, Look};
use crate::sim::rng::hash2;
use glam::{Vec2, vec2};
use std::f32::consts::TAU;

type Ink = std::collections::HashMap<char, (u8, u8, u8)>;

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
    /// A picture in letters, the point `art.at` of it at `p`, turned about that by `rot`. Every pixel of the picture looks up
    /// what lies there, so a turned one has no holes. With a `share` below 1 only so much of it stands out of the ground. One of
    /// a soul is of light itself, as clear as `soul`.
    fn pic(
        &mut self,
        (art, ink): (&Art, &Ink),
        p: Vec2,
        (rot, dir, glow, share): (f32, f32, f32, f32),
        soul: Option<f32>,
    ) {
        let rows: Vec<Vec<char>> = art.rows.iter().map(|r| r.chars().collect()).collect();
        let wide = rows.iter().map(Vec::len).max().unwrap_or(0) as f32;
        let own = vec2(art.at.0, art.at.1);
        let far =
            [vec2(0.0, 0.0), vec2(wide, 0.0), vec2(0.0, rows.len() as f32), vec2(wide, rows.len() as f32)];
        let r = far.iter().map(|c| (*c - own).length()).fold(0.0, f32::max).ceil() as i32 + 1;
        let p = p.round();
        let shown = rows.len() as f32 * share.clamp(0.0, 1.0);
        let low = if share < 1.0 { p.y + rows.len() as f32 - own.y } else { f32::MAX };
        for y in -r..=r {
            // Neighbours of one colour become one rectangle.
            let mut run: Option<(i32, [u8; 3])> = None;
            for x in -r..=r + 1 {
                let q = Vec2::from_angle(-rot)
                    .rotate(vec2(x as f32 + 0.5, y as f32 + 0.5 + rows.len() as f32 - shown));
                let q = vec2(q.x * dir, q.y) + own;
                let inside = q.x >= 0.0 && q.y >= 0.0 && p.y + (y as f32) < low;
                let ch = rows.get(q.y as usize).filter(|_| inside).and_then(|r| r.get(q.x as usize));
                let c = ch.and_then(|c| ink.get(c)).map(|c| [c.0, c.1, c.2]).filter(|_| x <= r);
                if let Some((from, old)) = run
                    && c != Some(old)
                {
                    let (at, w) = (p + vec2(from as f32, y as f32), (x - from) as f32);
                    let c = |a: f32| [old[0], old[1], old[2], (a * 255.0) as u8];
                    if let Some(a) = soul {
                        let look = Look { color: c(a), white: 1.0, ..Default::default() };
                        self.glow.rect(self.at.white, at.x, at.y, w, 1.0, look);
                    } else {
                        self.dot(at, w, 1.0, c(1.0), glow);
                    }
                    run = None;
                }
                if let (None, Some(c)) = (run, c) {
                    run = Some((x, c));
                }
            }
        }
    }
    /// Black over all that is there, over lights too.
    fn dark(&mut self, p: Vec2, w: f32, h: f32) {
        self.dot(p, w, h, [6, 4, 10, 255], 0.0);
        let look = Look { color: [0, 0, 0, 255], white: 1.0, ..Default::default() };
        self.glow.rect(self.at.white, p.x.floor(), p.y.floor(), w, h, look);
    }
    fn halo(&mut self, c: Vec2, size: f32, color: [u8; 4]) {
        let [r, g, b, a] = color;
        // The soft spot is 32 pixels wide. A large one is laid down in four, half a step apart, or one would see its steps.
        let four = size > 40.0 && a >= 32;
        let look = Look { color: [r, g, b, if four { a / 4 } else { a }], ..Default::default() };
        let step = if four { size / 128.0 } else { 0.0 };
        for (x, y) in [(-step, -step), (step, -step), (-step, step), (step, step)].into_iter().take(if four {
            4
        } else {
            1
        }) {
            self.glow.rect(self.at.soft, c.x + x - size * 0.5, c.y + y - size * 0.5, size, size, look);
        }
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
            s.out.at(n.lamp, p.round(), look);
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
        Thing::Pic { art, rate, on, way, flip, glow, rises, .. } => {
            let (Some(first), Some(last)) = (way.first(), way.last()) else { return };
            let soul = matches!(on, On::Soul);
            if beat < first.0 || beat >= last.0 || soul && n.soul.is_none() {
                return;
            }
            let name = &art[(beat * rate).max(0.0) as usize % art.len()];
            let art = n.album.art.get(name).unwrap_or_else(|| panic!("no picture `{name}` in art.ron"));
            let marks: Vec<_> = way.iter().map(|m| (m.0, [m.1, m.2, m.3])).collect();
            let [x, up, turned] = along(&marks, beat);
            let (p, dir, tilt) = n.at(*on);
            let p = p + Vec2::from_angle(tilt).rotate(vec2(x * dir, -up));
            let dir = if *flip { -dir } else { dir };
            let rises: Vec<_> = rises.iter().map(|r| (r.0, [r.1])).collect();
            let share = between(&rises, beat, [1.0])[0];
            let there = n.soul.filter(|_| soul).map(|s| s.3);
            s.pic((art, &n.album.ink), p, (turned * dir + tilt, dir, *glow, share), there);
        }
        Thing::Halo { at, to, on, x, up, size, color, strong } => {
            if (*at..*to).contains(&beat) {
                let k = smooth((beat - at) / 0.4) * smooth((to - beat) / 0.4) * strong;
                let (p, dir, _) = n.at(*on);
                s.halo(p + vec2(x * dir, -up), *size, [color.0, color.1, color.2, (255.0 * k) as u8]);
            }
        }
        Thing::Flash { at, long, color, strong } => {
            let k = 1.0 - (beat - at) / long.max(0.01);
            if beat >= *at && k > 0.0 {
                let [x0, y0, x1, y1] = s.view;
                let color = [color.0, color.1, color.2, (76.0 * k * k * strong) as u8];
                // Light over all of it. Laid into the picture itself, something clear is a hole in what lies under it.
                let look = Look { color, ..Default::default() };
                s.glow.rect(s.at.white, x0 - 2.0, y0 - 2.0, x1 - x0 + 6.0, y1 - y0 + 6.0, look);
            }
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
        Thing::Name { at, y, size } => {
            let k = (beat - at) / 0.5;
            if k < 0.0 {
                return;
            }
            let spr = s.at.logo;
            let (w, h) = (f32::from(spr.w) * size, f32::from(spr.h) * size);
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
                s.dark(vec2(x0 - 2.0, y0 - 2.0), x1 - x0 + 6.0, y1 - y0 + 6.0);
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
                s.dark(vec2(x0 - 2.0, y as f32), (c.x - half - x0 + 2.0).max(0.0), 1.0);
                s.dark(vec2(c.x + half, y as f32), (x1 + 4.0 - c.x - half).max(0.0), 1.0);
            }
        }
        Thing::Breath | Thing::Puff { .. } | Thing::Shower { .. } | Thing::Farewell { .. } => {}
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
        Thing::Puff { at, x, y, n: count, color, wide, glow, on } if hits(*at) => {
            let (p, dir, _) = n.at(*on);
            let at = (p + vec2(x * dir, -y)) / 16.0;
            fx.burst(at, [color.0, color.1, color.2], *count, 1.6, *glow, *wide);
        }
        Thing::Shower { at, to, on, x, up, wide, n: count, color, go, fall, lasts, size, glow } => {
            if !(*at..*to).contains(&n.beat) {
                return;
            }
            let (p, dir, _) = n.at(*on);
            let from = (n.beat * count).floor() as i32;
            for i in (was * count).floor() as i32..from {
                let k = |salt: i32| (hash2(i, salt) % 1000) as f32 / 1000.0;
                let shade = 0.82 + 0.3 * k(33);
                let life = lasts * (0.7 + 0.6 * k(34));
                fx.parts.push(Part {
                    pos: (p + vec2((x + (k(31) - 0.5) * wide) * dir, -up - k(32) * 3.0)) / 16.0,
                    vel: vec2(go.0 * dir * (0.8 + 0.4 * k(35)), -go.1 * (0.8 + 0.4 * k(36))),
                    life,
                    max: life,
                    size: if *size > 0.0 { *size } else { 1.0 + (k(37) * 2.0).floor() },
                    color: [color.0, color.1, color.2].map(|c| (f32::from(c) * shade).min(255.0) as u8),
                    glow: *glow,
                    grav: *fall,
                    collide: false,
                });
            }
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
