//! Ice on open water. It grows from the banks and from the top down while it is cold, and goes
//! the same way in reverse: grey and thin, then gaps, then floes, then nothing.
//!
//! How thick the ice of a column should be follows from the cold laid up in its land
//! (`season::Frost`) and the shape of the water alone. So land that was folded away for a week
//! comes to the same ice as land that was watched, and nothing about it is saved.
//!
//! Ice is made of the very water it covers. A frozen tile keeps the amount it took in its `meta`,
//! and `World::put` pours it back whenever the ice goes, by whatever way it goes.
//!
//! Two stages: thin ice cracks under whoever stands on it, solid ice carries anyone. A hole that
//! somebody makes is remembered (`Hole`) and closes at the pace of the cold since then.
use super::body::{Body, DT, GRAVITY};
use super::db::{Ai, ItemKind, TileId, Tool, item, item_def, tile, tile_def};
use super::game::{Drop, Fx, Game, Sfx, tile_center};
use super::kin::Task;
use super::path;
use super::player::Input;
use super::rng::hash2;
use super::season::{Frost, LANDS, ease, table};
use super::waters::Kind;
use super::world::{FULL, R, World};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

type P = (i32, i32);

/// Columns looked at on each side for a bank, and rows downwards for a bed.
const WIDEST: i32 = 60;
const LOWEST: i32 = 12;
/// Rows above and below the ground where standing water counts as open.
const NEAR: i32 = 10;
/// How far the cold reaches in under a roof.
const SHELTER: i32 = 4;
/// Less water than this in a tile is a film: it freezes into the tile under it, and stops at the
/// edge of ice that did (`World::flow`), so it does not matter which column was first.
pub(super) const FILM: u8 = 50;
/// Most rows of ice.
const THICKEST: i32 = 3;
/// Warmth near water (`Game::heat_at`) that keeps ice from it.
const WARM: f32 = 0.2;
/// Cold before an opening skins over.
const HOLE_SKIN: f32 = 0.06;
/// Most openings remembered.
const HOLES: usize = 64;
/// Widest gap that still counts as a hole and not as open water.
pub const HOLE_WIDE: i32 = 9;
/// Columns of a region looked at each tick: all of them in under two seconds.
const VISITS: u64 = 2;
/// Seconds to drill through, however thick, and between two turns of the auger.
pub const DRILL: f32 = 2.0;
const TURN: f32 = 0.1;
/// How far before the middle of the body the auger bites, and how far away it stands best, in
/// tiles. Nobody drills under their own feet.
const BEFORE: f32 = 0.9;
const ARM: f32 = 0.75;

pub fn is_ice(t: TileId) -> bool {
    matches!(t, tile::THIN_ICE | tile::LAKE_ICE)
}

/// A column of standing water under the sky.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shore {
    /// The row that freezes first.
    pub y: i32,
    /// Columns between here and the bank on each side.
    pub west: i32,
    pub east: i32,
    /// Rows of water, ice and all.
    pub deep: i32,
}

/// One step of a column towards the ice it should have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// Water in this row becomes ice of this kind.
    Freeze(i32, TileId),
    /// Ice in this row becomes the other kind.
    Turn(i32, TileId),
    /// Ice in this row is water again.
    Open(i32),
}

/// Rows of ice, and whether they are only a skin, for a thickness in tiles.
fn rows(thick: f32, deep: i32) -> (i32, bool) {
    if thick <= 0.0 {
        return (0, false);
    }
    // Something liquid is always left under the ice of anything deeper than a puddle.
    let most = (deep - 1).clamp(1, THICKEST);
    (((thick + 0.5) as i32).clamp(1, most), thick < 0.5)
}

/// Something that differs from place to place, 0 to 1, but little between neighbours. Columns between two values of it.
fn soft(x: i32, every: i32, salt: i32) -> f32 {
    let c = x.div_euclid(every);
    let at = |c: i32| (hash2(c, salt) % 100) as f32 * 0.01;
    at(c) + (at(c + 1) - at(c)) * ease(x.rem_euclid(every) as f32 / every as f32)
}

impl World {
    /// Open water or ice.
    pub(super) fn wet(&self, x: i32, y: i32) -> bool {
        let t = self.get(x, y);
        let (l, lava) = self.liquid(x, y);
        is_ice(t) || l > 0 && !lava && !tile_def(t).solid
    }
    /// The first water or ice from above in a column, and whether nothing solid is over it.
    fn standing(&self, x: i32) -> Option<(i32, bool)> {
        let top = self.surface_known(x)?;
        let mut open = true;
        for y in top - NEAR..top + NEAR {
            if self.wet(x, y) {
                return Some((y, open));
            }
            open &= !self.solid(x, y);
        }
        None
    }
    /// The standing water of a column. `None` on dry land, and where the ground needed to tell is
    /// not in memory: such a column waits. The flag is false for water the cold does not reach.
    pub fn shore(&self, x: i32) -> Option<(Shore, bool)> {
        let (top, open) = self.standing(x)?;
        let sky = open
            || (1..=SHELTER)
                .flat_map(|d| [x - d, x + d])
                .any(|x| self.standing(x).is_some_and(|(y, open)| open && (y - top).abs() < 2));
        // A film freezes into the row under it.
        let film = !is_ice(self.get(x, top)) && self.liquid(x, top).0 < FILM;
        let y = top + i32::from(film && self.wet(x, top + 1));
        let bank = |s: i32| -> Option<i32> {
            for d in 1..=WIDEST {
                if !self.is_hot_at(x + s * d, y) {
                    return None;
                }
                if !self.wet(x + s * d, y) {
                    return Some(d - 1);
                }
            }
            Some(WIDEST)
        };
        let deep = (0..LOWEST).take_while(|d| self.wet(x, y + d)).count() as i32;
        Some((Shore { y, west: bank(-1)?, east: bank(1)?, deep }, sky))
    }

    /// How much cold the water of a column takes before it freezes, how much later than that it does, and how early it
    /// comes apart in a thaw. `None` where it never freezes.
    fn ice_need(&self, x: i32, s: &Shore) -> Option<[f32; 3]> {
        let kind = self.water_at(x).filter(|w| (w.level - s.y).abs() < 3).map(|w| w.kind);
        // Drifting water takes longer, a sea longest, and a warm spring never freezes.
        let late = match kind {
            Some(Kind::Spring) => return None,
            Some(Kind::River) => 0.35,
            Some(Kind::Sea) => 0.50,
            _ => 0.0,
        };
        let wide = (s.west + s.east + 1) as f32;
        let edge = s.west.min(s.east);
        // Along the banks first, then across: the wider and deeper, the later in the middle.
        let middle = 0.09 + 0.10 * (1.0 + wide / 8.0).ln() + 0.012 * s.deep as f32 + late;
        let reach = (2.0 + wide * 0.22).clamp(3.0, 14.0);
        let need = 0.03 + (middle - 0.03) * ease(edge as f32 / reach);
        // Out in the middle it begins in patches, which grow together.
        let patch = soft(x, 7, 0x31) * 0.035 + soft(x, 3, 0x32) * 0.010;
        // It breaks up along lines a few tiles apart, and lets go of the bank early.
        let cell = x.div_euclid(5);
        let line = cell * 5 + 1 + (hash2(cell, self.seed as i32) % 3) as i32;
        let crack = if x == line {
            1.0
        } else if edge == 0 {
            0.8
        } else {
            soft(x, 6, 0x77) * 0.45
        };
        Some([need, patch, crack])
    }
    /// How thick the calendar wants the ice of a column, in tiles.
    pub fn ice_due(&self, x: i32, s: &Shore) -> f32 {
        let f = self.frost_at(x);
        if f.none() {
            return 0.0;
        }
        // A column that freezes late catches up at once, or the underside would be all teeth.
        match self.ice_need(x, s) {
            Some([need, patch, crack]) if f.grown > need + patch => f.thick(need, crack),
            _ => 0.0,
        }
    }

    /// The first row of ice in a column, from the top of its water down.
    fn ice_row(&self, x: i32, y: i32) -> Option<i32> {
        (y..=y + THICKEST).find(|y| is_ice(self.get(x, *y)))
    }
    /// The next step from what a column has to what it should have. Under a roof (`grows` is
    /// false) ice lives like any other, but open water stays open.
    fn ice_step(&self, x: i32, s: &Shore, due: f32, grows: bool) -> Option<Change> {
        let have = (0..LOWEST).take_while(|d| is_ice(self.get(x, s.y + d))).count() as i32;
        let skin = have == 1 && self.get(x, s.y) == tile::THIN_ICE;
        let (want, thin) = rows(due, s.deep);
        if want > have || want == 1 && skin && !thin {
            if !grows && have == 0 {
                return None;
            }
            if skin {
                return Some(Change::Turn(s.y, tile::LAKE_ICE));
            }
            let y = s.y + have;
            let (a, lava) = self.liquid(x, y);
            let fits = self.get(x, y) == tile::AIR && a >= FILM && !lava;
            // New ice is a skin. Water on top of old ice freezes onto it.
            let first = have == 0 && !is_ice(self.get(x, y + 1));
            return fits.then_some(Change::Freeze(y, if first { tile::THIN_ICE } else { tile::LAKE_ICE }));
        }
        if have == 0 {
            // The top was broken off and the rest left lying under water. It goes with the thaw too.
            let sunk = (1..=THICKEST).rev().find(|d| is_ice(self.get(x, s.y + d)));
            return sunk.filter(|_| want == 0).map(|d| Change::Open(s.y + d));
        }
        if have == 1 && !skin && (want == 0 || thin) {
            return Some(Change::Turn(s.y, tile::THIN_ICE));
        }
        (want < have).then_some(Change::Open(s.y + have - 1))
    }
    fn ice_change(&mut self, x: i32, c: Change) {
        match c {
            Change::Freeze(y, t) => {
                let a = self.liquid(x, y).0;
                // A film on top goes into the ice with the rest.
                let (film, lava) = self.liquid(x, y - 1);
                let film = if lava || self.solid(x, y - 1) { 0 } else { film };
                self.put(x, y, t);
                self.set_liquid(x, y, 0, false);
                if film > 0 {
                    self.set_liquid(x, y - 1, 0, false);
                }
                self.set_meta(x, y, a + film);
                self.damage.remove(&(x, y));
                self.wake(x, y);
            }
            Change::Turn(y, t) => {
                let held = self.meta(x, y);
                self.put(x, y, t);
                self.set_meta(x, y, held);
                self.damage.remove(&(x, y));
            }
            Change::Open(y) => self.set(x, y, tile::AIR),
        }
    }
    /// The water ice was made of, back where the ice was. What does not fit there was a film on
    /// top of it, and goes back on top.
    pub(super) fn pour_back(&mut self, x: i32, y: i32, held: u8) {
        let mut left = held;
        for (dx, dy) in
            [(0, 0), (0, -1), (-1, 0), (1, 0), (-1, -1), (1, -1), (0, 1), (-2, 0), (2, 0), (0, -2)]
        {
            let (x, y) = (x + dx, y + dy);
            let (have, lava) = self.liquid(x, y);
            if left == 0 || self.solid(x, y) || lava && have > 0 || !self.is_hot_at(x, y) {
                continue;
            }
            let m = left.min(FULL - have);
            self.set_liquid(x, y, have + m, false);
            left -= m;
        }
        self.wake(x, y);
    }
    /// All water in a box, in the open and in ice.
    #[cfg(test)]
    pub fn water_in(&self, a: P, b: P) -> i64 {
        let one = |x: i32, y: i32| {
            let ice = if is_ice(self.get(x, y)) { self.meta(x, y) } else { 0 };
            let (l, lava) = self.liquid(x, y);
            i64::from(ice) + if lava { 0 } else { i64::from(l) }
        };
        (a.0..=b.0).flat_map(|x| (a.1..=b.1).map(move |y| (x, y))).map(|(x, y)| one(x, y)).sum()
    }
    /// Is the ground under a body nothing but ice?
    pub fn on_ice(&self, b: &Body) -> bool {
        let y = (b.pos.y + 0.05).floor() as i32;
        let half = b.w * 0.4;
        let under = [b.pos.x - half, b.pos.x + half].map(|x| self.get(x.floor() as i32, y));
        under.iter().any(|t| is_ice(*t)) && under.iter().all(|t| is_ice(*t) || !tile_def(*t).solid)
    }
}

