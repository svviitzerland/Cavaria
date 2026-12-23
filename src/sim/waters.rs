//! Standing water on the surface: ponds, lakes, slow rivers, warm springs and, far out, a sea. Like
//! the land itself they follow from the seed alone, so every region draws its own part of the same
//! lake. v0.1.0 had none, and its worlds never get any.
use super::db::{TileId, tile};
use super::rng::hash2;
use super::world::{FULL, World};
use super::worldgen::{Gen, height, hills};

/// There is at most one water in each stretch this wide, counted from home.
const CELL: i32 = 260;
/// Ground left as it is at both ends of a stretch, so two waters never shape the same bank.
const MARGIN: i32 = 24;
/// The pond near home begins this far out.
const HOME: i32 = 62;
/// Solid rows under every bed, over whatever caves there are.
const FLOOR: i32 = 6;
/// Columns between two looks at the ground while a place is sought.
const STEP: i32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pond,
    Lake,
    /// It drifts, so it freezes late.
    River,
    Sea,
    /// Warm from below. It never freezes.
    Spring,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Water {
    pub kind: Kind,
    /// Middle column. Columns within `half` of it are wet.
    pub x: i32,
    pub half: i32,
    /// Row of the top tile of water. The banks stand one row higher.
    pub level: i32,
    /// Rows of water in the middle.
    pub deep: i32,
    /// Tiles over which the land comes down to the bank, west and east.
    slope: [i32; 2],
    salt: i32,
}
impl Water {
    /// Rows of water in a column; 0 on land.
    pub fn depth(&self, x: i32) -> i32 {
        let d = self.half + 1 - (x - self.x).abs();
        if d <= 0 {
            return 0;
        }
        let t = 1.0 - d as f32 / (self.half + 1) as f32;
        let steep = match self.kind {
            Kind::River | Kind::Spring => 4.0,
            Kind::Sea => 2.6,
            _ => 2.2,
        };
        let rough = (hash2(x.div_euclid(2), self.salt) % 3) as f32 * 0.35 - 0.35;
        (1.0 + (self.deep - 1) as f32 * (1.0 - t.powf(steep)) + rough).round().clamp(1.0, self.deep as f32)
            as i32
    }
    /// The ground at a column, given what it would be without the water.
    fn shape(&self, x: i32, raw: i32) -> i32 {
        let dx = x - self.x;
        let d = dx.abs() - self.half;
        if d <= 0 {
            return self.level;
        }
        let t = ((d - 2) as f32 / self.slope[usize::from(dx > 0)] as f32).clamp(0.0, 1.0);
        let bank = (self.level - 1) as f32;
        (bank + (raw as f32 - bank) * t * t * (3.0 - 2.0 * t)).round() as i32
    }
    /// Columns whose ground this water has a hand in.
    fn span(&self) -> (i32, i32) {
        (self.x - self.half - self.slope[0] - 2, self.x + self.half + self.slope[1] + 2)
    }
}

