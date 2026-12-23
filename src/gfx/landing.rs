//! A catch on screen: it breaks the water, flies to its catcher, and the two sort it out between them. Which way,
//! the simulation has said (sim/landing.rs). Each way is a row of moments: how the catcher stands by then, how the
//! fish lies, and in how high a hop it came there. Everything between two moments is eased.
use super::acts::{Cue, Hands, Prop};
use super::angling::{Rod, cord, rod};
use super::anim::{Act, Face};
use super::arrive::{Pose, STAND, smooth};
use super::atlas::Atlas;
use super::camera::PX;
use super::fish::{Swim, fish};
use super::fx::Effects;
use super::renderer::{Batch, Look};
use super::scene::Rig;
use super::signs::{Pool, Sign, water};
use crate::sim::body::DT;
use crate::sim::db::{ItemId, item};
use crate::sim::fishing::{FishDef, data, long};
use crate::sim::landing::{COMES, How};
use crate::sim::rng::hash2;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, PI};

/// Seconds a big one takes to come up through the water before it breaks it.
const HEAVE: f32 = 0.2;
/// How high it would fly under nothing but its weight, in tiles a second squared.
const FALL: f32 = 30.0;

/// How a fish lies on the figure that has it: its middle, in pixels from the feet, and how it holds itself. It came
/// nose first, so its nose points behind them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lie {
    mid: Vec2,
    nose: f32,
    curl: f32,
    wag: f32,
    /// How much of it there is still to see: on its way into the pack it gets small.
    size: f32,
}
const fn lie(x: f32, y: f32) -> Lie {
    Lie { mid: vec2(x, y), nose: PI, curl: 0.0, wag: 0.3, size: 1.0 }
}
impl Lie {
    fn to(self, o: Lie, k: f32) -> Lie {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Lie {
            mid: self.mid.lerp(o.mid, k),
            nose: m(self.nose, o.nose),
            curl: m(self.curl, o.curl),
            wag: m(self.wag, o.wag),
            size: m(self.size, o.size),
        }
    }
}

/// A moment of a landing, `t` seconds after the one before it.
#[derive(Clone, Copy, Debug)]
struct Key {
    t: f32,
    pose: Pose,
    face: Face,
    fish: Lie,
    /// How high the fish hops on its way here, in pixels.
    hop: f32,
    cue: Option<Cue>,
    /// They have turned round, their back to the water.
    turn: bool,
    stars: bool,
}
const fn key(t: f32, pose: Pose, face: Face, fish: Lie) -> Key {
    Key { t, pose, face, fish, hop: 0.0, cue: None, turn: false, stars: false }
}

// How the fish lies.
const ARMS: Lie = lie(4.0, -9.0);
const ALOFT: Lie = Lie { wag: 0.12, ..lie(0.0, -25.0) };
const LAP: Lie = lie(4.0, -6.5);
/// Along somebody who lies on their back.
const CHEST: Lie = Lie { nose: PI * 1.5, ..lie(7.0, -11.0) };
const AWAY: Lie = Lie { size: 0.15, wag: 0.0, ..lie(-4.0, -10.0) };

// How the catcher stands.
const HOLD: Pose = Pose { arms: [-1.3, -1.45], legs: [0.3, -0.25], limbs: 1.0, ..STAND };
/// The weight of it arrives.
const TAKE: Pose =
    Pose { tilt: -0.24, lean: -1.2, sink: 1.8, squash: 0.92, legs: [0.55, -0.35], nod: -0.15, ..HOLD };
