//! Title screen, worlds, new world, loading, pause menu, settings and help.
use super::lang::Lang;
use super::pen::{BAD, DIM, GOLD, INK, Pen, Rect, Rgb, TEAL, rect};
use super::servers::{self, ConnView, Form, Servers};
use crate::gfx::glimpse::{Glimpses, H, HORIZON, Home, W};
use crate::sim::game::Game;
use crate::sim::worldgen::{Preview, preview};
use glam::{Vec2, vec2};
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
    /// The name others see in multiplayer.
    pub player: String,
    /// Key prompts that teach while playing.
    pub hints: bool,
    /// Say what to do about a big fish, whatever the number of fights so far. The first few always do.
    pub fishing_tips: bool,
    pub fights: u32,
    /// The code of the language, see `ui::lang`.
    pub lang: String,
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
            player: String::new(),
            hints: true,
            fishing_tips: false,
            fights: 0,
            lang: Lang::ENGLISH.code().to_string(),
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
    /// The world is being made or read on another thread.
    Loading,
    Multiplayer,
    /// Add, edit or connect directly to a server.
    ServerForm,
    Connecting,
    Pause,
    Settings,
    Help,
}

/// A save slot as shown in the list.
#[derive(Clone)]
pub struct SlotInfo {
    pub name: String,
    pub detail: String,
    pub broken: bool,
    /// The surface around home and the days since the world began, for the little picture.
    pub land: Option<Preview>,
    pub date: u32,
    /// When it was last saved, in seconds; the newest is the one Continue opens.
    pub stamp: u64,
}
impl SlotInfo {
    /// The small line under its name. `used`: a keeper's commands helped along (sim/talk.rs).
    pub fn line(lang: Lang, day: u32, kin: usize, seals: usize, used: bool) -> String {
        let used = if used { "  ·  Commands used" } else { "" };
        let line = "Day {day}  ·  {kin} Kin  ·  {seals} of 5 seals";
        lang.fill(line, &[("day", &day), ("kin", &kin), ("seals", &seals)]) + lang.tr(used)
    }
}

/// Which text box has the keyboard on the New World screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Name,
    Seed,
    ServerName,
    Address,
    Player,
}

/// Keys the menus care about this frame, gathered by the client.
#[derive(Clone, Copy, Default, Debug)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub enter: bool,
    pub tab: bool,
    /// The pointer moved: only then does hovering take the selection from the keys.
    pub moved: bool,
}

/// How far along the world being prepared is, for the loading screen.
#[derive(Clone, Default)]
pub struct LoadView {
    pub name: String,
    pub t: f32,
    pub ready: bool,
    /// The bar as drawn: it eases towards the truth so it never jumps or stalls.
    pub k: f32,
}

pub enum Act {
    Go(Menu),
    Back,
    Resume,
    Load(usize),
    Create {
        slot: usize,
        seed: String,
        name: String,
    },
    /// The one door to multiplayer: the client hands this to the network.
    Join {
        name: String,
        addr: String,
        player: String,
        /// Add it to the server list when it is not there yet.
        keep: bool,
    },
    Delete(usize),
    Settings,
    /// The language was changed.
    Language,
    ToTitle,
    Quit,
}

#[derive(Default)]
pub struct MenuState {
    pub slots: Vec<Option<SlotInfo>>,
    pub slot: usize,
    pub seed: String,
    pub name: String,
    pub focus: Option<Field>,
    confirm: Option<usize>,
    pub note: String,
    /// The highlighted row of the open menu.
    pub sel: usize,
    pub nav: Nav,
    /// The selection moved this frame: the client answers with a tick.
    pub ticked: bool,
    pub load: LoadView,
    /// The seed the preview was made for, and the preview.
    seen: Option<(String, Preview)>,
    /// What lies behind the homes that are shown.
    pub glimpses: Glimpses,
    pub servers: Servers,
    pub servers_changed: bool,
    /// How the servers in the list are doing.
    pub watch: servers::Watch,
    pub form: Form,
    pub conn: ConnView,
    /// The player name being typed; kept in the settings.
    pub player: String,
    pub(super) mscroll: f32,
    /// When and on which server row the last click landed, for double-clicks.
    pub(super) last_click: (f32, usize),
}

impl MenuState {
    pub fn load() -> Self {
        Self { servers: Servers::load(), ..Self::default() }
    }
    /// The world Continue opens: the one played last.
    pub fn last(&self) -> Option<usize> {
        let ok = |(i, s): (usize, &Option<SlotInfo>)| s.as_ref().filter(|s| !s.broken).map(|s| (s.stamp, i));
        self.slots.iter().enumerate().filter_map(ok).max().map(|(_, i)| i)
    }
    pub fn free_slot(&self) -> Option<usize> {
        (0..SLOTS).find(|i| self.slots.get(*i).is_none_or(Option::is_none))
    }
    /// Gets the New World screen ready: a fresh rolled seed, so there is a world to look at.
    pub fn new_world(&mut self, slot: usize) {
        self.slot = slot;
        self.seed = random_seed();
        self.name.clear();
        self.focus = None;
    }
    fn preview(&mut self) -> Option<&Preview> {
        let seed = self.seed.trim();
        if seed.is_empty() {
            return None;
        }
        if self.seen.as_ref().is_none_or(|(s, _)| s != seed) {
            self.seen = Some((seed.to_string(), preview(crate::client::parse_seed(seed))));
        }
        self.seen.as_ref().map(|(_, p)| p)
    }
}

