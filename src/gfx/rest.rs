//! People on their back, asleep or gone for good, and the pale figure a soul is. A standing person
//! turned on their side is nothing but a dark block, and turned to light a white lump. So both have
//! pictures of their own, a letter a pixel, and wear the colours of whoever it is. A figure is put
//! together on a small sheet before any of it is drawn, which gives all of it one outline.
use super::acts::{self, Hands, More};
use super::anim::{Act, Face};
use super::arrive::{Pose, smooth};
use super::art::garb_look;
use super::atlas::Atlas;
use super::camera::PX;
use super::canvas::{Rgb, mix, ramp};
use super::clothes::FUR;
use super::renderer::{Batch, Look};
use super::scene::{self, DENIM, Frame, HAIR, HATS, Rig, SKIN, letter_z};
use crate::sim::db::tile;
use crate::sim::feel::{COAT, STRAW_HAT, WARM_HAT};
use crate::sim::kin::{Kin, Role};
use crate::sim::rng::hash2;
use glam::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, TAU};

/// A letter a pixel, `.` being nothing. What the letters are is in `Dyes::base`.
pub(super) type Pic = [&'static str];

/// Somebody on their back, the head to the left. The middle of the lowest row is where they lie.
const LAID: [&str; 9] = [
    ".....s......................",
    "...HSSs.....................",
    "..HHSeSS....................",
    ".HHHSeSSSS..cccoooo.........",
    ".HHHSSSSSSNCCCOOOOOOo.....B.",
    ".HHHHSSSxxNCCCOOOOOOOG....BB",
    ".hHHHSSx.nNCCCOOOOOOOGLLLLBB",
    "..hHHHx..nkkkkqqqqqqqgLLLLBb",
    "...hhh...kkkkkqqqqqqqgllllbb",
];
/// The upper part of the trunk once more, to lift it by.
const CHEST: [&str; 9] =
    ["", "", "", "............cccoooo", "...........CCCOOOOOOo", "...........CCCOOOOOOO", "", "", ""];
/// Arms at their sides, one hand on the belly, and both hands folded.
const ARMS: [[&str; 9]; 3] = [
    ["", "", "", "", "", "..........AAAA", "..........zAAAAAAFF", "...........zzzzzzFf", ""],
    [
        "",
        "",
        "..............FF",
        "............aAFFf",
        "..........AAAAzf",
        "..........AAAz",
        "...........zz",
        "",
        "",
    ],
    [
        "",
        "",
        ".............FFzFF",
        "............aFFzFFA",
        "..........AAAAfzfAAz",
        "..........AAAz",
        "...........zz",
        "",
        "",
    ],
];
/// A wet cloth on a hot brow.
const CLOTH: [&str; 9] = ["..WWV", ".WWWV", ".WV", ".V", "", "", "", "", ""];
/// Beards, combed down over the chest.
const LAID_BEARDS: [[&str; 9]; 3] = [
    ["", "", "........HH", ".........HHHH", ".......HHHHHHH", ".......hHHHHH", "........hhh", "", ""],
    ["", "", ".......HH", ".......HHH", "", "", "", "", ""],
    ["", "", "........HHH", ".........HHHH", ".......HHHHHH", ".......hHHHH", "........hhh", "", ""],
];

/// Hats, standing on their brim or worn by a soul.
const HARD: [&str; 5] = ["....TTw", "..TTtwTTII", ".TtTTwTTIYY", ".tTTTTTTIYY", "dddddddddddd"];
const STRAW: [&str; 5] = ["....ttTT", "...tTTTTII", "...RRRRRIIY", ".tttTTTTIIY", "dTTTTTTTTTTd"];
const KETTLE: [&str; 6] =
    ["....RRRR", "...ttTTTT", "..tTTTTTTII", "..TTTTTTTIIY", ".ttTTTTTTIIY", "dddddddddddd"];
const KNIT: [&str; 5] = ["...ttTT", "..tTTTTTII", ".tTTTTTTIIY", ".TTTTTTTIIY", ".ddddddddddd"];

/// A soul in parts, looking to the right: the head from the neck up, the trunk from the belt up,
/// an arm from the shoulder down.
const HEAD: [&str; 8] = [
    "..HHHHH...",
    ".HHHHHHH..",
    ".HHHSSSS..",
    ".HHSSSSS..",
    ".HxSSSSSS.",
    ".HxSSSSSS.",
    "..SSSSSS..",
    "...SSSS...",
];
const BEARDS: [[&str; 10]; 3] = [
    ["", "", "", "", "", "....HHHH", "...HHHHH", "...HHHHH", "....HHHH", ".....HH"],
    ["", "", "", "", "", ".....HHH", "", "", "", ""],
    ["", "", "", "", "", "...HHHHH", "...HHHHH", "....HHHH", "", ""],
];
const EYES: [&str; 5] = ["", "", "", "......e", "......e"];
const EYES_SHUT: [&str; 5] = ["", "", "", "", ".....eee"];
const EYES_GLAD: [&str; 5] = ["", "", "", "......e", ".....e.e"];
const TRUNK: [&str; 8] =
    ["...NNNN.", "..CCCCCC", ".kCCOOOC", ".kCCOOOC", ".kCOOOOO", ".kCOOOOO", ".kOOOOOO", ".kOOOOOO"];
const ARM: [&str; 9] = [".AA.", "AAAA", "AAAA", "AAA.", "AAA.", "AAA.", ".FF.", ".FFF", ".FF."];

/// Who somebody is to look at: their colours, and what they always wear.
pub(super) struct Outfit {
    pub hair: Rgb,
    pub skin: Rgb,
    pub shirt: Rgb,
    pub legs: Rgb,
    pub accent: Rgb,
    pub hat: (&'static str, Rgb),
    /// The colour of the warm coat, if they have one on.
    pub coat: Option<Rgb>,
    pub head: &'static str,
    pub beard: Option<&'static str>,
    pub scarf: bool,
    pub garb: Option<(&'static str, Rgb)>,
}
impl Outfit {
    /// `worn` is what they have on against the weather, as bits (sim/feel.rs).
    pub fn of(k: &Kin, worn: u8) -> Outfit {
        let (h, role) = (k.look, k.role);
        let denim = DENIM[(h >> 11) as usize % DENIM.len()];
        let accent = scene::CLOTH[(h >> 21 & 7) as usize];
        let shirt = scene::CLOTH[(h >> 8 & 7) as usize];
        let soot = role == Role::Digger || (h >> 24).trailing_zeros() >= 2;
        Outfit {
            hair: HAIR[(h % 7) as usize],
            skin: SKIN[(h >> 3) as usize % SKIN.len()],
            shirt,
            legs: match role {
                Role::Guard => [70, 66, 84],
                Role::Grower => mix(denim, [120, 160, 90], 0.5),
                _ => denim,
            },
            accent,
            hat: match role {
                _ if worn & WARM_HAT != 0 => ("w_cap", accent),
                _ if worn & STRAW_HAT != 0 => ("k_straw", [255; 3]),
                Role::Grower => ("k_straw", [255; 3]),
                Role::Guard => ("k_helmet", [255; 3]),
                Role::Helper => ("k_knit", accent),
                _ => ("k_hardhat", HATS[(h >> 14) as usize % HATS.len()]),
            },
            // Everyone's in their own colour, more or less.
            coat: (worn & COAT != 0).then(|| mix(shirt, [150, 102, 72], 0.62)),
            head: if soot { "k_head_soot" } else { "k_head" },
            beard: match h >> 17 & 3 {
                1 => Some("k_beard0"),
                2 => Some("k_beard1"),
                3 if role != Role::Guard => Some("k_beard2"),
                _ => None,
            },
            scarf: ((h >> 19).trailing_zeros() >= 2 || role == Role::Helper) && role != Role::Guard,
            garb: k.gear.garb.map(|g| match garb_look(g) {
                ("vest", c) => ("g_vest", c),
                ("mantle", c) => ("g_mantle", c),
                (_, c) => ("g_plate", c),
            }),
        }
    }
    /// The picture of their hat, and where in it the brow is.
    fn hat_pic(&self) -> (&'static Pic, Vec2) {
        match self.hat.0 {
            "k_straw" => (&STRAW, vec2(6.0, 5.0)),
            "k_helmet" => (&KETTLE, vec2(6.0, 6.0)),
            "k_knit" | "w_cap" => (&KNIT, vec2(6.0, 5.0)),
            _ => (&HARD, vec2(5.0, 5.0)),
        }
    }
    fn beard_no(&self) -> Option<usize> {
        self.beard.map(|b| usize::from(b.as_bytes()[b.len() - 1] - b'0'))
    }
}

/// The colours the letters stand for on one person.
struct Dyes {
    hair: Rgb,
    skin: Rgb,
    shirt: Rgb,
    collar: Rgb,
    /// What they wear in front, and the belt over it with its buckle.
    front: Rgb,
    belt: [Rgb; 2],
    legs: Rgb,
    hat: Rgb,
    /// The lamp on the hat.
    lamp: Rgb,
}
impl Dyes {
    fn of(k: &Kin, who: &Outfit) -> Dyes {
        const LEATHER: [Rgb; 2] = [[92, 62, 48], [230, 190, 90]];
        let own = match k.role {
            Role::Digger | Role::Grower => who.legs,
            Role::Guard => [150, 52, 58],
            Role::Builder => [164, 112, 70],
            Role::Helper => who.shirt,
        };
        let front = who.garb.map_or(own, |g| g.1);
        let belt = if matches!(k.role, Role::Digger | Role::Grower) { [who.legs; 2] } else { LEATHER };
        let collar = if who.scarf { who.accent } else { who.shirt };
        // A coat hides all of it, with fur at the collar and round the hem.
        let (shirt, front, belt, collar) =
            who.coat.map_or((who.shirt, front, belt, collar), |c| (c, c, [FUR; 2], FUR));
        Dyes {
            hair: who.hair,
            skin: who.skin,
            shirt,
            collar,
            front,
            belt,
            legs: who.legs,
            hat: match who.hat.0 {
                "k_straw" => [228, 196, 116],
                "k_helmet" => [170, 176, 192],
                _ => who.hat.1,
            },
            lamp: [255, 244, 190],
        }
    }
    /// The colour of a letter, and in which of the five tones from shade to light it is.
    fn base(&self, letter: u8) -> (Rgb, usize) {
        match letter {
            b'H' => (self.hair, 2),
            b'h' => (self.hair, 1),
            b'S' => (self.skin, 2),
            b's' | b'F' => (self.skin, 3),
            b'x' | b'f' => (self.skin, 1),
            b'e' => ([44, 30, 44], 2),
            b'N' => (self.collar, 3),
            b'n' => (self.collar, 1),
            b'C' => (self.shirt, 2),
            b'c' | b'A' => (self.shirt, 3),
            b'a' => (self.shirt, 4),
            b'k' => (self.shirt, 1),
            b'z' => (self.shirt, 0),
            b'O' => (self.front, 2),
            b'o' => (self.front, 3),
            b'q' => (self.front, 1),
            b'G' => (self.belt[0], 2),
            b'g' => (self.belt[1], if self.belt[1] == self.legs { 1 } else { 2 }),
            b'L' => (self.legs, 2),
            b'l' => (self.legs, 1),
            b'B' => ([128, 92, 66], 2),
            b'b' => ([128, 92, 66], 1),
            b'T' => (self.hat, 2),
            b't' => (self.hat, 3),
            b'w' => (self.hat, 4),
            b'd' => (self.hat, 1),
            b'R' => ([190, 66, 58], 2),
            b'I' => ([112, 116, 134], 2),
            b'Y' => (self.lamp, 2),
            b'W' => ([214, 230, 242], 3),
            b'V' => ([214, 230, 242], 1),
            _ => panic!("no colour for the letter {}", letter as char),
        }
    }
}

/// A small sheet a figure is put together on, part over part, before it is drawn.
pub(super) struct Sheet {
    /// The pixel of the world its corner is on.
    zero: Vec2,
    /// The part each pixel belongs to and its letter.
    cells: Vec<Option<(u8, u8)>>,
}
const SIDE: i32 = 64;
const EMPTY: [Option<(u8, u8)>; SIDE as usize] = [None; SIDE as usize];
/// What the outline of a figure in the world leans to.
const OUTLINE: Rgb = [18, 12, 34];
const BESIDE: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
impl Sheet {
    pub fn new(mid: Vec2) -> Sheet {
        let zero = mid.round() - SIDE as f32 * 0.5;
        Sheet { zero, cells: vec![None; (SIDE * SIDE) as usize] }
    }
    fn index(x: i32, y: i32) -> Option<usize> {
        ((0..SIDE).contains(&x) && (0..SIDE).contains(&y)).then(|| (y * SIDE + x) as usize)
    }
    fn get(&self, (x, y): (i32, i32)) -> Option<(u8, u8)> {
        Self::index(x, y).and_then(|i| self.cells[i])
    }
    /// The train of a soul covers the pixel of the world at `p`, `k` of the way down.
    pub fn trails(&mut self, p: Vec2, k: f32) {
        let q = p.floor() - self.zero;
        if let Some(i) = Self::index(q.x as i32, q.y as i32) {
            self.cells[i] = self.cells[i].or(Some((TRAIN, (k * 255.0) as u8)));
        }
    }
    /// Lays a picture down as `part`, its point `own` at `to` in the world, turned about that by
    /// `rot`, mirrored if `dir` is below 0 and stretched downwards by `long`.
    pub(super) fn stamp(
        &mut self,
        part: u8,
        pic: &Pic,
        own: Vec2,
        (to, rot): (Vec2, f32),
        dir: f32,
        long: f32,
    ) {
        let to = to - self.zero;
        let (there, back) = (Vec2::from_angle(rot), Vec2::from_angle(-rot));
        // Only where the picture comes to lie.
        let size = vec2(pic.iter().map(|r| r.len()).max().unwrap_or(0) as f32, pic.len() as f32);
        let corners = [Vec2::ZERO, vec2(size.x, 0.0), vec2(0.0, size.y), size]
            .map(|c| there.rotate((c - own) * vec2(1.0, long)) * vec2(dir, 1.0) + to);
        let lo = corners.into_iter().fold(Vec2::MAX, Vec2::min).max(Vec2::ZERO);
        let hi = corners.into_iter().fold(Vec2::MIN, Vec2::max).min(Vec2::splat(SIDE as f32 - 1.0));
        for y in lo.y as i32..=hi.y as i32 {
            for x in lo.x as i32..=hi.x as i32 {
                let Some(i) = Self::index(x, y) else { continue };
                let d = back.rotate(vec2((x as f32 + 0.5 - to.x) * dir, y as f32 + 0.5 - to.y));
                let p = (vec2(d.x, d.y / long) + own).floor();
                let row = if p.y < 0.0 { None } else { pic.get(p.y as usize) };
                let letter = row.and_then(|r| if p.x < 0.0 { None } else { r.as_bytes().get(p.x as usize) });
                if let Some(c) = letter.filter(|c| **c != b'.') {
                    self.cells[i] = Some((part, *c));
                }
            }
        }
    }
    /// Draws every pixel `ink` has a colour for, neighbours of one colour in one piece.
    fn draw(&self, out: &mut Batch, at: &Atlas, look: Look, ink: impl Fn((i32, i32)) -> Option<[u8; 4]>) {
        let bare = |y: i32| Self::index(0, y).is_none_or(|i| self.cells[i..][..SIDE as usize] == EMPTY);
        for y in (0..SIDE).filter(|y| !(bare(y - 1) && bare(*y) && bare(y + 1))) {
            let mut run: Option<([u8; 4], i32)> = None;
            for x in 0..=SIDE {
                let c = if x < SIDE { ink((x, y)).filter(|c| c[3] > 3) } else { None };
                if run.is_some_and(|r| Some(r.0) == c) {
                    continue;
                }
                if let Some((color, from)) = run {
                    let p = self.zero + vec2(from as f32, y as f32);
                    out.rect(at.white, p.x, p.y, (x - from) as f32, 1.0, Look { color, ..look });
                }
                run = c.map(|c| (c, x));
            }
        }
    }
    /// All of it as it is, in the colours of `dye`, with a dark line round it.
    pub fn inked(&self, out: &mut Batch, at: &Atlas, look: Look, dye: impl Fn(u8) -> Rgb) {
        self.draw(out, at, look, |(x, y)| {
            let own = |c: Option<(u8, u8)>| c.map(|c| dye(c.1));
            let c = own(self.get((x, y))).or_else(|| {
                let next = BESIDE.iter().find_map(|d| own(self.get((x + d.0, y + d.1))));
                next.map(|c| mix(c, OUTLINE, 0.78))
            });
            c.map(|c| [c[0], c[1], c[2], 255])
        });
    }
    /// Whether a pixel is still there when only `whole` of all are left.
    fn holds((x, y): (i32, i32), whole: f32) -> bool {
        whole >= 1.0 || (hash2(x, y) % 1000) as f32 / 1000.0 < whole
    }
}

/// Where the head goes, and how far to either side somebody reaches on their back, hat included.
pub(super) const HEAD_AT: f32 = -8.5;
pub(super) const REACH: (f32, f32) = (-28.0, 14.0);
/// How high above the floor someone lies who has a bed, in pixels.
pub(super) const BED: f32 = 7.0;

/// Somebody's own lantern, stood on the ground.
const LANTERN: [&str; 10] =
    ["..II", ".I..I", ".I..I", "GGGGGG", ".jYYj", ".jYYj", ".jYYj", ".jYYj", "GGGGGG", "gggggg"];

/// How somebody lies there.
pub(super) struct Lying {
    /// Where they looked on their feet, so the head lies the other way.
    pub dir: f32,
    /// 0 with their arms at their sides, 1 with one hand on the belly, 2 with both folded.
    pub hands: usize,
    /// The belly is up by a pixel.
    pub breath: bool,
    /// How pale they are, and how far they have turned to light.
    pub pale: f32,
    pub light: f32,
    /// How much of them is still there.
    pub whole: f32,
    /// Over the floor, in pixels.
    pub high: f32,
    /// Their hat, from the head (0) to its place on the floor behind it (1), and whether its
    /// lamp still burns, 0 to 1.
    pub hat: f32,
    pub lamp: f32,
    /// The far arm is raised, at this angle.
    pub calls: Option<f32>,
    /// A cool cloth on the brow: somebody looks after them.
    pub cloth: bool,
}
impl Default for Lying {
    fn default() -> Self {
        Lying {
            dir: 1.0,
            hands: 2,
            breath: false,
            pale: 0.0,
            light: 0.0,
            whole: 1.0,
            high: 0.0,
            hat: 1.0,
            lamp: 0.0,
            calls: None,
            cloth: false,
        }
    }
}

impl Frame {
    /// Somebody on their back, `mid` being the middle of them on the floor.
    pub(super) fn lying(&mut self, at: &Atlas, k: &Kin, more: &More, mid: Vec2, l: &Lying, time: f32) {
        let who = Outfit::of(k, more.worn);
        let mut dyes = Dyes::of(k, &who);
        dyes.skin = mix(mix(who.skin, more.tint.0, more.tint.1), [206, 212, 232], l.pale);
        dyes.lamp = mix([104, 108, 126], dyes.lamp, l.lamp);
        let grey = if k.muted > 0.0 { 0.65 } else { super::ailing::faded(more) };
        let tone = |letter: u8| {
            let (c, step) = dyes.base(letter);
            mix(mix(ramp(c)[step], [120, 120, 134], grey), [208, 222, 255], 0.6 * l.light)
        };
        // Lit from inside at first, so that every part still shows, and pale only at the very end.
        let look =
            Look { glow: 0.6 * l.light, white: 0.2 * l.light + 0.4 * (1.0 - l.whole), ..Default::default() };
        let mut show = |s: &Sheet| {
            s.draw(&mut self.world, at, look, |(x, y)| {
                let own = |c: Option<(u8, u8)>| c.map(|c| tone(c.1));
                let c = own(s.get((x, y))).or_else(|| {
                    let next = BESIDE.iter().find_map(|d| own(s.get((x + d.0, y + d.1))));
                    next.map(|c| mix(c, OUTLINE, 0.78 * (1.0 - 0.5 * l.light)))
                });
                c.filter(|_| Sheet::holds((x, y), l.whole)).map(|c| [c[0], c[1], c[2], 255])
            });
        };

        // The hat rolls off, over its brim, and stands behind the head.
        let u = l.hat.clamp(0.0, 1.0);
        let (pic, own) = who.hat_pic();
        let off = vec2(-12.0, -5.0 - l.high).lerp(vec2(-21.0, 0.0), u) - vec2(0.0, 20.0 * u * (1.0 - u));
        let mut s = Sheet::new(mid + off * vec2(l.dir, 1.0));
        s.stamp(0, pic, own, (mid + off * vec2(l.dir, 1.0), -FRAC_PI_2 * (1.0 - u)), l.dir, 1.0);
        show(&s);

        let floor = mid - vec2(0.0, l.high);
        let mut s = Sheet::new(floor);
        let up = f32::from(u8::from(l.breath)) + f32::from(u8::from(more.girth > 0.12));
        if let Some(a) = l.calls {
            s.stamp(0, &ARM, vec2(1.5, 1.0), (floor + vec2(-2.5 * l.dir, -4.0 - up), a), l.dir, 1.0);
        }
        let mut lay = |pic: &Pic, up: f32| {
            s.stamp(0, pic, vec2(14.0, 9.0), (floor - vec2(0.0, up), 0.0), l.dir, 1.0);
        };
        lay(&LAID, 0.0);
        lay(&CHEST, up);
        if let Some(b) = who.beard_no() {
            lay(&LAID_BEARDS[b], 0.0);
        }
        lay(&ARMS[l.hands.min(2)], up);
        if l.cloth {
            lay(&CLOTH, 0.0);
        }
        show(&s);

        // A scarf belongs to somebody upright: the same, turned over.
        if let Some(w) = more.wear {
            let mut r = Rig::plain(&mut self.world, floor, l.dir);
            let on_feet = vec2(0.8, -15.2);
            r.tilt = -l.dir * FRAC_PI_2;
            r.feet += vec2(HEAD_AT * l.dir, -5.0)
                - Vec2::from_angle(r.tilt).rotate(vec2(on_feet.x * l.dir, on_feet.y));
            let hand = on_feet + vec2(3.0, 10.0);
            let h = Hands {
                hand,
                back: hand,
                head: on_feet,
                arm: 0.0,
                time,
                hat: who.hat,
                float: None,
                tip: None,
            };
            acts::wear(&mut r, at, w, &h);
        }
        if let Some((cause, _)) = more.ail {
            let brow = floor + vec2(HEAD_AT * l.dir, -11.0);
            super::ailing::about(&mut self.world, at, cause, (brow, l.dir), (time, k.id));
        }
    }

    /// Somebody's lantern with its foot at `foot`. `burns` is how brightly, `whole` how much of it
    /// is still there.
    pub(super) fn lantern(&mut self, at: &Atlas, foot: Vec2, burns: f32, whole: f32) {
        let mut s = Sheet::new(foot);
        s.stamp(0, &LANTERN, vec2(3.0, 10.0), (foot, 0.0), 1.0, 1.0);
        let tone = |letter: u8| match letter {
            b'I' => [120, 124, 142],
            b'G' => [214, 164, 74],
            b'g' => [150, 104, 56],
            b'j' => [70, 74, 96],
            _ => mix([52, 58, 82], [150, 104, 66], burns),
        };
        s.draw(&mut self.world, at, Look::default(), |(x, y)| {
            let own = |c: Option<(u8, u8)>| c.map(|c| tone(c.1));
            let c = own(s.get((x, y))).or_else(|| {
                let next = BESIDE.iter().find_map(|d| own(s.get((x + d.0, y + d.1))));
                next.map(|c| mix(c, OUTLINE, 0.78))
            });
            c.filter(|_| Sheet::holds((x, y), whole)).map(|c| [c[0], c[1], c[2], 255])
        });
    }

    /// Somebody who cannot get up. They raise an arm and wave, let it sink, and try again.
    pub(super) fn fallen(&mut self, at: &Atlas, k: &Kin, more: &More, feet: Vec2, time: f32) {
        let own = (hash2(k.id as i32, 29) % 100) as f32 / 100.0;
        let t = (time * (0.9 + own * 0.2) + own * 7.0) % 3.6;
        let raised = smooth(t / 0.45) * (1.0 - smooth((t - 2.3) / 0.6));
        let wave = (t * 7.5).sin() * 0.32 * raised;
        let l = Lying {
            dir: f32::from(k.facing),
            hands: 1,
            breath: (time * 4.6 + own * TAU).sin() > 0.0,
            calls: Some(-FRAC_PI_2 * (1.0 + raised) + wave),
            pale: 0.25,
            ..Default::default()
        };
        self.lying(at, k, more, feet, &l, time);
    }

    /// Somebody asleep, in the bed at their feet or on the bare floor.
    pub(super) fn sleeper(&mut self, at: &Atlas, k: &Kin, act: &Act, feet: Vec2, bed: bool, time: f32) {
        // The pillow is on the left.
        let dir = if bed { 1.0 } else { f32::from(k.facing) };
        let own = (hash2(k.id as i32, 23) % 100) as f32 / 100.0;
        let breath = (time * (1.3 + own * 0.4) + own * TAU).sin();
        let l = Lying {
            dir,
            // Everyone has their own way to sleep.
            hands: (own * 3.0) as usize,
            breath: breath > 0.1,
            high: if bed { BED } else { 0.0 },
            cloth: act.more.tended,
            ..Default::default()
        };
        let mid = feet + vec2(act.jitter, 0.0);
        self.lying(at, k, &act.more, mid, &l, time);
        if bed {
            self.blanket(at, k.tile(), breath > 0.1, 1.0);
        }
        // Little z's drifting up, each a bit bigger than the last.
        let nose = mid + vec2((HEAD_AT + 2.0) * dir, -14.0 - l.high);
        for i in 0..2 {
            let z = (time * 0.6 + k.id as f32 * 0.3 + i as f32 * 0.5).fract();
            let p = (nose + vec2(z * 6.0, -z * 14.0)).round();
            let a = (255.0 * (1.0 - z) * (z * 5.0).min(1.0)) as u8;
            letter_z(&mut self.world, at.white, p, if z > 0.5 { 4.0 } else { 3.0 }, [200, 210, 255, a]);
        }
    }

    /// The blanket of the bed at `p`, up to the belt of whoever lies in it. `full` is how much of
    /// them there is under it.
    pub(super) fn blanket(&mut self, at: &Atlas, (x, y): (i32, i32), breath: bool, full: f32) {
        let beds = &at.objects[tile::BED as usize];
        let s = beds[hash2(x, y) as usize % beds.len()];
        let (left, floor) = (x as f32 * PX - 6.0, (y + 1) as f32 * PX);
        let up = f32::from(u8::from(breath));
        for (sx, wide, high) in [(10, 3, 14.0 + up), (13, 11, 13.0)] {
            let top = (9.0 + (high - 9.0) * full).round();
            let x = left + f32::from(sx) + 3.0 * full.round();
            let look = Look::default();
            self.world.rect(s.sub(sx, 7, wide, 5), x, floor - top, f32::from(wide), top - 3.0, look);
        }
    }
}

/// How a soul holds itself.
pub(super) struct Spirit<'a> {
    pub pose: Pose,
    pub dir: f32,
    pub face: Face,
    /// The hat, lifted from the head by this much.
    pub hat: Vec2,
    /// What they had on against the weather.
    pub worn: u8,
    /// What its white leans to.
    pub pale: Rgb,
    /// How clearly it is there, and how dark the rim round it is.
    pub there: f32,
    pub rim: f32,
    /// How clear the lines inside it are.
    pub lines: f32,
    /// How much is left at a height of the world, in pixels.
    pub whole: &'a dyn Fn(f32) -> f32,
}
/// The dark that keeps a soul readable on bright ground, and the lines inside it.
pub(super) const RIM: Rgb = [18, 26, 58];
const LINE: Rgb = [58, 78, 146];
/// The parts of a soul, each over the one before. The letters of its train say how far down they
/// are instead, 0 to 255.
const TRAIN: u8 = 0;
const BACK: u8 = 1;
const BODY: u8 = 2;
const FACE: u8 = 3;
const HAT: u8 = 4;
const NEAR: u8 = 5;

impl Frame {
    /// A soul: the person themselves in pale light, hat, beard and all. Its train is on the sheet
    /// already, and `hip` is where that begins. Gives back where the lamp on its hat is.
    pub(super) fn spirit(&mut self, at: &Atlas, k: &Kin, hip: Vec2, mut sheet: Sheet, s: &Spirit) -> Vec2 {
        let who = Outfit::of(k, s.worn);
        let (p, dir) = (&s.pose, s.dir);
        let turned = |v: Vec2, a: f32| Vec2::from_angle(a).rotate(v) * vec2(dir, 1.0);
        let arm = |sheet: &mut Sheet, part: u8, joint: Vec2, a: f32| {
            // Arms of light reach further the higher they go, or no hand would clear the head.
            let long = 1.0 + 0.6 * (0.1 - a.cos()).clamp(0.0, 1.0);
            let to = hip + turned(joint, p.tilt);
            sheet.stamp(part, &ARM, vec2(1.5, 1.0), (to, p.tilt + a), dir, long);
        };
        arm(&mut sheet, BACK, vec2(1.6, -7.0), p.arms[0]);
        sheet.stamp(BODY, &TRUNK, vec2(4.0, 8.0), (hip, p.tilt), dir, 1.0);
        let (neck, bent) = (hip + turned(vec2(0.6, -8.2), p.tilt), p.tilt + p.nod);
        let mut head = |pic: &Pic| sheet.stamp(FACE, pic, vec2(5.0, 8.0), (neck, bent), dir, 1.0);
        head(&HEAD);
        head(match s.face {
            Face::Shut => &EYES_SHUT,
            Face::Grin => &EYES_GLAD,
            _ => &EYES,
        });
        if let Some(b) = who.beard_no() {
            head(&BEARDS[b]);
        }
        let (pic, own) = who.hat_pic();
        let brow = neck + turned(vec2(0.6, -6.4) + s.hat, bent);
        sheet.stamp(HAT, pic, own, (brow, bent), dir, 1.0);
        arm(&mut sheet, NEAR, vec2(-1.6, -6.6), p.arms[1]);

        let dyes = Dyes::of(k, &who);
        let color = |(part, letter): (u8, u8)| {
            if part == TRAIN {
                return mix(mix(who.shirt, s.pale, 0.72), s.pale, f32::from(letter) / 160.0);
            }
            if letter == b'e' {
                return [38, 50, 104];
            }
            let (c, step) = dyes.base(letter);
            let own =
                if matches!(letter, b'S' | b's' | b'x' | b'F' | b'f') { s.pale } else { mix(c, s.pale, 0.6) };
            let deep = 0.16 * 2usize.saturating_sub(step) as f32 + if part == BACK { 0.12 } else { 0.0 };
            mix(mix(own, LINE, deep), [255; 3], 0.2 * step.saturating_sub(2) as f32)
        };
        let left = |c: (i32, i32)| Sheet::holds(c, (s.whole)(sheet.zero.y + c.1 as f32));
        let thin = |cell: (u8, u8), by: f32| {
            if cell.0 == TRAIN { (1.0 - f32::from(cell.1) / 255.0).powf(by) } else { 1.0 }
        };
        // Round it a dark rim, then the figure with a bright edge and clear lines inside.
        let look = Look { white: 1.0, ..Default::default() };
        sheet.draw(&mut self.glow, at, look, |c| {
            if sheet.get(c).is_some() || !left(c) {
                return None;
            }
            let near = BESIDE.iter().filter_map(|d| sheet.get((c.0 + d.0, c.1 + d.1)));
            let k = near.map(|c| thin(c, 1.2)).fold(0.0, f32::max);
            Some([RIM[0], RIM[1], RIM[2], (k * s.rim * s.there * 255.0) as u8])
        });
        sheet.draw(&mut self.glow, at, look, |c| {
            let cell = sheet.get(c).filter(|_| left(c))?;
            let near = BESIDE.map(|d| sheet.get((c.0 + d.0, c.1 + d.1)));
            let over = near.iter().flatten().any(|n| n.0 > cell.0 && n.0 != BACK);
            let own = color(cell);
            let own = match cell.0 {
                TRAIN if over => mix(own, LINE, 0.45 * s.lines),
                TRAIN => own,
                _ if over => mix(own, LINE, 0.8 * s.lines),
                _ if near.iter().any(Option::is_none) => mix(own, [255; 3], 0.75),
                _ => own,
            };
            Some([own[0], own[1], own[2], (thin(cell, 0.6) * 0.94 * s.there * 255.0) as u8])
        });
        brow + turned(vec2(5.5, -2.0), bent)
    }
}

#[cfg(test)]
mod tests {
    use super::super::arrive::STAND;
    use super::*;
    use crate::sim::db::find_item;
    use crate::sim::game::Game;

    fn people() -> Vec<Kin> {
        let k = Game::new(8).kin[0].clone();
        let garbs = [None, Some("garb_hide"), Some("garb_moth"), Some("garb_steel")];
        let one = |n: i32| {
            let mut k = k.clone();
            (k.look, k.role) = (hash2(n, 71), Role::ALL[n as usize % 5]);
            k.gear.garb = garbs[n as usize / 5 % 4].map(find_item);
            k
        };
        (0..120).map(one).collect()
    }
    fn ghost(dir: f32) -> Spirit<'static> {
        Spirit {
            pose: STAND,
            dir,
            face: Face::Open,
            hat: Vec2::ZERO,
            worn: 0,
            pale: [255; 3],
            there: 1.0,
            rim: 0.0,
            lines: 1.0,
            whole: &|_| 1.0,
        }
    }

    /// Whatever somebody wears, they lie down in it as a figure and not as a block, on the floor
    /// and with the hat beside the head. Their soul stands, and its lamp looks ahead.
    #[test]
    fn everyone_can_lie_down_and_everyone_has_a_soul() {
        let at = Atlas::build();
        for (n, k) in people().iter().enumerate() {
            let more = More { worn: [0, COAT | WARM_HAT, STRAW_HAT][n % 3], ..More::default() };
            for dir in [1.0, -1.0] {
                let size = |hat: f32| {
                    let mut f = Frame::default();
                    let l = Lying { dir, hat, ..Default::default() };
                    f.lying(&at, k, &more, Vec2::ZERO, &l, 0.0);
                    f.world.bounds()
                };
                let (lo, hi) = size(1.0);
                assert!((hi.x - lo.x) > 3.0 * (hi.y - lo.y), "{n}: {lo} to {hi}");
                assert!((0.0..=1.0).contains(&hi.y), "{n}: they lie on the floor, {hi}");
                let far = if dir > 0.0 { -lo.x } else { hi.x };
                assert!((-REACH.0 - 2.0..=-REACH.0 + 1.0).contains(&far), "{n}: the hat reaches to {far}");

                let mut f = Frame::default();
                let ghost = Spirit { worn: more.worn, ..ghost(dir) };
                let lamp = f.spirit(&at, k, Vec2::ZERO, Sheet::new(Vec2::ZERO), &ghost);
                let (lo, hi) = f.glow.bounds();
                assert!(hi.y - lo.y > 1.3 * (hi.x - lo.x), "{n}: a soul stands, {lo} to {hi}");
                assert!(lamp.x * dir > 3.0 && lamp.y < lo.y + 8.0, "{n}: its lamp is at {lamp}");
            }
        }
    }

    /// Asleep in a bed the head is on the pillow, whichever way they came to it. On the ground they
    /// lie the way they were facing from, and nobody sleeps on their feet.
    #[test]
    fn a_head_belongs_on_the_pillow() {
        let at = Atlas::build();
        let mut k = people()[7].clone();
        k.body.pos = vec2(0.5, 1.0);
        let feet = k.body.pos * PX;
        for facing in [1, -1] {
            k.facing = facing;
            for bed in [true, false] {
                let mut f = Frame::default();
                f.sleeper(&at, &k, &Act::default(), feet, bed, 0.0);
                // The hat stands behind the head, and is what reaches furthest.
                let (lo, hi) = f.world.bounds();
                let (left, right) = (feet.x - lo.x, hi.x - feet.x);
                let on_the_left = left > right + 6.0;
                assert_eq!(on_the_left, bed || facing > 0, "bed {bed}, facing {facing}: {left} and {right}");
                assert!(left + right > 36.0, "bed {bed}, facing {facing}: only {} wide", left + right);
            }
        }
    }

    /// One knows them again: hardly two souls look alike.
    #[test]
    fn a_soul_is_somebody() {
        let at = Atlas::build();
        let draw = |k: &Kin| {
            let mut f = Frame::default();
            f.spirit(&at, k, Vec2::ZERO, Sheet::new(Vec2::ZERO), &ghost(1.0));
            f.glow.0
        };
        let all: Vec<_> = people().iter().map(draw).collect();
        let same = |i: usize| {
            all[..i]
                .iter()
                .any(|a| bytemuck::cast_slice::<_, u8>(a) == bytemuck::cast_slice::<_, u8>(&all[i]))
        };
        let twins = (0..all.len()).filter(|i| same(*i)).count();
        assert!(twins < 4, "{twins} of {} look like somebody else", all.len());
    }
}
