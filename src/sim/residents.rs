//! Who lives in the water. Small fish are always about: they turn up wherever a line hangs. The big ones are residents.
//! Each water keeps a few, with a weight of their own, and they can be seen passing below. One that is landed is gone,
//! and it takes days until another has grown into its place. One that gets away is still there tomorrow.
//!
//! Under the ice other rules hold (icefish.rs).
use super::db::ItemId;
use super::fishing::{Bait, FishDef, fish_def, surface};
use super::game::Game;
use super::nature::Line;
use super::path::P;
use super::world::World;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Cells of water that hold one big fish, two and three. A puddle holds none.
const ROOM: [usize; 3] = [30, 90, 200];
/// Two casts no further apart than this are into the same water, in columns and rows.
const SAME: (i32, i32) = (30, 10);
/// Days until another big one has grown up.
const GROWS: u32 = 2;
/// Columns to each side a big one swims.
const RANGE: i32 = 26;
/// A big one this near the float notices the bait more easily.
const NEAR: f32 = 5.0;
/// How many waters are remembered. The one not seen for longest goes first.
const KEPT: usize = 60;
/// How far from someone with a rod in hand the water is looked at.
const LOOKS: [i32; 8] = [2, -2, 5, -5, 8, -8, 12, -12];

/// One of the big ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Big {
    pub it: ItemId,
    pub kg: f32,
    pub seed: u32,
}
/// A water and the big ones in it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Water {
    pub at: P,
    pub lava: bool,
    /// How many it has room for.
    pub room: u8,
    pub big: Vec<Big>,
    /// The day the next one has grown.
    pub grows: u32,
}

impl Water {
    fn is(&self, at: Vec2, lava: bool) -> bool {
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        self.lava == lava && (x - self.at.0).abs() <= SAME.0 && (y - self.at.1).abs() <= SAME.1
    }
    /// Where big one `b` is just now, and which way it swims. It goes slowly up and down its water, over the bed.
    pub fn place(&self, w: &World, b: &Big, tick: u64) -> Option<(Vec2, f32)> {
        let top = surface(w, vec2(self.at.0 as f32 + 0.5, self.at.1 as f32 - 1.0))?;
        let row = top.floor() as i32 + 1;
        let wet = |x: i32, y: i32| w.liquid(x, y).0 > 50;
        let reach = |s: i32| (1..=RANGE).take_while(|d| wet(self.at.0 + s * d, row)).count() as f32;
        let mid = self.at.0 as f32 + 0.5;
        let (a, z) = (mid - reach(-1) + 1.0, mid + reach(1) - 1.0);
        if !wet(self.at.0, row) || z - a < 3.0 {
            return None;
        }
        let pace = 0.9 / (z - a);
        let t = tick as f32 / 60.0 * pace + (b.seed % 628) as f32 / 100.0;
        let x = a + (z - a) * (0.5 - 0.5 * t.cos());
        // The bed goes in steps, a fish does not.
        let deep = |x: i32| (0..12).take_while(|d| wet(x, row + d)).count() as f32;
        let (l, part) = ((x - 0.5).floor(), (x - 0.5).fract());
        let deep = deep(l as i32) * (1.0 - part) + deep(l as i32 + 1) * part;
        let share = 0.4 + (b.seed / 628 % 30) as f32 / 100.0;
        Some((vec2(x, row as f32 + deep * share), if t.sin() >= 0.0 { 1.0 } else { -1.0 }))
    }
}

impl Game {
    /// The water at `at`, with its big ones, if it has room for any.
    fn water(&mut self, at: Vec2, lava: bool) -> Option<usize> {
        let k = if let Some(k) = self.ext.waters.iter().position(|w| w.is(at, lava)) {
            k
        } else {
            let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
            let size = self.pool_size(x, y, lava, ROOM[2]);
            let room = ROOM.iter().filter(|r| size >= **r).count() as u8;
            if room == 0 {
                return None;
            }
            if self.ext.waters.len() >= KEPT {
                self.ext.waters.remove(0);
            }
            let mut w = Water { at: (x, y), lava, room, ..Water::default() };
            for _ in 0..room {
                w.big.extend(self.grown(at, lava, room));
            }
            self.ext.waters.push(w);
            self.ext.waters.len() - 1
        };
        let (day, w) = (self.day, &self.ext.waters[k]);
        if w.big.len() < usize::from(w.room) && day >= w.grows {
            let one = self.grown(at, lava, w.room);
            let w = &mut self.ext.waters[k];
            w.big.extend(one);
            w.grows = day + GROWS;
        }
        Some(k)
    }
    /// A big one of a kind that lives there. A small water holds no giants.
    fn grown(&mut self, at: Vec2, lava: bool, room: u8) -> Option<Big> {
        let it = self.swims_in(Line { bobber: at, lava, ..Line::default() });
        let (_, d) = fish_def(it)?;
        let dice = self.ext.life.dice();
        let giant = room > 1 && dice.chance(0.12);
        let (a, z) = if giant { (d.giant, d.max) } else { (d.big, d.giant * 0.98) };
        let f = dice.f();
        Some(Big { it, kg: a + (z - a) * f * f, seed: dice.u32() })
    }

