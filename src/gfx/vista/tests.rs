//! What must hold for every seed. A new world with the background of another one is a fault.

use super::plan::{Horizon, Plan};
use super::{H, LAYERS, Place, Strip, W, clouds, paint};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

const GREEN: u8 = 0;
const SNOW: u8 = 1;
const RED: u8 = 2;
/// The least distance between two lands in art pixels, mean over the width, both strips together. The same land pushed
/// sideways or painted in other colours has 0.
const FAR_LEAST: f32 = 5.0;
const NEAR_LEAST: f32 = 20.0;
const SKY_LEAST: f32 = 40.0;

/// The outline of a strip: how high it reaches at every eighth column.
fn outline(s: &Strip) -> Vec<f32> {
    let top = |x: usize| (0..H).find(|y| s.color[y * W + x][3] > 127).unwrap_or(H);
    (0..W).step_by(8).map(|x| (H - top(x)) as f32).collect()
}
/// How far two outlines are apart, in art pixels, however one of them is pushed sideways.
fn apart(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len();
    let pushed = |by: usize| (0..n).map(|i| (a[(i + by) % n] - b[i]).abs()).sum::<f32>() / n as f32;
    (0..n).map(pushed).fold(f32::MAX, f32::min)
}
/// Does one piece of work for every number below `n`, four at a time, and keeps the order.
fn side_by_side<T: Send>(n: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    std::thread::scope(|all| {
        for _ in 0..4 {
            all.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= n {
                        return;
                    }
                    let one = work(k);
                    done.lock().unwrap_or_else(PoisonError::into_inner).push((k, one));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}
/// How far apart two lands are: the mountains and ridges, and what stands near.
struct Gap {
    pair: (usize, usize),
    far: f32,
    near: f32,
}
/// The gaps between all pairs of places.
fn gaps(places: &[Place]) -> Vec<Gap> {
    const SEEN: [usize; 4] = [0, 1, 3, 4];
    let lines = side_by_side(places.len(), |k| SEEN.map(|layer| outline(&paint(places[k], layer))));
    let mut all = Vec::new();
    for i in 0..lines.len() {
        for j in 0..i {
            let d = |l: usize| apart(&lines[i][l], &lines[j][l]);
            all.push(Gap { pair: (j, i), far: d(0) + d(1), near: d(2) + d(3) });
        }
    }
    all
}
/// Fails when two of the places could be taken for each other.
fn all_differ(places: &[Place]) {
    let all = gaps(places);
    let least =
        |of: fn(&Gap) -> f32| all.iter().min_by(|a, b| of(a).total_cmp(&of(b))).map(|g| (g.pair, of(g)));
    println!("least far {:.1?}, least near {:.1?}", least(|g| g.far), least(|g| g.near));
    for g in &all {
        assert!(
            g.far > FAR_LEAST && g.near > NEAR_LEAST,
            "{:?} look alike: far {:.1}, near {:.1} art pixels",
            g.pair,
            g.far,
            g.near
        );
    }
}

#[test]
fn the_same_place_is_the_same_picture() {
    let p = Place { seed: 0xC0FF_EE00_1234, land: GREEN, stretch: -3 };
    for layer in 0..LAYERS {
        let (a, b) = (paint(p, layer), paint(p, layer));
        assert!(a.color == b.color && a.form == b.form, "strip {layer} came out differently");
        assert_eq!((a.color.len(), a.form.len()), (W * H, W * H));
    }
    for layer in 0..3 {
        let (a, b) = (clouds(7, layer), clouds(7, layer));
        assert!(a.color == b.color && a.form == b.form, "clouds {layer} came out differently");
        assert!(a.color != clouds(8, layer).color, "two worlds have the same clouds");
    }
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 96 strips, far too slow without optimisation")]
fn every_seed_has_its_own_land() {
    all_differ(&(0..24).map(|k| Place { seed: k * 7919 + 1, land: GREEN, stretch: 0 }).collect::<Vec<_>>());
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 32 strips, far too slow without optimisation")]
fn every_stretch_of_a_world_has_its_own_land() {
    all_differ(&(-4..4).map(|k| Place { seed: 99, land: GREEN, stretch: k }).collect::<Vec<_>>());
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 24 strips, far too slow without optimisation")]
fn every_world_has_its_own_sky() {
    let lines = side_by_side(12, |k| [1, 2].map(|layer| outline(&clouds(k as u64 * 7919 + 1, layer))));
    let mut least = f32::MAX;
    for i in 0..lines.len() {
        for j in 0..i {
            let gap = apart(&lines[i][0], &lines[j][0]) + apart(&lines[i][1], &lines[j][1]);
            least = least.min(gap);
            assert!(gap > SKY_LEAST, "worlds {j} and {i} have the same clouds: {gap:.1} art pixels");
        }
    }
    println!("least sky {least:.1}");
}

/// Every horizon comes up about as often as the others, and with rock and trees of every kind: red rock is not always a
/// wall, and a plain has not always the same woods.
#[test]
fn rock_and_trees_do_not_hang_on_the_horizon() {
    for horizon in Horizon::ALL {
        let places = (0..400)
            .map(|seed| Place { seed, land: GREEN, stretch: 0 })
            .filter(|p| Horizon::of(*p) == horizon);
        let (mut rocks, mut woods, mut many) = (Vec::new(), Vec::new(), 0);
        for plan in places.map(Plan::new) {
            many += 1;
            let rock = plan.far.rock[0].map(f32::to_bits);
            if !rocks.contains(&rock) {
                rocks.push(rock);
            }
            if !woods.contains(&plan.edge.kinds) {
                woods.push(plan.edge.kinds);
            }
        }
        println!(
            "{horizon:?}: {many} of 400 worlds, {} kinds of rock, {} of woods",
            rocks.len(),
            woods.len()
        );
        assert!(
            many >= 30 && rocks.len() >= 3 && woods.len() >= 7,
            "{horizon:?} is too rare or always the same"
        );
    }
}

/// The mean colour of the land in a strip, from 0 to 1. Water is left out, it mirrors the sky in every land.
fn colour(s: &Strip) -> [f32; 3] {
    let land =
        || s.color.iter().zip(&s.form).filter(|(c, f)| c[3] > 127 && (f[2] > 0 || f[3] > 0)).map(|(c, _)| c);
    let n = land().count().max(1) as f32;
    std::array::from_fn(|i| land().map(|c| f32::from(c[i])).sum::<f32>() / n / 255.0)
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 36 strips, far too slow without optimisation")]
fn each_land_shows_what_it_is() {
    side_by_side(12, |k| {
        // Bare meadows count as well, so the mean is paler than the trees.
        let (seed, layer) = (k as u64, 2 + k % 3);
        let of = |land: u8| colour(&paint(Place { seed, land, stretch: 0 }, layer));
        let [r, g, b] = of(GREEN);
        assert!(g > r && g > b * 1.25, "green woods {seed}, strip {layer}: {r:.2} {g:.2} {b:.2}");
        let [r, g, b] = of(SNOW);
        assert!(r > 0.62 && b >= g && g >= r, "snowfields {seed}, strip {layer}: {r:.2} {g:.2} {b:.2}");
        let [r, g, b] = of(RED);
        assert!(r > g * 1.10 && g > b * 1.10, "red woods {seed}, strip {layer}: {r:.2} {g:.2} {b:.2}");
    });
}
