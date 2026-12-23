//! The trees around the camera. Each has a picture of its own, painted on a thread before it comes into view. The
//! pictures lie on rows of their own below the atlas and make room when they are far away.
use super::kinds::{self, Crown, Year};
use super::paint;
use super::sheet::Picture;
use crate::gfx::atlas::Spr;
use crate::gfx::year::Dress;
use crate::sim::db::tile;
use crate::sim::rng::Rng;
use crate::sim::season::LANDS;
use crate::sim::trees::Falling;
use crate::sim::world::World;
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Rows of the sheet that hold trees.
pub const ROWS: usize = 768;
/// How many tiles beyond the picture trees are painted ahead.
const AHEAD: i32 = 26;
/// The land where trees have the leaf tiles of firs.
const COLD: u8 = 1;
/// Orders the painter has in hand at most, so that the nearest tree never waits long.
const HANDS: usize = 3;

/// All that the picture of a tree depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tree {
    pub kind: usize,
    pub seed: u32,
    /// Tiles of its trunk. Of a stump: those the tree had.
    pub h: i32,
    pub crown: Crown,
    /// Its leaf tiles are those of a land where firs grow.
    pub cold: bool,
    pub stump: bool,
    /// A stump that no axe has made: it broke off.
    pub snag: bool,
    /// Which sides have level ground for its roots: bit 0 west, bit 1 east.
    pub sides: u8,
    pub year: Year,
}

/// A picture on the sheet, and where its foot stands in it.
#[derive(Clone, Copy, Debug)]
pub struct Plot {
    pub tree: Tree,
    pub spr: Spr,
    pub foot: (i32, i32),
}
/// Column and lowest tile of a tree.
pub type Spot = (i32, i32);
/// Tiles from the first to the one after the last: left, top, right, bottom.
pub type Area = [i32; 4];

struct Painter {
    ask: Sender<(Spot, Tree)>,
    done: Receiver<(Spot, Tree, Picture)>,
    /// What it has in hand.
    hands: Vec<(Spot, Tree)>,
}
impl Painter {
    fn new() -> Self {
        let (ask, asked) = channel::<(Spot, Tree)>();
        let (tell, done) = channel();
        std::thread::spawn(move || {
            for (at, tree) in asked {
                if tell.send((at, tree, paint::paint(&tree))).is_err() {
                    break;
                }
            }
        });
        Painter { ask, done, hands: vec![] }
    }
}

#[derive(Default)]
pub struct Grove {
    /// The trees around the camera as the world has them.
    pub stand: BTreeMap<Spot, Tree>,
    plots: BTreeMap<Spot, Plot>,
    /// Trees on their way down keep the picture they stood in, and the moment they left their place.
    down: Vec<(Spot, Plot, u32)>,
    room: Room,
    painter: Option<Painter>,
    /// Pictures that the GPU does not have yet.
    pub fresh: Vec<(Spr, Picture)>,
    /// First row of the sheet that is ours.
    top: usize,
    /// What the year has done to the woods of every land.
    pub season: [Dress; LANDS],
    /// Wait until every tree in the picture is painted.
    pub patient: bool,
    tick: u32,
    was: Area,
}

impl Grove {
    /// Looks after the trees around what the camera sees.
    pub fn tend(&mut self, w: &World, falls: &[Falling], view: Area, top: usize) {
        self.top = top;
        let area = [view[0] - AHEAD, view[1] - 6, view[2] + AHEAD, view[3] + 16];
        // A jump to another place: nobody sees the moment it takes to paint what stands there.
        let far = (view[0] - self.was[0]).abs().max((view[1] - self.was[1]).abs()) > AHEAD;
        self.was = view;
        if far || self.patient || self.tick.is_multiple_of(5) {
            self.look(w, area);
        }
        self.tick += 1;
        self.stand.retain(|&(x, y), t| t.is_there(w, x, y));
        self.felled(falls);
        self.paint(w, falls, view, far || self.patient);
    }

