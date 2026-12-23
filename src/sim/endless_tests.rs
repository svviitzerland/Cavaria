//! Long roads and long absences: ground that was away comes back as if somebody had watched it, and the same days
//! played twice are the same days.
use super::body::DT;
use super::db::{TileId, tile};
use super::game::Game;
use super::ice::is_ice;
use super::player::Input;
use super::save;
use super::season::Now;
use super::waters::{Kind, Water};
use super::world::{EDGE, H, R, World, region_of};
use super::worldgen::generate;
use glam::vec2;

/// FNV-1a.
fn mark(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x0100_0000_01b3))
}
/// A game in a few numbers, by what they are about.
fn state(g: &Game) -> Vec<(&'static str, u64)> {
    let of = |b: Result<Vec<u8>, postcard::Error>| mark(&b.expect("it is saved"));
    let mut ground = vec![];
    for (r, b) in g.world.hot_regions() {
        for (x, y) in (0..R * H).map(|i| (r * R + i % R, b * H + i / R)) {
            let (l, lava) = g.world.liquid(x, y);
            ground.extend([g.world.get(x, y), g.world.wall(x, y), g.world.meta(x, y), l, u8::from(lava)]);
        }
    }
    vec![
        ("player", of(postcard::to_stdvec(&g.player))),
        ("kin", of(postcard::to_stdvec(&g.kin))),
        ("creatures", of(postcard::to_stdvec(&g.mobs))),
        ("dice", of(postcard::to_stdvec(&g.rng))),
        ("places", of(postcard::to_stdvec(&g.world.places))),
        ("extras", mark(ron::to_string(&g.ext).expect("it is saved").as_bytes())),
        ("ground", mark(&ground)),
    ]
}
/// On foot from here and there, digging, in a storm, as winter begins. `late` lets the ground made in the
/// background be ready later or sooner.
fn days_out(spots: &[(i32, i32, u32)], late: impl Fn(usize)) -> Vec<Vec<(&'static str, u64)>> {
    let mut g = Game::new(11);
    g.set_date(17.6);
    let mut seen = vec![];
    for (i, (x, y, ticks)) in spots.iter().enumerate() {
        g.world.ensure(region_of(*x, *y));
        let y = if *y == 0 { g.world.surface_at(*x) } else { *y };
        g.player.teleport(vec2(*x as f32 + 0.5, y as f32));
        g.player.hp = 100.0;
        g.ext.nature.weather.storm = i % 2 == 0;
        late(i);
        for t in 0..*ticks {
            let way = if t / 100 % 2 == 0 { 1.0 } else { -1.0 };
            let aim = g.player.body.center() + vec2(way, 1.2);
            g.step(&Input { x: way, jump: t % 60 < 12, main: true, aim, ..Default::default() });
            g.fx.clear();
        }
        seen.push(state(&g));
    }
    seen
}
fn compare(a: &[Vec<(&'static str, u64)>], b: &[Vec<(&'static str, u64)>]) {
    for (i, (a, b)) in a.iter().zip(b).enumerate() {
        let other: Vec<_> = a.iter().zip(b).filter(|(a, b)| a != b).map(|(a, _)| a.0).collect();
        assert!(other.is_empty(), "stop {i}: {other:?} came out another way");
    }
}

#[test]
fn the_same_days_twice_are_the_same_to_the_last_bit() {
    let far = EDGE - 300;
    let spots =
        [(120, 0, 900), (2600, 0, 400), (-far, 0, 300), (90, 5000, 300), (far, far, 200), (95, 0, 900)];
    let rest = |_| ();
    compare(&days_out(&spots, rest), &days_out(&spots, rest));
}

/// More ground than is kept whole: the oldest is let go when a thread is done with it.
#[test]
#[ignore = "a look at the threads"]
fn the_same_road_twice() {
    let spots: Vec<_> = (0..40).map(|i| (3000 + i * 1000, 0, if i > 30 { 120 } else { 41 })).collect();
    let quick = days_out(&spots, |_| ());
    let slow = days_out(&spots, |_| std::thread::sleep(std::time::Duration::from_millis(400)));
    compare(&quick, &slow);
}