/// Finds the water of stretch `c`, if it has one: at the lowest, flattest ground there.
fn find(w: &World, c: i32) -> Option<Water> {
    let salt = (w.seed ^ (w.seed >> 32)) as i32 ^ c.wrapping_mul(0x2545);
    let roll = |k: i32, n: i32| (hash2(salt, 0x3a7 + k) % n as u32) as i32;
    let home = w.hearth.0;
    let mid = home + c * CELL;
    let side = if hash2(w.seed as i32, 0x91) & 1 == 0 { 1 } else { -1 };
    let climate = w.climate_at(mid);
    let kind = match (c, climate, roll(0, 100)) {
        (0, ..) => Kind::Pond,
        // A lake to walk to on one side of home.
        (-1 | 1, ..) if c == side => Kind::Lake,
        (_, 7, 0..=44) | (_, 1 | 6, 80..) => Kind::Spring,
        (_, 3, 0..=54) | (_, 7, _) => return None,
        (_, 3, _) | (_, _, 10..=37) => Kind::Pond,
        (_, _, 38..=64) => Kind::Lake,
        (_, _, 65..=81) => Kind::River,
        (_, 0 | 2 | 4 | 5, 82..) if c.abs() > 2 => Kind::Sea,
        (_, _, 82..=88) => Kind::Spring,
        _ => return None,
    };
    let (half, deep) = match kind {
        Kind::Pond => (6 + roll(1, 6), 3 + roll(2, 3)),
        Kind::Lake => (14 + roll(1, 14), 5 + roll(2, 4)),
        Kind::River => (4 + roll(1, 4), 4 + roll(2, 3)),
        Kind::Sea => (62 + roll(1, 30), 11 + roll(2, 5)),
        Kind::Spring => (4 + roll(1, 3), 3 + roll(2, 2)),
    };
    // Where its middle may lie.
    let room = CELL / 2 - MARGIN - half;
    let (from, to) = match c {
        0 if side > 0 => (home + HOME + half, home + room),
        0 => (home - room, home - HOME - half),
        _ => (mid - room, mid + room),
    };
    let noise = hills(w);
    let first = from - half - MARGIN;
    let rows: Vec<i32> = (0..=(to - from + 2 * (half + MARGIN)) / STEP + 1)
        .map(|i| height(w, &noise, first + i * STEP))
        .collect();
    let row = |x: i32| rows[(((x - first) / STEP).max(0) as usize).min(rows.len() - 1)];
    let mut best: Option<(i32, Water)> = None;
    for x in (from..=to).step_by(STEP as usize) {
        let wet = (x - half..=x + half).step_by(STEP as usize).map(row);
        let (high, low) = wet.fold((i32::MAX, i32::MIN), |(a, b), r| (a.min(r), b.max(r)));
        // The bank on each side: how far it is from the water's level, up or down.
        let rise = [-1, 1].map(|s| {
            let edge = x + s * half;
            (1..=5).map(|k| (row(edge + s * k * STEP) - low).abs()).max().unwrap_or(0)
        });
        let sinks = [-1, 1].map(|s| (row(x + s * (half + 14)) - low).max(0));
        let peak = (0..=5).flat_map(|k| [x - half - k * STEP, x + half + k * STEP]).map(row).min();
        // Never up in the crags, and never where the land would have to be walled in to hold it.
        let fits = peak.is_some_and(|p| p > 26) && low < 106;
        let cost = low - high + i32::midpoint(rise[0], rise[1]) + (sinks[0] + sinks[1]) * 3;
        if !fits || c != 0 && c != side && cost > 26 + half / 3 || best.as_ref().is_some_and(|b| b.0 <= cost)
        {
            continue;
        }
        let slope = rise.map(|r| (9 + r * 5 / 4).min(MARGIN - 3));
        best = Some((cost, Water { kind, x, half, level: low, deep, slope, salt }));
    }
    best.map(|b| b.1)
}

impl World {
    /// The water of a stretch. Worked out once, then remembered.
    pub(super) fn water_of(&self, c: i32) -> Option<Water> {
        if self.old() {
            return None;
        }
        if let Some(k) = self.waters.borrow().get(&c) {
            return *k;
        }
        let k = find(self, c);
        self.waters.borrow_mut().insert(c, k);
        k
    }
    fn stretch_of(&self, x: i32) -> i32 {
        (x - self.hearth.0 + CELL / 2).div_euclid(CELL)
    }
    /// The water made with the land at a column, if the column is under it. What was dug since is
    /// not known here.
    pub fn water_at(&self, x: i32) -> Option<Water> {
        self.water_of(self.stretch_of(x)).filter(|k| (x - k.x).abs() <= k.half)
    }
    /// Every water made with the land between two columns, banks and all.
    pub fn waters_near(&self, x0: i32, x1: i32) -> Vec<Water> {
        (self.stretch_of(x0)..=self.stretch_of(x1))
            .filter_map(|c| self.water_of(c))
            .filter(|k| k.span().0 <= x1 && k.span().1 >= x0)
            .collect()
    }
    /// The ground at a column with the waters in it, given what it would be without.
    pub(super) fn banked(&self, x: i32, raw: i32) -> i32 {
        self.water_of(self.stretch_of(x)).map_or(raw, |k| k.shape(x, raw))
    }
}

impl Gen {
    /// A column near `x` with no water within `clear` tiles of it, or `None` if there is no room.
    pub fn dry_spot(&self, x: i32, clear: (i32, i32), edge: i32) -> Option<i32> {
        let waters = self.w.waters_near(self.x0 - 40, self.x1 + 40);
        let free = |x: i32| waters.iter().all(|k| x + clear.1 < k.x - k.half || x - clear.0 > k.x + k.half);
        let (from, wide) = (self.x0 + edge, self.x1 - self.x0 - 2 * edge);
        (0..wide).map(|k| from + (x - from + k * 7).rem_euclid(wide)).find(|x| free(*x))
    }

