//! The nearest strip: the edge of the wood right behind the play field, at eye level, and the slope below it that one
//! sees from a tower or over a valley.

use super::W;
use super::base::{Field, Noise, Rgb, hash, lerp, mix, rgb, smooth};
use super::brush::{Brush, Canvas, Dab};
use super::floor;
use super::relief::{Ground, Spot, View, apart, pools};
use super::tree::{self, Dice, Sprite};
use super::woods::{BEECH_LEAF, Dress, Kind, Mix, OAK_LEAF, Tint, Tree};
use std::f32::consts::TAU;

/// Trees that stand together: where, over what width, how many, how tall, which kind leads, and how many more stand
/// behind them in the dark of the wood.
pub struct Group {
    pub x: f32,
    pub wide: f32,
    pub many: i32,
    pub tall: (f32, f32),
    pub lead: Kind,
    pub behind: i32,
}
/// A group of boulders: where, how wide and how high the largest is.
pub struct Stone(pub f32, pub f32, pub f32);
/// A brook: where it leaves the wood, and which way it turns first.
pub struct Brook(pub f32, pub f32);

pub struct Edge {
    pub groups: Vec<Group>,
    pub stones: Vec<Stone>,
    /// Fallen trunks: where, how long.
    pub logs: Vec<(f32, f32)>,
    pub brooks: Vec<Brook>,
    pub kinds: Mix,
    pub rock: Rgb,
    pub tint: Tint,
    pub seed: u32,
}
impl Edge {
    /// Clouds lay their shadows on the slope and on what stands there.
    fn cloud(&self, x: f32, z: f32) -> f32 {
        lerp(1.0, pools(x, z, self.seed.wrapping_add(31)), 0.55)
    }
    /// How clearly a trail of deer shows, from 0 to 1. Two of them wind across the slope and lose themselves now and then.
    fn trail(&self, x: f32, z: f32) -> f32 {
        let (bend, worn) = (self.noise(9, 400.0, 521), self.noise(14, 400.0, 522));
        let one = |k: f32| {
            let way = |x: f32| 84.0 + 86.0 * k + 90.0 * bend.rough(x.rem_euclid(W as f32), 300.0 * k, 2);
            let slant = (way(x + 2.0) - way(x - 2.0)) * 0.25;
            let off = (z - way(x)).abs() / (1.0 + slant * slant).sqrt();
            smooth(2.8, 1.0, off) * smooth(-0.15, 0.12, worn.at(x, 300.0 * k))
        };
        one(0.0).max(one(1.0))
    }
    /// Most of the grass and the fern lies under the snow where there is any.
    fn buried(&self, dice: &mut Dice) -> bool {
        self.tint.dress == Dress::Snow && dice.roll() < 0.85
    }
    fn noise(&self, across: i32, tall: f32, k: u32) -> Noise {
        Noise::new(across, tall, self.seed.wrapping_add(k))
    }
    /// How far a place is from the bank of the nearest brook, less than 0 in the water. The brooks leap down from the
    /// wood and wind through the meadow towards us, the wider the nearer.
    fn bank(&self, x: f32, z: f32) -> f32 {
        let bend = smooth(262.0, 170.0, z);
        let one = |Brook(from, turn): &Brook| {
            let path = |z: f32| {
                from + bend * (70.0 * (z / 28.0 + turn).sin() + 14.0 * (z / 11.0 + turn * 2.0).sin())
            };
            let slant = (path(z + 1.0) - path(z - 1.0)) * 0.5;
            apart(path(z), x).abs() / (1.0 + slant * slant).sqrt() - lerp(6.0, 2.2, z / SLOPE as f32)
        };
        self.brooks.iter().map(one).fold(f32::MAX, f32::min)
    }
}

/// How far down the slope the wood reaches: ground from front to back, in art pixels.
const SLOPE: usize = 280;

