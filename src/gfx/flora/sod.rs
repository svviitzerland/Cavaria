//! The top of one tile of ground: turf over its dark soil, snow, sand or ash, and what grows there. Every dice belongs
//! to a column of art pixels of the world, so the pictures of neighbours join without a seam and no stretch of ground
//! comes twice.
use super::grow::lerp;
use super::herbs;
use super::sheet::{Dab, EAST, Picture, SKY, Sheet, WEST, hash, rgb, smooth, tones};
use super::sorts::{Cover, Land, TURF};
use glam::{Vec2, Vec3, vec2, vec3};
use std::ops::Range;

/// Art pixels of a tile.
const SIDE: i32 = 16;
/// Art pixels beyond its tile that a picture knows: what the wind blows in, and what leans out over a drop.
pub const BLEED: i32 = 8;
pub const WIDE: i32 = SIDE + 2 * BLEED;
/// Rows over the ground for what stands behind people and things, and then for the edge in front of them.
pub const BACK: i32 = 28;
pub const BROW: i32 = 8;
/// Rows of the edge under the top of the tile.
pub const DEEP: i32 = SIDE;
/// Steps in which the year changes a picture.
const STEPS: f32 = 16.0;
/// How far one tile sees the ground to either side.
const SIGHT: i32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Turf,
    Snow,
    Sand,
    Ash,
    /// Anything else, where only a plant of the world stands on it.
    Other,
}
/// What stands on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guest {
    None,
    Grass,
    Flower,
    Tree,
    Thing,
}
/// A place of the world as the ground sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Here {
    Firm(Ground),
    Open(Guest),
}
/// How the ground goes on beside a tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lie {
    Level(Guest),
    Wall,
    Drop,
}

/// All that the picture of a tile of ground depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sod {
    pub at: (i32, i32),
    /// The dice of the world.
    pub seed: u32,
    /// Number of its land in `turf.ron`.
    pub land: usize,
    pub ground: Ground,
    /// From three tiles west of it to three tiles east.
    pub lie: [Lie; 7],
    /// Of loose ground: how many tiles are full from this row up, from two tiles west of it to two tiles east.
    pub full: [u8; 5],
    /// Fresh green, turned, withered, in flower.
    pub year: [u8; 4],
}
impl Sod {
    /// Whether nothing lies on it.
    fn is_top(&self) -> bool {
        self.lie[SIGHT as usize] != Lie::Wall
    }
    /// The ground at a place, if there is something to paint: its top, of loose ground an open side or corner too, and
    /// of snow all of it down to where it is dark.
    pub fn read(
        map: impl Fn(i32, i32) -> Here,
        (x, y): (i32, i32),
        (seed, land, season): (u32, usize, [f32; 4]),
    ) -> Option<Sod> {
        let Here::Firm(ground) = map(x, y) else { return None };
        let loose = matches!(ground, Ground::Snow | Ground::Sand | Ground::Ash);
        let open = |dx: i32| matches!(map(x + dx, y), Here::Open(_));
        let corner = |dx: i32| open(dx) || matches!(map(x + dx, y - 1), Here::Open(_));
        let full =
            |dx: i32| (0..5).take_while(|up| matches!(map(x + dx, y - up), Here::Firm(_))).count() as u8;
        let white = ground == Ground::Snow && map(x, y - 1) == Here::Firm(Ground::Snow) && full(0) < 5;
        let own = match map(x, y - 1) {
            Here::Firm(_) if !(white || loose && [-1, 1].into_iter().any(corner)) => return None,
            Here::Firm(_) => Lie::Wall,
            Here::Open(g) if ground == Ground::Other && !matches!(g, Guest::Grass | Guest::Flower) => {
                return None;
            }
            Here::Open(g) => Lie::Level(g),
        };
        let beside = |dx: i32| match (map(x + dx, y - 1), map(x + dx, y)) {
            _ if own == Lie::Wall => {
                if open(dx.signum()) {
                    Lie::Drop
                } else {
                    Lie::Wall
                }
            }
            (Here::Firm(_), _) => Lie::Wall,
            (_, Here::Open(_)) => Lie::Drop,
            (Here::Open(g), Here::Firm(k)) => Lie::Level(if k == ground { g } else { Guest::Thing }),
        };
        let mut lie = [own; 7];
        for way in [-1, 1] {
            let mut last = own;
            for far in 1..=SIGHT {
                // Behind a wall or a drop nothing belongs to it any more.
                last = if far > 1 && !matches!(last, Lie::Level(_)) { last } else { beside(way * far) };
                lie[(SIGHT + way * far) as usize] = last;
            }
        }
        let full = if loose { [-2, -1, 0, 1, 2].map(full) } else { [1; 5] };
        // Each tile takes the steps of the year at a moment of its own.
        let late = hash(x, 77, seed);
        let year = season.map(|v| (v.clamp(0.0, 1.0) * STEPS + late).min(STEPS) as u8);
        Some(Sod { at: (x, y), seed, land, ground, lie, full, year })
    }
}