const HUG: Pose = Pose { arms: [-1.0, -1.75], sink: 1.4, legs: [0.42, -0.42], nod: 0.12, ..HOLD };
const PROUD: Pose = Pose { arms: [2.75, -2.8], squash: 1.04, nod: -0.1, legs: [0.2, -0.2], ..HOLD };
const GRAB: Pose = Pose { arms: [-2.3, -2.0], tilt: -0.08, nod: -0.25, legs: [0.4, -0.3], ..HOLD };
const STILL: Pose = Pose { arms: [0.12, -0.12], legs: [0.0, 0.0], ..HOLD };
const SAT: Pose = Pose { sink: 5.0, lean: -0.6, legs: [-1.25, -1.5], ..HOLD };
/// On the back, head away from the water.
const DOWN: Pose = Pose { tilt: -1.5, lift: 9.0, arms: [-0.7, -1.2], legs: [-0.15, -0.35], ..HOLD };
const STOOP: Pose = Pose { sink: 3.0, lean: 2.0, tilt: 0.12, arms: [-0.7, -0.9], nod: 0.35, ..HOLD };

const TOOK: Key = Key { cue: Some(Cue::Slap), ..key(0.0, TAKE, Face::Shut, ARMS) };

/// One stroke of the tail across the face, and the look after it.
const fn stroke(face: Face) -> [Key; 2] {
    [
        Key {
            cue: Some(Cue::Slap),
            stars: true,
            ..key(
                0.13,
                Pose { tilt: -0.2, nod: -0.4, lean: -1.4, ..HOLD },
                Face::Shut,
                Lie { curl: 0.95, ..lie(4.0, -10.0) },
            )
        },
        key(0.21, HOLD, face, Lie { curl: -0.45, ..ARMS }),
    ]
}
/// Out of the hands and up, and caught again a little further off.
const fn slip(t: f32, hop: f32, x: f32, face: Face) -> Key {
    Key { hop, cue: Some(Cue::Slap), ..key(t, GRAB, face, Lie { wag: 0.6, ..lie(x, -11.0) }) }
}
/// A flap of a fish that lies on somebody.
const fn flap(t: f32, hop: f32, on: Lie, pose: Pose, legs: [f32; 2]) -> Key {
    let curl = if legs[0] < legs[1] { 0.5 } else { -0.5 };
    Key {
        hop,
        cue: Some(Cue::Slap),
        stars: true,
        ..key(t, Pose { legs, ..pose }, Face::Pain, Lie { curl, wag: 0.6, ..on })
    }
}

