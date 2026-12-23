//! What must hold for the dunes and the ash fields, beside what holds for every land.

use super::tests::{gaps, side_by_side};
use super::{H, LAYERS, Place, Strip, W, ash, dunes, paint};

const DUNES: u8 = 3;
const ASH: u8 = 7;
/// The least distance between two dry lands in art pixels. Far away it is the one of the woods. Near us sand and ash lie
/// low and hardly anything stands on them, so the outline there says less. In return two lands that are alike near us must
/// be all the further apart far away: both strips together as far as woods must be at the least.
const FAR_LEAST: f32 = 5.0;
const NEAR_LEAST: f32 = 10.0;
const BOTH_LEAST: f32 = 25.0;

/// The mean colour of what a strip shows, from 0 to 1.
fn colour(s: &Strip) -> [f32; 3] {
    let seen = || s.color.iter().filter(|c| c[3] > 127);
    let n = seen().count().max(1) as f32;
    std::array::from_fn(|i| seen().map(|c| f32::from(c[i])).sum::<f32>() / n / 255.0)
}
/// Fails when two of the places could be taken for each other.
fn all_differ(places: &[Place]) {
    let all = gaps(places);
    let least = |of: fn(f32, f32) -> f32| all.iter().map(|g| of(g.far, g.near)).fold(f32::MAX, f32::min);
    println!(
        "least far {:.1}, least near {:.1}, least of both {:.1}",
        least(|f, _| f),
        least(|_, n| n),
        least(|f, n| f + n)
    );
    for g in &all {
        let apart = g.far > FAR_LEAST && g.near > NEAR_LEAST && g.far + g.near > BOTH_LEAST;
        assert!(apart, "{:?} look alike: far {:.1}, near {:.1} art pixels", g.pair, g.far, g.near);
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 20 strips, far too slow without optimisation")]
fn the_same_place_is_the_same_picture() {
    side_by_side(2 * LAYERS, |k| {
        let place = Place { seed: 0xC0FF_EE00_1234, land: if k < LAYERS { DUNES } else { ASH }, stretch: -3 };
        let (a, b) = (paint(place, k % LAYERS), paint(place, k % LAYERS));
        assert!(
            a.color == b.color && a.form == b.form,
            "land {}, strip {} came out differently",
            place.land,
            k % LAYERS
        );
        assert_eq!((a.color.len(), a.form.len()), (W * H, W * H));
    });
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 96 strips, far too slow without optimisation")]
fn every_seed_has_its_own_dunes() {
    all_differ(&(0..24).map(|k| Place { seed: k * 7919 + 1, land: DUNES, stretch: 0 }).collect::<Vec<_>>());
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 96 strips, far too slow without optimisation")]
fn every_seed_has_its_own_ash_fields() {
    all_differ(&(0..24).map(|k| Place { seed: k * 7919 + 1, land: ASH, stretch: 0 }).collect::<Vec<_>>());
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 64 strips, far too slow without optimisation")]
fn every_stretch_has_its_own_land() {
    for land in [DUNES, ASH] {
        all_differ(&(-4..4).map(|k| Place { seed: 99, land, stretch: k }).collect::<Vec<_>>());
    }
}

/// Side by side the end of the land is never of the same kind, in no world.
#[test]
fn neighbours_have_another_horizon() {
    for seed in 0..500 {
        for stretch in -8..8 {
            let at = |land, stretch| Place { seed, land, stretch };
            assert_ne!(
                dunes::Horizon::of(at(DUNES, stretch)),
                dunes::Horizon::of(at(DUNES, stretch + 1)),
                "dunes {seed}, stretch {stretch}"
            );
            assert_ne!(
                ash::Horizon::of(at(ASH, stretch)),
                ash::Horizon::of(at(ASH, stretch + 1)),
                "ash {seed}, stretch {stretch}"
            );
        }
    }
}

/// Sand is warm and pale. Ash is darker and has little colour of its own.
#[test]
#[cfg_attr(debug_assertions, ignore = "paints 80 strips, far too slow without optimisation")]
fn the_dry_lands_show_what_they_are() {
    let all = side_by_side(40, |k| {
        let (seed, layer) = (k as u64 / 2, 2 + k % 3);
        let of = |land: u8| colour(&paint(Place { seed, land, stretch: 0 }, layer));
        (seed, layer, of(DUNES), of(ASH))
    });
    for (seed, layer, [r, g, b], [ar, ag, ab]) in all {
        println!("{seed} {layer}: dunes {r:.2} {g:.2} {b:.2}, ash {ar:.2} {ag:.2} {ab:.2}");
        assert!(r >= g && g >= b && r > 0.5, "dunes {seed}, strip {layer}: {r:.2} {g:.2} {b:.2}");
        assert!(
            ar < 0.56 && ar - ab < 0.17 && ag <= ar,
            "ash fields {seed}, strip {layer}: {ar:.2} {ag:.2} {ab:.2}"
        );
    }
}

/// The strips are laid side by side, so the last column must go on in the first one.
#[test]
#[cfg_attr(debug_assertions, ignore = "paints 40 strips, far too slow without optimisation")]
fn the_strips_close() {
    let step = |s: &Strip, a: usize, b: usize| {
        (0..H)
            .map(|r| {
                (0..4).map(|k| f32::from(s.color[r * W + a][k].abs_diff(s.color[r * W + b][k]))).sum::<f32>()
            })
            .sum::<f32>()
    };
    side_by_side(40, |k| {
        let place =
            Place { seed: k as u64 / 10 + 40, land: if k % 10 < 5 { DUNES } else { ASH }, stretch: 0 };
        let s = paint(place, k % 5);
        let mut inside: Vec<f32> = (0..W - 1).map(|x| step(&s, x, x + 1)).collect();
        inside.sort_by(f32::total_cmp);
        let seam = step(&s, W - 1, 0);
        assert!(
            seam <= inside[W * 98 / 100] * 1.5,
            "land {}, seed {}, strip {}: seam {seam:.0}, inside {:.0}",
            place.land,
            place.seed,
            k % 5,
            inside[W * 98 / 100]
        );
    });
}
