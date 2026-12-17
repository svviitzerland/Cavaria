//! Whole-simulation tests: play for minutes in milliseconds and check nothing breaks.
use super::body::DT;
use super::db::{item, tile};
use super::game::{Cmd, Game, MarkKind};
use super::kin::{Role, Task};
use super::player::Input;
use super::save;
use super::songs::{DeedKind, Theme};
use super::world::PlaceKind;
use glam::vec2;

fn run(g: &mut Game, secs: f32, input: &Input) {
    for _ in 0..(secs / DT) as usize {
        g.step(input);
        g.fx.clear();
    }
}

#[test]
fn simulation_is_deterministic_and_saves_round_trip() {
    let mut a = Game::new(42, None);
    let i = Input { x: 1.0, jump: true, ..Default::default() };
    run(&mut a, 20.0, &i);
    let bytes = save::encode(&a);
    assert!(bytes.len() < 1_000_000, "{}", bytes.len());
    let mut b = save::decode(&bytes).unwrap();
    assert_eq!(a.player.body.pos, b.player.body.pos);
    assert_eq!(a.world.parts().regions, b.world.parts().regions);
    let mut c = Game::new(42, None);
    run(&mut c, 20.0, &i);
    assert_eq!(a.player.body.pos, c.player.body.pos);
    assert_eq!(a.kin[0].body.pos, c.kin[0].body.pos);
    run(&mut b, 5.0, &i);
    assert!(save::decode(b"nonsense").is_err());
}

#[test]
fn digging_down_works_and_builds_flow() {
    let mut g = Game::new(5, None);
    g.player.bag.0[0] = Some(super::inv::Stack { id: item::PICK_COPPER, n: 1 });
    g.player.sel = 0;
    g.player.body.pos.x += 14.0;
    let start = g.player.body.pos.y;
    let mut best = 0;
    for _ in 0..60 * 25 {
        let aim = g.player.body.pos + vec2(0.0, 1.5);
        g.step(&Input { main: true, aim, ..Default::default() });
        best = best.max(g.player.flow);
        g.fx.clear();
    }
    assert!(g.player.body.pos.y > start + 12.0, "{} -> {}", start, g.player.body.pos.y);
    assert!(best >= 10, "flow {best}");
}

#[test]
fn digging_sideways_leaves_a_walkable_tunnel() {
    let mut g = Game::new(5, None);
    // Stand in a pocket inside solid ground.
    let (x, y) = (g.world.hearth.0 + 16, g.world.hearth.1 + 10);
    for dx in -4..40 {
        for dy in -4..5 {
            g.world.put(x + dx, y + dy, tile::DIRT);
        }
    }
    g.world.put(x, y, tile::AIR);
    g.world.put(x, y - 1, tile::AIR);
    g.player.body.pos = vec2(x as f32 + 0.5, y as f32 + 1.0);
    g.player.bag.0[0] = Some(super::inv::Stack { id: item::SHOVEL_FLINT, n: 1 });
    g.player.sel = 0;
    for _ in 0..60 * 12 {
        let aim = g.player.body.center() + vec2(12.0, 0.0);
        g.step(&Input { main: true, x: 1.0, aim, ..Default::default() });
        g.fx.clear();
    }
    assert!(g.player.body.pos.x > x as f32 + 8.0, "moved {}", g.player.body.pos.x - x as f32);
}

