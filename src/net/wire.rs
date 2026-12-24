//! Compact shapes for what goes over the wire many times a second, and the deltas that keep it
//! small: positions in fixed point, flags in bits, ground as changed tiles, and the slow part of
//! the game as a byte patch against what was sent last.
//!
//! TCP delivers every frame, in order, so "the last state sent" is also the last state the other
//! side has. Deltas are taken against it without acknowledgements.
use crate::sim::colony::Ext;
use crate::sim::db::Buff;
use crate::sim::game::{Drop, Fx, Game};
use crate::sim::guests::{Cast, goes_on};
use crate::sim::kin::{Kin, Task};
use crate::sim::mobs::{Mob, Shot, ShotKind};
use crate::sim::nature::Line;
use crate::sim::player::{Input, Motion, Player};
use crate::sim::trees::Falling;
use crate::sim::world::{CHUNK, Chunk, World};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Fixed point steps per tile for things seen from afar: 1/64 of a tile is a quarter pixel.
const FAR: f32 = 64.0;
/// Steps per tile a second for their speeds.
const SPEED: f32 = 16.0;
/// Steps per tile for one's own person, fine enough that replays from it agree with the server.
const NEAR: f32 = 1024.0;
/// Steps per second for the short movement timers (coyote time, jump buffer, dash).
const TIMER: f32 = 240.0;

fn fix(v: f32, s: f32) -> i32 {
    if v.is_finite() { (v * s).round().clamp(i32::MIN as f32, i32::MAX as f32) as i32 } else { 0 }
}
fn fix16(v: f32, s: f32) -> i16 {
    fix(v, s).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
}
fn unfix(v: i32, s: f32) -> f32 {
    v as f32 / s
}
/// A short timer, rounded up so "still running" survives the trip.
fn timer(v: f32) -> u8 {
    if v > 0.0 { (v * TIMER).ceil().min(255.0) as u8 } else { 0 }
}

// ---- room to grow --------------------------------------------------------------------------------

/// Things added to a message after its shape was settled, by number. Whoever does not know a
/// number passes over it, so a message can carry more without a new protocol.
pub type More = Vec<(u16, Vec<u8>)>;

/// Writes each of a list as bytes of its own, and on reading leaves out those this game cannot
/// read. One effect, creature or errand of a later version then costs itself and not the update.
#[allow(clippy::ref_option)] // serde hands `with` functions a `&Option`
pub(super) mod loose {
    use serde::de::DeserializeOwned;
    use serde::ser::Error;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    fn bytes<T: Serialize, E: Error>(v: &T) -> Result<Vec<u8>, E> {
        postcard::to_stdvec(v).map_err(E::custom)
    }
    pub fn serialize<T: Serialize, S: Serializer>(v: &[T], s: S) -> Result<S::Ok, S::Error> {
        v.iter().map(bytes).collect::<Result<Vec<_>, _>>()?.serialize(s)
    }
    pub fn deserialize<'de, T: DeserializeOwned, D: Deserializer<'de>>(d: D) -> Result<Vec<T>, D::Error> {
        let all = Vec::<Vec<u8>>::deserialize(d)?;
        Ok(all.iter().filter_map(|b| postcard::from_bytes(b).ok()).collect())
    }
    /// The same for a list that may be left out.
    pub mod list {
        use super::{Deserialize, DeserializeOwned, Deserializer, Serialize, Serializer, bytes};
        pub fn serialize<T: Serialize, S: Serializer>(v: &Option<Vec<T>>, s: S) -> Result<S::Ok, S::Error> {
            let all = v.as_ref().map(|v| v.iter().map(bytes).collect::<Result<Vec<_>, _>>());
            all.transpose()?.serialize(s)
        }
        pub fn deserialize<'de, T: DeserializeOwned, D: Deserializer<'de>>(
            d: D,
        ) -> Result<Option<Vec<T>>, D::Error> {
            let all = Option::<Vec<Vec<u8>>>::deserialize(d)?;
            Ok(all.map(|v| v.iter().filter_map(|b| postcard::from_bytes(b).ok()).collect()))
        }
    }
    /// And for one thing. What cannot be read counts as not sent.
    pub mod one {
        use super::{Deserialize, DeserializeOwned, Deserializer, Serialize, Serializer, bytes};
        pub fn serialize<T: Serialize, S: Serializer>(v: &Option<T>, s: S) -> Result<S::Ok, S::Error> {
            v.as_ref().map(bytes).transpose()?.serialize(s)
        }
        pub fn deserialize<'de, T: DeserializeOwned, D: Deserializer<'de>>(
            d: D,
        ) -> Result<Option<T>, D::Error> {
            let b = Option::<Vec<u8>>::deserialize(d)?;
            Ok(b.and_then(|b| postcard::from_bytes(&b).ok()))
        }
    }
}

// ---- controls ------------------------------------------------------------------------------------

