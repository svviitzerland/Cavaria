//! What is always on screen while playing.
use super::kin::{tag_pill, tag_style};
use super::lang::Lang;
use super::lore;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Icon, Pen, Rect, Rgb, TEAL, WARN, rect};
use crate::gfx::camera::{Camera, PX};
use crate::gfx::renderer::Look;
use crate::sim::db::{
    Ai, Buff, Charm, ItemId, ItemKind, Trick, db, find_item, find_tile, item_def, tile, tile_def,
};
use crate::sim::feel::Felt;
use crate::sim::game::{Game, MarkKind};
use crate::sim::ice::{DRILL, is_ice};
use crate::sim::inv::HOTBAR;
use crate::sim::kin::Task;
use crate::sim::life::Own;
use crate::sim::renown::Test;
use crate::sim::season::{Now, Season, table};
use crate::sim::strata::SEALS;
use glam::{Vec2, vec2};

/// What an alert is about, which decides its colour, icon, place in the queue and how long it stays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertKind {
    Danger,
    Discovery,
    Colony,
    Info,
}
impl AlertKind {
    /// Sorts a message from the simulation by its words and colour. The simulation only says
    /// title, body and colour, so the HUD decides how loudly to say it.
    pub fn of(title: &str, body: &str, color: Rgb) -> Self {
        let t = title.to_lowercase();
        let has = |w: &[&str]| w.iter().any(|w| t.contains(w));
        if has(&["goal", "renown", "a gift", " is open", "brought down"])
            || body == "Discovered"
            || t.starts_with('"')
        {
            return AlertKind::Discovery;
        }
        let reddish = color[0] >= 225 && color[1] <= 135 && color[2] <= 135;
        if reddish
            || has(&["dimmer", "raid", "hush", "listener", "is down", "stirs", "could not", "broke off"])
        {
            return AlertKind::Danger;
        }
        let lower = body.chars().next().is_some_and(char::is_lowercase);
        if lower
            || has(&[
                "kin",
                "joins",
                "will work",
                "grateful",
                "goes home",
                "head home",
                "answer",
                "is saved",
                "call you",
                "trader",
                "market",
                "pedlar",
                "someone",
            ])
        {
            return AlertKind::Colony;
        }
        AlertKind::Info
    }
    pub fn color(self) -> Rgb {
        match self {
            AlertKind::Danger => [255, 108, 92],
            AlertKind::Discovery => [255, 204, 104],
            AlertKind::Colony => [240, 164, 112],
            AlertKind::Info => [176, 190, 214],
        }
    }
    fn life(self) -> f32 {
        match self {
            AlertKind::Danger => 8.0,
            AlertKind::Discovery => 5.5,
            AlertKind::Colony => 5.0,
            AlertKind::Info => 4.5,
        }
    }
}

/// A short notice on the left. The full text is kept for hovering and the log.
pub struct Alert {
    pub kind: AlertKind,
    pub icon: Icon,
    pub title: String,
    /// One short line under the title, if the body is brief enough to read at a glance.
    pub sub: String,
    pub body: String,
    /// Title and sub already say everything the body does.
    pub full: bool,
    pub t: f32,
    /// How many times the same notice came in while it was showing.
    pub n: u32,
    /// Drawn position, eased towards its place in the stack.
    pub y: f32,
}
impl Alert {
    pub fn new(title: String, body: String, color: Rgb) -> Self {
        let kind = AlertKind::of(&title, &body, color);
        let t = title.to_lowercase();
        let icon = if t.starts_with("goal") {
            Icon::Check
        } else if t.starts_with("renown") || t.starts_with('"') {
            Icon::Note
        } else if t.contains("hush") || t.contains("moon") || t.contains("tide") {
            Icon::Moon
        } else {
            match kind {
                AlertKind::Danger => Icon::Warn,
                AlertKind::Discovery => Icon::Star,
                AlertKind::Colony => Icon::Person,
                AlertKind::Info => Icon::Info,
            }
        };
        // "Goal reached / Fell a tree" reads better as just the goal, ticked.
        let (title, body) = if t == "goal reached" { (body.clone(), String::new()) } else { (title, body) };
        let lower = body.chars().next().is_some_and(char::is_lowercase);
        let (title, sub) = if lower {
            // "Bo Wick" + "woke up happy" is one sentence.
            (format!("{title} {}", body.trim_end_matches('.')), String::new())
        } else if body != "Discovered" && first_sentence(&body).chars().count() <= 40 {
            (title, first_sentence(&body).to_string())
        } else {
            (title, String::new())
        };
        let full =
            lower || body.is_empty() || body == "Discovered" || body.trim_end_matches(['.', '!']) == sub;
        Alert { kind, icon, title, sub, body, full, t: 0.0, n: 1, y: -1.0 }
    }
    pub fn life(&self) -> f32 {
        self.kind.life()
    }
    /// Title and line underneath, in the language of the player.
    fn words(&self, lang: Lang) -> (String, String) {
        let body = lang.said(&self.body);
        // Somebody and what they did, see `new`.
        let does = self.body.trim_end_matches('.');
        if self.body.starts_with(char::is_lowercase)
            && let Some(who) = self.title.strip_suffix(does)
        {
            let who = lang.said(who.trim_end());
            return (format!("{who} {}", body.trim_end_matches('.')), String::new());
        }
        let sub = if self.sub.is_empty() { "" } else { first_sentence(&body) };
        (lang.said(&self.title), sub.to_string())
    }
    fn height(&self) -> f32 {
        if self.sub.is_empty() { 30.0 } else { 46.0 }
    }
}

/// The first sentence, without its full stop: "3 raiders from the east. They want..." gives the count.
fn first_sentence(t: &str) -> &str {
    t.split(". ").next().unwrap_or(t).trim_end_matches(['.', '!'])
}

#[derive(Default)]
pub struct Feed {
    pub alerts: Vec<Alert>,
    /// The last few notices in full, newest last.
    pub log: Vec<(String, String)>,
    /// Item, count and age of recent pickups.
    pub got: Vec<(ItemId, u32, f32)>,
    /// Large centred title, as when entering a layer.
    pub banner: Option<(String, String, Rgb, f32)>,
}
/// Alerts on screen at once; the rest wait their turn.
const SHOWN: usize = 4;
impl Feed {
    pub fn toast(&mut self, title: String, body: String, color: Rgb) {
        self.log.push((title.clone(), body.clone()));
        if self.log.len() > 40 {
            self.log.remove(0);
        }
        let a = Alert::new(title, body, color);
        if let Some(o) = self.alerts.iter_mut().find(|o| o.title == a.title && o.sub == a.sub) {
            o.n += 1;
            // Stay up, and bounce again so the count is noticed.
            o.t = o.t.min(0.12);
            return;
        }
        // Danger jumps the queue, but never pushes off what is already on screen.
        let n = self.alerts.len();
        let waiting = |(i, o): (usize, &Alert)| i >= SHOWN && o.kind != AlertKind::Danger;
        let at = if a.kind == AlertKind::Danger {
            self.alerts.iter().enumerate().position(waiting).unwrap_or(n)
        } else {
            n
        };
        self.alerts.insert(at, a);
    }
    pub fn got(&mut self, id: ItemId, n: u32) {
        if n == 0 {
            return;
        }
        match self.got.iter_mut().find(|g| g.0 == id) {
            Some(g) => {
                g.1 += n;
                g.2 = 0.0;
            }
            None => self.got.push((id, n, 0.0)),
        }
        if self.got.len() > 6 {
            self.got.remove(0);
        }
    }
    pub fn tick(&mut self, dt: f32) {
        for a in self.alerts.iter_mut().take(SHOWN) {
            a.t += dt;
        }
        self.alerts.retain(|a| a.t < a.life());
        // Each slides to its place in the stack instead of jumping when one above leaves.
        let mut y = 0.0;
        for a in self.alerts.iter_mut().take(SHOWN) {
            a.y = if a.y < 0.0 { y } else { a.y + (y - a.y) * (dt * 12.0).min(1.0) };
            y += a.height() + 6.0;
        }
        for g in &mut self.got {
            g.2 += dt;
        }
        self.got.retain(|g| g.2 < 3.5);
        if let Some(b) = &mut self.banner {
            b.3 += dt;
            if b.3 > 4.5 {
                self.banner = None;
            }
        }
    }
}