#[test]
fn kin_dig_marks_build_plans_and_bring_everything_home() {
    let mut g = Game::new(11, None);
    let (hx, hy) = g.world.hearth;
    let before = g.stores.get(item::DIRT);
    g.stores.add(item::PICK_FLINT, 1);
    g.stores.add(item::SHOVEL_FLINT, 1);
    for y in hy + 1..=hy + 4 {
        for x in hx + 6..=hx + 9 {
            g.world.put(x, y, tile::DIRT);
        }
    }
    g.command(Cmd::Mark(MarkKind::Dig, (hx + 6, hy + 1), (hx + 9, hy + 4)));
    assert_eq!(g.marks.len(), 16);
    run(&mut g, 120.0, &Input::default());
    let left = g.marks.len();
    assert!(
        left == 0,
        "{left} marks left; thoughts: {:?}",
        g.kin.iter().map(|k| &k.thought).collect::<Vec<_>>()
    );
    run(&mut g, 40.0, &Input::default());
    assert!(g.stores.get(item::DIRT) > before, "dirt never reached the Stores");

    g.stores.add(item::PLANKS, 20);
    g.player.bag.add(item::PLANKS, 1);
    g.player.sel = g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == item::PLANKS)).unwrap();
    g.command(Cmd::Mark(MarkKind::Build, (hx - 8, hy - 2), (hx - 8, hy)));
    run(&mut g, 90.0, &Input::default());
    assert!((hy - 2..=hy).all(|y| g.world.get(hx - 8, y) == tile::PLANKS), "{:?}", g.marks);
}

#[test]
fn kin_fill_station_orders_from_the_stores() {
    use super::db::db;
    let mut g = Game::new(11, None);
    g.next_tide = 99;
    let (hx, hy) = g.world.hearth;
    // A workbench on the ground beside the Hearth.
    let x = hx + 4;
    let y = (hy - 6..hy + 6).find(|y| !g.world.solid(x, *y) && g.world.solid(x, y + 1)).unwrap();
    g.world.put(x, y, tile::WORKBENCH);
    let door = db().recipes.iter().position(|r| r.out == item::DOOR).unwrap();
    let planks = db().recipes.iter().position(|r| r.out == item::PLANKS).unwrap();
    g.command(Cmd::Order(planks, 3));
    assert!(g.ext.work.is_empty(), "hand recipes are never ordered");
    g.command(Cmd::Order(door, 3));
    g.command(Cmd::Order(door, -1));
    assert_eq!(g.ext.work, vec![(door as u16, 2)]);
    // Nothing to pay with yet: the order waits.
    let had = g.stores.get(item::PLANKS);
    g.stores.take(item::PLANKS, had);
    run(&mut g, 20.0, &Input::default());
    assert_eq!(g.stores.get(item::DOOR), 0);
    g.stores.add(item::PLANKS, 40);
    for k in &mut g.kin {
        k.gear.jobs = [0, 0, 0, 3, 0];
    }
    run(&mut g, 90.0, &Input::default());
    assert_eq!(g.stores.get(item::DOOR), 2, "{:?}", g.kin.iter().map(|k| &k.thought).collect::<Vec<_>>());
    assert!(g.ext.work.is_empty());
    assert_eq!(g.stores.get(item::PLANKS), 40 - 12);
}

#[test]
fn a_colony_survives_alone_for_days_without_getting_stuck() {
    for seed in [1, 2, 3] {
        let mut g = Game::new(seed, None);
        g.next_tide = 99;
        g.stores.add(item::BERRY, 200);
        run(&mut g, 600.0 * 2.0, &Input::default());
        assert!(g.kin.len() >= 3, "seed {seed}: {} kin", g.kin.len());
        for k in &g.kin {
            assert!(k.food > 5.0, "{} starves: {:?} {}", k.name, k.task, k.thought);
            assert!(!g.world.solid(k.tile().0, k.tile().1), "{} is inside rock", k.name);
        }
    }
}

#[test]
fn followers_keep_up_and_come_along() {
    let mut g = Game::new(9, None);
    let id = g.kin[0].id;
    g.command(Cmd::Follow(id));
    run(&mut g, 6.0, &Input { x: 1.0, jump: true, ..Default::default() });
    run(&mut g, 4.0, &Input::default());
    let d = g.kin[0].body.pos.distance(g.player.body.pos);
    assert!(d < 12.0, "{d} {:?} {}", g.kin[0].task, g.kin[0].thought);
}

