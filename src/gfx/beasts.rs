//! Small reactions of creatures: a start when they first notice someone, a quick turn, a sniff at
//! a passer-by, and sleep for the peaceful ones at night. Drawn only. What they do is mobs.rs.
use super::arrive::{arc, smooth};
use super::fx::Effects;
use crate::sim::body::DT;
use crate::sim::db::Ai;
use crate::sim::game::Game;
use crate::sim::rng::hash2;
use glam::Vec2;

/// How close someone must be to be noticed, in tiles, and how long until it is news again.
const NOTICE: f32 = 6.5;
const FORGET: f32 = 9.0;

/// What is remembered of one creature between ticks.
pub struct Beast {
    id: u32,
    seen: bool,
    pos: Vec2,
    facing: i8,
    /// Seconds since it turned round, since it noticed someone, since anyone was near, and
    /// standing still.
    turned: f32,
    startled: f32,
    alone: f32,
    still: f32,
    /// Peaceful, and someone is close.
    curious: bool,
    sleeper: bool,
}

/// How a creature is drawn beside its plain self: pixels up, and its width and height.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub lift: f32,
    pub w: f32,
    pub h: f32,
    /// 0..1 while it stares at someone it only now saw.
    pub alarm: f32,
    pub asleep: bool,
}

/// How somebody huge breathes in its sleep: how full it is, 0 to 1, and how much of the breath is out already. In, a moment
/// full, slowly out, and a rest.
pub(super) fn breath(t: f32) -> (f32, f32) {
    let t = (t / 6.0).fract();
    let out = (t - 0.42) / 0.40;
    (smooth(t / 0.34) * (1.0 - smooth(out)), out)
}

impl Effects {
    pub(super) fn watch_beasts(&mut self, g: &Game) {
        let v = &mut self.life.beasts;
        for b in v.iter_mut() {
            b.seen = false;
        }
        let mut people = g.players();
        people.extend(g.kin.iter().map(|k| k.body.center()));
        let night = g.daylight() < 0.25;
        for m in g.mobs.iter().filter(|m| !m.hidden()) {
            let at = m.body.center();
            let i = v.iter().position(|b| b.id == m.id).unwrap_or_else(|| {
                v.push(Beast {
                    id: m.id,
                    seen: true,
                    pos: m.body.pos,
                    facing: m.facing,
                    turned: 9.0,
                    startled: 9.0,
                    alone: 0.0,
                    still: 0.0,
                    curious: false,
                    sleeper: false,
                });
                v.len() - 1
            });
            let b = &mut v[i];
            b.seen = true;
            b.turned = if b.facing == m.facing { b.turned + DT } else { 0.0 };
            b.facing = m.facing;
            b.still = if b.pos.distance(m.body.pos) < 0.02 { b.still + DT } else { 0.0 };
            b.pos = m.body.pos;
            b.startled += DT;
            let near = people.iter().any(|p| p.distance(at) < NOTICE);
            let d = m.def();
            // One that sleeps, or stands there as a stump, gives nothing away.
            let hides = matches!(d.ai, Ai::Giant | Ai::Lurk) && m.phase == 0;
            if near || hides {
                if b.alone > FORGET && !d.boss && !hides {
                    b.startled = 0.0;
                }
                b.alone = 0.0;
            } else {
                b.alone += DT;
            }
            let mild = d.dmg <= 0.0 || matches!(d.ai, Ai::Graze | Ai::Boar);
            b.curious = mild && near && b.still > 0.6;
            b.sleeper = mild && night && !near && b.still > 3.0;
        }
        v.retain(|b| b.seen);
    }

    pub(super) fn beast(&self, id: u32) -> Shape {
        let mut s = Shape { lift: 0.0, w: 1.0, h: 1.0, alarm: 0.0, asleep: false };
        let Some(b) = self.life.beasts.iter().find(|b| b.id == id) else { return s };
        // Narrow for a moment on the way round.
        s.w *= 1.0 - 0.34 * arc(b.turned, 0.14);
        // Down first, then up, then a landing.
        let t = b.startled;
        s.h *= 1.0 - 0.14 * arc(t, 0.09) + 0.12 * arc(t - 0.07, 0.2) - 0.13 * arc(t - 0.3, 0.12);
        s.lift = 4.0 * arc(t - 0.07, 0.24);
        s.alarm = if t < 0.9 { 1.0 - smooth((t - 0.7) / 0.2) } else { 0.0 };
        let own = (hash2(id as i32, 61) % 100) as f32 / 100.0;
        if b.sleeper {
            let k = smooth((b.still - 3.0) / 0.8);
            let breath = ((self.time * (1.4 + own * 0.5) + own * 6.0).sin()) * 0.03;
            s.h *= 1.0 - k * (0.2 - breath);
            s.w *= 1.0 + k * 0.06;
            s.asleep = k > 0.9;
        } else if b.curious && t > 1.0 {
            // Sniffing: quick little nods, then a pause.
            let c = (self.time * 0.5 + own * 3.0).fract();
            if c < 0.4 {
                s.h *= 1.0 + 0.06 * (c * 47.0).sin();
            }
        }
        s
    }
}

