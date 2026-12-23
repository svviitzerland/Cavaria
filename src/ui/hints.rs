//! Learning by playing: a key and a few words appear beside the thing they are about, at the
//! moment they matter, and go away once done. What is learned is kept with the world and never
//! shown again. The prompts themselves live in assets/data/hints.ron.
use super::hud::{AlertKind, ease_back, with_a};
use super::pen::{GOLD, GOOD, INK, Icon, Pen, Rect, rect};
use crate::gfx::camera::Camera;
use crate::sim::db::{
    Ai, ItemId, ItemKind, Station, TileId, Tool, db, find_item, find_tile, item_def, tile, tile_def,
};
use crate::sim::feel::{BITES, SHOWS};
use crate::sim::game::Game;
use crate::sim::inv::HOTBAR;
use crate::sim::kin::{Role, Task};
use glam::{Vec2, vec2};
use serde::Deserialize;
use std::sync::OnceLock;

/// An action, drawn as the key or mouse button bound to it in src/client.rs.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Key {
    Move,
    Jump,
    Use,
    Pack,
    Kin,
    Plan,
    Call,
    /// The hotbar number holding the prompt's item.
    Slot,
    Main,
    Alt,
    Lantern,
    Talk,
}

/// Where a prompt points.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub enum Anchor {
    Player,
    Tree,
    Kin,
    Drop,
    Hearth,
    Tile(String),
}

/// A fact about the game, read from a [`Ctx`].
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub enum Cond {
    /// Played at least this many seconds in this world.
    Secs(f32),
    Learned(String),
    Not(Box<Cond>),
    Any(Vec<Cond>),
    /// A tile of this name within a few steps.
    Near(String),
    NearTree,
    Has(String, u32),
    HasTool(Tool),
    HoldingTool(Tool),
    HasFood,
    Count(Stat, u32),
    Placed(String),
    CraftedAt(Station),
    Underground,
    Dusk,
    RaidSoon,
    Raid,
    TideSoon,
    /// Health below this fraction.
    Hurt(f32),
    BagFull,
    AtHome,
    IdleKin,
    /// Someone is plainly ill.
    SickKin,
    /// Someone got well again.
    Mended,
    /// The one you steer is cold enough to be slowed down, or warm again.
    Cold,
    Warm,
    KinCount(usize),
    /// Somebody else plays here too.
    Company,
    Drops,
    Chopping,
    Mining,
    // Things only seen happen, not kept in the world.
    Moved,
    Jumped,
    Got,
    Ate,
    OpenedPack,
    OpenedKin,
    Switched,
    Talked,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Stat {
    Felled,
    Broken,
    Crafted,
    Orders,
    Marks,
    Calls,
    Rooms,
    Homes,
    Raids,
    Tides,
}

#[derive(Clone, Debug, Deserialize)]
pub struct HintDef {
    pub id: String,
    pub keys: Vec<Key>,
    /// For a `Slot` key: what to look for in the hotbar.
    #[serde(default)]
    pub item: String,
    pub text: String,
    pub at: Anchor,
    pub when: Vec<Cond>,
    pub done: Vec<Cond>,
    #[serde(default)]
    pub danger: bool,
}

pub fn defs() -> &'static [HintDef] {
    static H: OnceLock<Vec<HintDef>> = OnceLock::new();
    H.get_or_init(|| ron::from_str(include_str!("../../assets/data/hints.ron")).expect("hints.ron"))
}

/// Everything the prompts ask about, read once a frame so the rules can be tested without a world.
#[derive(Clone, Debug, Default)]
pub struct Ctx {
    pub secs: f32,
    pub stats: [u32; 10],
    pub bag: Vec<(ItemId, u32)>,
    pub tools: Vec<Tool>,
    pub holding: Option<Tool>,
    pub food: bool,
    pub placed: Vec<TileId>,
    pub crafted_at: Vec<Station>,
    /// Nearest tile of each kind close by, as a point in the world.
    pub near: Vec<(TileId, Vec2)>,
    pub tree: Option<Vec2>,
    pub drop: Option<Vec2>,
    pub idle_kin: Option<Vec2>,
    pub sick: bool,
    pub mended: bool,
    /// How far the cold has got to the one you steer, of 100.
    pub cold: u8,
    pub kin: usize,
    pub company: bool,
    pub player: Vec2,
    pub hearth: Vec2,
    pub underground: bool,
    pub dusk: bool,
    pub raid_soon: bool,
    pub raid: bool,
    pub tide_soon: bool,
    pub hp: f32,
    pub bag_full: bool,
    pub home: bool,
    pub chopping: bool,
    pub mining: bool,
    /// Something is attacking or about to: only prompts marked `danger` may show.
    pub danger: bool,
    pub seen: Seen,
}

