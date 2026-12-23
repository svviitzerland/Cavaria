//! The snow that lies. It is not terrain: how deep it is in a land is one number (sim/season.rs), and where it lies is
//! worked out for every picture, on the ground, on roofs and on whatever else the sky reaches, less under trees, none
//! under a roof, near a fire or in water. `cover.wgsl` draws it from what `lay` writes into the tile map. Besides: the
//! tracks people leave in it, and the icicles under the edges.
use super::air::smooth;
use super::atlas::{Atlas, Spr};
use super::camera::PX;
use super::canvas::{Canvas, mix};
use super::light::Light;
use super::renderer::Look;
use super::scene::Frame;
use crate::sim::clime::lapse;
use crate::sim::db::{TileId, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::rng::hash2;
use crate::sim::season::LANDS;
use crate::sim::world::World;
use std::collections::BTreeMap;

/// What the second lane of `map.tiles` tells besides lava (255): a cell that snow falls through, and one with a floor,
/// the more the more snow lies on it. `cover.wgsl` reads the same numbers.
const OPEN: u8 = 1;
const FLOOR: u8 = 2;
const MOST: f32 = 118.0;
/// Rows below the level of the ground down to which snow comes into a pit.
const DEEP: i32 = 4;
/// Tiles around a fire that stay clear, and those where the snow is whole again.
const WARM: (f32, f32) = (1.6, 5.0);
/// How much of it a crown keeps back, and a platform.
const CROWN: f32 = 0.6;
const PLANK: f32 = 0.3;
/// The shade under a crown and on level ground, as `shade` counts it.
const UNDER: f32 = 0.5;
pub const LEVEL: f32 = -0.8;
/// Art pixels of the deepest snow, as in `cover.wgsl`.
const DEPTH: f32 = 6.5;

fn holds(t: TileId) -> bool {
    let d = tile_def(t);
    d.solid || d.platform
}
/// Snow on a floor that gets `left` of it. Thin ice has to be seen, and nothing stays on what glows. The snow of the
/// cold lands always has a soft top.
fn takes(floor: TileId, left: f32) -> f32 {
    match floor {
        // The ice brings its own snow, see ice.rs.
        tile::THIN_ICE | tile::LAKE_ICE => 0.0,
        tile::SNOW if left > 0.0 => left.max(0.75),
        t if tile_def(t).light != [0.0; 3] => 0.0,
        _ => left,
    }
}

/// How long the last snow holds out on the ground of a column, from -1 to 1: longest in a hollow, at the foot of a step
/// and high up, where the air is colder.
fn shade(w: &World, x: i32, ground: i32) -> f32 {
    let deeper =
        [-7, -4, -2, 2, 4, 7].map(|d| (ground - w.surface_at(x + d)) as f32).iter().sum::<f32>() / 6.0;
    (LEVEL + deeper * 0.6 + lapse(ground) * 4.0).clamp(-1.0, 1.0)
}
/// How much snow lies at such a place when there is `all` of it on the whole. Deep snow lies everywhere alike.
pub fn left_at(all: f32, shade: f32) -> f32 {
    all.powf(2.0f32.powf(-shade * smooth(0.65, 0.35, all)))
}

/// Writes into the tile map where snow lies. `snow` tells for a column how much there is in the open, 0 to 1, and how
/// bare the trees are: what has no leaves keeps nothing back.
pub fn lay(l: &mut Light, w: &World, snow: impl Fn(i32) -> [f32; 2]) {
    let mut fires = vec![];
    for i in 0..l.w {
        let x = l.x + i;
        let ([all, bare], ground) = (snow(x), w.surface_at(x));
        if all < 0.01 {
            continue;
        }
        // What is left of it on the way down, and whether it gets any sun there.
        let mut left = if l.y <= ground { 1.0f32 } else { 0.0 };
        let mut dark = shade(w, x, ground);
        for y in l.y..(ground + DEEP).min(l.y + l.h - 1) {
            let t = w.get(x, y);
            if holds(t) {
                left *= if tile_def(t).platform { PLANK } else { 0.0 };
                continue;
            }
            match t {
                tile::HEARTH | tile::CAMPFIRE | tile::FORGE | tile::KITCHEN => fires.push((x, y)),
                tile::LEAVES => {
                    left = left.min(CROWN + (1.0 - CROWN) * bare);
                    dark = dark.max(UNDER);
                }
                _ => {}
            }
            let cell = &mut l.map.tiles[((y - l.y) * l.w + i) as usize];
            if cell[0] > 5 || cell[1] == 255 {
                left = 0.0;
                continue;
            }
            let floor = w.get(x, y + 1);
            cell[1] = if holds(floor) {
                FLOOR + (takes(floor, left * left_at(all, dark)) * MOST) as u8
            } else {
                OPEN * u8::from(left > 0.0)
            };
        }
    }
    for (fx, fy) in fires {
        let far = WARM.1 as i32;
        for y in (fy - far).max(l.y)..(fy + far).min(l.y + l.h) {
            for x in (fx - far).max(l.x)..(fx + far + 1).min(l.x + l.w) {
                let cell = &mut l.map.tiles[((y - l.y) * l.w + x - l.x) as usize][1];
                if (FLOOR..=254).contains(cell) {
                    let d = ((x - fx) as f32).hypot((y - fy) as f32);
                    let k = smooth(WARM.0, WARM.1, d);
                    *cell = FLOOR + (f32::from(*cell - FLOOR) * k) as u8;
                }
            }
        }
    }
}
/// Snow on the floor of a cell as `lay` wrote it, 0 to 1.
fn on(l: &Light, x: i32, y: i32) -> f32 {
    let (i, j) = (x - l.x, y - l.y);
    if !(0..l.w).contains(&i) || !(0..l.h).contains(&j) {
        return 0.0;
    }
    match l.map.tiles[(j * l.w + i) as usize][1] {
        v @ FLOOR..=254 => f32::from(v - FLOOR) / MOST,
        _ => 0.0,
    }
}

// ---------------- Tracks ----------------

/// A step in the snow: its middle, the row it stands in, and how far it has filled in again.
struct Step {
    x: f32,
    row: i32,
    filled: f32,
}
/// Seconds until the wind has filled a step, and how much sooner falling snow does it.
const FILLS: f32 = 100.0;
const SOONER: f32 = 5.0;
/// Tiles from one step to the next, and the most steps kept.
const STRIDE: f32 = 0.5;
const KEPT: usize = 600;
/// A cover of a sprite that says: somebody trod here, no snow. `cover.wgsl` knows it.
const TRODDEN: u8 = 26;

/// Where people and creatures have walked through the snow.
#[derive(Default)]
pub struct Tracks {
    steps: Vec<Step>,
    /// Where everyone left their last step.
    last: BTreeMap<(bool, u32), f32>,
}
impl Tracks {
    pub fn tick(&mut self, g: &Game, dt: f32) {
        let w = &g.world;
        let snow = |x: i32| g.ext.year.snow[usize::from(w.climate_at(x)) % LANDS];
        let you = (g.player.dead <= 0.0).then_some(((true, u32::MAX), &g.player.body));
        let kin = g.kin.iter().map(|k| ((true, k.id), &k.body));
        let mobs = g.mobs.iter().map(|m| ((false, m.id), &m.body));
        let mut now = BTreeMap::new();
        for (who, b) in kin.chain(mobs).chain(you) {
            let last = self.last.get(&who).copied().unwrap_or(b.pos.x);
            let gone = (b.pos.x - last).abs();
            let (x, row) = (b.pos.x.floor() as i32, (b.pos.y - 0.3).floor() as i32);
            let treads = b.ground && gone >= STRIDE && holds(w.get(x, row + 1)) && snow(x) > 0.05;
            if treads && gone < 3.0 {
                self.steps.push(Step { x: b.pos.x, row, filled: 0.0 });
            }
            now.insert(who, if gone >= STRIDE { b.pos.x } else { last });
        }
        self.last = now;
        let falls = g.ext.nature.weather.rain * SOONER;
        for s in &mut self.steps {
            s.filled += dt / FILLS * (1.0 + falls);
        }
        self.steps.retain(|s| s.filled < 1.0);
        let many = self.steps.len().saturating_sub(KEPT);
        self.steps.drain(..many);
    }
}

// ---------------- Icicles ----------------

pub const ICICLES: [&str; 6] = ["icicle_0", "icicle_1", "icicle_2", "icicle_3", "icicle_4", "icicle_5"];
/// A row of icicles under one tile: the later ones are longer.
pub fn icicles(name: &str) -> Option<Canvas> {
    let k = ICICLES.iter().position(|p| *p == name)? as i32;
    let long = 3.0 + (k / 2) as f32 * 2.8;
    let mut c = Canvas::new(16, 12);
    let mut x = 1 + (hash2(k, 7) % 3) as i32;
    while x < 15 {
        let h = hash2(x + k * 16, 11);
        let len = (long * (0.35 + (h % 66) as f32 / 100.0)).round() as i32;
        for y in 0..len {
            let tip = y as f32 / len as f32;
            c.px(x, y, mix([226, 240, 252], [150, 190, 224], tip));
            if tip < 0.45 && len > 4 {
                c.px(x + 1, y, [168, 200, 230]);
            }
        }
        x += 2 + (h >> 8 & 3) as i32;
    }
    Some(c)
}

impl Frame {
    /// The steps in the snow, laid before anything else: they only keep the snow away, and whatever stands there
    /// covers them.
    pub(super) fn tracks(&mut self, white: Spr, t: &Tracks) {
        for s in &t.steps {
            let deep = on(&self.light, s.x.floor() as i32, s.row) * DEPTH;
            if deep < 1.0 {
                continue;
            }
            let (floor, x) = ((s.row + 1) as f32 * PX, (s.x * PX).round());
            let look = Look { color: [0, 0, 0, TRODDEN], ..Default::default() };
            // No step is quite like the last one: a wide rim, and a narrow hole that is deeper.
            let own = hash2(x as i32, s.row);
            for (wide, left) in [(4 + own % 2, 0.72), (2 + own / 2 % 2, 0.32 + (own / 4 % 3) as f32 * 0.1)] {
                let bottom = (deep * (left + (1.0 - left) * s.filled)).round();
                let west = x - (wide / 2) as f32 + (own / 16 % 3) as f32 - 1.0;
                self.world.rect(white, west, floor - 10.0, wide as f32, 10.0 - bottom, look);
            }
        }
    }

    /// Icicles under the edges of what carries snow: roofs, platforms, rock that stands out.
    pub(super) fn icicles(
        &mut self,
        w: &World,
        at: &Atlas,
        view: (i32, i32, i32, i32),
        long: impl Fn(i32) -> f32,
    ) {
        let (x0, y0, nx, ny) = view;
        for x in x0..x0 + nx {
            let all = long(x);
            if all < 0.08 {
                continue;
            }
            for y in y0..y0 + ny {
                let free = |dx: i32, dy: i32| !holds(w.get(x + dx, y + dy));
                let edge = holds(w.get(x, y))
                    && free(0, 1)
                    && (free(-1, 0) || free(1, 0) || free(-2, 0) || free(2, 0));
                if !edge || w.liquid(x, y + 1).0 > 0 {
                    continue;
                }
                // Snow on top of it, at most two tiles up.
                let top = (0..3).find(|k| free(0, -k)).map_or(0.0, |k| on(&self.light, x, y - k));
                let k = (top.min(1.0) * 1.4).min(1.0) * all * (0.55 + (hash2(x, y) % 46) as f32 / 100.0);
                if k < 0.12 {
                    continue;
                }
                let set = ((k * 3.0) as usize).min(2) * 2 + (hash2(y, x) & 1) as usize;
                let (px, py) = (x as f32 * PX, (y + 1) as f32 * PX);
                self.world.rect(at.parts[ICICLES[set]], px, py, PX, 12.0, Look::default());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::body::DT;
    use crate::sim::player::Input;
    use glam::vec2;

    /// Level ground around the Hearth with nothing on it, in the depth of winter, and the row people stand in.
    fn plain() -> (Game, i32, i32) {
        let mut g = Game::new(7);
        g.kin.clear();
        g.mobs.clear();
        g.set_date(21.3);
        let (hx, hy) = g.world.hearth;
        for x in hx - 30..=hx + 30 {
            for y in hy - 30..=hy {
                g.world.put(x, y, tile::AIR);
                g.world.put_wall(x, y, tile::AIR);
            }
            g.world.put(x, hy + 1, tile::DIRT);
        }
        (g, hx, hy)
    }
    fn lit(g: &Game, x: i32, y: i32) -> Light {
        let mut l = Light::default();
        l.compute(&g.world, (x - 24, y - 12, 48, 24), [1.0; 3], &[], 0.0);
        lay(&mut l, &g.world, |_| [1.0, 0.0]);
        l
    }

    #[test]
    fn snow_lies_on_roofs_and_not_under_them_nor_by_a_fire() {
        let (mut g, x, y) = plain();
        for k in 4..=9 {
            g.world.put(x + k, y - 4, tile::PLANKS);
        }
        g.world.put(x - 6, y, tile::CAMPFIRE);
        g.world.put(x - 14, y - 5, tile::LEAVES);
        g.world.put(x + 14, y + 1, tile::THIN_ICE);
        let l = lit(&g, x, y);
        assert_eq!(on(&l, x, y), 1.0, "in the open");
        assert_eq!(on(&l, x + 6, y - 5), 1.0, "on the roof");
        assert_eq!(on(&l, x + 6, y), 0.0, "under the roof");
        assert!((on(&l, x - 14, y) - CROWN).abs() < 0.01, "under a tree: {}", on(&l, x - 14, y));
        assert!(on(&l, x - 7, y) == 0.0 && on(&l, x - 9, y) < 0.7, "by the fire");
        assert_eq!(on(&l, x + 14, y), 0.0, "on thin ice");
    }

    #[test]
    fn the_last_snow_holds_out_in_the_shade_and_on_the_heights() {
        let (mut g, x, y) = plain();
        g.world.put(x - 14, y - 5, tile::LEAVES);
        // Level ground with a hollow in it, three tiles deep.
        (-24..=24).for_each(|k| g.world.set_surface(x + k, y + 1));
        for k in 10..=12 {
            (1..=3).for_each(|j| g.world.put(x + k, y + j, tile::AIR));
            g.world.put(x + k, y + 4, tile::DIRT);
            g.world.set_surface(x + k, y + 4);
        }
        let lies = |all: f32| {
            let mut l = Light::default();
            l.compute(&g.world, (x - 24, y - 12, 48, 24), [1.0; 3], &[], 0.0);
            lay(&mut l, &g.world, |_| [all, 1.0]);
            [on(&l, x, y), on(&l, x - 14, y), on(&l, x + 11, y + 3)]
        };
        let [open, crown, hollow] = lies(0.3);
        assert!(open < 0.15 && crown > open * 2.0 && hollow > open * 3.0, "{open} {crown} {hollow}");
        assert!(lies(1.0).iter().all(|v| *v > 0.99), "deep snow lies everywhere alike: {:?}", lies(1.0));
        // The same level ground on a mountain.
        let low = shade(&g.world, x, y + 1);
        (-24..=24).for_each(|k| g.world.set_surface(x + k, -10));
        assert!(shade(&g.world, x, -10) > low + 1.0, "it is colder up there: {low}");
    }

    #[test]
    fn no_snow_lies_deep_in_a_pit_or_in_the_dark() {
        let (mut g, x, y) = plain();
        for k in 1..=9 {
            g.world.put(x + 3, y + k, tile::AIR);
        }
        let l = lit(&g, x, y);
        assert_eq!(on(&l, x + 3, y + 9), 0.0);
        // From below the ground nobody can tell what the sky does.
        let mut l = Light::default();
        l.compute(&g.world, (x - 24, y + 60, 48, 24), [1.0; 3], &[], 0.0);
        lay(&mut l, &g.world, |_| [1.0, 0.0]);
        assert!(l.map.tiles.iter().all(|t| t[1] == 0 || t[1] == 255));
    }

    #[test]
    fn who_walks_leaves_steps_and_the_wind_fills_them_in() {
        let (mut g, x, y) = plain();
        g.ext.year.snow = [1.0; LANDS];
        g.ext.nature.weather.rain = 0.0;
        g.player.teleport(vec2(x as f32 - 8.0, y as f32 + 1.0));
        let mut t = Tracks::default();
        let walk = |g: &mut Game, t: &mut Tracks, x: f32, secs: f32| {
            for _ in 0..(secs / DT) as usize {
                g.step(&Input { x, ..Default::default() });
                t.tick(g, DT);
            }
        };
        walk(&mut g, &mut t, 0.0, 1.0);
        assert!(t.steps.is_empty(), "standing still leaves nothing");
        walk(&mut g, &mut t, 1.0, 1.5);
        let n = t.steps.len();
        assert!(n > 6 && t.steps.iter().all(|s| s.row == y), "{n} steps");
        (0..(FILLS / DT) as usize + 5).for_each(|_| t.tick(&g, DT));
        assert!(t.steps.is_empty(), "they are gone after a while");
        g.ext.year.snow = [0.0; LANDS];
        walk(&mut g, &mut t, 1.0, 1.0);
        assert!(t.steps.is_empty(), "no snow, no steps");
    }
}
