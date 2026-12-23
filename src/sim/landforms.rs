//! What makes one stretch of ground unlike the next: chasms, great caverns and underground rivers,
//! the rooms and works of those who dug before, and the sky with its floating stones. Only for
//! ground that v0.1.0 would not have made itself.
use super::db::{BiomeId, PoolKind, TileId, biome_def, tile, tile_def};
use super::rng::{Rng, hash2};
use super::strata::Feel;
use super::world::{FULL, PlaceKind};
use super::worldgen::{Gen, Zone, height, hills, rolls};

/// Something with a shape of its own that may cross regions. The world is cut into cells, and a
/// cell has at most one of a kind: every region asks the cells around it and draws its own part.
struct Form {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    salt: i32,
    /// Out of 100: it is there if this is under the odds.
    roll: i32,
}
/// The forms of one kind that reach into a box.
fn forms(
    seed: u64,
    kind: u64,
    cell: (i32, i32),
    area: [i32; 4],
    mut f: impl FnMut(&mut Rng) -> (i32, i32),
) -> Vec<Form> {
    let [x0, y0, x1, y1] = area;
    let mut v = vec![];
    for cy in y0.div_euclid(cell.1) - 1..=y1.div_euclid(cell.1) + 1 {
        for cx in x0.div_euclid(cell.0) - 1..=x1.div_euclid(cell.0) + 1 {
            let mix = (i64::from(cx) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                ^ (i64::from(cy) as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
            let mut r = Rng::new(seed ^ mix ^ kind.wrapping_mul(0x1656_67b1_9e37_79f9));
            let roll = r.int(0, 100);
            let (w, h) = f(&mut r);
            // Wholly inside its cell, so two of a kind never meet.
            let x = cx * cell.0 + r.int(w + 2, (cell.0 - w - 2).max(w + 3));
            let y = cy * cell.1 + r.int(h + 2, (cell.1 - h - 2).max(h + 3));
            let salt = r.int(0, 1 << 20);
            if x + w >= x0 - 8 && x - w <= x1 + 8 && y + h >= y0 - 8 && y - h <= y1 + 8 {
                v.push(Form { x, y, w, h, salt, roll });
            }
        }
    }
    v
}

impl Gen {
    /// Far enough from any seal and from the surface to be cut open?
    fn free(&self, x: i32, y: i32, seals: &[(usize, i32)]) -> bool {
        // Home stands on whole ground: nothing great opens right under the first fire.
        let home = (x - self.w.hearth.0).abs() < 120 && y < 230;
        self.mine(x, y)
            && !home
            && seals.iter().all(|s| (s.1 - y).abs() > 20)
            && (self.band != 0 || y > self.w.surface_at(x) + 22)
    }

    /// Chasms, great caverns and rivers.
    pub fn landforms(&mut self) {
        let seals = self.seals_near();
        let area = [self.x0, self.y0, self.x1, self.y1];
        let seed = self.w.seed;
        let there = |c: &Form, odds: f32| (c.roll as f32) < odds * self.w.feel(c.y).hollow.sqrt();
        let near = |kind, cell, odds, size: fn(&mut Rng) -> (i32, i32)| -> Vec<Form> {
            // Low in the upper layers, where a long fall is still the end of anyone, and at their
            // full height from about 900 rows down.
            let grown = |mut c: Form| {
                c.h = (c.h as f32 * ((c.y - 100) as f32 / 800.0).clamp(0.3, 1.0)) as i32;
                c
            };
            forms(seed, kind, cell, area, size).into_iter().filter(|c| there(c, odds)).map(grown).collect()
        };
        let chasms = near(1, (420, 420), 34.0, |r| (r.int(8, 15), r.int(70, 180)));
        let caverns = near(2, (460, 330), 30.0, |r| (r.int(42, 78), r.int(20, 34)));
        let rivers = near(3, (620, 190), 34.0, |r| (r.int(90, 230), r.int(8, 12)));
        for c in chasms {
            for y in (c.y - c.h).max(self.y0)..(c.y + c.h).min(self.y1) {
                // A crack that leans and bends, and narrows to nothing at both ends.
                let bend = self.patch.get_noise_2d(c.salt as f32, y as f32 * 0.7) * 12.0;
                let end = 1.0 - ((y - c.y) as f32 / c.h as f32).abs().powi(4);
                let ledge = self.patch.get_noise_2d(c.salt as f32 + 77.0, y as f32 * 3.0) * 3.0;
                let half = (c.w as f32 * 0.55 * end + ledge) as i32;
                let mid = c.x + bend as i32;
                for x in mid - half..=mid + half {
                    if self.free(x, y, &seals) {
                        self.w.put(x, y, tile::AIR);
                        if (x - mid).abs() < half - 2 {
                            self.w.put_wall(x, y, 0);
                        }
                    }
                }
            }
        }
        for c in caverns {
            for y in (c.y - c.h).max(self.y0)..(c.y + c.h).min(self.y1) {
                for x in (c.x - c.w).max(self.x0)..(c.x + c.w).min(self.x1) {
                    let (dx, dy) = ((x - c.x) as f32 / c.w as f32, (y - c.y) as f32 / c.h as f32);
                    let rough = self.patch.get_noise_2d(x as f32 * 1.4, y as f32 * 1.4) * 0.3;
                    let e = dx * dx + dy * dy + rough;
                    // Pillars left standing, wider at head and foot.
                    let pillar =
                        || self.patch.get_noise_2d(x as f32 * 1.6, c.salt as f32) + dy * dy * 0.25 > 0.55;
                    if e < 1.0 && self.free(x, y, &seals) && !pillar() {
                        self.w.put(x, y, tile::AIR);
                        if e < 0.7 {
                            self.w.put_wall(x, y, 0);
                        }
                    }
                }
            }
        }
        for c in rivers {
            // A river lies level, so one that would touch a seal or the surface is not there at all.
            let shallow = c.y < 170;
            if shallow || seals.iter().any(|s| (s.1 - c.y).abs() < 44) {
                continue;
            }
            let lava = biome_def(self.w.biome_at(c.x, c.y)).liquid == PoolKind::Lava;
            for x in (c.x - c.w - 2).max(self.x0)..(c.x + c.w + 3).min(self.x1) {
                let off = (x - c.x).abs();
                let end = off > c.w - 3;
                let n = self.patch.get_noise_2d(x as f32 * 0.8, c.salt as f32);
                let (air, deep) = (4 + ((n + 1.0) * 2.5) as i32, 3 + ((1.0 - n) * 1.6) as i32);
                for y in c.y - air..=c.y + deep + 2 {
                    if !self.mine(x, y) {
                        continue;
                    }
                    let bed = y >= c.y && (end || y > c.y + deep);
                    if bed {
                        let t = self.w.get(x, y);
                        if !tile_def(t).solid || tile_def(t).loose != super::db::Loose::No {
                            let s = biome_def(self.w.biome_at(x, y)).stone_id;
                            self.lay(x, y, s);
                        }
                    } else {
                        self.w.put(x, y, tile::AIR);
                        if y >= c.y {
                            self.w.set_liquid(x, y, FULL, lava);
                        }
                    }
                }
            }
        }
    }

    // ---- places ---------------------------------------------------------------------------------

    /// Rooms and wonders, spread through a layer or stratum.
    pub fn new_places(&mut self, l: &Zone) {
        use PlaceKind::{
            Bones, Bridge, CallVault, Camp, Gallery, Garden, Lake, LightVault, Ruin, Shrine, Sleeper, Vault,
            Works,
        };
        if l.bottom - l.top < 56 {
            return;
        }
        let deep = l.layer > 0 || l.level > 0;
        let mut kinds = vec![
            (Vault, 16),
            (Camp, if l.level > 0 { 3 } else { 9 }),
            (Shrine, 6),
            (Gallery, 8),
            (Lake, 7),
            (Garden, 7),
            (Bones, 7),
            (Ruin, 9),
            (Works, 8),
            (Bridge, 6),
            (CallVault, 7),
            (LightVault, 7),
        ];
        if deep {
            kinds.push((Sleeper, 7));
        }
        let hush = l.layer == 4 || l.biomes[0] == BiomeId::Hush;
        let n = (l.share() * if hush { 2.6 } else { 4.4 }).round().max(1.0) as i32;
        for i in 0..n {
            // Always someone to rescue close to home, and a mine to find near them.
            let first = l.layer == 0 && self.is_home() && i < 2;
            let kind = if first { [Camp, Works][i as usize] } else { self.pick_kind(&kinds) };
            let (w, up, down) = span(kind);
            for _ in 0..14 {
                let (left, right) = (self.x0 + w + 2, self.x1 - w - 2);
                let (top, bottom) = (l.top + up.max(16) + 4, l.bottom - down.max(16) - 4);
                if left >= right || top >= bottom {
                    break;
                }
                let x = self.rng.int(left, right);
                // The first ones not too far down.
                let y = self.rng.int(top, if first { bottom.min(top + 90) } else { bottom });
                let apart = |p: &super::world::Place| {
                    let (pw, pu, pd) = span(p.kind);
                    (p.x - x).abs() > w + pw + 3 || y - up > p.y + pd + 5 || p.y - pu > y + down + 5
                };
                let clear = self.w.places.iter().all(apart)
                    && self.seals_near().iter().all(|s| (s.1 - y).abs() > up.max(down) + 14)
                    && (self.band != 0 || y - up > self.w.surface_at(x) + 18)
                    && !self.wet(x, y, w + 2, up + 2, down + 3);
                if clear {
                    let b = self.w.biome_at(x, y);
                    match kind {
                        Ruin => self.ruin(x, y, b),
                        Works => self.works(x, y),
                        Bridge => self.bridge(x, y),
                        CallVault | LightVault => self.riddle(x, y, kind),
                        Sleeper => self.sleeper(x, y),
                        _ => self.build_place(kind, x, y, b),
                    }
                    break;
                }
            }
        }
    }
    fn pick_kind(&mut self, kinds: &[(PlaceKind, i32)]) -> PlaceKind {
        let mut n = self.rng.int(0, kinds.iter().map(|k| k.1).sum());
        for &(k, w) in kinds {
            if n < w {
                return k;
            }
            n -= w;
        }
        PlaceKind::Vault
    }
    /// Is there water or fire in a box? Nothing is built where a river would run in.
    fn wet(&self, x: i32, y: i32, w: i32, up: i32, down: i32) -> bool {
        (y - up..=y + down).any(|yy| (x - w..=x + w).any(|xx| self.w.liquid(xx, yy).0 > 0))
    }
    /// A box of `block` around air, with the same behind it.
    fn hall(&mut self, x: (i32, i32), y: (i32, i32), block: TileId) {
        for yy in y.0..=y.1 {
            for xx in x.0..=x.1 {
                let edge = xx == x.0 || xx == x.1 || yy == y.0 || yy == y.1;
                self.w.put(xx, yy, if edge { block } else { tile::AIR });
                self.w.put_wall(xx, yy, block);
            }
        }
    }

    /// Three floors of a fallen house, joined by ladders: kitchen, hall and cellar. No light burns
    /// in it: a lit room is one somebody lives in, and the Kin would call it theirs.
    fn ruin(&mut self, x: i32, y: i32, b: BiomeId) {
        let block = biome_def(b).stone_id;
        let trim = if hash2(x, y) & 1 == 0 { tile::BRICK } else { tile::POLISHED };
        for f in 0..3 {
            let floor = y - f * 6;
            let half = 10 - f * 2;
            self.hall((x - half, x + half), (floor - 6, floor), if f == 1 { trim } else { block });
        }
        for f in 0..3 {
            let floor = y - f * 6;
            let half = 10 - f * 2;
            if f < 2 {
                // Up through the ceiling, on alternate sides.
                let lx = x + if f == 0 { 5 } else { -4 };
                (floor - 7..floor).for_each(|yy| self.w.put(lx, yy, tile::LADDER));
            }
            // Holes that time has made, but never in a floor.
            for yy in floor - 5..floor {
                for s in [-half, half] {
                    if hash2(x + s, yy).is_multiple_of(3) || f == 1 && yy > floor - 3 {
                        self.w.put(x + s, yy, tile::AIR);
                    }
                }
            }
            let things: &[(i32, i32, TileId)] = match f {
                0 => &[(-8, 1, tile::CHEST), (-6, 1, tile::URN), (-3, 1, tile::BARREL), (8, 1, tile::URN)],
                1 => &[
                    (-6, 1, tile::TABLE),
                    (2, 1, tile::BOOKCASE),
                    (-2, 3, tile::PAINTING),
                    (6, 1, tile::BONES),
                ],
                _ => &[(4, 1, tile::CHEST), (2, 1, tile::VASE), (0, 1, tile::BED)],
            };
            for &(dx, dy, t) in things {
                self.w.put(x + dx, floor - dy, t);
            }
        }
        self.place(PlaceKind::Ruin, x, y - 8, 13);
    }

    /// A gallery with rails and props, a full cart, and a shaft whose lift stands still.
    fn works(&mut self, x: i32, y: i32) {
        let up = 26;
        for (floor, from, to) in [(y, x - 26, x + 26), (y - up, x - 14, x + 18)] {
            for xx in from..=to {
                for yy in floor - 4..=floor {
                    let t = self.w.get(xx, yy);
                    if yy < floor {
                        self.w.put(xx, yy, tile::AIR);
                    } else if !tile_def(t).solid || tile_def(t).loose != super::db::Loose::No {
                        self.w.put(xx, yy, tile::PLANKS);
                    }
                    if (xx - x).rem_euclid(9) == 4 {
                        self.w.put_wall(xx, yy, tile::PLANKS);
                    }
                }
                if tile_def(self.w.get(xx, floor - 5)).loose != super::db::Loose::No {
                    self.w.put(xx, floor - 5, tile::PLANKS);
                }
                if (xx - x).rem_euclid(9) == 4 {
                    self.w.put(xx, floor - 5, tile::PLANKS);
                }
                // Rails with a gap where the ground has moved.
                if !hash2(xx / 3, floor).is_multiple_of(5) && (xx - x).abs() > 2 {
                    self.w.put(xx, floor - 1, tile::RAIL);
                }
            }
        }
        // The shaft: an empty column with the lift's two ends at its foot and head.
        for yy in y - up - 4..y {
            for dx in -2..=2 {
                let side = dx == -2 || dx == 2;
                let open = yy >= y - 4 || (y - up - 4..y - up).contains(&yy);
                self.w.put(x + dx, yy, if side && !open { tile::PLANKS } else { tile::AIR });
                self.w.put_wall(x + dx, yy, tile::PLANKS);
            }
        }
        for dx in -1..=1 {
            self.w.put(x + dx, y, tile::BRICK);
            // The upper landing: planks to the left and right, the lift's plate in the middle.
            self.w.put(x + dx, y - up, tile::PLATFORM);
        }
        self.w.put(x, y - 1, tile::LIFT);
        self.w.put(x, y - up - 1, tile::LIFT);
        self.w.put(x + 14, y - 1, tile::CART);
        self.w.put(x - 17, y - 1, tile::CART);
        self.w.put(x + 12, y - up - 1, tile::CHEST);
        self.w.put(x - 9, y - up - 1, tile::BARREL);
        self.place(PlaceKind::Works, x, y - 3, 24);
    }

    /// A great hollow with a stone bridge across it and a watch house in the middle.
    fn bridge(&mut self, x: i32, y: i32) {
        self.cavern(x, y, 30, 17);
        for dx in -32..=32i32 {
            self.w.put(x + dx, y, tile::BRICK);
            self.w.put_wall(x + dx, y, tile::BRICK);
            // Arches carry it, and a few stones of the parapet are gone.
            let k = (dx + 64).rem_euclid(16) - 8;
            if k.abs() > 4 {
                (1..=k.abs() - 4).for_each(|d| self.w.put(x + dx, y + d, tile::BRICK));
            }
            for d in 1..18 {
                if k.abs() >= 7 && !self.w.solid(x + dx, y + d) {
                    self.w.put_wall(x + dx, y + d, tile::BRICK);
                }
            }
            for d in 1..=5 {
                if self.w.solid(x + dx, y - d) {
                    self.w.put(x + dx, y - d, tile::AIR);
                }
            }
        }
        self.hall((x - 6, x + 6), (y - 6, y), tile::BRICK);
        for s in [-6, 6] {
            (1..4).for_each(|d| self.w.put(x + s, y - d, tile::AIR));
        }
        for d in 0..4 {
            for dx in -(7 - d * 2)..=7 - d * 2 {
                self.w.put(x + dx, y - 7 - d, tile::ROOF);
            }
        }
        for (dx, dy, t) in [
            (-3, 1, tile::CHEST),
            (0, 1, tile::CAMPFIRE),
            (3, 1, tile::BARREL),
            (4, 3, tile::SHELF),
            (-20, 1, tile::LAMPPOST),
            (20, 1, tile::LAMPPOST),
        ] {
            self.w.put(x + dx, y - dy, t);
        }
        self.place(PlaceKind::Bridge, x, y - 2, 20);
    }

    /// A vault behind bars. Three stones stand around it: Call to them, or give each a light.
    fn riddle(&mut self, x: i32, y: i32, kind: PlaceKind) {
        self.cavern(x, y - 5, 21, 9);
        let (stone, block) = if kind == PlaceKind::CallVault {
            (tile::CALLSTONE, tile::CHIMESTONE)
        } else {
            (tile::LIGHTSTONE, tile::OBSIDIAN)
        };
        for dx in -20..=20 {
            for d in 0..2 {
                self.lay(x + dx, y + d, block);
            }
            for d in 1..5 {
                self.w.put(x + dx, y - d, tile::AIR);
            }
        }
        self.hall((x - 4, x + 4), (y - 5, y), tile::STILLSTONE);
        (0..9).for_each(|d| self.w.put_wall(x - 4 + d, y - 1, tile::BRICK));
        for s in [-4, 4] {
            (1..4).for_each(|d| self.w.put(x + s, y - d, tile::GATEBAR));
        }
        self.w.put(x - 1, y - 1, tile::CHEST);
        self.w.put(x + 1, y - 1, tile::CHEST);
        // On the floor either side, and one on a ledge overhead.
        self.w.put(x - 15, y - 1, stone);
        self.w.put(x + 15, y - 1, stone);
        self.w.put(x, y - 6, stone);
        self.place(kind, x, y - 2, 17);
    }

    /// The hollow of something huge, asleep on what it has gathered. Noise wakes it.
    fn sleeper(&mut self, x: i32, y: i32) {
        self.cavern(x, y - 7, 27, 13);
        for dx in -24..=24i32 {
            (0..3).for_each(|d| self.lay(x + dx, y + d, tile::GRANITE));
        }
        // The hoard: a low heap, best things in the middle.
        for dx in -18..=18i32 {
            let top = (3 - dx.abs() / 5).max(0);
            for d in 1..=top {
                let t = match hash2(x + dx, y - d) % 5 {
                    0 => tile::QUARTZ,
                    1 => tile::AMBER,
                    2 => tile::SILVER,
                    _ => tile::GRANITE,
                };
                self.lay(x + dx, y - d, t);
            }
        }
        for (dx, d) in [(-13, 2), (0, 4), (13, 2)] {
            self.w.put(x + dx, y - d, tile::CHEST);
        }
        self.place(PlaceKind::Sleeper, x, y - 4, 24);
    }

    // ---- surface --------------------------------------------------------------------------------

    /// Past the first few regions, some sites are watchtowers.
    pub fn new_site(&mut self, kind: PlaceKind, k: i32) -> PlaceKind {
        let tower = k.abs() == 3 || k.abs() > 4 && hash2(self.r, self.w.seed as i32 ^ 0x4d).is_multiple_of(5);
        if tower { PlaceKind::Tower } else { kind }
    }
    /// Four floors, a ladder and a spyglass.
    pub fn tower(&mut self, x: i32) {
        let y = self.w.surface_at(x);
        let high = 24.min(y - 14);
        for dx in -5..=5 {
            // On a slope the footing goes down to the ground, however far that is.
            let foot = (y + 5..y + 40).find(|yy| self.w.solid(x + dx, *yy)).unwrap_or(y + 5);
            (y..foot).for_each(|yy| self.lay(x + dx, yy, tile::BRICK));
            (y - 6..y).for_each(|yy| self.w.put(x + dx, yy, tile::AIR));
            self.w.set_surface(x + dx, y);
        }
        for yy in y - high..y {
            for dx in -3..=3i32 {
                let edge = dx.abs() == 3;
                let floor = (y - yy) % 6 == 0;
                let window = edge && (y - yy) % 6 == 3;
                let door = edge && y - yy < 4;
                let t = match () {
                    () if door || window => tile::AIR,
                    () if edge || floor && dx != 2 => tile::BRICK,
                    () => tile::AIR,
                };
                self.w.put(x + dx, yy, t);
                self.w.put_wall(x + dx, yy, tile::BRICK);
            }
            self.w.put(x + 2, yy, tile::LADDER);
        }
        let top = y - high;
        for dx in -4..=4i32 {
            self.w.put(x + dx, top, if dx == 2 { tile::LADDER } else { tile::BRICK });
            if dx.abs() == 4 {
                self.w.put(x + dx, top - 1, tile::BRICK);
            }
        }
        self.w.put(x - 1, top - 1, tile::SPYGLASS);
        self.w.put(x - 1, y - 1, tile::CHEST);
        self.w.put(x - 1, y - 7, tile::BARREL);
        self.w.put(x - 2, y - 13, tile::URN);
        self.place(PlaceKind::Tower, x, y - 3, 7);
    }
    /// What grows on heath, fen, peaks and ash.
    pub fn new_life(&mut self, x: i32, y: i32, climate: u8, next_tree: &mut i32) {
        if y < 20 {
            return;
        }
        let (gap, tuft, blooms): ((i32, i32), f32, TileId) = match climate {
            4 => ((18, 40), 0.8, tile::FLOWER),
            5 => ((12, 30), 0.7, tile::REED),
            6 => ((7, 20), 0.12, tile::FLOWER),
            _ => ((9, 24), 0.0, tile::EMBERBLOOM),
        };
        if x >= *next_tree {
            if climate == 7 {
                self.plant(x, y - 1, tile::STUMP, 1);
            } else {
                self.tree(x, y - 1);
            }
            *next_tree = x + self.rng.int(gap.0, gap.1);
        } else if self.rng.chance(tuft) {
            let t = if self.rng.chance(if climate == 5 { 0.75 } else { 0.35 }) {
                blooms
            } else {
                tile::TALLGRASS
            };
            self.plant(x, y - 1, t, 1);
        } else if climate == 7 && self.rng.chance(0.09) {
            self.plant(x, y - 1, blooms, 1);
        }
    }

    /// Shallow pools all over the fens, brim full. Each lies within one region and level with its
    /// lowest bank, on a bed that holds it. Higher banks come down to it by steps, and a wide one has
    /// a tussock in it. Reeds come up in their edges with the rest that grows.
    pub fn fens(&mut self) {
        let rng = &mut rolls(self.w.seed, (self.r, self.band), 0xfe2);
        let mut x = self.x0 + 6;
        while x < self.x1 - 24 {
            let (w, deepest, salt) = (rng.int(5, 17), rng.int(1, 4), rng.int(0, 1 << 16));
            // Where one does not fit, the next try is a step further on.
            x += if self.fen_pool(x, w, deepest, salt) { w + rng.int(3, 9) } else { 2 };
        }
    }
    fn fen_pool(&mut self, x: i32, w: i32, deepest: i32, salt: i32) -> bool {
        // The banks belong to it too: they have to be there and stand no lower than the water.
        let span = x - 2..x + w + 2;
        // Lakes and rivers keep the banks they were made with.
        let lake = !self.w.waters_near(x - 2, x + w + 1).is_empty();
        if lake || span.clone().any(|x| self.w.climate_at(x) != 5) {
            return false;
        }
        let tops: Vec<i32> = span.clone().map(|x| self.w.surface_at(x)).collect();
        let (high, low) = tops.iter().fold((i32::MAX, i32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
        let built =
            |p: &super::world::Place| p.x + p.r + 3 > x && p.x - p.r - 3 < x + w && p.y - p.r < low + 8;
        let whole = |s: &Self| {
            span.clone().zip(&tops).all(|(x, top)| (*top..low + deepest + 3).all(|y| s.w.solid(x, y)))
        };
        if low - high > 2 || self.w.places.iter().any(built) || !whole(self) {
            return false;
        }
        let (left, right) = (low - tops[1], low - tops[w as usize + 2]);
        let step = |i: i32| (left - 1 - i).max(right - w + i).max(0);
        let tussock =
            if w < 9 { w..w } else { w / 3 + salt % (w / 3)..w / 3 + salt % (w / 3) + 1 + salt / 64 % 2 };
        let dry = |i: i32| !(0..w).contains(&i) || step(i) > 0 || tussock.contains(&i);
        for i in 0..w {
            let px = x + i;
            if dry(i) {
                let was = tops[i as usize + 2];
                let (top, turf) = ((low - step(i)).max(was), self.w.get(px, was));
                for y in was..top {
                    self.w.put(px, y, tile::AIR);
                    self.w.put_wall(px, y, 0);
                }
                self.w.put(px, top, turf);
                self.w.set_surface(px, top);
                continue;
            }
            let edge = (0..w).find(|d| dry(i - d - 1) || dry(i + d + 1)).unwrap_or(0);
            let deep = (1 + edge / 2 + (salt >> (i % 16) & edge & 1)).min(deepest);
            for y in high..low + deep {
                self.w.put(px, y, tile::AIR);
                self.w.put_wall(px, y, 0);
                if y >= low {
                    self.w.set_liquid(px, y, FULL, false);
                }
            }
            self.w.put(px, low + deep, tile::CLAY);
            self.w.set_surface(px, low + deep);
        }
        true
    }

    // ---- below and above --------------------------------------------------------------------------

    /// Webs and vents of a twist, and bare rows where the ground above or under is another region's.
    /// True if there is nothing more to put here.
    pub fn trim(&mut self, x: i32, y: i32, feel: &Feel) -> bool {
        if y == self.y1 - 1 || y == self.y0 && self.band > 0 {
            return true;
        }
        if self.w.liquid(x, y).0 > 0 {
            return false;
        }
        let under = self.w.get(x, y + 1);
        if feel.webs > 0.0 {
            // Thickest in narrow places and corners.
            let near = [(-1, 0), (1, 0), (0, -1), (-1, -1), (1, -1), (-2, 0), (2, 0)];
            let near = near.iter().filter(|d| self.w.solid(x + d.0, y + d.1)).count();
            if near > 1 && self.rng.chance(feel.webs * near as f32 * 0.0008) {
                self.w.put(x, y, tile::WEB);
                return true;
            }
        }
        if feel.vents > 0.0
            && self.w.solid(x, y + 1)
            && !matches!(under, tile::BRICK | tile::STILLSTONE)
            && (1..5).all(|d| !self.w.solid(x, y - d))
            && self.rng.chance(feel.vents * 0.001)
        {
            self.w.put(x, y, tile::VENT);
            return true;
        }
        false
    }

    /// Everything above row 0: the heads of high peaks, and stones that float.
    pub fn sky(&mut self) {
        let noise = hills(&self.w);
        let tops: Vec<i32> = (self.x0 - 30..self.x1 + 30).map(|x| height(&self.w, &noise, x)).collect();
        let top = |x: i32| tops[(x - self.x0 + 30) as usize];
        for x in self.x0..self.x1 {
            for y in top(x).max(self.y0)..self.y1 {
                let depth = y - top(x);
                let (cave, vein) = (
                    self.patch.get_noise_2d(x as f32 * 1.2, y as f32 * 1.8),
                    self.patch.get_noise_2d(x as f32 * 3.0 + 400.0, y as f32 * 3.0),
                );
                let open = depth > 7 && cave > 0.42;
                let t = match depth {
                    _ if open => tile::AIR,
                    0..=2 => tile::SNOW,
                    _ if depth > 9 && vein > 0.62 => tile::QUARTZ,
                    _ if depth > 9 && vein < -0.66 => tile::SAPPHIRE,
                    _ if cave < -0.4 => tile::ICE,
                    _ => tile::GRANITE,
                };
                self.w.put(x, y, t);
                if depth > 1 {
                    self.w.put_wall(x, y, tile::STONE);
                }
            }
        }
        let area = [self.x0, self.y0, self.x1, self.y1];
        for c in forms(self.w.seed, 4, (150, 96), area, |r| (r.int(9, 24), r.int(8, 13))) {
            // Not in sight of the ground, and not against a peak.
            let clear = c.roll < 42
                && c.y < -62
                && (-1..=1).all(|k| height(&self.w, &noise, c.x + k * (c.w + 6)) > c.y + c.h + 18);
            if clear {
                self.loft(&c);
            }
        }
    }
    /// A floating stone, flat on top and ragged underneath.
    fn loft(&mut self, c: &Form) {
        let ground = c.y - 2;
        let put = |w: &mut super::world::World, x: i32, y: i32, t: TileId| {
            if (self.x0..self.x1).contains(&x) && (self.y0..self.y1).contains(&y) {
                w.put(x, y, t);
            }
        };
        let rag = |x: i32| self.patch.get_noise_2d(x as f32 * 3.0, c.salt as f32) * 4.0;
        for x in c.x - c.w..=c.x + c.w {
            let e = (x - c.x) as f32 / c.w as f32;
            let hang = ((1.0 - e * e) * c.h as f32 + rag(x)).max(1.0) as i32;
            for d in 0..hang {
                let heart = d > 2 && d < hang - 2 && hash2(x / 2 + c.salt, d / 2).is_multiple_of(9);
                let t = match d {
                    0 => tile::GRASS,
                    1 => tile::DIRT,
                    _ if heart => [tile::QUARTZ, tile::SILVER, tile::SAPPHIRE][(c.salt % 3) as usize],
                    _ => tile::CLOUDSTONE,
                };
                put(&mut self.w, x, ground + d, t);
            }
            match hash2(x, c.salt) % 7 {
                0 | 1 => put(&mut self.w, x, ground - 1, tile::SKYBLOOM),
                2..=4 => put(&mut self.w, x, ground - 1, tile::TALLGRASS),
                _ => {}
            }
        }
        // The larger ones were lived on.
        if c.w >= 14 {
            for dy in 1..=5 {
                for dx in -4..=4i32 {
                    let wall = dx.abs() == 4 && dy > 2 || dy == 5;
                    let (x, y) = (c.x + dx, ground - dy);
                    put(&mut self.w, x, y, if wall { tile::PLANKS } else { tile::AIR });
                    if self.mine(x, y) {
                        self.w.put_wall(x, y, tile::PLANKS);
                    }
                }
            }
        }
        for (dx, t) in [(0, tile::CHEST), (2, tile::URN)] {
            if self.mine(c.x + dx, ground - 1) {
                self.w.put(c.x + dx, ground - 1, t);
            }
        }
        if self.mine(c.x, ground - 1) {
            self.place(PlaceKind::Loft, c.x, ground - 2, c.w.max(9));
        }
    }
}

/// How far a place reaches from its middle: to each side, up and down.
fn span(k: PlaceKind) -> (i32, i32, i32) {
    match k {
        PlaceKind::Ruin => (12, 20, 3),
        PlaceKind::Works => (28, 34, 4),
        PlaceKind::Bridge => (33, 21, 20),
        PlaceKind::CallVault | PlaceKind::LightVault => (23, 17, 7),
        PlaceKind::Sleeper => (30, 23, 9),
        PlaceKind::Lake => (20, 10, 12),
        PlaceKind::Bones => (20, 12, 12),
        PlaceKind::Gallery => (17, 11, 11),
        PlaceKind::Garden => (16, 9, 10),
        _ => (9, 10, 3),
    }
}