/// Things the client saw the player do. They latch: once done, done for the session.
#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub moved: bool,
    pub jumped: bool,
    pub got: bool,
    pub ate: bool,
    pub opened_pack: bool,
    pub opened_kin: bool,
    pub switched: bool,
    pub talked: bool,
}

impl Cond {
    pub fn met(&self, c: &Ctx, learned: &[String]) -> bool {
        let has = |name: &str, n: u32| {
            let id = find_item(name);
            c.bag.iter().filter(|b| b.0 == id).map(|b| b.1).sum::<u32>() >= n
        };
        match self {
            Cond::Secs(s) => c.secs >= *s,
            Cond::Learned(id) => learned.contains(id),
            Cond::Not(x) => !x.met(c, learned),
            Cond::Any(v) => v.iter().any(|x| x.met(c, learned)),
            Cond::Near(t) => c.near.iter().any(|n| n.0 == find_tile(t)),
            Cond::NearTree => c.tree.is_some(),
            Cond::Has(i, n) => has(i, *n),
            Cond::HasTool(t) => c.tools.contains(t),
            Cond::HoldingTool(t) => c.holding == Some(*t),
            Cond::HasFood => c.food,
            Cond::Count(s, n) => c.stats[*s as usize] >= *n,
            Cond::Placed(t) => c.placed.contains(&find_tile(t)),
            Cond::CraftedAt(s) => c.crafted_at.contains(s),
            Cond::Underground => c.underground,
            Cond::Dusk => c.dusk,
            Cond::RaidSoon => c.raid_soon,
            Cond::Raid => c.raid,
            Cond::TideSoon => c.tide_soon,
            Cond::Hurt(k) => c.hp < *k,
            Cond::BagFull => c.bag_full,
            Cond::AtHome => c.home,
            Cond::IdleKin => c.idle_kin.is_some(),
            Cond::SickKin => c.sick,
            Cond::Mended => c.mended,
            Cond::Cold => c.cold >= BITES,
            Cond::Warm => c.cold < SHOWS,
            Cond::KinCount(n) => c.kin >= *n,
            Cond::Company => c.company,
            Cond::Drops => c.drop.is_some(),
            Cond::Chopping => c.chopping,
            Cond::Mining => c.mining,
            Cond::Moved => c.seen.moved,
            Cond::Jumped => c.seen.jumped,
            Cond::Got => c.seen.got,
            Cond::Ate => c.seen.ate,
            Cond::OpenedPack => c.seen.opened_pack,
            Cond::OpenedKin => c.seen.opened_kin,
            Cond::Switched => c.seen.switched,
            Cond::Talked => c.seen.talked,
        }
    }
}
fn all(v: &[Cond], c: &Ctx, learned: &[String]) -> bool {
    v.iter().all(|x| x.met(c, learned))
}

