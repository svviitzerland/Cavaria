//! How a tree grows: a stem, boughs that reach for the light, and clumps of leaves on them. The leaf tiles say where
//! its crown may be. Dice belong to each part and lengths go with the height, so a tree that grows stays itself.
use super::kinds::{Crown, Floors, Habit};
use crate::sim::rng::Rng;
use glam::{Vec2, Vec3, vec2, vec3};
use std::f32::consts::{PI, TAU};

/// Art pixels of a tile.
pub const TILE: f32 = 16.0;

/// Dice for one part of a tree.
pub fn dice(seed: u32, part: u32) -> Rng {
    Rng::new(u64::from(seed) << 32 | u64::from(part))
}
/// From -1 to 1, most often near 0.
pub fn swing(r: &mut Rng) -> f32 {
    r.f() + r.f() - 1.0
}

/// A clump of leaves: right, up and towards us from the foot of the tree, and the middle of its bough.
#[derive(Clone, Copy, Debug)]
pub struct Clump {
    pub at: Vec3,
    pub r: f32,
    pub bough: Vec3,
    /// Its number in the tree, for its dice.
    pub id: u32,
    /// Whether the leaf tile it belongs to is there.
    pub there: bool,
}

/// A joint of the wood: which one it grows from, how far it is from the ground along the wood, how much it carries.
#[derive(Clone, Copy, Debug)]
pub struct Joint {
    pub at: Vec3,
    pub from: usize,
    pub way: f32,
    pub load: f32,
}

/// A tree without its bark and leaves on.
pub struct Grown {
    /// Joint 0 is the foot, the first `stem` of them are the stem.
    pub wood: Vec<Joint>,
    pub stem: usize,
    /// Every clump there would be with all leaf tiles.
    pub clumps: Vec<Clump>,
    pub mid: Vec3,
    pub half: Vec2,
    /// How far the leaves of one bough reach from its middle.
    pub bough: f32,
    /// Where the leaf tiles begin.
    pub low: f32,
    /// How low its twigs may hang.
    pub floor: Floors,
}

/// The lowest place on a stem where the crown may begin, in art pixels.
const LOWEST: f32 = 4.0;
/// Every tree grows up at this height first and is then drawn out to its own: so it stays the same tree when it grows.
const FIRST: i32 = 8;

impl Grown {
    /// A tree of `h` tiles with these leaf tiles. `cold` are those of a land where firs grow.
    pub fn new(b: &Habit, h: i32, crown: &Crown, cold: bool, seed: u32) -> Self {
        let mut t = Self::first(b, cold, seed);
        t.draw_out(b, h, cold);
        let whole = Crown::whole(cold, h);
        for c in &mut t.clumps {
            c.at = whole.pull(h, c.at, 13.0 - c.r * 0.6);
        }
        t.floor = whole.floors(h);
        let own = t.clumps.len();
        t.fill(b, h, &whole, seed);
        t.branch(b, own, seed);
        for c in &mut t.clumps {
            let (dx, up) = whole.nearest(h, c.at.truncate());
            c.there = crown.has(h, dx, up);
        }
        let strays = t.strays(b, h, crown, &whole, seed);
        t.clumps.extend(strays);
        t
    }
    /// Its stem and boughs at the height where all begin.
    fn first(b: &Habit, cold: bool, seed: u32) -> Self {
        let (half, low, high) = Self::room_at(b, FIRST, cold);
        let wood = stem(b, low, high, seed);
        let mid = vec3(wood[wood.len() - 1].at.x * 0.5, (low + high) * 0.5, 0.0);
        let mut t = Grown {
            stem: wood.len(),
            wood,
            clumps: vec![],
            mid,
            half,
            bough: b.bough * half.x,
            low,
            floor: Floors::default(),
        };
        t.leaf(b, seed);
        t.branch(b, 0, seed);
        t
    }
    /// Half the width and height of the crown of a tree of `h` tiles, and where its leaf tiles begin and end.
    fn room_at(b: &Habit, h: i32, cold: bool) -> (Vec2, f32, f32) {
        let rows = || Crown::whole(cold, h).tiles(h).map(|(_, up)| up);
        let (low, high) =
            (rows().min().unwrap_or(h) as f32 * TILE, (rows().max().unwrap_or(h) + 1) as f32 * TILE);
        let half = vec2((2.2 + h as f32 * 0.13) * TILE, (high - low) * 0.48) + Vec2::from(b.over);
        // The leaves of a stub of a tile or two would begin under the ground. Its stem still grows up.
        (half, low.max(LOWEST), high)
    }
    /// Draws the tree out to its height. Its crown gets wider with it.
    fn draw_out(&mut self, b: &Habit, h: i32, cold: bool) {
        let (half, low, _) = Self::room_at(b, h, cold);
        let (was, k) = (self.low, half / self.half);
        let place = |p: Vec3| {
            let side = 1.0 + (k.x - 1.0) * (p.y / was).clamp(0.0, 1.0);
            let y = if p.y < was { p.y * low / was } else { (p.y - was) * k.y + low };
            vec3(p.x * side, y, p.z * side)
        };
        for j in &mut self.wood {
            j.at = place(j.at);
        }
        for c in &mut self.clumps {
            (c.at, c.bough, c.r) = (place(c.at), place(c.bough), c.r * k.x.powf(0.8));
        }
        (self.mid, self.half, self.low, self.bough) = (place(self.mid), half, low, self.bough * k.x);
    }

