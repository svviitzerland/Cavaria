//! A* for the Kin. They are small (one tile) and climb anything with a wall behind or beside it.
use super::db::{tile, tile_def};
use super::world::World;
use std::cell::Cell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

pub type P = (i32, i32);

/// A cheap hasher for tile keys. Searches hash every tile they touch, and the default hasher
/// was a large share of the time Kin spent thinking. The tables are never walked in order, so
/// routes come out the same.
#[derive(Default)]
pub struct TileHasher(u64);
impl Hasher for TileHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.write_u64(u64::from(*b));
        }
    }
    fn write_i32(&mut self, n: i32) {
        self.write_u64(u64::from(n.cast_unsigned()));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}
pub type Fast = BuildHasherDefault<TileHasher>;
/// A route, and the platforms it needs: the index of the step that needs one, and where it goes.
pub type Laid = (Vec<P>, Vec<(usize, P)>);

pub fn open(w: &World, x: i32, y: i32) -> bool {
    let t = w.get(x, y);
    World::inside(x, y) && (!tile_def(t).solid || t == tile::DOOR)
}
/// Can a Kin hold on here without falling? A corner below to one side counts, for stepping
/// round the top of a ledge, but nobody walks from one corner hold to the next over a hole.
pub fn footing(w: &World, x: i32, y: i32) -> bool {
    holds(w, x, y) || w.solid(x - 1, y + 1) || w.solid(x + 1, y + 1)
}
/// Held without leaning on a corner: ground, a platform, rock beside, a back wall, a ladder or
/// deep water.
pub fn holds(w: &World, x: i32, y: i32) -> bool {
    w.solid(x, y + 1)
        || w.solid(x - 1, y)
        || w.solid(x + 1, y)
        || w.wall(x, y) != 0
        || deep_water(w, x, y)
        || tile_def(w.get(x, y)).climb
        || tile_def(w.get(x, y + 1)).platform
        || tile_def(w.get(x, y)).platform
}
/// Nothing to hold on to but the wall behind: that can be climbed, but in the middle of a cave or a
/// hall it looks like floating.
pub fn bare(w: &World, x: i32, y: i32) -> bool {
    w.wall(x, y) != 0
        && !rests(w, x, y, false)
        && !w.solid(x - 1, y)
        && !w.solid(x + 1, y)
        && !tile_def(w.get(x, y)).climb
}
/// Water deep enough to float in. Lava holds nobody up: it only burns.
pub fn deep_water(w: &World, x: i32, y: i32) -> bool {
    let (l, lava) = w.liquid(x, y);
    l > 50 && !lava
}
/// Lava deep enough to burn.
pub fn lava(w: &World, x: i32, y: i32) -> bool {
    let (l, lava) = w.liquid(x, y);
    lava && l > 10
}
/// Ground right underfoot, to jump from or land on.
pub fn floor(w: &World, x: i32, y: i32) -> bool {
    w.solid(x, y + 1) || tile_def(w.get(x, y + 1)).platform
}
/// Is the step from `a` to the next route tile `b` a hop: a jump over a gap, or a step up a ledge?
pub fn hop(w: &World, a: P, b: P) -> bool {
    (b.0 - a.0).abs() > 1 || b.1 < a.1 && b.0 != a.0 && w.solid(b.0, a.1) && w.get(b.0, a.1) != tile::DOOR
}
/// Can a route still go from `a` to the next tile `b`, as the ground is now? Routes are planned
/// once; this catches the floor being dug away under someone on the way.
pub fn step_ok(w: &World, a: P, b: P) -> bool {
    if a == b || !open(w, b.0, b.1) {
        return a == b;
    }
    if hop(w, a, b) {
        return floor(w, b.0, b.1);
    }
    let dy = b.1 - a.1;
    // Never through a corner.
    if dy != 0 && a.0 != b.0 && !(open(w, b.0, a.1) && open(w, a.0, b.1)) {
        return false;
    }
    !(dy == 0 && !holds(w, a.0, a.1) && !holds(w, b.0, b.1) || dy < 0 && !footing(w, b.0, b.1))
}
/// The same way walked the other way round. What was a hop up onto a ledge is a step out and then
/// down. Whether every step holds is still to be checked with `step_ok`.
pub fn back(w: &World, way: &[P]) -> Vec<P> {
    let mut v: Vec<P> = Vec::with_capacity(way.len());
    for &b in way.iter().rev() {
        if let Some(&a) = v.last()
            && b.1 > a.1
            && (b.0 - a.0).abs() == 1
            && !open(w, a.0, b.1)
        {
            v.push((b.0, a.1));
        }
        v.push(b);
    }
    v
}
/// Can this one step also be walked back?
pub fn returns(w: &World, a: P, b: P) -> bool {
    back(w, &[a, b]).windows(2).all(|s| step_ok(w, s[0], s[1]))
}
// What a search wants to know of a tile, as bits.
const KNOWN: u8 = 1;
const OPEN: u8 = 2;
const HOLDS: u8 = 4;
const FOOTING: u8 = 8;
const FLOOR: u8 = 16;
const BARE: u8 = 32;
fn facts(w: &World, (x, y): P) -> u8 {
    let bit = |on: bool, b: u8| if on { b } else { 0 };
    let holds = holds(w, x, y);
    KNOWN
        | bit(open(w, x, y), OPEN)
        | bit(holds, HOLDS)
        | bit(holds || w.solid(x - 1, y + 1) || w.solid(x + 1, y + 1), FOOTING)
        | bit(floor(w, x, y), FLOOR)
        | bit(bare(w, x, y), BARE)
}
/// The land as one search sees it. Every tile is asked about a dozen times by its neighbours, and
/// in the open air each time again all the way down, so what was seen is kept: one square of land
/// that moves along, a tile further off taking the place of the one it falls on.
struct Sight<'a> {
    w: &'a World,
    avoid: &'a [P],
    seen: std::cell::RefCell<Vec<(P, u8, i32)>>,
}
/// Side of that square, a power of two.
const SIGHT: i32 = 64;
impl Sight<'_> {
    fn at(&self, p: P) -> (u8, i32) {
        let k = ((p.0 & (SIGHT - 1)) + (p.1 & (SIGHT - 1)) * SIGHT) as usize;
        let mut v = self.seen.borrow_mut();
        if v[k].0 != p || v[k].1 == 0 {
            v[k] = (p, facts(self.w, p), self.dread(p));
        }
        (v[k].1, v[k].2)
    }
    fn look(&self, p: P) -> u8 {
        self.at(p).0
    }
    fn open(&self, x: i32, y: i32) -> bool {
        self.look((x, y)) & OPEN != 0
    }
    fn holds(&self, x: i32, y: i32) -> bool {
        self.look((x, y)) & HOLDS != 0
    }
    fn footing(&self, x: i32, y: i32) -> bool {
        self.look((x, y)) & FOOTING != 0
    }
    /// Room given to creatures: the closer, the dearer.
    fn dread(&self, q: P) -> i32 {
        let near = |a: &P| (AVOID_R - (a.0 - q.0).abs().max((a.1 - q.1).abs())).max(0) * AVOID_COST;
        self.avoid.iter().map(near).sum()
    }
    /// Free-fall tiles below `q` before something can be held. Short drops are fine; long ones are
    /// how people break legs, so routes avoid them when there is a wall to climb down instead.
    fn drop_below(&self, q: P) -> i32 {
        (0..12).take_while(|d| self.look((q.0, q.1 + d)) & (OPEN | FOOTING) == OPEN).count() as i32
    }
}
/// Jumps from a floor over a gap of one to three tiles, landing up to one higher or two lower.
/// Only looked for where the very next tile has no floor, so plain ground costs nothing extra.
fn jumps(w: &World, look: &impl Fn(P) -> u8, p: P, out: &mut Vec<(P, i32)>) {
    let open = |x: i32, y: i32| look((x, y)) & OPEN != 0;
    let floor = |x: i32, y: i32| look((x, y)) & FLOOR != 0;
    if !floor(p.0, p.1) || !open(p.0, p.1 - 1) {
        return;
    }
    for s in [-1, 1] {
        let next = (p.0 + s, p.1);
        if !open(next.0, next.1) || floor(next.0, next.1) {
            continue;
        }
        for d in 2..=4 {
            for dy in -1..=2 {
                let q = (p.0 + s * d, p.1 + dy);
                if !open(q.0, q.1) || !floor(q.0, q.1) || lava(w, q.0, q.1) {
                    continue;
                }
                let (top, bot) = (p.1.min(q.1) - 1, p.1.max(q.1));
                // Down onto a ledge under a roof is no jump: they would come down on that roof.
                let clear = (p.1..=q.1).all(|r| open(q.0, r));
                if clear && (1..d).all(|k| (top..=bot).all(|r| open(p.0 + s * k, r))) {
                    out.push((q, 10 * d + 4 + if dy < 0 { 6 } else { 0 }));
                }
            }
        }
    }
}