/// The picture of a tile: what stands behind people in the upper rows, the edge of the ground in the lower ones.
pub fn paint(sod: &Sod) -> Picture {
    let land = &TURF.lands[sod.land];
    let mut back = Bed { sod, land, s: Sheet::over(WIDE, BLEED, BACK, 0) };
    if sod.is_top() {
        herbs::grow(&mut back);
    }
    let mut edge = Bed { sod, land, s: Sheet::over(WIDE, BLEED, BROW, DEEP) };
    let cover = match sod.ground {
        Ground::Snow => Some(&TURF.snow),
        Ground::Sand => Some(&TURF.sand),
        Ground::Ash => Some(&TURF.ash),
        Ground::Turf | Ground::Other => None,
    };
    if let Some(c) = cover {
        edge.cover(c);
    } else if sod.ground == Ground::Turf {
        edge.soil();
        edge.mat();
    }
    let (mut all, edge) = (back.s.whole(), edge.s.whole());
    all.h += edge.h;
    all.color.extend(edge.color);
    all.relief.extend(edge.relief);
    all
}

/// Light on something under the open sky that looks towards `n`, of which `open` is left by what stands around it.
pub fn lit(n: Vec3, open: f32) -> Vec2 {
    let side = |l: Vec3| 0.05 + open * (0.22 + 0.10 * n.dot(SKY) + 0.52 * n.dot(l).max(0.0));
    vec2(side(WEST), side(EAST)).map(tones)
}
/// A colour between old and shaded (0), grown (0.5) and young and sunny (1).
pub fn between(hue: [Vec3; 3], q: f32) -> Vec3 {
    if q < 0.5 { hue[0].lerp(hue[1], q.max(0.0) * 2.0) } else { hue[1].lerp(hue[2], q.min(1.0) * 2.0 - 1.0) }
}

/// A blade of grass: the column and the row it stands in, how high it is, how far it bows (-1 to 1), how near it is, its
/// colours.
#[derive(Clone, Copy)]
pub struct Blade {
    pub at: i32,
    pub root: i32,
    pub high: f32,
    pub bow: f32,
    pub z: f32,
    pub hue: [Vec3; 3],
}

