//! Title screen, pause menu, settings, help and the ending.
use super::pen::*;
use crate::sim::game::Game;
use crate::sim::songs::Song;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub master: f32,
    pub sfx: f32,
    pub music: f32,
    pub shake: f32,
    /// How strongly the Hush may drain colour.
    pub drain: f32,
    pub flashes: bool,
    pub fullscreen: bool,
    pub zoom: f32,
    pub fps: bool,
    /// Key prompts that teach while playing.
    pub hints: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Settings {
            master: 0.8,
            sfx: 0.9,
            music: 0.45,
            shake: 1.0,
            drain: 1.0,
            flashes: true,
            fullscreen: false,
            zoom: 0.5,
            fps: false,
            hints: true,
        }
    }
}
impl Settings {
    fn path() -> std::path::PathBuf {
        crate::sim::save::dir().join("settings.ron")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| ron::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(s) = ron::to_string(self)
            && let Err(e) = crate::sim::save::write_atomic(&Self::path(), s.as_bytes())
        {
            eprintln!("could not save settings: {e}");
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    Title,
    Worlds,
    NewWorld,
    Pause,
    Settings,
    Help,
    Ending,
}

/// A save slot as shown in the list.
#[derive(Clone)]
pub struct SlotInfo {
    pub name: String,
    pub detail: String,
    pub broken: bool,
}

pub enum Act {
    Go(Menu),
    Back,
    Resume,
    Load(usize),
    Create { slot: usize, seed: String },
    Delete(usize),
    Settings,
    ExportSaga,
    Carry(usize),
    ToTitle,
    Quit,
}

#[derive(Default)]
pub struct MenuState {
    pub slots: Vec<Option<SlotInfo>>,
    pub slot: usize,
    pub seed: String,
    /// The seed box has the keyboard.
    pub focus: bool,
    confirm: Option<usize>,
    pub carried: Option<Song>,
    pub note: String,
    scroll: f32,
}

impl MenuState {
    fn carried_path() -> std::path::PathBuf {
        crate::sim::save::dir().join("carried.ron")
    }
    /// A carried song waits on disk until a new world takes it.
    pub fn load() -> Self {
        let carried = std::fs::read_to_string(Self::carried_path()).ok().and_then(|s| ron::from_str(&s).ok());
        Self { carried, ..Self::default() }
    }
    pub fn save_carried(&self) {
        let p = Self::carried_path();
        let done = match &self.carried {
            Some(s) => ron::to_string(s)
                .map_err(std::io::Error::other)
                .and_then(|t| crate::sim::save::write_atomic(&p, t.as_bytes())),
            None if p.exists() => std::fs::remove_file(&p),
            None => Ok(()),
        };
        if let Err(e) = done {
            eprintln!("could not save the carried song: {e}");
        }
    }
}

/// "1 song", "2 songs".
fn count(n: u32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

pub const SLOTS: usize = 4;

/// Two words, so a rolled seed is easy to say out loud and share.
pub fn random_seed() -> String {
    const A: [&str; 16] = [
        "amber", "hollow", "quiet", "copper", "mossy", "deep", "ringing", "frost", "ember", "lantern", "old",
        "silver", "crooked", "drowned", "sleepy", "thunder",
    ];
    const B: [&str; 16] = [
        "bell", "stair", "root", "hearth", "vein", "choir", "hill", "barrow", "spring", "gate", "hymn",
        "warren", "moth", "kettle", "anvil", "echo",
    ];
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos());
    let n = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32;
    format!("{} {}", A[(n & 15) as usize], B[(n >> 4 & 15) as usize])
}

/// A die face with `n` pips.
fn die(p: &mut Pen, c: glam::Vec2, n: u32) {
    let r = rect(c.x - 13.0, c.y - 13.0, 26.0, 26.0);
    p.solid(r, INK);
    p.border(r, 2.0, [190, 170, 150, 255]);
    let at = |i: f32, j: f32| (c.x - 2.0 + i * 7.0, c.y - 2.0 + j * 7.0);
    let pips: &[(f32, f32)] = match n {
        1 => &[(0.0, 0.0)],
        2 => &[(-1.0, -1.0), (1.0, 1.0)],
        3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
        4 => &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)],
        5 => &[(-1.0, -1.0), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
        _ => &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
    };
    for (i, j) in pips {
        let (x, y) = at(*i, *j);
        p.solid(rect(x, y, 4.0, 4.0), [40, 28, 44]);
    }
}

/// Keys and what they do, shown in How to play and the Almanac.
pub const CONTROLS: [(&str, &str); 16] = [
    ("A D, W S", "Move; climb any wall by holding towards it"),
    ("Space", "Jump. From a wall, jump away"),
    ("Left mouse", "Dig, chop, strike, place what you hold"),
    ("Right mouse", "Use things; place or dig background walls"),
    ("1 to 0, wheel", "Choose what you hold"),
    ("Q", "Call: light up ore and hidden places"),
    ("E", "Use: hearth, stations, doors, Kin, bells"),
    ("H (hold)", "Homeward Hymn: home, or travel from home"),
    ("B", "Plan digging and building for the Kin"),
    ("C / Tab", "Pack, crafting and Stores"),
    ("K", "Kin: jobs, roles, gear, newcomers, rally"),
    ("T  M  J", "Songs, map, saga"),
    ("L", "Almanac: everything about this world"),
    ("Double-tap A/D", "Dash, with the right charm"),
    ("Shift", "Dash. Shift-click: make ten, take one"),
    ("Esc", "Close, pause"),
];

fn column(p: &mut Pen, y: f32, items: &[(&str, bool)]) -> Option<usize> {
    let mut hit = None;
    for (i, (n, on)) in items.iter().enumerate() {
        if p.button(rect(p.w * 0.5 - 130.0, y + i as f32 * 48.0, 260.0, 40.0), n, *on) {
            hit = Some(i);
        }
    }
    hit
}

pub fn draw(p: &mut Pen, m: Menu, st: &mut MenuState, set: &mut Settings, g: &Game) -> Option<Act> {
    p.over = true;
    let cx = p.w * 0.5;
    match m {
        Menu::Title => {
            p.centered(cx, p.h * 0.16, 70.0, "CAVARIA", [255, 214, 130, 255]);
            p.centered(
                cx,
                p.h * 0.16 + 76.0,
                20.0,
                "The mountain is listening. Give it something worth hearing.",
                [244, 234, 214, 255],
            );
            let any = st.slots.iter().flatten().any(|s| !s.broken);
            let label = if any { "Continue" } else { "Begin" };
            match column(
                p,
                p.h * 0.46,
                &[(label, true), ("Settings", true), ("How to play", true), ("Quit", true)],
            ) {
                Some(0) if any => return Some(Act::Go(Menu::Worlds)),
                Some(0) => {
                    st.slot = 0;
                    return Some(Act::Go(Menu::NewWorld));
                }
                Some(1) => return Some(Act::Go(Menu::Settings)),
                Some(2) => return Some(Act::Go(Menu::Help)),
                Some(3) => return Some(Act::Quit),
                _ => {}
            }
        }
        Menu::Worlds => {
            let f = rect(cx - 330.0, p.h * 0.5 - 220.0, 660.0, 440.0);
            p.panel(f);
            p.text(f.x + 24.0, f.y + 14.0, 40.0, "Mountains", GOLD);
            for i in 0..SLOTS {
                let y = f.y + 74.0 + i as f32 * 74.0;
                let r = rect(f.x + 24.0, y, 612.0, 66.0);
                p.fill(r, [36, 29, 52, 255]);
                match st.slots.get(i).cloned().flatten() {
                    Some(s) => {
                        p.text(r.x + 16.0, r.y + 10.0, 20.0, &s.name, if s.broken { BAD } else { INK });
                        p.text(r.x + 16.0, r.y + 32.0, 20.0, &s.detail, DIM);
                        if p.button(rect(r.x + 380.0, r.y + 15.0, 110.0, 36.0), "Enter", !s.broken) {
                            return Some(Act::Load(i));
                        }
                        let sure = st.confirm == Some(i);
                        if p.button(
                            rect(r.x + 498.0, r.y + 15.0, 102.0, 36.0),
                            if sure { "Sure?" } else { "Delete" },
                            true,
                        ) {
                            if sure {
                                st.confirm = None;
                                return Some(Act::Delete(i));
                            }
                            st.confirm = Some(i);
                        }
                    }
                    None => {
                        p.text(r.x + 16.0, r.y + 22.0, 20.0, "An unheard mountain", DIM);
                        if p.button(rect(r.x + 380.0, r.y + 15.0, 220.0, 36.0), "New world", true) {
                            st.slot = i;
                            return Some(Act::Go(Menu::NewWorld));
                        }
                    }
                }
            }
            if p.button(rect(f.x + f.w - 144.0, f.y + f.h - 54.0, 120.0, 36.0), "Back", true) {
                return Some(Act::Back);
            }
        }
        Menu::NewWorld => {
            let f = rect(cx - 280.0, p.h * 0.5 - 170.0, 560.0, 340.0);
            p.panel(f);
            p.text(f.x + 24.0, f.y + 14.0, 40.0, "A new mountain", GOLD);
            p.para(f.x + 24.0, f.y + 62.0, 512.0, "Type a seed, or leave it empty and let chance decide. Every mountain has its own name, layers, climate and omen.", DIM);
            p.text(f.x + 24.0, f.y + 112.0, 20.0, "Seed", INK);
            let b = rect(f.x + 24.0, f.y + 136.0, 456.0, 40.0);
            p.field(b, &st.seed, "chance (leave empty)", &mut st.focus);
            let dice = rect(b.x + b.w + 8.0, b.y, 48.0, 40.0);
            let (h, c) = p.hit(dice);
            p.fill(dice, if h { [66, 52, 82, 255] } else { [40, 34, 52, 255] });
            p.border(dice, 2.0, if h { [255, 208, 120, 255] } else { [146, 110, 84, 255] });
            die(p, dice.center(), if h { (p.time * 6.0) as u32 % 6 + 1 } else { 5 });
            if h {
                p.tip("Roll a random seed", GOLD);
            }
            if c {
                st.seed = random_seed();
                st.focus = true;
            }
            p.text(f.x + 24.0, f.y + 182.0, 20.0, "Enter to begin · Esc to go back", DIM);
            if let Some(s) = &st.carried {
                p.text(
                    f.x + 24.0,
                    f.y + 218.0,
                    20.0,
                    &format!("You bring a song with you: \"{}\"", s.title),
                    s.theme.color(),
                );
            }
            if p.button(rect(f.x + 24.0, f.y + 270.0, 300.0, 44.0), "Begin", true) {
                return Some(Act::Create { slot: st.slot, seed: st.seed.clone() });
            }
            if p.button(rect(f.x + 416.0, f.y + 270.0, 120.0, 44.0), "Back", true) {
                return Some(Act::Back);
            }
        }
        Menu::Pause => {
            p.fill(rect(0.0, 0.0, p.w, p.h), [8, 5, 16, 150]);
            p.centered(cx, p.h * 0.18, 40.0, &g.world.name, [255, 214, 130, 255]);
            let (o, t) = g.world.omen.text();
            p.centered(cx, p.h * 0.18 + 46.0, 20.0, &format!("{o}: {t}"), [244, 234, 214, 255]);
            let mut items = vec![
                ("Resume", true),
                ("How to play", true),
                ("Settings", true),
                ("Write the saga to a file", true),
                ("Save and leave", true),
            ];
            if g.ended {
                items.push(("Choose a song to carry", true));
            }
            match column(p, p.h * 0.36, &items) {
                Some(0) => return Some(Act::Resume),
                Some(1) => return Some(Act::Go(Menu::Help)),
                Some(2) => return Some(Act::Go(Menu::Settings)),
                Some(3) => return Some(Act::ExportSaga),
                Some(4) => return Some(Act::ToTitle),
                Some(5) => return Some(Act::Go(Menu::Ending)),
                _ => {}
            }
            let y = p.h * 0.36 + 10.0 + items.len() as f32 * 48.0;
            for (i, l) in p.wrap(&st.note, p.w - 80.0, 20.0).iter().enumerate() {
                p.centered(cx, y + i as f32 * 20.0, 20.0, l, [166, 224, 140, 255]);
            }
        }
        Menu::Settings => {
            p.fill(rect(0.0, 0.0, p.w, p.h), [8, 5, 16, 150]);
            let f = rect(cx - 300.0, p.h * 0.5 - 240.0, 600.0, 480.0);
            p.panel(f);
            p.text(f.x + 24.0, f.y + 14.0, 40.0, "Settings", GOLD);
            let mut ch = false;
            let row = |i: f32| rect(f.x + 32.0, f.y + 74.0 + i * 36.0, 536.0, 26.0);
            ch |= p.slider(row(0.0), "Volume", &mut set.master);
            ch |= p.slider(row(1.0), "Sounds", &mut set.sfx);
            ch |= p.slider(row(2.0), "Music and songs", &mut set.music);
            ch |= p.slider(row(3.0), "View distance", &mut set.zoom);
            ch |= p.slider(row(4.0), "Screen shake", &mut set.shake);
            ch |= p.slider(row(5.0), "Colour drained by the Hush", &mut set.drain);
            ch |= p.toggle(row(6.0), "Flashes", &mut set.flashes);
            ch |= p.toggle(row(7.0), "Fullscreen", &mut set.fullscreen);
            ch |= p.toggle(row(8.0), "Show frame rate", &mut set.fps);
            ch |= p.toggle(row(9.0), "Hints while playing", &mut set.hints);
            if p.button(rect(f.x + f.w - 150.0, f.y + f.h - 56.0, 120.0, 38.0), "Done", true) {
                return Some(Act::Back);
            }
            if ch {
                return Some(Act::Settings);
            }
        }
        Menu::Help => {
            p.fill(rect(0.0, 0.0, p.w, p.h), [8, 5, 16, 150]);
            let f = rect(cx - 480.0, p.h * 0.5 - 290.0, 960.0, 580.0);
            p.panel(f);
            p.text(f.x + 24.0, f.y + 14.0, 40.0, "How to play", GOLD);
            for (i, (k, d)) in CONTROLS.iter().enumerate() {
                let y = f.y + 68.0 + i as f32 * 24.0;
                p.text(f.x + 24.0, y, 20.0, k, TEAL);
                p.text(f.x + 180.0, y, 20.0, d, INK);
            }
            let x = f.x + 580.0;
            let mut y = f.y + 68.0;
            for (h, t) in [
                (
                    "First steps",
                    "Hold left mouse on a tree for wood. Make planks, then a Workbench, in the Pack (C).",
                ),
                ("Listen", "Noise wakes things and raises the Stir. Quiet lets it settle."),
                (
                    "Deeds and songs",
                    "What really happens becomes a Deed. Weave Deeds at the Hearth into songs that ring bells.",
                ),
                (
                    "The Kin",
                    "Set roles and jobs on the Kin panel (K). Newcomers join when there is a bed and food.",
                ),
                (
                    "Dimmers and the Hush",
                    "Thieves raid from Day 2, Hush Tides from night 3. The sky corner warns you.",
                ),
                ("Lost?", "The Almanac (L) answers everything else."),
            ] {
                p.text(x, y, 20.0, h, GOLD);
                y = p.para(x, y + 20.0, 356.0, t, INK) + 8.0;
            }
            if p.button(rect(f.x + f.w - 150.0, f.y + f.h - 56.0, 120.0, 38.0), "Back", true) {
                return Some(Act::Back);
            }
        }
        Menu::Ending => {
            p.fill(rect(0.0, 0.0, p.w, p.h), [8, 5, 16, 170]);
            let f = rect(cx - 400.0, p.h * 0.5 - 290.0, 800.0, 580.0);
            p.panel(f);
            p.centered(cx, f.y + 14.0, 40.0, "The mountain remembers", [255, 214, 130, 255]);
            let s = &g.stats;
            p.para(f.x + 30.0, f.y + 66.0, 740.0, "The Heartbell rang, and one by one the others answered. Colour is coming back to the deep places. Somewhere above, the Kin are already arguing about the second verse.", INK);
            let line = format!(
                "{} · {} · {} Kin · {} broken · {} rescued · {} held · deepest {} fathoms",
                count(g.day, "day"),
                count(g.songs.len() as u32, "song"),
                g.kin.len(),
                count(s.broken, "tile"),
                s.rescued,
                count(s.tides, "tide"),
                s.max_depth
            );
            p.para(f.x + 30.0, f.y + 136.0, 740.0, &line, TEAL);
            p.text(f.x + 30.0, f.y + 190.0, 20.0, "Choose one song to carry to your next mountain:", GOLD);
            let v = rect(f.x + 30.0, f.y + 218.0, 740.0, 250.0);
            p.scroll(v, g.songs.len() as f32 * 36.0, &mut st.scroll);
            for (i, q) in g.songs.iter().enumerate() {
                let y = v.y + i as f32 * 36.0 - st.scroll;
                if y < v.y - 1.0 || y + 36.0 > v.y + v.h + 1.0 {
                    continue;
                }
                let r = rect(v.x, y, v.w - 12.0, 32.0);
                let (h, c) = p.hit(r);
                let on = st.carried.as_ref().is_some_and(|c| c.seed == q.seed);
                p.fill(
                    r,
                    if on {
                        [112, 76, 62, 255]
                    } else if h {
                        [56, 44, 70, 255]
                    } else {
                        [36, 29, 52, 255]
                    },
                );
                p.text(r.x + 12.0, r.y + 5.0, 20.0, &q.title, INK);
                p.right(
                    r.x + r.w - 12.0,
                    r.y + 5.0,
                    20.0,
                    &format!("{} {}", q.theme.label(), q.power),
                    q.theme.color(),
                );
                if c {
                    return Some(Act::Carry(i));
                }
            }
            if p.button(rect(f.x + 30.0, f.y + 524.0, 230.0, 38.0), "Stay a while", true) {
                return Some(Act::Resume);
            }
            if p.button(rect(f.x + 285.0, f.y + 524.0, 230.0, 38.0), "Write the saga", true) {
                return Some(Act::ExportSaga);
            }
            if p.button(rect(f.x + 540.0, f.y + 524.0, 230.0, 38.0), "Save and leave", true) {
                return Some(Act::ToTitle);
            }
            p.text(f.x + 30.0, f.y + 484.0, 20.0, &st.note, GOOD);
        }
    }
    None
}
