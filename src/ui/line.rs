//! The line one types in, and what was said just now. Nothing of it is on the screen while one
//! plays: words come in softly, stay as long as it takes to read them, and are gone. `Enter` or a
//! slash opens the line. The client owns the keyboard, `sim/words.rs` knows what fits.
use super::hud::with_a;
use super::lang::Lang;
use super::pen::{BAD, DIM, FAINT, GOLD, INK, Pen, Rect, Rgb, rect};
use super::say::plate;
use super::theme as th;
use crate::gfx::renderer::Look;
use crate::sim::game::Game;
use crate::sim::talk::{SAY_MAX, Way, reading};
use crate::sim::words::Help;
use glam::Vec2;

/// Where it stands: in the lower left, above the ping and clear of the hotbar.
const LEFT: f32 = 16.0;
const FOOT: f32 = 62.0;
/// The line itself, and how wide words run before they wrap.
const WIDE: f32 = 520.0;
const TALL: f32 = 32.0;
const WRAP: f32 = 440.0;
/// Heights of a row of words and of a thing that fits, and the room between two lines.
const ROW: f32 = 20.0;
const FIT: f32 = 26.0;
const GAP: f32 = 3.0;
/// Lines seen while one plays and the rows they may take, lines the open line shows, things it offers.
const SEEN: usize = 4;
const SEEN_ROWS: usize = 8;
const KEPT: usize = 12;
const OFFERED: usize = 6;
/// Seconds in which words come and go, and in which the line does.
const COMES: f32 = 0.2;
const GOES: f32 = 0.45;
const OPENS: f32 = 0.13;
/// Lines that can be brought back.
const SENT: usize = 40;

/// Something said, or the answer to a command.
struct Heard {
    /// Who said it, in their colour, and to whom, if it was not for everybody.
    name: String,
    color: Rgb,
    to: String,
    text: String,
    ink: Rgb,
    answer: bool,
    t: f32,
    life: f32,
    /// How far it stands above the foot of them all, on the way to its place.
    up: f32,
}
impl Heard {
    /// How much of it is there: it comes, stays, and goes.
    fn seen(&self) -> f32 {
        let k = if self.t < self.life { self.t / COMES } else { 1.0 - (self.t - self.life) / GOES };
        k.clamp(0.0, 1.0)
    }
}

#[derive(Default)]
pub struct Line {
    pub open: bool,
    pub text: String,
    /// Where one types, in letters from the start.
    pub caret: usize,
    /// What fits there, and what that was asked for.
    pub help: Help,
    asked: Option<String>,
    /// The thing `Tab` takes, the first of those shown, and whether it was chosen with the arrows.
    pub pick: usize,
    top: usize,
    chosen: bool,
    /// Why `Enter` did not send it. Once more and it goes all the same: the world has the last word.
    fault: Option<String>,
    nudge: f32,
    /// What was sent, which of it stands here again, and what stood here before.
    sent: Vec<String>,
    back: Option<usize>,
    draft: String,
    heard: Vec<Heard>,
    /// How far the line has come in, and the lines said before.
    k: f32,
    log: f32,
    /// The first letter that is shown of a long line.
    from: usize,
    mouse: Vec2,
}