pub const SLOTS: usize = 4;

/// A random seed, as Minecraft and Terraria do: a whole 64-bit number. Type anything instead to
/// pick a world on purpose (words are turned into a number).
pub fn random_seed() -> String {
    random_u64().to_string()
}

/// A fresh random number on every call. The standard library seeds each `RandomState` from the
/// operating system's randomness; the clock and a counter are mixed in so two rolls in the same
/// instant still differ.
pub fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static ROLLS: AtomicU64 = AtomicU64::new(0);
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    h.write_u128(t);
    h.write_u64(ROLLS.fetch_add(1, Ordering::Relaxed));
    h.write_u32(std::process::id());
    h.finish()
}

/// A die face with `n` pips, `k` units to a pip.
fn die(p: &mut Pen, c: Vec2, n: u32, hot: bool) {
    let r = rect(c.x - 14.0, c.y - 14.0, 28.0, 28.0);
    p.solid(r, [16, 10, 18]);
    p.solid(r.inset(2.0), if hot { [255, 240, 214] } else { [226, 214, 196] });
    p.solid(
        rect(r.x + 2.0, r.y + r.h - 6.0, r.w - 4.0, 4.0),
        if hot { [222, 196, 160] } else { [178, 164, 150] },
    );
    let at = |i: f32, j: f32| (c.x - 2.0 + i * 7.0, c.y - 3.0 + j * 7.0);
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
        p.solid(rect(x, y, 4.0, 4.0), [58, 28, 34]);
    }
}

/// Keys and what they do, shown in How to play and the Almanac.
pub const CONTROLS: [(&str, &str); 20] = [
    ("A D, W S", "Move. Hold towards a wall to climb it"),
    ("Space", "Jump. From a wall, jump away"),
    ("Left mouse", "Dig, chop, strike, place what you hold"),
    ("Right mouse", "Use things, place or dig background walls"),
    ("1 to 0, wheel", "Choose what you hold"),
    ("Q", "Call: light up ore and hidden places"),
    ("E", "Use: campfire, stations, doors, Kin, shrines"),
    ("X", "Say not now when a Kin asks for something"),
    ("H (hold)", "Go home, or travel from home"),
    ("B", "Plan digging and building for the Kin"),
    ("C", "Pack, crafting and Stores"),
    ("Tab, Alt+click", "Steer another Kin: the next one, or the one you click"),
    ("K", "Kin: jobs, roles, gear, newcomers, rally"),
    ("T  M", "Colony and map"),
    ("L", "Almanac: everything about this world"),
    ("Enter, /", "Talk to everybody, or type a command"),
    ("Double-tap A/D", "Dash, with the right charm"),
    ("Shift", "Dash. Shift-click: make ten, take one"),
    ("Esc", "Close, pause"),
    ("F3", "Show the frame rate"),
];

// ---- the look --------------------------------------------------------------------------------

/// The wordmark, at a whole number of screen pixels per art pixel so it stays crisp.
fn logo(p: &mut Pen, cx: f32, y: f32) -> f32 {
    let spr = p.at.logo;
    let k = ((p.w * p.s * 0.5) / f32::from(spr.w)).floor().clamp(2.0, 12.0);
    let (w, h) = (f32::from(spr.w) * k / p.s, f32::from(spr.h) * k / p.s);
    let x = ((cx - w * 0.5) * p.s).round() / p.s;
    p.glow(vec2(cx, y + h * 0.5), w * 0.62, [255, 160, 70, 46]);
    p.sprite(spr, rect(x, y, w, h), crate::gfx::renderer::Look::default());
    y + h
}

/// The world behind the title: darkened top and bottom so the words stand out.
fn veil(p: &mut Pen, deep: bool) {
    let (w, h) = (p.w, p.h);
    if deep {
        p.fill(rect(0.0, 0.0, w, h), [10, 6, 16, 150]);
    }
    p.gradient(rect(0.0, 0.0, w, h * 0.32), [10, 6, 16, 170], [10, 6, 16, 0]);
    p.gradient(rect(0.0, h * 0.55, w, h * 0.45), [10, 6, 16, 0], [10, 6, 16, 235]);
}

/// Pixel arrows either side of the selected row, pointing in.
fn marks(p: &mut Pen, r: Rect) {
    let y = (r.y + r.h * 0.5 - 2.0).round();
    for (x, d) in [(r.x - 14.0, -1.0), (r.x + r.w + 14.0, 1.0)] {
        for (i, s) in [2.0f32, 6.0, 10.0, 14.0].into_iter().enumerate() {
            let xx = x + d * i as f32 * 3.0 - if d < 0.0 { 3.0 } else { 0.0 };
            p.solid(rect(xx - 1.0, y - s * 0.5 - 1.0, 5.0, s + 2.0), [34, 16, 22]);
        }
        for (i, s) in [2.0f32, 6.0, 10.0, 14.0].into_iter().enumerate() {
            let xx = x + d * i as f32 * 3.0 - if d < 0.0 { 3.0 } else { 0.0 };
            p.solid(rect(xx, y - s * 0.5, 3.0, s), [255, 208, 120]);
        }
    }
}