/// Fades in and out over a lifetime.
fn fade(t: f32, life: f32) -> u8 {
    ((t * 5.0).min((life - t) * 2.5).clamp(0.0, 1.0) * 255.0) as u8
}

pub fn item_tip(p: &mut Pen, g: &Game, id: ItemId) {
    let d = item_def(id);
    p.tip(g.item_label(id), GOLD);
    let keen = g.keen(id);
    if let Some((t, power, tier)) = g.keen_tool(id) {
        let name = ["Hands", "Pick", "Axe", "Shovel"][t as usize];
        p.tip(
            p.lang.fill(
                "{tool} · power {power} · tier {tier}",
                &[("tool", &name), ("power", &format!("{power:.1}")), ("tier", &tier)],
            ),
            TEAL,
        );
        let [good, slow] = lore::tool_lines(p.lang, t, tier);
        p.tip(good, INK);
        p.tip(slow, DIM);
        if let Some(w) = lore::too_weak_for(p.lang, t, tier) {
            p.tip(w, DIM);
        }
    }
    match &d.kind {
        ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. } => {}
        ItemKind::Blade { dmg, rate, .. } => {
            p.tip(
                p.lang.fill(
                    "{dmg} damage · {rate} swings a second",
                    &[("dmg", &format!("{:.0}", dmg * keen)), ("rate", &format!("{rate:.1}"))],
                ),
                TEAL,
            );
        }
        ItemKind::Bow { dmg, .. } => {
            p.tip(
                p.lang.fill("{dmg} damage · needs arrows", &[("dmg", &format!("{:.0}", dmg * keen))]),
                TEAL,
            );
        }
        ItemKind::Horn { dmg, .. } => {
            p.tip(
                p.lang.fill(
                    "{dmg} damage through walls · very loud",
                    &[("dmg", &format!("{:.0}", dmg * keen))],
                ),
                TEAL,
            );
        }
        ItemKind::Garb(a) => p.tip(
            p.lang.fill("Garb · {n} armour · right-click to wear", &[("n", &format!("{:.0}", a * keen))]),
            TEAL,
        ),
        ItemKind::Charm(c) => {
            p.tip("Charm · right-click to wear", TEAL);
            p.tip(charm_text(*c), GOOD);
        }
        ItemKind::Rod(power) => {
            p.tip(p.lang.fill("Fishing rod · lure {power}", &[("power", &format!("{power:.1}"))]), TEAL);
            p.tip("Hold it and click on water to cast. Click again when the float dips.", INK);
        }
        ItemKind::Clothes { cold, .. } => {
            let when = if *cold < 1.0 { "cold" } else { "hot" };
            p.tip(
                p.lang.fill("Keep it in your pack. You put it on when it is {when}", &[("when", &when)]),
                TEAL,
            );
        }
        ItemKind::Auger => p.tip("Stand on ice and hold the button. It drills right before your feet", TEAL),
        ItemKind::Use(t) => {
            p.tip("Click to use · used up", TEAL);
            match t {
                Trick::Crate => p.tip("Opens into whatever survived the water.", INK),
                Trick::Map => p.tip("Marks a far place on your map.", INK),
                Trick::Lure(_, c) => {
                    let w = if *c == 9 {
                        "under the open night sky".to_string()
                    } else {
                        p.lang.fill("in the {land}", &[("land", &(lore::climate_name(*c)))])
                    };
                    p.tip(p.lang.fill("Calls a great beast, {w}. Be ready.", &[("w", &w)]), BAD);
                }
            }
        }
        ItemKind::Throw(_) => p.tip("Thrown · click to throw where you aim", TEAL),
        ItemKind::Ammo => p.tip("Ammunition for bows and Bolt Posts", TEAL),
        ItemKind::Block(_) => p.tip("Block · click to place. Right-click for a background wall", TEAL),
        ItemKind::Place(_) => p.tip("Click to place", TEAL),
        ItemKind::Food { heal, buff, secs, .. } => {
            p.tip(p.lang.fill("Food · heals {heal}", &[("heal", &format!("{heal:.0}"))]), TEAL);
            if *buff != Buff::None {
                p.tip(
                    p.lang.fill(
                        "{buff} for {secs} s",
                        &[("buff", &(buff_text(*buff))), ("secs", &(*secs as i32))],
                    ),
                    GOOD,
                );
            }
        }
        ItemKind::Material => {}
    }
    if !d.desc.is_empty() {
        p.tip(d.desc.clone(), INK);
    }
}
pub fn buff_text(b: Buff) -> &'static str {
    match b {
        Buff::None => "",
        Buff::Might => "Might: harder blows",
        Buff::Stout => "Stout: tougher skin",
        Buff::Swift => "Swift: faster feet",
        Buff::Depth => "Depth: longer breath",
        Buff::Glow => "Glow: brighter light",
        Buff::Sight => "Sight: ore nearby glitters through the stone",
    }
}
pub fn charm_text(c: Charm) -> &'static str {
    match c {
        Charm::Leap => "Higher jumps",
        Charm::DoubleJump => "One extra jump in the air",
        Charm::Dash => "Double-tap A or D, or press Shift, to dash",
        Charm::Glide => "Hold jump to glide down",
        Charm::Quiet => "Your noise ×0.5: the Stir rises slower",
        Charm::Lamp => "A brighter light around you",
        Charm::Gills => "Breath lasts far longer under water",
        Charm::LavaWard => "Much less harm from lava",
        Charm::Magnet => "Picks things up from 9 tiles instead of 3",
        Charm::Echo => "Your Call (Q) reaches 11 tiles further",
        Charm::Vigor => "+40 health",
        Charm::Luck => "Better finds in chests and from beasts",
        Charm::Delver => "Every tool digs and chops 20% faster",
        Charm::Feather => "Falls do a third of the harm",
        Charm::Bramble => "Whatever hits you is hurt back",
        Charm::Angler => "Fish bite sooner, and rarer ones",
        Charm::Mason => "Place blocks 5 tiles further away",
        Charm::Crit => "One hit in six does double damage",
    }
}
pub fn clock(g: &Game) -> String {
    // Sunrise is six in the morning.
    let m = ((g.time * 24.0 + 6.0) % 24.0 * 60.0) as i32;
    format!("{:02}:{:02}", m / 60, m / 10 % 6 * 10)
}

