//! Rooms the Kin raise for themselves, and the mine they dig when stone and ore run short.
//!
//! A room starts as a site: a spot looked for over many ticks, checked against every rule for
//! unasked work, then marked out a step at a time as ordinary plans. A player sees the marks and
//! can clear them, which ends the whole site. Two shapes: a house on level ground with a door at
//! each end, so nobody's way along the hill is ever closed, or a room dug into the rock beside a
//! place the Kin can already walk to.
use super::db::{ItemId, Loose, Tool, db, item, item_def, tile, tile_def};
use super::game::Game;
use super::kin::Mark;
use super::manners::{kin_data, made, wild};
use super::path::{self, P};
use super::rooms::Kind;
use super::tales::Tone;
use super::world::World;
use serde::{Deserialize, Serialize};

/// Inside height of a room.
const TALL: i32 = 3;
/// How far from the first campfire the Kin look for ground, and how deep they dig rooms.
const ACROSS: i32 = 80;
const DOWN: i32 = 24;
/// Longest walk from home to a room of their own.
const WALK: i32 = 110;
/// How far under the hillside the way there may lead before it counts against the spot.
const CALM: i32 = 24;
/// Spots looked at per tick while a site is being chosen.
const LOOKS: usize = 40;
/// Days without anything done after which a site is given up.
const PATIENCE: u32 = 2;
/// Longest mine, in columns, how deep its stair goes, and how many the Kin may
/// start on the first day. Every day after allows one more, so no hill is hollowed out at once.
const MINE_LEN: u16 = 90;
const MINE_DEEP: i32 = 15;
const MINES: u32 = 3;
/// Columns of a mine marked out in one go, and how few marks may be left of them before the next.
const STRETCH: usize = 6;
const AHEAD: usize = 5;
/// What a mine is opened for.
const MINED: [ItemId; 3] = [item::STONE, item::COAL, item::COPPER_ORE];
/// How many columns on both sides of home are looked at for a way in, half on each. The nearest come
/// first, and only when they are used up does anybody dig further out.
const MINE_LOOKS: usize = 260;
/// No mine goes on further from the campfire than this, to the side.
const FAR_OUT: i32 = 170;
/// How far behind the end of a mine a mark may be left before it is taken away again.
const TRAIL: i32 = 14;
/// Columns of whole rock a mine needs in front of it to be worth starting.
const MINE_FIT: i32 = 11;

/// A room being raised. Everything else about it follows from this.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Site {
    pub kind: Kind,
    /// The leftmost floor tile inside.
    pub at: P,
    pub w: i32,
    /// Dug into rock rather than built on the ground.
    pub dug: bool,
    /// For a dug room, the side its door is on.
    pub side: i32,
    pub beds: u8,
    /// What the walls are made of.
    pub wall: ItemId,
    /// A second course on the roof.
    pub gable: bool,
    /// For a dug room, how far in from the hillside its door is.
    pub hall: i32,
    /// The last day anything was done here.
    pub day: u32,
}

/// One thing to be done for a site.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Take out what is there.
    Clear,
    Put(ItemId),
    /// A wall behind the room.
    Back(ItemId),
}

impl Site {
    /// The box around the site, walls and roof included.
    fn bounds(&self) -> (P, P) {
        let (x, y) = self.at;
        let (l, r) = if self.side < 0 { (self.hall, 0) } else { (0, self.hall) };
        ((x - 2 - l, y - TALL - 1), (x + self.w + 1 + r, y + 1))
    }
    pub fn covers(&self, p: P) -> bool {
        let (a, mut b) = self.bounds();
        b.1 += 2;
        (a.0..=b.0).contains(&p.0) && (a.1..=b.1).contains(&p.1)
    }
    pub fn center(&self) -> P {
        (self.at.0 + self.w / 2, self.at.1)
    }
    fn furniture(&self) -> Vec<(P, ItemId)> {
        let (x, y) = self.at;
        match self.kind {
            Kind::Bedroom => (0..i32::from(self.beds)).map(|n| ((x + 1 + n * 2, y), item::BED)).collect(),
            Kind::Kitchen => vec![((x + 2, y), item::KITCHEN)],
            Kind::Workshop => vec![((x + 1, y), item::WORKBENCH), ((x + self.w - 1, y), item::SHELF)],
            Kind::Hall => {
                vec![((x + 3, y), item::TABLE), ((x + 1, y), item::CHAIR), ((x + 5, y), item::CHAIR)]
            }
            _ => vec![((x + 2, y), item::STORECHEST), ((x + 4, y), item::SHELF)],
        }
    }
    /// The work in order. A phase starts when the one before it is done.
    pub fn phases(&self) -> Vec<Vec<(P, Step)>> {
        let ((x, y), w) = (self.at, self.w);
        let (l, r) = (x - 1, x + w);
        let inside = |yy: i32| (x..x + w).map(move |xx| (xx, yy));
        let rows = y - TALL + 1..=y;
        let lamps = vec![((x, y - 2), Step::Put(item::TORCH)), ((x + w - 1, y - 2), Step::Put(item::TORCH))];
        let things: Vec<_> = self.furniture().into_iter().map(|(p, it)| (p, Step::Put(it))).collect();
        if self.dug {
            let door = if self.side < 0 { l } else { r };
            let mut hole: Vec<_> = rows.flat_map(inside).map(|p| (p, Step::Clear)).collect();
            // The way in, two high, up to the door.
            hole.push(((door, y), Step::Clear));
            for n in 1..=self.hall {
                let xx = door + self.side * n;
                hole.extend([((xx, y), Step::Clear), ((xx, y - 1), Step::Clear)]);
            }
            // Somebody may have dug under it before it was planned.
            let floor = (l..=r).map(|xx| ((xx, y + 1), Step::Put(self.wall))).collect();
            return vec![hole, floor, vec![((door, y), Step::Put(item::DOOR))], lamps, things];
        }
        // Down to the floor, and a step's room outside each door.
        let mut clear: Vec<_> =
            (l - 1..=r + 1).flat_map(|xx| (y - TALL..=y).map(move |yy| (xx, yy))).collect();
        clear.extend((l..=r).map(|xx| (xx, y - TALL - 1)).chain(inside(y + 1)));
        let clear = clear.into_iter().map(|p| (p, Step::Clear)).collect();
        // Footings where the hill falls away. The lower course first, or nobody could get at it.
        let foot = |yy: i32| (l..=r).map(|xx| ((xx, yy), Step::Put(self.wall))).collect();
        let floor = (l..=r)
            .map(|xx| ((xx, y + 1), Step::Put(if xx == l || xx == r { self.wall } else { item::PLANKS })))
            .collect();
        // Behind the doors as well. A door is a thin thing: with the open sky behind it the whole
        // end of the house looks as if it stood on a post.
        let behind = rows.rev().flat_map(inside).chain([(l, y), (r, y)]);
        let back = behind.map(|p| (p, Step::Back(item::PLANKS))).collect();
        let walls =
            [y - 2, y - 1].into_iter().flat_map(|yy| [(l, yy), (r, yy)]).map(|p| (p, Step::Put(self.wall)));
        let roof = (l..=r).map(|xx| ((xx, y - TALL), Step::Put(item::PLANKS))).collect();
        let mut v = vec![clear, foot(y + 3), foot(y + 2), floor, back, walls.collect(), roof];
        if self.gable {
            v.push((l + 1..r).map(|xx| ((xx, y - TALL - 1), Step::Put(item::PLANKS))).collect());
        }
        v.push(vec![
            ((l - 1, y - TALL), Step::Put(item::PLANKS)),
            ((r + 1, y - TALL), Step::Put(item::PLANKS)),
        ]);
        v.push(vec![((l, y), Step::Put(item::DOOR)), ((r, y), Step::Put(item::DOOR))]);
        v.push(lamps);
        v.push(things);
        v
    }
}