/// Whether someone can rest on this tile without moving: ground or a platform right below, or
/// something to hold. The diagonal support `footing` allows is only for stepping across gaps;
/// anyone who stops over a gap falls. Sleepers hold on to nothing.
pub fn rests(w: &World, x: i32, y: i32, awake: bool) -> bool {
    w.solid(x, y + 1)
        || tile_def(w.get(x, y + 1)).platform
        || tile_def(w.get(x, y)).platform
        || deep_water(w, x, y)
        || awake
            && (tile_def(w.get(x, y)).climb || w.solid(x - 1, y) || w.solid(x + 1, y) || w.wall(x, y) != 0)
}

/// Whether someone can stand here idle: ground, a platform or a ladder, never a bare wall.
/// Hanging on to rock is for the moment of work, not for waiting about.
pub fn stands(w: &World, x: i32, y: i32, awake: bool) -> bool {
    rests(w, x, y, false) || awake && tile_def(w.get(x, y)).climb
}

/// Nothing deep enough to swim or burn in. People cross water, but nobody stops in it.
pub fn dry(w: &World, x: i32, y: i32) -> bool {
    !deep_water(w, x, y) && !lava(w, x, y)
}

/// A place to stop beside somebody at `who`: on land, unless they are in the water themselves.
pub fn beside(w: &World, p: P, who: P) -> bool {
    stands(w, p.0, p.1, true) && (dry(w, p.0, p.1) || !dry(w, who.0, who.1))
}

