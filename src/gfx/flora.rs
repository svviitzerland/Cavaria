//! Trees: painted bark, roots, branches and leaf clusters per climate, how they sway in the wind,
//! and how a felled tree topples about its cut.
use super::atlas::Spr;
use super::camera::PX;
use super::canvas::{Canvas, Rgb, mix, ramp};
use super::renderer::Look;
use super::scene::Frame;
use crate::sim::db::{TileId, tile};
use crate::sim::game::Game;
use crate::sim::rng::hash2;
use crate::sim::trees::Falling;
use crate::sim::world::World;
use glam::{Vec2, vec2};

/// Bark widths step down by one pixel per stage from the root to the crown.
pub const TAPER: usize = 6;
/// Countries with trees of their own.
const LANDS: usize = super::terrain::LANDS as usize;

#[derive(Default)]
pub struct FloraArt {
    /// Climate, taper stage, variant. 16 x 16, trunk centred.
    pub bark: [[[Spr; 2]; TAPER]; LANDS],
    /// Root flare drawn over the lowest trunk tile. 32 x 8.
    /// By climate, variant, and which sides have level ground to spread on (bit 0 west, bit 1 east).
    pub roots: [[[Spr; 4]; 2]; LANDS],
    /// A limb growing right from the trunk; flipped for the left. 16 x 12.
    pub branch: [[Spr; 2]; LANDS],
    /// Leaf clusters: 0..4 inside the crown, 4..8 along its top. 30 x 30.
    pub leaves: [[Spr; 8]; LANDS],
    /// 18 x 12, bottom on the tile floor.
    pub stump: [Spr; LANDS],
}

impl FloraArt {
    pub fn build(add: &mut dyn FnMut(&Canvas) -> Spr) -> Self {
        let mut f = FloraArt::default();
        for c in 0..LANDS as u8 {
            let ci = c as usize;
            for s in 0..TAPER {
                for v in 0..2 {
                    f.bark[ci][s][v] = add(&bark(c, s as i32, v as i32));
                }
            }
            for v in 0..2 {
                for m in 0..4 {
                    f.roots[ci][v][m] = add(&roots(c, v as i32, m as u8));
                }
                f.branch[ci][v] = add(&branch(c, v as i32));
            }
            for v in 0..8 {
                f.leaves[ci][v] = add(&leaf_cluster(c, v as i32 % 4, v >= 4));
            }
            f.stump[ci] = add(&stump(c));
        }
        f
    }
}

fn bark_color(climate: u8) -> Rgb {
    match climate {
        1 => [92, 70, 62],
        2 => [124, 84, 58],
        3 => [146, 114, 78],
        4 => [128, 104, 108],
        5 => [96, 88, 66],
        6 => [92, 82, 84],
        7 => [62, 54, 62],
        _ => [112, 80, 56],
    }
}

/// One trunk tile: a slightly tapering cylinder with fissured bark, lit from the upper left.
pub fn bark(climate: u8, stage: i32, v: i32) -> Canvas {
    let base = bark_color(climate);
    let tones = ramp(base);
    let mut c = Canvas::new(16, 16);
    let wb = 11.0 - stage as f32;
    let wt = wb - 1.0;
    for y in 0..16 {
        let wy = wt + (wb - wt) * (y as f32 / 15.0);
        let half = wy * 0.5;
        for x in 0..16 {
            let u = (x as f32 + 0.5 - 8.0) / half;
            if u.abs() > 1.0 {
                continue;
            }
            // Fissures wander down the trunk; ridges between them catch the light.
            let mut fissure = false;
            for j in 0..3 {
                let jit = (hash2(v * 7 + j, (y + v * 5) / 4) % 3) as f32 - 1.0;
                let uf = -0.62 + j as f32 * 0.6 + jit * 0.5 / half;
                if (u - uf).abs() < 0.55 / half {
                    fissure = true;
                }
            }
            let knot = hash2(v + i32::from(climate) * 3, y / 3).is_multiple_of(11) && (u + 0.2).abs() < 0.3;
            let tone = if u > 0.72 {
                0
            } else if fissure || knot {
                1
            } else if u < -0.35 && u > -0.85 {
                3
            } else {
                2
            };
            let mut col = tones[tone];
            if climate == 1 && u < -0.6 && hash2(x + v, y).is_multiple_of(4) {
                col = mix(col, [220, 230, 240], 0.5); // frost on the lit side
            }
            c.px(x, y, col);
            let i = (y * 16 + x) as usize;
            c.z[i] = (1.0 - u * u).max(0.0).sqrt() * 2.6;
        }
    }
    c
}