impl super::scene::Frame {
    /// What a breath stirs up before the nose of a big sleeper. `out`: how much of the breath is out.
    pub(super) fn puffs(&mut self, at: &super::atlas::Atlas, nose: Vec2, facing: i8, out: f32) {
        for k in 0..5 {
            let u = (out - k as f32 * 0.12) / 0.62;
            if !(0.0..1.0).contains(&u) {
                continue;
            }
            let size = (2.0 + u * 4.0).round();
            let x = nose.x + f32::from(facing) * (u * (2.0 - u) * 15.0);
            let y = nose.y + (k % 3) as f32 - u * u * 5.0;
            let look = super::renderer::Look {
                color: [206, 200, 214, ((1.0 - u) * 120.0) as u8],
                ..Default::default()
            };
            self.world.rect(at.white, (x - size * 0.5).round(), (y - size * 0.5).round(), size, size, look);
        }
    }
    /// A mark over a creature that only now saw someone, or the breath of one asleep.
    pub(super) fn beast_marks(&mut self, at: &super::atlas::Atlas, top: Vec2, b: Shape, time: f32, id: u32) {
        let mut dot = |x: f32, y: f32, w: f32, h: f32, c: [u8; 3]| {
            let look = super::renderer::Look { glow: 0.5, ..super::renderer::Look::tint(c) };
            self.world.rect(at.white, (top.x + x).round(), (top.y + y).round(), w, h, look);
        };
        if b.alarm > 0.3 {
            // A dark rim, or it is lost on a bright sky.
            for (x, y, w, h) in [(-2.0, -11.0, 5.0, 7.0), (-2.0, -5.0, 5.0, 4.0)] {
                dot(x, y, w, h, [52, 30, 30]);
            }
            for (y, h, c) in
                [(-10.0, 5.0, [255, 226, 130]), (-10.0, 2.0, [255, 246, 200]), (-4.0, 2.0, [255, 226, 130])]
            {
                dot(-1.0, y, 3.0, h, c);
            }
        }
        if b.asleep {
            let z = (time * 0.5 + id as f32 * 0.37).fract();
            if z < 0.8 {
                let (x, y) = (3.0 + z * 5.0, -3.0 - z * 9.0);
                for (dx, dy, w) in [(0.0, 0.0, 3.0), (1.0, 1.0, 1.0), (0.0, 2.0, 3.0)] {
                    dot(x + dx, y + dy, w, 1.0, [200, 210, 255]);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::creature;
    use glam::vec2;

    #[test]
    fn a_big_sleeper_breathes_slowly_and_all_the_way() {
        let full: Vec<f32> = (0..600).map(|i| breath(i as f32 * 0.02).0).collect();
        // Two breaths in twelve seconds, from empty to full and back, and never a jump.
        let tops = full.windows(2).filter(|p| p[0] < 0.5 && p[1] >= 0.5).count();
        assert_eq!((tops, full.iter().any(|f| *f < 0.01), full.iter().any(|f| *f > 0.99)), (2, true, true));
        assert!(full.windows(2).all(|p| (p[0] - p[1]).abs() < 0.03));
    }

    #[test]
    fn a_stump_stays_a_stump_whoever_comes_by() {
        let mut g = Game::new(3);
        let mut fx = Effects::default();
        let here = g.player.body.pos;
        // The second has shown itself already.
        let all = [("woolback", 0), ("stumpling", 1), ("stumpling", 0), ("reedback", 0), ("old_sleeper", 0)];
        let ids = all.map(|(name, phase)| {
            let i = g.spawn_mob(creature(name), here + vec2(30.0, 0.0), false);
            g.mobs[i].phase = phase;
            g.mobs[i].id
        });
        (0..(FORGET / DT) as i32 + 9).for_each(|_| fx.watch_beasts(&g));
        for m in &mut g.mobs {
            m.body.pos = here + vec2(3.0, 0.0);
        }
        fx.watch_beasts(&g);
        let starts = ids.map(|id| fx.beast(id).alarm > 0.0);
        assert_eq!(starts, [true, true, false, false, false], "only who is awake looks up");
    }
}
