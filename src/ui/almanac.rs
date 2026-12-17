//! The Almanac (L): the game's own wiki. Every answer is here, worked out from the same data the
//! rules use, so nobody has to leave the game to find out how something works.
use super::hud::{forecast, item_tip};
use super::lore::{self, CATS, PLACE_KINDS, category, place_color, place_text, sources};
use super::menu::CONTROLS;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, Rgb, TEAL, rect};
use super::screens::Panels;
use crate::gfx::renderer::Look;
use crate::sim::db::{Ai, BiomeId, CreatureDef, ItemId, ItemKind, Trick, When, db, item_def};
use crate::sim::game::Game;
use crate::sim::world::PlaceKind;
use glam::Vec2;
use std::fmt::Write as _;

pub const PAGES: [&str; 6] = ["Getting Started", "Items", "Creatures", "Places", "Dangers", "Controls"];

const START: [(&str, &str); 7] = [
    (
        "How do I make a workbench?",
        "Hold the left mouse button on a tree: bare hands are enough for the first Wood. Open the Pack (C). 1 Wood makes 2 Planks, by hand. 10 Planks make a Workbench. Choose it on the hotbar and click the ground near the Hearth, then stand close to it to make a Wooden Pick. The Next step card in the Pack always shows what to do now.",
    ),
    (
        "How do I get more people?",
        "Open the Kin panel (K) and its Newcomers page. Three wanderers pass by every morning, each good at something. Invite one when there is a free bed near the Hearth, 15 food in the Stores and room in the choir; the page ticks off each. Silk Cocoons deep underground hold people to cut free with E, and every bell you ring makes room for two more.",
    ),
    (
        "When do the villains come, and what do they do?",
        "The Dimmers, thieves who hate light, first raid on the afternoon of Day 2 and then about every 3 days. They run to the Stores, grab what they can and flee. Kill a thief to get its loot back. Madam Snuff leads every third raid from the fourth on. The Hush rises on night 3 and every 4th night after: shadows that come for the Hearth and drain colour and voice. The top-right corner always says when the next of each comes.",
    ),
    (
        "How do I command the Kin?",
        "Press K. Each Kin has a row of job cells (Dig, Build, Farm, Cook, Wood): click to cycle off, low, normal, high. A role button sets them all at once, and Guards patrol instead. Mark digging and building with B; whoever has those jobs does it. Hand them tools, weapons and garb with \"Give what I'm holding\". The panel says what each is doing and why someone is idle. Up to three can follow you, and Rally calls everyone home.",
    ),
    (
        "Where do I find things?",
        "Every recipe in the Pack lists what is missing and where each part comes from. The Items page here knows every item: how to get it and what it is for. Press Q underground: ore answers your Call and glows.",
    ),
    (
        "Songs and bells",
        "What really happens becomes a Deed. At the Hearth (E), weave up to three Deeds into a song. Songs kept in heart lend power to you and the Kin. A strong enough song, sung at an old bell while you hold off the Hush, rings it: the layer below wakes, with richer veins, and two more Kin can live with you.",
    ),
    (
        "The Stir",
        "Noise underground raises the Stir bar. When it is high, things come looking, and the Listener hunts by ear: stand still. Quiet lets it settle.",
    ),
];

const DANGERS: [(&str, &str); 5] = [
    (
        "Dimmer raids",
        "Start on Day 2 in the afternoon, then come about every 3 days, never on a Hush night. A horn sounds and you hear from which side. They walk to the Hearth, take up to a quarter of a pile from the Stores and run; a raid lasts about two minutes. Kill a thief before it gets away to win back what it carried. The Hearth fire burns raiders that come close, harder for each Kin standing by it. Raids grow as days pass and bells ring; emptying Dimmer Warrens makes them smaller.",
    ),
    (
        "Hush Tides",
        "Start on night 3 and come every 4 nights (every 3 under the Thin Veil). A gong warns you at dusk. Hushlings and Mufflers come for the Hearth and anyone in the dark; the Hush drains colour and takes voices, and the muted cannot sing. Gather at the Hearth with light, walls and company, keep songs in heart, and hold until dawnlight.",
    ),
    (
        "Madam Snuff",
        "The Dimmers' captain, tall and fast. She leads every third raid from the fourth one on. Twice she slips away when badly hurt, laughing, and comes back tougher. The third time she falls for good and leaves her Snuffer's Hook, a fine blade.",
    ),
    (
        "Defences",
        "Bolt Posts shoot raiders and beasts by themselves, using arrows from the Stores. Spike Traps hurt whatever walks over them. Bulwark blocks take raiders a long time to break; doors hold them a while. Chatterstones draw anything that hunts by ear. Give Guards a bow or blade: they patrol and stand in front. Light keeps the Hush back. Rally (K) brings everyone to the fire.",
    ),
    (
        "The deep",
        "Wardens guard the old bells. Lures made from rare things call great beasts on the surface. The further down, the harder the stone and the stronger what lives there.",
    ),
];

