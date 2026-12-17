//! Crafting: every recipe you have a lead on, what is missing and where to find it, and a card
//! that walks the first steps so nobody needs a wiki to make a workbench.
use super::hud::item_tip;
use super::lore::{CATS, category, first_source, needs_text};
use super::pen::*;
use super::screens::Panels;
use crate::gfx::renderer::Look;
use crate::sim::db::{ItemId, ItemKind, Station, db, item, item_def, tile, tile_def};
use crate::sim::game::{Cmd, Game};

/// One rung of the early ladder.
pub struct Step {
    pub n: usize,
    pub title: &'static str,
    pub body: &'static str,
    pub have: u32,
    pub need: u32,
    pub icon: ItemId,
    /// Recipe to look up for it, by its item.
    pub find: Option<ItemId>,
}
pub const STEPS: usize = 10;

fn made(g: &Game, id: ItemId) -> bool {
    g.stats.crafted.contains(&id) || g.player.bag.count(id) > 0
}
/// Has the colony got one of these stations, here or at home?
fn station(g: &Game, t: u8) -> bool {
    let (hx, hy) = g.world.hearth;
    let home = || (hy - 30..hy + 30).any(|y| (hx - 60..hx + 60).any(|x| g.world.get(x, y) == t));
    g.stats.placed.contains(&t) || g.near_tile(t, 7) || tile_def(t).item.is_some_and(|i| made(g, i)) || home()
}

/// Where the player stands on the road from bare hands to a forge.
pub fn next_step(g: &Game) -> Step {
    let have = |i| g.have(i);
    let any = |k: fn(&ItemKind) -> bool| {
        g.stats
            .crafted
            .iter()
            .chain(g.player.bag.0.iter().flatten().map(|s| &s.id))
            .any(|i| k(&item_def(*i).kind))
    };
    let bench = station(g, tile::WORKBENCH);
    let step = |n, title, body, have: u32, need, icon, find| Step {
        n,
        title,
        body,
        have: have.min(need),
        need,
        icon,
        find,
    };
    if !bench && have(item::WOOD) + have(item::PLANKS) / 2 < 5 {
        return step(
            1,
            "Gather wood",
            "Hold the left mouse button on a tree. Bare hands work; an axe is faster. You need about 5 Wood.",
            have(item::WOOD) + have(item::PLANKS) / 2,
            5,
            item::WOOD,
            None,
        );
    }
    if !bench && have(item::PLANKS) < 10 {
        return step(
            2,
            "Saw planks",
            "Planks are made by hand: 1 Wood gives 2 Planks. Click Planks in the recipe list until you have 10.",
            have(item::PLANKS),
            10,
            item::PLANKS,
            Some(item::PLANKS),
        );
    }
    if !bench {
        return step(
            3,
            "Make a Workbench",
            "Click Workbench in the list: 10 Planks, by hand. Most recipes need one nearby.",
            0,
            1,
            item::WORKBENCH,
            Some(item::WORKBENCH),
        );
    }
    if g.player.bag.count(item::WORKBENCH) > 0
        && !g.stats.placed.contains(&tile::WORKBENCH)
        && !g.near_tile(tile::WORKBENCH, 30)
    {
        return step(
            4,
            "Set the Workbench down",
            "Choose it on the hotbar and click the ground near the Hearth. Stand close to it to use it.",
            0,
            1,
            item::WORKBENCH,
            None,
        );
    }
    if !any(|k| matches!(k, ItemKind::Pick { .. })) {
        return step(
            5,
            "Make a wooden pick",
            "At the Workbench: Wooden Pick (5 Planks + 2 Wood). A Wooden Axe fells trees faster too.",
            0,
            1,
            item::PICK_WOOD,
            Some(item::PICK_WOOD),
        );
    }
    let flint = made(g, item::PICK_FLINT) || g.best_tier >= 1;
    if !flint && have(item::STONE) < 8 {
        return step(
            6,
            "Dig stone",
            "Grey rock lies under the dirt. Hold the pick on it. You need 8 Stone.",
            have(item::STONE),
            8,
            item::STONE,
            None,
        );
    }
    if !flint {
        return step(
            7,
            "Make flint tools",
            "At the Workbench: Flint Pick (8 Stone + 3 Wood + 3 Fiber). Cut tall grass for Fiber.",
            0,
            1,
            item::PICK_FLINT,
            Some(item::PICK_FLINT),
        );
    }
    if !made(g, item::COPPER_BAR) && have(item::COPPER_ORE) < 3 {
        return step(
            8,
            "Find copper",
            "Orange veins in the stone below need a flint pick. Press Q to call: ore answers and glows.",
            have(item::COPPER_ORE),
            3,
            item::COPPER_ORE,
            None,
        );
    }
    if !station(g, tile::FORGE) {
        return step(
            9,
            "Build a Forge",
            "At the Workbench: 30 Stone + 10 Clay + 4 Coal. Clay is red earth; coal is black seams in stone.",
            have(item::STONE).min(30),
            30,
            item::FORGE,
            Some(item::FORGE),
        );
    }
    step(
        10,
        "Copper and beyond",
        "Smelt Copper Bars at the Forge and make copper tools. Then beds, a Kitchen, and the bells. The Almanac (L) has the rest.",
        have(item::COPPER_BAR).min(8),
        8,
        item::COPPER_BAR,
        Some(item::COPPER_BAR),
    )
}