/// What E would do here.
fn hint(lang: Lang, g: &Game, aim: Vec2) -> Option<String> {
    let me = g.player.body.center();
    if let Some(k) = g.kin.iter().find(|k| k.downed > 0.0 && k.body.center().distance(me) < 2.6) {
        return Some(lang.fill("Help {name} up", &[("name", &k.name)]));
    }
    // life: medicine, asks and rows come before a chat.
    if let Some(t) = super::life::hint(lang, g) {
        return Some(t).filter(|t| !t.is_empty());
    }
    if let Some(k) = g.kin.iter().find(|k| k.body.center().distance(aim) < 0.9)
        && k.body.center().distance(me) < 8.0
    {
        return Some(lang.fill("Talk to {name}", &[("name", &k.name)]));
    }
    if let Some(t) = g.clan_hint(aim) {
        return Some(t);
    }
    let (ax, ay) = (aim.x.floor() as i32, aim.y.floor() as i32);
    if crate::sim::works::turns(g.world.get(ax, ay)) && aim.distance(me) < 8.0 {
        return g.machine_hint(ax, ay).map(|t| lang.said(&t));
    }
    let (px, py) = g.player.body.tile();
    let mut near: Vec<(i32, i32)> =
        (-3..=3).flat_map(|dx| (-2..=1).map(move |dy| (px + dx, py + dy))).collect();
    near.sort_by_key(|(x, y)| (x - px).abs() + (y - py).abs());
    near.into_iter().find_map(|(x, y)| {
        let t = g.world.get(x, y);
        let verb = match t {
            tile::HEARTH => "The colony",
            tile::WORKBENCH | tile::FORGE | tile::KITCHEN | tile::LOOM => {
                return Some(lang.fill("Craft at the {thing}", &[("thing", &lang.tr(&tile_def(t).label))]));
            }
            tile::DOOR | tile::DOOR_OPEN => "Door",
            tile::BED => {
                let mine = g.ext.me.as_ref().is_some_and(|m| m.bed == Some((x, y)));
                if mine { "Give up your bed" } else { "Make this your bed" }
            }
            t if crate::sim::works::turns(t) => return None,
            t if crate::sim::works::holds(t) => return g.machine_hint(x, y).map(|t| lang.said(&t)),
            tile::CHEST => "Open",
            tile::CAGE => "Cut them free",
            tile::WAYSTONE => "Return home",
            tile::SEAL_SHRINE if g.siege.is_none() => {
                if g.is_open(g.seal_index(x, y)) {
                    "The seal is open"
                } else if g.seal_index(x, y) >= SEALS {
                    "Open the gate"
                } else {
                    "Set the key"
                }
            }
            tile::GRAVE => "Read the stone",
            tile::ECHOSTONE if g.world.meta(x, y) == 0 => "Listen",
            tile::CART if g.world.meta(x, y) == 0 => "Search the cart",
            tile::LIFT if g.world.meta(x, y) == 0 => "Mend the lift",
            tile::LIFT => "Ride the lift",
            tile::SPYGLASS => "Look out over the land",
            tile::CALLSTONE | tile::LIGHTSTONE if g.world.meta(x, y) == 0 => "Look closer",
            tile::BERRYBUSH if g.world.meta(x, y) == 0 => "Pick berries",
            tile::BARLEY if g.world.meta(x, y) >= 3 => "Harvest",
            _ => return None,
        };
        Some(verb.to_string())
    })
}

/// The kind and quality of each outlined room, over its top edge: every room while planning,
/// else the one under the pointer.
fn room_tags(p: &mut Pen, v: &HudView) {
    let rooms = &v.g.ext.rooms;
    let t = (v.aim.x.floor() as i32, v.aim.y.floor() as i32);
    let list: Vec<&crate::sim::rooms::Room> =
        if v.plan.is_some() { rooms.list.iter().collect() } else { rooms.at(t).into_iter().collect() };
    for r in list {
        let top = vec2((r.min.0 + r.max.0 + 1) as f32 * 0.5, r.min.1 as f32);
        let at = v.cam.to_screen(top, v.win) / p.s;
        if at.x < -100.0 || at.y < -40.0 || at.x > p.w + 100.0 || at.y > p.h + 40.0 {
            continue;
        }
        let c = r.kind.color();
        let stars = "*".repeat(r.stars as usize);
        let text = if stars.is_empty() {
            r.kind.label().to_string()
        } else {
            format!("{} {stars}", p.lang.tr(r.kind.label()))
        };
        p.centered(at.x, at.y - 22.0, 18.0, &text, [c[0], c[1], c[2], 240]);
    }
}

pub struct HudView<'a> {
    pub g: &'a Game,
    pub feed: &'a Feed,
    pub hints: &'a super::hints::Hints,
    pub cam: &'a Camera,
    pub win: Vec2,
    pub aim: Vec2,
    pub plan: Option<MarkKind>,
    pub words: &'a [crate::gfx::fx::Word],
    /// What people say, and the fish just landed (gfx/acts.rs).
    pub life: &'a crate::gfx::acts::Life,
    /// Frames a second and CPU milliseconds a frame, when the readout is on.
    pub fps: Option<(f32, f32)>,
    /// Playing together: the round trip in milliseconds, and whether the link is being redone.
    pub net: Option<(Option<u32>, bool)>,
}