impl Line {
    pub fn open(&mut self, text: &str) {
        self.open = true;
        (self.back, self.asked) = (None, None);
        self.put(text);
    }
    pub fn shut(&mut self) {
        self.open = false;
        self.back = None;
        self.put("");
    }
    /// Another world: what was said stays behind, what was typed can be brought back.
    pub fn leave(&mut self) {
        let sent = std::mem::take(&mut self.sent);
        *self = Line { sent, ..Line::default() };
    }
    fn put(&mut self, text: &str) {
        self.text = text.chars().take(SAY_MAX).collect();
        self.caret = self.text.chars().count();
        self.fault = None;
    }
    /// Somebody typed: it is a line of its own now.
    pub fn edited(&mut self) {
        (self.back, self.fault) = (None, None);
    }
    /// Looks up what fits, when the typing went on.
    pub fn ask(&mut self, g: &Game) {
        let head: String = self.text.chars().take(self.caret).collect();
        if self.asked.as_ref() != Some(&head) {
            self.help = g.help_typing(&head);
            (self.pick, self.top, self.chosen) = (0, 0, false);
            self.asked = Some(head);
        }
    }
    /// Up (-1) and down (1): through what fits, else through what was sent before.
    pub fn step(&mut self, by: i32) {
        let n = self.help.list.len();
        if n == 0 || self.back.is_some() {
            return self.recall(by);
        }
        self.pick = (self.pick as i32 + by).rem_euclid(n as i32) as usize;
        self.chosen = true;
        self.top = self.top.clamp((self.pick + 1).saturating_sub(OFFERED), self.pick);
    }
    fn recall(&mut self, by: i32) {
        let n = self.sent.len();
        let at = match (self.back, by < 0) {
            (None, true) if n > 0 => {
                self.draft = self.text.clone();
                n - 1
            }
            (Some(i), true) => i.saturating_sub(1),
            (Some(i), false) if i + 1 < n => i + 1,
            (Some(_), false) => {
                self.back = None;
                let draft = std::mem::take(&mut self.draft);
                return self.put(&draft);
            }
            _ => return,
        };
        self.back = Some(at);
        self.put(&self.sent[at].clone());
    }
    /// Puts one of the things that fit in the line, in place of what was typed for it.
    pub fn take(&mut self, i: usize) {
        let Some(f) = self.help.list.get(i) else { return };
        let mut text = f.line.clone();
        let at = text.chars().count();
        // The rest of the word one stood in goes, what comes after it stays.
        let rest: String = self.text.chars().skip(self.caret).skip_while(|c| !c.is_whitespace()).collect();
        if !rest.trim().is_empty() {
            text = format!("{} {}", text.trim_end(), rest.trim());
        }
        self.put(&text);
        self.caret = at.min(self.text.chars().count());
        self.edited();
    }
    /// `Enter`: the line to send. One that says nothing whole yet stays open and says why.
    pub fn enter(&mut self, g: &Game) -> Option<String> {
        let chosen = std::mem::take(&mut self.chosen);
        if chosen {
            // What was chosen with the arrows is what is meant.
            self.take(self.pick);
            self.ask(g);
        }
        let line = self.text.trim().to_string();
        if self.fault.is_none()
            && !crate::sim::talk::broken("fault")
            && line.starts_with('/')
            && let Some(why) = g.fault(&line)
        {
            if !chosen {
                (self.fault, self.nudge) = (Some(why), 1.0);
            }
            return None;
        }
        self.shut();
        if line.is_empty() {
            return None;
        }
        self.sent.retain(|s| *s != line);
        self.sent.push(line.clone());
        if self.sent.len() > SENT {
            self.sent.remove(0);
        }
        Some(line)
    }

    pub fn hear(&mut self, name: String, color: Rgb, text: String, way: Way) {
        let to = match way {
            Way::Quiet => "to you".to_string(),
            Way::To(one) => format!("to {one}"),
            Way::Aloud | Way::Server => String::new(),
        };
        self.add(Heard { name, color, to, text, ink: INK, answer: false, t: 0.0, life: 0.0, up: -9.0 });
    }
    pub fn answer(&mut self, text: String, ok: bool) {
        let ink = if ok { QUIET } else { BAD };
        let (name, to) = (String::new(), String::new());
        self.add(Heard { name, color: ink, to, text, ink, answer: true, t: 0.0, life: 0.0, up: -9.0 });
    }
    fn add(&mut self, mut h: Heard) {
        // One answer after the other: the new one takes the place of the last.
        if let Some(l) = self.heard.last_mut()
            && h.answer
            && !crate::sim::talk::broken("pile")
            && l.answer
            && l.seen() > 0.0
        {
            (h.t, h.up) = (l.t.min(COMES), l.up);
            l.t = l.life + GOES;
        }
        // The oldest is the first to go, so nothing ever drops down.
        let left = self.heard.iter().map(|o| o.life - o.t).fold(0.0, f32::max);
        h.life = h.t + reading(&h.text).max(left);
        self.heard.push(h);
        let most = if crate::sim::talk::broken("many") { 99 } else { SEEN };
        for o in self.heard.iter_mut().rev().filter(|o| o.t < o.life).skip(most) {
            o.life = o.t;
        }
        if self.heard.len() > KEPT {
            self.heard.remove(0);
        }
    }
    /// Time goes on for all that was said, whatever is open.
    pub fn tick(&mut self, dt: f32) {
        for h in &mut self.heard {
            h.t += if crate::sim::talk::broken("stay") { 0.0 } else { dt };
        }
        let to = |k: f32, on: bool| (k + if on { dt } else { -dt } / OPENS).clamp(0.0, 1.0);
        self.k = to(self.k, self.open);
        self.log = to(self.log, self.open && !self.text.starts_with('/'));
        self.nudge = (self.nudge - dt * 3.0).max(0.0);
    }
    /// How many lines stand on the screen: nothing but what was said just now, or the last of all
    /// with the line open.
    pub fn shown(&self) -> usize {
        self.heard.iter().filter(|h| h.seen() > 0.0 || self.log > 0.0).count()
    }

