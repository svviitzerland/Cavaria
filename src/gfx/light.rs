//! Coloured flood-fill light over the visible tiles.
use super::renderer::LightMap;
use crate::sim::db::{tile, tile_def};
use crate::sim::world::World;
use std::ops::Range;

/// Extra tiles around the view so off-screen lamps still reach in.
pub const MARGIN: i32 = 20;
/// What lies behind a cell without a tile, in the third lane of `map.tiles`: the sky, not known yet, or earth in a hole
/// close under the ground that is closed all round.
const SKY: u8 = 255;
const MOUTH: u8 = 1;
const EARTH: u8 = 2;
/// How far around a cell `Light::rooms` looks.
const AROUND: i32 = 6;

#[derive(Default)]
pub struct Light {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// Colour per cell; the fourth lane is spare so a cell fills one SIMD register.
    cells: Vec<[f32; 4]>,
    /// Transmission per tile for straight and diagonal steps.
    pass: Vec<[f32; 2]>,
    /// 1 where a tile blocks light, kept between frames to save allocating.
    solid: Vec<f32>,
    /// Clear cells along the row around each cell, kept like `solid`.
    near: Vec<f32>,
    /// Ground height of each column in view.
    surface: Vec<i32>,
    /// What the GPU gets: light and tile facts per cell.
    pub map: LightMap,
}

#[derive(Clone, Copy)]
pub struct Lamp {
    pub x: f32,
    pub y: f32,
    pub color: [f32; 3],
}

/// f32 to IEEE half, enough for finite positive values.
fn half(v: f32) -> u16 {
    let b = v.clamp(0.0, 60000.0).to_bits();
    let e = (b >> 23) as i32 - 112;
    if e <= 0 { 0 } else { ((e as u32) << 10 | (b >> 13) & 0x3ff) as u16 }
}

