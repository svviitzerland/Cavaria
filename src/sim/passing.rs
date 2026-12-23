//! When someone dies. They do not vanish: a last breath, and they lie on their back with their
//! hands folded and their lantern beside them. A white soul rises, looks round once, visits
//! whoever or whatever they were fond of and comes apart into the land. What grows there is what
//! grows in that land, and some of it stays. The lantern goes out last. A stone by the Hearth
//! keeps who they were, and their things, for anyone who visits.
//!
//! The simulation keeps the clock, plants what stays and sets the stone. What it looks like is
//! drawn on each screen from one `Fx::Passing` (gfx/passing.rs). The colony goes on around it,
//! but whoever is near and sees it stops and looks.
use super::body::DT;
use super::db::{BiomeId, ItemId, TileId, find_tile, item, item_def, tile};
use super::game::{Fx, Game, Sfx, tile_center};
use super::kin::{Kin, Role, Trait};
use super::life::{Deeds, Grief};
use super::path::P;
use super::rng::hash2;
use super::tales::{Tone, short};
use super::world::World;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::OnceLock;

/// The moments of a passing, in seconds from the last breath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// The last breath is out, and whoever is near looks up.
    pub still: f32,
    /// The soul leaves the body, stands over it, and has looked at them all.
    pub leave: f32,
    pub risen: f32,
    pub looked: f32,
    /// It has been with whoever it goes to (the same as `looked` if nobody).
    pub visited: f32,
    /// It begins to come apart, and is gone.
    pub apart: f32,
    pub gone: f32,
    /// What grows has grown.
    pub end: f32,
}
/// Slow in, one still moment, slow out: six to eight seconds in all, a little different for
/// everyone. A death in bed takes its time over the last breath.
pub fn times(seed: u32, quiet: bool, visits: bool) -> Times {
    let r = |n: i32, lo: f32, hi: f32| lo + (hi - lo) * super::stage::roll(seed, n);
    let still = r(1, 0.7, 0.9) + if quiet { 0.2 } else { 0.0 };
    let leave = still + r(2, 0.3, 0.5);
    // With somebody to go to, the still moment is at their side.
    let risen = leave + if visits { r(3, 1.4, 1.6) } else { r(3, 1.7, 2.0) };
    let looked = risen + if visits { r(4, 0.25, 0.4) } else { r(4, 0.9, 1.15) };
    let visited = looked + if visits { r(5, 1.3, 1.45) } else { 0.0 };
    let apart = visited + r(6, 0.35, 0.5);
    let gone = apart + r(7, 1.25, 1.45);
    Times { still, leave, risen, looked, visited, apart, gone, end: gone + r(8, 0.85, 1.0) }
}

/// How the light of a soul comes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Way {
    Petal,
    Flake,
    Spark,
    Drift,
}
/// Where a row of passing.ron holds: a country of the surface, a layer below, or open water.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum On {
    Land(u8),
    Under(BiomeId),
    Water,
}
/// What becomes of a soul in one kind of ground.
#[derive(Debug, Deserialize)]
pub struct Ground {
    at: Vec<On>,
    pub light: [u8; 3],
    pub way: Way,
    pub motes: Vec<[u8; 3]>,
    #[serde(default)]
    first: Option<String>,
    stays: Vec<(String, u32)>,
    /// Small pictures of what only opens for a while, a letter a pixel.
    pub opens: Vec<Vec<String>>,
}
/// assets/data/passing.ron.
#[derive(Debug, Deserialize)]
pub struct Grounds {
    pub ink: HashMap<char, [u8; 3]>,
    grounds: Vec<Ground>,
}

