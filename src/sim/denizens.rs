//! Creatures of the endless mountain whose ways are their own: what sets each apart is how it
//! has to be met, not its numbers. Called from `mob_think` for these kinds.
use super::body::{DT, GRAVITY, Move};
use super::db::{Ai, ItemKind, item_def, tile_def};
use super::game::{Fx, Game, Sfx, tile_center};
use super::inv::Stack;
use glam::{Vec2, vec2};

/// How far behind you a Latecomer walks, in samples of your trail and seconds between samples.
const LATE: usize = 26;
const SAMPLE: u64 = 6;
/// How long a thread holds before it wears through.
const REEL: f32 = 2.2;

impl Game {
    /// Remembers where everyone playing has just been, for what follows in their steps.
    pub(super) fn trail_tick(&mut self) {
        if !self.tick.is_multiple_of(SAMPLE) {
            return;
        }
        let people = self.players();
        let trails = &mut self.ext.trails;
        trails.resize(people.len(), std::collections::VecDeque::new());
        for (t, p) in trails.iter_mut().zip(people) {
            // A journey breaks the trail.
            if t.back().is_some_and(|b: &Vec2| b.distance(p) > 12.0) {
                t.clear();
            }
            t.push_back(p);
            if t.len() > LATE {
                t.pop_front();
            }
        }
    }

    /// One tick of a creature with ways of its own. `prey` is who it can see.
    pub(super) fn denizen_think(&mut self, i: usize, prey: Option<Vec2>) {
        let (kind, c) = (self.mobs[i].def().ai, self.mobs[i].body.center());
        match kind {
            Ai::Tether => self.tether(i, prey, c),
            Ai::Shell => self.shell(i, c),
            Ai::Lurk => self.lurk(i, prey, c),
            Ai::Thief => self.thief(i, c),
            Ai::Trail => self.trail(i, c),
            Ai::Burrow => self.burrow(i, c),
            Ai::Guide => self.guide(i, c),
            _ => self.sleeper(i, c),
        }
    }

    /// Hangs still. Its thread catches whoever comes under it and reels them up. A blow parts it.
    fn tether(&mut self, i: usize, prey: Option<Vec2>, c: Vec2) {
        let caught = prey.filter(|p| p.distance(c) < 10.0 && p.y > c.y - 1.0);
        let m = &mut self.mobs[i];
        let hangs = self.world.solid(c.x as i32, (m.body.pos.y - m.body.h - 0.3).floor() as i32);
        if hangs {
            m.body.vel = Vec2::ZERO;
        } else {
            // Knocked down: it scuttles on the floor until it can climb again.
            let to = m.goal.map_or(0.0, |g| (g.x - c.x).signum());
            m.body.vel.x += (to * m.def().speed - m.body.vel.x) * 0.1;
            m.body.vel.y += GRAVITY * DT;
            if m.body.ground && m.cd <= 0.0 {
                m.body.vel.y = -19.0;
                m.cd = 1.5;
            }
        }
        m.body.step(&self.world, Move { step_up: true, ..Default::default() });
        if m.phase == 1 {
            if m.hurt > 0.0 || m.cd <= 0.0 || caught.is_none() {
                m.phase = 0;
                m.cd = 2.4;
                self.fx_at(Sfx::Whisper, c);
                return;
            }
            let Some(p) = caught else { return };
            m.facing = if p.x < c.x { -1 } else { 1 };
            for who in self.persons() {
                self.as_person(who, |g| {
                    let b = &mut g.player.body;
                    let to = c - b.center();
                    if b.center().distance(p) < 0.5 && to.length() > 1.0 {
                        let pull = to.normalize_or_zero() * 60.0 * DT;
                        b.vel = (b.vel + pull + vec2(0.0, -GRAVITY * DT * 0.9)).clamp_length_max(9.0);
                    }
                });
            }
        } else if caught.is_some() && m.cd <= 0.0 && m.stun <= 0.0 {
            m.phase = 1;
            m.cd = REEL;
            self.fx_at(Sfx::Cast, c);
        }
    }