/// A stair down into the hill and a level gallery at its foot, dug by the Kin for stone and ore.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Mine {
    /// Where someone stands at its far end.
    pub at: P,
    pub dir: i32,
    pub top: i32,
    pub len: u16,
    pub day: u32,
}

/// The search for a site, a few spots each tick. Never saved.
#[derive(Clone, Debug)]
pub struct Hunt {
    kind: Kind,
    beds: u8,
    next: usize,
    best: Option<(i32, Site)>,
}
/// Longest way in to a dug room.
const HALL: i32 = 5;

fn is_done(w: &World, p: P, s: Step) -> bool {
    let t = w.get(p.0, p.1);
    match s {
        Step::Clear => {
            !matches!(t, tile::STUMP | tile::LEAVES | tile::TRUNK) && (!tile_def(t).solid || made(t))
        }
        Step::Back(_) => w.wall(p.0, p.1) != 0 || tile_def(t).solid,
        Step::Put(it) => {
            let want = item_def(it).tile.unwrap_or(tile::AIR);
            // A player may have finished a wall their own way, or hung a better lamp.
            let light = |t| tile_def(t).light.iter().sum::<f32>() > 0.9;
            t == want
                || want == tile::DOOR && t == tile::DOOR_OPEN
                // A block in the doorway is no door: it would shut the room for good.
                || want != tile::DOOR && tile_def(want).solid && tile_def(t).solid
                || light(want) && light(t)
                || !tile_def(want).solid && t != tile::AIR && !tile_def(t).frail
        }
    }
}

impl Game {
    /// What room the colony should raise next: beds in rooms for everyone here and on the way
    /// first, then a storeroom, a kitchen, a workshop and a hall as the Stores allow.
    fn room_wanted(&self) -> Option<(Kind, u8)> {
        let r = &self.ext.renown;
        let room = self.kin_cap().saturating_sub(self.kin.len()) as u32;
        let people = self.kin.len() + r.coming.min(room) as usize;
        let taken = self.claimed().iter().filter(|b| self.is_home(**b)).count();
        let housed = self.kin.iter().filter(|k| k.bed.is_some_and(|b| self.is_home(b))).count();
        let short = (people - housed).saturating_sub(self.beds().saturating_sub(taken));
        if self.kin.is_empty() {
            return None;
        }
        // No bed, no Bedroom: they want grass or roots first.
        let beds = self.stores.get(item::BED) >= short.min(3) as u32
            || self.stores.get(item::FIBER) >= 8 + kin_data().keep(item::FIBER)
            || !self.ext.brain.grass.is_empty();
        if short > 0 && beds {
            return Some((Kind::Bedroom, short.min(3) as u8));
        }
        let has = |k: Kind| self.ext.rooms.list.iter().any(|r| r.kind == k);
        let rich = |it: ItemId, n: u32| self.stores.get(it) >= n + kin_data().keep(it);
        let spare = rich(item::WOOD, 60) || rich(item::PLANKS, 60);
        [
            (Kind::Storeroom, spare),
            // Kitchens and workshops are for the player to make: the Kin work at what stands there.
            (Kind::Hall, spare && self.kin.len() >= 5),
        ]
        .into_iter()
        .find(|(k, ok)| *ok && !has(*k))
        .map(|(k, _)| (k, 0))
    }

    /// Chooses a site, marks out its next phase, and sees it finished. A little each tick.
    pub(super) fn build_tick(&mut self) {
        if self.tick.is_multiple_of(60) {
            self.sweep_marks();
        }
        if self.ext.brain.hunt.is_some() {
            self.hunt_site();
            return;
        }
        if !self.tick.is_multiple_of(30) || self.ext.mind.no_build || self.kin.is_empty() {
            return;
        }
        if self.ext.mind.site.is_some() {
            self.site_tick();
        } else if self.tick.is_multiple_of(300)
            && self.ext.brain.reach.ready
            && self.ext.raid.is_none()
            && self.tide.is_none()
            && let Some((kind, beds)) = self.room_wanted()
        {
            self.ext.brain.hunt = Some(Hunt { kind, beds, next: 0, best: None });
        }
        self.mine_tick();
        self.ways_tick();
    }