fn armed(seed: u64) -> Game {
    let mut g = Game::new(seed, None);
    g.next_tide = 99;
    g.record(DeedKind::Death, "Bo Wick", "Fell.", "", 0);
    g.record(DeedKind::Rescue, "Al Wick", "Bo", "", 0);
    g.record(DeedKind::Warden, "Al Wick", "thing", "", 0);
    let ids = g.deeds.iter().map(|d| d.id).collect();
    g.command(Cmd::Weave(ids));
    g
}

#[test]
fn songs_empower_and_a_bell_opens_the_next_layer() {
    let mut g = armed(21);
    assert_eq!(g.songs.len(), 1);
    assert!(g.deeds.is_empty());
    assert_eq!(g.songs[0].theme, Theme::Valor);
    assert!(g.powers.of(Theme::Valor) > 0.3);
    let bell = g
        .world
        .places
        .iter()
        .find(|p| p.kind == PlaceKind::Bell && g.world.layer_index(p.y) == 0)
        .unwrap()
        .clone();
    g.command(Cmd::Travel(bell.x + 2, bell.y));
    let seal = g.world.layers[0].bottom;
    let span = |g: &Game| {
        let r = g.world.hot_regions();
        r[0] * super::world::R..(r[r.len() - 1] + 1) * super::world::R
    };
    let count = |g: &Game| span(g).filter(|x| g.world.get(*x, seal) == tile::STILLSTONE).count();
    assert!(count(&g) > 350);
    g.command(Cmd::Perform(0));
    assert!(g.siege.is_some());
    for _ in 0..60 * 240 {
        // An invulnerable stand-in for a competent player.
        g.player.hp = 100.0;
        if g.tick.is_multiple_of(30) {
            let at = g.player.body.center();
            for i in 0..g.mobs.len() {
                g.hurt_mob(i, 12.0, at, 3.0, true);
            }
        }
        g.step(&Input::default());
        for f in g.fx.drain(..) {
            if let super::game::Fx::Toast { title, body, .. } = f {
                println!("{title}: {body}");
            }
        }
        if g.rung[0] || g.siege.is_none() {
            break;
        }
    }
    assert!(g.rung[0], "siege: {:?}", g.siege);
    run(&mut g, 10.0, &Input::default());
    assert_eq!(count(&g), 0, "the seal should be gone");
    assert!(g.deeds.iter().any(|d| d.kind == DeedKind::Bell));
}

#[test]
fn noise_stirs_the_deep_and_silence_calms_it() {
    let mut g = Game::new(3, None);
    let l = g.world.layers[1];
    let at = vec2(200.0, (l.top + 40) as f32);
    for _ in 0..40 {
        g.noise(at, 1.0, true);
    }
    let loud = g.stir;
    assert!(loud > 10.0);
    run(&mut g, 10.0, &Input::default());
    assert!(g.stir < loud - 10.0);
}

#[test]
fn tides_end_and_are_remembered() {
    let mut g = Game::new(4, None);
    for k in &mut g.kin {
        k.role = Role::Guard;
    }
    g.day = g.next_tide;
    g.time = 0.69;
    run(&mut g, 100.0, &Input::default());
    assert_eq!(g.stats.tides, 1);
    assert!(g.tide.is_none());
    assert!(g.next_tide > g.day);
}

#[test]
fn a_fallen_kin_can_be_lost_and_is_mourned() {
    let mut g = Game::new(6, None);
    g.hurt_kin(0, 999.0, "Test.");
    assert!(g.kin[0].downed > 0.0);
    // Strand the others so nobody can help.
    for k in &mut g.kin[1..] {
        k.hp = 0.0;
        k.downed = 999.0;
    }
    run(&mut g, 100.0, &Input::default());
    assert_eq!(g.kin.len(), 2);
    assert!(g.deeds.iter().any(|d| d.kind == DeedKind::Death));
    assert!(!g.world.find_all(tile::GRAVE).is_empty());
    assert!(g.saga().contains("died."));
}

#[test]
fn every_event_runs_safely() {
    let mut g = Game::new(8, None);
    for e in 0..12 {
        g.run_event(e);
        run(&mut g, 1.0, &Input::default());
    }
    assert!(g.kin.iter().all(|k| k.task != Task::Help(0)));
}