/// A column of big buttons, driven by pointer and keys alike. Returns the chosen row.
fn list(p: &mut Pen, st: &mut MenuState, cx: f32, y: f32, items: &[(&str, bool)]) -> Option<usize> {
    let n = items.len();
    st.sel = st.sel.min(n - 1);
    step(st, n);
    let w = items.iter().map(|t| p.width(t.0, 30.0)).fold(0.0, f32::max).max(240.0) + 80.0;
    let mut hit = None;
    for (i, (t, on)) in items.iter().enumerate() {
        let r = rect((cx - w * 0.5).round(), y + i as f32 * 60.0, w, 50.0);
        let (h, c) = p.plate(r, t, 30.0, st.sel == i, *on);
        hover(st, h, i);
        if st.sel == i {
            marks(p, r);
        }
        if c {
            hit = Some(i);
        }
    }
    if st.nav.enter && hit.is_none() && items[st.sel].1 {
        hit = Some(st.sel);
        p.clicked = Some(true);
    }
    hit
}
/// Up and down move the selection round `n` rows.
pub(super) fn step(st: &mut MenuState, n: usize) {
    if st.nav.up {
        st.sel = (st.sel + n - 1) % n;
        st.ticked = true;
    }
    if st.nav.down {
        st.sel = (st.sel + 1) % n;
        st.ticked = true;
    }
}
pub(super) fn hover(st: &mut MenuState, h: bool, i: usize) {
    if h && st.nav.moved && st.sel != i {
        st.sel = i;
        st.ticked = true;
    }
}

/// Sky and ground colours per surface country.
fn country(c: u8) -> ([u8; 4], [u8; 4], Rgb, Option<Rgb>) {
    match c {
        1 => ([108, 126, 172, 255], [208, 214, 230, 255], [236, 242, 250], Some([50, 86, 80])),
        2 => ([150, 112, 150, 255], [240, 190, 150, 255], [212, 108, 58], Some([150, 58, 40])),
        3 => ([196, 146, 110, 255], [248, 216, 162, 255], [236, 198, 122], None),
        _ => ([98, 144, 196, 255], [200, 218, 208, 255], [104, 174, 72], Some([42, 96, 56])),
    }
}

/// The surface around home as a little painted strip: sky, hills, woods and the hearth's glow.
/// `part` is how much of the land around home to show, 0 to 1, `day` the days since the world began.
fn land(p: &mut Pen, r: Rect, v: &Preview, part: f32, day: u32, far: &mut Glimpses) {
    p.solid(r, [16, 10, 18]);
    let r = r.inset(2.0);
    let (top, bottom, _, _) = country(v.climate);
    p.gradient(r, top, bottom);
    let all = v.ground.len();
    let n = ((all as f32 * part) as usize).clamp(8, all);
    let first = (all - n) / 2;
    let ground = &v.ground[first..first + n];
    // Smoothed a little: at this size single samples read as spikes.
    let h: Vec<f32> = (0..n)
        .map(|i| {
            let w = (i.saturating_sub(2)..(i + 3).min(n)).map(|j| ground[j].0 as f32);
            let c = w.clone().count() as f32;
            w.sum::<f32>() / c
        })
        .collect();
    let lo = h.iter().copied().fold(f32::MAX, f32::min);
    let mean = h.iter().sum::<f32>() / n as f32;
    let cw = r.w / n as f32;
    let deep = (r.y + r.h * 0.84).round();
    // The ground lies low, so that one sees the land behind it.
    let k = r.h * 0.34 / 70.0;
    let sy = |g: f32| (r.y + r.h * 0.60 + (g - lo) * k).round();
    // The far land first, as it will be seen from home. Until it is painted there is only haze.
    let home = Home { seed: v.seed, land: v.climate, x: v.home, day };
    if let Some((blocks, up)) = far.of(home, p.time) {
        let horizon = sy(h[n / 2]) - cw * 3.0;
        behind(p, Rect { h: deep - r.y, ..r }, (blocks, up), n, horizon);
    }
    for i in 0..n {
        let x0 = (r.x + i as f32 * cw).round();
        let x1 = (r.x + (i + 1) as f32 * cw).round();
        let y = sy(h[i]);
        let wet = v.wet[first + i];
        let (_, _, cap, tree) = country(ground[i].1);
        let high = ((mean - h[i]) / 24.0).clamp(0.0, 1.0);
        let (cap, tree) = if wet { ([74, 142, 186], None) } else { (far.grass(home, cap, high), tree) };
        // A wood is a scatter of dark spires; the pattern comes from the seed, so it is stable.
        let hsh = ((first + i) as u32 ^ (v.name.len() as u32 * 7)).wrapping_mul(2_654_435_761) >> 26;
        if let Some(t) = tree
            && hsh.is_multiple_of(5)
        {
            let th = (r.h * 0.05).max(3.0) + (hsh % 3) as f32;
            let tw = (r.h * 0.02).max(1.0).round();
            let tx = (f32::midpoint(x0, x1) - tw * 0.5).round();
            p.solid(rect(tx, y - th, tw, th), t);
            p.solid(rect(tx - tw * 0.5, y - th * 0.55, tw * 2.0, th * 0.45), t);
        }
        p.solid(rect(x0, y, x1 - x0, deep - y), [100, 66, 50]);
        let rows = if wet { 0.05 } else { 0.025 };
        p.solid(rect(x0, y, x1 - x0, (r.h * rows).max(2.0).round()), cap);
    }
    p.solid(rect(r.x, deep, r.w, r.y + r.h - deep), [56, 42, 58]);
    p.solid(rect(r.x, deep, r.w, 2.0), [76, 58, 74]);
    let mid = n / 2;
    let (hx, hy) = (r.x + (mid as f32 + 0.5) * cw, sy(h[mid]));
    p.glow(vec2(hx, hy - 3.0), r.h * 0.2, [255, 170, 80, 210]);
    p.solid(rect(hx - 2.0, hy - 4.0, 4.0, 4.0), [255, 236, 170]);
}