/// One tick of controls, packed: the buttons as bits, the stick as a signed byte, the pointer in
/// sixteenths of a tile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pad {
    pub bits: u16,
    pub x: i8,
    pub dash: i8,
    pub aim: (i32, i32),
}
const BUTTONS: usize = 11;
impl Pad {
    pub fn of(i: &Input) -> Pad {
        let b = [
            i.up, i.down, i.jump, i.jump_hit, i.main, i.main_hit, i.alt, i.alt_hit, i.use_hit, i.call_hit,
            i.home,
        ];
        let bits = (0..BUTTONS).filter(|k| b[*k]).fold(0u16, |a, k| a | 1 << k);
        let x = if i.x.is_finite() { (i.x.clamp(-1.0, 1.0) * 127.0).round() as i8 } else { 0 };
        Pad { bits, x, dash: i.dash.clamp(-1, 1), aim: (fix(i.aim.x, 16.0), fix(i.aim.y, 16.0)) }
    }
    pub fn input(&self) -> Input {
        let b = |k: usize| self.bits & (1 << k) != 0;
        Input {
            x: f32::from(self.x.max(-127)) / 127.0,
            up: b(0),
            down: b(1),
            jump: b(2),
            jump_hit: b(3),
            dash: self.dash.clamp(-1, 1),
            main: b(4),
            main_hit: b(5),
            alt: b(6),
            alt_hit: b(7),
            use_hit: b(8),
            call_hit: b(9),
            home: b(10),
            aim: vec2(unfix(self.aim.0, 16.0), unfix(self.aim.1, 16.0)),
        }
    }
    /// Whether this tick holds a press that should not wait for the next batch.
    pub fn pressed(&self) -> bool {
        self.bits & (1 << 3 | 1 << 5 | 1 << 7 | 1 << 8 | 1 << 9) != 0 || self.dash != 0
    }
}

// ---- one's own motion ----------------------------------------------------------------------------

/// `Motion` in fixed point.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MotionQ {
    pub pos: (i32, i32),
    pub vel: (i32, i32),
    /// Ground, wet, lava, climbing, air jump, was wet, wall left, wall right, facing right.
    pub bits: u16,
    pub walk: u16,
    pub swing: u8,
    /// coyote, jump buffer, hop, dash, dash cooldown.
    pub timers: [u8; 5],
    pub fall_from: i32,
}
impl MotionQ {
    pub fn of(m: &Motion) -> MotionQ {
        let f = [
            m.ground,
            m.wet,
            m.lava,
            m.climbing,
            m.air_jump,
            m.was_wet,
            m.wall < 0,
            m.wall > 0,
            m.facing >= 0,
        ];
        let bits = f.iter().enumerate().filter(|(_, b)| **b).fold(0u16, |a, (k, _)| a | 1 << k);
        MotionQ {
            pos: (fix(m.pos.x, NEAR), fix(m.pos.y, NEAR)),
            vel: (fix(m.vel.x, 256.0), fix(m.vel.y, 256.0)),
            bits,
            walk: fix(m.walk.rem_euclid(64.0), 1024.0).clamp(0, 65535) as u16,
            swing: (m.swing.clamp(0.0, 1.0) * 255.0).round() as u8,
            timers: [timer(m.coyote), timer(m.jump_buf), timer(m.hop), timer(m.dash_t), timer(m.dash_cd)],
            fall_from: fix(m.fall_from, 256.0),
        }
    }
    pub fn motion(&self) -> Motion {
        let b = |k: usize| self.bits & (1 << k) != 0;
        let t = |k: usize| f32::from(self.timers[k]) / TIMER;
        Motion {
            pos: vec2(unfix(self.pos.0, NEAR), unfix(self.pos.1, NEAR)),
            vel: vec2(unfix(self.vel.0, 256.0), unfix(self.vel.1, 256.0)),
            ground: b(0),
            wet: b(1),
            lava: b(2),
            climbing: b(3),
            air_jump: b(4),
            was_wet: b(5),
            wall: if b(6) { -1 } else { i8::from(b(7)) },
            facing: if b(8) { 1 } else { -1 },
            walk: f32::from(self.walk) / 1024.0,
            swing: f32::from(self.swing) / 255.0,
            coyote: t(0),
            jump_buf: t(1),
            hop: t(2),
            dash_t: t(3),
            dash_cd: t(4),
            fall_from: unfix(self.fall_from, 256.0),
        }
    }
}

/// What changes in one's own person apart from motion, as compared to decide whether to send
/// the whole person again: the pack, gear and being dead.
pub fn player_key(p: &Player) -> Vec<u8> {
    let kinds: Vec<Buff> = p.buffs.iter().map(|(b, _)| *b).collect();
    postcard::to_stdvec(&(&p.name, &p.bag, p.garb, p.charms, kinds, p.flow, p.dead > 0.0)).unwrap_or_default()
}