impl Ctx {
    pub fn read(g: &Game, seen: &Seen) -> Ctx {
        let pl = &g.player;
        let me = pl.body.center();
        let s = &g.stats;
        let stats = [
            g.ext.felled,
            s.broken,
            s.crafted.len() as u32,
            g.ext.orders,
            s.marks,
            s.calls,
            g.ext.rooms.list.len() as u32,
            g.homes() as u32,
            g.ext.raids,
            s.tides,
        ];
        let mut bag: Vec<(ItemId, u32)> = vec![];
        let (mut tools, mut food) = (vec![], false);
        for st in pl.bag.0.iter().flatten() {
            bag.push((st.id, st.n));
            let d = item_def(st.id);
            if let Some((t, ..)) = d.kind.tool() {
                tools.push(t);
            }
            food |= matches!(d.kind, ItemKind::Food { .. });
        }
        let holding = pl.held().and_then(|s| item_def(s.id).kind.tool()).map(|t| t.0);
        let crafted_at = s
            .crafted
            .iter()
            .filter_map(|i| db().recipes.iter().find(|r| r.out == *i).map(|r| r.at))
            .collect();
        // What stands within a few steps: stations, the Hearth, a tree to chop.
        let (px, py) = pl.body.tile();
        let mut near: Vec<(TileId, Vec2)> = vec![];
        let mut tree = None;
        for dy in -5..=2 {
            for dx in -6..=6 {
                let (x, y) = (px + dx, py + dy);
                let t = g.world.get(x, y);
                let at = vec2(x as f32 + 0.5, y as f32 + 0.5);
                if t == tile::TRUNK && tree.is_none_or(|v: Vec2| v.distance(me) > at.distance(me)) && dy >= -2
                {
                    tree = Some(at);
                }
                if matches!(t, tile::WORKBENCH | tile::FORGE | tile::HEARTH | tile::KITCHEN | tile::LOOM)
                    && !near.iter().any(|n| n.0 == t)
                {
                    near.push((t, at));
                }
            }
        }
        let damaged = |want: Tool| {
            g.world.damage.keys().any(|&(x, y)| {
                let d = tile_def(g.world.get(x, y));
                d.tool == want && vec2(x as f32, y as f32).distance(me) < 6.0
            })
        };
        let drop = g
            .drops
            .iter()
            .map(|d| d.body.center())
            .filter(|c| c.distance(me) > 2.5 && c.distance(me) < 9.0)
            .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
        let idle_kin = g
            .kin
            .iter()
            .filter(|k| {
                matches!(k.task, Task::Idle)
                    && !k.follow
                    && !k.asleep
                    && k.role != Role::Guard
                    && k.body.center().distance(me) < 16.0
            })
            .map(|k| k.body.pos - vec2(0.0, k.body.h))
            .next();
        let [(rd, rs), (td, _)] = g.forecast();
        let dusk = g.night_start();
        let hostile = g.mobs.iter().any(|m| {
            let d = m.def();
            d.boss
                || d.ai == Ai::Listener
                || d.dmg > 0.0 && d.ai != Ai::Boar && m.body.center().distance(me) < 10.0
        });
        let (hx, hy) = g.world.hearth;
        Ctx {
            secs: s.play_secs,
            stats,
            bag,
            tools,
            holding,
            food,
            placed: s.placed.clone(),
            crafted_at,
            near,
            tree,
            drop,
            idle_kin,
            sick: g.kin.iter().any(|k| g.illness(k.id) >= crate::sim::ails::SHOWS),
            mended: g.ext.life.mended > 0,
            cold: g.ext.me.as_ref().and_then(|m| g.ext.life.own(m.id)).map_or(0, |o| o.chill),
            kin: g.kin.len(),
            company: g.ext.seats.len() > 1,
            player: pl.body.pos - vec2(0.0, pl.body.h + 0.6),
            hearth: vec2(hx as f32 + 0.5, hy as f32 - 0.5),
            underground: py >= g.world.surface_at(px) + 6,
            dusk: g.time >= dusk - 0.08 && g.time < dusk + 0.04,
            raid_soon: g.ext.raid.is_none() && rd == 0 && rs < 120.0,
            raid: g.ext.raid.is_some(),
            tide_soon: g.tide.is_none() && td == 0 && g.time >= dusk - 0.1,
            hp: pl.hp / g.max_hp(),
            bag_full: pl.bag.0.iter().all(Option::is_some),
            home: g.at_stores(),
            chopping: damaged(Tool::Axe),
            mining: damaged(Tool::Pick),
            danger: g.ext.raid.is_some() || g.tide.is_some() || g.siege.is_some() || hostile,
            seen: seen.clone(),
        }
    }
    /// The point in the world a prompt hangs over, if there is one.
    pub fn anchor(&self, a: &Anchor) -> Option<Vec2> {
        match a {
            Anchor::Player => Some(self.player),
            Anchor::Tree => self.tree.map(|t| t - vec2(0.0, 1.5)),
            Anchor::Kin => self.idle_kin,
            Anchor::Drop => self.drop.map(|d| d - vec2(0.0, 0.6)),
            Anchor::Hearth => Some(self.hearth - vec2(0.0, 1.5)),
            Anchor::Tile(t) => {
                let t = find_tile(t);
                self.near.iter().find(|n| n.0 == t).map(|n| n.1 - vec2(0.0, 1.0))
            }
        }
    }
}