    /// Shut, it creeps and nothing hurts it. It has to open to strike, and is slow to close.
    fn shell(&mut self, i: usize, c: Vec2) {
        let m = &mut self.mobs[i];
        let d = m.def();
        let to = m.goal.map(|g| g - c);
        let mut want = 0.0;
        match m.phase {
            0 => {
                if let Some(t) = to {
                    want = t.x.signum() * d.speed;
                    if t.length() < 3.4 && m.cd <= 0.0 {
                        m.phase = 1;
                        m.cd = 0.55;
                        self.fx.push(Fx::Sound(Sfx::Growl, c));
                    }
                } else if (m.t * 0.25 + m.id as f32).sin() > 0.3 {
                    want = f32::from(m.facing) * d.speed * 0.4;
                }
            }
            1 if m.cd <= 0.0 => {
                // The lunge, then a long moment wide open.
                let x = to.map_or(f32::from(m.facing), |t| t.x.signum());
                m.body.vel = vec2(x * 11.0, -6.0);
                m.phase = 2;
                m.cd = 2.2;
            }
            2 if m.cd <= 0.0 => {
                m.phase = 0;
                m.cd = 1.6;
            }
            _ => {}
        }
        if m.phase == 0 {
            m.body.vel.x += (want - m.body.vel.x) * 0.12;
        } else if m.body.ground {
            m.body.vel.x *= 0.86;
        }
        if m.phase == 0 && m.body.wall != 0 && m.body.ground {
            m.body.vel.y = -12.0;
            m.facing = -m.facing;
        }
        m.body.vel.y += GRAVITY * DT;
        m.body.step(&self.world, Move { step_up: true, ..Default::default() });
        if m.body.vel.x.abs() > 0.4 {
            m.facing = m.body.vel.x.signum() as i8;
        }
    }

    /// A stump, to look at. Then it is not.
    fn lurk(&mut self, i: usize, prey: Option<Vec2>, c: Vec2) {
        let near = prey.is_some_and(|p| p.distance(c) < 3.6);
        let r = self.rng.f();
        let m = &mut self.mobs[i];
        if m.phase == 0 {
            m.body.vel.x *= 0.5;
            if near || m.anger > 0.0 {
                m.phase = 1;
                m.cd = 0.25;
                m.body.vel.y = -8.0;
                self.fx.push(Fx::Burst { at: c, color: [150, 120, 96], n: 14, up: 4.0 });
                self.fx_at(Sfx::Growl, c);
            }
        } else if m.body.ground {
            m.body.vel.x *= 0.8;
            match m.goal {
                Some(g) if m.cd <= 0.0 && m.stun <= 0.0 => {
                    let x = (g.x - c.x).signum();
                    m.body.vel = vec2(x * m.def().speed * 1.9, if r < 0.3 { -15.0 } else { -10.5 });
                    m.cd = 0.5;
                    m.facing = x as i8;
                }
                None if m.cd < -4.0 => m.phase = 0,
                _ => {}
            }
        }
        let m = &mut self.mobs[i];
        m.body.vel.y += GRAVITY * DT;
        m.body.step(&self.world, Move::default());
    }

    /// Comes for your pack, not for you. Then it runs, and what it took runs with it.
    fn thief(&mut self, i: usize, c: Vec2) {
        let id = self.mobs[i].id;
        let r = self.rng.f();
        let m = &mut self.mobs[i];
        let speed = if m.stun > 0.0 { 0.0 } else { m.def().speed };
        let to = m.goal.map_or(0.0, |g| (g.x - c.x).signum());
        let want = match (m.phase, m.goal) {
            (1, _) => f32::from(m.facing) * speed * 1.25,
            (_, Some(_)) => to * speed,
            _ if (m.t * 0.3 + m.id as f32).sin() > 0.0 => f32::from(m.facing) * speed * 0.3,
            _ => 0.0,
        };
        m.body.vel.x += (want - m.body.vel.x) * 0.14;
        if m.body.ground && (m.body.wall != 0 || m.phase == 1 && r < 0.01) {
            m.body.vel.y = -14.5;
        } else if m.body.wall != 0 && m.body.vel.y > 0.0 {
            m.facing = -m.facing;
        }
        m.body.vel.y += GRAVITY * DT;
        m.body.step(&self.world, Move { step_up: true, drop_through: m.phase == 1, ..Default::default() });
        if m.phase == 0 && m.body.vel.x.abs() > 0.4 {
            m.facing = m.body.vel.x.signum() as i8;
        }
        if m.phase == 1 {
            // Out of sight long enough, it has got away.
            if m.cd <= 0.0 {
                m.hp = 0.0;
                self.ext.loot.retain(|l| l.0 != id);
            }
            return;
        }
        let b = m.body.clone();
        if m.stun > 0.0 {
            return;
        }
        for who in self.persons() {
            let took = self.as_person(who, |g| {
                if !b.overlaps(&g.player.body) || g.player.invuln > 0.0 {
                    return None;
                }
                let loose =
                    |s: &Stack| matches!(item_def(s.id).kind, ItemKind::Material | ItemKind::Food { .. });
                let slots: Vec<usize> = (0..g.player.bag.0.len())
                    .filter(|k| g.player.bag.0[*k].as_ref().is_some_and(loose))
                    .collect();
                let slot = *slots.get(g.rng.int(0, slots.len().max(1) as i32) as usize)?;
                let s = g.player.bag.0[slot]?;
                let n = s.n.min(12);
                g.player.bag.take_slot(slot, n);
                g.player.invuln = 0.8;
                let at = g.player.body.center();
                let what = item_def(s.id).label.clone();
                g.say(at - vec2(0.0, 1.6), format!("It took {n} {what}!"), [255, 190, 130]);
                g.fx_at(Sfx::Pickup, at);
                Some((s.id, n, at))
            });
            if let Some((it, n, at)) = took {
                self.ext.loot.push((id, it, n));
                let m = &mut self.mobs[i];
                m.phase = 1;
                m.cd = 14.0;
                m.facing = if at.x > c.x { -1 } else { 1 };
                m.body.vel = vec2(f32::from(m.facing) * 9.0, -9.0);
                return;
            }
        }
    }

