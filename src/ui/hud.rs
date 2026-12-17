//! What is always on screen while playing.
use super::kin::{tag_pill, tag_style};
use super::lore;
use super::pen::*;
use crate::gfx::renderer::Look;
use crate::gfx::scene::Camera;
use crate::sim::db::{Ai, Buff, Charm, ItemId, ItemKind, Trick, item_def, tile, tile_def};
use crate::sim::game::{Game, MarkKind};
use crate::sim::inv::HOTBAR;
use crate::sim::kin::Task;
use crate::sim::songs::Theme;
use glam::{Vec2, vec2};

pub struct Toast {
    pub title: String,
    pub body: String,
    pub color: Rgb,
    pub t: f32,
}
#[derive(Default)]
pub struct Feed {
    pub toasts: Vec<Toast>,
    /// Item, count and age of recent pickups.
    pub got: Vec<(ItemId, u32, f32)>,
    /// Large centred title, as when entering a layer.
    pub banner: Option<(String, String, Rgb, f32)>,
}
impl Feed {
    pub fn toast(&mut self, title: String, body: String, color: Rgb) {
        if self.toasts.iter().any(|t| t.title == title && t.body == body) {
            return;
        }
        self.toasts.push(Toast { title, body, color, t: 0.0 });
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
        // Only the first three are visible; the rest wait their turn.
        for t in self.toasts.iter_mut().take(3) {
            t.t += dt;
        }
        self.toasts.retain(|t| t.t < 5.5 + t.body.len() as f32 * 0.025);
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

pub fn item_tip(p: &mut Pen, id: ItemId) {
    let d = item_def(id);
    p.tip(d.label.clone(), GOLD);
    if let Some((t, power, tier)) = d.kind.tool() {
        let name = ["Hands", "Pick", "Axe", "Shovel"][t as usize];
        p.tip(format!("{name} · power {power:.1} · tier {tier}"), TEAL);
        let [good, slow] = lore::tool_lines(t, tier);
        p.tip(good, INK);
        p.tip(slow, DIM);
        if let Some(w) = lore::too_weak_for(t, tier) {
            p.tip(w, DIM);
        }
    }
    match &d.kind {
        ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. } => {}
        ItemKind::Blade { dmg, rate, .. } => {
            p.tip(format!("{dmg:.0} damage · {rate:.1} swings a second"), TEAL)
        }
        ItemKind::Bow { dmg, .. } => p.tip(format!("{dmg:.0} damage · needs arrows"), TEAL),
        ItemKind::Horn { dmg, .. } => p.tip(format!("{dmg:.0} damage through walls · very loud"), TEAL),
        ItemKind::Garb(a) => p.tip(format!("Garb · {a:.0} armour · right-click to wear"), TEAL),
        ItemKind::Charm(c) => {
            p.tip("Charm · right-click to wear", TEAL);
            p.tip(charm_text(*c), GOOD);
        }
        ItemKind::Rod(power) => {
            p.tip(format!("Fishing rod · lure {power:.1}"), TEAL);
            p.tip("Hold it and click on water to cast. Click again when the float dips.", INK);
        }
        ItemKind::Use(t) => {
            p.tip("Click to use · used up", TEAL);
            match t {
                Trick::Crate => p.tip("Opens into whatever survived the water.", INK),
                Trick::Map => p.tip("Marks a far place on your map.", INK),
                Trick::Lure(_, c) => {
                    let w = if *c == 9 {
                        "under the open night sky".to_string()
                    } else {
                        format!("in the {}", lore::climate_name(*c))
                    };
                    p.tip(format!("Calls a great beast, {w}. Be ready."), BAD);
                }
            }
        }
        ItemKind::Throw(_) => p.tip("Thrown · click to throw where you aim", TEAL),
        ItemKind::Ammo => p.tip("Ammunition for bows and Bolt Posts", TEAL),
        ItemKind::Block(_) => p.tip("Block · click to place; right-click for a background wall", TEAL),
        ItemKind::Place(_) => p.tip("Click to place", TEAL),
        ItemKind::Food { heal, buff, secs, .. } => {
            p.tip(format!("Food · heals {heal:.0}"), TEAL);
            if *buff != Buff::None {
                p.tip(format!("{} for {} s", buff_text(*buff), *secs as i32), GOOD);
            }
        }
        _ => {}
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
fn hint(g: &Game, aim: Vec2) -> Option<String> {
    let me = g.player.body.center();
    if let Some(k) = g.kin.iter().find(|k| k.downed > 0.0 && k.body.center().distance(me) < 2.6) {
        return Some(format!("Help {} up", k.name));
    }
    if let Some(k) = g.kin.iter().find(|k| k.body.center().distance(aim) < 0.9)
        && k.body.center().distance(me) < 8.0
    {
        return Some(format!("Talk to {}", k.name));
    }
    if let Some(t) = g.clan_hint(aim) {
        return Some(t);
    }
    let (px, py) = g.player.body.tile();
    let mut near: Vec<(i32, i32)> =
        (-3..=3).flat_map(|dx| (-2..=1).map(move |dy| (px + dx, py + dy))).collect();
    near.sort_by_key(|(x, y)| (x - px).abs() + (y - py).abs());
    near.into_iter().find_map(|(x, y)| {
        let t = g.world.get(x, y);
        let verb = match t {
            tile::HEARTH => "Songs at the Hearth",
            tile::WORKBENCH | tile::FORGE | tile::KITCHEN | tile::LOOM => {
                return Some(format!("Craft at the {}", tile_def(t).label));
            }
            tile::DOOR | tile::DOOR_OPEN => "Door",
            tile::CHEST => "Open",
            tile::CAGE => "Cut them free",
            tile::WAYSTONE => "Return to the Hearth",
            tile::BELL if g.siege.is_none() => {
                if g.rung[g.bell_index(x, y)] {
                    "Ring the bell"
                } else {
                    "Perform at the bell"
                }
            }
            tile::ECHOSTONE if g.world.meta(x, y) == 0 => "Listen",
            tile::BERRYBUSH if g.world.meta(x, y) == 0 => "Pick berries",
            tile::BARLEY if g.world.meta(x, y) >= 3 => "Harvest",
            _ => return None,
        };
        Some(verb.to_string())
    })
}

pub struct HudView<'a> {
    pub g: &'a Game,
    pub feed: &'a Feed,
    pub cam: &'a Camera,
    pub win: Vec2,
    pub aim: Vec2,
    pub plan: Option<MarkKind>,
    pub lyric: Option<(String, Rgb)>,
    pub words: &'a [crate::gfx::fx::Word],
    pub fps: Option<f32>,
}

/// Draws the HUD. Returns a hotbar slot if one was clicked.
pub fn hud(p: &mut Pen, v: &HudView) -> Option<usize> {
    let g = v.g;
    let pl = &g.player;
    // Floating words live in the world but are drawn crisply.
    for w in v.words {
        let at = v.cam.to_screen(w.at, v.win) / p.s;
        let a = fade(w.t, w.life);
        let lines = if w.big { p.wrap(&w.text, 260.0, 20.0) } else { vec![w.text.clone()] };
        for (i, l) in lines.iter().enumerate() {
            let y = at.y - (lines.len() - i) as f32 * 20.0;
            p.centered(at.x, y, 20.0, l, [w.color[0], w.color[1], w.color[2], a]);
        }
    }
    kin_tags(p, v);
    if v.plan.is_none() && pl.dead <= 0.0 && !p.over {
        dig_ring(p, v);
    }

    // Health, breath and meals.
    let max = g.max_hp();
    p.bar(rect(16.0, 16.0, 220.0, 22.0), pl.hp / max, [222, 84, 76]);
    p.centered(126.0, 16.0, 20.0, &format!("{:.0} / {max:.0}", pl.hp.max(0.0)), [255, 244, 230, 255]);
    let mut y = 42.0;
    if pl.breath < 0.99 {
        p.bar(rect(16.0, y, 160.0, 12.0), pl.breath, [104, 186, 232]);
        y += 16.0;
    }
    if pl.flow > 4 {
        let k = (pl.flow_t / 1.7).clamp(0.2, 1.0);
        let c = if pl.flow >= 30 { GOLD } else { TEAL };
        p.text_a(16.0, y, 20.0, &format!("Flow ×{}", pl.flow), [c[0], c[1], c[2], (k * 255.0) as u8]);
        y += 22.0;
    }
    for (b, t) in &pl.buffs {
        p.text(16.0, y, 20.0, &format!("{} · {}s", buff_text(*b), t.ceil()), GOOD);
        y += 20.0;
    }
    for (i, s) in g.active.iter().filter_map(|i| g.songs.get(*i)).enumerate() {
        let r = rect(16.0 + i as f32 * 26.0, y + 2.0, 22.0, 22.0);
        note(p, r, s.theme.color());
        if p.hover(r) {
            p.tip(format!("\"{}\"", s.title), s.theme.color());
            p.tip(format!("{} · power {}", s.theme.label(), s.power), DIM);
            p.tip(s.theme.power_text(), INK);
        }
    }

    sky_corner(p, g);
    goals(p, g);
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
                item_tip(p, id);
            }
            if p.p.click {
                picked = Some(i);
            }
        }
        p.text_a(r.x + 4.0, r.y + 1.0, 20.0, &((i + 1) % 10).to_string(), [190, 176, 196, 150]);
    }
    if let Some(k) = v.plan {
        plan_bar(p, g, k, y0 - 64.0);
    } else if let Some(s) = pl.held() {
        p.centered(p.w * 0.5, y0 - 24.0, 20.0, &item_def(s.id).label, [244, 234, 214, 220]);
    }
    if let Some(h) = hint(g, v.aim)
        && v.plan.is_none()
        && pl.dead <= 0.0
    {
        let w = p.width(&h, 20.0) + 44.0;
        let r = rect((p.w - w) * 0.5, y0 - 58.0, w, 28.0);
        p.fill(r, [24, 18, 38, 210]);
        p.solid(rect(r.x + 4.0, r.y + 4.0, 20.0, 20.0), GOLD);
        p.centered(r.x + 14.0, r.y + 3.0, 20.0, "E", [40, 28, 40, 255]);
        p.text(r.x + 32.0, r.y + 3.0, 20.0, &h, INK);
    }

    for (i, (id, n, t)) in v.feed.got.iter().rev().enumerate() {
        let a = fade(*t + 0.2, 3.7);
        let y = p.h - 90.0 - i as f32 * 26.0;
        let s = format!("+{n} {}", item_def(*id).label);
        let w = p.width(&s, 20.0);
        p.text_a(p.w - 20.0 - w, y, 20.0, &s, [244, 234, 214, a]);
        let l = Look { color: [255, 255, 255, a], ..Default::default() };
        p.sprite(p.at.items[*id as usize], rect(p.w - 46.0 - w, y - 1.0, 22.0, 22.0), l);
    }
    toasts(p, v.feed);
    if let Some((l, c)) = &v.lyric {
        let y = y0 - if v.plan.is_some() { 142.0 } else { 104.0 };
        let w = p.width(l, 40.0).min(p.w - 40.0);
        p.fill(rect((p.w - w) * 0.5 - 16.0, y - 2.0, w + 32.0, 46.0), [14, 10, 24, 120]);
        p.centered(p.w * 0.5, y, 40.0, l, [c[0], c[1], c[2], 255]);
    }
    if let Some((a, b, c, t)) = &v.feed.banner {
        let al = fade(*t * 0.5, 2.25);
        p.centered(p.w * 0.5, p.h * 0.24, 40.0, a, [c[0], c[1], c[2], al]);
        p.centered(p.w * 0.5, p.h * 0.24 + 46.0, 20.0, b, [244, 234, 214, al]);
    }
    if pl.dead > 0.0 {
        p.centered(p.w * 0.5, p.h * 0.40, 40.0, "The song falters...", [232, 130, 120, 255]);
        p.centered(
            p.w * 0.5,
            p.h * 0.40 + 48.0,
            20.0,
            "You will wake at the Hearth. What you dropped waits where you fell.",
            [244, 234, 214, 255],
        );
    }
    if let Some(f) = v.fps {
        p.text(16.0, p.h - 30.0, 20.0, &format!("{f:.0} fps"), DIM);
    }
    picked
}