    pub fn draw(&mut self, p: &mut Pen, dt: f32) {
        let foot = p.h - FOOT;
        let mut top = foot;
        if self.k > 0.0 {
            let shake = (self.nudge * 26.0).sin() * self.nudge * 5.0;
            let r = rect(LEFT + shake, foot - TALL + (1.0 - self.k) * 6.0, WIDE.min(p.w - LEFT * 2.0), TALL);
            self.field(p, r);
            top = foot - TALL - 6.0;
            if self.open {
                self.offers(p, top);
            }
            // What is said meanwhile stands above all that can be offered, so it never jumps.
            if self.open && self.text.starts_with('/') {
                top -= FIT * (OFFERED + 1) as f32 + 14.0;
            }
        }
        let lang = p.lang;
        p.as_is(|p| self.words(p, lang, top, dt));
        self.mouse = p.p.at;
    }

    /// What was said, the newest at the foot.
    fn words(&mut self, p: &mut Pen, lang: Lang, foot: f32, dt: f32) {
        let ease = 1.0 - (-dt * 14.0).exp();
        let (mut up, mut rows) = (0.0, 0);
        let mut all = vec![];
        for h in self.heard.iter_mut().rev() {
            let a = h.seen().max(self.log);
            if a <= 0.0 {
                h.up = up;
                continue;
            }
            let lead = lead(p, h);
            let said = if h.name.is_empty() { lang.said(&h.text) } else { h.text.clone() };
            let text = wrapped(p, &said, WRAP, lead);
            rows += text.len();
            if rows > SEEN_ROWS && self.log <= 0.0 {
                h.life = h.life.min(h.t);
            }
            h.up += (up - h.up) * ease;
            let tall = text.len() as f32 * ROW + GAP;
            all.push((foot - h.up - tall, lead, text, a, &*h));
            up += tall;
        }
        if self.log > 0.0 && !all.is_empty() {
            // One quiet ground for all of it, softer towards its top.
            let a = |k: f32| [14, 10, 8, (150.0 * k * self.log) as u8];
            let w = WIDE.min(p.w - LEFT * 2.0);
            p.gradient(rect(LEFT, foot - up - 22.0, w, 22.0), a(0.0), a(1.0));
            p.fill(rect(LEFT, foot - up, w, up), a(1.0));
        }
        for (y, lead, text, a, h) in all {
            let wide =
                text.iter().enumerate().map(|(i, l)| p.width(l, 20.0) + if i == 0 { lead } else { 0.0 });
            let wide = wide.fold(0.0, f32::max);
            let bare = 1.0 - self.log;
            // A soft shade from the edge of the screen on: snow at noon is as bright as the letters.
            let ground = rect(0.0, y - 1.0, LEFT + wide + 64.0, text.len() as f32 * ROW + 3.0);
            p.band(ground, (a * bare * 150.0) as u8);
            let x = LEFT + 8.0 * self.log;
            if !h.name.is_empty() {
                let w = p.text_a(x, y, 20.0, &h.name, with_a(h.color, a));
                if !h.to.is_empty() {
                    p.text_a(x + w + 6.0, y, 20.0, &h.to, with_a(DIM, a));
                }
            }
            for (i, l) in text.iter().enumerate() {
                let x = x + if i == 0 { lead } else { 0.0 };
                p.text_a(x, y + i as f32 * ROW, 20.0, l, with_a(h.ink, a));
            }
        }
    }