/// Draws a small icon for a kind of place, centred on `c`.
pub fn place_icon(p: &mut Pen, c: Vec2, k: PlaceKind, s: f32) {
    let col = place_color(k);
    let dark = [24, 18, 38];
    let r = |x: f32, y: f32, w: f32, h: f32| rect(c.x + x * s, c.y + y * s, w * s, h * s);
    p.solid(r(-4.0, -4.0, 8.0, 8.0), dark);
    match k {
        PlaceKind::Bell | PlaceKind::Heartbell => {
            p.solid(r(-1.5, -3.5, 3.0, 1.0), col);
            p.solid(r(-2.5, -2.5, 5.0, 3.0), col);
            p.solid(r(-3.5, 0.5, 7.0, 1.5), col);
            p.solid(r(-0.5, 2.0, 1.0, 1.0), col);
        }
        PlaceKind::Hold | PlaceKind::Hut => {
            p.solid(r(-0.5, -3.5, 1.0, 1.0), col);
            p.solid(r(-1.5, -2.5, 3.0, 1.0), col);
            p.solid(r(-2.5, -1.5, 5.0, 1.0), col);
            p.solid(r(-2.0, -0.5, 4.0, 3.5), col);
            p.solid(r(-0.5, 1.0, 1.0, 2.0), dark);
        }
        PlaceKind::Warren => {
            p.solid(r(-3.5, -0.5, 7.0, 3.5), col);
            p.solid(r(-2.5, -2.0, 5.0, 1.5), col);
            p.solid(r(-1.0, 0.5, 2.0, 2.5), dark);
        }
        PlaceKind::Hearth => {
            p.solid(r(-2.0, -1.0, 4.0, 4.0), col);
            p.solid(r(-1.0, -3.0, 2.0, 2.0), [255, 230, 140]);
        }
        PlaceKind::Lake => {
            p.solid(r(-3.5, -1.0, 7.0, 3.5), col);
            p.solid(r(-2.0, -1.0, 1.5, 1.0), [200, 230, 255]);
        }
        PlaceKind::Vault | PlaceKind::Camp => {
            p.solid(r(-3.0, -2.0, 6.0, 5.0), col);
            p.solid(r(-3.0, -0.5, 6.0, 1.0), dark);
            p.solid(r(-0.5, -0.5, 1.0, 2.0), [255, 240, 190]);
        }
        _ => {
            p.solid(r(-0.5, -3.0, 1.0, 6.0), col);
            p.solid(r(-3.0, -0.5, 6.0, 1.0), col);
            p.solid(r(-1.5, -1.5, 3.0, 3.0), col);
        }
    }
}