impl Light {
    /// `sky` is the colour of open daylight. `t` animates flames. Fills `map`.
    pub fn compute(&mut self, w: &World, view: (i32, i32, i32, i32), sky: [f32; 3], lamps: &[Lamp], t: f32) {
        (self.x, self.y) = (view.0 - MARGIN, view.1 - MARGIN);
        (self.w, self.h) = (view.2 + MARGIN * 2, view.3 + MARGIN * 2);
        let n = (self.w * self.h) as usize;
        self.cells.clear();
        self.cells.resize(n, [0.0; 4]);
        self.pass.clear();
        self.pass.resize(n, [0.0; 2]);
        self.map.tiles.clear();
        self.map.tiles.resize(n, [0; 4]);
        self.solid.clear();
        self.solid.resize(n, 0.0);
        // Only three kinds of tile let light through, so their diagonal costs are worked out once.
        let pass = |p: f32| [p, p.powf(1.414)];
        let (rock, water, air) = (pass(0.60), pass(0.83), pass(0.895));
        self.surface.clear();
        self.surface.extend((0..self.w).map(|i| w.surface_at(self.x + i)));
        for j in 0..self.h {
            // Some strata swallow light: every lamp there reaches less far.
            let far = w.feel(self.y + j).light;
            let air = if far == 1.0 { air } else { pass(0.895f32.powf(1.0 / far)) };
            for i in 0..self.w {
                let (x, y) = (self.x + i, self.y + j);
                let k = (j * self.w + i) as usize;
                let f = w.get(x, y);
                let d = tile_def(f);
                let (liq, lava) = w.liquid(x, y);
                self.pass[k] = if d.opaque {
                    rock
                } else if liq > 40 {
                    water
                } else {
                    air
                };
                self.solid[k] = f32::from(u8::from(d.opaque));
                let surface = self.surface[i as usize];
                let open = y <= surface + 3 && w.wall(x, y) == 0;
                let behind = if !open {
                    0
                } else if y <= surface {
                    SKY
                } else {
                    MOUTH
                };
                self.map.tiles[k] = [(f32::from(liq) * 2.55) as u8, u8::from(lava) * 255, behind, 0];
                let mut c = [0.0f32; 3];
                if behind == SKY && !d.opaque {
                    c = sky;
                }
                if d.light != [0.0; 3] {
                    let flame = matches!(f, tile::TORCH | tile::HEARTH | tile::FORGE | tile::KITCHEN);
                    let ph = (x * 37 + y * 91) as f32;
                    let m = if flame {
                        1.0 + 0.07 * (t * 9.0 + ph).sin() + 0.05 * (t * 23.0 + ph * 1.7).sin()
                    } else {
                        1.0
                    };
                    let m = match f {
                        tile::ECHOSTONE if w.meta(x, y) != 0 => 0.15,
                        tile::CALLSTONE if w.meta(x, y) != 0 => 7.0,
                        _ => m,
                    };
                    for q in 0..3 {
                        c[q] = c[q].max(d.light[q] * m);
                    }
                }
                if lava && liq > 10 {
                    let m = 1.0 + 0.1 * (t * 1.3 + x as f32 * 0.4).sin();
                    for (q, v) in [1.15, 0.42, 0.09].into_iter().enumerate() {
                        c[q] = c[q].max(v * m);
                    }
                }
                self.cells[k] = [c[0], c[1], c[2], 0.0];
            }
        }
        self.mouths();
        self.daylight(sky);
        self.rooms();
        for l in lamps {
            // Split between the four nearest cells so moving lights glide.
            let (fx, fy) = (l.x - 0.5 - self.x as f32, l.y - 0.5 - self.y as f32);
            let (ix, iy) = (fx.floor(), fy.floor());
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (cx, cy) = (ix as i32 + dx, iy as i32 + dy);
                if cx < 0 || cy < 0 || cx >= self.w || cy >= self.h {
                    continue;
                }
                let d = (fx - cx as f32).hypot(fy - cy as f32);
                let m = 0.895f32.powf(d);
                let c = &mut self.cells[(cy * self.w + cx) as usize];
                for q in 0..3 {
                    c[q] = c[q].max(l.color[q] * m);
                }
            }
        }
        self.spread();
        self.map.light.clear();
        self.map.light.extend(self.cells.iter().zip(&self.solid).map(|(c, s)| {
            // Squaring gives a natural falloff from the exponential flood.
            let f = |v: f32| half(v * v.min(1.0) * 1.15);
            [f(c[0]), f(c[1]), f(c[2]), half(*s)]
        }));
        (self.map.w, self.map.h) = (self.w as u32, self.h as u32);
    }

    /// Settles what lies behind the first few tiles below the level of the ground: the sky where a pit or the
    /// mouth of a cave opens to it, but earth in a hole that is closed all round.
    fn mouths(&mut self) {
        let w = self.w as usize;
        let (solid, tiles) = (&self.solid, &mut self.map.tiles);
        let airy = |tiles: &[[u8; 4]], k: usize| tiles[k][2] == SKY && solid[k] == 0.0;
        for k in w..tiles.len() {
            // From above and from the left, then from the right once the row is done.
            if tiles[k][2] == MOUTH && solid[k] == 0.0 && (airy(tiles, k - w) || airy(tiles, k - 1)) {
                tiles[k][2] = SKY;
            }
            if k % w == w - 1 {
                for k in (k - w + 1..k).rev() {
                    if tiles[k][2] == MOUTH && solid[k] == 0.0 && airy(tiles, k + 1) {
                        tiles[k][2] = SKY;
                    }
                }
            }
        }
        // The worn corners of a tile show what lies behind the air beside it.
        for k in w..tiles.len() - w {
            if tiles[k][2] == MOUTH {
                let beside = [k - w, k - 1, k + 1, k + w].iter().any(|&n| airy(tiles, n));
                tiles[k][2] = match solid[k] > 0.0 {
                    true if beside => SKY,
                    true => 0,
                    false => EARTH,
                };
            }
        }
    }

    /// Day falls into what is open to the sky as far as the first tile below the level of the ground. A closed hole
    /// stays dark.
    fn daylight(&mut self, sky: [f32; 3]) {
        for (i, surface) in self.surface.iter().enumerate() {
            let j = surface + 1 - self.y;
            if !(0..self.h).contains(&j) {
                continue;
            }
            let k = j as usize * self.w as usize + i;
            if self.map.tiles[k][2] == SKY && self.solid[k] == 0.0 {
                self.cells[k].iter_mut().zip(sky).for_each(|(c, s)| *c = c.max(s));
            }
        }
    }
    /// Is this a hole close under the ground that is closed all round?
    pub fn earth(&self, x: i32, y: i32) -> bool {
        let (i, j) = (x - self.x, y - self.y);
        (0..self.w).contains(&i)
            && (0..self.h).contains(&j)
            && self.map.tiles[(j * self.w + i) as usize][2] == EARTH
    }

    /// How open the ground around each cell is, into the last lane of `map.tiles`: the share of
    /// clear cells in a square of `AROUND` each way. A far view opens behind the roomy ones.
    fn rooms(&mut self) {
        let (w, h) = (self.w as usize, self.h as usize);
        let side = (2 * AROUND + 1) as f32;
        // Sums along each row, then down each column, both kept up as the square slides.
        let slide = |n: usize, at: &dyn Fn(usize) -> f32, put: &mut dyn FnMut(usize, f32)| {
            let get = |i: i32| at(i.clamp(0, n as i32 - 1) as usize);
            let mut sum: f32 = (-AROUND..=AROUND).map(get).sum();
            for i in 0..n as i32 {
                put(i as usize, sum);
                sum += get(i + AROUND + 1) - get(i - AROUND);
            }
        };
        self.near.clear();
        self.near.resize(w * h, 0.0);
        for j in 0..h {
            let (solid, near) = (&self.solid[j * w..(j + 1) * w], &mut self.near[j * w..(j + 1) * w]);
            slide(w, &|i| 1.0 - solid[i], &mut |i, v| near[i] = v);
        }
        for i in 0..w {
            let (near, tiles) = (&self.near, &mut self.map.tiles);
            slide(h, &|j| near[j * w + i], &mut |j, v| {
                tiles[j * w + i][3] = (v / (side * side) * 255.0) as u8;
            });
        }
    }

    /// Four alternating sweeps carry light around corners. Each sweep visits cells in the same
    /// order as a plain double loop would, working on whole rows so the indexing is cheap.
    fn spread(&mut self) {
        let (w, h) = (self.w as usize, self.h as usize);
        if w < 3 || h < 3 {
            return;
        }
        let pull = |c: &mut [f32; 4], v: [f32; 4], p: f32| {
            for q in 0..4 {
                c[q] = c[q].max(v[q] * p);
            }
        };
        // Into the open nothing slips between two solid tiles that touch at a corner. The neighbour in the row comes last,
        // because the next tile waits for it.
        for _ in 0..3 {
            // Down and right: from the left neighbour and the three above.
            for j in 1..h - 1 {
                let (done, rest) = self.cells.split_at_mut(j * w);
                let (up, row) = (&done[(j - 1) * w..], &mut rest[..w]);
                let (pu, pr) = (&self.pass[(j - 1) * w..j * w], &self.pass[j * w..(j + 1) * w]);
                let (su, sr) = (&self.solid[(j - 1) * w..j * w], &self.solid[j * w..(j + 1) * w]);
                for i in 1..w - 1 {
                    let shut = su[i] * (1.0 - sr[i]);
                    let mut c = row[i];
                    pull(&mut c, up[i], pu[i][0]);
                    pull(&mut c, up[i - 1], pu[i - 1][1] * (1.0 - shut * sr[i - 1]));
                    pull(&mut c, up[i + 1], pu[i + 1][1] * (1.0 - shut * sr[i + 1]));
                    pull(&mut c, row[i - 1], pr[i - 1][0]);
                    row[i] = c;
                }
            }
            // Up and left: from the right neighbour and the three below.
            for j in (1..h - 1).rev() {
                let (rest, done) = self.cells.split_at_mut((j + 1) * w);
                let (row, down) = (&mut rest[j * w..], &done[..w]);
                let (pr, pd) = (&self.pass[j * w..(j + 1) * w], &self.pass[(j + 1) * w..(j + 2) * w]);
                let (sr, sd) = (&self.solid[j * w..(j + 1) * w], &self.solid[(j + 1) * w..(j + 2) * w]);
                for i in (1..w - 1).rev() {
                    let shut = sd[i] * (1.0 - sr[i]);
                    let mut c = row[i];
                    pull(&mut c, down[i], pd[i][0]);
                    pull(&mut c, down[i + 1], pd[i + 1][1] * (1.0 - shut * sr[i + 1]));
                    pull(&mut c, down[i - 1], pd[i - 1][1] * (1.0 - shut * sr[i - 1]));
                    pull(&mut c, row[i + 1], pr[i + 1][0]);
                    row[i] = c;
                }
            }
        }
    }

    /// Between which rows of tiles the open sky, and a far view below the ground, can be seen in the picture, if they
    /// can be seen at all.
    pub fn behind(&self) -> [Option<Range<i32>>; 2] {
        let m = MARGIN as usize - 1;
        let (w, h) = (self.w as usize, self.h as usize);
        let mut seen = [None::<Range<i32>>, None];
        for (j, row) in self.map.tiles.chunks(w.max(1)).enumerate().take(h.saturating_sub(m)).skip(m) {
            let row = &row[m.min(w)..w.saturating_sub(m).max(m.min(w))];
            // A far view needs room around it, as `behind` in rock.wgsl has it.
            let here = [row.iter().any(|t| t[2] == SKY), row.iter().any(|t| t[2] != SKY && t[3] > 125)];
            let y = self.y + j as i32;
            for (rows, _) in seen.iter_mut().zip(here).filter(|(_, here)| *here) {
                rows.get_or_insert(y..y).end = y + 1;
            }
        }
        seen
    }

    /// Brightness of a tile after the last compute, used to mark the map as seen.
    pub fn seen(&self, x: i32, y: i32) -> f32 {
        let (i, j) = (x - self.x, y - self.y);
        if i < 0 || j < 0 || i >= self.w || j >= self.h {
            return 0.0;
        }
        let c = self.cells[(j * self.w + i) as usize];
        c[0].max(c[1]).max(c[2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small map drawn by hand: `.` open sky, `m` air a little below the level of the ground, `#` ground
    /// just as deep, `x` ground deeper down.
    fn drawn(rows: &[&str]) -> Light {
        let (w, h) = (rows[0].len() as i32, rows.len() as i32);
        let cells = || rows.iter().flat_map(|r| r.chars());
        let mut l = Light { w, h, ..Default::default() };
        l.solid = cells().map(|c| if matches!(c, '#' | 'x') { 1.0 } else { 0.0 }).collect();
        l.map.tiles = cells()
            .map(|c| match c {
                '.' => [0, 0, SKY, 0],
                'm' | '#' => [0, 0, MOUTH, 0],
                _ => [0; 4],
            })
            .collect();
        l.mouths();
        l
    }
    fn behind(rows: &[&str]) -> Vec<String> {
        let l = drawn(rows);
        let sky = |t: &[u8; 4]| if t[2] == SKY { 'o' } else { '-' };
        l.map.tiles.chunks(l.w as usize).map(|r| r.iter().map(sky).collect()).collect()
    }

    #[test]
    fn a_pit_shows_the_sky_and_a_closed_hole_shows_earth() {
        // A pit with a hollow under its brim on both sides, and a hole nobody has opened.
        let seen = behind(&["............", "###m########", "#mmmmm###m##", "############", "xxxxxxxxxxxx"]);
        // The turf has the sky above it, and the walls of the pit beside them.
        assert_eq!(seen[1], "oooooooooooo");
        assert_eq!(seen[2], "ooooooo-----");
        assert_eq!(seen[3], "-ooooo------");
        assert_eq!(seen[4], "------------");
    }

    #[test]
    fn a_closed_hole_is_dark_and_has_earth_behind_it() {
        // The first row below the level of the ground, with a pit and a closed hole in it.
        let mut l = drawn(&["....##", "#m##m#", "######"]);
        assert_eq!([l.earth(1, 1), l.earth(4, 1), l.earth(0, 1), l.earth(9, 9)], [false, true, false, false]);
        l.cells = vec![[0.1; 4]; 18];
        l.surface = vec![0; 6];
        l.daylight([0.8, 0.9, 1.0]);
        let lit: Vec<bool> = l.cells[6..12].iter().map(|c| c[1] > 0.5).collect();
        assert_eq!(lit, [false, true, false, false, false, false]);
    }

    #[test]
    fn no_light_slips_through_where_two_tiles_touch_at_a_corner() {
        // Turf one tile thick that goes down a step, with a hole under it.
        let rows = ["......", "##....", "#m####", "#mmmm#", "######"];
        let mut l = drawn(&rows);
        l.pass = l.solid.iter().map(|s| if *s > 0.0 { [0.60, 0.485] } else { [0.895, 0.855] }).collect();
        l.cells = l
            .map
            .tiles
            .iter()
            .zip(&l.solid)
            .map(|(t, s)| [if t[2] == SKY { 0.9 - s } else { 0.0 }; 4])
            .collect();
        l.spread();
        let hole = l.cells[13][0];
        assert!((0.3..0.5).contains(&hole), "through one tile of turf, {hole} of 0.9");
        // The turf on both sides of the step is lit as ever.
        assert!(l.cells[7][0] > 0.7 && l.cells[14][0] > 0.7);
    }

    #[test]
    fn it_is_known_between_which_rows_something_far_can_be_seen() {
        let (w, h) = (MARGIN * 2 + 10, MARGIN * 2 + 12);
        let mut l = Light { y: 100, w, h, ..Default::default() };
        l.map.tiles = vec![[0; 4]; (w * h) as usize];
        assert_eq!(l.behind(), [None, None]);
        let mut put = |x: i32, y: i32, t: [u8; 4]| l.map.tiles[((MARGIN + y) * w + MARGIN + x) as usize] = t;
        // Sky on two rows, a roomy cavern, a narrow one, and sky outside of the picture.
        put(3, 2, [0, 0, SKY, 0]);
        put(8, 5, [0, 0, SKY, 255]);
        put(1, 9, [0, 0, 0, 200]);
        put(1, 11, [0, 0, 0, 90]);
        put(4, -5, [0, 0, SKY, 0]);
        let at = 100 + MARGIN;
        assert_eq!(l.behind(), [Some(at + 2..at + 6), Some(at + 9..at + 10)]);
    }
}