/// Health, breath and timers of one's own person, small and rounded: sent on their own when only
/// they changed, at most `SOFT_EVERY` sending steps apart.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vitals {
    /// Half points.
    pub hp: i32,
    /// Fiftieths.
    pub breath: u8,
    /// Tenths of a second: dead, the home key held, call cooldown, invulnerable, and each buff.
    pub dead: u16,
    pub home_t: u16,
    pub call_cd: u16,
    pub invuln: u16,
    pub buffs: Vec<u16>,
}
fn tenths(v: f32) -> u16 {
    if v > 0.0 { (v * 10.0).ceil().min(65535.0) as u16 } else { 0 }
}
impl Vitals {
    pub fn of(p: &Player) -> Vitals {
        Vitals {
            hp: fix(p.hp, 2.0),
            breath: (p.breath.clamp(0.0, 5.0) * 50.0).round() as u8,
            dead: tenths(p.dead),
            home_t: tenths(p.home_t),
            call_cd: tenths(p.call_cd),
            invuln: tenths(p.invuln),
            buffs: p.buffs.iter().map(|(_, t)| tenths(*t)).collect(),
        }
    }
    pub fn apply(&self, p: &mut Player) {
        p.hp = unfix(self.hp, 2.0);
        p.breath = f32::from(self.breath) / 50.0;
        let t = |v: u16| f32::from(v) / 10.0;
        (p.dead, p.home_t, p.call_cd, p.invuln) =
            (t(self.dead), t(self.home_t), t(self.call_cd), t(self.invuln));
        for (b, v) in p.buffs.iter_mut().zip(&self.buffs) {
            b.1 = t(*v);
        }
    }
}
/// Vitals that changed go at most this often, in sending steps.
const SOFT_EVERY: u64 = 5;

// ---- others --------------------------------------------------------------------------------------

/// A Kin as seen moving: where, which way, and the few things that change how they are drawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KinQ {
    pub id: u32,
    pub at: (i32, i32),
    /// facing right, climbing, asleep, downed, hurt, hushed, following.
    pub bits: u8,
    pub walk: u16,
    pub swing: u8,
    /// Only when it changed since the last time it was sent.
    pub task: Option<Task>,
}
impl KinQ {
    pub fn of(k: &Kin) -> KinQ {
        let f = [k.facing >= 0, k.climbing, k.asleep, k.downed > 0.0, k.hurt > 0.1, k.muted > 0.0, k.follow];
        KinQ {
            id: k.id,
            at: (fix(k.body.pos.x, FAR), fix(k.body.pos.y, FAR)),
            bits: f.iter().enumerate().filter(|(_, b)| **b).fold(0u8, |a, (i, _)| a | 1 << i),
            walk: fix(k.walk.rem_euclid(64.0), 1024.0).clamp(0, 65535) as u16,
            swing: (k.swing.clamp(0.0, 1.0) * 255.0).round() as u8,
            task: Some(k.task),
        }
    }
    fn same(&self, o: &KinQ) -> bool {
        (self.at, self.bits, self.walk, self.swing) == (o.at, o.bits, o.walk, o.swing)
    }
    pub fn pos(&self) -> Vec2 {
        vec2(unfix(self.at.0, FAR), unfix(self.at.1, FAR))
    }
    /// Puts everything but the place (which is smoothed elsewhere) on `k`.
    pub fn apply(&self, k: &mut Kin) {
        let b = |i: usize| self.bits & (1 << i) != 0;
        k.facing = if b(0) { 1 } else { -1 };
        k.climbing = b(1);
        k.asleep = b(2);
        k.downed = if b(3) { k.downed.max(1.0) } else { 0.0 };
        k.hurt = if b(4) { k.hurt.max(0.2) } else { 0.0 };
        k.muted = if b(5) { k.muted.max(1.0) } else { 0.0 };
        k.follow = b(6);
        k.swing = f32::from(self.swing) / 255.0;
        if let Some(t) = self.task {
            k.task = t;
        }
    }
}

/// A creature as seen moving. The whole creature comes along the first time it is seen.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MobQ {
    pub id: u32,
    pub at: (i32, i32),
    /// facing right, hurt, burning, stunned.
    pub bits: u8,
    pub hp: u32,
    pub phase: u8,
    pub new: Option<Box<Mob>>,
}
impl MobQ {
    pub fn of(m: &Mob) -> MobQ {
        let f = [m.facing >= 0, m.hurt > 0.06, m.burn > 0.0, m.stun > 0.0];
        MobQ {
            id: m.id,
            at: (fix(m.body.pos.x, FAR), fix(m.body.pos.y, FAR)),
            bits: f.iter().enumerate().filter(|(_, b)| **b).fold(0u8, |a, (i, _)| a | 1 << i),
            hp: fix(m.hp.max(0.0), 4.0) as u32,
            phase: m.phase,
            new: None,
        }
    }
    fn same(&self, o: &MobQ) -> bool {
        (self.at, self.bits, self.hp, self.phase) == (o.at, o.bits, o.hp, o.phase)
    }
    pub fn pos(&self) -> Vec2 {
        vec2(unfix(self.at.0, FAR), unfix(self.at.1, FAR))
    }
    pub fn apply(&self, m: &mut Mob) {
        let b = |i: usize| self.bits & (1 << i) != 0;
        m.facing = if b(0) { 1 } else { -1 };
        m.hurt = if b(1) { m.hurt.max(0.1) } else { 0.0 };
        m.burn = if b(2) { m.burn.max(0.5) } else { 0.0 };
        m.stun = if b(3) { m.stun.max(0.5) } else { 0.0 };
        m.hp = self.hp as f32 / 4.0;
        m.phase = self.phase;
    }
}

