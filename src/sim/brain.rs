//! What the colony needs and who sees to it. Kin come here when nobody has told them what to do:
//! they make the tools they lack, light the dark, mend what raiders broke, keep the Stores
//! stocked and replant the wood. Also how they get out of trouble: buried, walled in, in lava or
//! under water, or lying hurt with nobody coming.
//!
//! The land around home is surveyed every few seconds into short lists, so a Kin choosing what to
//! do reads a handful of spots instead of scanning thousands of tiles.
use super::body::{Body, DT};
use super::db::{ItemId, Station, TileId, Tool, db, item, item_def, tile, tile_def};
use super::game::{Fx, Game, tile_center};
use super::kin::{Mark, MarkEntry, Role, Task, Trait};
use super::path::{self, P};
use super::songs::{DeedKind, short};
use glam::vec2;

/// What the colony likes to keep in the Stores. Anyone free tops these up, in this order. Raw
/// things come from the land; made things only from what is above its own line.
/// Kept generous, so a free day goes on filling them rather than on idle songs.
pub const STOCK: [(ItemId, u32); 5] =
    [(item::TORCH, 24), (item::FIBER, 60), (item::WOOD, 300), (item::PLANKS, 60), (item::COAL, 60)];
/// Days of food the colony gathers and grows towards.
pub const LARDER_DAYS: f32 = 30.0;
/// Trees worth keeping near home before saplings go in.
const GROVE: usize = 30;
/// Barley kept back as seed.
const SEED: u32 = 12;
/// How far from the Hearth the colony looks after the land, across and up and down. Wood is
/// fetched from further off when the near trees are gone.
const REACH: (i32, i32, i32) = (100, 20, 26);
const WOODS: i32 = 200;
/// Seconds between surveys of the land around home.
const SURVEY_EVERY: u64 = 300;
/// A floor this far from any light is dark.
const LIGHT_R: i32 = 6;
/// Ticks a blocked job keeps asking for a tool.
const WANT_FOR: u64 = 3600;
/// How far, across or up and down, a free Kin looks out for the Lantern bearer.
const HELP_RANGE: i32 = 40;
/// Kin helping the Lantern bearer with their work at one time; the rest keep the colony going.
const HELPERS: usize = 2;
/// Ticks after the Lantern bearer's last blow that they still count as at work.
const BUSY_FOR: u64 = 360;
/// Most platforms one way may need, and how far a search for one may look.
const MAX_LAY: u32 = 24;
const LAY_SEARCH: usize = 4000;

/// Why a Kin is on its way to the Lantern bearer, so it knows what to do on arrival.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Aid {
    #[default]
    None,
    /// Carrying food to someone hurt.
    Feed,
    /// Running to fight beside them.
    Defend,
    /// Mining, chopping or lighting beside them.
    Work,
    /// Nothing to do at home, so going along with them.
    Company,
}

/// The survey, and what the colony has found itself short of. Rebuilt as needed, never saved.
#[derive(Clone, Debug, Default)]
pub struct Brain {
    pub surveyed: u64,
    /// Standing trees, by the lowest trunk tile.
    pub trees: Vec<P>,
    pub grass: Vec<P>,
    /// Crops, bushes and mushrooms ready to pick.
    pub ripe: Vec<P>,
    /// Ore and coal that can be struck from open ground.
    pub ore: Vec<P>,
    /// Ore and coal underground a block or two behind the rock face of a tunnel.
    pub buried: Vec<P>,
    /// Floors underground that want a torch.
    pub dark: Vec<P>,
    /// Open ground where a sapling could grow.
    pub soil: Vec<P>,
    pub stations: Vec<(TileId, P)>,
    pub beds: Vec<P>,
    /// Tick and least tier at which each tool class was last missed: hand, pick, axe, shovel.
    pub wanted: [(u64, u8); 4],
    /// Spots that could not be reached, and until when to leave them be.
    pub skip: Vec<(P, u64)>,
    /// The block the Lantern bearer last struck, what it was, and when.
    pub struck: Option<(P, TileId, u64)>,
    /// Routes given up for going nowhere, and platforms laid to make a way; for the figures.
    pub stuck: u32,
    pub laid: u32,
}

impl Game {
    // ---- the survey ----------------------------------------------------------------------------