    /// No mark without a reason: none on a block that is gone, and none of the Kin's own that belongs
    /// to neither the room they raise nor the end of the mine they dig.
    fn sweep_marks(&mut self) {
        let w = &self.world;
        let gone = |(p, m): (&P, &super::kin::MarkEntry)| {
            (m.mark == Mark::Dig && w.get(p.0, p.1) == tile::AIR).then_some(*p)
        };
        let gone: Vec<P> = self.marks.iter().filter_map(gone).collect();
        for p in gone {
            self.unmark(p);
        }
        let end = self.ext.mind.mine.map(|m| m.at);
        let stray = |p: &&P| {
            self.side_plan(**p)
                && self.marks.get(p).is_some_and(|m| m.mark == Mark::Dig)
                && end.is_none_or(|e| (p.0 - e.0).abs() > TRAIL)
        };
        let stray: Vec<P> = self.ext.mind.plans.iter().filter(stray).copied().collect();
        self.unplan(|p| stray.contains(&p));
    }

    fn hunt_site(&mut self) {
        let Some(mut h) = self.ext.brain.hunt.take() else { return };
        let w = match (h.kind, h.beds) {
            (Kind::Bedroom, 3) | (Kind::Hall, _) => 7,
            _ => 6,
        } + (self.day % 2) as i32;
        let (hx, hy) = self.world.hearth;
        // Spots by distance from the campfire: a house on that column, then rooms dug under it.
        let per = 1 + 2 * (DOWN + 10) as usize;
        let all = (ACROSS * 2) as usize * per;
        for _ in 0..LOOKS * 4 {
            if h.next >= all {
                break;
            }
            let (c, k) = ((h.next / per) as i32, h.next % per);
            h.next += 1;
            let x = hx + if c % 2 == 0 { c / 2 + 9 } else { -(c / 2) - 9 - w };
            let site = Site {
                kind: h.kind,
                at: (x, hy),
                w,
                dug: k > 0,
                side: if k % 2 == 0 { 1 } else { -1 },
                beds: h.beds,
                wall: self.wall_stuff(),
                gable: (self.ext.mind.built + self.day).is_multiple_of(2),
                hall: 0,
                day: self.day,
            };
            let found = if k == 0 {
                self.house_fits(site)
            } else {
                self.dug_fits(Site { at: (x, hy - 10 + (k as i32 - 1) / 2), ..site })
            };
            if let Some((cost, s)) = found
                && h.best.as_ref().is_none_or(|b| cost < b.0)
            {
                h.best = Some((cost, s));
            }
        }
        let near = h.best.as_ref().is_some_and(|b| (h.next / per / 2) as i32 > b.0 + 10);
        if h.next < all && !near {
            self.ext.brain.hunt = Some(h);
            return;
        }
        let Some((_, s)) = h.best else { return };
        let what = s.kind.label().to_lowercase();
        self.say(
            super::game::tile_center(s.at.0 + s.w / 2, s.at.1 - 4),
            format!("A {what} would fit here."),
            [230, 210, 160],
        );
        self.ext.mind.site = Some(s);
    }

    /// Brick when there is stone to spare, else planks.
    fn wall_stuff(&self) -> ItemId {
        let brick = self.stores.get(item::BRICK) >= 12
            || self.stores.get(item::STONE) >= 80 && self.station_near_home(super::db::Station::Workbench);
        if brick { item::BRICK } else { item::PLANKS }
    }

    /// Is this box free of everything people made, planned or planted, dry, and out of the way?
    fn ground_free(&self, a: P, b: P) -> bool {
        let w = &self.world;
        (a.1..=b.1).all(|y| {
            (a.0..=b.0).all(|x| {
                let t = w.get(x, y);
                let d = tile_def(t);
                let ours = d.solid && !wild(t)
                    || t != tile::AIR
                        && !d.solid
                        && !d.frail
                        && !matches!(t, tile::LEAVES | tile::STUMP | tile::TRUNK)
                    || self.ext.planted.contains(&(x, y));
                !ours
                    && w.liquid(x, y).0 == 0
                    && !self.marks.contains_key(&(x, y))
                    && !self.ext.placed.contains(&(x, y))
            })
        })
    }

    /// A house whose floor lies on the ground at this column, if the land is level and clear.
    fn house_fits(&self, mut s: Site) -> Option<(i32, Site)> {
        let w = &self.world;
        let x = s.at.0;
        let ground = |x: i32| {
            let y0 = w.surface_at(x);
            (y0 - 6..y0 + 8).find(|y| w.solid(x, *y))
        };
        let tops: Vec<i32> = (x - 2..=x + s.w + 1).map(ground).collect::<Option<_>>()?;
        let mut sorted = tops.clone();
        sorted.sort_unstable();
        let y = sorted[sorted.len() / 2] - 1;
        s.at.1 = y;
        // Each end steps out onto the hill within two tiles, and not too much has to be moved.
        let ends = [tops[0], tops[tops.len() - 1]];
        let moved: i32 = tops[1..tops.len() - 1].iter().map(|t| (t - y - 1).abs()).sum();
        if ends.iter().any(|t| (t - y - 1).abs() > 2)
            || tops.iter().any(|t| (t - y - 1).abs() > 3)
            || moved > 14
        {
            return None;
        }
        if (y - self.world.hearth.1).abs() > 24 || self.is_refused(s.center(), 12) {
            return None;
        }
        // Out from under the eaves and away: a door onto a pocket in the rock leads nowhere.
        let clear = [(x - 3, x - 4), (x + s.w + 2, x + s.w + 3)].into_iter().all(|(a, b)| {
            ground(a).is_some_and(|t| t >= y - 1 && t <= y + 4) && ground(b).is_some_and(|t| t >= y - 2)
        });
        if !clear {
            return None;
        }
        let ((x0, y0), (x1, y1)) = s.bounds();
        if !self.ground_free((x0 - 1, y0 - 1), (x1 + 1, y1 + 1)) {
            return None;
        }
        let trees = (x0..=x1).filter(|xx| (y0..=y).any(|yy| w.get(*xx, yy) == tile::TRUNK)).count() as i32;
        // Firm ground under the floor, so nothing opens into a cave.
        let firm = (x0..=x1).all(|xx| (x0 + 1..x1).contains(&xx) && w.solid(xx, y + 4) || w.solid(xx, y + 2));
        if trees > 2 || !firm || !self.ext.brain.reach.near((x0, y), 2) {
            return None;
        }
        // A house eats a small wood. Where there is none to spare, a room in the rock will do.
        let bare = self.stores.get(item::WOOD) + self.stores.get(item::PLANKS) < 90
            && self.ext.brain.trees.len() < 12;
        Some((self.site_cost(&s) + moved * 2 + trees * 6 + if bare { 60 } else { 0 }, s))
    }