#[test]
fn step_cost_stays_small() {
    let mut g = Game::new(2, None);
    run(&mut g, 5.0, &Input::default());
    let t = std::time::Instant::now();
    run(&mut g, 30.0, &Input::default());
    let per = t.elapsed().as_secs_f32() * 1000.0 / 1800.0;
    println!("{per:.3} ms per step");
    assert!(per < 4.0, "{per} ms");
}

/// `CAVARIA_OLD_SAVE=path cargo test old_saves -- --ignored` checks a save from the first release.
#[test]
#[ignore = "needs the local save copies in the scratchpad"]
fn old_saves_open_and_grow() {
    let Some(p) = std::env::var_os("CAVARIA_OLD_SAVE") else { return };
    let mut g = save::load(std::path::Path::new(&p)).expect("an old save opens");
    let (hx, hy) = g.world.hearth;
    assert_eq!(g.world.get(hx, hy), tile::HEARTH, "home is where it was");
    let before = g.world.places.len();
    // Walk far east, past where the old world ended.
    for x in [600, 900, 1300] {
        g.player.teleport(vec2(x as f32, 20.0));
        g.keep_world();
    }
    assert!(g.world.places.len() > before, "new land has new places");
    let edge = (g.world.surface_at(399) - g.world.surface_at(400)).abs();
    assert!(edge < 14, "a cliff of {edge} at the old edge");
    let again = save::decode(&save::encode(&g)).expect("and saves again");
    assert_eq!(again.world.get(hx, hy), tile::HEARTH);
    println!("old save: {} places, kin {}, day {}", again.world.places.len(), again.kin.len(), again.day);
}

#[test]
fn a_quick_tap_still_clears_a_step() {
    // Two taps: one held a single tick. Both must rise more than a tile and a half.
    for held in [1usize, 20] {
        let mut g = Game::new(3, None);
        for _ in 0..90 {
            g.step(&Input::default());
        }
        assert!(g.player.body.ground);
        let y = g.player.body.pos.y;
        let mut top = y;
        for t in 0..60 {
            let i = Input { jump_hit: t == 0, jump: t < held, ..Default::default() };
            g.step(&i);
            top = top.min(g.player.body.pos.y);
        }
        assert!(y - top > 1.5, "held {held}: rose {}", y - top);
    }
}

#[test]
fn colony_extras_survive_new_fields() {
    // A save whose extras lack a field this build knows about still opens with everything else.
    let mut g = Game::new(9, None);
    run(&mut g, 5.0, &Input::default());
    g.ext.felled = 7;
    g.ext.nature.fished = 3;
    let named = ron::to_string(&g.ext).unwrap().replace("fished:3,", "");
    let back: super::colony::Ext = ron::from_str(&named).unwrap();
    assert_eq!((back.felled, back.nature.fished), (7, 0));
    let b = save::encode(&g);
    let h = save::decode(&b).unwrap();
    assert_eq!((h.ext.felled, h.ext.nature.fished), (7, 3));
}

#[test]
fn a_sleeper_falls_and_wakes_when_the_floor_is_dug_away() {
    let mut g = Game::new(4, None);
    let (hx, _) = g.world.hearth;
    let x = hx + 6;
    let y = g.world.surface_at(x) - 1;
    for dx in -2..=2 {
        g.world.set(x + dx, y + 1, tile::DIRT);
        g.world.set(x + dx, y, tile::AIR);
    }
    let k = &mut g.kin[0];
    k.body.pos = vec2(x as f32 + 0.5, (y + 1) as f32);
    k.body.was = k.body.pos;
    k.route.clear();
    k.step = 0;
    k.task = Task::Sleep;
    k.asleep = true;
    run(&mut g, 1.0, &Input::default());
    assert!(g.kin[0].asleep, "should be sleeping on firm ground");
    // Dig a hole three wide and three deep under the sleeper, as in a player's report.
    for d in 1..=3 {
        for dx in -1..=1 {
            g.world.set(x + dx, y + d, tile::AIR);
        }
    }
    run(&mut g, 0.6, &Input::default());
    let k = &g.kin[0];
    assert!(!k.asleep, "woke when the floor went");
    assert!(k.body.pos.y > (y + 2) as f32, "fell into the hole: y {} floor was {}", k.body.pos.y, y + 1);
}