impl Panels {
    fn knows_item(&self, g: &Game, i: ItemId) -> bool {
        self.seen.contains(&i)
            || g.player.bag.count(i) > 0
            || g.stores.get(i) > 0
            || g.stats.crafted.contains(&i)
    }

    pub(super) fn next_step(&mut self, p: &mut Pen, g: &Game, r: Rect) {
        let s = next_step(g);
        p.fill(r, [32, 24, 46, 255]);
        p.solid(rect(r.x, r.y, 4.0, r.h), GOLD);
        p.text(r.x + 16.0, r.y + 8.0, 20.0, &format!("Next step · {} of {STEPS}", s.n), DIM);
        p.sprite(p.at.items[s.icon as usize], rect(r.x + 16.0, r.y + 34.0, 32.0, 32.0), Look::default());
        p.text(r.x + 58.0, r.y + 30.0, 30.0, s.title, GOLD);
        let y = p.para(r.x + 58.0, r.y + 64.0, r.w - 74.0, s.body, INK);
        let by = (y + 6.0).min(r.y + r.h - 30.0);
        p.bar(rect(r.x + 58.0, by + 6.0, 180.0, 14.0), s.have as f32 / s.need.max(1) as f32, [166, 224, 140]);
        if s.need > 1 {
            p.text(r.x + 246.0, by + 1.0, 20.0, &format!("{} / {}", s.have, s.need), INK);
        }
        if let Some(id) = s.find {
            let b = rect(r.x + r.w - 140.0, by, 126.0, 28.0);
            if p.button(b, "Show recipe", true) {
                self.search = item_def(id).label.clone();
                self.cat = 0;
                self.pick = db().recipes.iter().position(|r| r.out == id);
                self.show_stores = false;
                self.scroll[0] = 0.0;
            }
        }
    }

    pub(super) fn recipes(&mut self, p: &mut Pen, g: &Game, v: Rect, out: &mut Vec<Cmd>) {
        // Filters.
        let per = 6;
        let cw = (v.w - (per - 1) as f32 * 6.0) / per as f32;
        for (i, c) in CATS.iter().enumerate() {
            let r = rect(v.x + (i % per) as f32 * (cw + 6.0), v.y + (i / per) as f32 * 30.0, cw, 26.0);
            if p.chip(r, c, self.cat == i) {
                self.cat = i;
                self.scroll[0] = 0.0;
            }
        }
        let q = self.search.trim().to_lowercase();
        let mut list: Vec<(usize, bool, bool)> = (0..db().recipes.len())
            .filter(|r| {
                let rec = &db().recipes[*r];
                let cat = self.cat == 0 || category(rec.out) == self.cat;
                // Searching looks through everything, so anything can be looked up.
                let lead = if q.is_empty() {
                    rec.needs.iter().any(|(i, _)| self.knows_item(g, *i)) || self.knows_item(g, rec.out)
                } else {
                    item_def(rec.out).label.to_lowercase().contains(&q)
                };
                cat && lead
            })
            .map(|r| (r, g.can_craft(r), g.station_ok(db().recipes[r].at)))
            .collect();
        list.sort_by_key(|(r, can, st)| (!(*can && *st), !*can, *r));
        let lv = rect(v.x, v.y + 66.0, v.w, v.h - 66.0 - 150.0);
        if list.is_empty() {
            let msg = if q.is_empty() {
                "Nothing here yet. Recipes appear once you have held one of their ingredients. Hold the left mouse button on a tree to get wood."
            } else {
                "No recipe by that name."
            };
            p.para(lv.x, lv.y + 10.0, lv.w, msg, DIM);
        }
        let rh = 46.0;
        let mut sc = self.scroll[0];
        p.scroll(lv, list.len() as f32 * rh, &mut sc);
        self.scroll[0] = sc;
        for (i, (r, can, st)) in list.into_iter().enumerate() {
            let y = lv.y + i as f32 * rh - sc;
            if y < lv.y - 1.0 || y + rh > lv.y + lv.h + 1.0 {
                continue;
            }
            let rec = &db().recipes[r];
            let row = rect(lv.x, y, lv.w - 10.0, rh - 4.0);
            let ok = can && st;
            let (h, c) = p.hit(row);
            if h {
                self.pick = Some(r);
            }
            let sel = self.pick == Some(r);
            p.fill(
                row,
                if h {
                    [70, 54, 78, 255]
                } else if sel {
                    [56, 44, 66, 255]
                } else {
                    [36, 29, 52, 255]
                },
            );
            if ok {
                p.solid(rect(row.x, row.y, 3.0, row.h), GOOD);
            }
            let a = if can { 255 } else { 90 };
            let l = Look { color: [255, 255, 255, a], ..Default::default() };
            p.sprite(p.at.items[rec.out as usize], rect(row.x + 8.0, row.y + 5.0, 32.0, 32.0), l);
            let d = item_def(rec.out);
            let name = if rec.n > 1 { format!("{} ×{}", d.label, rec.n) } else { d.label.clone() };
            p.text(row.x + 50.0, row.y + 1.0, 20.0, &name, if ok { INK } else { DIM });
            let (s, c2) = match rec.at {
                Station::Hand => ("By hand".to_string(), DIM),
                at => (at.label().to_string(), if st { GOOD } else { BAD }),
            };
            p.text(row.x + 50.0, row.y + 20.0, 20.0, &s, c2);
            // Ingredients from the right edge.
            let mut x = row.x + row.w - 8.0;
            for (id, n) in rec.needs.iter().rev() {
                let have = g.have(*id);
                let t = format!("{}/{n}", have.min(999));
                let tw = p.width(&t, 20.0);
                p.text(x - tw, row.y + 10.0, 20.0, &t, if have >= *n { GOOD } else { BAD });
                x -= tw + 28.0;
                let a = if have >= *n { 255 } else { 150 };
                let l = Look { color: [255, 255, 255, a], ..Default::default() };
                p.sprite(p.at.items[*id as usize], rect(x, row.y + 9.0, 24.0, 24.0), l);
                x -= 10.0;
            }
            if h {
                item_tip(p, rec.out);
                if ok {
                    p.tip("Click to make one. Shift-click for ten.", GOOD);
                }
            }
            if c {
                if ok {
                    out.push(Cmd::Craft(r, if p.p.shift { 10 } else { 1 }));
                } else {
                    p.clicked = None;
                }
            }
        }
        self.detail(p, g, rect(v.x, v.y + v.h - 142.0, v.w - 10.0, 142.0));
    }