/// The far land in the middle `n` columns of `r`. Blocks of one colour that lie on each other are drawn as one.
fn behind(p: &mut Pen, r: Rect, (blocks, up): (&[[u8; 4]], f32), n: usize, horizon: f32) {
    let size = r.w / n as f32;
    let row = |y: usize| (horizon + (y as f32 - HORIZON as f32) * size).round().max(r.y);
    for i in 0..n.min(W) {
        let (x0, x1) = ((r.x + i as f32 * size).round(), (r.x + (i + 1) as f32 * size).round());
        let of = |y: usize| blocks[y * W + (W - n.min(W)) / 2 + i];
        let mut from = 0;
        for y in 1..=H {
            if y < H && of(y) == of(from) {
                continue;
            }
            let [red, green, blue, cover] = of(from);
            // Below the last row the land goes on.
            let end = if y == H { r.y + r.h } else { row(y) };
            if cover > 0 && end > row(from) {
                let all = (f32::from(cover) * up) as u8;
                p.fill(rect(x0, row(from), x1 - x0, end - row(from)), [red, green, blue, all]);
            }
            from = y;
        }
    }
}

/// A cross for letting a world go.
fn cross(p: &mut Pen, c: Vec2, col: Rgb) {
    for i in 0..5 {
        let d = i as f32 * 3.0 - 6.0;
        p.solid(rect(c.x + d - 1.5, c.y + d - 1.5, 3.0, 3.0), col);
        p.solid(rect(c.x - d - 1.5, c.y + d - 1.5, 3.0, 3.0), col);
    }
}

/// A small hanging lantern, swinging, for the loading screen.
fn lantern(p: &mut Pen, c: Vec2, u: f32, swing: f32) {
    // Width of each row and whether it is glass (lit) or metal.
    const ROWS: [(f32, bool); 10] = [
        (2.0, false),
        (4.0, false),
        (8.0, false),
        (8.0, true),
        (8.0, true),
        (8.0, true),
        (8.0, true),
        (8.0, true),
        (10.0, false),
        (6.0, false),
    ];
    let shift = |j: usize| (swing * j as f32 * 0.35 * u).round();
    for pass in 0..2 {
        for (j, (w, glass)) in ROWS.iter().enumerate() {
            let x = c.x - w * u * 0.5 + shift(j);
            let y = c.y + j as f32 * u;
            if pass == 0 {
                p.solid(rect(x - u, y - u, (w + 2.0) * u, u * 3.0), [34, 16, 22]);
            } else if *glass {
                p.solid(rect(x, y, w * u, u), [150, 96, 60]);
                p.solid(rect(x + u, y, (w - 2.0) * u, u), [255, 214 - j as u8 * 6, 140 - j as u8 * 8]);
                p.solid(rect(x + u * 2.0, y, u, u), [255, 240, 200]);
            } else {
                p.solid(rect(x, y, w * u, u), [244 - j as u8 * 6, 176 - j as u8 * 8, 80]);
                p.solid(rect(x + u, y, u, u), [255, 230, 160]);
            }
        }
    }
}

