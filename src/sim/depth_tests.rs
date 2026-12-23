//! The endless parts: ground without a bottom or sides, the Below, tempering, and worlds that
//! never end.
use super::body::{Body, DT, GRAVITY, Move};
use super::db::{Ai, ItemKind, creature, db, item, item_def, tile, tile_def};
use super::game::{Cmd, Fx, Game};
use super::inv::Stack;
use super::kin::Task;
use super::mobs::{Shot, ShotKind};
use super::player::Input;
use super::save;
use super::strata::{self, PER_GATE, SEALS};
use super::world::{EDGE, H, PlaceKind, R, Region, Rk, World, region_of};
use super::worldgen::generate;
use glam::{Vec2, vec2};

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
    }
}
/// A world with nobody but the player at a spot, in a small lit hall cut from the rock.
fn hall(seed: u64, x: i32, y: i32) -> Game {
    let mut g = Game::new(seed);
    g.kin.clear();
    g.next_tide = 99_999;
    g.ext.next_raid = 99_999;
    g.world.ensure(region_of(x, y));
    g.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
    g.keep_world();
    g.hollow(x - 14, y - 7, x + 14, y);
    g.mobs.clear();
    g
}

// ---- ground -----------------------------------------------------------------------------------

#[test]
fn deep_ground_is_the_same_whichever_way_you_come() {
    let ks: Vec<Rk> = [(0, 1), (0, 2), (1, 2), (0, 3), (-1, 3), (0, -1), (7, 125), (5000, 12)].to_vec();
    let (mut a, mut b) = (generate(11), generate(11));
    for (k, q) in ks.iter().zip(ks.iter().rev()) {
        a.ensure(*k);
        b.ensure(*q);
    }
    for k in ks {
        assert_eq!(a.region_bytes(k), b.region_bytes(k), "region {k:?}");
    }
}

#[test]
fn bands_and_strata_meet_without_a_seam() {
    // How often a tile and the one under it differ in being solid, over the rows of a window.
    let turns = |w: &World, y: i32, x0: i32, x1: i32| {
        (x0..x1).filter(|x| w.solid(*x, y) != w.solid(*x, y + 1)).count() as f32 / (x1 - x0) as f32
    };
    let (mut at_edge, mut inside) = (0.0, 0.0);
    let mut n = 0.0;
    for seed in 1..5 {
        let mut w = generate(seed);
        for b in 0..6 {
            (-1..2).for_each(|r| w.ensure((r, b)));
        }
        for b in 1..6 {
            at_edge += turns(&w, b * H - 1, -R, R * 2);
            inside += (3..23).map(|d| turns(&w, b * H - d, -R, R * 2)).sum::<f32>() / 20.0;
            n += 1.0;
            // No liquid hangs over the edge with nothing under it.
            let hung = (-R..R * 2)
                .filter(|x| {
                    w.liquid(*x, b * H - 1).0 > 50 && !w.solid(*x, b * H) && w.liquid(*x, b * H).0 == 0
                })
                .count();
            assert!(hung < 6, "seed {seed} band {b}: {hung} hanging");
        }
    }
    let (e, i) = (at_edge / n, inside / n);
    assert!(e < i * 1.7 + 0.02, "rows change {e:.3} at the edge of a band and {i:.3} elsewhere");
}

#[test]
fn every_stratum_can_be_walked_and_none_is_like_its_neighbour() {
    for seed in 1..6 {
        let w = generate(seed);
        let mut names = std::collections::HashSet::new();
        for k in 0..400 {
            let (a, b) = (w.stratum(k), w.stratum(k + 1));
            assert_ne!(a.biome, b.biome, "seed {seed} stratum {k}");
            assert_ne!(a.twists[0], b.twists[0], "seed {seed} stratum {k}");
            assert_ne!(a.name, b.name);
            assert_eq!(a.bottom, b.top);
            assert!((120..=300).contains(&(a.bottom - a.top)), "{} thick", a.bottom - a.top);
            for y in [a.top, a.bottom - 1] {
                assert_eq!(w.stratum_at(y), k, "row {y}");
            }
            assert_eq!(w.level(a.top), k + 1);
            names.insert(a.name);
        }
        assert!(names.len() > 90, "seed {seed}: only {} names", names.len());
    }
    // There is room to move in all of them, and rock to dig.
    let mut w = generate(5);
    for b in 2..14 {
        w.ensure((0, b));
        let open = (b * H..b * H + H)
            .step_by(3)
            .flat_map(|y| (0..R).step_by(3).map(move |x| (x, y)))
            .filter(|p| !w.solid(p.0, p.1))
            .count() as f32
            / (267.0 * 67.0);
        assert!((0.12..0.66).contains(&open), "band {b}: {open:.2} open");
        assert!(w.find_all(tile::HARKSTONE).iter().any(|p| p.1.div_euclid(H) == b), "band {b} has harkstone");
    }
}

/// Falls as fast as anyone can for half a minute, down a shaft that is cut just ahead.
#[test]
fn falling_never_outruns_the_ground() {
    let mut g = Game::new(9);
    let x = g.world.hearth.0 + 30;
    g.player.teleport(vec2(x as f32 + 0.5, 700.0));
    g.keep_world();
    let mut worst = 0.0f32;
    let mut most = 0;
    for _ in 0..60 * 60 {
        let y = g.player.body.pos.y as i32;
        for yy in y - 2..y + 6 {
            (x - 1..=x + 1).for_each(|xx| {
                g.world.put(xx, yy, tile::AIR);
                g.world.set_liquid(xx, yy, 0, false);
            });
            assert!(g.world.is_hot_at(x, yy), "no ground at row {yy}");
        }
        (g.player.hp, g.player.body.vel) = (100.0, vec2(0.0, 30.0));
        let t = std::time::Instant::now();
        g.step(&Input::default());
        worst = worst.max(t.elapsed().as_secs_f32() * 1000.0);
        g.fx.clear();
        most = most.max(g.world.hot_regions().len());
    }
    let y = g.player.body.pos.y;
    println!("fell to {y}, worst tick {worst:.1} ms, at most {most} regions in memory");
    assert!(y > 2300.0, "{y}");
    assert!(most <= 20, "{most} regions in memory");
}