    /// A room dug into whole rock, with its door on a floor the Kin can walk to.
    fn dug_fits(&self, mut s: Site) -> Option<(i32, Site)> {
        let door = if s.side < 0 { s.at.0 - 1 } else { s.at.0 + s.w };
        // In from the open: rock all the way from the door to the hillside.
        let (w, y) = (&self.world, s.at.1);
        s.hall = (0..=HALL).find(|n| path::open(w, door + s.side * (n + 1), y))?;
        let w = &self.world;
        let ((x, y), r) = (s.at, s.at.0 + s.w);
        let out = if s.side < 0 { x - 2 - s.hall } else { r + 1 + s.hall };
        let door = if s.side < 0 { x - 1 } else { r };
        // The cheap looks first: a floor outside to come in from, and rock where the door goes.
        if !path::open(w, out, y)
            || !w.solid(out, y + 1)
            || !w.solid(door, y)
            || !w.solid(x + s.w / 2, y - 1)
            || !self.ext.brain.reach.has((out, y))
        {
            return None;
        }
        let rock = |xx: i32, yy: i32| {
            let t = w.get(xx, yy);
            wild(t) && w.solid(xx, yy) && tile_def(t).loose == Loose::No
        };
        let way_in = (1..=s.hall).all(|n| {
            let xx = door + s.side * n;
            // A roof over the way in as well: cut into a gentle slope it would make a cliff of a
            // path people use.
            rock(xx, y)
                && rock(xx, y + 1)
                && w.solid(xx, y - 2)
                && tile_def(w.get(xx, y - 2)).loose == Loose::No
                && tile_def(w.get(xx, y - 1)).loose == Loose::No
        });
        let whole = way_in && (x - 1..=r).all(|xx| (y - TALL - 1..=y + 1).all(|yy| rock(xx, yy)));
        let best = [Tool::Pick, Tool::Shovel, Tool::Axe].map(|t| (t, self.best_owned(t)));
        let tool = |t: u8| {
            let d = tile_def(t);
            let have = best.iter().find(|b| b.0 == d.tool).and_then(|b| b.1);
            d.power(have.map(|tier| (d.tool, 1.0, tier))).1
        };
        // Near on the map is not near on foot: caves wind.
        let way = self.ext.brain.reach.path((out, y));
        let walk = way.len() as i32;
        // Nor through the deep or under water: they will walk it every evening.
        let deep = way.iter().filter(|p| p.1 > w.surface_at(p.0) + CALM).count() as i32;
        let wet = way.iter().filter(|p| path::deep_water(w, p.0, p.1)).count() as i32;
        if !whole
            || walk > WALK
            || deep > 30
            || wet > 4
            || !self.ground_free(s.bounds().0, s.bounds().1)
            || !(y - TALL + 1..=y).all(|yy| (x..r).all(|xx| tool(w.get(xx, yy))))
            || !(1..=s.hall).all(|n| tool(w.get(door + s.side * n, y)))
            || self.is_refused(s.center(), 12)
            || self.ext.rooms.at((out, y)).is_some()
            || self.world.places.iter().any(|p| (p.x - x).abs() < p.r + 10 && (p.y - y).abs() < p.r + 6)
        {
            return None;
        }
        Some((self.site_cost(&s) + 12 + (y - self.world.hearth.1).abs() + walk / 3 + deep * 2 + wet * 6, s))
    }

    /// Close to the campfire and to the homes there are, but not on top of either.
    fn site_cost(&self, s: &Site) -> i32 {
        let c = s.center();
        let (hx, _) = self.world.hearth;
        let homes =
            self.ext.rooms.list.iter().map(|r| (r.center().0 - c.0).abs()).min().unwrap_or(40).min(40);
        (c.0 - hx).abs() + homes / 2
    }

    /// Done, or a footing nobody can get at: a hollow shut in under the floor needs none. One that
    /// shows the sky does, whatever lies on it, as long as there is a side to reach it from.
    fn step_done(&self, s: &Site, p: P, st: Step) -> bool {
        let w = &self.world;
        let shut = |p: P| {
            let round = [(p.0 - 1, p.1), (p.0 + 1, p.1), (p.0, p.1 + 1)];
            w.solid(p.0, p.1 - 1) && (w.wall(p.0, p.1) != 0 || round.iter().all(|q| w.solid(q.0, q.1)))
        };
        !s.dug && p.1 > s.at.1 + 1 && shut(p) || is_done(w, p, st)
    }

    /// Marks out what is next on the site, or finishes it.
    fn site_tick(&mut self) {
        let Some(s) = self.ext.mind.site.clone() else { return };
        // As long as it grows, they keep at it.
        let left = s.phases().iter().flatten().filter(|(p, st)| !self.step_done(&s, *p, *st)).count();
        if left != self.ext.mind.site_left {
            self.ext.mind.site_left = left;
            if let Some(s) = &mut self.ext.mind.site {
                s.day = self.day;
            }
        }
        if self.day > s.day + PATIENCE {
            self.drop_site(true);
            return;
        }
        let phases = s.phases();
        let Some(todo) = phases.iter().find(|ph| ph.iter().any(|(p, st)| !self.step_done(&s, *p, *st)))
        else {
            self.ext.mind.site = None;
            self.ext.mind.built += 1;
            self.unplan(|p| s.covers(p));
            let what = s.kind.label();
            let line = format!("The Kin finished a {what} of their own making.");
            self.chronicle.push((self.day, line, Tone::Home));
            self.toast(format!("A new {what}"), "The Kin built it themselves.", [230, 210, 160]);
            return;
        };
        let clearing = todo.iter().any(|(_, st)| *st == Step::Clear);
        for &(p, st) in todo {
            if self.step_done(&s, p, st) {
                continue;
            }
            let t = self.world.get(p.0, p.1);
            // Somebody built here meanwhile: it is theirs now.
            if clearing && (made(t) || self.ext.placed.contains(&p)) {
                self.drop_site(true);
                return;
            }
            // A stump or a branch where a block goes comes out first.
            let brush = matches!(t, tile::STUMP | tile::LEAVES | tile::TRUNK) && !matches!(st, Step::Back(_));
            self.plan(
                p,
                match st {
                    _ if brush => Mark::Dig,
                    Step::Clear => Mark::Dig,
                    Step::Put(it) | Step::Back(it) => Mark::Build(it),
                },
            );
        }
    }