    /// Boughs in the shape of the crown, clumps of leaves over each of them.
    fn leaf(&mut self, b: &Habit, seed: u32) {
        let mut r = dice(seed, 1);
        let n = r.range(b.boughs.0, b.boughs.1).round() as i32;
        let turn = r.range(0.0, TAU);
        let up = 0.5f32.ln() / b.waist.ln();
        let girth = |t: f32| (PI * t.clamp(0.0, 1.0).powf(up)).sin().max(0.0).powf(b.point);
        for k in 0..n {
            // Boughs stand round the stem like the leaves of a stalk, from below to the top.
            let mut r = dice(seed, 100 + k as u32);
            let t = ((k as f32 + r.range(0.1, 0.9)) / n as f32).powf(0.9);
            let a = turn + k as f32 * 2.4 + swing(&mut r) * 0.5;
            let size = self.bough * r.range(0.72, 1.18) * lerp(1.0, 0.8, t);
            let reach =
                (self.half.x * girth(lerp(0.10, 0.95, t)) - size * 0.55).max(0.0) * r.range(0.74, 1.10);
            let y = self.mid.y + self.half.y * lerp(b.span.0, b.span.1, t);
            let mid = vec3(self.mid.x + a.cos() * reach, y, a.sin() * reach * 0.85);
            let full = size / self.bough;
            let many = (b.clumps * full * full * r.range(0.8, 1.2)).round().max(3.0) as i32;
            for _ in 0..many {
                for _ in 0..4 {
                    let (a, y) = (r.range(0.0, TAU), r.range(-0.55, 1.0));
                    let q = (1.0 - y * y).sqrt();
                    let far = size * r.range(0.55, 1.0);
                    let at = mid + vec3(a.cos() * q, y * 0.72, a.sin() * q) * far;
                    let r = b.clump * r.range(0.72, 1.22);
                    if self.room(at, r, 0.62) {
                        self.add(at, r, mid);
                        break;
                    }
                }
            }
        }
    }
    fn add(&mut self, at: Vec3, r: f32, bough: Vec3) {
        self.clumps.push(Clump { at, r, bough, id: self.clumps.len() as u32, there: true });
    }
    /// Clumps keep their distance: each wants its own light.
    fn room(&self, at: Vec3, r: f32, near: f32) -> bool {
        self.clumps.iter().all(|c| c.at.distance(at) > (c.r + r) * near)
    }
    /// Sees to it that every leaf tile has leaves.
    fn fill(&mut self, b: &Habit, h: i32, whole: &Crown, seed: u32) {
        for (dx, up) in whole.tiles(h) {
            let mut r = dice(seed, 300 + ((up - h + 5) * 9 + dx + 4) as u32);
            let low = vec2(dx as f32 - 0.5, up as f32) * TILE;
            for _ in 0..5 {
                if self.cover(low, b.flat) >= b.cover {
                    break;
                }
                let at = low + vec2(r.range(0.2, 0.8), r.range(0.2, 0.8)) * TILE;
                let at = at.extend(swing(&mut r) * self.half.x * 0.35);
                let near = |c: &Clump| c.at.distance(at);
                let bough = self.clumps.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
                let bough = bough.map_or(self.mid, |c| c.bough);
                self.add(at, b.clump * r.range(0.72, 1.1), bough);
            }
        }
    }
    /// How much of the tile with this lower left corner has a clump over it.
    fn cover(&self, low: Vec2, flat: f32) -> f32 {
        let over = |k: i32| {
            let p = low + vec2((k % 4) as f32 + 0.5, (k / 4) as f32 + 0.5) * TILE / 4.0;
            self.clumps.iter().any(|c| {
                let d = (p - c.at.truncate()) / vec2(c.r, c.r * flat);
                d.length_squared() < 0.9
            })
        };
        (0..16).filter(|k| over(*k)).count() as f32 / 16.0
    }
    /// Leaves on tiles that do not belong to the crown the tree would have by itself.
    fn strays(&self, b: &Habit, h: i32, crown: &Crown, whole: &Crown, seed: u32) -> Vec<Clump> {
        let mut all = vec![];
        for (i, (dx, up)) in crown.tiles(h).filter(|(dx, up)| !whole.has(h, *dx, *up)).enumerate() {
            let mut r = dice(seed, 500 + i as u32);
            for k in 0..3u32 {
                let at = vec3(dx as f32 - 0.4 + 0.4 * k as f32, up as f32 + r.range(0.3, 0.7), 0.0) * TILE;
                let bough = at - vec3(0.0, 6.0, 4.0);
                all.push(Clump {
                    at,
                    r: b.clump * r.range(0.8, 1.1),
                    bough,
                    id: 900 + i as u32 * 3 + k,
                    there: true,
                });
            }
        }
        all
    }

