//! What the map shows of the land. Only the regions in view are read, a few each frame, nearest
//! to the middle first, so a colony that has walked for days opens its map as fast as a new one.
use super::lore;
use super::pen::Rgb;
use crate::sim::db::{tile, tile_def};
use crate::sim::game::Game;
use crate::sim::world::{H, R, Rk};
use glam::{Vec2, vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// Time a frame may spend reading land.
const BUDGET: Duration = Duration::from_millis(5);
/// Regions kept read. A view holds about 30 at the most.
const KEPT: usize = 160;

/// One region as the map shows it.
struct Sheet {
    /// Runs of equal colour: x, y, length, colour. Sorted by row.
    runs: Vec<(i32, i32, i32, Rgb)>,
    /// Highest ground seen, `i32::MAX` if none.
    top: i32,
    /// Names of the layers or strata seen here and the middle row of each.
    caves: Vec<(i32, String)>,
}
/// A name on the map.
pub struct Label {
    pub x: i32,
    pub y: i32,
    pub text: String,
    /// A country on the surface, not a cave.
    pub country: bool,
}
#[derive(Default)]
pub struct Chart {
    known: BTreeSet<Rk>,
    sheets: BTreeMap<Rk, Sheet>,
    labels: Vec<Label>,
}

impl Chart {
    /// Starts anew, for a map that has just been opened.
    pub fn open(&mut self, g: &Game) {
        self.known = g.world.known_regions().into_iter().collect();
        self.sheets.clear();
        self.labels.clear();
    }
    /// Reads what is in view (in tiles) and not read yet. True while there is more to do.
    pub fn read(&mut self, g: &Game, x: (i32, i32), y: (i32, i32)) -> bool {
        let (cx, cy) = (i32::midpoint(x.0, x.1), i32::midpoint(y.0, y.1));
        let far = |k: &Rk| ((k.0 * R + R / 2 - cx).abs() + (k.1 * H + H / 2 - cy).abs()) / 10;
        let mut todo: Vec<Rk> = (y.0.div_euclid(H)..=y.1.div_euclid(H))
            .flat_map(|b| (x.0.div_euclid(R)..=x.1.div_euclid(R)).map(move |r| (r, b)))
            .filter(|k| self.known.contains(k) && !self.sheets.contains_key(k))
            .collect();
        if todo.is_empty() {
            return false;
        }
        todo.sort_by_key(far);
        let start = Instant::now();
        let mut left = todo.len();
        for k in todo {
            self.sheets.insert(k, Sheet::read(g, k));
            left -= 1;
            if start.elapsed() > BUDGET {
                break;
            }
        }
        while self.sheets.len() > KEPT {
            let Some(k) = self.sheets.keys().max_by_key(|k| far(k)).copied() else { break };
            self.sheets.remove(&k);
        }
        self.name(g);
        left > 0
    }
    /// Names each country once along the surface, and each cave layer once per stretch.
    fn name(&mut self, g: &Game) {
        self.labels.clear();
        let mid = |r: i32| r * R + R / 2;
        let mut land: Option<(String, i32, i32, i32)> = None;
        let put = |l: Option<(String, i32, i32, i32)>, out: &mut Vec<Label>| {
            if let Some((text, a, b, y)) = l {
                out.push(Label { x: i32::midpoint(a, b), y, text, country: true });
            }
        };
        for (k, s) in self.sheets.iter().filter(|(k, s)| k.1 == 0 && s.top < i32::MAX) {
            let n = format!("The {}", lore::climate_name(g.world.climate_at(mid(k.0))));
            match &mut land {
                Some((ln, _, b, y)) if *ln == n && *b + R == mid(k.0) => {
                    *b = mid(k.0);
                    *y = (*y).min(s.top);
                }
                _ => {
                    put(land.take(), &mut self.labels);
                    land = Some((n, mid(k.0), mid(k.0), s.top));
                }
            }
        }
        put(land, &mut self.labels);
        let mut caves: BTreeMap<(i32, &str), BTreeSet<i32>> = BTreeMap::new();
        for (k, s) in &self.sheets {
            for (y, n) in &s.caves {
                caves.entry((*y, n)).or_default().insert(k.0);
            }
        }
        for ((y, n), columns) in caves {
            for r in &columns {
                // The first of a stretch carries the name, and every fifth after it.
                let from = (0..KEPT as i32).take_while(|d| columns.contains(&(r - d))).last().unwrap_or(0);
                if from % 5 == 0 {
                    self.labels.push(Label { x: mid(*r), y, text: n.to_string(), country: false });
                }
            }
        }
    }
    /// The corners of the known land, in tiles.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let ends = |f: fn(&Rk) -> i32| {
            let v = self.known.iter().map(f);
            (v.clone().min().unwrap_or(0) as f32, v.max().map_or(1.0, |m| m as f32 + 1.0))
        };
        let (x, y) = (ends(|k| k.0), ends(|k| k.1));
        let size = vec2(R as f32, H as f32);
        (vec2(x.0, y.0) * size, vec2(x.1, y.1) * size)
    }
    pub fn labels(&self) -> &[Label] {
        &self.labels
    }
    /// Calls `f(x, y, length, colour)` for every run in view.
    pub fn runs(&self, x: (i32, i32), y: (i32, i32), mut f: impl FnMut(i32, i32, i32, Rgb)) {
        for (k, s) in &self.sheets {
            if k.0 * R > x.1 || k.0 * R + R < x.0 || k.1 * H > y.1 || k.1 * H + H < y.0 {
                continue;
            }
            let a = s.runs.partition_point(|r| r.1 < y.0);
            let b = s.runs.partition_point(|r| r.1 <= y.1);
            for (rx, ry, n, c) in &s.runs[a..b] {
                if rx + n >= x.0 && *rx <= x.1 {
                    f(*rx, *ry, *n, *c);
                }
            }
        }
    }
}

impl Sheet {
    fn read(g: &Game, k: Rk) -> Sheet {
        let zones = g.world.zone_rows(k.1);
        let mut seen = vec![0u32; zones.len()];
        let mut runs: Vec<(i32, i32, i32, Rgb)> = vec![];
        let mut top = i32::MAX;
        let mut z = 0;
        g.world.survey(k, |x, y, t, wall, (l, lava), sky| {
            if !sky {
                top = top.min(y);
                while zones.get(z).is_some_and(|q| y >= q.1) {
                    z += 1;
                }
                if let Some(n) = seen.get_mut(z) {
                    *n += 1;
                }
            }
            let c = if l > 30 {
                if lava { [240, 120, 40] } else { [58, 116, 168] }
            } else if t != tile::AIR {
                tile_def(t).color
            } else if wall != 0 {
                tile_def(wall).color.map(|c| c / 4 + 8)
            } else if sky {
                [74, 110, 150]
            } else {
                [22, 17, 14]
            };
            // Tiles come row by row, so runs are joined as they arrive.
            match runs.last_mut() {
                Some(r) if r.1 == y && r.0 + r.2 == x && r.3 == c => r.2 += 1,
                _ => runs.push((x, y, 1, c)),
            }
        });
        let caves = zones
            .iter()
            .zip(seen)
            // The first layer is under the grass and needs no name of its own.
            .filter(|(q, n)| *n >= 40 && q.0 > 60)
            .map(|(q, _)| {
                let y = i32::midpoint(q.0, q.1);
                (y, g.world.region_name(k.0 * R + R / 2, y).0)
            })
            .collect();
        Sheet { runs, top, caves }
    }
}
