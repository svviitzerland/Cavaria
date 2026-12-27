//! Everything between the player and the simulation: input, pausing, saving, sound and drawing.
//! Independent of the window, so it can also be driven by tests and the screenshot tool.
use crate::audio::{Audio, Mood};
use crate::gfx::atlas::Atlas;
use crate::gfx::camera::Camera;
use crate::gfx::fx::Effects;
use crate::gfx::renderer::{Batch, Gpu};
use crate::gfx::scene::{Frame, Overlay, RoomShow};
use crate::net::remote::{self, JoinError, Joining, Link, Remote, Session};
use crate::sim::body::DT;
use crate::sim::clime::Falls;
use crate::sim::db::{Ai, item_def, tile, tile_def};
use crate::sim::game::{Cmd, Fx, Game, MarkKind, Panel, Sfx};
use crate::sim::inv::HOTBAR;
use crate::sim::mobs::Mob;
use crate::sim::player::{Input, REACH};
use crate::sim::save;
use crate::sim::tales::Tone;
use crate::sim::talk::SAY_MAX;
use crate::sim::threat::hostile;
use crate::ui::hints::Hints;
use crate::ui::hud::{Feed, HudView, hud};
use crate::ui::lang::Lang;
use crate::ui::line::Line;
use crate::ui::menu::{self, Act, Field, Menu, MenuState, Nav, SLOTS, Settings, SlotInfo, random_u64};
use crate::ui::pen::{Pen, Pointer};
use crate::ui::screens::{Panels, Screen};
use glam::{Vec2, vec2};
use std::collections::HashSet;
use std::sync::mpsc;
use winit::keyboard::KeyCode;

/// Raw input gathered since the last frame.
#[derive(Default)]
pub struct Keys {
    pub held: HashSet<KeyCode>,
    pub hit: Vec<KeyCode>,
    /// Keys that are held long enough to strike again. Only for writing.
    pub again: Vec<KeyCode>,
    pub text: String,
    pub mouse: Vec2,
    pub left: bool,
    pub right: bool,
    pub left_hit: bool,
    pub right_hit: bool,
    pub wheel: f32,
}
impl Keys {
    fn any(&self, k: &[KeyCode]) -> bool {
        k.iter().any(|k| self.held.contains(k))
    }
    fn took(&self, k: KeyCode) -> bool {
        self.hit.contains(&k)
    }
    fn struck(&self, k: KeyCode) -> bool {
        self.took(k) || self.again.contains(&k)
    }
    pub fn end_frame(&mut self) {
        self.hit.clear();
        self.again.clear();
        self.text.clear();
        (self.left_hit, self.right_hit, self.wheel) = (false, false, 0.0);
    }
}

/// A world being made or read on another thread, so the screen never freezes.
struct Prep {
    rx: mpsc::Receiver<Result<Game, String>>,
    slot: usize,
    game: Option<Game>,
    t: f32,
}

/// The loading screen stays at least this long, so it reads as a moment and not a flicker.
const LOAD_MIN: f32 = 0.9;
/// In so many fights with big fish words say what to do.
const TOLD: u32 = 3;

pub struct Client {
    /// Presses seen on frames where the world did not step yet; kept for the next step.
    latch: Input,
    pub game: Game,
    pub atlas: Atlas,
    /// The tables the pictures were made from: those of a server may hold more (sim/pack.rs).
    drawn: usize,
    /// The pictures were made again and have to go to the GPU.
    pub repaint: bool,
    pub fx: Effects,
    pub cam: Camera,
    pub frame: Frame,
    pub hud: Batch,
    pub panels: Panels,
    /// Open menus, innermost last. Empty while playing.
    pub menus: Vec<Menu>,
    pub state: MenuState,
    pub settings: Settings,
    pub feed: Feed,
    /// The line one talks and gives commands in, and what was said (sim/talk.rs).
    pub line: Line,
    /// Prompts that teach while playing.
    pub hints: Hints,
    pub audio: Audio,
    pub quit: bool,
    slot: Option<usize>,
    acc: f32,
    prev: Vec2,
    plan: Option<MarkKind>,
    drag: Option<((i32, i32), MarkKind)>,
    tap: (f32, i8),
    /// The layer or stratum last walked into, strata numbered on from the layers.
    last_layer: Option<i32>,
    space: f32,
    saved: f32,
    fps: f32,
    /// CPU time of the last frame in milliseconds, set by the window loop.
    pub work_ms: f32,
    /// `work_ms` eased, for the readout.
    work: f32,
    /// The pointer was over the interface last frame.
    over: bool,
    time: f32,
    wheel: f32,
    pub save_enabled: bool,
    prep: Option<Prep>,
    /// Black over everything, 0 to 1: the game fades in from it.
    fade: f32,
    typed: f32,
    mouse: Vec2,
    /// Playing in someone else's world: the server steps it, this only shows it.
    pub net: Option<Remote>,
    /// A join under way in the background ("Connecting...").
    joining: Option<Joining>,
    /// Why the last join failed, for the interface to show once.
    pub join_error: Option<JoinError>,
    /// The link readout to show without a server (screenshots).
    pub shown_net: Option<(Option<u32>, bool)>,
}

