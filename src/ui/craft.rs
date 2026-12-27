//! Crafting, two ways. By hand: a small pouch of quick makes beside the pack, one click each.
//! At a station: the station's own table with its recipes laid out on it, a make area with
//! ingredient slots, a short working moment, and orders the Kin fill from the Stores.
use super::hud::item_tip;
use super::lore::{CATS, category, sources};
use super::pen::{BAD, DIM, FAINT, GOLD, GOOD, INK, Pen, Rect, Rgb, TEAL, rect};
use super::screens::{Panels, Screen};
use super::temper;
use super::theme as th;
use crate::gfx::renderer::Look;
use crate::sim::db::{ItemId, ItemKind, Station, TileId, db, item, item_def, tile, tile_def};
use crate::sim::game::{Cmd, Game};
use crate::sim::rng::hash2;
use glam::vec2;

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

/// Stations in the order the colony usually gets them.
pub const STATIONS: [Station; 4] = [Station::Workbench, Station::Forge, Station::Kitchen, Station::Loom];

/// A make under way in a station view. `start` is NaN until it is first drawn.
#[derive(Clone, Copy, Debug)]
pub struct Making {
    pub r: usize,
    pub times: u32,
    pub start: f32,
}

fn made(g: &Game, id: ItemId) -> bool {
    g.stats.crafted.contains(&id) || g.player.bag.count(id) > 0
}
/// Is one of these standing near the Hearth, where the Kin can work at it?
fn at_home(g: &Game, t: TileId) -> bool {
    let (hx, hy) = g.world.hearth;
    (hy - 30..hy + 30).any(|y| (hx - 60..hx + 60).any(|x| g.world.get(x, y) == t))
}
/// Has the colony got one of these stations, here or at home?
fn station(g: &Game, t: TileId) -> bool {
    g.stats.placed.contains(&t)
        || g.near_tile(t, 7)
        || tile_def(t).item.is_some_and(|i| made(g, i))
        || at_home(g, t)
}
/// How many times the recipe can be made with what is in reach.
fn can_times(g: &Game, r: usize) -> u32 {
    db().recipes[r].needs.iter().map(|(i, n)| g.have(*i) / n).min().unwrap_or(0)
}
fn recipe_of(id: ItemId) -> Option<usize> {
    db().recipes.iter().position(|r| r.out == id)
}