/// Water in the open and in ice around a lake.
fn water(w: &World, k: &Water) -> i64 {
    w.water_in((k.x - k.half - 14, k.level - 12), (k.x + k.half + 14, k.level + k.deep + 8))
}
/// The first four rows of every column: which ice there is, or 0.
fn ice(w: &World, k: &Water) -> Vec<[TileId; 4]> {
    let at = |x: i32, d: i32| Some(w.get(x, k.level + d)).filter(|t| is_ice(*t)).unwrap_or(0);
    (k.x - k.half..=k.x + k.half).map(|x| [0, 1, 2, 3].map(|d| at(x, d))).collect()
}
/// A world with nobody but the player, who stands at a column.
fn alone(seed: u64) -> Game {
    let mut g = Game::new(seed);
    g.kin.clear();
    (g.next_tide, g.ext.next_raid) = (99_999, 99_999);
    g
}
fn go(g: &mut Game, x: i32) {
    g.world.ensure(region_of(x, 0));
    g.player.teleport(vec2(x as f32 + 0.5, g.world.surface_at(x) as f32));
    g.keep_world();
}
/// Lets the calendar run on to a day, with a few seconds played at each stop.
fn until(g: &mut Game, day: f64, stops: u32) {
    let from = g.world.now.t;
    for i in 1..=stops {
        let start = f64::from(g.ext.year.start.expect("a year"));
        let t = start + from + (day - from) * f64::from(i) / f64::from(stops);
        (g.day, g.time) = (t as u32, t.fract() as f32);
        g.now_fit();
        g.mobs.clear();
        g.player.hp = 100.0;
        for _ in 0..130 {
            g.step(&Input::default());
            g.fx.clear();
        }
    }
}
/// The first lake or sea on the way from a column, east or west, that has the border of two regions in it and a winter, and the border.
fn cut_in_two(w: &World, kind: Kind, from: i32, way: i32) -> (Water, i32) {
    let all = (0..2000).flat_map(|i| w.waters_near(from + i * way * 260, from + i * way * 260));
    all.filter(|k| k.kind == kind && matches!(w.climate_at(k.x), 0 | 2 | 4 | 5))
        .find_map(|k| {
            let b = (k.x + k.half).div_euclid(R) * R;
            (b - (k.x - k.half) > 9 && k.x + k.half - b > 9).then_some((k, b))
        })
        .expect("one out there")
}

#[test]
fn a_lake_of_which_only_half_is_loaded_comes_through_the_winter() {
    for (seed, kind, from, way) in
        [(3, Kind::Lake, 1500, 1), (5, Kind::Sea, -1500, -1), (3, Kind::Lake, EDGE - 2000, -1)]
    {
        let mut g = alone(seed);
        let (k, b) = cut_in_two(&g.world, kind, from, way);
        g.set_date(16.0);
        go(&mut g, k.x - k.half - 4);
        let all = water(&g.world, &k);
        let mut stood = 0;
        for day in [18.2, 18.8, 19.5, 20.5, 22.0, 23.5, 24.2, 24.7, 25.5, 27.0] {
            // Two regions and a half west of the border: this side stays, the other is folded away.
            go(&mut g, b - 2 * R - R / 2);
            assert!(g.world.is_hot_at(b - 1, k.level) && !g.world.is_hot_at(b, k.level), "half of it");
            until(&mut g, day, 6);
            go(&mut g, k.x - k.half - 4);
            // Another world, where nobody has ever been here.
            let mut h = alone(seed);
            (h.day, h.time, h.ext.year.start) = (g.day, g.time, g.ext.year.start);
            h.now_fit();
            go(&mut h, k.x - k.half - 4);
            assert_eq!(water(&h.world, &k), all, "{kind:?} {day}");
            assert_eq!(water(&g.world, &k), all, "{kind:?} {day}");
            assert_eq!(ice(&g.world, &k), ice(&h.world, &k), "{kind:?} {day} {k:?} border {b}");
            stood += i32::from(ice(&g.world, &k).iter().any(|c| c[0] > 0));
        }
        assert!(stood > 3, "{kind:?}: ice on {stood} days");
    }
}

#[test]
fn land_let_go_in_winter_has_all_its_water_in_summer() {
    let mut g = alone(3);
    let k = cut_in_two(&g.world, Kind::Lake, 1500, 1).0;
    let here = k.x - k.half - 4;
    g.set_date(16.0);
    go(&mut g, here);
    let all = water(&g.world, &k);
    g.set_date(22.0);
    let frozen = ice(&g.world, &k);
    assert!(frozen.iter().filter(|c| c[0] > 0).count() > 20 && water(&g.world, &k) == all);
    let mut on = k.x + 20_000;
    while g.world.knows(region_of(k.x, 0)) {
        go(&mut g, on);
        on += 3 * R;
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(on < k.x + 200_000, "it is never let go");
    }
    let mut same = save::decode(&save::encode(&g)).expect("saves");
    go(&mut same, here);
    assert_eq!((ice(&same.world, &k), water(&same.world, &k)), (frozen, all), "the same winter's day");
    // Summer came meanwhile.
    (g.day, g.time) = (g.day + 16, 0.4);
    g.now_fit();
    go(&mut g, here);
    assert!(ice(&g.world, &k).iter().all(|c| c[0] == 0));
    assert_eq!(water(&g.world, &k), all);
}