/// The living world behind the title screen: an afternoon in full spring.
pub fn title_world(seed: u64) -> Game {
    let mut g = Game::new(seed);
    g.set_date(3.60);
    g.next_tide = u32::MAX;
    g
}
fn clock_seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64 >> 10)
}
/// Typing, erasing, pasting and moving about in a one-line text box. `at` is where one types, in
/// letters from the start.
fn edit_text(s: &mut String, at: &mut usize, keys: &Keys, max: usize) {
    use KeyCode::{
        AltLeft, AltRight, ArrowLeft, ArrowRight, Backspace, ControlLeft, ControlRight, Delete, End, Home,
        KeyV, SuperLeft, SuperRight,
    };
    let cmd = keys.any(&[SuperLeft, SuperRight, ControlLeft, ControlRight]);
    let word = keys.any(&[AltLeft, AltRight, ControlLeft, ControlRight]);
    let mut t: Vec<char> = s.chars().collect();
    *at = (*at).min(t.len());
    let new = match cmd {
        false => keys.text.clone(),
        true if keys.took(KeyV) => paste(),
        true => String::new(),
    };
    for c in new.chars().filter(|c| !c.is_control()) {
        if t.len() < max {
            t.insert(if crate::sim::talk::broken("caret") { t.len() } else { *at }, c);
            *at += 1;
        }
    }
    // Where the word before and the word after begin and end.
    let gap = |c: &char| c.is_whitespace();
    let back = |t: &[char], at: usize| {
        let end = t[..at].iter().rposition(|c| !gap(c)).map_or(0, |i| i + 1);
        t[..end].iter().rposition(gap).map_or(0, |i| i + 1)
    };
    let on = |t: &[char], at: usize| {
        let start = t[at..].iter().position(|c| !gap(c)).map_or(t.len(), |i| at + i);
        t[start..].iter().position(gap).map_or(t.len(), |i| start + i)
    };
    if keys.struck(Backspace) && *at > 0 {
        let from = if cmd {
            0
        } else if word {
            back(&t, *at)
        } else {
            *at - 1
        };
        t.drain(from..*at);
        *at = from;
    }
    if keys.struck(Delete) && *at < t.len() {
        t.remove(*at);
    }
    if keys.struck(ArrowLeft) {
        *at = if word { back(&t, *at) } else { at.saturating_sub(1) };
    }
    if keys.struck(ArrowRight) {
        *at = if word { on(&t, *at) } else { (*at + 1).min(t.len()) };
    }
    if keys.took(Home) {
        *at = 0;
    }
    if keys.took(End) {
        *at = t.len();
    }
    *s = t.into_iter().collect();
}
/// The same for a box one only types at the end of.
fn edit_end(s: &mut String, keys: &Keys, max: usize) {
    let mut end = usize::MAX;
    edit_text(s, &mut end, keys, max);
}
/// The system clipboard as text, through the platform's own tool; empty if there is none.
fn paste() -> String {
    let tries: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbpaste", &[])]
    } else if cfg!(windows) {
        &[("powershell", &["-NoProfile", "-Command", "Get-Clipboard"])]
    } else {
        &[("wl-paste", &["-n"]), ("xclip", &["-selection", "clipboard", "-o"]), ("xsel", &["-b"])]
    };
    for (cmd, args) in tries {
        if let Ok(o) = std::process::Command::new(cmd).args(*args).output()
            && o.status.success()
        {
            return String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").trim().to_string();
        }
    }
    String::new()
}

/// Numbers are used as they are; anything else is hashed, so words work as seeds.
pub fn parse_seed(s: &str) -> u64 {
    let s = s.trim();
    if s.is_empty() {
        return random_u64();
    }
    s.parse().unwrap_or_else(|_| {
        s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
    })
}

