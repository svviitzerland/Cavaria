//! Sand and ash as the wind heaps them up: crests with a sharp edge, sand that slides down from them on both sides, and
//! ripples.

use super::W;
use super::base::{Field, Noise, Rgb, lerp, mix, rgb, smooth};
use super::brush::Dab;
use super::relief::Spot;
use super::tree::Dice;
use std::f32::consts::{PI, TAU};

// ---------------- How it is heaped up ----------------

/// A crest that runs through these places (right, back, height), and how steep the sand lies to its left and to its right,
/// seen from its first place to its last.
pub struct Crest {
    pub line: Vec<[f32; 3]>,
    pub left: f32,
    pub right: f32,
}

/// Which way the wind blows: 1 to the east, -1 to the west. The side it blows up is gentle, behind the crest sand slides.
#[derive(Clone, Copy)]
pub struct Wind(pub f32);
impl Wind {
    /// How steep sand lies on the west and on the east side of a crest that runs away from us.
    fn sides(self, dice: &mut Dice) -> (f32, f32) {
        let (up, down) = (dice.from(0.34, 0.46), dice.from(0.54, 0.66));
        if self.0 > 0.0 { (up, down) } else { (down, up) }
    }
}

/// How many times deeper the land is than the strip it is painted on. Far away the depth hardly shows, so a strip holds only
/// a part of it, and sand has to come down to the ground before the strip ends in front.
pub const SQUEEZE: [f32; 5] = [4.2, 2.8, 1.9, 1.0, 1.0];

/// How a crest runs down from its top: how far it swings from side to side (share of its length), and how long it stays high.
struct Run {
    swing: (f32, f32),
    slack: (f32, f32),
}
/// One that runs across the land, a spur that comes down from a long crest, and the great spur of a star dune: it stands out
/// far enough to part the whole dune into a side in the light and a side in the shade.
const ACROSS: Run = Run { swing: (0.07, 0.13), slack: (0.85, 1.30) };
const SPUR: Run = Run { swing: (0.10, 0.17), slack: (0.90, 1.45) };
const GREAT: Run = Run { swing: (0.13, 0.22), slack: (1.05, 1.35) };

/// A crest from the top `at` over a distance `to`, in curves, down to the height `low`.
fn arm(at: [f32; 3], to: (f32, f32), low: f32, run: &Run, sides: (f32, f32), dice: &mut Dice) -> Crest {
    const STEPS: usize = 20;
    let long = (to.0 * to.0 + to.1 * to.1).sqrt().max(1.0);
    let (ux, uz) = (to.0 / long, to.1 / long);
    let (turns, start, wide) =
        (dice.from(0.55, 1.15), dice.from(0.0, TAU), long * dice.from(run.swing.0, run.swing.1));
    let (slack, dip) = (dice.from(run.slack.0, run.slack.1), dice.from(-0.05, 0.07));
    let one = |k: usize| {
        let t = k as f32 / STEPS as f32;
        let side = wide * ((t * turns * TAU + start).sin() - start.sin()) * smooth(0.0, 0.45, t);
        let high = lerp(at[2], low, t.powf(slack)) - dip * at[2] * (t * TAU).sin();
        [at[0] + ux * long * t - uz * side, at[1] + uz * long * t + ux * side, high]
    };
    Crest { line: (0..=STEPS).map(one).collect(), left: sides.0, right: sides.1 }
}

/// A great dune with its top at `x`, `z`: a crest runs down to each side, one or two come towards us, and between them its
/// faces lie in the light or in the shade.
pub fn star(
    wind: Wind,
    squeeze: f32,
    (x, z): (f32, f32),
    high: f32,
    reach: f32,
    dice: &mut Dice,
) -> Vec<Crest> {
    let top = [x, z, high];
    let mut all = Vec::new();
    for side in [-1.0, 1.0] {
        let (far, back) = (reach * dice.from(0.75, 1.25), dice.from(-0.16, 0.12));
        // Sand lies no steeper than this, but its face has to come down to the ground before the land ends.
        let front = dice.from(0.50, 0.62).max(high / (z * squeeze * (1.0 - BOW)));
        let behind = dice.from(0.50, 0.62);
        let sides = if side > 0.0 { (behind, front) } else { (front, behind) };
        let mut crest =
            arm(top, (side * far, back * far), high * dice.from(0.02, 0.16), &ACROSS, sides, dice);
        // Where it bends towards us it stays so far back that its face still reaches the ground.
        for p in &mut crest.line {
            p[1] = p[1].max(p[2] / (front * squeeze * (1.0 - BOW)) + 3.0);
        }
        all.push(crest);
    }
    let sides = wind.sides(dice);
    let lean = wind.0 * dice.from(0.10, 0.75);
    // It comes towards us, so the west is on its right hand.
    all.push(arm(top, (lean * z, -z * 0.98), high * dice.from(0.0, 0.10), &GREAT, (sides.1, sides.0), dice));
    if dice.roll() < 0.45 && squeeze > 1.0 {
        // A second one leaves the crest further down. Close to us two of them side by side would look like a road.
        let side = usize::from(dice.roll() >= 0.5);
        let from = all[side].line[dice.from(5.0, 9.0) as usize];
        let sides = wind.sides(dice);
        all.push(arm(from, (dice.swing() * z * 0.6, -z), 0.0, &GREAT, (sides.1, sides.0), dice));
    }
    all
}