/// A good place to wait, sit or sleep: dry, firm underfoot and not at the lip of a drop.
pub fn spot(w: &World, x: i32, y: i32) -> bool {
    dry(w, x, y) && stands(w, x, y, true) && [-1, 1].iter().all(|s| !open(w, x + s, y) || floor(w, x + s, y))
}

/// What a search may do besides walking, and what it keeps clear of.
#[derive(Default)]
pub struct Rules<'a> {
    /// Tiles looked at before giving up.
    pub max: usize,
    /// Solid tiles that may be dug through, and at what extra cost.
    pub dig: Option<&'a dyn Fn(P) -> Option<i32>>,
    /// Tiles that may take a platform.
    pub build: Option<&'a dyn Fn(P) -> bool>,
    /// Creatures to give a wide berth.
    pub avoid: &'a [P],
    /// Wading through lava, at a high price: only to get out of it.
    pub lava: bool,
    /// Only steps that can be taken back as well.
    pub both: bool,
    /// Counts the tiles looked at, for the colony's thinking budget.
    pub spent: Option<&'a Cell<u64>>,
}
impl Rules<'_> {
    pub fn walk(max: usize) -> Self {
        Rules { max, ..Default::default() }
    }
}

/// Finds a path to any tile accepted by `goal`. `toward` only guides the search.
pub fn find(w: &World, from: P, toward: P, max: usize, goal: impl Fn(P) -> bool) -> Option<Vec<P>> {
    route(w, from, toward, &Rules::walk(max), |p, _| goal(p)).map(|r| r.0)
}

/// Like `find`, but solid tiles for which `dig` gives a cost may be dug through. Used by Kin who
/// are walled in: the route says which block to take out first.
pub fn find_digging(
    w: &World,
    from: P,
    toward: P,
    max: usize,
    dig: impl Fn(P) -> Option<i32>,
    goal: impl Fn(P) -> bool,
) -> Option<Vec<P>> {
    route(w, from, toward, &Rules { max, dig: Some(&dig), ..Default::default() }, |p, _| goal(p)).map(|r| r.0)
}

/// Extra cost of a step that needs a platform put down first.
const BUILD: i32 = 30;
/// Creatures are given this many tiles of room, at a price per tile closer.
const AVOID_R: i32 = 5;
const AVOID_COST: i32 = 40;