    /// A tree that no longer stands keeps its picture until it has come down.
    fn felled(&mut self, falls: &[Falling]) {
        let falls = |at: &Spot| falls.iter().any(|t| t.at.x.floor() as i32 == at.0);
        let left: Vec<Spot> = self
            .plots
            .iter()
            .filter(|(at, p)| !p.tree.stump && falls(at) && self.stand.get(*at).is_none_or(|t| t.stump))
            .map(|(at, _)| *at)
            .collect();
        for at in left {
            self.down.extend(self.plots.remove(&at).map(|p| (at, p, self.tick)));
        }
        // On a guest's machine the tree may go before the word comes that it falls.
        for (at, p, since) in std::mem::take(&mut self.down) {
            if falls(&at) || self.tick - since < 60 {
                self.down.push((at, p, since));
            } else {
                self.room.free(p.spr, self.top);
            }
        }
    }

    fn look(&mut self, w: &World, area: Area) {
        self.stand.clear();
        for x in area[0]..area[2] {
            for y in area[1]..area[3] {
                let t = w.get(x, y);
                if t == tile::STUMP || t == tile::TRUNK && w.get(x, y + 1) != tile::TRUNK {
                    self.stand.insert((x, y), Tree::read(w, x, y, &self.season));
                }
            }
        }
    }

    /// Hands out what has to be painted, the nearest first, and takes what is ready.
    fn paint(&mut self, w: &World, falls: &[Falling], view: Area, wait: bool) {
        let painter = self.painter.get_or_insert_with(Painter::new);
        let mid = (i32::midpoint(view[0], view[2]), i32::midpoint(view[1], view[3]));
        let off = |at: &Spot| (at.0 - mid.0).abs() + (at.1 - mid.1).abs() / 2;
        let seen = |at: &Spot| at.0 > view[0] - 6 && at.0 < view[2] + 6;
        let mut want: Vec<(Spot, Tree)> = self.stand.iter().map(|(at, t)| (*at, *t)).collect();
        want.retain(|(at, t)| self.plots.get(at).is_none_or(|p| p.tree != *t));
        for t in falls {
            let at = (t.at.x.floor() as i32, t.at.y.floor() as i32);
            if !self.down.iter().any(|(d, ..)| d.0 == at.0) {
                want.push((at, Tree::fallen(w, t, at, &self.season)));
            }
        }
        want.retain(|job| !painter.hands.contains(job));
        want.sort_by_key(|(at, _)| off(at));
        let mut want = want.into_iter().peekable();
        loop {
            while painter.hands.len() < HANDS
                && let Some((at, tree)) = want.next()
            {
                // The nearest come first. Where there is no room for one, nobody paints it, nor any behind it.
                if !self.room.after(&self.plots, |p| off(p) > off(&at), self.top).has(tree.cells()) {
                    want = vec![].into_iter().peekable();
                    break;
                }
                painter.ask.send((at, tree)).expect("the painter waits for orders");
                painter.hands.push((at, tree));
            }
            let rush = wait && painter.hands.iter().chain(want.peek()).any(|(at, _)| seen(at));
            let got = if rush { painter.done.recv().ok() } else { painter.done.try_recv().ok() };
            let Some((at, tree, picture)) = got else { break };
            painter.hands.retain(|j| *j != (at, tree));
            let (w, h) = ((picture.w + 15) / 16, (picture.h + 15) / 16);
            if !self.room.after(&self.plots, |p| off(p) > off(&at), self.top).has((w, h)) {
                continue;
            }
            let (x, y) = loop {
                if let Some(spot) = self.room.take(w, h) {
                    break spot;
                }
                // What is farthest away makes room.
                let far = self.plots.keys().max_by_key(|p| off(p)).copied().expect("some are farther away");
                self.room.free(self.plots.remove(&far).expect("it was there").spr, self.top);
            };
            let spr = Spr {
                x: x as u16 * 16,
                y: (self.top + y * 16) as u16,
                w: picture.w as u16,
                h: picture.h as u16,
            };
            let plot = Plot { tree, spr, foot: picture.foot };
            if !tree.stump && self.stand.get(&at).is_none_or(|t| t.stump) {
                self.down.push((at, plot, self.tick));
            } else if let Some(old) = self.plots.insert(at, plot) {
                self.room.free(old.spr, self.top);
            }
            self.fresh.push((spr, picture));
        }
    }