pub fn grounds() -> &'static Grounds {
    static G: OnceLock<Grounds> = OnceLock::new();
    G.get_or_init(|| {
        ron::from_str(include_str!("../../assets/data/passing.ron"))
            .unwrap_or_else(|e| panic!("passing.ron: {e}"))
    })
}
/// Under water, and not in something hotter.
pub fn sunk(w: &World, x: i32, y: i32) -> bool {
    let (deep, lava) = w.liquid(x, y);
    deep > 60 && !lava
}
/// The ground someone goes back into at a spot.
pub fn ground_at(g: &Game, x: i32, y: i32) -> &'static Ground {
    let w = &g.world;
    let on = match w.biome_at(x, y) {
        b if b != BiomeId::Surface && y > w.surface_at(x) + 3 => On::Under(b),
        _ if sunk(w, x, y) => On::Water,
        // Under the snow of winter it is snow country, but for the peaks, which have their own.
        _ => On::Land(match w.climate_at(x) {
            c if c != 6 && g.ext.year.snow[usize::from(c)] > SNOWED => 1,
            c => c,
        }),
    };
    let all = &grounds().grounds;
    all.iter().find(|g| g.at.contains(&on)).unwrap_or(&all[0])
}
/// How much snow has to lie on a country to make it one of snow, 0 to 1. With less of it level ground is bare already
/// (`gfx/cover.rs`), as on the first morning of a world.
pub(super) const SNOWED: f32 = 0.45;
/// Ground that things grow in by themselves, not what somebody laid or tends.
pub fn wild(w: &World, x: i32, y: i32) -> bool {
    use tile::{ASH, CLAY, CLOUDSTONE, DIRT, GRASS, MOSSLOAM, SAND, SNOW, STONE};
    let t = w.get(x, y);
    matches!(t, GRASS | DIRT | SNOW | SAND | CLAY | ASH | STONE | MOSSLOAM | CLOUDSTONE)
        || t == w.biome_def_at(x, y).stone_id
}
/// At most one of these in one place. They are big, or worth something.
const RARE: [TileId; 5] = [tile::SAPLING, tile::BERRYBUSH, tile::CACTUS, tile::CRYSTAL, tile::SALTSPIRE];
/// How far off somebody still stops for a farewell, in tiles, and how many at most.
const NEAR: f32 = 14.0;
const MANY: usize = 8;

/// Someone on their way out of the world.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Passing {
    pub id: u32,
    pub name: String,
    pub at: Vec2,
    pub t: f32,
    pub seed: u32,
    /// Taken by an illness: the quieter scene.
    pub quiet: bool,
    pub visits: bool,
    /// What will grow and stay, and where.
    pub grow: Vec<(P, TileId)>,
    /// Who has stopped for it.
    seen: Vec<u32>,
}

/// A stone with somebody's name on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stone {
    pub at: P,
    pub name: String,
    pub came: u32,
    pub day: u32,
    pub cause: String,
    /// What they were like and what they did, a line each.
    pub lines: Vec<String>,
    /// The thing left on it, for show.
    pub keep: ItemId,
    /// What was theirs. Whoever visits first may take it along.
    pub things: Vec<ItemId>,
}

impl Game {
    /// Kin `i` dies here and now: for shots.
    pub fn lay_to_rest(&mut self, i: usize) {
        let k = self.kin.remove(i);
        let cause = self.last_words(&k);
        self.pass_away(&k, &cause);
    }

    /// Kin `k` has died and is out of the colony. Everything seen of it starts here.
    pub(super) fn pass_away(&mut self, k: &Kin, cause: &str) {
        let own = self.ext.life.own(k.id).cloned().unwrap_or_default();
        let at = k.body.pos;
        let mut d = self.ext.life.dice.unwrap_or_default();
        let seed = d.u32();
        self.ext.life.dice = Some(d);
        // The first friend within sight, or else the bed they called their own.
        let friend = self
            .kin
            .iter()
            .filter(|o| o.downed <= 0.0 && o.bond(k.id) >= 25 && self.beholds(o, at, 13.0))
            .max_by_key(|o| o.bond(k.id))
            .map(|o| (o.id, self.aside(o, at)));
        let bed = k.bed.map(|b| vec2(b.0 as f32 + 0.5, b.1 as f32 + 1.0)).filter(|b| b.distance(at) < 13.0);
        let visit = friend.map(|f| f.1).or(bed.filter(|b| b.distance(at) > 1.5));
        let grow = self.growth(k, seed, visit);
        let mut who = k.clone();
        who.carry = vec![];
        (who.memories, who.bonds, who.ties, who.route) = (vec![], vec![], vec![], vec![]);
        who.thought = String::new();
        self.cut_for(k.id);
        self.fx.push(Fx::Passing {
            who: Box::new(who),
            garb: k.gear.garb,
            seed,
            quiet: own.dying,
            visit,
            grow: grow.clone(),
        });
        self.fx_at(Sfx::Whisper, at);
        let mut p = Passing {
            id: k.id,
            name: k.name.clone(),
            at,
            t: 0.0,
            seed,
            quiet: own.dying,
            visits: visit.is_some(),
            grow,
            seen: vec![],
        };
        // The friend it goes to feels it at once, and stays where they are.
        if let Some((id, _)) = friend.filter(|_| !self.tense() && !self.threatened(at)) {
            self.stop_and_look(&mut p, id);
        }
        self.ext.life.passing.push(p);
        self.set_stone(k, &own.deeds, cause);
        self.leave_a_gap(k);
    }

