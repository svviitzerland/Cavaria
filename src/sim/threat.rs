//! Sizing up a fight. Each side is reduced to its total damage per second and its total health,
//! and compared by Lanchester's square law: a side's strength is `dps × health`, since more
//! fighters both hit harder and last longer. A Kin fights when its side is `margin` times
//! stronger, keeps its distance and shoots when it has a bow and is the faster, and otherwise runs
//! for the Hearth and calls for help.
use super::db::{Ai, ItemKind, item_def};
use super::game::Game;
use super::kin::{Role, Task, Trait};
use super::manners::kin_data;
use super::mobs::Mob;
use super::path::{self, P};
use super::renown::Boon;
use glam::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stance {
    Fight,
    /// Keep away and shoot.
    Kite,
    Flee,
}

/// One side of a fight, summed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Side {
    pub dps: f32,
    pub hp: f32,
}
impl Side {
    pub fn strength(self) -> f32 {
        self.dps * self.hp
    }
}

/// Seconds between a creature's bites on a Kin, from `mob_contact`.
const BITE: f32 = 40.0 / 60.0;
/// Seconds between a Kin's swings and shots, from `kin_fight`.
pub const SWING: f32 = 0.7;
pub const SHOT: f32 = 1.5;
/// A Kin's walking speed in tiles per second.
const KIN_SPEED: f32 = 4.6;
/// Allies within this many tiles count; foes within this of the one faced.
const ALLY_R: f32 = 8.0;
const PACK_R: f32 = 7.0;
/// Seconds a judgement holds before it is made again.
const RETHINK: u64 = 20;
/// How long a call for help stands, in ticks, and how far it carries.
pub const ALARM_FOR: u64 = 600;
pub const ALARM_R: i32 = 30;

/// Does this creature mean harm right now? Moths and boars only when angered.
pub fn hostile(m: &Mob) -> bool {
    let d = m.def();
    d.dmg > 0.0
        && m.hp > 0.0
        && (!matches!(d.ai, Ai::Moth | Ai::Boar | Ai::Graze | Ai::Swim) || m.anger > 0.0)
}

impl Game {
    /// What Kin `i` strikes with: its own weapon, else the best in the Stores (borrowed, never
    /// taken), else its fists and whatever tools the colony has. Power per blow, and a bow?
    pub fn kin_arm(&self, i: usize) -> (f32, bool) {
        let k = &self.kin[i];
        let value = |it: u16| match item_def(it).kind {
            ItemKind::Blade { dmg, .. } => Some((dmg * self.keen(it), false)),
            ItemKind::Bow { dmg, .. } => Some((dmg * 0.8 * self.keen(it), true)),
            _ => None,
        };
        let own = k.gear.weapon.and_then(value);
        let shared = || self.stores.iter().filter_map(|(it, _)| value(it)).max_by(|a, b| a.0.total_cmp(&b.0));
        let (arm, bow) = own.or_else(shared).unwrap_or((4.0 + f32::from(self.best_tier) * 2.0, false));
        let strong = if k.has(Trait::Strong) { 1.35 } else { 1.0 };
        ((arm + k.skills[4] * 1.2) * strong * self.brawn(i) * (1.0 + self.boons.of(Boon::Might)), bow)
    }

    /// Damage per second Kin `i` deals to something with this armour.
    fn kin_dps(&self, i: usize, armor: f32) -> f32 {
        let (p, bow) = self.kin_arm(i);
        let (hit, every) = if bow { (p * 0.7, SHOT) } else { (p, SWING) };
        (hit - armor).max(hit * 0.25).max(1.0) / every
    }

    /// Health Kin `i` has against blows of `dmg`, counting garb: what it takes to bring them down.
    fn kin_ehp(&self, i: usize, dmg: f32) -> f32 {
        let k = &self.kin[i];
        let garb = self.garb_of(k.gear.garb);
        let taken = (dmg - garb * 0.6).max(dmg * 0.25) / dmg.max(0.01);
        k.hp * self.grit() / taken.max(0.01)
    }

    /// The foes around creature `j`: everything hostile within a few tiles of it.
    fn pack(&self, j: usize) -> Vec<usize> {
        let at = self.mobs[j].body.center();
        (0..self.mobs.len())
            .filter(|m| hostile(&self.mobs[*m]) && self.mobs[*m].body.center().distance(at) < PACK_R)
            .collect()
    }

