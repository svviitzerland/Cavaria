//! Machines, signals and blasting: what people build to have the mountain work for them. A signal
//! starts at a Lever, a Plate or a stone that listens, runs along Wire, and does something to
//! whatever it touches. TNT are lit by a Fuse, by hand or by a signal.
use super::body::{Body, DT};
use super::db::{ItemId, TileId, db, item, item_def, tile, tile_def};
use super::game::{Fx, Game, Sfx, tile_center};
use super::kin::Task;
use super::manners::wild;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

type P = (i32, i32);
const SIDES: [P; 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
/// The mark of a tile that gives or carries a signal. The bits below it say which way it points.
const ON: u8 = 128;
/// Ticks between two looks at the wires.
const BEAT: u64 = 6;
/// Ticks between two looks for machines in the land that is loaded.
const LOOK: u64 = 60;
/// Seconds TNT burns once it is lit by hand, and tiles its blast reaches.
const FUZE: f32 = 3.0;
pub const BLAST: f32 = 5.3;
/// Tiles away from a lit keg at which somebody is safe.
const SAFE: i32 = BLAST as i32 + 2;
/// Seconds a Fuse takes to burn one tile.
const BURN: f32 = 0.12;
/// Blocks ahead a Drill reaches, and its power against a Copper Pick's 1.7.
const BORE: i32 = 10;
const BITE: f32 = 1.5;
/// Tiles a second on a Belt.
const ALONG: f32 = 3.2;
/// How loud something has to be, and how near, for a Sound Sensor to hear it. It rings this long.
const LOUD: f32 = 0.8;
const EARSHOT: f32 = 16.0;
const RINGS: f32 = 1.5;
/// Tones an Portal can have.
pub const TONES: u8 = 8;

/// The state of what is running. Everything else is in the tiles.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Works {
    /// Kegs that are lit, and the seconds they have left.
    pub lit: Vec<(P, f32)>,
    /// Fuses that burn, and the seconds until they have burned up.
    pub burning: Vec<(P, f32)>,
    /// Sound Sensors that ring.
    ears: Vec<(P, f32)>,
    /// Portals everywhere, also in land that is folded away, with their tones.
    pub gates: Vec<(P, u8)>,
    /// What lies on Mixing Tables and waits for a second thing.
    pub bowls: Vec<(P, ItemId)>,
    /// Pairs found out so far, by their number in combos.ron.
    pub known: BTreeSet<u16>,
    /// Doors held open by a signal.
    doors: BTreeSet<P>,
    #[serde(skip)]
    at: Vec<(i32, i32, TileId)>,
    #[serde(skip)]
    live: BTreeSet<P>,
    #[serde(skip)]
    bore: BTreeMap<P, f32>,
}

/// Two things and what they make together.
pub struct Combo {
    pub a: ItemId,
    pub b: ItemId,
    pub out: ItemId,
    pub n: u32,
}
pub static COMBOS: LazyLock<Vec<Combo>> = LazyLock::new(|| {
    let src = include_str!("../../assets/data/combos.ron");
    let all: Vec<(String, String, String, u32)> =
        ron::from_str(src).unwrap_or_else(|e| panic!("combos.ron: {e}"));
    let find = |n: &str| {
        let i = db().items.iter().position(|i| i.name == n);
        i.unwrap_or_else(|| panic!("combos.ron: no item {n}")) as ItemId
    };
    all.iter().map(|(a, b, o, n)| Combo { a: find(a), b: find(b), out: find(o), n: *n }).collect()
});
fn combo(a: ItemId, b: ItemId) -> Option<usize> {
    COMBOS.iter().position(|c| (c.a, c.b) == (a, b) || (c.a, c.b) == (b, a))
}

/// Right, left, down, up.
pub fn heading(meta: u8) -> P {
    [(1, 0), (-1, 0), (0, 1), (0, -1)][usize::from(meta & 3)]
}
/// Things E turns round.
pub fn turns(t: TileId) -> bool {
    matches!(t, tile::BELT | tile::DRILL | tile::MUTER)
}
fn machine(t: TileId) -> bool {
    (tile::BLASTKEG..=tile::MIXSTONE).contains(&t)
}
/// Machines hold each other up, so a wire can cross an open space.
pub fn holds(t: TileId) -> bool {
    machine(t)
}

impl Game {
    pub(super) fn works_tick(&mut self) {
        if self.tick.is_multiple_of(LOOK) || self.tick < 2 {
            self.find_machines();
        }
        self.blasting_tick();
        if self.ext.works.at.is_empty() {
            return;
        }
        self.listen_tick();
        self.belts_tick();
        if self.tick.is_multiple_of(BEAT) {
            self.signals();
            self.run_machines();
        }
    }

    fn find_machines(&mut self) {
        let at = self.world.find_among(tile::BLASTKEG..=tile::MIXSTONE);
        let w = &self.world;
        let k = &mut self.ext.works;
        k.gates.retain(|(p, _)| !w.is_hot_at(p.0, p.1));
        k.gates.extend(
            at.iter().filter(|m| m.2 == tile::ECHOGATE).map(|m| ((m.0, m.1), w.meta(m.0, m.1) % TONES)),
        );
        k.gates.sort_unstable();
        k.bowls.retain(|(p, _)| !w.is_hot_at(p.0, p.1) || w.get(p.0, p.1) == tile::MIXSTONE);
        k.at = at;
        k.at.sort_unstable();
    }

    /// A machine was put down: it runs from now on. `dir` is where whoever placed it was looking.
    pub(super) fn machine_placed(&mut self, x: i32, y: i32, dir: Option<Vec2>) {
        let t = self.world.get(x, y);
        if !machine(t) {
            return;
        }
        if let Some(d) = dir.filter(|_| turns(t)) {
            let steep = d.y.abs() > d.x.abs() * 1.4 && t != tile::BELT;
            let m = match (steep, d.y > 0.0, d.x < 0.0) {
                (true, true, _) => 2,
                (true, false, _) => 3,
                (false, _, left) => u8::from(left),
            };
            self.world.set_meta(x, y, m);
        }
        self.find_machines();
    }