    /// The picture of the tree at a spot, if it is ready.
    pub fn plot(&self, at: Spot) -> Option<&Plot> {
        self.plots.get(&at)
    }
    /// The tree that is coming down in a column: where it stood, and its picture.
    pub fn falling(&self, x: i32) -> Option<(Spot, Plot)> {
        self.down.iter().find(|(at, ..)| at.0 == x).map(|(at, p, _)| (*at, *p))
    }
}

impl Tree {
    /// The most cells of 16 art pixels its picture may take, across and down.
    fn cells(&self) -> (i32, i32) {
        if self.stump { (6, 4) } else { (12, self.h + 5) }
    }
    /// The tree or stump on a tile, as the world has it.
    pub fn read(w: &World, x: i32, y: i32, season: &[Dress; LANDS]) -> Self {
        let level = |dx: i32| w.solid(x + dx, y + 1) && !w.solid(x + dx, y);
        let sides = u8::from(level(-1)) | u8::from(level(1)) << 1;
        let seed = seed_at(w.seed, x);
        let land = w.climate_at(x);
        let (kind, year, cold) = (kinds::pick(w.seed, x, land), Year::new(land, season, seed), land == COLD);
        if w.get(x, y) == tile::STUMP {
            // One without a number is older than the first axe, or from a world where stumps did not know their tree.
            let h = i32::from(w.meta(x, y));
            let snag = h == 0 && kinds::TREES.lands[usize::from(land)].snags;
            let h = if h == 0 { 5 + (seed % 5) as i32 } else { h };
            return Tree { kind, seed, h, crown: Crown::default(), cold, stump: true, snag, sides, year };
        }
        let h = (0..40).take_while(|d| w.get(x, y - d) == tile::TRUNK).count() as i32;
        let whole = Crown::whole(cold, h);
        let mut crown = Crown::default();
        for up in h - 5..=h + 3 {
            for dx in -4..=4 {
                // Where a trunk goes through the crown there are leaves around it.
                let there = match w.get(x + dx, y - up) {
                    tile::LEAVES => whole.has(h, dx, up) || !taken(w, x, (x + dx, y - up), cold),
                    tile::TRUNK => whole.has(h, dx, up),
                    _ => false,
                };
                if there {
                    crown.add(h, dx, up);
                }
            }
        }
        Tree { kind, seed, h, crown, cold, stump: false, snag: false, sides, year }
    }
    /// A tree that was already falling when it came into view.
    fn fallen(w: &World, t: &Falling, (x, y): Spot, season: &[Dress; LANDS]) -> Self {
        let mut crown = Crown::default();
        t.leaves.iter().for_each(|(dx, up)| crown.add(t.h, *dx, *up));
        let (land, seed) = (t.climate, seed_at(w.seed, x));
        let sides = Tree::read(w, x, y, season).sides;
        let (kind, year) = (kinds::pick(w.seed, x, land), Year::new(land, season, seed));
        Tree { kind, seed, h: t.h, crown, cold: land == COLD, stump: false, snag: false, sides, year }
    }
    /// Whether it still stands as it did when it was read, as far as one glance tells.
    fn is_there(&self, w: &World, x: i32, y: i32) -> bool {
        if self.stump {
            return w.get(x, y) == tile::STUMP;
        }
        let trunk = |up: i32| w.get(x, y - up) == tile::TRUNK;
        trunk(0) && trunk(self.h - 1) && !trunk(self.h)
    }
}
/// Whether a leaf tile outside the crown of the tree in column `x` is better off with another tree: one that has it in
/// its own crown, or one that is nearer.
fn taken(w: &World, x: i32, (lx, ly): Spot, cold: bool) -> bool {
    (lx - 4..=lx + 4).filter(|c| *c != x).any(|c| {
        let Some(y) = (-3..=5).map(|dy| ly + dy).find(|y| w.get(c, *y) == tile::TRUNK) else { return false };
        let base = (0..40).map(|d| y + d).take_while(|y| w.get(c, *y) == tile::TRUNK).last().unwrap_or(y);
        let h = (0..40).take_while(|d| w.get(c, base - d) == tile::TRUNK).count() as i32;
        (c - lx).abs() < (x - lx).abs() || Crown::whole(cold, h).has(h, lx - c, base - ly)
    })
}
/// The dice of the tree in a column of a world.
pub fn seed_at(world: u64, x: i32) -> u32 {
    Rng::new(world ^ u64::from(x as u32).wrapping_mul(0x9E37_79B9_7F4A_7C15)).u32()
}

