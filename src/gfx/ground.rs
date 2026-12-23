//! Lays the ground: which picture each tile of rock or earth shows and what it borders on. The shader
//! (sprite.wgsl) bends the outline and the borders between materials, so none of them show the grid.
//! What is laid is kept from one picture to the next, and only what has changed is laid anew.
use super::atlas::{Atlas, Spr};
use super::camera::PX;
use super::renderer::{Batch, Look, Quad};
use super::scene::OPEN_AIR;
use super::{stones, terrain};
use crate::sim::db::{TileId, tile, tile_def};
use crate::sim::rng::hash2;
use crate::sim::world::World;

/// The neighbours of a tile in the order of the shader's bits: the sides, then the corners.
const AROUND: [(i32, i32); 8] = [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)];
/// Where the bits begin: which neighbours are ground, which are of something else, and from which
/// side this quad reaches over.
const OTHER: u32 = 8;
const OVER: u32 = 16;
const NATURAL: u32 = 1 << 20;
const WALL: u32 = 1 << 21;
/// Loose earth, which has no joints. Set for all that is built as well, so no tile of ground is all zero.
const LOOSE: u32 = 1 << 22;
/// An open spot whose corners are rounded with the rock beside it.
const FILL: u32 = 1 << 23;

/// A material, and where in its picture a stretch of it begins.
#[derive(Clone, Copy, PartialEq)]
struct Skin {
    what: TileId,
    from: (i32, i32),
    natural: bool,
}

#[derive(Clone, Copy)]
struct Cell {
    skin: Option<Skin>,
    /// Closed for the outline: ground, or something it runs on behind.
    full: bool,
    /// Nothing at all in the way.
    open: bool,
}

/// The sprites of one layer in the order of their tiles, and where those of each tile end.
#[derive(Default)]
pub struct Laid {
    pub out: Batch,
    ends: Vec<usize>,
}
impl Laid {
    fn of(&self, i: usize) -> &[Quad] {
        &self.out.0[if i == 0 { 0 } else { self.ends[i - 1] }..self.ends[i]]
    }
}

/// The ground in view, laid once and then only where it changes or comes into view.
#[derive(Default)]
pub struct Ground {
    /// Which world it was laid for, and which window of it: the first tile, then how many across and down.
    of: (u64, [i32; 4]),
    /// Tile and wall at every spot, one further on every side than what is laid.
    seen: Vec<[TileId; 2]>,
    /// What stands behind, and the solid ground in front.
    pub walls: Laid,
    pub front: Laid,
}

/// Slow sway along a line of tiles, 0 to 5.
fn sway(v: i32, seed: i32) -> i32 {
    let at = |i: i32| (hash2(i, seed) & 0xff) as i32;
    let (i, t) = (v.div_euclid(7), v.rem_euclid(7));
    (at(i) * (7 - t) + at(i + 1) * t) * 5 / (7 * 255)
}

/// Ground lies in uneven stretches some ten tiles wide, each with its own part of the picture, so
/// nothing repeats as far as one can see. Where two meet, the rock has a joint.
fn stretch(x: i32, y: i32) -> (i32, i32) {
    let row = (y + sway(x, 71)).div_euclid(8);
    let h = hash2((x + sway(y, 72) + row * 6).div_euclid(11), row);
    ((h & 7) as i32, (h >> 3 & 7) as i32)
}

fn skin(t: TileId, x: i32, y: i32, wall: bool) -> Skin {
    // Grass grows on plain dirt.
    let what = if t == tile::GRASS { tile::DIRT } else { t };
    let natural = stones::natural(what);
    let from = match (natural, wall) {
        (true, false) => stretch(x, y),
        (true, true) => stretch(x + 5000, y + 5000),
        (false, false) => (0, 0),
        (false, true) => (2, 1),
    };
    Skin { what, from, natural }
}

/// The solid ground in front. Ores sit in the stone of their country.
fn front(w: &World, x: i32, y: i32, t: TileId) -> Cell {
    let d = tile_def(t);
    let full = d.solid && t != tile::DOOR;
    let host = if d.ore { w.biome_def_at(x, y).stone_id } else { t };
    Cell { skin: full.then(|| skin(host, x, y, false)), full, open: !d.solid }
}
/// The wall behind, 0 for none.
fn behind(x: i32, y: i32, t: TileId, wall: TileId) -> Cell {
    let full = wall != 0 || tile_def(t).solid;
    Cell { skin: (wall != 0).then(|| skin(wall, x, y, true)), full, open: !full }
}