/// A long crest across the land: sharp tops at uneven steps, saddles that hang between them, and from most tops a spur that
/// runs out to us in a curve.
pub fn wave(
    wind: Wind,
    squeeze: f32,
    (x, z): (f32, f32),
    long: f32,
    high: f32,
    swing: f32,
    dice: &mut Dice,
) -> Vec<Crest> {
    const STEP: f32 = 13.0;
    let mut tops = vec![(0.0, 0.0)];
    let mut at = dice.from(90.0, 200.0);
    while at < long - 80.0 {
        tops.push((at, high * dice.from(0.58, 1.0)));
        at += dice.from(high * 1.9, high * 4.6 + 60.0);
    }
    tops.push((long, 0.0));
    let (sag, turn, lean) = (dice.from(0.20, 0.42), dice.from(0.0, TAU), dice.from(-0.12, 0.12));
    let mut line = Vec::new();
    for (k, ab) in tops.windows(2).enumerate() {
        let ((a, ha), (b, hb)) = (ab[0], ab[1]);
        let n = ((b - a) / STEP).ceil().max(2.0) as usize;
        for j in 0..n {
            let t = j as f32 / n as f32;
            let way = lerp(a, b, t);
            let bend = ((k as f32 + t) * PI * 0.9 + turn + 0.4 * wind.0 * (t * TAU).sin()).sin();
            line.push([
                x + way - long * 0.5,
                z + swing * bend + lean * (way - long * 0.5) * 0.3,
                lerp(ha, hb, t) * (1.0 - sag * 4.0 * t * (1.0 - t)),
            ]);
        }
    }
    line.push([x + long * 0.5, z, 0.0]);
    let mut all = Vec::new();
    for k in 1..line.len() - 1 {
        if line[k][2] > line[k - 1][2] && line[k][2] >= line[k + 1][2] && dice.roll() < 0.85 {
            let sides = wind.sides(dice);
            let to = (wind.0 * dice.from(-0.2, 1.1) * line[k][1], -line[k][1] * dice.from(0.7, 1.0));
            all.push(arm(line[k], to, 0.0, &SPUR, (sides.1, sides.0), dice));
        }
    }
    let (behind, front) = (dice.from(0.46, 0.58), dice.from(0.46, 0.62));
    // The face of a row that stands far in front is as steep as it must be to end before the land does.
    let front =
        line.iter().map(|p| p[2] / ((p[1] - 3.0).max(12.0) * squeeze * (1.0 - BOW))).fold(front, f32::max);
    all.push(Crest { line, left: behind, right: front });
    all
}

/// How hollow the faces of a dune are: steep under the crest, gentle at the foot.
const BOW: f32 = 0.30;