    /// Does something of the room being raised go here, or right under here, that a torch would
    /// be in the way of?
    pub(super) fn site_keeps(&self, p: P) -> bool {
        let Some(s) = self.ext.mind.site.as_ref().filter(|s| s.covers(p)) else { return false };
        s.phases().iter().flatten().any(|(q, st)| match st {
            Step::Put(item::TORCH) | Step::Back(_) => false,
            Step::Put(it) if *it == item::DOOR || !item_def(*it).tile.is_some_and(|t| tile_def(t).solid) => {
                (q.0 - p.0).abs() <= i32::from(*it != item::DOOR) && q.1 == p.1
            }
            Step::Put(_) => *q == p,
            // A torch on the floor falls when the floor goes. One on a wall stays.
            Step::Clear => {
                *q == (p.0, p.1 + 1) && self.world.solid(q.0, q.1) && self.world.wall(p.0, p.1) == 0
            }
        })
    }

    /// Too dark to go on digging at `p`: a torch is planned in the open beside it, out of the way
    /// of what will stand there.
    pub(super) fn light_plan(&mut self, p: P) {
        let w = &self.world;
        let dark = |q: &P| path::open(w, q.0, q.1) && !self.lit(q.0, q.1);
        let beside = [(1, 0), (-1, 0), (0, -1), (0, 1)].map(|(a, b)| (p.0 + a, p.1 + b));
        let Some(c) = beside.into_iter().find(dark) else { return };
        let mut near: Vec<P> = (-3..=3).flat_map(|y| (-3..=3).map(move |x| (c.0 + x, c.1 + y))).collect();
        near.sort_by_key(|q| ((q.0 - c.0).abs() + (q.1 - c.1).abs(), *q));
        let spot = near.into_iter().find(|q| {
            w.get(q.0, q.1) == tile::AIR
                && self.ext.brain.reach.near(*q, 2)
                && !self.site_keeps(*q)
                && self.can_place(item::TORCH, q.0, q.1, false)
        });
        if let Some(q) = spot {
            self.plan(q, Mark::Build(item::TORCH));
        }
    }

    /// Gives a site up and takes its marks away.
    pub(super) fn drop_site(&mut self, refuse: bool) {
        let Some(s) = self.ext.mind.site.take() else { return };
        self.unplan(|p| s.covers(p));
        if refuse {
            self.refuse(s.center());
        }
    }

    /// Is this mark for the wall behind a room rather than a block in it?
    pub fn is_back(&self, p: P) -> bool {
        self.own_plan(p)
            && self.ext.mind.site.as_ref().is_some_and(|s| {
                let inside =
                    (s.at.0..s.at.0 + s.w).contains(&p.0) && (s.at.1 - TALL + 1..=s.at.1).contains(&p.1);
                let doorway = p.1 == s.at.1 && (p.0 == s.at.0 - 1 || p.0 == s.at.0 + s.w);
                !s.dug && (inside || doorway) && self.world.wall(p.0, p.1) == 0
            })
    }
    /// May the Kin use one more of this for work of their own?
    pub(super) fn to_spare(&self, it: ItemId) -> bool {
        self.stores.get(it) > kin_data().keep(it) + self.ordered(it) + self.first_tools(it)
    }
    /// What the first axe and pick will take while there is none: a colony needs them before walls.
    fn first_tools(&self, it: ItemId) -> u32 {
        [Tool::Axe, Tool::Pick]
            .into_iter()
            .filter(|t| self.ext.brain.wanted[*t as usize].0 != 0 && self.best_owned(*t).is_none())
            .filter_map(|t| {
                let of = |r: &&super::db::Recipe| {
                    item_def(r.out).kind.tool().is_some_and(|k| k.0 == t && k.2 == 0)
                };
                db().recipes.iter().find(of)
            })
            .flat_map(|r| &r.needs)
            .filter(|n| n.0 == it)
            .map(|n| n.1)
            .sum()
    }

    /// Why the Kin put this mark down.
    pub fn plan_why(&self, p: P) -> String {
        match &self.ext.mind.site {
            Some(s) if s.covers(p) => match s.kind {
                Kind::Bedroom => "someone needs a bed in a room".into(),
                k => format!("the colony has no {} yet", k.label().to_lowercase()),
            },
            _ if self.ext.mind.mine.is_some() => "the Stores are short of stone, coal or ore".into(),
            _ => "a nicer room is a better rest".into(),
        }
    }

    /// Someone free sees to what the site is waiting for: makes or gathers it.
    pub(super) fn site_chore(&mut self, i: usize, from: P) -> bool {
        let Some(s) = self.ext.mind.site.clone() else { return false };
        let mut need: Vec<(ItemId, u32)> = vec![];
        // The next phases together, so the doors are made while the walls go up.
        for (p, st) in s.phases().into_iter().flatten() {
            let (Step::Put(it) | Step::Back(it)) = st else { continue };
            if !self.step_done(&s, p, st) {
                match need.iter_mut().find(|n| n.0 == it) {
                    Some(n) => n.1 += 1,
                    None => need.push((it, 1)),
                }
            }
        }
        // Light to work by, if a mark waits for one.
        let dark = self
            .ext
            .mind
            .plans
            .iter()
            .any(|p| self.marks.get(p).is_some_and(|m| m.mark == Mark::Build(item::TORCH)));
        if dark && !need.iter().any(|n| n.0 == item::TORCH) {
            need.insert(0, (item::TORCH, 1));
        }
        // Fists are no way to build a house.
        if !need.is_empty() && !self.has_tool(i, Tool::Axe, 0) {
            self.lacks(i, Tool::Axe, 0);
        }
        // What can be made right now goes before what must be gathered for.
        let ready = |it: ItemId| {
            (0..db().recipes.len()).any(|n| {
                let r = &db().recipes[n];
                r.out == it && self.station_near_home(r.at) && self.may_make(n)
            })
        };
        need.sort_by_key(|n| !ready(n.0));
        for (it, n) in need {
            let want = n + kin_data().keep(it) + self.ordered(it);
            let have = self.stores.get(it);
            if have >= want {
                continue;
            }
            // One maker for each thing; a second for planks, which everything is made of.
            let r = db().recipes.iter().position(|r| r.out == it);
            let on_it = self
                .kin
                .iter()
                .filter(|k| matches!(k.task, super::kin::Task::Cook(j) if Some(j as usize) == r));
            if on_it.count() >= if it == item::PLANKS { 2 } else { 1 } {
                continue;
            }
            if self.get_item(i, from, it, want - have, false, 2) {
                self.kin[i].gear.why = format!("we are building a {}", s.kind.label().to_lowercase());
                return true;
            }
        }
        false
    }