impl Client {
    pub fn new(audio: Audio, settings: Settings) -> Self {
        let game = title_world(clock_seed());
        let cam = Camera::new(game.player.body.center() - vec2(0.0, 4.0));
        let mut c = Client {
            prev: game.player.body.pos,
            game,
            atlas: Atlas::build(),
            drawn: crate::sim::db::tables(),
            repaint: false,
            fx: Effects::default(),
            cam,
            frame: Frame::default(),
            hud: Batch::default(),
            panels: Panels::default(),
            menus: vec![Menu::Title],
            state: MenuState::load(),
            settings,
            feed: Feed::default(),
            line: Line::default(),
            hints: Hints::default(),
            audio,
            quit: false,
            slot: None,
            acc: 0.0,
            latch: Input::default(),
            plan: None,
            drag: None,
            tap: (0.0, 0),
            last_layer: None,
            space: 0.2,
            saved: 0.0,
            fps: 60.0,
            work_ms: 0.0,
            work: 0.0,
            over: false,
            time: 0.0,
            wheel: 0.0,
            save_enabled: true,
            prep: None,
            fade: 1.0,
            typed: -9.0,
            mouse: Vec2::ZERO,
            net: None,
            joining: None,
            join_error: None,
            shown_net: None,
        };
        c.state.player = c.settings.player.clone();
        c.apply_settings();
        c.refresh_slots();
        c.dress_title();
        c
    }
    fn apply_settings(&mut self) {
        let s = &self.settings;
        self.audio.volumes(s.master, s.sfx, s.music);
        self.fx.shake_scale = s.shake;
        self.fx.flashes = s.flashes;
    }
    /// The world behind the title has the season of the one played last.
    pub fn dress_title(&mut self) {
        let last = self.state.slots.iter().flatten().filter(|s| !s.broken).max_by_key(|s| s.stamp);
        if let Some(date) = last.map(|s| s.date) {
            self.game.set_date(date as f32 + 0.60);
        }
    }
    fn refresh_slots(&mut self) {
        let lang = Lang::of(&self.settings.lang);
        self.state.slots = (0..SLOTS)
            .map(|i| {
                let p = save::slot(i);
                if !p.exists() {
                    return None;
                }
                let stamp = std::fs::metadata(&p)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                Some(match save::load(&p) {
                    Ok(g) => SlotInfo {
                        name: g.world.name.clone(),
                        detail: SlotInfo::line(
                            lang,
                            g.day,
                            g.kin.len(),
                            g.opened.iter().take(5).filter(|r| **r).count(),
                            g.ext.talk.used,
                        ),
                        broken: false,
                        land: Some(crate::sim::worldgen::preview_of(&g.world)),
                        date: g.world.now.t as u32,
                        stamp,
                    },
                    Err(e) => SlotInfo {
                        name: if e == save::NEWER { "A newer world" } else { "A damaged world" }.into(),
                        detail: e,
                        broken: true,
                        land: None,
                        date: 0,
                        stamp,
                    },
                })
            })
            .collect();
    }
    /// Starts playing a game in a save slot.
    pub fn enter(&mut self, g: Game, slot: Option<usize>) {
        self.audio.travel();
        self.prev = g.player.body.pos;
        self.cam = Camera::new(g.player.body.center());
        self.game = g;
        self.slot = slot;
        self.fx = Effects::default();
        self.feed = Feed::default();
        self.line.leave();
        self.hints = Hints::default();
        self.panels = Panels::default();
        self.panels.discover(&self.game);
        self.menus.clear();
        self.plan = None;
        self.last_layer = None;
        self.saved = 0.0;
        self.apply_settings();
        if self.game.day == 1 && self.game.stats.play_secs < 1.0 {
            let w = &self.game.world;
            let (o, t) = w.omen.text();
            self.feed.banner = Some((w.name.clone(), format!("{o}. {t}"), [255, 214, 130], 0.0));
            // A new world opens with the first person dropping in, once the screen has faded up.
            if slot.is_some() {
                self.game.arrive_start(0.6);
            }
        }
    }
    pub fn save(&mut self) {
        let Some(i) = self.slot.filter(|_| self.save_enabled) else { return };
        self.saved = 0.0;
        if let Err(e) = save::write_atomic(&save::slot(i), &save::encode(&self.game)) {
            self.feed.toast("Could not save".into(), e.to_string(), [240, 112, 100]);
        }
    }
    /// Joins a shared world on a Cavaria server ("host:port"). On success the world on screen
    /// is the server's, and controls and commands go there instead of to a local world.
    /// Blocks until joined; `start_join` is the version for menus.
    pub fn join(&mut self, addr: &str, name: &str) -> Result<(), JoinError> {
        self.leave_server();
        let s = remote::connect(addr, name)?;
        self.joined(s);
        Ok(())
    }
    /// Starts joining in the background. While `joining()` is true the interface can show
    /// "Connecting..." and offer `cancel_join()`; on success the shared world simply appears, on
    /// failure `join_error` says why.
    pub fn start_join(&mut self, addr: &str, name: &str) {
        self.cancel_join();
        self.join_error = None;
        self.joining = Some(remote::join(addr, name));
    }
    pub fn joining(&self) -> bool {
        self.joining.is_some()
    }
    pub fn cancel_join(&mut self) {
        if let Some(j) = self.joining.take() {
            j.cancel();
        }
    }
    fn poll_join(&mut self) {
        let Some(r) = self.joining.as_mut().and_then(Joining::poll) else { return };
        self.joining = None;
        match r {
            Ok(s) => {
                self.leave_server();
                self.joined(s);
            }
            Err(e) => self.join_error = Some(e),
        }
    }
    fn joined(&mut self, Session { remote: net, game: g }: Session) {
        let world = g.world.name.clone();
        let who = g.player.name.clone();
        self.enter(g, None);
        self.net = Some(net);
        self.feed.banner = Some((world, format!("You are {who}"), [255, 214, 130], 0.0));
    }
    /// Leaves a shared world for the title screen.
    pub fn leave_shared(&mut self) {
        if self.net.is_some() {
            self.act(Act::ToTitle);
        }
    }
    pub fn online(&self) -> bool {
        self.net.is_some()
    }
    fn leave_server(&mut self) {
        if let Some(mut n) = self.net.take() {
            n.leave();
        }
    }
    /// A command from the interface: to the server when playing together, else to the world here.
    fn command(&mut self, c: Cmd) {
        match &mut self.net {
            Some(n) => n.command(c),
            None => self.game.command(c),
        }
    }
    /// How far between the last two world steps the screen is, 0..=1. Playing together, our own
    /// person is stepped here too (predicted), so it is the same.
    fn between(&self) -> f32 {
        (self.acc / DT).clamp(0.0, 1.0)
    }
    /// Together: controls go to the server once per tick and move our own person at once; what
    /// the server sends corrects that and moves everyone else.
    fn net_update(&mut self, dt: f32, mut input: Input) {
        self.acc += dt;
        let mut sent = false;
        while self.acc >= DT {
            self.acc -= DT;
            let sel = self.game.player.sel;
            self.prev = self.game.player.body.pos;
            if let Some(n) = &mut self.net {
                n.input(&mut self.game, &input, sel);
            }
            sent = true;
            (input.jump_hit, input.call_hit, input.use_hit) = (false, false, false);
            (input.main_hit, input.alt_hit, input.dash) = (false, false, 0);
            self.drain_fx();
            self.fx.tick(&self.game.world);
            self.fx.watch(&self.game);
            let (l, m) = (&self.frame.light, crate::gfx::light::MARGIN);
            let view = (l.x + m, l.y + m, l.w - 2 * m, l.h - 2 * m);
            self.fx.weather(&self.game.world, &self.game.ext.nature.weather, view);
        }
        self.latch = if sent { Input::default() } else { input };
        let sel = self.game.player.sel;
        if let Some(n) = &mut self.net {
            let before = self.game.player.body.pos;
            n.poll(&mut self.game);
            n.smooth(&mut self.game, dt);
            // A new world on reconnecting: nothing to glide from.
            if self.game.player.body.pos.distance(before) > 3.0 {
                self.prev = self.game.player.body.pos;
            }
        }
        // Back on a server that was updated meanwhile, there may be things to draw anew.
        self.fit_pictures();
        // The hotbar is chosen here; the server hears of it with the next controls.
        self.game.player.sel = sel;
        self.drain_fx();
        self.feed.tick(dt);
        // Prompts teach a newcomer to a shared world as they would alone (learned ones are
        // kept here, see `Remote::apply_full`).
        if self.playing() {
            self.hints.tick(&mut self.game, dt, self.settings.hints);
        }
        if let Some(Link::Closed(why)) = self.net.as_ref().map(Remote::link) {
            self.net = None;
            self.act(Act::ToTitle);
            self.feed.toast("Back from the shared world".into(), why, [240, 180, 120]);
        }
    }
    /// Pictures and lists for the tables in use, when they changed with the world.
    fn fit_pictures(&mut self) {
        let now = crate::sim::db::tables();
        if now == self.drawn {
            return;
        }
        self.drawn = now;
        self.atlas = Atlas::build();
        self.frame = Frame::default();
        self.repaint = true;
        self.panels = Panels::default();
        self.panels.discover(&self.game);
    }
    /// While the list of servers is open, asks them how they are doing.
    fn ask_servers(&mut self) {
        if self.save_enabled && self.menus.last() == Some(&Menu::Multiplayer) {
            self.state.watch.tend(&self.state.servers);
        }
    }
    /// How the link to the server is doing, when playing together.
    pub fn link(&self) -> Option<Link> {
        self.net.as_ref().map(Remote::link)
    }
    /// Round trip to the server in milliseconds, once known.
    pub fn ping(&self) -> Option<u32> {
        self.net.as_ref().and_then(Remote::ping)
    }

    fn playing(&self) -> bool {
        self.menus.is_empty() && self.panels.open.is_none()
    }

    fn pen_scale(win: Vec2) -> f32 {
        Pen::scale_for(win)
    }
    fn zoom(&self, win: Vec2) -> f32 {
        let rows = 270.0 + self.settings.zoom * 180.0;
        (win.y / rows).round().max(1.0)
    }

