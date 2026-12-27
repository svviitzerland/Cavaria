//! Multiplayer: the saved servers, the join/edit form and the connecting screen.
//! The network itself lives elsewhere; this module only ever returns `Act::Join`.
use super::lang::Lang;
use super::menu::{Act, Field, Menu, MenuState, hover, step};
use super::pen::{BAD, DIM, GOOD, INK, Pen, WARN, rect};
use crate::net::{Answer, PROTOCOL, remote};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::time::{Duration, Instant};

pub const PORT: u16 = 7777;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Server {
    pub name: String,
    /// `host:port`, already checked.
    pub addr: String,
    /// When it was last joined, in seconds since 1970; 0 for never.
    pub last: u64,
}

/// Saved next to the settings, never inside a world.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Servers {
    pub list: Vec<Server>,
}
impl Servers {
    fn path() -> std::path::PathBuf {
        crate::sim::save::dir().join("servers.ron")
    }
    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| ron::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        if let Ok(s) = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            && let Err(e) = crate::sim::save::write_atomic(&Self::path(), s.as_bytes())
        {
            eprintln!("could not save the server list: {e}");
        }
    }
    /// Remembers a join: an address already listed moves to the top. A new one is added only
    /// when the player asked to keep it.
    pub fn joined(&mut self, name: &str, addr: &str, now: u64, keep: bool) {
        let s = match self.list.iter().position(|s| s.addr == addr) {
            Some(i) => self.list.remove(i),
            None if keep => Server { name: name.to_string(), addr: addr.to_string(), last: 0 },
            None => return,
        };
        self.list.insert(0, Server { last: now, ..s });
    }
}

/// Asks the servers in the list how they are doing, each on a thread of its own.
#[derive(Default)]
pub struct Watch {
    seen: HashMap<String, Seen>,
}
struct Seen {
    asked: Instant,
    waiting: Option<Receiver<Option<Answer>>>,
    /// Whether it was heard out once, and its last answer, if it gave one.
    heard: bool,
    said: Option<Answer>,
}
/// How often the servers are asked while the list is open.
const EVERY: Duration = Duration::from_secs(10);

impl Watch {
    /// Takes the answers that came, and asks whoever was not asked for a while.
    pub fn tend(&mut self, servers: &Servers) {
        for s in &servers.list {
            if let Some(e) = self.seen.get_mut(&s.addr) {
                match e.waiting.as_ref().map(Receiver::try_recv) {
                    Some(Ok(a)) => (e.heard, e.said, e.waiting) = (true, a, None),
                    Some(Err(TryRecvError::Disconnected)) => e.waiting = None,
                    Some(Err(TryRecvError::Empty)) | None => {}
                }
                if e.waiting.is_some() || e.asked.elapsed() < EVERY {
                    continue;
                }
            }
            let (tx, rx) = sync_channel(1);
            let addr = s.addr.clone();
            std::thread::spawn(move || {
                let _ = tx.send(remote::ask(&addr).ok());
            });
            let (heard, said) = self.seen.remove(&s.addr).map_or((false, None), |e| (e.heard, e.said));
            let e = Seen { asked: Instant::now(), waiting: Some(rx), heard, said };
            self.seen.insert(s.addr.clone(), e);
        }
    }
    /// Puts an answer in without asking (pictures and tests).
    pub fn set(&mut self, addr: &str, said: Option<Answer>) {
        let e = Seen { asked: Instant::now(), waiting: None, heard: true, said };
        self.seen.insert(addr.to_string(), e);
    }
    fn of(&self, lang: Lang, addr: &str) -> State {
        let Some(e) = self.seen.get(addr).filter(|e| e.heard) else { return State::Unknown };
        match &e.said {
            None => State::Silent,
            Some(a) if a.trouble().is_some() => {
                let v = &a.status.version;
                State::Other(if a.status.protocol > PROTOCOL {
                    lang.fill("Runs v{v}. Update your game to join.", &[("v", &v)])
                } else {
                    lang.fill("Still runs v{v}. It has to be updated.", &[("v", &v)])
                })
            }
            Some(a) => State::Open { players: a.status.players, max: a.status.max, ping: a.ping },
        }
    }
}
/// What is known of a server.
enum State {
    Unknown,
    Silent,
    /// Its version and this one do not play together, and what to do about it.
    Other(String),
    Open {
        players: u32,
        max: u32,
        ping: u32,
    },
}