#[test]
fn only_what_is_in_front_can_be_struck() {
    let mut g = Game::new(6, None);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 30, hy - 30);
    for dx in -3..8 {
        for dy in -3..3 {
            g.world.set(x + dx, y + dy, tile::AIR);
        }
    }
    g.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
    let eye_row = y;
    g.world.set(x + 2, eye_row, tile::STONE);
    g.world.set(x + 3, eye_row, tile::STONE);
    // Aiming at the second block hits the first.
    let aim = vec2(x as f32 + 3.5, eye_row as f32 + 0.5);
    assert_eq!(g.dig_target(aim), Some((x + 2, eye_row)));
    // A corner sealed by two blocks stops the line: the block behind it is out of reach.
    g.world.set(x + 2, eye_row, tile::AIR);
    g.world.set(x + 3, eye_row, tile::AIR);
    g.world.set(x + 1, eye_row - 1, tile::STONE);
    g.world.set(x, eye_row - 1, tile::AIR);
    g.world.set(x + 1, eye_row, tile::AIR);
    g.world.set(x + 2, eye_row - 2, tile::STONE);
    g.world.set(x + 1, eye_row - 2, tile::STONE);
    g.world.set(x + 2, eye_row - 1, tile::STONE);
    let behind = vec2(x as f32 + 2.5, eye_row as f32 - 1.5);
    let hit = g.dig_target(behind);
    assert!(hit != Some((x + 2, eye_row - 2)), "struck through a sealed corner: {hit:?}");
}

#[test]
fn the_lantern_passes_and_the_pack_goes_with_it() {
    let mut g = Game::new(8, None);
    let me = g.ext.me.as_ref().expect("a bearer").clone();
    assert_eq!(g.player.name, me.name);
    assert_eq!((g.player.body.w, g.player.body.h), (me.body.w, me.body.h), "one body for all");
    let n = g.kin.len();
    let torches = g.player.bag.count(item::TORCH) + 7;
    g.player.bag.add(item::TORCH, 7);
    let other = g.kin[0].clone();
    g.command(Cmd::Take(other.id));
    assert_eq!(g.ext.me.as_ref().map(|m| m.id), Some(other.id));
    assert_eq!(g.player.name, other.name);
    assert_eq!(g.kin.len(), n, "the old bearer rejoins the colony");
    assert!(g.kin.iter().any(|k| k.id == me.id));
    assert!(!g.kin.iter().any(|k| k.id == other.id));
    assert!(g.player.body.pos.distance(other.body.pos) < 0.01, "you are where they stood");
    assert_eq!(g.player.bag.count(item::TORCH), torches);
    // The world keeps running with the swapped people.
    for _ in 0..120 {
        g.step(&Input::default());
    }
    // A save keeps who carries it.
    let bytes = save::encode(&g);
    let back = save::decode(&bytes).expect("loads");
    assert_eq!(back.ext.me.as_ref().map(|m| m.id), Some(other.id));
}

#[test]
fn a_fallen_bearer_hands_the_lantern_on() {
    let mut g = Game::new(9, None);
    let me = g.ext.me.as_ref().unwrap().id;
    g.player.invuln = 0.0;
    g.hurt_player(10_000.0, g.player.body.pos, "a test");
    for _ in 0..(6.0 / DT) as usize {
        g.step(&Input::default());
    }
    let now = g.ext.me.as_ref().unwrap().id;
    assert_ne!(now, me, "someone else carries the Lantern");
    assert!(g.player.dead <= 0.0 && g.player.hp > 0.0);
    let fallen = g.kin.iter().find(|k| k.id == me).expect("the fallen lies among the Kin");
    assert!(fallen.downed > 0.0, "and waits to be carried home");
}