/// A route that may lay platforms where there is no floor: across a gap at floor level, or one
/// under the feet to climb a step at a time. `can_build` says which tiles may take a platform.
/// `goal` is also told whether the tile stands on a platform still to be laid. Returns the route
/// and, in order, the route index whose step needs a platform and the tile it goes in.
pub fn find_building(
    w: &World,
    from: P,
    toward: P,
    max: usize,
    can_build: &dyn Fn(P) -> bool,
    goal: impl Fn(P, bool) -> bool,
) -> Option<Laid> {
    route(w, from, toward, &Rules { max, build: Some(can_build), ..Default::default() }, goal)
}
pub fn anchored(w: &World, x: i32, y: i32) -> bool {
    w.wall(x, y) != 0
        || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| {
            let t = w.get(x + a, y + b);
            w.solid(x + a, y + b) || w.wall(x + a, y + b) != 0 || t == tile::PLATFORM || t == tile::TRUNK
        })
}

/// How many tiles can be walked to from `from`, counting up to `max`. Fewer than `max` means a
/// sealed pocket.
pub fn reach(w: &World, from: P, max: usize) -> usize {
    let mut seen: HashSet<P, Fast> = HashSet::default();
    seen.insert(from);
    let mut todo = vec![from];
    while let Some(p) = todo.pop() {
        if seen.len() >= max {
            break;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (p.0 + dx, p.1 + dy);
            if open(w, q.0, q.1) && seen.insert(q) {
                todo.push(q);
            }
        }
    }
    seen.len()
}

/// Every tile one step or hop from `p`, by the same rules as `route`, without costs. For flooding
/// out where the Kin can get to (reach.rs).
pub fn steps(w: &World, p: P, out: &mut Vec<P>) {
    out.clear();
    let held = footing(w, p.0, p.1);
    let firm = holds(w, p.0, p.1);
    let mut leaps = vec![];
    jumps(w, &|q| facts(w, q), p, &mut leaps);
    out.extend(leaps.into_iter().map(|l| l.0));
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, -1), (1, 1), (-1, 1)] {
        let q = (p.0 + dx, p.1 + dy);
        if !open(w, q.0, q.1) || lava(w, q.0, q.1) {
            // Up onto a ledge is a hop.
            continue;
        }
        let ledge = dx != 0 && dy < 0 && w.solid(q.0, p.1) && floor(w, p.0, p.1) && open(w, p.0, p.1 - 1);
        if ledge {
            out.push(q);
            continue;
        }
        if dx != 0 && dy != 0 && !(open(w, p.0 + dx, p.1) && open(w, p.0, p.1 + dy)) {
            continue;
        }
        if !held && dy != 1 || dy < 0 && !footing(w, q.0, q.1) {
            continue;
        }
        if !firm && dy == 0 && !holds(w, q.0, q.1) {
            continue;
        }
        out.push(q);
    }
}

