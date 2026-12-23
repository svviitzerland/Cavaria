//! What must hold for every seed. A new world with the background of another one is a fault.

use super::alps::{Height, Look};
use super::plan::{Horizon, Plan};
use super::{Behind, Falls, H, LAYERS, Place, Strip, W, clouds, paint};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

const GREEN: u8 = 0;
const SNOW: u8 = 1;
const RED: u8 = 2;
const PEAKS: u8 = 6;
const HEATH: u8 = 4;
const FENS: u8 = 5;
/// The least distance between two lands in art pixels, mean over the width, both strips together. The same land pushed
/// sideways or painted in other colours has 0.
const FAR_LEAST: f32 = 5.0;
const NEAR_LEAST: f32 = 20.0;
const OPEN_LEAST: f32 = 15.0;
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
pub(super) fn side_by_side<T: Send>(n: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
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
pub(super) struct Gap {
    pub(super) pair: (usize, usize),
    pub(super) far: f32,
    pub(super) near: f32,
}
/// The gaps between all pairs of places.
pub(super) fn gaps(places: &[Place]) -> Vec<Gap> {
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
    differ_by(places, NEAR_LEAST);
}
/// The same with a floor for the near strips.
fn differ_by(places: &[Place], near: f32) {
    let all = gaps(places);
    let least =
        |of: fn(&Gap) -> f32| all.iter().min_by(|a, b| of(a).total_cmp(&of(b))).map(|g| (g.pair, of(g)));
    println!("least far {:.1?}, least near {:.1?}", least(|g| g.far), least(|g| g.near));
    for g in &all {
        assert!(
            g.far > FAR_LEAST && g.near > near,
            "{:?} look alike: far {:.1}, near {:.1} art pixels",
            g.pair,
            g.far,
            g.near
        );
    }
}

#[test]
fn the_same_place_is_the_same_picture() {
    for (land, layer) in
        [GREEN, PEAKS].into_iter().flat_map(|land| (0..LAYERS).map(move |layer| (land, layer)))
    {
        let p = Place { seed: 0xC0FF_EE00_1234, land, stretch: -3 };
        let (a, b) = (paint(p, layer), paint(p, layer));
        assert!(a.color == b.color && a.form == b.form, "strip {layer} of land {land} came out differently");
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
#[cfg_attr(debug_assertions, ignore = "paints 124 strips, far too slow without optimisation")]
fn every_seed_and_every_stretch_has_its_own_peaks() {
    all_differ(&(0..24).map(|k| Place { seed: k * 7919 + 1, land: PEAKS, stretch: 0 }).collect::<Vec<_>>());
    all_differ(&(-3..4).map(|k| Place { seed: 99, land: PEAKS, stretch: k }).collect::<Vec<_>>());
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

/// Every kind of mountain comes up about as often as the others, and in rock of every colour. A world shows all of them on its
/// way, and never the same one twice in a row.
#[test]
fn every_mountain_comes_up_in_every_rock() {
    for height in Height::ALL {
        let places: Vec<Place> = (0..400)
            .map(|seed| Place { seed, land: PEAKS, stretch: 0 })
            .filter(|p| Height::of(*p) == height)
            .collect();
        let mut rocks: Vec<_> = places.iter().map(|p| Look::new(*p).build.own[0].map(f32::to_bits)).collect();
        rocks.sort_unstable();
        rocks.dedup();
        println!("{height:?}: {} of 400 worlds, {} kinds of rock", places.len(), rocks.len());
        assert!(places.len() >= 30 && rocks.len() >= 5, "{height:?} is too rare or always the same");
        for seed in 0..50 {
            assert!(
                (0..7).any(|stretch| Height::of(Place { seed, land: PEAKS, stretch }) == height),
                "world {seed} never shows {height:?}"
            );
        }
    }
}

/// The mean colour of the land in a strip, from 0 to 1. Water is left out, it mirrors the sky in every land.
fn colour(s: &Strip) -> [f32; 3] {
    let land =
        || s.color.iter().zip(&s.form).filter(|(c, f)| c[3] > 127 && (f[2] > 0 || f[3] > 0)).map(|(c, _)| c);
    let n = land().count().max(1) as f32;
    std::array::from_fn(|i| land().map(|c| f32::from(c[i])).sum::<f32>() / n / 255.0)
}
/// How much of the land in a strip is bare grey rock: darker than snow, and neither green nor brown.
fn rocky(s: &Strip) -> f32 {
    let land = || {
        s.color
            .iter()
            .zip(&s.form)
            .filter(|(c, f)| c[3] > 127 && f[2] > 0)
            .map(|(c, _)| [c[0], c[1], c[2]].map(f32::from))
    };
    let grey = |[r, g, b]: &[f32; 3]| (70.0..190.0).contains(g) && *g < (r + b) * 0.5 + 4.0 && *b > r * 0.90;
    land().filter(grey).count() as f32 / land().count().max(1) as f32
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

/// The high peaks are no second snowfields: rock stands out of the snow wherever one looks, and it is grey or blue.
#[test]
#[cfg_attr(debug_assertions, ignore = "paints 40 strips, far too slow without optimisation")]
fn the_high_peaks_are_bare_rock() {
    let of = |land: u8| {
        side_by_side(20, |k| {
            let layer = [0, 1, 3, 4][k % 4];
            let strip = paint(Place { seed: k as u64, land, stretch: 0 }, layer);
            let ([r, _, b], rock) = (colour(&strip), rocky(&strip));
            assert!(
                land == SNOW || b > r * 0.97 && rock > 0.06,
                "high peaks {k}, strip {layer}: red {r:.2}, blue {b:.2}, rock {rock:.2}"
            );
            (k, layer, rock)
        })
    };
    let (peaks, snow) = (of(PEAKS), of(SNOW));
    println!("rock on the high peaks {peaks:.2?}\nrock on the snowfields {snow:.2?}");
    let mean = |v: &[(usize, usize, f32)]| v.iter().map(|v| v.2).sum::<f32>() / v.len() as f32;
    assert!(
        mean(&peaks) > 2.5 * mean(&snow),
        "as much rock on the snowfields as on the high peaks: {:.2} {:.2}",
        mean(&snow),
        mean(&peaks)
    );
}

/// The heath and the fens have worlds of their own to show, and two stretches of one side by side.
#[test]
#[cfg_attr(debug_assertions, ignore = "paints 256 strips, far too slow without optimisation")]
fn open_and_wet_land_is_another_one_every_time() {
    for land in [HEATH, FENS] {
        // This land lies level and what stands on it is low or stands alone, so the near strips of two of them can never be as
        // far apart as those of two woods. The far ones can.
        differ_by(
            &(0..24).map(|k| Place { seed: k * 7919 + 1, land, stretch: 0 }).collect::<Vec<_>>(),
            OPEN_LEAST,
        );
        differ_by(&(-4..4).map(|k| Place { seed: 99, land, stretch: k }).collect::<Vec<_>>(), OPEN_LEAST);
    }
}

/// When the leaves are down one still sees that these are trees: trunk, boughs and twigs hang together.
#[test]
#[cfg_attr(debug_assertions, ignore = "paints 18 strips, far too slow without optimisation")]
fn bare_woods_hang_together() {
    for land in [0, 2, FENS] {
        let all = side_by_side(6, |k| {
            let s = paint(Place { seed: k as u64 / 2 * 7 + 1, land, stretch: 0 }, 3 + k % 2);
            let falls: Vec<Option<Falls>> =
                s.color.iter().zip(&s.form).map(|(c, f)| Falls::told(*c, *f)).collect();
            let wood = |i: usize| falls[i].is_some_and(|f| matches!(f.behind, Behind::Wood | Behind::Twig));
            // What one sees in winter as in summer: ground, trunks, boughs that no leaf hides.
            let stays = |i: usize| wood(i) || (s.color[i][3] > 127 && falls[i].is_none());
            let beside = |i: usize| {
                let at = |dx: usize, dy: usize| {
                    (i / W + dy).checked_sub(1).filter(|y| *y < H).map(|y| y * W + (i % W + W + dx - 1) % W)
                };
                (0..9).filter(|k| *k != 4).filter_map(|k| at(k % 3, k / 3)).any(stays)
            };
            let leaves = (0..W * H).filter(|i| s.color[*i][3] > 127 && falls[*i].is_some()).count();
            let twigs: Vec<usize> = (0..W * H).filter(|i| wood(*i)).collect();
            let alone = twigs.iter().filter(|i| !beside(**i)).count();
            (twigs.len() as f32 / leaves.max(1) as f32, alone as f32 / twigs.len().max(1) as f32)
        });
        println!("land {land}: wood to leaves, and how much of it stands alone: {all:.3?}");
        for (much, alone) in all {
            assert!(much > 0.15 && alone < 0.02, "land {land}: {much:.2} of wood, {alone:.3} of it alone");
        }
    }
}

/// How much of what a strip shows has a colour like that, from 0 to 1.
fn share(s: &Strip, like: impl Fn([f32; 3]) -> bool) -> f32 {
    let seen = || s.color.iter().filter(|c| c[3] > 127);
    seen().filter(|c| like([0, 1, 2].map(|i| f32::from(c[i])))).count() as f32 / seen().count().max(1) as f32
}

#[test]
#[cfg_attr(debug_assertions, ignore = "paints 72 strips, far too slow without optimisation")]
fn heath_is_purple_and_fens_are_wet() {
    let seen = side_by_side(12, |k| {
        let of = |land: u8, like: fn([f32; 3]) -> bool| {
            (2..LAYERS)
                .map(|layer| share(&paint(Place { seed: k as u64, land, stretch: 0 }, layer), like))
                .sum::<f32>()
                / 3.0
        };
        // Heather in flower has more red and more blue than green. Water takes the blue of the sky, reeds and sedge have hardly any.
        (
            of(HEATH, |[r, g, b]| g < r * 0.93 && g < b * 0.98),
            of(FENS, |[r, g, b]| b > r * 1.02 && b > g * 0.98),
            of(FENS, |[r, g, b]| r > b * 1.12 && g > b * 1.12),
        )
    });
    println!("heather, water, reeds: {seen:.2?}");
    for (seed, (heather, water, reeds)) in seen.into_iter().enumerate() {
        assert!(heather > 0.2, "heath {seed} has only {heather:.2} of heather in flower");
        assert!(water > 0.05 && reeds > 0.2, "fens {seed}: {water:.2} water, {reeds:.2} reeds and sedge");
    }
}

/// A strip comes back to itself after its width: whoever walks on sees it again, and no line may stand where it begins.
#[test]
#[cfg_attr(debug_assertions, ignore = "paints 80 strips, far too slow without optimisation")]
fn open_and_wet_land_closes_round_the_strip() {
    let step = |s: &Strip, x: usize| {
        let of = |i: usize, k: usize| f32::from(s.color[i][k]);
        (0..H)
            .map(|y| (y * W + x, y * W + (x + 1) % W))
            .map(|(a, b)| (0..4).map(|k| (of(a, k) - of(b, k)).abs()).sum::<f32>())
            .sum::<f32>()
    };
    for land in [HEATH, FENS] {
        let all = side_by_side(8 * LAYERS, |k| {
            let s = paint(Place { seed: (k / LAYERS) as u64 * 31 + 3, land, stretch: 0 }, k % LAYERS);
            (step(&s, W - 1), (0..W).step_by(16).map(|x| step(&s, x)).sum::<f32>() / (W / 16) as f32)
        });
        let (seam, inside) = all.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        println!("land {land}: the step over the seam is {:.2} of one inside", seam / inside);
        assert!(seam < inside * 1.4, "one sees where a strip of land {land} begins");
    }
}