/// Where a creature lives or comes from, in words.
fn habitat(c: &CreatureDef) -> String {
    let when = match c.when {
        When::Day => ", by day",
        When::Night => ", at night",
        When::Any => "",
    };
    if !c.biomes.is_empty() {
        let mut s = lore::biome_names(&c.biomes);
        if c.biomes.contains(&BiomeId::Surface) && !c.climates.is_empty() {
            let cl: Vec<&str> = c.climates.iter().map(|c| lore::climate_name(*c)).collect();
            let _ = write!(s, " (the {})", cl.join(" and the "));
        }
        return s + when;
    }
    let lure =
        db().items.iter().find(|i| matches!(&i.kind, ItemKind::Use(Trick::Lure(n, _)) if *n == c.name));
    match (c.ai, lure) {
        (_, Some(l)) => format!("Called with a {}", l.label),
        (Ai::Raider, _) => "Comes with Dimmer raids".into(),
        (Ai::Hush, _) => "Comes with Hush Tides".into(),
        (Ai::Listener, _) => "Comes when the Stir runs high".into(),
        (Ai::Warden, _) => "Guards an old bell".into(),
        _ => "Somewhere deep".into(),
    }
}
fn temper(c: &CreatureDef) -> &'static str {
    match c.ai {
        Ai::Graze => "Peaceful. Food and hide.",
        Ai::Boar => "Peaceful until struck. Then it charges.",
        Ai::Raider => "A thief. Robs the Stores and runs.",
        Ai::Hush => "Drains colour and voice. Hates light.",
        Ai::Listener => "Hunts by ear. Stand still.",
        Ai::Warden => "A great beast. Bring friends and songs.",
        Ai::Caster => "Hostile. Casts from a distance.",
        Ai::Swim => "Lives in water.",
        Ai::Ghost => "Hostile. Passes through walls.",
        _ => "Hostile.",
    }
}