    /// Digs the beds of this region's share of every water, makes them tight, and fills them.
    pub fn fill_waters(&mut self) {
        for k in self.w.waters_near(self.x0, self.x1) {
            for x in (k.x - k.half - 7).max(self.x0)..=(k.x + k.half + 7).min(self.x1 - 1) {
                let climate = self.w.climate_at(x);
                let (bed, under): (TileId, TileId) = match climate {
                    1 | 6 => (tile::STONE, tile::GRANITE),
                    3 => (tile::SAND, tile::SANDSTONE),
                    5 => (tile::CLAY, tile::CLAY),
                    7 => (tile::OBSIDIAN, tile::OBSIDIAN),
                    _ if k.kind == Kind::Spring => (tile::STONE, tile::STONE),
                    _ if hash2(x.div_euclid(5), k.salt).is_multiple_of(4) => (tile::CLAY, tile::DIRT),
                    _ => (tile::SAND, tile::DIRT),
                };
                let deep = k.depth(x);
                let top = self.w.surface_at(x);
                // The far bank closes the view from the top of the water down.
                let bank = self.w.wall(x, k.level + 2);
                for y in k.level..k.level + deep {
                    self.w.put(x, y, tile::AIR);
                    self.w.put_wall(x, y, bank);
                    self.w.set_liquid(x, y, FULL, false);
                }
                let from = if deep > 0 { k.level + deep } else { top };
                for y in from..k.level + k.deep + FLOOR {
                    let shore = deep > 0 && y < from + 2;
                    if shore || !self.w.solid(x, y) {
                        self.lay(x, y, if shore { bed } else { under });
                    }
                }
                // Reeds along the edge, thickest at the water.
                let d = (x - k.x).abs() - k.half;
                let grows = !matches!(climate, 1 | 6 | 7) && !matches!(k.kind, Kind::Spring | Kind::Sea);
                if grows && (1..=5).contains(&d) && hash2(x, k.salt ^ 5) % 6 >= d.unsigned_abs() {
                    self.w.put(x, top - 1, tile::REED);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::world::{H, R};
    use crate::sim::worldgen::generate;
    use std::collections::HashMap;

    #[test]
    fn every_new_world_has_a_pond_near_home_and_a_lake_beyond() {
        for seed in 1..40 {
            let w = generate(seed);
            let pond = w.water_of(0).expect("a pond near home");
            let away = (pond.x - w.hearth.0).abs();
            assert!(pond.kind == Kind::Pond && (68..110).contains(&away), "seed {seed}: {pond:?}");
            let lake = [-1, 1].iter().filter_map(|c| w.water_of(*c)).any(|k| k.kind == Kind::Lake);
            assert!(lake, "seed {seed} has no lake within a walk");
        }
        // And every kind is out there somewhere.
        let w = generate(4);
        let mut n: HashMap<String, usize> = HashMap::new();
        for c in -150..150 {
            if let Some(k) = w.water_of(c) {
                *n.entry(format!("{:?}", k.kind)).or_default() += 1;
            }
        }
        assert_eq!(n.len(), 5, "{n:?}");
    }

    #[test]
    fn waters_are_full_tight_and_at_rest() {
        for seed in 1..7 {
            let mut w = generate(seed);
            (-3..4).for_each(|r| w.ensure((r, 0)));
            let all = |w: &World| -> i64 {
                (-3 * R..4 * R)
                    .flat_map(|x| (20..150).map(move |y| (x, y)))
                    .map(|(x, y)| i64::from(w.liquid(x, y).0))
                    .sum()
            };
            let mut wet = 0;
            for k in w.waters_near(-3 * R + 40, 4 * R - 40) {
                for x in k.x - k.half..=k.x + k.half {
                    assert_eq!(w.surface_at(x), k.level, "seed {seed}");
                    for y in k.level..k.level + k.depth(x) {
                        assert_eq!(
                            (w.get(x, y), w.liquid(x, y).0),
                            (tile::AIR, FULL),
                            "seed {seed} at {x} {y}"
                        );
                        w.wake(x, y);
                        wet += 1;
                    }
                    assert_eq!(w.get(x, k.level - 1), tile::AIR);
                }
                for s in [-1, 1] {
                    assert!(w.solid(k.x + s * (k.half + 1), k.level - 1), "seed {seed}: no bank at {k:?}");
                }
            }
            assert!(wet > 60, "seed {seed}: {wet}");
            let before = all(&w);
            (0..400).for_each(|t| w.step(t));
            assert_eq!(all(&w), before, "seed {seed}: a lake leaks");
        }
    }

    #[test]
    fn a_lake_does_not_depend_on_who_came_first() {
        let (mut a, mut b) = (generate(5), generate(5));
        (2..12).for_each(|r| a.ensure((r, 0)));
        (2..12).rev().for_each(|r| b.ensure((r, 0)));
        for x in 2 * R..12 * R {
            for y in (0..H / 4).step_by(3) {
                let at = |w: &World| (w.get(x, y), w.liquid(x, y));
                assert_eq!(at(&a), at(&b), "{x} {y}");
            }
        }
        // The land comes down to the water in an even slope: any step in it was there before.
        let noise = hills(&a);
        for k in a.waters_near(2 * R, 12 * R) {
            let raw = |x: i32| height(&a, &noise, x);
            for x in k.span().0..=k.span().1 {
                let (was, is) = (raw(x) - raw(x - 1), a.banked(x, raw(x)) - a.banked(x - 1, raw(x - 1)));
                assert!(is.abs() <= was.abs().max(4), "a step of {is} at {x}, {was} without {k:?}");
            }
        }
    }
}