impl How {
    /// What happens from the moment it arrives until it lies quiet in their hold.
    fn keys(self, seed: u32) -> Vec<Key> {
        let odd = seed & 1 == 1;
        let mut v = vec![];
        match self {
            How::Hop => v.push(key(0.0, STILL, Face::Open, Lie { size: 0.5, ..lie(5.0, -8.0) })),
            How::Arms => v.extend([TOOK, key(0.3, HUG, Face::Big, ARMS), key(0.45, HOLD, Face::Grin, ARMS)]),
            How::Slap => {
                v.extend([TOOK, key(0.32, HOLD, Face::Big, ARMS)]);
                v.extend(stroke(Face::Big));
                v.extend(stroke(Face::Cross));
                if odd {
                    v.push(key(0.4, HOLD, Face::Cross, ARMS));
                    v.extend(stroke(Face::Cross));
                }
                v.extend([key(0.2, HUG, Face::Cross, ARMS), key(0.6, HUG, Face::Cross, ARMS)]);
            }
            How::Slip => {
                v.extend([TOOK, slip(0.42, 15.0, 8.0, Face::Big), slip(0.46, 19.0, 1.0, Face::Big)]);
                if odd {
                    v.push(slip(0.4, 12.0, 7.0, Face::Shut));
                }
                v.extend([
                    Key { hop: 7.0, cue: Some(Cue::Slap), ..key(0.3, HUG, Face::Shut, ARMS) },
                    key(0.6, HUG, Face::Shut, ARMS),
                ]);
            }
            How::Hat => {
                let worn = Lie { wag: 0.25, curl: 0.22, ..lie(1.0, -20.0) };
                let squashed = Pose { squash: 0.8, nod: 0.3, arms: [0.9, -0.9], sink: 1.2, ..HOLD };
                v.extend([
                    Key { cue: Some(Cue::Slap), ..key(0.0, squashed, Face::Shut, worn) },
                    key(0.16, Pose { squash: 1.05, ..STILL }, Face::Shut, worn),
                    key(0.24, STILL, Face::Open, worn),
                    key(if odd { 1.1 } else { 0.8 }, STILL, Face::Big, worn),
                    key(0.3, GRAB, Face::Big, worn),
                    Key { hop: 3.0, ..key(0.32, HOLD, Face::Cross, ARMS) },
                ]);
            }
            How::Over => {
                let past = Pose { tilt: -0.34, nod: -0.5, arms: [-2.7, -2.9], sink: 1.0, ..HOLD };
                let turned = |k: Key| Key { turn: true, ..k };
                v.extend([
                    key(0.0, past, Face::Big, lie(-3.0, -27.0)),
                    Key { cue: Some(Cue::Slap), ..key(0.3, past, Face::Big, lie(-27.0, -3.0)) },
                    turned(Key {
                        hop: 9.0,
                        cue: Some(Cue::Slap),
                        ..key(0.34, STOOP, Face::Big, Lie { curl: 0.5, wag: 0.6, ..lie(-22.0, -3.0) })
                    }),
                    turned(Key {
                        hop: 15.0,
                        cue: Some(Cue::Slap),
                        ..key(0.42, GRAB, Face::Big, Lie { wag: 0.6, ..lie(-10.0, -8.0) })
                    }),
                    turned(key(0.2, HUG, Face::Shut, lie(-4.0, -9.0))),
                    turned(key(0.5, HOLD, Face::Grin, lie(-4.0, -9.0))),
                ]);
            }
            How::Seat => {
                let hard = Pose { tilt: -0.3, arms: [1.4, -1.9], squash: 0.86, ..SAT };
                v.extend([
                    TOOK,
                    Key { cue: Some(Cue::Thud), stars: true, ..key(0.2, hard, Face::Shut, LAP) },
                    flap(0.36, 7.0, LAP, SAT, [-1.7, -1.1]),
                    flap(0.32, 5.0, LAP, SAT, [-1.1, -1.7]),
                    key(0.3, SAT, Face::Big, LAP),
                    key(if odd { 0.9 } else { 0.5 }, Pose { nod: 0.2, ..SAT }, Face::Grin, LAP),
                    key(0.4, HUG, Face::Grin, ARMS),
                ]);
            }
            How::Flat => {
                v.extend([
                    TOOK,
                    Key { cue: Some(Cue::Thud), stars: true, ..key(0.2, DOWN, Face::Pain, CHEST) },
                    flap(0.36, 8.0, CHEST, DOWN, [-1.2, -0.3]),
                    flap(0.32, 6.0, CHEST, DOWN, [-0.3, -1.2]),
                    flap(0.34, 5.0, CHEST, DOWN, [-1.0, -0.5]),
                ]);
                if odd {
                    v.push(flap(0.7, 3.0, CHEST, DOWN, [-0.4, -0.9]));
                }
                v.extend([
                    key(0.7, DOWN, Face::Big, CHEST),
                    key(0.45, SAT, Face::Open, LAP),
                    key(0.5, Pose { nod: 0.2, ..SAT }, Face::Grin, LAP),
                    key(0.45, HUG, Face::Grin, ARMS),
                ]);
            }
        }
        v
    }
}

