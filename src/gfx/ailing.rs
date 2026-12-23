//! Illness anyone can see. Every cause has a bearing of its own, kept all day long, standing,
//! walking and sitting: arms round oneself and shaking, doubled over, stooped above a cough,
//! limping on a stick, staring at nothing, dragging the feet. So nobody has to read who is ill,
//! and roughly how. The signs now and then (`signs` in ails.ron) come on top (acts.rs).
use super::acts::{More, Prop, droop_and_catch, own, shake};
use super::anim::{Act, Ctx, Face};
use super::arrive::{Pose, STAND, arc, smooth};
use super::atlas::Atlas;
use super::renderer::{Batch, Look};
use super::scene::Rig;
use crate::sim::ails::{Cause, Ill, SHOWS};
use glam::{Vec2, vec2};

/// Arms held against the body. They have no elbows, so they are drawn across it instead.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fold {
    /// Round oneself, a hand on each shoulder, rubbing up and down by this much.
    Chest(f32),
    /// Both on the belly.
    Belly,
    /// One hand on the heart, the other arm left as it is.
    Heart,
}
impl Fold {
    /// Where the far and the near arm begin and how they are turned, in rig space.
    pub(super) fn arms(self) -> [Option<(Vec2, f32)>; 2] {
        match self {
            Fold::Chest(rub) => [Some((vec2(3.6, -6.8 + rub), 2.05)), Some((vec2(-3.4, -8.2 - rub), -1.72))],
            Fold::Belly => [Some((vec2(3.7, -8.0), 1.2)), Some((vec2(-3.3, -8.4), -1.12))],
            Fold::Heart => [None, Some((vec2(-3.0, -7.6), -2.0))],
        }
    }
}

/// How plainly an illness shows in the bearing, 0..1: enough at the first sign, all of it by the
/// time they should be in bed.
pub(super) fn strength(ill: &Ill) -> f32 {
    0.55 + 0.45 * smooth(f32::from(ill.sev.saturating_sub(SHOWS)) / 35.0)
}

/// Everyone's own clock, so that no two ill people do the same at once.
fn clock(time: f32, id: u32) -> f32 {
    time * (0.9 + own(id, 61) * 0.2) + own(id, 62) * 60.0
}
/// Seconds between two fits of coughing, and how long one lasts: three coughs.
const FITS: f32 = 4.4;
const FIT: f32 = 1.44;
/// How hard they cough right now, 0..1. None while they get their breath.
fn cough(t: f32) -> Option<f32> {
    let t = t % FITS;
    (t < FIT).then(|| arc(t % (FIT / 3.0), 0.27))
}
/// A cramp that comes and goes.
fn cramp(t: f32) -> f32 {
    arc(t % 3.9 - 0.5, 1.4)
}