/// What the form is for: joining a server by its address, or changing a saved one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mode {
    #[default]
    Join,
    Edit(usize),
}

#[derive(Clone, Debug)]
pub struct Form {
    pub mode: Mode,
    pub name: String,
    pub addr: String,
    /// Keep the server in the list after joining. On unless the player turns it off.
    pub keep: bool,
}
impl Default for Form {
    fn default() -> Self {
        Self { mode: Mode::Join, name: String::new(), addr: String::new(), keep: true }
    }
}

/// The connecting screen: who, where, and what went wrong if anything.
#[derive(Clone, Default, Debug)]
pub struct ConnView {
    pub name: String,
    pub addr: String,
    pub t: f32,
    pub error: Option<String>,
}

/// Checks an address and adds the default port. Errors are short enough to sit under the box.
pub fn parse_addr(s: &str) -> Result<String, &'static str> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Type the server's address");
    }
    if s.contains(char::is_whitespace) {
        return Err("No spaces in an address");
    }
    // Bracketed IPv6 keeps its colons: [::1]:7777.
    let (host, port) = match s.rsplit_once(':') {
        Some((h, p)) if !h.contains(':') || h.ends_with(']') => (h, Some(p)),
        _ => (s, None),
    };
    if host.is_empty() {
        return Err("Type the host before the port");
    }
    let port = match port {
        None => PORT,
        Some(p) => match p.parse::<u16>() {
            Ok(n) if n > 0 => n,
            _ => return Err("The port is a number, 1 to 65535"),
        },
    };
    Ok(format!("{host}:{port}"))
}

/// A player name: 1 to 16 letters, digits, spaces, `-` or `_`.
pub fn check_player(s: &str) -> Result<(), &'static str> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Pick a name");
    }
    if s.chars().count() > 16 {
        return Err("16 letters at most");
    }
    if !s.chars().all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_') {
        return Err("Letters, digits, - and _ only");
    }
    Ok(())
}