#[test]
fn travelling_for_days_keeps_a_world_small() {
    let mut w = generate(4);
    let home = w.hearth;
    w.set(30, 70, tile::BRICK);
    let mut most = 0;
    for i in 0..260 {
        // Out along the surface, then down.
        let at = if i < 200 { (i * R, 60) } else { (200 * R, (i - 200) * 400) };
        w.keep_near(&[home, at]);
        w.set(at.0 + 5, at.1, tile::BRICK);
        w.see(at.0 + 6, at.1);
        most = most.max(w.hot_regions().len());
    }
    // Letting go happens on other threads, a few at a time. It may take long on a busy machine, but
    // it never stands still.
    let (mut left, mut since) = (w.folded_count(), std::time::Instant::now());
    while left > 64 && since.elapsed().as_secs() < 30 {
        w.keep_near(&[home]);
        std::thread::sleep(std::time::Duration::from_millis(5));
        if w.folded_count() < left {
            (left, since) = (w.folded_count(), std::time::Instant::now());
        }
    }
    assert!(w.folded_count() <= 64, "{} whole", w.folded_count());
    assert!(most <= 26, "{most} in memory");
    let (parts, far) = w.parts();
    let whole: usize =
        parts.regions.iter().map(|r| r.1.len()).chain(far.regions.iter().map(|r| r.2.len())).sum();
    let diffs: usize = far.changes.values().map(Vec::len).sum();
    println!(
        "{} whole regions {} KB, {} let go {} KB",
        w.folded_count(),
        whole / 1024,
        far.changes.len(),
        diffs / 1024
    );
    assert!(far.changes.len() > 120);
    assert!(diffs / far.changes.len() < 2500, "{} B each", diffs / far.changes.len());
    // What was changed there is still changed, and what was seen is still seen.
    let k = *far.changes.keys().find(|k| k.1 == 0 && k.0 > 40).expect("one on the surface");
    let mut seen = 0;
    w.survey(k, |_, _, _, _, _, _| seen += 1);
    assert_eq!(seen, 1);
    w.ensure(k);
    assert_eq!(w.get(k.0 * R + 5, 60), tile::BRICK);
}

#[test]
fn far_places_are_as_solid_as_home() {
    for (x, y) in [
        (10_000, 60),
        (-100_000, 60),
        (1_000_000, 60),
        (-1_000_000, 60),
        (40, 10_000),
        (40, 100_000),
        (40, 1_000_000),
        (1_000_000, 1_000_000),
        (40, -5_000),
    ] {
        let mut g = hall(3, x, y);
        assert!(g.world.is_hot_at(x, y));
        // Ground at the ends of the world is as varied as at home.
        if y != 60 && y > 0 {
            let k = region_of(x, y);
            let open = (0..H).step_by(9).filter(|d| !g.world.solid(x, k.1 * H + d)).count();
            assert!((5..80).contains(&open), "{x} {y}: {open} of 89 open");
        }
        // Everyone walks and falls exactly as fast as at home.
        let walk = |g: &mut Game| {
            g.player.teleport(vec2(x as f32 - 9.5, y as f32 + 1.0));
            let from = g.player.body.pos.x;
            for _ in 0..120 {
                g.step(&Input { x: 1.0, ..Default::default() });
                g.fx.clear();
            }
            g.player.body.pos.x - from
        };
        let went = walk(&mut g);
        let mut home = hall(3, 60, 900);
        let near = {
            home.player.teleport(vec2(50.5, 901.0));
            let from = home.player.body.pos.x;
            for _ in 0..120 {
                home.step(&Input { x: 1.0, ..Default::default() });
                home.fx.clear();
            }
            home.player.body.pos.x - from
        };
        assert!((went - near).abs() < 0.3, "{x} {y}: walked {went} there, {near} at home");
        assert!((g.player.body.pos.y - (y as f32 + 1.0)).abs() < 0.13, "stands at {}", g.player.body.pos.y);
        // And it is all there again after a save.
        let b = save::decode(&save::encode(&g)).expect("saves");
        assert_eq!(b.player.body.pos, g.player.body.pos);
        assert_eq!(b.world.get(x, y - 8), g.world.get(x, y - 8));
        assert!(b.world.is_hot_at(x, y));
    }
    let edge = EDGE as f32;
    let mut b = Body::new(vec2(edge - 30.0, 5.0), 0.7, 1.7);
    b.vel = vec2(400.0, 0.0);
    let w = World::empty(1);
    (0..600).for_each(|_| b.step(&w, Move { no_clip: true, ..Default::default() }));
    assert!(b.pos.x <= edge, "the end of the ground is never passed");
}

/// East, west, below and above: ground up to the last tile, and firm stone behind it that nobody and nothing
/// gets through.
#[test]
fn the_world_ends_in_firm_stone_on_every_side() {
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let end = |d: i32, mid: i32| if d == 0 { mid } else { d * EDGE - (d + 1) / 2 };
        let last = (end(dx, 40), end(dy, 500));
        let way = vec2(dx as f32, dy as f32);
        let (x, y) = (last.0 - dx * 6, last.1 + if dy < 0 { 7 } else { 0 });
        let mut g = hall(3, x, y);
        (x - 14..=x + 14).for_each(|x| g.world.put(x, y + 1, tile::STONE));
        g.player.bag.0[0] = Some(Stack { id: item::PICK_HEART, n: 1 });
        let beyond = |i: i32| (last.0 + dx + dy * i, last.1 + dy + dx * i);
        let firm = |g: &Game| (-900..900).map(beyond).all(|p| g.world.get(p.0, p.1) == tile::STILLSTONE);
        assert!(firm(&g) && g.world.get(last.0, last.1) == tile::AIR, "{way}");
        // Water poured out there stays there.
        for i in 0..5 {
            let p = (last.0 - dx * i + dy * i, last.1);
            g.world.set_liquid(p.0, p.1, 100, false);
            g.world.wake(p.0, p.1);
        }
        let wet = |g: &Game| -> i32 {
            let round = (-30..=30).flat_map(|x| (-20..=20).map(move |y| (last.0 + x, last.1 + y)));
            round.map(|p| i32::from(g.world.liquid(p.0, p.1).0)).sum()
        };
        let poured = wet(&g);
        // Runs, falls or flies at it for as long as it takes, and strikes it.
        let mut said = 0;
        for t in 0..600 {
            // Thin water dries, here as at home, but none of it runs out.
            assert!(t != 60 || poured >= 500 && wet(&g) > poured - 60, "{way}: {} of {poured}", wet(&g));
            let aim = g.player.body.center() + way * 3.0;
            if dy < 0 {
                g.player.body.vel.y = -20.0;
            }
            if t % 60 == 0 {
                let from = g.player.body.center();
                g.shots.push(Shot::new(ShotKind::Arrow { burn: false }, from, way * 30.0, 5.0, true));
            }
            g.step(&Input { x: way.x, main: true, aim, ..Default::default() });
            said +=
                g.fx.drain(..).filter(|f| matches!(f, Fx::Say { text, .. } if text.contains("ends"))).count();
            g.mobs.clear();
        }
        let near = (g.player.body.center() - vec2(last.0 as f32, last.1 as f32) - 0.5).dot(way);
        assert!((-1.6..0.5).contains(&near), "{way}: {near} from the end");
        assert!(said > 0 && firm(&g), "{way}: said so {said} times");
        let b = save::decode(&save::encode(&g)).expect("saves");
        assert_eq!(b.player.body.pos, g.player.body.pos);
        assert!(firm(&b) && b.world.get(last.0, last.1) == tile::AIR);
    }
}