fn draw(at: &Atlas, x: i32, y: i32, wall: bool, s: Skin, bits: u32, out: &mut Batch) {
    let sheet: Spr = at.sheets[s.what as usize];
    let n = i32::from(sheet.w) / 16;
    let (u, v) = ((x + s.from.0).rem_euclid(n) * 16, (y + s.from.1).rem_euclid(n) * 16);
    // The shader wants to know the colour of the whole, not only of the pixel.
    let [r, g, b, _] = at.means[s.what as usize];
    let color = [r, g, b, OPEN_AIR.color[3]];
    let kind = if s.natural { NATURAL } else { LOOSE } | if stones::loose(s.what) { LOOSE } else { 0 };
    let look = Look { color, ground: bits | kind | if wall { WALL } else { 0 }, ..Default::default() };
    out.rect(sheet.sub(u as u16, v as u16, 16, 16), x as f32 * PX, y as f32 * PX, PX, PX, look);
}
/// Draws one tile, then whatever reaches over into it from beside.
fn lay(at: &Atlas, x: i32, y: i32, wall: bool, cell: impl Fn(i32, i32) -> Cell, out: &mut Batch) {
    let spot = cell(0, 0);
    let around = AROUND.map(|(dx, dy)| cell(dx, dy));
    let rock = |i: usize| around[i].skin.filter(|s| s.natural);
    // The two sides that corner `i` of the four lies between.
    let sides = |i: usize| (i & 1, 2 + (i >> 1));
    let Some(own) = spot.skin else {
        // Rock on two sides of an open corner and behind it runs on round it.
        let filled = |i: usize| {
            let (h, v) = sides(i);
            rock(h).and(rock(v)).filter(|_| spot.open && around[4 + i].full)
        };
        if let Some(s) = [2, 3, 0, 1].into_iter().find_map(filled) {
            let corners = (0..4).map(|i| u32::from(filled(i).is_some()) << (4 + i)).sum::<u32>();
            draw(at, x, y, wall, s, corners | FILL, out);
        }
        return;
    };
    // A corner beside an open side tells whether the rock runs on round it there.
    let corner = |i: usize| {
        let (h, v) = sides(i);
        if around[h].full && around[v].full { around[4 + i].full } else { rock(4 + i).is_some() }
    };
    let full =
        (0..8).map(|i| u32::from(if i < 4 { around[i].full } else { corner(i - 4) }) << i).sum::<u32>();
    let beside = around.map(|c| c.skin.filter(|s| own.natural && s.natural && *s != own));
    let other = beside.iter().enumerate().map(|(i, s)| u32::from(s.is_some()) << (i as u32 + OTHER));
    draw(at, x, y, wall, own, full | other.sum::<u32>(), out);
    for (i, s) in beside.into_iter().enumerate() {
        if let Some(s) = s {
            draw(at, x, y, wall, s, full | (i as u32 + 1) << OVER, out);
        }
    }
}

