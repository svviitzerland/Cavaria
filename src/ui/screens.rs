//! Full panels: pack and crafting, the colony, Kin, seals, travel and map.
use super::almanac::place_icon;
use super::hud::item_tip;
use super::lore;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, Rgb, rect};
use super::theme as th;
use crate::gfx::renderer::Look;
use crate::sim::db::{BiomeId, ItemId, Station, biome_def, item_def, tile, tile_def};
use crate::sim::game::{Cmd, Game};
use crate::sim::inv::HOTBAR;
use crate::sim::world::{H, PlaceKind, R};
use glam::{Vec2, vec2};
use std::collections::HashSet;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Pack,
    /// Renown, perks, goals and rooms.
    Colony,
    Kin,
    /// A seal shrine.
    Seal,
    Travel,
    Map,
    Almanac,
    /// A Hold of another clan: trade, favours, hiring.
    Clan,
    /// A crafting station's own view.
    Station(Station),
}

#[derive(Default)]
pub struct Panels {
    pub open: Option<Screen>,
    pub(super) scroll: [f32; 4],
    /// Bag slot being carried by the pointer.
    carry: Option<usize>,
    /// The pack's right side shows the Stores instead of what hands can make.
    pub(super) show_stores: bool,
    pub kin: usize,
    map: MapView,
    /// Items ever seen this session, so their recipes stay listed.
    pub seen: HashSet<ItemId>,
    /// Search text for recipes and the Almanac, and whether it has the keyboard.
    pub search: String,
    pub focus: bool,
    /// Station view: the kind of thing shown, from `lore::CATS`, and the recipe on the work spot.
    pub(super) cat: usize,
    pub pick: Option<usize>,
    /// How many to make at a station: one, five or as many as possible.
    pub(super) qty: u8,
    /// A make under way, and the last thing made with when, for its little hop.
    pub making: Option<super::craft::Making>,
    pub(super) pop: Option<(ItemId, u32, f32)>,
    /// The hand recipe that refused a click, and when.
    pub(super) shake: Option<(usize, f32)>,
    /// Stroke of the work animation last sounded.
    pub(super) beat: u32,
    /// Recipes revealed so far, and those revealed but not yet looked at.
    pub(super) known: HashSet<usize>,
    pub fresh: HashSet<usize>,
    pub(super) primed: bool,
    /// Work strokes for the client to sound.
    pub strikes: Vec<(Station, u32)>,
    /// Kin panel page: 0 the colony, 1 newcomers.
    pub kin_tab: u8,
    /// Colony panel page: 0 rooms, 1 perks, 2 what the Kin plan.
    pub colony_tab: u8,
    /// Almanac page and the entry chosen on it.
    pub page: usize,
    pub(super) entry: usize,
    clan: super::clan::ClanView,
}

#[derive(Default)]
struct MapView {
    center: Vec2,
    zoom: f32,
    drag: Option<Vec2>,
    /// Runs of equal colour: x, y, length, colour; sorted by row.
    runs: Vec<(i32, i32, i32, Rgb)>,
    /// Country and cave names: x, y, text, whether it is a surface country.
    labels: Vec<(i32, i32, String, bool)>,
    built: f32,
}

impl Panels {
    pub fn show(&mut self, s: Screen) {
        self.open = Some(s);
        self.scroll = [0.0; 4];
        self.carry = None;
        self.map.built = -1.0;
        self.map.zoom = 0.0;
        self.focus = false;
        self.search.clear();
        self.entry = 0;
        self.making = None;
        self.pick = None;
        self.cat = 0;
    }
    /// A search box has the keyboard.
    pub fn typing(&self) -> bool {
        self.focus && matches!(self.open, Some(Screen::Almanac))
    }
    pub fn toggle(&mut self, s: Screen) {
        if self.open == Some(s) { self.open = None } else { self.show(s) }
    }

    pub fn draw(&mut self, p: &mut Pen, g: &Game) -> Vec<Cmd> {
        let Some(s) = self.open else { return vec![] };
        let mut out = vec![];
        p.over = true;
        p.fill(rect(0.0, 0.0, p.w, p.h), th::VEIL);
        match s {
            Screen::Pack => self.pack(p, g, &mut out),
            Screen::Colony => self.colony(p, g, &mut out),
            Screen::Kin => self.kin(p, g, &mut out),
            Screen::Seal => self.seal(p, g, &mut out),
            Screen::Travel => self.travel(p, g, &mut out),
            Screen::Map => self.map(p, g),
            Screen::Almanac => self.almanac(p, g),
            Screen::Clan => self.clan.draw(p, g, &mut out),
            Screen::Station(st) => self.station(p, g, st, &mut out),
        }
        tabs(p, self);
        out
    }

