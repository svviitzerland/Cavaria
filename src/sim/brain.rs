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
use super::homes::OUTPOST;
use super::kin::{Mark, MarkEntry, Role, Task, Trait};
use super::manners::{kin_data, wild};
use super::path::{self, P};
use super::ready::About;
use super::tales::{Tale, short};
use glam::vec2;
use serde::{Deserialize, Serialize};
use std::cell::Cell;

/// Trees worth keeping near home before saplings go in.
const GROVE: usize = 30;
/// Barley kept back as seed.
const SEED: u32 = 12;
/// Farm plots worth tending per Kin, and at most.
const PLOTS_PER_KIN: usize = 3;
const PLOTS_MAX: usize = 30;
/// How far from the Hearth the colony looks after the land, across and up and down. Wood is
/// fetched from further off when the near trees are gone.
const REACH: (i32, i32, i32) = (100, 20, 26);
const WOODS: i32 = 200;
/// Trees and grass past the edge of what can be walked to that are kept in mind when few are left.
const BEYOND: usize = 3;
/// Tiles away past which the known ways are asked before a search.
const FAR_OFF: i32 = 36;
/// How far from a home the routes are lit.
const LIT_FAR: i32 = 48;
/// Ticks between surveys of the land around home.
const SURVEY_EVERY: u64 = 300;
/// A floor this far from any light is dark.
pub const LIGHT_R: i32 = 6;
/// Ticks a blocked job keeps asking for a tool.
const WANT_FOR: u64 = 3600;
/// Ticks after a player's last blow that they still count as at work.
pub const BUSY_FOR: u64 = 360;
/// Ticks a player's strike keeps the block theirs.
const STRIKE_HOLD: u64 = 120;
/// Most platforms one way may need, and how far a search for one may look.
const MAX_LAY: u32 = 24;
const LAY_SEARCH: usize = 1500;
/// Route tiles the Kin may search in one tick before nobody else starts to think. A tile costs
/// one to two microseconds, so together with the ceiling below a tick's thinking stays well under
/// what a player would see, even with forty Kin. Whoever would go over waits a tick.
pub const BUDGET: u64 = 800;
/// The hard ceiling of a tick, for all who look for a way in it. Only a fight, a rescue and
/// getting out of lava are never put off. A Kin cut short thinks first on the next tick, with the
/// whole ceiling to themselves, skipping the spots already found out of reach, so they get further
/// each time.
pub const CAP: u64 = 3200;
/// Thinks in a row cut short before they make do with what came of it, so nobody waits for ever.
pub const CUTS: u8 = 6;
/// The most tiles looked at for one way. Further than that they go by the ways everyone knows.
const LOOK: usize = 2000;
/// The most tiles looked at for a way to ore behind the rock of a tunnel, and for a way out
/// through rock.
const BEHIND: usize = 1000;
const DIG_SEARCH: usize = 1500;
/// The most tiles looked at to get back to where everybody knows the way.
const REJOIN: usize = 400;
/// Dark floors remembered from the routes Kin walk, to be lit.
const TRAIL: usize = 12;

/// Why a Kin is on its way to a player, so it knows what to do on arrival.
#[derive(Clone, Serialize, Deserialize, Copy, Debug, Default, PartialEq, Eq)]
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
    /// On a guard's rounds.
    Patrol,
    /// On an expedition, or looking around underground.
    Trek,
    /// Bringing a hurt Kin something, or taking a digger's load off them.
    Tend,
    Haul,
    /// A few minutes off after a good stint.
    Break,
    /// On the way to where a cliff wants a path (ways.rs).
    Way,
    /// Practicing with what they fight with.
    Drill,
}
impl Aid {
    /// At ease on purpose: free to be called away at any moment.
    pub fn light(self) -> bool {
        matches!(self, Aid::Break | Aid::Drill)
    }
}
impl Aid {
    /// Walking for no reason but to pass the time.
    pub fn none(self) -> bool {
        self == Aid::None
    }
}

/// The colony's chores, in the order they are tried when all else is equal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chore {
    Feed,
    Repair,
    Prepare,
    Tools,
    Arms,
    Site,
    Beds,
    Light,
    Clothes,
    Haul,
    Tend,
    Preserve,
    Upgrade,
    Stock,
    Mine,
    Farm,
    Replant,
    Furnish,
    Way,
}

/// What is going on, worked out once per think: it decides which chores come first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Situation {
    /// The last light of the day: time to light the way and head home.
    pub dusk: bool,
    pub evening: bool,
    pub night: bool,
    pub raid: bool,
    pub hungry: bool,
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
    /// Plain rock and earth on the side of a passage, lit, away from the Hearth.
    pub faces: Vec<P>,
    /// Floors underground that want a torch.
    pub dark: Vec<P>,
    /// Open ground where a sapling could grow.
    pub soil: Vec<P>,
    pub stations: Vec<(TileId, P)>,
    pub beds: Vec<P>,
    /// Farm plots, and ground at the end of a row where one more could go.
    pub plots: usize,
    pub farm_ends: Vec<P>,
    /// Tick and least tier at which each tool class was last missed: hand, pick, axe, shovel.
    pub wanted: [(u64, u8); 4],
    /// Spots that could not be reached, and until when to leave them be.
    pub skip: Vec<(P, u64)>,
    /// Blocks players struck lately, what they were, and when: a few, newest last.
    pub strikes: Vec<(P, TileId, u64)>,
    /// Where someone last called for help, and when.
    pub alarm: Option<(P, u64)>,
    /// Dark floors on routes the Kin walk.
    pub trail: Vec<P>,
    /// Work spots no way reached from a stretch of the map, and until when to believe it.
    /// A failed search costs its whole budget, so the next Kin from nearby does not repeat it.
    pub unreached: std::cell::RefCell<Vec<(P, P, u64)>>,
    /// Route tiles searched, ever, and as of the start of this tick: the thinking budget.
    pub nodes: Cell<u64>,
    pub tick_nodes: u64,
    /// A search was refused for the ceiling: the thinker starts over next tick.
    pub cut: Cell<bool>,
    /// The last search was refused, so that it found nothing says nothing.
    pub refused: Cell<bool>,
    /// Route tiles searched at which the searches of the Kin are refused. None where nothing may
    /// be put off: outside their thinking, and when somebody's life hangs on it.
    pub limit: Option<u64>,
    /// Whoever was cut short last tick and thinks before anybody else in this one.
    pub first: Option<u32>,
    /// Thinks done and put off for the budget; for the figures.
    pub thinks: u64,
    pub waits: u64,
    /// Routes given up for going nowhere, and platforms laid to make a way; for the figures.
    pub stuck: u32,
    pub laid: u32,
    /// Where the Kin can walk to from home.
    pub reach: super::reach::Reach,
    /// The search for ground to build on, and how far along the search for a mine is.
    pub hunt: Option<super::build::Hunt>,
    pub mine_look: usize,
    /// The way the party that is away is taking, home first.
    pub trek_path: Vec<P>,
    /// The last map of the reach that was looked at for land shut in by a cliff.
    pub way_map: u32,
    /// The creature someone struck last, and when: the others help with that one.
    pub focus: Option<(u32, u64)>,
}