/// Draws the HUD. Returns a hotbar slot if one was clicked.
pub fn hud(p: &mut Pen, v: &HudView) -> Option<usize> {
    let g = v.g;
    let pl = &g.player;
    let mut taken = kin_tags(p, v);
    room_tags(p, v);
    // life: what lies over the world, and what is said, clear of the tags.
    super::life::overlay(p, g, v.cam, v.win, v.life, &mut taken);
    let prompts = v.plan.is_none() && pl.dead <= 0.0;
    if prompts {
        taken.extend(super::hints::draw(p, v.hints, g, v.cam, v.win));
    }
    super::say::words(p, v.cam, v.win, v.words, &v.life.said, &taken);
    if prompts && !p.over {
        dig_ring(p, v);
    }

    // Health, breath, flow and buffs down the left rail, the same way the right column is laid out.
    let max = g.max_hp();
    let k = pl.hp / max;
    let low = k < 0.3 && (p.time * 5.0).sin() > 0.0;
    p.icon(Icon::Heart, 16.0, 17.0, 18.0, if low { [255, 150, 140, 255] } else { [232, 92, 84, 255] });
    p.bar(rect(42.0, 15.0, 200.0, 22.0), k, [222, 84, 76]);
    p.centered(142.0, 15.0, 20.0, &format!("{:.0} / {max:.0}", pl.hp.max(0.0)), [255, 244, 230, 255]);
    let mut y = 44.0;
    if pl.breath < 0.99 {
        p.icon(Icon::Wave, 16.0, y - 2.0, 18.0, [104, 186, 232, 255]);
        p.bar(rect(42.0, y, 140.0, 12.0), pl.breath, [104, 186, 232]);
        y += 22.0;
    }
    if pl.flow > 4 {
        let k = (pl.flow_t / 1.7).clamp(0.2, 1.0);
        let c = if pl.flow >= 30 { GOLD } else { TEAL };
        p.icon(Icon::Star, 16.0, y + 1.0, 18.0, with_a(c, k));
        p.text_a(42.0, y, 20.0, &p.lang.fill("Flow ×{flow}", &[("flow", &pl.flow)]), with_a(c, k));
        y += 24.0;
    }
    for (b, t) in &pl.buffs {
        let full = buff_text(*b);
        let name = full.split(':').next().unwrap_or(full);
        p.icon(Icon::Check, 16.0, y + 2.0, 18.0, with_a(GOOD, 1.0));
        let w = p.text(42.0, y, 20.0, &format!("{}  {}s", p.lang.tr(name), t.ceil()), GOOD);
        if p.hover(rect(12.0, y, w + 34.0, 22.0)) {
            p.tip(full, GOOD);
        }
        y += 22.0;
    }
    let alerts_top = y + 14.0;

    right_column(p, g);
    siege(p, v);

    // Hotbar.
    let n = HOTBAR as f32;
    let (sw, gap) = (44.0, 4.0);
    let x0 = (p.w - n * (sw + gap)) * 0.5;
    let y0 = p.h - sw - 14.0;
    let mut picked = None;
    for i in 0..HOTBAR {
        let r = rect(x0 + i as f32 * (sw + gap), y0, sw, sw);
        let it = pl.bag.0[i].map(|s| (s.id, s.n));
        if p.slot(r, it, i == pl.sel, false) {
            if let Some((id, _)) = it {
                item_tip(p, g, id);
            }
            if p.p.click {
                picked = Some(i);
            }
        }
        p.text_a(r.x + 4.0, r.y + 1.0, 20.0, &((i + 1) % 10).to_string(), [200, 184, 160, 150]);
    }
    if let Some(k) = v.plan {
        plan_bar(p, g, k, y0 - 64.0);
    } else if let Some(s) = pl.held() {
        p.centered(p.w * 0.5, y0 - 24.0, 20.0, &g.item_label(s.id), [244, 234, 214, 220]);
    }
    if let Some(h) = hint(p.lang, g, v.aim)
        && !v.hints.uses_use()
        && v.plan.is_none()
        && pl.dead <= 0.0
    {
        let w = p.width(&h, 20.0) + 50.0;
        let r = rect((p.w - w) * 0.5, y0 - 60.0, w, 30.0);
        p.band(rect(r.x - 6.0, r.y, r.w + 30.0, r.h), 190);
        p.keycap(r.x, r.y + 1.0, "E", 255);
        p.text(r.x + 34.0, r.y + 4.0, 20.0, &h, INK);
    }

    for (i, (id, n, t)) in v.feed.got.iter().rev().enumerate() {
        let a = fade(*t + 0.2, 3.7);
        let y = p.h - 90.0 - i as f32 * 26.0;
        let s = format!("+{n} {}", p.lang.tr(&item_def(*id).label));
        let w = p.width(&s, 20.0);
        p.text_a(p.w - 20.0 - w, y, 20.0, &s, [244, 234, 214, a]);
        let l = Look { color: [255, 255, 255, a], ..Default::default() };
        p.sprite(p.at.items[*id as usize], rect(p.w - 46.0 - w, y - 1.0, 22.0, 22.0), l);
    }
    alerts(p, v.feed, alerts_top);
    if let Some((a, b, c, t)) = &v.feed.banner {
        let al = fade(*t * 0.5, 2.25);
        p.centered(p.w * 0.5, p.h * 0.24, 40.0, &p.lang.said(a), [c[0], c[1], c[2], al]);
        p.centered(p.w * 0.5, p.h * 0.24 + 46.0, 20.0, &p.lang.said(b), [244, 234, 214, al]);
    }
    // life: nothing is written over the farewell of the last of them.
    let farewell = v.g.ext.me.is_none() && pl.dead > crate::sim::anew::LULL - 8.0;
    if pl.dead > 0.0 && !farewell {
        let (title, body) = if v.g.ext.me.is_none() {
            ("Nobody is left", "The fire still burns. Someone on the road will see it.")
        } else if v.g.kin.iter().any(|k| k.downed <= 0.0) {
            // See `pass_on_fall`: whoever fell lies where they fell until somebody helps them up.
            ("Everything goes dark...", "Another Kin takes up the Lantern. Go and help the one who fell.")
        } else {
            ("Everything goes dark...", "You will wake at home. What you dropped waits where you fell.")
        };
        p.centered(p.w * 0.5, p.h * 0.40, 40.0, title, [232, 130, 120, 255]);
        p.centered(p.w * 0.5, p.h * 0.40 + 48.0, 20.0, body, [244, 234, 214, 255]);
    }
    let mut y = p.h - 30.0;
    if let Some((f, ms)) = v.fps {
        p.text(
            16.0,
            y,
            20.0,
            &p.lang.fill("{f} fps   {ms} ms", &[("f", &format!("{f:.0}")), ("ms", &format!("{ms:.1}"))]),
            DIM,
        );
        y -= 22.0;
    }
    if let Some((ping, again)) = v.net {
        if again {
            let (x, t) = (p.w * 0.5, "Reconnecting...");
            let w = p.width(t, 20.0) + 24.0;
            p.fill(rect(x - w * 0.5, 56.0, w, 26.0), [20, 14, 10, 200]);
            p.centered(x, 58.0, 20.0, t, [255, 214, 130, 255]);
        } else if let Some(ms) = ping {
            let c = match ms {
                0..=99 => DIM,
                100..=219 => [230, 190, 110],
                _ => [226, 106, 88],
            };
            p.text(16.0, y, 20.0, &p.lang.fill("Ping {ms} ms", &[("ms", &ms)]), c);
        }
    }
    picked
}

/// One row of the right column: an icon on the rail at the screen edge and words to its left.
fn rail(p: &mut Pen, y: f32, icon: Icon, text: &str, ic: [u8; 4], tc: Rgb) -> Rect {
    let r = p.w - 16.0;
    let w = p.width(text, 20.0);
    shade(p, y, w + 28.0, 24.0);
    p.icon(icon, r - 18.0, y + 2.0, 18.0, ic);
    p.text(r - 28.0 - w, y, 20.0, text, tc);
    rect(r - 30.0 - w, y - 2.0, w + 30.0, 24.0)
}

/// A soft shadow behind a row of the right column, so it reads over a bright sky.
fn shade(p: &mut Pen, y: f32, w: f32, h: f32) {
    let x = p.w - 16.0 - w - 40.0;
    p.band_left(rect(x, y - 2.0, p.w - x, h), 178);
}

/// Under the day, and only while it matters: how the cold or the heat has got to you.
fn weather_sign(p: &mut Pen, g: &Game, y: f32) -> f32 {
    let Some((felt, hot)) = g.ext.me.as_ref().and_then(|m| g.ext.life.own(m.id)).map(Own::felt) else {
        return 0.0;
    };
    let (word, c) = match (felt, hot) {
        (Felt::Fine, _) => return 0.0,
        (Felt::Mild, false) => ("Chilly", [184, 212, 240]),
        (Felt::Strong, false) => ("Cold", [140, 192, 252]),
        (Felt::Severe, false) => ("Freezing", [120, 168, 255]),
        (Felt::Mild, true) => ("Warm", [246, 220, 164]),
        (Felt::Strong, true) => ("Hot", [255, 186, 100]),
        (Felt::Severe, true) => ("Sweltering", [255, 140, 90]),
    };
    // It beats slowly once it slows you down.
    let k = if felt >= Felt::Strong { 0.8 + 0.2 * (p.time * 3.0).sin() } else { 0.9 };
    let row = rail(p, y, if hot { Icon::Heat } else { Icon::Flake }, word, with_a(c, k), INK);
    if p.hover(row) {
        p.tip(word, c);
        if felt >= Felt::Strong {
            p.tip("You work slower and wounds heal slowly.", INK);
        }
        p.tip(
            if hot { "Shade, water or a straw hat helps." } else { "A fire, a room or a warm coat helps." },
            INK,
        );
    }
    26.0
}

/// The mark of a season.
pub fn season_icon(s: Season) -> Icon {
    match s {
        Season::Spring => Icon::Bud,
        Season::Summer => Icon::Sun,
        Season::Autumn => Icon::Leaf,
        Season::Winter => Icon::Flake,
    }
}
/// What comes after this season, and how soon.
pub fn next_season(lang: Lang, now: &Now) -> String {
    let next = Season::ALL[(now.season as usize + 1) % 4];
    match now.until(next) {
        1 => lang.fill("{next} begins tomorrow.", &[("next", &lang.season(&next.def().name))]),
        n => lang.fill("{next} begins in {n} days.", &[("next", &lang.season(&next.def().name)), ("n", &n)]),
    }
}
/// Under the day: the season, and how warm the air is where you stand. Down below there is no weather.
fn season_row(p: &mut Pen, g: &Game, y: f32) -> f32 {
    if g.ext.year.still {
        return 0.0;
    }
    let (now, (x, ty)) = (&g.world.now, g.player.body.tile());
    let (def, open) = (now.season.def(), ty < g.world.surface_at(x) + 12);
    let air = table().air_name(g.world.air_at(x, ty));
    let text = if open {
        format!("{}, {}", p.lang.season(&now.title()), p.lang.tr(air))
    } else {
        p.lang.season(&now.title())
    };
    let row = rail(p, y, season_icon(now.season), &text, with_a(def.color, 1.0), INK);
    if p.hover(row) {
        p.tip(
            p.lang.fill(
                "{season}, day {day} of {days}",
                &[("season", &p.lang.season(&now.title())), ("day", &now.day), ("days", &table().days)],
            ),
            def.color,
        );
        if open {
            p.tip(p.lang.fill("The air here is {air}.", &[("air", &air)]), INK);
        }
        p.tip(next_season(p.lang, now), INK);
        p.tip(def.good.clone(), GOOD);
        p.tip(def.risk.clone(), WARN);
    }
    26.0
}