    /// Whoever holds a rod by the water sees who lives there.
    pub(super) fn waters_tick(&mut self) {
        if !self.tick.is_multiple_of(60) || self.rod_power().is_none() {
            return;
        }
        let feet = self.player.body.pos;
        for dx in LOOKS {
            let x = feet.x.floor() as i32 + dx;
            let y = feet.y.floor() as i32;
            let Some(y) = (y - 4..y + 8).find(|y| self.world.liquid(x, *y).0 >= 20) else { continue };
            self.water(vec2(x as f32 + 0.5, y as f32 + 0.5), self.world.liquid(x, y).1);
        }
    }

    /// Does one of the big ones take it this time? Good bait, a good rod, the hour, rain and a float right over its
    /// head all help.
    pub(super) fn big_one(
        &mut self,
        line: Line,
        bait: Option<&Bait>,
    ) -> Option<(usize, &'static FishDef, f32)> {
        let k = self.water(line.bobber, line.lava)?;
        let power = self.rod_power().map_or(1.0, |r| r.1);
        let mut p = 0.16 + bait.map_or(0.0, |b| b.size) * 0.6 + (power - 1.0) * 0.08;
        p += if self.twilight() { 0.1 } else { 0.0 };
        p += if self.ext.nature.weather.rain > 0.3 && self.near_sky() { 0.08 } else { 0.0 };
        let w = &self.ext.waters[k];
        let odds: Vec<f32> = w
            .big
            .iter()
            .map(|b| {
                let near =
                    w.place(&self.world, b, self.tick).is_some_and(|q| q.0.distance(line.bobber) < NEAR);
                let likes = bait.is_some_and(|i| i.fan == b.it);
                p + if near { 0.2 } else { 0.0 } + if likes { 0.2 } else { 0.0 }
            })
            .collect();
        let big = w.big.clone();
        let dice = self.ext.life.dice();
        let b = big.iter().zip(odds).find(|(_, p)| dice.chance(p.min(0.6)))?.0;
        let (n, d) = fish_def(b.it)?;
        Some((n, d, b.kg))
    }
    /// Is there somebody big in this water to take a small one off the hook?
    pub(super) fn holds_big(&self, line: Line) -> bool {
        self.ext.waters.iter().any(|w| w.is(line.bobber, line.lava) && !w.big.is_empty())
    }
    /// A big one came ashore. The water has one less.
    pub(super) fn landed_big(&mut self, line: Line, kg: f32) {
        let day = self.day;
        let Some(w) = self.ext.waters.iter_mut().find(|w| w.is(line.bobber, line.lava)) else { return };
        let off = |b: &Big| (b.kg - kg).abs();
        let Some(k) = (0..w.big.len()).min_by(|a, b| off(&w.big[*a]).total_cmp(&off(&w.big[*b]))) else {
            return;
        };
        w.big.remove(k);
        w.grows = day + GROWS;
    }
}

#[cfg(test)]
mod tests {
    use super::super::fishing::{data, tests::at_the_pond};
    use super::super::life::Dice;
    use super::*;

    fn over_the_pond(seed: u64) -> (Game, Line) {
        let (mut g, x0, top) = at_the_pond(seed);
        g.ext.life.dice = Some(Dice::new(seed));
        let line = Line { bobber: vec2(x0 as f32 + 5.5, top as f32 + 0.2), ..Line::default() };
        (g, line)
    }

    /// Nobody waits half a minute for a small one, whatever the water and the rod.
    #[test]
    fn something_always_bites_before_long() {
        let (mut g, line) = over_the_pond(7);
        for _ in 0..400 {
            let wait = g.bite_wait(line.bobber, false);
            assert!((1.0..13.0).contains(&wait), "{wait} s");
        }
        // A trickle of a stream is water as well.
        let (x, y) = (g.world.hearth.0 + 200, 5);
        g.world.set_liquid(x, y, 40, false);
        assert!(g.bite_wait(vec2(x as f32 + 0.5, y as f32 + 0.5), false) < 13.0);
    }

    /// The big ones are there from the start, are met now and then, and once landed are gone for some days.
    #[test]
    fn the_big_ones_live_in_the_water() {
        let (mut g, line) = over_the_pond(7);
        assert!(!g.holds_big(line));
        let k = g.water(line.bobber, false).expect("no room in the pond");
        let had = g.ext.waters[k].big.clone();
        assert!(!had.is_empty() && had.iter().all(|b| b.kg >= fish_def(b.it).unwrap().1.big));
        for b in &had {
            for t in 0..200 {
                if let Some((p, _)) = g.ext.waters[k].place(&g.world, b, t * 97) {
                    assert!(
                        g.world.liquid(p.x.floor() as i32, p.y.floor() as i32).0 > 0,
                        "out of the water at {p}"
                    );
                }
            }
        }
        let met: Vec<f32> = (0..200).filter_map(|_| g.big_one(line, None)).map(|b| b.2).collect();
        assert!((15..150).contains(&met.len()), "{} of 200 bites", met.len());
        assert!(met.iter().all(|kg| had.iter().any(|b| b.kg == *kg)), "one that does not live there");
        for b in &had {
            g.landed_big(line, b.kg);
        }
        assert!(!g.holds_big(line) && g.big_one(line, None).is_none());
        // Small ones bite as before.
        assert!(g.weigh(&data().fish[0], line, 0.0) > 0.0);
        g.day += GROWS;
        g.water(line.bobber, false);
        assert_eq!(g.ext.waters[k].big.len(), 1, "one grows up at a time");
    }
}