/// Heaped sand: how high it lies, for every place how far along its crest it came down from, and how thick it is there.
pub struct Heap {
    pub high: Field,
    pub along: Field,
    pub thick: Field,
    /// How far to the west (less than 0) or to the east of its crest a place lies. `FAR` where no crest is near, and on the
    /// faces of crests that run across the land: they look to us with their whole length.
    pub edge: Field,
}
pub const FAR: f32 = 99.0;
/// Lets sand slide down from all crests onto the land `base`. `toe` is how softly it runs out into the plain.
pub fn heap(crests: &[Crest], deep: usize, squeeze: f32, toe: f32, base: impl Fn(f32, f32) -> f32) -> Heap {
    // So far under the plain a slope goes on, for a soft foot.
    let low = -1.6 * toe;
    let mut high = Field::new(2, deep, |_, _| low);
    let (mut along, mut edge, mut off) = (high.map(|_| 0.0), high.map(|_| FAR), high.map(|_| 0.0));
    let (w, d) = (high.w as i32, high.d as i32);
    for (n, c) in crests.iter().enumerate() {
        let mut way = n as f32 * 977.0;
        let gentle = c.left.min(c.right) * (1.0 - BOW);
        for ab in c.line.windows(2) {
            let ([ax, az, ah], [bx, bz, bh]) = (ab[0], ab[1]);
            let (dx, dz) = (bx - ax, (bz - az) * squeeze);
            let long = (dx * dx + dz * dz).sqrt().max(1e-3);
            let reach = (ah.max(bh).max(0.0) - low / (1.0 - BOW)) / gentle;
            let (x0, x1) = (((ax.min(bx) - reach) * 0.5) as i32, ((ax.max(bx) + reach) * 0.5) as i32);
            let back = reach / squeeze;
            let (z0, z1) = (
                (((az.min(bz) - back) * 0.5) as i32).max(0),
                (((az.max(bz) + back) * 0.5) as i32).min(d - 1),
            );
            for z in z0..=z1 {
                let pz = (z as f32 * 2.0 - az) * squeeze;
                for x in x0..=x1.min(x0 + w - 1) {
                    let px = x as f32 * 2.0 - ax;
                    let whole = (px * dx + pz * dz) / (long * long);
                    let t = whole.clamp(0.0, 1.0);
                    let (qx, qz) = (px - dx * t, pz - dz * t);
                    // A crest that runs between two rows of cells must not lose its top.
                    let qz = qz.signum() * (qz.abs() - (squeeze - 1.0)).max(0.0);
                    let far = (qx * qx + qz * qz).sqrt();
                    // 1 on the left, -1 on the right, in between beyond the ends of the crest.
                    let side = (dx * qz - dz * qx) / (long * far.max(1e-3));
                    let v = slid(ah + (bh - ah) * t, far * lerp(c.right, c.left, 0.5 + 0.5 * side));
                    let i = (z * w + x.rem_euclid(w)) as usize;
                    if v > high.v[i] {
                        high.v[i] = v;
                        // Round a bend it counts on, or the sand below the bend would be one even stripe.
                        (along.v[i], off.v[i]) = (way + long * whole.clamp(-4.0, 5.0), far);
                        let turned = (qx.abs() / far.max(1e-3) - 0.36) / 0.64;
                        edge.v[i] = (qx.signum() * far / turned.max(1e-3)).clamp(-FAR, FAR);
                    }
                }
            }
            way += long;
        }
    }
    // A crest is a chain of short straight pieces. Away from it the slopes know nothing of that: they lie smooth.
    let soft = high.blur(9);
    for ((v, s), far) in high.v.iter_mut().zip(&soft.v).zip(&off.v) {
        *v = lerp(*v, *s, smooth(12.0, 42.0, *far));
    }
    let rest = 0.5 * (low + (low * low + toe * toe).sqrt());
    let thick = high.map(|v| 0.5 * (v + (v * v + toe * toe).sqrt()) - rest);
    let mut high = thick.clone();
    high.shape(|x, z, v| v + base(x, z));
    Heap { high, along, thick, edge }
}
/// Height of sand that slid down from `top` and would have fallen by `fall` on an even slope.
fn slid(top: f32, fall: f32) -> f32 {
    let foot = top.max(0.0) / (1.0 - BOW);
    if fall < foot {
        top - fall / (1.0 + BOW * fall / top)
    } else {
        top.min(0.0) - (fall - foot) * (1.0 - BOW) * (1.0 - BOW)
    }
}

// ---------------- How it is painted ----------------

/// The colours of sand or ash: where it is thin and old, and where it was blown up fresh.
#[derive(Clone, Copy)]
pub struct Hue {
    pub deep: Rgb,
    pub pale: Rgb,
}
impl Hue {
    pub fn towards(self, o: Self, t: f32) -> Self {
        Self { deep: mix(self.deep, o.deep, t), pale: mix(self.pale, o.pale, t) }
    }
}

/// The shade on the side of a dune that turns away from the wind.
const LEE: Rgb = rgb(112, 82, 104);

