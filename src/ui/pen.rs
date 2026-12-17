//! Immediate-mode drawing and widgets. Coordinates are logical: the window is about 720 units tall.
use crate::gfx::atlas::{Atlas, Spr};
use crate::gfx::renderer::{Batch, Look};
use crate::sim::db::ItemId;
use glam::{Vec2, vec2};

pub type Rgb = [u8; 3];
pub const INK: Rgb = [244, 234, 214];
pub const DIM: Rgb = [164, 154, 168];
pub const GOLD: Rgb = [255, 208, 120];
pub const GOOD: Rgb = [166, 224, 140];
pub const BAD: Rgb = [240, 112, 100];
pub const TEAL: Rgb = [128, 226, 212];
const PANEL: [u8; 4] = [24, 18, 38, 238];
const EDGE: Rgb = [122, 92, 74];

/// The HUD's small pictures: one shape language for alerts, the right column and prompts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Sun,
    Moon,
    Warn,
    Star,
    Person,
    Info,
    Flag,
    Eye,
    Check,
    Down,
    Note,
    Heart,
    Wave,
}
impl Icon {
    fn rows(self) -> &'static [&'static str] {
        match self {
            Icon::Sun => &[
                "....#....",
                ".#.....#.",
                "...###...",
                "..#####..",
                "#.#####.#",
                "..#####..",
                "...###...",
                ".#.....#.",
                "....#....",
            ],
            Icon::Moon => &[
                "..####...",
                ".###.....",
                "###......",
                "###......",
                "###......",
                "###......",
                "###......",
                ".###.....",
                "..####...",
            ],
            Icon::Warn => &[
                "....#....",
                "...###...",
                "...#.#...",
                "..##.##..",
                ".###.###.",
                ".#######.",
                "####.####",
                "#########",
            ],
            Icon::Star => &[
                "....#....",
                "....#....",
                "...###...",
                "#########",
                ".#######.",
                "..#####..",
                "..##.##..",
                ".##...##.",
                ".#.....#.",
            ],
            Icon::Person => &[
                "...###...",
                "...###...",
                "...###...",
                ".........",
                "..#####..",
                ".#######.",
                ".#######.",
                ".#######.",
                ".##...##.",
            ],
            Icon::Info => &[
                "...##....",
                "...##....",
                ".........",
                "..###....",
                "...##....",
                "...##....",
                "...##....",
                "..####...",
            ],
            Icon::Flag => &[
                ".#.......",
                ".######..",
                ".########",
                ".######..",
                ".#.......",
                ".#.......",
                ".#.......",
                ".#.......",
                "###......",
            ],
            Icon::Eye => {
                &["..#####..", ".##...##.", "##..#..##", "#..###..#", "##..#..##", ".##...##.", "..#####.."]
            }
            Icon::Check => {
                &["........#", ".......##", "......##.", "#....##..", "##..##...", ".####....", "..##....."]
            }
            Icon::Down => &[
                "...###...",
                "...###...",
                "...###...",
                "#########",
                ".#######.",
                "..#####..",
                "...###...",
                "....#....",
            ],
            Icon::Note => &[
                "....####.",
                "....#####",
                "....#..##",
                "....#....",
                "....#....",
                ".####....",
                "#####....",
                "#####....",
                ".###.....",
            ],
            Icon::Heart => &[
                ".##...##.",
                "####.####",
                "#########",
                "#########",
                ".#######.",
                "..#####..",
                "...###...",
                "....#....",
            ],
            Icon::Wave => &[
                ".........",
                "..##.....",
                ".#..#...#",
                "#....###.",
                ".........",
                "..##.....",
                ".#..#...#",
                "#....###.",
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn has(&self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.x + self.w && p.y < self.y + self.h
    }
    pub fn inset(self, d: f32) -> Rect {
        rect(self.x + d, self.y + d, self.w - d * 2.0, self.h - d * 2.0)
    }
    pub fn center(&self) -> Vec2 {
        vec2(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }
}

/// Pointer state for one frame, in logical units.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pointer {
    pub at: Vec2,
    pub click: bool,
    pub rclick: bool,
    pub down: bool,
    pub wheel: f32,
    pub shift: bool,
}

pub struct Pen<'a> {
    pub at: &'a Atlas,
    pub out: &'a mut Batch,
    /// Output pixels per logical unit.
    pub s: f32,
    pub w: f32,
    pub h: f32,
    pub p: Pointer,
    pub time: f32,
    /// Drawn last, at the pointer.
    pub tip: Vec<(String, Rgb)>,
    /// The pointer is over something that should swallow world clicks.
    pub over: bool,
    /// A widget was pressed this frame: `Some(true)` for opening or confirming sounds.
    pub clicked: Option<bool>,
}

impl<'a> Pen<'a> {
    pub fn new(at: &'a Atlas, out: &'a mut Batch, win: Vec2, scale: f32, p: Pointer, time: f32) -> Self {
        let s = scale;
        Pen { at, out, s, w: win.x / s, h: win.y / s, p, time, tip: vec![], over: false, clicked: None }
    }
    pub fn scale_for(win: Vec2) -> f32 {
        ((win.y / 720.0).min(win.x / 1180.0) * 2.0).floor().max(2.0) * 0.5
    }

    pub fn fill(&mut self, r: Rect, c: [u8; 4]) {
        let s = self.s;
        let (x, y) = ((r.x * s).round(), (r.y * s).round());
        let (w, h) = (((r.x + r.w) * s).round() - x, ((r.y + r.h) * s).round() - y);
        self.out.rect(self.at.white, x, y, w, h, Look { color: c, ..Default::default() });
    }
    pub fn solid(&mut self, r: Rect, c: Rgb) {
        self.fill(r, [c[0], c[1], c[2], 255]);
    }
    pub fn border(&mut self, r: Rect, t: f32, c: [u8; 4]) {
        self.fill(rect(r.x, r.y, r.w, t), c);
        self.fill(rect(r.x, r.y + r.h - t, r.w, t), c);
        self.fill(rect(r.x, r.y + t, t, r.h - t * 2.0), c);
        self.fill(rect(r.x + r.w - t, r.y + t, t, r.h - t * 2.0), c);
    }
    /// Framed window with notched corners.
    pub fn panel(&mut self, r: Rect) {
        self.over |= r.has(self.p.at);
        self.fill(rect(r.x + 3.0, r.y, r.w - 6.0, r.h), PANEL);
        self.fill(rect(r.x, r.y + 3.0, 3.0, r.h - 6.0), PANEL);
        self.fill(rect(r.x + r.w - 3.0, r.y + 3.0, 3.0, r.h - 6.0), PANEL);
        let e = [EDGE[0], EDGE[1], EDGE[2], 255];
        self.fill(rect(r.x + 3.0, r.y, r.w - 6.0, 2.0), e);
        self.fill(rect(r.x + 3.0, r.y + r.h - 2.0, r.w - 6.0, 2.0), e);
        self.fill(rect(r.x, r.y + 3.0, 2.0, r.h - 6.0), e);
        self.fill(rect(r.x + r.w - 2.0, r.y + 3.0, 2.0, r.h - 6.0), e);
        let g = [GOLD[0], GOLD[1], GOLD[2], 255];
        for (x, y) in
            [(r.x, r.y), (r.x + r.w - 4.0, r.y), (r.x, r.y + r.h - 4.0), (r.x + r.w - 4.0, r.y + r.h - 4.0)]
        {
            self.fill(rect(x, y, 4.0, 4.0), g);
        }
    }
    pub fn sprite(&mut self, s: Spr, r: Rect, l: Look) {
        let k = self.s;
        self.out.rect(s, (r.x * k).round(), (r.y * k).round(), (r.w * k).round(), (r.h * k).round(), l);
    }

    /// Picks the sharpest baked size and how far to stretch it.
    fn font(&self, pt: f32) -> (usize, f32) {
        let px = pt * self.s;
        let mut best = (0, px / self.at.fonts[0].size);
        for (i, f) in self.at.fonts.iter().enumerate() {
            let k = px / f.size;
            let whole = (k - k.round()).abs() < 0.01 && k > 0.9;
            let best_whole = (best.1 - best.1.round()).abs() < 0.01 && best.1 > 0.9;
            if whole && (!best_whole || k < best.1) || !best_whole && (k - 1.0).abs() < (best.1 - 1.0).abs() {
                best = (i, k);
            }
        }
        best
    }
    pub fn width(&self, t: &str, pt: f32) -> f32 {
        let (i, k) = self.font(pt);
        let f = &self.at.fonts[i];
        t.chars().filter_map(|c| f.glyphs.get(&c).or(f.glyphs.get(&'?'))).map(|g| g.adv).sum::<f32>() * k
            / self.s
    }
    /// Draws text with its top-left corner at the given point and returns its width.
    pub fn text(&mut self, x: f32, y: f32, pt: f32, t: &str, c: Rgb) -> f32 {
        self.text_a(x, y, pt, t, [c[0], c[1], c[2], 255])
    }
    pub fn text_a(&mut self, x: f32, y: f32, pt: f32, t: &str, c: [u8; 4]) -> f32 {
        let at = self.at;
        let (i, k) = self.font(pt);
        let f = &at.fonts[i];
        let (x0, y0) = ((x * self.s).round(), (y * self.s + f.ascent * k).round());
        let off = (pt * self.s / 10.0).round().max(1.0) * 0.5;
        let shade = [12, 8, 20, (u16::from(c[3]) * 3 / 4) as u8];
        let mut w = 0.0;
        for pass in 0..2 {
            let mut cx = x0;
            for ch in t.chars() {
                let Some(g) = f.glyphs.get(&ch).or(f.glyphs.get(&'?')) else { continue };
                let (o, col) = if pass == 0 { (off.ceil(), shade) } else { (0.0, c) };
                if ch != ' ' {
                    let l = Look { color: col, ..Default::default() };
                    let (gw, gh) = (f32::from(g.spr.w) * k, f32::from(g.spr.h) * k);
                    self.out.rect(g.spr, cx + g.ox * k + o, y0 + g.oy * k + o, gw, gh, l);
                }
                cx += g.adv * k;
            }
            w = (cx - x0) / self.s;
        }
        w
    }
    pub fn centered(&mut self, x: f32, y: f32, pt: f32, t: &str, c: [u8; 4]) {
        let w = self.width(t, pt);
        self.text_a(x - w * 0.5, y, pt, t, c);
    }
    pub fn right(&mut self, x: f32, y: f32, pt: f32, t: &str, c: Rgb) {
        let w = self.width(t, pt);
        self.text(x - w, y, pt, t, c);
    }
    pub fn wrap(&self, t: &str, w: f32, pt: f32) -> Vec<String> {
        let mut out = vec![];
        for para in t.split('\n') {
            let mut line = String::new();
            for word in para.split(' ') {
                let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if self.width(&next, pt) > w && !line.is_empty() {
                    out.push(std::mem::replace(&mut line, word.to_string()));
                } else {
                    line = next;
                }
            }
            out.push(line);
        }
        out
    }
    /// Wrapped text; returns the y below it.
    pub fn para(&mut self, x: f32, mut y: f32, w: f32, t: &str, c: Rgb) -> f32 {
        for l in self.wrap(t, w, 20.0) {
            self.text(x, y, 20.0, &l, c);
            y += 20.0;
        }
        y
    }
    /// Shortens text to fit a width.
    pub fn clip(&self, t: &str, w: f32) -> String {
        if self.width(t, 20.0) <= w {
            return t.to_string();
        }
        let mut s = t.to_string();
        while !s.is_empty() && self.width(&s, 20.0) > w - 10.0 {
            s.pop();
        }
        format!("{}…", s.trim_end())
    }

    pub fn hover(&mut self, r: Rect) -> bool {
        r.has(self.p.at)
    }
    /// A clickable row or tile. Returns (hovered, clicked).
    pub fn hit(&mut self, r: Rect) -> (bool, bool) {
        let h = self.hover(r);
        self.over |= h;
        if h && self.p.click {
            self.clicked = Some(true);
        }
        (h, h && self.p.click)
    }
    pub fn button(&mut self, r: Rect, label: &str, on: bool) -> bool {
        let (h, c) = self.hit(r);
        if c && !on {
            // Disabled: swallow the click without the confirming sound.
            self.clicked = None;
        }
        let base: [u8; 4] = match (on, h) {
            (false, _) => [40, 34, 52, 255],
            (true, false) => [84, 58, 62, 255],
            (true, true) => [124, 84, 66, 255],
        };
        self.fill(r, base);
        let e = if on && h { GOLD } else { [146, 110, 84] };
        self.border(r, 2.0, [e[0], e[1], e[2], if on { 255 } else { 90 }]);
        let col = if on { INK } else { DIM };
        self.centered(r.x + r.w * 0.5, r.y + r.h * 0.5 - 11.0, 20.0, label, [col[0], col[1], col[2], 255]);
        c && on
    }
    /// Horizontal slider over 0..=1. Returns true while dragged.
    pub fn slider(&mut self, r: Rect, label: &str, v: &mut f32) -> bool {
        self.text(r.x, r.y, 20.0, label, INK);
        let bar = rect(r.x + r.w * 0.5, r.y + 6.0, r.w * 0.5, 10.0);
        self.fill(bar, [52, 42, 66, 255]);
        self.solid(rect(bar.x, bar.y, bar.w * *v, bar.h), GOLD);
        let k = bar.x + bar.w * *v;
        self.solid(rect(k - 4.0, bar.y - 4.0, 8.0, 18.0), INK);
        let grab = rect(bar.x - 8.0, r.y - 2.0, bar.w + 16.0, 26.0);
        self.over |= self.hover(grab);
        if self.p.down && grab.has(self.p.at) {
            *v = ((self.p.at.x - bar.x) / bar.w).clamp(0.0, 1.0);
            return true;
        }
        false
    }
    pub fn toggle(&mut self, r: Rect, label: &str, v: &mut bool) -> bool {
        self.text(r.x, r.y, 20.0, label, INK);
        let b = rect(r.x + r.w - 70.0, r.y - 3.0, 70.0, 26.0);
        if self.button(b, if *v { "On" } else { "Off" }, true) {
            *v = !*v;
            return true;
        }
        false
    }
    pub fn bar(&mut self, r: Rect, k: f32, c: Rgb) {
        self.fill(r, [20, 14, 30, 220]);
        let i = r.inset(2.0);
        self.solid(rect(i.x, i.y, i.w * k.clamp(0.0, 1.0), i.h), c);
        let hi = c.map(|v| v.saturating_add(40));
        self.solid(rect(i.x, i.y, i.w * k.clamp(0.0, 1.0), 2.0), hi);
        self.border(r, 2.0, [60, 46, 70, 255]);
    }
    /// Item slot with icon and count.
    pub fn slot(&mut self, r: Rect, item: Option<(ItemId, u32)>, selected: bool, faded: bool) -> bool {
        let h = self.hover(r);
        self.over |= h;
        self.fill(r, if h { [66, 52, 82, 235] } else { [34, 27, 50, 225] });
        let e = if selected { GOLD } else { [86, 70, 92] };
        self.border(r, 2.0, [e[0], e[1], e[2], 255]);
        if let Some((id, n)) = item {
            let k = (r.w - 8.0).min(32.0);
            let ic = rect(r.x + (r.w - k) * 0.5, r.y + (r.h - k) * 0.5, k, k);
            let a = if faded { 80 } else { 255 };
            self.sprite(
                self.at.items[id as usize],
                ic,
                Look { color: [255, 255, 255, a], ..Default::default() },
            );
            if n > 1 {
                let t = if n > 9999 { format!("{}k", n / 1000) } else { n.to_string() };
                self.right(r.x + r.w - 3.0, r.y + r.h - 20.0, 20.0, &t, INK);
            }
        }
        h
    }
    /// A one-line text box. Clicking it focuses it; clicking anywhere else lets go.
    /// Typing is fed in by the client, which owns the keyboard.
    pub fn field(&mut self, r: Rect, text: &str, hint: &str, focus: &mut bool) {
        let (h, c) = self.hit(r);
        if self.p.click {
            *focus = c;
        }
        let bg = if *focus {
            [20, 14, 32, 255]
        } else if h {
            [30, 23, 44, 255]
        } else {
            [14, 10, 24, 255]
        };
        self.fill(r, bg);
        let e = if *focus {
            [GOLD[0], GOLD[1], GOLD[2], 255]
        } else if h {
            [196, 150, 110, 255]
        } else {
            [146, 110, 84, 255]
        };
        self.border(r, 2.0, e);
        let ty = r.y + (r.h - 22.0) * 0.5;
        let room = r.w - 24.0;
        // Long text scrolls so the end, where the caret is, stays in view.
        let mut shown = text.to_string();
        while self.width(&shown, 20.0) > room && !shown.is_empty() {
            shown.remove(0);
        }
        let w = if text.is_empty() {
            if !*focus || (self.time * 2.0).fract() >= 0.5 {
                self.text(r.x + 12.0, ty, 20.0, hint, DIM);
            }
            0.0
        } else {
            self.text(r.x + 12.0, ty, 20.0, &shown, INK)
        };
        if *focus && (self.time * 2.0).fract() < 0.5 {
            self.solid(rect(r.x + 13.0 + w, ty + 1.0, 2.0, 20.0), GOLD);
        }
    }
    /// A small tick or cross.
    pub fn check(&mut self, x: f32, y: f32, ok: bool) {
        if ok {
            for (dx, dy) in
                [(0.0, 7.0), (2.0, 9.0), (4.0, 11.0), (6.0, 9.0), (8.0, 7.0), (10.0, 5.0), (12.0, 3.0)]
            {
                self.solid(rect(x + dx, y + dy, 3.0, 3.0), GOOD);
            }
        } else {
            for i in 0..6 {
                let d = i as f32 * 2.0;
                self.solid(rect(x + 1.0 + d, y + 2.0 + d, 3.0, 3.0), BAD);
                self.solid(rect(x + 11.0 - d, y + 2.0 + d, 3.0, 3.0), BAD);
            }
        }
    }
    /// A flat tab or filter chip. Returns true when clicked.
    pub fn chip(&mut self, r: Rect, label: &str, on: bool) -> bool {
        let (h, c) = self.hit(r);
        let bg = if on {
            [112, 76, 62, 250]
        } else if h {
            [66, 52, 82, 250]
        } else {
            [30, 24, 44, 240]
        };
        self.fill(r, bg);
        self.border(r, 2.0, if on { [255, 208, 120, 255] } else { [86, 70, 92, 255] });
        let col = if on { [255, 236, 200, 255] } else { [190, 178, 190, 255] };
        self.centered(r.x + r.w * 0.5, r.y + (r.h - 22.0) * 0.5, 20.0, label, col);
        c
    }
    /// A small pixel icon, `size` units square, drawn from a 9 x 9 pattern.
    pub fn icon(&mut self, i: Icon, x: f32, y: f32, size: f32, c: [u8; 4]) {
        let rows = i.rows();
        let k = size / 9.0;
        // Patterns shorter than nine rows sit in the middle.
        let top = y + (9 - rows.len()) as f32 * k * 0.5;
        for (j, row) in rows.iter().enumerate() {
            let mut run: Option<usize> = None;
            let b = row.as_bytes();
            for i in 0..=b.len() {
                let on = i < b.len() && b[i] == b'#';
                match (on, run) {
                    (true, None) => run = Some(i),
                    (false, Some(s)) => {
                        self.fill(rect(x + s as f32 * k, top + j as f32 * k, (i - s) as f32 * k, k), c);
                        run = None;
                    }
                    _ => {}
                }
            }
        }
    }
    /// A keyboard key as a raised cap with its label. Returns the width.
    pub fn keycap(&mut self, x: f32, y: f32, label: &str, a: u8) -> f32 {
        let w = (self.width(label, 20.0) + 12.0).max(24.0);
        let face = [240, 228, 206, a];
        self.fill(rect(x + 1.0, y + 22.0, w - 2.0, 4.0), [120, 96, 84, a]);
        self.fill(rect(x + 1.0, y, w - 2.0, 22.0), face);
        self.fill(rect(x, y + 1.0, w, 20.0), face);
        self.fill(rect(x + 2.0, y + 18.0, w - 4.0, 2.0), [214, 198, 176, a]);
        let tw = self.width(label, 20.0);
        self.text_a(x + (w - tw) * 0.5, y - 1.0, 20.0, label, [44, 30, 40, a]);
        w
    }
    /// A mouse with the left or right button lit. Returns the width.
    pub fn mouse(&mut self, x: f32, y: f32, right: bool, a: u8) -> f32 {
        let body = [240, 228, 206, a];
        let lit = [255, 196, 96, a];
        self.fill(rect(x + 2.0, y, 14.0, 26.0), body);
        self.fill(rect(x, y + 2.0, 18.0, 22.0), body);
        let (bx, bw) = if right { (x + 10.0, 8.0) } else { (x, 8.0) };
        self.fill(rect(bx + if right { 0.0 } else { 2.0 }, y, bw - 2.0, 11.0), lit);
        self.fill(rect(bx, y + 2.0, bw, 9.0), lit);
        self.fill(rect(x + 8.0, y, 2.0, 11.0), [120, 96, 84, a]);
        self.fill(rect(x, y + 11.0, 18.0, 2.0), [120, 96, 84, a]);
        18.0
    }
    /// A dark strip that fades out towards its right end, for text laid over the world.
    pub fn band(&mut self, r: Rect, a: u8) {
        self.band_to(r, a, true);
    }
    /// The same strip fading out towards its left end, for things that hang off the right edge.
    pub fn band_left(&mut self, r: Rect, a: u8) {
        self.band_to(r, a, false);
    }
    fn band_to(&mut self, r: Rect, a: u8, right: bool) {
        const STEPS: usize = 12;
        let fade = 36.0f32.min(r.w * 0.4);
        let solid = r.w - fade;
        self.fill(rect(if right { r.x } else { r.x + fade }, r.y, solid, r.h), [14, 10, 24, a]);
        let step = fade / STEPS as f32;
        for i in 0..STEPS {
            let k = 1.0 - (i as f32 + 0.5) / STEPS as f32;
            let x = if right { r.x + solid + i as f32 * step } else { r.x + fade - (i + 1) as f32 * step };
            self.fill(rect(x, r.y, step, r.h), [14, 10, 24, (f32::from(a) * k * k) as u8]);
        }
    }
    pub fn tip(&mut self, t: impl Into<String>, c: Rgb) {
        self.tip.push((t.into(), c));
    }
    /// Scroll offset for a list: call with the view and content height.
    pub fn scroll(&mut self, view: Rect, content: f32, at: &mut f32) {
        if self.hover(view) {
            *at -= self.p.wheel * 44.0;
        }
        let max = (content - view.h).max(0.0);
        *at = at.clamp(0.0, max);
        if max > 0.0 {
            let k = view.h / content;
            let y = view.y + view.h * (*at / content);
            self.fill(rect(view.x + view.w - 4.0, view.y, 4.0, view.h), [50, 40, 64, 255]);
            self.fill(rect(view.x + view.w - 4.0, y, 4.0, view.h * k), [150, 118, 96, 255]);
        }
    }
    /// Draws the queued tooltip. Call last.
    pub fn finish(&mut self) {
        let tip = std::mem::take(&mut self.tip);
        if tip.is_empty() {
            return;
        }
        let mut lines = vec![];
        for (t, c) in tip {
            lines.extend(self.wrap(&t, 300.0, 20.0).into_iter().map(|l| (l, c)));
        }
        let w = lines.iter().map(|(l, _)| self.width(l, 20.0)).fold(0.0, f32::max) + 20.0;
        let h = lines.len() as f32 * 20.0 + 14.0;
        let x = (self.p.at.x + 16.0).min(self.w - w - 4.0);
        let y = (self.p.at.y + 16.0).min(self.h - h - 4.0);
        self.panel(rect(x, y, w, h));
        for (i, (l, c)) in lines.iter().enumerate() {
            self.text(x + 10.0, y + 7.0 + i as f32 * 20.0, 20.0, l, *c);
        }
    }
}