/// The right column: time, depth, the Stir, what is coming, and the one thing to do next.
fn right_column(p: &mut Pen, g: &Game) {
    let r = p.w - 16.0;
    let mut y = 14.0;
    let night = g.is_night();
    let (icon, c) = if night { (Icon::Moon, [160, 178, 248]) } else { (Icon::Sun, GOLD) };
    let t = p.lang.fill("Day {day}  {time}", &[("day", &g.day), ("time", &clock(g))]);
    shade(p, y + 22.0, p.width(&t, 20.0) + 28.0, 10.0);
    let row = rail(p, y, icon, &t, with_a(c, 1.0), INK);
    // Where the day is: a thin track with the night shaded and a mark for now.
    let (w, x) = (row.w - 30.0, r - row.w + 2.0);
    let dusk = g.night_start();
    p.fill(rect(x, y + 22.0, w * dusk, 3.0), [255, 208, 120, 90]);
    p.fill(rect(x + w * dusk, y + 22.0, w * (1.0 - dusk), 3.0), [130, 150, 230, 90]);
    p.solid(rect(x + w * g.time.clamp(0.0, 1.0) - 1.0, y + 19.0, 3.0, 9.0), c);
    if p.hover(row) {
        p.tip(p.lang.fill("Day {day} · {time}", &[("day", &g.day), ("time", &clock(g))]), c);
        p.tip(
            if night {
                "Night: beasts roam and the Kin sleep."
            } else {
                "Day. Night falls where the track turns blue."
            },
            INK,
        );
    }
    y += 34.0;
    y += season_row(p, g, y);
    y += weather_sign(p, g, y);

    let depth = g.world.depth_m(g.player.body.pos.y);
    let (px, py) = g.player.body.tile();
    let under = py >= g.world.surface_at(px) + 4;
    if under {
        let row = rail(
            p,
            y,
            Icon::Down,
            &p.lang.fill("{depth} fm", &[("depth", &depth)]),
            [176, 190, 214, 255],
            INK,
        );
        if p.hover(row) {
            p.tip(g.world.region_name(px, py).0, GOLD);
            p.tip(p.lang.fill("{depth} fathoms below the grass", &[("depth", &depth)]), INK);
        }
        y += 26.0;
    }
    // The Stir only matters once something has stirred it.
    if g.stir > 2.0 || under {
        let k = g.stir / 100.0;
        let hot = k > 0.7 && (p.time * 6.0).sin() > 0.0;
        let c =
            if hot { [255, 120, 110] } else { crate::gfx::canvas::mix([110, 150, 190], [226, 92, 90], k) };
        shade(p, y, 138.0, 24.0);
        p.icon(Icon::Eye, r - 18.0, y + 2.0, 18.0, with_a(c, 1.0));
        let bar = rect(r - 28.0 - 110.0, y + 6.0, 110.0, 10.0);
        p.bar(bar, k, c);
        if p.hover(rect(bar.x, y - 2.0, 140.0, 24.0)) {
            p.tip("The Stir", GOLD);
            p.tip("How closely the deep is listening. Noise below ground raises it, quiet lowers it. When it is high, things come.", INK);
        }
        y += 26.0;
    }

    // What is coming: only when it is close enough to plan for.
    let [(rd, rs), (td, _)] = g.forecast();
    if let Some(t) = &g.tide {
        let pulse = (p.time * 4.0).sin() * 0.3 + 0.7;
        rail(
            p,
            y,
            Icon::Moon,
            &p.lang.fill("Hush Tide  {left}s", &[("left", &format!("{:.0}", t.left.max(0.0)))]),
            with_a([214, 170, 255], pulse),
            [226, 200, 255],
        );
        y += 26.0;
    } else if td <= 1 {
        let when = if td == 0 { "tonight" } else { "tomorrow" };
        let row = rail(
            p,
            y,
            Icon::Moon,
            &p.lang.fill("Tide {when}", &[("when", &when)]),
            [200, 170, 255, 255],
            [214, 196, 240],
        );
        if p.hover(row) {
            p.tip("A Hush Tide", [214, 170, 255]);
            p.tip("The Hush comes for the first campfire and anyone in the dark. Stay home with light, walls and company, and hold until dawnlight.", INK);
        }
        y += 26.0;
    }
    if g.ext.raid.is_none() && rd <= 1 {
        let when = match rd {
            0 if rs < 40.0 => "now".to_string(),
            0 => p.lang.fill("in {n} min", &[("n", &((rs / 60.0).ceil()))]),
            _ => "tomorrow".to_string(),
        };
        let c = if rd == 0 { [255, 120, 100] } else { [236, 170, 150] };
        let row = rail(
            p,
            y,
            Icon::Warn,
            &p.lang.fill("Raid {when}", &[("when", &when)]),
            with_a(c, 1.0),
            [250, 200, 186],
        );
        if p.hover(row) {
            p.tip("Dimmers", c);
            p.tip("Thieves who hate light. They rob the Stores and run. Kill one to get its loot back. The first campfire burns them.", INK);
        }
        y += 26.0;
    }
    if g.siege.is_none() {
        objective(p, g, y + 8.0);
    }
}

/// Renown: a bar to the next level, then the next three goals. Hovering a goal shows how.
fn objective(p: &mut Pen, g: &Game, y: f32) {
    let r = p.w - 16.0;
    let rn = &g.ext.renown;
    let (from, to) = renown_span(g);
    let head = p.lang.fill("Renown {level}", &[("level", &rn.level)]);
    let row = rail(p, y, Icon::Star, &head, with_a(GOLD, 1.0), GOLD);
    let bar = rect(row.x - 92.0, y + 8.0, 84.0, 7.0);
    shade(p, y, r - bar.x - 16.0, 24.0);
    p.fill(bar, [21, 16, 13, 200]);
    let k = if to > from { rn.points.saturating_sub(from) as f32 / (to - from) as f32 } else { 1.0 };
    p.solid(rect(bar.x, bar.y, bar.w * k.clamp(0.0, 1.0), bar.h), GOLD);
    if p.hover(rect(bar.x, y - 2.0, r - bar.x, 24.0)) {
        p.tip(
            p.lang.fill(
                "Renown {level} · {points}/{next}",
                &[("level", &rn.level), ("points", &rn.points), ("next", &to)],
            ),
            GOLD,
        );
        p.tip("Each level brings someone new, if a bed in a room is free, and a perk to choose. Levels never run out.", INK);
    }
    let mut y = y + 26.0;
    if !rn.offer.is_empty() && g.may_choose_perk() {
        let pulse = 0.75 + (p.time * 3.0).sin() * 0.25;
        rail(p, y, Icon::Star, "Choose a perk  (T)", with_a(GOLD, pulse), GOLD);
        y += 24.0;
    }
    if rn.coming > 0 && g.kin.len() < g.kin_cap() && g.free_bed().is_none() {
        let row = rail(p, y, Icon::Warn, "Someone needs a bed", with_a([255, 190, 120], 1.0), INK);
        if p.hover(row) {
            p.tip("A newcomer is waiting. Put a bed in a room with walls, a roof, a door and a light.", INK);
        }
        y += 24.0;
    }
    for (i, q) in g.current_goals().into_iter().enumerate() {
        let (ic, tc) = if i == 0 { (with_a(GOLD, 1.0), INK) } else { (with_a(DIM, 1.0), DIM) };
        let text = format!("{}  +{}", p.lang.said(&q.text), q.points);
        let row = rail(p, y, Icon::Flag, &text, ic, tc);
        let mut bottom = y + 22.0;
        if i == 0
            && let Some((label, k)) = goal_progress(p.lang, g, &q.test)
        {
            let col = if k >= 1.0 { GOOD } else { DIM };
            let w = p.width(&label, 20.0);
            shade(p, y + 22.0, w + 92.0, 22.0);
            p.text(r - 28.0 - w, y + 22.0, 20.0, &label, col);
            let bar = rect(r - 28.0 - w - 64.0, y + 30.0, 56.0, 6.0);
            p.fill(bar, [21, 16, 13, 200]);
            p.solid(rect(bar.x, bar.y, bar.w * k.clamp(0.0, 1.0), bar.h), if k >= 1.0 { GOOD } else { GOLD });
            bottom += 22.0;
        }
        let left = row.x.min(r - 200.0);
        if p.hover(rect(left, y - 2.0, r - left + 8.0, bottom - y + 2.0)) {
            p.tip(p.lang.said(&q.text), GOLD);
            p.tip(p.lang.said(&q.hint), INK);
        }
        y = bottom + 2.0;
    }
}