    /// What takes root where they go, and where: two to four things that belong in that ground.
    /// Where the soul goes to somebody, half of it grows at their feet.
    fn growth(&self, k: &Kin, seed: u32, visit: Option<Vec2>) -> Vec<(P, TileId)> {
        let many = 2 + hash2(seed as i32, 41) as usize % 3;
        let from = k.tile();
        let to = visit.map(|v| (v.x.floor() as i32, (v.y - 0.1).floor() as i32));
        let mut out = vec![];
        self.sow(k, from, seed, if to.is_some() { many / 2 } else { many }, &mut out);
        if let Some(to) = to {
            self.sow(k, to, seed ^ 0x51ab, many, &mut out);
        }
        out
    }
    /// Until there are `many` of them, round one spot, never in a row like something planted.
    fn sow(&self, k: &Kin, (x, y): P, seed: u32, many: usize, out: &mut Vec<(P, TileId)>) {
        let w = &self.world;
        let ground = ground_at(self, x, y);
        let roll = |n: i32, of: u32| hash2(seed as i32, n) % of;
        // Someone who made things grow leaves a tree, wherever one can.
        let green = k.has(Trait::GreenThumb) || k.role == Role::Grower;
        let tree = green && ground.stays.iter().any(|s| s.0 == "flower");
        let first = if tree { Some(tile::SAPLING) } else { ground.first.as_deref().map(find_tile) };
        let first = first.filter(|_| out.is_empty());
        let mut kinds: Vec<(TileId, u32)> = ground.stays.iter().map(|s| (find_tile(&s.0), s.1)).collect();
        let mut side = roll(40, 2) as usize;
        let (mut reach, mut step) = ([0; 2], [0; 2]);
        let before = out.len();
        for n in 0..16 {
            if out.len() >= many {
                break;
            }
            // To and fro, never the same step twice running on one side.
            if n > 0 && roll(60 + n, 4) > 0 {
                side = 1 - side;
            }
            let mut gap = 1 + roll(80 + n, 3) as i32;
            if gap == step[side] {
                gap = gap % 3 + 1;
            }
            // The first of them where they lay.
            if n == 0 {
                gap = roll(79, 2) as i32;
            }
            step[side] = gap;
            reach[side] += gap;
            let gx = x + if side == 0 { -reach[side] } else { reach[side] };
            let spot = (-3..=4).map(|dy| (gx, y + dy)).find(|p| {
                let bare = matches!(w.get(p.0, p.1), tile::AIR | tile::TALLGRASS);
                bare && w.solid(p.0, p.1 + 1) && w.liquid(p.0, p.1).0 == 0
            });
            let free = |p: &P| reach[side] <= 5 && wild(w, p.0, p.1 + 1) && out.iter().all(|o| o.0 != *p);
            let Some(p) = spot.filter(free) else { continue };
            // Not the same as what stands next to it, if this ground has anything else.
            let beside = out.iter().min_by_key(|o| (o.0.0 - gx).abs()).map(|o| o.1);
            let fair = |t: TileId| {
                let soft = matches!(w.get(p.0, p.1 + 1), tile::GRASS | tile::DIRT | tile::SNOW);
                w.supported(p.0, p.1, t) && (t != tile::SAPLING || soft)
            };
            let open: Vec<_> = kinds.iter().filter(|k| Some(k.0) != beside && fair(k.0)).copied().collect();
            let mut at = roll(100 + n, open.iter().map(|k| k.1).sum::<u32>().max(1));
            let picked = open.iter().find(|k| {
                let hit = at < k.1;
                at = at.saturating_sub(k.1);
                hit
            });
            let Some(t) = first.filter(|t| out.len() == before && fair(*t)).or(picked.map(|k| k.0)) else {
                continue;
            };
            if RARE.contains(&t) {
                kinds.retain(|k| k.0 != t);
            }
            out.push((p, t));
        }
    }