/// How it ends, once the fish is quiet: up for all to see, rocked like a baby, or weighed in both hands. A giant
/// cannot be lifted over a head. Then it goes into the pack.
fn ends(how: How, size: u8, seed: u32, turn: bool) -> Vec<Key> {
    let gone = Key { turn, ..key(0.22, HOLD, Face::Grin, AWAY) };
    if how == How::Hop {
        return vec![Key { t: 0.1, face: Face::Open, ..gone }];
    }
    let side = if turn { -1.0 } else { 1.0 };
    let arms = Lie { mid: vec2(ARMS.mid.x * side, ARMS.mid.y), wag: 0.1, ..ARMS };
    let at = |t: f32, pose: Pose, dy: f32| {
        let fish = Lie { mid: arms.mid + vec2(0.0, dy), ..arms };
        Key { turn, ..key(t, pose, Face::Grin, fish) }
    };
    let mut v = match seed / 2 % 3 {
        0 if size < 2 => {
            let up = Key { turn, cue: Some(Cue::Call), ..key(0.3, PROUD, Face::Wide, ALOFT) };
            vec![up, Key { t: 0.5, cue: None, ..up }, Key { t: 0.7, face: Face::Grin, cue: None, ..up }]
        }
        1 => {
            let rock = |tilt: f32| Pose { tilt, nod: 0.3, ..HOLD };
            let mut v: Vec<Key> = [0.12, -0.14, 0.12, -0.14].map(|r| at(0.42, rock(r), 0.0)).to_vec();
            v[3].face = Face::Shut;
            v
        }
        _ => {
            let low = Pose { sink: 2.2, tilt: 0.05, ..HOLD };
            vec![at(0.24, low, 1.5), at(0.3, HOLD, -2.0), at(0.24, low, 1.5), at(0.5, HOLD, -1.0)]
        }
    };
    v.push(gone);
    v
}

/// Something on its way out of the water, and what becomes of it.
pub struct Catch {
    /// Whose it is, by the figure they are.
    pub who: u32,
    pub it: ItemId,
    pub kg: f32,
    pub size: u8,
    pub best: bool,
    how: How,
    seed: u32,
    /// Where it breaks the water, in world pixels, and how long it is.
    from: Vec2,
    long: f32,
    keys: Vec<Key>,
    pub t: f32,
    /// Where their feet were when it reached them, and how high over that it can fly.
    stood: Option<Vec2>,
    roof: f32,
    /// They had other things to do: when.
    cut: Option<f32>,
}

/// What `acts::hold` draws of it: in the air in the world, or on the figure that has it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Held {
    it: ItemId,
    swim: Swim,
    /// How far the rod still bends for it while it is in the air.
    flies: Option<f32>,
}

/// The numbers of what brought it in.
pub struct Tale {
    pub who: u32,
    pub it: ItemId,
    pub kg: f32,
    pub size: u8,
    pub best: bool,
    pub how: How,
    pub seed: u32,
}

impl Catch {
    pub fn new(from: Vec2, n: &Tale) -> Catch {
        let def: Option<&FishDef> = data().fish.iter().find(|f| f.id == n.it);
        let mut keys = n.how.keys(n.seed);
        let turn = keys.last().is_some_and(|k| k.turn);
        keys.extend(ends(n.how, n.size, n.seed, turn));
        // The same thing twice is never quite the same.
        let pace = 0.92 + (hash2(n.seed as i32, 5) % 100) as f32 * 0.002;
        let mut t = 0.0;
        for k in &mut keys {
            t += k.t * pace;
            k.t = t;
        }
        Catch {
            who: n.who,
            it: n.it,
            kg: n.kg,
            size: n.size,
            best: n.best,
            how: n.how,
            seed: n.seed,
            from: from * PX,
            long: def.map_or(9.0, |d| long(d, n.kg)),
            keys,
            t: 0.0,
            stood: None,
            roof: f32::MAX,
            cut: None,
        }
    }
    /// Seconds until it is with them.
    fn fly(&self) -> f32 {
        COMES[usize::from(self.size.min(2))]
    }
    /// A little one in the hand. Somebody in a scene has other things to do with it.
    pub(super) fn little(&self) -> bool {
        self.how == How::Hop && self.t >= self.fly()
    }
    fn heave(&self) -> f32 {
        if self.how == How::Hop { 0.0 } else { HEAVE }
    }
    fn len(&self) -> f32 {
        self.keys.last().map_or(0.0, |k| k.t)
    }
    /// Seconds the plate over them is up, after it has arrived.
    fn told(&self) -> f32 {
        if self.size == 0 { 1.6 } else { self.len().max(2.4) + 0.4 }
    }
    /// How clear the plate with its name and weight is, 0..1.
    pub fn plate(&self) -> f32 {
        let u = self.t - self.fly();
        let from = if self.size == 0 { 0.0 } else { 0.35 };
        if self.kg <= 0.0 {
            return 0.0;
        }
        smooth((u - from) / 0.2) * (1.0 - smooth((u - self.told() + 0.35) / 0.35))
    }
    fn over(&self) -> bool {
        let u = self.t - self.fly();
        u > self.told().max(self.len() + 0.3)
    }
    /// Something else came up. Before it has arrived there is nothing to break off.
    fn stop(&mut self) {
        if self.t > self.fly() && self.cut.is_none() && self.t - self.fly() < self.len() {
            self.cut = Some(self.t);
        }
    }
    /// Which side of them the water is on, 1 or -1.
    fn side(&self, feet: Vec2) -> f32 {
        if self.from.x >= feet.x { 1.0 } else { -1.0 }
    }