pub fn note(p: &mut Pen, r: Rect, c: Rgb) {
    p.fill(r, [30, 22, 46, 220]);
    p.border(r, 2.0, [c[0], c[1], c[2], 255]);
    let k = r.w / 22.0;
    p.solid(rect(r.x + 6.0 * k, r.y + 12.0 * k, 5.0 * k, 4.0 * k), c);
    p.solid(rect(r.x + 10.0 * k, r.y + 5.0 * k, 2.0 * k, 10.0 * k), c);
    p.solid(rect(r.x + 12.0 * k, r.y + 5.0 * k, 4.0 * k, 3.0 * k), c);
}

fn sky_corner(p: &mut Pen, g: &Game) {
    let x = p.w - 16.0;
    let depth = g.world.depth_m(g.player.body.pos.y);
    let (px, py) = g.player.body.tile();
    let place = if py < g.world.surface_at(px) + 4 {
        "Surface".to_string()
    } else {
        g.world.biome_def_at(px, py).label.clone()
    };
    p.right(
        x,
        14.0,
        20.0,
        &format!("Day {} · {}", g.day, clock(g)),
        if g.is_night() { [150, 168, 240] } else { GOLD },
    );
    let d = if depth > 3 { format!("{place} · {depth} fathoms") } else { place };
    p.right(x, 34.0, 20.0, &d, INK);
    // Stir: how closely the deep is listening.
    let r = rect(x - 170.0, 60.0, 170.0, 14.0);
    let k = g.stir / 100.0;
    let hot = k > 0.7 && (p.time * 6.0).sin() > 0.0;
    let c = if hot { [255, 120, 110] } else { crate::gfx::canvas::mix([110, 150, 190], [226, 92, 90], k) };
    p.bar(r, k, c);
    p.right(r.x - 8.0, 56.0, 20.0, "Stir", INK);
    if p.hover(rect(r.x - 40.0, 54.0, 210.0, 24.0)) {
        p.tip("Stir", GOLD);
        p.tip("How closely the deep is listening. Noise below ground raises it, quiet lowers it. When it is high, things come.", INK);
    }
    let mut y = 80.0;
    if let Some(t) = &g.tide {
        p.right(x, y, 20.0, &format!("Hush Tide · {:.0}s to dawnlight", t.left.max(0.0)), BAD);
        y += 20.0;
    }
    for (t, c, help) in forecast(g) {
        p.right(x, y, 20.0, &t, c);
        let w = p.width(&t, 20.0);
        if p.hover(rect(x - w, y, w, 20.0)) {
            p.tip(t.clone(), c);
            p.tip(help, INK);
            p.tip("The Almanac (L) has more under Dangers.", DIM);
        }
        y += 20.0;
    }
}

