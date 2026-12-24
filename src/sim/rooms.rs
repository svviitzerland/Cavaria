//! Rooms and homes. A room is any closed space with a light and a way in, found by a flood fill
//! from the furniture inside it: walls, floor and roof are whatever is solid, a door, platform
//! or ladder is the way in. What it holds names it (`rooms.ron`), and its size, light and
//! decoration give it a quality that makes its bonus bigger. Rooms can be anywhere: on the hill,
//! or deep in the mountain where a few Kin live and work.
//!
//! Nothing here is saved. Rooms are worked out again from the ground: the world notes which
//! chunks changed, and only rooms touching those, or furniture in them, are looked at again.
use super::db::{TileId, find_tile, tile, tile_def};
use super::game::Game;
use super::path::P;
use super::world::{H, PlaceKind, R, World};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Bedroom,
    Kitchen,
    Workshop,
    Storeroom,
    Hall,
    /// Closed and lit, with nothing in it that names it.
    Room,
}

#[derive(Clone, Debug, Deserialize)]
pub struct KindDef {
    pub kind: Kind,
    pub label: String,
    has: Vec<String>,
    /// Bonus of a Bare room, and what each star adds.
    pub base: f32,
    pub bonus: f32,
    pub text: String,
    #[serde(skip)]
    pub tiles: Vec<TileId>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Data {
    pub max_area: usize,
    pub min_area: usize,
    pub kinds: Vec<KindDef>,
    decor: Vec<String>,
    pub grades: Vec<String>,
    #[serde(skip)]
    pub decor_ids: Vec<TileId>,
}

pub fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| {
        let mut d: Data = ron::from_str(include_str!("../../assets/data/rooms.ron")).expect("rooms.ron");
        for k in &mut d.kinds {
            k.tiles = k.has.iter().map(|t| find_tile(t)).collect();
        }
        d.decor_ids = d.decor.iter().map(|t| find_tile(t)).collect();
        d
    })
}
pub fn kind_def(k: Kind) -> Option<&'static KindDef> {
    data().kinds.iter().find(|d| d.kind == k)
}
impl Kind {
    pub fn label(self) -> &'static str {
        kind_def(self).map_or("Room", |d| d.label.as_str())
    }
    /// Plain words for what a room of this kind and quality gives.
    pub fn text(self, stars: u8) -> String {
        kind_def(self).map_or_else(
            || "Somewhere to be out of the weather.".to_string(),
            |d| d.text.replace("{n}", &format!("{:.0}", (d.base + d.bonus * f32::from(stars)) * 100.0)),
        )
    }
    pub fn color(self) -> [u8; 3] {
        match self {
            Kind::Bedroom => [236, 150, 140],
            Kind::Kitchen => [240, 190, 110],
            Kind::Workshop => [200, 170, 120],
            Kind::Storeroom => [150, 200, 230],
            Kind::Hall => [200, 160, 230],
            Kind::Room => [190, 190, 190],
        }
    }
}