/// An opening made in the ice, by hand or by something warm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hole {
    pub x: i32,
    pub y: i32,
    /// When it was last clear water, in days of the year count (`Now::t`).
    pub since: f32,
}
/// What there is to know about a hole in the ice. See `Game::opening`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opening {
    /// Tiles of open water between the edges.
    pub wide: i32,
    /// Rows of ice at the thicker edge.
    pub thick: i32,
    /// Seconds until it skins over if the air stays as it is; `None` if it will not.
    pub closes: Option<f32>,
}

/// What there is to see of the ice in a column of water. See `Game::ice_looks`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IceLooks {
    /// The row it begins in.
    pub y: i32,
    /// How thick it should be, in tiles.
    pub thick: f32,
    /// How near open water is to its first skin, 0 to 1.
    pub skin: f32,
    /// 0 for clear young ice, 1 for ice that has seen half a winter.
    pub old: f32,
    /// How much of it the thaw has taken, 0 to 1.
    pub rot: f32,
    /// Somebody, or a fire, has made an opening here, and it is not one with the rest yet.
    pub hole: bool,
}
/// Cold short of the first skin at which needles of ice begin to reach out over the water.
const AHEAD: f32 = 0.03;
/// How old ice looks after this much cold.
fn age(cold: f32) -> f32 {
    ease((cold - 0.06) / 1.0)
}

/// How strongly a tile warms ice, and how far.
fn heat_of(t: TileId) -> Option<(f32, i32)> {
    Some(match t {
        tile::HEARTH | tile::CAMPFIRE | tile::FORGE | tile::KITCHEN => (1.0, 4),
        tile::VENT => (0.8, 3),
        tile::TORCH => (0.5, 1),
        _ => return None,
    })
}

/// Who is about, for ice that is about to form or go under them.
struct Folk {
    /// Middle of the feet, half the width, and the height.
    boxes: Vec<(Vec2, f32, f32)>,
}
impl Folk {
    fn new(g: &Game) -> Folk {
        let own = |b: &Body| (b.pos, b.w * 0.5, b.h);
        let mut boxes = vec![own(&g.player.body)];
        boxes.extend(g.ext.guests.iter().map(|x| own(&x.player.body)));
        boxes.extend(g.mobs.iter().map(|m| own(&m.body)));
        boxes.extend(g.kin.iter().map(|k| own(&k.body)));
        Folk { boxes }
    }
    fn over(b: &(Vec2, f32, f32), x: i32) -> bool {
        b.0.x + b.1 > x as f32 && b.0.x - b.1 < (x + 1) as f32
    }
    fn within(&self, x: i32, y: i32) -> bool {
        let y = y as f32;
        self.boxes.iter().any(|b| Self::over(b, x) && b.0.y > y + 0.01 && b.0.y - b.2 < y + 1.0)
    }
    fn on(&self, x: i32, y: i32) -> bool {
        self.boxes.iter().any(|b| Self::over(b, x) && (b.0.y - y as f32).abs() < 0.2)
    }
    /// May this change happen right now? Nobody is ever frozen in, and nobody loses the ice they
    /// stand on to the calendar: theirs is the last floe, until they step off it.
    fn allows(&self, x: i32, c: Change) -> bool {
        match c {
            Change::Freeze(y, _) => !self.within(x, y),
            Change::Turn(y, t) => t == tile::LAKE_ICE || !self.on(x, y),
            Change::Open(y) => !self.on(x, y),
        }
    }
}

impl Game {
    pub(super) fn ice_tick(&mut self) {
        self.ice_load();
        self.paddle();
        let regions = self.world.hot_regions();
        for (r, _) in regions.into_iter().filter(|k| k.1 == 0) {
            for i in 0..VISITS {
                // Every column in turn, but far from the last one, so a lake never closes in a line.
                let c = ((self.tick * VISITS + i) * 73) % R as u64;
                self.ice_visit(r * R + c as i32);
            }
        }
        if self.tick.is_multiple_of(30) {
            self.ice_rests();
            self.kin_off_thin_ice();
        }
    }

    /// Looks at one column and moves its ice a step.
    fn ice_visit(&mut self, x: i32) {
        let Some((s, sky)) = self.world.shore(x) else { return };
        let ice = self.world.ice_row(x, s.y);
        if ice.is_some() || self.world.ice_due(x, &s) > 0.0 {
            let heat = self.heat_at(x, s.y);
            match ice {
                Some(y) if heat > WARM => return self.ice_melts(x, y, heat),
                None if heat > WARM || !self.lines_through((x, s.y)).is_empty() => {
                    return self.keep_open(x, s.y);
                }
                _ => {}
            }
        }
        let Some(c) = self.ice_next(x, &s, sky) else { return };
        if Folk::new(self).allows(x, c) {
            self.world.ice_change(x, c);
            self.lift_drops(x, s.y);
        }
    }
    /// The next step of a column no fire is near. `sky` is false under a roof.
    fn ice_next(&mut self, x: i32, s: &Shore, sky: bool) -> Option<Change> {
        let due = self.ice_wanted(x, s)?;
        self.world.ice_step(x, s, due, sky)
    }
    fn hole_at(&self, x: i32, y: i32) -> Option<usize> {
        self.ext.year.holes.iter().position(|h| h.x == x && (h.y - y).abs() < 2)
    }
    /// How thick the ice of a column should be: what the calendar says, or what has grown over an
    /// opening since it was made. `None` while that is still clear water.
    fn ice_wanted(&mut self, x: i32, s: &Shore) -> Option<f32> {
        let due = self.world.ice_due(x, s);
        let Some(i) = self.hole_at(x, s.y) else { return Some(due) };
        let own = if due > 0.0 { self.hole_thick(&self.ext.year.holes[i], s.y) } else { 0.0 };
        // It never went all the way through, so what freezes in it is part of the ice below.
        let shallow = !is_ice(self.world.get(x, s.y)) && is_ice(self.world.get(x, s.y + 1));
        if due <= 0.0 || own >= due.min(THICKEST as f32 - 0.5) || own > 0.0 && shallow {
            self.ext.year.holes.swap_remove(i);
            return Some(due);
        }
        (own > 0.0).then_some(own)
    }
    /// Ice grown over an opening since it was last clear. Wide ones close from their edges.
    fn hole_thick(&self, h: &Hole, y: i32) -> f32 {
        let lone = (1..6).find(|d| [-d, *d].iter().any(|d| is_ice(self.world.get(h.x + d, y)))).unwrap_or(6);
        let grown = self.world.chill(h.x, h.since, HOLE_SKIN + 3.0);
        Frost { grown, melted: 0.0 }.thick(HOLE_SKIN + 0.02 * (lone - 1) as f32, 0.0)
    }

    /// What there is to see of the ice in a column, or of the water that waits for it. Only pictures ask for this.
    pub fn ice_looks(&self, x: i32) -> Option<IceLooks> {
        let w = &self.world;
        let (s, sky) = w.shore(x)?;
        let f = w.frost_at(x);
        let mut l = IceLooks { y: s.y, ..Default::default() };
        if let Some(h) = self.hole_at(x, s.y).map(|i| &self.ext.year.holes[i]) {
            l.hole = true;
            let grown = w.chill(x, h.since, 1.0);
            (l.thick, l.skin) = (self.hole_thick(h, s.y), (grown / HOLE_SKIN).min(1.0));
            l.old = age(grown);
        } else if let Some([need, patch, crack]) =
            w.ice_need(x, &s).filter(|_| !f.none() && (sky || f.melted > 0.0))
        {
            l.thick = w.ice_due(x, &s);
            l.skin = 1.0 - ((need + patch - f.grown) / AHEAD).clamp(0.0, 1.0);
            l.old = age(f.grown - need);
            l.rot =
                1.0 - (f.thick(need, crack) / Frost { melted: 0.0, ..f }.thick(need, 0.0).max(0.1)).min(1.0);
        }
        if !self.lines_through((x, s.y)).is_empty() || self.ice_warm(x, s.y) {
            l.skin = 0.0;
        }
        Some(l)
    }
    /// Is a fire near enough to melt what is in this tile?
    pub fn ice_warm(&self, x: i32, y: i32) -> bool {
        self.heat_at(x, y) > WARM
    }

