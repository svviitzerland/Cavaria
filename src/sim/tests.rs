//! Whole-simulation tests: play for minutes in milliseconds and check nothing breaks.
use super::body::DT;
use super::db::{item, tile};
use super::game::{Cmd, Game, MarkKind};
use super::kin::{Role, Task};
use super::player::Input;
use super::save;
use super::tales::Tone;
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
    let mut a = Game::new(42);
    let i = Input { x: 1.0, jump: true, ..Default::default() };
    run(&mut a, 20.0, &i);
    let bytes = save::encode(&a);
    assert!(bytes.len() < 1_000_000, "{}", bytes.len());
    let mut b = save::decode(&bytes).unwrap();
    assert_eq!(a.player.body.pos, b.player.body.pos);
    assert_eq!(a.world.parts().0.regions, b.world.parts().0.regions);
    let mut c = Game::new(42);
    run(&mut c, 20.0, &i);
    assert_eq!(a.player.body.pos, c.player.body.pos);
    assert_eq!(a.kin[0].body.pos, c.kin[0].body.pos);
    run(&mut b, 5.0, &i);
    assert!(save::decode(b"nonsense").is_err());
}

/// Coming back to a world is not a fall from the top of the sky, on the ground or in the air.
#[test]
fn opening_a_world_hurts_nobody() {
    let mut g = Game::new(7);
    run(&mut g, 2.0, &Input::default());
    for up in [0.0, 6.0] {
        g.player.teleport(g.player.body.pos - vec2(0.0, up));
        let mut back = save::decode(&save::encode(&g)).unwrap();
        let hp = back.player.hp;
        run(&mut back, 2.0, &Input::default());
        assert!(back.player.body.ground, "landed");
        assert!(back.player.hp >= hp, "{} of {hp} left, {up} tiles up", back.player.hp);
    }
}

#[test]
fn digging_down_works_and_builds_flow() {
    let mut g = Game::new(5);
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
    let mut g = Game::new(5);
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
    let mut g = Game::new(12);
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
    // The Kin may have marked a room or a torch of their own by now.
    let ours = |p: &(i32, i32)| (hx + 6..=hx + 9).contains(&p.0) && (hy + 1..=hy + 4).contains(&p.1);
    let left = g.marks.keys().filter(|p| ours(p)).count();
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
    let mut g = Game::new(11);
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
    assert_eq!(g.ext.work, [] as [(u16, u32); 0]);
    // Kin now also make and use planks for their own chores, so the planks left are not checked.
}

#[test]
fn a_colony_survives_alone_for_days_without_getting_stuck() {
    for seed in [1, 2, 3] {
        let mut g = Game::new(seed);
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
    let mut g = Game::new(9);
    let id = g.kin[0].id;
    g.command(Cmd::Follow(id));
    run(&mut g, 6.0, &Input { x: 1.0, jump: true, ..Default::default() });
    run(&mut g, 4.0, &Input::default());
    let d = g.kin[0].body.pos.distance(g.player.body.pos);
    assert!(d < 12.0, "{d} {:?} {}", g.kin[0].task, g.kin[0].thought);
}

#[test]
fn a_far_follower_walks_over_and_is_never_carried() {
    let mut g = Game::new(9);
    let id = g.kin[0].id;
    // Put them well out of the old 34-tile pull, on open ground.
    let (px, _) = g.player.body.tile();
    let x = px + 45;
    let y = (0..400)
        .find(|&y| g.world.solid(x, y + 1) && !g.world.solid(x, y) && !g.world.solid(x, y - 1))
        .unwrap();
    g.kin[0].body.pos = vec2(x as f32 + 0.5, y as f32 + 1.0);
    g.kin[0].reset_task();
    g.command(Cmd::Follow(id));
    let start = g.kin[0].body.pos.distance(g.player.body.pos);
    let mut last = g.kin[0].body.pos;
    for _ in 0..(40.0 / DT) as usize {
        g.step(&Input::default());
        let k = g.kin.iter().find(|k| k.id == id).unwrap();
        assert!(k.body.pos.distance(last) < 1.5, "jumped {} in a tick", k.body.pos.distance(last));
        last = k.body.pos;
    }
    let end = last.distance(g.player.body.pos);
    assert!(end < start - 20.0, "walked from {start} to {end}");
}

#[test]
fn a_follower_down_a_shaft_builds_a_way_up() {
    let mut g = Game::new(9);
    let id = g.kin[0].id;
    g.stores.add(item::PLATFORM, 20);
    // A sheer shaft, 12 deep, right beside the player: no way up on foot.
    let (px, py) = g.player.body.tile();
    let x = px + 4;
    for y in py - 3..=py + 12 {
        for dx in -1..=1 {
            g.world.set(x + dx, y, tile::AIR);
        }
        g.world.set(x - 2, y, tile::STONE);
        g.world.set(x + 2, y, tile::STONE);
    }
    g.world.set(x - 1, py + 13, tile::STONE);
    g.world.set(x, py + 13, tile::STONE);
    g.world.set(x + 1, py + 13, tile::STONE);
    g.kin[0].body.pos = vec2(x as f32 + 0.5, (py + 13) as f32);
    g.kin[0].reset_task();
    g.command(Cmd::Follow(id));
    let start = g.kin[0].body.pos.y;
    for _ in 0..(90.0 / DT) as usize {
        g.step(&Input::default());
    }
    let k = g.kin.iter().find(|k| k.id == id).unwrap();
    assert!(k.body.pos.y < start - 6.0, "still at the bottom: {start} -> {} ({})", k.body.pos.y, k.thought);
}

#[test]
fn a_seal_key_opens_the_next_layer() {
    let mut g = Game::new(21);
    g.next_tide = 99;
    // Without the key the shrine does nothing.
    let shrine = g
        .world
        .places
        .iter()
        .find(|p| p.kind == PlaceKind::Seal && g.world.layer_index(p.y) == 0)
        .unwrap()
        .clone();
    g.command(Cmd::Travel(shrine.x + 2, shrine.y));
    let seal = g.world.layers[0].bottom;
    let span = |g: &Game| {
        let r = g.world.hot_regions();
        r[0].0 * super::world::R..(r[r.len() - 1].0 + 1) * super::world::R
    };
    let count = |g: &Game| span(g).filter(|x| g.world.get(*x, seal) == tile::STILLSTONE).count();
    assert!(count(&g) > 350);
    g.command(Cmd::Unseal);
    assert!(g.siege.is_none(), "no key, no siege");
    g.player.bag.add(item::KEY_VEIN, 1);
    g.command(Cmd::Unseal);
    assert!(g.siege.is_none(), "the wrong key does nothing");
    g.player.bag.add(item::KEY_ROOT, 1);
    g.command(Cmd::Unseal);
    assert!(g.siege.is_some());
    assert_eq!(g.player.bag.count(item::KEY_ROOT), 0, "the key is spent");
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
        if g.opened[0] || g.siege.is_none() {
            break;
        }
    }
    assert!(g.opened[0], "siege: {:?}", g.siege);
    run(&mut g, 10.0, &Input::default());
    assert_eq!(count(&g), 0, "the seal should be gone");
    assert!(g.chronicle.iter().any(|c| c.1.contains("seal")), "{:?}", g.chronicle);
}

#[test]
fn noise_stirs_the_deep_and_silence_calms_it() {
    let mut g = Game::new(3);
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
    let mut g = Game::new(4);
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
    let mut g = Game::new(6);
    g.hurt_kin(0, 999.0, "Test.");
    assert!(g.kin[0].downed > 0.0);
    // Strand the others so nobody can help.
    for k in &mut g.kin[1..] {
        k.hp = 0.0;
        k.downed = 999.0;
    }
    run(&mut g, 100.0, &Input::default());
    assert_eq!(g.kin.len(), 2);
    assert!(g.chronicle.iter().any(|c| c.2 == Tone::Loss && c.1.contains("died.")));
    assert_ne!(g.world.find_all(tile::GRAVE), [] as [(i32, i32); 0]);
    assert!(g.chronicle.iter().any(|c| c.1.contains("died.")));
}

#[test]
fn every_event_runs_safely() {
    let mut g = Game::new(8);
    for e in 0..12 {
        g.run_event(e);
        run(&mut g, 1.0, &Input::default());
    }
    assert!(g.kin.iter().all(|k| k.task != Task::Help(0)));
}

#[test]
fn step_cost_stays_small() {
    let mut g = Game::new(2);
    run(&mut g, 5.0, &Input::default());
    let t = std::time::Instant::now();
    run(&mut g, 30.0, &Input::default());
    let per = t.elapsed().as_secs_f32() * 1000.0 / 1800.0;
    println!("{per:.3} ms per step");
    assert!(per < 4.0, "{per} ms");
}