/// Furniture a room is looked for from.
fn anchor(t: TileId) -> bool {
    matches!(
        t,
        tile::BED
            | tile::WORKBENCH
            | tile::FORGE
            | tile::KITCHEN
            | tile::LOOM
            | tile::STORECHEST
            | tile::BARREL
            | tile::TABLE
    )
}
/// Tiles that close a room off and are its way in.
fn doorway(t: TileId) -> bool {
    matches!(t, tile::DOOR | tile::DOOR_OPEN | tile::PLATFORM | tile::LADDER | tile::ROPE)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Room {
    pub kind: Kind,
    /// Open tiles inside, in order.
    pub tiles: Vec<P>,
    pub min: P,
    pub max: P,
    pub beds: Vec<P>,
    /// Store Chests and barrels: where the Stores can be reached.
    pub stores: Vec<P>,
    pub stations: Vec<(TileId, P)>,
    pub lights: u8,
    pub decor: u8,
    pub doors: u8,
    pub wet: bool,
    /// Quality, 0 to 3.
    pub stars: u8,
}
impl Room {
    /// Is this one of the blocks around the room?
    pub fn shell(&self, p: P) -> bool {
        (self.min.0 - 1..=self.max.0 + 1).contains(&p.0)
            && (self.min.1 - 1..=self.max.1 + 1).contains(&p.1)
            && self.tiles.iter().any(|t| (t.0 - p.0).abs() <= 1 && (t.1 - p.1).abs() <= 1)
    }
    pub fn area(&self) -> usize {
        self.tiles.len()
    }
    pub fn has(&self, p: P) -> bool {
        self.tiles.binary_search(&p).is_ok()
    }
    pub fn center(&self) -> P {
        (self.min.0.midpoint(self.max.0), self.max.1)
    }
    pub fn grade(&self) -> &'static str {
        data().grades.get(self.stars as usize).map_or("", String::as_str)
    }
    /// This room's bonus, as a fraction.
    pub fn bonus(&self) -> f32 {
        kind_def(self.kind).map_or(0.0, |d| d.base + d.bonus * f32::from(self.stars))
    }
}

/// Why furniture is not in a room, for the planning view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    /// Open to the sky or the caves, or bigger than a room may be.
    Walls,
    Light,
    Door,
    Small,
}
impl Lack {
    pub fn text(self) -> &'static str {
        match self {
            Lack::Walls => "Not a room: needs walls, a floor and a roof all round",
            Lack::Light => "Not a room yet: needs a light inside",
            Lack::Door => "Not a room yet: needs a door, a ladder or a platform to come in by",
            Lack::Small => "Not a room yet: too small",
        }
    }
}

/// Looks for the room around an open tile. The fill never passes a solid tile or a doorway, and
/// gives up as soon as it is bigger than a room may be.
pub fn detect(w: &World, from: P) -> Result<Room, Lack> {
    detect_shut(w, from, &[])
}
/// The same as it would be with blocks at `shut`.
pub(super) fn detect_shut(w: &World, from: P, shut: &[P]) -> Result<Room, Lack> {
    let d = data();
    let open = |p: P| {
        let t = w.get(p.0, p.1);
        !tile_def(t).solid && !doorway(t) && !shut.contains(&p)
    };
    if !open(from) {
        return Err(Lack::Walls);
    }
    let mut seen: BTreeSet<P> = BTreeSet::new();
    let mut todo = vec![from];
    seen.insert(from);
    let mut doors = 0u8;
    let mut edge: BTreeSet<P> = BTreeSet::new();
    while let Some(p) = todo.pop() {
        if seen.len() > d.max_area {
            return Err(Lack::Walls);
        }
        for n in [(p.0 + 1, p.1), (p.0 - 1, p.1), (p.0, p.1 + 1), (p.0, p.1 - 1)] {
            if seen.contains(&n) {
                continue;
            }
            if open(n) {
                seen.insert(n);
                todo.push(n);
            } else if doorway(w.get(n.0, n.1)) && edge.insert(n) {
                doors = doors.saturating_add(1);
            }
        }
    }
    let tiles: Vec<P> = seen.into_iter().collect();
    let mut r = Room {
        kind: Kind::Room,
        min: (i32::MAX, i32::MAX),
        max: (i32::MIN, i32::MIN),
        tiles,
        beds: vec![],
        stores: vec![],
        stations: vec![],
        lights: 0,
        decor: 0,
        doors,
        wet: false,
        stars: 0,
    };
    let mut water = 0;
    for &(x, y) in &r.tiles {
        r.min = (r.min.0.min(x), r.min.1.min(y));
        r.max = (r.max.0.max(x), r.max.1.max(y));
        let t = w.get(x, y);
        let td = tile_def(t);
        if td.light[0] + td.light[1] + td.light[2] > 0.9 {
            r.lights = r.lights.saturating_add(1);
        }
        if d.decor_ids.contains(&t) {
            r.decor = r.decor.saturating_add(1);
        }
        match t {
            tile::BED => r.beds.push((x, y)),
            tile::STORECHEST | tile::BARREL => r.stores.push((x, y)),
            tile::WORKBENCH | tile::FORGE | tile::KITCHEN | tile::LOOM => r.stations.push((t, (x, y))),
            _ => {}
        }
        if w.liquid(x, y).0 > 30 {
            water += 1;
        }
    }
    r.wet = water * 4 > r.tiles.len();
    if r.area() < d.min_area {
        return Err(Lack::Small);
    }
    if r.lights == 0 {
        return Err(Lack::Light);
    }
    if r.doors == 0 {
        return Err(Lack::Door);
    }
    let holds = |k: &KindDef| r.tiles.iter().any(|p| k.tiles.contains(&w.get(p.0, p.1)));
    r.kind = d.kinds.iter().find(|k| holds(k)).map_or(Kind::Room, |k| k.kind);
    // Size, light and things to look at earn points; standing water spoils it all.
    let area = r.area();
    let points = u8::from(area >= 16)
        + u8::from(area >= 32)
        + u8::from(r.lights >= 2)
        + u8::from(r.decor >= 2)
        + u8::from(r.decor >= 5);
    r.stars = if r.wet { 0 } else { points.div_ceil(2).min(3) };
    Ok(r)
}