    // ---- the mine ------------------------------------------------------------------------------

    /// Digs on when stone, coal or copper is short: a stair into the hill, then a gallery. Never
    /// into a cave, water or the next layer: finding those is the player's business.
    fn mine_tick(&mut self) {
        if !self.tick.is_multiple_of(60) || self.ext.mind.mines >= MINES + self.day {
            return;
        }
        let site = self.ext.mind.site.clone();
        // The next stretch is marked while they dig the last of this one, so nobody goes home in
        // between and comes all the way back.
        let of_mine = |p: &&P| !site.as_ref().is_some_and(|s| s.covers(**p));
        let left = self.ext.mind.plans.iter().filter(of_mine).count();
        let Some(m) = self.ext.mind.mine else {
            let short = MINED.iter().any(|it| self.short_of(*it));
            if short && self.tick.is_multiple_of(300) && self.ext.brain.reach.ready && !self.digs_wait() {
                self.open_mine();
            }
            return;
        };
        // Nobody goes to the mine before there is a pick, so nobody would find out there that one is missing.
        if self.best_owned(Tool::Pick).is_none() {
            self.ext.brain.wanted[Tool::Pick as usize] = (self.tick, 0);
        }
        // One begun long ago and far away is given up, marks and all.
        let hx = self.world.hearth.0;
        if (m.at.0 - hx).abs() > FAR_OUT {
            self.close_mine();
            return;
        }
        if left > AHEAD {
            if self.day > m.day + 1 {
                self.close_mine();
            }
            return;
        }
        if MINED.iter().all(|it| self.stores.get(*it) >= self.want(*it).full) {
            return;
        }
        // What a player marked comes first: no new marks of their own until that is done.
        if self.digs_wait() {
            return;
        }
        let mut at = m.at;
        let mut dug = 0;
        for _ in 0..STRETCH {
            let Some((next, tiles)) = self.mine_step(at, m.dir, m.top) else { break };
            if (next.0 - hx).abs() > FAR_OUT {
                break;
            }
            for t in tiles {
                self.plan(t, Mark::Dig);
            }
            at = next;
            dug += 1;
        }
        if dug == 0 || m.len >= MINE_LEN {
            // What is marked already is still dug.
            if left == 0 || self.day > m.day + 1 {
                self.close_mine();
            }
            return;
        }
        // A torch as they go, so nobody works in the dark.
        if self.can_place(item::TORCH, m.at.0, m.at.1, false) && self.stores.get(item::TORCH) > 0 {
            self.plan(m.at, Mark::Build(item::TORCH));
        }
        self.ext.mind.mine = Some(Mine { at, len: m.len + dug, day: self.day, ..m });
    }
    fn close_mine(&mut self) {
        let site = self.ext.mind.site.clone();
        self.unplan(|p| !site.as_ref().is_some_and(|s| s.covers(p)));
        self.ext.mind.mine = None;
        self.ext.mind.mines += 1;
    }

    /// The next column of a mine from where its end is: a step down while the stair lasts, else
    /// straight on, whichever the rules allow.
    fn mine_step(&self, at: P, dir: i32, top: i32) -> Option<(P, Vec<P>)> {
        let w = &self.world;
        let floor = w.seal_row(w.seal_under(at.1)).map_or(i32::MAX, |r| r - 14);
        let down = at.1 < (top + MINE_DEEP).min(floor);
        let x = at.0 + dir;
        let ok = |y: i32, high: i32| {
            let tiles: Vec<P> = (y - high + 1..=y).map(|yy| (x, yy)).collect();
            let under =
                w.solid(x, y + 1) && wild(w.get(x, y + 1)) && tile_def(w.get(x, y + 1)).loose == Loose::No;
            let fine = tiles.iter().all(|p| {
                let t = w.get(p.0, p.1);
                let edge = p.1 < w.surface_at(p.0) + 1;
                let shut = w.solid(p.0 + dir, p.1) || edge;
                let wet =
                    [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| w.liquid(p.0 + a, p.1 + b).0 > 0);
                let free = !w.solid(p.0, p.1) && edge;
                let rock = wild(t) && tile_def(t).loose == Loose::No && !self.ext.placed.contains(p);
                (free || rock && shut) && !wet && !self.marks.contains_key(p)
            });
            let roof = w.get(x, y - high);
            let roofed = tile_def(roof).loose == Loose::No && (!made(roof) || roof == tile::AIR);
            (under && fine && roofed)
                .then(|| ((x, y), tiles.into_iter().filter(|p| w.solid(p.0, p.1)).collect()))
        };
        if down && let Some(s) = ok(at.1 + 1, 3) { Some(s) } else { ok(at.1, 2) }
    }