impl Panels {
    pub(super) fn almanac(&mut self, p: &mut Pen, g: &Game) {
        let (w, h) = (1140.0f32.min(p.w - 40.0), 620.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.panel(f);
        p.text(f.x + 20.0, f.y + 10.0, 40.0, "Almanac", GOLD);
        for (i, n) in PAGES.iter().enumerate() {
            if p.chip(rect(f.x + 20.0, f.y + 66.0 + i as f32 * 42.0, 190.0, 34.0), n, self.page == i) {
                self.page = i;
                self.entry = 0;
                self.scroll = [0.0; 4];
            }
        }
        p.para(
            f.x + 20.0,
            f.y + 330.0,
            190.0,
            "Everything about this world, worked out from its own rules.",
            DIM,
        );
        let v = rect(f.x + 230.0, f.y + 18.0, f.w - 250.0, f.h - 36.0);
        match self.page {
            0 => self.doc(p, v, &START, &[]),
            1 => self.items(p, g, v),
            2 => self.creatures(p, v),
            3 => self.places(p, g, v),
            4 => {
                let live: Vec<(String, Rgb)> = forecast(g).into_iter().map(|(t, c, _)| (t, c)).collect();
                self.doc(p, v, &DANGERS, &live);
            }
            _ => {
                p.text(v.x, v.y, 30.0, "Controls", GOLD);
                for (i, (k, d)) in CONTROLS.iter().enumerate() {
                    let y = v.y + 46.0 + i as f32 * 26.0;
                    p.text(v.x, y, 20.0, k, TEAL);
                    p.text(v.x + 180.0, y, 20.0, d, INK);
                }
            }
        }
    }

    /// Headed paragraphs, scrolled.
    fn doc(&mut self, p: &mut Pen, v: Rect, parts: &[(&str, &str)], live: &[(String, Rgb)]) {
        let mut rows: Vec<(String, Rgb, f32)> = vec![];
        for (t, c) in live {
            rows.push((t.clone(), *c, 20.0));
        }
        if !live.is_empty() {
            rows.push((String::new(), INK, 10.0));
        }
        for (h, b) in parts {
            rows.push((h.to_string(), GOLD, 30.0));
            rows.extend(p.wrap(b, v.w - 24.0, 20.0).into_iter().map(|l| (l, INK, 20.0)));
            rows.push((String::new(), INK, 14.0));
        }
        let total: f32 = rows.iter().map(|r| if r.2 > 20.0 { 34.0 } else { r.2 }).sum();
        let mut sc = self.scroll[1];
        p.scroll(v, total, &mut sc);
        self.scroll[1] = sc;
        let mut y = v.y - sc;
        for (t, c, pt) in rows {
            let hgt = if pt > 20.0 { 34.0 } else { pt };
            if y >= v.y - 1.0 && y + hgt <= v.y + v.h + 1.0 && !t.is_empty() {
                p.text(v.x, y, pt.min(30.0), &t, c);
            }
            y += hgt;
        }
    }

    /// A list on the left with a search box; returns the list view and the detail box.
    fn split(&mut self, p: &mut Pen, v: Rect, hint: &str) -> (Rect, Rect) {
        let lw = 320.0;
        let before = self.search.clone();
        p.field(rect(v.x, v.y, lw - 10.0, 34.0), &self.search, hint, &mut self.focus);
        if before != self.search {
            self.scroll[0] = 0.0;
            self.entry = 0;
        }
        (rect(v.x, v.y + 44.0, lw, v.h - 44.0), rect(v.x + lw + 10.0, v.y, v.w - lw - 10.0, v.h))
    }
    fn list_rows(&mut self, p: &mut Pen, lv: Rect, rows: &[(Option<ItemId>, String, Rgb)]) {
        let rh = 32.0;
        let mut sc = self.scroll[0];
        p.scroll(lv, rows.len() as f32 * rh, &mut sc);
        self.scroll[0] = sc;
        self.entry = self.entry.min(rows.len().saturating_sub(1));
        for (i, (icon, name, c)) in rows.iter().enumerate() {
            let y = lv.y + i as f32 * rh - sc;
            if y < lv.y - 1.0 || y + rh > lv.y + lv.h + 1.0 {
                continue;
            }
            let r = rect(lv.x, y, lv.w - 14.0, rh - 2.0);
            let (h, clk) = p.hit(r);
            if clk {
                self.entry = i;
            }
            let sel = self.entry == i;
            p.fill(
                r,
                if sel {
                    [74, 54, 68, 255]
                } else if h {
                    [56, 44, 70, 255]
                } else {
                    [36, 29, 52, 255]
                },
            );
            let mut x = r.x + 8.0;
            if let Some(id) = icon {
                p.sprite(p.at.items[*id as usize], rect(x, r.y + 3.0, 24.0, 24.0), Look::default());
                x += 32.0;
            }
            let n = p.clip(name, r.x + r.w - x - 6.0);
            p.text(x, r.y + 4.0, 20.0, &n, *c);
        }
    }

    fn items(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let (lv, dv) = self.split(p, v, "Search items…");
        let q = self.search.trim().to_lowercase();
        let mut ids: Vec<ItemId> = (0..db().items.len() as ItemId)
            .filter(|i| q.is_empty() || item_def(*i).label.to_lowercase().contains(&q))
            .collect();
        ids.sort_by_key(|i| (category(*i), item_def(*i).label.clone()));
        let rows: Vec<_> = ids.iter().map(|i| (Some(*i), item_def(*i).label.clone(), INK)).collect();
        self.list_rows(p, lv, &rows);
        let Some(&id) = ids.get(self.entry) else {
            p.text(dv.x + 10.0, dv.y + 10.0, 20.0, "Nothing by that name.", DIM);
            return;
        };
        let d = item_def(id);
        p.fill(dv, [30, 23, 44, 255]);
        let (x, w) = (dv.x + 16.0, dv.w - 32.0);
        p.sprite(p.at.items[id as usize], rect(x, dv.y + 14.0, 48.0, 48.0), Look::default());
        p.text(x + 62.0, dv.y + 12.0, 30.0, &d.label, GOLD);
        let have = g.player.bag.count(id) + g.stores.get(id);
        p.text(x + 62.0, dv.y + 44.0, 20.0, &format!("{} · you have {have}", CATS[category(id)]), DIM);
        let ic = rect(x, dv.y + 14.0, 48.0, 48.0);
        if p.hover(ic) {
            item_tip(p, id);
        }
        let mut y = p.para(x, dv.y + 76.0, w, &d.desc, INK) + 10.0;
        if let Some((t, _, tier)) = d.kind.tool() {
            for l in lore::tool_lines(t, tier) {
                y = p.para(x, y, w, &l, TEAL);
            }
            y += 10.0;
        }
        p.text(x, y, 20.0, "How to get it", GOLD);
        y += 22.0;
        for s in sources(id) {
            y = p.para(x + 12.0, y, w - 12.0, &format!("• {s}"), INK);
        }
        let uses = lore::uses(id);
        if !uses.is_empty() {
            y += 10.0;
            p.text(x, y, 20.0, "Used to make", GOLD);
            y += 22.0;
            let mut cx = x + 12.0;
            for u in uses {
                let n = &item_def(u).label;
                let tw = p.width(n, 20.0) + 36.0;
                if cx + tw > x + w {
                    cx = x + 12.0;
                    y += 26.0;
                }
                if y + 24.0 > dv.y + dv.h {
                    break;
                }
                p.sprite(p.at.items[u as usize], rect(cx, y, 22.0, 22.0), Look::default());
                p.text(cx + 26.0, y, 20.0, n, INK);
                if p.hover(rect(cx, y, tw, 24.0)) {
                    item_tip(p, u);
                }
                cx += tw + 8.0;
            }
        }
    }

    fn creatures(&mut self, p: &mut Pen, v: Rect) {
        let (lv, dv) = self.split(p, v, "Search creatures…");
        let q = self.search.trim().to_lowercase();
        let all: Vec<&CreatureDef> =
            db().creatures.iter().filter(|c| q.is_empty() || c.label.to_lowercase().contains(&q)).collect();
        let rows: Vec<_> = all
            .iter()
            .map(|c| {
                let col = match c.ai {
                    Ai::Graze | Ai::Boar => GOOD,
                    Ai::Warden | Ai::Listener => GOLD,
                    Ai::Raider | Ai::Hush => BAD,
                    _ => INK,
                };
                (None, c.label.clone(), col)
            })
            .collect();
        self.list_rows(p, lv, &rows);
        let Some(c) = all.get(self.entry) else { return };
        p.fill(dv, [30, 23, 44, 255]);
        let (x, w) = (dv.x + 16.0, dv.w - 32.0);
        p.text(x, dv.y + 12.0, 30.0, &c.label, GOLD);
        let mut y = dv.y + 52.0;
        for (h, t, col) in [
            ("Where", habitat(c), INK),
            ("Nature", temper(c).to_string(), INK),
            (
                "Strength",
                format!("{:.0} health · {:.0} damage · hears from {:.0} tiles", c.hp, c.dmg, c.hear),
                INK,
            ),
        ] {
            p.text(x, y, 20.0, h, DIM);
            y = p.para(x + 100.0, y, w - 100.0, &t, col) + 6.0;
        }
        y += 6.0;
        p.text(x, y, 20.0, "Drops", GOLD);
        y += 24.0;
        for (id, n, chance) in &c.drop_ids {
            p.sprite(p.at.items[*id as usize], rect(x, y, 22.0, 22.0), Look::default());
            let t = format!("{n} {} · {:.0}%", item_def(*id).label, chance * 100.0);
            p.text(x + 30.0, y, 20.0, &t, INK);
            if p.hover(rect(x, y, w, 24.0)) {
                item_tip(p, *id);
            }
            y += 26.0;
        }
    }

    fn places(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let mut sc = self.scroll[1];
        let rh = 78.0;
        p.scroll(v, PLACE_KINDS.len() as f32 * rh, &mut sc);
        self.scroll[1] = sc;
        for (i, k) in PLACE_KINDS.iter().enumerate() {
            let y = v.y + i as f32 * rh - sc;
            if y < v.y - 1.0 || y + rh > v.y + v.h + 1.0 {
                continue;
            }
            let r = rect(v.x, y, v.w - 14.0, rh - 6.0);
            p.fill(r, [36, 29, 52, 255]);
            place_icon(p, Vec2::new(r.x + 26.0, r.y + 26.0), *k, 3.0);
            let (n, t) = place_text(*k);
            p.text(r.x + 56.0, r.y + 4.0, 20.0, n, GOLD);
            let found = g.world.places.iter().filter(|q| q.kind == *k && q.found).count();
            if *k != PlaceKind::Hearth {
                p.right(r.x + r.w - 12.0, r.y + 4.0, 20.0, &format!("{found} found"), DIM);
            }
            let lines = p.wrap(t, r.w - 70.0, 20.0);
            for (j, l) in lines.iter().take(2).enumerate() {
                p.text(r.x + 56.0, r.y + 26.0 + j as f32 * 20.0, 20.0, l, INK);
            }
            if lines.len() > 2 && p.hover(r) {
                p.tip(n, GOLD);
                p.tip(t, INK);
            }
        }
    }
}