/// When the next raid and the next Hush Tide come, in words, with a line of advice each.
pub fn forecast(g: &Game) -> Vec<(String, Rgb, &'static str)> {
    let [(rd, rs), (td, ts)] = g.forecast();
    let mut v = vec![];
    if g.ext.raid.is_none() && rd < 30 {
        let when = match rd {
            0 if rs < 40.0 => "any moment now".to_string(),
            0 => format!("this afternoon, in {} min", (rs / 60.0).ceil()),
            1 => "tomorrow afternoon".to_string(),
            n => format!("in {n} days"),
        };
        let c = if rd == 0 { [255, 150, 120] } else { [226, 180, 160] };
        v.push((
            format!("Dimmers: {when}"),
            c,
            "Thieves who hate light. They rob the Stores and run. Kill one to get its loot back; the Hearth fire burns them.",
        ));
    }
    if g.tide.is_none() && td < 30 {
        let when = match td {
            0 if ts < 40.0 => "rising now".to_string(),
            0 => "tonight".to_string(),
            1 => "tomorrow night".to_string(),
            n => format!("in {n} nights"),
        };
        let c = if td == 0 { [214, 170, 255] } else { [190, 170, 220] };
        v.push((
            format!("Hush Tide: {when}"),
            c,
            "The Hush comes for the Hearth. Gather there with light, walls and company, and hold until dawnlight.",
        ));
    }
    v
}