#[test]
fn a_quick_tap_still_clears_a_step() {
    // Two taps: one held a single tick. Both must rise more than a tile and a half.
    for held in [1usize, 20] {
        let mut g = Game::new(3);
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
    let mut g = Game::new(9);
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
    let mut g = Game::new(4);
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
    let mut g = Game::new(6);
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
fn the_lantern_passes_and_each_kin_keeps_their_own_pack() {
    let mut g = Game::new(8);
    let me = g.ext.me.as_ref().expect("a bearer").clone();
    assert_eq!(g.player.name, me.name);
    assert_eq!((g.player.body.w, g.player.body.h), (me.body.w, me.body.h), "one body for all");
    let n = g.kin.len();
    let torches = g.player.bag.count(item::TORCH) + 7;
    g.player.bag.add(item::TORCH, 7);
    g.kin[0].gear.tool = Some(item::AXE_COPPER);
    let other = g.kin[0].clone();
    g.command(Cmd::Take(other.id));
    assert_eq!(g.player.held().map(|s| s.id), Some(item::AXE_COPPER), "their axe is in your hand");
    assert_eq!(g.player.bag.count(item::TORCH), 0, "your torches stayed with who carried them");
    let left = g.kin.iter().find(|k| k.id == me.id).unwrap();
    assert!(left.gear.tool.is_none_or(|t| t != item::AXE_COPPER));
    g.command(Cmd::Take(me.id));
    assert_eq!(g.player.bag.count(item::TORCH), torches, "back with your own pack");
    let back = g.kin.iter().find(|k| k.id == other.id).unwrap();
    assert_eq!(back.gear.tool, Some(item::AXE_COPPER), "and they have their axe again");
    g.command(Cmd::Take(other.id));
    assert_eq!(g.ext.me.as_ref().map(|m| m.id), Some(other.id));
    assert_eq!(g.player.name, other.name);
    assert_eq!(g.kin.len(), n, "the old bearer rejoins the colony");
    assert!(g.kin.iter().any(|k| k.id == me.id));
    assert!(!g.kin.iter().any(|k| k.id == other.id));
    assert!(g.player.body.pos.distance(other.body.pos) < 0.01, "you are where they stood");
    // The world keeps running with the swapped people.
    for _ in 0..120 {
        g.step(&Input::default());
    }
    // A save keeps who carries it.
    let bytes = save::encode(&g);
    let back = save::decode(&bytes).expect("loads");
    assert_eq!(back.ext.me.as_ref().map(|m| m.id), Some(other.id));
    assert!(
        back.ext.packs.iter().any(|(id, p)| *id == me.id && p.bag.count(item::TORCH) == torches),
        "packs are saved"
    );
}

#[test]
fn a_fallen_bearer_hands_the_lantern_on() {
    let mut g = Game::new(9);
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

// ---- 0.2 logic audit: one test per case, see docs/REVIEWS.md ------------------------------------

/// An open room of air over a stone floor, out of the way of home. Returns the floor row's y - 1
/// (the row people stand in) and the left x.
fn room(g: &mut Game, dx: i32, dy: i32, w: i32) -> (i32, i32) {
    let (hx, hy) = g.world.hearth;
    let (x0, y) = (hx + dx, hy + dy);
    for x in x0 - 2..x0 + w + 2 {
        for ty in y - 8..=y {
            g.world.set(x, ty, tile::AIR);
            g.world.set_liquid(x, ty, 0, false);
        }
        for ty in y + 1..y + 4 {
            g.world.set(x, ty, tile::STONE);
        }
    }
    (x0, y)
}
fn stand(g: &mut Game, i: usize, x: i32, y: i32) {
    let k = &mut g.kin[i];
    k.body.pos = vec2(x as f32 + 0.5, (y + 1) as f32);
    k.body.was = k.body.pos;
    k.body.vel = vec2(0.0, 0.0);
    k.reset_task();
}
/// Everyone but Kin `keep` is sent far away and told to stay put.
fn alone(g: &mut Game, keep: &[usize]) {
    let (hx, _) = g.world.hearth;
    for i in 0..g.kin.len() {
        if !keep.contains(&i) {
            let x = hx - 40 - i as i32 * 3;
            let (_, y) = room(g, x - hx, -30, 2);
            stand(g, i, x, y);
            g.kin[i].gear.jobs = [0; 5];
            g.kin[i].role = Role::Guard;
        }
    }
}

#[test]
fn audit_objects_drop_when_their_floor_is_dug() {
    let mut g = Game::new(7);
    g.kin.clear();
    let (x, y) = room(&mut g, 30, -30, 16);
    for (dx, t) in
        [(0, tile::TORCH), (2, tile::SAPLING), (4, tile::DOOR), (6, tile::CHEST), (8, tile::BERRYBUSH)]
    {
        g.world.set(x + dx, y, t);
    }
    run(&mut g, 0.5, &Input::default());
    assert_eq!(g.world.get(x + 4, y), tile::DOOR, "standing things stand");
    g.drops.clear();
    for dx in [0, 2, 4, 6, 8] {
        g.world.set(x + dx, y + 1, tile::AIR);
    }
    run(&mut g, 1.0, &Input::default());
    for dx in [0, 2, 4, 6, 8] {
        assert_eq!(g.world.get(x + dx, y), tile::AIR, "something floats at +{dx}");
    }
    let has = |g: &Game, id| g.drops.iter().any(|d| d.id == id);
    assert!(has(&g, item::TORCH) && has(&g, item::SAPLING) && has(&g, item::DOOR), "{:?}", g.drops.len());
    // The chest spills its loot rather than vanishing with it.
    assert!(g.drops.len() >= 6, "only {} drops: the chest kept its loot", g.drops.len());
}

#[test]
fn audit_beds_need_more_than_one_post() {
    let mut g = Game::new(7);
    g.kin.clear();
    let (x, y) = room(&mut g, 30, -30, 8);
    g.world.set(x + 3, y, tile::BED);
    run(&mut g, 0.5, &Input::default());
    g.world.set(x + 2, y + 1, tile::AIR);
    run(&mut g, 0.5, &Input::default());
    assert_eq!(g.world.get(x + 3, y), tile::BED, "one side is enough");
    g.world.set(x + 4, y + 1, tile::AIR);
    run(&mut g, 0.5, &Input::default());
    assert_eq!(g.world.get(x + 3, y), tile::AIR, "a bed hangs over a hole on both sides");
    assert!(g.drops.iter().any(|d| d.id == item::BED));
}

#[test]
fn audit_stacked_doors_survive_opening() {
    let mut g = Game::new(7);
    g.kin.clear();
    let (x, y) = room(&mut g, 30, -30, 6);
    g.world.set(x + 2, y, tile::DOOR);
    g.world.set(x + 2, y - 1, tile::DOOR);
    g.toggle_door(x + 2, y);
    run(&mut g, 0.5, &Input::default());
    assert_eq!(g.world.get(x + 2, y - 1), tile::DOOR_OPEN, "the upper door fell off its hinges");
    g.toggle_door(x + 2, y);
    run(&mut g, 0.5, &Input::default());
    assert_eq!(g.world.get(x + 2, y - 1), tile::DOOR);
}

#[test]
fn audit_nobody_is_built_into() {
    let mut g = Game::new(7);
    let (x, y) = room(&mut g, 30, -30, 6);
    stand(&mut g, 0, x + 2, y);
    assert!(!g.can_place(item::STONE, x + 2, y, false), "a block inside a Kin");
    assert!(g.can_place(item::STONE, x + 4, y, false));
    let m = g.spawn_mob(super::db::creature("dimmer"), vec2(x as f32 + 4.5, (y + 1) as f32), false);
    g.mobs[m].body.vel = vec2(0.0, 0.0);
    assert!(!g.can_place(item::STONE, x + 4, y, false), "a block inside a creature");
}

#[test]
fn audit_sand_buries_and_kin_climb_out() {
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 6);
    stand(&mut g, 0, x + 2, y);
    let hp = g.kin[0].hp;
    // A column of sand lets go above their head.
    for d in 2..6 {
        g.world.set(x + 2, y - d, tile::SAND);
    }
    run(&mut g, 3.0, &Input::default());
    let (kx, ky) = g.kin[0].tile();
    assert!(!g.world.solid(kx, ky), "buried at {:?}", (kx, ky));
    assert!(g.kin[0].hp < hp, "sand landing on a head should hurt a little");
}

#[test]
fn audit_a_walled_in_kin_digs_out() {
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 14, hy + 9);
    for tx in x - 4..=x + 4 {
        for ty in y - 4..=y + 4 {
            g.world.set(tx, ty, tile::DIRT);
        }
    }
    g.world.set(x, y, tile::AIR);
    stand(&mut g, 0, x, y);
    g.kin[0].food = 20.0; // hungry, so they want to go home
    run(&mut g, 90.0, &Input::default());
    let dug = (x - 4..=x + 4).flat_map(|tx| (y - 4..=y + 4).map(move |ty| (tx, ty)));
    let dug = dug.filter(|p| g.world.get(p.0, p.1) == tile::AIR).count();
    assert!(dug > 3, "dug {dug} tiles; thought: {}", g.kin[0].thought);
    let t = g.kin[0].tile();
    assert!(super::path::reach(&g.world, t, 400) >= 400, "still sealed in: {}", g.kin[0].thought);
}

#[test]
fn audit_lava_hurts_whoever_stands_in_it_and_they_flee() {
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 12);
    // A shallow pit that lava seeps into, with someone standing in it.
    for tx in [x + 1, x + 2] {
        g.world.set(tx, y + 1, tile::AIR);
        g.world.set_liquid(tx, y + 1, 60, true);
    }
    stand(&mut g, 0, x + 2, y + 1);
    g.kin[0].wait = 99.0; // not thinking of anything else
    let hp = g.kin[0].hp;
    run(&mut g, 3.0, &Input::default());
    assert!(g.kin[0].hp < hp, "standing still in lava did no harm");
    let (kx, ky) = g.kin[0].tile();
    assert!(
        !g.world.liquid(kx, ky).1 || g.world.liquid(kx, ky).0 == 0,
        "still in the lava at {:?}",
        (kx, ky)
    );
    assert!(g.kin[0].downed <= 0.0, "burned down before getting out");
}

#[test]
fn audit_kin_come_up_for_air() {
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 6);
    for tx in x..x + 6 {
        for ty in y - 4..=y {
            g.world.set_liquid(tx, ty, 100, false);
        }
    }
    stand(&mut g, 0, x + 2, y);
    g.kin[0].wait = 99.0;
    run(&mut g, 20.0, &Input::default());
    assert!(!g.kin[0].body.head_under(&g.world), "still under water: {}", g.kin[0].thought);
    assert!(g.kin[0].downed <= 0.0);
}