pub fn draw(
    p: &mut Pen,
    m: Menu,
    st: &mut MenuState,
    set: &mut Settings,
    g: &Game,
    title: bool,
) -> Option<Act> {
    const STEPS: [&str; 4] = ["Making the land", "Placing ore", "Waking the Kin", "Lighting the fire"];
    p.over = true;
    let cx = p.w * 0.5;
    if title {
        veil(p, m != Menu::Title);
    }
    if m == Menu::Loading {
        p.fill(rect(0.0, 0.0, p.w, p.h), [8, 5, 14, 170]);
    }
    match m {
        Menu::Title => {
            let below = logo(p, cx, (p.h * 0.12).round());
            p.centered(cx, below + 12.0, 30.0, "dig, build, lead your crew", [244, 226, 196, 235]);
            let mut items = vec![
                ("Singleplayer", Act::Go(Menu::Worlds)),
                ("Multiplayer", Act::Go(Menu::Multiplayer)),
                ("Settings", Act::Go(Menu::Settings)),
                ("Quit", Act::Quit),
            ];
            let labels: Vec<(&str, bool)> = items.iter().map(|i| (i.0, true)).collect();
            let y = (below + 76.0).max(p.h * 0.44);
            version_tag(p);
            if let Some(i) = list(p, st, cx, y, &labels) {
                return Some(items.swap_remove(i).1);
            }
        }
        Menu::Multiplayer => return servers::list(p, st),
        Menu::ServerForm => return servers::form(p, st),
        Menu::Connecting => return servers::connecting(p, st),
        Menu::Worlds => {
            let f = rect((cx - 380.0).round(), (p.h * 0.5 - 262.0).round(), 760.0, 524.0);
            p.frame(f);
            p.centered(cx, f.y + 18.0, 40.0, "Worlds", [255, 214, 130, 255]);
            step(st, SLOTS + 1);
            let mut go = None;
            for i in 0..SLOTS {
                let r = rect(f.x + 30.0, f.y + 74.0 + i as f32 * 90.0, f.w - 60.0, 80.0);
                let hot = st.sel == i;
                let slot = st.slots.get(i).cloned().flatten();
                let del = rect(r.x + r.w - 52.0, r.y + 20.0, 40.0, 40.0);
                let (dh, dc) = if slot.is_some() { p.hit(del) } else { (false, false) };
                let (h, c) = p.hit(r);
                hover(st, h, i);
                let sure = st.confirm == Some(i);
                p.solid(r, [16, 10, 18]);
                let face = r.inset(2.0);
                p.solid(face, if hot { [70, 48, 56] } else { [36, 26, 42] });
                p.solid(rect(face.x, face.y, face.w, 2.0), if hot { [120, 86, 80] } else { [56, 42, 60] });
                if hot {
                    p.border(r, 2.0, [255, 208, 120, 255]);
                }
                if let Some(s) = &slot {
                    let thumb = rect(r.x + 10.0, r.y + 10.0, 120.0, 60.0);
                    match &s.land {
                        Some(v) => land(p, thumb, v, 0.4, s.date, &mut st.glimpses),
                        None => p.solid(thumb, [24, 17, 30]),
                    }
                    let ink = if s.broken { BAD } else { INK };
                    p.as_is(|p| p.text(r.x + 148.0, r.y + 10.0, 30.0, &s.name, ink));
                    p.text(r.x + 148.0, r.y + 46.0, 20.0, &p.clip(&s.detail, r.w - 220.0), DIM);
                    if sure {
                        let b = rect(r.x + r.w - 150.0, r.y + 18.0, 138.0, 44.0);
                        let (_, yes) = p.plate(b, "Let it go", 20.0, true, true);
                        if yes {
                            st.confirm = None;
                            return Some(Act::Delete(i));
                        }
                    } else {
                        p.solid(del, [16, 10, 18]);
                        p.solid(del.inset(2.0), if dh { [120, 52, 48] } else { [52, 36, 48] });
                        cross(p, del.center(), if dh { INK } else { [170, 140, 150] });
                        if dh {
                            p.tip("Delete this world", BAD);
                        }
                    }
                    if dc && !sure {
                        st.confirm = Some(i);
                    } else if c && !dc && !s.broken && !sure {
                        go = Some(Act::Load(i));
                    } else if c && !dc {
                        st.confirm = None;
                    }
                } else {
                    let col = if hot { [255, 214, 140, 255] } else { [150, 132, 146, 255] };
                    p.centered(r.x + r.w * 0.5, r.y + 24.0, 30.0, "+  New World", col);
                    if c {
                        st.new_world(i);
                        go = Some(Act::Go(Menu::NewWorld));
                    }
                }
            }
            if !st.note.is_empty() {
                p.centered(cx, f.y + f.h - 104.0, 20.0, &st.note.clone(), [255, 190, 150, 255]);
            }
            let back = rect(cx - 90.0, f.y + f.h - 72.0, 180.0, 50.0);
            let (h, c) = p.plate(back, "Back", 30.0, st.sel == SLOTS, true);
            hover(st, h, SLOTS);
            if c {
                return Some(Act::Back);
            }
            if go.is_none() && st.nav.enter {
                p.clicked = Some(true);
                go = match st.slots.get(st.sel).cloned().flatten() {
                    _ if st.sel == SLOTS => Some(Act::Back),
                    Some(s) if !s.broken => Some(Act::Load(st.sel)),
                    Some(_) => None,
                    None => {
                        st.new_world(st.sel);
                        Some(Act::Go(Menu::NewWorld))
                    }
                };
            }
            if go.is_some() {
                st.note.clear();
                st.confirm = None;
            }
            return go;
        }
        Menu::NewWorld => {
            let tall = 510.0;
            let f = rect((cx - 330.0).round(), (p.h * 0.5 - tall * 0.5).round(), 660.0, tall);
            p.frame(f);
            p.centered(cx, f.y + 18.0, 40.0, "New World", [255, 214, 130, 255]);
            if st.nav.tab {
                st.focus = match st.focus {
                    None => Some(Field::Name),
                    Some(Field::Name) => Some(Field::Seed),
                    _ => None,
                };
            }
            let strip = rect(f.x + 30.0, f.y + 72.0, f.w - 60.0, 150.0);
            let pv = st.preview().cloned();
            if let Some(v) = &pv {
                land(p, strip, v, 1.0, 0, &mut st.glimpses);
            } else {
                p.solid(strip, [16, 10, 18]);
                p.gradient(strip.inset(2.0), [40, 30, 52, 255], [24, 17, 30, 255]);
                p.centered(strip.x + strip.w * 0.5, strip.y + 52.0, 40.0, "?", [150, 132, 146, 255]);
            }
            let name = if st.name.trim().is_empty() {
                pv.as_ref().map_or("A world left to chance".to_string(), |v| v.name.clone())
            } else {
                st.name.trim().to_string()
            };
            p.centered(cx, strip.y + 12.0, 40.0, &name, [255, 240, 210, 255]);
            if let Some(v) = &pv {
                let (o, t) = v.omen.text();
                let line = format!("{}  ·  {}", p.lang.tr(&lore_climate(v.climate)), p.lang.tr(o));
                let w = p.width(&line, 20.0);
                let at = rect(cx - w * 0.5, strip.y + strip.h + 8.0, w, 22.0);
                p.text(at.x, at.y, 20.0, &line, [214, 196, 180]);
                if p.hover(at) {
                    p.tip(t, GOLD);
                }
            }
            let lx = f.x + 34.0;
            let fx = f.x + 130.0;
            let mut on = [st.focus == Some(Field::Name), st.focus == Some(Field::Seed)];
            let y0 = strip.y + strip.h + 48.0;
            p.text(lx, y0 + 12.0, 30.0, "Name", INK);
            let hint = pv.as_ref().map_or("", |v| v.name.as_str()).to_string();
            p.field_pt(rect(fx, y0, f.x + f.w - 30.0 - fx, 52.0), &st.name, &hint, &mut on[0], 30.0);
            let y1 = y0 + 66.0;
            p.text(lx, y1 + 12.0, 30.0, "Seed", INK);
            let dice = rect(f.x + f.w - 30.0 - 52.0, y1, 52.0, 52.0);
            p.field_pt(rect(fx, y1, dice.x - 10.0 - fx, 52.0), &st.seed, "Random", &mut on[1], 30.0);
            let (h, c) = p.hit(dice);
            p.solid(dice, [16, 10, 18]);
            p.solid(dice.inset(2.0), if h { [124, 84, 66] } else { [76, 50, 54] });
            p.solid(
                rect(dice.x + 2.0, dice.y + 2.0, dice.w - 4.0, 2.0),
                if h { [200, 150, 110] } else { [124, 90, 80] },
            );
            // The face shows the seed's own number, so it only changes when the seed does.
            let pips =
                st.seed.bytes().fold(5u32, |a, b| a.wrapping_mul(31).wrapping_add(u32::from(b))) % 6 + 1;
            die(p, dice.center(), pips, h);
            if h {
                p.tip("Roll a new seed", GOLD);
            }
            if p.p.click {
                st.focus = if on[0] {
                    Some(Field::Name)
                } else if on[1] {
                    Some(Field::Seed)
                } else {
                    None
                };
            }
            if c {
                st.seed = random_seed();
                st.focus = None;
            }
            let by = f.y + f.h - 78.0;
            let begin = rect(f.x + 30.0, by, f.w - 60.0 - 170.0, 54.0);
            let (_, go) = p.plate(begin, "Create World", 30.0, true, true);
            let (_, back) =
                p.plate(rect(f.x + f.w - 30.0 - 156.0, by, 156.0, 54.0), "Back", 30.0, false, true);
            if back {
                return Some(Act::Back);
            }
            if go || st.nav.enter {
                if !go {
                    p.clicked = Some(true);
                }
                return Some(Act::Create {
                    slot: st.slot,
                    seed: st.seed.clone(),
                    name: st.name.trim().to_string(),
                });
            }
        }
        Menu::Loading => {
            let l = &st.load;
            let c = vec2(cx, (p.h * 0.5 - 150.0).round());
            p.glow(c + vec2(0.0, 30.0), 120.0, [255, 160, 70, 60]);
            lantern(p, c, 6.0, (l.t * 2.4).sin());
            let pt = if p.width(&l.name, 70.0) < p.w - 80.0 { 70.0 } else { 40.0 };
            p.as_is(|p| p.centered(cx, c.y + 92.0, pt, &l.name, [255, 226, 160, 255]));
            let bar = rect((cx - 220.0).round(), c.y + 190.0, 440.0, 20.0);
            p.solid(bar, [16, 10, 18]);
            p.solid(bar.inset(2.0), [40, 30, 46]);
            let fill = rect(bar.x + 2.0, bar.y + 2.0, ((bar.w - 4.0) * l.k).round(), bar.h - 4.0);
            p.solid(fill, [232, 152, 72]);
            p.solid(rect(fill.x, fill.y, fill.w, 3.0), [255, 214, 140]);
            let line = STEPS[((l.k * 4.0) as usize).min(3)];
            p.centered(cx, bar.y + 34.0, 30.0, line, [214, 196, 184, 255]);
        }
        Menu::Pause => {
            p.fill(rect(0.0, 0.0, p.w, p.h), [12, 8, 6, 150]);
            p.as_is(|p| p.centered(cx, p.h * 0.16, 40.0, &g.world.name, [255, 214, 130, 255]));
            let (o, t) = g.world.omen.text();
            p.centered(
                cx,
                p.h * 0.16 + 46.0,
                20.0,
                &format!("{}: {}", p.lang.tr(o), p.lang.tr(t)),
                [244, 234, 214, 255],
            );
            let items =
                [("Resume", true), ("How to play", true), ("Settings", true), ("Save and leave", true)];
            let y = (p.h * 0.32).round();
            match list(p, st, cx, y, &items) {
                Some(0) => return Some(Act::Resume),
                Some(1) => return Some(Act::Go(Menu::Help)),
                Some(2) => return Some(Act::Go(Menu::Settings)),
                Some(3) => return Some(Act::ToTitle),
                _ => {}
            }
            let y = y + 10.0 + items.len() as f32 * 60.0;
            for (i, l) in p.wrap(&st.note, p.w - 80.0, 20.0).iter().enumerate() {
                p.centered(cx, y + i as f32 * 20.0, 20.0, l, [166, 224, 140, 255]);
            }
        }
        Menu::Settings => {
            if !title {
                p.fill(rect(0.0, 0.0, p.w, p.h), [12, 8, 6, 150]);
            }
            let f = rect((cx - 320.0).round(), (p.h * 0.5 - 312.0).round(), 640.0, 624.0);
            p.frame(f);
            p.centered(cx, f.y + 18.0, 40.0, "Settings", [255, 214, 130, 255]);
            let mut ch = false;
            let x = f.x + 44.0;
            let w = f.w - 88.0;
            let head = |p: &mut Pen, y: f32, t: &str| {
                p.text(x, y, 20.0, t, [214, 160, 110]);
                p.solid(
                    rect(x + p.width(t, 20.0) + 12.0, y + 11.0, w - p.width(t, 20.0) - 12.0, 2.0),
                    [90, 64, 60],
                );
            };
            let mut y = f.y + 76.0;
            head(p, y, "SOUND");
            y += 34.0;
            for (l, v) in [("Volume", &mut set.master), ("Sounds", &mut set.sfx), ("Music", &mut set.music)] {
                ch |= p.slider(rect(x, y, w, 26.0), l, v);
                y += 32.0;
            }
            y += 10.0;
            head(p, y, "SCREEN");
            y += 34.0;
            for (l, v) in [
                ("View distance", &mut set.zoom),
                ("Screen shake", &mut set.shake),
                ("Hush colour drain", &mut set.drain),
            ] {
                ch |= p.slider(rect(x, y, w, 26.0), l, v);
                y += 32.0;
            }
            for (l, v) in [
                ("Flashes", &mut set.flashes),
                ("Fullscreen", &mut set.fullscreen),
                ("Frame rate", &mut set.fps),
                ("Hints while playing", &mut set.hints),
                ("Always show fishing tips", &mut set.fishing_tips),
            ] {
                ch |= p.toggle(rect(x, y, w, 26.0), l, v);
                y += 32.0;
            }
            let lang = Lang::of(&set.lang);
            let (h, c) = p.hit(rect(x, y - 4.0, w, 28.0));
            p.text(x, y, 20.0, "Language", if h { GOLD } else { INK });
            p.right(x + w, y, 20.0, &format!("< {} >", lang.name()), if h { GOLD } else { DIM });
            if c {
                set.lang = lang.next().code().to_string();
                return Some(Act::Language);
            }
            let (_, done) = p.plate(rect(cx - 90.0, f.y + f.h - 74.0, 180.0, 52.0), "Done", 30.0, true, true);
            if done || st.nav.enter {
                return Some(Act::Back);
            }
            if ch {
                return Some(Act::Settings);
            }
        }
        Menu::Help => {
            p.fill(rect(0.0, 0.0, p.w, p.h), [12, 8, 6, 150]);
            let f = rect(cx - 480.0, p.h * 0.5 - 296.0, 960.0, 592.0);
            p.frame(f);
            p.text(f.x + 30.0, f.y + 18.0, 40.0, "How to play", GOLD);
            for (i, (k, d)) in CONTROLS.iter().enumerate() {
                let y = f.y + 74.0 + i as f32 * 24.0;
                p.text(f.x + 30.0, y, 20.0, k, TEAL);
                p.text(f.x + 186.0, y, 20.0, d, INK);
            }
            let x = f.x + 580.0;
            let mut y = f.y + 74.0;
            for (h, t) in [
                (
                    "First steps",
                    "Hold left mouse on a tree for wood. Make planks, then a Workbench, in the Pack (C).",
                ),
                ("Listen", "Noise wakes things and raises the Stir. Quiet lets it settle."),
                (
                    "Homes and renown",
                    "Build rooms anywhere for the Kin to live in. Goals bring renown, and renown brings newcomers.",
                ),
                (
                    "The Kin",
                    "Set roles and jobs on the Kin panel (K). Newcomers come with renown, when a bed in a room is free.",
                ),
                (
                    "Dimmers and the Hush",
                    "Thieves raid from Day 2, Hush Tides from night 3. The sky corner warns you.",
                ),
                ("Lost?", "The Almanac (L) answers everything else."),
            ] {
                p.text(x, y, 20.0, h, GOLD);
                y = p.para(x, y + 20.0, 350.0, t, INK) + 8.0;
            }
            let (_, back) =
                p.plate(rect(f.x + f.w - 196.0, f.y + f.h - 72.0, 166.0, 50.0), "Back", 30.0, true, true);
            if back || st.nav.enter {
                return Some(Act::Back);
            }
        }
    }
    None
}