/// Every room known, and furniture that is not in one yet with the reason. Rebuilt in pieces as
/// the ground changes; never saved.
#[derive(Clone, Debug, Default)]
pub struct Rooms {
    pub list: Vec<Room>,
    /// Furniture outside any room, and what that space lacks.
    pub loose: Vec<(P, Lack)>,
    /// Which room each open tile belongs to, by index into `list`.
    index: BTreeMap<P, usize>,
    /// Furniture in rooms of places nobody has found yet. They are nobody's until then.
    pub(super) waiting: Vec<P>,
    /// Built at least once.
    pub ready: bool,
    /// Bumped whenever the list changes, so others can tell.
    pub version: u32,
}
impl Rooms {
    pub fn at(&self, p: P) -> Option<&Room> {
        self.index.get(&p).and_then(|i| self.list.get(*i))
    }
    /// The room a piece of furniture stands in.
    pub fn of(&self, p: P) -> Option<&Room> {
        self.at(p)
    }
    fn reindex(&mut self) {
        self.list.sort_by_key(|r| (r.min.1, r.min.0));
        self.index.clear();
        for (i, r) in self.list.iter().enumerate() {
            for p in &r.tiles {
                self.index.insert(*p, i);
            }
        }
        self.version = self.version.wrapping_add(1);
    }
}

/// Side of the squares the world notes changes in (`World::edits`).
const CHUNK: i32 = super::world::CHUNK;
/// How far from a piece of furniture the last hole in its room may be.
const WIDEST: P = (24, 12);

impl Game {
    /// Looks again at rooms where the ground changed, and finds new ones around new furniture.
    pub fn rooms_tick(&mut self) {
        if !self.tick.is_multiple_of(20) && self.ext.rooms.ready {
            return;
        }
        self.rooms_now();
    }