#[test]
fn audit_the_fallen_fall_and_a_busy_friend_comes() {
    let mut g = Game::new(7);
    alone(&mut g, &[0, 1]);
    let (x, y) = room(&mut g, 30, -30, 14);
    stand(&mut g, 0, x + 2, y);
    stand(&mut g, 1, x + 10, y);
    g.kin[1].gear.jobs = Role::Helper.jobs();
    g.kin[1].role = Role::Helper;
    g.hurt_kin(0, 999.0, "Test.");
    // Dig the floor away: a downed body does not hang in the air.
    for d in 1..=3 {
        g.world.set(x + 2, y + d, tile::AIR);
    }
    g.world.set(x + 2, y + 4, tile::STONE);
    // The friend is busy with a long chore.
    g.kin[1].task = Task::Rest;
    g.kin[1].route = vec![];
    run(&mut g, 2.0, &Input::default());
    assert!(g.kin[0].body.pos.y > (y + 2) as f32, "the fallen hang in the air");
    run(&mut g, 30.0, &Input::default());
    assert!(g.kin[0].downed <= 0.0, "nobody came: {:?} {}", g.kin[1].task, g.kin[1].thought);
}

#[test]
fn audit_doors_open_for_kin_and_close_behind() {
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 12);
    for ty in y - 8..=y {
        g.world.set(x + 6, ty, tile::STONE);
    }
    g.world.set(x + 6, y, tile::DOOR);
    stand(&mut g, 0, x + 2, y);
    let r = super::path::find(&g.world, (x + 2, y), (x + 9, y), 2000, |p| p == (x + 9, y))
        .expect("through the door");
    assert!(r.contains(&(x + 6, y)), "went around the door: {r:?}");
    g.kin[0].route = r;
    g.kin[0].task = Task::Walk;
    run(&mut g, 2.8, &Input::default());
    assert!(g.kin[0].tile().0 >= x + 8, "stuck at {:?}", g.kin[0].tile());
    assert_eq!(g.world.get(x + 6, y), tile::DOOR, "left the door open");
    // A door is never shut on someone standing in it.
    stand(&mut g, 0, x + 6, y);
    g.world.put(x + 6, y, tile::DOOR_OPEN);
    assert!(g.tile_taken((x + 6, y)));
}

#[test]
fn audit_ladders_are_climbed_and_long_drops_avoided() {
    let mut g = Game::new(7);
    g.kin.clear();
    // A free-standing ladder to a ledge, with nothing else to hold.
    let (x, y) = room(&mut g, 30, -40, 20);
    for ty in y - 8..y - 5 {
        for tx in x - 2..x + 22 {
            g.world.set(tx, ty, tile::AIR);
        }
    }
    for tx in x + 8..x + 14 {
        g.world.set(tx, y - 5, tile::PLATFORM);
    }
    for ty in y - 5..=y {
        g.world.set(x + 7, ty, tile::LADDER);
    }
    let top = (x + 10, y - 6);
    let r = super::path::find(&g.world, (x + 2, y), top, 4000, |p| p == top).expect("up the ladder");
    assert!(r.iter().any(|p| p.0 == x + 7 && p.1 < y - 2), "{r:?}");
    // Coming down from a high ledge they take a wall, not the long drop.
    let (x, y) = room(&mut g, 60, -40, 20);
    for ty in y - 12..y {
        g.world.set(x + 13, ty, tile::STONE);
    }
    for tx in x + 2..x + 12 {
        g.world.set(tx, y - 11, tile::STONE);
    }
    let r = super::path::find(&g.world, (x + 4, y - 12), (x + 4, y), 6000, |p| p == (x + 4, y))
        .expect("a way down");
    let free = r.iter().filter(|p| !super::path::footing(&g.world, p.0, p.1)).count();
    assert!(free <= 6, "fell {free} tiles: {r:?}");
}

#[test]
fn audit_lava_burns_drops_and_chests_spill() {
    let mut g = Game::new(7);
    g.kin.clear();
    let (x, y) = room(&mut g, 30, -30, 8);
    g.world.set_liquid(x + 2, y, 100, true);
    g.drops.clear();
    g.drop_item(vec2(x as f32 + 2.5, y as f32 + 0.5), item::WOOD, 3);
    run(&mut g, 1.0, &Input::default());
    assert!(g.drops.is_empty(), "wood floats on lava");
    g.world.set(x + 5, y, tile::CHEST);
    g.break_tile(x + 5, y, 0, true);
    assert!(g.drops.len() >= 3, "a broken chest gives its loot");
}

#[test]
fn audit_a_felled_tree_misses_its_feller() {
    let mut g = Game::new(5);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 24);
    for ty in y - 14..y - 8 {
        for tx in x - 2..x + 26 {
            g.world.set(tx, ty, tile::AIR);
        }
    }
    super::worldgen::grow_tree(&mut g.world, x + 10, y, 7);
    stand(&mut g, 0, x + 9, y);
    g.stores.add(item::AXE_FLINT, 1);
    let hp = g.kin[0].hp;
    g.kin[0].task = Task::Chop((x + 10, y));
    for _ in 0..60 * 20 {
        g.step(&Input::default());
        if g.ext.felled > 0 && g.ext.trees.is_empty() {
            break;
        }
    }
    assert!(g.ext.felled > 0, "the tree stands: {}", g.kin[0].thought);
    assert!(g.kin[0].hp >= hp, "the feller was struck: {:?} at {:?}", g.kin[0].memories, g.kin[0].tile());
}

#[test]
fn audit_kin_make_their_own_axe() {
    // Within the day nearly always. Now and then dusk falls with one plank to go, so of four
    // worlds one may be late, but only until the next morning.
    let mut late = 0;
    for seed in [2, 3, 4, 5] {
        let mut g = Game::new(seed);
        let (hx, hy) = g.world.hearth;
        for k in 0..3 {
            g.world.put(hx - 9 + k, hy, tile::AIR);
            g.world.put(hx - 9 + k, hy + 1, tile::STONE);
        }
        g.world.set(hx - 8, hy, tile::WORKBENCH);
        let made = |g: &Game| g.chronicle.iter().any(|c| c.1.contains("Axe"));
        run(&mut g, 600.0, &Input::default());
        if !made(&g) {
            late += 1;
            run(&mut g, 90.0, &Input::default());
        }
        let thoughts: Vec<_> = g.kin.iter().map(|k| &k.thought).collect();
        assert!(made(&g), "seed {seed}: no axe by the second morning: {thoughts:?}");
        let axe = |i| super::db::item_def(i).kind.tool().is_some_and(|t| t.0 == super::db::Tool::Axe);
        assert!(g.stores.iter().any(|(i, _)| axe(i)) || g.kin.iter().any(|k| k.gear.tool.is_some_and(axe)));
    }
    assert!(late <= 1, "{late} of 4 worlds had no axe after a day");
}

#[test]
fn audit_dark_tunnels_near_home_get_torches() {
    for seed in 2..=5 {
        let mut g = Game::new(seed);
        let (hx, hy) = g.world.hearth;
        // A tunnel under home, well away from any light.
        let (x, y) = (hx + 25, hy + 12);
        for tx in x - 12..x {
            for ty in y - 1..=y {
                g.world.set(tx, ty, tile::AIR);
            }
            g.world.set(tx, y + 1, tile::STONE);
        }
        for ty in hy - 3..=y {
            g.world.set(x, ty, tile::AIR);
            g.world.set(x + 1, ty, tile::STONE);
        }
        g.stores.add(item::TORCH, 6);
        // Fed, so that nobody is off looking for berries: this is about the dark.
        g.stores.add(item::BREAD, 60);
        g.time = 0.1;
        run(&mut g, 120.0, &Input::default());
        let lit = (x - 12..=x).any(|tx| (y - 1..=y).any(|ty| g.world.get(tx, ty) == tile::TORCH));
        assert!(lit, "seed {seed}: the tunnel is still dark; dark spots {:?}", g.ext.brain.dark);
        assert!(g.lit(x - 6, y));
    }
}

#[test]
fn a_club_strikes_the_top_block_not_the_one_under_it() {
    let mut g = Game::new(6);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 30, hy - 30);
    for dx in -3..6 {
        for dy in -3..1 {
            g.world.set(x + dx, y + dy, tile::AIR);
        }
        for dy in 1..5 {
            g.world.set(x + dx, y + dy, tile::DIRT);
        }
    }
    g.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
    g.keep_world();
    g.player.bag.add(item::CLUB, 1);
    let i = g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == item::CLUB)).unwrap();
    if i >= super::inv::HOTBAR {
        g.command(Cmd::Swap(i, 0));
        g.player.sel = 0;
    } else {
        g.player.sel = i;
    }
    // Aim at the third block down, a little to the side: the top one is in the way.
    let aim = vec2(x as f32 + 1.5, y as f32 + 3.5);
    for _ in 0..(3.0 / DT) as usize {
        g.step(&Input { aim, main: true, ..Default::default() });
    }
    assert_eq!(g.world.get(x + 1, y + 3), tile::DIRT, "the hidden block is untouched");
    assert!(
        g.world.get(x, y + 1) == tile::AIR || g.world.get(x + 1, y + 1) == tile::AIR,
        "a top block took the blows"
    );
}

// ---- smarter Kin: gravity, gaps, pits, helping -------------------------------------------------

#[test]
fn a_busy_kin_falls_when_the_ground_is_dug_from_under_it() {
    for wall in [0, tile::PLANKS] {
        for task in [Task::Rest, Task::Idle, Task::Cook(0)] {
            let mut g = Game::new(7);
            alone(&mut g, &[0]);
            let (x, y) = room(&mut g, 30, -30, 14);
            for tx in x - 2..x + 16 {
                for ty in y - 8..=y + 6 {
                    g.world.put_wall(tx, ty, wall);
                }
            }
            stand(&mut g, 0, x + 6, y);
            g.kin[0].task = task;
            g.kin[0].wait = 30.0;
            run(&mut g, 0.5, &Input::default());
            // A two-wide shaft opens right under them, as a player digs it.
            for d in 1..=3 {
                g.world.set(x + 6, y + d, tile::AIR);
                g.world.set(x + 7, y + d, tile::AIR);
            }
            run(&mut g, 1.5, &Input::default());
            let k = &g.kin[0];
            assert!(
                k.body.pos.y > (y + 3) as f32,
                "{task:?} wall {wall}: hangs in the air at {} {:?} {:?} {} x {}",
                k.body.pos,
                k.task,
                &k.route[k.step.min(k.route.len())..],
                k.thought,
                x
            );
            assert!(k.task != task || task == Task::Idle, "{task:?}: kept at it while falling");
        }
    }
}