/// Steps far smaller than the space between two places out there still add up.
#[test]
fn kin_and_arrows_go_as_fast_far_out_as_at_home() {
    let measure = |x: i32| {
        let y = 1000;
        let mut g = hall(3, x, y);
        (x - 14..=x + 14).for_each(|x| g.world.put(x, y + 1, tile::STONE));
        let mut k = Game::new(3).kin[0].clone();
        k.body.pos = vec2(x as f32 - 9.5, y as f32 + 1.0);
        (k.task, k.route, k.step, k.wait) = (Task::Walk, (x - 9..x + 9).map(|x| (x, y)).collect(), 0, 0.0);
        g.kin.push(k);
        let from = vec2(x as f32 - 12.5, y as f32 - 5.5);
        g.shots.push(Shot::new(ShotKind::Arrow { burn: false }, from, vec2(14.0, -2.0), 0.0, true));
        let mut flown = vec![];
        for t in 0..900i32 {
            g.step(&Input::default());
            g.fx.clear();
            g.mobs.clear();
            flown.extend(g.shots.first().map(|s| s.pos - from));
            if g.kin[0].body.pos.x > x as f32 + 8.4 {
                return (t, flown);
            }
        }
        panic!("the Kin never got there, {:?}", g.kin[0].body.pos);
    };
    let (home, near) = measure(300);
    let (far, there) = measure(1_000_000);
    assert!(home.abs_diff(far) < 4, "{far} ticks out there, {home} at home");
    assert!(near.len() > 40 && near.len().abs_diff(there.len()) < 3, "{} and {}", near.len(), there.len());
    for (a, b) in near.iter().zip(&there) {
        assert!(a.distance(*b) < 0.1, "at {b} instead of {a}");
    }
}

#[test]
fn a_slow_walk_far_out_still_moves() {
    let mut w = World::empty(1);
    let (x, y) = (1_000_000, 20);
    w.insert(region_of(x, y), Region::empty());
    (x - 20..x + 60).for_each(|x| w.put(x, y, tile::STONE));
    let mut b = Body::new(vec2(x as f32 + 0.5, 20.0), 0.7, 1.7);
    for _ in 0..600 {
        b.vel.x = 0.9;
        b.vel.y += GRAVITY * DT;
        b.step(&w, Move { step_up: true, ..Default::default() });
    }
    let went = b.pos.x - (x as f32 + 0.5);
    assert!((went - 9.0).abs() < 0.15, "went {went} of 9 tiles");
}

#[test]
fn water_and_sand_cross_from_band_to_band() {
    let mut w = World::empty(2);
    for b in [0, 1] {
        w.insert((0, b), Region::empty());
    }
    for y in H - 6..H + 8 {
        w.put(9, y, tile::STONE);
        w.put(13, y, tile::STONE);
    }
    (9..=13).for_each(|x| w.put(x, H + 8, tile::STONE));
    w.set(11, H - 4, tile::SAND);
    w.set_liquid(10, H - 5, 100, false);
    w.wake(10, H - 5);
    (0..300).for_each(|t| w.step(t));
    assert_eq!(w.get(11, H + 7), tile::SAND, "sand fell through the edge");
    let wet: i32 =
        (H..H + 8).flat_map(|y| (10..13).map(move |x| (x, y))).map(|p| i32::from(w.liquid(p.0, p.1).0)).sum();
    assert!(wet > 80, "{wet} of the water arrived");
}

// ---- the Below ----------------------------------------------------------------------------------

/// Three hits a second would be a lot. What matters is that the number of blows a creature takes,
/// and that a person can take, stays about the same when gear is tempered once a stratum.
#[test]
fn a_geared_player_keeps_pace_at_any_depth() {
    let ItemKind::Blade { dmg: blade, .. } = item_def(item::BLADE_HEART).kind else { unreachable!() };
    let ItemKind::Garb(garb) = item_def(item::GARB_HEART).kind else { unreachable!() };
    let foes: Vec<_> =
        db().creatures.iter().filter(|c| c.dmg > 0.0 && !c.boss && c.ai != Ai::Giant).collect();
    let mut first = (0.0, 0.0);
    println!("stratum  hp    harm  blows  taken  dig");
    for n in [1, 5, 10, 25, 50, 100, 200, 1000, 5000] {
        let keen = 1.0 + super::deep::TEMPER * n as f32;
        let mean = |f: &dyn Fn(&super::db::CreatureDef) -> f32| {
            foes.iter().map(|c| f(c)).sum::<f32>() / foes.len() as f32
        };
        let hp = mean(&|c| strata::hp_at(c, n));
        let harm = mean(&|c| strata::dmg_at(c, c.dmg, n));
        // As `hurt_player` works it out. Every seal and gate gives 10 health.
        let bite = (harm - garb * keen * 0.55).max(harm * 0.2);
        let health = 150.0 + (n / PER_GATE * 10) as f32;
        let (blows, taken) = (hp / (blade * keen), health / bite);
        let dig = strata::hardness(n) / keen;
        println!("{n:>7} {hp:>7.0} {harm:>5.0} {blows:>5.1} {taken:>6.1} {dig:>5.2}");
        assert!(hp.is_finite() && harm.is_finite());
        if n == 1 {
            first = (blows, taken);
        }
        assert!(blows < first.0 * 1.4, "stratum {n}: {blows} blows");
        assert!(taken > first.1 * 0.35 && taken > 6.0, "stratum {n}: falls to {taken} bites");
        assert!(dig < 1.3);
    }
}