    /// Looks again now, whatever the tick. A guest's copy of the world calls this itself, since
    /// rooms are worked out on each side and never sent.
    pub fn rooms_now(&mut self) {
        let edits = std::mem::take(&mut self.world.edits);
        let fresh = std::mem::take(&mut self.world.fresh);
        let places = &self.world.places;
        // A hut or a ruin is nobody's until found, and the houses of a Hold are always its clan's.
        // Kin would move into them from hundreds of tiles away.
        let hidden = |p: P| {
            places.iter().any(|q| {
                let (w, h) = match q.kind {
                    PlaceKind::Ruin if !q.found => (12, 14),
                    PlaceKind::Hut if !q.found => (8, 10),
                    PlaceKind::Hold => (44, 24),
                    _ => return false,
                };
                q.x.abs_diff(p.0) <= w && q.y.abs_diff(p.1) <= h && !self.ext.placed.contains(&p)
            })
        };
        let (stay, mut found_now): (Vec<P>, Vec<P>) =
            std::mem::take(&mut self.ext.rooms.waiting).into_iter().partition(|p| hidden(*p));
        self.ext.rooms.waiting = stay;
        found_now.retain(|p| anchor(self.world.get(p.0, p.1)));
        if edits.is_empty() && fresh.is_empty() && found_now.is_empty() && self.ext.rooms.ready {
            return;
        }
        let first = !self.ext.rooms.ready;
        self.ext.rooms.ready = true;
        let touches = |min: P, max: P| {
            edits.iter().any(|&(cx, cy)| {
                let (x0, y0) = (cx * CHUNK - 1, cy * CHUNK - 1);
                let (x1, y1) = (x0 + CHUNK + 1, y0 + CHUNK + 1);
                min.0 <= x1 && max.0 >= x0 && min.1 <= y1 && max.1 >= y0
            })
        };
        let rooms = &mut self.ext.rooms;
        let before = rooms.list.len();
        let mut look: BTreeSet<P> = found_now.into_iter().collect();
        let (keep, gone): (Vec<Room>, Vec<Room>) =
            std::mem::take(&mut rooms.list).into_iter().partition(|r| !touches(r.min, r.max));
        for r in &gone {
            look.extend(r.beds.iter().chain(&r.stores).copied());
            look.extend(r.stations.iter().map(|s| s.1));
            // Tables and other furniture are found again from the scan of the edited chunks.
        }
        rooms.list = keep;
        // A wall mended or a lamp lit a little way off may be all that furniture was waiting for.
        let beside = |p: P| touches((p.0 - WIDEST.0, p.1 - WIDEST.1), (p.0 + WIDEST.0, p.1 + WIDEST.1));
        look.extend(rooms.loose.iter().map(|l| l.0).filter(|p| beside(*p)));
        let w = &self.world;
        let mut scan = |x0: i32, y0: i32, x1: i32, y1: i32| {
            for y in y0..y1 {
                for x in x0..x1 {
                    if anchor(w.get(x, y)) {
                        look.insert((x, y));
                    }
                }
            }
        };
        for &(cx, cy) in &edits {
            scan(cx * CHUNK - 1, cy * CHUNK - 1, cx * CHUNK + CHUNK + 1, cy * CHUNK + CHUNK + 1);
        }
        let regions = if first { self.world.hot_regions() } else { fresh };
        for (r, b) in regions {
            scan(r * R, b * H, r * R + R, b * H + H);
        }
        let mut found = std::mem::take(&mut self.ext.rooms.list);
        let mut loose = std::mem::take(&mut self.ext.rooms.loose);
        loose.retain(|(p, _)| !look.contains(p));
        for p in look {
            if !anchor(self.world.get(p.0, p.1)) || found.iter().any(|r| r.has(p)) {
                continue;
            }
            match detect(&self.world, p) {
                Ok(_) if hidden(p) => {
                    self.ext.rooms.waiting.push(p);
                }
                Ok(r) => found.push(r),
                Err(why) => loose.push((p, why)),
            }
        }
        let rooms = &mut self.ext.rooms;
        rooms.list = found;
        rooms.loose = loose;
        if rooms.list.len() != before || !gone.is_empty() || first {
            rooms.reindex();
        }
    }

    /// The best bonus of any room of this kind: what a Hall does for everyone.
    pub fn best_room(&self, k: Kind) -> f32 {
        self.ext.rooms.list.iter().filter(|r| r.kind == k).map(Room::bonus).fold(0.0, f32::max)
    }
    /// The bonus of the room of this kind that a spot is in, if it is in one.
    pub fn room_here(&self, p: P, k: Kind) -> f32 {
        self.ext.rooms.of(p).filter(|r| r.kind == k).map_or(0.0, Room::bonus)
    }
    pub fn rooms(&self) -> &Rooms {
        &self.ext.rooms
    }