    /// The chosen recipe: what it takes, what is missing, and where to get it.
    fn detail(&mut self, p: &mut Pen, g: &Game, r: Rect) {
        p.fill(r, [30, 23, 44, 255]);
        p.border(r, 2.0, [70, 56, 84, 255]);
        let Some(rec) = self.pick.and_then(|i| db().recipes.get(i)) else {
            p.para(
                r.x + 14.0,
                r.y + 12.0,
                r.w - 28.0,
                "Point at a recipe to see what it needs and where each part comes from.",
                DIM,
            );
            return;
        };
        let d = item_def(rec.out);
        p.sprite(p.at.items[rec.out as usize], rect(r.x + 10.0, r.y + 8.0, 28.0, 28.0), Look::default());
        p.text(r.x + 46.0, r.y + 10.0, 20.0, &d.label, GOLD);
        let (st, c) = match rec.at.tile() {
            None => ("Made by hand, anywhere".to_string(), DIM),
            Some(_) if g.station_ok(rec.at) => {
                (format!("At the {}: you are close enough", rec.at.label()), GOOD)
            }
            Some(t) => {
                let how = tile_def(t)
                    .item
                    .and_then(|i| db().recipes.iter().find(|r| r.out == i))
                    .map_or(String::new(), |r| format!(" Make one: {}.", needs_text(&r.needs)));
                (format!("Stand near a {}.{how}", rec.at.label()), BAD)
            }
        };
        let st = p.clip(&st, r.w - 60.0 - p.width(&d.label, 20.0));
        p.right(r.x + r.w - 12.0, r.y + 10.0, 20.0, &st, c);
        let mut y = r.y + 40.0;
        for (id, n) in &rec.needs {
            let have = g.have(*id);
            let ok = have >= *n;
            p.sprite(p.at.items[*id as usize], rect(r.x + 14.0, y, 20.0, 20.0), Look::default());
            let label = format!("{} {}/{n}", item_def(*id).label, have.min(9999));
            let w = p.text(r.x + 42.0, y, 20.0, &label, if ok { GOOD } else { BAD });
            let hint = if ok { "ready".to_string() } else { first_source(*id).to_string() };
            let hint = p.clip(&hint, r.w - 66.0 - w);
            p.text(r.x + 54.0 + w, y, 20.0, &hint, if ok { DIM } else { INK });
            if p.hover(rect(r.x + 10.0, y, r.w - 20.0, 22.0)) {
                p.tip(item_def(*id).label.clone(), GOLD);
                for s in super::lore::sources(*id) {
                    p.tip(format!("• {s}"), INK);
                }
            }
            y += 24.0;
        }
    }
}
