//! Trees are cut at the base and come down whole, away from whoever was swinging.
use super::body::DT;
use super::db::{item, tile};
use super::game::{Fx, Game, Sfx, tile_center};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Fibre stripped from the bark of each tree.
const BARK: u32 = 2;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Falling {
    /// Hinge: middle of the cut.
    pub at: Vec2,
    pub h: i32,
    pub dir: f32,
    /// 0 upright, half a turn flat.
    pub ang: f32,
    pub vel: f32,
    /// Crown, as offsets from the hinge tile.
    pub leaves: Vec<(i32, i32)>,
    pub climate: u8,
    struck: Vec<u32>,
}
impl Falling {
    /// Where a point `up` tiles along the trunk and `side` tiles off it is now.
    pub fn point(&self, side: f32, up: f32) -> Vec2 {
        let (s, c) = (self.ang * self.dir).sin_cos();
        self.at + vec2(s * up + c * side, -c * up + s * side)
    }
}

impl Game {
    /// Cuts the tree standing on x, y. `from` is where the blow came from.
    pub fn fell(&mut self, x: i32, y: i32, from: f32, stump: bool) {
        let h = (0..40).take_while(|d| self.world.get(x, y - d) == tile::TRUNK).count() as i32;
        if h == 0 {
            return;
        }
        let foot = self.marks.get(&(x, y)).copied().filter(|m| m.mark == super::kin::Mark::Dig);
        for d in 0..h {
            self.world.set(x, y - d, tile::AIR);
            self.unmark((x, y - d));
        }
        if stump && self.world.solid(x, y + 1) {
            // Whoever marked the foot of the tree wants the ground clear: the stump goes as well.
            if let Some(m) = foot {
                self.marks.insert((x, y), m);
            }
            let ground = matches!(self.world.get(x, y + 1), tile::GRASS | tile::DIRT);
            let seed = self.boons.of(super::renown::Boon::Regrow);
            let again = ground && seed > 0.0 && self.rng.chance(seed);
            self.world.set(x, y, if again { tile::SAPLING } else { tile::STUMP });
            if again {
                self.unmark((x, y));
            }
            if !again {
                // The stump remembers its tree.
                self.world.set_meta(x, y, h as u8);
            }
        }
        let mut leaves = vec![];
        for ty in y - h - 5..=y {
            for tx in x - 6..=x + 6 {
                // The crown goes with its own trunk even where it touches a neighbour's.
                let nearer = |c: i32| (c - tx).abs() < (x - tx).abs();
                let other = (tx - 3..=tx + 3)
                    .any(|c| nearer(c) && (-3..=4).any(|dy| self.world.get(c, ty + dy) == tile::TRUNK));
                if self.world.get(tx, ty) == tile::LEAVES && (!self.world.leaf_held(tx, ty) || !other) {
                    self.world.put(tx, ty, tile::AIR);
                    self.unmark((tx, ty));
                    leaves.push((tx - x, y - ty));
                }
            }
        }
        let at = vec2(x as f32 + 0.5, y as f32 + 0.8);
        let dir = if from <= at.x { 1.0 } else { -1.0 };
        let climate = self.world.climate_at(x);
        self.ext.felled += 1;
        self.ext.trees.push(Falling { at, h, dir, ang: 0.03, vel: 0.0, leaves, climate, struck: vec![] });
        self.fx_at(Sfx::TreeCrack, at);
        self.fx.push(Fx::Shake(0.12));
    }

    /// A copy of the world that is not stepped (a player's, see `net::remote`) swings its
    /// falling trees on its own, the same way, between the server's word on which are falling,
    /// and holds them where they land until the server says they are down.
    pub fn trees_sway(&mut self) {
        for t in &mut self.ext.trees {
            let hit = (2..=t.h + 1).any(|k| {
                let p = t.point(0.0, k as f32);
                self.world.solid(p.x.floor() as i32, p.y.floor() as i32)
            });
            if hit && t.ang > 0.25 || t.ang > 2.4 {
                continue;
            }
            t.vel += (0.10 + 3.4 * t.ang.sin()) * DT;
            t.ang += t.vel * DT;
        }
    }

    pub(super) fn trees_tick(&mut self) {
        let mut down = vec![];
        for (i, t) in self.ext.trees.iter_mut().enumerate() {
            t.vel += (0.10 + 3.4 * t.ang.sin()) * DT;
            t.ang += t.vel * DT;
            let hit = (2..=t.h + 1).any(|k| {
                let p = t.point(0.0, k as f32);
                self.world.solid(p.x.floor() as i32, p.y.floor() as i32)
            });
            if hit && t.ang > 0.25 || t.ang > 2.4 {
                down.push(i);
            }
        }
        for i in 0..self.ext.trees.len() {
            self.tree_hits(i);
        }
        for i in down.into_iter().rev() {
            let t = self.ext.trees.remove(i);
            self.tree_lands(&t);
        }
    }