    /// The pose and the fish `u` seconds after it arrived.
    fn at(&self, u: f32) -> (Pose, Lie, Key) {
        let i = self.keys.iter().position(|k| k.t > u).unwrap_or(self.keys.len());
        let (a, b) = (self.keys[i.saturating_sub(1)], self.keys[i.min(self.keys.len() - 1)]);
        let part = ((u - a.t) / (b.t - a.t).max(0.01)).clamp(0.0, 1.0);
        // What flies goes evenly along and falls. What is moved is eased.
        let k = if b.hop > 0.0 { part } else { smooth(part) };
        let mut l = a.fish.to(b.fish, k);
        l.mid.y -= b.hop * 4.0 * part * (1.0 - part);
        (a.pose.to(b.pose, smooth(part)), l, if part < 0.5 { a } else { b })
    }

    /// The fish in the air, `t` seconds after it left for somebody whose feet are at `feet`: its middle and where
    /// its nose points, in the world.
    fn flight(&self, feet: Vec2) -> (Vec2, f32) {
        let side = self.side(feet);
        let to = self.keys[0].fish;
        // Whoever takes it leans back already.
        let tilt = self.keys[0].pose.tilt * side;
        let hold = vec2(to.mid.x * side, to.mid.y * self.keys[0].pose.squash);
        let to = (feet + Vec2::from_angle(tilt).rotate(hold), tilt + if side > 0.0 { PI } else { 0.0 });
        let air = self.fly() - self.heave();
        let up = self.t - self.heave();
        if up < 0.0 {
            // Up through the water, ever faster.
            let k = 1.0 + up / HEAVE;
            return (self.from + vec2(0.0, self.long * (1.1 - 0.7 * k * k)), -FRAC_PI_2 - side * 0.25);
        }
        let k = (up / air).min(1.0);
        let start = self.from + vec2(0.0, self.long * 0.4 * f32::from(u8::from(self.how != How::Hop)));
        let high = (FALL * air * air / 8.0 * PX).min(self.roof - self.long * 0.3).max(4.0);
        let at = start.lerp(to.0, k) - vec2(0.0, high * 4.0 * k * (1.0 - k));
        let v = (to.0 - start) - vec2(0.0, high * 4.0 * (1.0 - 2.0 * k));
        // It noses over the top, and arrives flat.
        let turn = Vec2::from_angle(-to.1).rotate(v).to_angle();
        (at, to.1 + turn * (1.0 - smooth((k - 0.55) / 0.45)))
    }

