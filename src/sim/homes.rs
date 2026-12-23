//! Where people belong: homes in rooms, the campfires before them, outposts in the deep, and the
//! many doors to the one shared Stores.
//!
//! The first campfire (`world.hearth`, kept under its old name in saves) is where a colony
//! starts, not its one centre. A Kin's home is their bed once it stands in a real room; until
//! then it is a campfire: the first one, or another they are at or pass on the way there.
use super::game::Game;
use super::path::P;
use super::rooms::Kind;

/// Half the size of the box looked over around an outpost, in tiles.
pub const OUTPOST: (i32, i32) = (44, 22);
/// Most outposts the survey looks after.
const OUTPOSTS: usize = 4;
/// How close to a Store Chest or barrel in a Storeroom counts as at the Stores.
const STORE_REACH: i32 = 6;

fn dist(a: P, b: P) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

impl Game {
    /// Campfires in the land that is loaded, the first one included.
    pub fn campfires(&self) -> Vec<P> {
        let mut v = self.world.campfires().to_vec();
        v.push(self.world.hearth);
        v
    }
    /// The campfire that costs least, by a price of the caller.
    fn cheapest_fire(&self, price: impl Fn(P) -> i32) -> P {
        let hearth = self.world.hearth;
        self.world.campfires().iter().copied().chain([hearth]).min_by_key(|c| price(*c)).unwrap_or(hearth)
    }
    /// The campfire nearest to a spot.
    pub fn campfire_near(&self, from: P) -> P {
        self.cheapest_fire(|c| dist(c, from))
    }
    /// The fire someone without a room goes to from a spot. The first one is home, so another is
    /// only as good as it is close by or on the way there. Half its distance from home counts too.
    pub fn camp_of(&self, from: P) -> P {
        self.cheapest_fire(|c| 2 * dist(c, from) + dist(c, self.world.hearth))
    }

    /// Where Kin `i` belongs: their bed if it is in a room, else the fire they camp at.
    pub fn home_of(&self, i: usize) -> P {
        let k = &self.kin[i];
        match k.bed.filter(|b| self.is_home(*b)) {
            Some(b) => b,
            None => self.camp_of(k.tile()),
        }
    }
    /// Is a spot at Kin `i`'s home: in the room of their bed, or by their campfire?
    pub fn at_home(&self, i: usize, p: P) -> bool {
        let k = &self.kin[i];
        if let Some(r) = k.bed.filter(|b| self.is_home(*b)).and_then(|b| self.ext.rooms.of(b)) {
            return r.has(p) || dist(p, r.center()) <= 3;
        }
        let c = self.campfire_near(p);
        (p.0 - c.0).abs() <= 8 && (p.1 - c.1).abs() <= 4
    }

    /// The doors to the Stores: the first campfire and every Store Chest or barrel in a
    /// Storeroom. The Stores are one pool; these are only where it can be reached.
    pub fn store_points(&self) -> Vec<P> {
        let mut v = vec![self.world.hearth];
        for r in self.ext.rooms.list.iter().filter(|r| r.kind == Kind::Storeroom) {
            v.extend(r.stores.iter().copied());
        }
        v
    }
    /// The door to the Stores nearest to a spot.
    pub fn store_near(&self, from: P) -> P {
        self.store_points().into_iter().min_by_key(|s| dist(*s, from)).unwrap_or(self.world.hearth)
    }
    /// Can the Stores be reached from this tile?
    pub fn stores_reach(&self, p: P) -> bool {
        let (hx, hy) = self.world.hearth;
        if (p.0 - hx).abs() < 30 && (p.1 - hy).abs() < 22 {
            return true;
        }
        self.ext.rooms.list.iter().filter(|r| r.kind == Kind::Storeroom).any(|r| {
            r.has(p) || r.stores.iter().any(|s| (s.0 - p.0).abs() <= STORE_REACH && (s.1 - p.1).abs() <= 3)
        })
    }