    /// Brings the ice of ground that just came into memory up to today, all at once.
    pub(super) fn ice_settle(&mut self) {
        if self.world.thawed.is_empty() {
            return;
        }
        let folk = Folk::new(self);
        let mut cols: Vec<i32> = std::mem::take(&mut self.world.thawed)
            .into_iter()
            .filter(|k| self.world.is_hot((k.0, 0)))
            // Columns beside it may have been waiting for this ground.
            .flat_map(|k| k.0 * R - WIDEST..k.0 * R + R + WIDEST)
            .collect();
        cols.sort_unstable();
        cols.dedup();
        for x in cols {
            for _ in 0..=THICKEST + 1 {
                let Some((s, sky)) = self.world.shore(x) else { break };
                let warm = self.heat_at(x, s.y) > WARM;
                let c = if warm { self.world.ice_step(x, &s, 0.0, sky) } else { self.ice_next(x, &s, sky) };
                match c {
                    Some(c) if folk.allows(x, c) => self.world.ice_change(x, c),
                    _ => break,
                }
            }
        }
        for i in 0..self.drops.len() {
            let (x, y) = self.drops[i].body.tile();
            self.lift_drops(x, y);
        }
    }
    pub(super) fn ice_settle_all(&mut self) {
        self.world.thawed = self.world.hot_regions().into_iter().collect();
        self.ice_settle();
    }

    /// What lay on the water lies on the ice.
    fn lift_drops(&mut self, x: i32, y: i32) {
        if !is_ice(self.world.get(x, y)) {
            return;
        }
        let on = |d: &Drop| {
            let (p, half) = (d.body.pos, d.body.w * 0.5);
            let across = p.x + half > x as f32 && p.x - half < (x + 1) as f32;
            across && p.y > y as f32 + 0.01 && p.y - d.body.h < (y + 1) as f32
        };
        for d in self.drops.iter_mut().filter(|d| on(d)) {
            d.body.pos.y = y as f32;
            d.body.vel = Vec2::ZERO;
        }
    }

    // ---- warmth and holes ------------------------------------------------------------------------

    /// Warmth of fires near a tile of water, 0 to about 1.
    fn heat_at(&self, x: i32, y: i32) -> f32 {
        let mut best = 0.0f32;
        for ty in y - 4..=y + 2 {
            for tx in x - 4..=x + 4 {
                let (l, lava) = self.world.liquid(tx, ty);
                let h = if lava && l > 20 { Some((1.4, 4)) } else { heat_of(self.world.get(tx, ty)) };
                if let Some((h, r)) = h {
                    let d = (tx - x).abs().max((ty - y).abs());
                    if d <= r {
                        best = best.max(h * (1.0 - (d - 1).max(0) as f32 / r as f32));
                    }
                }
            }
        }
        best
    }
    /// Ice near a fire goes slowly, and shows it. Called once every visit.
    fn ice_melts(&mut self, x: i32, y: i32, heat: f32) {
        let t = self.world.get(x, y);
        let hard = tile_def(t).hard;
        let every = R as f32 / VISITS as f32 * DT;
        let d = self.world.damage.entry((x, y)).or_insert(0.0);
        // A campfire on the ice is through in about twenty seconds, a torch in forty.
        *d += every * heat * hard / 19.0 * if t == tile::THIN_ICE { 3.0 } else { 1.0 };
        let through = *d >= hard;
        let at = vec2(x as f32 + 0.5, y as f32);
        self.fx.push(Fx::Burst { at, color: [226, 236, 244], n: 2, up: 1.6 });
        if through {
            self.world.set(x, y, tile::AIR);
            self.fx_at(Sfx::Fizz, at);
            self.fx.push(Fx::Burst { at, color: [226, 236, 244], n: 10, up: 2.4 });
            self.note_hole(x, y);
        }
    }
    /// Remembers an opening as clear from now on. `y` is any row of it.
    fn note_hole(&mut self, x: i32, y: i32) {
        let y = (0..THICKEST).map(|d| y - d).take_while(|y| self.world.wet(x, *y)).last().unwrap_or(y);
        let since = self.world.now.t as f32;
        if let Some(i) = self.hole_at(x, y) {
            self.ext.year.holes[i].since = since;
            return;
        }
        let holes = &mut self.ext.year.holes;
        // One nobody has seen close for a year is no hole any more: the pond was filled in.
        holes.retain(|h| since - h.since < table().year() as f32);
        if holes.len() >= HOLES {
            holes.remove(0);
        }
        holes.push(Hole { x, y, since });
    }
    /// Something keeps this water from closing. Written down only once it has begun to, so it
    /// is not news to everyone in the world every second.
    fn keep_open(&mut self, x: i32, y: i32) {
        let since = self.hole_at(x, y).map(|i| self.ext.year.holes[i].since);
        if since.is_none_or(|t| self.world.chill(x, t, 1.0) > HOLE_SKIN * 0.5) {
            self.note_hole(x, y);
        }
    }
    /// For fishing and anything else that needs one: is this tile open water in a hole in the ice,
    /// how wide is the hole, how thick the ice, and how long until it skins over?
    pub fn opening(&self, x: i32, y: i32) -> Option<Opening> {
        let open = |x: i32| {
            let (l, lava) = self.world.liquid(x, y);
            !self.world.solid(x, y) && l > FILM && !lava
        };
        // The top of the water, and clear all the way down.
        if !open(x) || self.world.wet(x, y - 1) || self.world.ice_row(x, y).is_some() {
            return None;
        }
        let end = |s: i32| (1..=HOLE_WIDE).find(|d| !open(x + s * d));
        let (west, east) = (end(-1)?, end(1)?);
        let wide = west + east - 1;
        let rows = |x: i32| (0..THICKEST).take_while(|d| is_ice(self.world.get(x, y + d))).count() as i32;
        let thick = rows(x - west).max(rows(x + east));
        if thick == 0 || wide > HOLE_WIDE {
            return None;
        }
        let kept = !self.lines_through((x, y)).is_empty() || self.heat_at(x, y) > WARM;
        let cold = table().freeze - self.world.now.air[usize::from(self.world.climate_at(x)) % LANDS];
        let grows = self.world.shore(x).is_some_and(|(s, sky)| sky && self.world.ice_due(x, &s) > 0.0);
        let closes = (!kept && grows && cold > 0.0).then(|| {
            let had = self
                .hole_at(x, y)
                .map_or(HOLE_SKIN, |i| self.world.chill(x, self.ext.year.holes[i].since, 1.0));
            (HOLE_SKIN - had).max(0.0) / cold * super::game::DAY_SECS
        });
        Some(Opening { wide, thick, closes })
    }

    // ---- weight on it, and heads under it --------------------------------------------------------

    /// Thin ice under a body creaks, cracks and gives way; solid ice does not mind. Under water a
    /// head against the ice breaks it from below, so nobody is ever shut in.
    fn ice_load(&mut self) {
        // Where, half as wide as, how fast it cracks, landing speed, and whether it may break.
        let mut on: Vec<(Vec2, f32, f32, f32, bool)> = vec![];
        let mut under: Vec<(i32, i32)> = vec![];
        let mut look = |w: &World, b: &Body, heavy: f32, may: bool, person: bool| {
            let foot = (b.pos.y + 0.05).floor() as i32;
            let half = b.w * 0.4;
            let mut feet =
                [b.pos.x - half, b.pos.x + half].map(|x| w.get(x.floor() as i32, foot)).into_iter();
            let thin = feet.clone().any(|t| t == tile::THIN_ICE);
            if thin
                && (b.pos.y - foot as f32).abs() < 0.12
                && feet.all(|t| t == tile::THIN_ICE || !tile_def(t).solid)
            {
                on.push((b.pos, half, heavy, b.landed, may));
            }
            let head = b.pos.y - b.h;
            let (x, y) = (b.pos.x.floor() as i32, (head - 0.1).floor() as i32);
            let touching = head - (y + 1) as f32;
            if (b.wet || !person) && touching < 0.12 && b.vel.y <= 0.0 && is_ice(w.get(x, y)) {
                let (l, lava) = w.liquid(x, y + 1);
                if l > 20 && !lava {
                    under.push((x, y));
                }
            }
        };
        let w = &self.world;
        if self.player.dead <= 0.0 {
            look(w, &self.player.body, 1.0, true, true);
        }
        for g in self.ext.guests.iter().filter(|g| g.player.dead <= 0.0) {
            look(w, &g.player.body, 1.0, true, true);
        }
        for m in &self.mobs {
            let size = m.body.w * m.body.h;
            if !flies(m.def().ai) && m.def().ai != Ai::Swim {
                look(w, &m.body, if size < 0.5 { 0.0 } else { size.min(1.6) }, true, true);
            }
        }
        // The Kin feel it creak and hurry on; it holds just long enough for them.
        for k in &self.kin {
            look(w, &k.body, 0.7, false, false);
        }
        for (p, half, heavy, landed, may) in on {
            let tiles = [p.x - half, p.x + half].map(|x| x.floor() as i32);
            let y = (p.y + 0.05).floor() as i32;
            let add = heavy * (0.62 * DT + (landed - 7.0).max(0.0) * 0.045);
            for x in tiles[0]..=tiles[1] {
                if heavy > 0.0 && self.world.get(x, y) == tile::THIN_ICE {
                    self.strain(x, y, add, may && landed < 22.0, may && landed >= 22.0);
                    for s in [-1, 1] {
                        self.strain(x + s, y, add * 0.3, false, false);
                    }
                }
            }
        }
        for (x, y) in under {
            let t = self.world.get(x, y);
            let hard = tile_def(t).hard;
            let d = self.world.damage.entry((x, y)).or_insert(0.0);
            // A third of a second through a skin, one second for each row of solid ice.
            *d += hard * DT * if t == tile::THIN_ICE { 3.2 } else { 1.0 };
            let (gone, at) = (*d >= hard, tile_center(x, y));
            if gone {
                self.ice_gives(x, y);
            } else if self.tick.is_multiple_of(14) {
                self.fx.push(Fx::Strike { at, tile: t, flow: 0, mine: false });
            }
        }
    }
    /// Adds to the cracks in a tile of thin ice. `may`: it can give way. `at_once`: it does.
    fn strain(&mut self, x: i32, y: i32, add: f32, may: bool, at_once: bool) {
        if self.world.get(x, y) != tile::THIN_ICE {
            return;
        }
        let hard = tile_def(tile::THIN_ICE).hard;
        let d = self.world.damage.entry((x, y)).or_insert(0.0);
        let was = *d / hard;
        // One jump never breaks sound ice: it always has its say first.
        let most = if may && was > 0.55 { 9.0 } else { 0.8f32.max(was) };
        let now = (was + add).min(most);
        *d = now * hard;
        let quarter = |v: f32| (v * 4.0) as i32;
        let at = vec2(x as f32 + 0.5, y as f32 + 0.1);
        if quarter(now) > quarter(was) {
            self.fx_at(if now < 0.5 { Sfx::IceCreak } else { Sfx::IceCrack }, at);
            self.fx.push(Fx::Burst { at, color: [236, 246, 252], n: 3, up: 1.2 });
        }
        if now >= 1.0 || at_once {
            self.ice_gives(x, y);
        }
    }
    /// Ice breaks into the water it was, with a splash, and weakens what is beside it.
    fn ice_gives(&mut self, x: i32, y: i32) {
        let t = self.world.get(x, y);
        let at = tile_center(x, y);
        self.world.set(x, y, tile::AIR);
        self.fx.push(Fx::Break { at, tile: t, flow: 0, mine: false });
        self.ice_opened(x, y);
        for d in [-2, -1, 1, 2i32] {
            self.strain(x + d, y, if d.abs() == 1 { 0.35 } else { 0.18 }, false, false);
        }
    }
    /// After ice is gone from a tile, by whatever hand: water wells up, and the hole is noted.
    pub(super) fn ice_opened(&mut self, x: i32, y: i32) {
        let at = vec2(x as f32 + 0.5, y as f32 + 0.2);
        self.fx_at(Sfx::Splash, at);
        self.fx.push(Fx::Burst { at, color: [150, 206, 236], n: 12, up: 4.0 });
        // Ice above means the hole is not open yet: somebody is cutting it from below.
        if !is_ice(self.world.get(x, y - 1)) {
            self.note_hole(x, y);
        }
    }
    /// Cracks nobody stands on close again and what a fire has melted freezes, but not beside a fire. A skin takes
    /// seconds, solid ice a minute, and that only when nobody is at work on it.
    fn ice_rests(&mut self) {
        let (w, folk) = (&self.world, Folk::new(self));
        let busy = |p: &P| folk.boxes.iter().any(|b| b.0.distance(tile_center(p.0, p.1)) < 3.5);
        let hurt = w.damage.keys().filter(|p| match w.get(p.0, p.1) {
            tile::LAKE_ICE => !busy(p),
            t => t == tile::THIN_ICE,
        });
        let cold: Vec<P> = hurt.filter(|p| self.heat_at(p.0, p.1) <= WARM).copied().collect();
        let w = &mut self.world;
        for p in cold {
            let t = w.get(p.0, p.1);
            if let Some(d) = w.damage.get_mut(&p) {
                *d -= tile_def(t).hard * if t == tile::THIN_ICE { 0.05 } else { 0.008 };
                if *d <= 0.0 {
                    w.damage.remove(&p);
                }
            }
        }
    }