    fn pack(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let (w, h) = (1100.0f32.min(p.w - 40.0), 600.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.panel(f);
        let left = f.x + 22.0;
        p.title(f, "Pack");
        let sw = 44.0;
        let mut over_slot = false;
        for i in 0..g.player.bag.0.len() {
            let (c, r) = ((i % HOTBAR) as f32, (i / HOTBAR) as f32);
            let y = f.y + 66.0 + r * (sw + 4.0) + if i >= HOTBAR { 8.0 } else { 0.0 };
            let cell = rect(left + c * (sw + 4.0), y, sw, sw);
            let it = g.player.bag.0[i].map(|s| (s.id, s.n));
            let h = p.slot(cell, it, i == g.player.sel, self.carry == Some(i));
            over_slot |= h;
            if h && let Some((id, _)) = it {
                item_tip(p, id);
            }
            if h && p.p.click {
                match self.carry.take() {
                    Some(a) if a != i => out.push(Cmd::Swap(a, i)),
                    Some(_) => {}
                    None if it.is_some() => self.carry = Some(i),
                    None => {}
                }
                p.clicked = Some(true);
            } else if h && p.p.rclick && it.is_some() {
                out.push(Cmd::Equip(i));
            }
        }
        // Worn things.
        let y = f.y + 284.0;
        p.text(left, y, 20.0, "Worn", DIM);
        for i in 0..4 {
            let id = if i == 0 { g.player.garb } else { g.player.charms[i - 1] };
            let cell = rect(left + i as f32 * (sw + 4.0), y + 24.0, sw, sw);
            let h = p.slot(cell, id.map(|i| (i, 1)), false, false);
            if h {
                match id {
                    Some(id) => item_tip(p, id),
                    None => p.tip(
                        if i == 0 {
                            "Garb: right-click one in your pack"
                        } else {
                            "Charm: right-click one in your pack"
                        },
                        DIM,
                    ),
                }
                if (p.p.click || p.p.rclick) && id.is_some() {
                    out.push(Cmd::Unequip(i));
                }
            }
        }
        p.text(left + 210.0, y + 26.0, 20.0, &format!("Armour {:.0}", g.player.defence()), INK);
        p.text(left + 210.0, y + 46.0, 20.0, &format!("Health {:.0}", g.max_hp()), INK);

        let near = g.at_stores();
        let b = rect(left, y + 80.0, 232.0, 32.0);
        if p.button(b, "Store materials", near) {
            out.push(Cmd::Deposit);
        }
        if p.hover(b) {
            p.tip(
                if near {
                    "Puts your materials in the Kin's Stores. Crafting uses them too."
                } else {
                    "Stores are reachable at the first campfire, in storerooms and at Waystones."
                },
                INK,
            );
        }
        let d = rect(left + 240.0, y + 80.0, 232.0, 32.0);
        if p.button(d, "Drop", self.carry.is_some())
            && let Some(i) = self.carry.take()
        {
            out.push(Cmd::DropSlot(i));
        }
        if p.hover(d) {
            p.tip("Click to carry and place. Right-click to wear. Number keys choose what you hold.", INK);
        }
        let card = rect(left, y + 124.0, 472.0, f.y + f.h - 18.0 - (y + 124.0));
        self.next_step(p, g, card);
        if let Some(i) = self.carry {
            if let Some(s) = g.player.bag.0[i] {
                let at = p.p.at;
                p.sprite(
                    p.at.items[s.id as usize],
                    rect(at.x - 16.0, at.y - 16.0, 32.0, 32.0),
                    Look::default(),
                );
                p.tip.clear();
            }
            if p.p.click && !over_slot && !f.has(p.p.at) {
                self.carry = None;
                out.push(Cmd::DropSlot(i));
            }
        }

        let rx = left + 494.0;
        let rw = f.x + f.w - rx - 20.0;
        for (i, n) in ["Hands", "Stores"].into_iter().enumerate() {
            let on = self.show_stores == (i == 1);
            let r = rect(rx + i as f32 * 112.0, f.y + 16.0, 104.0, 34.0);
            if p.chip(r, n, on) {
                self.show_stores = i == 1;
                self.scroll[0] = 0.0;
            }
        }
        let view = rect(rx, f.y + 62.0, rw, f.h - 82.0);
        if self.show_stores {
            self.stores(p, g, view, near, out);
        } else {
            self.pouch(p, g, view, out);
        }
    }

    fn stores(&mut self, p: &mut Pen, g: &Game, v: Rect, near: bool, out: &mut Vec<Cmd>) {
        let food = g.food_days();
        let c = if food < 1.5 { BAD } else { GOOD };
        p.text(v.x, v.y, 20.0, &format!("Food for about {food:.1} days"), c);
        let v = rect(v.x, v.y + 28.0, v.w, v.h - 28.0);
        let cols = ((v.w - 10.0) / 52.0).floor() as usize;
        let list: Vec<_> = g.stores.iter().collect();
        let rows = list.len().div_ceil(cols.max(1));
        let mut sc = self.scroll[0];
        p.scroll(v, rows as f32 * 52.0, &mut sc);
        self.scroll[0] = sc;
        for (i, (id, n)) in list.into_iter().enumerate() {
            let r = rect(v.x + (i % cols) as f32 * 52.0, v.y + (i / cols) as f32 * 52.0 - sc, 48.0, 48.0);
            if r.y < v.y - 1.0 || r.y + r.h > v.y + v.h + 1.0 {
                continue;
            }
            if p.slot(r, Some((id, n)), false, false) {
                item_tip(p, id);
                p.tip(
                    if near { "Click to take a stack. Shift for one." } else { "Out of reach from here." },
                    DIM,
                );
                if p.p.click && near {
                    out.push(Cmd::Withdraw(id, if p.p.shift { 1 } else { item_def(id).stack }));
                }
            }
        }
    }

    fn travel(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let f = rect((p.w - 520.0) * 0.5, (p.h - 460.0) * 0.5, 520.0, 460.0);
        p.panel(f);
        p.title(f, "Where to?");
        let y = p.para(
            f.x + 22.0,
            f.y + 70.0,
            476.0,
            "Hold H to go home. From home you and your company can go to any Waystone, open seal or outpost.",
            DIM,
        );
        let list = g.destinations();
        if list.is_empty() {
            p.para(
                f.x + 22.0,
                y + 16.0,
                476.0,
                "Nowhere yet. Craft a Waystone and leave it somewhere deep, or build a home down there.",
                INK,
            );
        }
        let v = rect(f.x + 22.0, y + 12.0, 476.0, f.y + f.h - y - 30.0);
        let mut sc = self.scroll[0];
        p.scroll(v, list.len() as f32 * 42.0, &mut sc);
        self.scroll[0] = sc;
        for (i, (n, x, wy)) in list.into_iter().enumerate() {
            let y = v.y + i as f32 * 42.0 - sc;
            if y < v.y - 1.0 || y + 42.0 > v.y + v.h + 1.0 {
                continue;
            }
            if p.button(rect(v.x, y, v.w - 12.0, 36.0), &n, true) {
                out.push(Cmd::Travel(x, wy));
                self.open = None;
            }
        }
    }

    fn map(&mut self, p: &mut Pen, g: &Game) {
        let f = rect(30.0, 64.0, p.w - 60.0, p.h - 94.0);
        p.panel(f);
        let m = &mut self.map;
        if m.built < 0.0 {
            m.built = 1.0;
            m.runs.clear();
            m.labels.clear();
            // Every region ever visited, folded away or not, in runs of one colour.
            let runs = &mut m.runs;
            let layers = g.world.layers.len();
            // Per region: highest ground seen, and how much of each layer has been seen.
            let mut seen: Vec<(i32, i32, Vec<u32>)> = vec![];
            for r in g.world.known_regions() {
                let mut top = i32::MAX;
                let mut per = vec![0u32; layers];
                g.world.survey(r, |x, y, t, wall, (l, lava), sky| {
                    if !sky {
                        top = top.min(y);
                        per[g.world.layer_index(y)] += 1;
                    }
                    let c = if l > 30 {
                        if lava { [240, 120, 40] } else { [58, 116, 168] }
                    } else if t != tile::AIR {
                        tile_def(t).color
                    } else if wall != 0 {
                        tile_def(wall).color.map(|c| c / 4 + 8)
                    } else if sky {
                        [74, 110, 150]
                    } else {
                        [22, 17, 14]
                    };
                    // Tiles come row by row, so runs are joined as they arrive.
                    match runs.last_mut() {
                        Some(r) if r.1 == y && r.0 + r.2 == x && r.3 == c => r.2 += 1,
                        _ => runs.push((x, y, 1, c)),
                    }
                });
                seen.push((r, top, per));
            }
            // Name each country once along the surface, and each cave layer once per stretch.
            let mid = |r: i32| r * R + R / 2;
            let mut last: Option<(String, i32, i32, i32)> = None;
            let flush = |l: &mut Option<(String, i32, i32, i32)>, out: &mut Vec<(i32, i32, String, bool)>| {
                if let Some((n, a, b, y)) = l.take() {
                    out.push((i32::midpoint(a, b), y, n, true));
                }
            };
            for (r, top, _) in seen.iter().filter(|s| s.1 < i32::MAX) {
                let n = format!("The {}", lore::climate_name(g.world.climate_at(mid(*r))));
                match &mut last {
                    Some((ln, _, b, y)) if *ln == n && *b + R == mid(*r) => {
                        *b = mid(*r);
                        *y = (*y).min(*top);
                    }
                    _ => {
                        flush(&mut last, &mut m.labels);
                        last = Some((n, mid(*r), mid(*r), *top));
                    }
                }
            }
            flush(&mut last, &mut m.labels);
            for (li, l) in g.world.layers.iter().enumerate().skip(1) {
                let y = i32::midpoint(l.top, l.bottom);
                let mut prev: Option<(i32, BiomeId)> = None;
                for (r, _, per) in &seen {
                    if per.get(li).copied().unwrap_or(0) < 40 {
                        prev = None;
                        continue;
                    }
                    let b = g.world.biome_at(mid(*r), y);
                    if prev.is_some_and(|p| p.1 == b && p.0 + 1 == *r) {
                        prev = Some((*r, b));
                        continue;
                    }
                    prev = Some((*r, b));
                    m.labels.push((mid(*r), y, biome_def(b).label.clone(), false));
                }
            }
            m.runs.sort_unstable_by_key(|r| (r.1, r.0));
        }
        if m.zoom == 0.0 {
            m.zoom = 4.0;
            m.center = g.player.body.pos;
        }
        let z0 = m.zoom;
        if p.p.wheel != 0.0 {
            m.zoom = (m.zoom * 1.15f32.powf(p.p.wheel)).clamp(0.9, 10.0);
            let d = (p.p.at - f.center()) * (1.0 / z0 - 1.0 / m.zoom);
            m.center += d;
        }
        if p.p.down && f.has(p.p.at) {
            if let Some(l) = m.drag {
                m.center -= (p.p.at - l) / m.zoom;
            }
            m.drag = Some(p.p.at);
        } else {
            m.drag = None;
        }
        m.center.y = m.center.y.clamp(0.0, H as f32);
        let (z, c) = (m.zoom, f.center());
        let i = f.inset(4.0);
        let tl = m.center - vec2(i.w, i.h) * 0.5 / z;
        let to = |v: Vec2| c + (v - m.center) * z;
        let (y0, y1) = (tl.y.floor() as i32, (tl.y + i.h / z) as i32);
        let (x0, x1) = (tl.x.floor() as i32, (tl.x + i.w / z) as i32 + 1);
        // Rows are sorted, so only the visible band is walked.
        let a = m.runs.partition_point(|r| r.1 < y0);
        let b = m.runs.partition_point(|r| r.1 <= y1);
        for (x, y, n, col) in &m.runs[a..b] {
            if x + n < x0 || *x > x1 {
                continue;
            }
            let a = to(vec2(*x as f32, *y as f32));
            let b = to(vec2(*x as f32 + *n as f32, *y as f32 + 1.0));
            let (ax, ay) = (a.x.max(i.x), a.y.max(i.y));
            let (bx, by) = (b.x.min(i.x + i.w), b.y.min(i.y + i.h));
            if bx > ax && by > ay {
                p.solid(rect(ax, ay, bx - ax, by - ay), *col);
            }
        }
        for (x, y, t, top) in &m.labels {
            let a = to(vec2(*x as f32, *y as f32 - if *top { 8.0 } else { 0.0 }));
            let w = p.width(t, 20.0);
            if i.inset(24.0).has(a) && a.x - w * 0.5 > i.x && a.x + w * 0.5 < i.x + i.w {
                let c = if *top { [255, 236, 190, 200] } else { [214, 204, 230, 150] };
                p.centered(a.x, a.y - 10.0, 20.0, t, c);
            }
        }
        let mut hovered = None;
        for q in g.world.places.iter().filter(|q| q.found) {
            let a = to(vec2(q.x as f32, q.y as f32));
            if !i.inset(20.0).has(a) {
                continue;
            }
            let big =
                matches!(q.kind, PlaceKind::Seal | PlaceKind::LastSeal | PlaceKind::Hold | PlaceKind::Warren);
            place_icon(p, a, q.kind, if big { 2.0 } else { 1.5 });
            let w = p.width(&q.name, 20.0) * 0.5;
            let room = a.y > i.y + 80.0 && a.y < i.y + i.h - 66.0 && a.x - w > i.x && a.x + w < i.x + i.w;
            if p.p.at.distance(a) < 12.0 {
                hovered = Some(q);
            } else if room && (z > 2.4 || big && z > 1.4) {
                p.centered(a.x, a.y + 10.0, 20.0, &q.name, [244, 234, 214, 220]);
            }
        }
        if let Some(q) = hovered {
            let (k, t) = lore::place_text(q.kind);
            p.tip(q.name.clone(), GOLD);
            p.tip(k, lore::place_color(q.kind));
            p.tip(t, INK);
        }
        for k in &g.kin {
            let a = to(k.body.pos);
            if i.has(a) {
                p.solid(rect(a.x - 2.0, a.y - 4.0, 4.0, 4.0), super::pen::TEAL);
            }
        }
        {
            let (t, v, c) = ("You", g.player.body.pos, [255, 255, 255]);
            let a = to(v);
            if i.inset(16.0).has(a) {
                p.solid(rect(a.x - 3.0, a.y - 6.0, 6.0, 6.0), c);
                p.centered(a.x, a.y - 28.0, 20.0, t, [c[0], c[1], c[2], 255]);
            }
        }
        p.fill(rect(i.x, i.y, i.w, 72.0), th::a(th::PANEL, 215));
        p.fill(rect(i.x, i.y + i.h - 32.0, i.w, 32.0), th::a(th::PANEL, 215));
        let (omen, text) = g.world.omen.text();
        p.text(f.x + 20.0, f.y + 12.0, 30.0, &g.world.name, GOLD);
        p.text(f.x + 20.0, f.y + 44.0, 20.0, &format!("{omen}: {text}"), DIM);
        p.text(f.x + 16.0, f.y + f.h - 30.0, 20.0, "Drag to move. Scroll to zoom. Teal dots are Kin.", DIM);
        // Legend.
        let mut x = f.x + f.w - 16.0;
        for k in [
            PlaceKind::Hearth,
            PlaceKind::Seal,
            PlaceKind::Hold,
            PlaceKind::Warren,
            PlaceKind::Hut,
            PlaceKind::Lake,
            PlaceKind::Vault,
            PlaceKind::Gallery,
        ] {
            let n = lore::place_text(k).0;
            let n = if k == PlaceKind::Gallery {
                "Other"
            } else if k == PlaceKind::Warren {
                "Warren"
            } else {
                n
            };
            let w = p.width(n, 20.0);
            x -= w;
            p.text(x, f.y + f.h - 30.0, 20.0, n, INK);
            place_icon(p, vec2(x - 12.0, f.y + f.h - 19.0), k, 1.5);
            x -= 34.0;
        }
    }
}

/// The row of tabs above every panel, joined into one strip.
fn tabs(p: &mut Pen, s: &mut Panels) {
    let all = [
        (Screen::Pack, "Pack", "C"),
        (Screen::Colony, "Colony", "T"),
        (Screen::Kin, "Kin", "K"),
        (Screen::Map, "Map", "M"),
        (Screen::Almanac, "Almanac", "L"),
    ];
    let w = 112.0;
    let mut x = ((p.w - all.len() as f32 * w) * 0.5).round();
    p.fill(rect(x - 4.0, 12.0, all.len() as f32 * w + 8.0, 40.0), th::a(th::OUTLINE, 200));
    for (k, n, key) in all {
        let on = s.open == Some(k);
        if p.tab(rect(x, 16.0, w - 2.0, 32.0), n, key, on) && !on {
            s.show(k);
        }
        x += w;
    }
}