fn lore_climate(c: u8) -> String {
    let n = super::lore::climate_name(c);
    let mut s = n.to_string();
    if let Some(f) = s.get_mut(0..1) {
        f.make_ascii_uppercase();
    }
    s
}

/// The build's version in the bottom right of the title: small and quiet, there to be read when
/// someone needs it (a bug report, joining a friend) and otherwise out of the way.
fn version_tag(p: &mut Pen) {
    const PT: f32 = 20.0;
    let (v, stage) = version_label(option_env!("CAVARIA_VERSION"), env!("CARGO_PKG_VERSION"));
    let gap = 10.0;
    let tail = stage.as_ref().map_or(0.0, |s| gap + 2.0 + gap + p.width(s, PT));
    let w = 16.0 + p.width(&v, PT) + tail + 16.0;
    let h = 34.0;
    let r = rect(p.w - w - 18.0, p.h - h - 16.0, w, h);
    p.fill(r, [16, 10, 8, 150]);
    p.fill(rect(r.x, r.y, 3.0, r.h), [255, 196, 110, 220]);
    p.border(r, 1.0, [255, 214, 150, 60]);
    let ty = r.y + (h - PT) * 0.5 - 1.0;
    let x = r.x + 16.0 + p.text(r.x + 16.0, ty, PT, &v, [244, 230, 204]);
    if let Some(stage) = stage {
        let dot = x + gap;
        p.fill(rect(dot, r.y + h * 0.5 - 1.0, 2.0, 2.0), [255, 214, 150, 160]);
        p.text_a(dot + 2.0 + gap, ty, PT, &stage, [255, 196, 110, 210]);
    }
}