    /// A stone by the Hearth, with their things under it.
    fn set_stone(&mut self, k: &Kin, deeds: &Deeds, cause: &str) {
        for s in &k.carry {
            self.stores.add(s.id, s.n);
        }
        let (hx, hy) = self.world.hearth;
        let at = (0..60)
            .map(|d| hx + if d % 2 == 0 { 14 + d } else { -14 - d })
            .map(|x| (x, self.world.surface_at(x) - 1))
            .find(|(x, y)| {
                matches!(self.world.get(*x, *y), tile::AIR | tile::TALLGRASS | tile::FLOWER)
                    && self.world.solid(*x, *y + 1)
            })
            .unwrap_or((hx, hy - 3));
        self.world.set(at.0, at.1, tile::GRAVE);
        let mut things: Vec<ItemId> =
            [k.gear.tool, k.gear.weapon, k.gear.garb].into_iter().flatten().collect();
        self.leave_clothes(k.id);
        // The pack they had while a player led them.
        if let Some(n) = self.ext.packs.iter().position(|p| p.0 == k.id) {
            let p = self.ext.packs.swap_remove(n).1;
            for s in p.bag.0.iter().flatten() {
                self.stores.add(s.id, s.n);
            }
            things.extend(p.charms.into_iter().flatten());
        }
        let best = (0..6).max_by(|a, b| k.skills[*a].total_cmp(&k.skills[*b])).unwrap_or(0);
        let mut lines = vec![
            [
                "Dug like the mountain owed them money.",
                "Built things that are still standing.",
                "Made things grow where nothing would.",
                "Cooked for everyone, and ate last.",
                "Stood in front when it mattered.",
                "Always went to see what was round the bend.",
            ][best]
                .to_string(),
        ];
        let many = |n: u16, one: &str, more: &str| match n {
            0 => None,
            1 => Some(one.to_string()),
            n => Some(more.replace('#', &n.to_string())),
        };
        lines.extend(many(deeds.nursed, "Sat with a sick friend.", "Sat with the sick # times."));
        lines.extend(many(
            deeds.kind,
            "Did a kindness and never said so.",
            "Did # kindnesses and never said so.",
        ));
        lines.extend(many(deeds.caught, "Caught a fish, once.", "Caught # fish, and spoke of them often."));
        let friends: Vec<&str> =
            self.kin.iter().filter(|o| o.bond(k.id) >= 40).map(|o| short(&o.name)).take(3).collect();
        if !friends.is_empty() {
            lines.push(format!("Missed by {}.", friends.join(" and ")));
        }
        let keep = things.first().copied().unwrap_or(
            [item::PICK_WOOD, item::PLANKS, item::BERRY, item::BREAD, item::CLUB, item::TORCH][best],
        );
        self.ext.life.stones.push(Stone {
            at,
            name: k.name.clone(),
            came: k.joined,
            day: self.day,
            cause: cause.trim_end_matches('.').to_string() + ".",
            lines,
            keep,
            things,
        });
    }

    /// Those who are left: grief for the close ones, and one of them takes up a habit.
    fn leave_a_gap(&mut self, k: &Kin) {
        let day = self.day;
        let known: Vec<(u32, i32)> = self.kin.iter().map(|o| (o.id, o.bond(k.id))).collect();
        for (id, bond) in &known {
            if *bond >= 25 {
                let g = Grief { name: short(&k.name).to_string(), day, close: *bond >= 40 };
                self.ext.life.own_mut(*id).grief.push(g);
            }
        }
        self.ext.life.grudges.retain(|g| g.a != k.id && g.b != k.id);
        let Some((heir, _)) = known.into_iter().filter(|b| b.1 >= 25).max_by_key(|b| b.1) else { return };
        let old = self.ext.life.own(k.id).map(|o| o.habit.clone()).filter(|h| !h.is_empty());
        let of = |t: Trait| match t {
            Trait::Strong => Some(("flex", "show off to nobody")),
            Trait::Tidy => Some(("sweep", "sweep the floor")),
            Trait::GreenThumb => Some(("flower_loves", "ask the flowers about supper")),
            Trait::Explorer | Trait::Booming => Some(("echo", "shout into the dark")),
            Trait::Cheerful => Some(("juggler", "juggle, badly")),
            Trait::Clumsy => Some(("stone_tower", "stack stones that fall")),
            _ => None,
        };
        let theirs = k.traits.into_iter().find_map(of).unwrap_or(("rock_friend", "talk to a rock"));
        let (habit, words) = old.map_or((theirs.0.to_string(), theirs.1), |h| (h, "do what they used to do"));
        self.ext.life.own_mut(heir).habit = habit;
        if let Some(o) = self.kin.iter_mut().find(|o| o.id == heir) {
            o.remember(day, format!("I {words} now. For {}.", short(&k.name)));
        }
    }