impl Brain {
    /// A player struck this block: helpers come, and nobody else takes it for a moment.
    pub fn note_strike(&mut self, p: P, t: TileId, tick: u64) {
        self.strikes.retain(|s| (s.0.0 - p.0).abs() + (s.0.1 - p.1).abs() > 6 && tick < s.2 + BUSY_FOR);
        if self.strikes.len() >= 8 {
            self.strikes.remove(0);
        }
        self.strikes.push((p, t, tick));
    }
    /// Is a player working this very block?
    pub fn striking(&self, p: P, tick: u64) -> bool {
        self.strikes.iter().any(|s| s.0 == p && tick < s.2 + STRIKE_HOLD)
    }
}

/// Is this the foot of a tree worth felling? Young ones are left to grow.
fn grown(w: &super::world::World, x: i32, y: i32) -> bool {
    w.solid(x, y + 1) && w.get(x, y - 1) == tile::TRUNK && w.meta(x, y) != super::growth::YOUNG
}

impl Game {
    // ---- the survey ----------------------------------------------------------------------------

    /// Looks over the land around home every few seconds and keeps short lists of what is there,
    /// so choosing a job reads a handful of spots instead of thousands of tiles.
    pub(super) fn survey(&mut self) {
        if self.ext.brain.surveyed != 0 && self.tick < self.ext.brain.surveyed + SURVEY_EVERY {
            return;
        }
        self.forget_placed();
        let stations = self.world.find_among(tile::WORKBENCH..=tile::LOOM);
        let (hx, hy) = self.world.hearth;
        // Around the first campfire, the woods beside it, and each outpost down in the deep.
        let outposts = self.outposts();
        let main = |x: i32, y: i32| {
            (hx - WOODS..hx + WOODS).contains(&x) && (hy - REACH.1..hy + REACH.2).contains(&y)
        };
        let mut boxes = vec![(hx - WOODS, hx + WOODS, hy - REACH.1, hy + REACH.2)];
        boxes.extend(
            outposts.iter().map(|o| (o.0 - OUTPOST.0, o.0 + OUTPOST.0, o.1 - OUTPOST.1, o.1 + OUTPOST.1)),
        );
        let daylight = self.daylight() > 0.3;
        let w = &self.world;
        let b = &mut self.ext.brain;
        b.surveyed = self.tick.max(1);
        for v in [&mut b.trees, &mut b.grass, &mut b.ripe, &mut b.ore, &mut b.buried, &mut b.faces] {
            v.clear();
        }
        for v in [&mut b.dark, &mut b.soil, &mut b.beds, &mut b.farm_ends] {
            v.clear();
        }
        // They know every station there is, wherever a player put it.
        b.stations = stations.into_iter().map(|(x, y, t)| (t, (x, y))).collect();
        b.plots = 0;
        b.skip.retain(|s| s.1 > self.tick);
        b.unreached.get_mut().retain(|s| s.2 > self.tick);
        let tick = self.tick;
        b.strikes.retain(|s| tick < s.2 + BUSY_FOR);
        let mut lights: Vec<P> = vec![];
        let mut floors: Vec<P> = vec![];
        let mut rock: Vec<P> = vec![];
        for (n, &(x0, x1, y0, y1)) in boxes.iter().enumerate() {
            for y in y0..y1 {
                for x in x0..x1 {
                    let seen = n > 0
                        && (main(x, y)
                            || boxes[1..n]
                                .iter()
                                .any(|b| (b.0..b.1).contains(&x) && (b.2..b.3).contains(&y)));
                    if seen {
                        continue;
                    }
                    let t = w.get(x, y);
                    if n == 0 && (x - hx).abs() >= REACH.0 {
                        if t == tile::TRUNK && grown(w, x, y) {
                            b.trees.push((x, y));
                        }
                        continue;
                    }
                    let d = tile_def(t);
                    if d.light[0] + d.light[1] + d.light[2] > 0.9 {
                        lights.push((x, y));
                    }
                    let open = |x: i32, y: i32| w.get(x, y) == tile::AIR || tile_def(w.get(x, y)).frail;
                    match t {
                        tile::TRUNK if grown(w, x, y) => {
                            b.trees.push((x, y));
                        }
                        tile::TALLGRASS | tile::ROOTS => b.grass.push((x, y)),
                        tile::BARLEY if w.meta(x, y) >= 3 => b.ripe.push((x, y)),
                        tile::BERRYBUSH if w.meta(x, y) == 0 => b.ripe.push((x, y)),
                        tile::MUSHROOM | tile::GLOWCAP => b.ripe.push((x, y)),
                        tile::BED => b.beds.push((x, y)),
                        tile::FARMSOIL => {
                            b.plots += 1;
                            // One more plot fits at the end of a row: grass or dirt with sky over it.
                            for s in [-1, 1] {
                                let e = (x + s, y);
                                let ground = matches!(w.get(e.0, e.1), tile::GRASS | tile::DIRT)
                                    || w.get(e.0, e.1) == tile::AIR && w.solid(e.0, e.1 + 1);
                                if ground && open(e.0, e.1 - 1) && open(e.0, e.1 - 2) && (e.0 - hx).abs() > 6
                                {
                                    b.farm_ends.push(e);
                                }
                            }
                        }
                        tile::GRASS | tile::DIRT | tile::SNOW
                            if (1..7).all(|d| open(x, y - d))
                                && (x - 3..=x + 3)
                                    .all(|c| !matches!(w.get(c, y - 1), tile::TRUNK | tile::SAPLING))
                                && (x - hx).abs() > 8 =>
                        {
                            b.soil.push((x, y));
                        }
                        _ if d.ore
                            && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                                .iter()
                                .any(|(a, c)| !w.solid(x + a, y + c)) =>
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
                        _ if d.solid
                            && (x - hx).abs() > 10
                            && wild(t)
                            && d.loose == super::db::Loose::No
                            && w.solid(x, y + 1)
                            && [-1, 1]
                                .iter()
                                .any(|s| path::open(w, x + s, y) && path::floor(w, x + s, y)) =>
                        {
                            rock.push((x, y));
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
        }
        let near = |a: P, b: P| (a.0 - b.0).abs() <= LIGHT_R && (a.1 - b.1).abs() <= LIGHT_R;
        // Rock faces are taken only where it is light: by day near the surface, or by a torch.
        let shown = |p: &P| daylight && p.1 <= w.surface_at(p.0) + 1 || lights.iter().any(|l| near(*l, *p));
        b.faces = rock.into_iter().filter(shown).collect();
        // Torches go where they light the most new floor, nearest a home first, a few at a time.
        let bases: Vec<P> = std::iter::once((hx, hy)).chain(outposts.iter().copied()).collect();
        let from = |p: &P| bases.iter().map(|b| (p.0 - b.0).abs() + (p.1 - b.1).abs()).min().unwrap_or(0);
        floors.sort_by_key(from);
        for f in floors {
            if b.dark.len() >= 6 {
                break;
            }
            if !b.reach.near(f, 1) {
                continue;
            }
            if !lights.iter().any(|l| near(*l, f)) {
                lights.push(f);
                b.dark.push(f);
            }
        }
        // Only what the Kin can get to: a sealed cave next door would fill the lists.
        let reach = &b.reach;
        // Shut in with next to nothing: the nearest few beyond are worth a stair or a bridge.
        let beyond = |v: &[P]| {
            let mut far: Vec<P> = v.iter().copied().filter(|p| !reach.near(*p, 1)).collect();
            far.sort_by_key(from);
            far.truncate(BEYOND);
            far
        };
        let (trees, grass) = (beyond(&b.trees), beyond(&b.grass));
        // Whoever is somewhere no way leads to from home still has what lies around them.
        let shut_in: Vec<P> =
            self.kin.iter().map(super::kin::Kin::tile).filter(|p| !reach.near(*p, 1)).collect();
        let beside = |p: P| shut_in.iter().any(|k| (k.0 - p.0).abs() + (k.1 - p.1).abs() < 16);
        for v in [&mut b.trees, &mut b.grass, &mut b.ripe, &mut b.ore, &mut b.faces, &mut b.farm_ends] {
            v.retain(|p| reach.near(*p, 1) || beside(*p));
        }
        b.buried.retain(|p| reach.near(*p, 3) || beside(*p));
        b.soil.retain(|p| reach.near((p.0, p.1 - 1), 1));
        for (v, far) in [(&mut b.trees, trees), (&mut b.grass, grass)] {
            if v.len() < 8 {
                v.extend(far);
            }
        }
        b.trees.sort_by_key(from);
        b.grass.sort_by_key(from);
        b.ore.sort_by_key(from);
        b.buried.sort_by_key(from);
        b.buried.truncate(40);
        b.faces.sort_by_key(from);
        let faces = std::mem::take(&mut b.faces);
        b.soil.sort_by_key(from);
        b.soil.truncate(24);
        b.farm_ends.sort_by_key(from);
        b.trail.retain(|p| !lights.iter().any(|l| near(*l, *p)));
        // Rock nobody may take, such as the walls of a home, is no use on the list.
        let faces =
            faces.into_iter().take(400).filter(|p| self.may_dig(*p, None, false).is_ok()).take(40).collect();
        self.ext.brain.faces = faces;
    }

    /// The nearest ripe thing to pick that nobody else is after; before the frost (`harvest`) only
    /// what stands out in the open.
    pub(super) fn ripe_near(&mut self, i: usize, from: P, harvest: bool) -> Option<P> {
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
        let hungry = self.food_days() < self.food_want().enough;
        ripe.into_iter()
            .filter(|p| !self.taken(i, *p) && !self.shunned(*p) && !self.wild(*p))
            // Nobody crosses the hills for one berry while the larder is stocked.
            .filter(|p| hungry || harvest || (p.0 - from.0).abs() < 45)
            .filter(|p| !harvest || self.outdoors(p.0, p.1))
            .min_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs())
    }

    /// The way to something ripe, if it is worth the walk: a berry across a chasm may be near on
    /// the map and a quarter of a day away on foot.
    pub(super) fn way_to_ripe(&self, from: P, p: P) -> Option<Vec<P>> {
        let days = self.food_days();
        let most = if days < 0.5 {
            240
        } else if days < 2.0 {
            90
        } else {
            60
        };
        self.route_beside(from, p, 4000).filter(|r| r.len() <= most)
    }

    /// Is this spot lit: open sky by day, a player's lantern, or a light close by?
    pub fn lit(&self, x: i32, y: i32) -> bool {
        let c = tile_center(x, y);
        self.players().iter().any(|p| p.distance(c) < LIGHT_R as f32) || self.lit_still(x, y)
    }
    /// Lit without a lantern: by the sky or by something that stays put.
    pub(super) fn lit_still(&self, x: i32, y: i32) -> bool {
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
    /// A tool of this class and tier that this Kin can use: in their hand or their pack.
    pub(super) fn has_tool(&self, i: usize, t: Tool, tier: u8) -> bool {
        self.kin_tool(i, t).is_some_and(|k| k.0 == t && k.2 >= tier)
    }
    pub(super) fn skipped(&self, p: P) -> bool {
        self.ext.brain.skip.iter().any(|s| s.0 == p)
    }
    /// Left alone for now: nobody could get there, or something went badly close by.
    pub(super) fn shunned(&self, p: P) -> bool {
        self.skipped(p) || self.scarred(p).is_some_and(|w| w != super::mind::Woe::DeadEnd)
    }
    pub(super) fn skip(&mut self, p: P) {
        // A search refused for the tick's budget says nothing about the spot.
        if self.ext.brain.cut.get() {
            return;
        }
        self.ext.brain.skip.push((p, self.tick + 1800));
    }
    /// Is somebody other than Kin `i` already at this job, or making their way to it?
    pub(super) fn taken(&self, i: usize, p: P) -> bool {
        self.kin.iter().enumerate().any(|(j, k)| {
            j != i
                && (k.gear.goal == Some(p)
                    || matches!(k.task, Task::Dig(q) | Task::Chop(q) | Task::Build(q) | Task::Gather(q) | Task::Fetch(q) if q == p))
        })
    }

    /// What is going on around the colony right now.
    pub fn situation(&self) -> Situation {
        let n = self.night_start();
        Situation {
            dusk: self.time > n - 0.12 && self.time <= n - 0.06,
            evening: self.time > n - 0.06 && !self.is_night(),
            night: self.is_night(),
            raid: self.ext.raid.is_some(),
            hungry: self.food_days() < self.food_want().hungry,
        }
    }

    // ---- what anyone free does -----------------------------------------------------------------

    /// Colony needs, most pressing first; what is most pressing depends on the hour and on what
    /// is short. True when the Kin has been given something to do.
    pub(super) fn kin_chores(&mut self, i: usize, from: P, s: Situation) -> bool {
        if self.kin[i].follow || self.kin[i].role == Role::Guard && self.trouble_due() {
            return false;
        }
        self.survey();
        // Food first when the larder runs low, light first as the day ends, then the usual, each
        // Kin leaning to what they are good at and fond of.
        let k = &self.kin[i];
        let fond = |t: Trait, n: i32| if k.has(t) { n } else { 0 };
        let good = |s: usize| (k.skills[s] * 2.5) as i32;
        let mut c = [
            (if s.hungry { 200 } else { 0 }, Chore::Feed),
            (90, Chore::Repair),
            (88, Chore::Prepare),
            (80, Chore::Tools),
            (if self.trouble_due() { 140 } else { 63 }, Chore::Arms),
            (64 + good(1) + if k.role == Role::Builder { 20 } else { 0 }, Chore::Site),
            (72, Chore::Beds),
            (if s.dusk { 150 } else { 70 }, Chore::Light),
            (if self.on_way(i, from) { 160 } else { 66 }, Chore::Way),
            (65, Chore::Clothes),
            (62 + fond(Trait::Tidy, 25), Chore::Haul),
            (60 + fond(Trait::Kindhearted, 45), Chore::Tend),
            (58 + good(3) + fond(Trait::Glutton, 10), Chore::Preserve),
            (55, Chore::Upgrade),
            (50 + good(0) + fond(Trait::Strong, 8), Chore::Stock),
            (52 + good(0) + if k.role == Role::Digger { 30 } else { 0 }, Chore::Mine),
            (45 + good(2) + fond(Trait::GreenThumb, 30), Chore::Farm),
            (40 + good(2) + fond(Trait::GreenThumb, 40), Chore::Replant),
            (30 + fond(Trait::Tidy, 20) + fond(Trait::Homebody, 20), Chore::Furnish),
        ];
        c.sort_by_key(|x| (-x.0, x.1 as u8));
        c.into_iter().filter(|x| x.0 > 0).any(|(_, w)| match w {
            Chore::Feed => self.feed_colony(i, from),
            Chore::Repair => self.repair(i, from),
            Chore::Prepare => self.prepare(i, from) || self.harvest(i, from),
            Chore::Tools => self.make_tools(i, from),
            Chore::Arms => self.arm_self(i, from),
            Chore::Site => self.site_chore(i, from),
            Chore::Beds => self.make_beds(i, from),
            Chore::Light => self.light_up(i, from),
            Chore::Way => self.lay_way(i, from, s),
            Chore::Clothes => self.make_clothes(i, from),
            Chore::Haul => self.haul(i, from),
            Chore::Tend => self.go_bandage(i, from),
            Chore::Preserve => self.preserve(i, from),
            Chore::Upgrade => self.upgrade_tools(i, from),
            Chore::Stock => self.stock_up(i, from),
            Chore::Mine => {
                let jobs = self.kin[i].gear.jobs;
                jobs[0] > 0 && self.job_mark(i, from, true, true)
                    || jobs[1] > 0 && self.job_mark(i, from, false, true)
            }
            Chore::Farm => self.extend_farm(i, from),
            Chore::Replant => self.replant(i, from),
            Chore::Furnish => self.furnish(i, from),
        })
    }

    /// Nothing asked and nothing short: something useful anyway, close to where they are and
    /// in the light. Raw things until there is plenty (stock.rs), then torches for the dark
    /// nearby, then whatever was dropped about. Guards too, on a quiet day: a raid or a tide
    /// calls them away at once.
    pub(super) fn busy_work(&mut self, i: usize, from: P) -> bool {
        if self.kin[i].follow || self.is_night() || self.tide.is_some() || self.ext.raid.is_some() {
            return false;
        }
        self.survey();
        for it in self.room_for() {
            let done = match it {
                item::WOOD => self.fell_for(i, from, true),
                item::FIBER => {
                    let grass = self.ext.brain.grass.clone();
                    self.go_dig(
                        i,
                        from,
                        &grass,
                        |t| matches!(t, tile::TALLGRASS | tile::ROOTS),
                        "Grass for rope. Or a bed.",
                    )
                }
                _ => self.dig_near(i, from, it),
            };
            if done {
                return true;
            }
        }
        self.light_up(i, from) || self.drops.iter().any(|d| d.age > 2.0) && self.job_fetch(i, from)
    }

    /// Open seams and rock faces of a material in the light within a short walk.
    fn dig_near(&mut self, i: usize, from: P, it: ItemId) -> bool {
        let ok = |g: &Game, p: &P| {
            let d = tile_def(g.world.get(p.0, p.1));
            (p.0 - from.0).abs() <= 30
                && (p.1 - from.1).abs() <= 16
                && d.item == Some(it)
                && d.power(g.kin_tool(i, d.tool)).1
                && g.lit_still(p.0, p.1)
        };
        let b = &self.ext.brain;
        let spots: Vec<P> = b.ore.iter().chain(&b.faces).copied().filter(|p| ok(self, p)).collect();
        !spots.is_empty()
            && self.go_dig(i, from, &spots, |t| tile_def(t).solid, "Might as well dig some while I am here.")
    }

    /// The larder is low: pick what is ripe, sow, and cook what would spoil.
    fn feed_colony(&mut self, i: usize, from: P) -> bool {
        self.job_grow(i, from) || self.job_forage(i, from) || self.job_cook(i, from)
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
                    if self.ext.year.mended.contains(&(x, y)) {
                        self.kin[i].think("There is a hole in that roof.");
                        self.remark(i, About::Roof);
                    } else {
                        self.kin[i].think("They broke it. We fix it.");
                    }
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
            // Whoever has none of the kind starts with any: a wooden pick digs the stone for a flint
            // one. What others have is no help, it is in their hands.
            let tier = if self.has_tool(i, t, 0) { tier } else { 0 };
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
                if making && self.may_make(r) {
                    continue;
                }
                if self.craft_or_gather(i, from, r, t == Tool::Axe, 2) {
                    return true;
                }
            }
            let why = if self.station_near_home(Station::Workbench) {
                format!("we need {} and I cannot make one yet", t.label())
            } else {
                self.kin[i].think("A Workbench would help. Then I make my own tools.");
                format!("we need {} and there is no Workbench to make it at", t.label())
            };
            self.kin[i].gear.stuck = why;
        }
        false
    }

    /// The best tier of a tool class the colony owns: in the Stores or in anyone's hands.
    pub(super) fn best_owned(&self, t: Tool) -> Option<u8> {
        let of = |it: ItemId| item_def(it).kind.tool().filter(|k| k.0 == t).map(|k| k.2);
        let stored = self.stores.iter().filter_map(|(it, _)| of(it));
        let held = (0..self.kin.len()).flat_map(|i| self.tools_of(i)).filter_map(of);
        stored.chain(held).max()
    }

    /// A better pick or axe when the Stores can spare what it takes: the next tier up, made at
    /// its station, smelting the bars first if need be.
    pub(super) fn upgrade_tools(&mut self, i: usize, from: P) -> bool {
        for t in [Tool::Pick, Tool::Axe] {
            // Each looks after their own, as they are the one who will use it.
            let Some(have) = self.kin_tool(i, t).filter(|k| k.0 == t).map(|k| k.2) else { continue };
            let mut next: Vec<(u8, usize)> = db()
                .recipes
                .iter()
                .enumerate()
                .filter_map(|(j, r)| {
                    let k = item_def(r.out).kind.tool()?;
                    (k.0 == t && k.2 > have && self.station_near_home(r.at)).then_some((k.2, j))
                })
                .collect();
            next.sort_unstable();
            // Any way to make the next one will do.
            let tier = next.first().map_or(0, |n| n.0);
            for (_, r) in next.into_iter().filter(|n| n.0 == tier) {
                if !self.kin.iter().any(|k| k.task == Task::Cook(r as u16)) && self.craft_chain(i, from, r, 1)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Crafts recipe `r` from what the Stores can spare, else first makes a short ingredient that
    /// can itself be made from what they can spare. Never gathers.
    fn craft_chain(&mut self, i: usize, from: P, r: usize, depth: u8) -> bool {
        let rec = &db().recipes[r];
        if self.may_make(r) {
            return self.kin_craft(i, from, r);
        }
        if depth == 0 {
            return false;
        }
        let keep = |it: ItemId| self.floor_for(r, it);
        let short: Vec<ItemId> =
            rec.needs.iter().filter(|(it, n)| self.stores.get(*it) < n + keep(*it)).map(|s| s.0).collect();
        short.into_iter().any(|it| {
            db().recipes
                .iter()
                .position(|q| q.out == it && self.station_near_home(q.at))
                .is_some_and(|q| self.craft_chain(i, from, q, depth - 1))
        })
    }

    /// Crafts recipe `r` if the Stores can spare it, else goes after the first missing thing it
    /// can get. Only the floor the player keeps (`kin.ron`) is never touched.
    pub(super) fn craft_or_gather(&mut self, i: usize, from: P, r: usize, hands: bool, depth: u8) -> bool {
        let rec = &db().recipes[r];
        if self.may_make(r) {
            return self.kin_craft(i, from, r);
        }
        let keep = |it: ItemId| self.floor_for(r, it);
        let short: Vec<(ItemId, u32)> = rec
            .needs
            .iter()
            .filter(|(it, n)| self.stores.get(*it) < n + keep(*it))
            .map(|(it, n)| (*it, n + keep(*it) - self.stores.get(*it)))
            .collect();
        short.into_iter().any(|(it, n)| self.get_item(i, from, it, n, hands, depth))
    }

    /// Goes to fetch, make or gather `n` of an item for the Stores.
    pub(super) fn get_item(&mut self, i: usize, from: P, it: ItemId, n: u32, hands: bool, depth: u8) -> bool {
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
                self.go_dig(
                    i,
                    from,
                    &grass,
                    |t| matches!(t, tile::TALLGRASS | tile::ROOTS),
                    "Grass for rope. Or a bed.",
                )
            }
            _ => self.mine_for(i, from, it),
        }
    }

    /// Ore from open seams, then from just behind the rock of a lit tunnel, then plain rock and
    /// earth from the side of a lit passage. When there is ore only a better tool could take,
    /// somebody makes that tool.
    fn mine_for(&mut self, i: usize, from: P, it: ItemId) -> bool {
        let tier_ok = |g: &Game, p: P| {
            let d = tile_def(g.world.get(p.0, p.1));
            d.item == Some(it) && d.power(g.kin_tool(i, d.tool)).1
        };
        let ore: Vec<P> = self.ext.brain.ore.iter().copied().filter(|p| tier_ok(self, *p)).collect();
        if self.go_dig(i, from, &ore, |t| tile_def(t).ore, "That seam has our name on it.") {
            return true;
        }
        let buried: Vec<P> = self.ext.brain.buried.iter().copied().filter(|p| tier_ok(self, *p)).collect();
        if self.prospect(i, from, &buried) {
            return true;
        }
        let faces: Vec<P> = self.ext.brain.faces.iter().copied().filter(|p| tier_ok(self, *p)).collect();
        if self.go_dig(i, from, &faces, wild, "Good stone, this.") {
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
            self.lacks(i, t, tier);
        }
        false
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
        // The rules are many, and every block is asked about from all sides: once is enough.
        let asked: std::cell::RefCell<std::collections::HashMap<P, Option<i32>, path::Fast>> =
            std::cell::RefCell::default();
        let cost = |q: P| {
            *asked.borrow_mut().entry(q).or_insert_with(|| {
                let d = tile_def(w.get(q.0, q.1));
                let plain = d.ore || matches!(d.item, Some(item::STONE | item::DIRT | item::CLAY));
                let ok = plain && self.may_dig(q, None, false).is_ok();
                (ok && d.power(self.kin_tool(i, d.tool)).1).then(|| 30 + (d.hard * 10.0) as i32)
            })
        };
        let near = |q: P| (q.0 - p.0).abs() + (q.1 - p.1).abs() == 1 && path::footing(w, q.0, q.1);
        if !self.room(BEHIND) {
            return None;
        }
        let rules = path::Rules {
            max: BEHIND,
            dig: Some(&cost),
            spent: Some(&self.ext.brain.nodes),
            ..Default::default()
        };
        let (r, _) = path::route(w, from, p, &rules, |q, _| near(q))?;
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
        // With wood in the Stores, nobody walks half a day for one more tree.
        if self.stores.get(item::WOOD) >= 40 {
            trees.retain(|p| (p.0 - self.base_near(*p).0).abs() < 90);
        }
        self.mine_first(i, from, &mut trees);
        let mut far = vec![];
        for p in trees.into_iter().take(6) {
            if self.world.get(p.0, p.1) != tile::TRUNK
                || self.taken(i, p)
                || self.skipped(p)
                || self.wild(p)
                || self.may_chop(p, false).is_err()
            {
                continue;
            }
            let known = self.ext.brain.reach.near(p, 1);
            match known.then(|| self.route_beside(from, p, 8000)).flatten() {
                Some(r) => {
                    let t = if axe { "Sorry, tree." } else { "No axe. Fine. Fists it is." };
                    self.kin[i].think(t);
                    self.remark(i, About::Wood);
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
            // Refused for this tick's budget says nothing about the way there.
            if self.ext.brain.cut.get() {
                return false;
            }
            self.skip(*p);
        }
        false
    }

    /// Digs the nearest reachable spot of a list that the rules allow.
    pub(super) fn go_dig(
        &mut self,
        i: usize,
        from: P,
        spots: &[P],
        kind: fn(TileId) -> bool,
        thought: &str,
    ) -> bool {
        let mut tries = 0;
        let mut c: Vec<P> = spots.to_vec();
        self.mine_first(i, from, &mut c);
        let mut far = vec![];
        for p in c {
            if !kind(self.world.get(p.0, p.1)) || self.taken(i, p) || self.shunned(p) || self.wild(p) {
                continue;
            }
            if self.may_dig(p, None, false).is_err() {
                continue;
            }
            tries += 1;
            if tries > 3 {
                break;
            }
            let known = self.ext.brain.reach.near(p, 1);
            match known.then(|| self.route_beside(from, p, 3000)).flatten() {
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
    pub(super) fn kin_craft(&mut self, i: usize, from: P, r: usize) -> bool {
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

    /// A bed for everyone: when Kin outnumber the beds, one is made and put down in a Bedroom
    /// if there is space in one, else under a roof by the first campfire.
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
        // A room is on the way with beds of its own: no bed goes out in the open meanwhile.
        let raising = self.ext.mind.site.is_some() || self.ext.brain.hunt.is_some();
        if beds + placing >= self.kin.len() || raising {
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
        // Inside a Bedroom first, the nearest to this Kin; then under a roof by the first campfire.
        let (hx, hy) = self.world.hearth;
        let bedrooms = self.ext.rooms.list.iter().filter(|r| r.kind == super::rooms::Kind::Bedroom);
        let inside = bedrooms.flat_map(|r| r.tiles.iter().copied());
        let mut spots: Vec<(bool, bool, i32, P)> = (hy - 4..=hy + 4)
            .flat_map(|y| (hx - 30..=hx + 30).map(move |x| (x, y)))
            .filter(|p| (p.0 - hx).abs() > 3)
            .chain(inside)
            .filter(|p| path::spot(&self.world, p.0, p.1))
            .filter(|p| !self.marks.contains_key(p) && self.can_place(item::BED, p.0, p.1, false))
            .map(|p| {
                let roomed = self.ext.rooms.at(p).is_some_and(|r| r.kind == super::rooms::Kind::Bedroom);
                (!roomed, !self.home_at(p).good(), (p.0 - from.0).abs() + (p.1 - from.1).abs(), p)
            })
            .collect();
        spots.sort_unstable();
        let id = self.kin[i].id;
        for (_, _, _, p) in spots.into_iter().take(3) {
            if let Some(r) = self.route_beside(from, p, 4000) {
                self.marks.insert(p, MarkEntry { mark: Mark::Build(item::BED), by: id, retry: 0 });
                self.kin[i].think("A bed for the new one.");
                self.kin[i].go(r, Task::Build(p));
                return true;
            }
        }
        false
    }

    /// Torches where the floor around home lies in the dark, and on dark stretches of the
    /// routes the Kin walk.
    fn light_up(&mut self, i: usize, from: P) -> bool {
        if self.ext.brain.dark.is_empty() && self.ext.brain.trail.is_empty() {
            return false;
        }
        if self.stores.get(item::TORCH) == 0 {
            return self.get_item(i, from, item::TORCH, 1, false, 1);
        }
        let id = self.kin[i].id;
        let mut spots = self.ext.brain.dark.clone();
        spots.extend(self.ext.brain.trail.iter().copied());
        for p in spots {
            if self.taken(i, p)
                || self.skipped(p)
                || self.site_keeps(p)
                || self.lit(p.0, p.1)
                || !self.can_place(item::TORCH, p.0, p.1, false)
            {
                self.ext.brain.dark.retain(|d| *d != p);
                self.ext.brain.trail.retain(|d| *d != p);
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

    /// Remembers dark floors along a route just walked, to be lit later.
    pub(super) fn note_trail(&mut self, route: &[P]) {
        // Around homes, and wherever a player has work marked.
        let mut from = self.bases();
        from.extend(self.marks.keys().filter(|p| !self.ext.mind.plans.contains(p)).take(12));
        for p in route.iter().step_by(4) {
            let b = &self.ext.brain;
            // Far off, a torch now and then marks an expedition's way. Lighting every cave the Kin
            // ever walked through is no work worth doing.
            if from.iter().all(|b| (b.0 - p.0).abs() + (b.1 - p.1).abs() > LIT_FAR)
                || b.trail.len() >= TRAIL
                || b.trail.iter().any(|t| (t.0 - p.0).abs() + (t.1 - p.1).abs() < LIGHT_R)
            {
                continue;
            }
            let w = &self.world;
            let floor = w.solid(p.0, p.1 + 1) && w.get(p.0, p.1) == tile::AIR && w.liquid(p.0, p.1).0 == 0;
            if floor && p.1 > w.surface_at(p.0) + 2 && !self.lit_still(p.0, p.1) {
                self.ext.brain.trail.push(*p);
            }
        }
    }

    /// Fresh food is cooked before it goes off, and surplus barley baked, at a Kitchen.
    fn preserve(&mut self, i: usize, from: P) -> bool {
        if !self.station_near_home(Station::Kitchen) || self.food_days() > self.food_want().most {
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

    /// Keeps the Stores at their usual levels (`kin.ron`), and arrows once something can shoot
    /// them.
    fn stock_up(&mut self, i: usize, from: P) -> bool {
        self.stock(i, from, false)
    }
    /// The same, but only what can be made at a station from what is there.
    pub(super) fn make_stock(&mut self, i: usize, from: P) -> bool {
        self.stock(i, from, true)
    }
    fn stock(&mut self, i: usize, from: P, craft: bool) -> bool {
        // Each thing gets its share of hands: nobody joins a job that has enough already, unless
        // there is nothing else.
        let crowd = (self.kin.len() / 3).max(1);
        let mut lines: Vec<(bool, ItemId, u32)> = kin_data()
            .stock
            .iter()
            .map(|s| {
                let on = |k: &&super::kin::Kin| k.gear.duty == Some(s.item) && k.task != Task::Idle;
                (self.kin.iter().filter(on).count() >= crowd, s.item, self.want(s.item).line)
            })
            .collect();
        lines.sort_by_key(|l| l.0);
        for (_, it, want) in lines {
            let have = self.stores.get(it);
            if have >= want {
                continue;
            }
            // Never drain one stock line to fill another: what goes in must stay the fuller of
            // the two.
            let spare = |g: &Game, r: usize| {
                g.may_make(r)
                    && db().recipes[r].needs.iter().all(|(n, k)| {
                        let line = g.want(*n).line;
                        let left = g.stores.get(*n).saturating_sub(*k);
                        left * want >= line * (have + db().recipes[r].n)
                    })
            };
            if let Some(r) = db().recipes.iter().position(|r| r.out == it && self.station_near_home(r.at)) {
                let r = (r..db().recipes.len())
                    .filter(|j| db().recipes[*j].out == it)
                    .find(|j| spare(self, *j))
                    .unwrap_or(r);
                if spare(self, r) && self.kin_craft(i, from, r) {
                    self.kin[i].gear.duty = Some(it);
                    return true;
                }
                continue;
            }
            if !craft && self.get_item(i, from, it, want - have, false, 0) {
                self.kin[i].gear.duty = Some(it);
                return true;
            }
        }
        false
    }

    /// One more farm plot at the end of a row, while the larder is short and there are fewer
    /// plots than mouths to feed: the ground is dug out, then a plot is put in.
    fn extend_farm(&mut self, i: usize, from: P) -> bool {
        let want = (self.kin.len() * PLOTS_PER_KIN).min(PLOTS_MAX);
        let b = &self.ext.brain;
        if b.plots == 0
            || b.plots >= want
            || self.food_days() > self.food_want().full
            || b.farm_ends.is_empty()
        {
            return false;
        }
        let id = self.kin[i].id;
        for p in self.ext.brain.farm_ends.clone() {
            if self.taken(i, p) || self.skipped(p) || self.marks.contains_key(&p) || self.frozen_field(p) {
                continue;
            }
            let open = self.world.get(p.0, p.1) == tile::AIR;
            if !open && self.may_dig(p, None, false).is_err() {
                continue;
            }
            if open && self.stores.get(item::FARMSOIL) == 0 {
                let rec =
                    db().recipes.iter().position(|r| r.out == item::FARMSOIL && self.station_near_home(r.at));
                return rec.is_some_and(|r| self.may_make(r) && self.kin_craft(i, from, r));
            }
            let Some(r) = self.route_beside(from, p, 3000) else {
                self.skip(p);
                continue;
            };
            // The ground is dug out first; the plot goes in once it is open.
            if open {
                self.marks.insert(p, MarkEntry { mark: Mark::Build(item::FARMSOIL), by: id, retry: 0 });
                self.kin[i].think("Room for one more row.");
                self.kin[i].go(r, Task::Build(p));
            } else {
                self.kin[i].think("Clearing a row for the farm.");
                self.kin[i].go(r, Task::Dig(p));
            }
            return true;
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
            // Not where a room goes up: a tree in the doorway kept its door out for good.
            let built = self.ext.mind.site.as_ref().is_some_and(|s| s.covers(p));
            if built || self.taken(i, p) || self.skipped(p) || !self.can_place(item::SAPLING, p.0, p.1, false)
            {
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
    pub(super) fn platforms(&self) -> u32 {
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
        if have == 0 || !self.room(LAY_SEARCH) {
            return false;
        }
        let w = &self.world;
        let ok = |b: P| !self.ext.repairs.iter().any(|r| (r.0, r.1) == b) && !self.marks.contains_key(&b);
        let rules = path::Rules {
            max: LAY_SEARCH,
            build: Some(&ok),
            spent: Some(&self.ext.brain.nodes),
            ..Default::default()
        };
        let Some((route, lay)) = path::route(w, from, t, &rules, |p, laid| goal(self, p, laid)) else {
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

    // ---- trouble -------------------------------------------------------------------------------

    /// Is anybody standing in this tile?
    pub fn tile_taken(&self, p: P) -> bool {
        let b = Body::new(tile_center(p.0, p.1) + vec2(0.0, 0.5), 0.98, 0.98);
        self.player_in(&b)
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
        // Shut in under the ice they do not wait until they are short of breath.
        let ice = |p: P| super::ice::is_ice(self.world.get(p.0, p.1 - 1));
        let breathless = under > 7.0 || under > 3.0 && (0..9).any(|d| ice((x, y - d)));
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
        let rules =
            path::Rules { max: 1200, lava: true, spent: Some(&self.ext.brain.nodes), ..Default::default() };
        let out = |goal: &dyn Fn(P) -> bool| {
            path::route(w, (x, y), (x, y - 4), &rules, |p, _| goal(p)).map(|r| r.0)
        };
        let r = out(&|p| safe(p) && path::stands(w, p.0, p.1, true))
            .or_else(|| out(&safe))
            // No way out but up: a head against the ice breaks it from below (ice.rs).
            .or_else(|| out(&|p| ice(p) && w.wet(p.0, p.1)));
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
            let mut free: Vec<(usize, i32)> = (0..self.kin.len())
                .filter(|h| *h != j)
                .filter(|h| {
                    let k = &self.kin[*h];
                    k.downed <= 0.0
                        && !k.follow
                        && !k.shaken(self.tick, super::threat::BREATH)
                        && !matches!(k.task, Task::Help(_))
                        && k.hp > k.max_hp() * 0.3
                })
                .map(|h| (h, (self.kin[h].tile().0 - t.0).abs() + (self.kin[h].tile().1 - t.1).abs()))
                .filter(|(_, d)| *d < 60)
                .collect();
            free.sort_by_key(|(h, d)| (*d, *h));
            let free: Vec<usize> = free.into_iter().map(|f| f.0).take(3).collect();
            // As many as it takes to bring them out, and nobody where it would only cost more.
            let Some(n) = (1..=free.len()).find(|n| self.can_rescue(&free[..*n], t)) else { continue };
            let near = |p: P| (p.0 - t.0).abs() <= 1 && (p.1 - t.1).abs() <= 1;
            for &h in &free[..n] {
                let Some(r) = self.way(self.kin[h].tile(), t, 4000, near) else { continue };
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
        // Only through the mountain's own rock and earth: never through what people built.
        if !self.room(DIG_SEARCH) {
            return false;
        }
        let asked: std::cell::RefCell<std::collections::HashMap<P, Option<i32>, path::Fast>> =
            std::cell::RefCell::default();
        let price = |p: P| {
            let d = tile_def(w.get(p.0, p.1));
            let (pw, ok) = d.power(self.kin_tool(i, d.tool));
            let wet =
                [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| w.liquid(p.0 + a, p.1 + b).0 > 0);
            let theirs = !wild(w.get(p.0, p.1)) || self.ext.placed.contains(&p);
            (ok && !wet && !theirs && d.loose != super::db::Loose::Sand)
                .then(|| 20 + (d.hard / pw * 10.0) as i32)
        };
        let cost = |p: P| *asked.borrow_mut().entry(p).or_insert_with(|| price(p));
        let goal = |p: P| (p.0 - to.0).abs() <= 2 && (p.1 - to.1).abs() <= 2;
        let rules = path::Rules {
            max: DIG_SEARCH,
            dig: Some(&cost),
            spent: Some(&self.ext.brain.nodes),
            ..Default::default()
        };
        let Some((r, _)) = path::route(w, from, to, &rules, |p, _| goal(p)) else { return false };
        let Some(k) = r.iter().position(|p| self.world.solid(p.0, p.1)) else { return false };
        let (target, way) = (r[k], r[..k].to_vec());
        let me = &mut self.kin[i];
        me.think("Walled in. Right. Out the hard way.");
        me.go(way, Task::Dig(target));
        me.gear.ordered = true;
        true
    }

    /// Creatures a walk should give room to: anything hostile within reach of a route.
    fn danger(&self, from: P) -> Vec<P> {
        self.mobs
            .iter()
            .filter(|m| super::threat::hostile(m))
            .map(|m| m.body.tile())
            .filter(|p| (p.0 - from.0).abs() < 80 && (p.1 - from.1).abs() < 60)
            .collect()
    }

    /// A Kin's walk: around creatures, never through lava, counted against the thinking budget.
    pub(super) fn way(&self, from: P, toward: P, max: usize, goal: impl Fn(P) -> bool) -> Option<Vec<P>> {
        let avoid = self.danger(from);
        // A long way along paths everyone knows costs nothing to think of, if it is no great
        // detour.
        let away = (from.0 - toward.0).abs() + (from.1 - toward.1).abs();
        let short = |v: &Vec<P>| v.len() as i32 <= away * 2;
        let far = away > FAR_OFF;
        let known = if far { self.known_way(from, toward, &avoid, &goal) } else { None };
        if known.as_ref().is_some_and(short) {
            return known;
        }
        let max = max.min(LOOK);
        if !self.has_room(max)
            && !far
            && let Some(v) = self.known_way(from, toward, &avoid, &goal).filter(short)
        {
            // No more searches in this tick, but the way everyone knows is as good when it is short.
            return Some(v);
        }
        if !self.room(max) {
            return None;
        }
        let rules =
            path::Rules { max, avoid: &avoid, spent: Some(&self.ext.brain.nodes), ..Default::default() };
        let found = path::route(&self.world, from, toward, &rules, |p, _| goal(p)).map(|r| r.0);
        found.or_else(|| if far { known } else { self.known_way(from, toward, &avoid, &goal) })
    }
    /// Too far to search out: along the ways everyone knows, by way of home if need be. The map
    /// may be a little old, so every step is looked at again.
    fn known_way(&self, from: P, toward: P, avoid: &[P], goal: &impl Fn(P) -> bool) -> Option<Vec<P>> {
        let reach = &self.ext.brain.reach;
        if !reach.ready {
            return None;
        }
        let mut near: Vec<P> =
            (-2..=2).flat_map(|y| (-2..=2).map(move |x| (toward.0 + x, toward.1 + y))).collect();
        near.sort_by_key(|p| (p.0 - toward.0).abs() + (p.1 - toward.1).abs());
        let to = near.into_iter().find(|p| reach.has(*p) && goal(*p))?;
        // In a tunnel dug since the map was made, or off to one side: first back onto it.
        let mut v = if reach.has(from) { vec![from] } else { self.rejoin(from, toward, avoid)? };
        let on = reach.between(&self.world, v.pop()?, to)?;
        v.extend(on);
        let ok = v.windows(2).all(|s| path::step_ok(&self.world, s[0], s[1]))
            && !v.iter().any(|p| avoid.iter().any(|a| (a.0 - p.0).abs() + (a.1 - p.1).abs() < 6));
        ok.then_some(v)
    }
    /// From somewhere off the map to the nearest spot on it.
    fn rejoin(&self, from: P, toward: P, avoid: &[P]) -> Option<Vec<P>> {
        if !self.room(REJOIN) {
            return None;
        }
        let spent = Some(&self.ext.brain.nodes);
        let rules = path::Rules { max: REJOIN, avoid, spent, ..Default::default() };
        path::route(&self.world, from, toward, &rules, |p, _| self.ext.brain.reach.has(p)).map(|r| r.0)
    }

    /// May a search of up to `max` tiles run now? No when it could take the tick past its ceiling:
    /// then whoever asks has to come again.
    pub(super) fn room(&self, max: usize) -> bool {
        let ok = self.has_room(max);
        self.ext.brain.refused.set(!ok);
        if !ok {
            self.ext.brain.cut.set(true);
        }
        ok
    }
    fn has_room(&self, max: usize) -> bool {
        let b = &self.ext.brain;
        b.limit.is_none_or(|l| b.nodes.get() + max as u64 <= l)
    }

    /// Has this tick's thinking budget run out?
    pub(super) fn thought_out(&self) -> bool {
        self.ext.brain.nodes.get() - self.ext.brain.tick_nodes > BUDGET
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
                Some(Mark::Build(item::FARMSOIL)) => Some(("Adding a row to the farm".into(), "farm")),
                _ if self.ext.year.mended.contains(&p) => {
                    Some(("Closing a hole in the roof".into(), "build"))
                }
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
        if (x - hx).abs() > 90 || (y - hy).abs() > 40 || tile_def(t).item.is_none() {
            return;
        }
        if self.ext.repairs.len() < 64 && !self.ext.repairs.iter().any(|r| (r.0, r.1) == (x, y)) {
            self.ext.repairs.push((x, y, t));
        }
    }

    /// Records a tool or thing a Kin made, in the chronicle the first time.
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
            self.tell(Tale::Craft, &who, &item_def(out).label, "", 0);
            let at = self.kin[i].body.center();
            self.fx.push(Fx::Ring { at, r: 4.0, color: [1.0, 0.85, 0.5], ping: false });
        }
    }
}