    // ---- blasting ------------------------------------------------------------------------------

    /// Sets fire to the fuse or keg here. True when something caught.
    pub fn light(&mut self, p: P, secs: f32) -> bool {
        match self.world.get(p.0, p.1) {
            tile::FUSE => {
                if self.ext.works.burning.iter().any(|b| b.0 == p) {
                    return false;
                }
                self.ext.works.burning.push((p, BURN));
            }
            tile::BLASTKEG => {
                if let Some(k) = self.ext.works.lit.iter_mut().find(|k| k.0 == p) {
                    k.1 = k.1.min(secs);
                    return false;
                }
                self.ext.works.lit.push((p, secs));
                self.world.set_meta(p.0, p.1, 1);
                self.run_from(p);
            }
            _ => return false,
        }
        self.fx_at(Sfx::Fizz, tile_center(p.0, p.1));
        true
    }
    /// Fire or a blast reaches everything within `r`.
    pub(super) fn kindle(&mut self, at: Vec2, r: f32) {
        let (cx, cy, n) = (at.x.floor() as i32, at.y.floor() as i32, r.ceil() as i32);
        for y in cy - n..=cy + n {
            for x in cx - n..=cx + n {
                let d = tile_center(x, y).distance(at);
                if d <= r && matches!(self.world.get(x, y), tile::BLASTKEG | tile::FUSE) {
                    self.light((x, y), 0.12 + d * 0.05);
                }
            }
        }
    }
    /// With something in the pack that makes fire.
    pub fn has_fire(&self) -> bool {
        [item::FLINT_STRIKER, item::TORCH].iter().any(|i| self.player.bag.count(*i) > 0)
    }