    /// Homes and storerooms far enough from the first campfire to need looking after on their own,
    /// nearest first.
    pub fn outposts(&self) -> Vec<P> {
        let (hx, hy) = self.world.hearth;
        let mut out: Vec<P> = vec![];
        let mut rooms: Vec<P> = self
            .ext
            .rooms
            .list
            .iter()
            .filter(|r| matches!(r.kind, Kind::Bedroom | Kind::Storeroom | Kind::Workshop))
            .map(super::rooms::Room::center)
            .filter(|c| (c.0 - hx).abs() > 60 || c.1 - hy > 18 || hy - c.1 > 16)
            .collect();
        rooms.sort_by_key(|c| (dist(*c, (hx, hy)), c.0, c.1));
        for c in rooms {
            if out.len() < OUTPOSTS
                && !out.iter().any(|o| (o.0 - c.0).abs() < OUTPOST.0 && (o.1 - c.1).abs() < OUTPOST.1)
            {
                out.push(c);
            }
        }
        out
    }
    /// The first campfire and the outposts: places the colony works around.
    pub fn bases(&self) -> Vec<P> {
        let mut v = vec![self.world.hearth];
        v.extend(self.outposts());
        v
    }
    /// The base nearest to a spot.
    pub fn base_near(&self, from: P) -> P {
        self.bases().into_iter().min_by_key(|b| dist(*b, from)).unwrap_or(self.world.hearth)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::body::DT;
    use crate::sim::db::tile;
    use crate::sim::kin::Task;
    use crate::sim::path;
    use crate::sim::player::Input;
    use glam::vec2;

    /// The campfires are kept in a list, which has to notice when one comes or goes.
    #[test]
    fn a_new_campfire_is_home_at_once_and_a_lost_one_no_more() {
        let mut g = Game::new(3);
        let home = g.world.hearth;
        let (camp, from) = ((home.0 + 80, home.1), (home.0 + 90, home.1));
        assert_eq!(g.campfire_near(from), home);
        g.world.put(camp.0, camp.1, tile::CAMPFIRE);
        assert_eq!(g.campfire_near(from), camp);
        g.world.put(camp.0, camp.1, tile::AIR);
        assert_eq!(g.campfire_near(from), home);
    }

    #[test]
    fn the_nearest_storeroom_is_the_door_to_the_stores() {
        let mut g = Game::new(3);
        let (hx, hy) = g.world.hearth;
        let (x, y) = (hx + 20, hy + 60);
        g.build_home(x, y, 8, &[]);
        g.world.put(x + 3, y, tile::STORECHEST);
        g.rooms_tick();
        assert_eq!(g.ext.rooms.of((x + 3, y)).map(|r| r.kind), Some(Kind::Storeroom));
        assert_eq!(g.store_near((x + 10, y + 5)), (x + 3, y));
        assert_eq!(g.store_near((hx + 2, hy)), (hx, hy));
        assert!(g.stores_reach((x + 1, y)));
        assert!(!g.stores_reach((x + 40, y)));
        assert_eq!(g.outposts(), vec![g.ext.rooms.of((x + 3, y)).unwrap().center()]);
    }

    /// A deep bedroom with a short tunnel up to its door from the left.
    fn deep_home(g: &mut Game, beds: &[i32]) -> (i32, i32, Vec<P>) {
        let (hx, hy) = g.world.hearth;
        let (x, y) = (hx + 24, hy + 70);
        g.hollow(x - 12, y - 2, x - 2, y);
        let beds = g.build_home(x, y, 8, beds);
        g.rooms_tick();
        (x, y, beds)
    }

    #[test]
    fn a_kin_claims_a_bed_in_a_room_and_goes_home_to_it() {
        let mut g = Game::new(3);
        g.next_tide = 99;
        let (x, y, beds) = deep_home(&mut g, &[3, 5]);
        assert_eq!(g.ext.rooms.of(beds[0]).map(|r| r.kind), Some(Kind::Bedroom));
        // A bed out in the open is dropped for one in a room.
        g.kin[0].bed = None;
        let bed = g.claim_bed(0).expect("a bed");
        assert!(beds.contains(&bed), "{bed:?} is one of the room's beds");
        assert!(g.is_home(bed));
        assert_eq!(g.home_of(0), bed);
        let other = g.claim_bed(1).expect("the other bed");
        assert!(beds.contains(&other) && other != bed, "no two share a bed");
        // Out in the tunnel, they walk home through the door.
        let at = vec2((x - 10) as f32 + 0.5, (y + 1) as f32);
        g.kin[0].body.pos = at;
        g.kin[0].body.was = at;
        g.kin[0].reset_task();
        let from = g.kin[0].tile();
        assert!(g.walk_home(0, from, Task::Rest, "Home."));
        g.kin[0].food = 100.0;
        g.kin[0].rest = 100.0;
        for _ in 0..(20.0 / DT) as usize {
            g.step(&Input::default());
            if g.kin[0].task == Task::Rest && g.kin[0].route.is_empty() {
                break;
            }
        }
        let here = g.kin[0].tile();
        assert!(g.at_home(0, here), "{here:?} is at home in the room by {bed:?}");
        assert!(g.ext.rooms.at(here).is_some(), "{here:?} is inside the room");
    }

    /// A fire left behind far out is no reason to walk away from home at night.
    #[test]
    fn nobody_walks_away_from_home_to_sleep() {
        let mut g = Game::new(7);
        g.kin.truncate(1);
        let (hx, hy) = g.world.hearth;
        let ground = |x: i32| (x, g.world.surface_at(x) - 1);
        let (from, old) = (ground(hx + 40), ground(hx + 66));
        assert!([from, old].iter().all(|p| path::spot(&g.world, p.0, p.1)), "level ground");
        g.world.put(old.0, old.1, tile::CAMPFIRE);
        g.kin[0].bed = None;
        g.kin[0].body.pos = vec2(from.0 as f32 + 0.5, from.1 as f32 + 1.0);
        assert_eq!(g.campfire_near(from), old, "the old fire is the nearest");
        assert!(g.go_to_bed(0, from), "a way to bed");
        let goal = *g.kin[0].route.last().expect("a way to bed");
        assert!((goal.0 - hx).abs() <= 6 && (goal.1 - hy).abs() <= 3, "{goal:?} is not at home, {hx} {hy}");
        // Out there by its light, it is good enough.
        assert_eq!(g.camp_of((old.0 - 5, old.1)), old);
        assert_eq!(g.camp_of((old.0 + 8, old.1)), old);
    }

    #[test]
    fn with_no_room_the_kin_sleep_at_the_nearest_campfire() {
        let mut g = Game::new(3);
        g.kin[0].bed = None;
        let (hx, hy) = g.world.hearth;
        let fire = (hx + 40, hy);
        g.world.put(fire.0, fire.1, tile::CAMPFIRE);
        let at = vec2(fire.0 as f32 + 2.5, fire.1 as f32 + 1.0);
        g.kin[0].body.pos = at;
        assert_eq!(g.campfire_near(g.kin[0].tile()), fire);
        assert_eq!(g.home_of(0), fire);
    }
}