    /// Both sides of a fight between Kin `i` (with whoever stands by it) and creature `j`'s pack.
    /// Also how many Kin and players stand with `i`, and whether a boss is among the foes.
    pub fn sides(&self, i: usize, j: usize) -> (Side, Side, usize, usize, bool) {
        let at = self.kin[i].body.center();
        let pack = self.pack(j);
        let n = pack.len().max(1) as f32;
        let armor = pack.iter().map(|m| self.mobs[*m].def().armor).sum::<f32>() / n;
        let bite = pack.iter().map(|m| self.mob_bite(&self.mobs[*m])).sum::<f32>() / n;
        let mut us = Side::default();
        let mut kin = 0;
        for (a, k) in self.kin.iter().enumerate() {
            let stands = a == i || k.downed <= 0.0 && !k.asleep && !k.has(Trait::Timid);
            if stands && k.body.center().distance(at) < ALLY_R {
                us.dps += self.kin_dps(a, armor);
                us.hp += self.kin_ehp(a, bite);
                kin += 1;
            }
        }
        let players: Vec<Vec2> = self.players().into_iter().filter(|p| p.distance(at) < ALLY_R).collect();
        for _ in &players {
            us.dps += self.player_dps(armor);
            us.hp += self.player.hp;
        }
        let mut them = Side::default();
        let mut boss = false;
        for m in pack {
            let (mob, d) = (&self.mobs[m], self.mobs[m].def());
            // Garb is already in our health, so their bites count in full here.
            them.dps += self.mob_bite(mob) * 0.7 / BITE;
            them.hp += mob.hp;
            boss |= d.boss;
        }
        (us, them, kin, players.len(), boss)
    }

    /// The best a player could do with what is in the pack, per second.
    fn player_dps(&self, armor: f32) -> f32 {
        self.player
            .bag
            .0
            .iter()
            .flatten()
            .filter_map(|s| match item_def(s.id).kind {
                ItemKind::Blade { dmg, rate, .. } => {
                    let dmg = dmg * self.keen(s.id);
                    Some((dmg - armor).max(dmg * 0.25) * rate)
                }
                _ => None,
            })
            .fold(3.0, f32::max)
    }

    /// Fight, keep away and shoot, or run, for Kin `i` faced with creature `j`.
    pub fn judge(&self, i: usize, j: usize) -> Stance {
        let k = &self.kin[i];
        let data = kin_data();
        let (us, them, kin, players, boss) = self.sides(i, j);
        if boss {
            // Never alone against the great ones: only in a band, with a player there.
            return if players > 0 && kin + players >= data.boss_group {
                Stance::Fight
            } else {
                Stance::Flee
            };
        }
        // Companions stand by the player they walk with.
        if k.follow && players > 0 {
            return Stance::Fight;
        }
        let mut need = if k.has(Trait::Brave) || k.role == Role::Guard || k.follow {
            data.brave
        } else if k.has(Trait::Timid) {
            data.timid
        } else {
            data.margin
        };
        if k.hp < k.max_hp() * 0.3 && !k.has(Trait::Brave) {
            need *= 2.0;
        }
        if us.strength() >= need * them.strength() {
            return Stance::Fight;
        }
        let speed = KIN_SPEED * if k.has(Trait::Nimble) { 1.3 } else { 1.0 };
        let (_, bow) = self.kin_arm(i);
        if bow && self.mobs[j].def().speed < speed {
            return Stance::Kite;
        }
        // Nobody outruns what is faster and already on them: better to turn and fight.
        let close = self.mobs[j].body.center().distance(k.body.center()) < 1.6;
        if close && self.mobs[j].def().speed > speed && us.strength() * 2.0 >= them.strength() {
            return Stance::Fight;
        }
        Stance::Flee
    }

    /// The judgement for Kin `i` against creature `j`, made again only every so often.
    pub(super) fn stance(&mut self, i: usize, j: usize) -> Stance {
        let id = self.mobs[j].id;
        if let Some((s, at, m)) = self.kin[i].gear.stance
            && m == id
            && self.tick < at + RETHINK
        {
            return s;
        }
        let s = self.judge(i, j);
        self.kin[i].gear.stance = Some((s, self.tick, id));
        s
    }

