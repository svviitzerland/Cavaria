//! Breaking a seal. Each layer of stillstone has its shrine; a key made from that layer's
//! riches is set in it, and the shrine must be held while the Hush and the layer's Warden come
//! for it. At the last stroke the seal breaks across the world. Under the last of the five lies
//! the Below, with a gate at the foot of every fourth stratum: those take what the strata above
//! are made of, set straight into the shrine, and each has a Warden of its own (strata.rs).
use super::body::DT;
use super::db::{Ai, creature, db, tile};
use super::db::{ItemId, item};
use super::game::{Fx, Game, Sfx, tile_center};
use super::mobs::Mob;
use super::strata::SEALS;
use super::tales::{Tale, Tone};
use super::world::{H, PlaceKind, R};
use glam::vec2;
use serde::{Deserialize, Serialize};

/// Seconds of undisturbed holding between strokes of the shrine.
pub const STROKE: f32 = 9.0;
/// How near, in tiles, the Hush has to come to smother a shrine.
const SMOTHER_R: f32 = 2.6;
/// How far from the shrine, across and up or down, a player still counts as holding it.
const HOLD: (i32, i32) = (10, 4);
/// Whoever goes further from it than this has left it.
const LEAVE_R: f32 = 42.0;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Siege {
    pub shrine: (i32, i32),
    pub index: usize,
    pub progress: f32,
    pub strokes: u32,
    pub need: u32,
    pub wave_t: f32,
    pub warden: Option<u32>,
    /// Attackers are touching the shrine right now.
    pub muffled: bool,
    pub t: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shatter {
    pub x: i32,
    pub y: i32,
    pub r: f32,
}

const WARDENS: [&str; 5] = ["mother_root", "chimeking", "drowned_lord", "cinderstag", "silence"];
/// The key each seal takes, top to bottom.
pub const KEYS: [ItemId; 5] =
    [item::KEY_ROOT, item::KEY_VEIN, item::KEY_DEEP, item::KEY_EMBER, item::KEY_HEART];

impl Game {
    pub fn seal_index(&self, x: i32, y: i32) -> usize {
        let p = self
            .world
            .places
            .iter()
            .filter(|p| matches!(p.kind, PlaceKind::Seal | PlaceKind::LastSeal))
            .min_by_key(|p| p.off(x, y));
        p.map_or(0, |p| self.world.seal_under(p.y))
    }
    /// Index and position of the closest seal shrine the player stands beside.
    pub fn seal_here(&self) -> Option<(usize, (i32, i32))> {
        let (px, py) = self.player.body.tile();
        self.world
            .places
            .iter()
            .filter(|p| matches!(p.kind, PlaceKind::Seal | PlaceKind::LastSeal))
            .find(|p| (p.x - px).abs() < 8 && (p.y - py).abs() < 7)
            .map(|p| (self.world.seal_under(p.y), (p.x, p.y)))
    }
    /// Does the colony hold the key for this seal, in a pack or in the Stores?
    pub fn has_key(&self, index: usize) -> bool {
        self.seal_price(index).iter().all(|(i, n)| self.player.bag.count(*i) + self.stores.get(*i) >= *n)
    }
    /// What a seal or gate takes: its key, or what the strata above are made of.
    pub fn seal_price(&self, index: usize) -> Vec<(ItemId, u32)> {
        KEYS.get(index).map_or_else(|| self.world.gate_price(index), |k| vec![(*k, 1)])
    }
    /// Why the stone of a seal does not give.
    pub fn sealed(&self, x: i32, y: i32) -> String {
        match KEYS.get(self.seal_index(x, y)) {
            Some(k) => format!("Sealed. The Seal Shrine wants a {}", super::db::item_def(*k).label),
            None => "Sealed. Look for the shrine".into(),
        }
    }
    pub fn is_open(&self, index: usize) -> bool {
        self.opened.get(index) == Some(&true)
    }

    /// Sets the key in the shrine beside the player, and the holding begins.
    pub fn begin_siege(&mut self) {
        let Some((index, shrine)) = self.seal_here() else { return };
        if self.siege.is_some() || self.is_open(index) || !self.has_key(index) {
            self.fx_at(Sfx::Deny, self.player.body.center());
            return;
        }
        for (id, n) in self.seal_price(index) {
            let left = n - self.player.bag.take(id, n);
            self.stores.take(id, left);
        }
        self.bring_followers();
        self.mobs.clear();
        self.siege = Some(Siege {
            shrine,
            index,
            progress: 0.0,
            strokes: 0,
            need: 5 + hard_index(index) as u32,
            wave_t: 3.0,
            warden: None,
            muffled: false,
            t: 0.0,
        });
        let at = tile_center(shrine.0, shrine.1);
        self.fx.push(Fx::Ring { at, r: 30.0, color: [1.0, 0.85, 0.5], ping: true });
        self.fx_at(Sfx::Gong, at);
        let (t, b): (String, String) = if index < SEALS {
            ("The key turns".into(), "Keep the Hush off the shrine until the seal breaks.".into())
        } else {
            let w = self.world.gate_warden(index);
            (w.label.clone(), format!("{} Keep the Hush off the shrine until the gate opens.", w.line()))
        };
        self.toast(t, b, [255, 214, 140]);
    }

    /// Somebody has to hold the shrine while a key turns. Those who walk with the player at `me`
    /// are needed there when the Hush sits on it or is about to, and when the player has gone off
    /// after something.
    pub(super) fn post(&self, me: (i32, i32)) -> Option<(i32, i32)> {
        let shrine = self.siege.as_ref()?.shrine;
        let at = tile_center(shrine.0, shrine.1);
        // Another player may be anywhere in the world while this one holds a shrine.
        if tile_center(me.0, me.1).distance(at) > LEAVE_R {
            return None;
        }
        let off = (me.0 - shrine.0).abs() > HOLD.0 || (me.1 - shrine.1).abs() > HOLD.1;
        let near = |m: &Mob| m.def().ai == Ai::Hush && m.body.center().distance(at) < SMOTHER_R + 1.5;
        (off || self.mobs.iter().any(near)).then_some(shrine)
    }

    pub fn fail_siege(&mut self, why: &str) {
        if self.siege.take().is_some() {
            self.mobs.retain(|m| !m.raider);
            self.toast("The seal holds", why, [200, 140, 150]);
        }
    }

    pub(super) fn siege_tick(&mut self) {
        self.shatter_tick();
        let Some(mut s) = self.siege.take() else { return };
        let at = tile_center(s.shrine.0, s.shrine.1);
        s.t += DT;
        // Checked here, not at the moment of death, because creatures are mid-turn then.
        if self.player.dead > 0.0 {
            self.siege = Some(s);
            self.fail_siege("You fell, and the key slipped out. Make another and try again.");
            return;
        }
        if self.player.body.center().distance(at) > LEAVE_R {
            self.siege = Some(s);
            self.fail_siege("You went too far from the shrine, and the key slipped out.");
            return;
        }
        let touching = self
            .mobs
            .iter()
            .filter(|m| m.def().ai == Ai::Hush && m.body.center().distance(at) < SMOTHER_R)
            .count();
        s.muffled = touching > 0;
        // Friends at your side turn the key faster.
        let hands = 1.0 + self.kin.iter().filter(|k| k.follow && k.downed <= 0.0).count() as f32 * 0.08;
        s.progress += if s.muffled { -0.5 } else { hands } * DT;
        s.progress = s.progress.max(s.strokes as f32 * STROKE);

        s.wave_t -= DT;
        let crowd = self.mobs.iter().filter(|m| m.raider).count();
        if s.wave_t <= 0.0 && crowd < 6 + hard_index(s.index) * 2 {
            let hard = hard_index(s.index);
            s.wave_t = 7.5 - hard as f32 * 0.6;
            let n = 2 + hard as i32 / 2 + (s.strokes as i32) / 3;
            let (name, n) = match hard {
                4 => ("shade", 1 + s.strokes as i32 / 4),
                3 if s.strokes % 3 == 2 => ("muffler", 1),
                _ => ("hushling", n),
            };
            self.spawn_raid(name, n, at - vec2(0.0, 3.0), 17.0);
        }
        // The Warden answers the second stroke.
        if s.strokes >= 2 && s.warden.is_none() {
            let gate = (s.index >= SEALS).then(|| self.world.gate_warden(s.index));
            let name = gate.as_ref().map_or_else(|| WARDENS[s.index], |g| g.body);
            let side = if self.rng.chance(0.5) { 9.0 } else { -9.0 };
            let i = self.spawn_mob(creature(name), at + vec2(side, -1.5), true);
            s.warden = Some(self.mobs[i].id);
            let mut label = db().creatures[creature(name) as usize].label.clone();
            if let Some(g) = gate {
                self.mobs[i].hp *= g.of(|t| t.hp);
                label = g.label;
            }
            self.toast(label, "The Warden wakes.", [240, 130, 110]);
            self.fx.push(Fx::Shake(0.9));
            self.fx_at(Sfx::Roar, at);
        }
        let due = ((s.progress / STROKE) as u32).min(s.need);
        if due > s.strokes {
            let warden_up = s.warden.is_some_and(|w| self.mobs.iter().any(|m| m.id == w));
            if due == s.need && warden_up {
                // The last stroke waits until the Warden is down.
                s.progress = s.need as f32 * STROKE - 0.5;
            } else {
                s.strokes = due;
                self.pulse(at, s.index);
                if due == s.need {
                    self.siege = None;
                    self.seal_breaks(&s);
                    return;
                }
            }
        }
        self.siege = Some(s);
    }

    fn pulse(&mut self, at: glam::Vec2, index: usize) {
        self.fx_at(Sfx::Gong, at);
        self.fx.push(Fx::Ring { at, r: 34.0, color: [1.0, 0.86, 0.5], ping: true });
        self.fx.push(Fx::Shake(0.45));
        let level = self.world.level(at.y as i32);
        let blow = (14.0 + hard_index(index) as f32 * 12.0) * super::strata::toughness(level);
        for i in 0..self.mobs.len() {
            if self.mobs[i].body.center().distance(at) < 18.0 {
                self.hurt_mob(i, blow, at, 12.0, true);
                self.mobs[i].stun = self.mobs[i].stun.max(0.5);
            }
        }
        self.player.hp = (self.player.hp + 8.0).min(self.max_hp());
    }

    fn seal_breaks(&mut self, s: &Siege) {
        let at = tile_center(s.shrine.0, s.shrine.1);
        if self.opened.len() <= s.index {
            self.opened.resize(s.index + 1, false);
        }
        self.opened[s.index] = true;
        self.stir = 0.0;
        for i in 0..self.mobs.len() {
            self.hurt_mob(i, 1e9, at, 0.0, false);
        }
        let who = self.player.name.clone();
        let name = self
            .world
            .places
            .iter()
            .find(|p| (p.x, p.y) == s.shrine)
            .map_or("the shrine".to_string(), |p| p.name.clone());
        self.tell(Tale::Seal, &who, "", &name, 0);
        let bottom = self.world.seal_row(s.index).unwrap_or(s.shrine.1 + 8);
        self.world.wake_seal(s.index);
        self.shatter = Some(Shatter { x: s.shrine.0, y: bottom, r: 0.0 });
        self.fx.push(Fx::Ring { at, r: 60.0, color: [1.0, 0.9, 0.6], ping: true });
        self.fx.push(Fx::Shake(1.2));
        for k in &mut self.kin {
            k.spirits = 100.0;
            k.muted = 0.0;
        }
        if s.index + 1 == SEALS {
            // The top of the climb down, and the start of the longest part.
            self.fx.push(Fx::Shake(2.0));
            self.fx.push(Fx::Ring { at, r: 120.0, color: [0.6, 0.95, 1.0], ping: true });
            self.fx_at(Sfx::Roar, at);
            for k in &mut self.kin {
                k.think("There is more. There is so much more.");
            }
            self.chronicle.push((
                self.day,
                "The last seal broke. Under it the mountain goes on, and nobody knows how far.".into(),
                Tone::Wonder,
            ));
            self.toast(
                "The Below is open",
                "The last seal is broken, and the mountain has no bottom. Harkstone lies down there. It tempers your gear at the Forge.",
                [150, 240, 220],
            );
            return;
        }
        if s.index >= SEALS {
            self.toast(
                format!("{name} is open"),
                "The strata below are yours to walk. Everyone feels stronger for it.",
                [150, 240, 220],
            );
            return;
        }
        let gift = [
            "The seal below is broken. Silver lies beneath it.",
            "The seal is broken. Water remembers how to move.",
            "The seal is broken. You can feel heat from below.",
            "The seal is broken. Below it, there is no sound at all.",
        ][s.index];
        self.toast(format!("{name} is open"), gift, [255, 220, 140]);
    }

    /// The seal breaks outwards from the shrine across the whole world.
    fn shatter_tick(&mut self) {
        let Some(mut s) = self.shatter.take() else { return };
        let before = s.r;
        s.r += 55.0 * DT;
        let regions = self.world.hot_regions();
        let columns = regions.iter().filter(|k| (k.1 * H - 8..k.1 * H + H + 8).contains(&s.y)).map(|k| k.0);
        let (lo, hi) = (columns.clone().min().unwrap_or(0) * R, columns.max().map_or(0, |r| (r + 1) * R));
        // Only where the ring is now, on both sides: people may be very far apart.
        let ring = |a: i32, b: i32| a.max(lo)..b.min(hi);
        let (a, b) = (before.floor() as i32, s.r.ceil() as i32);
        for x in ring(s.x - b, s.x - a + 1).chain(ring(s.x + a, s.x + b + 1)) {
            let d = (x - s.x).abs() as f32;
            if d >= before && d < s.r {
                for y in s.y - 5..s.y + 6 {
                    if self.world.get(x, y) == tile::STILLSTONE {
                        self.world.set(x, y, tile::WOKENSTONE);
                        self.world.put_wall(x, y, tile::STONE);
                        if x % 2 == 0 {
                            let at = tile_center(x, y);
                            self.fx.push(Fx::Burst { at, color: [190, 170, 255], n: 2, up: 2.0 });
                        }
                    }
                }
            }
        }
        if s.x - (s.r as i32) > lo || s.x + (s.r as i32) < hi {
            self.shatter = Some(s);
        }
    }
}

/// How hard a seal is to hold, 0 to 4. The gates of the Below are held like the later seals, and
/// their depth does the rest.
fn hard_index(i: usize) -> usize {
    if i < SEALS { i } else { 3 }
}