    /// How its catcher stands now, and the fish with them. Nothing once they are on their own again.
    pub fn act(&self, feet: Vec2, clock: f32) -> Option<Act> {
        let mut a = Act { face_to: Some(self.side(feet) as i8), ..Act::default() };
        let u = self.t - self.fly();
        let beat = clock * if u < 0.0 { 26.0 } else { 19.0 };
        let swim = |mid: Vec2, nose: f32, l: &Lie| Swim {
            at: mid + Vec2::from_angle(nose) * self.long * l.size * 0.5,
            nose,
            long: self.long * l.size,
            beat,
            wag: l.wag,
            curl: l.curl,
            // Whatever they do with it, it is not in the ground they stand on.
            bounds: (u >= 0.0).then_some([f32::MIN, f32::MIN, f32::MAX, feet.y]),
            ..Swim::default()
        };
        if u < 0.0 {
            let (mid, nose) = self.flight(feet);
            let wet = self.t < self.heave();
            let free = Lie { wag: 0.55, ..ARMS };
            let mut s = swim(mid, nose, &free);
            if wet {
                (s.murk, s.deep) = (0.45, [26, 48, 76]);
            }
            let k = smooth((self.t - self.heave()) / 0.3);
            let bend = if self.how == How::Hop { 0.2 } else { 0.95 * (1.0 - k) + 0.05 };
            a.more.prop = Prop::Catch(Held { it: self.it, swim: s, flies: Some(bend) });
            (a.more.rod.out, a.more.rod.bend) = (true, bend);
            if self.how == How::Hop {
                a.arms = Some(([-0.9, -1.5], 1.0));
                return Some(a);
            }
            // A last heave, and then hands for something that comes down from above.
            let heave = Pose { arms: [-2.0, -2.3], tilt: -0.34, sink: 1.8, legs: [0.5, -0.5], ..HOLD };
            a.pose = Some(HOLD.to(heave, smooth(self.t / 0.1)).to(GRAB, k));
            a.face = if wet { Face::Shut } else { Face::Big };
            a.more.rod.to = Some(s.at);
            return Some(a);
        }
        let gone = self.cut.map_or_else(|| smooth((u - self.len()) / 0.25), |c| smooth((self.t - c) / 0.2));
        if gone >= 1.0 {
            return None;
        }
        let (pose, l, now) = self.at(self.cut.map_or(u, |c| c - self.fly()));
        let l = if self.cut.is_some() { l.to(AWAY, gone) } else { l };
        a.pose = Some(pose.to(STAND, gone));
        a.face = now.face;
        a.turn = now.turn;
        a.stars = f32::from(u8::from(now.stars)) * (1.0 - gone);
        if l.size > 0.2 {
            // Turned round, everything on the figure is the other way about.
            let (x, nose) = if now.turn { (-l.mid.x, PI - l.nose) } else { (l.mid.x, l.nose) };
            a.more.prop =
                Prop::Catch(Held { it: self.it, swim: swim(vec2(x, l.mid.y), nose, &l), flies: None });
        }
        a.more.busy = self.size > 0;
        Some(a)
    }
}

/// Draws what somebody has just caught. The line still runs to it while it flies.
pub(super) fn held(r: &mut Rig, at: &Atlas, c: &Held, h: &Hands) {
    let mut s = c.swim;
    if let Some(bend) = c.flies {
        // The Kin carry no rod, so theirs is drawn here, as it is while they fish.
        let line = Rod { bend, to: Some(s.at), out: true };
        let dir = h.arm + PI * 0.5 - 1.15;
        let tip = h.tip.unwrap_or_else(|| rod(r, at, h.hand, dir, line, (item::ROD_WOOD, 0.0)));
        cord(r.out, at, tip, s.at, 3.0, [220, 220, 210]);
    } else {
        s.at = r.world(s.at);
        s.nose = r.turned(s.nose);
    }
    if data().fish.iter().any(|f| f.id == c.it) {
        fish(r.out, at, c.it, &s, None);
    } else {
        let mid = (s.at - Vec2::from_angle(s.nose) * s.long * 0.5).round();
        let l = Look { rot: c.flies.map_or(0.0, |_| s.nose), ..Look::default() };
        r.out.rect(at.items[c.it as usize], mid.x - 5.0, mid.y - 5.0, 10.0, 10.0, l);
    }
}