/// Something lying about.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropQ {
    pub item: u16,
    pub n: u32,
    pub at: (i32, i32),
    pub ground: bool,
}
impl DropQ {
    pub fn of(d: &Drop) -> DropQ {
        DropQ {
            item: d.id,
            n: d.n,
            at: (fix(d.body.pos.x, FAR), fix(d.body.pos.y, FAR)),
            ground: d.body.ground,
        }
    }
    pub fn pos(&self) -> Vec2 {
        vec2(unfix(self.at.0, FAR), unfix(self.at.1, FAR))
    }
}

/// Something flying.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShotQ {
    pub kind: ShotKind,
    pub at: (i32, i32),
    pub vel: (i16, i16),
    pub friendly: bool,
}
impl ShotQ {
    pub fn of(s: &Shot) -> ShotQ {
        ShotQ {
            kind: s.kind,
            at: (fix(s.pos.x, FAR), fix(s.pos.y, FAR)),
            vel: (fix16(s.vel.x, SPEED), fix16(s.vel.y, SPEED)),
            friendly: s.friendly,
        }
    }
    pub fn shot(&self) -> Shot {
        let pos = vec2(unfix(self.at.0, FAR), unfix(self.at.1, FAR));
        let vel = vec2(f32::from(self.vel.0) / SPEED, f32::from(self.vel.1) / SPEED);
        Shot::new(self.kind, pos, vel, 0.0, self.friendly)
    }
}

// ---- ground ----------------------------------------------------------------------------------------

/// Ground that changed: the tiles that differ from what was sent before, or the whole chunk when
/// it is new or most of it changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ground {
    /// (index in the chunk, tile, wall, state, liquid) for each changed tile.
    Tiles {
        cx: i32,
        cy: i32,
        cells: Vec<(u8, [u8; 4])>,
    },
    Whole(Chunk),
}
/// Past this many changed tiles a whole chunk is smaller.
const WHOLE_OVER: usize = 160;

/// The changes from `old` to `new`, or `None` when they are the same.
pub fn ground_diff(old: Option<&Chunk>, new: &Chunk) -> Option<Ground> {
    let Some(old) = old else { return Some(Ground::Whole(new.clone())) };
    let n = (CHUNK * CHUNK) as usize;
    let mut cells = vec![];
    for i in 0..n {
        let now = [new.fg[i], new.bg[i], new.meta[i], new.liq[i]];
        if now != [old.fg[i], old.bg[i], old.meta[i], old.liq[i]] {
            cells.push((i as u8, now));
            if cells.len() > WHOLE_OVER {
                return Some(Ground::Whole(new.clone()));
            }
        }
    }
    (!cells.is_empty()).then_some(Ground::Tiles { cx: new.cx, cy: new.cy, cells })
}
/// Writes received ground. Anything malformed or for a region not in memory is ignored.
pub fn put_ground(w: &mut World, g: &Ground) -> bool {
    match g {
        Ground::Whole(c) => w.put_chunk(c),
        Ground::Tiles { cx, cy, cells } => {
            let Some(mut c) = w.chunk(*cx, *cy) else { return false };
            for (i, [fg, bg, meta, liq]) in cells {
                let i = *i as usize;
                (c.fg[i], c.bg[i], c.meta[i], c.liq[i]) = (*fg, *bg, *meta, *liq);
            }
            w.put_chunk(&c)
        }
    }
}

// ---- the slow part ---------------------------------------------------------------------------------