/// Sends Kin `i` along a fresh route to `to` and plays until it gets there or time runs out.
/// Returns the lowest point (largest y) its feet reached on the way.
fn walk_to(g: &mut Game, i: usize, to: (i32, i32), secs: f32) -> f32 {
    let from = g.kin[i].tile();
    let r = super::path::find(&g.world, from, to, 4000, |p| p == to).expect("a way there");
    g.kin[i].go(r, Task::Walk);
    let mut low = g.kin[i].body.pos.y;
    for _ in 0..(secs / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        low = low.max(g.kin[i].body.pos.y);
        if g.kin[i].tile() == to {
            break;
        }
    }
    low
}

#[test]
fn kin_jump_gaps_instead_of_climbing_through_them() {
    for gap in 1..=3 {
        let mut g = Game::new(7);
        alone(&mut g, &[0]);
        let (x, y) = room(&mut g, 30, -30, 20);
        // A gap down to open air: nothing to climb, a long way to fall.
        for d in 1..=3 {
            for c in 0..gap {
                g.world.set(x + 8 + c, y + d, tile::AIR);
            }
        }
        stand(&mut g, 0, x + 3, y);
        let r = super::path::find(&g.world, (x + 3, y), (x + 15, y), 4000, |p| p == (x + 15, y)).unwrap();
        assert!(r.iter().all(|p| p.1 <= y), "gap {gap}: went down into it: {r:?}");
        let low = walk_to(&mut g, 0, (x + 15, y), 6.0);
        assert_eq!(g.kin[0].tile(), (x + 15, y), "gap {gap}: did not get across");
        assert!(low < (y + 1) as f32 + 0.05, "gap {gap}: dipped to {low}");
    }
}

/// The wall behind a cave holds nobody: they go down one side of a wide pit and up the other.
#[test]
fn kin_do_not_walk_on_air_in_front_of_a_back_wall() {
    use super::path;
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 20);
    for c in 6..14 {
        for d in 1..=5 {
            g.world.set(x + c, y + d, tile::AIR);
        }
        g.world.set(x + c, y + 6, tile::STONE);
    }
    for d in 1..=6 {
        g.world.set(x + 5, y + d, tile::STONE);
        g.world.set(x + 14, y + d, tile::STONE);
    }
    for tx in x..x + 20 {
        for ty in y - 3..=y + 6 {
            g.world.put_wall(tx, ty, tile::STONE);
        }
    }
    let r = path::find(&g.world, (x + 3, y), (x + 16, y), 4000, |p| p == (x + 16, y)).unwrap();
    assert!(r.iter().any(|p| p.1 == y + 5), "straight across the pit: {r:?}");
    // Held at every step, or dropping straight down.
    let held = |p: path::P| path::grips(&g.world, p.0, p.1);
    let sound = r.windows(2).all(|s| held(s[0]) || s[1] == (s[0].0, s[0].1 + 1));
    assert!(sound, "over nothing: {r:?}");
    stand(&mut g, 0, x + 3, y);
    walk_to(&mut g, 0, (x + 16, y), 12.0);
    assert_eq!(g.kin[0].tile(), (x + 16, y), "did not get across: {}", g.kin[0].thought);
    // Put in the middle of it, they drop to the floor.
    stand(&mut g, 0, x + 10, y);
    run(&mut g, 1.0, &Input::default());
    assert!(g.kin[0].body.pos.y > (y + 5) as f32, "hangs at {:?}", g.kin[0].tile());
}

#[test]
fn kin_step_up_a_ledge_and_climb_out_of_a_pit() {
    let mut g = Game::new(7);
    alone(&mut g, &[0]);
    let (x, y) = room(&mut g, 30, -30, 20);
    g.world.set(x + 6, y, tile::STONE);
    g.world.set(x + 7, y, tile::STONE);
    stand(&mut g, 0, x + 3, y);
    let r = super::path::find(&g.world, (x + 3, y), (x + 7, y - 1), 4000, |p| p == (x + 7, y - 1)).unwrap();
    assert!(r.contains(&(x + 6, y - 1)) && !r.contains(&(x + 5, y - 1)), "climbed the face: {r:?}");
    walk_to(&mut g, 0, (x + 7, y - 1), 4.0);
    assert_eq!(g.kin[0].tile(), (x + 7, y - 1));
    // A pit three deep and three wide, no back wall to hold.
    let (x, y) = room(&mut g, 60, -30, 20);
    for d in 1..=3 {
        for c in 0..3 {
            g.world.set(x + 8 + c, y + d, tile::AIR);
        }
    }
    for c in 7..12 {
        g.world.set(x + c, y + 4, tile::STONE);
    }
    stand(&mut g, 0, x + 9, y + 3);
    run(&mut g, 0.3, &Input::default());
    walk_to(&mut g, 0, (x + 15, y), 8.0);
    assert_eq!(g.kin[0].tile(), (x + 15, y), "still in the pit: {}", g.kin[0].thought);
}

#[test]
fn free_kin_help_a_mining_bearer_and_bring_food_when_hurt() {
    let mut g = Game::new(7);
    g.next_tide = 99;
    alone(&mut g, &[0, 1]);
    let (x, y) = room(&mut g, 30, -30, 20);
    // A seam of coal at the end of the room, which the Lantern bearer is working at.
    for ty in y - 3..=y {
        for tx in x + 14..x + 17 {
            g.world.set(tx, ty, tile::COAL);
        }
    }
    g.player.teleport(vec2(x as f32 + 13.5, (y + 1) as f32));
    g.keep_world();
    for (i, at) in [(0, x + 2), (1, x + 4)] {
        stand(&mut g, i, at, y);
        g.kin[i].gear.jobs = [0; 5];
        g.kin[i].gear.tool = Some(item::PICK_FLINT);
    }
    let coal = |g: &Game| {
        (y - 3..=y)
            .flat_map(|ty| (x + 14..x + 17).map(move |tx| (tx, ty)))
            .filter(|p| g.world.get(p.0, p.1) == tile::COAL)
            .count()
    };
    let before = coal(&g);
    g.stores.add(item::BREAD, 200);
    let mut said = String::new();
    for _ in 0..(25.0 / DT) as usize {
        if g.tick.is_multiple_of(60) {
            g.ext.brain.note_strike((x + 14, y), tile::COAL, g.tick);
        }
        g.step(&Input::default());
        g.fx.clear();
        if g.kin[0].task != Task::Idle && said.is_empty() {
            said = g.kin[0].thought.clone();
        }
    }
    assert!(coal(&g) + 2 <= before, "nobody helped mine: {} of {before} left; said {said:?}", coal(&g));
    // Hurt and far from home: someone brings food from the Stores. (This room floats in the sky,
    // so put them back in it first.)
    stand(&mut g, 0, x + 2, y);
    stand(&mut g, 1, x + 4, y);
    for k in &mut g.kin {
        k.carry.clear();
    }
    g.player.hp = 20.0;
    let had = g.player.bag.0.iter().flatten().filter(|s| s.id == item::BREAD).map(|s| s.n).sum::<u32>();
    run(&mut g, 12.0, &Input::default());
    let has = g.player.bag.0.iter().flatten().filter(|s| s.id == item::BREAD).map(|s| s.n).sum::<u32>();
    assert!(has > had, "no food came: {:?} {}", g.kin[0].task, g.kin[0].thought);
}

#[test]
fn kin_resting_at_the_fire_fall_into_a_shaft_dug_under_them() {
    for seed in [7, 3] {
        let mut g = Game::new(seed);
        g.next_tide = 99;
        g.time = g.night_start() - 0.05;
        g.kin.iter_mut().for_each(|k| k.rest = 35.0);
        run(&mut g, 20.0, &Input::default());
        // As in a player's report: a two-wide shaft opens under whoever sits at the fire.
        let resting: Vec<usize> =
            (0..g.kin.len()).filter(|i| g.kin[*i].task == Task::Rest && g.kin[*i].arrived()).collect();
        assert!(!resting.is_empty(), "seed {seed}: nobody at the fire");
        for &i in &resting {
            let (x, y) = g.kin[i].tile();
            for d in 1..=4 {
                g.world.set(x, y + d, tile::AIR);
                g.world.set(x + 1, y + d, tile::AIR);
            }
        }
        // Count ticks each Kin spends still, awake, not at work and with nothing underfoot.
        let mut hang = vec![0; g.kin.len()];
        for _ in 0..(20.0 / DT) as usize {
            g.step(&Input::default());
            g.fx.clear();
            for (i, k) in g.kin.iter().enumerate().take(hang.len()) {
                let (x, y) = k.tile();
                let busy = matches!(k.task, Task::Dig(_) | Task::Chop(_) | Task::Build(_) | Task::Plant(_));
                let still = k.arrived() && k.body.vel == glam::Vec2::ZERO;
                if still && !busy && k.downed <= 0.0 && !super::path::stands(&g.world, x, y, true) {
                    hang[i] += 1;
                    assert!(hang[i] < 30, "seed {seed}: {} hangs at {:?} doing {:?}", k.name, (x, y), k.task);
                } else {
                    hang[i] = 0;
                }
            }
        }
    }
}

// ---- Kin who make their own way ------------------------------------------------------------------