    /// Once a tick: every passing goes on, whatever else happens.
    pub(super) fn passing_tick(&mut self) {
        if self.ext.life.passing.is_empty() {
            return;
        }
        let mut list = std::mem::take(&mut self.ext.life.passing);
        for p in &mut list {
            p.t += DT;
            let t = times(p.seed, p.quiet, p.visits);
            if (t.still..t.apart).contains(&p.t) && self.tick.is_multiple_of(4) {
                self.word_goes_round(p, t.still);
            }
            if p.t >= t.end {
                for (n, (at, what)) in p.grow.iter().enumerate() {
                    let bare = matches!(self.world.get(at.0, at.1), tile::AIR | tile::TALLGRASS);
                    if bare && self.world.supported(at.0, at.1, *what) {
                        self.world.set(at.0, at.1, *what);
                        self.fx.push(Fx::Burst {
                            at: tile_center(at.0, at.1),
                            color: [236, 244, 255],
                            n: 4 + n as u32 % 3,
                            up: 0.8,
                        });
                    }
                }
                self.fx_at(Sfx::Welcome, p.at);
            }
        }
        list.retain(|p| p.t < times(p.seed, p.quiet, p.visits).end);
        list.append(&mut self.ext.life.passing);
        self.ext.life.passing = list;
    }

    /// Can `k` see what happens on the ground at `at`, no further than `far` away?
    fn beholds(&self, k: &Kin, at: Vec2, far: f32) -> bool {
        let p = k.body.pos;
        p.distance(at) < far && self.world.sees(p.x, p.y - 1.3, at.x, at.y - 0.7)
    }

    /// Where `k` watches from: where they are, but not on top of whoever lies at `at`, nor in the
    /// place of somebody who watches already. A crowd makes a loose row that way.
    fn aside(&self, k: &Kin, at: Vec2) -> Vec2 {
        let p = k.body.pos;
        if (p.y - at.y).abs() > 1.5 {
            return p;
        }
        let roll = |n: i32| (hash2(k.id as i32, 62 + n) % 8) as f32 / 8.0;
        let room = 2.0 + 0.5 * roll(0);
        let y = (p.y - 0.1).floor() as i32;
        let taken = |x: f32| {
            let near = |o: Vec2| (o.x - x).abs() < 0.8 && (o.y - p.y).abs() < 1.5;
            self.ext.life.stage.plays.iter().any(|o| near(o.at) && !o.cast.contains(&k.id))
        };
        let free = |x: &f32| {
            let mut between = p.x.min(*x).floor() as i32..=p.x.max(*x).floor() as i32;
            let level = between.all(|x| super::path::spot(&self.world, x, y) && !self.world.solid(x, y));
            level && !taken(*x)
        };
        if (p.x - at.x).abs() >= room && !taken(p.x) {
            return p;
        }
        let side = if p.x >= at.x { 1.0 } else { -1.0 };
        let row = [side, -side].into_iter().flat_map(|s| (0..6).map(move |n| (s, n)));
        let row = row.map(|(s, n)| at.x + s * (room + n as f32 * 0.95 + 0.3 * roll(n)));
        let mut near = row.filter(|x| (x - p.x).abs() < 5.5);
        near.find(free).map_or(p, |x| vec2(x, p.y))
    }

    /// Whoever is near and sees it stops what they do, the nearest first: it takes a moment to
    /// sink in. Nobody does while something is after them.
    fn word_goes_round(&mut self, p: &mut Passing, since: f32) {
        if p.seen.len() >= MANY || self.tense() || self.threatened(p.at) {
            return;
        }
        let far = (2.5 + (p.t - since) * 14.0).min(NEAR);
        let mut near: Vec<(u32, f32)> = self
            .kin
            .iter()
            .filter(|k| k.downed <= 0.0 && !k.climbing && !p.seen.contains(&k.id))
            // Sleepers sleep on, but for a friend beside them.
            .filter(|k| !k.asleep || k.bond(p.id) >= 25 && k.body.pos.distance(p.at) < 6.0)
            .filter(|k| self.beholds(k, p.at, far))
            .map(|k| (k.id, k.body.pos.distance(p.at)))
            .collect();
        near.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (id, _) in near.into_iter().take(MANY - p.seen.len()) {
            self.stop_and_look(p, id);
        }
    }
    /// One of them makes room, turns to it, follows it with their eyes and takes their hat off.
    /// The first two find something to say.
    fn stop_and_look(&mut self, p: &mut Passing, id: u32) {
        const LAST: [&str; 5] =
            ["Go well, #.", "#...", "Not #. Not today.", "Sleep now, #.", "I will mind your boots, #."];
        let Some(k) = self.kin.iter().find(|k| k.id == id) else { return };
        let scene = if k.bond(p.id) >= 40 { "mourn_close" } else { "mourn" };
        let stand = Some((self.aside(k, p.at), p.at.x));
        let line = LAST[(hash2(p.seed as i32, 60) as usize + p.seen.len()) % LAST.len()];
        let line = if p.seen.len() < 2 { line.replace('#', short(&p.name)) } else { String::new() };
        self.cut_for(id);
        if self.play_facing(scene, &[id], &line, stand) {
            p.seen.push(id);
        }
    }