#[test]
fn gates_ask_for_what_lies_above_them() {
    for seed in 1..8 {
        let w = generate(seed);
        for g in 0..60 {
            let i = SEALS + g;
            let row = w.seal_row(i).unwrap();
            assert_eq!(w.stratum_at(row), (g as i32 + 1) * PER_GATE);
            assert_eq!(w.seal_under(row - 1), i);
            assert_eq!(w.seal_under(row), i + 1);
            let price = w.gate_price(i);
            assert!(price.len() >= 2 && price.iter().all(|p| p.1 > 0));
            let (a, b) = (w.gate_warden(i), w.gate_warden(i + 1));
            assert_ne!(a.body, b.body, "neighbours differ");
            assert!(creature(a.body) > 0 && !a.moves().is_empty());
        }
    }
}

#[test]
fn a_gate_opens_for_its_price_and_a_fight() {
    let mut g = Game::new(6);
    g.next_tide = 99_999;
    g.ext.next_raid = 99_999;
    g.opened = vec![true; SEALS];
    (0..SEALS).for_each(|i| g.world.wake_seal(i));
    let row = g.world.seal_row(SEALS).unwrap();
    for r in -1..2 {
        g.world.ensure(region_of(r * R, row - 10));
        g.world.ensure(region_of(r * R, row + 6));
    }
    let shrine = g.world.places.iter().find(|p| p.kind == PlaceKind::Seal && p.y > g.world.below());
    let (x, y) = shrine.map(|p| (p.x, p.y)).expect("a gate has a shrine");
    assert_eq!(g.world.seal_under(y), SEALS);
    g.command(Cmd::Travel(x + 2, y));
    g.command(Cmd::Unseal);
    assert!(g.siege.is_none(), "not without paying");
    for (id, n) in g.seal_price(SEALS) {
        g.stores.add(id, n);
    }
    g.command(Cmd::Unseal);
    assert!(g.siege.is_some());
    assert!(g.seal_price(SEALS).iter().all(|p| g.stores.get(p.0) == 0), "it was paid");
    let mut boss = None;
    for _ in 0..60 * 240 {
        g.player.hp = 100.0;
        if let Some(m) = g.mobs.iter().find(|m| m.def().boss)
            && boss.is_none()
        {
            boss = Some((g.mob_label(m), g.mob_max(m), m.hp));
        }
        if g.tick.is_multiple_of(30) {
            let at = g.player.body.center();
            for i in 0..g.mobs.len() {
                g.hurt_mob(i, 90.0, at, 3.0, true);
            }
        }
        g.step(&Input::default());
        g.fx.clear();
        if g.siege.is_none() {
            break;
        }
    }
    let (name, max, hp) = boss.expect("a Warden came");
    assert!(name.ends_with("Warden") && name != "Warden", "{name}");
    assert!((max - hp).abs() < max * 0.2, "{hp} of {max}");
    assert!(g.is_open(SEALS) && !g.is_open(SEALS + 1));
    run(&mut g, 12.0);
    let shut = (x - 60..x + 60).filter(|x| g.world.get(*x, row - 2) == tile::STILLSTONE).count();
    assert_eq!(shut, 0, "the gate is open");
    assert_eq!(g.world.woken.len(), SEALS + 1);
    let b = save::decode(&save::encode(&g)).unwrap();
    assert!(b.is_open(SEALS));
}

#[test]
fn tempering_has_no_end_and_follows_the_item() {
    let mut g = Game::new(8);
    let (hx, hy) = g.world.hearth;
    g.world.put(hx + 4, hy + 1, tile::STONE);
    g.world.set(hx + 4, hy, tile::FORGE);
    g.player.teleport(vec2(hx as f32 + 2.5, hy as f32 + 1.0));
    g.player.bag.add(item::PICK_HEART, 1);
    g.command(Cmd::Temper(item::PICK_HEART));
    assert_eq!(g.temper(item::PICK_HEART), 0, "not without harkstone");
    let mut spent = 0;
    for t in 0..50 {
        g.stores.add(item::HARKSTONE, super::deep::temper_cost(t));
        spent += super::deep::temper_cost(t);
        g.command(Cmd::Temper(item::PICK_HEART));
    }
    assert_eq!(g.temper(item::PICK_HEART), 50);
    assert_eq!((g.stores.get(item::HARKSTONE), spent), (0, 50 * 4 + 49 * 25));
    assert_eq!(g.item_label(item::PICK_HEART), "Heartstone Pick +50");
    let base = item_def(item::PICK_HEART).kind.tool().unwrap().1;
    assert!((g.keen_tool(item::PICK_HEART).unwrap().1 / base - 6.0).abs() < 0.001);
    // In the Stores, in a Kin's hands and after a save it is the same pick.
    g.player.bag.take(item::PICK_HEART, 1);
    g.kin[0].gear.tool = Some(item::PICK_HEART);
    let b = save::decode(&save::encode(&g)).unwrap();
    assert_eq!(b.temper(item::PICK_HEART), 50);
    assert_eq!(b.keen_tool(b.kin[0].gear.tool.unwrap()).unwrap().1, base * 6.0);
    // Nothing that is not gear, and nothing nobody has.
    g.stores.add(item::HARKSTONE, 999);
    g.player.bag.add(item::STONE, 5);
    g.command(Cmd::Temper(item::STONE));
    g.command(Cmd::Temper(item::BLADE_HEART));
    assert_eq!(g.ext.temper.len(), 1);
}

