//! What is always on screen while playing.
use super::pen::*;
use crate::gfx::renderer::Look;
use crate::gfx::scene::Camera;
use crate::sim::db::{Ai, Buff, ItemId, ItemKind, item_def, tile, tile_def};
use crate::sim::game::{Game, MarkKind};
use crate::sim::inv::HOTBAR;
use crate::sim::kin::Task;
use crate::sim::songs::Theme;
use glam::Vec2;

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
    match &d.kind {
        ItemKind::Pick { power, tier, .. } => {
            p.tip(format!("Pick · speed {power:.1} · hardness {tier}"), TEAL)
        }
        ItemKind::Blade { dmg, rate, .. } => {
            p.tip(format!("{dmg:.0} damage · {rate:.1} swings a second"), TEAL)
        }
        ItemKind::Bow { dmg, .. } => p.tip(format!("{dmg:.0} damage · needs arrows"), TEAL),
        ItemKind::Horn { dmg, .. } => p.tip(format!("{dmg:.0} damage through walls · very loud"), TEAL),
        ItemKind::Garb(a) => p.tip(format!("Garb · {a:.0} armour · right-click to wear"), TEAL),
        ItemKind::Charm(_) => p.tip("Charm · right-click to wear", TEAL),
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
        Buff::Sight => "Sight: ore shows through stone",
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
    if let Some(t) = &g.tide {
        p.right(x, 80.0, 20.0, &format!("Hush Tide · {:.0}s to dawnlight", t.left.max(0.0)), BAD);
    } else {
        let n = g.next_tide.saturating_sub(g.day);
        if n <= 1 {
            let s = if n == 0 { "The Hush rises tonight" } else { "The Hush rises tomorrow" };
            p.right(x, 80.0, 20.0, s, [200, 160, 226]);
        }
    }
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
    let mut y = 16.0;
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
        if near {
            p.centered(at.x, at.y - 84.0, 20.0, &k.name, [255, 208, 120, 255]);
            p.centered(at.x, at.y - 66.0, 20.0, &k.thought, [244, 234, 214, 255]);
        } else if matches!(k.task, Task::Chat(_)) && (v.g.tick / 40 + k.id as u64).is_multiple_of(3) {
            p.centered(at.x, at.y - 64.0, 20.0, "♪", [255, 226, 170, 220]);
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