    /// Where someone grieving can stand beside a friend's stone.
    pub(super) fn stone_to_visit(&self, id: u32) -> Option<P> {
        let g = self.ext.life.own(id)?.grief.last()?;
        let s = self.ext.life.stones.iter().rev().find(|s| short(&s.name) == g.name)?;
        (self.world.get(s.at.0, s.at.1) == tile::GRAVE).then_some((s.at.0 - 1, s.at.1))
    }

    /// A player reads the stone at `p`, and is given what was left there.
    pub(super) fn read_stone(&mut self, p: P) -> bool {
        let Some(n) = self.ext.life.stones.iter().position(|s| s.at == p) else { return false };
        let s = self.ext.life.stones[n].clone();
        let mut body = format!("Day {} to {}. {} {}", s.came, s.day, s.lines.join(" "), s.cause);
        if !s.things.is_empty() {
            let names: Vec<&str> = s.things.iter().map(|i| item_def(*i).label.as_str()).collect();
            let _ = write!(body, " You take what was theirs: {}.", names.join(", "));
            for it in &s.things {
                let left = self.player.bag.add(*it, 1);
                self.stores.add(*it, left);
                self.fx.push(Fx::Got { id: *it, n: 1 });
            }
            self.ext.life.stones[n].things.clear();
        }
        self.toast(s.name, body, Tone::Loss.color());
        let at = tile_center(p.0, p.1);
        self.fx.push(Fx::Ring { at, r: 2.5, color: [0.8, 0.86, 1.0], ping: false });
        true
    }

    /// Grief eases by itself: two days for a friend, four for a close one.
    pub(super) fn grief_fades(&mut self) {
        let day = self.day;
        for o in &mut self.ext.life.own {
            o.grief.retain(|g| day < g.day + if g.close { 4 } else { 2 });
        }
        let w = &self.world;
        self.ext.life.stones.retain(|s| w.get(s.at.0, s.at.1) == tile::GRAVE || !s.things.is_empty());
    }
}