/// Renown at the start of this level and at the next.
pub fn renown_span(g: &Game) -> (u32, u32) {
    (crate::sim::renown::level_at(g.ext.renown.level), g.next_level_at())
}

/// How far along a goal is, as a short label and a fraction, when that can be counted.
pub fn goal_progress(lang: Lang, g: &Game, t: &Test) -> Option<(String, f32)> {
    let s = &g.stats;
    let count =
        |have: u32, need: u32| Some((format!("{}/{need}", have.min(need)), have as f32 / need.max(1) as f32));
    match t {
        Test::Have(..)
        | Test::Fine(..)
        | Test::Far(_)
        | Test::FarHome(_)
        | Test::Treks(_)
        | Test::Places(_) => {
            let (have, want) = g.goal_count(t);
            count(have, want)
        }
        Test::Felled(n) => count(g.ext.felled, *n),
        Test::Slain(n) => count(s.slain, *n),
        Test::Homes(n) => count(g.homes() as u32, *n as u32),
        Test::Rooms(n) => count(g.ext.rooms.list.len() as u32, *n as u32),
        Test::Kin(n) => count(g.kin.len() as u32 + 1, *n as u32),
        Test::Made(n) => count(s.crafted.len() as u32, *n as u32),
        Test::Food(d) => count(g.food_days() as u32, *d),
        Test::Calls(n) => count(s.calls, *n),
        Test::Marks(n) => count(s.marks, *n),
        Test::Orders(n) => count(g.ext.orders, *n),
        Test::Rescued(n) => count(s.rescued, *n),
        Test::Tides(n) => count(s.tides, *n),
        Test::Raids(n) => count(g.ext.raids, *n),
        Test::Fished(n) => count(g.ext.nature.fished, *n),
        Test::Giants(n) => count(g.ext.nature.giants, *n),
        Test::Charms(n) => count(g.player.charms.iter().flatten().count() as u32, *n as u32),
        Test::Holds(n) => count(g.ext.clans.met.len() as u32, *n as u32),
        Test::Depth(m) => {
            let d = s.max_depth.max(0);
            Some((lang.fill("{n}/{m} fm", &[("n", &d.min(*m)), ("m", &m)]), d as f32 / (*m).max(1) as f32))
        }
        Test::Placed(name) => {
            let t = find_tile(name);
            let id = (0..db().items.len() as ItemId).find(|i| item_def(*i).tile == Some(t))?;
            g.player
                .bag
                .count(id)
                .gt(&0)
                .then(|| ("In your pack".to_string(), 1.0))
                .or_else(|| recipe_progress(lang, g, id))
        }
        Test::Crafted(name) => recipe_progress(lang, g, find_item(name)),
        _ => None,
    }
}

/// The first thing still missing for an item's recipe, or where to make it once all is there.
fn recipe_progress(lang: Lang, g: &Game, id: ItemId) -> Option<(String, f32)> {
    let r = &db().recipes[g.recipe_for(id)?];
    let (mut got, mut need) = (0, 0);
    let mut short = None;
    for (i, n) in &r.needs {
        let have = g.have(*i);
        got += have.min(*n);
        need += n;
        if have < *n && short.is_none() {
            short = Some(format!("{} {}/{n}", lang.tr(&item_def(*i).label), have));
        }
    }
    let k = got as f32 / need.max(1) as f32;
    match (short, r.at.tile()) {
        (Some(s), _) => Some((s, k)),
        (None, Some(t)) if !g.station_ok(r.at) => {
            Some((lang.fill("At a {thing}", &[("thing", &lang.tr(&tile_def(t).label))]), 0.99))
        }
        (None, _) => Some(("Ready to craft".to_string(), 1.0)),
    }
}

/// When the next raid and the next Hush Tide come, in words, with a line of advice each.
pub fn forecast(lang: Lang, g: &Game) -> Vec<(String, Rgb, &'static str)> {
    let [(rd, rs), (td, ts)] = g.forecast();
    let mut v = vec![];
    if g.ext.raid.is_none() && rd < 30 {
        let when = match rd {
            0 if rs < 40.0 => "any moment now".to_string(),
            0 => lang.fill("this afternoon, in {n} min", &[("n", &((rs / 60.0).ceil()))]),
            1 => "tomorrow afternoon".to_string(),
            n => lang.fill("in {n} days", &[("n", &n)]),
        };
        let c = if rd == 0 { [255, 150, 120] } else { [226, 180, 160] };
        v.push((
            lang.fill("Dimmers: {when}", &[("when", &when)]),
            c,
            "Thieves who hate light. They rob the Stores and run. Kill one to get its loot back. The first campfire burns them.",
        ));
    }
    if g.tide.is_none() && td < 30 {
        let when = match td {
            0 if ts < 40.0 => "rising now".to_string(),
            0 => "tonight".to_string(),
            1 => "tomorrow night".to_string(),
            n => lang.fill("in {n} nights", &[("n", &n)]),
        };
        let c = if td == 0 { [214, 170, 255] } else { [190, 170, 220] };
        v.push((
            lang.fill("Hush Tide: {when}", &[("when", &when)]),
            c,
            "The Hush comes for the first campfire and anyone in the dark. Stay home with light, walls and company, and hold until dawnlight.",
        ));
    }
    v
}