/// How long a prompt waits to be acted on before stepping aside for a while.
const PATIENCE: f32 = 22.0;
const SNOOZE: f32 = 150.0;
/// Quiet time between one prompt and the next.
const GAP: f32 = 1.2;

/// The prompt on screen and its life.
#[derive(Clone, Debug)]
pub struct Shown {
    pub i: usize,
    pub t: f32,
    /// Seconds its situation has not held; it goes after a moment, not at the first flicker.
    pub off: f32,
    /// Fading out: 0 when it started to go. `done` says whether it goes with a tick.
    pub out: Option<f32>,
    pub done: bool,
}

#[derive(Default)]
pub struct Hints {
    pub seen: Seen,
    pub cur: Option<Shown>,
    /// Prompts shown this session, which may now be learned whenever they are done.
    shown: Vec<usize>,
    snoozed: Vec<(usize, f32)>,
    gap: f32,
    /// Bookkeeping for things seen happen.
    start: Option<Vec2>,
    lantern: Option<u32>,
    food_hp: Option<(u32, f32)>,
    /// The last context read, for drawing.
    pub ctx: Ctx,
}

impl Hints {
    /// Reads the game, learns what was done, and picks what to show. `on` is the setting.
    pub fn tick(&mut self, g: &mut Game, dt: f32, on: bool) {
        self.watch(g);
        self.ctx = Ctx::read(g, &self.seen);
        let ctx = std::mem::take(&mut self.ctx);
        self.step(defs(), &ctx, &mut g.ext.hints, dt, on);
        self.ctx = ctx;
    }

    /// Notices what the player did that the world does not keep.
    fn watch(&mut self, g: &Game) {
        let pos = g.player.body.pos;
        let start = *self.start.get_or_insert(pos);
        self.seen.moved |= (pos.x - start.x).abs() > 4.0;
        let me = g.ext.me.as_ref().map(|k| k.id);
        let first = *self.lantern.get_or_insert(me.unwrap_or(u32::MAX));
        self.seen.switched |= me.is_some_and(|m| m != first);
        // Eating: food in the pack went down while health went up.
        let food: u32 = g
            .player
            .bag
            .0
            .iter()
            .flatten()
            .filter(|s| matches!(item_def(s.id).kind, ItemKind::Food { .. }))
            .map(|s| s.n)
            .sum();
        if let Some((f, hp)) = self.food_hp {
            self.seen.ate |= food < f && g.player.hp > hp;
        }
        self.food_hp = Some((food, g.player.hp));
    }

    /// The rules, apart from the world: learn, keep or drop the current prompt, and pick the next.
    pub fn step(&mut self, defs: &[HintDef], c: &Ctx, learned: &mut Vec<String>, dt: f32, on: bool) {
        for (i, d) in defs.iter().enumerate() {
            if learned.contains(&d.id) || !all(&d.done, c, learned) {
                continue;
            }
            // Doing it in the right situation, or after being told, is learning it.
            if self.shown.contains(&i) || all(&d.when, c, learned) {
                learned.push(d.id.clone());
            }
        }
        for s in &mut self.snoozed {
            s.1 -= dt;
        }
        self.snoozed.retain(|s| s.1 > 0.0);
        self.gap -= dt;

        if let Some(s) = &mut self.cur {
            let d = &defs[s.i];
            s.t += dt;
            if let Some(o) = &mut s.out {
                *o += dt;
                if *o > if s.done { 0.7 } else { 0.35 } {
                    self.cur = None;
                    self.gap = GAP;
                }
            } else {
                let fits = all(&d.when, c, learned) && (d.danger || !c.danger) && c.anchor(&d.at).is_some();
                s.off = if fits { 0.0 } else { s.off + dt };
                if learned.contains(&d.id) {
                    (s.out, s.done) = (Some(0.0), true);
                } else if !on || s.off > 0.8 {
                    s.out = Some(0.0);
                } else if s.t > PATIENCE {
                    s.out = Some(0.0);
                    self.snoozed.push((s.i, SNOOZE));
                }
            }
            return;
        }
        if !on || self.gap > 0.0 {
            return;
        }
        let pick = defs.iter().enumerate().position(|(i, d)| {
            !learned.contains(&d.id)
                && !self.snoozed.iter().any(|s| s.0 == i)
                && (d.danger || !c.danger)
                && all(&d.when, c, learned)
                && c.anchor(&d.at).is_some()
        });
        if let Some(i) = pick {
            self.cur = Some(Shown { i, t: 0.0, off: 0.0, out: None, done: false });
            if !self.shown.contains(&i) {
                self.shown.push(i);
            }
        }
    }