    fn blasting_tick(&mut self) {
        if self.ext.works.burning.is_empty() && self.ext.works.lit.is_empty() {
            return;
        }
        let mut done = vec![];
        for (p, left) in std::mem::take(&mut self.ext.works.burning) {
            if self.world.get(p.0, p.1) != tile::FUSE {
                continue;
            }
            if self.tick.is_multiple_of(3) {
                let at = tile_center(p.0, p.1);
                self.fx.push(Fx::Burst { at, color: [255, 206, 110], n: 2, up: 2.0 });
            }
            if left > DT {
                self.ext.works.burning.push((p, left - DT));
            } else {
                done.push(p);
            }
        }
        for p in done {
            self.world.set(p.0, p.1, tile::AIR);
            for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
                self.light((p.0 + dx, p.1 + dy), 1.2);
            }
        }
        let mut bang = vec![];
        for (p, left) in std::mem::take(&mut self.ext.works.lit) {
            // Dug out in time: no harm done.
            if self.world.get(p.0, p.1) != tile::BLASTKEG {
                continue;
            }
            if self.tick.is_multiple_of(8) {
                let at = tile_center(p.0, p.1) - vec2(0.0, 0.5);
                self.fx.push(Fx::Burst { at, color: [255, 220, 130], n: 3, up: 3.0 });
            }
            if left > DT {
                self.ext.works.lit.push((p, left - DT));
            } else {
                bang.push(p);
            }
        }
        for p in bang {
            self.detonate(p);
        }
    }

    /// Breaks everything in reach, whoever made it and however hard it is. Ground and ore leave what
    /// they would leave a pick, if there is one in the colony that could have dug them. What people
    /// built is gone. Only what nothing breaks stays: the seals, the shrines, the first campfire.
    fn detonate(&mut self, p: P) {
        let at = tile_center(p.0, p.1);
        self.world.set(p.0, p.1, tile::AIR);
        self.kindle(at, BLAST);
        let n = BLAST.ceil() as i32;
        for y in p.1 - n..=p.1 + n {
            for x in p.0 - n..=p.0 + n {
                if tile_center(x, y).distance(at) > BLAST {
                    continue;
                }
                let t = self.world.get(x, y);
                let d = tile_def(t);
                if tile_def(self.world.wall(x, y)).hard >= 0.0 && self.world.wall(x, y) != 0 {
                    self.world.put_wall(x, y, 0);
                    self.world.wake(x, y);
                }
                if t == tile::AIR || d.hard < 0.0 || t == tile::BLASTKEG {
                    continue;
                }
                let yields = wild(t) && d.tier <= self.best_tier;
                if yields
                    || matches!(t, tile::TRUNK | tile::CHEST | tile::CAGE | tile::URN)
                    || super::ice::is_ice(t)
                {
                    self.break_tile(x, y, 0, false);
                } else {
                    self.world.set(x, y, tile::AIR);
                    self.unmark((x, y));
                    self.fx.push(Fx::Break { at: tile_center(x, y), tile: t, flow: 0, mine: false });
                }
            }
        }
        let cause = "Stood too close to TNT.";
        for i in 0..self.mobs.len() {
            let d = self.mobs[i].body.center().distance(at);
            if d < BLAST + 1.5 {
                self.hurt_mob(i, 150.0 * (1.25 - d / (BLAST + 1.5)), at, 20.0, true);
            }
        }
        for i in 0..self.kin.len() {
            let d = self.kin[i].body.center().distance(at);
            if d < BLAST {
                self.hurt_kin(i, 60.0 * (1.2 - d / BLAST), cause);
            }
        }
        for near in 1..=3 {
            // Three rings, each a part of the harm: the closer, the more of them.
            let r = BLAST * near as f32 / 3.0;
            self.hurt_people(|q| q.body.center().distance(at) < r, 24.0, at, cause);
        }
        self.fx.push(Fx::Burst { at, color: [255, 180, 80], n: 110, up: 11.0 });
        self.fx.push(Fx::Ring { at, r: BLAST * 5.0, color: [1.0, 0.6, 0.3], ping: true });
        self.fx.push(Fx::Shake(1.4));
        self.fx.push(Fx::Stop(0.07));
        self.fx_at(Sfx::Boom, at);
        self.noise(at, 4.0, true);
    }

    /// Everybody near a lit keg drops what they are doing and gets away from it.
    fn run_from(&mut self, p: P) {
        let mut said = false;
        for i in 0..self.kin.len() {
            let from = self.kin[i].tile();
            if !self.in_blast(from) || self.kin[i].downed > 0.0 || !self.get_clear(i, from, p) {
                continue;
            }
            if !said {
                said = true;
                let at = self.kin[i].body.center() - vec2(0.0, 1.4);
                self.say(at, "Fire in the hole!", [255, 200, 120]);
            }
        }
    }
    /// Would a lit keg reach somebody here?
    pub(super) fn in_blast(&self, p: P) -> bool {
        let r = SAFE * SAFE;
        self.ext.works.lit.iter().any(|(k, _)| (k.0 - p.0).pow(2) + (k.1 - p.1).pow(2) <= r)
    }
    /// Sends somebody to the nearest place the keg at `p` does not reach, the side they are on first.
    fn get_clear(&mut self, i: usize, from: P, p: P) -> bool {
        let side = if from.0 < p.0 { -1 } else { 1 };
        let to = |s: i32| (p.0 + s * (SAFE + 2), from.1);
        let w = &self.world;
        // No budget holds back a search that somebody's life hangs on.
        let r = [side, -side].into_iter().find_map(|s| {
            let goal = |q: P| !self.in_blast(q) && super::path::spot(w, q.0, q.1);
            super::path::find(w, from, to(s), 1200, goal)
        });
        let Some(r) = r else { return false };
        self.kin[i].go(r, Task::Walk);
        self.kin[i].wait = 0.0;
        self.kin[i].asleep = false;
        self.kin[i].think("Fire in the hole!");
        true
    }
    /// With a lit keg about, whoever is out of reach stays there until it has gone off.
    pub(super) fn keeps_clear(&mut self, i: usize, from: P) -> bool {
        let r = 2 * SAFE + 4;
        let off = |k: P| (k.0 - from.0).pow(2) + (k.1 - from.1).pow(2);
        let near = self.ext.works.lit.iter().map(|l| l.0).min_by_key(|k| off(*k));
        let Some(p) = near.filter(|k| off(*k) <= r * r) else { return false };
        if self.in_blast(from) && self.get_clear(i, from, p) {
            return true;
        }
        self.kin[i].wait = 0.3;
        true
    }

    // ---- signals -------------------------------------------------------------------------------

    fn listen_tick(&mut self) {
        let k = &mut self.ext.works;
        k.ears.retain_mut(|e| {
            e.1 -= DT;
            e.1 > 0.0
        });
        for (at, loud) in &self.noises {
            if *loud < LOUD {
                continue;
            }
            for (x, y, _) in k.at.iter().filter(|m| m.2 == tile::EARSTONE) {
                if tile_center(*x, *y).distance(*at) < EARSHOT {
                    k.ears.retain(|e| e.0 != (*x, *y));
                    k.ears.push(((*x, *y), RINGS));
                }
            }
        }
    }

    /// Is a foot, or anything else, on this plate?
    fn pressed(&self, p: P) -> bool {
        let on = |b: &Body| {
            let c = p.0 as f32 + 0.5;
            (b.pos.x - c).abs() < 0.5 + b.w * 0.4 && b.tile().1 == p.1 && b.pos.y > p.1 as f32 + 0.6
        };
        on(&self.player.body) && self.player.dead <= 0.0
            || self.ext.guests.iter().any(|g| on(&g.player.body))
            || self.kin.iter().any(|k| on(&k.body))
            || self.mobs.iter().any(|m| m.hp > 0.0 && on(&m.body))
            || self.drops.iter().any(|d| on(&d.body))
    }

    /// Follows every signal from where it starts to whatever it touches.
    fn signals(&mut self) {
        let day = self.daylight() > 0.45;
        let at = std::mem::take(&mut self.ext.works.at);
        let mut gives: BTreeSet<P> = BTreeSet::new();
        let was = |g: &Game, p: P| {
            let t = g.world.get(p.0, p.1);
            let gives =
                matches!(t, tile::CHIMEWIRE | tile::LEVER | tile::PLATE | tile::EARSTONE | tile::SUNSTONE);
            (gives || t == tile::MUTER) && g.world.meta(p.0, p.1) & ON != 0
        };
        // Inverters first, by what the wires said at the last beat: a loop of them is a clock.
        let mut ahead: Vec<P> = vec![];
        let mut turned: Vec<(P, bool)> = vec![];
        for (x, y, t) in &at {
            if *t != tile::MUTER || self.world.get(*x, *y) != *t {
                continue;
            }
            let d = heading(self.world.meta(*x, *y));
            let on = !was(self, (x - d.0, y - d.1));
            turned.push(((*x, *y), on));
            if on {
                ahead.push((x + d.0, y + d.1));
            }
        }
        for (x, y, t) in &at {
            let p = (*x, *y);
            if self.world.get(*x, *y) != *t {
                continue;
            }
            let on = match *t {
                tile::LEVER => self.world.meta(*x, *y) & ON != 0,
                tile::PLATE => self.pressed(p),
                tile::EARSTONE => self.ext.works.ears.iter().any(|e| e.0 == p),
                tile::SUNSTONE => day,
                _ => continue,
            };
            turned.push((p, on));
            if on {
                gives.insert(p);
            }
        }
        // Along the wires.
        let wire = |g: &Game, p: P| g.world.get(p.0, p.1) == tile::CHIMEWIRE;
        let mut lit: BTreeSet<P> = BTreeSet::new();
        let mut todo: Vec<P> = gives.iter().flat_map(|p| SIDES.map(|s| (p.0 + s.0, p.1 + s.1))).collect();
        todo.extend(&ahead);
        while let Some(p) = todo.pop() {
            if wire(self, p) && lit.insert(p) {
                todo.extend(SIDES.map(|s| (p.0 + s.0, p.1 + s.1)));
            }
        }
        turned.extend(
            at.iter().filter(|m| m.2 == tile::CHIMEWIRE).map(|m| ((m.0, m.1), lit.contains(&(m.0, m.1)))),
        );
        for (p, on) in turned {
            let m = self.world.meta(p.0, p.1);
            let to = if on { m | ON } else { m & !ON };
            if m != to {
                self.world.set_meta(p.0, p.1, to);
            }
        }
        // What the signals touch.
        let from = gives.iter().chain(&lit);
        let mut live: BTreeSet<P> = from.flat_map(|p| SIDES.map(|s| (p.0 + s.0, p.1 + s.1))).collect();
        live.extend(ahead);
        let is_door = |g: &Game, p: P| matches!(g.world.get(p.0, p.1), tile::DOOR | tile::DOOR_OPEN);
        let doors: BTreeSet<P> = live.iter().copied().filter(|p| is_door(self, *p)).collect();
        let held = std::mem::replace(&mut self.ext.works.doors, doors.clone());
        for p in doors
            .difference(&held)
            .filter(|p| self.world.get(p.0, p.1) == tile::DOOR)
            .copied()
            .collect::<Vec<_>>()
        {
            self.toggle_door(p.0, p.1);
        }
        for p in held.difference(&doors).copied().collect::<Vec<_>>() {
            if self.world.get(p.0, p.1) == tile::DOOR_OPEN {
                self.toggle_door(p.0, p.1);
            }
        }
        self.ext.works.live = live;
        self.ext.works.at = at;
    }

    // ---- machines ------------------------------------------------------------------------------

    fn run_machines(&mut self) {
        let mut at = std::mem::take(&mut self.ext.works.at);
        for m in &mut at {
            let p = (m.0, m.1);
            let live = self.ext.works.live.contains(&p);
            if self.world.get(p.0, p.1) != m.2 {
                continue;
            }
            match m.2 {
                tile::BLASTKEG if live => {
                    self.light(p, FUZE);
                }
                tile::FUSE if live => {
                    self.light(p, FUZE);
                }
                tile::PULSELAMP | tile::PULSELAMP_ON => {
                    let t = if live { tile::PULSELAMP_ON } else { tile::PULSELAMP };
                    if t != m.2 {
                        self.world.put(p.0, p.1, t);
                        m.2 = t;
                    }
                }
                tile::DRILL => self.drive(p, live),
                _ => {}
            }
        }
        self.ext.works.at = at;
    }

    /// One beat of a Drill: at the first block ahead, or idle.
    fn drive(&mut self, p: P, live: bool) {
        let m = self.world.meta(p.0, p.1);
        let d = heading(m);
        let ahead = (1..=BORE).map(|n| (p.0 + d.0 * n, p.1 + d.1 * n));
        let block = ahead.into_iter().find(|q| self.world.solid(q.0, q.1));
        // Only ground and ore, and only what a pick of the colony could dig. It never eats a house.
        let block = block.filter(|q| {
            let t = self.world.get(q.0, q.1);
            wild(t) && tile_def(t).tier <= self.best_tier && !self.ext.placed.contains(q)
        });
        let Some(q) = block.filter(|_| live) else {
            self.ext.works.bore.remove(&p);
            if m & ON != 0 {
                self.world.set_meta(p.0, p.1, m & !ON);
            }
            return;
        };
        if m & ON == 0 {
            self.world.set_meta(p.0, p.1, m | ON);
        }
        let t = self.world.get(q.0, q.1);
        let done = self.ext.works.bore.entry(p).or_default();
        *done += DT * BEAT as f32 * BITE / tile_def(t).hard.max(0.3);
        if *done < 1.0 {
            if self.tick.is_multiple_of(BEAT * 3) {
                self.fx.push(Fx::Strike { at: tile_center(q.0, q.1), tile: t, flow: 0, mine: false });
            }
            return;
        }
        *done = 0.0;
        let had = self.drops.len();
        self.break_tile(q.0, q.1, 0, false);
        // Out at the back.
        let out = (p.0 - d.0, p.1 - d.1);
        let out = if self.world.solid(out.0, out.1) { p } else { out };
        for k in self.drops.iter_mut().skip(had) {
            k.body.pos = vec2(out.0 as f32 + 0.5, out.1 as f32 + 0.6);
            k.body.was = k.body.pos;
            k.body.vel = Vec2::ZERO;
        }
        self.noise(tile_center(q.0, q.1), 0.5, true);
    }

    /// The Belt a body stands on, if it moves: which way, right or left.
    fn belt_under(&self, b: &Body) -> Option<f32> {
        let p = (b.pos.x.floor() as i32, (b.pos.y + 0.05).floor() as i32);
        let runs = self.world.get(p.0, p.1) == tile::BELT && !self.ext.works.live.contains(&p);
        match self.world.meta(p.0, p.1) & 3 {
            0 if runs => Some(1.0),
            1 if runs => Some(-1.0),
            _ => None,
        }
    }
    /// Is this thing on its way somewhere on a machine? Then nobody picks it up unless they stand
    /// right there.
    pub(super) fn under_way(&self, b: &Body) -> bool {
        if self.ext.works.at.is_empty() {
            return false;
        }
        self.belt_under(b).is_some() || self.lifted(b)
    }
    /// In a Belt that runs straight up, or just over the end of one.
    fn lifted(&self, b: &Body) -> bool {
        let p = b.tile();
        let up = |y: i32| {
            self.world.get(p.0, y) == tile::BELT
                && self.world.meta(p.0, y) & 3 == 3
                && !self.ext.works.live.contains(&(p.0, y))
        };
        up(p.1) || self.world.get(p.0, p.1) == tile::BELT && up(p.1 + 1)
    }

    fn belts_tick(&mut self) {
        // People and creatures ride along, but nobody is pushed into a wall.
        let shift = |g: &Game, b: &Body| {
            let v = g.belt_under(b).filter(|_| b.ground)? * ALONG * DT;
            let edge = b.pos.x + v + v.signum() * b.w * 0.5;
            let free = (0..=b.h.ceil() as i32)
                .all(|d| !g.world.solid(edge.floor() as i32, (b.pos.y - 0.1).floor() as i32 - d));
            free.then_some(v)
        };
        if let Some(v) = shift(self, &self.player.body) {
            self.player.body.pos.x += v;
        }
        for i in 0..self.mobs.len() {
            if let Some(v) = shift(self, &self.mobs[i].body) {
                self.mobs[i].body.pos.x += v;
            }
        }
        if self.springs(&self.player.body) {
            self.player.body.vel.y = -23.0;
            self.fx_at(Sfx::Jump, self.player.body.center());
        }
        for i in 0..self.mobs.len() {
            if self.springs(&self.mobs[i].body) {
                self.mobs[i].body.vel.y = -23.0;
            }
        }
        let mut gone = vec![];
        for i in 0..self.drops.len() {
            let b = &self.drops[i].body;
            let p = b.tile();
            let here = self.world.get(p.0, p.1);
            if let Some(v) = shift(self, b) {
                self.drops[i].body.pos.x += v;
                self.drops[i].body.vel.x = 0.0;
            } else if self.lifted(b) {
                let b = &mut self.drops[i].body;
                b.pos.x += (p.0 as f32 + 0.5 - b.pos.x) * 0.2;
                b.vel = vec2(0.0, -4.5);
            } else if self.springs(b) {
                self.drops[i].body.vel.y = -17.0;
            }
            match here {
                tile::FUNNEL => gone.push(i),
                tile::MIXSTONE if self.drops[i].age > 0.5 && self.tick.is_multiple_of(BEAT) => {
                    let id = self.drops[i].id;
                    let fits = match self.ext.works.bowls.iter().find(|b| b.0 == p) {
                        Some((_, on)) => combo(*on, id).is_some(),
                        None => COMBOS.iter().any(|c| c.a == id || c.b == id),
                    };
                    if fits {
                        self.drops[i].n -= 1;
                        if self.drops[i].n == 0 {
                            gone.push(i);
                        }
                        self.put_on_stone(p, id);
                    }
                }
                tile::ECHOGATE if self.drops[i].age > 0.3 => {
                    if let Some(to) = self.other_gate(p).filter(|q| self.world.is_hot_at(q.0, q.1)) {
                        let side = if self.world.solid(to.0 + 1, to.1) { -1.2 } else { 1.2 };
                        let d = &mut self.drops[i];
                        d.body.pos = vec2(to.0 as f32 + 0.5 + side, to.1 as f32 + 0.8);
                        d.body.was = d.body.pos;
                        d.body.vel = vec2(side * 3.0, -2.0);
                    }
                }
                _ => {}
            }
        }
        for i in gone.into_iter().rev() {
            let d = self.drops.swap_remove(i);
            if d.n > 0 {
                self.stores.add(d.id, d.n);
                self.fx.push(Fx::Burst { at: d.body.center(), color: item_color(d.id), n: 4, up: 1.0 });
            }
        }
    }
    fn springs(&self, b: &Body) -> bool {
        let p = b.tile();
        b.ground && b.vel.y >= 0.0 && self.world.get(p.0, p.1) == tile::SPRING
    }

    // ---- the Mixing Table ----------------------------------------------------------------------

    /// Puts one thing on a stone. With something there already they become something new, or both
    /// come off again.
    pub fn put_on_stone(&mut self, p: P, id: ItemId) {
        let at = tile_center(p.0, p.1) - vec2(0.0, 0.8);
        let Some(k) = self.ext.works.bowls.iter().position(|b| b.0 == p) else {
            self.ext.works.bowls.push((p, id));
            self.fx_at(Sfx::Pickup, at);
            return;
        };
        let (_, other) = self.ext.works.bowls.swap_remove(k);
        let toss = |g: &mut Game, id: ItemId, n: u32, dir: f32| {
            g.drop_item(at, id, n);
            if let Some(d) = g.drops.last_mut() {
                d.body.vel = vec2(dir * 4.0, -7.0);
                d.age = -0.4;
            }
        };
        let Some(c) = combo(other, id) else {
            toss(self, other, 1, -1.0);
            toss(self, id, 1, 1.0);
            self.fx_at(Sfx::Deny, at);
            self.say(at - vec2(0.0, 0.8), "Nothing comes of it", [200, 190, 200]);
            return;
        };
        let made = &COMBOS[c];
        toss(self, made.out, made.n, 1.0);
        self.fx_at(Sfx::Craft, at);
        self.fx_at(Sfx::Gong, at);
        self.fx.push(Fx::Ring { at, r: 5.0, color: [0.7, 0.9, 1.0], ping: false });
        self.fx.push(Fx::Burst { at, color: item_color(made.out), n: 24, up: 5.0 });
        if !self.stats.crafted.contains(&made.out) {
            self.stats.crafted.push(made.out);
        }
        if self.ext.works.known.insert(c as u16) {
            let n = self.ext.works.known.len();
            let body =
                format!("{} and {}. You know {n} of {} mixes.", label(made.a), label(made.b), COMBOS.len());
            self.toast(label(made.out), body, [170, 226, 255]);
        }
    }

    // ---- Portals ----------------------------------------------------------------------------

    /// The gate this one leads to: the nearest other one of the same tone.
    pub fn other_gate(&self, p: P) -> Option<P> {
        let tone = self.world.meta(p.0, p.1) % TONES;
        let same = self.ext.works.gates.iter().filter(|g| g.1 == tone && g.0 != p).map(|g| g.0);
        same.min_by_key(|q| ((q.0 - p.0).abs() + (q.1 - p.1).abs(), *q))
    }

    /// E on a machine. False when there is nothing to do here.
    pub(super) fn use_machine(&mut self, x: i32, y: i32) -> bool {
        let (t, at) = (self.world.get(x, y), tile_center(x, y));
        let m = self.world.meta(x, y);
        let held = self.player.held().map(|s| s.id);
        match t {
            tile::LEVER => {
                self.world.set_meta(x, y, m ^ ON);
                self.fx_at(Sfx::Door, at);
            }
            tile::BELT | tile::DRILL | tile::MUTER => {
                // Round the clock. A Belt has no way down: things fall by themselves.
                let next = match (t, m & 3) {
                    (tile::BELT, 0) => 3,
                    (tile::BELT, 3) => 1,
                    (tile::BELT, _) | (_, 3) => 0,
                    (_, 0) => 2,
                    (_, 2) => 1,
                    _ => 3,
                };
                self.world.set_meta(x, y, m & !3 | next);
                self.fx_at(Sfx::Door, at);
            }
            tile::BLASTKEG | tile::FUSE => {
                if !self.has_fire() {
                    self.say(at - vec2(0.0, 1.0), "Needs a Lighter or a Torch", [230, 200, 170]);
                    self.fx_at(Sfx::Deny, at);
                } else if self.light((x, y), FUZE) {
                    self.player.swing = 1.0;
                }
            }
            tile::MIXSTONE => {
                let Some(id) = held else {
                    let k = self.ext.works.bowls.iter().position(|b| b.0 == (x, y));
                    let Some(k) = k else { return false };
                    let (_, id) = self.ext.works.bowls.swap_remove(k);
                    self.drop_item(at, id, 1);
                    return true;
                };
                self.player.bag.take_slot(self.player.sel, 1);
                self.put_on_stone((x, y), id);
            }
            tile::ECHOGATE => {
                self.find_machines();
                if held == Some(item::QUARTZ) {
                    self.world.set_meta(x, y, (m + 1) % TONES);
                    self.find_machines();
                    self.fx_at(Sfx::Gong, at);
                    self.fx.push(Fx::Ring { at, r: 4.0, color: tone(m + 1), ping: false });
                    let pair = if self.other_gate((x, y)).is_some() {
                        "Joined"
                    } else {
                        "No other one has this colour"
                    };
                    self.say(at - vec2(0.0, 1.6), pair, [206, 190, 250]);
                } else if let Some(to) = self.other_gate((x, y)) {
                    self.fx.push(Fx::Ring { at, r: 8.0, color: tone(m), ping: false });
                    self.player.teleport(vec2(to.0 as f32 + 0.5, to.1 as f32 + 1.0));
                    self.keep_world();
                    self.bring_followers();
                    self.arrive_fx();
                } else {
                    self.say(at - vec2(0.0, 1.6), "No other Portal has this colour", [206, 190, 250]);
                    self.fx_at(Sfx::Deny, at);
                }
            }
            _ => return false,
        }
        true
    }

    /// What E would do to a machine.
    pub fn machine_hint(&self, x: i32, y: i32) -> Option<String> {
        let s = match self.world.get(x, y) {
            tile::LEVER => "Pull the lever",
            tile::BELT | tile::DRILL | tile::MUTER => "Turn it",
            tile::BLASTKEG if self.world.meta(x, y) != 0 => "Run!",
            tile::BLASTKEG | tile::FUSE => "Light it",
            tile::ECHOGATE if self.player.held().is_some_and(|s| s.id == item::QUARTZ) => "Change the colour",
            tile::ECHOGATE => "Go through",
            tile::MIXSTONE => {
                let on = self.ext.works.bowls.iter().find(|b| b.0 == (x, y)).map(|b| label(b.1));
                return match (self.player.held(), on) {
                    (Some(s), Some(on)) => Some(format!("Mix {} with {on}", label(s.id))),
                    (Some(s), None) => Some(format!("Put {} on the table", label(s.id))),
                    (None, Some(on)) => Some(format!("Take {on}")),
                    (None, None) => Some("Hold something to mix it".into()),
                };
            }
            _ => return None,
        };
        Some(s.into())
    }
}