#[test]
fn kin_live_and_work_far_below() {
    let y = 5_000;
    let mut g = Game::new(12);
    g.next_tide = 99_999;
    g.ext.next_raid = 99_999;
    let x = 60;
    g.world.ensure(region_of(x, y));
    g.player.teleport(vec2(x as f32 + 4.5, y as f32 + 1.0));
    g.hollow(x - 16, y - 4, x + 30, y);
    let beds = g.build_home(x + 32, y, 9, &[1, 4, 7]);
    g.world.put(x + 31, y, tile::DOOR);
    g.world.put(x + 30, y, tile::AIR);
    for i in 0..g.kin.len() {
        g.kin[i].body = Body::new(vec2(x as f32 + i as f32, y as f32 + 1.0), 0.6, 1.5);
        g.kin[i].reset_task();
    }
    g.rooms_now();
    assert_eq!(g.ext.rooms.list.iter().filter(|r| r.max.1 > 1000).count(), 1, "a home down here");
    assert_eq!(beds.len(), 3);
    g.stores.add(item::PICK_HEART, 3);
    g.command(Cmd::Mark(super::game::MarkKind::Dig, (x - 20, y - 1), (x - 17, y)));
    for _ in 0..60 * 90 {
        g.mobs.clear();
        g.player.hp = 100.0;
        g.step(&Input::default());
        g.fx.clear();
    }
    let dug = (x - 20..=x - 17).filter(|x| !g.world.solid(*x, y)).count();
    assert!(
        dug >= 3,
        "dug {dug} of 4: {:?}",
        g.kin.iter().map(|k| (k.tile(), &k.thought)).collect::<Vec<_>>()
    );
    assert!(g.destinations().iter().any(|d| d.2 > 1000), "the home below is on the way list");
}

#[test]
fn waystones_are_remembered_when_their_ground_is_folded() {
    let mut g = hall(3, 40, 9_000);
    g.world.set(42, 9_000, tile::WAYSTONE);
    run(&mut g, 0.5);
    let (hx, hy) = g.world.hearth;
    g.player.teleport(vec2(hx as f32 + 2.5, hy as f32));
    run(&mut g, 1.0);
    assert!(!g.world.is_hot_at(42, 9_000));
    let b = save::decode(&save::encode(&g)).unwrap();
    let to = b.destinations().into_iter().find(|d| (d.1, d.2) == (42, 9_000));
    assert!(to.is_some(), "{:?}", b.destinations());
    g.command(Cmd::Travel(42, 9_000));
    assert!(g.world.is_hot_at(42, 9_000) && g.world.get(42, 9_000) == tile::WAYSTONE);
}

// ---- up -----------------------------------------------------------------------------------------

#[test]
fn fens_are_wet_and_hold_their_water() {
    let (mut fens, mut pools, mut lakes) = (0, 0, 0);
    for seed in 1..6 {
        let mut w = generate(seed);
        let all_fen = |w: &World, r: i32| (r * R..r * R + R).all(|x| w.climate_at(x) == 5);
        let far: Vec<i32> = (-60..60).filter(|r| all_fen(&w, *r)).take(2).collect();
        for r in far {
            w.ensure((r, 0));
            // Lakes and rivers lie among the pools, each between banks of its own.
            let banked: Vec<i32> = (r * R..r * R + R).filter(|x| !w.waters_near(*x, *x).is_empty()).collect();
            let free = R as usize - banked.len();
            let wet = |w: &World| -> Vec<(i32, i32, u8)> {
                let deep = |x| w.water_at(x).map_or(2, |k| k.deep);
                let rows = |x| (0..w.surface_at(x) + deep(x)).map(move |y| (x, y));
                let all = (r * R..r * R + R).flat_map(rows);
                all.map(|(x, y)| (x, y, w.liquid(x, y).0)).filter(|c| c.2 > 0).collect()
            };
            let before = wet(&w);
            let small: Vec<_> = before.iter().filter(|c| w.water_at(c.0).is_none()).collect();
            let edges =
                small.iter().filter(|c| w.liquid(c.0 - 1, c.1).0 == 0 && w.liquid(c.0, c.1 - 1).0 == 0);
            let n = edges.count();
            assert!(n >= free / 50, "seed {seed}, region {r}: {n} pools in {free} free columns");
            // Nobody has to swim for it, and nothing stands in it but reeds in the shallows.
            let mut reeds = 0;
            for &&(x, y, _) in &small {
                let (deep, t) = (w.surface_at(x) - y, w.get(x, y));
                assert!(!banked.contains(&x), "seed {seed}: a pool in the bank of a lake at {x}");
                assert!(deep <= 3 && (t == tile::AIR || t == tile::REED), "seed {seed}: {x}, {y}: {t}");
                reeds += i32::from(t == tile::REED);
                assert!(
                    t != tile::REED || w.liquid(x, y - 1).0 == 0,
                    "seed {seed}: a reed under water at {x}"
                );
            }
            assert!(reeds as usize >= free / 50, "seed {seed}, region {r}: {reeds} reeds");
            for c in &before {
                w.wake(c.0, c.1);
            }
            (0..600).for_each(|t| w.step(t));
            assert_eq!(wet(&w), before, "seed {seed}, region {r}: the water ran off");
            (fens, pools, lakes) = (fens + 1, pools + n, lakes + usize::from(!banked.is_empty()));
        }
    }
    println!("{pools} pools in {fens} regions of fen, {lakes} of them with a lake");
    assert!(fens >= 5 && lakes >= 3);
}

#[test]
fn building_and_climbing_go_on_above_the_old_sky() {
    let mut g = Game::new(5);
    let x = g.world.hearth.0 + 20;
    let top = g.world.surface_at(x);
    // A ladder far into the sky, laid as anyone would lay it.
    (top - 30..top).for_each(|y| g.world.put(x, y, tile::AIR));
    for y in (-150..top).rev() {
        g.world.ensure(region_of(x, y));
        assert!(g.can_place(item::LADDER, x, y, false), "nothing can be built at row {y}");
        g.world.set(x, y, tile::LADDER);
    }
    g.player.teleport(vec2(x as f32 + 0.5, -100.0));
    for _ in 0..60 * 4 {
        g.step(&Input { up: true, ..Default::default() });
        g.fx.clear();
    }
    assert!(g.player.body.pos.y < -108.0, "climbed to {}", g.player.body.pos.y);
    // There is something to find up there.
    let mut w = generate(5);
    (0..12).for_each(|r| w.ensure((r, -1)));
    assert!(w.places.iter().filter(|p| p.kind == PlaceKind::Loft).count() >= 3);
    assert!(!w.find_all(tile::SKYBLOOM).is_empty());
}