    /// The current prompt uses E, so the plain "E: open" prompt at the bottom stays quiet.
    pub fn uses_use(&self) -> bool {
        self.cur.as_ref().is_some_and(|s| s.out.is_none() && defs()[s.i].keys.contains(&Key::Use))
    }
}

/// The label of the hotbar slot holding a prompt's item, or the pack key if it is further in.
fn slot_label(g: &Game, name: &str) -> String {
    let fits = |id: ItemId| {
        let d = item_def(id);
        match name {
            "pick" => d.kind.tool().is_some_and(|t| t.0 == Tool::Pick),
            "axe" => d.kind.tool().is_some_and(|t| t.0 == Tool::Axe),
            "shovel" => d.kind.tool().is_some_and(|t| t.0 == Tool::Shovel),
            "food" => matches!(d.kind, ItemKind::Food { .. }),
            n => id == find_item(n),
        }
    };
    match g.player.bag.0.iter().position(|s| s.is_some_and(|s| fits(s.id))) {
        Some(i) if i < HOTBAR => ((i + 1) % 10).to_string(),
        _ => "C".into(),
    }
}

/// Height of a prompt.
const TALL: f32 = 36.0;

fn cap_w(p: &Pen, k: Key, l: &str) -> f32 {
    match k {
        Key::Main | Key::Alt => 18.0,
        Key::Move => (p.width("A", 20.0) + 12.0).max(24.0) * 2.0 + 4.0,
        _ => (p.width(l, 20.0) + 12.0).max(24.0),
    }
}
/// The keys of a prompt with their labels, the room they take, and how wide it is with its words.
fn size(p: &Pen, d: &HintDef, g: &Game) -> (Vec<(Key, String)>, f32, f32) {
    let caps: Vec<(Key, String)> = d
        .keys
        .iter()
        .map(|k| {
            let l = match k {
                Key::Move => "A  D".to_string(),
                Key::Jump => "Space".into(),
                Key::Use => "E".into(),
                Key::Pack => "C".into(),
                Key::Kin => "K".into(),
                Key::Plan => "B".into(),
                Key::Call => "Q".into(),
                Key::Slot => slot_label(g, &d.item),
                Key::Main | Key::Alt => String::new(),
                Key::Lantern => "Tab".into(),
                Key::Talk => "Enter".into(),
            };
            (*k, l)
        })
        .collect();
    let lead = if caps.is_empty() {
        // A tick or a sign stands there instead.
        18.0
    } else {
        caps.iter().map(|(k, l)| cap_w(p, *k, l)).sum::<f32>() + (caps.len() - 1) as f32 * 6.0
    };
    let w = 12.0 + lead + 10.0 + p.width(&d.text, 20.0) + 14.0;
    (caps, lead, w)
}
/// Where the prompt of the moment lies, so that nobody's words lie on it.
pub fn place(p: &Pen, h: &Hints, g: &Game, cam: &Camera, win: Vec2) -> Option<Rect> {
    let d = &defs()[h.cur.as_ref()?.i];
    let at = cam.to_screen(h.ctx.anchor(&d.at)?, win) / p.s;
    let w = size(p, d, g).2;
    let (x, y) =
        ((at.x - w * 0.5).clamp(12.0, p.w - w - 12.0), (at.y - TALL - 14.0).clamp(60.0, p.h - 140.0));
    Some(rect(x, y - 2.0, w, TALL + 4.0))
}