fn label(id: ItemId) -> String {
    item_def(id).label.clone()
}
fn item_color(id: ItemId) -> [u8; 3] {
    item_def(id).tile.map_or([220, 210, 190], |t| tile_def(t).color)
}
/// The colour of a gate's tone.
pub fn tone(m: u8) -> [f32; 3] {
    const HUES: [[f32; 3]; TONES as usize] = [
        [0.67, 0.59, 1.0],
        [0.42, 0.86, 1.0],
        [0.45, 1.0, 0.66],
        [1.0, 0.86, 0.42],
        [1.0, 0.58, 0.34],
        [1.0, 0.46, 0.56],
        [1.0, 0.56, 0.92],
        [0.92, 0.94, 1.0],
    ];
    HUES[usize::from(m % TONES)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    /// A flat floor of stone with ten rows of air over it, away from home and from everybody.
    fn hall() -> (Game, i32, i32) {
        let mut g = Game::new(7);
        g.next_tide = 99;
        g.mobs.clear();
        let (x, y) = (g.world.hearth.0 + 60, g.world.hearth.1 + 30);
        g.world.ensure(crate::sim::world::region_of(x, y));
        for tx in x - 24..=x + 24 {
            for ty in y - 10..=y + 8 {
                g.world.put(tx, ty, if ty > y { tile::STONE } else { tile::AIR });
                g.world.put_wall(tx, ty, tile::STONE);
                g.world.set_liquid(tx, ty, 0, false);
            }
        }
        g.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
        g.best_tier = 2;
        for k in &mut g.kin {
            k.wait = 1e6;
        }
        (g, x, y)
    }
    fn put(g: &mut Game, x: i32, y: i32, t: TileId, dir: u8) {
        g.world.set(x, y, t);
        g.world.set_meta(x, y, dir);
        g.machine_placed(x, y, None);
    }
    fn play(g: &mut Game, secs: f32) {
        for _ in 0..(secs / DT) as u32 {
            g.mobs.clear();
            g.player.hp = 100.0;
            g.step(&Input::default());
        }
    }

    #[test]
    fn a_keg_breaks_everything_in_reach_and_sets_off_the_next() {
        let (mut g, x, y) = hall();
        g.player.teleport(vec2(x as f32 - 20.0, y as f32 + 1.0));
        // A house, a bed, a chest, and rock no pick of the colony can dig.
        let hard = [tile::BED, tile::PLANKS, tile::STORECHEST, tile::WORKBENCH, tile::HEARTSTONE, tile::DOOR];
        for (k, t) in hard.into_iter().enumerate() {
            g.world.put(x - 3 + k as i32, y - 2, t);
        }
        g.world.put(x + 1, y + 1, tile::STILLSTONE);
        put(&mut g, x, y, tile::BLASTKEG, 0);
        put(&mut g, x + 5, y, tile::BLASTKEG, 0);
        for k in 1..8 {
            put(&mut g, x - k, y, tile::FUSE, 0);
        }
        assert!(g.light((x - 7, y), 9.0));
        play(&mut g, 0.5);
        assert_eq!(g.world.get(x, y), tile::BLASTKEG, "the fuse takes its time");
        play(&mut g, 4.0);
        for ty in y - 6..=y + 6 {
            for tx in x - 6..=x + 11 {
                let d = [x, x + 5].map(|k| tile_center(tx, ty).distance(tile_center(k, y)));
                if d[0].min(d[1]) <= BLAST {
                    let t = g.world.get(tx, ty);
                    assert!(matches!(t, tile::AIR | tile::STILLSTONE), "{} is left", tile_def(t).name);
                }
            }
        }
        assert_eq!(g.world.get(x + 1, y + 1), tile::STILLSTONE, "a seal is not broken by force");
        assert_ne!(g.world.get(x - 9, y + 1), tile::AIR, "out of reach");
        assert!(g.drops.iter().any(|d| d.id == item::STONE), "a miner gets the stone");
        let lost = [item::BED, item::STORECHEST, item::HEARTSTONE];
        assert!(!g.drops.iter().any(|d| lost.contains(&d.id)), "what was built is gone");
    }

    #[test]
    fn whoever_stands_by_a_lit_keg_runs() {
        let (mut g, x, y) = hall();
        g.player.teleport(vec2(x as f32 - 22.0, y as f32 + 1.0));
        g.kin.truncate(2);
        for (i, k) in g.kin.iter_mut().enumerate() {
            k.body.pos = vec2(x as f32 + 1.5 + i as f32, y as f32 + 1.0);
            k.body.was = k.body.pos;
            k.wait = 0.0;
            k.hp = k.max_hp();
        }
        put(&mut g, x, y, tile::BLASTKEG, 0);
        g.light((x, y), FUZE);
        let hp: Vec<f32> = g.kin.iter().map(|k| k.hp).collect();
        play(&mut g, FUZE + 0.3);
        assert_eq!(g.world.get(x, y), tile::AIR);
        for (k, had) in g.kin.iter().zip(hp) {
            assert!(k.downed <= 0.0 && k.hp >= had, "{} was hurt: {} of {had}", k.name, k.hp);
        }
    }

    #[test]
    fn a_signal_runs_along_a_wire_and_a_muter_turns_it() {
        let (mut g, x, y) = hall();
        put(&mut g, x, y, tile::LEVER, 0);
        for k in 1..6 {
            put(&mut g, x + k, y, tile::CHIMEWIRE, 0);
        }
        put(&mut g, x + 6, y, tile::DOOR, 0);
        put(&mut g, x + 3, y - 1, tile::MUTER, 3);
        put(&mut g, x + 3, y - 2, tile::PULSELAMP, 0);
        play(&mut g, 0.5);
        assert_eq!((g.world.get(x + 6, y), g.world.get(x + 3, y - 2)), (tile::DOOR, tile::PULSELAMP_ON));
        assert!(g.use_machine(x, y));
        play(&mut g, 0.5);
        assert_eq!((g.world.get(x + 6, y), g.world.get(x + 3, y - 2)), (tile::DOOR_OPEN, tile::PULSELAMP));
        g.use_machine(x, y);
        play(&mut g, 0.5);
        assert_eq!((g.world.get(x + 6, y), g.world.get(x + 3, y - 2)), (tile::DOOR, tile::PULSELAMP_ON));
        // A Sound Sensor does it for a moment when somebody calls.
        put(&mut g, x, y, tile::EARSTONE, 0);
        play(&mut g, 0.3);
        assert_eq!(g.world.get(x + 6, y), tile::DOOR);
        let at = tile_center(x, y);
        g.ext.works.ears.push(((x, y), RINGS));
        g.noise(at, 1.0, true);
        play(&mut g, 0.3);
        assert_eq!(g.world.get(x + 6, y), tile::DOOR_OPEN);
        play(&mut g, RINGS + 0.3);
        assert_eq!(g.world.get(x + 6, y), tile::DOOR);
    }

    #[test]
    fn a_drill_and_belts_bring_stone_home_by_themselves() {
        let (mut g, x, y) = hall();
        g.player.teleport(vec2(x as f32 - 20.0, y as f32 + 1.0));
        // Bores to the right. What comes out behind falls on a belt, goes left and up, and over into a funnel.
        put(&mut g, x, y - 2, tile::DRILL, 0);
        put(&mut g, x, y - 3, tile::LEVER, ON);
        for k in 3..9 {
            g.world.put(x + k, y - 2, tile::STONE);
        }
        for k in 1..4 {
            put(&mut g, x - k, y, tile::BELT, 1);
        }
        for d in 0..3 {
            put(&mut g, x - 4, y - d, tile::BELT, 3);
        }
        put(&mut g, x - 4, y - 3, tile::BELT, 1);
        put(&mut g, x - 5, y - 3, tile::FUNNEL, 0);
        put(&mut g, x - 5, y - 4, tile::FUNNEL, 0);
        g.world.set(x - 5, y - 2, tile::STONE);
        let had = g.stores.get(item::STONE);
        play(&mut g, 30.0);
        assert!((3..9).all(|k| g.world.get(x + k, y - 2) == tile::AIR), "the drill stopped short");
        let drops: Vec<_> = g.drops.iter().map(|d| (d.id, d.body.pos - vec2(x as f32, y as f32))).collect();
        assert_eq!(g.stores.get(item::STONE) - had, 6, "{drops:?}");
    }

    #[test]
    fn two_gates_of_one_tone_are_one_door() {
        let (mut g, x, y) = hall();
        put(&mut g, x - 10, y, tile::ECHOGATE, 2);
        put(&mut g, x + 10, y, tile::ECHOGATE, 2);
        put(&mut g, x + 5, y, tile::ECHOGATE, 1);
        assert!(g.use_machine(x - 10, y));
        assert_eq!(g.player.body.tile(), (x + 10, y));
        g.player.teleport(vec2(x as f32, y as f32 + 1.0));
        g.drop_item(tile_center(x - 10, y), item::COAL, 2);
        play(&mut g, 1.0);
        assert!(
            g.drops.iter().any(|d| d.id == item::COAL && d.body.tile().0 > x + 6),
            "the coal went through"
        );
        // Quartz in hand changes the tone.
        g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::QUARTZ, n: 1 });
        g.player.sel = 0;
        g.use_machine(x + 5, y);
        assert_eq!(g.world.meta(x + 5, y), 2);
        g.use_machine(x + 5, y);
        assert_eq!(g.other_gate((x + 5, y)), None);
    }

    #[test]
    fn two_things_on_a_stone_become_a_third() {
        let (mut g, x, y) = hall();
        put(&mut g, x, y, tile::MIXSTONE, 0);
        g.player.teleport(vec2(x as f32 - 20.0, y as f32 + 1.0));
        g.put_on_stone((x, y), item::TORCH);
        g.put_on_stone((x, y), item::CLUB);
        assert!(g.drops.iter().any(|d| d.id == item::TORCH_CLUB));
        assert_eq!((g.ext.works.bowls.len(), g.ext.works.known.len()), (0, 1));
        g.drops.clear();
        g.put_on_stone((x, y), item::TORCH);
        g.put_on_stone((x, y), item::DIRT);
        let back: Vec<_> = g.drops.iter().map(|d| d.id).collect();
        assert_eq!(back, [item::TORCH, item::DIRT], "nothing is lost");
        // Fed by falling things, it works alone.
        g.drops.clear();
        g.drop_item(tile_center(x, y), item::SAND, 3);
        g.drop_item(tile_center(x, y), item::COAL, 3);
        g.drops.iter_mut().for_each(|d| d.body.vel = Vec2::ZERO);
        play(&mut g, 4.0);
        let glass: u32 = g.drops.iter().filter(|d| d.id == item::GLASS).map(|d| d.n).sum();
        assert_eq!(glass, 6);
    }

    #[test]
    fn a_spare_bed_is_for_whoever_needs_one_and_yours_is_yours() {
        let (mut g, x, y) = hall();
        g.kin.truncate(1);
        g.kin[0].bed = None;
        let (a, b) = ((x - 4, y), (x + 4, y));
        for p in [a, b] {
            g.world.put(p.0, p.1, tile::BED);
        }
        for p in g.world.find_among(tile::BED..=tile::BED) {
            if ![a, b].contains(&(p.0, p.1)) {
                g.world.put(p.0, p.1, tile::AIR);
            }
        }
        g.ext.me.as_mut().expect("someone").bed = Some(a);
        assert_eq!(g.claim_bed(0), Some(b), "the free one, not mine");
    }

    #[test]
    fn every_mix_is_made_of_real_things_and_no_pair_is_there_twice() {
        for (i, c) in COMBOS.iter().enumerate() {
            assert_eq!(combo(c.b, c.a), Some(i), "{} and {}", label(c.a), label(c.b));
            assert!(c.n > 0);
        }
    }

    #[test]
    fn what_runs_is_saved() {
        let (mut g, x, y) = hall();
        put(&mut g, x, y, tile::ECHOGATE, 3);
        g.ext.works.bowls.push(((x + 1, y), item::CLUB));
        g.ext.works.known.insert(4);
        let text = ron::to_string(&g.ext.works).expect("written");
        let back: Works = ron::from_str(&text).expect("read");
        assert_eq!(
            (back.gates, back.bowls, back.known),
            (g.ext.works.gates, g.ext.works.bowls, g.ext.works.known)
        );
    }
}