/// The bytes of the slow part of the game, as a change from the bytes sent before: the unchanged
/// head and tail are kept, and the middle is sent as it is, or `XOR`ed with the old middle when the
/// two are the same length (mostly zeros then, which packs to almost nothing).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Patch {
    pub head: u32,
    pub tail: u32,
    pub xor: bool,
    pub mid: Vec<u8>,
}
impl Patch {
    pub fn diff(old: &[u8], new: &[u8]) -> Patch {
        let head = old.iter().zip(new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - head;
        let tail = old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        let (om, nm) = (&old[head..old.len() - tail], &new[head..new.len() - tail]);
        let xor = om.len() == nm.len();
        let mid = if xor { om.iter().zip(nm).map(|(a, b)| a ^ b).collect() } else { nm.to_vec() };
        Patch { head: head as u32, tail: tail as u32, xor, mid }
    }
    /// The new bytes from the old, or `None` if the patch does not fit them.
    pub fn apply(&self, old: &[u8]) -> Option<Vec<u8>> {
        let (head, tail) = (self.head as usize, self.tail as usize);
        if head.checked_add(tail)? > old.len() {
            return None;
        }
        let om = &old[head..old.len() - tail];
        let mut out = Vec::with_capacity(head + self.mid.len() + tail);
        out.extend_from_slice(&old[..head]);
        if self.xor {
            if om.len() != self.mid.len() {
                return None;
            }
            out.extend(om.iter().zip(&self.mid).map(|(a, b)| a ^ b));
        } else {
            out.extend_from_slice(&self.mid);
        }
        out.extend_from_slice(&old[old.len() - tail..]);
        Some(out)
    }
    pub fn is_empty(&self) -> bool {
        self.mid.is_empty() && !self.xor
    }
}

// ---- one step of the world ---------------------------------------------------------------------------

/// Everything a player hears about in one sending step (20 times a second), in one frame.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Tick {
    pub tick: u64,
    /// The last of this player's controls the server has used.
    pub ack: u32,
    /// Their own motion after `ack`, when it changed.
    pub me: Option<MotionQ>,
    /// The rest of their own person, when their pack, gear or life changed.
    #[serde(with = "loose::one")]
    pub player: Option<Box<Player>>,
    /// Their health and timers, when only those changed.
    pub vitals: Option<Vitals>,
    #[serde(with = "loose")]
    pub kin: Vec<KinQ>,
    #[serde(with = "loose")]
    pub mobs: Vec<MobQ>,
    /// Creatures gone or out of sight.
    pub gone: Vec<u32>,
    pub drops: Option<Vec<DropQ>>,
    #[serde(with = "loose::list")]
    pub shots: Option<Vec<ShotQ>>,
    pub stores: Option<Vec<u8>>,
    pub ground: Vec<Ground>,
    #[serde(with = "loose")]
    pub fx: Vec<Fx>,
    /// Partly dug blocks in sight, as (x, y, damage in 64ths), when any changed.
    pub cracks: Option<Vec<(i32, i32, u16)>>,
    /// Trees coming down, when one starts or lands. Between those, each side swings them
    /// alike (`Game::trees_sway`).
    #[serde(with = "loose::list")]
    pub trees: Option<Vec<Falling>>,
    /// Their own fishing line and whether it floats, when it changed.
    #[serde(with = "loose::one")]
    pub line: Option<(Option<Line>, bool)>,
    /// The rods and lines of the other players in sight, when one of them changed.
    #[serde(with = "loose::list")]
    pub casts: Option<Vec<Cast>>,
    /// Room for what later versions tell. Its number and its bytes.
    pub more: More,
}
impl Tick {
    /// Nothing but the clock: worth sending only as a sign of life.
    pub fn is_empty(&self) -> bool {
        self.me.is_none()
            && self.player.is_none()
            && self.vitals.is_none()
            && self.kin.is_empty()
            && self.mobs.is_empty()
            && self.gone.is_empty()
            && self.drops.is_none()
            && self.shots.is_none()
            && self.stores.is_none()
            && self.ground.is_empty()
            && self.fx.is_empty()
            && self.cracks.is_none()
            && self.trees.is_none()
            && self.line.is_none()
            && self.casts.is_none()
            && self.more.is_empty()
    }
}

/// How far around a player moving things are sent: a screen and a half or so.
pub const SIGHT: Vec2 = Vec2::new(72.0, 48.0);
/// Closer than this, every sending step; further, every other one (10 a second), which the
/// interpolation hides.
const NEAR_BY: f32 = 20.0;
fn seen(me: Vec2, at: Vec2) -> bool {
    let d = (at - me).abs();
    d.x < SIGHT.x && d.y < SIGHT.y
}

/// What one player was last sent, so the next step only says what changed.
#[derive(Default)]
pub struct Sent {
    pub me: Option<MotionQ>,
    pub player: Vec<u8>,
    pub vitals: Vitals,
    /// The sending step when the player was last sent.
    pub player_at: u64,
    steps: u64,
    pub kin: HashMap<u32, KinQ>,
    pub mobs: HashMap<u32, MobQ>,
    pub drops: Vec<DropQ>,
    pub shots: Vec<ShotQ>,
    pub stores: Vec<u8>,
    pub full: Vec<Vec<u8>>,
    pub cracks: Vec<(i32, i32, u16)>,
    /// Hinges of the falling trees sent.
    pub trees: Vec<(i32, i32)>,
    pub line: (Option<Line>, bool),
    /// Tick the line was last sent.
    line_at: u64,
    /// The rods and lines of others, and the tick they were last sent.
    casts: Vec<Cast>,
    casts_at: u64,
}