/// A Kin set to dig, alone in a room high in the sky, with a pick and wood in the Stores.
fn digger(g: &mut Game) -> (i32, i32) {
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.3;
    alone(g, &[0]);
    let (x, y) = room(g, 30, -30, 22);
    // Nothing under the floor: whoever drops off it falls a long way.
    for tx in x - 2..x + 24 {
        for ty in y + 4..y + 30 {
            g.world.set(tx, ty, tile::AIR);
        }
    }
    stand(g, 0, x + 3, y);
    let k = &mut g.kin[0];
    k.gear.jobs = [3, 0, 0, 0, 0];
    k.gear.tool = Some(item::PICK_FLINT);
    k.food = 100.0;
    k.rest = 100.0;
    g.stores.take(item::PLATFORM, 999);
    g.stores.add(item::WOOD, 5);
    g.stores.add(item::BREAD, 400);
    (x, y)
}

/// Plays until the tile is dug or time runs out; the platforms laid on the way.
fn dig_until_gone(g: &mut Game, p: (i32, i32), secs: f32) -> Vec<(i32, i32)> {
    for _ in 0..(secs / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        if g.world.get(p.0, p.1) == tile::AIR {
            break;
        }
    }
    let (x, y) = p;
    (y - 8..y + 8)
        .flat_map(|ty| (x - 14..x + 4).map(move |tx| (tx, ty)))
        .filter(|q| g.world.get(q.0, q.1) == tile::PLATFORM)
        .collect()
}

#[test]
fn kin_bridge_a_gap_too_wide_to_jump() {
    let mut g = Game::new(7);
    let (x, y) = digger(&mut g);
    // Six wide in a floor one tile thick, over open sky: too far to jump, nothing to climb.
    for tx in x - 2..x + 24 {
        g.world.set(tx, y + 2, tile::AIR);
        g.world.set(tx, y + 3, tile::AIR);
    }
    for c in 0..6 {
        g.world.set(x + 8 + c, y + 1, tile::AIR);
    }
    let rock = (x + 18, y);
    g.world.set(rock.0, rock.1, tile::STONE);
    g.command(Cmd::Mark(MarkKind::Dig, rock, rock));
    let laid = dig_until_gone(&mut g, rock, 40.0);
    let k = &g.kin[0];
    assert_eq!(g.world.get(rock.0, rock.1), tile::AIR, "never got there: {:?} {}", k.task, k.thought);
    // Only as many as it takes: the rest of the gap is a jump.
    assert!(!laid.is_empty() && laid.len() <= 4, "laid {laid:?}");
    assert!(laid.iter().all(|p| p.1 == y + 1 && (x + 8..x + 14).contains(&p.0)), "not a bridge: {laid:?}");
}

#[test]
fn kin_build_a_stair_up_to_a_block_overhead() {
    let mut g = Game::new(7);
    let (x, y) = digger(&mut g);
    // A block hanging in the air, out of reach from the floor.
    let rock = (x + 10, y - 5);
    g.world.set(rock.0, rock.1, tile::STONE);
    g.command(Cmd::Mark(MarkKind::Dig, rock, rock));
    let laid = dig_until_gone(&mut g, rock, 40.0);
    let k = &g.kin[0];
    assert_eq!(g.world.get(rock.0, rock.1), tile::AIR, "never got up: {:?} {} {laid:?}", k.task, k.thought);
    assert!((3..=5).contains(&laid.len()), "a stair of {} platforms: {laid:?}", laid.len());
    assert!(g.stores.get(item::WOOD) < 5, "the platforms came from nowhere");
}

#[test]
fn two_kin_never_share_a_job_or_a_spot() {
    let mut g = Game::new(7);
    let (x, y) = digger(&mut g);
    alone(&mut g, &[0, 1]);
    stand(&mut g, 1, x + 4, y);
    let k = &mut g.kin[1];
    k.role = Role::Digger;
    k.gear.jobs = [3, 0, 0, 0, 0];
    k.gear.tool = Some(item::PICK_FLINT);
    k.food = 100.0;
    k.rest = 100.0;
    // A wall at the end of the room with marked blocks in it, one over the other. Each can be
    // dug from the tile in front, but only one Kin fits there.
    for ty in y - 8..=y {
        g.world.set(x + 14, ty, tile::STONE);
    }
    g.command(Cmd::Mark(MarkKind::Dig, (x + 14, y - 3), (x + 14, y)));
    let mut both = 0;
    for _ in 0..(20.0 / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        let (a, b) = (&g.kin[0], &g.kin[1]);
        if let (Task::Dig(p), Task::Dig(q)) = (a.task, b.task) {
            assert_ne!(p, q, "both on one block");
            if a.arrived() && b.arrived() {
                both += 1;
                assert_ne!(a.tile(), b.tile(), "two Kin in one spot");
            }
        }
        // Dug blocks may be platforms by now, laid to reach the ones above.
        if (y - 3..=y).all(|ty| g.world.get(x + 14, ty) != tile::STONE) {
            break;
        }
    }
    let left: Vec<i32> = (y - 3..=y).filter(|ty| g.world.get(x + 14, *ty) == tile::STONE).collect();
    assert!(left.is_empty(), "blocks left at {left:?}");
    assert!(both > 0, "they never worked side by side");
}

/// A search cut short for the budget of its tick says nothing about the way home. When it counted as being lost, home
/// called people back from the middle of their work after a tenth of a second.
#[test]
fn a_search_cut_short_is_not_being_lost() {
    let mut g = Game::new(7);
    let at = (g.world.hearth.0 + 30, g.world.hearth.1 + 40);
    g.hollow(at.0 - 2, at.1 - 2, at.0 + 2, at.1);
    stand(&mut g, 0, at.0, at.1);
    g.kin[0].gear.tool = None;
    for t in [item::PICK_FLINT, item::PICK_WOOD, item::PLATFORM, item::WOOD] {
        let n = g.stores.get(t);
        g.stores.take(t, n);
    }
    // Cut short, looked for to the end, and cut short once too often.
    for (cut, cuts, lost) in [(true, 0, 0), (false, 0, 1), (true, 6, 2)] {
        g.ext.brain.cut.set(cut);
        g.kin[0].gear.cuts = cuts;
        assert!(!g.walk_home(0, at, Task::Deposit, "Home."), "there is no way home");
        assert_eq!(g.kin[0].gear.lost, lost, "cut {cut}, {cuts} times before");
    }
}

// ---- Kin in a fight ------------------------------------------------------------------------------

/// The Lantern bearer and Kin 0 in a room, a few tiles apart.
fn arena(g: &mut Game) -> (i32, i32) {
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.3;
    alone(g, &[0]);
    let (x, y) = room(g, 30, -30, 24);
    let k = &mut g.kin[0];
    k.traits = [super::kin::Trait::Cheerful, super::kin::Trait::Nimble];
    k.gear.jobs = [0; 5];
    k.food = 100.0;
    k.rest = 100.0;
    (x, y)
}

#[test]
fn kin_fight_beside_the_lantern_bearer() {
    let mut g = Game::new(7);
    let (x, y) = arena(&mut g);
    g.player.teleport(vec2(x as f32 + 12.5, (y + 1) as f32));
    g.keep_world();
    stand(&mut g, 0, x + 5, y);
    let m = g.spawn_mob(super::db::creature("gloamling"), vec2(x as f32 + 14.5, (y + 1) as f32), false);
    let full = g.mobs[m].hp;
    let mut hit = false;
    for _ in 0..(10.0 / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        g.player.hp = g.max_hp();
        hit |= g.mobs.get(m).is_none_or(|b| b.hp < full) && g.kin[0].swing > 0.0;
        if hit {
            break;
        }
    }
    let k = &g.kin[0];
    assert!(hit, "never struck it: at {:?} {:?} {}", k.tile(), k.task, k.thought);
    assert!(k.tile().0 > x + 8, "fought from afar: {:?}", k.tile());
}

#[test]
fn a_badly_hurt_kin_backs_off_and_mends_at_the_fire() {
    let mut g = Game::new(7);
    let (x, y) = arena(&mut g);
    stand(&mut g, 0, x + 12, y);
    g.kin[0].hp = g.kin[0].max_hp() * 0.2;
    let m = g.spawn_mob(super::db::creature("gloamling"), vec2(x as f32 + 16.5, (y + 1) as f32), false);
    let gap = |g: &Game| g.kin[0].body.center().distance(g.mobs[m].body.center());
    let before = gap(&g);
    run(&mut g, 1.5, &Input::default());
    assert!(gap(&g) > before + 1.0, "stood its ground: {} {:?}", g.kin[0].thought, g.kin[0].task);
    // With the danger gone, home to the fire to mend.
    g.mobs.clear();
    let (hx, hy) = g.world.hearth;
    g.world.set(hx, hy, tile::AIR);
    let low = g.kin[0].hp;
    let mut home = false;
    for _ in 0..(60.0 / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        home |= g.kin[0].task == Task::Rest && g.kin[0].arrived();
        if home && g.kin[0].hp > low + 10.0 {
            break;
        }
    }
    let k = &g.kin[0];
    assert!(home, "never went home to mend: {:?} {} at {:?}", k.task, k.thought, k.tile());
    assert!(k.hp > low + 10.0, "did not mend: {} -> {}", low, k.hp);
}

#[test]
fn kin_put_down_a_bed_when_there_are_too_few() {
    let mut g = Game::new(7);
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.3;
    alone(&mut g, &[0]);
    g.kin[0].gear.jobs = [0; 5];
    g.stores.add(item::BREAD, 400);
    let (hx, hy) = g.world.hearth;
    stand(&mut g, 0, hx + 2, hy);
    let beds = |g: &Game| {
        (hy - 6..=hy + 6)
            .flat_map(|y| (hx - 34..=hx + 34).map(move |x| (x, y)))
            .filter(|p| g.world.get(p.0, p.1) == tile::BED)
            .count()
    };
    let before = beds(&g);
    assert!(before < g.kin.len(), "the test needs more Kin than beds");
    g.stores.add(item::BED, 1);
    run(&mut g, 30.0, &Input::default());
    assert_eq!(beds(&g), before + 1, "no bed went down: {} {:?}", g.kin[0].thought, g.kin[0].task);
    assert_eq!(g.stores.get(item::BED), 0);
}