    /// Advances one displayed frame and prepares sprites. `win` is the output size in pixels.
    pub fn update(&mut self, dt: f32, keys: &Keys, win: Vec2) {
        let dt = dt.min(0.1);
        self.time += dt;
        self.poll_join();
        self.fit_pictures();
        self.ask_servers();
        self.fps += (1.0 / dt.max(0.001) - self.fps) * 0.05;
        self.work += (self.work_ms - self.work) * 0.05;
        self.cam.zoom = self.zoom(win);
        let title = self.menus.first() == Some(&Menu::Title);
        self.preparing(dt);
        self.connecting(dt);
        if self.prep.is_none() {
            self.fade = (self.fade - dt / 0.7).max(0.0);
        }
        self.hotkeys(keys, title);
        self.line.tick(dt);

        let aim = self.cam.to_world(keys.mouse, win);
        // Whoever types has their hands full: the person rests, and the game goes on.
        let rest = Keys { mouse: keys.mouse, ..Keys::default() };
        let hands = if self.line.open { &rest } else { keys };
        let free = !self.over && self.playing() && !self.line.open;
        let mut input = Input::default();
        if self.playing() {
            input = self.input(hands, aim, free);
            self.planning(hands, aim, free);
            // Take the Lantern: Tab to the next person, Alt+click on someone to steer them.
            let alt = keys.any(&[KeyCode::AltLeft, KeyCode::AltRight]);
            if hands.took(KeyCode::Tab) && self.panels.open.is_none() {
                if let Some(id) = self.next_bearer() {
                    self.command(Cmd::Take(id));
                }
            } else if alt && keys.left_hit && free {
                let hit = self.game.kin.iter().find(|k| {
                    let b = &k.body;
                    k.downed <= 0.0
                        && self.game.seat(k.id).is_none()
                        && (aim.x - b.pos.x).abs() < b.w * 0.5 + 0.2
                        && aim.y > b.pos.y - b.h - 0.2
                        && aim.y < b.pos.y + 0.1
                });
                if let Some(id) = hit.map(|k| k.id) {
                    self.command(Cmd::Take(id));
                }
                input.main = false;
                input.main_hit = false;
            }
            // The screen may draw faster than the world steps (120 Hz displays): a press made on
            // a frame without a step must wait for the next step instead of being lost.
            let l = &self.latch;
            input.jump_hit |= l.jump_hit;
            input.call_hit |= l.call_hit;
            input.use_hit |= l.use_hit;
            input.main_hit |= l.main_hit;
            input.alt_hit |= l.alt_hit;
            if input.dash == 0 {
                input.dash = l.dash;
            }
            input.jump |= input.jump_hit;
        }
        let mut stepped = false;
        if self.net.is_some() {
            // Shared worlds never pause; panels and menus only stop the controls.
            self.net_update(dt, input);
        } else if self.playing() || title {
            self.fx.stop -= dt;
            if self.fx.stop <= 0.0 {
                self.acc += dt;
            }
            while self.acc >= DT {
                self.acc -= DT;
                self.prev = self.game.player.body.pos;
                self.game.step(&input);
                stepped = true;
                (input.jump_hit, input.call_hit, input.use_hit) = (false, false, false);
                (input.main_hit, input.alt_hit, input.dash) = (false, false, 0);
                self.drain_fx();
                self.fx.tick(&self.game.world);
                self.fx.watch(&self.game);
                let (l, m) = (&self.frame.light, crate::gfx::light::MARGIN);
                let view = (l.x + m, l.y + m, l.w - 2 * m, l.h - 2 * m);
                self.fx.weather(&self.game.world, &self.game.ext.nature.weather, view);
            }
            self.feed.tick(dt);
            if !title {
                self.hints.tick(&mut self.game, dt, self.settings.hints);
            }
            self.latch = if stepped { Input::default() } else { input.clone() };
            self.saved += dt;
            if self.saved > 180.0 {
                self.save();
            }
        }
        let k = self.between();
        let now = self.game.player.body.pos;
        let mut pos = if self.prev.distance(now) > 3.0 { now } else { self.prev.lerp(now, k) };
        if let Some(n) = &self.net {
            pos += n.offset;
        }
        if title {
            let (hx, hy) = self.game.world.hearth;
            let drift = (self.time * 0.05).sin() * 5.0;
            self.cam.pos = vec2(hx as f32 - 11.0 + drift, hy as f32 - 2.0);
        } else {
            let mid = pos - vec2(0.0, self.game.player.body.h * 0.5);
            let lean = if self.playing() { aim - self.cam.pos } else { Vec2::ZERO };
            self.cam.follow(&self.game, mid, lean, dt);
        }
        self.music(dt);
        self.draw(keys, win, aim, pos, dt, title);
    }