/// The raid in progress: how many thieves, how long, and what they carry.
fn raid(p: &mut Pen, g: &Game, y: f32) -> f32 {
    let Some(r) = &g.ext.raid else { return y };
    let left = g.mobs.iter().filter(|m| m.raider && m.def().ai == Ai::Raider && m.hp > 0.0).count();
    let loot: u32 = g.ext.loot.iter().map(|l| l.2).sum();
    let w = 520.0f32.min(p.w - 40.0);
    let b = rect((p.w - w) * 0.5, y, w, if loot > 0 { 72.0 } else { 52.0 });
    p.fill(b, [40, 16, 20, 220]);
    p.border(b, 2.0, [240, 112, 100, 255]);
    let t = if r.left > 0.0 {
        let s = r.left.ceil() as i32;
        format!("Dimmer raid · {left} of {} thieves left · {}:{:02} until they flee", r.total, s / 60, s % 60)
    } else {
        format!("The Dimmers are fleeing · {left} left")
    };
    p.centered(p.w * 0.5, b.y + 4.0, 20.0, &t, [255, 190, 170, 255]);
    let sub = if r.captain {
        "Madam Snuff leads them. Drive her off!"
    } else {
        "Stand by the Hearth: its fire burns them."
    };
    p.centered(p.w * 0.5, b.y + 26.0, 20.0, sub, [244, 234, 214, 255]);
    if loot > 0 {
        let s = format!("They carry {loot} of your things. Kill a thief to get your things back.");
        p.centered(p.w * 0.5, b.y + 48.0, 20.0, &s, [255, 208, 120, 255]);
    }
    b.y + b.h + 8.0
}