#[test]
fn kin_dig_through_to_coal_they_can_see_behind_the_rock() {
    let mut g = Game::new(7);
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.3;
    alone(&mut g, &[0]);
    let (hx, hy) = g.world.hearth;
    // A lit tunnel under the hills, ending in rock with coal one block behind it.
    let (x, y) = (hx + 30, hy + 15);
    for tx in x - 3..x + 18 {
        for ty in y - 4..=y + 3 {
            g.world.set(tx, ty, tile::STONE);
            g.world.set_liquid(tx, ty, 0, false);
        }
    }
    for tx in x..x + 12 {
        g.world.set(tx, y, tile::AIR);
        g.world.set(tx, y - 1, tile::AIR);
    }
    // A ladder up to the hill, so that they are not shut in and dig for the coal, not for a way out.
    for ty in g.world.surface_at(x)..=y {
        g.world.set(x, ty, tile::LADDER);
    }
    g.world.set(x + 9, y, tile::TORCH);
    g.world.set(x + 13, y, tile::COAL);
    stand(&mut g, 0, x + 4, y);
    let k = &mut g.kin[0];
    k.gear.jobs = [0; 5];
    k.gear.tool = Some(item::PICK_FLINT);
    k.food = 100.0;
    k.rest = 100.0;
    // Every stock line full but coal.
    for line in &super::manners::kin_data().stock {
        let n = g.want(line.item).full;
        g.stores.add(line.item, n);
    }
    g.stores.add(item::BREAD, 400);
    g.stores.add(item::BED, 20);
    g.stores.take(item::COAL, 999);
    let mut said = String::new();
    // A bed and a torch may come first.
    for _ in 0..(90.0 / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        if said.is_empty() && g.kin[0].thought.contains("behind") {
            said = g.kin[0].thought.clone();
        }
        if g.world.get(x + 13, y) != tile::COAL {
            break;
        }
    }
    let k = &g.kin[0];
    assert_ne!(
        g.world.get(x + 13, y),
        tile::COAL,
        "never got to the coal: {:?} {} {:?}",
        k.task,
        k.thought,
        k.tile()
    );
    assert_eq!(g.world.get(x + 12, y), tile::AIR, "went round, not through");
    assert!(said.contains("coal"), "said {said:?}");
}

#[test]
fn kin_bridge_lava_rather_than_wade_through_it() {
    let mut g = Game::new(7);
    let (x, y) = digger(&mut g);
    // A lava pit across the room, three deep, between the Kin and a marked block.
    for c in 0..5 {
        for d in 1..=3 {
            g.world.set(x + 8 + c, y + d, tile::AIR);
            g.world.set_liquid(x + 8 + c, y + d, 255, true);
        }
        g.world.set(x + 8 + c, y + 4, tile::STONE);
    }
    let rock = (x + 17, y);
    g.world.set(rock.0, rock.1, tile::STONE);
    g.command(Cmd::Mark(MarkKind::Dig, rock, rock));
    let hp = g.kin[0].hp;
    let laid = dig_until_gone(&mut g, rock, 40.0);
    let k = &g.kin[0];
    assert_eq!(g.world.get(rock.0, rock.1), tile::AIR, "never got there: {:?} {}", k.task, k.thought);
    assert!(!laid.is_empty(), "crossed without a bridge");
    assert!(k.hp >= hp, "got burnt: {} of {hp}", k.hp);
}

// ---- what Kin never do, and how they judge a fight ---------------------------------------------

/// A lit, sealed room in the sky with one Kin in it and a pick for them.
fn quiet_room(g: &mut Game) -> (i32, i32) {
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.3;
    alone(g, &[0]);
    let (x, y) = room(g, 30, -30, 24);
    g.world.set(x + 12, y - 4, tile::TORCH);
    let k = &mut g.kin[0];
    k.gear.jobs = [0; 5];
    k.gear.tool = Some(item::PICK_FLINT);
    k.food = 100.0;
    k.rest = 100.0;
    stand(g, 0, x + 2, y);
    g.stores.add(item::BREAD, 400);
    (x, y)
}

#[test]
fn kin_never_dig_under_a_player_or_what_people_made() {
    use super::manners::{Never, made, wild};
    let mut g = Game::new(7);
    let (x, y) = quiet_room(&mut g);
    let rock = (x + 8, y + 1);
    assert_eq!(g.may_dig(rock, None, false), Ok(()));
    // Someone stands on it.
    g.player.teleport(vec2(rock.0 as f32 + 0.5, rock.1 as f32));
    assert_eq!(g.may_dig(rock, None, true), Err(Never::UnderPlayer), "even when marked");
    g.player.teleport(vec2(x as f32 + 20.5, (y + 1) as f32));
    // Someone strikes it.
    g.ext.brain.note_strike(rock, tile::STONE, g.tick);
    assert_eq!(g.may_dig(rock, None, true), Err(Never::Striking));
    g.ext.brain.strikes.clear();
    // People's work: planks, doors, ladders, platforms, torches, beds.
    for t in [
        tile::PLANKS,
        tile::BRICK,
        tile::DOOR,
        tile::LADDER,
        tile::PLATFORM,
        tile::TORCH,
        tile::BED,
        tile::FARMSOIL,
    ] {
        assert!(made(t) && !wild(t), "{t} counts as made");
    }
    for t in [tile::STONE, tile::DIRT, tile::CLAY, tile::COAL, tile::COPPER] {
        assert!(wild(t), "{t} counts as the mountain's own");
    }
    g.world.set(rock.0, rock.1, tile::BRICK);
    assert_eq!(g.may_dig(rock, None, false), Err(Never::Built));
    assert_eq!(g.may_dig(rock, None, true), Ok(()), "a mark is an order");
    // A plain block a player put down is theirs too.
    g.world.set(rock.0, rock.1, tile::STONE);
    g.note_placed(item::STONE, rock.0, rock.1);
    assert_eq!(g.may_dig(rock, None, false), Err(Never::Placed));
    g.ext.placed.clear();
    // The floor under a forge.
    g.world.set(rock.0, rock.1 - 1, tile::FORGE);
    assert_eq!(g.may_dig(rock, None, false), Err(Never::Holds));
    g.world.set(rock.0, rock.1 - 1, tile::AIR);
    // Planned for building, or holding a plan up.
    g.marks.insert(
        (rock.0, rock.1 - 1),
        super::kin::MarkEntry { mark: super::kin::Mark::Build(item::PLANKS), by: 0, retry: 0 },
    );
    assert_eq!(g.may_dig(rock, None, true), Err(Never::Planned));
    g.marks.clear();
    // Liquid behind it: water only when asked, lava never.
    g.world.set(rock.0, rock.1 + 1, tile::AIR);
    g.world.set_liquid(rock.0, rock.1 + 1, 200, false);
    assert_eq!(g.may_dig(rock, None, false), Err(Never::Water));
    assert_eq!(g.may_dig(rock, None, true), Ok(()));
    g.world.set_liquid(rock.0, rock.1 + 1, 200, true);
    assert_eq!(g.may_dig(rock, None, true), Err(Never::Lava), "lava, even when marked");
    // The floor over a drop, dug from on top of it.
    g.world.set_liquid(rock.0, rock.1 + 1, 0, false);
    assert_eq!(g.may_dig(rock, Some((rock.0, rock.1 - 1)), true), Err(Never::Drop));
    assert_eq!(g.may_dig(rock, Some((rock.0 - 1, rock.1 - 1)), true), Ok(()), "from the side is fine");
}

#[test]
fn kin_leave_dark_caves_and_planted_trees_alone() {
    use super::manners::Never;
    let mut g = Game::new(7);
    let (hx, hy) = g.world.hearth;
    // A block of rock deep down with a dark hollow behind it.
    let (x, y) = (hx + 40, hy + 30);
    for tx in x - 8..x + 8 {
        for ty in y - 8..y + 8 {
            g.world.set(tx, ty, tile::STONE);
            g.world.set_liquid(tx, ty, 0, false);
        }
    }
    g.world.set(x + 1, y, tile::AIR);
    g.player.teleport(vec2(hx as f32, hy as f32));
    assert_eq!(g.may_dig((x, y), Some((x - 1, y)), false), Err(Never::Dark));
    assert_eq!(g.may_dig((x, y), Some((x - 1, y)), true), Ok(()), "unless a player asks");
    g.world.set(x + 2, y, tile::TORCH);
    assert_eq!(g.may_dig((x, y), Some((x - 1, y)), false), Ok(()), "lit now");
    // A sapling a player planted grows into a tree that nobody fells unasked.
    let (sx, sy) = (hx + 30, g.world.surface_at(hx + 30) - 1);
    g.note_placed(item::SAPLING, sx, sy);
    for d in 0..4 {
        g.world.set(sx, sy - d, tile::TRUNK);
    }
    assert_eq!(g.may_chop((sx, sy - 2), false), Err(Never::Planted));
    assert_eq!(g.may_chop((sx, sy - 2), true), Ok(()));
}

#[test]
fn kin_spend_only_what_the_player_can_spare() {
    let mut g = Game::new(7);
    let keep = super::manners::kin_data().keep(item::STONE);
    g.stores.take(item::STONE, 9999);
    g.stores.add(item::STONE, keep + 9);
    let axe = [(item::STONE, 10)];
    assert!(!g.may_spend(&axe, 1), "would dig into the player's stone");
    g.stores.add(item::STONE, 1);
    assert!(g.may_spend(&axe, 1));
    // A station order of the player's holds its share back too.
    let r = db_recipe(item::PICK_FLINT);
    g.ext.work.push((r as u16, 1));
    assert!(!g.may_spend(&axe, 1), "the player's order needs that stone");
}