    fn survey(&mut self) {
        if self.ext.brain.surveyed != 0 && self.tick < self.ext.brain.surveyed + SURVEY_EVERY {
            return;
        }
        let (hx, hy) = self.world.hearth;
        let w = &self.world;
        let b = &mut self.ext.brain;
        b.surveyed = self.tick.max(1);
        b.trees.clear();
        b.grass.clear();
        b.ripe.clear();
        b.ore.clear();
        b.buried.clear();
        b.dark.clear();
        b.soil.clear();
        b.stations.clear();
        b.beds.clear();
        b.skip.retain(|s| s.1 > self.tick);
        let mut lights: Vec<P> = vec![];
        let mut floors: Vec<P> = vec![];
        for y in hy - REACH.1..hy + REACH.2 {
            for x in hx - WOODS..hx + WOODS {
                let t = w.get(x, y);
                if (x - hx).abs() >= REACH.0 {
                    if t == tile::TRUNK && w.solid(x, y + 1) && w.get(x, y - 1) == tile::TRUNK {
                        b.trees.push((x, y));
                    }
                    continue;
                }
                let d = tile_def(t);
                if d.light[0] + d.light[1] + d.light[2] > 0.9 {
                    lights.push((x, y));
                }
                match t {
                    tile::TRUNK if w.solid(x, y + 1) && w.get(x, y - 1) == tile::TRUNK => {
                        b.trees.push((x, y));
                    }
                    tile::TALLGRASS => b.grass.push((x, y)),
                    tile::BARLEY if w.meta(x, y) >= 3 => b.ripe.push((x, y)),
                    tile::BERRYBUSH if w.meta(x, y) == 0 => b.ripe.push((x, y)),
                    tile::MUSHROOM | tile::GLOWCAP => b.ripe.push((x, y)),
                    tile::WORKBENCH | tile::FORGE | tile::KITCHEN | tile::LOOM => {
                        b.stations.push((t, (x, y)));
                    }
                    tile::BED => b.beds.push((x, y)),
                    tile::GRASS | tile::DIRT
                        if (1..7)
                            .all(|d| w.get(x, y - d) == tile::AIR || tile_def(w.get(x, y - d)).frail)
                            && (x - 3..=x + 3)
                                .all(|c| !matches!(w.get(c, y - 1), tile::TRUNK | tile::SAPLING))
                            && (x - hx).abs() > 8 =>
                    {
                        b.soil.push((x, y));
                    }
                    _ if d.ore
                        && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, c)| !w.solid(x + a, y + c)) =>
                    {
                        b.ore.push((x, y));
                    }
                    _ if d.ore
                        && y > w.surface_at(x) + 2
                        && (y - 2..=y + 2).any(|ty| {
                            (x - 2..=x + 2).any(|tx| path::floor(w, tx, ty) && path::open(w, tx, ty))
                        }) =>
                    {
                        b.buried.push((x, y));
                    }
                    tile::AIR
                        if w.solid(x, y + 1)
                            && y > w.surface_at(x) + 1
                            && w.liquid(x, y).0 == 0
                            && !tile_def(w.get(x, y + 1)).platform =>
                    {
                        floors.push((x, y));
                    }
                    _ => {}
                }
            }
        }
        // Torches go where they light the most new floor, nearest home first, a few at a time.
        floors.sort_by_key(|p| (p.0 - hx).abs() + (p.1 - hy).abs());
        let near = |a: P, b: P| (a.0 - b.0).abs() <= LIGHT_R && (a.1 - b.1).abs() <= LIGHT_R;
        for f in floors {
            if b.dark.len() >= 6 {
                break;
            }
            if !lights.iter().any(|l| near(*l, f)) {
                lights.push(f);
                b.dark.push(f);
            }
        }
        let from = |p: &P| (p.0 - hx).abs() + (p.1 - hy).abs();
        b.trees.sort_by_key(from);
        b.grass.sort_by_key(from);
        b.ore.sort_by_key(from);
        b.buried.sort_by_key(from);
        b.buried.truncate(40);
        b.soil.sort_by_key(from);
        b.soil.truncate(24);
    }

    /// The nearest ripe thing to pick that nobody else is after.
    pub(super) fn ripe_near(&mut self, i: usize, from: P) -> Option<P> {
        self.survey();
        let w = &self.world;
        let ready = |p: &P| match w.get(p.0, p.1) {
            tile::BARLEY => w.meta(p.0, p.1) >= 3,
            tile::BERRYBUSH => w.meta(p.0, p.1) == 0,
            tile::MUSHROOM | tile::GLOWCAP => true,
            _ => false,
        };
        self.ext.brain.ripe.retain(ready);
        let ripe = self.ext.brain.ripe.clone();
        ripe.into_iter()
            .filter(|p| !self.taken(i, *p) && !self.skipped(*p))
            .min_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs())
    }

    /// Is this spot lit: open sky by day, or a light close by?
    pub fn lit(&self, x: i32, y: i32) -> bool {
        self.player.body.center().distance(tile_center(x, y)) < LIGHT_R as f32 || self.lit_still(x, y)
    }
    /// Lit without the Lantern: by the sky or by something that stays put.
    fn lit_still(&self, x: i32, y: i32) -> bool {
        if y <= self.world.surface_at(x) + 1 && self.daylight() > 0.3 {
            return true;
        }
        (y - LIGHT_R..=y + LIGHT_R).any(|ty| {
            (x - LIGHT_R..=x + LIGHT_R).any(|tx| {
                let l = tile_def(self.world.get(tx, ty)).light;
                l[0] + l[1] + l[2] > 0.9
            })
        })
    }

    /// Notes that a job found no fitting tool, so that somebody makes one.
    pub(super) fn want_tool(&mut self, t: Tool, tier: u8) {
        let w = &mut self.ext.brain.wanted[t as usize];
        w.1 = if self.tick < w.0 + WANT_FOR { w.1.max(tier) } else { tier };
        w.0 = self.tick;
    }
    /// A tool of this class and tier that this Kin can use: their own, or one in the Stores.
    fn has_tool(&self, i: usize, t: Tool, tier: u8) -> bool {
        self.kin_tool(i, t).is_some_and(|k| k.0 == t && k.2 >= tier)
    }
    fn skipped(&self, p: P) -> bool {
        self.ext.brain.skip.iter().any(|s| s.0 == p)
    }
    fn skip(&mut self, p: P) {
        self.ext.brain.skip.push((p, self.tick + 1800));
    }
    /// Is somebody other than Kin `i` already at this job, or making their way to it?
    fn taken(&self, i: usize, p: P) -> bool {
        self.kin.iter().enumerate().any(|(j, k)| {
            j != i
                && (k.gear.goal == Some(p)
                    || matches!(k.task, Task::Dig(q) | Task::Chop(q) | Task::Build(q) | Task::Gather(q) | Task::Fetch(q) if q == p))
        })
    }

    // ---- what anyone free does -----------------------------------------------------------------

    /// Colony needs, most pressing first. True when the Kin has been given something to do.
    pub(super) fn kin_chores(&mut self, i: usize, from: P) -> bool {
        if self.kin[i].role == Role::Guard || self.kin[i].follow {
            return false;
        }
        self.survey();
        self.repair(i, from)
            || self.make_tools(i, from)
            || self.make_beds(i, from)
            || self.light_up(i, from)
            || self.preserve(i, from)
            || self.stock_up(i, from)
            || self.replant(i, from)
    }

    /// Puts back what raiders broke, once the Stores hold the block.
    fn repair(&mut self, i: usize, from: P) -> bool {
        self.ext.repairs.retain(|r| self.world.get(r.0, r.1) == tile::AIR);
        let id = self.kin[i].id;
        for k in 0..self.ext.repairs.len() {
            let (x, y, t) = self.ext.repairs[k];
            let Some(it) = tile_def(t).item else { continue };
            if self.stores.get(it) == 0 || self.skipped((x, y)) || self.taken(i, (x, y)) {
                continue;
            }
            if !self.can_place(it, x, y, false) || self.tile_taken((x, y)) {
                continue;
            }
            match self.route_beside(from, (x, y), 4000) {
                Some(r) => {
                    self.marks.insert((x, y), MarkEntry { mark: Mark::Build(it), by: id, retry: 0 });
                    self.kin[i].think("They broke it. We fix it.");
                    self.kin[i].go(r, Task::Build((x, y)));
                    return true;
                }
                None => self.skip((x, y)),
            }
        }
        false
    }

    /// Makes a tool that a job was missing, gathering what it takes. The first axe may be cut
    /// for with bare hands; everything else waits for the right tool.
    fn make_tools(&mut self, i: usize, from: P) -> bool {
        for t in [Tool::Axe, Tool::Pick, Tool::Shovel] {
            let (when, tier) = self.ext.brain.wanted[t as usize];
            if when == 0 || self.tick > when + WANT_FOR || self.has_tool(i, t, tier) {
                continue;
            }
            // One maker per tool; the rest help gather.
            let making = self.kin.iter().any(|k| {
                matches!(k.task, Task::Cook(j) if item_def(db().recipes[j as usize].out).kind.tool().is_some_and(|k| k.0 == t))
            });
            let mut rs: Vec<(u8, usize)> = db()
                .recipes
                .iter()
                .enumerate()
                .filter_map(|(j, r)| {
                    let k = item_def(r.out).kind.tool()?;
                    (k.0 == t && k.2 >= tier && self.station_near_home(r.at)).then_some((k.2, j))
                })
                .collect();
            rs.sort_unstable();
            for (_, r) in rs {
                let ready = db().recipes[r].needs.iter().all(|(it, n)| self.stores.get(*it) >= *n);
                if ready && making {
                    continue;
                }
                if self.craft_or_gather(i, from, r, t == Tool::Axe, 2) {
                    return true;
                }
            }
            let why = format!("we need {} and I cannot make one yet", t.label());
            self.kin[i].gear.stuck = why;
        }
        false
    }

    /// Crafts recipe `r` if the Stores allow, else goes after the first missing thing it can get.
    fn craft_or_gather(&mut self, i: usize, from: P, r: usize, hands: bool, depth: u8) -> bool {
        let rec = &db().recipes[r];
        let short: Vec<(ItemId, u32)> = rec
            .needs
            .iter()
            .filter(|(it, n)| self.stores.get(*it) < *n)
            .map(|(it, n)| (*it, n - self.stores.get(*it)))
            .collect();
        if short.is_empty() {
            return self.kin_craft(i, from, r);
        }
        short.into_iter().any(|(it, n)| self.get_item(i, from, it, n, hands, depth))
    }

    /// Goes to fetch, make or gather `n` of an item for the Stores.
    fn get_item(&mut self, i: usize, from: P, it: ItemId, n: u32, hands: bool, depth: u8) -> bool {
        let held = self.kin[i].carry.iter().find(|s| s.id == it).map_or(0, |s| s.n);
        if held >= n.min(6) || held > 0 && self.kin[i].carry.len() > 2 {
            return self.walk_home(i, from, Task::Deposit, "Got it. Taking it in.");
        }
        if self.drops.iter().any(|d| d.id == it && d.age > 2.0) && self.job_fetch(i, from) {
            return true;
        }
        // Made things: from the Stores if they hold enough of what goes in.
        if let Some(r) = db().recipes.iter().position(|r| r.out == it && self.station_near_home(r.at)) {
            return depth > 0 && self.craft_or_gather(i, from, r, hands, depth - 1);
        }
        match it {
            item::WOOD => self.fell_for(i, from, hands),
            item::SAPLING => false,
            item::FIBER => {
                let grass = self.ext.brain.grass.clone();
                self.go_dig(i, from, &grass, |t| t == tile::TALLGRASS, "Grass for rope. Or a bed.")
            }
            _ => {
                let tier_ok = |g: &Game, p: P| {
                    let d = tile_def(g.world.get(p.0, p.1));
                    d.item == Some(it) && d.power(g.kin_tool(i, d.tool)).1
                };
                let ore: Vec<P> = self.ext.brain.ore.iter().copied().filter(|p| tier_ok(self, *p)).collect();
                self.ext.brain.ore.clone_from(&ore);
                if self.go_dig(i, from, &ore, |t| tile_def(t).ore, "That seam has our name on it.") {
                    return true;
                }
                let buried: Vec<P> =
                    self.ext.brain.buried.iter().copied().filter(|p| tier_ok(self, *p)).collect();
                if self.prospect(i, from, &buried) {
                    return true;
                }
                // There is some, but not for the tools we have: somebody makes a better one.
                let seen = self.ext.brain.ore.iter().chain(&self.ext.brain.buried).find_map(|p| {
                    let d = tile_def(self.world.get(p.0, p.1));
                    (d.item == Some(it)).then_some((d.tool, d.tier))
                });
                if let Some((t, tier)) = seen
                    && ore.is_empty()
                    && buried.is_empty()
                {
                    self.want_tool(t, tier);
                }
                false
            }
        }
    }

    /// Ore seen a block or two behind the rock of a tunnel: dig through to it, a block at a
    /// time, keeping it for this Kin meanwhile. Only through plain rock and earth, and never
    /// into water.
    fn prospect(&mut self, i: usize, from: P, spots: &[P]) -> bool {
        let mut c: Vec<P> = spots.to_vec();
        self.mine_first(i, from, &mut c);
        // Only where a torch is up: the dark is where things bite.
        c.retain(|p| !self.taken(i, *p) && !self.skipped(*p) && self.lit_still(p.0, p.1));
        for p in c.into_iter().take(2) {
            match self.dig_way(i, from, p) {
                Some((target, way)) => {
                    let what = tile_def(self.world.get(p.0, p.1)).label.to_lowercase();
                    let me = &mut self.kin[i];
                    me.think(format!("There is {what} behind this rock."));
                    me.go(way, Task::Dig(target));
                    me.gear.goal = Some(p);
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    /// The first block to dig on the way to `p`, at most three blocks of rock away, and the
    /// way to stand beside it.
    fn dig_way(&self, i: usize, from: P, p: P) -> Option<(P, Vec<P>)> {
        let w = &self.world;
        let cost = |q: P| {
            let d = tile_def(w.get(q.0, q.1));
            let plain = d.ore || matches!(d.item, Some(item::STONE | item::DIRT | item::CLAY));
            let wet =
                [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| w.liquid(q.0 + a, q.1 + b).0 > 0);
            (plain && !wet && d.power(self.kin_tool(i, d.tool)).1).then(|| 30 + (d.hard * 10.0) as i32)
        };
        let near = |q: P| (q.0 - p.0).abs() + (q.1 - p.1).abs() == 1 && path::footing(w, q.0, q.1);
        let r = path::find_digging(w, from, p, 3000, cost, near)?;
        let rock: Vec<usize> = (0..r.len()).filter(|k| w.solid(r[*k].0, r[*k].1)).collect();
        match rock.first() {
            _ if rock.len() > 3 => None,
            Some(&k) => Some((r[k], r[..k].to_vec())),
            None => Some((p, r)),
        }
    }

    /// The Wood job: the nearest standing tree.
    pub(super) fn fell_near(&mut self, i: usize, from: P) -> bool {
        self.survey();
        self.fell_for(i, from, false)
    }

    fn fell_for(&mut self, i: usize, from: P, hands: bool) -> bool {
        let axe = self.has_tool(i, Tool::Axe, 0);
        if !axe && !hands || self.ext.trees.len() > 1 {
            return false;
        }
        let mut trees: Vec<P> = self.ext.brain.trees.clone();
        self.mine_first(i, from, &mut trees);
        let mut far = vec![];
        for p in trees.into_iter().take(6) {
            if self.world.get(p.0, p.1) != tile::TRUNK || self.taken(i, p) || self.skipped(p) {
                continue;
            }
            match self.route_beside(from, p, 8000) {
                Some(r) => {
                    let t = if axe { "Sorry, tree." } else { "No axe. Fine. Fists it is." };
                    self.kin[i].think(t);
                    self.kin[i].go(r, Task::Chop(p));
                    return true;
                }
                None => far.push(p),
            }
        }
        self.build_or_skip(i, from, &far)
    }

    /// Nearest first, but the job this Kin is already making a way to before any other.
    fn mine_first(&self, i: usize, from: P, spots: &mut [P]) {
        let goal = self.kin[i].gear.goal;
        spots.sort_by_key(|p| (goal != Some(*p), (p.0 - from.0).abs() + (p.1 - from.1).abs()));
    }

    /// No plain way to any of these: make one to the nearest that can be reached by laying
    /// platforms, and leave the rest be for a while.
    fn build_or_skip(&mut self, i: usize, from: P, far: &[P]) -> bool {
        for (n, p) in far.iter().enumerate() {
            if n < 2 && self.build_beside(i, from, *p) {
                return true;
            }
            self.skip(*p);
        }
        false
    }

    /// Digs the nearest reachable spot of a list.
    fn go_dig(&mut self, i: usize, from: P, spots: &[P], kind: fn(TileId) -> bool, thought: &str) -> bool {
        let mut tries = 0;
        let mut c: Vec<P> = spots.to_vec();
        self.mine_first(i, from, &mut c);
        let mut far = vec![];
        for p in c {
            if !kind(self.world.get(p.0, p.1)) || self.taken(i, p) || self.skipped(p) {
                continue;
            }
            tries += 1;
            if tries > 3 {
                break;
            }
            match self.route_beside(from, p, 3000) {
                Some(r) => {
                    self.kin[i].think(thought);
                    self.kin[i].go(r, Task::Dig(p));
                    return true;
                }
                None => far.push(p),
            }
        }
        self.build_or_skip(i, from, &far)
    }

    pub(super) fn station_near_home(&self, s: Station) -> bool {
        s.tile().is_none_or(|t| self.ext.brain.stations.iter().any(|(k, _)| *k == t))
    }

    /// Walks to the station a recipe needs and makes it from the Stores.
    fn kin_craft(&mut self, i: usize, from: P, r: usize) -> bool {
        let rec = &db().recipes[r];
        let what = item_def(rec.out).label.to_lowercase();
        let thought = format!("Making {what}. Mind your fingers.");
        let Some(t) = rec.at.tile() else {
            return self.walk_home(i, from, Task::Cook(r as u16), &thought);
        };
        let mut at: Vec<P> = self.ext.brain.stations.iter().filter(|(k, _)| *k == t).map(|s| s.1).collect();
        at.sort_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        for p in at {
            if self.world.get(p.0, p.1) != t {
                continue;
            }
            if let Some(route) = self.route_beside(from, p, 4000) {
                self.kin[i].think(thought);
                self.kin[i].go(route, Task::Cook(r as u16));
                return true;
            }
        }
        false
    }

    /// A bed for everyone: when Kin outnumber the beds, one is made and put down near the
    /// Hearth, under a roof if there is room under one.
    fn make_beds(&mut self, i: usize, from: P) -> bool {
        // A bed someone set out to put down and left: finish it.
        let left = self.marks.iter().find(|(p, m)| m.mark == Mark::Build(item::BED) && !self.taken(i, **p));
        if self.stores.get(item::BED) > 0
            && let Some((&p, _)) = left
            && let Some(r) = self.route_beside(from, p, 4000)
        {
            self.kin[i].think("A bed for the new one.");
            self.kin[i].go(r, Task::Build(p));
            return true;
        }
        let w = &self.world;
        let beds = self.ext.brain.beds.iter().filter(|b| w.get(b.0, b.1) == tile::BED).count();
        let placing = self.marks.values().filter(|m| m.mark == Mark::Build(item::BED)).count();
        if beds + placing >= self.kin.len() {
            return false;
        }
        if self.stores.get(item::BED) == 0 {
            let Some(r) =
                db().recipes.iter().position(|r| r.out == item::BED && self.station_near_home(r.at))
            else {
                return false;
            };
            return self.craft_or_gather(i, from, r, false, 1);
        }
        let (hx, hy) = self.world.hearth;
        let mut spots: Vec<(bool, i32, P)> = (hy - 4..=hy + 4)
            .flat_map(|y| (hx - 30..=hx + 30).map(move |x| (x, y)))
            .filter(|p| (p.0 - hx).abs() > 3 && path::spot(&self.world, p.0, p.1))
            .filter(|p| !self.marks.contains_key(p) && self.can_place(item::BED, p.0, p.1, false))
            .map(|p| (!self.home_at(p).good(), (p.0 - hx).abs() + (p.1 - hy).abs(), p))
            .collect();
        spots.sort_unstable();
        let id = self.kin[i].id;
        for (_, _, p) in spots.into_iter().take(3) {
            if let Some(r) = self.route_beside(from, p, 4000) {
                self.marks.insert(p, MarkEntry { mark: Mark::Build(item::BED), by: id, retry: 0 });
                self.kin[i].think("A bed for the new one.");
                self.kin[i].go(r, Task::Build(p));
                return true;
            }
        }
        false
    }

    /// Torches where the floor around home lies in the dark.
    fn light_up(&mut self, i: usize, from: P) -> bool {
        if self.ext.brain.dark.is_empty() {
            return false;
        }
        if self.stores.get(item::TORCH) == 0 {
            return self.get_item(i, from, item::TORCH, 1, false, 1);
        }
        let id = self.kin[i].id;
        let spots = self.ext.brain.dark.clone();
        for p in spots {
            if self.taken(i, p)
                || self.skipped(p)
                || self.lit(p.0, p.1)
                || !self.can_place(item::TORCH, p.0, p.1, false)
            {
                self.ext.brain.dark.retain(|d| *d != p);
                continue;
            }
            match self.route_beside(from, p, 4000) {
                Some(r) => {
                    self.marks.insert(p, MarkEntry { mark: Mark::Build(item::TORCH), by: id, retry: 0 });
                    self.kin[i].think("Too dark down here. Let there be torch.");
                    self.kin[i].go(r, Task::Build(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    /// Fresh food is cooked before it goes off, and surplus barley baked, at a Kitchen.
    fn preserve(&mut self, i: usize, from: P) -> bool {
        if !self.station_near_home(Station::Kitchen) || self.food_days() > 40.0 {
            return false;
        }
        let keep = |it: ItemId| if it == item::BARLEY { SEED } else { 0 };
        let r = db().recipes.iter().position(|r| {
            r.at == Station::Kitchen
                && r.out != item::FEAST
                && matches!(item_def(r.out).kind, super::db::ItemKind::Food { .. })
                && r.needs.iter().all(|(it, _)| {
                    matches!(item_def(*it).kind, super::db::ItemKind::Food { .. }) || *it == item::BARLEY
                })
                && r.needs.iter().any(|(it, _)| super::colony::SPOILS.contains(it) || *it == item::BARLEY)
                && r.needs.iter().all(|(it, n)| self.stores.get(*it) >= n + keep(*it))
        });
        match r {
            Some(r) => self.kin_craft(i, from, r),
            None => false,
        }
    }

    /// Keeps the Stores at their usual levels.
    fn stock_up(&mut self, i: usize, from: P) -> bool {
        for (it, want) in STOCK {
            let have = self.stores.get(it);
            if have >= want {
                continue;
            }
            // Never use up one stock line to fill another.
            let spare = |g: &Game, r: usize| {
                db().recipes[r].needs.iter().all(|(n, k)| {
                    let line = STOCK.iter().find(|s| s.0 == *n).map_or(0, |s| s.1);
                    g.stores.get(*n) >= *k + line
                })
            };
            if let Some(r) = db().recipes.iter().position(|r| r.out == it && self.station_near_home(r.at)) {
                let r = (r..db().recipes.len())
                    .filter(|j| db().recipes[*j].out == it)
                    .find(|j| spare(self, *j))
                    .unwrap_or(r);
                if spare(self, r) && self.kin_craft(i, from, r) {
                    return true;
                }
                continue;
            }
            if self.get_item(i, from, it, want - have, false, 0) {
                return true;
            }
        }
        false
    }

    /// A felled tree's sapling goes back in the ground.
    fn replant(&mut self, i: usize, from: P) -> bool {
        if self.stores.get(item::SAPLING) == 0 || self.ext.brain.trees.len() >= GROVE {
            return false;
        }
        let id = self.kin[i].id;
        let soil = self.ext.brain.soil.clone();
        for p in soil.into_iter().map(|p| (p.0, p.1 - 1)) {
            if self.taken(i, p) || self.skipped(p) || !self.can_place(item::SAPLING, p.0, p.1, false) {
                continue;
            }
            match self.route_beside(from, p, 4000) {
                Some(r) => {
                    self.marks.insert(p, MarkEntry { mark: Mark::Build(item::SAPLING), by: id, retry: 0 });
                    self.ext.brain.soil.retain(|s| (s.0 - p.0).abs() > 3);
                    self.kin[i].think("One down, one in. That is the rule.");
                    self.kin[i].go(r, Task::Build(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    // ---- making a way ----------------------------------------------------------------------------

    /// Platforms the Kin could lay: those in the Stores, and those they could knock up by hand
    /// from the wood there.
    fn platforms(&self) -> u32 {
        let made = db()
            .recipes
            .iter()
            .find(|r| r.out == item::PLATFORM && r.at == Station::Hand)
            .and_then(|r| r.needs.iter().map(|(it, n)| self.stores.get(*it) / n).min().map(|k| k * r.n));
        self.stores.get(item::PLATFORM) + made.unwrap_or(0)
    }

    /// When no way leads to a job, a way that lays platforms: a bridge over a gap, a stair of
    /// them up a face, or a way out of a pit. Sends the Kin to lay the first one; once it is
    /// down they think again and find the way one platform shorter. The job is kept for them
    /// meanwhile. True when they are on it.
    pub(super) fn build_way(
        &mut self,
        i: usize,
        from: P,
        t: P,
        goal: impl Fn(&Game, P, bool) -> bool,
    ) -> bool {
        let have = self.platforms().min(MAX_LAY);
        if have == 0 {
            return false;
        }
        let w = &self.world;
        let ok = |b: P| !self.ext.repairs.iter().any(|r| (r.0, r.1) == b) && !self.marks.contains_key(&b);
        let Some((route, lay)) =
            path::find_building(w, from, t, LAY_SEARCH, &ok, |p, laid| goal(self, p, laid))
        else {
            return false;
        };
        let Some(&(k, b)) = lay.first() else {
            // A way after all, with nothing to lay.
            return false;
        };
        if lay.len() as u32 > have || k == 0 {
            return false;
        }
        let up = b == route[k - 1];
        let me = &mut self.kin[i];
        me.think(if up { "Building a way up." } else { "Building a way across." });
        me.go(route[..k].to_vec(), Task::Build(b));
        me.gear.scaffold = Some(b);
        me.gear.goal = Some(t);
        true
    }

    /// `build_way` to a tile next to `t`, to work it from there.
    pub(super) fn build_beside(&mut self, i: usize, from: P, t: P) -> bool {
        let spots = self.work_spots();
        self.build_way(i, from, t, move |g, p, laid| {
            !spots.contains(&p)
                && (p.0 - t.0).abs() <= 1
                && (p.1 - t.1).abs() <= 1
                && p != t
                && (laid || path::footing(&g.world, p.0, p.1))
        })
    }

    /// Puts down the platform a Kin came to lay, knocking it up from wood first if need be.
    pub(super) fn lay_platform(&mut self, i: usize, p: P) {
        if self.stores.get(item::PLATFORM) == 0
            && let Some(r) = db().recipes.iter().find(|r| r.out == item::PLATFORM && r.at == Station::Hand)
            && r.needs.iter().all(|(it, n)| self.stores.get(*it) >= *n)
        {
            for (it, n) in &r.needs {
                self.stores.take(*it, *n);
            }
            self.stores.add(item::PLATFORM, r.n);
        }
        if self.can_place(item::PLATFORM, p.0, p.1, false) && self.stores.take(item::PLATFORM, 1) == 1 {
            self.put_item(item::PLATFORM, p.0, p.1, false);
            self.kin[i].train(1, 0.04);
            self.kin[i].swing = 1.0;
            self.ext.brain.laid += 1;
        }
        // Keep the job: the next look finds the way one platform shorter.
        let goal = self.kin[i].gear.goal;
        self.kin[i].reset_task();
        self.kin[i].gear.scaffold = None;
        self.kin[i].gear.goal = goal;
    }

    // ---- the Lantern bearer --------------------------------------------------------------------

    /// Is the Lantern bearer close enough to this tile to go to?
    fn bearer_near(&self, from: P) -> Option<P> {
        let me = self.player.body.tile();
        let near = (me.0 - from.0).abs() <= HELP_RANGE && (me.1 - from.1).abs() <= HELP_RANGE;
        (self.player.dead <= 0.0 && near).then_some(me)
    }
    fn aiding(&self, a: Aid) -> usize {
        self.kin.iter().filter(|k| k.gear.aid == a).count()
    }
    /// A creature at the Lantern bearer's throat.
    pub(super) fn bearer_threatened(&self) -> bool {
        let at = self.player.body.center();
        self.mobs.iter().any(|m| {
            let d = m.def();
            d.dmg > 0.0
                && m.hp > 0.0
                && (!matches!(d.ai, super::db::Ai::Moth | super::db::Ai::Boar) || m.anger > 0.0)
                && m.body.center().distance(at) < 7.0
        })
    }
    fn go_to_bearer(&mut self, i: usize, from: P, me: P, aid: Aid, line: &str) -> bool {
        let w = &self.world;
        let spots = self.work_spots();
        let r = path::find(w, from, me, 3000, |q| {
            (q.0 - me.0).abs() <= 2
                && (q.1 - me.1).abs() <= 2
                && q != me
                && !spots.contains(&q)
                && path::stands(w, q.0, q.1, true)
        });
        let Some(r) = r else { return false };
        let k = &mut self.kin[i];
        k.think(line);
        k.go(r, Task::Walk);
        k.gear.aid = aid;
        true
    }

    /// The Lantern bearer in trouble comes first: a hand in a fight, food when hurt.
    pub(super) fn aid_bearer(&mut self, i: usize, from: P) -> bool {
        let Some(me) = self.bearer_near(from) else { return false };
        let k = &self.kin[i];
        if k.gear.aid != Aid::None || k.downed > 0.0 {
            return false;
        }
        let brave = !k.has(Trait::Timid) && k.hp > k.max_hp() * 0.5;
        if brave && self.aiding(Aid::Defend) < 3 && self.bearer_threatened() {
            return self.go_to_bearer(i, from, me, Aid::Defend, "Hold on, I'm coming!");
        }
        let hurt = self.player.hp < self.max_hp() * 0.5;
        if hurt
            && self.aiding(Aid::Feed) == 0
            && let Some((it, _)) = self.best_food()
            && self.go_to_bearer(i, from, me, Aid::Feed, "You look hurt. Food's coming.")
        {
            let n = self.stores.take(it, 2);
            self.kin[i].pocket(it, n);
            return true;
        }
        false
    }

    /// Hands over the food a Kin brought, if the Lantern bearer is in reach.
    pub(super) fn hand_food(&mut self, i: usize) {
        if self.kin[i].body.pos.distance(self.player.body.pos) > 3.5 {
            return;
        }
        let carry = std::mem::take(&mut self.kin[i].carry);
        let mut gave = false;
        for s in carry {
            let food = matches!(item_def(s.id).kind, super::db::ItemKind::Food { .. });
            let left = if food { self.player.bag.add(s.id, s.n) } else { s.n };
            gave |= left < s.n;
            if left > 0 {
                self.kin[i].pocket(s.id, left);
            }
        }
        if gave {
            self.kin[i].think("Here. Eat something.");
            let at = self.kin[i].body.center();
            self.fx_at(super::game::Sfx::Pickup, at);
        }
    }

    /// Works beside the Lantern bearer: the same seam, the next tree, a torch in their dark.
    pub(super) fn help_bearer(&mut self, i: usize, from: P) -> bool {
        let Some(me) = self.bearer_near(from) else { return false };
        if self.kin[i].role == Role::Guard || self.aiding(Aid::Work) >= HELPERS {
            return false;
        }
        self.survey();
        let work = self.ext.brain.struck.filter(|s| self.tick < s.2 + BUSY_FOR);
        let started = match work {
            Some((p, t, _)) if tile_def(t).ore => self.help_mine(i, from, p, t),
            Some((p, t, _)) if tile_def(t).choppable => self.help_chop(i, from, p),
            _ => false,
        };
        let started = started || self.help_light(i, from, me);
        if started {
            self.kin[i].gear.aid = Aid::Work;
        }
        started
    }

    /// With nothing to do at home, a free Kin or two go along with the Lantern bearer when they
    /// are out, to be at hand for the next seam, tree or dark corner.
    pub(super) fn keep_company(&mut self, i: usize, from: P) -> bool {
        let Some(me) = self.bearer_near(from) else { return false };
        let (hx, hy) = self.world.hearth;
        let away = (me.0 - hx).abs() > 14 || (me.1 - hy).abs() > 6;
        let close = (me.0 - from.0).abs() <= 6 && (me.1 - from.1).abs() <= 4;
        if !away || close || self.kin[i].role == Role::Guard || self.aiding(Aid::Company) >= HELPERS {
            return false;
        }
        self.go_to_bearer(i, from, me, Aid::Company, "I'll come along.")
    }

    fn help_mine(&mut self, i: usize, from: P, at: P, t: TileId) -> bool {
        let d = tile_def(t);
        if !d.power(self.kin_tool(i, d.tool)).1 {
            self.want_tool(d.tool, d.tier);
            self.kin[i].think(format!("Need {}.", d.tool.label()));
            return false;
        }
        let mut c: Vec<P> = (at.1 - 4..=at.1 + 4)
            .flat_map(|y| (at.0 - 5..=at.0 + 5).map(move |x| (x, y)))
            .filter(|p| self.world.get(p.0, p.1) == t && self.exposed(p.0, p.1))
            .filter(|p| !self.taken(i, *p) && !self.skipped(*p))
            .collect();
        c.sort_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        for p in c.into_iter().take(3) {
            match self.route_beside(from, p, 3000) {
                Some(r) => {
                    self.kin[i].think("I'll take this side.");
                    self.kin[i].go(r, Task::Dig(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    fn help_chop(&mut self, i: usize, from: P, at: P) -> bool {
        if !self.has_tool(i, Tool::Axe, 0) {
            self.want_tool(Tool::Axe, 0);
            self.kin[i].think("Need an axe.");
            return false;
        }
        let mut trees: Vec<P> = self
            .ext
            .brain
            .trees
            .iter()
            .copied()
            .filter(|p| (p.0 - at.0).abs() <= 14 && p.0 != at.0 && (p.1 - at.1).abs() <= 8)
            .collect();
        trees.sort_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        for p in trees.into_iter().take(3) {
            if self.world.get(p.0, p.1) != tile::TRUNK || self.taken(i, p) || self.skipped(p) {
                continue;
            }
            match self.route_beside(from, p, 3000) {
                Some(r) => {
                    self.kin[i].think("I'll get this one.");
                    self.kin[i].go(r, Task::Chop(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    /// A torch where the Lantern bearer works in the dark, so the way back stays lit.
    fn help_light(&mut self, i: usize, from: P, me: P) -> bool {
        if me.1 <= self.world.surface_at(me.0) + 2 || self.lit_still(me.0, me.1) {
            return false;
        }
        if self.stores.get(item::TORCH) == 0 {
            self.kin[i].think("Need a torch.");
            return false;
        }
        let lighting = self.marks.iter().any(|(p, m)| {
            m.mark == Mark::Build(item::TORCH)
                && (p.0 - me.0).abs() <= LIGHT_R
                && (p.1 - me.1).abs() <= LIGHT_R
        });
        if lighting {
            return false;
        }
        let spot = (me.1 - 2..=me.1 + 2)
            .flat_map(|y| (me.0 - 3..=me.0 + 3).map(move |x| (x, y)))
            .filter(|p| self.world.solid(p.0, p.1 + 1) && self.can_place(item::TORCH, p.0, p.1, false))
            .filter(|p| !self.tile_taken(*p) && !self.skipped(*p))
            .min_by_key(|p| (p.0 - me.0).abs() + (p.1 - me.1).abs());
        let Some(p) = spot else { return false };
        let Some(r) = self.route_beside(from, p, 3000) else {
            self.skip(p);
            return false;
        };
        let id = self.kin[i].id;
        self.marks.insert(p, MarkEntry { mark: Mark::Build(item::TORCH), by: id, retry: 0 });
        self.kin[i].think("Dark here. I'll light it.");
        self.kin[i].go(r, Task::Build(p));
        true
    }

    // ---- trouble -------------------------------------------------------------------------------

    /// Is anybody standing in this tile?
    pub fn tile_taken(&self, p: P) -> bool {
        let b = Body::new(tile_center(p.0, p.1) + vec2(0.0, 0.5), 0.98, 0.98);
        self.player.body.overlaps(&b)
            || self.kin.iter().any(|k| k.body.overlaps(&b))
            || self.mobs.iter().any(|m| m.hp > 0.0 && m.body.overlaps(&b))
    }

    /// The nearest place a body could stand, if it is stuck inside something solid.
    pub fn free_spot(&self, b: &Body) -> Option<glam::Vec2> {
        let (x, y) = b.tile();
        for r in 1..=2 {
            for (dx, dy) in [(0, -r), (-r, 0), (r, 0), (0, r), (-r, -r), (r, -r), (-r, r), (r, r)] {
                let mut t = b.clone();
                t.pos = vec2((x + dx) as f32 + 0.5, (y + dy + 1) as f32);
                if t.fits(&self.world) {
                    return Some(t.pos);
                }
            }
        }
        None
    }

    /// A Kin inside a solid tile (sand slid onto them, a block was put down, a door shut on
    /// them) climbs out, digs out, or at worst is called home.
    pub(super) fn kin_unstick(&mut self, i: usize) {
        let (x, y) = self.kin[i].tile();
        let t = self.world.get(x, y);
        if !tile_def(t).solid {
            return;
        }
        if t == tile::DOOR {
            self.world.put(x, y, tile::DOOR_OPEN);
            self.world.wake(x, y);
            return;
        }
        if t == tile::SAND {
            self.hurt_kin(i, 5.0, "Buried by sliding sand.");
        }
        if let Some(at) = self.free_spot(&self.kin[i].body) {
            let k = &mut self.kin[i];
            k.body.pos = at;
            k.body.vel = glam::Vec2::ZERO;
            k.reset_task();
            k.think("Out! Out, out.");
            return;
        }
        let d = tile_def(t);
        if d.hard >= 0.0 && d.power(self.kin_tool(i, d.tool)).1 {
            let n = self.drops.len();
            self.break_tile(x, y, 0, false);
            for dr in self.drops.drain(n.min(self.drops.len())..).collect::<Vec<_>>() {
                self.kin[i].pocket(dr.id, dr.n);
            }
            self.kin[i].think("Pah. Pfft. Who put that there?");
            return;
        }
        let (hx, hy) = self.world.hearth;
        self.kin[i].body.pos = vec2(hx as f32 + 0.5, hy as f32 + 1.0);
        self.kin[i].reset_task();
    }

    /// Lava and deep water: get out before it is too late.
    pub(super) fn kin_hazards(&mut self, i: usize) {
        let (x, y) = self.kin[i].tile();
        let (a, lava) = self.world.liquid(x, y);
        let hot = |g: &Game, x: i32, y: i32| {
            let (l, lv) = g.world.liquid(x, y);
            lv && l > 20
        };
        let burning = a > 20 && lava;
        // Lava bites at the first touch, then three times a second.
        let g = &mut self.kin[i].gear;
        g.burn = if burning { g.burn - DT } else { 0.0 };
        if burning && g.burn <= 0.0 {
            g.burn = 20.0 * DT;
            self.hurt_kin(i, 20.0, "Walked into lava.");
        }
        let head = self.kin[i].body.head_under(&self.world);
        let g = &mut self.kin[i].gear;
        g.under = if head { g.under + DT } else { 0.0 };
        let under = g.under;
        if under > 14.0 && self.tick.is_multiple_of(30) {
            self.hurt_kin(i, 4.0, "Drowned.");
        }
        if self.kin[i].downed > 0.0 || !(self.tick + i as u64).is_multiple_of(10) {
            return;
        }
        let near_lava = burning || [(1, 0), (-1, 0), (0, -1)].iter().any(|(a, b)| hot(self, x + a, y + b));
        let breathless = under > 7.0;
        let fleeing = self.kin[i].task == Task::Walk && !self.kin[i].arrived();
        if !(near_lava || breathless) || fleeing {
            return;
        }
        let w = &self.world;
        let safe = |p: P| {
            let (l, lv) = w.liquid(p.0, p.1);
            let (l2, _) = w.liquid(p.0, p.1 - 1);
            !lv && l < 50
                && l2 < 50
                && (p.0 - x).abs() + (p.1 - y).abs() >= 2
                && ![(1, 0), (-1, 0), (0, -1), (0, 1)].iter().any(|(a, b)| hot(self, p.0 + a, p.1 + b))
                && path::footing(w, p.0, p.1)
        };
        // Somewhere to stand, not to cling to: a Kin that lets go must not drop back in.
        let r = path::find(w, (x, y), (x, y - 4), 1200, |p| safe(p) && path::stands(w, p.0, p.1, true))
            .or_else(|| path::find(w, (x, y), (x, y - 4), 1200, safe));
        let k = &mut self.kin[i];
        if let Some(r) = r {
            k.think(if near_lava { "Hot! Hot hot hot!" } else { "Air! Need air!" });
            k.go(r, Task::Walk);
        }
    }

    /// Whoever is closest and free runs to a downed Kin, even from the middle of a job.
    pub(super) fn rescue_call(&mut self) {
        if !self.tick.is_multiple_of(30) {
            return;
        }
        for j in 0..self.kin.len() {
            let id = self.kin[j].id;
            if self.kin[j].downed <= 0.0 || self.kin.iter().any(|k| k.task == Task::Help(id)) {
                continue;
            }
            let t = self.kin[j].tile();
            let helper = (0..self.kin.len())
                .filter(|h| *h != j)
                .filter(|h| {
                    let k = &self.kin[*h];
                    k.downed <= 0.0
                        && !k.follow
                        && !matches!(k.task, Task::Help(_))
                        && k.hp > k.max_hp() * 0.3
                })
                .map(|h| (h, (self.kin[h].tile().0 - t.0).abs() + (self.kin[h].tile().1 - t.1).abs()))
                .filter(|(_, d)| *d < 60)
                .min_by_key(|(_, d)| *d);
            let Some((h, _)) = helper else { continue };
            let from = self.kin[h].tile();
            let near = |p: P| (p.0 - t.0).abs() <= 1 && (p.1 - t.1).abs() <= 1;
            if let Some(r) = path::find(&self.world, from, t, 4000, near) {
                let name = short(&self.kin[j].name).to_string();
                let k = &mut self.kin[h];
                k.reset_task();
                k.think(format!("Hold on, {name}!"));
                k.go(r, Task::Help(id));
            }
        }
    }

    /// Walled in with no way home: dig towards it. Only when truly sealed, never as a short cut.
    /// `stuck` digs even when the pocket is open: a Kin that has failed to find a way several
    /// times over cuts a step rather than wait to be carried home.
    pub(super) fn dig_out(&mut self, i: usize, from: P, to: P, stuck: bool) -> bool {
        if !stuck && path::reach(&self.world, from, 400) >= 400 {
            return false;
        }
        let w = &self.world;
        let cost = |p: P| {
            let d = tile_def(w.get(p.0, p.1));
            let (pw, ok) = d.power(self.kin_tool(i, d.tool));
            (d.hard >= 0.0 && ok && d.loose != super::db::Loose::Sand)
                .then(|| 20 + (d.hard / pw * 10.0) as i32)
        };
        let goal = |p: P| (p.0 - to.0).abs() <= 2 && (p.1 - to.1).abs() <= 2;
        let Some(r) = path::find_digging(w, from, to, 6000, cost, goal) else { return false };
        let Some(k) = r.iter().position(|p| self.world.solid(p.0, p.1)) else { return false };
        let (target, way) = (r[k], r[..k].to_vec());
        let me = &mut self.kin[i];
        me.think("Walled in. Right. Out the hard way.");
        me.go(way, Task::Dig(target));
        true
    }

    /// Plain words for colony work, for the Kin panel.
    pub fn chore_words(&self, t: Task, there: bool) -> Option<(String, &'static str)> {
        match t {
            Task::Cook(j) => {
                let r = &db().recipes[j as usize];
                if r.at == Station::Kitchen {
                    return None;
                }
                let what = item_def(r.out).label.to_lowercase();
                Some((if there { format!("Going to make {what}") } else { format!("Making {what}") }, "make"))
            }
            Task::Build(p) => match self.marks.get(&p).map(|m| m.mark) {
                Some(Mark::Build(item::TORCH)) => Some(("Putting up a torch in the dark".into(), "light")),
                Some(Mark::Build(item::SAPLING)) => Some(("Planting a sapling".into(), "farm")),
                Some(Mark::Build(item::BED)) => Some(("Putting down a bed for a newcomer".into(), "build")),
                _ if self.ext.repairs.iter().any(|r| (r.0, r.1) == p) => {
                    Some(("Mending what the raiders broke".into(), "build"))
                }
                _ => None,
            },
            Task::Dig(p) => match self.world.get(p.0, p.1) {
                tile::TALLGRASS => Some(("Cutting grass for fibre".into(), "farm")),
                _ => None,
            },
            _ => None,
        }
    }

    /// Remembers a block raiders broke near home, to be put back.
    pub(super) fn note_repair(&mut self, x: i32, y: i32, t: TileId) {
        let (hx, hy) = self.world.hearth;
        if (x - hx).abs() > 60 || (y - hy).abs() > 30 || tile_def(t).item.is_none() {
            return;
        }
        if self.ext.repairs.len() < 64 && !self.ext.repairs.iter().any(|r| (r.0, r.1) == (x, y)) {
            self.ext.repairs.push((x, y, t));
        }
    }

    /// Records a tool or thing a Kin made, as a Deed the first time.
    pub(super) fn kin_made(&mut self, i: usize, out: ItemId) {
        if let Some((_, _, tier)) = item_def(out).kind.tool() {
            self.best_tier = self.best_tier.max(tier);
        }
        if self.stats.crafted.contains(&out) {
            return;
        }
        self.stats.crafted.push(out);
        if item_def(out).kind.tool().is_some() {
            let who = self.kin[i].name.clone();
            self.record(DeedKind::Craft, &who, &item_def(out).label, "", 0);
            let at = self.kin[i].body.center();
            self.fx.push(Fx::Ring { at, r: 4.0, color: [1.0, 0.85, 0.5], ping: false });
        }
    }
}