    fn hotkeys(&mut self, keys: &Keys, title: bool) {
        const DIGITS: [KeyCode; 10] =
            [Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9, Digit0];
        use KeyCode::{
            ArrowDown, ArrowUp, Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8,
            Digit9, Enter, Escape, KeyB, KeyC, KeyE, KeyK, KeyL, KeyM, KeyS, KeyT, KeyW, NumpadEnter, Tab,
        };
        let enter = keys.took(Enter) || keys.took(NumpadEnter);
        let forms = [Menu::NewWorld, Menu::ServerForm];
        let typing = self.menus.last().is_some_and(|m| forms.contains(m)) && self.state.focus.is_some();
        // Letters belong to a focused text box; arrows always move the selection.
        self.state.nav = Nav {
            up: keys.took(ArrowUp) || !typing && keys.took(KeyW),
            down: keys.took(ArrowDown) || !typing && keys.took(KeyS),
            enter,
            tab: keys.took(Tab),
            moved: keys.mouse.distance(self.mouse) > 0.5,
        };
        self.mouse = keys.mouse;
        if typing {
            let st = &mut self.state;
            let (s, max) = match st.focus {
                Some(Field::Name) => (&mut st.name, 24),
                Some(Field::ServerName) => (&mut st.form.name, 32),
                Some(Field::Address) => (&mut st.form.addr, 64),
                Some(Field::Player) => (&mut st.player, 16),
                _ => (&mut st.seed, 24),
            };
            let before = s.len();
            edit_end(s, keys, max);
            if s.len() != before || !keys.text.is_empty() {
                self.typed = self.time;
            }
        }
        // F3 shows or hides the frame rate, anywhere.
        if keys.took(KeyCode::F3) {
            self.settings.fps = !self.settings.fps;
            if self.save_enabled {
                self.settings.save();
            }
        }
        if self.menus.last() == Some(&Menu::Loading) {
            return;
        }
        // A focused search box takes every key, so typing never opens panels.
        if self.menus.is_empty() && self.panels.typing() {
            if keys.took(Escape) || enter {
                self.panels.focus = false;
            } else {
                edit_end(&mut self.panels.search, keys, 30);
            }
            return;
        }
        if self.line.open && !crate::sim::talk::broken("keys") {
            if self.playing() {
                return self.type_line(keys, enter);
            }
            self.line.shut();
        }
        if keys.took(Escape) {
            if self.plan.take().is_some() {
                self.drag = None;
            } else if self.panels.open.take().is_some() {
                self.audio.click(false);
            } else if self.menus.len() > 1 || !title && !self.menus.is_empty() {
                self.audio.click(false);
                self.act(Act::Back);
            } else if !title {
                self.state.note.clear();
                self.state.sel = 0;
                self.menus.push(Menu::Pause);
                self.save();
            }
        }
        if !self.menus.is_empty() {
            return;
        }
        let screens = [
            (KeyC, Screen::Pack),
            (KeyT, Screen::Colony),
            (KeyK, Screen::Kin),
            (KeyM, Screen::Map),
            (KeyL, Screen::Almanac),
        ];
        for (k, s) in screens {
            if keys.took(k) {
                self.hints.seen.opened_pack |= s == Screen::Pack;
                self.hints.seen.opened_kin |= s == Screen::Kin;
                self.panels.toggle(s);
                self.plan = None;
                self.audio.click(self.panels.open.is_some());
            }
        }
        if self.panels.open.is_some() {
            if keys.took(KeyE) {
                self.panels.open = None;
            }
            return;
        }
        // Found by the sign and not by the key, which lies elsewhere on other keyboards.
        let slash = keys.text.find('/').map(|i| &keys.text[i..]);
        if let Some(text) = slash.or(enter.then_some("")) {
            self.typed = self.time;
            return self.line.open(text);
        }
        // life: not now, thank you.
        if keys.took(KeyCode::KeyX) && self.game.asking_me().is_some() {
            self.command(Cmd::Answer(false));
            // Together, the server's word takes a moment: the prompt need not wait for it.
            if self.net.is_some() {
                self.game.ext.life.ask = None;
            }
        }
        if keys.took(KeyB) {
            self.plan = if self.plan.is_some() { None } else { Some(MarkKind::Dig) };
            self.drag = None;
            self.audio.click(self.plan.is_some());
        }
        for (i, k) in DIGITS.into_iter().enumerate() {
            if keys.took(k) {
                match (&mut self.plan, i) {
                    (Some(p), 0) => *p = MarkKind::Dig,
                    (Some(p), 1) => *p = MarkKind::Build,
                    (Some(p), 2) => *p = MarkKind::Clear,
                    _ => self.game.player.sel = i,
                }
            }
        }
        // Trackpads send many tiny steps; collect them into whole notches.
        self.wheel += keys.wheel;
        if self.wheel.abs() >= 1.0 {
            let n = HOTBAR as i32;
            let d = -self.wheel.signum() as i32;
            self.wheel = 0.0;
            self.game.player.sel = (self.game.player.sel as i32 + d).rem_euclid(n) as usize;
        }
    }

    /// The open line takes every key, so no letter opens a panel.
    fn type_line(&mut self, keys: &Keys, enter: bool) {
        let l = &mut self.line;
        if keys.took(KeyCode::Escape) {
            return l.shut();
        }
        let was = (l.text.clone(), l.caret);
        edit_text(&mut l.text, &mut l.caret, keys, SAY_MAX);
        if l.text != was.0 {
            l.edited();
        }
        l.ask(&self.game);
        if keys.struck(KeyCode::ArrowUp) {
            l.step(-1);
        } else if keys.struck(KeyCode::ArrowDown) {
            l.step(1);
        }
        if keys.took(KeyCode::Tab) {
            l.take(l.pick);
        }
        if (&l.text, l.caret) != (&was.0, was.1) {
            self.typed = self.time;
        }
        l.ask(&self.game);
        if enter && let Some(line) = l.enter(&self.game) {
            self.hints.seen.talked = true;
            self.command(Cmd::Say(line));
        }
    }

    fn input(&mut self, k: &Keys, aim: Vec2, free: bool) -> Input {
        use KeyCode::{
            ArrowDown, ArrowLeft, ArrowRight, ArrowUp, KeyA, KeyD, KeyE, KeyH, KeyQ, KeyS, KeyW, ShiftLeft,
            Space,
        };
        let left = k.any(&[KeyA, ArrowLeft]);
        let right = k.any(&[KeyD, ArrowRight]);
        let x = i32::from(right) as f32 - i32::from(left) as f32;
        let mut dash = 0;
        for (hit, d) in [(k.took(KeyA) || k.took(ArrowLeft), -1), (k.took(KeyD) || k.took(ArrowRight), 1)] {
            if hit {
                if self.tap.1 == d && self.time - self.tap.0 < 0.26 {
                    dash = d;
                }
                self.tap = (self.time, d);
            }
        }
        if k.took(ShiftLeft) {
            dash = if x == 0.0 { self.game.player.facing } else { x as i8 };
        }
        let act = free && self.plan.is_none();
        self.hints.seen.jumped |= k.took(Space);
        Input {
            x,
            up: k.any(&[KeyW, ArrowUp]),
            down: k.any(&[KeyS, ArrowDown]),
            jump: k.any(&[Space]),
            jump_hit: k.took(Space),
            dash,
            main: act && k.left,
            main_hit: act && k.left_hit,
            alt: act && k.right,
            alt_hit: act && k.right_hit,
            use_hit: k.took(KeyE),
            call_hit: k.took(KeyQ),
            home: k.any(&[KeyH]),
            aim,
        }
    }

    /// Who Tab passes the Lantern to: the next standing Kin after the one steered now, in the
    /// order they joined, so pressing Tab walks through everyone and comes back round.
    fn next_bearer(&self) -> Option<u32> {
        let me = self.game.ext.me.as_ref().map_or(0, |m| m.id);
        let mut ids: Vec<u32> = self
            .game
            .kin
            .iter()
            .filter(|k| k.downed <= 0.0 && self.game.seat(k.id).is_none())
            .map(|k| k.id)
            .collect();
        ids.sort_unstable();
        ids.iter().copied().find(|&id| id > me).or(ids.first().copied())
    }