/// Splits a version into what the title shows: "v0.1.0" and a stage word. Release builds get
/// `CAVARIA_VERSION` from the release workflow ("0.1.0-alpha.3" reads "Alpha 3", a stable "0.1.0"
/// has no word). A build without it was made by hand, so it says "Dev".
fn version_label(released: Option<&str>, crate_version: &str) -> (String, Option<String>) {
    let Some(full) = released.map(str::trim).filter(|s| !s.is_empty()) else {
        let core = crate_version.split(['-', '+']).next().unwrap_or(crate_version);
        return (format!("v{core}"), Some("Dev".to_owned()));
    };
    let full = full.trim_start_matches('v');
    let full = full.split('+').next().unwrap_or(full);
    let Some((core, pre)) = full.split_once('-') else {
        return (format!("v{full}"), None);
    };
    let (word, n) = pre.split_once('.').unwrap_or((pre, ""));
    let mut chars = word.chars();
    let word = chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect());
    let stage = if n.is_empty() { word } else { format!("{word} {n}") };
    (format!("v{core}"), Some(stage))
}

#[cfg(test)]
mod version_tests {
    use super::version_label;

    fn label(released: Option<&str>) -> (String, Option<String>) {
        version_label(released, "0.1.0")
    }

    #[test]
    fn stages_read_plainly() {
        assert_eq!(label(Some("0.1.0-alpha.3")), ("v0.1.0".into(), Some("Alpha 3".into())));
        assert_eq!(label(Some("0.2.1-beta.12")), ("v0.2.1".into(), Some("Beta 12".into())));
        assert_eq!(label(Some("v1.0.0-beta")), ("v1.0.0".into(), Some("Beta".into())));
        assert_eq!(label(Some("1.0.0")), ("v1.0.0".into(), None));
        assert_eq!(label(Some("1.0.0+build.5")), ("v1.0.0".into(), None));
    }

    #[test]
    fn local_builds_say_dev() {
        assert_eq!(label(None), ("v0.1.0".into(), Some("Dev".into())));
        assert_eq!(label(Some("  ")), ("v0.1.0".into(), Some("Dev".into())));
    }
}

#[cfg(test)]
mod seed_tests {
    #[test]
    fn rolled_seeds_differ() {
        let rolls: std::collections::HashSet<String> = (0..200).map(|_| super::random_seed()).collect();
        assert!(rolls.len() >= 195, "only {} different seeds in 200 rolls", rolls.len());
    }
}