/// A ring on the tile being dug, how long it takes, and what is needed if it cannot be broken.
fn dig_ring(p: &mut Pen, v: &HudView) {
    let g = v.g;
    let held = g.player.held();
    let tool = match held {
        Some(s) => match item_def(s.id).kind.tool() {
            Some(t) => Some(t),
            None => return,
        },
        None => None,
    };
    let Some((x, y)) = g.dig_target(v.aim) else { return };
    let t = g.world.get(x, y);
    let d = tile_def(t);
    if d.hard <= 0.0 {
        return;
    }
    let c = v.cam.to_screen(vec2(x as f32 + 0.5, y as f32 + 0.5), v.win) / p.s;
    let size = v.cam.zoom * crate::gfx::scene::PX / p.s;
    let (power, ok) = d.power(tool);
    let done = g.world.damage.get(&(x, y)).copied().unwrap_or(0.0) / d.hard;
    let rad = size * 0.5 + 5.0;
    if ok && done > 0.0 {
        let n = 20;
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
            let q = c + vec2(a.cos(), a.sin()) * rad;
            let on = (i as f32) < done * n as f32;
            let col = if on { [255, 208, 120, 255] } else { [20, 14, 30, 150] };
            p.fill(rect(q.x - 2.0, q.y - 2.0, 4.0, 4.0), col);
        }
    }
    let (txt, col) = if ok {
        let secs = d.hard / (power * g.dig_speed()).max(0.01);
        let slow = tool.is_none_or(|t| t.0 != d.tool) && d.tool != crate::sim::db::Tool::Hand;
        let s = if slow {
            format!("{} · {secs:.1}s · faster with {}", d.label, lore::tool_words(d.tool))
        } else {
            format!("{} · {secs:.1}s", d.label)
        };
        (s, if slow { [230, 200, 160] } else { [244, 234, 214] })
    } else if d.tier > tool.map_or(0, |t| t.2) && tool.is_some_and(|t| t.0 == d.tool) {
        (
            format!(
                "{} · needs a stronger {} (tier {})",
                d.label,
                lore::tool_words(d.tool).trim_start_matches("a ").trim_start_matches("an "),
                d.tier
            ),
            BAD,
        )
    } else {
        (format!("{} · needs {}", d.label, lore::tool_words(d.tool)), BAD)
    };
    let w = p.width(&txt, 20.0);
    let ty = c.y + rad + 4.0;
    p.fill(rect(c.x - w * 0.5 - 6.0, ty, w + 12.0, 22.0), [16, 11, 28, 170]);
    p.centered(c.x, ty, 20.0, &txt, [col[0], col[1], col[2], 235]);
}