/// Carries `a` the way somebody ill does. `k` is how plainly, and `idle` whether they do nothing
/// that needs a pose of its own.
pub(super) fn bear(a: &mut Act, (cause, k): (Cause, f32), c: &Ctx, idle: bool) {
    let seat = a.pose.filter(|p| p.sink > 4.0 && p.limbs > 0.5);
    let blinks = a.face == Face::Shut && cause != Cause::Hush;
    if !idle && seat.is_none() {
        // At work or cheering all the same: only the head hangs.
        if let Some(p) = &mut a.pose {
            p.nod += 0.16 * k;
        }
        return;
    }
    // Something on the shoulder or at the mouth keeps its hand.
    let free = a.arms.is_none() && a.load.is_none();
    let t = clock(c.time, c.id);
    let wave = |rate: f32| (t * rate).sin();
    // The steps they would take in good health, each foot by a part of its own.
    let (s, m) = (c.walk.sin(), if c.moving { a.more.gait * 0.8 } else { 0.0 });
    let walk = |far: f32, near: f32| [-s * m * far, s * m * near];
    let more = &mut a.more;
    let p = match cause {
        Cause::Cold => {
            // Arms round themselves, knees together, shaking in long waves.
            let shakes = (t * 0.34).fract() < 0.78;
            a.jitter = if shakes { shake(t, 0.3 + 0.35 * k) } else { 0.0 };
            a.face = if shakes { Face::Sad } else { Face::Shut };
            more.fold = Some(Fold::Chest(wave(7.0) * 0.5));
            Pose { bend: 0.3 * k, sink: 1.1 * k, nod: 0.12 * k, legs: walk(0.55, 0.55), ..STAND }
        }
        Cause::Food => {
            // Doubled over, and further down with every cramp.
            let hurts = cramp(t);
            a.face = if hurts > 0.3 { Face::Pain } else { Face::Sad };
            a.jitter = if hurts > 0.6 { shake(t, 0.35) } else { 0.0 };
            more.fold = Some(Fold::Belly);
            let [far, near] = walk(0.5, 0.5);
            Pose {
                bend: (0.68 + 0.26 * hurts) * k,
                sink: (1.2 + 1.5 * hurts) * k,
                legs: [far + 0.22 * k, near - 0.3 * k],
                nod: -0.2 * k,
                ..STAND
            }
        }
        Cause::Spores => {
            // A hand on the chest, until a fit throws them forward.
            let fit = cough(t);
            let kick = fit.unwrap_or(0.0);
            a.face = if fit.is_some() { Face::Shut } else { Face::Sad };
            a.jitter = if kick > 0.5 { 0.6 } else { 0.0 };
            if fit.is_none() {
                more.fold = Some(Fold::Heart);
            } else {
                more.busy = true;
                more.talk = kick > 0.35;
            }
            Pose {
                arms: [0.15 + 0.5 * kick, -2.2],
                bend: 0.34 * k + 0.4 * kick,
                sink: 0.5 * k + kick,
                legs: walk(0.7, 0.7),
                nod: 0.06 + 0.12 * kick,
                ..STAND
            }
        }
        Cause::Wound => {
            // On a stick. The good leg strides, the bad one is dragged after it and gives way as
            // soon as it has to carry.
            let gives = if c.moving { c.walk.cos().max(0.0) } else { 0.0 };
            let ahead = if c.moving { 9.0 - 2.6 * s } else { 10.0 };
            let up = if c.moving { (-c.walk.cos()).max(0.0) * 1.6 } else { 0.0 };
            a.face = if gives > 0.4 { Face::Pain } else { Face::Sad };
            if free && seat.is_none() {
                more.prop = Prop::Stick(ahead, up);
                more.busy = true;
            }
            let [far, near] = walk(1.25, 0.45);
            Pose {
                arms: [0.15 + s * m * 0.3, -1.15 - 0.05 * ahead],
                bend: (0.14 + 0.2 * gives) * k,
                sink: (0.5 + 2.0 * gives) * k,
                legs: [far + 0.05, near - if c.moving { 0.1 } else { 0.42 * k }],
                nod: 0.06 + 0.14 * gives,
                ..STAND
            }
        }
        Cause::Hush => {
            // Like a post, arms hanging, eyes wide open and never a blink.
            a.face = Face::Big;
            Pose {
                arms: [0.05, -0.03],
                tilt: 0.04 * wave(0.7) * k,
                legs: walk(0.55, 0.55),
                nod: (-0.1 + 0.05 * wave(0.43)) * k,
                ..STAND
            }
        }
        Cause::Worn => {
            // Everything hangs. The feet hardly leave the ground, the head goes down and down and
            // comes up with a start.
            let nods = droop_and_catch(t, 4.6);
            if k > 0.5 && nods > 0.3 {
                a.face = Face::Shut;
            }
            let bend = (0.34 + 0.16 * nods) * k;
            let hang = 0.08 * wave(1.3) + if c.moving { 0.16 * (c.walk - 0.7).sin() } else { 0.0 };
            Pose {
                arms: [hang - bend, hang - bend - 0.08],
                bend,
                sink: (0.8 + 0.7 * nods) * k,
                tilt: 0.05 * wave(0.8) * k,
                legs: walk(1.0 - 0.5 * k, 1.0 - 0.5 * k),
                nod: (0.14 + 0.26 * nods) * k,
                ..STAND
            }
        }
    };
    if blinks {
        a.face = Face::Shut;
    }
    if !free {
        more.fold = None;
    }
    more.busy |= more.fold.is_some();
    a.pose = Some(match seat {
        Some(q) => Pose { sink: q.sink, legs: q.legs, lean: q.lean, bend: p.bend * 0.6, ..p },
        None => p,
    });
}