    fn planning(&mut self, k: &Keys, aim: Vec2, free: bool) {
        let Some(kind) = self.plan else { return };
        let t = (aim.x.floor() as i32, aim.y.floor() as i32);
        if free && self.drag.is_none() {
            if k.left_hit {
                self.drag = Some((t, kind));
            } else if k.right_hit {
                self.drag = Some((t, MarkKind::Clear));
            }
        }
        if let Some((a, kind)) = self.drag
            && !k.left
            && !k.right
        {
            self.command(Cmd::Mark(kind, a, t));
            self.drag = None;
        }
    }

    /// Recipes found by picking up something they use get a short note.
    fn reveal_recipes(&mut self) {
        let mut names: Vec<String> = self
            .panels
            .discover(&self.game)
            .into_iter()
            .map(|r| item_def(crate::sim::db::db().recipes[r].out).label.clone())
            .collect();
        names.dedup();
        if names.is_empty() {
            return;
        }
        let lang = Lang::of(&self.settings.lang);
        let title = if names.len() == 1 {
            "New recipe".to_string()
        } else {
            lang.fill("{n} new recipes", &[("n", &names.len())])
        };
        let more = if names.len() > 3 { "…" } else { "" };
        let body = format!("{}{more}", lang.list(names.iter().take(3).map(String::as_str)));
        self.feed.toast(title, body, crate::ui::pen::GOLD);
    }

    fn drain_fx(&mut self) {
        let ear = self.game.player.body.center();
        self.audio.ear = ear;
        self.fx.ear = Some(ear);
        if self.menus.is_empty() {
            for (c, at, id) in std::mem::take(&mut self.fx.life.cues) {
                self.audio.pose(c, at, id);
            }
        }
        // The first big fish are told in words, after that they speak for themselves.
        if std::mem::take(&mut self.fx.life.hooked.fresh) {
            self.settings.fights += 1;
            if self.save_enabled {
                self.settings.save();
            }
        }
        self.fx.life.tips = self.settings.fishing_tips || self.settings.fights <= TOLD;
        for f in std::mem::take(&mut self.game.fx) {
            if self.menus.is_empty() {
                self.audio.handle(&f);
            }
            self.fx.handle(&f);
            match f {
                Fx::Toast { title, body, color } => {
                    if title.starts_with("Renown") || title.starts_with("Goal") {
                        self.audio.fanfare();
                    }
                    // Someone is lost: a while without music.
                    if color == Tone::Loss.color() {
                        self.audio.hush();
                    }
                    self.feed.toast(title, body, color);
                }
                Fx::Said { name, color, text, way, .. } => self.line.hear(name, color, text, way),
                Fx::Answer { text, ok } => self.line.answer(text, ok),
                Fx::Got { id, n } => {
                    self.feed.got(id, n);
                    self.hints.seen.got = true;
                    self.panels.seen.insert(id);
                    self.reveal_recipes();
                }
                Fx::Open(p) => {
                    self.hints.seen.opened_pack |= matches!(p, Panel::Station(_));
                    self.hints.seen.opened_kin |= p == Panel::Kin;
                    self.panels.show(match p {
                        Panel::Station(s) => Screen::Station(s),
                        Panel::Colony => Screen::Colony,
                        Panel::Kin => Screen::Kin,
                        Panel::Seal => Screen::Seal,
                        Panel::Travel => Screen::Travel,
                        Panel::Clan => Screen::Clan,
                    });
                    self.audio.click(true);
                }
                Fx::Morning => self.save(),
                Fx::Alone => self.panels.open = None,
                Fx::Sound(Sfx::Hurt, at) if at.distance(ear) < 1.5 => self.fx.hurt = 0.8,
                Fx::Ring { at, r, ping: true, .. } => {
                    if r >= 60.0 && self.settings.flashes {
                        self.fx.flash = 0.6;
                    }
                    self.ore_answers(at, r);
                }
                _ => {}
            }
        }
    }
    /// Veins inside a ring ring back, nearest first, as the ring reaches them.
    fn ore_answers(&mut self, at: Vec2, r: f32) {
        let mut veins: Vec<(f32, Vec2, i32)> = vec![];
        let (cx, cy, n) = (at.x as i32, at.y as i32, r.min(24.0) as i32);
        for y in cy - n..=cy + n {
            for x in cx - n..=cx + n {
                let d = tile_def(self.game.world.get(x, y));
                let p = vec2(x as f32 + 0.5, y as f32 + 0.5);
                let dist = p.distance(at);
                if d.ore && dist < r && !veins.iter().any(|v| v.1.distance(p) < 4.0) {
                    veins.push((dist, p, d.note));
                }
            }
        }
        veins.sort_by(|a, b| a.0.total_cmp(&b.0));
        let life = 0.35 + r * 0.075;
        for (dist, p, note) in veins.into_iter().take(12) {
            let delay = life * (1.0 - (1.0 - dist / r).powf(1.0 / 1.7));
            self.audio.answer(p, note, delay);
        }
    }

