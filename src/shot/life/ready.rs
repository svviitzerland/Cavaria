//! The last days of autumn as the Kin live them on their own, frame by frame: `life:ready:<what>`.
//! `home` is the whole camp, one picture after `LIFE_SECS`. `field`, `roof`, `coat` and `wood` follow
//! whoever is the first at it, from the moment they set out. `day=16.2` asks for another day.
use super::{crowd, envf, step};
use crate::shot::Studio;
use crate::shot::settle::camp;
use crate::sim::db::{db, item, tile};
use crate::sim::feel::CLOTHES;
use crate::sim::game::Game;
use crate::sim::kin::Task;
use crate::sim::player::Input;
use glam::{Vec2, vec2};

/// A house with three beds, as near to the fire as level ground allows, and two planks gone from its
/// roof. The middle of its floor.
fn house(g: &mut Game) -> Option<Vec2> {
    let hx = g.world.hearth.0;
    let top = |x: i32| g.world.surface_at(x);
    let level = |x: &i32| (*x..x + 16).all(|c| (top(c) - top(x + 8)).abs() <= 1);
    let x = (hx + 16..hx + 60).chain(hx - 60..hx - 40).find(level)?;
    let floor = top(x + 8) - 1;
    for c in x..x + 16 {
        (0..14).for_each(|up| g.world.put(c, floor - up, tile::AIR));
        g.world.put(c, floor + 1, tile::GRASS);
        (2..4).for_each(|down| g.world.put(c, floor + down, tile::DIRT));
    }
    let beds = g.build_home(x + 3, floor, 10, &[2, 5, 8]);
    for c in x + 2..=x + 13 {
        g.world.put(c, floor - 4, if (x + 6..x + 8).contains(&c) { tile::AIR } else { tile::PLANKS });
        g.world.put(c, floor + 1, tile::PLANKS);
        if c == x + 2 || c == x + 13 {
            (1..4).for_each(|up| g.world.put(c, floor - up, tile::PLANKS));
        }
    }
    for (k, b) in g.kin.iter_mut().zip(beds) {
        k.bed = Some(b);
    }
    g.rooms_now();
    Some(vec2(x as f32 + 8.0, floor as f32 + 1.0))
}

/// Is Kin `i` at it?
fn at_it(g: &Game, i: usize, what: &str) -> bool {
    match g.kin[i].task {
        Task::Gather(p) => what == "field" && g.world.get(p.0, p.1) == tile::BARLEY,
        Task::Build(p) => what == "roof" && g.ext.year.mended.contains(&p),
        Task::Cook(r) => what == "coat" && CLOTHES.contains(&db().recipes[r as usize].out),
        Task::Chop(_) => what == "wood",
        _ => false,
    }
}

pub fn series(what: &str, g: &mut Game, s: &mut Studio, shot: &mut dyn FnMut(&mut Game, &mut Studio, Vec2)) {
    let day = g.world.now.t as f32;
    camp(g);
    crowd(g, 6);
    let (hx, hy) = g.world.hearth;
    for x in hx - 22..hx - 14 {
        g.world.put(x, hy, tile::BARLEY);
        g.world.set_meta(x, hy, 3);
    }
    for it in [item::PLANKS, item::STONE, item::WOOD, item::FIBER, item::BREAD] {
        g.stores.add(it, 60);
    }
    let home = house(g);
    // Just before midnight, so that the morning brings what it brings.
    g.set_date(if day < 1.0 { 15.99 } else { day });
    g.next_tide = 99;
    let (i, frames) = (Input::default(), envf("LIFE_FRAMES", 12.0) as usize);
    let each = (envf("LIFE_SECS", 1.0) / crate::sim::body::DT) as usize;
    let mut who = None;
    if what != "home" {
        for _ in 0..60 * 900 {
            step(g, s, &i, 1);
            who = (0..g.kin.len()).find(|k| at_it(g, *k, what)).map(|k| g.kin[k].id);
            if who.is_some() {
                break;
            }
        }
    }
    for _ in 0..frames {
        let k = g.kin.iter().find(|k| Some(k.id) == who);
        let at = k.map_or(vec2(hx as f32 + 0.5, hy as f32 - 1.0), |k| k.body.pos + vec2(0.7, -1.4));
        for k in g.kin.iter().filter(|k| who.is_none_or(|w| w == k.id)) {
            eprintln!("day {:.2}: {} {:?} {:?}", g.world.now.t, k.name, k.task, k.thought);
        }
        // A hole is seen from the middle of the house.
        shot(g, s, if what == "roof" { home.map_or(at, |h| h - vec2(0.0, 2.0)) } else { at });
        step(g, s, &i, each);
    }
}