pub fn paint(e: &Edge) -> Canvas {
    let (roll, small) = (e.noise(13, 90.0, 501), e.noise(44, 34.0, 502));
    let crest = e.noise(17, 400.0, 503);
    let h = Field::new(4, SLOPE, |x, z| {
        let back = smooth(186.0, 268.0, z);
        let bed = 6.0 * (-(e.bank(x, z).clamp(0.0, 90.0) / 9.0).powi(2)).exp();
        46.0 * back + 10.0 * roll.rough(x, z, 2) + 3.6 * small.at(x, z) + 11.0 * back * crest.rough(x, 0.0, 2)
            - bed
    });
    let g = Ground::new(h.finer(), View { foot: super::FOOT, rise: 0.52 }, 1.5, 22.0);
    let trees = stand_of_trees(e);
    let shade = shade_under(e, &trees);
    let mut c = Canvas::new();
    let floor = |s: &Spot| forest_floor(e, s, &shade);
    let b = Brush { step: 2.6, long: 3.2, wide: 1.2, tones: 8.0, seed: e.seed };
    c.ground(&g, b, |s| (1.0, s.fall.0 * 0.3), floor);
    turf(e, &mut c, &g, floor);
    flowers(e, &mut c, &g, &shade, floor);
    for t in &trees {
        let (near, row) = (t.z <= SLOPE as f32, g.row(t.x.rem_euclid(W as f32), t.z.min(SLOPE as f32 - 8.0)));
        let row = if near { row } else { row - (t.z - SLOPE as f32) * 0.05 };
        let green = (hash(t.seed as i32, 1, 5) * 2.0 - 1.0, hash(t.seed as i32, 2, 5) * 2.0 - 1.0);
        // The edge of the wood right behind the play field stands in the sun: under a cloud it would look dull all day.
        let cloud = lerp(
            1.0,
            e.cloud(t.x.rem_euclid(W as f32), t.z),
            if t.z > SLOPE as f32 - 40.0 { 0.4 } else { 1.0 },
        );
        let sprite = t.sprite(e.tint, green.0, green.1).crowded(neighbours(&trees, t));
        c.place(&sprite, (t.x as i32, row as i32), t.z, (cloud, cloud), t.air);
    }
    undergrowth(e, &mut c, &g, &shade);
    feet(e, &mut c, &g, &trees, floor);
    c
}

/// Grass and ferns in front of every trunk, so that it grows out of the ground and does not stand on it.
fn feet(e: &Edge, c: &mut Canvas, g: &Ground, trees: &[Tree], floor: impl Fn(&Spot) -> Dab) {
    let mut dice = Dice::new(e.seed.wrapping_add(55));
    for (k, t) in trees.iter().enumerate().filter(|(_, t)| t.z < SLOPE as f32 - 4.0) {
        for j in 0..7 {
            let (x, z) = (
                (t.x + dice.swing() * t.tall * 0.10).rem_euclid(W as f32),
                (t.z - dice.from(1.0, 4.0)).max(0.0),
            );
            if e.buried(&mut dice) {
                continue;
            }
            let d = floor(&g.spot(x, z));
            let tuft = if j == 0 && k % 2 == 0 {
                floor::fern(dice.from(7.0, 12.0), rgb(92, 112, 52), (k * 9 + j) as u32)
            } else {
                floor::tuft(d, dice.from(5.0, 9.0), dice.from(3.5, 7.0), (k * 9 + j) as i32)
            };
            c.place(&tuft, (x as i32, g.row(x, z) as i32 + 1), z, (1.0, 1.0), 0.0);
        }
    }
}

/// Water of a brook: white where it leaps down the slope, else a mirror of the sky, dark under its far bank.
fn water(e: &Edge, s: &Spot, ripple: f32, open: f32) -> Dab {
    let leap = 0.62 * smooth(200.0, 220.0, s.z) * smooth(0.10, 0.42, ripple);
    let bank = smooth(-0.5, 1.5, e.bank(s.x, s.z + 5.0));
    let calm = mix(rgb(66, 88, 90), rgb(112, 136, 146), open * smooth(-0.3, 0.4, ripple));
    // Where it runs over stones it catches the light.
    let calm = mix(calm, rgb(180, 194, 196), 0.75 * open * smooth(0.34, 0.50, ripple));
    let under = if e.tint.dress == Dress::Snow { rgb(84, 100, 116) } else { rgb(56, 66, 46) };
    let own = mix(mix(calm, under, bank * 0.8), rgb(206, 214, 214), leap);
    let light = 0.30 + 0.42 * open;
    Dab { own, west: light, east: light, snow: 0.0, leaf: 0.0 }
}