    fn music(&mut self, dt: f32) {
        let title = self.menus.first() == Some(&Menu::Title);
        // Alone, the world stands still under menus and panels, and its sounds stay as they are.
        if !title && !self.playing() && self.net.is_none() {
            self.audio.wait(dt);
            return;
        }
        let g = &self.game;
        let c = g.player.body.center();
        let (tx, ty) = (c.x as i32, c.y as i32);
        // How open the surroundings are decides the echo.
        let i = (self.time * 60.0) as i32 % 16;
        let a = i as f32 / 16.0 * std::f32::consts::TAU;
        let dir = vec2(a.cos(), a.sin());
        let mut d = 1.0;
        while d < 22.0 && !g.world.solid((c.x + dir.x * d) as i32, (c.y + dir.y * d) as i32) {
            d += 1.0;
        }
        let under = ty > g.world.surface_at(tx) + 3;
        let open = if under { d / 22.0 } else { 0.12 };
        self.space += (open - self.space) * 0.04;
        if let Some(l) = under.then(|| g.world.layer_index(ty) as i32 + g.world.level(ty))
            && self.last_layer != Some(l)
        {
            if self.last_layer.is_some() || l > 0 || g.day == 1 {
                let (name, hue) = g.world.region_name(tx, ty);
                let h = hue.map(|v| (150.0 + v * 130.0).min(255.0) as u8);
                let mut sub = format!("{} fathoms down", g.world.depth_m(c.y).max(1));
                if g.world.level(ty) > 0 {
                    // What is different here, in the words of its twists.
                    let s = g.world.stratum(g.world.stratum_at(ty));
                    sub = format!("Stratum {}. {}", s.index + 1, s.lines().collect::<Vec<_>>().join(" "));
                }
                self.feed.banner = Some((name, sub, h, 0.0));
            }
            self.last_layer = Some(l);
        }
        let hunted = g.mobs.iter().any(|m| m.def().boss || m.def().ai == Ai::Listener);
        // Water within a few tiles feeds the water ambience, and the nearest fire is heard from its place.
        let (mut wet, mut fire) = (0, (0.0, 0.0));
        for y in ty - 5..=ty + 5 {
            for x in tx - 10..=tx + 10 {
                if (x - tx).abs() <= 6 && (y - ty).abs() <= 4 {
                    let (l, lava) = g.world.liquid(x, y);
                    wet += u32::from(l > 0 && !lava);
                }
                if matches!(g.world.get(x, y), tile::HEARTH | tile::CAMPFIRE) {
                    let d = vec2(x as f32 + 0.5, y as f32 + 0.5) - c;
                    let near = 1.0 - d.length() / 11.0;
                    if near > fire.0 {
                        fire = (near, d.x / 12.0);
                    }
                }
            }
        }
        let (hx, hy) = g.world.hearth;
        let foe = |m: &Mob| {
            let at = m.body.center();
            hostile(m) && at.distance(c) < 9.0 && g.world.sees(c.x, c.y, at.x, at.y)
        };
        let mood = Mood {
            title,
            layer: g.world.layer_index(ty),
            snow: g.world.falls(tx) == Falls::Snow,
            foe: !title && g.mobs.iter().any(foe),
            still: g.ext.raid.is_some() || g.siege.is_some() || g.player.dead > 0.0,
            time: g.time,
            dusk: g.night_start(),
            weather: g.ext.nature.weather,
            depth: c.y - g.world.surface_at(tx) as f32,
            water: (wet as f32 / 14.0).min(1.0),
            fire,
            home: c.distance(vec2(hx as f32, hy as f32)) < 14.0,
            biome: g.world.biome_def_at(tx, ty),
            stir: g.stir,
            danger: g.tide.is_some() || hunted,
            space: self.space,
            hush: if g.tide.is_some() { 0.5 } else { 0.0 },
            life: g.wild_noise(c.x),
        };
        self.audio.tick(dt, &mood);
    }

    fn overlay(&self, aim: Vec2, title: bool) -> Overlay {
        let mut ov = Overlay { hide_player: title, drain: self.settings.drain, ..Default::default() };
        ov.between = self.between();
        if !self.playing() || self.over {
            return ov;
        }
        let g = &self.game;
        let t = (aim.x.floor() as i32, aim.y.floor() as i32);
        let held = g.player.held();
        if let Some(kind) = self.plan {
            ov.rooms = RoomShow::All;
            let (a, k) = self.drag.unwrap_or((t, kind));
            ov.drag = Some((a, t));
            if k == MarkKind::Build
                && let Some(id) = held.and_then(|s| item_def(s.id).tile)
            {
                ov.ghost = Some((t.0, t.1, id, true));
            }
            return ov;
        }
        if g.ext.rooms.at(t).is_some() && self.panels.open.is_none() {
            ov.rooms = RoomShow::At(t);
        }
        // Bare hands dig too: the first tree is felled with them.
        if held.is_none_or(|s| {
            let k = &item_def(s.id).kind;
            k.tool().is_some() || matches!(k, crate::sim::db::ItemKind::Blade { .. })
        }) {
            ov.target = g.dig_target(aim);
        }
        if let Some(s) = held {
            let d = item_def(s.id);
            let near =
                (vec2(t.0 as f32 + 0.5, t.1 as f32 + 0.5) - g.player.body.center()).length() < REACH + 2.0;
            if let Some(id) = d.tile
                && near
            {
                ov.ghost = Some((t.0, t.1, id, g.can_place(s.id, t.0, t.1, false)));
            }
        }
        ov
    }