impl Sent {
    /// The moving part of `g`, as its player sees it, against what they were sent before. `g` is
    /// the world seen from this player (`Game::view_as`).
    pub fn tick(&mut self, g: &Game, ack: u32) -> Tick {
        let me = g.player.body.center();
        let mut t = Tick { tick: g.tick, ack, ..Tick::default() };
        let m = MotionQ::of(&g.player.motion());
        if self.me.as_ref() != Some(&m) {
            self.me = Some(m.clone());
            t.me = Some(m);
        }
        self.steps += 1;
        let key = player_key(&g.player);
        let vitals = Vitals::of(&g.player);
        if key != self.player {
            self.player = key;
            self.vitals = vitals;
            self.player_at = self.steps;
            t.player = Some(Box::new(g.player.clone()));
        } else if vitals != self.vitals && self.steps >= self.player_at + SOFT_EVERY {
            self.vitals.clone_from(&vitals);
            self.player_at = self.steps;
            t.vitals = Some(vitals);
        }
        let mut near = HashSet::new();
        let steps = self.steps;
        let every = move |at: Vec2| steps.is_multiple_of(2) || at.distance(me) < NEAR_BY;
        for k in g.kin.iter().filter(|k| seen(me, k.body.pos)) {
            near.insert(k.id);
            if !every(k.body.pos) {
                continue;
            }
            let q = KinQ::of(k);
            let old = self.kin.get(&k.id);
            if old.is_some_and(|o| o.same(&q) && o.task == q.task) {
                continue;
            }
            let task = old.is_none_or(|o| o.task != q.task);
            self.kin.insert(k.id, q.clone());
            t.kin.push(KinQ { task: if task { q.task } else { None }, ..q });
        }
        // Out of sight, out of mind: coming back into view sends them afresh.
        self.kin.retain(|id, _| near.contains(id));
        let mut live = HashSet::new();
        for m in g.mobs.iter().filter(|m| seen(me, m.body.pos)) {
            live.insert(m.id);
            if !every(m.body.pos) && self.mobs.contains_key(&m.id) {
                continue;
            }
            let mut q = MobQ::of(m);
            match self.mobs.get(&m.id) {
                Some(old) if old.same(&q) => continue,
                Some(_) => {}
                None => q.new = Some(Box::new(m.clone())),
            }
            let mut keep = q.clone();
            keep.new = None;
            self.mobs.insert(m.id, keep);
            t.mobs.push(q);
        }
        self.mobs.retain(|id, _| {
            let here = live.contains(id);
            if !here {
                t.gone.push(*id);
            }
            here
        });
        let drops: Vec<DropQ> = g.drops.iter().filter(|d| seen(me, d.body.pos)).map(DropQ::of).collect();
        if drops != self.drops {
            self.drops.clone_from(&drops);
            t.drops = Some(drops);
        }
        let shots: Vec<ShotQ> = g.shots.iter().filter(|s| seen(me, s.pos)).map(ShotQ::of).collect();
        if shots != self.shots {
            self.shots.clone_from(&shots);
            t.shots = Some(shots);
        }
        let stores = postcard::to_stdvec(&g.stores).unwrap_or_default();
        if stores != self.stores {
            self.stores.clone_from(&stores);
            t.stores = Some(stores);
        }
        let mut cracks: Vec<(i32, i32, u16)> = g
            .world
            .damage
            .iter()
            .filter(|(p, _)| seen(me, vec2(p.0 as f32 + 0.5, p.1 as f32 + 0.5)))
            .map(|(p, d)| (p.0, p.1, (d * 64.0).round().clamp(1.0, 65535.0) as u16))
            .collect();
        cracks.sort_unstable();
        if cracks != self.cracks {
            self.cracks.clone_from(&cracks);
            t.cracks = Some(cracks);
        }
        let hinge = |f: &Falling| ((f.at.x * 16.0) as i32, (f.at.y * 16.0) as i32);
        let trees: Vec<(i32, i32)> = g.ext.trees.iter().map(hinge).collect();
        if trees != self.trees {
            self.trees = trees;
            t.trees = Some(g.ext.trees.clone());
        }
        let line = (g.ext.nature.line, g.ext.nature.floating);
        // It goes on by itself on the guest's screen, and a fight stays true by a word twice a second
        // (`Fight::settle`).
        if !goes_on(line, self.line, g.tick >= self.line_at + 30) {
            self.line = line;
            self.line_at = g.tick;
            t.line = Some(line);
        }
        let casts: Vec<Cast> = g.ext.casts.iter().filter(|c| near.contains(&c.who)).cloned().collect();
        let old = g.tick >= self.casts_at + 30;
        let same = casts.len() == self.casts.len();
        if !same || casts.iter().zip(&self.casts).any(|(a, b)| !a.follows(b, old)) {
            self.casts.clone_from(&casts);
            self.casts_at = g.tick;
            t.casts = Some(casts);
        }
        t
    }

    /// The slow part of `g` as patches against what was sent before, or `None` if unchanged.
    pub fn full(&mut self, g: &mut Game) -> Option<Slow> {
        let now = slow_parts(g);
        if now == self.full {
            return None;
        }
        let none = vec![];
        let parts = now
            .iter()
            .enumerate()
            .filter(|(i, p)| self.full.get(*i) != Some(*p))
            .map(|(i, p)| (i as u32, Patch::diff(self.full.get(i).unwrap_or(&none), p)))
            .collect();
        let slow = Slow { n: now.len() as u32, parts };
        self.full = now;
        Some(slow)
    }
}

/// The slow part of the game, as changes to the pieces sent before.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Slow {
    /// How many pieces there are now.
    pub n: u32,
    /// Changed pieces, by index.
    pub parts: Vec<(u32, Patch)>,
}
impl Slow {
    /// Brings `old` up to date. `None` if the changes do not fit it.
    pub fn apply(&self, old: &mut Vec<Vec<u8>>) -> Option<()> {
        if self.n as usize > 4096 {
            return None;
        }
        old.resize(self.n as usize, vec![]);
        for (i, p) in &self.parts {
            let part = old.get_mut(*i as usize)?;
            *part = p.apply(part)?;
        }
        Some(())
    }
}

