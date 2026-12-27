//! How a gang of Kin gets through marked rock.
use super::body::DT;
use super::db::{item, tile};
use super::game::{Cmd, Game, MarkKind};
use super::kin::{Role, Task, Trait};
use super::path::{self, P};
use super::player::Input;
use super::worldgen::grow_tree;
use glam::vec2;

fn stand(g: &mut Game, i: usize, p: P) {
    let k = &mut g.kin[i];
    k.body.pos = vec2(p.0 as f32 + 0.5, p.1 as f32 + 1.0);
    k.body.was = k.body.pos;
    k.body.vel = glam::Vec2::ZERO;
    k.reset_task();
}

/// Half dug out, as players leave it: a pit under the camp with a shaft, blocks left on the floor,
/// against the wall and in the air, all marked.
fn pit(seed: u64, n: usize) -> (Game, Vec<P>) {
    let mut g = Game::new(seed);
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.05;
    g.day = 4;
    g.stores.add(item::BREAD, 400);
    g.stores.add(item::TORCH, 40);
    g.stores.add(item::PLATFORM, 40);
    g.stores.add(item::PICK_FLINT, 4);
    g.stores.add(item::SHOVEL_FLINT, 4);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 8, hy + 16);
    for ty in y - 9..=y + 4 {
        for tx in x - 4..=x + 14 {
            g.world.put(tx, ty, tile::DIRT);
            g.world.put_wall(tx, ty, tile::DIRT);
        }
    }
    g.hollow(x, y - 7, x + 9, y);
    for ty in hy + 1..y - 7 {
        for tx in [x + 5, x + 6] {
            g.world.put(tx, ty, tile::AIR);
            g.world.put(tx, ty, tile::LADDER);
        }
    }
    g.world.put(x + 3, y - 4, tile::TORCH);
    g.world.put(x + 7, y - 4, tile::TORCH);
    let mut marked = vec![];
    for (dx, dy) in [
        (0, -4),
        (1, -4),
        (0, -3),
        (1, -3),
        (1, -2),
        (0, 0),
        (1, 0),
        (2, 0),
        (5, 0),
        (6, 0),
        (5, -1),
        (6, -1),
        (8, -4),
    ] {
        let p = (x + dx, y + dy);
        g.world.put(p.0, p.1, tile::STONE);
        marked.push(p);
    }
    for i in 0..4 {
        for dy in 0..3 {
            let p = (x + 10 + i, y - dy);
            g.world.put(p.0, p.1, tile::STONE);
            marked.push(p);
        }
    }
    while g.kin.len() < n {
        g.spawn_kin(vec2(hx as f32, hy as f32));
    }
    g.kin.truncate(n);
    for i in 0..n {
        stand(&mut g, i, (x + 3 + i as i32 % 2, y));
        let k = &mut g.kin[i];
        k.traits = [Trait::Cheerful, Trait::Nimble];
        (k.food, k.rest, k.spirits) = (100.0, 100.0, 90.0);
        k.hp = k.max_hp();
        k.role = Role::Helper;
        k.gear.jobs = Role::Helper.jobs();
        g.own_tool(i, item::PICK_FLINT);
        g.own_tool(i, item::SHOVEL_FLINT);
    }
    g.mobs.clear();
    for p in &marked {
        g.command(Cmd::Mark(MarkKind::Dig, *p, *p));
    }
    (g, marked)
}

/// What came of it: seconds until the last block was dug, ticks of digging, and how many of those
/// were spent in mid-air with nothing but the wall behind to hold on to. `gone` is who walked off
/// while there was more to dig than hands to dig it.
struct Shift {
    secs: f32,
    work: u32,
    air: u32,
    gone: Vec<String>,
}
fn shift(seed: u64, n: usize) -> Shift {
    let (mut g, marked) = pit(seed, n);
    let mut s = Shift { secs: 99.0, work: 0, air: 0, gone: vec![] };
    for t in 0..(60.0 / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
        let left = marked.iter().filter(|p| g.marks.contains_key(p)).count();
        for k in &g.kin {
            let (x, y) = k.tile();
            if k.arrived() && matches!(k.task, Task::Dig(_)) {
                s.work += 1;
                s.air += u32::from(!path::rests(&g.world, x, y, true));
            }
            let away = marked.iter().all(|p| (p.0 - x).abs().max((p.1 - y).abs()) > 8);
            if away && left > n {
                s.gone.push(format!("{:.1} {} {:?} {}", t as f32 * DT, k.name, k.task, k.thought));
            }
        }
        if left == 0 {
            s.secs = t as f32 * DT;
            break;
        }
    }
    s
}

/// Whoever begins on marked rock stays until it is dug. One used to go off for a torch or on an
/// outing after a block or two, and the next one came and did the same.
#[test]
fn a_gang_stays_until_the_marked_rock_is_gone() {
    let (mut work, mut air) = (0, 0);
    for (seed, n) in [(3, 3), (7, 3), (7, 5), (12, 2), (21, 4)] {
        let s = shift(seed, n);
        println!("seed {seed}, {n} Kin: {:.1} s, {} of {} ticks in the air", s.secs, s.air, s.work);
        assert!(s.gone.is_empty(), "seed {seed}, {n} Kin: walked off at {}", s.gone[0]);
        assert!(s.secs < 30.0, "seed {seed}, {n} Kin: {:.1} s", s.secs);
        (work, air) = (work + s.work, air + s.air);
    }
    // Only for the blocks that hang where no floor is near. It used to be more than a quarter.
    assert!(air * 8 < work, "{air} of {work} ticks in the air");
}

/// The marks on a tree go when it falls, whoever fells it, and those on a block with the block.
#[test]
fn no_mark_outlives_what_it_was_on() {
    let mut g = Game::new(3);
    g.kin.clear();
    let (hx, hy) = g.world.hearth;
    let x = hx + 9;
    for y in hy - 14..=hy {
        for tx in x - 7..=x + 7 {
            g.world.put(tx, y, tile::AIR);
        }
    }
    g.world.put(x, hy + 1, tile::GRASS);
    g.world.put(x + 1, hy + 1, tile::DIRT);
    grow_tree(&mut g.world, x, hy, 6);
    g.command(Cmd::Mark(MarkKind::Dig, (x - 6, hy - 13), (x + 6, hy - 1)));
    g.command(Cmd::Mark(MarkKind::Dig, (x + 1, hy + 1), (x + 1, hy + 1)));
    assert!(g.marks.len() > 6);
    g.break_tile(x, hy, 0, true);
    let left: Vec<_> = g.marks.keys().copied().collect();
    assert_eq!(left, [(x + 1, hy + 1)], "marks on air");
    g.break_tile(x + 1, hy + 1, 0, true);
    assert!(g.marks.is_empty());
    // Marked down to its foot, the stump is wanted gone too and keeps its mark.
    g.boons = super::renown::Boons::default();
    grow_tree(&mut g.world, x, hy, 6);
    g.command(Cmd::Mark(MarkKind::Dig, (x, hy - 5), (x, hy)));
    g.break_tile(x, hy - 2, 0, true);
    assert_eq!(g.world.get(x, hy), tile::STUMP);
    assert_eq!(g.marks.keys().copied().collect::<Vec<_>>(), [(x, hy)]);
}