/// Root flare spreading into the ground: the trunk's foot, 32 x 8, ground line at y = 7.
/// Roots only reach a side where there is level ground to grip (`sides`: bit 0 west, bit 1
/// east); over a ledge or a step the foot stays within the trunk's own tile.
pub fn roots(climate: u8, v: i32, sides: u8) -> Canvas {
    let base = bark_color(climate);
    let mut c = Canvas::new(32, 8);
    c.poly(&[(10.5, 0.0), (21.5, 0.0), (24.0, 6.0), (27.0, 8.0), (5.0, 8.0), (8.0, 6.0)], base);
    let reach = [(3.0 + (v % 2) as f32, 8.0), (29.0 - (v % 2) as f32, 8.0)];
    c.line((12.0, 3.0), reach[0], 2.6, base).line((20.0, 3.0), reach[1], 2.6, base);
    if v == 1 {
        c.line((15.0, 4.0), (11.0, 8.0), 2.2, base);
    }
    for y in 0..8 {
        for x in 0..32 {
            let west = x < 9 && sides & 1 == 0;
            let east = x > 22 && sides & 2 == 0;
            if west || east {
                c.erase(x, y);
            }
        }
    }
    c.finish(1.4, true)
}

/// A limb with a small tuft of the climate's leaves at its tip.
pub fn branch(climate: u8, v: i32) -> Canvas {
    let base = bark_color(climate);
    let mut c = Canvas::new(16, 12);
    let tip = (12.0, 2.0 + v as f32);
    c.line((0.0, 10.5), (7.0, 6.0), 2.4, base).line((6.5, 6.3), tip, 1.5, base);
    if v == 0 {
        c.line((6.0, 6.5), (9.5, 8.5), 1.1, base);
    }
    let leaf = leaf_tones(climate)[1];
    if climate != 1 {
        c.oval(tip.0 + 0.5, tip.1 + 0.5, 2.4, 1.6, leaf);
        c.oval(tip.0 - 1.5, tip.1 + 1.5, 1.8, 1.2, leaf);
    }
    c.finish(1.0, true)
}

pub fn stump(climate: u8) -> Canvas {
    let base = bark_color(climate);
    let mut c = Canvas::new(18, 12);
    c.poly(&[(4.0, 4.0), (14.0, 4.0), (15.0, 10.0), (17.0, 12.0), (1.0, 12.0), (3.0, 10.0)], base);
    c.oval(9.0, 4.0, 5.0, 1.8, [206, 168, 112]);
    c.oval(9.0, 4.0, 2.6, 0.9, [168, 126, 80]);
    let mut c = c.finish(1.0, true);
    if climate == 1 {
        for x in 5..14 {
            c.px(x, 2, [232, 238, 248]);
        }
    }
    c
}

/// Dark, mid, light and highlight tones for a climate's foliage.
fn leaf_tones(climate: u8) -> [Rgb; 4] {
    match climate {
        1 => [[30, 62, 62], [46, 88, 78], [70, 116, 94], [96, 140, 108]],
        2 => [[150, 50, 40], [208, 104, 46], [236, 160, 64], [250, 212, 120]],
        3 => [[86, 98, 56], [120, 136, 76], [156, 166, 96], [196, 198, 130]],
        // Heather, willow, dark pine, and what the ash has left.
        4 => [[104, 60, 104], [146, 88, 138], [190, 126, 172], [230, 178, 204]],
        5 => [[58, 78, 46], [90, 112, 56], [132, 150, 72], [182, 188, 104]],
        6 => [[34, 66, 62], [50, 92, 78], [78, 122, 96], [124, 160, 120]],
        7 => [[62, 44, 48], [96, 62, 56], [150, 84, 58], [214, 126, 70]],
        _ => [[44, 92, 58], [72, 132, 66], [116, 170, 78], [170, 206, 104]],
    }
}