/// Grass where the sun comes in, moss and old leaves in the shade, water in the brook.
fn forest_floor(e: &Edge, s: &Spot, shade: &(Field, Field)) -> Dab {
    const FLECK: Noise = Noise::new(210, 7.0, 513);
    let (dry, kind) = (e.noise(18, 60.0, 512), e.noise(30, 40.0, 511));
    let (west, east) = (shade.0.read(s.x, s.z), shade.1.read(s.x, s.z));
    let both = west.min(east);
    let off = e.bank(s.x, s.z);
    if off < 0.0 {
        // Ripples run along with the water.
        return water(e, s, FLECK.at(off * 2.4 + s.x * 0.12, s.z * 0.5), both);
    }
    let grass = mix(rgb(94, 110, 54), rgb(128, 128, 70), smooth(-0.1, 0.5, dry.rough(s.x, s.z, 2)));
    let grass = mix(grass, rgb(74, 92, 46), smooth(-0.1, 0.4, kind.rough(s.x, s.z, 2)));
    let litter = mix(rgb(82, 84, 42), rgb(66, 80, 40), smooth(-0.2, 0.3, kind.at(s.x * 2.0, s.z * 2.0)));
    let own = mix(litter, grass, smooth(0.52, 0.70, both + 0.22 * FLECK.at(s.x + 90.0, s.z)));
    let own = mix(rgb(92, 84, 62), own, smooth(0.5, 3.5, off + 2.0 * FLECK.at(s.x, s.z)));
    // Hollows stay moist and dark green, and deer have trodden the grass down along their trails.
    let own = mix(own, rgb(64, 86, 44), 0.55 * smooth(-0.02, -0.20, s.open));
    let own = mix(own, rgb(142, 130, 92), 0.55 * e.trail(s.x, s.z));
    let cloud = e.cloud(s.x, s.z);
    // The sun comes through the leaves in flecks.
    let fleck = 0.34 * smooth(0.28, 0.42, FLECK.at(s.x, s.z));
    let on = |light: f32, left: f32| light * 0.84 * cloud * (left + fleck * smooth(0.95, 0.6, left));
    Dab { own: e.tint.on(own), west: on(s.west, west), east: on(s.east, east), snow: 0.9, leaf: 0.7 }
}

/// Grass standing up from the ground, tuft before tuft.
fn turf(e: &Edge, c: &mut Canvas, g: &Ground, floor: impl Fn(&Spot) -> Dab) {
    if e.tint.dress == Dress::Snow {
        return;
    }
    let mut dice = Dice::new(e.seed.wrapping_add(66));
    let deep = SLOPE as f32 - 4.0;
    let (meadow, lawn) = (e.noise(20, 44.0, 523), e.noise(11, 70.0, 524));
    let mut z = deep;
    let mut k = 0;
    while z > 0.0 {
        let near = 1.0 - z / deep;
        for i in 0..(W as f32 / lerp(6.5, 11.0, near)) as i32 {
            let x = (i as f32 + dice.roll()) * lerp(6.5, 11.0, near) % W as f32;
            let zz = (z + dice.swing() * 4.0).clamp(0.0, deep);
            k += 1;
            // Here it is a short smooth lawn, there it grows thick.
            let thick = lerp(0.18, 0.86, smooth(-0.30, 0.24, lawn.rough(x, zz, 2)));
            if dice.roll() > thick || e.bank(x, zz) < 1.5 || e.buried(&mut dice) {
                continue;
            }
            let s = g.spot(x, zz);
            // In some places the grass stands high and pale.
            let high = smooth(0.06, 0.32, meadow.rough(x, zz, 2));
            let d = floor(&s);
            let d = Dab { own: mix(d.own, e.tint.on(rgb(160, 152, 90)), 0.28 * high), ..d };
            let tuft = floor::tuft(
                d,
                dice.from(4.0, 8.0),
                dice.from(2.4, lerp(4.0, 6.5, near)) * (1.0 + 0.8 * high),
                k,
            );
            c.place(&tuft, (x as i32, g.row(x, zz) as i32), zz, (1.0, 1.0), 0.0);
        }
        z -= lerp(6.0, 9.0, near);
    }
}

