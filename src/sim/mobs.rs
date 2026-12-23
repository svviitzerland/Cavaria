//! Creatures, projectiles and spawning.
use super::body::{Body, DT, GRAVITY, Move, glide};
use super::db::{Ai, BiomeId, CreatureDef, Pot, When, creature, db, item_def, tile, tile_def};
use super::game::{Fx, Game, Sfx, tile_center};
use super::renown::Boon;
use super::strata::Trick;
use super::tales::Tale;
use super::world::Omen;
use glam::{DVec2, Vec2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mob {
    pub id: u32,
    pub kind: u16,
    pub body: Body,
    pub hp: f32,
    pub facing: i8,
    pub hurt: f32,
    pub stun: f32,
    pub burn: f32,
    /// Where it believes its prey is, and for how long it will keep believing.
    pub goal: Option<Vec2>,
    pub mind: f32,
    pub anger: f32,
    pub t: f32,
    pub cd: f32,
    pub phase: u8,
    /// Part of a siege or tide: never despawns, always hunts.
    pub raider: bool,
    pub age: f32,
}
impl Mob {
    pub fn def(&self) -> &'static CreatureDef {
        &db().creatures[self.kind as usize]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub enum ShotKind {
    Arrow {
        burn: bool,
    },
    Pot(Pot),
    Spit,
    Note,
    /// A decoy still making a racket.
    Chatter,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub kind: ShotKind,
    pub pos: Vec2,
    pub vel: Vec2,
    pub dmg: f32,
    pub friendly: bool,
    pub life: f32,
    /// What rounding left out of the last step, as in a `Body`.
    #[serde(skip)]
    rest: DVec2,
}
impl Shot {
    pub fn new(kind: ShotKind, pos: Vec2, vel: Vec2, dmg: f32, friendly: bool) -> Self {
        Shot { kind, pos, vel, dmg, friendly, life: 5.0, rest: DVec2::ZERO }
    }
    /// Goes on along its way for one tick, or one of so many parts of it.
    pub fn fly(&mut self, parts: f32) {
        glide(&mut self.pos, &mut self.rest, self.vel * DT / parts);
    }
}

impl Game {
    pub fn spawn_mob(&mut self, kind: u16, at: Vec2, raider: bool) -> usize {
        let d = &db().creatures[kind as usize];
        let id = self.id();
        let t = self.rng.range(0.0, 3.0);
        self.mobs.push(Mob {
            id,
            kind,
            body: Body::new(at, d.w, d.h),
            hp: self.world.hp_of(d, at),
            facing: 1,
            hurt: 0.0,
            stun: 0.0,
            burn: 0.0,
            goal: None,
            mind: 0.0,
            anger: 0.0,
            t,
            cd: 1.0,
            phase: 0,
            raider,
            age: 0.0,
        });
        self.mobs.len() - 1
    }

    pub fn hurt_mob(&mut self, i: usize, dmg: f32, from: Vec2, kb: f32, by_us: bool) {
        let max = self.mob_max(&self.mobs[i]);
        let m = &mut self.mobs[i];
        if m.hp <= 0.0 {
            return;
        }
        let d = m.def();
        if d.ai == Ai::Shell && m.phase == 0 && dmg < max * 3.0 {
            // Shut tight. Only a heavy blow cracks it open.
            let at = m.body.center();
            m.anger = 12.0;
            m.goal = Some(from);
            m.mind = 5.0;
            if kb >= 14.0 {
                m.phase = 2;
                m.cd = 2.6;
                m.stun = 0.6;
                self.fx_at(Sfx::Crumble, at);
            } else {
                self.fx.push(Fx::Strike { at, tile: tile::STILLSTONE, flow: 0, mine: true });
            }
            return;
        }
        let dealt = (dmg - d.armor).max(dmg * 0.25).max(1.0);
        m.hp -= dealt;
        m.hurt = 0.18;
        m.anger = 12.0;
        m.goal = Some(from);
        m.mind = 5.0;
        let c = m.body.center();
        let dir = (c - from).normalize_or_zero();
        let mass = if d.boss || matches!(d.ai, Ai::Listener | Ai::Giant) { 0.12 } else { 1.0 };
        if kb > 0.0 {
            m.body.vel = m.body.vel * 0.3 + vec2(dir.x * kb, -kb * 0.45) * mass;
            m.stun = m.stun.max(0.16 * mass);
        }
        // Madam Snuff leaves before she can lose, twice.
        if d.name == "madam_snuff" && m.hp < max * 0.25 && self.ext.snuff < 2 {
            m.hp = 0.0;
            m.raider = false;
            self.snuff_falls(c);
            return;
        }
        let dead = m.hp <= 0.0;
        self.fx.push(Fx::Number {
            at: c - vec2(0.0, d.h * 0.6),
            v: dealt.round() as i32,
            color: [255, 236, 190],
        });
        if kb > 0.0 {
            self.fx.push(Fx::Stop(0.02));
            self.fx.push(Fx::Burst { at: c, color: [226, 214, 220], n: 5, up: 2.0 });
            self.fx_at(Sfx::MobHurt, c);
        }
        if dead {
            self.mob_dies(i, by_us);
        }
    }

    fn mob_dies(&mut self, i: usize, by_us: bool) {
        let (kind, c, id) = (self.mobs[i].kind, self.mobs[i].body.center(), self.mobs[i].id);
        let d = &db().creatures[kind as usize];
        // What a thief carried comes back.
        for (_, it, n) in self.ext.loot.iter().filter(|l| l.0 == id).copied().collect::<Vec<_>>() {
            self.drop_item(c, it, n);
        }
        self.ext.loot.retain(|l| l.0 != id);
        if d.name == "madam_snuff" {
            self.snuff_falls(c);
        }
        self.mob_fallen(i);
        if d.ai == Ai::Giant {
            self.sleeper_falls(id);
        }
        let luck = self.luck();
        let veil = if self.world.omen == Omen::ThinVeil && d.ai == Ai::Hush { 0.3 } else { 0.0 };
        for (it, n, p) in &d.drop_ids {
            let charm = matches!(item_def(*it).kind, super::db::ItemKind::Charm(_));
            if charm && (self.player.bag.count(*it) > 0 || self.player.charms.contains(&Some(*it))) {
                self.drop_item(c, super::db::item::AMBER, 4);
            } else if self.rng.chance(p + luck * 0.4 + veil) {
                let more = if matches!(item_def(*it).kind, super::db::ItemKind::Material) {
                    self.world.plenty(c.x as i32, c.y as i32)
                } else {
                    1.0
                };
                self.drop_item(c, *it, (*n as f32 * more).round() as u32);
            }
        }
        self.fx.push(Fx::Burst { at: c, color: [240, 226, 200], n: if d.boss { 90 } else { 16 }, up: 5.0 });
        self.fx.push(Fx::Shake(if d.boss { 1.0 } else { 0.12 }));
        self.fx_at(Sfx::MobDie, c);
        if d.dmg > 0.0 {
            self.stats.slain += 1;
        }
        if !by_us {
            return;
        }
        let who = self.companion_or_me();
        if d.boss {
            let label = self.mob_label(&self.mobs[i]);
            self.tell(Tale::Warden, &who, &label, "", 0);
        } else if d.dmg > 0.0 && !self.stats.slain_kinds.contains(&kind) && (d.ai != Ai::Hush || d.hp > 100.0)
        {
            self.stats.slain_kinds.push(kind);
            let label = d.label.trim_start_matches("The ").to_string();
            self.tell(Tale::Slain, &who, &label, "", 0);
        }
    }

    /// Nearest person a creature could attack, as (position, `is_player`, index).
    pub fn nearest_person(&self, at: Vec2, max: f32) -> Option<(Vec2, Option<usize>)> {
        let mut best = None;
        let mut bd = max;
        // Every player, the first Lantern or a guest, is fair game alike.
        for p in self.players() {
            let d = p.distance(at);
            if d < bd {
                bd = d;
                best = Some((p, None));
            }
        }
        for (i, k) in self.kin.iter().enumerate() {
            let d = k.body.center().distance(at);
            if d < bd && k.downed <= 0.0 {
                bd = d;
                best = Some((k.body.center(), Some(i)));
            }
        }
        best
    }

    pub(super) fn mobs_tick(&mut self) {
        let noises = std::mem::take(&mut self.noises);
        let people = self.players();
        for i in 0..self.mobs.len() {
            self.mob_sense(i, &noises);
            self.mob_think(i);
            self.mob_contact(i);
        }
        self.noises = noises;
        self.trail_tick();
        self.sleepers_tick();
        let hearth = tile_center(self.world.hearth.0, self.world.hearth.1);
        self.mobs.retain(|m| {
            // Creatures stay while anyone is about, not only the first Lantern.
            let far = people.iter().all(|p| m.body.pos.distance(*p) > 62.0);
            m.hp > 0.0 && (m.raider && m.body.pos.distance(hearth) < 200.0 || !far)
        });
        if !self.ext.loot.is_empty() {
            let mobs = &self.mobs;
            self.ext.loot.retain(|l| mobs.iter().any(|m| m.id == l.0));
        }
        if self.tick.is_multiple_of(45) {
            self.try_spawn();
        }
    }

    fn mob_sense(&mut self, i: usize, noises: &[(Vec2, f32)]) {
        let w = &self.world;
        let m = &mut self.mobs[i];
        let d = m.def();
        let c = m.body.center();
        m.hurt -= DT;
        m.stun -= DT;
        m.anger -= DT;
        m.mind -= DT;
        m.cd -= DT;
        m.t += DT;
        m.age += DT;
        if m.mind <= 0.0 {
            m.goal = None;
        }
        let carry = w.feel(c.y as i32).hear;
        for (at, loud) in noises {
            let r = d.hear * loud * carry;
            if c.distance(*at) < r && w.sound_distance(c.x, c.y, at.x, at.y) < r {
                m.goal = Some(*at);
                m.mind = m.mind.max(4.0);
            }
        }
        let mut burned = false;
        if m.burn > 0.0 {
            m.burn -= DT;
            burned = (self.tick + u64::from(m.id)).is_multiple_of(30);
        }
        let lava = m.body.lava && !d.lavaproof && (self.tick + u64::from(m.id)).is_multiple_of(20);
        let trap = {
            let (x, y) = m.body.tile();
            w.get(x, y) == tile::THORNS && (self.tick + u64::from(m.id)).is_multiple_of(30)
        };
        let chime = d.ai == Ai::Hush && (self.tick + u64::from(m.id)).is_multiple_of(60) && {
            let (x, y) = m.body.tile();
            (-6..=6).any(|dx| (-6..=6).any(|dy| w.get(x + dx, y + dy) == tile::CHIME))
        };
        if burned {
            self.hurt_mob(i, 5.0, c, 0.0, true);
            self.fx.push(Fx::Burst { at: c, color: [255, 150, 60], n: 3, up: 2.0 });
        }
        if lava {
            self.hurt_mob(i, 18.0, c, 0.0, false);
        }
        if trap {
            // Where creatures are tougher, so is what is built against them.
            let dmg = 12.0 * super::strata::toughness(self.world.level(c.y as i32));
            self.hurt_mob(i, dmg, c + vec2(0.0, 1.0), 5.0, true);
        }
        if chime {
            self.hurt_mob(i, 11.0, c, 0.0, true);
            self.fx.push(Fx::Ring { at: c, r: 5.0, color: [1.0, 0.9, 0.6], ping: false });
            self.fx_at(Sfx::Gong, c);
        }
    }

    fn mob_think(&mut self, i: usize) {
        if self.mobs[i].hp <= 0.0 {
            return;
        }
        let d = self.mobs[i].def();
        let c = self.mobs[i].body.center();
        if d.ai == Ai::Raider {
            return self.raider_think(i);
        }
        if matches!(
            d.ai,
            Ai::Tether | Ai::Shell | Ai::Lurk | Ai::Thief | Ai::Trail | Ai::Burrow | Ai::Guide | Ai::Giant
        ) {
            let eyes =
                !(matches!(d.ai, Ai::Guide | Ai::Burrow) || d.ai == Ai::Giant && self.mobs[i].phase == 0);
            let prey = self
                .nearest_person(c, 11.0)
                .filter(|(p, _)| eyes && self.world.sees(c.x, c.y, p.x, p.y))
                .map(|p| p.0);
            // A lurker gives nothing away by looking.
            if let Some(p) = prey
                && !(d.ai == Ai::Lurk && self.mobs[i].phase == 0)
            {
                let m = &mut self.mobs[i];
                m.goal = Some(p);
                m.mind = m.mind.max(2.5);
            }
            return self.denizen_think(i, prey);
        }
        let calm_boar = d.ai == Ai::Boar && self.mobs[i].anger <= 0.0;
        let ai = match d.ai {
            Ai::Boar if calm_boar => Ai::Graze,
            Ai::Boar => Ai::Walk,
            a => a,
        };
        let prey = match ai {
            Ai::Graze | Ai::Listener => None,
            _ => {
                let sight = if self.mobs[i].raider || d.boss { 120.0 } else { 10.0 };
                self.nearest_person(c, sight)
                    .filter(|(p, _)| sight > 100.0 || self.world.sees(c.x, c.y, p.x, p.y))
            }
        };
        let shrine = self.siege.as_ref().map(|s| tile_center(s.shrine.0, s.shrine.1));
        let slow = if self.mobs[i].stun > 0.0 { 0.0 } else { 1.0 };
        let daylight = self.daylight();
        let outside = c.y < self.world.surface_at(c.x as i32) as f32 + 1.0;
        let r = self.rng.f();
        let friend = self.plays_with(self.mobs[i].id);
        let w = &self.world;
        let m = &mut self.mobs[i];
        if let Some((p, _)) = prey
            && d.ai != Ai::Moth
        {
            m.goal = Some(p);
            m.mind = m.mind.max(2.5);
        }
        let goal = m.goal;
        let to = goal.map_or(Vec2::ZERO, |g| g - c);
        let speed = d.speed * slow;
        let mut step = Move { step_up: true, ..Default::default() };
        match ai {
            Ai::Graze => {
                let scared = m.anger > 0.0;
                if let Some(x) = friend {
                    m.facing = if x >= c.x { 1 } else { -1 };
                } else if r < 0.01 {
                    m.facing = -m.facing;
                }
                let v = if scared {
                    -to.x.signum() * speed * 2.2
                } else if friend.is_some() {
                    0.0
                } else if (m.t * 0.3 + m.id as f32).sin() > 0.2 {
                    f32::from(m.facing) * speed * 0.5
                } else {
                    0.0
                };
                m.body.vel.x += (v - m.body.vel.x) * 0.15;
                if m.body.wall != 0 && m.body.ground {
                    m.body.vel.y = -11.0;
                    m.facing = -m.facing;
                }
                m.body.vel.y += GRAVITY * DT;
            }
            Ai::Walk | Ai::Caster => {
                let keep = if d.ai == Ai::Caster { 7.0 } else { 0.0 };
                let want = if goal.is_some() {
                    if to.length() < keep { -to.x.signum() } else { to.x.signum() }
                } else if (m.t * 0.25 + m.id as f32).sin() > 0.0 {
                    f32::from(m.facing) * 0.35
                } else {
                    0.0
                };
                if slow > 0.0 {
                    m.body.vel.x += (want * speed - m.body.vel.x) * 0.12;
                }
                if m.body.ground
                    && slow > 0.0
                    && (m.body.wall != 0 || goal.is_some() && to.y < -2.0 && r < 0.03)
                {
                    m.body.vel.y = -14.5;
                }
                if goal.is_none() && m.body.wall != 0 {
                    m.facing = -m.facing;
                }
                m.body.vel.y += GRAVITY * DT;
                step.drop_through = to.y > 1.5;
            }
            Ai::Hop => {
                if m.body.ground {
                    m.body.vel.x *= 0.8;
                    if m.cd <= 0.0 && slow > 0.0 {
                        let go = if goal.is_some() {
                            to.x.signum()
                        } else if r < 0.5 {
                            -0.4
                        } else {
                            0.4
                        };
                        m.body.vel = vec2(go * speed * 1.9, if goal.is_some() { -13.0 } else { -8.0 });
                        m.cd = if goal.is_some() { 0.55 } else { 1.8 };
                    }
                }
                m.body.vel.y += GRAVITY * DT;
            }
            Ai::Fly | Ai::Moth => {
                let calm = goal.is_none() || d.ai == Ai::Moth && m.anger <= 0.0;
                let bob = vec2((m.t * 2.1 + m.id as f32).sin(), (m.t * 3.3).cos());
                let want = if calm { bob * speed * 0.4 } else { to.normalize_or_zero() * speed + bob * 1.5 };
                if slow > 0.0 {
                    m.body.vel += (want - m.body.vel) * 0.07;
                }
            }
            Ai::Swim => {
                if m.body.wet {
                    let wet_prey = goal.is_some_and(|g| w.liquid(g.x as i32, g.y as i32).0 > 20);
                    let want = if wet_prey {
                        to.normalize_or_zero() * speed
                    } else {
                        vec2(f32::from(m.facing) * speed * 0.35, (m.t * 1.4).sin() * 0.6)
                    };
                    m.body.vel += (want - m.body.vel) * 0.08;
                    if m.body.wall != 0 || r < 0.003 {
                        m.facing = -m.facing;
                    }
                } else {
                    m.body.vel.y += GRAVITY * DT;
                    m.body.vel.x *= 0.98;
                    if m.body.ground && m.cd <= 0.0 {
                        m.body.vel = vec2((r - 0.5) * 8.0, -7.0);
                        m.cd = 0.7;
                    }
                }
            }
            Ai::Ghost => {
                step.no_clip = true;
                let drift = vec2((m.t * 0.7).sin(), (m.t * 1.1).cos()) * 0.8;
                let want = if goal.is_some() { to.normalize_or_zero() * speed } else { drift };
                m.body.vel += (want - m.body.vel) * 0.04 * slow;
            }
            Ai::Hush => {
                step.no_clip = true;
                // In a siege the Hush wants the shrine quiet above all.
                let target = match (shrine, goal) {
                    (Some(b), Some(g)) if !m.id.is_multiple_of(3) && g.distance(c) > 3.0 => b,
                    (Some(b), None) => b,
                    (_, Some(g)) => g,
                    _ => c + vec2((m.t * 0.5 + m.id as f32).sin(), (m.t * 0.8).cos()) * 3.0,
                };
                let rock = if w.opaque(c.x as i32, c.y as i32) { 0.55 } else { 1.0 };
                let v = (target - c).normalize_or_zero() * speed * rock;
                m.body.vel += (v + vec2(0.0, (m.t * 4.0).sin()) - m.body.vel) * 0.06 * slow;
                // Daylight unmakes it.
                if outside && daylight > 0.8 {
                    m.hp -= 12.0 * DT;
                }
            }
            Ai::Listener => {
                step.no_clip = true;
                let want = match goal {
                    Some(_) if to.length() > 0.6 => to.normalize_or_zero() * speed,
                    _ => vec2((m.t * 0.4).sin(), (m.t * 0.23).cos() * 0.4) * 1.6,
                };
                m.body.vel += (want - m.body.vel) * 0.05;
            }
            Ai::Warden => return self.warden_think(i, to),
            // Boars walk or graze, and the rest think elsewhere.
            _ => {}
        }
        m.body.step(w, step);
        if m.body.vel.x.abs() > 0.4 && (goal.is_some() || d.ai != Ai::Graze) {
            m.facing = m.body.vel.x.signum() as i8;
        }
        if d.ai == Ai::Caster && goal.is_some() && m.cd <= 0.0 && to.length() < 14.0 && slow > 0.0 {
            m.cd = 2.2;
            let dmg = self.world.dmg_of(d, d.dmg, c);
            self.shots.push(Shot::new(ShotKind::Spit, c, to.normalize_or_zero() * 11.0, dmg, false));
            self.fx_at(Sfx::Growl, c);
        }
        if d.ai == Ai::Hush && (self.tick + u64::from(self.mobs[i].id)).is_multiple_of(20) {
            self.snuff(c);
        }
        if d.ai == Ai::Listener {
            let m = &mut self.mobs[i];
            m.phase = u8::from(m.goal.is_some());
            let (calm, near) = (m.goal.is_none() && m.age > 8.0, c.distance(self.player.body.center()));
            m.anger = if calm { m.anger } else { 12.0 };
            if calm && m.anger <= -6.0 {
                m.hp = 0.0;
                self.fx.push(Fx::Burst { at: c, color: [60, 56, 80], n: 40, up: 2.0 });
                self.fx_at(Sfx::Whisper, c);
                if near < 40.0 {
                    let who = self.companion_or_me();
                    self.tell(Tale::Listener, &who, "", "", 0);
                }
            }
        }
    }

    /// The Hush puts out torches.
    pub(super) fn snuff(&mut self, c: Vec2) {
        let (x, y) = (c.x.floor() as i32, c.y.floor() as i32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if self.world.get(x + dx, y + dy) == tile::TORCH {
                    self.world.set(x + dx, y + dy, tile::AIR);
                    self.note_repair(x + dx, y + dy, tile::TORCH);
                    self.drop_item(tile_center(x + dx, y + dy), super::db::item::TORCH, 1);
                    self.fx_at(Sfx::Whisper, c);
                }
            }
        }
    }

    fn warden_think(&mut self, i: usize, to: Vec2) {
        // Beasts called with a lure have patterns of their own; see nature.rs.
        if super::nature::GIANTS.contains(&self.mobs[i].def().name.as_str()) {
            return self.giant_think(i, to);
        }
        let max = self.mob_max(&self.mobs[i]);
        let gate = self.gate_warden_of(&self.mobs[i]);
        let (quick, moves) = gate.as_ref().map_or((1.0, vec![]), |g| (g.of(|t| t.speed), g.moves()));
        let helper = gate.as_ref().map(|_| self.local_kind(self.mobs[i].body.pos.y as i32));
        let harm = self.world.dmg_of(self.mobs[i].def(), self.mobs[i].def().dmg, self.mobs[i].body.pos)
            * gate.as_ref().map_or(1.0, |g| g.of(|t| t.dmg));
        let mends = gate.as_ref().is_some_and(|g| g.traits.iter().any(|t| t.mends));
        let mut quake = false;
        let w = &self.world;
        let m = &mut self.mobs[i];
        let d = m.def();
        let c = m.body.center();
        // Anger is 12 at every blow and runs down: three seconds unhurt and it starts to heal.
        if mends && m.anger < 9.0 {
            m.hp = (m.hp + max * 0.02 * DT).min(max);
        }
        let speed = d.speed * quick;
        let rage = 1.0 + (1.0 - m.hp / max) * 0.7;
        if to.x.abs() > 0.5 && m.phase != 2 {
            m.facing = to.x.signum() as i8;
        }
        let flies = matches!(d.name.as_str(), "drowned_lord" | "silence");
        let mut step = Move { step_up: true, no_clip: flies, ..Default::default() };
        // phase 0 approach, 1 wind-up, 2 committed, 3 recover
        let mut shots = vec![];
        let mut summon = None;
        let mut slam = false;
        match m.phase {
            0 => {
                if flies {
                    let want =
                        (to - vec2(f32::from(m.facing) * 5.0, 4.0)).clamp_length_max(1.0) * speed * rage;
                    m.body.vel += (want - m.body.vel) * 0.05;
                } else {
                    m.body.vel.x += (f32::from(m.facing) * speed * rage - m.body.vel.x) * 0.08;
                    m.body.vel.y += GRAVITY * DT;
                    if m.body.ground && (m.body.wall != 0 || to.y < -4.0 && m.t % 1.0 < DT) {
                        m.body.vel.y = -19.0;
                    }
                    step.drop_through = to.y > 2.0;
                }
                if m.cd <= 0.0 && to.length() < 16.0 {
                    m.phase = 1;
                    m.cd = 0.55 / rage;
                }
            }
            1 => {
                m.body.vel.x *= 0.85;
                if flies {
                    m.body.vel *= 0.9;
                } else {
                    m.body.vel.y += GRAVITY * DT;
                }
                if m.cd <= 0.0 {
                    m.phase = 2;
                    let dir = to.normalize_or_zero();
                    let trick = moves.get(m.t as usize % moves.len().max(1)).copied();
                    match d.name.as_str() {
                        _ if trick.is_some() => match trick {
                            Some(Trick::Leap) if flies => {
                                m.body.vel = dir * 20.0;
                                m.cd = 0.7;
                            }
                            Some(Trick::Leap) => {
                                m.body.vel = vec2(to.x.clamp(-9.0, 9.0) * 1.3, -20.0);
                                m.cd = 1.4;
                            }
                            Some(Trick::Charge | Trick::Fire) => {
                                m.body.vel =
                                    if flies { dir * 22.0 } else { vec2(f32::from(m.facing) * 24.0, -4.0) };
                                m.cd = 0.8;
                            }
                            Some(Trick::Summon) => {
                                summon = helper.map(|h| (h, 2));
                                m.cd = 0.4;
                            }
                            Some(Trick::Ring) => {
                                for k in 0..10 {
                                    let a = k as f32 * std::f32::consts::TAU / 10.0 + m.t;
                                    shots.push((ShotKind::Note, Vec2::from_angle(a) * 7.5));
                                }
                                m.cd = 0.5;
                            }
                            Some(Trick::Fan) => {
                                for k in -2..=2 {
                                    shots.push((ShotKind::Spit, vec2(dir.x * 12.0, -7.0 + k as f32 * 2.2)));
                                }
                                m.cd = 0.4;
                            }
                            _ => {
                                quake = true;
                                m.cd = 0.6;
                            }
                        },
                        "mother_root" | "chimeking" if m.t as i32 % 2 == 0 => {
                            m.body.vel = vec2(to.x.clamp(-9.0, 9.0) * 1.3, -20.0);
                            m.cd = 1.4;
                        }
                        "mother_root" => {
                            summon = Some((creature("snapper"), 1));
                            m.cd = 0.3;
                        }
                        "chimeking" => {
                            for k in -2..=2 {
                                let v = vec2(dir.x * 12.0, -7.0 + k as f32 * 2.2);
                                shots.push((ShotKind::Spit, v));
                            }
                            m.cd = 0.4;
                        }
                        "drowned_lord" => {
                            if m.t as i32 % 3 == 0 {
                                summon = Some((creature("hushling"), 1));
                            }
                            for k in 0..8 {
                                let a = k as f32 * std::f32::consts::FRAC_PI_4 + m.t;
                                shots.push((ShotKind::Note, Vec2::from_angle(a) * 7.0));
                            }
                            m.cd = 0.5;
                        }
                        "cinderstag" => {
                            m.body.vel = vec2(f32::from(m.facing) * 24.0, -4.0);
                            m.cd = 0.8;
                        }
                        _ => {
                            if m.t as i32 % 2 == 0 {
                                for k in 0..12 {
                                    let a = k as f32 * std::f32::consts::FRAC_PI_6 + m.t;
                                    shots.push((ShotKind::Note, Vec2::from_angle(a) * 8.0));
                                }
                            } else {
                                m.body.vel = dir * 22.0;
                            }
                            m.cd = 0.8;
                        }
                    }
                }
            }
            2 => {
                if !flies {
                    m.body.vel.y += GRAVITY * DT;
                }
                let fire = d.name == "cinderstag" && moves.is_empty() || moves.contains(&Trick::Fire);
                if fire && (m.t * 20.0) as i32 % 3 == 0 {
                    shots.push((ShotKind::Spit, vec2(0.0, -6.0)));
                }
                if m.body.landed > 12.0 {
                    slam = true;
                    m.cd = 0.0;
                }
                if m.cd <= 0.0 {
                    m.phase = 3;
                    // The flying Wardens are winded after each attack and sink into reach.
                    m.cd = if flies { 1.9 } else { 0.5 };
                }
            }
            _ => {
                m.body.vel.x *= 0.88;
                if flies {
                    let want = (to - vec2(f32::from(m.facing) * 1.5, 0.6)) * 2.5;
                    m.body.vel += (want.clamp_length_max(7.0) - m.body.vel) * 0.08;
                } else {
                    m.body.vel.y += GRAVITY * DT;
                }
                if m.cd <= 0.0 {
                    m.phase = 0;
                    m.cd = 1.5 / rage;
                }
            }
        }
        m.body.step(w, step);
        let (dmg, foot) = (harm, m.body.pos);
        let started = m.phase == 2 && !(shots.is_empty() && summon.is_none());
        for (k, v) in shots {
            let mut s = Shot::new(k, c, v, dmg * 0.6, false);
            s.life = 4.0;
            self.shots.push(s);
        }
        if let Some((kind, n)) = summon
            && self.mobs.len() < 14
        {
            for _ in 0..n {
                let k = self.spawn_mob(kind, c, true);
                self.mobs[k].body.vel = vec2(to.x.signum() * 6.0, -9.0);
            }
        }
        if started {
            self.fx_at(Sfx::Growl, c);
        }
        if quake {
            let (x, y) = (foot.x as i32, foot.y as i32);
            self.world.shake_loose(x, y - 6, 14);
            self.world.loosen(x, y - 6, 14);
            self.fx.push(Fx::Shake(1.0));
            self.fx_at(Sfx::Crumble, foot);
        }
        if slam {
            self.stomp(foot, 5.0, dmg * 0.8, "Flattened by a Warden.");
        }
    }

    fn mob_contact(&mut self, i: usize) {
        let m = &self.mobs[i];
        let d = m.def();
        let calm = match d.ai {
            Ai::Moth | Ai::Boar => m.anger <= 0.0,
            // Asleep, disguised or deep in the rock they harm nobody, and thieves only take.
            Ai::Giant | Ai::Lurk => m.phase == 0,
            Ai::Burrow => m.phase != 1,
            Ai::Shell => m.phase != 2 || m.cd < 1.6,
            Ai::Thief => true,
            _ => false,
        };
        if d.dmg <= 0.0 || m.hp <= 0.0 || m.stun > 0.0 || calm {
            return;
        }
        let (b, c) = (m.body.clone(), m.body.center());
        let label = &self.mob_label(m);
        let art = if label.starts_with("The ") || label == "Silence" { "" } else { "a " };
        let dmg = self.world.dmg_of(d, d.dmg, c) * self.gate_warden_of(m).map_or(1.0, |g| g.of(|t| t.dmg));
        let (hush, cause) = (d.ai == Ai::Hush, format!("Killed by {art}{label}."));
        for who in self.persons() {
            let back = self.as_person(who, |g| {
                if !b.overlaps(&g.player.body) {
                    return None;
                }
                let before = g.player.hp;
                g.hurt_player(dmg, c, &cause);
                (g.player.hp < before && hush).then(|| (c - g.player.body.center()).normalize_or_zero())
            });
            if let Some(dir) = back {
                self.mobs[i].body.vel = dir * 9.0;
            }
        }
        if !(self.tick + u64::from(self.mobs[i].id)).is_multiple_of(40) {
            return;
        }
        for k in 0..self.kin.len() {
            if self.kin[k].downed <= 0.0 && self.kin[k].body.overlaps(&b) {
                self.hurt_kin(k, dmg * 0.7, &format!("Killed by {label}."));
                if d.ai == Ai::Hush && self.kin[k].muted <= 0.0 && self.rng.chance(0.3) {
                    self.kin[k].muted = 120.0;
                    self.kin[k].think("...");
                    let (at, n) = (self.kin[k].body.center(), self.kin[k].name.clone());
                    self.say(at - vec2(0.0, 1.0), format!("{n} has lost their voice"), [170, 170, 200]);
                }
                break;
            }
        }
    }

    pub(super) fn shots_tick(&mut self) {
        let mut landed = vec![];
        for i in 0..self.shots.len() {
            let s = &mut self.shots[i];
            s.life -= DT;
            if s.kind == ShotKind::Chatter {
                if self.tick.is_multiple_of(50) {
                    let at = s.pos;
                    self.noise(at, 1.6, false);
                    self.fx.push(Fx::Ring { at, r: 5.0, color: [1.0, 0.8, 0.4], ping: false });
                    self.fx_at(Sfx::Chatter, at);
                }
                continue;
            }
            let g = match s.kind {
                ShotKind::Arrow { .. } => 14.0,
                ShotKind::Pot(_) => 30.0,
                ShotKind::Spit => 12.0,
                _ => 0.0,
            };
            s.vel.y += g * DT;
            let n = 3;
            let mut hit_wall = false;
            for _ in 0..n {
                let from = s.pos;
                s.fly(n as f32);
                let (x, y) = (s.pos.x.floor() as i32, s.pos.y.floor() as i32);
                if self.world.solid(x, y) && s.kind != ShotKind::Note {
                    s.pos = from;
                    hit_wall = true;
                    break;
                }
            }
            let (kind, pos, vel, dmg, friendly) = (s.kind, s.pos, s.vel, s.dmg, s.friendly);
            let mut hit = hit_wall;
            if friendly {
                for k in 0..self.mobs.len() {
                    let m = &self.mobs[k];
                    if m.hp > 0.0 && m.body.dist_to_box(pos) < 0.3 && m.def().dmg + m.def().hp > 0.0 {
                        if let ShotKind::Arrow { burn } = kind {
                            self.hurt_mob(k, dmg, pos - vel * 0.05, 5.0, true);
                            if burn {
                                self.mobs[k].burn = 4.0;
                            }
                        }
                        hit = true;
                        break;
                    }
                }
            } else {
                for who in self.persons() {
                    let struck = self.as_person(who, |g| {
                        let near = g.player.body.dist_to_box(pos) < 0.25;
                        if near {
                            g.hurt_player(dmg, pos - vel * 0.05, "Struck from a distance.");
                        }
                        near
                    });
                    if struck {
                        hit = true;
                        break;
                    }
                }
                if let Some(k) =
                    self.kin.iter().position(|k| k.downed <= 0.0 && k.body.dist_to_box(pos) < 0.2)
                {
                    self.hurt_kin(k, dmg * 0.6, "Struck from a distance.");
                    hit = true;
                }
            }
            if hit {
                self.shots[i].life = 0.0;
                landed.push((kind, pos));
            }
        }
        self.shots.retain(|s| s.life > 0.0);
        for (k, at) in landed {
            match k {
                ShotKind::Pot(p) => self.pot_lands(p, at),
                ShotKind::Arrow { .. } => {
                    self.fx.push(Fx::Burst { at, color: [200, 180, 150], n: 4, up: 1.0 });
                    if self.rng.chance(0.5) {
                        self.drop_item(at, super::db::item::ARROW, 1);
                    }
                }
                _ => self.fx.push(Fx::Burst { at, color: [230, 190, 150], n: 8, up: 2.0 }),
            }
        }
    }

    fn lit_by_people(&self, x: i32, y: i32) -> bool {
        (-9..=9).step_by(1).any(|dx: i32| {
            (-7..=7).any(|dy: i32| {
                matches!(
                    self.world.get(x + dx, y + dy),
                    tile::TORCH | tile::LANTERN | tile::HEARTH | tile::FORGE | tile::WAYSTONE
                )
            })
        })
    }

    fn try_spawn(&mut self) {
        // Each player in turn has creatures come about them.
        let people = self.players();
        if self.siege.is_some() || people.is_empty() {
            return;
        }
        let me = people[(self.tick / 45) as usize % people.len()];
        let biome = self.world.biome_at(me.x as i32, me.y as i32);
        let night = self.is_night();
        let plenty = if self.world.omen == Omen::Plenty { 1.4 } else { 1.0 };
        let base = match biome {
            BiomeId::Surface | BiomeId::Rootways => 5.0,
            BiomeId::Hush => 9.0,
            _ => 7.0,
        };
        // Kiln Moons crowd the hill and Wickwake empties it.
        let crowd = self.spawn_scale(biome == BiomeId::Surface);
        let feel = self.world.feel(me.y as i32);
        // The first days of a wanderer who found an empty colony are quiet ones up on the hill.
        let peace = if self.calm() && biome == BiomeId::Surface { 0.3 } else { 1.0 };
        let cap = (base * plenty * crowd * feel.spawn * peace * (1.0 + self.stir / 120.0)) as usize;
        if self.mobs.iter().filter(|m| !m.raider && m.body.pos.distance(me) < 62.0).count() >= cap {
            return;
        }
        for _ in 0..10 {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let r = self.rng.range(24.0, 38.0);
            let (x, y) = ((me.x + a.cos() * r) as i32, (me.y + a.sin() * r * 0.7) as i32);
            if self.world.solid(x, y) || self.world.solid(x, y - 1) || self.lit_by_people(x, y) {
                continue;
            }
            let mut b = self.world.biome_at(x, y);
            if y >= self.world.below() && self.rng.chance(0.3) {
                // Neighbours who have moved in.
                b = self.world.stratum(self.world.stratum_at(y)).guest;
            }
            let wet = self.world.liquid(x, y).0 > 50;
            let grounded = self.world.solid(x, y + 1);
            let (now, land) = ((!self.ext.year.still).then_some(&self.world.now), self.world.climate_at(x));
            let pool: Vec<(u16, u32)> = db()
                .creatures
                .iter()
                .enumerate()
                .filter(|(_, d)| d.biomes.contains(&b))
                .filter(|(_, d)| match d.when {
                    When::Any => true,
                    When::Day => !night,
                    When::Night => night,
                })
                .filter(|(_, d)| match d.ai {
                    Ai::Swim => wet,
                    Ai::Fly | Ai::Moth | Ai::Ghost | Ai::Hush | Ai::Guide | Ai::Trail => true,
                    Ai::Tether => (1..14).any(|d| self.world.solid(x, y - d)),
                    Ai::Burrow => grounded && self.world.solid(x, y + 2),
                    _ => grounded && !wet,
                })
                .map(|(i, d)| (i as u16, d.weight(now, land)))
                .collect();
            let total: u32 = pool.iter().map(|p| p.1).sum();
            if total == 0 {
                continue;
            }
            let mut roll = self.rng.int(0, total as i32);
            for (k, wt) in pool {
                roll -= wt as i32;
                if roll < 0 {
                    let mut at = vec2(x as f32 + 0.5, y as f32 + 1.0);
                    match db().creatures[k as usize].ai {
                        Ai::Tether => {
                            let up = (1..14).find(|d| self.world.solid(x, y - d)).unwrap_or(1);
                            at.y = (y - up + 1) as f32 + db().creatures[k as usize].h + 0.05;
                        }
                        Ai::Burrow => at.y += 2.0,
                        _ => {}
                    }
                    self.spawn_mob(k, at, false);
                    return;
                }
            }
        }
    }

    /// A creature that belongs at a depth, for Wardens that call for help.
    fn local_kind(&self, y: i32) -> u16 {
        let b = self.world.stratum_biome(self.world.stratum_at(y));
        let fits = |d: &CreatureDef| {
            d.biomes.contains(&b) && matches!(d.ai, Ai::Walk | Ai::Hop | Ai::Fly | Ai::Hush)
        };
        let i = db().creatures.iter().position(fits);
        i.map_or_else(|| creature("hushling"), |i| i as u16)
    }

    /// Spawns attackers just outside the light around a point.
    pub fn spawn_raid(&mut self, name: &str, n: i32, around: Vec2, r: f32) {
        for _ in 0..n {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let at = around + vec2(a.cos() * r, a.sin().abs() * -r * 0.5 + self.rng.range(-3.0, 6.0));
            let i = self.spawn_mob(creature(name), at, true);
            self.mobs[i].goal = Some(around);
            self.mobs[i].mind = 60.0;
            self.fx.push(Fx::Burst { at, color: [70, 64, 92], n: 12, up: 1.0 });
        }
    }

    pub(super) fn stir_tick(&mut self) {
        self.quiet_t += DT;
        let calm = 1.0 - self.boons.of(Boon::Calm);
        let rate = if self.quiet_t > 3.0 { 2.2 } else { 0.45 };
        let before = self.stir;
        self.stir = (self.stir - rate * DT / calm).max(0.0);
        if self.siege.is_some() || self.player.dead > 0.0 {
            return;
        }
        let me = self.player.body.center();
        let layer = self.world.layer_index(me.y as i32);
        if before >= 55.0 && !self.director.stirred {
            self.director.stirred = true;
            self.fx_at(Sfx::Whisper, me);
            self.say(me - vec2(0.0, 2.2), "Something heard that.", [190, 180, 230]);
            let n = 1 + layer as i32 + self.rng.int(0, 2);
            self.spawn_raid("hushling", n, me, 22.0);
        }
        if self.stir < 25.0 {
            self.director.stirred = false;
        }
        if before >= 99.0 {
            self.stir = 35.0;
            self.fx_at(Sfx::Roar, me);
            self.fx.push(Fx::Shake(0.7));
            if layer == 0 {
                self.toast(
                    "The deep stirs",
                    "You have been loud. Something heavy is coming.",
                    [190, 170, 240],
                );
                self.spawn_raid("muffler", 1, me, 24.0);
            } else if !self.mobs.iter().any(|m| m.def().ai == Ai::Listener) {
                self.toast(
                    "The Listener is here",
                    "It is blind. Stop. Be still. Or be very loud somewhere else.",
                    [230, 120, 130],
                );
                self.spawn_raid("listener", 1, me, 26.0);
            }
        }
    }

    pub fn tile_is_threat(&self, x: i32, y: i32) -> bool {
        let (a, lava) = self.world.liquid(x, y);
        a > 0 && lava || tile_def(self.world.get(x, y)).name == "thorns"
    }
}