/// Which cells of 16 art pixels are taken, a row of 128 in one number.
#[derive(Clone, Copy)]
struct Room([u128; ROWS / 16]);
impl Default for Room {
    fn default() -> Self {
        Self([0; ROWS / 16])
    }
}
impl Room {
    /// What it would be without some of the pictures.
    fn after(mut self, plots: &BTreeMap<Spot, Plot>, gone: impl Fn(&Spot) -> bool, top: usize) -> Self {
        plots.iter().filter(|(at, _)| gone(at)).for_each(|(_, p)| self.free(p.spr, top));
        self
    }
    fn has(&self, (w, h): (i32, i32)) -> bool {
        self.spot(w, h).is_some()
    }
    /// The first place where `w` by `h` cells are free.
    fn spot(&self, w: i32, h: i32) -> Option<(usize, usize)> {
        let h = h as usize;
        (0..=self.0.len().checked_sub(h)?).find_map(|y| {
            let mut free = !self.0[y..y + h].iter().fold(0, |a, r| a | r);
            for _ in 1..w {
                free &= free >> 1;
            }
            (free != 0).then(|| (free.trailing_zeros() as usize, y))
        })
    }
    fn take(&mut self, w: i32, h: i32) -> Option<(usize, usize)> {
        let (x, y) = self.spot(w, h)?;
        self.0[y..y + h as usize].iter_mut().for_each(|r| *r |= mask(w) << x);
        Some((x, y))
    }
    fn free(&mut self, s: Spr, top: usize) {
        let (x, y) = (s.x / 16, (usize::from(s.y) - top) / 16);
        let (w, h) = ((i32::from(s.w) + 15) / 16, usize::from(s.h).div_ceil(16));
        self.0[y..y + h].iter_mut().for_each(|r| *r &= !(mask(w) << x));
    }
}
fn mask(w: i32) -> u128 {
    (1 << w) - 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::Game;
    use crate::sim::worldgen::grow_tree;

    #[test]
    fn every_leaf_of_a_world_belongs_to_a_tree() {
        for seed in [3, 4, 7] {
            let g = Game::new(seed);
            let (w, (hx, hy)) = (&g.world, g.world.hearth);
            let mut held = std::collections::HashSet::new();
            let mut trees = 0;
            for x in hx - 90..hx + 90 {
                for y in hy - 60..hy + 40 {
                    if w.get(x, y) == tile::TRUNK && w.get(x, y + 1) != tile::TRUNK {
                        let t = Tree::read(w, x, y, &Default::default());
                        held.extend(t.crown.tiles(t.h).map(|(dx, up)| (x + dx, y - up)));
                        trees += 1;
                    }
                }
            }
            assert!(trees > 8, "seed {seed}: {trees} trees");
            for x in hx - 80..hx + 80 {
                for y in hy - 55..hy + 35 {
                    let lost = w.get(x, y) == tile::LEAVES && !held.contains(&(x, y));
                    assert!(!lost, "seed {seed}: leaves at {x} {y} belong to nobody");
                }
            }
        }
    }

    #[test]
    fn a_felled_tree_falls_with_its_own_picture_and_makes_room_again() {
        let mut g = Game::new(5);
        g.kin.clear();
        let (hx, hy) = g.world.hearth;
        for x in hx - 14..=hx + 14 {
            for y in hy - 16..=hy {
                g.world.put(x, y, tile::AIR);
            }
        }
        let x = hx + 5;
        grow_tree(&mut g.world, x, hy, 8);
        let mut grove = Grove { patient: true, ..Default::default() };
        let view = [hx - 20, hy - 14, hx + 20, hy + 8];
        grove.tend(&g.world, &g.ext.trees, view, 1024);
        let was = *grove.plot((x, hy)).expect("it is painted");
        assert!(was.spr.y >= 1024 && !was.tree.stump && grove.falling(x).is_none());
        g.fell(x, hy, x as f32 - 2.0, true);
        assert_eq!(g.world.get(x, hy), tile::STUMP);
        grove.tend(&g.world, &g.ext.trees, view, 1024);
        let (at, down) = grove.falling(x).expect("it falls");
        assert!(at == (x, hy) && down.spr == was.spr && down.tree == was.tree);
        let stump = grove.plot((x, hy)).unwrap_or_else(|| panic!("no stump: {:?}", grove.stand));
        assert!(stump.tree.stump && stump.tree.h == 8 && stump.tree.kind == was.tree.kind);
        g.ext.trees.clear();
        let full = grove.room.0.iter().map(|r| r.count_ones()).sum::<u32>();
        (0..70).for_each(|_| grove.tend(&g.world, &g.ext.trees, view, 1024));
        let left = grove.room.0.iter().map(|r| r.count_ones()).sum::<u32>();
        assert!(grove.falling(x).is_none() && left < full, "{full} cells to {left}");
    }

    #[test]
    fn a_wood_too_dense_for_the_sheet_keeps_its_near_trees_and_then_rests() {
        let mut g = Game::new(5);
        let (hx, hy) = g.world.hearth;
        for x in hx - 70..=hx + 70 {
            for y in hy - 24..=hy {
                g.world.put(x, y, tile::AIR);
            }
            g.world.put(x, hy + 1, tile::DIRT);
        }
        for x in (hx - 66..=hx + 66).step_by(2) {
            grow_tree(&mut g.world, x, hy, 12);
        }
        let mut grove = Grove { patient: true, ..Default::default() };
        let view = [hx - 40, hy - 14, hx + 40, hy + 8];
        for _ in 0..200 {
            grove.tend(&g.world, &g.ext.trees, view, 1024);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let near = grove.stand.keys().filter(|at| (at.0 - hx).abs() < 20);
        assert!(near.clone().count() > 15 && near.into_iter().all(|at| grove.plot(*at).is_some()));
        assert!(grove.plots.len() < grove.stand.len(), "there is room for all of them");
        assert!(grove.painter.as_ref().is_some_and(|p| p.hands.is_empty()), "the painter has no rest");
    }

    #[test]
    fn pictures_never_lie_on_one_another() {
        let (mut room, mut r) = (Room::default(), Rng::new(1));
        let mut all: Vec<Spr> = vec![];
        for _ in 0..4000 {
            if r.chance(0.4) && !all.is_empty() {
                let gone = all.swap_remove(r.int(0, all.len() as i32) as usize);
                room.free(gone, 1024);
                continue;
            }
            let (w, h) = (r.int(20, 170), r.int(16, 250));
            if let Some((x, y)) = room.take((w + 15) / 16, (h + 15) / 16) {
                let s = Spr { x: x as u16 * 16, y: 1024 + y as u16 * 16, w: w as u16, h: h as u16 };
                let apart =
                    |o: &Spr| s.x + s.w <= o.x || o.x + o.w <= s.x || s.y + s.h <= o.y || o.y + o.h <= s.y;
                assert!(all.iter().all(apart) && s.x + s.w <= 2048 && usize::from(s.y + s.h) <= 1024 + ROWS);
                all.push(s);
            }
        }
        for s in all {
            room.free(s, 1024);
        }
        assert!(room.0.iter().all(|r| *r == 0));
    }
}