/// A clump of foliage made of overlapping tufts, each lit from the upper left; larger than its
/// tile so neighbours melt together. Snow country grows drooping fir tiers capped with snow.
pub fn leaf_cluster(climate: u8, v: i32, top: bool) -> Canvas {
    let t = leaf_tones(climate);
    let h = |k: i32| hash2(v * 31 + k + i32::from(top) * 500, 17 + i32::from(climate));
    let mut c = Canvas::new(30, 30);
    if climate == 1 {
        let snow: Rgb = [228, 236, 246];
        let shade: Rgb = [168, 186, 212];
        for s in 0..2 {
            let by = 15.0 + s as f32 * 9.0;
            let w = 11.0 + s as f32 * 2.0 + (h(s) % 3) as f32;
            c.poly(&[(15.0, by - 12.0), (15.0 + w, by), (15.0 - w, by)], t[1]);
            c.poly(&[(15.0, by - 9.0), (15.0 + w - 2.0, by), (15.0 + 1.0, by)], t[0]);
        }
        // Snow rests on the upper edges of each tier.
        let src = c.rgba.clone();
        let solid =
            |x: i32, y: i32| x >= 0 && y >= 0 && x < 30 && y < 30 && src[(y * 30 + x) as usize][3] > 0;
        for y in 0..30 {
            for x in 0..30 {
                if !solid(x, y) {
                    continue;
                }
                let depth = (1..=3).take_while(|d| solid(x, y - d)).count();
                let thick = if top { 2 } else { 1 } + (hash2(x + v, 3) % 2) as usize;
                if depth < thick {
                    c.px(x, y, if x > 15 + (y % 3) { shade } else { snow });
                } else if (y + x / 3 + v) % 4 == 0 {
                    c.px(x, y, t[2]);
                }
            }
        }
        // Ragged needle tips along the lower edges.
        for y in 1..30 {
            for x in 0..30 {
                if solid(x, y) && !solid(x, y + 1) && hash2(x * 3 + v, y).is_multiple_of(2) {
                    c.erase(x, y);
                }
            }
        }
    } else {
        // One cohesive mass with a leafy edge, then small leaf strokes: shadow low on the
        // right, light high on the left, so neighbouring clumps read as a single crown.
        let mass = |x: f32, y: f32| {
            let n = (hash2(x as i32 + v * 13, y as i32 + 77) % 100) as f32 * 0.01;
            let (dx, dy) = (x - 15.0, (y - 15.5) * 1.08);
            (dx * dx + dy * dy).sqrt() < 11.0 + n * 2.2
        };
        // Autumn crowns are orange with red and gold leaves through them.
        let dab: [Rgb; 2] = match climate {
            2 => [[176, 56, 42], [246, 196, 86]],
            _ => [t[0], t[2]],
        };
        for y in 0..30 {
            for x in 0..30 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                if !mass(fx, fy) {
                    continue;
                }
                let lean = (fx - 15.0) * 0.55 + (fy - 15.0);
                let tone = if lean > 10.0 {
                    t[0]
                } else if lean < -10.5 {
                    t[2]
                } else {
                    t[1]
                };
                c.px(x, y, tone);
            }
        }
        for k in 0..80 {
            let (x, y) = ((h(k) % 26) as i32 + 2, (h(k + 100) % 26) as i32 + 2);
            if !mass(x as f32 + 0.5, y as f32 + 0.5) {
                continue;
            }
            let lean = (x as f32 - 15.0) * 0.55 + (y as f32 - 15.0);
            let high = lean < -1.0;
            let col = match (climate, k % 5) {
                (2, 0) => dab[0],
                (2, 1) => dab[1],
                _ if high && (top || k % 3 == 0) => t[3],
                _ if high => t[2],
                _ => t[0],
            };
            c.px(x, y, col);
            c.px(x + 1, y, col);
            if k % 2 == 0 {
                c.px(x, y + 1, if high { t[1] } else { t[0] });
            }
        }
        if top {
            // The sunlit rim along the top of the crown.
            for x in 0..30 {
                if let Some(y) = (0..30).find(|&y| mass(x as f32 + 0.5, y as f32 + 0.5)) {
                    if x < 22 {
                        c.px(x, y, t[3]);
                    }
                    c.px(x, y + 1, t[2]);
                }
            }
        }
    }
    // A shallow dome so the clump answers the light.
    let src = c.rgba.clone();
    for y in 0..30 {
        for x in 0..30 {
            let i = (y * 30 + x) as usize;
            if src[i][3] == 0 {
                continue;
            }
            let mut d = 4;
            for r in 1..4 {
                let open = [(r, 0), (-r, 0), (0, r), (0, -r)].iter().any(|(a, b)| {
                    let (p, q) = (x + a, y + b);
                    p < 0 || q < 0 || p >= 30 || q >= 30 || src[(q * 30 + p) as usize][3] == 0
                });
                if open {
                    d = r;
                    break;
                }
            }
            c.z[i] = d as f32 * 0.55;
        }
    }
    c
}