    /// The line itself.
    fn field(&mut self, p: &mut Pen, r: Rect) {
        plate(p, r, None, self.k);
        let edge = if self.fault.is_some() || self.help.wrong.is_some() { BAD } else { GOLD };
        p.fill(rect(r.x + 2.0, r.y + r.h - 2.0, r.w - 4.0, 2.0), with_a(edge, self.k * 0.8));
        if !self.open {
            return;
        }
        let (x, y) = (r.x + 12.0, r.y + 5.0);
        let all: Vec<char> = self.text.chars().collect();
        let left = SAY_MAX - all.len();
        let mut room = r.w - 26.0;
        if left <= 20 {
            p.right(r.x + r.w - 10.0, y, 20.0, &left.to_string(), if left == 0 { BAD } else { DIM });
            room -= 34.0;
        }
        if all.is_empty() {
            p.text(x + 6.0, y, 20.0, "Say something, or type / for commands", FAINT);
        }
        // What is typed is never translated, nor measured as if it were.
        let lang = std::mem::take(&mut p.lang);
        // A long line slides, so that one always sees where one types.
        let wide = |p: &Pen, a: usize, b: usize| p.width(&all[a..b].iter().collect::<String>(), 20.0);
        self.from = self.from.min(self.caret);
        while wide(p, self.from, self.caret) > room {
            self.from += 1;
        }
        while self.from > 0 && wide(p, self.from - 1, all.len()) <= room {
            self.from -= 1;
        }
        let mut to = all.len();
        while wide(p, self.from, to) > room {
            to -= 1;
        }
        // The command word is golden, what belongs to it is as other words.
        let word = if all.first() == Some(&'/') {
            all.iter().position(|c| c.is_whitespace()).unwrap_or(all.len())
        } else {
            0
        };
        let cut = word.clamp(self.from, to);
        let part = |a: usize, b: usize| all[a..b].iter().collect::<String>();
        let w = p.text(x, y, 20.0, &part(self.from, cut), GOLD);
        let w = w + p.text(x + w, y, 20.0, &part(cut, to), INK);
        if self.caret == all.len() && !self.help.next.is_empty() {
            let space = if all.last().is_some_and(|c| c.is_whitespace()) { 0.0 } else { p.width(" ", 20.0) };
            p.text(x + w + space + 5.0, y, 20.0, self.help.next, FAINT);
        }
        if (p.time - p.typed).rem_euclid(1.0) < 0.6 {
            let at = x + wide(p, self.from, self.caret);
            p.solid(rect(at + 1.0, y + 2.0, 2.0, 19.0), GOLD);
        }
        if p.hit(r).1 {
            // As near to the pointer as a letter ends.
            let off = p.p.at.x - x;
            let near = |i: &usize| (wide(p, self.from, *i) - off).abs();
            self.caret = (self.from..=to).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(to);
        }
        p.lang = lang;
    }