/// A sheet laid over the top of one tile. Places on it are columns of art pixels of the world and rows over the ground.
pub struct Bed<'a> {
    pub sod: &'a Sod,
    pub land: &'a Land,
    s: Sheet,
}
impl Bed<'_> {
    fn left(&self) -> i32 {
        self.sod.at.0 * SIDE
    }
    /// The columns from which anything may reach onto the sheet: it holds `BLEED` beyond its tile, and a blade bows as far.
    pub fn columns(&self) -> Range<i32> {
        self.left() - 2 * BLEED..self.left() + SIDE + 2 * BLEED
    }
    /// From 0 to 1, for a column or whatever else has a number.
    pub fn die(&self, c: i32, salt: i32) -> f32 {
        hash(c, salt, self.sod.seed)
    }
    /// From 0 to 1, slowly up and down along the ground, `long` art pixels from one dice to the next.
    pub fn wave(&self, c: i32, long: i32, salt: i32) -> f32 {
        let t = c.rem_euclid(long) as f32 / long as f32;
        let k = c.div_euclid(long);
        lerp(self.die(k, salt), self.die(k + 1, salt), t * t * (3.0 - 2.0 * t))
    }
    /// The same over an area.
    fn cloud(&self, (c, row): (i32, i32), (long, high): (i32, i32), salt: i32) -> f32 {
        let t = row.rem_euclid(high) as f32 / high as f32;
        let k = row.div_euclid(high);
        let line = |k: i32| self.wave(c, long, salt.wrapping_add(k.wrapping_mul(4099)));
        lerp(line(k), line(k + 1), t * t * (3.0 - 2.0 * t))
    }
    /// How rich the soil is at a column: grass is high and thick there, or low and thin.
    pub fn rich(&self, c: i32) -> f32 {
        0.62 * self.wave(c, 41, 4) + 0.38 * self.wave(c, 12, 5)
    }
    pub fn dot(&mut self, c: i32, up: i32, d: Dab) {
        let (x, y) = (c - self.left() + self.s.foot.0, self.s.foot.1 - 1 - up);
        if (0..WIDE).contains(&x) && (0..self.s.px.len() as i32 / WIDE).contains(&y) {
            self.s.put((y * WIDE + x) as usize, d);
        }
    }
    /// How the ground lies at a column.
    pub fn lie(&self, c: i32) -> Lie {
        let k = c.div_euclid(SIDE) - self.sod.at.0 + SIGHT;
        self.sod.lie[k.clamp(0, 6) as usize]
    }
    /// Whether the ground is level and empty from one column to another.
    pub fn room(&self, from: i32, to: i32) -> bool {
        (from.div_euclid(SIDE)..=to.div_euclid(SIDE)).all(|x| self.lie(x * SIDE) == Lie::Level(Guest::None))
    }
    /// Art pixels from a column to the nearest side of level ground, if one is near: a drop or a wall.
    fn side(&self, c: i32, what: Lie) -> f32 {
        let x = c.rem_euclid(SIDE);
        let far = |way: i32, d: i32| if self.lie(c + way * SIDE) == what { d as f32 + 0.5 } else { 99.0 };
        far(-1, x).min(far(1, SIDE - 1 - x))
    }
    /// How far the ground lies under the top of its tile at a column: its corners are worn. None: no ground there.
    fn worn(&self, c: i32, round: f32) -> Option<f32> {
        matches!(self.lie(c), Lie::Level(_)).then(|| {
            let d = round - self.side(c, Lie::Drop).min(round);
            round - (round * round - d * d).sqrt()
        })
    }
    /// Fresh green, turned, withered, in flower: how far the year has gone here, 0 to 1.
    pub fn year(&self) -> [f32; 4] {
        self.sod.year.map(|v| f32::from(v) / STEPS)
    }
    /// The colours of a plant of this land at this time of the year. `chance` decides whether it has turned or withered.
    pub fn hue(&self, c: i32, chance: f32) -> [Vec3; 3] {
        let [fresh, turned, bare, _] = self.year();
        let l = self.land;
        // The year goes over the land patch by patch, and in each of them blade by blade.
        let spot = 0.5 * chance + 0.5 * self.wave(c, 31, 9);
        let own = if chance < l.withered || spot < bare.max(turned * 0.45) {
            l.dry.hues()
        } else if spot < turned {
            let (a, b) = (l.green.hues(), l.dry.hues());
            std::array::from_fn(|i| a[i].lerp(b[i], 0.6))
        } else {
            l.green.hues().map(|v| v.lerp(v * vec3(1.22, 1.18, 0.86), fresh * 0.8))
        };
        let tint = 0.90 + 0.20 * self.wave(c, 53, 8);
        own.map(|v| v * tint)
    }
    pub fn blade(&mut self, b: Blade) {
        for up in 0..=b.high as i32 {
            let q = up as f32 / b.high.max(1.0);
            let x = b.at + (0.5 + b.bow * b.high * 0.5 * q * q).floor() as i32;
            let beam = lit(vec3(b.bow * 0.5, 0.45, 0.74), 0.34 + 0.66 * q);
            let own = between(b.hue, 0.12 + 0.80 * q);
            let beat = 1 + (b.at & 3) as u8;
            self.dot(x, b.root + up, Dab { z: b.z, own, beam, face: vec2(b.bow * 0.3, 0.2), beat });
        }
    }

    /// Where the turf begins at a column, in rows over the ground: it is nowhere quite even.
    fn heave(&self, c: i32) -> i32 {
        (self.wave(c, 21, 6) * 2.6 + self.wave(c, 6, 7) * 0.8 - 1.0).round().max(0.0) as i32
    }
    /// The edge of the turf: it hangs over the ground and stands up from it, thick here and thin there.
    fn mat(&mut self) {
        let l = self.land;
        for c in self.columns() {
            let Some(worn) = self.worn(c, 5.5) else { continue };
            let near = smooth(7.0, 0.0, self.side(c, Lie::Drop));
            let brow = if near > 0.0 { -(worn.round() as i32) } else { self.heave(c) };
            // What hangs over the edge: tuft beside tuft, some long, some short.
            let (_, mid, low) = self.strand(c);
            let rich = self.rich(c);
            let long = lerp(l.hang.0, l.hang.1, low * (0.55 + 0.45 * rich)) + near * 3.5 + brow.max(0) as f32;
            // Moss and grass change from tuft to tuft, and their colours run into each other.
            let sorts = [-1, 0, 1].map(|d| {
                let tuft = self.strand(c + d).0;
                let moss = self.die(tuft, 12) < l.moss * smooth(0.48, 0.62, self.wave(tuft * 5, 47, 13));
                (moss, self.hue(c, 0.4 + 0.6 * self.die(tuft, 11)))
            });
            for k in 0..long.round() as i32 {
                let q = k as f32 / long;
                // Each tuft is round: it catches the light on its bulge and is dark where it meets the next.
                let bulge = (1.0 - ((q - 0.30) / 0.75).powi(2)) * (0.45 + 0.55 * mid);
                let tone = 0.08 + 0.66 * bulge - 0.18 * self.die(c, 15);
                let (moss, hue) = sorts[(hash(c, k + 300, self.sod.seed) * 3.0) as usize];
                let own = if moss { self.moss(c, -k) * (0.55 + 0.55 * bulge) } else { between(hue, tone) };
                let beam = lit(vec3(0.0, 0.6 - 0.5 * q, 0.75), 0.92 - 0.45 * q);
                self.dot(c, brow - 1 - k, Dab { z: 6.0 - q, own, beam, face: vec2(0.0, 0.3), beat: 0 });
            }
            if sorts[1].0 {
                for up in 0..(0.6 + 1.8 * self.wave(c, 9, 16)).round() as i32 {
                    let beam = lit(vec3(0.0, 0.8, 0.6), 0.9);
                    let own = self.moss(c, up + 1);
                    self.dot(c, brow + up, Dab { z: 7.0, own, beam, face: vec2(0.0, 0.4), beat: 0 });
                }
            } else if worn < 1.5 {
                self.stand(c, rich, brow);
            }
        }
    }
    /// The tuft that hangs lowest at a column, how near its middle that is and how low it hangs, 0 to 1.
    fn strand(&self, c: i32) -> (i32, f32, f32) {
        const EACH: i32 = 5;
        let of = |k: i32| {
            let off = (c - k * EACH) as f32 - 5.0 * self.die(k, 14);
            let mid = 1.0 - (off / 4.2).powi(2);
            (k, mid.max(0.0), (0.25 + 0.75 * self.die(k, 17)) * mid)
        };
        let k = c.div_euclid(EACH);
        let (l, m, r) = (of(k - 1), of(k), of(k + 1));
        let m = if l.2 > m.2 { l } else { m };
        let (k, mid, low) = if r.2 > m.2 { r } else { m };
        (k, mid, low.max(0.0) * (0.75 + 0.25 * self.die(c, 18)))
    }
    /// Moss keeps some of its green when all else withers.
    pub fn moss(&self, c: i32, up: i32) -> Vec3 {
        let own = self.wither(rgb(self.land.mossy), 0.45);
        own * (0.78 + 0.34 * hash(c, up + 40, self.sod.seed))
    }
    /// A colour of its own, and what the end of the year leaves of it: `most` of the way to dry grass.
    pub fn wither(&self, own: Vec3, most: f32) -> Vec3 {
        let [_, turned, bare, _] = self.year();
        own.lerp(rgb(self.land.dry.1), most * bare.max(turned * 0.6))
    }
    /// The short blades of the edge at a column, from the row where they root.
    fn stand(&mut self, c: i32, rich: f32, root: i32) {
        let l = self.land;
        // At the foot of a wall it stands higher, and in its shade. Before a thing it is low.
        let wall = smooth(5.0, 0.0, self.side(c, Lie::Wall));
        let most = if matches!(self.lie(c), Lie::Level(Guest::Thing | Guest::Tree)) { 0.6 } else { 1.0 };
        for (row, z) in [(0, 1.0), (1, 8.0)] {
            let salt = 20 + row * 4;
            if self.die(c, salt) > l.thick * (0.45 + 0.75 * rich) {
                continue;
            }
            let much = 0.62 * rich + 0.38 * self.die(c, salt + 1);
            let long = if self.die(c, salt + 2) < 0.10 { 1.7 } else { 0.0 };
            let high = ((lerp(l.short.0, l.short.1, much) + long) * most + wall * 1.5).min(BROW as f32 - 1.0);
            let hue = self
                .hue(c, self.die(c, salt + 3))
                .map(|v| v * (0.80 + 0.2 * row as f32) * (1.0 - 0.25 * wall));
            // Those in front root here and there in the mat: feet all in one row would be a dark line.
            let root = root - row * (self.die(c, salt + 1) * 97.0) as i32 % 3;
            self.blade(Blade { at: c, root, high, bow: self.die(c, salt + 3) * 1.6 - 0.8, z, hue });
        }
    }

    /// Dark soil under the turf, with fine roots and a few pebbles, that gives way to plain earth.
    fn soil(&mut self) {
        let l = self.land;
        let (dark, earth) = (rgb(l.soil), rgb(TURF.earth));
        let flat = Dab { z: 0.0, own: dark, beam: Vec2::splat(0.5), face: Vec2::ZERO, beat: 0 };
        for c in self.left()..self.left() + SIDE {
            let low = self.worn(c, 5.5).unwrap_or(0.0) as i32;
            // At the foot of a wall it runs out, or it would end there in a line.
            let wall = smooth(-1.0, 7.0, self.side(c, Lie::Wall));
            let deep = (5.0 + 4.0 * self.wave(c, 17, 30) + 3.0 * self.wave(c, 5, 31)) * wall;
            for k in low + 1..DEEP {
                let row = self.sod.at.1 * SIDE + k;
                let clod = 0.65 * hash(c.div_euclid(2), row.div_euclid(2) + 900, self.sod.seed)
                    + 0.35 * hash(c, row, self.sod.seed);
                // The first rows hide the line that the tile has around it.
                if k > 3 && clod > 1.0 - smooth(deep - 2.0, deep + 5.0, k as f32) {
                    continue;
                }
                let own = dark.lerp(earth, 0.6 * k as f32 / DEEP as f32)
                    * (0.84 + 0.30 * hash(c, row + 7, self.sod.seed));
                self.dot(c, -1 - k, Dab { own, ..flat });
            }
        }
        for k in self.columns().start.div_euclid(7)..=self.columns().end.div_euclid(7) {
            let mut c = k * 7 + (self.die(k, 32) * 7.0) as i32;
            if self.die(k, 33) > l.roots || self.worn(c, 5.5) != Some(0.0) {
                continue;
            }
            for d in 3..(5.0 + 10.0 * self.die(k, 34)) as i32 {
                c += (self.die(k * 32 + d, 35) * 3.6 - 1.3).floor().clamp(-1.0, 1.0) as i32;
                let own = dark.lerp(rgb([176, 146, 112]), 0.42 - 0.02 * d as f32);
                self.dot(c, -1 - d, Dab { z: 1.0, own, ..flat });
            }
        }
        for k in self.columns().start.div_euclid(15)..=self.columns().end.div_euclid(15) {
            let (at, down) = (k * 15 + (self.die(k, 36) * 15.0) as i32, 7.0 + 5.0 * self.die(k, 37));
            if self.die(k, 38) < l.pebbles && self.room(at - 3, at + 3) {
                let r = vec2(1.3 + 1.4 * self.die(k, 39), 1.0 + 0.9 * self.die(k, 40));
                herbs::pebble(self, (at, -(down as i32)), r, rgb(TURF.stone), 2.0);
            }
        }
    }

    /// How high loose ground lies over the top of its tile at a column.
    fn swell(&self, c: i32, lift: f32) -> Option<f32> {
        let worn = self.worn(c, 4.5)?;
        let drift = 0.66 * self.wave(c, 45, 50) + 0.34 * self.wave(c, 14, 51);
        let wall = (-self.side(c, Lie::Wall) / 4.0).exp();
        Some(lift * (drift + 0.7 * wall) - worn)
    }
    /// How deep in loose ground a place lies, in art pixels from the nearest open air. `x` and `down` count from the
    /// upper left corner of its tile.
    fn depth(&self, x: f32, down: f32) -> f32 {
        let side = SIDE as f32;
        let to = |(k, full): (usize, &u8)| {
            let dx = k as f32 - 2.0;
            let far = if dx < 0.0 { x + (-dx - 1.0) * side } else { side - x + (dx - 1.0) * side };
            let far = if dx == 0.0 { 0.0 } else { far.max(0.0) };
            let over = if *full == 0 { 0.0 } else { (down + f32::from(full - 1) * side).max(0.0) };
            far.hypot(over)
        };
        self.sod.full.iter().enumerate().map(to).fold(99.0, f32::min)
    }
    /// Loose ground: a bright soft top in low drifts, shade below, and no line around it.
    fn cover(&mut self, k: &Cover) {
        let (left, top) = (self.left(), self.sod.at.1 * SIDE);
        let hues = [k.skin.0, k.skin.1, k.skin.2, k.skin.3].map(rgb);
        for c in left - 2..left + SIDE + 2 {
            // Beyond its tile there is only what bulges out over a drop.
            let (out, inner) = ((left - c).max(c - left - SIDE + 1), c.clamp(left, left + SIDE - 1));
            if out > 0 && self.lie(c) != Lie::Drop {
                continue;
            }
            let high = |d: i32| self.swell(inner + d, k.lift).unwrap_or(0.0);
            let (high, slope) =
                if self.sod.is_top() { (high(0), (high(-2) - high(2)) * 0.25) } else { (0.0, 0.0) };
            // At an open side it looks out of it.
            let edge = self.edge(inner);
            let way = if inner - left < SIDE / 2 { -0.45 } else { 0.45 };
            // What lies under more of the same begins below the row that is still the other one's.
            let last = if self.sod.is_top() { high.floor() as i32 } else { -1 };
            for up in -DEEP..=last {
                let (row, below) = (top - 1 - up, high - up as f32);
                if out > 0
                    && (out as f32 > 2.6 * self.cloud((0, row), (99, 7), 52)
                        || self.sod.is_top() && below < 4.0)
                {
                    continue;
                }
                // A drift counts at the top, not deep below it: there the next tile goes on in the same shade.
                let down = -up as f32;
                let deep = if up >= 0 {
                    below
                } else {
                    self.depth((inner - left) as f32 + 0.5, down) + high.max(0.0) * smooth(7.0, 0.0, down)
                };
                let grain = self.die(c, row + 5000);
                let clod = 0.5 * grain + 0.5 * self.cloud((c, row), (5, 4), 53);
                if clod > 1.0 - (deep - k.deep) / 9.0 {
                    continue;
                }
                let soft = self.cloud((c, row), (23, 6), 54) - 0.5;
                let v = 0.16 + 0.84 * (-deep / k.fade).exp() + soft * k.waves * smooth(0.0, 6.0, deep);
                let v = ((v * 12.0 + grain * 0.9).floor() / 12.0).clamp(0.0, 1.0) * 3.0;
                let i = (3.0 - v).floor().clamp(0.0, 2.0);
                let own = hues[i as usize].lerp(hues[i as usize + 1], 3.0 - v - i);
                let tilt =
                    slope * smooth(8.0, 0.0, deep) + way * smooth(5.0, 0.0, edge) * smooth(1.0, 5.0, below);
                let light = 0.50 + 0.12 * smooth(2.0, 0.0, deep);
                let beam = vec2(light - 0.20 * tilt, light + 0.20 * tilt).map(tones);
                let face = vec2(tilt * 0.5, 0.3 * smooth(4.0, 0.0, deep));
                self.dot(c, up, Dab { z: 0.0, own, beam, face, beat: 0 });
            }
        }
    }
    /// Art pixels from a column of the tile to its nearest open side.
    fn edge(&self, c: i32) -> f32 {
        let x = c - self.left();
        let far =
            |way: i32, d: i32| if self.lie(self.left() + way * SIDE) == Lie::Drop { d as f32 } else { 99.0 };
        far(-1, x).min(far(1, SIDE - 1 - x))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::season::LANDS;

    const SUMMER: [f32; 4] = [0.0, 0.0, 0.0, 0.5];

    fn ground(land: usize) -> Ground {
        match land {
            1 => Ground::Snow,
            3 => Ground::Sand,
            7 => Ground::Ash,
            _ => Ground::Turf,
        }
    }
    /// Level ground of a land with this and that on it, and a step up and down now and then.
    fn at(land: usize, x: i32, season: [f32; 4], guest: impl Fn(i32) -> Guest) -> Sod {
        let top = |x: i32| -i32::from(x.rem_euclid(23) > 17);
        let map = |x: i32, y: i32| if y < top(x) { Here::Open(guest(x)) } else { Here::Firm(ground(land)) };
        Sod::read(map, (x, top(x)), (7, land, season)).expect("one sees it")
    }
    fn mixed(x: i32) -> Guest {
        match x.rem_euclid(9) {
            2 => Guest::Grass,
            5 => Guest::Flower,
            7 => Guest::Thing,
            _ => Guest::None,
        }
    }
    fn dot(p: &Picture, x: i32, y: i32) -> [u8; 4] {
        p.color[(y * WIDE + x) as usize]
    }

    #[test]
    fn neighbours_join_without_a_seam() {
        for land in 0..=LANDS {
            for x in -60..60 {
                let (a, b) = (at(land, x, SUMMER, mixed), at(land, x + 1, SUMMER, mixed));
                if a.at.1 != b.at.1 {
                    continue;
                }
                let (pa, pb) = (paint(&a), paint(&b));
                for y in 0..BACK + BROW {
                    for c in 0..2 * BLEED {
                        // What moves in the wind comes over the border from the other picture.
                        let (l, r) = (dot(&pa, SIDE + c, y), dot(&pb, c, y));
                        let moves = |d: [u8; 4]| d[3] > 0 && d[3] < 255;
                        assert!(
                            !(moves(l) || moves(r)) || l == r,
                            "land {land} at {x}: {l:?} and {r:?}, row {y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_stretch_of_ground_comes_twice_and_every_land_has_its_own() {
        let mut all = std::collections::HashSet::new();
        for land in 0..=LANDS {
            for x in 0..200 {
                let sod = at(land, x, SUMMER, |_| Guest::None);
                assert!(paint(&sod).color == paint(&sod).color, "the same place gives the same picture");
                assert!(all.insert(paint(&sod).color), "land {land}: tile {x} was there before");
            }
        }
        assert_eq!(TURF.lands.len(), LANDS + 1);
    }

    #[test]
    fn the_edge_covers_the_dark_line_of_its_tile() {
        for land in 0..=LANDS {
            for x in 0..80 {
                let sod = at(land, x, SUMMER, mixed);
                let p = paint(&sod);
                let level = |k: usize| sod.lie[k] != Lie::Drop;
                for y in BACK + BROW..BACK + BROW + 4 {
                    // At a drop the corner is worn away. The wind moves nothing under the top.
                    let (from, to) = (if level(2) { 0 } else { 6 }, if level(4) { SIDE } else { SIDE - 6 });
                    let holes = (from..to).filter(|c| dot(&p, BLEED + c, y)[3] == 0).count();
                    assert!(holes == 0, "land {land} at {x}: {holes} holes in row {y}");
                }
            }
        }
    }

    #[test]
    fn high_grass_of_the_world_stands_out_and_things_stand_free() {
        for land in 0..=LANDS {
            let high = |x: i32, guest: Guest| {
                let sod = at(land, x, SUMMER, |i| if i == x { guest } else { Guest::None });
                let p = paint(&sod);
                let full = |up: i32| (0..SIDE).filter(|c| dot(&p, BLEED + c, BACK - 1 - up)[3] > 0).count();
                (0..BACK).map(full).collect::<Vec<_>>()
            };
            let mean = |guest: Guest, rows: Range<usize>| {
                (0..60).map(|x| high(x, guest)[rows.clone()].iter().sum::<usize>()).sum::<usize>() as f32
                    / 60.0
            };
            let (tall, bare, thing) =
                (mean(Guest::Grass, 8..28), mean(Guest::None, 8..28), mean(Guest::Thing, 0..28));
            assert!(tall > 12.0 && tall > bare * 2.0, "land {land}: high grass {tall}, else {bare}");
            assert!(thing < 40.0, "land {land}: {thing} art pixels grow before a thing");
        }
    }

    #[test]
    fn the_year_goes_through_the_grass() {
        // How green a row of the woods is.
        let green = |season: [f32; 4]| {
            let mut sum = Vec3::ZERO;
            for x in 0..40 {
                let p = paint(&at(0, x, season, |_| Guest::None));
                let moves = p.color.iter().filter(|c| c[3] > 0 && c[3] < 255);
                sum += moves.map(|c| rgb([c[0], c[1], c[2]])).sum::<Vec3>();
            }
            sum.y / sum.x
        };
        let [spring, summer, autumn, winter] =
            [[1.0, 0.0, 0.0, 1.0], [0.0; 4], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]].map(green);
        assert!(summer > 1.25 && spring > 1.2, "summer {summer}, spring {spring}");
        assert!(autumn < 1.12 && winter < 1.0, "autumn {autumn}, winter {winter}");
    }

    /// The ground of a bank with steps of one and two tiles.
    fn steps(ground: Ground) -> impl Fn(i32, i32) -> Option<Sod> {
        let top = |x: i32| [0, 0, -1, -1, -3, -3, -2, 0, 0, 1][x.rem_euclid(10) as usize];
        let map = move |x: i32, y: i32| if y < top(x) { Here::Open(Guest::None) } else { Here::Firm(ground) };
        move |x, y| Sod::read(map, (x, y), (7, 1, SUMMER))
    }

    #[test]
    fn deep_snow_has_no_borders_at_steps() {
        // Beside each other and one over the other the tiles go on in the same light, and give way at the same depth.
        let read = steps(Ground::Snow);
        let far = |l: [u8; 4], r: [u8; 4]| (0..3).map(|i| l[i].abs_diff(r[i])).max();
        let there = |d: [u8; 4]| i32::from(d[3] > 0);
        let (mut beside, mut below, mut ends) = (0, 0, 0);
        for (x, y) in (0..40).flat_map(|x| (-3..3).map(move |y| (x, y))) {
            let Some(a) = read(x, y) else { continue };
            let pa = paint(&a);
            if let Some(b) = read(x + 1, y) {
                let pb = paint(&b);
                let mut more = 0;
                for row in BACK + BROW + 6..BACK + BROW + DEEP {
                    let (l, r) = (dot(&pa, BLEED + SIDE - 1, row), dot(&pb, BLEED, row));
                    more += there(l) - there(r);
                    if there(l) + there(r) == 2 {
                        assert!(far(l, r) < Some(34), "{x} {y}: {l:?} beside {r:?} in row {row}");
                        beside += 1;
                    }
                }
                assert!(more.abs() <= 5, "{x} {y}: one goes {more} rows deeper than the next");
                ends += more;
            }
            if let Some(b) = read(x, y + 1) {
                let pb = paint(&b);
                for c in BLEED + 5..BLEED + SIDE - 5 {
                    let (up, down) = (dot(&pa, c, BACK + BROW + DEEP - 1), dot(&pb, c, BACK + BROW));
                    if there(up) + there(down) == 2 {
                        assert!(far(up, down) < Some(34), "{x} {y}: {up:?} over {down:?} in column {c}");
                        below += 1;
                    }
                    let over = (0..BACK + BROW).all(|row| dot(&pb, c, row)[3] == 0);
                    assert!(over, "{x} {y}: it paints over the tile above it");
                }
            }
        }
        println!("{beside} beside, {below} below, {ends} rows");
        assert!(beside > 300 && below > 30 && ends.abs() < 40, "{beside} {below} {ends}");
    }

    #[test]
    fn loose_ground_goes_round_the_corner() {
        // The dark notch of a tile in the corner of a step has to be covered too.
        for ground in [Ground::Snow, Ground::Sand, Ground::Ash] {
            // Column 5 is two tiles higher than column 7 and one higher than column 6.
            let read = steps(ground);
            let p = paint(&read(5, -2).expect("it is seen from the corner"));
            for (c, row) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let d = dot(&p, BLEED + SIDE - 1 - c, BACK + BROW + row);
                assert_eq!(d[3], 255, "{ground:?}: a hole at {c} {row}");
            }
            assert!(ground == Ground::Snow || read(5, 1).is_none(), "nothing is painted deep down");
        }
    }
}