    /// Kin on ice that is thin, or about to be, walk off it.
    fn kin_off_thin_ice(&mut self) {
        for i in 0..self.kin.len() {
            let k = &self.kin[i];
            let (x, y) = k.tile();
            if k.downed > 0.0 || !k.arrived() || !self.ice_poor(x, y + 1) {
                continue;
            }
            let w = &self.world;
            let firm = |p: P| path::floor(w, p.0, p.1) && !is_ice(w.get(p.0, p.1 + 1)) && !w.wet(p.0, p.1);
            if let Some(r) = path::find(w, (x, y), (x, y), 1500, firm) {
                let k = &mut self.kin[i];
                k.asleep = false;
                k.reset_task();
                k.go(r, Task::Walk);
                k.think("The ice is creaking. Off we go.");
            }
        }
    }
    /// Is this ice that will not carry anyone much longer?
    pub fn ice_poor(&self, x: i32, y: i32) -> bool {
        match self.world.get(x, y) {
            tile::THIN_ICE => true,
            tile::LAKE_ICE if self.world.frost_at(x).melted > 0.0 => {
                self.world.shore(x).is_some_and(|(s, _)| self.world.ice_due(x, &s) < 0.8)
            }
            _ => false,
        }
    }

    /// Creatures that walk keep their heads up in the water and make for a bank, and calm ones
    /// turn round at the edge.
    fn paddle(&mut self) {
        let w = &self.world;
        for m in &mut self.mobs {
            let (ai, speed) = (m.def().ai, m.def().speed);
            if flies(ai) || ai == Ai::Swim {
                continue;
            }
            let b = &mut m.body;
            if b.wet {
                b.vel.y = (b.vel.y - (GRAVITY + 16.0) * DT).clamp(-4.0, 3.0);
                if b.wall != 0 {
                    b.vel.y = -11.0;
                }
                let on = speed * 0.6 * f32::from(m.facing);
                b.vel.x += (on - b.vel.x) * 0.05;
            } else if b.ground && matches!(ai, Ai::Graze | Ai::Boar) && m.anger <= 0.0 && m.goal.is_none() {
                let ahead = (b.pos.x + f32::from(m.facing) * (b.w * 0.5 + 0.6)).floor() as i32;
                let foot = (b.pos.y + 0.05).floor() as i32;
                let water = (foot..foot + 2).find(|y| w.solid(ahead, *y) || w.liquid(ahead, *y).0 > FILM);
                if water.is_some_and(|y| !w.solid(ahead, y)) {
                    m.facing = -m.facing;
                    b.vel.x = 0.0;
                }
            }
        }
    }

    // ---- tools -----------------------------------------------------------------------------------

    /// What a blow does to a tile in a second, and whether it does anything. The tools' own way
    /// (`TileDef::power`), except that anything at all breaks ice, each thing at its own pace.
    pub fn blow(&self, t: TileId, tool: Option<(Tool, f32, u8)>) -> (f32, bool) {
        if !is_ice(t) {
            return tile_def(t).power(tool);
        }
        let held = self.player.held().map(|s| s.id);
        let p = match (tool, held.map(|id| &item_def(id).kind)) {
            (Some((Tool::Pick, p, _)), _) => 1.4 + p * 0.3,
            (Some((Tool::Axe, p, _)), _) => 1.0 + p * 0.25,
            (Some((Tool::Shovel, p, _)), _) => 0.7 + p * 0.2,
            _ if held.is_some_and(hammers) => 2.4,
            (_, Some(ItemKind::Blade { .. })) => 0.75,
            _ => 0.28,
        };
        // A skin is nothing, and from below ice has nothing to lean on.
        let thin = if t == tile::THIN_ICE { 2.5 } else { 1.0 };
        let below = if self.player.body.wet { 2.0 } else { 1.0 };
        (p * thin * below, true)
    }
    /// The ice somebody points at, if they can reach the top of it: nobody means the piece they stand on when they
    /// point at the one beside it.
    pub(super) fn ice_meant(&self, eye: Vec2, aim: Vec2) -> Option<P> {
        let p = (aim.x.floor() as i32, aim.y.floor() as i32);
        let to = vec2(p.0 as f32 + 0.5, p.1 as f32 - 0.01) - eye;
        let near = to.length() <= super::player::REACH && to.y > 0.0;
        let ice = near && is_ice(self.world.get(p.0, p.1)) && !self.world.solid(p.0, p.1 - 1);
        (ice && self.first_solid(eye, to.normalize(), to.length()).is_none()).then_some(p)
    }
    /// Is this the ice under their own feet while they point at something beside it? A hole is open sooner than one lets
    /// go of the button.
    pub(super) fn ice_spared(&self, p: P, aim: Vec2) -> bool {
        let b = &self.player.body;
        let under =
            (b.pos.y + 0.05).floor() as i32 == p.1 && (b.pos.x - p.0 as f32 - 0.5).abs() < 0.5 + b.w * 0.5;
        under && aim.x.floor() as i32 != p.0 && is_ice(self.world.get(p.0, p.1))
    }
    /// A hammer blow runs on into the ice beside it.
    pub(super) fn ice_struck(&mut self, x: i32, y: i32) {
        if !self.player.held().is_some_and(|s| hammers(s.id)) {
            return;
        }
        for x in [x - 1, x + 1] {
            let t = self.world.get(x, y);
            if is_ice(t) {
                let d = self.world.damage.entry((x, y)).or_insert(0.0);
                *d = (*d + tile_def(t).hard * 0.3).min(tile_def(t).hard * 0.9);
            }
        }
    }
    /// Where the auger stands if it is turned now, and how far through it is: in the ice right
    /// before the feet, on the side of the cursor.
    pub fn bore_at(&self, aim: Vec2) -> Option<(P, f32)> {
        let b = &self.player.body;
        let foot = (b.pos.y + 0.05).floor() as i32;
        let spot = |side: f32| {
            let x = (b.pos.x + side * BEFORE).floor() as i32;
            let y = (foot - 1..=foot + 1).find(|y| self.world.solid(x, *y))?;
            let t = self.world.get(x, y);
            let done = self.world.damage.get(&(x, y)).copied().unwrap_or(0.0) / tile_def(t).hard;
            is_ice(t).then_some(((x, y), done))
        };
        let side = if aim.x < b.pos.x { -1.0 } else { 1.0 };
        let (here, there) = (spot(side), spot(-side));
        // The step up to a hole may carry them past the cursor. What was begun goes on.
        let begun = |s: &(P, f32)| s.1 > here.map_or(0.0, |h| h.1);
        there.filter(|s| (aim.x - b.pos.x).abs() < 1.0 && begun(s)).or(here)
    }
    /// How fast to step so that the auger stands at arm's length, while it is being turned.
    pub(super) fn bore_step(&self, input: &Input) -> Option<f32> {
        let auger = self.player.held().is_some_and(|s| item_def(s.id).kind == ItemKind::Auger);
        if !auger || !input.main || input.x != 0.0 {
            return None;
        }
        let ((x, _), _) = self.bore_at(input.aim)?;
        let off = x as f32 + 0.5 - self.player.body.pos.x;
        Some(((off - off.signum() * ARM) * 8.0).clamp(-2.5, 2.5))
    }
    /// Turns the auger: a clean hole one tile wide through all the ice there is.
    pub(super) fn bore(&mut self, input: &Input) {
        self.player.cooldown = TURN;
        let at = self.player.body.center();
        let Some(((x, top), _)) = self.bore_at(input.aim) else {
            if input.main_hit {
                self.say(at - vec2(0.0, 1.4), "It only bites on ice", [200, 224, 240]);
                self.fx_at(Sfx::Deny, at);
            }
            return;
        };
        self.player.swing = 1.0;
        let hard = tile_def(self.world.get(x, top)).hard;
        let d = self.world.damage.entry((x, top)).or_insert(0.0);
        *d += hard * TURN / DRILL;
        let through = *d >= hard - 1e-4;
        let mouth = vec2(x as f32 + 0.5, top as f32);
        self.fx_at(Sfx::Auger, mouth);
        self.fx.push(Fx::Burst { at: mouth, color: [232, 244, 252], n: 3, up: 3.0 });
        self.noise(at, 0.25, true);
        if through {
            let rows = (0..4).take_while(|d| is_ice(self.world.get(x, top + d))).count() as i32;
            for y in (top..top + rows).rev() {
                self.world.set(x, y, tile::AIR);
            }
            self.fx.push(Fx::Break { at: tile_center(x, top), tile: tile::THIN_ICE, flow: 0, mine: true });
            self.ice_opened(x, top);
        }
    }