    /// Finds a hillside to go in at: clear of homes and fields, with enough rock behind it.
    fn open_mine(&mut self) {
        let (hx, _) = self.world.hearth;
        let n = self.ext.brain.mine_look;
        self.ext.brain.mine_look = (n + 1) % MINE_LOOKS;
        for k in 0..6 {
            let c = (n * 6 + k) as i32 % MINE_LOOKS as i32;
            let side = if (c + self.ext.mind.mines as i32) % 2 == 0 { 1 } else { -1 };
            let x = hx + side * (26 + c / 2);
            let w = &self.world;
            let s = w.surface_at(x);
            let Some(top) = (s - 6..s + 8).find(|y| w.solid(x, *y)) else { continue };
            let at = (x, top - 1);
            if self.is_refused(at, 12) || !self.ext.brain.reach.near(at, 1) {
                continue;
            }
            for dir in [side, -side] {
                let far = (x + dir * (MINE_DEEP + 4), at.1 + MINE_DEEP + 2);
                if !self.ground_free((x.min(far.0) - 2, at.1 - 3), (x.max(far.0) + 2, at.1 + 1)) {
                    continue;
                }
                let mut p = at;
                let mut steps = 0;
                while steps < MINE_FIT
                    && let Some((q, _)) = self.mine_step(p, dir, at.1)
                {
                    p = q;
                    steps += 1;
                }
                if steps >= MINE_FIT {
                    self.ext.mind.mine = Some(Mine { at, dir, top: at.1, len: 0, day: self.day });
                    self.ext.brain.mine_look = 0;
                    return;
                }
            }
        }
    }