fn db_recipe(out: super::db::ItemId) -> usize {
    super::db::db().recipes.iter().position(|r| r.out == out).expect("a recipe")
}

#[test]
fn kin_fight_what_they_can_beat_and_run_from_what_they_cannot() {
    use super::threat::Stance;
    let mut g = Game::new(7);
    let (x, y) = quiet_room(&mut g);
    g.player.teleport(vec2(x as f32 - 40.0, (y + 1) as f32));
    stand(&mut g, 0, x + 6, y);
    g.kin[0].traits = [super::kin::Trait::Cheerful, super::kin::Trait::GreenThumb];
    let at = |dx: f32| vec2(x as f32 + 6.5 + dx, (y + 1) as f32);
    // One small biter: fight.
    let m = g.spawn_mob(super::db::creature("gloamling"), at(3.0), false);
    assert_eq!(g.judge(0, m), Stance::Fight);
    // A pack of shardbacks: run for the fire.
    g.mobs.clear();
    for k in 0..4 {
        g.spawn_mob(super::db::creature("shardback"), at(3.0 + k as f32), false);
    }
    assert_eq!(g.judge(0, 0), Stance::Flee);
    // With a bow, against something slower: keep away and shoot.
    g.kin[0].gear.weapon = Some(item::BOW_WOOD);
    assert_eq!(g.judge(0, 0), Stance::Kite);
    g.kin[0].gear.weapon = None;
    // A great beast: never alone.
    g.mobs.clear();
    let b = g.spawn_mob(super::db::creature("thunderhog"), at(4.0), false);
    assert_eq!(g.judge(0, b), Stance::Flee, "alone against a boss");
    // With a player and friends beside them, together.
    g.player.teleport(at(-1.0));
    for i in [1, 2] {
        stand(&mut g, i, x + 5 + i as i32, y);
        g.kin[i].role = Role::Helper;
        g.kin[i].traits = [super::kin::Trait::Cheerful, super::kin::Trait::GreenThumb];
    }
    assert_eq!(g.judge(0, b), Stance::Fight, "in a band with the player");
    // Passive things are no foes until angered.
    g.mobs.clear();
    let moth = g.spawn_mob(super::db::creature("duskmoth"), at(2.0), false);
    assert!(!super::threat::hostile(&g.mobs[moth]));
    g.mobs[moth].anger = 5.0;
    assert!(super::threat::hostile(&g.mobs[moth]));
}

#[test]
fn a_kin_that_cannot_win_runs_and_calls_for_help() {
    let mut g = Game::new(7);
    let (x, y) = quiet_room(&mut g);
    stand(&mut g, 0, x + 12, y);
    for k in 0..3 {
        g.spawn_mob(
            super::db::creature("shardback"),
            vec2(x as f32 + 17.5 + k as f32, (y + 1) as f32),
            false,
        );
    }
    let gap = |g: &Game| g.kin[0].body.center().distance(g.mobs[0].body.center());
    let before = gap(&g);
    run(&mut g, 1.5, &Input::default());
    assert!(gap(&g) > before, "stood against three shardbacks: {}", g.kin[0].thought);
    assert!(g.ext.brain.alarm.is_some(), "no call for help");
}

#[test]
fn a_free_kin_mines_stone_beside_a_player_but_never_their_block() {
    let mut g = Game::new(7);
    let (x, y) = quiet_room(&mut g);
    // A stone wall at the end of the room the player is cutting into.
    for ty in y - 4..=y {
        for tx in x + 16..x + 22 {
            g.world.set(tx, ty, tile::STONE);
        }
    }
    let struck = (x + 16, y);
    g.player.teleport(vec2(x as f32 + 15.5, (y + 1) as f32));
    g.keep_world();
    let mut dug = vec![];
    for _ in 0..(25.0 / DT) as usize {
        if g.tick.is_multiple_of(30) {
            g.ext.brain.note_strike(struck, tile::STONE, g.tick);
        }
        let before: Vec<_> = (y - 4..=y).flat_map(|ty| (x + 16..x + 22).map(move |tx| (tx, ty))).collect();
        let was: Vec<_> = before.iter().map(|p| g.world.get(p.0, p.1)).collect();
        g.step(&Input::default());
        g.fx.clear();
        g.player.hp = g.max_hp();
        for (p, t) in before.iter().zip(was) {
            if t == tile::STONE && g.world.get(p.0, p.1) == tile::AIR {
                dug.push(*p);
            }
        }
    }
    assert!(!dug.is_empty(), "nobody helped: {:?} {}", g.kin[0].task, g.kin[0].thought);
    assert!(!dug.contains(&struck), "took the player's own block");
    assert_eq!(g.world.get(struck.0, struck.1), tile::STONE);
}

#[test]
fn kin_dig_a_marked_shaft_a_step_at_a_time_and_never_drop_into_a_cave() {
    let mut g = Game::new(7);
    let (x, y) = digger(&mut g);
    // A one-wide shaft marked straight down through the floor, which is two thick over open air.
    for tx in x + 6..=x + 12 {
        g.world.set(tx, y + 4, tile::STONE);
        g.world.set(tx, y + 5, tile::STONE);
    }
    let shaft = (x + 9, y + 1);
    g.command(Cmd::Mark(MarkKind::Dig, shaft, (x + 9, y + 5)));
    let hp = g.kin[0].hp;
    run(&mut g, 30.0, &Input::default());
    let k = &g.kin[0];
    assert!(k.hp >= hp && !k.memories.iter().any(|m| m.1.contains("Fell")), "fell: {:?}", k.memories);
    assert_eq!(g.world.get(x + 9, y + 4), tile::AIR, "never got down: {} {:?}", k.thought, k.gear.stuck);
    // The last block over the drop is left for someone to dig from the side.
    assert_eq!(g.world.get(x + 9, y + 5), tile::STONE, "took the floor over the drop from on top of it");
}

#[test]
fn kin_make_a_better_pick_when_the_stores_can_spare_it() {
    let mut g = Game::new(7);
    quiet_room(&mut g);
    let (x, y) = g.world.hearth;
    for (dx, t) in [(-8, tile::WORKBENCH), (7, tile::FORGE)] {
        for k in 0..3 {
            g.world.put(x + dx + 1 - k, y, tile::AIR);
            g.world.put(x + dx + 1 - k, y + 1, tile::STONE);
        }
        g.world.set(x + dx, y, t);
    }
    stand(&mut g, 0, x + 2, y);
    g.ext.brain.surveyed = 0;
    g.survey();
    g.kin[0].gear.tool = Some(item::PICK_FLINT);
    g.stores.add(item::WOOD, 40);
    let keep = super::manners::kin_data().keep(item::COPPER_BAR);
    g.stores.add(item::COPPER_BAR, keep + 3);
    let from = g.kin[0].tile();
    assert!(!g.upgrade_tools(0, from), "would spend the player's copper: {:?}", g.kin[0].task);
    g.stores.add(item::COPPER_BAR, 8);
    assert!(g.upgrade_tools(0, from), "no better pick");
    let pick = db_recipe(item::PICK_COPPER) as u16;
    assert_eq!(g.kin[0].task, Task::Cook(pick));
    run(&mut g, 12.0, &Input::default());
    assert!(g.has_tool(0, super::db::Tool::Pick, 2), "{:?} {}", g.kin[0].task, g.kin[0].thought);
    assert_eq!(g.stores.get(item::PICK_FLINT), 1, "the old one is for somebody else");
    assert!(g.stores.get(item::COPPER_BAR) >= keep, "dipped under the player's floor");
    // Copper ore and coal to spare: bars are smelted first.
    g.stores.add(item::COPPER_ORE, 60);
    g.stores.add(item::COAL, 40);
    g.kin[0].gear.tool = Some(item::PICK_FLINT);
    g.stores.take(item::COPPER_BAR, 99);
    stand(&mut g, 0, x + 2, y);
    let from = g.kin[0].tile();
    assert!(g.upgrade_tools(0, from));
    assert_eq!(g.kin[0].task, Task::Cook(db_recipe(item::COPPER_BAR) as u16));
}

#[test]
fn in_a_raid_the_able_hold_the_door_and_the_hurt_shelter() {
    let mut g = Game::new(7);
    g.next_tide = 99;
    g.time = 0.3;
    alone(&mut g, &[0, 1]);
    let (hx, hy) = g.world.hearth;
    g.world.set(hx + 6, hy, tile::DOOR);
    for i in [0, 1] {
        stand(&mut g, i, hx - 2 + i as i32, hy);
        let k = &mut g.kin[i];
        k.role = Role::Helper;
        k.traits = [super::kin::Trait::Cheerful, super::kin::Trait::GreenThumb];
        k.food = 100.0;
        k.rest = 100.0;
    }
    g.kin[0].gear.weapon = Some(item::BLADE_COPPER);
    g.kin[1].hp = 10.0;
    g.begin_raid();
    run(&mut g, 6.0, &Input::default());
    assert_eq!(g.kin[0].gear.aid, super::brain::Aid::Defend, "{:?} {}", g.kin[0].task, g.kin[0].thought);
    assert_ne!(g.kin[0].task, Task::Rest);
    assert_eq!(g.kin[1].task, Task::Rest, "the hurt one: {}", g.kin[1].thought);
}

#[test]
fn a_raid_that_beats_everyone_leaves_them_their_lives() {
    let mut g = Game::new(5);
    let (hx, hy) = g.world.hearth;
    let name = g.player.name.clone();
    g.begin_raid();
    for i in 0..g.kin.len() {
        stand(&mut g, i, hx - 2 + i as i32, hy);
        (g.kin[i].hp, g.kin[i].downed) = (0.0, 60.0);
    }
    let kin = g.kin.len();
    g.hurt_player(9999.0, vec2(hx as f32, hy as f32), "Killed by a Dimmer.");
    run(&mut g, 5.0, &Input::default());
    // The raiders are gone. One of the Kin has the Lantern now, and the one who fell can be helped.
    assert_eq!((g.ext.wipes, g.ext.raid.is_none(), g.kin.len()), (0, true, kin));
    assert!(g.mobs.iter().all(|m| !m.raider));
    assert!(g.player.dead <= 0.0 && g.player.name != name, "{} is still up", g.player.name);
    assert_eq!(g.kin.iter().filter(|k| k.downed > 0.0).count(), 1);
}