    /// Grows the wood out to every clump from the `first` on, the near ones before the far ones.
    fn branch(&mut self, b: &Habit, first: usize, seed: u32) {
        let low = self.wood.iter().position(|j| j.at.y > self.low * b.low).unwrap_or(1).max(1);
        let foot = vec3(self.mid.x, self.low, 0.0);
        let mut order: Vec<usize> = (first..self.clumps.len()).collect();
        let far = |k: &usize| self.clumps[*k].at.distance(foot);
        order.sort_by(|a, b| far(a).total_cmp(&far(b)));
        for k in order {
            let c = self.clumps[k];
            self.reach(c.at, c.r * c.r, b.crook, low, &mut dice(seed, 1000 + k as u32));
        }
    }
    /// Grows a bough to a place from wherever the way is shortest, and lets it carry `load`.
    fn reach(&mut self, goal: Vec3, load: f32, crook: f32, low: usize, r: &mut Rng) {
        let cost = |j: &Joint| {
            let d = goal - j.at;
            // Boughs seldom grow downwards or straight back.
            d.length() + 0.35 * j.way + (-d.y).max(0.0) * 1.6
        };
        let best =
            (low..self.wood.len()).min_by(|a, b| cost(&self.wood[*a]).total_cmp(&cost(&self.wood[*b])));
        let mut from = best.unwrap_or(0);
        let start = self.wood[from].at;
        let d = goal - start;
        let far = d.length();
        let steps = (far / 6.0).ceil().clamp(1.0, 6.0) as i32;
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            // First outwards, then up to the light.
            let rise = d.y * (t * t * 0.5 + t * 0.5) - t * (1.0 - t) * far * 0.10;
            let shake = if k == steps { 0.0 } else { crook * far * 0.12 };
            let at = start + vec3(d.x * t, rise, d.z * t) + vec3(swing(r), swing(r), swing(r)) * shake;
            let way = self.wood[from].way + at.distance(self.wood[from].at);
            self.wood.push(Joint { at, from, way, load: 0.0 });
            from = self.wood.len() - 1;
        }
        while from != 0 {
            self.wood[from].load += load;
            from = self.wood[from].from;
        }
        self.wood[0].load += load;
    }
}