impl Effects {
    /// The water where something has just come out of it: it swells, breaks, and closes again.
    pub(super) fn wakes(&self, world: &mut Batch, light: &mut Batch, at: &Atlas) {
        for c in self.life.catches.iter().filter(|c| c.how != How::Hop) {
            // Lava hides whatever is not light.
            let out = if c.it == item::EMBERLING { &mut *light } else { &mut *world };
            let open = c.t - HEAVE;
            let s = Sign {
                swell: smooth(c.t / HEAVE) * (1.0 - smooth(open / 0.12)),
                foam: smooth(c.t / HEAVE) * (1.0 - smooth((open - 0.25) / 0.7)),
                rings: smooth(open / 0.4) * (1.0 - smooth((open - 0.9) / 0.8)),
                ..Sign::default()
            };
            let pool = Pool {
                fish: c.from + vec2(0.0, 4.0),
                long: c.long * (1.0 + 0.2 * f32::from(c.size)),
                top: c.from.y,
                bed: c.from.y + 40.0,
                lid: false,
            };
            water(out, at, &s, &pool, self.time);
        }
    }

    /// The clock of every catch: spray, sounds, and whether they still have their hands full of it.
    pub(super) fn catches_tick(&mut self, w: &World) {
        let mut all = std::mem::take(&mut self.life.catches);
        for c in &mut all {
            let Some((pos, blow)) = self.fig(c.who).map(|f| (f.pos, f.blow)) else { continue };
            let feet = pos * PX;
            let was = c.t;
            c.t += DT;
            let hits = |at: f32| was < at && c.t >= at;
            let hot = c.it == item::EMBERLING;
            let (drop, glow) = if hot { ([255, 150, 70], 0.8) } else { ([206, 232, 248], 0.25) };
            if was == 0.0 {
                // How far up the way is free, over the higher end of it.
                let mid = (c.from + feet) * 0.5 / PX;
                let top = c.from.y.min(feet.y) / PX;
                let free = (1..12).take_while(|d| !w.solid(mid.x as i32, top as i32 - d)).count();
                c.roof = if free == 11 { f32::MAX } else { free as f32 * PX };
            }
            if hits(c.heave().max(DT)) && c.how != How::Hop {
                let n = 16 + (c.long * 0.9) as u32;
                self.burst(c.from / PX, drop, n, 7.5 + c.long * 0.08, glow, 3.2);
                self.life.cues.push((Cue::Leap, c.from / PX, c.seed));
            }
            // Water runs off it all the way, and flies when it lands.
            let (mid, _) = c.flight(feet);
            if c.t > c.heave() && c.t < c.fly() && c.how != How::Hop {
                let side = (self.rng.range(-0.5, 0.5), self.rng.range(-0.3, 0.3));
                let at = (mid + vec2(side.0, side.1) * c.long * 0.7) / PX;
                self.mote(at, vec2(side.0 * 2.0, -0.6), 0.6, drop, glow, 22.0);
            }
            let (old, u) = (was - c.fly(), c.t - c.fly());
            if hits(c.fly()) {
                c.stood = Some(pos);
                if c.size > 0 {
                    self.burst(mid / PX, drop, 10 + 8 * u32::from(c.size), 2.5, glow, 4.0);
                }
            }
            if c.cut.is_none() {
                for k in c.keys.iter().filter(|k| old < k.t && k.t <= u) {
                    self.life.cues.extend(k.cue.map(|q| (q, pos, c.seed)));
                    if k.cue == Some(Cue::Slap) && k.t > 0.0 {
                        let at = pos + vec2(k.fish.mid.x * c.side(feet), k.fish.mid.y) / PX;
                        self.burst(at, drop, 5, 2.0, glow, 3.0);
                    }
                }
            }
            // Walking off or swinging something: they have no hands for it any more.
            if c.stood.is_some_and(|p| p.distance(pos) > 0.4) || blow < u {
                c.stop();
            }
        }
        all.retain(|c| !c.over() && self.fig(c.who).is_some());
        self.life.catches = all;
    }