impl Ground {
    /// Brings it up to date for a window of the world. `what` tells which tile shows at a spot, and `wall` which wall,
    /// 0 for none.
    pub fn tend(
        &mut self,
        w: &World,
        at: &Atlas,
        area: [i32; 4],
        what: impl Fn(i32, i32) -> TileId,
        wall: impl Fn(i32, i32) -> TileId,
    ) {
        let [x0, y0, nx, ny] = area;
        let spots = (y0 - 1..=y0 + ny).flat_map(|y| (x0 - 1..=x0 + nx).map(move |x| (x, y)));
        let seen: Vec<_> = spots.map(|(x, y)| [what(x, y), wall(x, y)]).collect();
        if self.of == (w.seed, area) && self.seen == seen {
            return;
        }
        let old = std::mem::replace(self, Ground { of: (w.seed, area), seen, ..Default::default() });
        for y in y0..y0 + ny {
            for x in x0..x0 + nx {
                if let Some(i) = old.holds(self, x, y) {
                    self.walls.out.0.extend_from_slice(old.walls.of(i));
                    self.front.out.0.extend_from_slice(old.front.of(i));
                } else {
                    self.lay(w, at, x, y);
                }
                self.walls.ends.push(self.walls.out.0.len());
                self.front.ends.push(self.front.out.0.len());
            }
        }
    }
    /// The three spots in a row around one in the window.
    fn row(&self, x: i32, y: i32) -> &[[TileId; 2]] {
        let [x0, y0, nx, _] = self.of.1;
        let i = ((y - y0 + 1) * (nx + 2) + x - x0) as usize;
        &self.seen[i..i + 3]
    }
    /// Which of its tiles is this one, if nothing there or beside it is different now.
    fn holds(&self, now: &Ground, x: i32, y: i32) -> Option<usize> {
        let [x0, y0, nx, ny] = self.of.1;
        let had = self.of.0 == now.of.0 && (x0..x0 + nx).contains(&x) && (y0..y0 + ny).contains(&y);
        (had && (y - 1..=y + 1).all(|y| self.row(x, y) == now.row(x, y)))
            .then(|| ((y - y0) * nx + x - x0) as usize)
    }
    fn lay(&mut self, w: &World, at: &Atlas, x: i32, y: i32) {
        let near: [[[TileId; 2]; 3]; 3] =
            std::array::from_fn(|j| std::array::from_fn(|i| self.row(x, y + j as i32 - 1)[i]));
        let spot = |dx: i32, dy: i32| near[(dy + 1) as usize][(dx + 1) as usize];
        // Behind solid ground a wall shows only where it goes on beside it. Under the open sky its dark edge would look
        // out over the worn edge of the ground.
        let shut = |s: &[TileId; 2]| tile_def(s[0]).opaque;
        if !shut(&spot(0, 0)) || near.iter().flatten().any(|s| s[1] != 0 && !shut(s)) {
            let cell = |dx, dy| behind(x + dx, y + dy, spot(dx, dy)[0], spot(dx, dy)[1]);
            lay(at, x, y, true, cell, &mut self.walls.out);
        }
        let out = &mut self.front.out;
        lay(at, x, y, false, |dx, dy| front(w, x + dx, y + dy, spot(dx, dy)[0]), out);
        let t = spot(0, 0)[0];
        let (px, py) = (x as f32 * PX, y as f32 * PX);
        if tile_def(t).ore {
            let v = (hash2(x, y) % 4) as usize;
            let flip = hash2(y, x) & 1 == 1;
            out.rect(at.ores[t as usize][v], px, py, PX, PX, Look { flip, ..OPEN_AIR });
        }
        if t == tile::GRASS && !tile_def(spot(0, -1)[0]).solid {
            let deep = y > w.surface_at(x) + 14;
            let set = if deep { terrain::LANDS } else { w.climate_at(x) };
            let s = at.fringe[usize::from(set)][(hash2(x, 3) % 4) as usize];
            out.rect(s, px, py - 5.0, 16.0, 12.0, OPEN_AIR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_laid_before_is_what_would_be_laid_now() {
        let at = Atlas::build();
        let mut w = crate::sim::game::Game::new(3).world;
        let (x, y) = (w.hearth.0 + 20, w.surface_at(w.hearth.0 + 20));
        let mut kept = Ground::default();
        // Digs, sets a wall and walks on, and looks after each step.
        for (k, dig) in
            [(0, None), (0, Some((x, y))), (3, Some((x + 1, y + 1))), (-2, None), (-2, Some((x, y + 5)))]
        {
            if let Some((x, y)) = dig {
                w.put(x, y, tile::AIR);
                w.put_wall(x + 2, y, tile::STONE);
            }
            let area = [x - 12 + k, y - 6 + k, 24, 16];
            let mut anew = Ground::default();
            for g in [&mut kept, &mut anew] {
                g.tend(&w, &at, area, |x, y| w.get(x, y), |x, y| w.wall(x, y));
            }
            assert!(anew.walls.out.0.len() > 50 && anew.front.out.0.len() > 50, "there is ground in view");
            let bytes = |l: &Laid| bytemuck::cast_slice::<Quad, u8>(&l.out.0).to_vec();
            assert!(bytes(&kept.walls) == bytes(&anew.walls), "walls after {dig:?}, moved by {k}");
            assert!(bytes(&kept.front) == bytes(&anew.front), "ground after {dig:?}, moved by {k}");
        }
    }

    #[test]
    fn stretches_are_wide_and_differ() {
        // Along a line the ground changes now and then, not at every tile, and all parts get used.
        let line: Vec<_> = (0..2000).map(|x| stretch(x, 300)).collect();
        let turns = line.windows(2).filter(|p| p[0] != p[1]).count();
        assert!((100..300).contains(&turns), "{turns} joints in 2000 tiles");
        let parts: std::collections::BTreeSet<_> = line.iter().collect();
        assert!(parts.len() > 48, "{} of 64 parts", parts.len());
    }
}