// ---- nothing ends a world -------------------------------------------------------------------------

/// Everyone falls and nobody is left.
fn wipe(g: &mut Game) {
    g.kin.clear();
    let at = g.player.body.pos;
    g.player.invuln = 0.0;
    g.hurt_player(9999.0, at, "The end of a test.");
    assert!(g.player.dead > 0.0);
}

#[test]
fn when_nobody_is_left_a_wanderer_finds_the_fire() {
    let mut g = Game::new(14);
    run(&mut g, 2.0);
    g.stores.add(item::COPPER_BAR, 30);
    g.opened[0] = true;
    g.stats.max_depth = 321;
    let old = g.ext.me.as_ref().unwrap().id;
    wipe(&mut g);
    // A quiet while first, long enough for a farewell.
    let (mut quiet, mut gone, mut t) = (0.0, false, 0.0);
    while g.ext.me.as_ref().is_none_or(|m| m.id == old) && t < 60.0 {
        g.step(&Input::default());
        gone |= g.fx.iter().any(|f| matches!(f, Fx::Alone));
        g.fx.clear();
        quiet += if g.ext.me.is_none() { DT } else { 0.0 };
        t += DT;
        assert!(g.mobs.is_empty() || !gone || g.ext.me.is_some(), "nothing hunts an empty hill");
    }
    assert!(gone && quiet >= 12.0, "{quiet} s of quiet");
    let me = g.ext.me.as_ref().expect("someone came");
    assert_ne!(me.id, old);
    assert!(!g.ended);
    assert!(g.player.hp > 50.0 && g.player.dead <= 0.0);
    assert!(g.player.bag.count(item::PICK_FLINT) == 1 && g.player.bag.count(item::BREAD) > 0);
    assert!((g.player.body.pos.x - g.world.hearth.0 as f32).abs() < 20.0);
    // What was built and won is still there.
    assert!(g.stores.get(item::COPPER_BAR) >= 30 && g.opened[0]);
    assert_eq!(g.stats.max_depth, 321);
    assert!(!g.world.find_all(tile::GRAVE).is_empty(), "a stone for whoever was lost");
    // The first day is quiet: standing still at home is safe.
    assert!(g.calm() && g.ext.next_raid > g.day + 1 && g.next_tide > g.day + 1);
    run(&mut g, super::game::DAY_SECS);
    assert!(g.ext.me.is_some() && g.stats.deaths <= 1, "{} fell again", g.stats.deaths);
    assert!(!g.ext.wanderers.is_empty(), "others are on the road");
    // And it can all happen again, also after a save in the middle of the quiet.
    wipe(&mut g);
    run(&mut g, 8.0);
    assert!(g.ext.me.is_none());
    let mut b = save::decode(&save::encode(&g)).unwrap();
    run(&mut b, 15.0);
    assert!(b.ext.me.is_some());
    assert_eq!(b.ext.wipes, 2);
}

#[test]
fn a_wipe_with_a_guest_brings_a_wanderer_for_each() {
    let both = |g: &mut Game, secs: f32| {
        for _ in 0..(secs / DT) as usize {
            g.step_with(&Input::default(), &[Input::default()]);
            g.fx.clear();
        }
    };
    let mut g = Game::new(15);
    let i = g.add_guest(7);
    g.kin.clear();
    // The guest falls first. The first Lantern still stands, so the guest is carried home.
    let hurt = |g: &mut Game, who: Option<usize>| {
        g.as_person(who, |g| {
            let at = g.player.body.pos;
            g.player.invuln = 0.0;
            g.hurt_player(9999.0, at, "The end of a test.");
        });
    };
    hurt(&mut g, Some(i));
    both(&mut g, 5.0);
    let guest = &g.ext.guests[i];
    assert!(guest.me.is_some() && guest.player.dead <= 0.0, "{} {}", guest.me.is_some(), guest.player.dead);
    assert_eq!(g.ext.wipes, 0);
    hurt(&mut g, Some(i));
    hurt(&mut g, None);
    both(&mut g, 6.0);
    assert!(g.ext.me.is_none() && g.ext.guests[i].me.is_none(), "both are gone");
    assert_eq!(g.ext.wipes, 1, "one loss, told once");
    both(&mut g, 16.0);
    let (a, b) = (g.ext.me.as_ref().unwrap().id, g.ext.guests[i].me.as_ref().unwrap().id);
    assert_ne!(a, b, "one wanderer each");
    assert!(g.player.dead <= 0.0 && g.ext.guests[i].player.dead <= 0.0);
    assert_eq!(g.ext.wipes, 1);
    assert_eq!(g.persons().len(), 2);
}

// ---- creatures with ways of their own -----------------------------------------------------------

fn beast(g: &mut Game, name: &str, at: Vec2) -> usize {
    g.spawn_mob(creature(name), at, false)
}
/// Plays while the player stands still, and says when `f` is true.
fn until(g: &mut Game, secs: f32, input: &Input, f: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..(secs / DT) as usize {
        g.mobs.truncate(1);
        g.player.hp = g.player.hp.max(60.0);
        g.step(input);
        g.fx.clear();
        if f(g) {
            return true;
        }
    }
    false
}

#[test]
fn a_tetherling_reels_in_whoever_walks_under_it() {
    let mut g = hall(3, 60, 900);
    let i = beast(&mut g, "tetherling", vec2(60.5, 893.0 + g_h("tetherling") + 0.02));
    g.player.teleport(vec2(61.5, 901.0));
    let _ = i;
    assert!(until(&mut g, 8.0, &Input::default(), |g| g.player.body.pos.y < 898.5), "lifted off the floor");
    // A blow parts the thread.
    let at = g.player.body.center();
    g.hurt_mob(0, 5.0, at, 1.0, true);
    g.step(&Input::default());
    assert_eq!(g.mobs[0].phase, 0);
}
fn g_h(name: &str) -> f32 {
    db().creatures[creature(name) as usize].h
}

#[test]
fn a_brinewalker_is_only_soft_when_it_strikes() {
    let mut g = hall(3, 60, 900);
    beast(&mut g, "brinewalker", vec2(67.5, 901.0));
    let (hp, at) = (g.mobs[0].hp, g.player.body.center());
    g.hurt_mob(0, 30.0, at, 3.0, true);
    assert_eq!(g.mobs[0].hp, hp, "shut tight");
    assert!(until(&mut g, 12.0, &Input::default(), |g| g.mobs[0].phase == 2), "it opens to lunge");
    g.hurt_mob(0, 30.0, at, 3.0, true);
    assert!(g.mobs[0].hp < hp - 10.0);
}