/// Each station's feel: its surface colours, the word on its button and its tool.
struct Style {
    verb: &'static str,
    base: Rgb,
    dark: Rgb,
    light: Rgb,
    accent: Rgb,
}
fn style(s: Station) -> Style {
    match s {
        Station::Hand | Station::Workbench => Style {
            verb: "Craft",
            base: [104, 68, 42],
            dark: [62, 38, 24],
            light: [128, 86, 54],
            accent: [255, 208, 120],
        },
        Station::Forge => Style {
            verb: "Forge",
            base: [50, 42, 48],
            dark: [26, 20, 26],
            light: [70, 60, 64],
            accent: [255, 140, 60],
        },
        Station::Kitchen => Style {
            verb: "Cook",
            base: [98, 56, 44],
            dark: [56, 32, 28],
            light: [120, 72, 56],
            accent: [255, 190, 120],
        },
        Station::Loom => Style {
            verb: "Make",
            base: [46, 60, 82],
            dark: [26, 34, 50],
            light: [60, 78, 104],
            accent: [150, 200, 240],
        },
    }
}
fn rgba(c: Rgb, a: u8) -> [u8; 4] {
    [c[0], c[1], c[2], a]
}
fn tinted(a: u8) -> Look {
    Look { color: [255, 255, 255, a], ..Default::default() }
}
/// A black cut-out of an item not yet found.
/// The same on a dark panel, where black would vanish.
fn ghost() -> Look {
    Look { color: [80, 67, 56, 255], white: 1.0, ..Default::default() }
}
fn shadow() -> Look {
    Look { color: [0, 0, 0, 170], ..Default::default() }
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
    if !bench && have(item::WOOD) + have(item::PLANKS) / 2 < 10 {
        return step(
            1,
            "Gather wood",
            "Hold the left mouse button on a tree.",
            have(item::WOOD) + have(item::PLANKS) / 2,
            10,
            item::WOOD,
            None,
        );
    }
    if !bench && have(item::PLANKS) < 12 {
        return step(
            2,
            "Saw planks",
            "In your Hands: click Planks. One Wood makes two.",
            have(item::PLANKS),
            12,
            item::PLANKS,
            Some(item::PLANKS),
        );
    }
    if !bench {
        return step(
            3,
            "Make a Workbench",
            "In your Hands: click the Workbench.",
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
            "Choose it on the hotbar and click the ground near the campfire.",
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
            "Stand at the Workbench and press E.",
            0,
            1,
            item::PICK_WOOD,
            Some(item::PICK_WOOD),
        );
    }
    let flint = made(g, item::PICK_FLINT) || g.best_tier >= 1;
    if !flint && have(item::STONE) < 14 {
        return step(
            6,
            "Dig stone",
            "Grey rock lies under the dirt. Hold the pick on it.",
            have(item::STONE),
            14,
            item::STONE,
            None,
        );
    }
    if !flint {
        return step(
            7,
            "Make flint tools",
            "At the Workbench. Cut tall grass for Fibre.",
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
            "Orange veins deep in the stone. Press Q to call: ore answers and glows.",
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
            "At the Workbench. Clay is red earth. Coal is black seams in stone.",
            have(item::STONE).min(40),
            40,
            item::FORGE,
            Some(item::FORGE),
        );
    }
    step(
        10,
        "Copper and beyond",
        "Smelt Copper Bars at the Forge and make copper tools. The Almanac (L) has the rest.",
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
    /// A recipe is revealed once any of its parts, or the thing itself, has been in hand.
    fn lead(&self, g: &Game, r: usize) -> bool {
        let rec = &db().recipes[r];
        rec.needs.iter().any(|(i, _)| self.knows_item(g, *i)) || self.knows_item(g, rec.out)
    }
    /// Recipes revealed since the last call. The first call only takes stock.
    pub fn discover(&mut self, g: &Game) -> Vec<usize> {
        let new: Vec<usize> =
            (0..db().recipes.len()).filter(|r| !self.known.contains(r) && self.lead(g, *r)).collect();
        self.known.extend(new.iter().copied());
        if !self.primed {
            self.primed = true;
            return vec![];
        }
        self.fresh.extend(new.iter().copied().filter(|r| db().recipes[*r].at != Station::Hand));
        new
    }

    pub(super) fn next_step(&mut self, p: &mut Pen, g: &Game, r: Rect) {
        let s = next_step(g);
        p.card(r);
        p.solid(rect(r.x, r.y, 4.0, r.h), GOLD);
        p.text(
            r.x + 16.0,
            r.y + 8.0,
            20.0,
            &p.lang.fill("Next step · {n} of {all}", &[("n", &s.n), ("all", &STEPS)]),
            DIM,
        );
        p.sprite(p.at.items[s.icon as usize], rect(r.x + 16.0, r.y + 34.0, 32.0, 32.0), Look::default());
        p.text(r.x + 58.0, r.y + 30.0, 30.0, s.title, GOLD);
        let y = p.para(r.x + 58.0, r.y + 64.0, r.w - 74.0, s.body, INK);
        let by = (y + 6.0).min(r.y + r.h - 30.0);
        p.bar(rect(r.x + 58.0, by + 6.0, 180.0, 14.0), s.have as f32 / s.need.max(1) as f32, [166, 224, 140]);
        if s.need > 1 {
            p.text(r.x + 246.0, by + 1.0, 20.0, &format!("{} / {}", s.have, s.need), INK);
        }
        if let Some(r0) = s.find.and_then(recipe_of) {
            let b = rect(r.x + r.w - 110.0, by, 96.0, 28.0);
            if p.button(b, "Show", true) {
                match db().recipes[r0].at {
                    Station::Hand => self.show_stores = false,
                    at => self.show(Screen::Station(at)),
                }
                self.pick = Some(r0);
                self.cat = 0;
            }
        }
    }

    // ---- by hand -------------------------------------------------------------------------------

    /// The pouch: the few things hands can make, big and one click each, and the stations ahead.
    pub(super) fn pouch(&mut self, p: &mut Pen, g: &Game, v: Rect, out: &mut Vec<Cmd>) {
        let hand: Vec<usize> =
            (0..db().recipes.len()).filter(|r| db().recipes[*r].at == Station::Hand).collect();
        let cols = 4;
        let gap = 10.0;
        let cw = (v.w - gap * (cols - 1) as f32) / cols as f32;
        let ch = 140.0;
        let bench = station(g, tile::WORKBENCH);
        for (k, r) in hand.into_iter().enumerate() {
            let c = rect(v.x + (k % cols) as f32 * (cw + gap), v.y + (k / cols) as f32 * (ch + gap), cw, ch);
            let goal = !bench && db().recipes[r].out == item::WORKBENCH;
            self.hand_card(p, g, c, r, goal, out);
        }
        // The stations: where the rest of crafting happens.
        let y = v.y + 2.0 * (ch + gap) + 8.0;
        p.text(v.x, y, 20.0, "Stations", DIM);
        let sh = v.y + v.h - y - 28.0;
        for (k, s) in STATIONS.into_iter().enumerate() {
            let c = rect(v.x + k as f32 * (cw + gap), y + 28.0, cw, sh);
            self.station_card(p, g, c, s);
        }
    }

    fn hand_card(&mut self, p: &mut Pen, g: &Game, c: Rect, r: usize, goal: bool, out: &mut Vec<Cmd>) {
        let rec = &db().recipes[r];
        let ok = g.can_craft(r);
        let (h, click) = p.hit(c);
        let t = p.time;
        // A refused click shakes the card.
        let dx = match self.shake {
            Some((sr, at)) if sr == r && t - at < 0.35 => {
                ((t - at) * 60.0).sin() * 5.0 * (1.0 - (t - at) / 0.35)
            }
            _ => 0.0,
        };
        let c = rect(c.x + dx, c.y, c.w, c.h);
        let bg = match (ok, h) {
            (true, true) => [92, 70, 48, 255],
            (true, false) => [68, 52, 38, 255],
            (false, true) => th::a(th::ROW_HOT, 255),
            (false, false) => th::a(th::ROW, 250),
        };
        p.fill(c, bg);
        let pulse = 0.5 + 0.5 * (t * 4.0).sin();
        let edge = if goal || self.pick == Some(r) {
            rgba(GOLD, (140.0 + 115.0 * pulse) as u8)
        } else if ok {
            rgba(GOOD, 160)
        } else {
            rgba(th::LINE, 255)
        };
        p.border(c, if goal { 3.0 } else { 2.0 }, edge);
        // The thing itself, big; it hops when just made.
        let pop = match self.pop {
            Some((id, _, at)) if id == rec.out && t - at < 0.6 => 1.0 - (t - at) / 0.6,
            _ => 0.0,
        };
        let k = 56.0 * (1.0 + pop * 0.35);
        let lift = if h && ok { 3.0 } else { 0.0 };
        let ic = rect(c.x + (c.w - k) * 0.5, c.y + 12.0 + (56.0 - k) * 0.5 - lift, k, k);
        p.sprite(p.at.items[rec.out as usize], ic, if ok { Look::default() } else { tinted(150) });
        if rec.n > 1 {
            p.right(c.x + c.w - 8.0, c.y + 6.0, 20.0, &format!("×{}", rec.n), GOLD);
        }
        if goal {
            let b = rect(c.x + 6.0, c.y + 6.0, 46.0, 22.0);
            p.fill(b, rgba(GOLD, 230));
            p.centered(b.x + 23.0, b.y, 20.0, "Goal", [40, 26, 20, 255]);
        }
        let name = p.clip(&item_def(rec.out).label, c.w - 10.0);
        p.centered(c.x + c.w * 0.5, c.y + 72.0, 20.0, &name, rgba(if ok { INK } else { DIM }, 255));
        needs_row(p, g, rect(c.x + 4.0, c.y + 100.0, c.w - 8.0, 24.0), &rec.needs);
        if pop > 0.0 {
            let n = self.pop.map_or(0, |p| p.1);
            let a = (255.0 * pop) as u8;
            p.centered(
                c.x + c.w * 0.5,
                c.y - 10.0 - (1.0 - pop) * 20.0,
                30.0,
                &format!("+{n}"),
                rgba(GOOD, a),
            );
        }
        if h {
            item_tip(p, g, rec.out);
            if ok {
                p.tip("Click to make. Shift: five.", GOOD);
            }
        }
        if click {
            if ok {
                let n = if p.p.shift { can_times(g, r).min(5) } else { 1 };
                out.push(Cmd::Craft(r, n));
                self.pop = Some((rec.out, n * rec.n, t));
                self.strikes.push((Station::Hand, 0));
            } else {
                self.shake = Some((r, t));
                p.clicked = None;
            }
        }
    }

    fn station_card(&mut self, p: &mut Pen, g: &Game, c: Rect, s: Station) {
        let Some(t) = s.tile() else { return };
        let have = station(g, t);
        let near = g.station_ok(s);
        let (h, click) = p.hit(c);
        let st = style(s);
        let bg = if near {
            rgba(st.base, 255)
        } else if h {
            rgba(th::ROW_HOT, 255)
        } else {
            rgba(th::ROW, 250)
        };
        p.fill(c, bg);
        p.border(c, 2.0, if near { rgba(st.accent, 220) } else { rgba(th::LINE, 255) });
        let icon = tile_def(t).item.unwrap_or(item::WORKBENCH);
        let ic = rect(c.x + (c.w - 48.0) * 0.5, c.y + 8.0, 48.0, 48.0);
        p.sprite(p.at.items[icon as usize], ic, if have { Look::default() } else { ghost() });
        if !have {
            lock(p, ic.x + ic.w - 6.0, ic.y + ic.h - 12.0);
        }
        p.centered(
            c.x + c.w * 0.5,
            c.y + 58.0,
            20.0,
            &p.clip(s.label(), c.w - 8.0),
            rgba(if have { INK } else { DIM }, 255),
        );
        let n = db().recipes.iter().filter(|r| r.at == s).count();
        let (line, col) = if near {
            ("Open".to_string(), GOOD)
        } else if have {
            (p.lang.fill("{n} recipes", &[("n", &n)]), DIM)
        } else {
            (String::new(), DIM)
        };
        if !line.is_empty() {
            p.centered(c.x + c.w * 0.5, c.y + 80.0, 20.0, &line, rgba(col, 255));
        } else if let Some(r) = recipe_of(icon) {
            // Not built yet: what it costs, in icons.
            needs_row(p, g, rect(c.x + 4.0, c.y + 82.0, c.w - 8.0, 24.0), &db().recipes[r].needs);
        }
        // A taste of what it makes; shadows for what is not found yet.
        if c.h > 140.0 {
            let picks: Vec<usize> =
                (0..db().recipes.len()).filter(|r| db().recipes[*r].at == s).take(4).collect();
            let n = picks.len() as f32;
            let x0 = c.x + f32::midpoint(c.w - n * 26.0, 4.0);
            for (i, r) in picks.into_iter().enumerate() {
                let look = if have && self.lead(g, r) { tinted(200) } else { ghost() };
                let ir = rect(x0 + i as f32 * 26.0, c.y + c.h - 34.0, 22.0, 22.0);
                p.sprite(p.at.items[db().recipes[r].out as usize], ir, look);
            }
        }
        if h {
            p.tip(s.label(), GOLD);
            if !have {
                if let Some(r) = recipe_of(icon) {
                    let at = db().recipes[r].at;
                    p.tip(
                        p.lang.fill(
                            "Make one {at}",
                            &[(
                                "at",
                                &(if at == Station::Hand {
                                    "by hand".into()
                                } else {
                                    p.lang.fill("at the {thing}", &[("thing", &at.label())])
                                }),
                            )],
                        ),
                        INK,
                    );
                }
            } else if !near {
                p.tip("Walk to it and press E. Click to look.", DIM);
            }
        }
        if click && have {
            self.show(Screen::Station(s));
        } else if click {
            p.clicked = None;
        }
    }

    // ---- at a station --------------------------------------------------------------------------

    /// A station's own view: its recipes on its surface, and a place to make the chosen one.
    pub(super) fn station(&mut self, p: &mut Pen, g: &Game, s: Station, out: &mut Vec<Cmd>) {
        self.discover(g);
        let st = style(s);
        let (w, h) = (1120.0f32.min(p.w - 40.0), 610.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.over |= f.has(p.p.at);
        surface(p, s, f, p.time);
        let near = g.station_ok(s);

        // Name plate.
        let icon = s.tile().and_then(|t| tile_def(t).item).unwrap_or(item::WORKBENCH);
        let plate = rect(f.x + 18.0, f.y + 14.0, 300.0, 52.0);
        p.fill(plate, [14, 10, 8, 200]);
        p.border(plate, 2.0, rgba(st.accent, 140));
        p.sprite(p.at.items[icon as usize], rect(plate.x + 8.0, plate.y + 4.0, 44.0, 44.0), Look::default());
        p.text(plate.x + 60.0, plate.y + 4.0, 40.0, s.label(), GOLD);
        if !near {
            let r = rect(plate.x + plate.w + 10.0, plate.y + 12.0, 0.0, 28.0);
            let t = "Too far away to work here".to_string();
            let tw = p.width(&t, 20.0);
            p.fill(rect(r.x, r.y, tw + 20.0, r.h), [60, 20, 20, 220]);
            p.text(r.x + 10.0, r.y + 3.0, 20.0, &t, [255, 190, 170]);
        } else if g.at_stores() {
            let t = "Stores in reach";
            let tw = p.width(t, 20.0);
            let r = rect(f.x + f.w - 470.0 - tw, plate.y + 12.0, tw + 20.0, 28.0);
            p.fill(r, [14, 10, 8, 180]);
            p.text(r.x + 10.0, r.y + 3.0, 20.0, t, GOOD);
        }

        // Recipes of this station, revealed or not, grouped by kind.
        let all: Vec<usize> = (0..db().recipes.len()).filter(|r| db().recipes[*r].at == s).collect();
        let mut cats: Vec<usize> = all.iter().map(|r| category(db().recipes[*r].out)).collect();
        cats.sort_unstable();
        cats.dedup();
        if self.cat != 0 && !cats.contains(&self.cat) {
            self.cat = 0;
        }
        let left = rect(f.x + 18.0, f.y + 80.0, f.w - 470.0, f.h - 98.0);
        // Kind tabs: an icon each, the chosen one named.
        let mut x = left.x;
        for c in std::iter::once(0).chain(cats.iter().copied()) {
            let r = rect(x, left.y, 44.0, 44.0);
            let (hv, click) = p.hit(r);
            let on = self.cat == c;
            p.fill(
                r,
                if on {
                    rgba(st.accent, 230)
                } else if hv {
                    [44, 32, 24, 220]
                } else {
                    [14, 10, 8, 170]
                },
            );
            let rep = if c == 0 {
                icon
            } else {
                db().recipes[*all.iter().find(|r| category(db().recipes[**r].out) == c).unwrap()].out
            };
            p.sprite(p.at.items[rep as usize], r.inset(6.0), Look::default());
            if hv {
                p.tip(CATS[c], GOLD);
            }
            if click {
                self.cat = c;
                self.scroll[0] = 0.0;
            }
            x += 50.0;
        }
        let cw = p.width(CATS[self.cat], 20.0);
        p.fill(rect(x + 2.0, left.y + 8.0, cw + 20.0, 28.0), [14, 10, 8, 170]);
        p.text(x + 12.0, left.y + 11.0, 20.0, CATS[self.cat], INK);

        let mut list: Vec<usize> = all
            .iter()
            .copied()
            .filter(|r| self.cat == 0 || category(db().recipes[*r].out) == self.cat)
            .collect();
        list.sort_by_key(|r| (!self.lead(g, *r), *r));
        if self.pick.is_none_or(|r| db().recipes.get(r).is_none_or(|x| x.at != s)) {
            // The next step's recipe if it is made here, else the first thing that can be made.
            let step = next_step(g).find.and_then(recipe_of).filter(|r| db().recipes[*r].at == s);
            self.pick = step.or(list.iter().copied().find(|r| g.can_craft(*r))).or(list.first().copied());
        }
        // The grid of recipes, laid on the surface.
        let teasers = self.teasers(g, s);
        let tease_h = if teasers.is_empty() { 0.0 } else { 74.0 };
        let temper_h = if s == Station::Forge && g.can_temper() { temper::TALL } else { 0.0 };
        let grid = rect(left.x, left.y + 56.0, left.w, left.h - 56.0 - tease_h - temper_h);
        let tile_w = 70.0;
        let gap = 8.0;
        let cols = ((grid.w - 10.0 + gap) / (tile_w + gap)).floor().max(1.0) as usize;
        let rows = list.len().div_ceil(cols);
        let mut sc = self.scroll[0];
        p.scroll(grid, rows as f32 * (tile_w + gap), &mut sc);
        self.scroll[0] = sc;
        for (k, r) in list.iter().copied().enumerate() {
            let c = rect(
                grid.x + (k % cols) as f32 * (tile_w + gap),
                grid.y + (k / cols) as f32 * (tile_w + gap) - sc,
                tile_w,
                tile_w,
            );
            if c.y < grid.y - 1.0 || c.y + c.h > grid.y + grid.h + 1.0 {
                continue;
            }
            self.recipe_tile(p, g, c, r, near, &st);
        }
        if temper_h > 0.0 {
            let y = left.y + left.h - tease_h - temper_h + 8.0;
            temper::strip(p, g, rect(left.x, y, left.w - 10.0, temper_h - 8.0), near, out);
        }
        if !teasers.is_empty() {
            self.tease(
                p,
                g,
                rect(left.x, left.y + left.h - tease_h + 8.0, left.w - 10.0, tease_h - 8.0),
                &teasers,
            );
        }

        let pane = rect(f.x + f.w - 440.0, f.y + 14.0, 422.0, f.h - 28.0);
        self.make_pane(p, g, s, pane, near, out);
    }

    /// Stations made here and not yet built: what they would open up.
    fn teasers(&self, g: &Game, s: Station) -> Vec<Station> {
        STATIONS
            .into_iter()
            .filter(|t| {
                let it = t.tile().and_then(|x| tile_def(x).item);
                it.and_then(recipe_of).is_some_and(|r| db().recipes[r].at == s)
                    && !t.tile().is_some_and(|x| station(g, x))
            })
            .collect()
    }

    fn tease(&mut self, p: &mut Pen, g: &Game, r: Rect, list: &[Station]) {
        let w = (r.w - 8.0 * (list.len() - 1) as f32) / list.len() as f32;
        for (k, s) in list.iter().enumerate() {
            let c = rect(r.x + k as f32 * (w + 8.0), r.y, w, r.h);
            let (h, click) = p.hit(c);
            p.fill(c, if h { [36, 27, 21, 220] } else { [14, 10, 8, 190] });
            p.border(c, 2.0, [255, 255, 255, 30]);
            let icon = s.tile().and_then(|t| tile_def(t).item).unwrap_or(item::FORGE);
            p.sprite(p.at.items[icon as usize], rect(c.x + 8.0, c.y + 8.0, 48.0, 48.0), Look::default());
            p.text(c.x + 62.0, c.y + 4.0, 20.0, s.label(), GOLD);
            // A row of what waits behind it, as shadows.
            let ahead: Vec<ItemId> = db().recipes.iter().filter(|x| x.at == *s).map(|x| x.out).collect();
            let fit = ((c.w - 70.0) / 26.0).floor() as usize;
            for (i, id) in ahead.iter().take(fit.saturating_sub(1)).enumerate() {
                p.sprite(
                    p.at.items[*id as usize],
                    rect(c.x + 62.0 + i as f32 * 26.0, c.y + 30.0, 24.0, 24.0),
                    shadow(),
                );
            }
            if ahead.len() >= fit && fit > 0 {
                p.text(
                    c.x + 62.0 + (fit - 1) as f32 * 26.0,
                    c.y + 30.0,
                    20.0,
                    &format!("+{}", ahead.len() - fit + 1),
                    DIM,
                );
            }
            if h {
                p.tip(
                    p.lang.fill(
                        "Build a {thing} to open {ahead} more",
                        &[("thing", &p.lang.tr(s.label())), ("ahead", &ahead.len())],
                    ),
                    GOLD,
                );
                p.tip("Click to see what it takes.", DIM);
            }
            if click {
                self.pick = recipe_of(icon);
                let _ = g;
            }
        }
    }

    fn recipe_tile(&mut self, p: &mut Pen, g: &Game, c: Rect, r: usize, near: bool, st: &Style) {
        let rec = &db().recipes[r];
        let known = self.lead(g, r);
        let ok = known && g.can_craft(r);
        let (h, click) = p.hit(c);
        let sel = self.pick == Some(r);
        // A socket cut into the surface.
        p.fill(c, if h { [0, 0, 0, 60] } else { [0, 0, 0, 96] });
        p.fill(rect(c.x, c.y + c.h - 2.0, c.w, 2.0), [255, 255, 255, 28]);
        p.fill(rect(c.x, c.y, c.w, 2.0), [0, 0, 0, 80]);
        if sel {
            p.border(c, 3.0, rgba(st.accent, 255));
        } else if ok && near {
            p.border(c, 2.0, rgba(GOOD, 150));
        }
        let ic = c.inset(11.0);
        if known {
            p.sprite(p.at.items[rec.out as usize], ic, if ok { Look::default() } else { tinted(140) });
        } else {
            p.sprite(p.at.items[rec.out as usize], ic, shadow());
            p.centered(c.x + c.w * 0.5, c.y + c.h * 0.5 - 15.0, 30.0, "?", [230, 220, 200, 160]);
        }
        if ok {
            p.solid(rect(c.x + c.w - 11.0, c.y + 5.0, 6.0, 6.0), GOOD);
        }
        if rec.n > 1 && known {
            p.right(c.x + c.w - 4.0, c.y + c.h - 22.0, 20.0, &format!("×{}", rec.n), INK);
        }
        if let Some(o) = g.ext.work.iter().find(|o| o.0 as usize == r) {
            kin_badge(p, c.x + 3.0, c.y + 3.0, o.1);
        }
        if self.fresh.contains(&r) {
            let a = (170.0 + 85.0 * (p.time * 5.0).sin()) as u8;
            let b = rect(c.x + c.w - 40.0, c.y - 6.0, 42.0, 18.0);
            p.fill(b, rgba(GOLD, a));
            p.text(b.x + 5.0, b.y - 2.0, 20.0, "New", [40, 26, 20]);
        }
        if h {
            self.fresh.remove(&r);
            if known {
                item_tip(p, g, rec.out);
            } else {
                p.tip("Not found yet", GOLD);
                let find: Vec<&str> = rec.needs.iter().map(|(i, _)| item_def(*i).label.as_str()).collect();
                p.tip(p.lang.fill("Find: {things}", &[("things", &p.lang.list(find))]), INK);
            }
        }
        if click {
            self.pick = Some(r);
            self.fresh.remove(&r);
        }
    }

    /// The chosen recipe made big: ingredient slots, how many, the make button and Kin orders.
    fn make_pane(&mut self, p: &mut Pen, g: &Game, s: Station, v: Rect, near: bool, out: &mut Vec<Cmd>) {
        let st = style(s);
        p.fill(v, rgba(st.dark, 235));
        p.border(v, 2.0, rgba(st.accent, 120));
        let Some(r) = self.pick else {
            p.centered(v.x + v.w * 0.5, v.y + v.h * 0.5, 20.0, "Choose something to make", rgba(DIM, 255));
            return;
        };
        let rec = &db().recipes[r];
        let known = self.lead(g, r);
        let t = p.time;
        let cx = v.x + v.w * 0.5;

        // The work spot: the item under a warm light, worked on while it is made.
        // In a low window everything sits a little higher, so that the orders below still fit.
        let up = (606.0 - v.h).clamp(0.0, 44.0);
        let spot = rect(cx - 90.0, v.y + 60.0 - up, 180.0, 150.0);
        let glow = if s == Station::Forge { 120 + (40.0 * (t * 6.0).sin()) as i32 } else { 90 } as u8;
        p.sprite(
            p.at.soft,
            rect(spot.x - 20.0, spot.y - 20.0, spot.w + 40.0, spot.h + 40.0),
            Look { color: rgba(st.accent, glow), ..Default::default() },
        );
        let mut k = 0.0;
        if let Some(m) = &mut self.making {
            if m.r == r {
                // NaN starts now; a negative start began that long ago (for pictures).
                if m.start.is_nan() {
                    m.start = t;
                } else if m.start < 0.0 {
                    m.start += t;
                }
                k = ((t - m.start) / WORK_SECS).clamp(0.0, 1.0);
            } else {
                self.making = None;
            }
        }
        let pop = match self.pop {
            Some((id, _, at)) if id == rec.out && t - at < 0.7 => 1.0 - (t - at) / 0.7,
            _ => 0.0,
        };
        let busy = self.making.is_some();
        // Each blow lands with a small squash.
        let beat = (k * BEATS).fract();
        let squash = if busy && beat < 0.15 { 8.0 * (1.0 - beat / 0.15) } else { 0.0 };
        let size = 96.0 * (1.0 + pop * 0.3);
        let ic = rect(
            cx - f32::midpoint(size, squash),
            spot.y + 26.0 + (96.0 - size) + squash,
            size + squash,
            size - squash,
        );
        stage(p, s, rect(cx - 70.0, spot.y + 122.0, 140.0, 30.0), t);
        let spr = p.at.items[rec.out as usize];
        if !known {
            p.sprite(spr, ic, shadow());
            p.centered(cx, ic.y + 22.0, 40.0, "?", [230, 220, 200, 180]);
        } else if busy {
            // Built up from below, a band with every blow, over its own faint ghost.
            p.sprite(spr, ic, Look { color: [255, 255, 255, 50], ..Default::default() });
            let done = ((k * BEATS).floor() + 1.0).min(BEATS) / BEATS;
            let rows = ((f32::from(spr.h) * done).round() as u16).max(1);
            let top = spr.h - rows;
            let fy = ic.y + ic.h * f32::from(top) / f32::from(spr.h);
            let l = Look { white: 0.6 * (1.0 - beat), ..Default::default() };
            p.sprite(spr.sub(0, top, spr.w, rows), rect(ic.x, fy, ic.w, ic.y + ic.h - fy), l);
            self.work_anim(p, s, ic, t, k);
        } else {
            p.sprite(spr, ic, Look::default());
        }
        if pop > 0.0 {
            let n = self.pop.map_or(0, |x| x.1);
            p.centered(
                cx + 60.0,
                ic.y - 10.0 - (1.0 - pop) * 30.0,
                40.0,
                &format!("+{n}"),
                rgba(GOOD, (255.0 * pop.min(0.6) / 0.6) as u8),
            );
            sparks(p, ic.center(), t * 10.0, 1.0 - pop, st.accent, 14);
        }
        if p.hover(ic) && known {
            item_tip(p, g, rec.out);
        }
        let name = if known { item_def(rec.out).label.clone() } else { "???".into() };
        let name = if rec.n > 1 && known { format!("{} ×{}", p.lang.tr(&name), rec.n) } else { name };
        p.centered(cx, spot.y + spot.h + 4.0, 30.0, &name, rgba(if known { GOLD } else { DIM }, 255));

        // Ingredient slots, filled from the pack and the Stores.
        let n = rec.needs.len() as f32;
        let sw = 70.0;
        let gap = 16.0;
        let x0 = cx - f32::midpoint(n * sw, (n - 1.0) * gap);
        let y = spot.y + spot.h + 46.0;
        let times = self.times(g, r);
        for (i, (id, need)) in rec.needs.iter().enumerate() {
            let need = need * times.max(1);
            let c = rect(x0 + i as f32 * (sw + gap), y, sw, sw);
            let have = g.have(*id);
            let seen = self.knows_item(g, *id);
            let full = have >= need;
            p.fill(c, [0, 0, 0, 110]);
            p.border(c, 2.0, if full { rgba(GOOD, 200) } else { rgba(BAD, 170) });
            // The slot fills as the parts come in.
            let fill = (have as f32 / need as f32).min(1.0);
            p.fill(
                rect(c.x + 2.0, c.y + c.h - 2.0 - (c.h - 4.0) * fill, c.w - 4.0, (c.h - 4.0) * fill),
                if full { [120, 200, 110, 50] } else { [240, 112, 100, 40] },
            );
            let look = if !seen {
                shadow()
            } else if full {
                Look::default()
            } else {
                tinted(170)
            };
            p.sprite(p.at.items[*id as usize], c.inset(13.0), look);
            let txt = format!("{}/{need}", have.min(9999));
            p.centered(
                c.x + c.w * 0.5,
                c.y + c.h + 2.0,
                20.0,
                &txt,
                rgba(if full { GOOD } else { BAD }, 255),
            );
            if p.hover(c) {
                p.tip(if seen { item_def(*id).label.clone() } else { "Not found yet".into() }, GOLD);
                for src in sources(p.lang, *id).iter().take(3) {
                    p.tip(format!("• {src}"), INK);
                }
            }
        }

        // How many.
        let y = y + sw + 34.0;
        let most = can_times(g, r);
        let opts = [
            ("×1".to_string(), 0u8),
            ("×5".to_string(), 1),
            (p.lang.fill("Max {most}", &[("most", &most)]), 2),
        ];
        let bw = 96.0;
        let bx = cx - f32::midpoint(3.0 * bw, 2.0 * 8.0);
        for (i, (l, q)) in opts.iter().enumerate() {
            if p.chip(rect(bx + i as f32 * (bw + 8.0), y, bw, 30.0), l, self.qty == *q) {
                self.qty = *q;
            }
        }

        // The make button.
        let ok = known && near && times > 0 && g.can_craft(r);
        let b = rect(cx - 140.0, y + 44.0, 280.0, 54.0);
        let (h, click) = p.hit(b);
        let base = if ok && !busy { rgba(st.accent, if h { 255 } else { 220 }) } else { [44, 35, 28, 255] };
        p.fill(b, base);
        if busy {
            p.fill(rect(b.x, b.y, b.w * k, b.h), rgba(st.accent, 255));
        }
        p.fill(rect(b.x, b.y + b.h - 5.0, b.w, 5.0), [0, 0, 0, 70]);
        p.border(b, 2.0, if ok { [255, 240, 200, 255] } else { [96, 78, 60, 255] });
        let label = if busy {
            format!("{}…", p.lang.tr_in(st.verb, "make"))
        } else if !known {
            "Not found yet".into()
        } else if !near {
            p.lang.fill("Go to a {thing}", &[("thing", &p.lang.tr(s.label()))])
        } else if !g.can_craft(r) {
            "Missing parts".into()
        } else if times > 1 {
            format!("{} ×{times}", p.lang.tr_in(st.verb, "make"))
        } else {
            p.lang.tr_in(st.verb, "make").to_string()
        };
        let lc = if busy {
            rgba(INK, 255)
        } else if ok {
            [40, 24, 16, 255]
        } else {
            rgba(FAINT, 255)
        };
        p.centered(cx, b.y + 9.0, 30.0, &label, lc);
        if click && ok && !busy {
            self.making = Some(Making { r, times, start: t });
        } else if click {
            p.clicked = None;
        }
        if let Some(m) = self.making
            && !m.start.is_nan()
            && t - m.start >= WORK_SECS
        {
            out.push(Cmd::Craft(m.r, m.times));
            self.pop = Some((db().recipes[m.r].out, m.times * db().recipes[m.r].n, t));
            self.making = None;
        }

        // Orders for the Kin, made from the Stores while you are away: one centred stepper,
        // - and + around how many are asked for, under the make button.
        let y = b.y + b.h + 18.0;
        let home = s.tile().is_some_and(|x| at_home(g, x));
        let can = home && known;
        let queued = g.ext.work.iter().find(|o| o.0 as usize == r).map_or(0, |o| o.1);
        let add = times.max(1) as i32;
        p.centered(cx, y, 20.0, "Ask the Kin", rgba(if can { DIM } else { FAINT }, 255));
        let row = y + 26.0;
        let minus = rect(cx - 110.0, row, 44.0, 40.0);
        let plus = rect(cx + 66.0, row, 44.0, 40.0);
        let mid = rect(minus.x + minus.w + 8.0, row, plus.x - minus.x - minus.w - 16.0, 40.0);
        p.fill(mid, [0, 0, 0, 90]);
        p.border(mid, 2.0, if queued > 0 { rgba(TEAL, 200) } else { [96, 78, 60, 255] });
        p.centered(
            mid.x + mid.w * 0.5,
            mid.y + 8.0,
            20.0,
            &queued.to_string(),
            rgba(if queued > 0 { INK } else { DIM }, 255),
        );
        if p.button(minus, "-", queued > 0) {
            out.push(Cmd::Order(r, -1));
        }
        if p.button(plus, "+", can) {
            out.push(Cmd::Order(r, add));
        }
        if p.hover(plus) || p.hover(mid) {
            p.tip(
                if home {
                    "A Kin with the Cook job makes it here from the Stores."
                } else {
                    "The Kin only work at stations near home."
                },
                INK,
            );
        }
        if p.hover(minus) && queued > 0 {
            p.tip("Ask for one fewer.", INK);
        }
        let ob = rect(minus.x, row, plus.x + plus.w - minus.x, 40.0);
        // Everything waiting at this station.
        let mine: Vec<(u16, u32)> =
            g.ext.work.iter().copied().filter(|o| db().recipes[o.0 as usize].at == s).collect();
        if !mine.is_empty() {
            let y = ob.y + ob.h + 14.0;
            p.text(v.x + 20.0, y + 9.0, 20.0, "Orders", DIM);
            let mut x = v.x + 90.0;
            for (j, n) in mine {
                if x + 40.0 > v.x + v.w - 10.0 {
                    break;
                }
                let c = rect(x, y, 40.0, 40.0);
                let ready = db().recipes[j as usize].needs.iter().all(|(i, k)| g.stores.get(*i) >= *k);
                p.fill(c, [0, 0, 0, 100]);
                p.border(c, 2.0, if ready { rgba(GOOD, 120) } else { rgba(BAD, 120) });
                p.sprite(p.at.items[db().recipes[j as usize].out as usize], c.inset(5.0), Look::default());
                p.right(c.x + c.w - 1.0, c.y + c.h - 18.0, 20.0, &n.to_string(), INK);
                if p.hover(c) {
                    p.tip(item_def(db().recipes[j as usize].out).label.clone(), GOLD);
                    p.tip(
                        if ready { "The Kin will make it" } else { "Waiting for parts in the Stores" },
                        if ready { GOOD } else { BAD },
                    );
                }
                x += 46.0;
            }
        }
    }

    /// How many the chosen quantity means right now.
    fn times(&self, g: &Game, r: usize) -> u32 {
        let most = can_times(g, r);
        match self.qty {
            0 => 1,
            1 => 5,
            _ => most.max(1),
        }
    }

    /// The station at work on the thing being made.
    fn work_anim(&mut self, p: &mut Pen, s: Station, ic: Rect, t: f32, k: f32) {
        let phase = (k * BEATS).fract();
        let beat = (k * BEATS) as u32;
        // Sound each stroke once.
        if self.beat != beat && k < 1.0 {
            self.beat = beat;
            self.strikes.push((s, beat));
        }
        let c = ic.center();
        match s {
            Station::Workbench | Station::Forge | Station::Hand => {
                // A hammer rises and falls onto the work; sparks or chips at each blow.
                // Raised slowly, brought down fast; the blow lands as each beat begins.
                let lift =
                    if phase < 0.75 { (phase / 0.75).sqrt() } else { 1.0 - ((phase - 0.75) / 0.25).powi(2) };
                let hit = vec2(c.x + 14.0, ic.y + 18.0);
                let hc = hit + vec2(26.0 + lift * 8.0, -22.0 - lift * 26.0);
                let rot = 0.3 - lift * 0.9;
                let l = Look { rot, flip: true, ..Default::default() };
                p.sprite(
                    p.at.items[item::HAMMER_COPPER as usize],
                    rect(hc.x - 36.0, hc.y - 36.0, 72.0, 72.0),
                    l,
                );
                if phase < 0.4 {
                    let col = if s == Station::Forge { [255, 200, 90] } else { [214, 170, 112] };
                    sparks(
                        p,
                        hit,
                        beat as f32 * 7.0 + 1.0,
                        phase / 0.4,
                        col,
                        if s == Station::Forge { 16 } else { 8 },
                    );
                    if s == Station::Forge {
                        let a = (200.0 * (1.0 - phase / 0.4)) as u8;
                        p.sprite(
                            p.at.soft,
                            rect(hit.x - 40.0, hit.y - 40.0, 80.0, 80.0),
                            Look { color: [255, 200, 120, a], ..Default::default() },
                        );
                    }
                }
            }
            Station::Kitchen => {
                // Steam rising off the pot.
                for i in 0..6 {
                    let a = (t * 0.7 + i as f32 / 6.0).fract();
                    let x = c.x + ((i as f32 * 2.3 + t * 2.0).sin()) * 18.0;
                    let y = ic.y + 20.0 - a * 70.0;
                    let sz = 10.0 + a * 16.0;
                    p.fill(
                        rect(x - sz * 0.5, y - sz * 0.5, sz, sz),
                        [240, 236, 230, (120.0 * (1.0 - a)) as u8],
                    );
                }
            }
            Station::Loom => {
                // The shuttle runs through the threads.
                for i in 0..7 {
                    let x = ic.x + i as f32 * ic.w / 6.0;
                    p.fill(rect(x - 1.0, ic.y - 10.0, 2.0, ic.h + 20.0), [230, 210, 255, 70]);
                }
                let sx = ic.x + (0.5 + 0.5 * (t * 6.0).sin()) * ic.w;
                p.sprite(
                    p.at.items[item::ROPE as usize],
                    rect(sx - 16.0, c.y - 16.0, 32.0, 32.0),
                    Look { rot: 1.57, ..Default::default() },
                );
            }
        }
    }
}

/// Blows of the hammer, stirs or beats of the loom in one make.
const BEATS: f32 = 4.0;

/// What the work rests on: a chopping block, an anvil over coals, a pot, a loom's frame.
fn stage(p: &mut Pen, s: Station, r: Rect, t: f32) {
    let cx = r.x + r.w * 0.5;
    match s {
        Station::Hand | Station::Workbench => {
            p.solid(rect(r.x + 10.0, r.y, r.w - 20.0, 8.0), [176, 130, 84]);
            p.solid(rect(r.x + 14.0, r.y + 2.0, r.w - 28.0, 3.0), [150, 108, 66]);
            p.solid(rect(r.x + 14.0, r.y + 8.0, r.w - 28.0, r.h - 8.0), [96, 62, 38]);
            p.solid(rect(cx - 20.0, r.y + 12.0, 2.0, r.h - 14.0), [70, 44, 26]);
            p.solid(rect(cx + 26.0, r.y + 10.0, 2.0, r.h - 16.0), [70, 44, 26]);
        }
        Station::Forge => {
            // Coals under the anvil, breathing.
            for i in 0..9 {
                let f = 0.6 + 0.4 * (t * 5.0 + i as f32 * 1.7).sin();
                let c = [255, (110.0 + 80.0 * f) as u8, 40, 255];
                p.fill(rect(r.x + 4.0 + i as f32 * 15.0, r.y + r.h - 8.0, 12.0, 8.0), c);
            }
            p.solid(rect(r.x, r.y, r.w, 9.0), [96, 96, 110]);
            p.solid(rect(r.x, r.y, r.w, 2.0), [150, 150, 166]);
            p.solid(rect(r.x - 18.0, r.y, 18.0, 5.0), [96, 96, 110]);
            p.solid(rect(r.x - 10.0, r.y + 5.0, 10.0, 3.0), [80, 80, 92]);
            p.solid(rect(cx - 26.0, r.y + 9.0, 52.0, 9.0), [70, 70, 82]);
            p.solid(rect(cx - 44.0, r.y + 18.0, 88.0, 6.0), [80, 80, 92]);
        }
        Station::Kitchen => {
            p.solid(rect(r.x + 6.0, r.y, r.w - 12.0, 6.0), [96, 88, 90]);
            p.solid(rect(r.x + 12.0, r.y + 6.0, r.w - 24.0, r.h - 10.0), [44, 38, 42]);
            p.solid(rect(r.x + 22.0, r.y + r.h - 4.0, r.w - 44.0, 4.0), [30, 26, 30]);
            p.solid(rect(r.x + 16.0, r.y + 9.0, r.w - 32.0, 2.0), [70, 62, 66]);
        }
        Station::Loom => {
            p.solid(rect(r.x - 6.0, r.y - 120.0, 8.0, r.h + 120.0), [120, 84, 56]);
            p.solid(rect(r.x + r.w - 2.0, r.y - 120.0, 8.0, r.h + 120.0), [120, 84, 56]);
            p.solid(rect(r.x - 6.0, r.y + 4.0, r.w + 12.0, 8.0), [140, 100, 66]);
        }
    }
}

/// How long a make takes at a station: short, but long enough to see the work.
pub const WORK_SECS: f32 = 0.9;

/// What a recipe takes, as icons and counts: green when there is enough, red with what you have when not.
fn needs_row(p: &mut Pen, g: &Game, r: Rect, needs: &[(ItemId, u32)]) {
    let parts: Vec<(ItemId, String, bool)> = needs
        .iter()
        .map(|(i, n)| {
            let have = g.have(*i);
            let ok = have >= *n;
            (*i, if ok { n.to_string() } else { format!("{}/{n}", have.min(99)) }, ok)
        })
        .collect();
    let mut widths: Vec<f32> = parts.iter().map(|(_, t, _)| 22.0 + p.width(t, 20.0)).collect();
    let mut total = widths.iter().sum::<f32>() + 8.0 * (parts.len().max(1) - 1) as f32;
    // Too wide: only what is needed, not what is had.
    let parts: Vec<(ItemId, String, bool)> = if total > r.w {
        let short: Vec<_> =
            parts.into_iter().zip(needs).map(|((i, _, ok), (_, n))| (i, n.to_string(), ok)).collect();
        widths = short.iter().map(|(_, t, _)| 22.0 + p.width(t, 20.0)).collect();
        total = widths.iter().sum::<f32>() + 8.0 * (short.len().max(1) - 1) as f32;
        short
    } else {
        parts
    };
    let mut x = r.x + (r.w - total).max(0.0) * 0.5;
    for ((id, t, ok), w) in parts.iter().zip(widths) {
        p.sprite(
            p.at.items[*id as usize],
            rect(x, r.y + 1.0, 20.0, 20.0),
            if *ok { Look::default() } else { tinted(170) },
        );
        p.text(x + 22.0, r.y, 20.0, t, if *ok { GOOD } else { BAD });
        x += w + 8.0;
    }
}

/// A small padlock.
fn lock(p: &mut Pen, x: f32, y: f32) {
    p.fill(rect(x + 2.0, y - 6.0, 8.0, 3.0), [200, 190, 170, 255]);
    p.fill(rect(x + 2.0, y - 6.0, 2.0, 7.0), [200, 190, 170, 255]);
    p.fill(rect(x + 8.0, y - 6.0, 2.0, 7.0), [200, 190, 170, 255]);
    p.fill(rect(x, y, 12.0, 10.0), [226, 180, 90, 255]);
    p.fill(rect(x + 5.0, y + 3.0, 2.0, 4.0), [60, 40, 20, 255]);
}

/// A count of orders left for the Kin, as a little round head and a number.
fn kin_badge(p: &mut Pen, x: f32, y: f32, n: u32) {
    let t = n.to_string();
    let w = 22.0 + p.width(&t, 20.0);
    p.fill(rect(x, y, w, 24.0), [36, 70, 60, 235]);
    p.border(rect(x, y, w, 24.0), 2.0, rgba(TEAL, 200));
    p.fill(rect(x + 6.0, y + 4.0, 8.0, 7.0), rgba(TEAL, 255));
    p.fill(rect(x + 4.0, y + 12.0, 12.0, 7.0), rgba(TEAL, 255));
    p.text(x + 19.0, y + 1.0, 20.0, &t, INK);
}

/// Bits flying out from a point: `k` runs 0..1 over their short life.
fn sparks(p: &mut Pen, at: glam::Vec2, seed: f32, k: f32, c: Rgb, n: u32) {
    for i in 0..n {
        let h = hash2(i as i32, seed as i32);
        let ang = (h % 628) as f32 / 100.0;
        let sp = 30.0 + (h >> 10) as f32 % 50.0;
        let d = sp * k;
        let x = at.x + ang.cos() * d;
        let y = at.y + ang.sin() * d * 0.7 + 40.0 * k * k;
        let a = (255.0 * (1.0 - k)) as u8;
        p.fill(rect(x - 2.5, y - 2.5, 5.0, 5.0), rgba(c, a));
    }
}

/// The station's own surface: a planked bench, a brick hearth with embers, a tiled counter, a loom's cloth.
fn surface(p: &mut Pen, s: Station, f: Rect, t: f32) {
    let st = style(s);
    // A thick rim, like the edge of the furniture.
    p.fill(f, rgba(st.dark, 250));
    let r = f.inset(8.0);
    p.fill(r, rgba(st.base, 255));
    match s {
        Station::Hand | Station::Workbench => {
            let ph: f32 = 46.0;
            let mut y = r.y;
            let mut row = 0;
            while y < r.y + r.h {
                let h = ph.min(r.y + r.h - y);
                let shade = if row % 2 == 0 { st.base } else { st.light };
                p.solid(rect(r.x, y, r.w, h), shade);
                // Grain.
                for g in 0..3 {
                    let gy = y + 8.0 + g as f32 * 12.0 + (hash2(row, g) % 5) as f32;
                    if gy < y + h - 4.0 {
                        p.fill(rect(r.x, gy, r.w, 1.0), [0, 0, 0, 26]);
                    }
                }
                // Board ends and their nails.
                let cut = r.x + 80.0 + (hash2(row, 9) % 600) as f32;
                for x in [cut, cut - 520.0, cut + 520.0] {
                    if x > r.x + 10.0 && x < r.x + r.w - 10.0 {
                        p.fill(rect(x, y, 2.0, h), [0, 0, 0, 70]);
                    }
                }
                p.fill(rect(r.x, y + h - 2.0, r.w, 2.0), [0, 0, 0, 90]);
                p.fill(rect(r.x, y, r.w, 1.0), [255, 255, 255, 18]);
                y += ph;
                row += 1;
            }
        }
        Station::Forge => {
            let (bw, bh): (f32, f32) = (64.0, 30.0);
            let mut y = r.y;
            let mut row = 0;
            while y < r.y + r.h {
                let h = bh.min(r.y + r.h - y);
                let off = if row % 2 == 0 { 0.0 } else { bw * 0.5 };
                let mut x = r.x - off;
                let mut col = 0;
                while x < r.x + r.w {
                    let x0 = x.max(r.x);
                    let w = (x + bw).min(r.x + r.w) - x0;
                    let v = (hash2(row, col) % 14) as u8;
                    p.solid(rect(x0, y, w, h), [st.base[0] + v, st.base[1] + v, st.base[2] + v]);
                    p.fill(rect(x0, y, 2.0, h), [0, 0, 0, 120]);
                    x += bw;
                    col += 1;
                }
                p.fill(rect(r.x, y + h - 2.0, r.w, 2.0), [0, 0, 0, 120]);
                y += bh;
                row += 1;
            }
            // The fire's glow from below, breathing.
            let fl = 0.8 + 0.12 * (t * 7.0).sin() + 0.08 * (t * 11.3).sin();
            for i in 0..10 {
                let h = 24.0;
                let a = ((i + 1) as f32 * 9.0 * fl) as u8;
                p.fill(rect(r.x, r.y + r.h - (10 - i) as f32 * h, r.w, h), [255, 110, 40, a]);
            }
            // Embers drifting up.
            for i in 0..26 {
                let h = hash2(i, 77);
                let speed = 30.0 + (h % 40) as f32;
                let a = ((t * speed / r.h) + (h % 100) as f32 / 100.0).fract();
                let x = r.x + (h >> 8) as f32 % r.w + (t * 2.0 + i as f32).sin() * 8.0;
                let y = r.y + r.h - a * r.h * 0.8;
                p.fill(rect(x, y, 3.0, 3.0), [255, 170, 70, (220.0 * (1.0 - a)) as u8]);
            }
        }
        Station::Kitchen => {
            let ts: f32 = 40.0;
            let mut y = r.y;
            let mut row = 0;
            while y < r.y + r.h {
                let h = ts.min(r.y + r.h - y);
                let mut x = r.x;
                let mut col = 0;
                while x < r.x + r.w {
                    let w = ts.min(r.x + r.w - x);
                    let c = if (row + col) % 2 == 0 { st.base } else { st.light };
                    p.solid(rect(x, y, w, h), c);
                    p.fill(rect(x, y, 2.0, h), [40, 20, 16, 160]);
                    x += ts;
                    col += 1;
                }
                p.fill(rect(r.x, y, r.w, 2.0), [40, 20, 16, 160]);
                y += ts;
                row += 1;
            }
        }
        Station::Loom => {
            let mut x = r.x;
            while x < r.x + r.w {
                p.fill(rect(x, r.y, 2.0, r.h), [255, 255, 255, 16]);
                x += 6.0;
            }
            let mut y = r.y;
            while y < r.y + r.h {
                p.fill(rect(r.x, y, r.w, 2.0), [0, 0, 0, 34]);
                y += 6.0;
            }
            // A woven band along the top and bottom.
            for by in [r.y + 4.0, r.y + r.h - 16.0] {
                let mut x = r.x;
                let mut i = 0;
                while x < r.x + r.w - 12.0 {
                    p.fill(
                        rect(x, by, 12.0, 12.0),
                        if i % 2 == 0 { rgba(st.accent, 90) } else { [255, 208, 120, 70] },
                    );
                    x += 16.0;
                    i += 1;
                }
            }
        }
    }
    let e = rgba(st.accent, 120);
    p.border(f, 2.0, e);
    p.border(r, 2.0, [0, 0, 0, 120]);
}