/// The raid in progress, as one line: thieves left and time until they flee.
fn raid(p: &mut Pen, g: &Game, y: f32) -> f32 {
    let Some(r) = &g.ext.raid else { return y };
    let left = g.mobs.iter().filter(|m| m.raider && m.def().ai == Ai::Raider && m.hp > 0.0).count();
    let loot: u32 = g.ext.loot.iter().map(|l| l.2).sum();
    let red = AlertKind::Danger.color();
    let title = if r.left > 0.0 { "Dimmer raid" } else { "They flee" };
    let count = format!("{left}/{}", r.total);
    let time = if r.left > 0.0 {
        let s = r.left.ceil() as i32;
        format!("{}:{:02}", s / 60, s % 60)
    } else {
        String::new()
    };
    let (tw, cw, mw) = (p.width(title, 20.0), p.width(&count, 20.0), p.width(&time, 20.0));
    let w = 18.0 + 8.0 + tw + 22.0 + 18.0 + 6.0 + cw + if time.is_empty() { 0.0 } else { 22.0 + mw } + 32.0;
    let b = rect((p.w - w) * 0.5, y, w, 32.0);
    let pulse = (p.time * 4.0).sin() * 0.3 + 0.7;
    p.fill(b, [32, 12, 18, 215]);
    p.fill(rect(b.x, b.y, b.w, 2.0), with_a(red, pulse));
    p.fill(rect(b.x, b.y + b.h - 2.0, b.w, 2.0), with_a(red, pulse));
    let mut x = b.x + 16.0;
    p.icon(Icon::Warn, x, y + 7.0, 18.0, with_a(red, 1.0));
    x += 26.0;
    x += p.text(x, y + 5.0, 20.0, title, red) + 22.0;
    p.icon(Icon::Person, x, y + 7.0, 18.0, with_a(INK, 0.9));
    x += 24.0;
    x += p.text(x, y + 5.0, 20.0, &count, INK) + 22.0;
    if !time.is_empty() {
        p.text(x, y + 5.0, 20.0, &time, GOLD);
    }
    let mut bottom = b.y + b.h + 6.0;
    let sub = if r.captain {
        Some("Madam Snuff leads them".to_string())
    } else if loot > 0 {
        Some(p.lang.fill("{loot} of your things stolen", &[("loot", &loot)]))
    } else {
        None
    };
    if let Some(t) = sub {
        p.centered(p.w * 0.5, bottom, 20.0, &t, with_a([255, 208, 120], 1.0));
        bottom += 24.0;
    }
    if p.hover(b) {
        p.tip("Dimmer raid", red);
        p.tip("Thieves who hate light. They rob the Stores and run. The first campfire burns them. Kill a thief to get its loot back.", INK);
    }
    bottom + 4.0
}

/// A ring on the tile being dug, how long it takes, and what is needed if it cannot be broken.
fn dig_ring(p: &mut Pen, v: &HudView) {
    let g = v.g;
    // Tools and bare hands dig. Ice breaks under anything at all.
    let held = g.player.held().map(|s| s.id);
    let drill = held.is_some_and(|id| item_def(id).kind == ItemKind::Auger);
    let spot = if drill { g.bore_at(v.aim).map(|b| b.0) } else { g.dig_target(v.aim) };
    let Some((x, y)) = spot else { return };
    let t = g.world.get(x, y);
    let tool = match held.map(|id| g.keen_tool(id)) {
        Some(None) if !is_ice(t) => return,
        tool => tool.flatten(),
    };
    let d = tile_def(t);
    if d.hard <= 0.0 {
        return;
    }
    let c = v.cam.to_screen(vec2(x as f32 + 0.5, y as f32 + 0.5), v.win) / p.s;
    let size = v.cam.zoom * PX / p.s;
    let (power, ok) = g.blow(t, tool);
    let hard = g.world.hard(x, y, t);
    let done = g.world.damage.get(&(x, y)).copied().unwrap_or(0.0) / hard;
    let rad = size * 0.5 + 5.0;
    if ok && done > 0.0 {
        let n = 20;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let q = c + vec2(a.cos(), a.sin()) * rad;
            let on = (i as f32) < done * n as f32;
            let col = if on { [255, 208, 120, 255] } else { [21, 16, 13, 150] };
            p.fill(rect(q.x - 2.0, q.y - 2.0, 4.0, 4.0), col);
        }
    }
    let (txt, col) = if ok {
        // Only what the block is and how long it takes. Which tool suits it is for the
        // player to find out.
        let secs = if drill { DRILL } else { hard / (power * g.dig_speed()).max(0.01) };
        (format!("{} · {secs:.1}s", p.lang.tr(&d.label)), [244, 234, 214])
    } else {
        (p.lang.fill("{thing} · too hard", &[("thing", &p.lang.tr(&d.label))]), BAD)
    };
    let w = p.width(&txt, 20.0);
    let ty = c.y + rad + 4.0;
    p.fill(rect(c.x - w * 0.5 - 6.0, ty, w + 12.0, 22.0), [24, 18, 14, 180]);
    p.centered(c.x, ty, 20.0, &txt, [col[0], col[1], col[2], 235]);
}

fn siege(p: &mut Pen, v: &HudView) {
    let g = v.g;
    let mut y = raid(p, g, 16.0);
    if let Some(s) = &g.siege {
        let w = 420.0;
        let x = (p.w - w) * 0.5;
        p.centered(p.w * 0.5, y - 4.0, 20.0, "Hold the shrine", [255, 226, 170, 255]);
        let k = s.progress / (s.need as f32 * crate::sim::siege::STROKE);
        p.bar(rect(x, y + 20.0, w, 18.0), k, if s.muffled { [130, 130, 150] } else { [255, 200, 120] });
        for i in 1..s.need {
            p.solid(rect(x + w * i as f32 / s.need as f32 - 1.0, y + 20.0, 2.0, 18.0), [21, 16, 13]);
        }
        y += 42.0;
        if s.muffled {
            p.centered(p.w * 0.5, y, 20.0, "The Hush is on the shrine!", [255, 130, 120, 255]);
            y += 22.0;
        }
    }
    for m in g.mobs.iter().filter(|m| m.def().boss) {
        let w = 360.0;
        p.bar(rect((p.w - w) * 0.5, y, w, 14.0), m.hp / g.mob_max(m), [206, 70, 90]);
        p.centered(p.w * 0.5, y + 14.0, 20.0, &g.mob_label(m), [244, 200, 190, 255]);
        y += 38.0;
    }
    if g.mobs.iter().any(|m| m.def().ai == Ai::Listener) {
        p.centered(p.w * 0.5, y, 20.0, "The Listener is near. Stand still.", [214, 190, 240, 255]);
    }
}

/// Overshoots a little and settles: things arrive with a small bounce.
pub fn ease_back(k: f32) -> f32 {
    let (c1, k) = (1.70158, k.clamp(0.0, 1.0) - 1.0);
    1.0 + (c1 + 1.0) * k * k * k + c1 * k * k
}
pub fn with_a(c: Rgb, a: f32) -> [u8; 4] {
    [c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8]
}

/// Notices down the left side: an icon badge in the colour of their kind and a few words.
fn alerts(p: &mut Pen, f: &Feed, top: f32) {
    for a in f.alerts.iter().take(SHOWN) {
        let c = a.kind.color();
        let k_in = (a.t / 0.35).min(1.0);
        let k_out = ((a.life() - a.t) / 0.4).clamp(0.0, 1.0);
        let al = (a.t / 0.18).min(1.0) * k_out;
        let x = 16.0 - (1.0 - ease_back(k_in)) * 44.0 - (1.0 - k_out) * 36.0;
        let (y, h) = (top + a.y, a.height());
        let (whole, sub) = a.words(p.lang);
        let title = p.clip(&whole, 340.0);
        let count = if a.n > 1 { format!("×{}", a.n) } else { String::new() };
        let tw = p.width(&title, 20.0).max(p.width(&sub, 20.0)) + p.width(&count, 20.0);
        p.band(rect(x + 30.0, y, tw + 44.0, h), (al * 200.0) as u8);
        // The badge: a dark tile in the kind's colour. Danger breathes while it is up.
        let b = rect(x, y + (h - 30.0) * 0.5, 30.0, 30.0);
        if a.kind == AlertKind::Danger {
            let pulse = (p.time * 5.0).sin() * 0.5 + 0.5;
            p.fill(rect(b.x - 3.0, b.y - 3.0, 36.0, 36.0), with_a(c, al * 0.35 * pulse));
        }
        let dark = c.map(|v| (f32::from(v) * 0.28) as u8);
        p.fill(b, with_a(dark, al * 0.95));
        p.border(b, 2.0, with_a(c, al));
        p.icon(a.icon, b.x + 6.0, b.y + 6.0, 18.0, with_a(c.map(|v| v.saturating_add(30)), al));
        let ty = if a.sub.is_empty() { y + 4.0 } else { y + 3.0 };
        let w = p.text_a(x + 42.0, ty, 20.0, &title, with_a(c, al));
        if !count.is_empty() {
            p.text_a(x + 48.0 + w, ty, 20.0, &count, with_a(INK, al));
        }
        if !a.sub.is_empty() {
            p.text_a(x + 42.0, y + 22.0, 20.0, &sub, with_a(INK, al * 0.9));
        }
        if (!a.full || title != whole) && p.hover(rect(x, y, tw + 74.0, h)) {
            p.tip(whole, c);
            p.tip(p.lang.said(&a.body), INK);
        }
    }
}