#[test]
fn a_stumpling_waits_until_you_are_close() {
    let mut g = hall(3, 60, 900);
    beast(&mut g, "stumpling", vec2(69.5, 901.0));
    assert!(!until(&mut g, 4.0, &Input::default(), |g| g.mobs[0].phase == 1), "it gives nothing away");
    g.player.teleport(vec2(67.0, 901.0));
    assert!(until(&mut g, 1.0, &Input::default(), |g| g.mobs[0].phase == 1));
}

#[test]
fn a_gnawer_takes_things_and_dropping_it_gives_them_back() {
    let mut g = hall(3, 60, 900);
    g.player.bag = super::inv::Bag::default();
    g.player.bag.add(item::COPPER_ORE, 40);
    beast(&mut g, "gnawer", vec2(66.5, 901.0));
    assert!(until(&mut g, 10.0, &Input::default(), |g| g.mobs[0].phase == 1), "it never stole");
    let left = g.player.bag.count(item::COPPER_ORE);
    assert!(left < 40);
    g.hurt_mob(0, 9999.0, vec2(60.0, 900.0), 1.0, true);
    let lying: u32 = g.drops.iter().filter(|d| d.id == item::COPPER_ORE).map(|d| d.n).sum();
    assert_eq!(left + lying, 40, "all of it comes back");
}

#[test]
fn a_latecomer_walks_where_you_walked() {
    let mut g = hall(3, 60, 900);
    g.player.teleport(vec2(48.5, 901.0));
    beast(&mut g, "latecomer", vec2(47.5, 900.0));
    let mut near = f32::MAX;
    for _ in 0..60 * 3 {
        g.mobs.truncate(1);
        g.step(&Input { x: 1.0, ..Default::default() });
        g.fx.clear();
        near = near.min(g.mobs[0].body.center().distance(g.player.body.center()));
    }
    assert!(g.player.hp > 99.0, "nobody who keeps walking is caught");
    // Standing still it arrives.
    assert!(until(&mut g, 8.0, &Input::default(), |g| {
        g.mobs[0].body.center().distance(g.player.body.center()) < 1.2
    }));
}

#[test]
fn a_burrower_comes_up_from_below() {
    let mut g = hall(3, 60, 900);
    for y in 901..925 {
        (40..80).for_each(|x| {
            g.world.put(x, y, tile::STONE);
            g.world.set_liquid(x, y, 0, false);
        });
    }
    beast(&mut g, "burrower", vec2(66.5, 908.0));
    g.mobs[0].goal = Some(g.player.body.center());
    g.mobs[0].mind = 30.0;
    assert!(until(&mut g, 15.0, &Input::default(), |g| g.mobs[0].phase == 1), "it bursts up");
    assert!(until(&mut g, 4.0, &Input::default(), |g| g.mobs[0].phase == 2), "then lies winded");
}

#[test]
fn a_wayfly_leads_to_something_unfound() {
    let mut g = hall(3, 60, 900);
    g.world.places.retain(|p| p.kind.lasting());
    g.world.places.push(super::world::Place {
        name: "Test".into(),
        kind: PlaceKind::Vault,
        x: 110,
        y: 880,
        r: 5,
        found: false,
    });
    beast(&mut g, "wayfly", vec2(62.5, 898.0));
    let before = g.mobs[0].body.pos.distance(vec2(110.0, 880.0));
    until(&mut g, 5.0, &Input::default(), |_| false);
    let after = g.mobs[0].body.pos.distance(vec2(110.0, 880.0));
    assert!(after < before - 3.0, "{before} to {after}");
    // It waits for whoever follows.
    assert!(g.mobs[0].body.pos.distance(g.player.body.pos) < 14.0);
}

#[test]
fn a_sleeper_wakes_to_noise_and_stays_down_once_beaten() {
    let mut g = hall(3, 60, 900);
    g.world.places.retain(|p| p.kind.lasting());
    g.world.places.push(super::world::Place {
        name: "Bed".into(),
        kind: PlaceKind::Sleeper,
        x: 66,
        y: 900,
        r: 9,
        found: false,
    });
    run(&mut g, 2.0);
    let old = creature("old_sleeper");
    assert_eq!(g.mobs.iter().filter(|m| m.kind == old).count(), 1);
    run(&mut g, 3.0);
    let i = g.mobs.iter().position(|m| m.kind == old).unwrap();
    assert_eq!(g.mobs[i].phase, 0, "quiet feet let it lie");
    let at = g.player.body.center();
    g.step(&Input { call_hit: true, ..Default::default() });
    run(&mut g, 0.3);
    let i = g.mobs.iter().position(|m| m.kind == old).unwrap();
    assert_eq!(g.mobs[i].phase, 1, "a shout wakes it");
    g.hurt_mob(i, 1e9, at, 1.0, true);
    run(&mut g, 3.0);
    assert!(!g.mobs.iter().any(|m| m.kind == old), "it does not come back");
}

#[test]
fn every_hollow_of_a_new_world_has_its_sleeper() {
    let old = creature("old_sleeper");
    let mut hollows = 0;
    for seed in 1..7 {
        let mut g = Game::new(seed);
        g.kin.clear();
        (g.next_tide, g.ext.next_raid) = (99_999, 99_999);
        for b in 0..3 {
            (-2..3).for_each(|r| g.world.ensure((r, b)));
        }
        let of = |p: &&super::world::Place| p.kind == PlaceKind::Sleeper;
        let at: Vec<(i32, i32)> = g.world.places.iter().filter(of).map(|p| (p.x, p.y)).collect();
        assert!(!at.is_empty(), "seed {seed}: nobody sleeps within two regions of home");
        hollows += at.len();
        for (x, y) in at {
            // From the edge of its hollow, a second after coming near.
            g.mobs.clear();
            g.player.teleport(vec2(x as f32 - 19.5, y as f32 + 4.0));
            g.keep_world();
            (g.player.hp, g.player.dead) = (100.0, 0.0);
            run(&mut g, 1.5);
            let here = |m: &&super::mobs::Mob| g.ext.dens.get(&m.id) == Some(&(x, y));
            let m: Vec<_> = g.mobs.iter().filter(|m| m.kind == old).filter(here).collect();
            assert_eq!(m.len(), 1, "seed {seed}: sleepers in the hollow at {x}, {y}");
            assert_eq!(m[0].phase, 0, "seed {seed}: it is awake at {x}, {y}");
            assert!(m[0].body.ground, "seed {seed}: it hangs in the air at {x}, {y}");
            assert!(m[0].body.pos.distance(vec2(x as f32 + 0.5, y as f32 + 1.0)) < 3.0);
        }
    }
    println!("{hollows} hollows in 6 worlds");
}