/// Flowers stand in drifts where the sun comes in, two kinds of them in each stretch. One by one they would be specks.
fn flowers(e: &Edge, c: &mut Canvas, g: &Ground, shade: &(Field, Field), floor: impl Fn(&Spot) -> Dab) {
    const KINDS: [Rgb; 5] =
        [rgb(204, 206, 188), rgb(186, 168, 92), rgb(152, 124, 164), rgb(174, 116, 134), rgb(128, 136, 172)];
    if e.tint.dress != Dress::Summer {
        return;
    }
    let mut dice = Dice::new(e.seed.wrapping_add(88));
    let two = [(dice.roll() * 5.0) as usize, (dice.roll() * 5.0) as usize];
    for k in 0..20 {
        let (x, z, wide) =
            (dice.from(0.0, W as f32), dice.from(6.0, 250.0), lerp(14.0, 64.0, dice.roll().powi(2)));
        let deep = wide * dice.from(0.25, 0.5);
        for j in 0..(wide * deep * 0.16) as i32 {
            // Thick in the middle, thin at the rim.
            let far = dice.roll() * dice.from(0.3, 1.0);
            let a = dice.from(0.0, TAU);
            let (x, z) = (
                (x + a.cos() * far * wide).rem_euclid(W as f32),
                (z + a.sin() * far * deep).clamp(0.0, SLOPE as f32 - 4.0),
            );
            if shade.0.read(x, z).min(shade.1.read(x, z)) < 0.75 || e.bank(x, z) < 2.0 {
                continue;
            }
            let s = floor::blossom(
                floor(&g.spot(x, z)),
                KINDS[two[k % 2]],
                dice.from(2.0, lerp(6.0, 4.0, z / SLOPE as f32)),
                k as i32 * 200 + j,
            );
            c.place(&s, (x as i32, g.row(x, z) as i32), z, (1.0, 1.0), 0.0);
        }
    }
}

/// Every tree of the edge: the groups, those behind them, and those that stand down the slope.
fn stand_of_trees(e: &Edge) -> Vec<Tree> {
    let mut dice = Dice::new(e.seed.wrapping_add(77));
    let mut all: Vec<Tree> = Vec::new();
    let deep = SLOPE as f32;
    for (i, g) in e.groups.iter().enumerate() {
        let seed = e.seed.wrapping_add(i as u32 * 40);
        for k in 0..g.many {
            let at = if g.many == 1 { 0.0 } else { (k as f32 + dice.from(0.15, 0.85)) / g.many as f32 - 0.5 };
            let kind = if k == 0 || dice.roll() < 0.62 { g.lead } else { e.kinds.pick(dice.roll()) };
            all.push(Tree {
                kind,
                x: g.x + at * g.wide,
                z: deep - dice.from(8.0, 26.0),
                tall: dice.from(g.tall.0, g.tall.1),
                air: 0.0,
                seed: seed.wrapping_add(k as u32),
            });
        }
        for k in 0..g.behind {
            let at = (k as f32 + dice.from(0.0, 1.0)) / g.behind as f32 - 0.5;
            let far = dice.from(0.0, 1.0);
            let kind = if dice.roll() < 0.5 { g.lead } else { e.kinds.pick(dice.roll()) };
            let tall = dice.from(g.tall.0, g.tall.1) * lerp(0.86, 0.66, far);
            all.push(Tree {
                kind,
                x: g.x + at * g.wide * 0.95,
                z: deep + 10.0 + far * 60.0,
                tall,
                air: lerp(0.16, 0.34, far),
                seed: seed.wrapping_add(20 + k as u32),
            });
        }
    }
    let wood = e.noise(9, 300.0, 531);
    for k in 0..60 {
        let (x, z) = ((k as f32 + dice.from(0.0, 1.0)) / 60.0 * W as f32, dice.from(120.0, 240.0));
        if wood.rough(x, z, 2) > 0.02 && e.bank(x, z) > 12.0 {
            let (kind, tall) = (e.kinds.pick(dice.roll()), dice.from(62.0, 100.0));
            all.push(Tree { kind, x, z, tall, air: 0.0, seed: e.seed.wrapping_add(700 + k as u32) });
        }
    }
    all
}

