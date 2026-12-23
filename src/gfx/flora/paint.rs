//! Paints a tree of the play field from its foot to its last leaf.
use super::grove::Tree;
use super::grow::{Clump, Grown, TILE};
use super::kinds::{Form, TREES};
use super::leaves::{Leaves, beards, fir, foliage, palm};
use super::sheet::{Beams, Picture, Sheet};
use super::wood::{Coat, snag, stump, wood};

pub fn paint(t: &Tree) -> Picture {
    let kind = &TREES.kinds[t.kind];
    let coat =
        |tall: f32| Coat { bark: &kind.bark, tall, snow: t.year.parts()[3], sides: t.sides, seed: t.seed };
    if t.stump {
        return if t.snag { snag(kind, t.h, coat(200.0)) } else { stump(kind, t.h, coat(200.0)) };
    }
    let coat = coat((t.h as f32 + 2.0) * TILE);
    let mut s = Sheet::new(88, t.h * 16 + 76, 3);
    match kind.form {
        Form::Fir => fir(&mut s, kind, t.h, &t.crown, t.year, coat),
        Form::Palm => palm(&mut s, kind, t.h, &t.crown, t.year, coat),
        Form::Crown => {
            let g = Grown::new(&kind.habit, t.h, &t.crown, t.cold, t.seed);
            let clumps: Vec<Clump> =
                g.clumps.iter().filter(|c| c.there && kind.leaf.is_some()).copied().collect();
            // Boughs that have lost their leaves throw little shade.
            let thick = kind.habit.thick * (1.0 - 0.85 * t.year.parts()[2]);
            let leaves = Leaves { all: &clumps, flat: kind.habit.flat, thick };
            let beams: Vec<Beams> = clumps.iter().enumerate().map(|(k, c)| leaves.beams(c.at, k)).collect();
            wood(&mut s, kind, &g, t.h, &leaves, coat);
            if kind.bark.beard > 0.0 {
                beards(&mut s, &g, kind.bark.beard, t.seed);
            }
            if let Some(leaf) = &kind.leaf {
                foliage(&mut s, leaf, &g, &leaves, &beams, t.year, t.seed);
            }
        }
    }
    s.finish(t.sides)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::flora::grove::ROWS;
    use crate::gfx::flora::kinds::{Crown, Kind, Year};

    fn tree(kind: usize, h: i32, seed: u32) -> Tree {
        let land =
            TREES.lands.iter().position(|l| l.groups.iter().flatten().any(|n| *n == TREES.kinds[kind].name));
        let land = land.expect("every kind stands somewhere") as u8;
        let cold = land == 1;
        let crown = Crown::whole(cold, h);
        Tree {
            kind,
            seed,
            h,
            crown,
            cold,
            stump: false,
            snag: false,
            sides: 3,
            year: Year::new(land, &Default::default(), 0),
        }
    }
    /// How much of a leaf tile a tree covers, with all it has or only with its leaves.
    fn cover(p: &Picture, (dx, up): (i32, i32), leaves: bool) -> f32 {
        let (x0, y0) = (p.foot.0 + dx * 16 - 8, p.foot.1 - (up + 1) * 16);
        let full = |x: i32, y: i32| {
            (0..p.w).contains(&x) && (0..p.h).contains(&y) && {
                let a = p.color[(y * p.w + x) as usize][3];
                a > 0 && !(leaves && a == 255)
            }
        };
        (0..256).filter(|k| full(x0 + k % 16, y0 + k / 16)).count() as f32 / 256.0
    }
    fn each(f: impl Fn(&Kind, &Tree)) {
        for (k, kind) in TREES.kinds.iter().enumerate() {
            for n in 0..12u32 {
                f(kind, &tree(k, 5 + (n % 6) as i32, n * 977 + 5));
            }
        }
    }

    #[test]
    fn the_same_place_gives_the_same_tree_and_another_one_another() {
        for k in 0..TREES.kinds.len() {
            let (a, b, c) = (paint(&tree(k, 7, 3)), paint(&tree(k, 7, 3)), paint(&tree(k, 7, 4)));
            assert!(a.color == b.color && a.relief == b.relief, "{}", TREES.kinds[k].name);
            assert!(a.color != c.color, "{}", TREES.kinds[k].name);
        }
    }

    #[test]
    fn a_tree_of_any_height_has_a_picture() {
        for k in 0..TREES.kinds.len() {
            for h in [1, 2, 3, 4, 12, 20, 40] {
                let t = tree(k, h, h as u32);
                let stump = paint(&Tree { stump: true, ..t });
                let snag = paint(&Tree { stump: true, snag: true, ..t });
                for p in [paint(&t), stump, snag] {
                    let full = p.color.iter().filter(|c| c[3] > 0).count();
                    assert!(full > 20 && (p.h as usize) < ROWS, "{k} at {h}: {full} full, {} high", p.h);
                }
            }
        }
    }

    #[test]
    fn a_stub_of_a_trunk_is_no_wider_than_a_tree() {
        // What is left standing, or falls, when a tree is cut high up or its foot is dug away.
        for (k, kind) in TREES.kinds.iter().enumerate() {
            // The most wood in one row of the picture.
            let wood = |h: i32| {
                let most = |p: Picture| {
                    p.color.chunks(p.w as usize).map(|row| row.iter().filter(|c| c[3] == 255).count()).max()
                };
                (0..6).filter_map(|n| most(paint(&tree(k, h, n * 77 + 1)))).max()
            };
            let (stub, grown) = ((1..5).filter_map(wood).max(), (5..=12).filter_map(wood).max());
            assert!(
                stub <= grown,
                "{}: {stub:?} art pixels of wood in a row, a tree has {grown:?}",
                kind.name
            );
        }
    }

    #[test]
    fn roots_only_run_out_over_level_ground() {
        for k in 0..TREES.kinds.len() {
            for seed in 0..8 {
                let t = Tree { sides: 0, ..tree(k, 9, seed) };
                let p = paint(&t);
                let row = (p.foot.1 - 1) * p.w;
                let wide = (0..p.w)
                    .filter(|x| p.color[(row + x) as usize][3] == 255)
                    .map(|x| (x - p.foot.0).abs())
                    .max();
                assert!(wide.is_some_and(|w| w <= 8), "{} {seed}: {wide:?}", TREES.kinds[k].name);
            }
        }
    }

    #[test]
    fn leaves_cover_their_tiles_and_stay_near_them() {
        each(|kind, t| {
            let p = paint(t);
            let all: Vec<f32> = t.crown.tiles(t.h).map(|at| cover(&p, at, false)).collect();
            let (name, mean) = (&kind.name, all.iter().sum::<f32>() / all.len() as f32);
            let bare = all.iter().filter(|c| **c < 0.02).count();
            if kind.leaf.is_some() && kind.form != Form::Palm {
                assert!(mean > kind.habit.cover * 0.62, "{name} {}: {mean} covered", t.h);
                assert!(bare == 0, "{name} {}: {bare} leaf tiles are empty", t.h);
            } else {
                assert!(
                    bare * 3 <= all.len(),
                    "{name} {}: {bare} of {} leaf tiles are empty",
                    t.h,
                    all.len()
                );
            }
            // No leaf hangs more than a tile and a bit from where the world has leaves.
            for (i, c) in p.color.iter().enumerate().filter(|(_, c)| c[3] > 0 && c[3] < 255) {
                let (x, y) = (i as i32 % p.w - p.foot.0, p.foot.1 - i as i32 / p.w);
                let far = t
                    .crown
                    .tiles(t.h)
                    .map(|(dx, up)| ((x - dx * 16).abs() - 8).max((y - up * 16 - 8).abs() - 8));
                assert!(far.min().is_some_and(|f| f <= 20), "{name} {}: a leaf at {x} {y} {c:?}", t.h);
            }
        });
    }

    #[test]
    fn where_leaf_tiles_are_gone_the_crown_is_thin_and_the_wood_stays() {
        each(|kind, t| {
            if kind.leaf.is_none() {
                return;
            }
            let mut half = Crown::default();
            t.crown.tiles(t.h).filter(|(dx, _)| *dx < 1).for_each(|(dx, up)| half.add(t.h, dx, up));
            let (whole, torn) = (paint(t), paint(&Tree { crown: half, ..*t }));
            let sum = |p: &Picture, east: bool| -> f32 {
                t.crown
                    .tiles(t.h)
                    .filter(|(dx, _)| if east { *dx > 1 } else { *dx < 0 })
                    .map(|at| cover(p, at, true))
                    .sum()
            };
            let (was, is) = (sum(&whole, true), sum(&torn, true));
            assert!(is < was * 0.4, "{} {}: {was} to {is} on the bare side", kind.name, t.h);
            assert!(sum(&torn, false) > sum(&whole, false) * 0.9, "{} {}: the other side", kind.name, t.h);
        });
    }
}