fn goals(p: &mut Pen, g: &Game) {
    if g.siege.is_some() {
        return;
    }
    for (i, q) in g.current_goals().iter().enumerate() {
        let y = 112.0 + i as f32 * 22.0;
        let c = if i == 0 { INK } else { [206, 196, 208] };
        let w = p.width(&q.text, 20.0);
        p.right(p.w - 32.0, y, 20.0, &q.text, c);
        p.border(rect(p.w - 26.0, y + 6.0, 10.0, 10.0), 2.0, [c[0], c[1], c[2], 255]);
        if p.hover(rect(p.w - 34.0 - w, y, w + 24.0, 22.0)) {
            p.tip(q.text.clone(), GOLD);
            p.tip(q.hint.clone(), INK);
        }
    }
    // The first goal teaches: show its hint until the basics are done.
    let early = g.goals.done.iter().filter(|d| **d).count() < 6;
    if early && let Some(q) = g.current_goals().first() {
        let n = g.current_goals().len() as f32;
        for (i, l) in p.wrap(&q.hint, 300.0, 20.0).iter().enumerate() {
            p.right(p.w - 16.0, 118.0 + n * 22.0 + i as f32 * 20.0, 20.0, l, GOLD);
        }
    }
}

fn siege(p: &mut Pen, v: &HudView) {
    let g = v.g;
    let mut y = raid(p, g, 16.0);
    if let Some(s) = &g.siege {
        let song = &g.songs[s.song];
        let w = 420.0;
        let x = (p.w - w) * 0.5;
        p.centered(p.w * 0.5, y - 4.0, 20.0, &format!("\"{}\"", song.title), [255, 226, 170, 255]);
        let k = s.progress / (s.need as f32 * crate::sim::siege::STROKE);
        p.bar(rect(x, y + 20.0, w, 18.0), k, if s.muffled { [130, 130, 150] } else { song.theme.color() });
        for i in 1..s.need {
            p.solid(rect(x + w * i as f32 / s.need as f32 - 1.0, y + 20.0, 2.0, 18.0), [20, 14, 30]);
        }
        y += 42.0;
        if s.muffled {
            p.centered(p.w * 0.5, y, 20.0, "The Hush is smothering the bell!", [255, 130, 120, 255]);
            y += 22.0;
        }
    }
    for m in g.mobs.iter().filter(|m| m.def().boss) {
        let d = m.def();
        let w = 360.0;
        p.bar(rect((p.w - w) * 0.5, y, w, 14.0), m.hp / d.hp, [206, 70, 90]);
        p.centered(p.w * 0.5, y + 14.0, 20.0, &d.label, [244, 200, 190, 255]);
        y += 38.0;
    }
    if g.mobs.iter().any(|m| m.def().ai == Ai::Listener) {
        p.centered(p.w * 0.5, y, 20.0, "The Listener is near. Stand still.", [214, 190, 240, 255]);
    }
}