/// Trees that stand close take light from each other.
fn neighbours(all: &[Tree], t: &Tree) -> (f32, f32) {
    let mut on = (1.0f32, 1.0f32);
    for o in all {
        let dx = apart(t.x, o.x);
        if dx != 0.0
            && dx.abs() < (o.wide() + t.wide()) * 1.2
            && (o.z - t.z).abs() < 60.0
            && o.tall > t.tall * 0.8
        {
            if dx < 0.0 { on.0 *= 0.82 } else { on.1 *= 0.82 }
        }
    }
    (on.0.max(0.58), on.1.max(0.58))
}

/// How much light from west and from east is left on the ground between the trees.
fn shade_under(e: &Edge, all: &[Tree]) -> (Field, Field) {
    let (torn, deep) = (e.noise(60, 26.0, 561), e.noise(130, 13.0, 562));
    let one = |east: bool| {
        Field::new(4, SLOPE, |x, z| {
            // The edge of the shade is as uneven as the leaves above it.
            let (x, z) = (
                x + 14.0 * torn.at(x, z) + 6.0 * deep.at(x, z),
                z + 12.0 * torn.at(x + 300.0, z) + 5.0 * deep.at(x + 300.0, z),
            );
            let mut left = 1.0f32;
            for t in all {
                let (w, up) = (t.wide(), t.tall * 0.40);
                let dx = apart(t.x, x);
                if dx.abs() > up + w * 1.2 {
                    continue;
                }
                let dz = z - t.z;
                let under = (dx / (w * 1.1)).powi(2) + (dz / (w * 0.9)).powi(2);
                // Away from the sun it reaches from the foot of the tree, so that it never lies about by itself.
                let to = (if east { -up } else { up }, up * 0.5);
                let along = ((dx * to.0 + dz * to.1) / (to.0 * to.0 + to.1 * to.1)).clamp(0.0, 1.0);
                let half = w * lerp(0.6, 1.0, along);
                let cast =
                    ((dx - to.0 * along) / half).powi(2) + ((dz - to.1 * along) / (half * 0.85)).powi(2);
                left *= 1.0 - 0.52 * smooth(1.2, 0.4, under.min(cast));
            }
            left.max(0.42)
        })
    };
    (one(false), one(true))
}