/// Where a tree's trunk stands: its base tile and height, found from any trunk tile.
fn trunk_of(w: &World, x: i32, y: i32) -> (i32, i32) {
    let base = (0..40).map(|d| y + d).take_while(|&yy| w.get(x, yy) == tile::TRUNK).last().unwrap_or(y);
    let h = (0..40).take_while(|d| w.get(x, base - d) == tile::TRUNK).count() as i32;
    (base, h.max(1))
}

/// The trunk nearest a leaf tile, as (x, base, height).
fn tree_of_leaf(w: &World, x: i32, y: i32) -> Option<(i32, i32, i32)> {
    for dy in 0..=5 {
        for dx in [0, -1, 1, -2, 2, -3, 3] {
            if w.get(x + dx, y + dy) == tile::TRUNK {
                let (b, h) = trunk_of(w, x + dx, y + dy);
                return Some((x + dx, b, h));
            }
        }
    }
    None
}

fn stage(k: i32, h: i32) -> usize {
    ((k * TAPER as i32) / h.max(1)).clamp(0, TAPER as i32 - 1) as usize
}

impl Frame {
    /// Pixels the top of a tree of height `h` standing at `x` leans this frame.
    fn sway(&self, x: i32, h: i32, time: f32) -> f32 {
        let wind = self.wind;
        let gust = (time * 0.6 + x as f32 * 0.11).sin() * 0.5 + 0.5;
        let s = (time * 1.3 + x as f32 * 0.71).sin() * (0.45 + wind.abs() * 1.4) + wind * (1.0 + gust * 2.0);
        s * (h as f32 / 8.0).min(1.4)
    }

    /// Trunks, roots, branches and stumps, drawn in the object pass. Leaves come later in `crowns`.
    pub(super) fn tree_part(&mut self, w: &World, fl: &FloraArt, x: i32, y: i32, t: TileId, time: f32) {
        let climate = (w.climate_at(x) as usize).min(LANDS - 1);
        let floor = (y + 1) as f32 * PX;
        let cx = x as f32 * PX + 8.0;
        if t == tile::STUMP {
            let s = fl.stump[climate];
            self.world.rect(s, cx - 9.0, floor - 12.0 + 1.0, 18.0, 12.0, Look::default());
            return;
        }
        if t != tile::TRUNK {
            return;
        }
        let (base, h) = trunk_of(w, x, y);
        let k = base - y;
        let s = self.sway(x, h, time);
        let f = (k as f32 + 0.5) / h as f32;
        let dx = (s * f * f).round();
        let rot = 2.0 * s * f / (h as f32 * PX);
        let v = (hash2(x, y) % 2) as usize;
        let st = stage(k, h);
        self.world.at(
            fl.bark[climate][st][v],
            vec2(cx + dx, floor - 8.0),
            Look { rot, ..Default::default() },
        );
        if k == 0 && w.get(x, y + 1) != tile::STUMP {
            // Spread only onto level ground beside the trunk: never out over a drop or into a step.
            let level = |dx: i32| w.solid(x + dx, y + 1) && !w.solid(x + dx, y);
            let sides = usize::from(level(-1)) | usize::from(level(1)) << 1;
            let r = fl.roots[climate][(hash2(x, 7) % 2) as usize][sides];
            self.world.rect(r, cx - 16.0, floor - 7.0, 32.0, 8.0, Look::default());
        }
        if let Some((right, spr)) = Self::branch_at(fl, x, y, k, h, climate) {
            let half = (11.0 - st as f32) * 0.5;
            let bx = if right { cx + dx + half - 1.0 } else { cx + dx - half + 1.0 - 16.0 };
            self.world.rect(
                spr,
                bx,
                y as f32 * PX - 1.0,
                16.0,
                12.0,
                Look { flip: !right, ..Default::default() },
            );
        }
    }

    fn branch_at(fl: &FloraArt, x: i32, y: i32, k: i32, h: i32, climate: usize) -> Option<(bool, Spr)> {
        let hh = hash2(x * 5, y);
        (k >= 2 && k < h - 3 && hh.is_multiple_of(4))
            .then(|| (hh & 16 == 0, fl.branch[climate][(hh >> 5 & 1) as usize]))
    }