#[test]
#[ignore = "a look"]
fn far_out_every_way() {
    for seed in [4, 9] {
        let mut w = generate(seed);
        // Waters at both ends of the world: full, level, tight.
        for x in [EDGE - 6 * R, -EDGE + 6 * R, 1700] {
            let r = x.div_euclid(R);
            (r - 5..r + 5).for_each(|r| w.ensure((r, 0)));
            let sum = |w: &World| w.water_in(((r - 5) * R, 0), ((r + 5) * R - 1, H - 1));
            let was = sum(&w);
            let ks = w.waters_near((r - 4) * R, (r + 4) * R);
            let each: Vec<i64> = ks.iter().map(|k| water(&w, k)).collect();
            let wet: Vec<_> = ((r - 5) * R..(r + 5) * R)
                .flat_map(|x| (0..H).map(move |y| (x, y)))
                .map(|p| (p, w.liquid(p.0, p.1), w.get(p.0, p.1)))
                .filter(|c| c.1.0 > 0)
                .collect();
            for k in &ks {
                for x in k.x - k.half..=k.x + k.half {
                    assert_eq!(w.surface_at(x), k.level, "{seed} {x}");
                    for y in k.level..k.level + k.depth(x) {
                        assert_eq!((w.get(x, y), w.liquid(x, y).0), (tile::AIR, 100), "{seed} {x} {y}");
                        w.wake(x, y);
                    }
                }
            }
            for x in (r - 5) * R..(r + 5) * R {
                for y in 0..H {
                    if w.liquid(x, y).0 > 0 {
                        w.wake(x, y);
                    }
                }
            }
            (0..600).for_each(|t| w.step(t));
            let now: Vec<i64> = ks.iter().map(|k| water(&w, k)).collect();
            if each != now {
                println!("  {each:?} then {now:?} {ks:?}");
            }
            let is = |p: (i32, i32)| (p, w.liquid(p.0, p.1), w.get(p.0, p.1));
            let moved: Vec<_> = wet.iter().filter(|c| is(c.0) != **c).map(|c| (*c, is(c.0))).collect();
            let stone = moved.iter().filter(|c| c.1.2 == tile::OBSIDIAN).count();
            println!("  {} of {} wet tiles moved, {stone} to stone", moved.len(), wet.len());
            println!("  first {:?}", &moved[..moved.len().min(3)]);
            println!(
                "{seed} {x}: {} waters, water {was} then {}, {} active",
                ks.len(),
                sum(&w),
                w.active_count()
            );
            // The land has no steps at the borders of regions that are higher than elsewhere.
            let step = |x: i32| (w.surface_at(x) - w.surface_at(x - 1)).abs();
            let at = |b: bool| ((r - 4) * R..(r + 4) * R).filter(|x| (x % R == 0) == b).map(step).max();
            println!("  highest step at a border {:?}, elsewhere {:?}", at(true), at(false));
            for r in r - 5..r + 5 {
                w.take_region((r, 0));
            }
        }
        // Seals and gates from the first to the last one.
        let last = (0..).take_while(|i| w.seal_row(*i).is_some_and(|y| y < EDGE - H)).last().unwrap_or(0);
        for i in [5, last] {
            let Some(y) = w.seal_row(i) else { continue };
            for x in [w.hearth.0, 400_000, -EDGE + 10, EDGE - 210] {
                let k = region_of(x, y);
                w.ensure(k);
                let gap = (k.0 * R..k.0 * R + R)
                    .filter(|x| {
                        !(y - 6..y + 6).any(|y| region_of(*x, y) != k || w.get(*x, y) == tile::STILLSTONE)
                    })
                    .count();
                let before = w.places.len();
                w.wake_seal(i);
                let g = w.take_region(k).expect("it is there");
                w.insert(k, g);
                let left = (k.0 * R..k.0 * R + R)
                    .flat_map(|x| (y - 6..y + 6).map(move |y| (x, y)))
                    .filter(|p| region_of(p.0, p.1) == k && w.get(p.0, p.1) == tile::STILLSTONE)
                    .count();
                println!(
                    "  {seed} gate {i} of {last} row {y} at {x}: {gap} columns open, {left} left once woken, {before} places"
                );
                w.woken[i] = false;
                w.take_region(k);
            }
        }
    }
}

#[test]
#[ignore = "a look"]
fn after_very_many_days() {
    for day in [10_000.0, 100_000.0, 1_000_000.0] {
        let (mut a, long) = (Now::at(&Now::default(), 3, false, day), false);
        let t = std::time::Instant::now();
        for i in 1..600 {
            a = Now::at(&a, 3, long, day + f64::from(i) * 0.05);
        }
        let b = Now::at(&Now::default(), 3, long, a.t);
        println!("day {day}: {:?} {:?} {:?}, {:?}", a.season, a.frost[0], b.frost[0], t.elapsed());
        assert_eq!(a.season, b.season);
    }
    // One tick of the clock still moves the time of the day.
    let mut g = Game::new(3);
    (g.day, g.time) = (1_000_000, 0.999);
    let was = g.time;
    g.step(&Input::default());
    assert!(g.time > was, "{DT}");
}