    /// What fits, one short line each, and what is wrong.
    fn offers(&mut self, p: &mut Pen, foot: f32) {
        let wrong = self.fault.clone().or_else(|| self.help.wrong.clone());
        let n = self.help.list.len().min(OFFERED);
        if n == 0 && wrong.is_none() {
            return;
        }
        let w = WIDE.min(p.w - LEFT * 2.0);
        let tall = (n + usize::from(wrong.is_some())) as f32 * FIT + 8.0;
        let r = rect(LEFT, foot - tall, w, tall);
        plate(p, r, None, self.k);
        p.over |= p.hover(r);
        if let Some(s) = wrong {
            for l in p.wrap(&s, w - 24.0, 20.0).iter().take(1) {
                p.text_a(r.x + 12.0, r.y + r.h - FIT - 2.0, 20.0, l, with_a(BAD, self.k));
            }
        }
        if p.hover(r) && p.p.wheel != 0.0 {
            self.step(-p.p.wheel.signum() as i32);
        }
        let shown: Vec<_> = self.help.list.iter().enumerate().skip(self.top).take(n).collect();
        let icons = shown.iter().any(|(_, f)| f.icon.is_some());
        let x = r.x + if icons { 42.0 } else { 14.0 };
        let names = shown.iter().map(|(_, f)| p.width(&f.name, 20.0)).fold(0.0, f32::max).min(w * 0.6);
        let tab = p.width("Tab", 20.0) + 12.0;
        let (mut hot, mut taken) = (None, None);
        for (row, (i, f)) in shown.into_iter().enumerate() {
            let q = rect(r.x + 4.0, r.y + 4.0 + row as f32 * FIT, r.w - 8.0, FIT);
            let (over, click) = p.hit(q);
            if over && p.p.at.distance(self.mouse) > 0.5 {
                hot = Some(i);
            }
            if click {
                taken = Some(i);
            }
            let on = i == self.pick;
            if on {
                p.fill(q, with_a(th::ROW_SEL, self.k));
                p.fill(rect(q.x, q.y, 3.0, q.h), with_a(GOLD, self.k));
            }
            if let Some(id) = f.icon {
                let l = Look { color: [255, 255, 255, (self.k * 255.0) as u8], ..Look::default() };
                p.sprite(p.at.items[id as usize], rect(r.x + 12.0, q.y + 2.0, 22.0, 22.0), l);
            }
            let name = p.clip(&f.name, w * 0.6);
            p.text_a(x, q.y + 2.0, 20.0, &name, with_a(if on { GOLD } else { INK }, self.k));
            let at = x + names + 16.0;
            let end = q.x + q.w - 10.0 - if on { tab + 6.0 } else { 0.0 };
            let what = p.clip(&f.what, end - at);
            p.text_a(at, q.y + 2.0, 20.0, &what, with_a(DIM, self.k));
            if on {
                p.keycap(q.x + q.w - 10.0 - tab, q.y, "Tab", (self.k * 255.0) as u8);
            }
        }
        let all = self.help.list.len();
        if all > n {
            // Where in all that fits one is.
            let (h, k) = (n as f32 * FIT, n as f32 / all as f32);
            let y = r.y + 4.0 + h * self.top as f32 / all as f32;
            p.fill(rect(r.x + r.w - 6.0, y, 3.0, (h * k).max(8.0)), with_a(th::RIM_HI, self.k));
        }
        if let Some(i) = hot {
            self.pick = i;
        }
        if let Some(i) = taken {
            self.take(i);
            p.clicked = Some(true);
        }
    }
}

/// Answers speak lower than people do.
const QUIET: Rgb = [206, 192, 168];

/// How much room the name takes before the first word.
fn lead(p: &Pen, h: &Heard) -> f32 {
    if h.name.is_empty() {
        return 0.0;
    }
    let to = if h.to.is_empty() { 0.0 } else { p.width(&h.to, 20.0) + 6.0 };
    p.width(&h.name, 20.0) + to + 9.0
}
/// Words in rows no wider than `wide`, the first of them shorter by `lead`. A word that is longer
/// than a row is cut.
fn wrapped(p: &Pen, text: &str, wide: f32, lead: f32) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut row = String::new();
    for word in text.split(' ') {
        let mut word = word.to_string();
        loop {
            let room = wide - if out.is_empty() { lead } else { 0.0 };
            let next = if row.is_empty() { word.clone() } else { format!("{row} {word}") };
            if p.width(&next, 20.0) <= room {
                row = next;
                break;
            }
            if !row.is_empty() || out.is_empty() && lead > 0.0 && p.width(&word, 20.0) <= wide {
                out.push(std::mem::take(&mut row));
                continue;
            }
            let mut head = String::new();
            for c in word.chars() {
                head.push(c);
                if p.width(&head, 20.0) > room {
                    head.pop();
                    break;
                }
            }
            if head.is_empty() {
                row = word;
                break;
            }
            word = word[head.len()..].to_string();
            out.push(head);
        }
    }
    out.push(row);
    out
}