    /// Ice in the Stores keeps fresh food for a night: a block for every 20 pieces, used up as it
    /// melts. Returns whether there was enough.
    pub(super) fn ice_keeps(&mut self, fresh: u32) -> bool {
        let need = fresh.div_ceil(20);
        if need == 0 || self.stores.get(item::ICE) < need {
            return false;
        }
        self.stores.take(item::ICE, need);
        true
    }
}

fn flies(ai: Ai) -> bool {
    use Ai::{Burrow, Fly, Ghost, Guide, Hush, Listener, Moth, Tether, Trail};
    matches!(ai, Fly | Moth | Ghost | Hush | Listener | Guide | Trail | Tether | Burrow)
}
fn hammers(id: super::db::ItemId) -> bool {
    matches!(id, item::HAMMER_COPPER | item::HAMMER_SILVER | item::TUSK_MAUL | item::CLUB)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::ItemId;
    use crate::sim::fishing::Fight;
    use crate::sim::game::DAY_SECS;
    use crate::sim::inv::Stack;
    use crate::sim::nature::Line;
    use crate::sim::save;
    use crate::sim::season::Now;
    use crate::sim::waters::Water;
    use crate::sim::world::Omen;
    use crate::sim::worldgen;

    /// The green woods, where a pond has a real winter and a real summer, and the snow country,
    /// where ice grows as thick as it ever does.
    const GREEN: u8 = 0;
    const SNOW: u8 = 1;

    /// A world on a day of the year whose home lies in a country, with the player on the bank of
    /// the pond near home and nobody else about. Its first winter has no day out of character.
    fn pond_in(country: u8, day: f32) -> (Game, Water) {
        let seeds = (1..).filter(|s| worldgen::preview(*s).climate == country);
        for seed in seeds {
            let mut g = Game::new(seed);
            let h = g.world.hearth.0;
            let k = g.world.waters_near(h - 130, h + 130).into_iter().find(|k| k.kind == Kind::Pond);
            let k = k.expect("a pond near home");
            // Deep enough for all the ice there can be.
            let odd = (15..26).any(|d| Now::at(&g.world.now, seed, false, f64::from(d)).odd.is_some());
            if k.depth(k.x) <= THICKEST || odd {
                continue;
            }
            g.mobs.clear();
            g.kin.clear();
            g.player.teleport(ashore(&k));
            g.keep_world();
            g.set_date(day);
            return (g, k);
        }
        unreachable!("there is always another seed")
    }
    fn pond(day: f32) -> (Game, Water) {
        pond_in(GREEN, day)
    }
    /// The same at the first moment of winter when the ice is nowhere thinner than this, in tiles.
    fn iced(country: u8, thick: f32) -> (Game, Water) {
        let (mut g, k) = pond_in(country, 9.0);
        let shores: Vec<_> =
            (k.x - k.half..=k.x + k.half).map(|x| (x, g.world.shore(x).expect("water").0)).collect();
        let long = g.world.omen == Omen::LongNights;
        for t in (1700..2400).map(|t| f64::from(t) / 100.0) {
            g.world.now = Now::at(&g.world.now, g.world.seed, long, t);
            if shores.iter().all(|(x, s)| g.world.ice_due(*x, s) >= thick) {
                g.set_date(t as f32);
                return (g, k);
            }
        }
        panic!("the ice never gets {thick} thick there")
    }
    fn ashore(k: &Water) -> Vec2 {
        vec2((k.x - k.half - 2) as f32 + 0.5, (k.level - 1) as f32)
    }
    fn hold(g: &mut Game, id: Option<ItemId>) {
        g.player.bag.0.iter_mut().for_each(|s| *s = None);
        g.player.bag.0[0] = id.map(|id| Stack { id, n: 1 });
        g.player.sel = 0;
    }
    fn run(g: &mut Game, secs: f32, input: &Input) {
        until(g, secs, |_| input.clone(), |_| false);
    }
    /// Seconds until `done`, up to `most`.
    fn until(g: &mut Game, most: f32, input: impl Fn(&Game) -> Input, done: impl Fn(&Game) -> bool) -> f32 {
        let mut t = 0.0;
        while t < most && !done(g) {
            let i = input(g);
            g.step(&i);
            g.fx.clear();
            g.mobs.clear();
            t += DT;
        }
        t
    }
    /// Lets the calendar run on without playing it out: every column is seen a few times at each stop.
    fn wait(g: &mut Game, days: f64, stops: u32, k: &Water) {
        for _ in 0..stops {
            let t = f64::from(g.day) + f64::from(g.time) + days / f64::from(stops);
            (g.day, g.time) = (t as u32, t.fract() as f32);
            g.now_fit();
            for i in 0..k.half * 2 + 9 {
                let x = k.x - k.half - 4 + (i * 7) % (k.half * 2 + 9);
                (0..2).for_each(|_| g.ice_visit(x));
            }
            for t in 0..6 {
                g.world.step(g.tick + t);
            }
            g.tick += 6;
        }
    }
    /// The first four rows of every column: which ice there is, or 0.
    fn ice(g: &Game, k: &Water) -> Vec<[TileId; 4]> {
        let at = |x: i32, d: i32| Some(g.world.get(x, k.level + d)).filter(|t| is_ice(*t)).unwrap_or(0);
        (k.x - k.half..=k.x + k.half).map(|x| [0, 1, 2, 3].map(|d| at(x, d))).collect()
    }
    fn frozen(g: &Game, k: &Water) -> i32 {
        ice(g, k).iter().filter(|c| c[0] != 0).count() as i32
    }
    fn all_of(k: &Water) -> i32 {
        k.half * 2 + 1
    }
    fn whole(g: &Game, k: &Water) -> i64 {
        g.world.water_in((k.x - k.half - 12, k.level - 12), (k.x + k.half + 12, k.level + k.deep + 8))
    }
    /// Rows of ice in a column.
    fn thick(g: &Game, k: &Water, x: i32) -> i32 {
        (0..4).filter(|d| is_ice(g.world.get(x, k.level + d))).count() as i32
    }
    /// Cuts a hole right through, as a tool would.
    fn cut(g: &mut Game, k: &Water, x: i32) {
        for y in k.level..k.level + 4 {
            if is_ice(g.world.get(x, y)) {
                g.break_tile(x, y, 0, true);
            }
        }
    }

    #[test]
    fn many_years_of_ice_give_back_every_drop() {
        let (mut g, k) = pond(8.5);
        let water = whole(&g, &k);
        assert_eq!(water, (k.x - k.half..=k.x + k.half).map(|x| i64::from(k.depth(x)) * 100).sum::<i64>());
        let (mut most, mut skins, mut winters) = (0, 0, 0);
        let mut closed = false;
        for step in 0..24 * 8 * 30 {
            wait(&mut g, 0.125, 1, &k);
            assert_eq!(whole(&g, &k), water, "stop {step}, day {:.2}", g.world.now.t);
            let n = frozen(&g, &k);
            // A cold snap late in autumn may put a skin on the banks for a night.
            if (4.0..15.0).contains(&(g.world.now.turn * 24.0)) {
                assert_eq!(n, 0, "ice in the warm part of the year");
                winters += i32::from(std::mem::take(&mut closed));
            }
            closed |= n == all_of(&k);
            most = most.max(ice(&g, &k).iter().filter(|c| c[1] == tile::LAKE_ICE).count());
            skins += usize::from(ice(&g, &k).iter().any(|c| c[0] == tile::THIN_ICE));
        }
        assert!(winters >= 29, "it closed in {winters} winters of 30");
        assert!(most as i32 > k.half, "two rows thick at the coldest: {most}");
        assert!(skins > 100, "thin at first and at last: {skins}");
        // And open water is all there is again.
        g.set_date(9.0);
        assert_eq!((frozen(&g, &k), whole(&g, &k)), (0, water));
    }

    #[test]
    fn it_closes_from_the_banks_and_goes_in_gaps() {
        let (mut g, k) = pond(17.9);
        let (mut first, mut half) = (None, false);
        while frozen(&g, &k) < all_of(&k) {
            wait(&mut g, 0.02, 1, &k);
            assert!(g.world.now.t < 22.0, "it never closed");
            let c = ice(&g, &k);
            // Half way it is closed along the banks and open in the middle.
            if !half && c.iter().filter(|c| c[0] != 0).count() * 2 >= c.len() {
                half = true;
                let edge = |shut: bool| {
                    let v = (0..c.len()).filter(|i| (c[*i][0] != 0) == shut).map(|i| i.min(c.len() - 1 - i));
                    let v: Vec<_> = v.collect();
                    v.iter().sum::<usize>() as f32 / v.len().max(1) as f32
                };
                assert!(edge(true) * 1.6 < edge(false), "{} and {} from the bank", edge(true), edge(false));
            }
            if first.is_none() && c.iter().any(|c| c[0] != 0) {
                first = Some(g.world.now.t);
                assert!(c[0][0] != 0 || c[c.len() - 1][0] != 0, "it begins at a bank");
                assert_eq!(c[c.len() / 2][0], 0, "and not in the middle");
            }
        }
        let took = g.world.now.t - first.expect("a first skin");
        assert!((0.15..2.5).contains(&took), "from the first skin to closed: {took:.2} days");
        // In spring it breaks into floes before it is gone.
        g.set_date(23.9);
        let mut floes = 0;
        while frozen(&g, &k) > 0 {
            wait(&mut g, 0.01, 1, &k);
            let parts = ice(&g, &k).windows(2).filter(|w| (w[0][0] != 0) != (w[1][0] != 0)).count();
            floes = floes.max(parts);
            assert!(g.world.now.t < 29.0, "it never went");
        }
        assert!(floes >= 3, "floes with water between them: {floes}");
    }

    #[test]
    fn springs_stay_open_and_the_sea_comes_last() {
        let g = Game::new(3);
        let of = |kind: Kind| {
            let k = (-60..60).filter_map(|c| g.world.water_of(c)).find(|k| k.kind == kind);
            k.unwrap_or_else(|| panic!("no {kind:?}"))
        };
        let mut w = worldgen::generate(3);
        let mut due = |kind: Kind, land: usize, day: f64| {
            let k = of(kind);
            w.now = Now::at(&w.now, w.seed, false, day);
            // The same frost for every one of them, whatever land it lies in.
            w.now.frost = [w.now.frost[land]; LANDS];
            w.ice_due(k.x, &Shore { y: k.level, west: k.half, east: k.half, deep: k.depth(k.x) })
        };
        let mut first =
            |kind: Kind| (17 * 24..30 * 24).map(|h| f64::from(h) / 24.0).find(|d| due(kind, 4, *d) > 0.0);
        let days = [Kind::Pond, Kind::Lake, Kind::River, Kind::Sea].map(|k| first(k).expect("it freezes"));
        assert!(days.windows(2).all(|w| w[0] < w[1]), "{days:?}");
        assert!(days[3] - days[0] > 1.5, "{days:?}");
        assert_eq!(first(Kind::Spring), None);
        // Even in the snow country, where the winter hardly ends.
        assert!((0..24).all(|d| due(Kind::Spring, 1, f64::from(d) + 24.0) == 0.0));
    }

    #[test]
    fn nobody_is_frozen_in_and_what_floats_is_lifted() {
        let (mut g, k) = pond(17.0);
        g.player.teleport(vec2(k.x as f32 + 0.5, k.level as f32 + 1.2));
        // One lies on a stone where the water is a tile deep, the other sinks in the middle.
        let shoal = k.x + k.half - 2;
        (k.level + 1..k.level + k.depth(shoal)).for_each(|y| g.world.put(shoal, y, tile::STONE));
        for x in [shoal, k.x + 3] {
            g.drop_item(vec2(x as f32 + 0.5, k.level as f32 + 0.5), item::WOOD, 1);
            g.drops.last_mut().expect("it").body.vel = Vec2::ZERO;
        }
        run(&mut g, 1.5, &Input { jump: true, ..Default::default() });
        for _ in 0..40 {
            // Up at the top each time the ice comes on.
            g.player.teleport(vec2(k.x as f32 + 0.5, k.level as f32 + 1.2));
            wait(&mut g, 0.1, 1, &k);
            for d in &g.drops {
                let (x, y) = (d.body.pos.x.floor() as i32, (d.body.pos.y - 0.05).floor() as i32);
                assert!(!is_ice(g.world.get(x, y)), "shut in the ice at {:?}", d.body.pos);
            }
            let b = &g.player.body;
            let boxed = |x: i32, y: i32| {
                is_ice(g.world.get(x, y))
                    && b.pos.x + b.w * 0.5 > x as f32 + 0.01
                    && b.pos.x - b.w * 0.5 < x as f32 + 0.99
                    && b.pos.y > y as f32 + 0.02
                    && b.pos.y - b.h < y as f32 + 0.98
            };
            for y in k.level..k.level + 4 {
                assert!((k.x - 2..k.x + 3).all(|x| !boxed(x, y)), "day {:.1}", g.world.now.t);
            }
            run(&mut g, 0.3, &Input { jump: true, ..Default::default() });
        }
        assert!(frozen(&g, &k) > k.half, "it froze round them");
        assert!(!is_ice(g.world.get(k.x, k.level)), "and left them their hole");
        assert!(g.drops.iter().any(|d| (d.body.pos.y - k.level as f32).abs() < 0.05), "one lies on the ice");
        // And they climb out onto the edge.
        let out = until(
            &mut g,
            8.0,
            |g| Input { x: 1.0, jump: true, jump_hit: g.tick.is_multiple_of(20), ..Default::default() },
            |g| g.player.body.ground && !g.player.body.wet && g.player.body.pos.y < k.level as f32 + 0.1,
        );
        assert!(out < 6.0, "stuck in the hole for {out} s");
    }

    #[test]
    fn thin_ice_warns_before_it_breaks() {
        let (mut g, k) = iced(GREEN, 0.12);
        let y = k.level as f32;
        assert_eq!(g.world.get(k.x, k.level), tile::THIN_ICE);
        g.player.teleport(vec2(k.x as f32 + 0.5, y));
        let (mut t, mut said, mut fell) = (0.0f32, None, None);
        while t < 6.0 && fell.is_none() {
            g.step(&Input::default());
            t += DT;
            for f in g.fx.drain(..) {
                if let Fx::Sound(Sfx::IceCreak | Sfx::IceCrack, _) = f {
                    said = said.or(Some(t));
                }
            }
            if g.player.body.wet {
                fell = Some(t);
            }
        }
        let (said, fell) = (said.expect("a creak"), fell.expect("a fall"));
        assert!((1.2..2.4).contains(&fell), "it broke after {fell:.2} s");
        assert!(fell - said > 0.8, "warned at {said:.2} s, broke at {fell:.2} s");
        // From the first creak there is time to think, and to get off to where it is thicker.
        let (mut g, k) = iced(GREEN, 0.12);
        g.player.teleport(vec2(k.x as f32 + 0.5, y));
        run(&mut g, said + 0.45, &Input::default());
        let far = (k.x + k.half + 1) as f32;
        let took = until(
            &mut g,
            8.0,
            |_| Input { x: 1.0, ..Default::default() },
            |g| g.player.body.pos.x > far || g.player.body.wet,
        );
        assert!(!g.player.body.wet && took < 6.0, "fell through at {:?}", g.player.body.pos);
        // Running right over it works, as long as nobody stops.
        let (mut g, k) = iced(GREEN, 0.12);
        g.player.teleport(vec2((k.x - k.half + 1) as f32, y));
        let took = until(
            &mut g,
            8.0,
            |_| Input { x: 1.0, ..Default::default() },
            |g| g.player.body.pos.x > far || g.player.body.wet,
        );
        assert!(!g.player.body.wet && took < 6.0, "fell through at {:?}", g.player.body.pos);
    }

    #[test]
    fn solid_ice_carries_anyone() {
        let (mut g, k) = iced(GREEN, 0.7);
        assert!(ice(&g, &k).iter().all(|c| c[0] == tile::LAKE_ICE), "{:?}", ice(&g, &k));
        g.player.teleport(vec2(k.x as f32 + 0.5, k.level as f32));
        run(&mut g, 20.0, &Input::default());
        run(&mut g, 6.0, &Input { jump: true, jump_hit: true, ..Default::default() });
        assert!(!g.player.body.wet && g.world.get(k.x, k.level) == tile::LAKE_ICE);
        assert!(g.world.damage.is_empty(), "and it has not a crack in it");
    }

    #[test]
    fn ice_is_slippery_but_it_can_be_steered() {
        let (mut g, k) = iced(GREEN, 0.7);
        g.player.teleport(vec2((k.x - k.half + 2) as f32, k.level as f32));
        run(&mut g, 0.1, &Input::default());
        let right = Input { x: 1.0, ..Default::default() };
        run(&mut g, 0.6, &right);
        let (fast, at) = (g.player.body.vel.x, g.player.body.pos.x);
        assert!(fast > 5.0, "{fast}");
        // Letting go glides on a good way, turning about stops within a second.
        run(&mut g, 0.5, &Input::default());
        let glide = g.player.body.pos.x - at;
        assert!(g.player.body.vel.x > fast * 0.5 && glide > 2.0, "{glide}");
        let stop =
            until(&mut g, 2.0, |_| Input { x: -1.0, ..Default::default() }, |g| g.player.body.vel.x <= 0.0);
        assert!(stop < 0.5, "{stop}");
    }

    #[test]
    fn a_fall_through_the_ice_is_never_a_trap() {
        // Under the middle of the thickest ice there is, with bare hands and only the will to get up.
        let (mut g, k) = iced(SNOW, 2.6);
        assert_eq!(thick(&g, &k, k.x), THICKEST);
        hold(&mut g, None);
        let under = (k.level + THICKEST) as f32;
        g.player.teleport(vec2(k.x as f32 + 0.5, under + g.player.body.h + 0.05));
        let up = |g: &Game| Input {
            x: if g.tick % 90 < 60 { 1.0 } else { -1.0 },
            jump: true,
            jump_hit: g.tick.is_multiple_of(20),
            ..Default::default()
        };
        let (hp, water) = (g.player.hp, whole(&g, &k));
        let took = until(&mut g, 20.0, up, |g| g.player.body.ground && !g.player.body.wet);
        assert!(took < 12.0, "{took:.1} s, at {:?}", g.player.body.pos);
        assert!(g.player.hp > hp * 0.5, "{} left", g.player.hp);
        assert_eq!(whole(&g, &k), water);
    }

    #[test]
    fn anything_opens_ice_each_at_its_own_pace() {
        let open = |id: Option<ItemId>, country: u8, due: f32| {
            let (mut g, k) = iced(country, due);
            let (x, was) = (k.x, [-1, 0, 1].map(|d| thick(&g, &k, k.x + d)));
            hold(&mut g, id);
            g.player.teleport(vec2(x as f32 - 0.4, k.level as f32));
            let aim = vec2(x as f32 + 0.5, k.level as f32 + 0.5);
            let dig = |g: &Game| Input {
                main: true,
                main_hit: g.tick.is_multiple_of(30),
                aim,
                ..Default::default()
            };
            let took = until(&mut g, 14.0, dig, |g| !is_ice(g.world.get(x, k.level)));
            (took, was, g, k)
        };
        let pace = |id| open(id, GREEN, 0.7).0;
        let (pick, axe, shovel) =
            (pace(Some(item::PICK_FLINT)), pace(Some(item::AXE_FLINT)), pace(Some(item::SHOVEL_FLINT)));
        let (hammer, blade, hands) = (pace(Some(item::CLUB)), pace(Some(item::DAGGER_FLINT)), pace(None));
        let all = format!(
            "pick {pick:.2} axe {axe:.2} shovel {shovel:.2} hammer {hammer:.2} blade {blade:.2} hands {hands:.2}"
        );
        assert!(hammer <= pick && pick < axe && axe < shovel && shovel < blade && blade < hands, "{all}");
        assert!((2.5..5.0).contains(&hands), "bare hands take a while, not an evening: {all}");
        assert!(open(None, GREEN, 0.12).0 < 1.6, "a skin is nothing");
        // The auger does not care how thick it is, and leaves a clean hole one tile wide.
        for (country, due, want) in [(GREEN, 0.7, 1), (SNOW, 2.6, THICKEST)] {
            let (took, was, g, k) = open(Some(item::ICE_AUGER), country, due);
            assert_eq!(was[1], want);
            assert!((1.8..2.3).contains(&took), "{want} rows took {took:.2} s");
            assert_eq!([-1, 1].map(|d| thick(&g, &k, k.x + d)), [was[0], was[2]], "the edges stay");
            let o = g.opening(k.x, k.level).expect("a hole right through");
            assert_eq!((o.wide, o.thick), (1, want));
        }
    }

    #[test]
    fn the_auger_stands_at_arms_length_and_nobody_falls_into_their_own_hole() {
        for (from, side) in [0.05, 0.35, 0.65, 0.95].into_iter().flat_map(|f| [(f, -1.0), (f, 1.0)]) {
            // With the cursor right by the feet, and far off.
            for far in [0.2, 5.0] {
                let (mut g, k) = iced(GREEN, 0.7);
                hold(&mut g, Some(item::ICE_AUGER));
                g.player.teleport(vec2(k.x as f32 + from, k.level as f32));
                let aim = g.player.body.pos + vec2(side * far, 0.3);
                let holes = |g: &Game| {
                    let open = |x: &i32| !is_ice(g.world.get(*x, k.level));
                    (k.x - 3..=k.x + 3).filter(open).collect::<Vec<_>>()
                };
                let turn = Input { main: true, aim, ..Default::default() };
                let took = until(&mut g, 4.0, |_| turn.clone(), |g| !holes(g).is_empty());
                let off = holes(&g)[0] as f32 + 0.5 - g.player.body.pos.x;
                assert!((0.6..0.95).contains(&(off * side)) && took < 2.3, "{off} off after {took:.1} s");
                run(&mut g, 1.0, &Input::default());
                assert!(!g.player.body.wet && holes(&g).len() == 1, "from {from} {side}: {:?}", holes(&g));
            }
        }
    }

    #[test]
    fn a_pick_opens_the_ice_one_points_at_and_never_the_floor_one_stands_on() {
        let (mut g, k) = iced(GREEN, 0.7);
        hold(&mut g, Some(item::PICK_COPPER));
        g.player.teleport(vec2(k.x as f32 - 0.5, k.level as f32));
        // The middle of the ice beside them. The straight way there leads through the ice under their feet.
        let at =
            Input { main: true, aim: vec2(k.x as f32 + 0.5, k.level as f32 + 0.5), ..Default::default() };
        assert_eq!(g.dig_target(at.aim), Some((k.x, k.level)));
        let took = until(&mut g, 6.0, |_| at.clone(), |g| g.opening(k.x, k.level).is_some());
        assert!(took < 4.0, "not through after {took} s");
        // They hold the button a while longer, and stay dry.
        run(&mut g, 3.0, &at);
        assert!(!g.player.body.wet && is_ice(g.world.get(k.x - 1, k.level)), "{:?}", ice(&g, &k));
        // Whoever points at their own feet means it.
        let own =
            Input { main: true, aim: vec2(k.x as f32 - 0.5, k.level as f32 + 0.5), ..Default::default() };
        assert!(until(&mut g, 6.0, |_| own.clone(), |g| g.player.body.wet) < 5.0);
    }

    #[test]
    fn what_a_fire_began_to_melt_freezes_again() {
        let (mut g, k) = iced(GREEN, 0.7);
        g.player.teleport(ashore(&k));
        g.world.put(k.x, k.level - 1, tile::CAMPFIRE);
        run(&mut g, 12.0, &Input::default());
        let melted = |g: &Game| g.world.damage.iter().filter(|d| is_ice(g.world.get(d.0.0, d.0.1))).count();
        assert!(melted(&g) >= 5, "a bowl around the fire: {}", melted(&g));
        g.world.put(k.x, k.level - 1, tile::AIR);
        run(&mut g, 20.0, &Input::default());
        assert!(melted(&g) > 0, "not in a moment");
        run(&mut g, 60.0, &Input::default());
        assert_eq!((melted(&g), frozen(&g, &k)), (0, all_of(&k)));
    }

    #[test]
    fn the_underside_runs_on_from_bank_to_bank() {
        // No teeth at any moment while it grows: thickest at the banks, and thinner towards the middle by a row at a
        // time, never up and down. Water that is still open may lie between.
        for country in [GREEN, SNOW] {
            let (mut g, k) = pond_in(country, 9.0);
            let shores = (k.x - k.half..=k.x + k.half).map(|x| (x, g.world.shore(x).expect("water").0));
            let shores: Vec<_> = shores.filter(|(_, s)| s.deep > THICKEST).collect();
            let (long, mut most) = (g.world.omen == Omen::LongNights, 0);
            for t in (1700..2400).step_by(2).map(|t| f64::from(t) / 100.0) {
                g.world.now = Now::at(&g.world.now, g.world.seed, long, t);
                if g.world.frost_at(k.x).melted > 0.0 {
                    continue;
                }
                let deep: Vec<i32> =
                    shores.iter().map(|(x, s)| rows(g.world.ice_due(*x, s), s.deep).0).collect();
                let ice = deep.windows(2).filter(|w| w[0] > 0 && w[1] > 0);
                let steps: Vec<i32> = ice.map(|w| (w[0] - w[1]).abs()).filter(|d| *d > 0).collect();
                assert!(steps.len() <= 4 && steps.iter().all(|d| *d == 1), "{country} {t}: {deep:?}");
                most = most.max(deep.into_iter().max().unwrap_or(0));
            }
            assert!(most > 1, "{country}: {most} rows at most");
        }
    }

    #[test]
    fn a_hole_skins_over_then_shuts_unless_something_keeps_it_open() {
        let (mut g, k) = pond(21.0);
        let x = k.x + 1;
        assert!(is_ice(g.world.get(x, k.level)));
        cut(&mut g, &k, x);
        let o = g.opening(x, k.level).expect("a hole");
        let secs = o.closes.expect("it will close");
        assert!(o.wide == 1 && (40.0..400.0).contains(&secs), "{o:?}");
        assert_eq!(g.opening(x + 1, k.level), None, "ice is not a hole");
        // Just before that time it is open, and soon after it has a skin.
        wait(&mut g, f64::from(secs * 0.85 / DAY_SECS), 6, &k);
        assert!(g.opening(x, k.level).is_some());
        wait(&mut g, f64::from(secs * 0.4 / DAY_SECS), 6, &k);
        assert_eq!(g.world.get(x, k.level), tile::THIN_ICE, "a skin first");
        let mut t = 0.0;
        while g.world.get(x, k.level) == tile::THIN_ICE && t < 2.0 {
            wait(&mut g, 0.02, 1, &k);
            t += 0.02;
        }
        assert!(
            (0.1..1.5).contains(&t) && g.world.get(x, k.level) == tile::LAKE_ICE,
            "shut after {t:.2} days"
        );
        // A fire on a slab beside it, or somebody's line in it, and it stays as it is.
        for keeper in ["a fire", "a line", "a guest's line", "a fish under the ice"] {
            let (mut g, k) = pond(21.0);
            let x = k.x + 1;
            cut(&mut g, &k, x);
            let hook = vec2(x as f32 + 0.5, k.level as f32);
            let line = Line { bobber: hook, vel: Vec2::ZERO, wait: 99.0, lava: false, fight: None };
            let i = g.add_guest(9);
            match keeper {
                "a fire" => {
                    g.world.put(x + 2, k.level - 1, tile::STONE);
                    g.world.put(x + 2, k.level - 2, tile::CAMPFIRE);
                }
                "a line" => g.ext.nature.line = Some(line),
                "a guest's line" => g.ext.guests[i].line = Some(line),
                _ => {
                    // It swims about, and the line still runs through the hole it was hooked in.
                    let mut fight = Fight::new(0, 3.0, 6.0, hook, 5);
                    fight.lid = true;
                    let bobber = hook + vec2(-3.0, 1.0);
                    g.ext.nature.line = Some(Line { bobber, fight: Some(fight), ..line });
                }
            }
            wait(&mut g, 1.5, 60, &k);
            let o = g.opening(x, k.level).unwrap_or_else(|| panic!("{keeper} did not keep it open"));
            assert_eq!(o.closes, None);
            // Then it goes, and the cold comes back.
            g.world.set(x + 2, k.level - 2, tile::AIR);
            (g.ext.nature.line, g.ext.guests[i].line) = (None, None);
            assert!(g.opening(x, k.level).expect("still open").closes.expect("not for long") > 20.0);
            wait(&mut g, 1.0, 40, &k);
            assert_eq!(g.opening(x, k.level), None);
        }
    }

    #[test]
    fn a_hole_dug_half_way_is_no_hole_and_leaves_nothing_behind() {
        let (mut g, k) = iced(SNOW, 2.6);
        let (x, water) = (k.x, whole(&g, &k));
        g.break_tile(x, k.level, 0, true);
        assert_eq!((thick(&g, &k, x), g.opening(x, k.level)), (THICKEST - 1, None), "water lies on the ice");
        // What is left waits for the next blow, and later freezes in again.
        wait(&mut g, 0.02, 3, &k);
        assert_eq!(thick(&g, &k, x), THICKEST - 1);
        wait(&mut g, 1.0, 40, &k);
        assert_eq!((thick(&g, &k, x), g.world.get(x, k.level)), (THICKEST, tile::LAKE_ICE));
        assert!(g.ext.year.holes.is_empty(), "and nobody remembers it: {:?}", g.ext.year.holes);
        // Left like that until the thaw it goes with the rest, from below.
        let (mut g, k) = pond(23.2);
        let x = (k.x - k.half..k.x + k.half).find(|x| thick(&g, &k, *x) == 2).expect("two rows somewhere");
        g.break_tile(x, k.level, 0, true);
        while g.world.now.t < 27.0 {
            wait(&mut g, 0.05, 1, &k);
        }
        assert_eq!((frozen(&g, &k), thick(&g, &k, x)), (0, 0), "ice under open water in spring");
        assert_eq!(
            whole(&g, &k),
            (k.x - k.half..=k.x + k.half).map(|x| i64::from(k.depth(x)) * 100).sum::<i64>()
        );
        assert!(water > 0);
    }

    #[test]
    fn fire_melts_a_way_through() {
        // Seconds until there is open water all the way down beside a fire on a slab.
        let melt = |fire: TileId, country: u8, thick: f32, most: f32| {
            let (mut g, k) = iced(country, thick);
            let (dx, dy) = if fire == tile::TORCH { (1, 1) } else { (2, 2) };
            if fire != tile::TORCH {
                g.world.put(k.x + dx, k.level - 1, tile::STONE);
            }
            g.world.put_wall(k.x + dx, k.level - dy, tile::PLANKS);
            g.world.put(k.x + dx, k.level - dy, fire);
            let water = whole(&g, &k);
            let took = until(&mut g, most, |_| Input::default(), |g| g.opening(k.x, k.level).is_some());
            assert_eq!(whole(&g, &k), water);
            took
        };
        let (one, three) = (melt(tile::CAMPFIRE, GREEN, 0.7, 120.0), melt(tile::CAMPFIRE, SNOW, 2.6, 200.0));
        assert!((15.0..45.0).contains(&one), "one row: {one:.0} s");
        assert!(three > one * 2.0 && three < 150.0, "three rows: {three:.0} s");
        let (torch, skin) = (melt(tile::TORCH, GREEN, 0.7, 120.0), melt(tile::TORCH, GREEN, 0.12, 120.0));
        assert!((30.0..80.0).contains(&torch), "a torch: {torch:.0} s");
        assert!(skin < torch * 0.6, "a torch on a skin: {skin:.0} s");
    }

    #[test]
    fn a_roof_keeps_new_ice_away_but_does_not_melt_what_is_there() {
        // A long roof put up over the water in autumn: under the heart of it the pond stays open.
        let roof = |g: &mut Game, k: &Water| {
            (k.x - k.half - 4..=k.x + k.half + 4).for_each(|x| g.world.put(x, k.level - 5, tile::PLANKS));
        };
        let (mut g, k) = pond(17.0);
        roof(&mut g, &k);
        wait(&mut g, 4.5, 60, &k);
        assert_eq!(frozen(&g, &k), 0, "{:?}", ice(&g, &k));
        // Put up in midwinter it changes nothing, and in the thaw the ice goes as it does outside.
        let ((mut g, k), (mut open, _)) = (pond(21.5), pond(21.5));
        roof(&mut g, &k);
        wait(&mut g, 1.5, 40, &k);
        wait(&mut open, 1.5, 40, &k);
        assert!(frozen(&g, &k) == all_of(&k) && ice(&g, &k) == ice(&open, &k), "{:?}", ice(&g, &k));
        while g.world.now.t < 27.0 {
            wait(&mut g, 0.05, 1, &k);
        }
        assert_eq!(frozen(&g, &k), 0);
    }

    #[test]
    fn a_quake_makes_no_stones_of_ice() {
        let (mut g, k) = pond(21.5);
        let (was, water) = (ice(&g, &k), whole(&g, &k));
        g.world.shake_loose(k.x, k.level, 14);
        (0..200).for_each(|t| g.world.step(t));
        assert_eq!((ice(&g, &k), whole(&g, &k)), (was, water));
    }

    #[test]
    fn kin_walk_on_solid_ice_and_find_a_way_over_thin_ice() {
        let (g, k) = iced(GREEN, 0.7);
        let y = k.level - 1;
        let foot = |g: &Game, x: i32| (y - 6..y + 4).find(|y| path::floor(&g.world, x, *y)).expect("ground");
        let way = |g: &Game, k: &Water, max: usize| {
            let (west, east) = (k.x - k.half - 2, k.x + k.half + 2);
            let to = (east, foot(g, east));
            path::find(&g.world, (west, foot(g, west)), to, max, |p| p == to)
        };
        let on = |g: &Game, r: &[P], t: TileId| r.iter().filter(|p| g.world.get(p.0, p.1 + 1) == t).count();
        let r = way(&g, &k, 6000).expect("over the ice");
        assert!(on(&g, &r, tile::LAKE_ICE) as i32 > k.half, "solid ice is ground: {r:?}");
        // Half of it is thin: over a bridge if there is one, else quickly across.
        let (mut g, k) = iced(GREEN, 0.12);
        let r = way(&g, &k, 1500).expect("thin ice is no wall to them");
        assert!(on(&g, &r, tile::THIN_ICE) > 2);
        let (deck, ends) = (k.level - 4, [k.x - k.half - 2, k.x + k.half + 2].map(|x| (x, foot(&g, x))));
        (ends[0].0 + 1..ends[1].0).for_each(|x| g.world.put(x, deck, tile::PLATFORM));
        for (x, y) in ends {
            (deck..=y).for_each(|y| g.world.put(x, y, tile::LADDER));
        }
        let r = path::find(&g.world, ends[0], ends[1], 6000, |p| p == ends[1]).expect("over the bridge");
        assert_eq!(on(&g, &r, tile::THIN_ICE), 0, "{r:?}");
    }

    #[test]
    fn kin_walk_off_ice_that_is_about_to_go() {
        let (mut g, k) = pond(23.5);
        // On to the thaw, until the ice in the middle will not last.
        while !g.ice_poor(k.x, k.level) {
            wait(&mut g, 0.02, 1, &k);
            assert!(g.world.now.t < 27.0);
        }
        // One sleeps out there, dead tired. Nothing but the creaking would wake them.
        let mut one = Game::new(1).kin.remove(0);
        one.body.pos = vec2(k.x as f32 + 0.5, k.level as f32);
        (one.asleep, one.rest, one.task) = (true, 5.0, Task::Sleep);
        g.kin.push(one);
        let out = |g: &Game| {
            let p = g.kin[0].tile();
            is_ice(g.world.get(p.0, p.1 + 1)) || g.world.wet(p.0, p.1)
        };
        assert!(out(&g));
        let took = until(&mut g, 14.0, |_| Input::default(), |g| !out(g));
        assert!(took < 8.0, "still out there at {:?}", g.kin[0].body.pos);
    }

    #[test]
    fn kin_under_the_ice_come_out_by_themselves() {
        // One swam as it closed, one lies on the bed under thick ice. Neither is anybody's prisoner.
        for (country, thick, row) in [(GREEN, 0.7, 0), (SNOW, 2.6, THICKEST)] {
            let (mut g, k) = iced(country, thick);
            let mut one = Game::new(1).kin.remove(0);
            let y = if row == 0 { k.level + 2 } else { k.level + k.depth(k.x) };
            one.body.pos = vec2(k.x as f32 + 0.5, y as f32);
            one.asleep = false;
            g.kin.push(one);
            let water = whole(&g, &k);
            let out = |g: &Game| {
                let p = g.kin[0].tile();
                !g.world.wet(p.0, p.1)
            };
            assert!(!out(&g));
            let took = until(&mut g, 60.0, |_| Input::default(), out);
            assert!(took < 30.0 && g.kin[0].downed <= 0.0, "{took:.1} s, at {:?}", g.kin[0].body.pos);
            assert_eq!(whole(&g, &k), water);
        }
    }

    #[test]
    fn ice_is_the_same_whether_anyone_watched_or_not() {
        // A lake far from home, as somebody left it: walls in it, a stone just under the top, and
        // hardly any water in the top row between the walls.
        let start = || {
            let (mut g, _) = pond(9.0);
            let far = g.world.waters_near(g.world.hearth.0 + 900, g.world.hearth.0 + 12_000);
            // Where there is a winter and a summer.
            let real = |k: &Water| k.kind == Kind::Lake && matches!(g.world.climate_at(k.x), 0 | 2 | 4 | 5);
            let k = far.into_iter().find(real).expect("a lake");
            g.player.teleport(ashore(&k));
            g.keep_world();
            for y in k.level..k.level + k.deep {
                g.world.put(k.x + 2, y, tile::STONE);
                g.world.put(k.x + 10, y, tile::STONE);
            }
            g.world.put(k.x + 5, k.level + 1, tile::STONE);
            for x in k.x + 3..k.x + 10 {
                g.world.set_liquid(x, k.level, 30, false);
                g.world.wake(x, k.level);
            }
            (0..600).for_each(|t| g.world.step(t));
            assert_eq!(g.world.active_count(), 0);
            (g, k)
        };
        let (mut g, k) = start();
        let (mut stops, mut some, water) = (0, 0, whole(&g, &k));
        g.set_date(17.5);
        while g.world.now.t < 27.0 {
            wait(&mut g, 0.25, 8, &k);
            // A moment for every column to come up to date.
            wait(&mut g, 0.0, 4, &k);
            // The same lake, folded away since summer and only now unfolded.
            let (mut h, _) = start();
            h.player.teleport(vec2(h.world.hearth.0 as f32 + 2.5, h.world.hearth.1 as f32));
            h.keep_world();
            assert!(!h.world.is_hot_at(k.x, k.level), "it is still in memory");
            (h.day, h.time, h.ext.year.start) = (g.day, g.time, g.ext.year.start);
            h.now_fit();
            h.player.teleport(ashore(&k));
            h.keep_world();
            assert_eq!(ice(&h, &k), ice(&g, &k), "day {:.2}", g.world.now.t);
            assert_eq!((whole(&h, &k), whole(&g, &k)), (water, water), "day {:.2}", g.world.now.t);
            (stops, some) = (stops + 1, some + i32::from((1..all_of(&k)).contains(&frozen(&g, &k))));
        }
        assert!(stops > 30 && some > 3, "{some} of {stops} with gaps in it");
    }

    #[test]
    fn the_calendar_never_takes_the_ice_from_under_anyone() {
        let (mut g, k) = pond(23.5);
        let mut one = Game::new(1).kin.remove(0);
        one.body.pos = vec2(k.x as f32 + 0.5, k.level as f32);
        one.downed = 60.0;
        g.kin.push(one);
        // One lies hurt in the middle and the player stands by while the thaw comes: the ice
        // under them is the last to go.
        let x = k.x + 3;
        g.player.teleport(vec2(x as f32 + 0.5, k.level as f32));
        for _ in 0..60 {
            wait(&mut g, 0.1, 1, &k);
            g.kin[0].downed = 60.0;
            for x in [k.x, x] {
                assert_eq!(g.world.get(x, k.level), tile::LAKE_ICE, "day {:.1}", g.world.now.t);
            }
        }
        assert!(frozen(&g, &k) <= 6);
        g.kin.clear();
        g.player.teleport(ashore(&k));
        wait(&mut g, 0.1, 4, &k);
        assert_eq!(frozen(&g, &k), 0);
    }

    #[test]
    fn ice_and_holes_are_saved() {
        let (mut g, k) = pond(21.0);
        cut(&mut g, &k, k.x);
        assert_eq!(g.ext.year.holes.len(), 1);
        let mut h = save::decode(&save::encode(&g)).expect("it opens");
        assert_eq!(h.ext.year.holes, g.ext.year.holes);
        assert_eq!((ice(&h, &k), whole(&h, &k)), (ice(&g, &k), whole(&g, &k)));
        assert_eq!(h.world.now.frost, g.world.now.frost);
        wait(&mut g, 1.0, 24, &k);
        wait(&mut h, 1.0, 24, &k);
        assert_eq!(ice(&h, &k), ice(&g, &k), "and both go on alike");
    }

    #[test]
    fn a_block_of_ice_keeps_food_for_a_night() {
        let mut g = Game::new(1);
        g.stores = crate::sim::inv::Stores::default();
        g.stores.add(item::ICE, 3);
        assert!(g.ice_keeps(40) && g.stores.get(item::ICE) == 1);
        assert!(!g.ice_keeps(40) && g.stores.get(item::ICE) == 1, "one block is not enough for forty");
        assert!(!g.ice_keeps(0));
    }
}