    /// Anyone under the trunk learns to stand elsewhere.
    fn tree_hits(&mut self, i: usize) {
        let t = self.ext.trees[i].clone();
        if t.vel < 0.8 {
            return;
        }
        let near = |b: &super::body::Body| (2..=t.h).any(|k| b.dist_to_box(t.point(0.0, k as f32)) < 0.35);
        let mut struck = vec![];
        // Players are struck once each: 0 for the first Lantern, 1 + i for guest i.
        for who in self.persons() {
            let mark = who.map_or(0, |i| u32::MAX - i as u32);
            if !t.struck.contains(&mark) {
                let hit = self.as_person(who, |g| {
                    let hit = near(&g.player.body);
                    if hit {
                        g.hurt_player(18.0, t.at, "Did not shout \"timber\".");
                    }
                    hit
                });
                if hit {
                    struck.push(mark);
                }
            }
        }
        for k in 0..self.kin.len() {
            let id = self.kin[k].id;
            if !t.struck.contains(&id) && near(&self.kin[k].body) {
                struck.push(id);
                self.hurt_kin(k, 9.0, "Stood under a falling tree.");
            }
        }
        for k in 0..self.mobs.len() {
            let id = self.mobs[k].id;
            if !t.struck.contains(&id) && near(&self.mobs[k].body) {
                struck.push(id);
                self.hurt_mob(k, 45.0, t.at, 9.0, true);
            }
        }
        self.ext.trees[i].struck.extend(struck);
    }

    fn tree_lands(&mut self, t: &Falling) {
        let mid = t.point(0.0, t.h as f32 * 0.6);
        self.fx_at(Sfx::TreeFall, mid);
        self.fx.push(Fx::Shake(0.25 + t.h as f32 * 0.03));
        self.noise(mid, 0.6, true);
        // Never leave timber inside the ground.
        let free = |g: &Game, p: Vec2| {
            let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
            let y = (0..8).map(|d| y - d).find(|y| !g.world.solid(x, *y)).unwrap_or(y - 8);
            tile_center(x, y)
        };
        // The crown's thin wood is not worth carrying: two logs in three, all of it in autumn.
        let part = self.logs_in_three();
        for k in (1..=t.h).filter(|k| k % 3 < part) {
            let p = free(self, t.point(0.0, k as f32));
            self.drop_item(p, item::WOOD, 1);
            self.fx.push(Fx::Burst { at: p, color: [150, 112, 74], n: 4, up: 1.5 });
        }
        // Bark strips into fibre.
        self.drop_item(free(self, t.point(0.0, 1.0)), item::FIBER, BARK);
        for (n, (dx, dy)) in t.leaves.iter().enumerate() {
            let p = t.point(*dx as f32, *dy as f32);
            if n % 2 == 0 {
                let color = super::worldgen::leaf_color(t.climate);
                self.fx.push(Fx::Burst { at: p, color, n: 5, up: 1.0 });
            }
        }
        // A torch's worth of resin, now and then.
        if self.rng.chance(0.5) {
            let p = free(self, t.point(0.0, 1.0));
            self.drop_item(p, item::RESIN, 1);
        }
        if !t.leaves.is_empty() && self.rng.chance(0.6) {
            let p = free(self, t.point(0.0, t.h as f32));
            self.drop_item(p, item::SAPLING, 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::worldgen::grow_tree;

    #[test]
    fn a_tree_falls_whole_away_from_the_axe_and_gives_its_wood() {
        let mut g = Game::new(5);
        g.kin.clear();
        let (hx, hy) = g.world.hearth;
        let x = hx + 5;
        for tx in hx - 11..=hx + 11 {
            for y in hy - 14..=hy {
                g.world.put(tx, y, tile::AIR);
            }
        }
        grow_tree(&mut g.world, x, hy, 7);
        g.drops.clear();
        g.break_tile(x, hy, 0, true);
        assert_eq!(g.ext.trees.len(), 1);
        assert_eq!(g.world.get(x, hy), tile::STUMP);
        assert_eq!(g.world.meta(x, hy), 7, "the stump knows how tall its tree was");
        assert!((hy - 10..hy).all(|ty| g.world.get(x, ty) != tile::TRUNK));
        let mut ticks = 0;
        while !g.ext.trees.is_empty() {
            g.trees_tick();
            ticks += 1;
            assert!(ticks < 600, "the tree hangs in the air");
        }
        assert!((60..400).contains(&ticks), "fell in {ticks} ticks");
        let wood: u32 = g.drops.iter().filter(|d| d.id == item::WOOD).map(|d| d.n).sum();
        assert_eq!(wood, 5);
        assert!(g.drops.iter().filter(|d| d.id == item::WOOD).all(|d| d.body.pos.x > x as f32));
    }
}