/// "just now", "5 min ago", "3 h ago", "2 days ago".
pub fn ago(lang: Lang, then: u64, now: u64) -> String {
    if then == 0 {
        return "never played".into();
    }
    let s = now.saturating_sub(then);
    match s {
        0..60 => "just now".into(),
        60..3600 => lang.fill("{n} min ago", &[("n", &(s / 60))]),
        3600..86_400 => lang.fill("{n} h ago", &[("n", &(s / 3600))]),
        86_400..172_800 => "yesterday".into(),
        _ => lang.fill("{n} days ago", &[("n", &(s / 86_400))]),
    }
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Lets go of the keyboard and opens the form.
pub fn open_form(st: &mut MenuState, mode: Mode) -> Act {
    let (name, addr) = match mode {
        Mode::Edit(i) => {
            st.servers.list.get(i).map_or_else(Default::default, |s| (s.name.clone(), s.addr.clone()))
        }
        Mode::Join => (String::new(), String::new()),
    };
    st.form = Form { mode, name, addr, keep: true };
    st.focus = Some(Field::Address);
    Act::Go(Menu::ServerForm)
}

const ROW: f32 = 76.0;
const SHOWN: usize = 4;

pub fn list(p: &mut Pen, st: &mut MenuState) -> Option<Act> {
    let cx = p.w * 0.5;
    let f = rect((cx - 400.0).round(), (p.h * 0.5 - 270.0).round(), 800.0, 540.0);
    p.frame(f);
    p.centered(cx, f.y + 18.0, 40.0, "Multiplayer", [255, 214, 130, 255]);
    let n = st.servers.list.len();
    // Rows first, then the two buttons along the bottom.
    let rows = n + 2;
    step(st, rows);
    let v = rect(f.x + 30.0, f.y + 74.0, f.w - 60.0, ROW * SHOWN as f32 - 6.0);
    if st.sel < n {
        // Keep the keyboard's row in view.
        let top = st.sel as f32 * ROW;
        st.mscroll = st.mscroll.clamp(top + ROW - v.h, top);
    }
    p.scroll(v, n as f32 * ROW - 6.0, &mut st.mscroll);
    let t = now();
    let mut go = None;
    if n == 0 {
        p.centered(cx, v.y + 104.0, 30.0, "No servers yet. Join one with its address.", [170, 150, 160, 255]);
    }
    for i in 0..n {
        let y = v.y + i as f32 * ROW - st.mscroll;
        if y < v.y - 1.0 || y + ROW - 6.0 > v.y + v.h + 1.0 {
            continue;
        }
        let r = rect(v.x, y, v.w - 12.0, ROW - 6.0);
        let s = st.servers.list[i].clone();
        let hot = st.sel == i;
        let (h, c) = p.hit(r);
        hover(st, h, i);
        p.solid(r, [16, 10, 18]);
        let face = r.inset(2.0);
        p.solid(face, if hot { [70, 48, 56] } else { [36, 26, 42] });
        p.solid(rect(face.x, face.y, face.w, 2.0), if hot { [120, 86, 80] } else { [56, 42, 60] });
        if hot {
            p.border(r, 2.0, [255, 208, 120, 255]);
        }
        // Neutral until the server has answered: never a made-up count.
        let state = st.watch.of(p.lang, &s.addr);
        let (lamp, word) = match &state {
            State::Unknown => ([120, 110, 120], "Asking".to_string()),
            State::Silent => (BAD, "No answer".into()),
            State::Other(why) => (WARN, why.clone()),
            State::Open { ping, .. } => (GOOD, p.lang.fill("Online, {ping} ms", &[("ping", &ping)])),
        };
        let fits = !matches!(state, State::Other(_));
        let dot = rect(r.x + 18.0, r.y + 18.0, 12.0, 12.0);
        p.solid(dot, [16, 10, 18]);
        p.solid(dot.inset(2.0), lamp);
        if p.hover(rect(dot.x - 6.0, dot.y - 6.0, 24.0, 24.0)) {
            p.tip(word, DIM);
        }
        p.as_is(|p| p.text(r.x + 44.0, r.y + 6.0, 30.0, &p.clip(&s.name, r.w - 330.0), INK));
        match &state {
            State::Other(why) => p.text(r.x + 44.0, r.y + 40.0, 20.0, &p.clip(why, r.w - 386.0), WARN),
            _ => p.text(r.x + 44.0, r.y + 40.0, 20.0, &s.addr, DIM),
        };
        if hot || h {
            let b = |k: f32, w: f32| rect(r.x + r.w - k, r.y + 13.0, w, 44.0);
            let (_, join) = p.plate(b(126.0, 114.0), "Join", 30.0, fits, fits);
            let (_, edit) = p.plate(b(222.0, 88.0), "Edit", 20.0, false, true);
            let (_, del) = p.plate(b(330.0, 100.0), "Remove", 20.0, false, true);
            if join && fits {
                go = Some(join_act(st, &s));
            } else if edit {
                go = Some(open_form(st, Mode::Edit(i)));
            } else if del {
                st.servers.list.remove(i);
                st.servers_changed = true;
                st.sel = st.sel.min(st.servers.list.len());
                return None;
            } else if c {
                // A second click on the same row soon after joins.
                if fits && st.last_click.1 == i && p.time - st.last_click.0 < 0.4 {
                    go = Some(join_act(st, &s));
                }
                st.last_click = (p.time, i);
            }
        } else {
            let quiet = [150, 132, 146];
            if let State::Open { players, max, .. } = state {
                p.right(
                    r.x + r.w - 18.0,
                    r.y + 12.0,
                    20.0,
                    &p.lang.fill("{players} of {most} playing", &[("players", &players), ("most", &max)]),
                    INK,
                );
                p.right(r.x + r.w - 18.0, r.y + 40.0, 20.0, &ago(p.lang, s.last, t), quiet);
            } else {
                p.right(r.x + r.w - 18.0, r.y + 26.0, 20.0, &ago(p.lang, s.last, t), quiet);
            }
        }
    }
    let by = f.y + f.h - 80.0;
    let wide = f.w - 60.0 - 170.0;
    let spots = [rect(f.x + 30.0, by, wide, 54.0), rect(f.x + f.w - 30.0 - 156.0, by, 156.0, 54.0)];
    for (k, (label, r)) in ["Join a Server", "Back"].into_iter().zip(spots).enumerate() {
        let (h, c) = p.plate(r, label, 30.0, st.sel == n + k, true);
        hover(st, h, n + k);
        let enter = st.nav.enter && st.sel == n + k && go.is_none();
        if c || enter {
            if enter {
                p.clicked = Some(true);
            }
            go = Some(match k {
                0 => open_form(st, Mode::Join),
                _ => Act::Back,
            });
        }
    }
    if go.is_none()
        && st.nav.enter
        && let Some(s) = st.servers.list.get(st.sel).cloned()
        && !matches!(st.watch.of(p.lang, &s.addr), State::Other(_))
    {
        p.clicked = Some(true);
        go = Some(join_act(st, &s));
    }
    go
}

fn join_act(st: &MenuState, s: &Server) -> Act {
    Act::Join { name: s.name.clone(), addr: s.addr.clone(), player: st.player.trim().to_string(), keep: true }
}

/// One form for a server: join it by address (and keep it in the list), or edit a saved one.
pub fn form(p: &mut Pen, st: &mut MenuState) -> Option<Act> {
    let cx = p.w * 0.5;
    let join = st.form.mode == Mode::Join;
    let fields: &[(Field, &str)] =
        &[(Field::Address, "Address"), (Field::ServerName, "Name (optional)"), (Field::Player, "Your name")];
    // Joining has one more line: the switch that keeps the server in the list.
    let tall = 196.0 + fields.len() as f32 * 104.0 + if join { 44.0 } else { 0.0 };
    let f = rect((cx - 320.0).round(), (p.h * 0.5 - tall * 0.5).round(), 640.0, tall);
    p.frame(f);
    let title = if join { "Join a Server" } else { "Edit Server" };
    p.centered(cx, f.y + 18.0, 40.0, title, [255, 214, 130, 255]);
    if st.nav.tab {
        let i = fields.iter().position(|x| Some(x.0) == st.focus).map_or(0, |i| (i + 1) % fields.len());
        st.focus = Some(fields[i].0);
    }
    let addr = parse_addr(&st.form.addr);
    let who = check_player(&st.player);
    let mut focus = None;
    let mut clicked = false;
    for (k, (fld, label)) in fields.iter().enumerate() {
        let y = f.y + 76.0 + k as f32 * 104.0;
        p.text(f.x + 34.0, y, 20.0, label, [214, 196, 184]);
        let (text, hint) = match fld {
            Field::ServerName => (st.form.name.clone(), "A Cavaria server"),
            Field::Address => (st.form.addr.clone(), "host or host:7777"),
            _ => (st.player.clone(), "Your name"),
        };
        let mut on = st.focus == Some(*fld);
        p.field_pt(rect(f.x + 30.0, y + 24.0, f.w - 60.0, 48.0), &text, hint, &mut on, 30.0);
        clicked |= p.p.click;
        if on {
            focus = Some(*fld);
        }
        // Problems are said once, quietly, under the box; only after something was typed.
        let err = match fld {
            Field::Address if !st.form.addr.is_empty() => addr.as_ref().err().copied(),
            Field::Player if !st.player.is_empty() => who.err(),
            _ => None,
        };
        if let Some(e) = err {
            p.text(f.x + 34.0, y + 74.0, 20.0, e, [240, 150, 130]);
        }
    }
    if clicked {
        st.focus = focus;
    }
    if join {
        let y = f.y + 76.0 + fields.len() as f32 * 104.0;
        p.toggle(rect(f.x + 34.0, y, f.w - 68.0, 26.0), "Save to my server list", &mut st.form.keep);
    }
    let ok = addr.is_ok() && who.is_ok();
    let by = f.y + f.h - 80.0;
    let label = if join { "Join" } else { "Save" };
    let (_, go) = p.plate(rect(f.x + 30.0, by, f.w - 60.0 - 170.0, 54.0), label, 30.0, ok, ok);
    let (_, back) = p.plate(rect(f.x + f.w - 30.0 - 156.0, by, 156.0, 54.0), "Back", 30.0, false, true);
    if back {
        return Some(Act::Back);
    }
    if !(go || st.nav.enter && ok) {
        return None;
    }
    if !go {
        p.clicked = Some(true);
    }
    let addr = addr.unwrap_or_default();
    let name = match st.form.name.trim() {
        "" => addr.clone(),
        n => n.to_string(),
    };
    st.focus = None;
    match st.form.mode {
        Mode::Join => {
            let (player, keep) = (st.player.trim().to_string(), st.form.keep);
            Some(Act::Join { name, addr, player, keep })
        }
        Mode::Edit(i) => {
            if let Some(s) = st.servers.list.get_mut(i) {
                (s.name, s.addr) = (name, addr);
            }
            st.servers_changed = true;
            Some(Act::Back)
        }
    }
}

/// Connecting, or why it failed.
pub fn connecting(p: &mut Pen, st: &mut MenuState) -> Option<Act> {
    let cx = p.w * 0.5;
    let f = rect((cx - 300.0).round(), (p.h * 0.5 - 150.0).round(), 600.0, 300.0);
    p.frame(f);
    let c = &st.conn;
    match &c.error {
        None => {
            p.centered(cx, f.y + 22.0, 40.0, "Connecting", [255, 214, 130, 255]);
            p.as_is(|p| p.centered(cx, f.y + 80.0, 30.0, &p.clip(&c.name, f.w - 80.0), [244, 234, 214, 255]));
            if c.name != c.addr {
                p.centered(cx, f.y + 116.0, 20.0, &c.addr, [164, 154, 168, 255]);
            }
            // A lamp sliding along the track: moving, never blinking.
            let bar = rect(f.x + 70.0, f.y + 160.0, f.w - 140.0, 16.0);
            p.solid(bar, [16, 10, 18]);
            p.solid(bar.inset(2.0), [40, 30, 46]);
            let k = (c.t * 1.6).sin() * 0.5 + 0.5;
            let w = 90.0;
            let x = (bar.x + 2.0 + (bar.w - 4.0 - w) * k).round();
            p.solid(rect(x, bar.y + 2.0, w, bar.h - 4.0), [232, 152, 72]);
            p.solid(rect(x, bar.y + 2.0, w, 2.0), [255, 214, 140]);
        }
        Some(e) => {
            p.centered(cx, f.y + 22.0, 40.0, "Could not join", [240, 150, 130, 255]);
            p.as_is(|p| p.centered(cx, f.y + 80.0, 30.0, &p.clip(&c.name, f.w - 80.0), [244, 234, 214, 255]));
            let mut y = f.y + 124.0;
            for l in p.wrap(&p.lang.said(e), f.w - 80.0, 20.0) {
                p.centered(cx, y, 20.0, &l, [214, 196, 184, 255]);
                y += 22.0;
            }
        }
    }
    let label = if c.error.is_some() { "Back" } else { "Cancel" };
    let (_, b) = p.plate(rect(cx - 90.0, f.y + f.h - 78.0, 180.0, 52.0), label, 30.0, true, true);
    (b || st.nav.enter).then_some(Act::Back)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_and_given_the_default_port() {
        assert_eq!(parse_addr("play.example.org"), Ok("play.example.org:7777".into()));
        assert_eq!(parse_addr(" 10.0.0.2:9000 "), Ok("10.0.0.2:9000".into()));
        assert_eq!(parse_addr("[::1]:8000"), Ok("[::1]:8000".into()));
        assert!(parse_addr("").is_err());
        assert!(parse_addr("host:port").is_err());
        assert!(parse_addr("host:70000").is_err());
        assert!(parse_addr("my host").is_err());
        assert!(parse_addr(":7777").is_err());
    }

    #[test]
    fn joining_moves_a_server_to_the_top_and_remembers_new_ones() {
        let mut s = Servers::default();
        s.joined("A", "a:7777", 10, true);
        s.joined("B", "b:7777", 20, true);
        s.joined("again", "a:7777", 30, false);
        assert_eq!(s.list.len(), 2);
        assert_eq!((s.list[0].name.as_str(), s.list[0].last), ("A", 30));
        s.joined("C", "c:7777", 40, false);
        assert_eq!(s.list.len(), 2, "a server joined once without saving is not added");
    }

    #[test]
    fn names_and_times_read_simply() {
        assert!(check_player("Bo Wick").is_ok());
        assert!(check_player("").is_err());
        assert!(check_player("a/b").is_err());
        assert_eq!(ago(Lang::ENGLISH, 0, 100), "never played");
        assert_eq!(ago(Lang::ENGLISH, 100, 100 + 7200), "2 h ago");
    }
}