    /// Clears a box of open tiles from (x0, y0) to (x1, y1) and walls it in stone: floor, roof
    /// and sides. For tests, shots and the demo.
    pub fn hollow(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        for y in y0 - 1..=y1 + 1 {
            for x in x0 - 1..=x1 + 1 {
                let edge = x < x0 || x > x1 || y < y0 || y > y1;
                self.world.put(x, y, if edge { tile::STONE } else { tile::AIR });
                self.world.set_liquid(x, y, 0, false);
            }
        }
    }
    /// A small lit bedroom whose floor row is `y`, from `x` rightwards, with a door on its left
    /// and one bed per entry of `beds` (offsets from `x`). Returns the beds.
    pub fn build_home(&mut self, x: i32, y: i32, w: i32, beds: &[i32]) -> Vec<P> {
        self.hollow(x, y - 3, x + w - 1, y);
        self.world.put(x - 1, y, tile::DOOR);
        self.world.put(x + w / 2, y - 3, tile::TORCH);
        beds.iter()
            .map(|dx| {
                self.world.put(x + dx, y, tile::BED);
                (x + dx, y)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::Game;

    fn hollow(g: &mut Game, x0: i32, y0: i32, x1: i32, y1: i32) {
        g.hollow(x0, y0, x1, y1);
    }

    /// Opens a one-wide shaft from (x, y) straight up into the open air.
    fn shaft(g: &mut Game, x: i32, y: i32) {
        let top = g.world.surface_at(x) - 2;
        for yy in top..=y {
            g.world.put(x, yy, tile::AIR);
        }
    }

    fn deep(g: &Game) -> (i32, i32) {
        let (hx, hy) = g.world.hearth;
        (hx + 30, hy + 60)
    }

    #[test]
    fn a_closed_lit_room_with_a_door_is_found_and_named() {
        let mut g = Game::new(3);
        let (x, y) = deep(&g);
        hollow(&mut g, x, y - 3, x + 7, y);
        g.world.put(x - 1, y, tile::DOOR);
        g.world.put(x + 2, y, tile::BED);
        g.world.put(x + 5, y - 2, tile::TORCH);
        let r = detect(&g.world, (x + 2, y)).expect("a room");
        assert_eq!(r.kind, Kind::Bedroom);
        assert_eq!(r.area(), 32);
        assert_eq!(r.beds, vec![(x + 2, y)]);
        assert_eq!(r.doors, 1);
        // The cache finds it too, from the bed.
        g.rooms_tick();
        assert!(g.rooms().of((x + 2, y)).is_some_and(|r| r.kind == Kind::Bedroom));
    }

    #[test]
    fn rooms_need_walls_a_light_and_a_way_in() {
        let mut g = Game::new(3);
        let (x, y) = deep(&g);
        hollow(&mut g, x, y - 2, x + 5, y);
        g.world.put(x + 2, y, tile::BED);
        assert_eq!(detect(&g.world, (x + 2, y)), Err(Lack::Light));
        g.world.put(x + 4, y - 1, tile::TORCH);
        assert_eq!(detect(&g.world, (x + 2, y)), Err(Lack::Door));
        g.world.put(x + 6, y, tile::DOOR);
        assert!(detect(&g.world, (x + 2, y)).is_ok());
        // A shaft through the roof up to the sky lets the outside in.
        shaft(&mut g, x + 3, y - 3);
        assert_eq!(detect(&g.world, (x + 2, y)), Err(Lack::Walls));
        // A ladder in the hole is a way in, and closes it again.
        g.world.put(x + 3, y - 3, tile::LADDER);
        assert!(detect(&g.world, (x + 2, y)).is_ok());
    }

    #[test]
    fn a_room_bigger_than_the_cap_is_not_a_room() {
        let mut g = Game::new(3);
        let (x, y) = deep(&g);
        let side = 16;
        hollow(&mut g, x, y - side + 1, x + side - 1, y);
        g.world.put(x - 1, y, tile::DOOR);
        g.world.put(x + 2, y, tile::BED);
        g.world.put(x + 4, y - 1, tile::TORCH);
        assert!((side * side) as usize > data().max_area);
        assert_eq!(detect(&g.world, (x + 2, y)), Err(Lack::Walls));
        let side = 12;
        hollow(&mut g, x, y - side + 1, x + side - 1, y);
        g.world.put(x - 1, y, tile::DOOR);
        g.world.put(x + 2, y, tile::BED);
        g.world.put(x + 4, y - 1, tile::TORCH);
        assert!(detect(&g.world, (x + 2, y)).is_ok());
    }

    #[test]
    fn decoration_and_light_raise_the_quality_and_water_spoils_it() {
        let mut g = Game::new(3);
        let (x, y) = deep(&g);
        hollow(&mut g, x, y - 3, x + 9, y);
        g.world.put(x - 1, y, tile::DOOR);
        g.world.put(x + 1, y, tile::BED);
        g.world.put(x + 5, y - 2, tile::TORCH);
        let plain = detect(&g.world, (x + 1, y)).expect("a room");
        for (dx, t) in [(3, tile::RUG), (4, tile::VASE), (6, tile::CHAIR), (7, tile::TABLE), (8, tile::CLOCK)]
        {
            g.world.put(x + dx, y, t);
        }
        g.world.put(x + 8, y - 3, tile::PAPERLAMP);
        let fine = detect(&g.world, (x + 1, y)).expect("a room");
        assert!(fine.stars > plain.stars, "{} then {}", plain.stars, fine.stars);
        assert_eq!(fine.stars, 3);
        for dx in 0..10 {
            g.world.set_liquid(x + dx, y, 100, false);
            g.world.set_liquid(x + dx, y - 1, 100, false);
            g.world.set_liquid(x + dx, y - 2, 100, false);
        }
        assert_eq!(detect(&g.world, (x + 1, y)).expect("still a room").stars, 0);
    }

    #[test]
    fn rooms_follow_the_ground_as_it_changes() {
        let mut g = Game::new(3);
        let (x, y) = deep(&g);
        hollow(&mut g, x, y - 3, x + 7, y);
        g.world.put(x - 1, y, tile::DOOR);
        g.world.put(x + 2, y, tile::WORKBENCH);
        g.world.put(x + 5, y - 2, tile::TORCH);
        g.rooms_tick();
        assert_eq!(g.rooms().of((x + 2, y)).map(|r| r.kind), Some(Kind::Workshop));
        // A bed makes it a bedroom; knocking a wall out unmakes it.
        g.world.put(x + 4, y, tile::BED);
        g.tick = 20;
        g.rooms_tick();
        assert_eq!(g.rooms().of((x + 2, y)).map(|r| r.kind), Some(Kind::Bedroom));
        shaft(&mut g, x + 3, y - 4);
        g.tick = 40;
        g.rooms_tick();
        assert!(g.rooms().of((x + 2, y)).is_none());
        assert!(g.rooms().loose.iter().any(|l| l.0 == (x + 2, y) && l.1 == Lack::Walls));
    }

    /// Raiders break a door and somebody hangs a new one, far enough from the bed to lie in
    /// another chunk. The room is a home again.
    #[test]
    fn a_room_mended_at_its_far_end_is_a_room_again() {
        let mut g = Game::new(3);
        let (x, y) = deep(&g);
        let x = x.div_euclid(CHUNK) * CHUNK + CHUNK / 2;
        hollow(&mut g, x, y - 3, x + 19, y);
        g.world.put(x - 1, y, tile::DOOR);
        g.world.put(x + 18, y, tile::BED);
        g.world.put(x + 10, y - 2, tile::TORCH);
        let home = |g: &mut Game, door| {
            g.world.set(x - 1, y, door);
            g.tick += 20;
            g.rooms_tick();
            g.rooms().of((x + 18, y)).is_some()
        };
        g.tick = 20;
        assert!(home(&mut g, tile::DOOR));
        assert!(!home(&mut g, tile::STONE));
        assert!(home(&mut g, tile::DOOR), "{:?}", g.rooms().loose);
    }
}