/// The line of the stem. It stands in its column and only leaves it where the crown begins.
fn stem(b: &Habit, bare: f32, high: f32, seed: u32) -> Vec<Joint> {
    let mut r = dice(seed, 0);
    let top = bare + (high - bare) * 1.08 * b.leader;
    let lean = swing(&mut r) * b.lean * TILE;
    let bend = [swing(&mut r), swing(&mut r), r.range(0.0, 1.0)];
    let n = 12;
    let mut all: Vec<Joint> = Vec::new();
    for k in 0..=n {
        let t = k as f32 / n as f32;
        let y = top * t;
        let free = (y / bare).min(1.0) + ((y - bare) / TILE).max(0.0) * 0.5;
        let sway =
            3.4 * b.crook * ((t * PI * 1.3).sin() * bend[0] + (t * PI * 2.6 + bend[2]).sin() * bend[1]);
        let shake = vec3(swing(&mut r), 0.0, swing(&mut r)) * b.crook * 1.3;
        let at = vec3((lean * free + sway) * free.min(1.0), y, 0.0) + shake * t.min(0.5) * 2.0;
        let (from, way) = all.last().map_or((0, 0.0), |j| (all.len() - 1, j.way + at.distance(j.at)));
        all.push(Joint { at, from, way, load: 0.0 });
    }
    all
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::flora::kinds::{Form, TREES};

    #[test]
    fn a_tree_that_grows_stays_itself() {
        for kind in TREES.kinds.iter().filter(|k| k.form == Form::Crown) {
            for seed in 0..6 {
                let boughs = Grown::first(&kind.habit, false, seed).wood.len();
                let at = |h: i32| Grown::new(&kind.habit, h, &Crown::whole(false, h), false, seed);
                let all: Vec<Grown> = (5..=10).map(at).collect();
                for w in all.windows(2) {
                    // Its boughs come first in the wood, then the twigs that fill its leaf tiles.
                    let share = boughs as f32 / w[1].wood.len() as f32;
                    assert!(share > 0.4, "{}: {share} of the wood are boughs", kind.name);
                    let inside = |g: &Grown, p: Vec3| (p - vec3(0.0, g.low, 0.0)) / g.half.x;
                    for (a, b) in
                        w[0].wood.iter().zip(&w[1].wood).take(boughs).filter(|(a, _)| a.at.y > w[0].low)
                    {
                        assert_eq!(a.from, b.from);
                        let d = inside(&w[0], a.at).distance(inside(&w[1], b.at));
                        assert!(d < 0.12, "{}: a bough jumps by {d} of the crown", kind.name);
                    }
                }
            }
        }
    }

    #[test]
    fn the_stem_stands_in_its_column() {
        for kind in &TREES.kinds {
            for seed in 0..30 {
                for h in [5, 8, 10] {
                    let g = Grown::new(&kind.habit, h, &Crown::whole(false, h), false, seed);
                    let off = g.wood[..g.stem]
                        .iter()
                        .filter(|j| j.at.y < g.low)
                        .map(|j| j.at.x.abs())
                        .fold(0.0, f32::max);
                    assert!(off < 13.0, "{} {h}: {off} art pixels off", kind.name);
                }
            }
        }
    }
}