/// Names and thoughts over Kin near the pointer, and markers for anyone in trouble.
fn kin_tags(p: &mut Pen, v: &HudView) -> Vec<Rect> {
    // Tags already placed, so neighbours stack instead of overlapping.
    let mut taken: Vec<Rect> = vec![];
    let asks = v.g.asking_me().map(|a| a.by);
    for k in &v.g.kin {
        let at = v.cam.to_screen(k.body.pos, v.win) / p.s;
        let on = at.x > 20.0 && at.x < p.w - 20.0 && at.y > 20.0 && at.y < p.h - 20.0;
        if k.downed > 0.0 {
            let c = at.clamp(Vec2::new(70.0, 110.0), Vec2::new(p.w - 70.0, p.h - 110.0));
            let y = if on { c.y - 66.0 } else { c.y };
            p.centered(
                c.x,
                y,
                20.0,
                &p.lang.fill(
                    "{name} is down! {downed}s",
                    &[("name", &k.name), ("downed", &format!("{:.0}", k.downed))],
                ),
                [255, 120, 110, 255],
            );
            continue;
        }
        if !on {
            continue;
        }
        // Another player: their name over their head, always, in their colour.
        if let Some(s) = v.g.seat(k.id) {
            let w = p.as_is(|p| p.width(&s.name, 20.0)) + 14.0;
            let r = rect(at.x - w * 0.5, at.y - 68.0, w, 22.0);
            taken.push(r);
            p.fill(r, [20, 14, 10, 170]);
            p.fill(rect(r.x, r.y + r.h - 2.0, r.w, 2.0), [s.color[0], s.color[1], s.color[2], 220]);
            let c = [s.color[0], s.color[1], s.color[2], 255];
            p.as_is(|p| p.centered(at.x, r.y, 20.0, &s.name, c));
            continue;
        }
        let near = v.aim.distance(k.body.center()) < 1.6;
        // life: whoever speaks or asks has a plate there already.
        if v.life.speaks(k.id) || asks == Some(k.id) {
            continue;
        }
        let (what, tag) = v.g.doing(k);
        let what = p.lang.said(&what);
        if near {
            p.centered(at.x, at.y - 106.0, 20.0, &k.name, [255, 208, 120, 255]);
            p.centered(at.x, at.y - 86.0, 20.0, &what, [166, 224, 140, 255]);
            p.centered(at.x, at.y - 66.0, 20.0, &p.lang.said(&k.thought), [244, 234, 214, 255]);
        } else {
            // A small tag says what everyone is up to, without crowding the view.
            let (t, _) = tag_style(tag);
            let w = p.width(t, 20.0) + 12.0;
            let mut r = rect(at.x - w * 0.5, at.y - 64.0, w, 20.0);
            for _ in 0..4 {
                let hit = |o: &Rect| {
                    r.x < o.x + o.w + 2.0 && o.x < r.x + r.w + 2.0 && r.y < o.y + o.h && o.y < r.y + r.h
                };
                if !taken.iter().any(hit) {
                    break;
                }
                r.y -= 22.0;
            }
            taken.push(r);
            tag_pill(p, r.x, r.y, tag, 200);
            if matches!(k.task, Task::Chat(_)) && (v.g.tick / 40 + u64::from(k.id)).is_multiple_of(3) {
                p.centered(r.x + w + 8.0, r.y - 2.0, 20.0, "♪", [255, 226, 170, 220]);
            }
        }
    }
    taken
}

fn plan_bar(p: &mut Pen, g: &Game, k: MarkKind, y: f32) {
    let held = g.player.held().filter(|s| item_def(s.id).tile.is_some());
    let build = match held {
        Some(s) => p.lang.fill("2 Build {thing}", &[("thing", &p.lang.tr(&item_def(s.id).label))]),
        None => "2 Build (hold a block)".into(),
    };
    let names =
        [(MarkKind::Dig, "1 Dig".to_string()), (MarkKind::Build, build), (MarkKind::Clear, "3 Clear".into())];
    let w: f32 = names.iter().map(|(_, n)| p.width(n, 20.0) + 34.0).sum();
    let mut x = (p.w - w) * 0.5;
    p.centered(
        p.w * 0.5,
        y - 26.0,
        20.0,
        "Planning: drag to mark work for the Kin. B or Esc to finish.",
        [255, 208, 120, 255],
    );
    for (m, n) in names {
        let bw = p.width(&n, 20.0) + 24.0;
        let on = m == k;
        let r = rect(x, y, bw, 30.0);
        p.solid(r, if on { super::theme::ROW_SEL } else { super::theme::ROW });
        p.border(r, 2.0, with_a(if on { GOLD } else { super::theme::LINE }, 1.0));
        p.text(x + 12.0, y + 3.0, 20.0, &n, if on { INK } else { DIM });
        x += bw + 10.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alerts_are_sorted_by_kind() {
        let k = AlertKind::of;
        assert_eq!(k("Dimmers!", "3 raiders from the east.", [255, 130, 100]), AlertKind::Danger);
        assert_eq!(
            k("Bo Wick is down!", "Fell. Reach them and press E.", [255, 110, 100]),
            AlertKind::Danger
        );
        assert_eq!(k("Goal reached", "Fell a tree", [170, 230, 150]), AlertKind::Discovery);
        assert_eq!(k("The Weeping Stair", "Discovered", [255, 150, 110]), AlertKind::Discovery);
        assert_eq!(k("Bo Wick", "woke up happy, for no reason at all.", [200, 230, 160]), AlertKind::Colony);
        assert_eq!(
            k("Morning fog", "The hill is only a rumour until noon.", [200, 206, 214]),
            AlertKind::Info
        );
    }

    #[test]
    fn alerts_are_short_and_merge() {
        let mut f = Feed::default();
        f.toast("Goal reached".into(), "Fell a tree".into(), [170, 230, 150]);
        assert_eq!(f.alerts[0].title, "Fell a tree");
        assert_eq!(f.alerts[0].icon, Icon::Check);
        f.toast("Dimmers!".into(), "3 raiders from the east. They want the Stores.".into(), [255, 130, 100]);
        assert_eq!(f.alerts[1].sub, "3 raiders from the east");
        assert!(!f.alerts[1].full, "the rest of the body is kept for hovering");
        for _ in 0..3 {
            f.toast("Morning fog".into(), "The hill is only a rumour until noon.".into(), [200, 206, 214]);
        }
        assert_eq!(f.alerts.len(), 3);
        assert_eq!(f.alerts[2].n, 3);
        assert_eq!(f.log.len(), 5, "every notice is logged in full");
        // Everything fades in the end, danger last.
        for _ in 0..(6.0 / 0.1) as usize {
            f.tick(0.1);
        }
        assert_eq!(f.alerts.len(), 1);
        assert_eq!(f.alerts[0].kind, AlertKind::Danger);
    }

    #[test]
    fn danger_waits_ahead_of_calmer_news() {
        let mut f = Feed::default();
        for i in 0..6 {
            f.toast(format!("News {i}"), "Nothing much.".into(), [200, 206, 214]);
        }
        f.toast("Dimmers!".into(), "Get home.".into(), [255, 130, 100]);
        assert_eq!(f.alerts[SHOWN].kind, AlertKind::Danger);
    }
}