// ---- places with something to do ----------------------------------------------------------------

#[test]
fn listening_and_blind_vaults_open_when_all_three_stones_wake() {
    for (kind, stone) in [(PlaceKind::CallVault, tile::CALLSTONE), (PlaceKind::LightVault, tile::LIGHTSTONE)]
    {
        let mut g = None;
        'found: for seed in 1..12 {
            let mut w = Game::new(seed);
            for b in 0..3 {
                for r in -1..2 {
                    w.world.ensure((r, b));
                }
            }
            if let Some(p) = w.world.places.iter().find(|p| p.kind == kind) {
                let at = (p.x, p.y);
                g = Some((w, at));
                break 'found;
            }
        }
        let (mut g, (x, y)) = g.expect("one of these in a dozen worlds");
        let near = |g: &Game, t| -> Vec<(i32, i32)> {
            (y - 14..y + 10)
                .flat_map(|yy| (x - 24..x + 24).map(move |xx| (xx, yy)))
                .filter(|p| g.world.get(p.0, p.1) == t)
                .collect()
        };
        let stones = near(&g, stone);
        assert_eq!(stones.len(), 3);
        assert_eq!(near(&g, tile::GATEBAR).len(), 6);
        for (i, s) in stones.iter().enumerate() {
            assert_eq!(near(&g, tile::GATEBAR).len(), 6, "shut after {i}");
            let c = super::game::tile_center(s.0, s.1);
            if kind == PlaceKind::CallVault {
                g.stones_hear(c, 2.0);
            } else {
                g.stones_see(s.0 + 1, s.1, tile::TORCH);
            }
        }
        assert!(near(&g, tile::GATEBAR).is_empty(), "the bars are gone");
    }
}

#[test]
fn a_lift_is_mended_once_and_then_rides_both_ways() {
    let mut g = hall(3, 60, 900);
    (870..=893).for_each(|y| (59..62).for_each(|x| g.world.put(x, y, tile::AIR)));
    g.world.put(60, 900, tile::LIFT);
    g.world.put(60, 874, tile::LIFT);
    (59..62).for_each(|x| g.world.put(x, 875, tile::PLATFORM));
    assert!(g.use_works(60, 900));
    assert_eq!(g.world.meta(60, 900), 0, "not without parts");
    for (i, n) in [(item::ROPE, 6), (item::PLANKS, 10), (item::COPPER_BAR, 2)] {
        g.player.bag.add(i, n);
    }
    assert!(g.use_works(60, 900));
    assert_eq!((g.world.meta(60, 900), g.world.meta(60, 874)), (1, 1));
    assert!(g.use_works(60, 900));
    assert!((g.player.body.pos.y - 875.0).abs() < 1.0, "{}", g.player.body.pos.y);
    assert!(g.use_works(60, 874));
    assert!((g.player.body.pos.y - 901.0).abs() < 1.0);
    // An old cart gives its load once.
    g.world.put(64, 900, tile::CART);
    assert!(g.use_works(64, 900));
    let n = g.drops.len();
    assert!(n >= 2 && !g.use_works(64, 900));
}

#[test]
fn new_ground_has_all_its_places_and_creatures() {
    let mut kinds = std::collections::HashSet::new();
    let mut land = std::collections::HashSet::new();
    for seed in 1..5 {
        let mut w = generate(seed);
        for b in 0..5 {
            (-3..4).for_each(|r| w.ensure((r, b)));
        }
        (4..30).for_each(|r| w.ensure((r, 0)));
        kinds.extend(w.places.iter().map(|p| format!("{:?}", p.kind)));
        land.extend((0..40).map(|r| w.climate_at(r * R)));
    }
    for k in ["Ruin", "Works", "Bridge", "CallVault", "LightVault", "Sleeper", "Tower"] {
        assert!(kinds.contains(k), "no {k} in {kinds:?}");
    }
    assert_eq!(land.len(), 8, "{land:?}");
    // Every biome that is dealt has rock, ore and somebody living in it.
    for b in &db().biomes {
        assert!(
            db().creatures.iter().any(|c| c.biomes.contains(&b.id) && c.weight > 0),
            "{:?} is empty",
            b.id
        );
        assert!(tile_def(b.stone_id).solid);
    }
}

#[test]
fn distance_makes_the_hills_harder_and_richer() {
    let g = Game::new(3);
    let d = &db().creatures[creature("boar") as usize];
    let at = |x: i32| g.world.dmg_of(d, 10.0, vec2(x as f32, 60.0));
    let hx = g.world.hearth.0;
    assert_eq!((at(hx), at(hx + 900)), (10.0, 10.0), "home is gentle");
    assert!(at(hx + 5_000) > 12.0 && at(hx - 20_000) > at(hx + 5_000));
    assert!(g.world.plenty(hx + 20_000, 60) > 1.5);
    assert!(at(hx + 1_000_000).is_finite());
}

/// Ground made ahead waits for whoever asked, however much other worlds in the same process ask for.
#[test]
fn ground_made_ahead_is_not_thrown_away_by_others() {
    let (mine, other) = (generate(31), generate(32));
    super::worldgen::prepare(&mine, (40, 1));
    for r in 0..24 {
        super::worldgen::prepare(&other, (60 + r, -1));
    }
    let start = std::time::Instant::now();
    let made = loop {
        if let Some(m) = super::worldgen::ready(&mine, (40, 1)) {
            break Some(m);
        }
        super::worldgen::prepare(&other, (90, -1));
        if start.elapsed().as_secs() > 60 {
            break None;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    assert!(made.is_some(), "it was thrown away");
}