fn toasts(p: &mut Pen, f: &Feed) {
    let mut y = 16.0 + 96.0;
    for t in f.toasts.iter().take(3) {
        let body = p.wrap(&t.body, 330.0, 20.0);
        let h = 30.0 + body.len() as f32 * 20.0;
        let a = fade(t.t, 5.5 + t.body.len() as f32 * 0.025);
        let x = 16.0 - (1.0 - (t.t * 6.0).min(1.0)) * 60.0;
        p.fill(rect(x, y, 354.0, h), [24, 18, 38, (a as f32 * 0.86) as u8]);
        p.fill(rect(x, y, 4.0, h), [t.color[0], t.color[1], t.color[2], a]);
        let title = p.clip(&t.title, 330.0);
        p.text_a(x + 14.0, y + 4.0, 20.0, &title, [t.color[0], t.color[1], t.color[2], a]);
        for (i, l) in body.iter().enumerate() {
            p.text_a(x + 14.0, y + 24.0 + i as f32 * 20.0, 20.0, l, [244, 234, 214, a]);
        }
        y += h + 8.0;
    }
}

/// Names and thoughts over Kin near the pointer, and markers for anyone in trouble.
fn kin_tags(p: &mut Pen, v: &HudView) {
    // Tags already placed, so neighbours stack instead of overlapping.
    let mut taken: Vec<Rect> = vec![];
    for k in &v.g.kin {
        let at = v.cam.to_screen(k.body.pos, v.win) / p.s;
        let on = at.x > 20.0 && at.x < p.w - 20.0 && at.y > 20.0 && at.y < p.h - 20.0;
        if k.downed > 0.0 {
            let c = at.clamp(Vec2::new(70.0, 110.0), Vec2::new(p.w - 70.0, p.h - 110.0));
            let y = if on { c.y - 66.0 } else { c.y };
            p.centered(c.x, y, 20.0, &format!("{} is down! {:.0}s", k.name, k.downed), [255, 120, 110, 255]);
            continue;
        }
        if !on {
            continue;
        }
        let near = v.aim.distance(k.body.center()) < 1.6;
        let (what, tag) = v.g.doing(k);
        if near {
            p.centered(at.x, at.y - 106.0, 20.0, &k.name, [255, 208, 120, 255]);
            p.centered(at.x, at.y - 86.0, 20.0, &what, [166, 224, 140, 255]);
            p.centered(at.x, at.y - 66.0, 20.0, &k.thought, [244, 234, 214, 255]);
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
            if matches!(k.task, Task::Chat(_)) && (v.g.tick / 40 + k.id as u64).is_multiple_of(3) {
                p.centered(r.x + w + 8.0, r.y - 2.0, 20.0, "♪", [255, 226, 170, 220]);
            }
        }
    }
}

fn plan_bar(p: &mut Pen, g: &Game, k: MarkKind, y: f32) {
    let held = g.player.held().filter(|s| item_def(s.id).tile.is_some());
    let build = match held {
        Some(s) => format!("2 Build {}", item_def(s.id).label),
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
        p.fill(rect(x, y, bw, 30.0), if on { [112, 76, 62, 240] } else { [34, 27, 50, 230] });
        p.border(rect(x, y, bw, 30.0), 2.0, if on { [255, 208, 120, 255] } else { [86, 70, 92, 255] });
        p.text(x + 12.0, y + 4.0, 20.0, &n, if on { INK } else { DIM });
        x += bw + 10.0;
    }
}

pub fn theme_list(t: &[Theme]) -> String {
    if t.is_empty() {
        return "any theme".into();
    }
    t.iter().map(|t| t.label()).collect::<Vec<_>>().join(" or ")
}