    /// Leaf clusters over every trunk, after the object pass so crowns cover their trunks.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn crowns(&mut self, w: &World, fl: &FloraArt, x0: i32, y0: i32, nx: i32, ny: i32, time: f32) {
        for y in y0 - 1..y0 + ny + 2 {
            for x in x0 - 2..x0 + nx + 2 {
                if w.get(x, y) != tile::LEAVES {
                    continue;
                }
                let climate = (w.climate_at(x) as usize).min(LANDS - 1);
                let (dx, rot) = match tree_of_leaf(w, x, y) {
                    Some((tx, base, h)) => {
                        let s = self.sway(tx, h, time);
                        let f = ((base - y) as f32 + 0.5) / h as f32;
                        ((s * f * f).round(), 2.0 * s / (h as f32 * PX) * 0.6)
                    }
                    None => (self.sway(x, 6, time).round(), 0.0),
                };
                let top = w.get(x, y - 1) != tile::LEAVES;
                let bottom = w.get(x, y + 1) != tile::LEAVES;
                let hh = hash2(x, y) as usize;
                let s = fl.leaves[climate][hh % 4 + if top { 4 } else { 0 }];
                let shade = if bottom && !top {
                    214
                } else if top {
                    255
                } else {
                    238
                };
                let look = Look { flip: hh & 8 == 8, rot, ..Look::tint([shade; 3]) };
                self.world.at(s, vec2(x as f32 * PX + 8.0 + dx, (y + 1) as f32 * PX - 8.0), look);
            }
        }
    }

    /// Trees on their way down: trunk, branches and crown turn together about the cut.
    pub(super) fn falling(&mut self, g: &Game, fl: &FloraArt, time: f32) {
        for t in &g.ext.trees {
            self.felled(g, fl, t, time);
        }
    }

    fn felled(&mut self, g: &Game, fl: &FloraArt, t: &Falling, time: f32) {
        let climate = (t.climate as usize).min(LANDS - 1);
        let (x, base) = (t.at.x.floor() as i32, t.at.y.floor() as i32);
        // Before it goes, the trunk creaks and shivers on what is left of its hinge.
        let pre = (1.0 - t.ang / 0.14).clamp(0.0, 1.0);
        let shiver = ((time * 53.0).sin() * 0.6 + (time * 31.0).sin() * 0.4) * 0.022 * pre;
        let a = t.ang * t.dir + shiver;
        let (sn, cs) = a.sin_cos();
        let at = |side: f32, up: f32| (t.at + vec2(sn * up + cs * side, -cs * up + sn * side)) * PX;
        let stumped = g.world.get(x, base) == tile::STUMP;
        let look = Look { rot: a, ..Default::default() };
        let mut quads = vec![];
        for k in 0..t.h {
            let st = stage(k, t.h);
            let v = (hash2(x, base - k) % 2) as usize;
            let spr = fl.bark[climate][st][v];
            if k == 0 && stumped {
                // Only the part above the cut leaves with the tree.
                quads.push((spr.sub(0, 0, 16, 8), at(0.0, 0.55), 16.0, 8.0, look));
            } else {
                quads.push((spr, at(0.0, k as f32 + 0.3), 16.0, 16.0, look));
            }
            if let Some((right, b)) = Self::branch_at(fl, x, base - k, k, t.h, climate) {
                let half = (11.0 - st as f32) * 0.5;
                let side = if right { half - 1.0 + 8.0 } else { -(half - 1.0 + 8.0) };
                let c = at(side / PX, k as f32 + 0.3 + 3.0 / PX);
                quads.push((b, c, 16.0, 12.0, Look { flip: !right, ..look }));
            }
        }
        for &(dx, dy) in &t.leaves {
            let top = !t.leaves.contains(&(dx, dy + 1));
            let bottom = !t.leaves.contains(&(dx, dy - 1));
            let hh = hash2(x + dx, base - dy) as usize;
            let s = fl.leaves[climate][hh % 4 + if top { 4 } else { 0 }];
            let shade = if bottom && !top {
                214
            } else if top {
                255
            } else {
                238
            };
            let c = at(dx as f32, dy as f32 + 0.3);
            quads.push((s, c, 30.0, 30.0, Look { flip: hh & 8 == 8, rot: a, ..Look::tint([shade; 3]) }));
        }
        for (s, c, w, h, l) in quads {
            let c: Vec2 = c.round();
            self.world.rect(s, c.x - w * 0.5, c.y - h * 0.5, w, h, l);
        }
    }
}