    /// Runs for home, around whatever is chasing, and calls for help.
    pub(super) fn flee(&mut self, i: usize, j: usize) {
        let foe = self.mobs[j].body.tile();
        self.ext.brain.alarm = Some((foe, self.tick));
        let k = &self.kin[i];
        if k.task == Task::Walk && !k.arrived() && k.gear.aid == super::brain::Aid::None {
            return;
        }
        let from = k.tile();
        let (hx, hy) = self.home_of(i);
        let dir = if foe.0 > from.0 { -1 } else { 1 };
        let goal = if (hx - from.0).abs() < 60 { (hx, hy) } else { (from.0 + dir * 12, from.1 - 2) };
        let avoid = [foe];
        let rules = path::Rules {
            max: 1500,
            avoid: &avoid,
            spent: Some(&self.ext.brain.nodes),
            ..Default::default()
        };
        let r = path::route(&self.world, from, goal, &rules, |p, _| {
            // Away, but never down: deeper into the dark is further from home, not nearer.
            (p.0 - goal.0).abs() + (p.1 - goal.1).abs() < 3 || (p.0 - from.0).abs() > 14 && p.1 <= from.1 + 4
        });
        let k = &mut self.kin[i];
        k.think(if k.has(Trait::Timid) { "No. No no no no." } else { "Too many! Back home!" });
        k.go(r.map(|r| r.0).unwrap_or_default(), Task::Walk);
    }

    /// Keeps a few tiles from a slower creature and shoots it.
    pub(super) fn kite(&mut self, i: usize, j: usize, dist: f32) {
        let foe = self.mobs[j].body.tile();
        let from = self.kin[i].tile();
        let busy = self.kin[i].task == Task::Walk && !self.kin[i].arrived();
        if dist < 4.5 && !busy {
            let away = if foe.0 > from.0 { -1 } else { 1 };
            let avoid = [foe];
            let w = &self.world;
            let rules = path::Rules {
                max: 600,
                avoid: &avoid,
                spent: Some(&self.ext.brain.nodes),
                ..Default::default()
            };
            let r = path::route(w, from, (from.0 + away * 7, from.1), &rules, |p, _| {
                (p.0 - foe.0).abs() >= 6 && path::stands(w, p.0, p.1, true)
            });
            if let Some((r, _)) = r {
                self.kin[i].go(r, Task::Walk);
            }
        }
        self.shoot(i, j);
    }

    /// Looses an arrow at creature `j` if it can be seen and the bow is ready.
    pub(super) fn shoot(&mut self, i: usize, j: usize) {
        let at = self.kin[i].body.center();
        let to = self.mobs[j].body.center() - at;
        let (power, _) = self.kin_arm(i);
        let k = &mut self.kin[i];
        if k.cd > 0.0 || !self.world.sees(at.x, at.y, at.x + to.x, at.y + to.y) {
            return;
        }
        k.cd = SHOT;
        k.swing = 1.0;
        k.facing = if to.x >= 0.0 { 1 } else { -1 };
        k.think("Hold still, you.");
        let lead = to.normalize_or_zero() * 20.0 + glam::vec2(0.0, -to.length() * 0.28);
        let s =
            super::mobs::Shot::new(super::mobs::ShotKind::Arrow { burn: false }, at, lead, power * 0.7, true);
        self.shots.push(s);
        self.fx_at(super::game::Sfx::Bow, at);
    }

    /// Goes to the aid of whoever called for help, if this Kin would hold its own there.
    pub(super) fn answer_alarm(&mut self, i: usize, from: P) -> bool {
        let Some((at, when)) = self.ext.brain.alarm else { return false };
        let k = &self.kin[i];
        let near = (at.0 - from.0).abs() <= ALARM_R && (at.1 - from.1).abs() <= ALARM_R;
        let able =
            k.role == Role::Guard || k.has(Trait::Brave) || k.hp > k.max_hp() * 0.6 && !k.has(Trait::Timid);
        let coming = self.kin.iter().filter(|k| k.gear.aid == super::brain::Aid::Defend).count();
        if self.tick > when + ALARM_FOR || !near || !able || coming >= 3 || k.follow {
            return false;
        }
        let w = &self.world;
        let rules = path::Rules { max: 2500, spent: Some(&self.ext.brain.nodes), ..Default::default() };
        let r = path::route(w, from, at, &rules, |p, _| {
            (p.0 - at.0).abs() <= 3 && (p.1 - at.1).abs() <= 2 && path::stands(w, p.0, p.1, true)
        });
        let Some((r, _)) = r else { return false };
        let k = &mut self.kin[i];
        k.think("I heard that! Coming!");
        k.go(r, Task::Walk);
        k.gear.aid = super::brain::Aid::Defend;
        true
    }
}