fn undergrowth(e: &Edge, c: &mut Canvas, g: &Ground, shade: &(Field, Field)) {
    let mut dice = Dice::new(e.seed.wrapping_add(99));
    let deep = SLOPE as f32;
    let place = |c: &mut Canvas, s: &Sprite, x: f32, z: f32, air: f32| {
        let x = x.rem_euclid(W as f32);
        let z = z.clamp(0.0, deep - 4.0);
        let on = (0.45 + 0.55 * shade.0.read(x, z), 0.45 + 0.55 * shade.1.read(x, z));
        c.place(s, (x as i32, g.row(x, z) as i32), z, on, air);
    };
    let thick = e.noise(26, 60.0, 541);
    // Some bushes keep their green in autumn.
    let leaf = |k: i32| {
        if k % 2 == 0 {
            e.tint.leaf(Kind::Beech, &BEECH_LEAF, 0.0, 0.0)
        } else {
            BEECH_LEAF.own(e.tint.warm, e.tint.dark)
        }
    };
    for k in 0..190 {
        let (x, z) = ((k as f32 + dice.from(0.0, 1.0)) / 190.0 * W as f32, deep - dice.from(2.0, 30.0));
        let dark = shade.0.read(x, z).min(shade.1.read(x, z));
        let seed = e.seed.wrapping_add(900 + k as u32);
        let t = thick.rough(x, z, 2);
        let bush = dark < 0.62 && t > -0.12 && k % 3 != 0;
        if !bush && e.buried(&mut dice) {
            continue;
        }
        if bush {
            place(c, &tree::grow(&tree::BUSH, Some(&leaf(k)), dice.from(14.0, 34.0), seed), x, z, 0.0);
        } else if dark < 0.85 {
            place(c, &floor::fern(dice.from(13.0, 24.0), rgb(92, 112, 52), seed), x, z, 0.0);
        } else if t > 0.22 {
            place(
                c,
                &tree::grow(
                    &tree::BUSH,
                    Some(&e.tint.leaf(Kind::Oak, &OAK_LEAF, 0.0, 0.0)),
                    dice.from(10.0, 20.0),
                    seed,
                ),
                x,
                z,
                0.0,
            );
        } else {
            place(
                c,
                &floor::grass(dice.from(6.0, 14.0), dice.from(5.0, 11.0), rgb(110, 122, 62), seed),
                x,
                z,
                0.0,
            );
        }
    }
    // Bushes stand on the open slope, one by itself or a few together.
    for k in 0..26 {
        let (x, z) = (dice.from(0.0, W as f32), dice.from(40.0, 244.0));
        for j in 0..=(dice.roll() * dice.roll() * 4.0) as i32 {
            let (x, z) = (x + dice.swing() * 16.0 * j as f32, z + dice.swing() * 7.0);
            if e.bank(x.rem_euclid(W as f32), z) > 4.0 {
                let seed = e.seed.wrapping_add((1200 + k * 5 + j) as u32);
                place(c, &tree::grow(&tree::BUSH, Some(&leaf(k + j)), dice.from(9.0, 22.0), seed), x, z, 0.0);
            }
        }
    }
    // Bracken grows in beds of its own.
    for _ in 0..11 {
        let (x, z, wide) = (dice.from(0.0, W as f32), dice.from(30.0, 240.0), dice.from(12.0, 44.0));
        for _ in 0..(wide * 0.5) as i32 {
            let (x, z) = ((x + dice.swing() * wide).rem_euclid(W as f32), z + dice.swing() * wide * 0.3);
            if e.bank(x, z) > 4.0 && !e.buried(&mut dice) {
                let own = mix(rgb(78, 100, 48), rgb(106, 112, 56), dice.roll());
                place(c, &floor::fern(dice.from(8.0, 15.0), own, (x * 5.0) as u32 + z as u32), x, z, 0.0);
            }
        }
    }
    // Boulders lie in groups, a large one and what broke off it, half hidden in the grass. Some rolled down the slope.
    let rolled: Vec<(f32, Stone)> = (0..6)
        .map(|_| (dice.from(40.0, 220.0), dice.from(0.0, W as f32), dice.from(12.0, 34.0)))
        .map(|(z, x, wide)| (z, Stone(x, wide, wide * 0.55)))
        .collect();
    let above = |(z, s): &(f32, Stone)| e.bank(s.0, *z) > s.1;
    for (z, Stone(x, wide, tall)) in
        e.stones.iter().map(|s| (deep, s)).chain(rolled.iter().filter(|r| above(r)).map(|(z, s)| (*z, s)))
    {
        for (dx, share, back) in
            [(0.0, 1.0, 20.0), (0.62, 0.52, 23.0), (-0.55, 0.38, 24.0), (0.95, 0.26, 26.0)]
        {
            let (x, z) = (x + dx * wide, z - back);
            place(
                c,
                &floor::rock(
                    wide * share,
                    tall * share * dice.from(0.8, 1.1),
                    e.rock,
                    0.44,
                    (x + dx * 90.0) as u32,
                ),
                x,
                z,
                0.0,
            );
            for k in 0..(wide * share / 5.0) as i32 {
                let (x, tall) = (x + dice.from(-0.55, 0.55) * wide * share, dice.from(4.0, 9.0));
                place(
                    c,
                    &floor::grass(tall, dice.from(5.0, 9.0), rgb(104, 118, 60), (x * 3.0) as u32 + k as u32),
                    x,
                    z - 1.5,
                    0.0,
                );
            }
        }
    }
    // Stones lie along the water.
    for k in 0..150 {
        let (x, z) = (dice.from(0.0, W as f32), dice.from(4.0, 250.0));
        if (0.0..5.0).contains(&e.bank(x, z)) {
            place(
                c,
                &floor::rock(dice.from(5.0, 13.0), dice.from(3.0, 7.0), e.rock, 0.2, 300 + k),
                x,
                z,
                0.0,
            );
        }
    }
    for (x, long) in &e.logs {
        place(c, &floor::fallen(*long, long * 0.055, *x as u32), *x, deep - 24.0, 0.0);
    }
}