    fn draw(&mut self, keys: &Keys, win: Vec2, aim: Vec2, pos: Vec2, dt: f32, title: bool) {
        let s = Self::pen_scale(win);
        let pointer = Pointer {
            at: keys.mouse / s,
            click: keys.left_hit,
            rclick: keys.right_hit,
            down: keys.left,
            wheel: keys.wheel,
            shift: keys.any(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]),
        };
        self.hud.0.clear();
        let mut pen = Pen::new(&self.atlas, &mut self.hud, win, s, pointer, self.time);
        pen.typed = self.typed;
        pen.lang = Lang::of(&self.settings.lang);
        pen.keen = self.game.tempered();
        let mut cmds = vec![];
        let mut act = None;
        // Panels cover the HUD; the pause menu leaves it visible behind.
        let veiled = self.menus.last().is_some_and(|m| *m != Menu::Pause);
        if !title && self.panels.open.is_none() && !veiled {
            let v = HudView {
                g: &self.game,
                feed: &self.feed,
                hints: &self.hints,
                cam: &self.cam,
                win,
                aim,
                plan: self.plan,
                words: &self.fx.words,
                life: &self.fx.life,
                fps: self.settings.fps.then_some((self.fps, self.work)),
                net: self
                    .net
                    .as_ref()
                    .map(|n| (n.ping(), matches!(n.link(), Link::Reconnecting(_))))
                    .or(self.shown_net),
            };
            if !self.menus.is_empty() {
                pen.p = Pointer { at: vec2(-99.0, -99.0), ..Default::default() };
            }
            if let Some(i) = hud(&mut pen, &v) {
                self.game.player.sel = i;
            }
            self.line.draw(&mut pen, dt);
            pen.p = pointer;
        }
        if self.menus.is_empty() {
            cmds = self.panels.draw(&mut pen, &self.game);
        } else if let Some(m) = self.menus.last() {
            act = menu::draw(&mut pen, *m, &mut self.state, &mut self.settings, &self.game, title);
        }
        pen.finish();
        if self.fade > 0.0 {
            let a = (self.fade.clamp(0.0, 1.0) * 255.0) as u8;
            pen.fill(crate::ui::pen::rect(0.0, 0.0, pen.w, pen.h), [6, 3, 10, a]);
        }
        if std::mem::take(&mut self.state.ticked) {
            self.audio.hover();
        }
        self.over = pen.over;
        let clicked = pen.clicked;
        if let Some(up) = clicked {
            self.audio.click(up);
        }
        for c in cmds {
            self.command(c);
        }
        for (s, k) in std::mem::take(&mut self.panels.strikes) {
            self.audio.work(s, k);
        }
        if !title && self.panels.open.is_some() {
            self.drain_fx();
        }
        if let Some(a) = act {
            self.act(a);
        }
        if title && self.state.slots.is_empty() {
            self.refresh_slots();
        }
        let _ = pos;
    }

    /// Builds the world sprites and renders everything to `out`.
    pub fn render(&mut self, gpu: &mut Gpu, out: &wgpu::TextureView, win: Vec2, mouse: Vec2, dt: f32) {
        let title = self.menus.first() == Some(&Menu::Title);
        let k = self.between();
        let now = self.game.player.body.pos;
        let mut pos = if self.prev.distance(now) > 3.0 { now } else { self.prev.lerp(now, k) };
        if let Some(n) = &self.net {
            pos += n.offset;
        }
        let aim = self.cam.to_world(mouse, win);
        let ov = self.overlay(aim, title);
        let g = self.frame.build(&mut self.game, &self.atlas, &mut self.cam, &self.fx, &ov, win, pos, dt);
        let f = &mut self.frame;
        gpu.frame(&g, &mut f.far, &mut f.grove, &f.light.map, [&f.world, &f.glow, &self.hud], out);
        self.ambient();
    }
    fn ambient(&mut self) {
        let l = &self.frame.light;
        let m = crate::gfx::light::MARGIN;
        let view = (l.x + m, l.y + m, l.w - 2 * m, l.h - 2 * m);
        if self.menus.is_empty() && self.panels.open.is_none() || self.menus.first() == Some(&Menu::Title) {
            self.fx.ambient(&self.game, view);
        }
    }

    /// Watches a join attempt and puts its answer on the connecting screen.
    fn connecting(&mut self, dt: f32) {
        self.state.conn.t += dt;
        if std::mem::take(&mut self.state.servers_changed) && self.save_enabled {
            self.state.servers.save();
        }
        if let Some(e) = self.join_error.take() {
            self.state.conn.error = Some(e.to_string());
        }
    }

    /// Starts making or reading a world on another thread and shows the loading screen.
    fn prepare(
        &mut self,
        slot: usize,
        name: String,
        job: impl FnOnce() -> Result<Game, String> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(job());
        });
        self.state.load = menu::LoadView { name, ..Default::default() };
        self.menus.push(Menu::Loading);
        self.prep = Some(Prep { rx, slot, game: None, t: 0.0 });
    }
    /// Fills the bar while the world is made, then fades to black and steps in.
    fn preparing(&mut self, dt: f32) {
        let Some(p) = &mut self.prep else { return };
        p.t += dt;
        if p.game.is_none() {
            match p.rx.try_recv() {
                Ok(Ok(g)) => p.game = Some(g),
                Err(mpsc::TryRecvError::Empty) => {}
                failed => {
                    let e = match failed {
                        Ok(Err(e)) => e,
                        _ => "the world could not be made".into(),
                    };
                    eprintln!("load: {e}");
                    self.prep = None;
                    self.menus.retain(|m| *m != Menu::Loading);
                    self.state.note = format!("Could not open that world: {e}");
                    return;
                }
            }
        }
        let l = &mut self.state.load;
        (l.t, l.ready) = (p.t, p.game.is_some());
        // Most of the bar fills by itself while waiting; the rest when the world is there.
        let goal = if l.ready { 1.0 } else { 0.85 * (1.0 - (-p.t / 1.4).exp()) };
        l.k = (l.k + (goal - l.k) * (dt * if l.ready { 9.0 } else { 3.0 }).min(1.0)).min(1.0);
        if l.ready && l.k > 0.98 && p.t >= LOAD_MIN {
            self.fade = (self.fade + dt / 0.3).min(1.0);
            if self.fade >= 1.0
                && let Some(Prep { slot, game: Some(g), .. }) = self.prep.take()
            {
                let fresh = g.stats.play_secs < 1.0 && g.day == 1;
                self.enter(g, Some(slot));
                if fresh {
                    self.save();
                }
            }
        }
    }

    fn act(&mut self, a: Act) {
        match a {
            Act::Go(m) => {
                if m == Menu::Worlds {
                    self.refresh_slots();
                }
                self.state.sel = 0;
                self.menus.push(m);
            }
            Act::Back => {
                if self.menus.pop() == Some(Menu::Connecting) {
                    self.cancel_join();
                }
                self.state.sel = 0;
                self.state.focus = None;
                if self.save_enabled {
                    self.settings.save();
                }
            }
            Act::Resume => self.menus.clear(),
            Act::Join { name, addr, player, keep } => {
                self.settings.player.clone_from(&player);
                self.state.servers.joined(&name, &addr, crate::ui::servers::now(), keep);
                if self.save_enabled {
                    self.settings.save();
                    self.state.servers.save();
                }
                self.state.conn =
                    crate::ui::servers::ConnView { name, addr: addr.clone(), ..Default::default() };
                self.state.sel = 0;
                self.menus.push(Menu::Connecting);
                self.start_join(&addr, &player);
            }
            Act::Load(i) => {
                let name = self.state.slots.get(i).cloned().flatten().map_or(String::new(), |s| s.name);
                self.prepare(i, name, move || save::load(&save::slot(i)));
            }
            Act::Create { slot, seed, name } => {
                let seed = parse_seed(&seed);
                let shown =
                    if name.is_empty() { crate::sim::worldgen::preview(seed).name } else { name.clone() };
                self.state.seed.clear();
                self.state.name.clear();
                self.state.focus = None;
                self.prepare(slot, shown, move || {
                    let mut g = Game::new(seed);
                    if !name.is_empty() {
                        g.world.name = name;
                    }
                    Ok(g)
                });
            }
            Act::Delete(i) => {
                if let Err(e) = std::fs::remove_file(save::slot(i)) {
                    eprintln!("delete: {e}");
                }
                self.refresh_slots();
            }
            Act::Settings => self.apply_settings(),
            Act::Language => {
                self.apply_settings();
                self.refresh_slots();
            }
            Act::ToTitle => {
                self.leave_server();
                self.save();
                self.slot = None;
                crate::sim::pack::own();
                self.enter(title_world(clock_seed()), None);
                self.feed = Feed::default();
                self.menus = vec![Menu::Title];
                self.refresh_slots();
                self.dress_title();
            }
            Act::Quit => {
                self.leave_server();
                self.quit = true;
            }
        }
    }
}