/// What an illness leaves in the air about somebody all the time. `brow` is where their head is,
/// in pixels of the world. The cold has its scarf and a wound its dressing instead.
pub(super) fn about(
    out: &mut Batch,
    at: &Atlas,
    cause: Cause,
    (brow, dir): (Vec2, f32),
    (time, id): (f32, u32),
) {
    let t = clock(time, id);
    // Four dots together: the least that reads at normal zoom.
    let mut blob = |p: Vec2, c: [u8; 3]| {
        let p = (brow + vec2(p.x * dir, p.y)).floor();
        out.rect(at.white, p.x, p.y, 2.0, 2.0, Look::tint(c));
    };
    match cause {
        Cause::Cold | Cause::Wound => {}
        Cause::Spores => {
            // Thrown out with every cough, then drifting up.
            let since = t % FITS;
            for i in 0..5 {
                let u = (since - i as f32 * (FIT / 3.0) * 0.55 - 0.1) / 1.9;
                if (0.0..1.0).contains(&u) {
                    let out = 1.0 - (1.0 - u).powi(3);
                    let p =
                        vec2(6.0 + out * (6.0 + i as f32 * 1.7), 2.0 - u * u * 9.0 + (i % 3) as f32 * 1.6);
                    blob(p, if i % 2 == 0 { [130, 236, 150] } else { [92, 188, 124] });
                }
            }
        }
        Cause::Food => {
            // Bubbles that rise from the belly past the face.
            for i in 0..3 {
                let u = (t * 0.42 + i as f32 / 3.0).fract();
                let p = vec2(6.0 + (u * 9.0 + i as f32).sin() * 1.8, 7.0 - u * 15.0);
                if u < 0.85 {
                    blob(p, [[176, 214, 96], [120, 164, 70], [204, 226, 130]][i]);
                }
            }
        }
        Cause::Hush => {
            // Three dots, one after the other, and nothing after them.
            for i in 0..3 {
                if t * 1.4 % 4.0 > i as f32 {
                    blob(vec2(-4.0 + i as f32 * 4.0, -13.0), [214, 214, 240]);
                }
            }
        }
        Cause::Worn => {
            // Small stars going round a head that is not quite there.
            for i in 0..3 {
                let a = t * 2.4 + i as f32 * 2.1;
                let p = vec2(a.cos() * 8.0, -8.0 + a.sin() * 2.2);
                blob(p, if i == 0 { [255, 240, 170] } else { [214, 196, 236] });
            }
        }
    }
}

/// The dressing round a bad leg that hangs from `hip` at an angle, and what has come through it
/// when it goes badly.
pub(super) fn dressing(r: &mut Rig, at: &Atlas, hip: Vec2, leg: f32, sev: f32) {
    for y in 0..2 {
        for x in -2i32..=1 {
            let c = match (x, y) {
                (0, 0) if sev > 0.4 => [206, 84, 74],
                (-2, _) | (_, 1) => [206, 200, 188],
                _ => [252, 248, 238],
            };
            r.dot(at.white, hip + Vec2::from_angle(leg).rotate(vec2(x as f32, 1.0 + y as f32)), c);
        }
    }
}