#[test]
fn routes_give_creatures_room_and_lava_holds_nobody_up() {
    let mut g = Game::new(7);
    let (x, y) = quiet_room(&mut g);
    // A shelf high above the floor, with a ladder at each end, gives a second way along.
    for tx in x + 3..=x + 17 {
        g.world.set(tx, y - 7, tile::PLATFORM);
    }
    for ty in y - 7..=y {
        g.world.set(x + 3, ty, tile::LADDER);
        g.world.set(x + 17, ty, tile::LADDER);
    }
    let goal = (x + 18, y);
    let plain = super::path::find(&g.world, (x + 2, y), goal, 4000, |p| p == goal).expect("a way");
    let foe = [(x + 10, y)];
    let rules = super::path::Rules { max: 4000, avoid: &foe, ..Default::default() };
    let round =
        super::path::route(&g.world, (x + 2, y), goal, &rules, |p, _| p == goal).expect("a way round").0;
    let near = |r: &[(i32, i32)]| {
        r.iter().filter(|p| (p.0 - foe[0].0).abs().max((p.1 - foe[0].1).abs()) < 2).count()
    };
    assert!(near(&round) < near(&plain), "walked past it: {round:?}");
    // Deep lava is no floor.
    g.world.set_liquid(x + 6, y, 255, true);
    assert!(!super::path::holds(&g.world, x + 6, y - 1) || g.world.solid(x + 6, y));
    assert!(!super::path::deep_water(&g.world, x + 6, y));
    let through = super::path::find(&g.world, (x + 2, y), goal, 4000, |p| p == goal);
    assert!(through.is_none_or(|r| !r.contains(&(x + 6, y))), "waded through lava");
}

/// A guest at work far from the first Lantern is helped, fed and followed as the Lantern would be.
#[test]
fn free_kin_help_a_mining_guest_feed_them_and_follow_them() {
    let mut g = Game::new(7);
    g.next_tide = 99;
    let gi = g.add_guest(9);
    alone(&mut g, &[0, 1]);
    let (x, y) = room(&mut g, 30, -30, 20);
    for ty in y - 3..=y {
        for tx in x + 14..x + 17 {
            g.world.set(tx, ty, tile::COAL);
        }
    }
    // The first Lantern stays home; the guest works the seam.
    g.ext.guests[gi].player.teleport(vec2(x as f32 + 13.5, (y + 1) as f32));
    g.ext.guests[gi].player.bag.0[0] = Some(super::inv::Stack { id: item::PICK_FLINT, n: 1 });
    g.ext.guests[gi].player.sel = 0;
    g.keep_world();
    for (i, at) in [(0, x + 2), (1, x + 4)] {
        stand(&mut g, i, at, y);
        g.kin[i].gear.jobs = [0; 5];
        g.kin[i].gear.tool = Some(item::PICK_FLINT);
    }
    let coal = |g: &Game| {
        (y - 3..=y)
            .flat_map(|ty| (x + 14..x + 17).map(move |tx| (tx, ty)))
            .filter(|p| g.world.get(p.0, p.1) == tile::COAL)
            .count()
    };
    let before = coal(&g);
    g.stores.add(item::BREAD, 200);
    // The guest strikes the seam now and then, through their own controls.
    let aim = vec2(x as f32 + 14.5, y as f32 + 0.5);
    for _ in 0..(25.0 / DT) as usize {
        let swing = g.tick.is_multiple_of(60);
        let input = Input { main: swing, main_hit: swing, aim, ..Default::default() };
        g.step_with(&Input::default(), &[input]);
        g.fx.clear();
    }
    assert!(
        coal(&g) + 3 <= before,
        "nobody helped the guest mine: {} of {before} left; {:?} {} / {:?} {}; guest at {}",
        coal(&g),
        g.kin[0].task,
        g.kin[0].thought,
        g.kin[1].task,
        g.kin[1].thought,
        g.ext.guests[gi].player.body.pos
    );
    // Hurt: food comes to the guest, into their own pack.
    stand(&mut g, 0, x + 2, y);
    stand(&mut g, 1, x + 4, y);
    for k in &mut g.kin {
        k.carry.clear();
    }
    let bread = |g: &Game| g.ext.guests[gi].player.bag.count(item::BREAD);
    let had = bread(&g);
    for _ in 0..(12.0 / DT) as usize {
        g.ext.guests[gi].player.hp = 20.0;
        g.step_with(&Input::default(), &[Input::default()]);
        g.fx.clear();
    }
    assert!(bread(&g) > had, "no food came to the guest: {:?} {}", g.kin[0].task, g.kin[0].thought);
    // Told to follow by the guest, a Kin keeps up with the guest, not the first Lantern.
    let id = g.kin[0].id;
    g.guest_command(gi, Cmd::Follow(id));
    assert!(g.kin[0].follow);
    g.ext.guests[gi].player.teleport(vec2((x + 18) as f32 + 0.5, (y + 1) as f32));
    stand(&mut g, 0, x + 1, y);
    for _ in 0..(8.0 / DT) as usize {
        g.step_with(&Input::default(), &[Input::default()]);
        g.fx.clear();
    }
    let k = g.kin.iter().find(|k| k.id == id).unwrap();
    let to_guest = k.body.pos.distance(g.ext.guests[gi].player.body.pos);
    assert!(to_guest < 4.0, "the follower stayed {to_guest} away from the guest");
}

/// Creatures go for a guest as they would for the first Lantern, and what hurts a guest is
/// theirs to see.
#[test]
fn creatures_hunt_and_hurt_a_guest() {
    use super::guests::Who;
    let mut g = Game::new(7);
    g.next_tide = 99;
    let gi = g.add_guest(9);
    alone(&mut g, &[]);
    let (x, y) = room(&mut g, 30, -30, 20);
    g.ext.guests[gi].player.teleport(vec2(x as f32 + 10.5, (y + 1) as f32));
    g.ext.guests[gi].player.invuln = 0.0;
    g.keep_world();
    g.mobs.clear();
    let m = g.spawn_mob(super::db::creature("marrowmite"), vec2(x as f32 + 4.5, (y + 1) as f32), false);
    let id = g.mobs[m].id;
    let hp = g.ext.guests[gi].player.hp;
    let mut hurt_seen = false;
    for _ in 0..(10.0 / DT) as usize {
        let owned = g.step_with(&Input::default(), &[Input::default()]);
        for (r, who) in owned {
            hurt_seen |= who == Who::Guest(9)
                && g.fx[r].iter().any(|f| matches!(f, super::game::Fx::Sound(super::game::Sfx::Hurt, _)));
        }
        g.fx.clear();
        if g.ext.guests[gi].player.hp < hp {
            break;
        }
    }
    assert!(g.mobs.iter().any(|m| m.id == id), "the creature stayed though the first Lantern is far");
    assert!(g.ext.guests[gi].player.hp < hp, "the creature never reached the guest");
    assert!(hurt_seen, "the guest's hurt was not marked as theirs");
}

#[test]
fn nobody_flees_home_down_a_hole() {
    let mut g = Game::new(5);
    alone(&mut g, &[0]);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 40, hy + 40);
    for ty in y - 6..y + 30 {
        for tx in x - 30..x + 30 {
            g.world.set(tx, ty, tile::STONE);
        }
    }
    // A closed cave with one way on: down a shaft, and along a passage far below.
    for tx in x - 4..x + 5 {
        g.world.set(tx, y, tile::AIR);
        g.world.set(tx, y - 1, tile::AIR);
    }
    for ty in y..y + 20 {
        g.world.set(x - 4, ty, tile::AIR);
    }
    for tx in x - 25..x - 3 {
        g.world.set(tx, y + 19, tile::AIR);
        g.world.set(tx, y + 18, tile::AIR);
    }
    stand(&mut g, 0, x, y);
    g.spawn_mob(super::db::creature("clapperwing"), vec2(x as f32 + 3.5, (y + 1) as f32), false);
    g.flee(0, 0);
    let end = g.kin[0].route.last().copied();
    assert!(end.is_none_or(|p| p.1 <= y + 4), "fled into the deep: {end:?}");
}

#[test]
fn platforms_are_laid_from_a_spot_that_holds() {
    let mut g = Game::new(6);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 30, hy - 40);
    // A pit under an overhang, with next to no wall behind it. The way up passes corners that hold a step
    // but not a stop, and a platform laid from there was never laid at all.
    let pit = ["     ###", "      ##", "#    .##", "##   ###", "#### .##", "########"];
    for (dy, row) in pit.iter().enumerate() {
        for (dx, c) in row.chars().enumerate() {
            let at = (x + dx as i32, y + dy as i32);
            g.world.set(at.0, at.1, if c == '#' { tile::STONE } else { tile::AIR });
            g.world.put_wall(at.0, at.1, if c == '.' { tile::STONE } else { 0 });
        }
    }
    let ok = |_: (i32, i32)| true;
    let rules = super::path::Rules { max: 4000, build: Some(&ok), ..Default::default() };
    let to = (x + 5, y - 1);
    let found = super::path::route(&g.world, (x + 4, y + 4), to, &rules, |p, _| p == to);
    let (route, lay) = found.expect("a way out");
    let p = route[lay.first().expect("needs a platform").0 - 1];
    assert!(
        super::path::rests(&g.world, p.0, p.1, true),
        "lays from {p:?}, where nobody can stop: {route:?}"
    );
}
