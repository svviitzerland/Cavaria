//! The ice on open water, drawn as one sheet. The game knows whole tiles of it. Here every column of pixels gets its own
//! top and underside, its age, its cracks and the snow on it, so that it runs on smoothly from tile to tile. `ice.wgsl`
//! paints it from the map written here.
use super::light::Light;
use crate::sim::db::{ItemKind, item_def, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::ice::{IceLooks, is_ice};
use crate::sim::player::Player;
use crate::sim::rng::hash2;
use crate::sim::season::LANDS;
use crate::sim::world::World;
use glam::Vec2;

/// Pixels in a tile, and rows in the map: one texel in each for every column of pixels.
const PX: i32 = 16;
pub const ROWS: usize = 3;
/// Rows of tiles from the top of the water in which ice is looked for.
const DEEP: i32 = 4;
/// Columns looked at on each side for ice, for a hole, and for a load that cracks it.
const ASIDE: i32 = 4;
/// Every column asks the year how it should look once in so many pictures.
const TURNS: i32 = 8;
/// Pixels an opening's water stands below the top of thick ice, how far away that is made up for, and how wide the
/// broken pieces around it lie.
const DIP: f32 = 3.0;
const CALM: f32 = 44.0;
const RIM: f32 = 13.0;
/// Half as wide as what an auger takes out.
const BORE: f32 = 4.0;
/// Most pixels of snow on ice. The wind takes the rest.
const SNOW: f32 = 3.4;

/// A column of tiles as it is drawn: it comes a little after what the game says, so nothing jumps.
#[derive(Clone, Copy, Debug, Default)]
struct Col {
    says: IceLooks,
    /// Which of the first rows are ice, a bit for each.
    rows: u8,
    /// The first of them.
    first: f32,
    /// The underside in pixels below the top of the water, and the rest of its looks.
    low: f32,
    old: f32,
    rot: f32,
    skin: f32,
    snow: f32,
    crack: f32,
    melt: f32,
    thin: bool,
    /// Somebody turns an auger in it.
    bored: bool,
}
impl Col {
    fn open(&self) -> bool {
        self.rows == 0
    }
}

/// What lies beside a column.
#[derive(Clone, Copy)]
enum Side<'a> {
    Ice(&'a Col),
    Open(&'a Col),
    Bank,
}
#[derive(Default)]
pub struct Sheets {
    x: i32,
    cols: Vec<Option<Col>>,
    turn: i32,
}

/// Does somebody stand at this ice with an auger in their hands?
fn bores(g: &Game, x: i32, y: i32) -> bool {
    let at = |p: &Player| {
        let (b, auger) = (&p.body.pos, p.held().is_some_and(|s| item_def(s.id).kind == ItemKind::Auger));
        auger && (b.x - x as f32 - 0.5).abs() < 1.6 && (b.y - y as f32).abs() < 2.0
    };
    at(&g.player) || g.ext.guests.iter().any(|g| at(&g.player))
}
/// Smooth noise along a line, 0 to 1.
fn noise(x: f32, salt: i32) -> f32 {
    let i = x.floor();
    let at = |k: i32| (hash2(i as i32 + k, salt) & 255) as f32 / 255.0;
    let f = x - i;
    at(0) + (at(1) - at(0)) * (f * f * (3.0 - 2.0 * f))
}
fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Sheets {
    /// Is this tile of ice part of a sheet? The few that are not are drawn like any other block.
    pub fn holds(&self, x: i32, y: i32) -> bool {
        let c = usize::try_from(x - self.x).ok().and_then(|i| self.cols.get(i)?.as_ref());
        c.is_some_and(|c| (0..DEEP).contains(&(y - c.says.y)) && c.rows >> (y - c.says.y) & 1 == 1)
    }

    /// Pixels from the top of the water down to the underside of the ice in a column, 0 where it is open.
    pub fn under(&self, x: i32) -> f32 {
        let c = usize::try_from(x - self.x).ok().and_then(|i| self.cols.get(i)?.as_ref());
        c.map_or(0.0, |c| c.low)
    }

    /// Follows the game and fills the map of `light` for the picture at hand.
    pub fn look(&mut self, g: &Game, light: &mut Light, dt: f32) {
        self.follow(g, light.x, light.w, dt);
        let map = &mut light.map.sheet;
        map.clear();
        map.resize((light.w * PX) as usize * ROWS, [0; 4]);
        for i in 0..self.cols.len() {
            self.lay(i, light.x + i as i32, light.y, map);
        }
    }

    fn follow(&mut self, g: &Game, x: i32, w: i32, dt: f32) {
        let was = std::mem::take(&mut self.cols);
        let old = |x: i32| usize::try_from(x - self.x).ok().and_then(|i| *was.get(i)?);
        self.turn = (self.turn + 1) % TURNS;
        self.cols = (x..x + w)
            .map(|x| {
                let had = old(x);
                let says = match had {
                    Some(c) if (x + self.turn).rem_euclid(TURNS) != 0 && dt < 1.0 => Some(c.says),
                    _ => g.ice_looks(x),
                };
                Some(Self::ease(g, x, says?, had, dt))
            })
            .collect();
        self.x = x;
    }
    /// One column a moment later.
    fn ease(g: &Game, x: i32, says: IceLooks, had: Option<Col>, dt: f32) -> Col {
        let w = &g.world;
        let ice = |d: i32| is_ice(w.get(x, says.y + d));
        let rows = (0..DEEP).filter(|d| ice(*d)).fold(0u8, |m, d| m | 1 << d);
        let first = rows.trailing_zeros().min(7) as f32;
        let end = (8 - rows.leading_zeros()) as f32;
        let thin = rows == 1 && w.get(x, says.y) == tile::THIN_ICE;
        // What is drawn stays with the tiles: nobody stands on nothing, and nothing solid is hidden.
        let low = match says.thick * PX as f32 {
            _ if rows == 0 => 0.0,
            v if thin => 2.4 + v.min(8.0) * 0.7,
            v => v.clamp((end - 0.5) * 16.0, (end + 0.42) * 16.0),
        };
        let land = usize::from(w.climate_at(x)) % LANDS;
        let snow = if rows & 1 == 0 || thin { 0.0 } else { g.ext.year.snow[land] * step(0.1, 0.6, says.old) };
        let hurt = |d: i32| {
            let at = (x, says.y + d);
            w.damage.get(&at).map_or(0.0, |v| (v / tile_def(w.get(at.0, at.1)).hard).min(1.0))
        };
        let crack = (0..DEEP).filter(|d| ice(*d)).map(hurt).fold(0.0, f32::max);
        let had = had.filter(|h| h.says.y == says.y);
        // What a fire has begun stays a bowl of water when the fire is gone, until it has frozen again.
        let warm = rows != 0 && crack > 0.0 && g.ice_warm(x, says.y + first as i32);
        let kept = had.is_some_and(|h| h.melt > 0.0 && h.rows == rows && crack <= h.melt + 0.05);
        let (crack, melt) = if warm || kept { (0.0, crack) } else { (crack, 0.0) };
        let bored = crack > 0.0 && bores(g, x, says.y);
        let [old, rot, skin] = [says.old, says.rot, says.skin];
        let mut c = Col { says, rows, first, low, old, rot, skin, snow, crack, melt, thin, bored };
        let Some(had) = had else { return c };
        let to = |a: f32, b: f32, pace: f32| b + (a - b) * (-dt * pace).exp();
        // New ice is a breath of nothing at first.
        c.low = if rows == 0 { 0.0 } else { to(if had.open() { 1.4 } else { had.low }, low, 1.4) };
        (c.old, c.rot, c.snow) =
            (to(had.old, c.old, 0.8), to(had.rot, c.rot, 0.8), to(had.snow, c.snow, 0.8));
        c.skin = if had.open() && rows == 0 { to(had.skin, c.skin, 1.0) } else { c.skin };
        c.crack = if crack > had.crack { to(had.crack, crack, 9.0) } else { to(had.crack, crack, 3.0) };
        c.melt = if had.rows == rows { to(had.melt, melt, 4.0) } else { melt };
        c.melt = if c.melt < 0.01 { 0.0 } else { c.melt };
        c
    }

    fn side(&self, i: usize, d: i32) -> Side<'_> {
        let own = self.cols[i].as_ref().map(|c| c.says.y);
        let c = usize::try_from(i as i32 + d).ok().and_then(|i| self.cols.get(i)?.as_ref());
        match c.filter(|c| Some(c.says.y) == own) {
            Some(c) if c.open() => Side::Open(c),
            Some(c) => Side::Ice(c),
            None => Side::Bank,
        }
    }
    /// How thick the old ice around a hole is, in pixels.
    fn around(&self, i: usize) -> f32 {
        let old = |d: i32| match self.side(i, d) {
            Side::Ice(n) if !n.says.hole => n.low,
            _ => 0.0,
        };
        (-ASIDE..=ASIDE).map(old).fold(0.0, f32::max)
    }
    /// Pixels from a pixel of an open column to ice on one side, and to ice or bank.
    fn gap(&self, i: usize, dir: i32, from: f32) -> (f32, f32) {
        let mut d = from;
        for k in 1..=ASIDE {
            match self.side(i, k * dir) {
                Side::Ice(_) => return (d, d),
                Side::Bank => return (CALM * 2.0, d),
                Side::Open(_) => d += PX as f32,
            }
        }
        (CALM * 2.0, CALM * 2.0)
    }

    /// Writes the sixteen columns of pixels of one column of tiles.
    fn lay(&self, i: usize, x: i32, y0: i32, map: &mut [[u8; 4]]) {
        let Some(c) = self.cols[i].as_ref() else { return };
        let line = c.says.y - y0 + 1;
        let wide = map.len() / ROWS;
        // Where there is no ice in sight water is only water.
        let near =
            !c.open() || c.skin > 0.0 || (-ASIDE..=ASIDE).any(|d| matches!(self.side(i, d), Side::Ice(_)));
        if !near || !(1..=255).contains(&line) {
            return;
        }
        for k in 0..PX {
            let at = (x * PX + k) as f32 + 0.5;
            // Pixels to the edge of the tile on each side.
            let edge = [k as f32 + 0.5, (PX - k) as f32 - 0.5];
            let t = if c.open() { self.open(i, c, at, edge) } else { self.closed(i, c, at, edge) };
            let byte = |v: f32| (v + 0.5).clamp(0.0, 255.0) as u8;
            let n = i * PX as usize + k as usize;
            map[n] = [line as u8, c.rows, byte((t.top + 8.0) * 4.0), byte(t.low * 4.0)];
            map[wide + n] =
                [byte(t.old * 255.0), byte(t.crack * 255.0), byte(t.snow * 32.0), byte(t.heap * 32.0)];
            map[wide * 2 + n] =
                [byte(t.dip * 32.0), byte(t.rot * 255.0), byte(t.slush * 255.0), byte(t.bore * 255.0)];
        }
    }

    /// Open water beside ice: it stands a little lower and still, and slush or needles close in on it.
    fn open(&self, i: usize, c: &Col, at: f32, edge: [f32; 2]) -> Texel {
        let [(ice0, any0), (ice1, any1)] = [self.gap(i, -1, edge[0]), self.gap(i, 1, edge[1])];
        let (ice, any) = (ice0.min(ice1), any0.min(any1));
        let thick = [-1, 1].map(|d| match self.side(i, d) {
            Side::Ice(n) => n.low,
            _ => 0.0,
        });
        let deep = if c.says.hole { DIP } else { (thick[0].max(thick[1]) * 0.12).clamp(1.0, DIP) };
        // From both rims at once, in a hole. Needles reach out only from what there is.
        let span = if c.says.hole { (any0 + any1).min(CALM) * 0.5 } else { PX as f32 };
        let front = c.skin * (span + 5.0) + (noise(at / 5.0, 41) - 0.5) * 6.0 * c.skin;
        let slush = if any < CALM { step(-1.0, 6.0, front - any) } else { c.skin * 0.5 };
        Texel {
            dip: deep * step(CALM, 6.0, ice),
            slush: slush * step(0.02, 0.12, c.skin),
            old: f32::from(u8::from(c.says.hole)),
            ..Texel::default()
        }
    }

    fn closed(&self, i: usize, c: &Col, at: f32, edge: [f32; 2]) -> Texel {
        let [l, r] = [self.side(i, -1), self.side(i, 1)];
        // A smooth line through the middles of the columns: a quadratic spline.
        let u = edge[0] / PX as f32 - 0.5;
        let w = [0.5 * (0.5 - u).powi(2), 0.75 - u * u, 0.5 * (0.5 + u).powi(2)];
        let blend = |f: &dyn Fn(&Col) -> f32| {
            let of = |s: Side| if let Side::Ice(n) = s { f(n) } else { f(c) };
            of(l) * w[0] + f(c) * w[1] + of(r) * w[2]
        };
        let mut t = Texel {
            low: blend(&|n| n.low),
            old: blend(&|n| n.old),
            rot: blend(&|n| n.rot),
            snow: blend(&|n| if n.first == c.first { n.snow } else { 0.0 }),
            ..Texel::default()
        };
        t.low += (noise(at / 13.0, 17) - 0.5) * (t.low * 0.16).clamp(1.0, 4.0);
        // A bowl melts into it beside a fire, and one row after the other is gone.
        let bowl = blend(&|n| {
            (n.first - c.first + n.melt).clamp(0.0, 1.0) * f32::from(u8::from(n.melt + c.melt > 0.0))
        });
        t.top = c.first * PX as f32 + bowl * (PX as f32 - 1.0);
        t.dip = if t.top > 1.5 { 1.0 } else { 0.0 };
        for (s, f) in [(l, edge[0]), (r, edge[1])] {
            match s {
                Side::Bank => {
                    // Thicker where it froze to the bank, and broken by its rise and fall.
                    t.low += (2.0 + 3.0 * t.old) * step(10.0, 0.0, f);
                    t.heap = t.heap.max(3.6 * t.old * step(9.0, 1.0, f));
                }
                Side::Open(n) if !n.says.hole => {
                    // The free edge of a floe is thin and round.
                    t.low *= 0.42 + 0.58 * step(0.0, 9.0, f);
                    t.top += step(2.5, 0.0, f);
                }
                _ => {}
            }
        }
        // Around a hole lies what was broken out of it, until new ice has grown as thick as the old.
        for d in [-2, -1, 1, 2] {
            let (Side::Ice(n) | Side::Open(n)) = self.side(i, d) else { continue };
            if n.says.hole && !c.says.hole {
                let f = edge[usize::from(d > 0)] + ((d.abs() - 1) * PX) as f32;
                let left = 1.0 - (n.low / c.low.max(1.0)).min(1.0);
                let much = (1.0 + t.low * 0.16).min(4.6) * left;
                t.heap = t.heap.max(much * step(RIM, 2.0, f) * step(-2.5, 1.5, f));
                t.snow *= 1.0 - left * step(RIM, 5.0, f);
            }
        }
        if c.says.hole {
            // New ice in an old hole lies as low as the water did, and comes up to the rest as it grows.
            let left = 1.0 - (c.low / self.around(i).max(1.0)).min(1.0);
            t.top = t.top.max((DIP * left).round());
            t.dip = t.top;
            t.low += t.top;
        }
        // Pieces, not a hill.
        if t.heap > 0.0 && t.top < 2.0 {
            let piece = (at / 3.0 + noise(at / 7.0, 5) * 2.0).floor() as i32;
            t.heap = (t.heap * (0.35 + (hash2(piece, 63) & 255) as f32 / 255.0)).round();
        } else {
            t.heap = 0.0;
        }
        // Flowers of frost on a young skin. They are what tells it from water at a glance.
        if c.thin && !c.says.hole && t.rot < 0.1 && hash2((at / 2.0).floor() as i32, 91) % 100 < 13 {
            t.heap = t.heap.max(1.0);
        }
        // Drifts, with bare ice between them.
        let drift = noise(at / 41.0, 23) * 0.62 + noise(at / 14.0, 29) * 0.38;
        let snow = t.snow * SNOW * step(0.30, 0.72, drift + (t.snow - 0.5) * 0.35);
        t.snow = if t.top > 3.0 { 0.0 } else { snow };
        t.crack = self.cracks(i, edge[0]);
        if c.bored && (edge[0] - PX as f32 * 0.5).abs() < BORE {
            t.bore = c.crack.max(0.04);
        }
        // Broken plates stand a little higher or lower.
        if t.crack > 0.55 && hash2((at / 5.0) as i32, 77) & 1 == 1 {
            t.top += 1.0;
        }
        t.low = t.low.max(t.top + 1.5);
        t
    }
    /// Cracks run out from where the load is, the further the worse it gets, but never past the edge of the sheet.
    fn cracks(&self, i: usize, from: f32) -> f32 {
        let one = |c: &Col, d: f32| {
            if c.bored {
                return 0.0;
            }
            let reach = if c.thin { 9.0 + 52.0 * c.crack } else { 13.0 };
            c.crack * (1.0 - d.abs() / reach).max(0.0)
        };
        let half = PX as f32 * 0.5;
        let own = self.cols[i].as_ref().map_or(0.0, |c| one(c, from - half));
        let mut worst = own;
        for dir in [-1, 1] {
            for k in 1..=ASIDE {
                let Side::Ice(n) = self.side(i, k * dir) else { break };
                worst = worst.max(one(n, from - half - (k * dir * PX) as f32));
            }
        }
        worst
    }
}

/// One column of pixels. Lengths are pixels below the top of the water.
#[derive(Clone, Copy, Debug, Default)]
struct Texel {
    top: f32,
    low: f32,
    old: f32,
    rot: f32,
    crack: f32,
    snow: f32,
    heap: f32,
    dip: f32,
    slush: f32,
    /// How far through an auger is, in the columns it takes out.
    bore: f32,
}

/// Pixels the water at a spot is drawn lower for the ice beside it, for whatever floats there.
pub fn dip(w: &World, at: Vec2) -> f32 {
    let (x, y) = (at.x.floor() as i32, (at.y + 0.5).floor() as i32);
    let beside = |d: &i32| [y - 1, y].iter().any(|y| is_ice(w.get(x + d, *y)));
    if !beside(&0) && (-2..=2).any(|d| beside(&d)) { DIP - 1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::waters::{Kind, Water};
    use glam::vec2;

    /// The pond near home on a day of the year, and the light over it.
    fn pond(day: f32) -> (Game, Water, Light) {
        let mut g = Game::new(7);
        let h = g.world.hearth.0;
        let near = g.world.waters_near(h - 130, h + 130);
        let k = near.into_iter().find(|k| k.kind == Kind::Pond).expect("a pond near home");
        g.player.teleport(vec2((k.x - k.half - 2) as f32, (k.level - 1) as f32));
        g.keep_world();
        g.set_date(day);
        let mut light = Light::default();
        (light.x, light.y, light.w, light.h) = (k.x - k.half - 6, k.level - 10, k.half * 2 + 13, 30);
        (g, k, light)
    }
    /// The first row of ice and the first under it for every column of pixels, `None` where there is none.
    fn shape(l: &Light) -> Vec<Option<(f32, f32)>> {
        let of = |t: &[u8; 4]| {
            (t[0] > 0 && t[1] > 0).then(|| (f32::from(t[2]) / 4.0 - 8.0, f32::from(t[3]) / 4.0))
        };
        l.map.sheet[..(l.w * PX) as usize].iter().map(of).collect()
    }

    #[test]
    fn the_sheet_runs_on_from_tile_to_tile_and_stays_with_them() {
        for day in [19.8, 20.5, 21.5, 22.5] {
            let (g, k, mut l) = pond(day);
            Sheets::default().look(&g, &mut l, 60.0);
            let all = shape(&l);
            let first = ((k.x - k.half - l.x) * PX) as usize;
            let ice: Vec<(f32, f32)> = all[first..first + ((k.half * 2 + 1) * PX) as usize]
                .iter()
                .map(|c| c.unwrap_or_else(|| panic!("no ice on day {day}")))
                .collect();
            assert_eq!(all.iter().flatten().count(), ice.len(), "none on the land");
            for (i, (top, low)) in ice.iter().enumerate() {
                let x = k.x - k.half + i as i32 / PX;
                let rows = (0..DEEP).take_while(|d| is_ice(g.world.get(x, k.level + d))).count() as f32;
                assert!(*top < 2.0 && low - top > 1.5, "day {day}, {x}: {top} to {low}");
                assert!((low - rows * 16.0).abs() < 16.0, "day {day}, {x}: {rows} rows, drawn down to {low}");
            }
            let jump = ice.windows(2).map(|w| (w[0].1 - w[1].1).abs()).fold(0.0, f32::max);
            assert!(jump < 3.0, "day {day}: the underside jumps by {jump}");
        }
    }

    #[test]
    fn a_skin_comes_slowly_and_a_hole_at_once() {
        let (mut g, k, mut l) = pond(9.0);
        let mut s = Sheets::default();
        s.look(&g, &mut l, 60.0);
        assert!(l.map.sheet.iter().all(|t| *t == [0; 4]), "water is only water in summer");
        g.set_date(21.0);
        let at = ((k.x - l.x) * PX + 8) as usize;
        let mut seen = vec![];
        for _ in 0..120 {
            s.look(&g, &mut l, 1.0 / 60.0);
            seen.push(shape(&l)[at].map_or(0.0, |c| c.1));
        }
        assert!(seen[0] < 3.0 && seen[119] > 12.0, "{seen:?}");
        assert!(seen.windows(2).all(|w| w[1] - w[0] < 1.0), "{seen:?}");
        for y in (k.level..k.level + DEEP).filter(|y| is_ice(g.world.get(k.x, *y))).collect::<Vec<_>>() {
            g.break_tile(k.x, y, 0, true);
        }
        s.look(&g, &mut l, 1.0 / 60.0);
        assert_eq!(shape(&l)[at], None);
        // Around it lies what was broken out, and beyond that nothing has changed.
        let heap = |dx: i32| l.map.sheet[((k.x - l.x + 1 + l.w) * PX + dx) as usize][3];
        assert!((0..8).any(|d| heap(d) > 32) && heap(30) == 0, "{:?}", (0..32).map(heap).collect::<Vec<_>>());
    }
}