    /// Counts spots good for a house and for a dug room; for tuning.
    #[cfg(test)]
    pub(super) fn survey_sites(&self) -> ((usize, usize, [usize; 6]), Option<Site>) {
        let (hx, hy) = self.world.hearth;
        let mut no = [0; 6];
        let (mut a, mut b) = (0, 0);
        let mut best = None;
        for x in hx - ACROSS..hx + ACROSS {
            let s = Site {
                kind: Kind::Bedroom,
                at: (x, hy),
                w: 6,
                dug: false,
                side: 1,
                beds: 1,
                wall: item::PLANKS,
                gable: false,
                hall: 0,
                day: 1,
            };
            match self.house_fits(s.clone()) {
                Some(f) => {
                    a += 1;
                    if best.as_ref().is_none_or(|b: &(i32, Site)| f.0 < b.0) {
                        best = Some(f);
                    }
                }
                None => no[self.house_no(s.clone())] += 1,
            }
            for y in hy - 10..hy + DOWN {
                for side in [-1, 1] {
                    if let Some(f) = self.dug_fits(Site { at: (x, y), dug: true, side, ..s.clone() }) {
                        b += 1;
                        if best.as_ref().is_none_or(|b| f.0 < b.0) {
                            best = Some(f);
                        }
                    }
                }
            }
        }
        ((a, b, no), best.map(|b| b.1))
    }
    #[cfg(test)]
    fn house_no(&self, mut s: Site) -> usize {
        let w = &self.world;
        let x = s.at.0;
        let ground = |x: i32| (w.surface_at(x) - 6..w.surface_at(x) + 8).find(|y| w.solid(x, *y));
        let tops: Vec<i32> = (x - 2..=x + s.w + 1).filter_map(ground).collect();
        let mut sorted = tops.clone();
        sorted.sort_unstable();
        let y = sorted[sorted.len() / 2] - 1;
        s.at.1 = y;
        if tops.iter().any(|t| (t - y - 1).abs() > 3) {
            return 0;
        }
        let ((x0, y0), (x1, y1)) = s.bounds();
        if !self.ground_free((x0 - 1, y0 - 1), (x1 + 1, y1 + 1)) {
            return 1;
        }
        if !(x0 + 1..x1).all(|xx| w.solid(xx, y + 4)) {
            return 3;
        }
        if !self.ext.brain.reach.near((x0, y), 2) {
            return 4;
        }
        5
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::{Cmd, MarkKind};
    use crate::sim::player::Input;

    /// Does everything a site asks for at once, as if the Kin had done it.
    fn raise(g: &mut Game, s: &Site) {
        for ph in s.phases() {
            for (p, st) in ph {
                if is_done(&g.world, p, st) {
                    continue;
                }
                match st {
                    Step::Clear => g.world.put(p.0, p.1, tile::AIR),
                    Step::Put(it) => {
                        assert!(g.can_place(it, p.0, p.1, false), "{it} cannot go at {p:?} of {s:?}");
                        g.world.put(p.0, p.1, item_def(it).tile.unwrap());
                    }
                    Step::Back(it) => {
                        assert!(g.can_place(it, p.0, p.1, true), "no wall can go at {p:?} of {s:?}");
                        g.world.put_wall(p.0, p.1, item_def(it).tile.unwrap());
                    }
                }
            }
        }
    }

    /// Where a finished room is not whole: a hole in the shell between its roof and the hill it
    /// stands on, an end without its door, an open tile with nothing behind it.
    fn gaps(w: &World, s: &Site) -> Vec<(P, &'static str)> {
        let ((x, y), l, r) = (s.at, s.at.0 - 1, s.at.0 + s.w);
        let mut out = vec![];
        let doors = if s.dug { vec![if s.side < 0 { l } else { r }] } else { vec![l, r] };
        for xx in l..=r {
            for yy in y - TALL..=y + 4 {
                let (t, inside) = (w.get(xx, yy), (x..r).contains(&xx) && (y - TALL + 1..=y).contains(&yy));
                let door = yy == y && doors.contains(&xx);
                let solid = tile_def(t).solid && !matches!(t, tile::DOOR | tile::DOOR_OPEN);
                if door && !matches!(t, tile::DOOR | tile::DOOR_OPEN) {
                    out.push(((xx, yy), "no door"));
                } else if !inside && !door && !solid && (yy <= y + 1 || w.wall(xx, yy) == 0) {
                    out.push(((xx, yy), if yy > y { "hangs" } else { "hole" }));
                }
                if (inside || door) && w.wall(xx, yy) == 0 {
                    out.push(((xx, yy), "nothing behind"));
                }
            }
        }
        out
    }

    /// Does what a site asks for the way it gets done in a colony, only always the last thing of a
    /// phase first: whoever comes takes what is nearest to them.
    fn raise_backwards(g: &mut Game, s: &Site) {
        for _ in 0..400 {
            let phases = s.phases();
            let left = |ph: &&Vec<(P, Step)>| ph.iter().any(|(p, st)| !g.step_done(s, *p, *st));
            let Some(ph) = phases.iter().find(left) else { return };
            let &(p, st) = ph.iter().rfind(|(p, st)| !g.step_done(s, *p, *st)).unwrap();
            let tile_of = |it: ItemId| item_def(it).tile.unwrap();
            match st {
                Step::Clear => g.world.put(p.0, p.1, tile::AIR),
                Step::Put(it) => g.world.put(p.0, p.1, tile_of(it)),
                Step::Back(it) => g.world.put_wall(p.0, p.1, tile_of(it)),
            }
        }
        panic!("never done: {s:?}");
    }

    /// Walls from the ground to the roof, a door at each end, something behind every open tile
    /// and behind the doors, and firm ground or a footing below. On a slope as well.
    #[test]
    fn a_home_of_theirs_has_no_gaps() {
        let (mut houses, mut slopes, mut dug) = (0, 0, 0);
        for seed in 1..=8 {
            let mut g = Game::new(seed);
            g.kin.clear();
            g.mobs.clear();
            g.reach_now();
            let (hx, hy) = g.world.hearth;
            let mut sites: Vec<Site> = g.survey_sites().1.into_iter().collect();
            let kind = if sites.is_empty() { continue } else { sites[0].clone() };
            sites.retain(|s| s.dug);
            for x in (hx - 80..hx + 80).step_by(12) {
                let s = Site {
                    at: (x, hy),
                    dug: false,
                    side: 1,
                    hall: 0,
                    w: 6,
                    beds: 2,
                    gable: x % 2 == 0,
                    ..kind.clone()
                };
                sites.extend(g.house_fits(s).map(|f| f.1));
            }
            for s in sites {
                let ((x, y), r) = (s.at, s.at.0 + s.w);
                if s.dug {
                    dug += 1;
                } else {
                    houses += 1;
                    // Every other one with the hill cut away under one end, the sky behind it.
                    if houses % 2 == 0 {
                        slopes += 1;
                        for p in (r - 2..=r + 1).flat_map(|xx| [(xx, y + 2), (xx, y + 3)]) {
                            g.world.put(p.0, p.1, tile::AIR);
                            g.world.put_wall(p.0, p.1, tile::AIR);
                        }
                        g.world.put(x + 2, y + 3, tile::AIR);
                    }
                }
                g.ext.mind.site = Some(s.clone());
                for (p, st) in s.phases().into_iter().flatten() {
                    if matches!(st, Step::Back(_)) && g.world.wall(p.0, p.1) == 0 {
                        g.ext.mind.plans.insert(p);
                        assert!(g.is_back(p), "seed {seed}: {p:?} would be shut with a block, {s:?}");
                    }
                }
                g.ext.mind.plans.clear();
                g.ext.mind.site = None;
                raise_backwards(&mut g, &s);
                assert_eq!(gaps(&g.world, &s), [], "seed {seed}: {s:?}");
            }
        }
        assert!(houses > 12 && slopes > 5 && dug > 0, "{houses} houses, {slopes} on a slope, {dug} dug");
    }

    /// On every kind of land the plan can be built in its own order, makes a real room of the
    /// kind asked for, and leaves the hill open from one side to the other.
    #[test]
    fn a_planned_room_can_be_built_and_blocks_no_way() {
        let mut dug = 0;
        for seed in 1..=8 {
            for kind in [Kind::Bedroom, Kind::Storeroom, Kind::Kitchen, Kind::Workshop, Kind::Hall] {
                let mut g = Game::new(seed);
                g.player.teleport(glam::vec2(g.world.hearth.0 as f32, g.world.hearth.1 as f32));
                g.kin.clear();
                g.mobs.clear();
                g.reach_now();
                let Some(mut s) = g.survey_sites().1 else { continue };
                s.kind = kind;
                s.w = 7;
                s.beds = 3;
                s.gable = seed % 2 == 0;
                if !s.dug && g.house_fits(s.clone()).is_none() {
                    continue;
                }
                if s.dug {
                    s.w = 6;
                    s.beds = 2;
                    dug += 1;
                }
                let before = g.ext.brain.reach.len();
                raise(&mut g, &s);
                g.tick = 20;
                g.rooms_tick();
                let r = g.ext.rooms.of(s.furniture()[0].0).expect("a room");
                assert_eq!(r.kind, kind, "seed {seed}");
                assert!(r.stars >= 1, "seed {seed}: at least Snug");
                g.reach_now();
                let after = g.ext.brain.reach.len();
                assert!(after + 80 > before, "seed {seed} {kind:?}: {before} tiles in reach became {after}");
            }
        }
        assert!(dug > 0, "some are dug into the rock");
    }

    #[test]
    fn clearing_one_mark_ends_the_whole_plan_and_the_kin_look_elsewhere() {
        let mut g = crate::sim::balance::village(5);
        while g.ext.mind.plans.is_empty() {
            g.step(&Input::default());
            assert!(g.day < 3, "they plan a room of their own");
        }
        let s = g.ext.mind.site.clone().expect("a site");
        // A player's own mark next to it stays.
        let mine = (s.at.0 - 6, s.at.1 + 2);
        g.command(Cmd::Mark(MarkKind::Dig, mine, mine));
        let p = *g.ext.mind.plans.iter().find(|p| s.covers(**p)).expect("a mark");
        g.command(Cmd::Mark(MarkKind::Clear, p, p));
        assert!(g.ext.mind.site.is_none());
        assert!(!g.marks.keys().any(|q| s.covers(*q)), "every mark of it is gone");
        assert!(g.marks.contains_key(&mine), "the player's mark stays");
        for _ in 0..60 * 60 {
            g.step(&Input::default());
        }
        if let Some(n) = &g.ext.mind.site {
            assert!((n.center().0 - s.center().0).abs() > 12, "not there again");
        }
    }

    #[test]
    fn switched_off_they_plan_nothing() {
        let mut g = crate::sim::balance::village(5);
        g.command(Cmd::Habit(crate::sim::mind::Habit::Build, false));
        for _ in 0..60 * 120 {
            g.step(&Input::default());
        }
        assert!(g.ext.mind.site.is_none() && g.ext.mind.mine.is_none() && g.ext.mind.plans.is_empty());
    }
}