/// How a stretch of sand looks: its colours, the wind that heaped it up, how strong its ripples are, how far they are apart
/// in front, how much of the light the shade keeps.
#[derive(Clone, Copy)]
pub struct Look {
    pub hue: Hue,
    pub wind: Wind,
    pub ripple: f32,
    pub step: f32,
    pub shade: f32,
    pub seed: u32,
}
impl Look {
    /// The sand at a place. `along` is where on the crest it slid down from.
    pub fn touch(&self, s: &Spot, along: f32) -> Dab {
        let n = |across: i32, tall: f32, k: u32| Noise::new(across, tall, self.seed.wrapping_add(k));
        // The side that turns away from the wind is steeper and coarser. It keeps a breath of violet even at noon.
        let long = (s.fall.0 * s.fall.0 + s.fall.1 * s.fall.1).sqrt().max(1e-3);
        let lee = smooth(0.03, 0.70, self.wind.0 * s.fall.0 / long) * smooth(0.10, 0.32, s.steep);
        let steep = smooth(0.24, 0.50, s.steep) * lerp(0.45, 1.0, lee);
        // On the steep side sand slides down in tongues, on the gentle one the wind draws lines across the slope.
        let tongue = n(420, 130.0, 1).rough(along.rem_euclid(W as f32), s.high + 0.4 * s.z, 2);
        let lines = {
            let bend = n(26, 40.0, 2).rough(s.x, s.z, 2) * 2.6 + n(90, 14.0, 3).at(s.x, s.z) * 0.6;
            ((s.z * 0.8 + s.high * 1.6) / self.step + bend) * TAU
        };
        let lines = lines.sin() * smooth(-0.35, 0.25, n(17, 60.0, 4).rough(s.x, s.z, 2));
        let broad = n(12, 70.0, 5).rough(s.x, s.z + s.high, 2);
        // Over the great slopes run long soft waves, each many ripples wide.
        let wave = ((s.z * 0.5 + s.high) / (self.step * 1.9)
            + 1.7 * n(15, 60.0, 6).rough(s.x, s.z + 0.5 * s.high, 2))
            * TAU;
        let wave = wave.sin() * smooth(6.0, 22.0, s.high) * smooth(-0.34, 0.10, broad);
        let rough = self.ripple * (lerp(lines, tongue * 1.2, steep) + lerp(1.5, 0.4, lee) * wave);
        let own = mix(
            self.hue.deep,
            self.hue.pale,
            (0.5 + 0.55 * broad + 0.55 * s.open + 0.5 * rough).clamp(0.0, 1.0),
        );
        let own = mix(own, self.shaded(), 0.54 * lee);
        let on = |v: f32| (self.shade + (1.0 - self.shade) * v + rough * lerp(0.35, 1.0, v)).clamp(0.0, 1.0);
        Dab { own, west: on(s.west), east: on(s.east), snow: 0.0, leaf: 0.0 }
    }
    /// Sand on the side that turns away from the wind.
    fn shaded(&self) -> Rgb {
        let light = |c: Rgb| 0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2];
        let k = 0.62 * light(self.hue.deep) / light(LEE);
        mix(self.hue.deep, LEE.map(|v| v * k), 0.42)
    }
    /// Sand close to a crest that comes towards us, `off` to the west or to the east of it. The brush leaves such a crest
    /// ragged, but the wind makes it as sharp as a knife: light and shade are strongest where they meet. `k` is how much
    /// of that is seen here.
    pub fn hone(&self, d: &mut Dab, off: f32, k: f32) {
        let (west, east) = if off < 0.0 { (0.90, 0.20) } else { (0.20, 0.90) };
        d.west = lerp(d.west, west, 0.75 * k);
        d.east = lerp(d.east, east, 0.75 * k);
        d.own = if off * self.wind.0 > 0.0 {
            mix(d.own, self.shaded(), 0.65 * k)
        } else {
            mix(d.own, self.hue.pale.map(|v| v * 1.05), 0.60 * k)
        };
    }
    /// Which way the brush goes: down the steep sides, level on the flat.
    pub fn way(s: &Spot) -> (f32, f32) {
        let steep = smooth(0.10, 0.34, s.steep);
        let long = (s.fall.0 * s.fall.0 + s.fall.1 * s.fall.1).sqrt().max(1e-3);
        let (x, y) = (s.fall.0 / long, s.fall.1 / long);
        let x = if x.abs() < 0.05 { 0.05 } else { x };
        (lerp(x.signum(), x, steep), y * steep)
    }
}
