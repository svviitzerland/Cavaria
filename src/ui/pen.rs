//! Immediate-mode drawing and widgets. Coordinates are logical: the window is about 720 units tall.
use crate::gfx::atlas::{Atlas, Spr};
use crate::gfx::renderer::{Batch, Look};
use crate::sim::db::ItemId;
use glam::{Vec2, vec2};

use super::lang::Lang;
use super::theme as th;
use super::theme::a;
pub use super::theme::{BAD, DIM, FAINT, GOLD, GOOD, INK, Rgb, TEAL, WARN};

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
    Lantern,
    Flake,
    Heat,
    Bud,
    Leaf,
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
            Icon::Flake => &[
                "....#....",
                ".#..#..#.",
                "..#.#.#..",
                "...###...",
                "#########",
                "...###...",
                "..#.#.#..",
                ".#..#..#.",
                "....#....",
            ],
            Icon::Bud => &[
                "...##....",
                "..####.#.",
                ".##..####",
                ".##..##.#",
                "#.####...",
                "####.#...",
                "..##.#...",
                ".....#...",
                "....##...",
            ],
            Icon::Leaf => &[
                "......###",
                "...####.#",
                "..####.##",
                ".####.##.",
                ".###.###.",
                ".##.####.",
                ".#.####..",
                ".#.......",
                "#........",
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
            Icon::Heat => &[
                "...###...",
                "...#.#...",
                "...#.#...",
                "...###...",
                "...###...",
                "..#####..",
                "..#####..",
                "..#####..",
                "...###...",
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
            Icon::Lantern => &[
                "...###...",
                "...#.#...",
                "..#####..",
                ".##...##.",
                ".#.###.#.",
                ".#.###.#.",
                ".##...##.",
                "..#####..",
                "...###...",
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
    /// When text was last typed: the caret holds still while typing.
    pub typed: f32,
    /// What the colony has tempered, and how far, for the marks on slots.
    pub keen: Vec<(ItemId, u32)>,
    /// What every text is drawn in.
    pub lang: Lang,
}

impl<'a> Pen<'a> {
    pub fn new(at: &'a Atlas, out: &'a mut Batch, win: Vec2, scale: f32, p: Pointer, time: f32) -> Self {
        let s = scale;
        Pen {
            at,
            out,
            s,
            w: win.x / s,
            h: win.y / s,
            p,
            time,
            tip: vec![],
            over: false,
            clicked: None,
            typed: -9.0,
            keen: vec![],
            lang: Lang::ENGLISH,
        }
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
    /// A panel: a walnut board in a bronze rim, lit along its top edge.
    pub fn panel(&mut self, r: Rect) {
        self.over |= r.has(self.p.at);
        self.fill(rect(r.x + 4.0, r.y + 6.0, r.w, r.h), [0, 0, 0, 90]);
        self.solid(r, th::OUTLINE);
        let rim = r.inset(2.0);
        self.solid(rim, th::RIM);
        self.solid(rect(rim.x, rim.y, rim.w, 2.0), th::RIM_HI);
        let body = r.inset(4.0);
        self.gradient(body, a([42, 32, 25], 252), a(th::PANEL, 252));
        // Small gold studs at the corners, the one flourish.
        for (x, y) in
            [(r.x, r.y), (r.x + r.w - 6.0, r.y), (r.x, r.y + r.h - 6.0), (r.x + r.w - 6.0, r.y + r.h - 6.0)]
        {
            self.solid(rect(x, y, 6.0, 6.0), th::OUTLINE);
            self.solid(rect(x + 1.0, y + 1.0, 4.0, 4.0), GOLD);
        }
    }
    /// A panel's title, top left, with a thin rule under the header row. Returns the y below it.
    pub fn title(&mut self, f: Rect, t: &str) -> f32 {
        self.text(f.x + 22.0, f.y + 14.0, 30.0, t, GOLD);
        self.divider(f.x + 16.0, f.y + 58.0, f.w - 32.0);
        f.y + 70.0
    }
    /// A thin horizontal rule.
    pub fn divider(&mut self, x: f32, y: f32, w: f32) {
        self.solid(rect(x, y, w, 2.0), th::OUTLINE);
        self.fill(rect(x, y + 2.0, w, 1.0), a(th::LINE, 160));
    }
    /// A lifted area inside a panel, such as a detail pane.
    pub fn card(&mut self, r: Rect) {
        self.solid(r, th::CARD);
        self.solid(rect(r.x, r.y, r.w, 2.0), [58, 46, 36]);
        self.border(r, 1.0, a(th::OUTLINE, 200));
    }
    /// A list row. Returns (hovered, clicked).
    pub fn row(&mut self, r: Rect, sel: bool) -> (bool, bool) {
        let (h, c) = self.hit(r);
        self.row_bg(r, sel, h);
        (h, c)
    }
    /// The background of a list row, for rows that handle their own clicks.
    pub fn row_bg(&mut self, r: Rect, sel: bool, h: bool) {
        let bg = if sel {
            th::ROW_SEL
        } else if h {
            th::ROW_HOT
        } else {
            th::ROW
        };
        self.solid(r, bg);
        if sel {
            self.solid(rect(r.x, r.y, 3.0, r.h), GOLD);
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
    /// Draws what people wrote or are called: that is never translated.
    pub fn as_is<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let lang = std::mem::take(&mut self.lang);
        let out = f(self);
        self.lang = lang;
        out
    }
    pub fn width(&self, t: &str, pt: f32) -> f32 {
        let t = self.lang.tr(t);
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
        let t = self.lang.tr(t);
        let at = self.at;
        let (i, k) = self.font(pt);
        let f = &at.fonts[i];
        let (x0, y0) = ((x * self.s).round(), (y * self.s + f.ascent * k).round());
        let off = (pt * self.s / 10.0).round().max(1.0) * 0.5;
        let shade = a(th::OUTLINE, (u16::from(c[3]) * 3 / 4) as u8);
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
    /// The size at which a label fits a width. Other languages have longer words.
    pub fn fit(&self, t: &str, pt: f32, w: f32) -> f32 {
        let wide = self.width(t, pt);
        if wide <= w { pt } else { (pt * w / wide).floor().max(12.0) }
    }
    /// In the middle and no wider than `w`, on the line that a text of size 20 stands on.
    pub fn centered_in(&mut self, x: f32, y: f32, w: f32, t: &str, c: [u8; 4]) {
        let pt = self.fit(t, 20.0, w);
        self.centered(x, y + (20.0 - pt) * 0.5, pt, t, c);
    }
    /// From the left and no wider than `w`.
    pub fn text_in(&mut self, x: f32, y: f32, w: f32, t: &str, c: Rgb) {
        let pt = self.fit(t, 20.0, w);
        self.text(x, y + (20.0 - pt) * 0.5, pt, t, c);
    }
    pub fn right(&mut self, x: f32, y: f32, pt: f32, t: &str, c: Rgb) {
        let w = self.width(t, pt);
        self.text(x - w, y, pt, t, c);
    }
    pub fn wrap(&self, t: &str, w: f32, pt: f32) -> Vec<String> {
        let t = self.lang.tr(t);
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
            self.as_is(|p| p.text(x, y, 20.0, &l, c));
            y += 20.0;
        }
        y
    }
    /// Shortens text to fit a width.
    pub fn clip(&self, t: &str, w: f32) -> String {
        let t = self.lang.tr(t);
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
        let face = match (on, h) {
            (false, _) => [42, 33, 27],
            (true, false) => th::FACE,
            (true, true) => th::FACE_HOT,
        };
        self.raised(r, face, if on && h { Some(GOLD) } else { None });
        let col = if on { INK } else { FAINT };
        self.centered_in(r.x + r.w * 0.5, r.y + r.h * 0.5 - 11.0, r.w - 10.0, label, a(col, 255));
        c && on
    }
    /// The main action of a panel: a gold button with dark letters.
    pub fn primary(&mut self, r: Rect, label: &str, on: bool) -> bool {
        if !on {
            return self.button(r, label, false);
        }
        let (h, c) = self.hit(r);
        let face = if h { [236, 180, 92] } else { th::FACE_GOLD };
        self.raised(r, face, None);
        let pt = self.fit(label, if r.h >= 44.0 { 30.0 } else { 20.0 }, r.w - 12.0);
        let w = self.width(label, pt);
        self.text_plain(r.x + (r.w - w) * 0.5, r.y + (r.h - pt * 1.1) * 0.5, pt, label, a(th::ON_GOLD, 255));
        c
    }
    /// A raised face: dark outline, a lit top edge and a shaded lip.
    pub fn raised(&mut self, r: Rect, face: Rgb, edge: Option<Rgb>) {
        self.solid(r, edge.unwrap_or(th::OUTLINE));
        let f = r.inset(2.0);
        self.solid(f, face);
        self.solid(rect(f.x, f.y, f.w, 2.0), face.map(|v| v.saturating_add(26)));
        self.fill(rect(f.x, f.y + f.h - 3.0, f.w, 3.0), [0, 0, 0, 70]);
    }
    /// Horizontal slider over 0..=1. Returns true while dragged.
    pub fn slider(&mut self, r: Rect, label: &str, v: &mut f32) -> bool {
        let grab = rect(r.x + r.w * 0.5 - 8.0, r.y - 2.0, r.w * 0.5 + 16.0, 26.0);
        let h = self.hover(grab);
        self.over |= h;
        self.text(r.x, r.y, 20.0, label, if h { GOLD } else { INK });
        let bar = rect(r.x + r.w * 0.5, r.y + 7.0, r.w * 0.5 - 56.0, 10.0);
        self.solid(bar, th::OUTLINE);
        let well = bar.inset(2.0);
        self.solid(well, th::WELL);
        self.solid(rect(well.x, well.y, well.w * *v, well.h), [232, 152, 72]);
        self.solid(rect(well.x, well.y, well.w * *v, 2.0), [255, 214, 140]);
        let k = (bar.x + bar.w * *v).round();
        self.solid(rect(k - 6.0, bar.y - 5.0, 12.0, 20.0), th::OUTLINE);
        self.solid(rect(k - 4.0, bar.y - 3.0, 8.0, 16.0), if h { [255, 236, 180] } else { INK });
        self.right(r.x + r.w, r.y, 20.0, &format!("{}%", (*v * 100.0).round()), DIM);
        if self.p.down && h {
            *v = ((self.p.at.x - bar.x) / bar.w).clamp(0.0, 1.0);
            return true;
        }
        false
    }
    pub fn toggle(&mut self, r: Rect, label: &str, v: &mut bool) -> bool {
        let b = rect(r.x + r.w - 76.0, r.y - 4.0, 76.0, 28.0);
        let (h, c) = self.hit(rect(r.x, r.y - 4.0, r.w, 28.0));
        self.text(r.x, r.y, 20.0, label, if h { GOLD } else { INK });
        // A pixel switch: the knob sits left when off, right and lit when on.
        self.solid(b, th::OUTLINE);
        self.solid(b.inset(2.0), if *v { [120, 150, 76] } else { th::WELL });
        let kx = if *v { b.x + b.w - 34.0 } else { b.x + 4.0 };
        self.solid(rect(kx, b.y + 4.0, 30.0, b.h - 8.0), if h { [255, 236, 180] } else { INK });
        let t = if *v { "On" } else { "Off" };
        let tx = if *v { b.x + 8.0 } else { b.x + b.w - 34.0 };
        self.text(tx, b.y + 3.0, 20.0, t, if *v { INK } else { DIM });
        if c {
            *v = !*v;
        }
        c
    }
    pub fn bar(&mut self, r: Rect, k: f32, c: Rgb) {
        self.solid(r, th::OUTLINE);
        let i = r.inset(2.0);
        self.solid(i, th::WELL);
        self.solid(rect(i.x, i.y, i.w * k.clamp(0.0, 1.0), i.h), c);
        let hi = c.map(|v| v.saturating_add(40));
        self.solid(rect(i.x, i.y, i.w * k.clamp(0.0, 1.0), 2.0), hi);
    }
    /// Item slot with icon and count.
    pub fn slot(&mut self, r: Rect, item: Option<(ItemId, u32)>, selected: bool, faded: bool) -> bool {
        let h = self.hover(r);
        self.over |= h;
        self.fill(r, if h { a(th::ROW_HOT, 240) } else { a([28, 21, 17], 235) });
        self.fill(rect(r.x, r.y, r.w, 3.0), [0, 0, 0, 60]);
        let e = if selected { GOLD } else { th::LINE };
        self.border(r, 2.0, a(e, 255));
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
            if let Some((_, t)) = self.keen.iter().find(|k| k.0 == id) {
                self.text(r.x + 3.0, r.y - 3.0, 20.0, &format!("+{t}"), TEAL);
            }
        }
        h
    }
    /// A one-line text box. Clicking it focuses it; clicking anywhere else lets go.
    /// Typing is fed in by the client, which owns the keyboard.
    pub fn field(&mut self, r: Rect, text: &str, hint: &str, focus: &mut bool) {
        self.field_pt(r, text, hint, focus, 20.0);
    }
    /// The hint never blinks: only the caret does, once a second, and it holds still while typing.
    pub fn field_pt(&mut self, r: Rect, text: &str, hint: &str, focus: &mut bool, pt: f32) {
        let (h, c) = self.hit(r);
        if self.p.click {
            *focus = c;
        }
        self.solid(r, th::OUTLINE);
        let well = r.inset(2.0);
        let bg = if *focus || h { [40, 31, 25] } else { [28, 21, 17] };
        self.solid(well, bg);
        self.solid(rect(well.x, well.y, well.w, 3.0), th::WELL);
        let e = if *focus {
            [GOLD[0], GOLD[1], GOLD[2], 255]
        } else if h {
            [196, 150, 110, 255]
        } else {
            [110, 80, 64, 255]
        };
        self.border(r, 2.0, e);
        let line = pt * 1.1;
        let ty = r.y + (r.h - line) * 0.5;
        let pad = (r.h - line).clamp(8.0, 14.0);
        let room = r.w - pad * 2.0 - 4.0;
        // Long text scrolls so the end, where the caret is, stays in view.
        let mut shown = text.to_string();
        self.as_is(|p| {
            while p.width(&shown, pt) > room && !shown.is_empty() {
                shown.remove(0);
            }
        });
        let w = if text.is_empty() {
            self.text(r.x + pad + 4.0, ty, pt, hint, FAINT);
            0.0
        } else {
            self.as_is(|p| p.text(r.x + pad, ty, pt, &shown, INK))
        };
        if *focus && (self.time - self.typed).rem_euclid(1.0) < 0.6 {
            self.solid(rect(r.x + pad + 1.0 + w, ty + line * 0.08, 2.0, line * 0.9), GOLD);
        }
    }

    /// Bands from one colour to another, top to bottom.
    pub fn gradient(&mut self, r: Rect, top: [u8; 4], bottom: [u8; 4]) {
        let n = (r.h / 4.0).ceil().clamp(1.0, 48.0) as usize;
        for i in 0..n {
            let k = i as f32 / (n - 1).max(1) as f32;
            let c = std::array::from_fn(|j| {
                (f32::from(top[j]) + (f32::from(bottom[j]) - f32::from(top[j])) * k) as u8
            });
            let y0 = r.y + r.h * i as f32 / n as f32;
            let y1 = r.y + r.h * (i + 1) as f32 / n as f32;
            self.fill(rect(r.x, y0, r.w, y1 - y0), c);
        }
    }
    /// The frame for menus: a dark outline, a bronze rim lit from above,
    /// gold rivets and dark walnut inside.
    pub fn frame(&mut self, r: Rect) {
        self.over |= r.has(self.p.at);
        self.fill(rect(r.x + 6.0, r.y + 8.0, r.w, r.h), [0, 0, 0, 120]);
        self.solid(r, th::OUTLINE);
        let rim = r.inset(2.0);
        self.solid(rim, [124, 86, 60]);
        self.solid(rect(rim.x, rim.y, rim.w, 2.0), [204, 150, 96]);
        self.solid(rect(rim.x, rim.y + rim.h - 3.0, rim.w, 3.0), [76, 50, 40]);
        let inner = r.inset(7.0);
        self.solid(inner, th::OUTLINE);
        self.gradient(inner.inset(2.0), a([48, 37, 29], 250), a([30, 23, 18], 250));
        for (x, y) in [
            (r.x, r.y),
            (r.x + r.w - 10.0, r.y),
            (r.x, r.y + r.h - 10.0),
            (r.x + r.w - 10.0, r.y + r.h - 10.0),
        ] {
            self.solid(rect(x, y, 10.0, 10.0), th::OUTLINE);
            self.solid(rect(x + 2.0, y + 2.0, 6.0, 6.0), [236, 176, 92]);
            self.solid(rect(x + 2.0, y + 2.0, 6.0, 2.0), [255, 226, 160]);
        }
    }
    /// A chunky menu button. `hot` is the keyboard or pointer selection; returns (hovered, clicked).
    pub fn plate(&mut self, r: Rect, label: &str, pt: f32, hot: bool, on: bool) -> (bool, bool) {
        let (h, c) = self.hit(r);
        if c && !on {
            self.clicked = None;
        }
        let pressed = on && h && self.p.down;
        let lip = if pressed { 1.0 } else { 4.0 };
        let r = rect(r.x, r.y + 4.0 - lip, r.w, r.h - 4.0 + lip);
        self.solid(r, th::OUTLINE);
        let face = rect(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0 - lip);
        let (top, bot, shine, under, ink): (Rgb, Rgb, Rgb, Rgb, Rgb) = match (on, hot) {
            (false, _) => ([54, 44, 37], [46, 37, 31], [66, 54, 45], [30, 24, 20], FAINT),
            (true, false) => ([92, 68, 48], [72, 52, 37], [128, 96, 66], [42, 30, 21], INK),
            (true, true) => ([255, 204, 116], [232, 146, 70], [255, 236, 180], [150, 80, 40], [58, 28, 22]),
        };
        self.solid(rect(face.x, face.y + face.h, face.w, lip), under);
        let a = |c: Rgb| [c[0], c[1], c[2], 255];
        self.gradient(face, a(top), a(bot));
        self.solid(rect(face.x, face.y, face.w, 2.0), shine);
        let line = pt * 1.1;
        let col = [ink[0], ink[1], ink[2], 255];
        let w = self.width(label, pt);
        let (x, y) = (face.x + (face.w - w) * 0.5, face.y + (face.h - line) * 0.5);
        if hot && on {
            // Dark letters on the lit face: no shadow, it would read as a blur.
            self.text_plain(x, y, pt, label, col);
        } else {
            self.text_a(x, y, pt, label, col);
        }
        (h, c && on)
    }
    /// Text without the drop shadow.
    pub fn text_plain(&mut self, x: f32, y: f32, pt: f32, t: &str, c: [u8; 4]) {
        let t = self.lang.tr(t);
        let at = self.at;
        let (i, k) = self.font(pt);
        let f = &at.fonts[i];
        let (mut cx, y0) = ((x * self.s).round(), (y * self.s + f.ascent * k).round());
        for ch in t.chars() {
            let Some(g) = f.glyphs.get(&ch).or(f.glyphs.get(&'?')) else { continue };
            if ch != ' ' {
                let l = Look { color: c, ..Default::default() };
                let (gw, gh) = (f32::from(g.spr.w) * k, f32::from(g.spr.h) * k);
                self.out.rect(g.spr, cx + g.ox * k, y0 + g.oy * k, gw, gh, l);
            }
            cx += g.adv * k;
        }
    }
    /// A soft round light, for glows behind titles and lanterns.
    pub fn glow(&mut self, c: Vec2, r: f32, col: [u8; 4]) {
        let s = self.at.soft;
        self.sprite(s, rect(c.x - r, c.y - r, r * 2.0, r * 2.0), Look { color: col, ..Default::default() });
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
            th::ROW_SEL
        } else if h {
            th::ROW_HOT
        } else {
            th::ROW
        };
        self.solid(r, bg);
        self.border(r, 2.0, a(if on { GOLD } else { th::LINE }, 255));
        let col = if on || h { INK } else { DIM };
        self.centered_in(r.x + r.w * 0.5, r.y + (r.h - 22.0) * 0.5, r.w - 8.0, label, a(col, 255));
        c
    }
    /// A tab along the top of the panels: its name, and its key in a faint letter.
    /// The open one is lit gold underneath. Returns true when clicked.
    pub fn tab(&mut self, r: Rect, label: &str, key: &str, on: bool) -> bool {
        let (h, c) = self.hit(r);
        self.solid(r, th::OUTLINE);
        let f = r.inset(2.0);
        self.solid(
            f,
            if on {
                [70, 52, 36]
            } else if h {
                th::ROW_HOT
            } else {
                [38, 30, 24]
            },
        );
        if on {
            self.solid(rect(f.x, f.y + f.h - 3.0, f.w, 3.0), GOLD);
        }
        let (lw, kw) = (self.width(label, 20.0), self.width(key, 20.0));
        let x = r.x + (r.w - lw - kw - 8.0) * 0.5;
        let y = r.y + (r.h - 22.0) * 0.5 - 1.0;
        self.text(
            x,
            y,
            20.0,
            label,
            if on {
                GOLD
            } else if h {
                INK
            } else {
                DIM
            },
        );
        self.text(x + lw + 8.0, y, 20.0, key, FAINT);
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
        self.fill(rect(if right { r.x } else { r.x + fade }, r.y, solid, r.h), [14, 10, 8, a]);
        let step = fade / STEPS as f32;
        for i in 0..STEPS {
            let k = 1.0 - (i as f32 + 0.5) / STEPS as f32;
            let x = if right { r.x + solid + i as f32 * step } else { r.x + fade - (i + 1) as f32 * step };
            self.fill(rect(x, r.y, step, r.h), [14, 10, 8, (f32::from(a) * k * k) as u8]);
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
            self.solid(rect(view.x + view.w - 4.0, view.y, 4.0, view.h), th::WELL);
            self.solid(rect(view.x + view.w - 4.0, y, 4.0, view.h * k), th::RIM);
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
        let r = rect(x, y, w, h);
        self.fill(rect(r.x + 3.0, r.y + 4.0, r.w, r.h), [0, 0, 0, 80]);
        self.solid(r, th::OUTLINE);
        self.solid(r.inset(1.0), th::RIM);
        self.fill(r.inset(2.0), a([30, 23, 18], 250));
        for (i, (l, c)) in lines.iter().enumerate() {
            self.as_is(|p| p.text(x + 10.0, y + 7.0 + i as f32 * 20.0, 20.0, l, *c));
        }
    }
}