/// The game without its ground, its moving things or its own person, in pieces that change on
/// their own: the game, how many pieces the extras take, each of the extras, and each Kin. Each is
/// patched separately, so a Kin's new thought does not shift the bytes of everyone after them.
/// The moving things travel in `Tick`s.
///
/// The extras go by name, as in a save: a later version may have more of them (`Ext`).
pub fn slow_parts(g: &mut Game) -> Vec<Vec<u8>> {
    let moving = (std::mem::take(&mut g.mobs), std::mem::take(&mut g.drops), std::mem::take(&mut g.shots));
    let kin = std::mem::take(&mut g.kin);
    let me = std::mem::replace(&mut g.player, Player::new(Vec2::ZERO));
    let mut out = vec![postcard::to_stdvec(&*g).expect("game state always serialises")];
    let gear = kin.iter().map(|k| (k.id, k.gear.clone())).collect();
    let was = std::mem::replace(&mut g.ext.gear, gear);
    let ext = named(&g.ext);
    g.ext.gear = was;
    out.push(postcard::to_stdvec(&(ext.len() as u32)).expect("a number always serialises"));
    out.extend(ext);
    out.extend(kin.iter().map(|k| postcard::to_stdvec(k).expect("kin always serialise")));
    g.player = me;
    g.kin = kin;
    (g.mobs, g.drops, g.shots) = moving;
    out
}
/// Each extra as `name:value`.
fn named(ext: &Ext) -> Vec<Vec<u8>> {
    // One line for each, since a line break inside a text is written as two letters.
    let lines = ron::ser::PrettyConfig::new().depth_limit(1).indentor("").new_line("\n");
    let all = ron::ser::to_string_pretty(ext, lines).expect("extras always serialise");
    let inner = all.trim().trim_start_matches('(').trim_end_matches(')');
    inner.lines().filter(|l| !l.is_empty()).map(|l| l.as_bytes().to_vec()).collect()
}
/// The extras from their pieces. One this game cannot read stays as it is in a new world.
fn unnamed(parts: &[Vec<u8>]) -> Ext {
    let text: Vec<&str> = parts.iter().filter_map(|p| std::str::from_utf8(p).ok()).collect();
    ron::from_str(&format!("({})", text.join("\n"))).unwrap_or_else(|_| {
        let fair = text.iter().filter(|t| ron::from_str::<Ext>(&format!("({t})")).is_ok());
        let fair: Vec<&str> = fair.copied().collect();
        ron::from_str(&format!("({})", fair.join("\n"))).unwrap_or_default()
    })
}
/// The game from `slow_parts`, gear and all, and how many Kin could not be read.
pub fn from_parts(parts: &[Vec<u8>]) -> Result<(Game, usize), String> {
    let [first, n, rest @ ..] = parts else { return Err("nothing to read".into()) };
    let e = |e: postcard::Error| e.to_string();
    let mut g: Game = postcard::from_bytes(first).map_err(e)?;
    let n: u32 = postcard::from_bytes(n).map_err(e)?;
    let (ext, kin) = rest.split_at_checked(n as usize).ok_or("extras missing")?;
    g.ext = unnamed(ext);
    g.kin = kin.iter().filter_map(|k| postcard::from_bytes(k).ok()).collect();
    let lost = kin.len() - g.kin.len();
    for (id, gear) in std::mem::take(&mut g.ext.gear) {
        if let Some(k) = g.kin.iter_mut().find(|k| k.id == id) {
            k.gear = gear;
        }
    }
    Ok((g, lost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controls_survive_packing() {
        let i = Input {
            x: -1.0,
            jump: true,
            jump_hit: true,
            main: true,
            dash: 1,
            home: true,
            aim: vec2(103.25, -7.5),
            ..Default::default()
        };
        let p = Pad::of(&i);
        let back = p.input();
        assert_eq!(
            (back.x, back.jump, back.jump_hit, back.main, back.dash, back.home),
            (-1.0, true, true, true, 1, true)
        );
        assert!(!back.alt && !back.use_hit && !back.up);
        assert_eq!(back.aim, i.aim);
        assert!(p.pressed());
        assert_eq!(Pad::of(&back), p, "packing is stable");
        let wild = Pad { bits: u16::MAX, x: i8::MIN, dash: 99, aim: (i32::MAX, i32::MIN) }.input();
        assert!((-1.0..=1.0).contains(&wild.x) && wild.dash == 1);
    }

    #[test]
    fn motion_survives_packing() {
        let m = Motion {
            pos: vec2(1234.567, 88.25),
            vel: vec2(-8.0, 12.5),
            ground: true,
            wall: -1,
            facing: -1,
            climbing: true,
            walk: 70.3,
            swing: 0.5,
            coyote: 0.1,
            jump_buf: 0.0,
            hop: 0.13,
            dash_cd: 0.8,
            fall_from: 80.0,
            ..Default::default()
        };
        let b = MotionQ::of(&m).motion();
        assert!(b.pos.distance(m.pos) < 1e-3 && b.vel.distance(m.vel) < 1e-2);
        assert_eq!((b.ground, b.wall, b.facing, b.climbing), (true, -1, -1, true));
        assert!(b.coyote >= m.coyote && b.coyote - m.coyote < 1.0 / TIMER + 1e-6);
        assert!(b.jump_buf == 0.0 && b.hop > 0.0 && (b.dash_cd - 0.8).abs() < 0.01);
        assert!((b.walk - 6.3).abs() < 1e-2, "walk wraps: {}", b.walk);
    }

    #[test]
    fn patches_rebuild_the_new_bytes() {
        let cases: [(&[u8], &[u8]); 6] = [
            (b"", b"hello"),
            (b"hello", b""),
            (b"hello world", b"hello there world"),
            (b"abcdefgh", b"abcXefgh"),
            (b"same", b"same"),
            (b"aaaa", b"aaaaaa"),
        ];
        for (old, new) in cases {
            let p = Patch::diff(old, new);
            assert_eq!(p.apply(old).as_deref(), Some(new), "{old:?} -> {new:?}");
        }
        let p = Patch::diff(b"abcdefgh", b"abcXefgh");
        assert!(p.xor && p.mid.len() == 1 && p.head == 3 && p.tail == 4);
        assert_eq!(Patch { head: 99, ..Patch::default() }.apply(b"short"), None, "a bad patch is refused");
    }

    #[test]
    fn the_slow_part_goes_as_small_patches_and_comes_back_whole() {
        let mut g = Game::new(4);
        let mut sent = Sent::default();
        let mut got = vec![];
        let first = sent.full(&mut g).unwrap();
        first.apply(&mut got).unwrap();
        let back = from_parts(&got).unwrap().0;
        assert_eq!(back.kin.len(), g.kin.len());
        assert_eq!(back.world.name, g.world.name);
        assert!(sent.full(&mut g).is_none(), "nothing changed, nothing sent");
        g.kin[0].think("A rather longer thought than before.");
        g.time += 0.01;
        let small = sent.full(&mut g).unwrap();
        let bytes = postcard::to_stdvec(&small).unwrap().len();
        assert!(bytes < 200, "{bytes} bytes for a thought and the time");
        small.apply(&mut got).unwrap();
        let back = from_parts(&got).unwrap().0;
        assert_eq!(back.kin[0].thought, g.kin[0].thought);
        assert!(Slow { n: 1 << 30, parts: vec![] }.apply(&mut got).is_none());
    }

    #[test]
    fn ground_goes_as_changed_tiles() {
        let mut w = Game::new(3).world;
        let (hx, hy) = w.hearth;
        let (cx, cy) = (hx.div_euclid(CHUNK), (hy + 4).div_euclid(CHUNK));
        let old = w.chunk(cx, cy).unwrap();
        let mut new = old.clone();
        new.fg[5] = if old.fg[5] == 1 { 2 } else { 1 };
        new.liq[6] = old.liq[6] ^ 0x28;
        let d = ground_diff(Some(&old), &new).unwrap();
        assert!(matches!(&d, Ground::Tiles { cells, .. } if cells.len() == 2));
        assert!(ground_diff(Some(&new), &new).is_none());
        assert!(matches!(ground_diff(None, &new), Some(Ground::Whole(_))));
        assert!(put_ground(&mut w, &d));
        assert_eq!(w.chunk(cx, cy).unwrap(), new);
        let bad = Ground::Tiles { cx: 1 << 20, cy: 0, cells: vec![(0, [1, 1, 1, 1])] };
        assert!(!put_ground(&mut w, &bad), "ground for a region not in memory is ignored");
    }

    #[test]
    fn what_a_later_version_adds_costs_only_itself() {
        #[derive(Serialize, Deserialize)]
        struct List(#[serde(with = "loose")] Vec<Fx>);
        // An effect nobody here knows lies between two that are known.
        let known = |v: i32| postcard::to_stdvec(&Fx::Number { at: Vec2::ZERO, v, color: [1; 3] }).unwrap();
        let fx: Vec<Vec<u8>> = vec![known(1), vec![250, 1, 9, 9], known(2)];
        let got: List = postcard::from_bytes(&postcard::to_stdvec(&fx).unwrap()).unwrap();
        let v: Vec<i32> = got.0.iter().map(|f| if let Fx::Number { v, .. } = f { *v } else { 0 }).collect();
        assert_eq!(v, [1, 2]);
        // An update that carries more than it does today is read as it is today.
        let t = Tick { tick: 7, fx: got.0, more: vec![(900, vec![1, 2, 3])], ..Tick::default() };
        let back: Tick = postcard::from_bytes(&postcard::to_stdvec(&t).unwrap()).unwrap();
        assert_eq!((back.tick, back.fx.len()), (7, 2));
    }

    #[test]
    fn extras_and_kin_of_a_later_version_leave_the_others_whole() {
        let mut g = Game::new(4);
        g.ext.felled = 7;
        g.ext.wipes = 3;
        let mut parts = slow_parts(&mut g);
        let n: u32 = postcard::from_bytes(&parts[1]).unwrap();
        assert!(n > 20, "{n} extras, each a piece of its own");
        let at = |parts: &[Vec<u8>], name: &str| {
            parts.iter().position(|p| p.starts_with(name.as_bytes())).unwrap()
        };
        // One that is new, and one that holds something new.
        let (new, odd) = (at(&parts, "felled:"), at(&parts, "wipes:"));
        parts[odd] = b"wipes:Never(1),".to_vec();
        parts.insert(new, b"tides_of_glass:[Ebb(3),Flow],".to_vec());
        parts[1] = postcard::to_stdvec(&(n + 1)).unwrap();
        let last = parts.len() - 1;
        parts[last] = vec![255; 3];
        let (back, lost) = from_parts(&parts).unwrap();
        assert_eq!((back.ext.felled, back.ext.wipes, lost), (7, 0, 1));
        assert_eq!(back.kin.len() + 1, g.kin.len());
        assert_eq!(back.kin[0].gear.jobs, g.kin[0].gear.jobs, "gear still finds its owner");
    }
}