/// A walking stick from the hand at `hand` to the ground at `foot`, both in pixels of the world.
pub(super) fn stick(out: &mut Batch, at: &Atlas, hand: Vec2, foot: Vec2) {
    let up = (hand - foot).normalize_or_zero();
    let (top, n) = (hand + up * 3.0, ((hand - foot).length() + 3.0).ceil().max(1.0));
    let mut dot = |p: Vec2, w: f32, c: [u8; 3]| {
        out.rect(at.white, p.x.floor(), p.y.floor(), w, 1.0, Look::tint(c));
    };
    // Its dark rim first, then the wood, with a bar across the top to lean on.
    let (rim, wood) = ([34, 22, 34], [222, 176, 114]);
    let along = |i: i32| foot.lerp(top, i as f32 / n);
    (0..=n as i32).for_each(|i| dot(along(i) - vec2(1.0, 0.0), 4.0, rim));
    (-1..=2).for_each(|y| dot(top + vec2(-3.0, y as f32 - 1.0), 7.0, rim));
    (0..=n as i32).for_each(|i| dot(along(i), 2.0, wood));
    dot(top - vec2(2.0, 1.0), 5.0, [240, 202, 142]);
    dot(top - vec2(2.0, 0.0), 5.0, wood);
}

/// The colours that go out of somebody the Hush has touched, 0..1.
pub(super) fn faded(m: &More) -> f32 {
    m.ail.filter(|a| a.0 == Cause::Hush).map_or(0.0, |a| (0.3 + a.1 * 0.5).min(0.6))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::kin::Task;

    const ALL: [Cause; 6] = [Cause::Cold, Cause::Food, Cause::Spores, Cause::Wound, Cause::Hush, Cause::Worn];

    fn ctx(id: u32, time: f32, moving: bool) -> Ctx {
        Ctx {
            time,
            id,
            moving,
            ground: true,
            wet: false,
            climbing: false,
            vel: Vec2::ZERO,
            walk: time * 6.0,
            task: if moving { Task::Walk } else { Task::Idle },
            asleep: false,
            downed: false,
            striking: false,
            load: None,
        }
    }
    /// What the eye takes in of somebody: how far they are bent and sunk, where the hands are and
    /// how far the feet go, over a while.
    fn bearing(cause: Cause, sev: u8, moving: bool) -> [f32; 6] {
        let k = strength(&Ill { sev, ..Default::default() });
        let mut sum = [0.0; 6];
        for n in 0..300 {
            let mut a = Act::default();
            a.more.gait = 1.0;
            bear(&mut a, (cause, k), &ctx(n / 60, n as f32 / 20.0, moving), true);
            let p = a.pose.unwrap();
            let hands = match a.more.fold {
                Some(Fold::Chest(_)) => 1.0,
                Some(Fold::Belly) => 2.0,
                Some(Fold::Heart) => 3.0,
                None => 0.0,
            };
            let stick = f32::from(u8::from(matches!(a.more.prop, Prop::Stick(..))));
            let strides = p.legs[0].abs() + p.legs[1].abs();
            for (s, v) in sum.iter_mut().zip([p.bend, p.sink * 0.2, hands, stick, strides, a.jitter.abs()]) {
                *s += v / 300.0;
            }
        }
        sum
    }

    /// Whoever is ill can be told from anybody well, and the six from each other, by the bearing
    /// alone, from the first day it shows.
    #[test]
    fn each_illness_has_a_bearing_of_its_own() {
        for moving in [false, true] {
            for sev in [SHOWS, 60] {
                let all = ALL.map(|c| bearing(c, sev, moving));
                for (i, a) in all.iter().enumerate() {
                    for (j, b) in all.iter().enumerate().skip(i + 1) {
                        let far: f32 = a.iter().zip(b).map(|(a, b)| (a - b).abs()).sum();
                        assert!(far > 0.25, "{:?} and {:?} look alike: {far}", ALL[i], ALL[j]);
                    }
                }
            }
        }
        // Nobody jumps from one stance to another.
        for cause in ALL {
            let at = |n: u32| {
                let mut a = Act::default();
                bear(&mut a, (cause, 1.0), &ctx(3, n as f32 / 60.0, false), true);
                a.pose.unwrap()
            };
            for n in 1..1200 {
                let (a, b) = (at(n - 1), at(n));
                let step = (a.bend - b.bend).abs().max((a.sink - b.sink).abs() * 0.2);
                assert!(step < 0.17, "{cause:?} jerks by {step} at {n}");
            }
        }
    }
}