/// Draws the current prompt: key caps and a few words in a small tag over the thing it is about.
pub fn draw(p: &mut Pen, h: &Hints, g: &Game, cam: &Camera, win: Vec2) {
    let Some(s) = &h.cur else { return };
    let d = &defs()[s.i];
    let Some(at) = h.ctx.anchor(&d.at) else { return };
    let k_in = (s.t / 0.3).min(1.0);
    let k_out = match s.out {
        Some(o) if s.done => 1.0 - ((o - 0.4) / 0.3).clamp(0.0, 1.0),
        Some(o) => 1.0 - (o / 0.35).min(1.0),
        None => 1.0,
    };
    let al = (s.t / 0.2).min(1.0) * k_out;
    let a = (al * 255.0) as u8;
    let danger = d.danger;
    let edge = if danger { AlertKind::Danger.color() } else { GOLD };

    let (caps, lead, w) = size(p, d, g);
    let pt = cam.to_screen(at, win) / p.s;
    let bob = (p.time * 3.0).sin() * 2.0;
    let pop = 0.6 + 0.4 * ease_back(k_in);
    let x = (pt.x - w * 0.5).clamp(12.0, p.w - w - 12.0);
    let y = (pt.y - TALL - 14.0 + bob + (1.0 - pop) * 16.0).clamp(60.0, p.h - 140.0);
    let r = rect(x, y, w, TALL);
    p.fill(r, [24, 18, 14, (al * 230.0) as u8]);
    p.fill(rect(r.x, r.y, r.w, 2.0), with_a(edge, al));
    // A small pointer down to the thing, kept within the tag.
    let tip_x = pt.x.clamp(r.x + 10.0, r.x + r.w - 10.0);
    for i in 0..4 {
        let k = 4.0 - i as f32;
        p.fill(
            rect(tip_x - k * 1.5, r.y + r.h + i as f32 * 2.0, k * 3.0, 2.0),
            [24, 18, 14, (al * 230.0) as u8],
        );
    }
    let mut cx = r.x + 12.0;
    if s.done {
        p.icon(Icon::Check, cx, r.y + 9.0, 18.0, with_a(GOOD, al));
    } else if caps.is_empty() {
        let i = if danger { Icon::Warn } else { Icon::Info };
        p.icon(i, cx, r.y + 9.0, 18.0, with_a(edge, al));
    } else {
        for (k, l) in &caps {
            let press = i32::from((p.time * 2.2).fract() < 0.12) as f32;
            match k {
                Key::Main | Key::Alt => {
                    p.mouse(cx, r.y + 5.0 + press, *k == Key::Alt, a);
                }
                Key::Move => {
                    let w1 = p.keycap(cx, r.y + 5.0, "A", a);
                    p.keycap(cx + w1 + 4.0, r.y + 5.0, "D", a);
                }
                _ => {
                    p.keycap(cx, r.y + 5.0 + press, l, a);
                }
            }
            cx += cap_w(p, *k, l) + 6.0;
        }
    }
    let tx = r.x + 12.0 + lead + 10.0;
    p.text_a(tx, r.y + 7.0, 20.0, &d.text, with_a(if s.done { GOOD } else { INK }, al));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Ctx {
        Ctx { secs: 10.0, hp: 1.0, player: vec2(0.0, 0.0), hearth: vec2(5.0, 0.0), ..Default::default() }
    }
    fn run(h: &mut Hints, c: &Ctx, learned: &mut Vec<String>, secs: f32) {
        for _ in 0..(secs * 10.0) as usize {
            h.step(defs(), c, learned, 0.1, true);
        }
    }
    fn showing(h: &Hints) -> Option<&str> {
        h.cur.as_ref().filter(|s| s.out.is_none()).map(|s| defs()[s.i].id.as_str())
    }

    #[test]
    fn the_table_reads_and_names_are_real() {
        let d = defs();
        assert!(d.len() >= 12, "enough prompts for the first hour");
        let c = ctx();
        // Every condition resolves its names without panicking.
        for h in d {
            for x in h.when.iter().chain(&h.done) {
                x.met(&c, &[]);
            }
            c.anchor(&h.at);
            if !["", "pick", "axe", "shovel", "food"].contains(&h.item.as_str()) {
                find_item(&h.item);
            }
        }
        let mut ids: Vec<&str> = d.iter().map(|h| h.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), d.len(), "ids are unique");
    }

    #[test]
    fn first_prompt_is_walking_and_goes_when_done() {
        let (mut h, mut learned) = (Hints::default(), vec![]);
        let mut c = ctx();
        run(&mut h, &c, &mut learned, 0.5);
        assert_eq!(showing(&h), Some("walk"));
        c.seen.moved = true;
        run(&mut h, &c, &mut learned, 0.2);
        assert!(learned.contains(&"walk".to_string()));
        assert!(h.cur.as_ref().is_some_and(|s| s.done), "it leaves with a tick");
        // Then jumping, after a short pause.
        run(&mut h, &c, &mut learned, 2.5);
        assert_eq!(showing(&h), Some("jump"));
    }

    #[test]
    fn one_at_a_time_and_never_again() {
        let (mut h, mut learned) = (Hints::default(), vec!["walk".to_string(), "jump".to_string()]);
        let mut c = ctx();
        c.tree = Some(vec2(3.0, 0.0));
        c.bag = vec![(find_item("wood"), 5)];
        run(&mut h, &c, &mut learned, 1.0);
        // Chopping comes before the pack in the table.
        assert_eq!(showing(&h), Some("chop"));
        c.chopping = true;
        run(&mut h, &c, &mut learned, 3.0);
        assert_eq!(showing(&h), Some("pack"));
        // Chopping stays learned even though the tree is still there.
        c.chopping = false;
        c.seen.opened_pack = true;
        run(&mut h, &c, &mut learned, 3.0);
        assert_ne!(showing(&h), Some("chop"));
        assert_eq!(learned.iter().filter(|l| *l == "chop").count(), 1);
    }

    #[test]
    fn known_things_are_learned_without_being_shown() {
        let (mut h, mut learned) = (Hints::default(), vec![]);
        let mut c = ctx();
        c.tree = Some(vec2(3.0, 0.0));
        c.stats[Stat::Felled as usize] = 1;
        c.seen.moved = true;
        run(&mut h, &c, &mut learned, 0.5);
        assert!(learned.contains(&"walk".to_string()));
        assert!(learned.contains(&"chop".to_string()), "felled a tree already: no need to say how");
    }

    #[test]
    fn danger_silences_all_but_what_helps() {
        let (mut h, mut learned) = (Hints::default(), vec![]);
        let mut c = ctx();
        c.danger = true;
        run(&mut h, &c, &mut learned, 1.0);
        assert_eq!(showing(&h), None, "no walking lesson while something bites");
        c.raid = true;
        run(&mut h, &c, &mut learned, 1.0);
        assert_eq!(showing(&h), Some("raid"));
        // Calm again: the raid prompt stays until the raid is over.
        c.danger = false;
        c.raid = false;
        c.stats[Stat::Raids as usize] = 1;
        run(&mut h, &c, &mut learned, 0.5);
        assert!(learned.contains(&"raid".to_string()));
    }

    #[test]
    fn ignored_prompts_step_aside_and_setting_turns_them_off() {
        let (mut h, mut learned) = (Hints::default(), vec![]);
        let c = ctx();
        run(&mut h, &c, &mut learned, PATIENCE + 2.0);
        assert_ne!(showing(&h), Some("walk"), "not nagging");
        assert!(!learned.contains(&"walk".to_string()), "but not learned either");
        let mut off = Hints::default();
        for _ in 0..30 {
            off.step(defs(), &c, &mut learned, 0.1, false);
        }
        assert!(off.cur.is_none());
    }

    #[test]
    fn learned_prompts_are_saved_with_the_world() {
        use crate::sim::save;
        let mut g = Game::new(3);
        let mut h = Hints::default();
        h.seen.moved = true;
        g.player.teleport(g.player.body.pos);
        for _ in 0..40 {
            g.stats.play_secs += 0.1;
            h.tick(&mut g, 0.1, true);
        }
        assert!(g.ext.hints.contains(&"walk".to_string()));
        let back = save::decode(&save::encode(&g)).expect("loads");
        assert_eq!(back.ext.hints, g.ext.hints);
    }
}