    /// Walks exactly where you walked, a little later. Keep moving and it never arrives.
    fn trail(&mut self, i: usize, c: Vec2) {
        let trails = self.ext.trails.iter().filter(|t| t.len() == LATE);
        let near = trails
            .filter_map(|t| t.iter().find(|p| p.distance(c) < 1.2).or(t.front()).map(|p| (t, *p)))
            .min_by(|a, b| a.1.distance(c).total_cmp(&b.1.distance(c)))
            .filter(|(_, p)| p.distance(c) < 22.0);
        // From wherever it picked up the trail, always on to its old end.
        let to = near.map(|(t, _)| t[0]);
        let m = &mut self.mobs[i];
        let slow = if m.stun > 0.0 { 0.2 } else { 1.0 };
        let want = to.map_or(vec2((m.t * 0.6).sin(), (m.t * 0.9).cos()) * 0.6, |p| {
            ((p - c) * 7.0).clamp_length_max(m.def().speed)
        });
        m.phase = u8::from(to.is_some());
        m.body.vel += (want * slow - m.body.vel) * 0.25;
        m.body.step(&self.world, Move { no_clip: true, ..Default::default() });
        if m.body.vel.x.abs() > 0.3 {
            m.facing = m.body.vel.x.signum() as i8;
        }
    }

    /// Under the rock it only shows as dust. It comes up beneath you, and lies winded after.
    fn burrow(&mut self, i: usize, c: Vec2) {
        let at = (c.x.floor() as i32, c.y.floor() as i32);
        // Rock and earth let it through. What people have built does not.
        let earth = |w: &super::world::World, x: i32, y: i32| {
            let d = tile_def(w.get(x, y));
            d.solid && d.hard > 0.0 && !super::manners::made(w.get(x, y))
        };
        let inside = earth(&self.world, at.0, at.1);
        let tick = self.tick;
        let m = &mut self.mobs[i];
        let speed = m.def().speed * if m.stun > 0.0 { 0.0 } else { 1.0 };
        let mut step = Move::default();
        match m.phase {
            // 0 below ground, 1 in the air, 2 winded
            0 if inside => {
                step.no_clip = true;
                let to = m.goal.map(|g| g + vec2(0.0, 3.5) - c);
                let want = match to {
                    Some(t) => t.normalize_or_zero() * speed,
                    None => vec2((m.t * 0.4 + m.id as f32).cos(), (m.t * 0.7).sin() * 0.5) * speed * 0.4,
                };
                let ahead = c + want.normalize_or_zero() * 1.4;
                let blocked = !earth(&self.world, ahead.x.floor() as i32, ahead.y.floor() as i32);
                m.body.vel += (want - m.body.vel) * 0.1;
                if blocked && m.goal.is_none() {
                    m.body.vel = -m.body.vel;
                }
                let under = m.goal.is_some_and(|g| (g.x - c.x).abs() < 1.6 && g.y < c.y && c.y - g.y < 5.5);
                if under && m.cd <= 0.0 {
                    m.body.vel = vec2(0.0, -21.0);
                    m.phase = 1;
                    m.cd = 0.9;
                    self.fx.push(Fx::Shake(0.3));
                    self.fx.push(Fx::Sound(Sfx::Crumble, c));
                } else if tick.is_multiple_of(9) {
                    let color = tile_def(self.world.get(at.0, at.1)).color;
                    self.fx.push(Fx::Burst { at: tile_center(at.0, at.1), color, n: 2, up: 1.0 });
                }
            }
            1 => {
                step.no_clip = inside && m.body.vel.y < 0.0;
                m.body.vel.y += GRAVITY * DT;
                if m.body.ground && m.cd <= 0.0 {
                    m.phase = 2;
                    m.cd = 1.8;
                }
            }
            _ => {
                m.body.vel.x *= 0.8;
                m.body.vel.y += GRAVITY * DT;
                if m.cd <= 0.0 && m.body.ground {
                    // Down again through the floor, if that is earth.
                    let (x, y) = (at.0, (m.body.pos.y + 0.4).floor() as i32);
                    if earth(&self.world, x, y) && earth(&self.world, x, y + 1) {
                        m.body.pos.y += m.body.h + 0.3;
                        m.phase = 0;
                        m.cd = 2.0;
                    } else {
                        m.body.vel = vec2(m.goal.map_or(0.0, |g| (g.x - c.x).signum()) * 6.0, -9.0);
                        m.cd = 0.8;
                    }
                }
            }
        }
        m.body.step(&self.world, step);
        if m.body.vel.x.abs() > 0.3 {
            m.facing = m.body.vel.x.signum() as i8;
        }
    }