/// A* over tiles, with hops, platforms to lay and blocks to dig as the rules allow.
#[allow(clippy::too_many_lines)] // one A* loop; split up it would only pass its state around
pub fn route(w: &World, from: P, toward: P, rules: &Rules, goal: impl Fn(P, bool) -> bool) -> Option<Laid> {
    let far = ((i32::MIN, i32::MIN), 0, 0);
    let seen = std::cell::RefCell::new(vec![far; (SIGHT * SIGHT) as usize]);
    let sight = Sight { w, avoid: rules.avoid, seen };
    let h = |p: P| ((p.0 - toward.0).abs() + (p.1 - toward.1).abs()) * 10;
    let mut heap = BinaryHeap::from([(Reverse(h(from)), from)]);
    let mut best: HashMap<P, (i32, P), Fast> = HashMap::with_capacity_and_hasher(1024, Fast::default());
    best.insert(from, (0, from));
    // Tiles reached by standing on a platform still to be laid, and where it goes.
    let mut via: HashMap<P, P, Fast> = HashMap::default();
    let mut seen = 0;
    let mut leaps: Vec<(P, i32)> = Vec::with_capacity(8);
    // A tile is passable if it is open, or if it may be dug (at a price).
    let pass = |x: i32, y: i32| -> Option<i32> {
        if sight.open(x, y) {
            Some(0)
        } else if World::inside(x, y) {
            rules.dig.and_then(|d| d((x, y)))
        } else {
            None
        }
    };
    let wary = |q: P| sight.at(q).1;
    let done = |seen: usize| {
        if let Some(c) = rules.spent {
            c.set(c.get() + seen as u64);
        }
    };
    while let Some((Reverse(f), p)) = heap.pop() {
        // Come upon by a shorter way since it was put here: that one has been looked at already.
        if f > best[&p].0 + h(p) {
            continue;
        }
        let laid = via.get(&p).copied();
        if goal(p, laid.is_some()) {
            done(seen);
            let mut path = vec![p];
            let mut c = p;
            while c != from {
                c = best[&c].1;
                path.push(c);
            }
            path.reverse();
            let builds = path.iter().enumerate().filter_map(|(k, q)| via.get(q).map(|b| (k, *b))).collect();
            return Some((path, builds));
        }
        seen += 1;
        if seen > rules.max {
            break;
        }
        let g = best[&p].0;
        let held = laid.is_some() || sight.footing(p.0, p.1);
        let firm = laid.is_some() || sight.holds(p.0, p.1);
        // Hops first: over a gap, or up onto a one-tile ledge without climbing its face.
        leaps.clear();
        jumps(w, &|q| sight.look(q), p, &mut leaps);
        if sight.look(p) & FLOOR != 0 && sight.open(p.0, p.1 - 1) {
            for s in [-1, 1] {
                let q = (p.0 + s, p.1 - 1);
                if w.solid(q.0, p.1)
                    && w.get(q.0, p.1) != tile::DOOR
                    && sight.open(q.0, q.1)
                    && !lava(w, q.0, q.1)
                {
                    leaps.push((q, 16));
                }
            }
        }
        for &(q, cost) in &leaps {
            if rules.both && (laid.is_some() || !returns(w, p, q)) {
                continue;
            }
            let ng = g + cost + wary(q);
            if best.get(&q).is_none_or(|b| ng < b.0) {
                best.insert(q, (ng, p));
                via.remove(&q);
                heap.push((Reverse(ng + h(q)), q));
            }
        }
        // Steps that need a platform first: across at floor level, or one under the feet to go
        // up. A platform must hold where it goes, on rock or on the one laid before it.
        // In a search that builds, a bridge beats stepping off into the gap.
        let mut bridged = [None; 2];
        // Only from a spot that holds still: whoever stops at a corner hold to lay one falls off,
        // climbs back and tries the same again, for ever.
        if let Some(can) = rules.build
            && firm
        {
            for (dx, dy) in [(1, 0), (-1, 0), (0, -1)] {
                let q = (p.0 + dx, p.1 + dy);
                let b = (q.0, q.1 + 1);
                if !sight.open(q.0, q.1) || w.get(q.0, q.1) == tile::DOOR || sight.footing(q.0, q.1) && dy < 0
                {
                    continue;
                }
                if dy == 0 && sight.holds(q.0, q.1) {
                    continue;
                }
                let hold =
                    anchored(w, b.0, b.1) || laid.is_some_and(|l| (l.0 - b.0).abs() + (l.1 - b.1).abs() == 1);
                if w.get(b.0, b.1) != tile::AIR || w.liquid(b.0, b.1).0 > 0 || !hold || !can(b) {
                    continue;
                }
                if dy == 0 {
                    bridged[usize::from(dx > 0)] = Some(q);
                }
                let ng = g + 10 + BUILD + if dy < 0 { 12 } else { 0 } + wary(q);
                if best.get(&q).is_none_or(|o| ng < o.0) {
                    best.insert(q, (ng, p));
                    via.insert(q, b);
                    heap.push((Reverse(ng + h(q)), q));
                }
            }
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, -1), (1, 1), (-1, 1)] {
            let q = (p.0 + dx, p.1 + dy);
            let Some(extra) = pass(q.0, q.1) else { continue };
            if laid == Some(q) || bridged.contains(&Some(q)) {
                continue;
            }
            let diagonal = dx != 0 && dy != 0;
            // Never cut corners through rock, dug or not.
            if diagonal && !(sight.open(p.0 + dx, p.1) && sight.open(p.0, p.1 + dy)) {
                continue;
            }
            if diagonal && extra > 0 {
                continue;
            }
            // A block is dug out only where there is something to hold once it is gone: never
            // the floor over a drop, so digging down goes a step at a time.
            if extra > 0
                && !w.solid(q.0, q.1 + 1)
                && (dy > 0 || !w.solid(q.0 + dx, q.1) && w.wall(q.0, q.1) == 0)
            {
                continue;
            }
            // Without footing you only go down.
            if !held && dy != 1 || dy < 0 && !sight.footing(q.0, q.1) {
                continue;
            }
            // From a platform still to be laid it is a step back up as well, if there is a hold.
            if rules.both && !(if laid.is_some() { sight.holds(q.0, q.1) } else { returns(w, p, q) }) {
                continue;
            }
            // Nobody strolls on air from one corner hold to the next.
            if !firm && dy == 0 && !sight.holds(q.0, q.1) {
                continue;
            }
            let floor = w.solid(q.0, q.1 + 1);
            let mut cost = if diagonal { 14 } else { 10 } + extra;
            if dy < 0 || !floor && dy == 0 {
                cost += 12; // climbing is slower than walking
            }
            // Along the floor or up beside the rock where there is a choice.
            if sight.look(q) & BARE != 0 {
                cost += 20;
            }
            // Stepping off an edge into a long fall.
            if dy >= 0 && held && !sight.footing(q.0, q.1) {
                let fall = sight.drop_below(q);
                if fall > 5 {
                    cost += (fall - 5) * 80;
                }
            }
            let (l, hot) = w.liquid(q.0, q.1);
            if l > 10 {
                // Lava is no road: only a way out of it.
                if hot && !rules.lava {
                    continue;
                }
                cost += if hot { 4000 } else { 25 };
            }
            if w.get(q.0, q.1) == tile::THORNS {
                cost += 300;
            }
            // Thin ice holds a Kin who hurries on, and they like it as little as a swim. A price
            // that sent them far round would find no way at all: a lake has no way round.
            if w.get(q.0, q.1 + 1) == tile::THIN_ICE {
                cost += 25;
            }
            let ng = g + cost + wary(q);
            if best.get(&q).is_none_or(|b| ng < b.0) {
                best.insert(q, (ng, p));
                via.remove(&q);
                heap.push((Reverse(ng + h(q)), q));
            }
        }
    }
    done(seen);
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    /// What a search remembers of a tile is what the land says, also where two tiles share a place
    /// in its memory.
    #[test]
    fn a_search_sees_the_land_as_it_is() {
        let g = crate::sim::game::Game::new(5);
        let (w, (hx, hy)) = (&g.world, g.world.hearth);
        let seen = std::cell::RefCell::new(vec![((i32::MIN, i32::MIN), 0, 0); (SIGHT * SIGHT) as usize]);
        let sight = Sight { w, avoid: &[(hx, hy)], seen };
        for _ in 0..2 {
            for (x, y) in (hy - 40..hy + 60).flat_map(|y| (hx - 100..hx + 100).map(move |x| (x, y))) {
                assert_eq!(sight.open(x, y), open(w, x, y));
                assert_eq!(sight.holds(x, y), holds(w, x, y));
                assert_eq!(sight.footing(x, y), footing(w, x, y));
                assert_eq!(sight.look((x, y)) & FLOOR != 0, floor(w, x, y));
                assert_eq!(sight.at((x, y)).1 > 0, (x - hx).abs().max((y - hy).abs()) < AVOID_R);
            }
        }
    }

    #[test]
    fn climbs_shafts_and_respects_solid_rock() {
        let mut w = World::empty(1);
        w.insert((0, 0), crate::sim::world::Region::empty());
        for y in 20..40 {
            for x in 5..30 {
                w.put(x, y, tile::STONE);
            }
        }
        for y in 20..35 {
            w.put(10, y, tile::AIR); // shaft
        }
        for x in 10..25 {
            w.put(x, 34, tile::AIR); // gallery
        }
        let p = find(&w, (24, 34), (10, 19), 5000, |p| p == (10, 19)).expect("path out");
        assert!(p.len() > 20);
        w.put(10, 25, tile::STONE);
        assert!(find(&w, (24, 34), (10, 19), 5000, |p| p == (10, 19)).is_none());
    }
}