    /// They have taken up something else: the fish goes into the pack.
    pub(super) fn drop_catch(&mut self, who: u32) {
        for c in self.life.catches.iter_mut().filter(|c| c.who == who) {
            c.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAYS: [How; 8] =
        [How::Hop, How::Arms, How::Slap, How::Slip, How::Hat, How::Over, How::Seat, How::Flat];

    /// Where the middle of the fish is on the screen, for a catcher whose feet are at `feet`.
    fn middle(a: &Act, feet: Vec2) -> Option<Vec2> {
        let Prop::Catch(h) = a.more.prop else { return None };
        let mid = h.swim.at - Vec2::from_angle(h.swim.nose) * h.swim.long * 0.5;
        if h.flies.is_some() {
            return Some(mid);
        }
        let dir = f32::from(a.face_to.unwrap_or(1)) * if a.turn { -1.0 } else { 1.0 };
        let p = a.pose.unwrap_or(STAND);
        Some(feet + Vec2::from_angle(p.tilt * dir).rotate(vec2(mid.x * dir, mid.y * p.squash)))
    }

    /// From the water to the pack in one unbroken way, whatever becomes of the two, on either side, and never
    /// for long. A little one takes no time worth speaking of.
    #[test]
    fn a_catch_never_jumps_and_never_lasts() {
        let feet = vec2(1600.0, 800.0);
        let mut longest = 0.0f32;
        for how in WAYS {
            for seed in 0..12 {
                for (side, size) in [(1.0, 1), (-1.0, 1), (1.0, 2)] {
                    let size = if how == How::Hop { 0 } else { size };
                    let from = feet + vec2(side * 58.0, 12.0);
                    let kg = [1.0, 5.0, 12.0][usize::from(size)];
                    let n = Tale { who: 1, it: item::MUDCAT, kg, size, best: false, how, seed };
                    let mut c = Catch::new(from / PX, &n);
                    let mut was: Option<Vec2> = None;
                    let mut turned = false;
                    let mut done = None;
                    while !c.over() {
                        let a = c.act(feet, c.t);
                        let now = a.as_ref().and_then(|a| middle(a, feet));
                        let flips = a.as_ref().is_some_and(|a| a.turn != turned);
                        turned = a.as_ref().is_some_and(|a| a.turn);
                        if let Some(Prop::Catch(h)) = a.as_ref().map(|a| a.more.prop)
                            && h.flies.is_none()
                        {
                            assert_eq!(
                                h.swim.bounds.map(|b| b[3]),
                                Some(feet.y),
                                "{how:?}: it knows the ground"
                            );
                        }
                        if let (Some(p), Some(q)) = (was, now) {
                            let d = p.distance(q);
                            assert!(
                                d < 9.0,
                                "{how:?} seed {seed}, {:.2} s: {d} pixels at once, flips {flips}",
                                c.t
                            );
                        }
                        if c.t < 0.05 {
                            let p = now.expect("it is seen from the first moment");
                            assert!((p.x - from.x).abs() < 10.0, "{how:?} begins at the water: {p}");
                        }
                        if a.is_none() && done.is_none() {
                            done = Some(c.t);
                        }
                        was = now;
                        c.t += DT;
                    }
                    let done = done.expect("their hands are free again before the plate goes");
                    longest = longest.max(done);
                    let most = if size == 0 { 1.1 } else { 8.0 };
                    assert!(done < most, "{how:?} seed {seed}: {done} s");
                }
            }
        }
        println!("the longest takes {longest:.1} s");
    }

    /// Two that end the same way are still not the same.
    #[test]
    fn the_same_ending_differs_by_its_seed() {
        for how in WAYS.into_iter().filter(|h| *h != How::Hop) {
            let shape = |seed: u32| {
                let n = Tale { who: 1, it: item::TROUT, kg: 3.0, size: 1, best: false, how, seed };
                let c = Catch::new(vec2(60.0, 50.0), &n);
                (c.keys.len(), (c.len() * 10.0) as i32)
            };
            let all: std::collections::BTreeSet<_> = (0..24).map(shape).collect();
            assert!(all.len() >= 8, "{how:?}: {all:?}");
        }
    }
}