/// Open level ground of a country, forty tiles of it. Gives back the middle of its floor.
#[cfg(test)]
pub fn meadow(g: &mut Game, climate: u8) -> Vec2 {
    use tile::{ASH, GRASS, SAND, SNOW};
    let x = g.world.hearth.0 + 40;
    let floor = g.world.surface_at(x);
    g.world.climate = climate;
    for x in x - 20..=x + 20 {
        for y in floor - 14..floor {
            g.world.set(x, y, tile::AIR);
            g.world.set_liquid(x, y, 0, false);
        }
        g.world.set(x, floor, [GRASS, SNOW, GRASS, SAND, GRASS, GRASS, SNOW, ASH][climate as usize]);
        for y in floor + 1..floor + 5 {
            g.world.set(x, y, tile::DIRT);
        }
    }
    vec2(x as f32 + 0.5, floor as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    /// Every country, every layer below and the water has its own row, and all it names is there.
    #[test]
    fn every_ground_takes_them_back_in_its_own_way() {
        use BiomeId::{
            Chime, Drowned, Ember, Frost, Glowmoss, Hush, Ossuary, Rootways, Rust, Salt, Stonewood, Weft,
        };
        let below =
            [Rootways, Chime, Glowmoss, Drowned, Frost, Ember, Ossuary, Hush, Weft, Salt, Stonewood, Rust];
        let all = (0..8).map(On::Land).chain(below.map(On::Under)).chain([On::Water]);
        for on in all {
            let rows: Vec<_> = grounds().grounds.iter().filter(|g| g.at.contains(&on)).collect();
            let [g] = rows[..] else { panic!("{} rows for {on:?}", rows.len()) };
            assert!(g.stays.len() > 1 && g.opens.len() > 2 && g.motes.len() > 1, "{on:?} is poor");
            assert!(g.stays.iter().map(|s| &s.0).chain(&g.first).all(|n| find_tile(n) != tile::AIR));
            for art in &g.opens {
                assert!(art.iter().all(|r| r.len() == art[0].len()), "{on:?}: crooked {art:?}");
                let known = |c: char| c == '.' || grounds().ink.contains_key(&c);
                assert!(art.iter().flat_map(|r| r.chars()).all(known), "{on:?}: no ink for {art:?}");
            }
        }
    }

    /// Where the snow of winter lies they go back into snow, but the peaks keep their own way and
    /// the dunes never see any.
    #[test]
    fn winter_takes_them_back_into_snow() {
        let mut g = Game::new(8);
        let mut row = |day: f32, climate: u8| {
            g.set_date(day);
            let at = meadow(&mut g, climate);
            ground_at(&g, at.x as i32, at.y as i32 - 1).at[0]
        };
        for climate in 0..8 {
            assert_eq!(row(9.0, climate), On::Land(climate), "in summer");
            let winter = if [3, 6, 7].contains(&climate) { climate } else { 1 };
            assert_eq!(row(21.0, climate), On::Land(winter), "in winter");
        }
        // A world begins with the last snow in the shade and green ground beside it.
        let g = Game::new(3);
        let (x, y) = (g.world.hearth.0, g.world.surface_at(g.world.hearth.0) - 1);
        assert!(g.ext.year.snow[usize::from(g.world.climate_at(x))] > 0.0);
        assert_eq!(ground_at(&g, x, y).at[0], On::Land(g.world.climate_at(x)), "on the first morning");
    }

    /// What stays belongs to that country, begins where they lay, and never stands like something
    /// planted: not in equal steps, all of one kind.
    #[test]
    fn what_stays_fits_the_land() {
        let mut g = Game::new(8);
        let (mut even, mut all) = (0, 0);
        for climate in 0..8 {
            let at = meadow(&mut g, climate);
            let mut k = g.kin[0].clone();
            (k.body.pos, k.role, k.traits) = (at, Role::Digger, [Trait::Brave, Trait::Tidy]);
            let own = ground_at(&g, k.tile().0, k.tile().1);
            let kinds: Vec<_> =
                own.stays.iter().map(|s| &s.0).chain(&own.first).map(|n| find_tile(n)).collect();
            for seed in 0..80 {
                let mut grow = g.growth(&k, seed * 977 + 5, None);
                assert!((2..=4).contains(&grow.len()), "country {climate}, seed {seed}: {grow:?}");
                assert!(grow.iter().all(|o| kinds.contains(&o.1)), "country {climate}: {grow:?}");
                assert!((grow[0].0.0 - k.tile().0).abs() < 2, "the first grows where they lay: {grow:?}");
                assert!(climate != 1 || grow[0].1 == tile::SAPLING, "a young fir in the snow");
                grow.sort_by_key(|o| o.0);
                let gap = |w: &[(P, TileId)]| w[1].0.0 - w[0].0.0;
                let row = grow.len() > 2 && grow.windows(2).all(|w| gap(w) == gap(&grow));
                all += usize::from(grow.len() > 2);
                even += usize::from(row);
                assert!(!row || grow.iter().any(|o| o.1 != grow[0].1), "a row of one kind: {grow:?}");
            }
        }
        println!("{even} of {all} stand in equal steps, and those are mixed");
        assert!(even * 4 < all, "{even} of {all}");
    }

    /// Seven people in one spot: whoever stops for a farewell makes room for it and for the
    /// others, and looks at it. The soul goes to where its friend stands by then.
    #[test]
    fn a_crowd_makes_room() {
        let mut g = Game::new(8);
        g.step(&Input::default());
        let at = meadow(&mut g, 0);
        while g.kin.len() < 7 {
            g.spawn_kin(at);
        }
        let id = g.kin[0].id;
        g.kin[1].add_bond(id, 60);
        for k in &mut g.kin {
            k.reset_task();
            k.asleep = false;
            (k.body.pos, k.body.was, k.body.vel) = (at, at, Vec2::ZERO);
        }
        let k = g.kin.remove(0);
        g.fx.clear();
        g.pass_away(&k, "Fell a long way.");
        let visit = g.fx.iter().find_map(|f| if let Fx::Passing { visit, .. } = f { *visit } else { None });
        for _ in 0..60 * 5 {
            g.step(&Input::default());
        }
        let there = visit.expect("it goes to its friend");
        assert!((g.kin[0].body.pos - there).length() < 0.2, "{} for {there}", g.kin[0].body.pos);
        let seen: Vec<_> = g.kin.iter().filter(|k| g.on_stage(k.id)).collect();
        assert_eq!(seen.len(), 6, "all of them stop");
        let mut x: Vec<f32> = seen.iter().map(|k| k.body.pos.x - at.x).collect();
        x.sort_by(f32::total_cmp);
        println!("they stand at {x:.1?}");
        assert!(x.iter().all(|x| x.abs() > 1.9), "nobody stands on them: {x:?}");
        assert!(x.windows(2).all(|x| x[1] - x[0] > 0.6), "nor on each other: {x:?}");
        assert!(seen.iter().all(|k| f32::from(k.facing) * (at.x - k.body.pos.x) > 0.0), "all look at them");
    }

    #[test]
    fn nobody_just_vanishes() {
        let mut g = Game::new(8);
        g.step(&Input::default());
        let (a, b) = (g.kin[0].id, g.kin[1].id);
        g.kin[1].add_bond(a, 60);
        g.kin[0].gear.tool = Some(item::PICK_COPPER);
        g.kin[0].traits = [Trait::Tidy, Trait::Brave];
        g.kin[1].reset_task();
        let near = g.kin[0].body.pos;
        g.kin[1].body.pos = near;
        let k = g.kin.remove(0);
        g.fx.clear();
        g.pass_away(&k, "Fell a long way.");
        assert!(g.fx.iter().any(|f| matches!(f, Fx::Passing { .. })));
        let grow = g.ext.life.passing[0].grow.clone();
        assert!(!grow.is_empty(), "something always grows on open ground");
        let mut secs = 0.0;
        while !g.ext.life.passing.is_empty() {
            g.passing_tick();
            secs += DT;
            assert!(secs < 11.0);
        }
        println!("a passing took {secs:.1} s and left {} plants", grow.len());
        assert!(secs > 5.5);
        assert!(grow.iter().all(|(p, t)| g.world.get(p.0, p.1) == *t), "{grow:?}");
        // The stone remembers, and gives back what was theirs, once.
        let s = g.ext.life.stones[0].clone();
        assert_eq!(s.cause, "Fell a long way.");
        assert!(s.lines.iter().any(|l| l.starts_with("Missed by")));
        assert!(g.read_stone(s.at));
        let has = |g: &Game| g.player.bag.count(item::PICK_COPPER);
        assert_eq!(has(&g), 1);
        assert!(g.read_stone(s.at));
        assert_eq!(has(&g), 1);
        let o = g.ext.life.own(b).expect("known");
        assert_eq!((o.grief.len(), o.habit.as_str()), (1, "sweep"));
    }

    /// When the last of them falls, each has a farewell and a stone, and all of it is over while
    /// the fire burns alone, before the view darkens and a wanderer comes.
    #[test]
    fn the_last_of_them_has_a_farewell_too() {
        let mut g = Game::new(14);
        for _ in 0..120 {
            g.step(&Input::default());
        }
        let all = g.kin.len() + 1;
        for k in &mut g.kin {
            k.downed = 90.0;
            k.hp = 0.0;
        }
        let at = g.player.body.pos;
        g.player.invuln = 0.0;
        g.hurt_player(9999.0, at, "Argued with a boulder.");
        let (mut seen, mut left) = (0, None);
        for _ in 0..60 * 30 {
            g.fx.clear();
            g.step(&Input::default());
            seen += g.fx.iter().filter(|f| matches!(f, Fx::Passing { .. })).count();
            if g.ext.me.is_none() && seen > 0 && g.ext.life.passing.is_empty() && left.is_none() {
                left = Some(g.player.dead);
            }
            if g.ext.wipes > 0 && g.ext.me.is_some() {
                break;
            }
        }
        assert_eq!(seen, all, "one farewell each");
        let left = left.expect("they were over before anyone came");
        println!("{left:.1} s between the last farewell and the wanderer");
        assert!(left > 3.0, "{left}");
        let life = &g.ext.life;
        assert_eq!(life.stones.len(), all);
        assert!(life.stones.iter().any(|s| s.cause == "Argued with a boulder."), "{:?}", life.stones);
        assert!(life.stones.iter().all(|s| s.things.is_empty()), "what was theirs is in the Stores");
        assert!(g.ext.me.is_some() && g.kin.is_empty(), "and somebody came");
    }

    #[test]
    fn no_two_passings_keep_the_same_time() {
        let all: Vec<Times> = (0..40).map(|s| times(s, s % 4 == 0, s % 2 == 0)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!((5.5..10.5).contains(&a.end), "{a:?}");
            assert!(all[..i].iter().all(|b| b != a));
        }
        let lo = all.iter().map(|t| t.end).fold(99.0f32, f32::min);
        let hi = all.iter().map(|t| t.end).fold(0.0f32, f32::max);
        println!("passings last {lo:.1} to {hi:.1} s");
    }
}