    /// Waits for you, then flies on towards something nobody has found.
    fn guide(&mut self, i: usize, c: Vec2) {
        if self.mobs[i].cd <= 0.0 {
            self.mobs[i].cd = 2.0;
            let (x, y) = (c.x as i32, c.y as i32);
            let places = self.world.places.iter().filter(|p| !p.found);
            let next = places.min_by_key(|p| p.off(x, y)).filter(|p| p.off(x, y) < 160 * 160);
            let m = &mut self.mobs[i];
            m.goal = next.map(|p| vec2(p.x as f32, p.y as f32));
            m.mind = 4.0;
        }
        let near = self.nearest_person(c, 40.0).map_or(99.0, |p| p.0.distance(c));
        let m = &mut self.mobs[i];
        let bob = vec2((m.t * 2.4).sin(), (m.t * 3.7).cos());
        let want = match m.goal {
            Some(g) if near < 9.0 && g.distance(c) > 3.0 => (g - c).normalize_or_zero() * m.def().speed + bob,
            _ => bob * 1.3,
        };
        m.phase = u8::from(m.goal.is_some());
        m.body.vel += (want - m.body.vel) * 0.06;
        m.body.step(&self.world, Move { no_clip: true, ..Default::default() });
    }

    /// Asleep on its hoard until a noise reaches it. Awake it is slow, and shakes the ground.
    fn sleeper(&mut self, i: usize, c: Vec2) {
        let max = self.mob_max(&self.mobs[i]);
        let harm = self.world.dmg_of(self.mobs[i].def(), self.mobs[i].def().dmg, c);
        let m = &mut self.mobs[i];
        let d = m.def();
        let mut slam = false;
        if m.phase == 0 {
            m.body.vel.x *= 0.7;
            m.hp = (m.hp + max * 0.02 * DT).min(max);
            if m.goal.is_some() || m.anger > 0.0 {
                m.phase = 1;
                m.cd = 1.2;
                m.anger = 14.0;
                self.toast("It is awake", "You were too loud.", [255, 170, 120]);
                self.fx.push(Fx::Shake(1.0));
                self.fx_at(Sfx::Roar, c);
            }
        } else {
            let to = m.goal.map_or(Vec2::ZERO, |g| g - c);
            if to.x.abs() > 0.8 {
                m.facing = to.x.signum() as i8;
            }
            if m.goal.is_some() {
                m.anger = m.anger.max(8.0);
            } else if m.anger <= 0.0 {
                // Quiet again. It sinks back into sleep.
                m.phase = 0;
            }
            if m.body.ground {
                let go = if m.stun > 0.0 || m.goal.is_none() { 0.0 } else { f32::from(m.facing) * d.speed };
                m.body.vel.x += (go - m.body.vel.x) * 0.08;
                if m.cd <= 0.0 && m.goal.is_some() {
                    m.body.vel = vec2(to.x.clamp(-8.0, 8.0) * 0.9, -17.0);
                    m.cd = 2.6;
                }
            }
        }
        let m = &mut self.mobs[i];
        m.body.vel.y += GRAVITY * DT;
        m.body.step(&self.world, Move { step_up: true, drop_through: m.phase == 1, no_clip: false });
        slam |= m.phase == 1 && m.body.landed > 12.0;
        let foot = m.body.pos;
        if slam {
            self.stomp(foot, 6.0, harm * 0.7, "Flattened by something that was asleep.");
        }
    }

    /// Everyone standing near takes a blow through the ground, and ceilings come loose.
    pub(super) fn stomp(&mut self, foot: Vec2, r: f32, dmg: f32, cause: &str) {
        self.fx.push(Fx::Shake(0.8));
        self.fx.push(Fx::Ring { at: foot, r: r + 2.0, color: [1.0, 0.5, 0.35], ping: false });
        self.fx.push(Fx::Burst { at: foot, color: [170, 150, 140], n: 30, up: 5.0 });
        self.fx_at(Sfx::Boom, foot);
        self.noise(foot, 1.2, false);
        for who in self.persons() {
            self.as_person(who, |g| {
                if g.player.body.pos.distance(foot) < r && g.player.body.ground {
                    g.hurt_player(dmg, foot, cause);
                }
            });
        }
    }
}
