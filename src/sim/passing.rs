//! When someone dies. They do not vanish: a last breath, the lantern on the pack goes out, the
//! body lies still. A soft white soul rises, looks round once, visits whoever or whatever they
//! were fond of, comes apart into motes, and where the motes sink into the ground something
//! grows. A stone by the Hearth keeps who they were, and their things, for anyone who visits.
//!
//! The simulation keeps the clock, plants what grows and sets the stone. What it looks like is
//! drawn on each screen from one `Fx::Passing` (gfx/passing.rs). It never holds anyone up: the
//! colony goes on around it, and friends close by stop of their own accord.
use super::body::DT;
use super::clime::Falls;
use super::db::{BiomeId, ItemId, TileId, item, item_def, tile, tile_def};
use super::game::{Fx, Game, Sfx, tile_center};
use super::kin::{Kin, Role, Trait};
use super::life::{Deeds, Grief};
use super::path::P;
use super::rng::hash2;
use super::tales::{Tone, short};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// The moments of a passing, in seconds from the last breath.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    /// The lantern is out.
    pub dark: f32,
    /// The soul leaves the body, has risen, has looked round.
    pub leave: f32,
    pub risen: f32,
    pub looked: f32,
    /// It has visited whoever it goes to (the same as `looked` if nobody).
    pub visited: f32,
    /// It comes apart, and the last mote sinks.
    pub apart: f32,
    pub end: f32,
}
/// Times that differ a little for everyone. A death in bed is slower and says less.
pub fn times(seed: u32, quiet: bool, visits: bool) -> Times {
    let r = |n: i32, lo: f32, hi: f32| lo + (hi - lo) * super::stage::roll(seed, n);
    let slow = if quiet { 1.15 } else { 1.0 };
    let dark = r(1, 1.0, 1.5) * slow;
    let leave = dark + r(2, 0.4, 0.8);
    let risen = leave + r(3, 0.9, 1.4) * slow;
    let looked = risen + if quiet { 0.3 } else { r(4, 0.7, 1.2) };
    let visited = looked + if visits { r(5, 1.2, 1.7) } else { 0.0 };
    let apart = visited + r(6, 0.8, 1.2);
    Times { dark, leave, risen, looked, visited, apart, end: apart + r(7, 1.3, 1.8) }
}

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
    /// What will grow, and where.
    pub grow: Vec<(P, TileId)>,
    mourned: bool,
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
            .filter(|o| o.downed <= 0.0 && o.bond(k.id) >= 25 && o.body.pos.distance(at) < 13.0)
            .max_by_key(|o| o.bond(k.id))
            .map(|o| o.body.pos);
        let bed = k.bed.map(|b| vec2(b.0 as f32 + 0.5, b.1 as f32 + 1.0)).filter(|b| b.distance(at) < 13.0);
        let visit = friend.or(bed.filter(|b| b.distance(at) > 1.5));
        let grow = self.growth(k, seed);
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
        self.ext.life.passing.push(Passing {
            id: k.id,
            name: k.name.clone(),
            at,
            t: 0.0,
            seed,
            quiet: own.dying,
            visits: visit.is_some(),
            grow,
            mourned: false,
        });
        self.set_stone(k, &own.deeds, cause);
        self.leave_a_gap(k);
    }

    /// Where the motes will come down, and as what: whatever belongs in that ground.
    fn growth(&self, k: &Kin, seed: u32) -> Vec<(P, TileId)> {
        let (x, y) = k.tile();
        let w = &self.world;
        let top = y <= w.surface_at(x) + 3;
        let green = k.has(Trait::GreenThumb) || k.role == Role::Grower;
        let what = |n: i32| match w.biome_at(x, y) {
            BiomeId::Glowmoss => [tile::GLOWCAP, tile::GLOWCAP, tile::MUSHROOM][n as usize % 3],
            BiomeId::Ember => tile::EMBERBLOOM,
            _ if top && green && n == 0 => tile::SAPLING,
            // No flowers in the snow: one young tree, and grass that holds out around it.
            _ if top && w.falls(x) == Falls::Snow => [tile::SAPLING, tile::TALLGRASS][n.min(1) as usize],
            _ if top => [tile::FLOWER, tile::FLOWER, tile::TALLGRASS][n as usize % 3],
            _ => [tile::GLOWCAP, tile::MUSHROOM][n as usize % 2],
        };
        let mut out: Vec<(P, TileId)> = vec![];
        let first = (hash2(seed as i32, 40) % 2) as i32 * 2 - 1;
        for n in 0..12 {
            let dx = (n + 1) / 2 * if n % 2 == 0 { first } else { -first };
            let spot = (-3..=4).map(|dy| (x + dx, y + dy)).find(|p| {
                let bare = matches!(w.get(p.0, p.1), tile::AIR | tile::TALLGRASS);
                bare && w.solid(p.0, p.1 + 1) && w.liquid(p.0, p.1).0 == 0
            });
            let want = 3 + (hash2(seed as i32, 41) % 3) as usize;
            if let Some(p) = spot
                && out.len() < want
            {
                let t = what(out.len() as i32);
                // Flowers ask for soil. On planks and bare rock the motes simply sink in.
                if w.supported(p.0, p.1, t) && !tile_def(w.get(p.0, p.1 + 1)).label.contains("Plank") {
                    out.push((p, t));
                }
            }
        }
        out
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
            if !p.mourned && p.t >= t.dark {
                p.mourned = true;
                self.stop_and_mourn(p);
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

    /// Friends within sight stop what they do, if nothing is after them.
    fn stop_and_mourn(&mut self, p: &Passing) {
        const LAST: [&str; 5] =
            ["Go well, #.", "#...", "Not #. Not today.", "Sleep now, #.", "I will mind your boots, #."];
        if self.tense() || self.threatened(p.at) {
            return;
        }
        let mut near: Vec<(u32, i32)> = self
            .kin
            .iter()
            .filter(|k| k.downed <= 0.0 && k.arrived() && !k.climbing && k.body.pos.distance(p.at) < 14.0)
            .map(|k| (k.id, k.bond(p.id)))
            .collect();
        near.sort_by_key(|k| -k.1);
        for (n, (id, _)) in near.into_iter().take(4).enumerate() {
            let line = LAST[(hash2(p.seed as i32, 60) as usize + n) % LAST.len()];
            self.cut_for(id);
            self.play_saying("mourn", &[id], &line.replace('#', short(&p.name)));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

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
