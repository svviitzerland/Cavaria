//! A colony left to itself for some days: the rooms the Kin built, a party on its way, and the
//! panels of a colony of high renown.
use super::Studio;
use crate::sim::aims::Aim;
use crate::sim::body::DT;
use crate::sim::db::{item, tile};
use crate::sim::game::Game;
use crate::sim::player::Input;
use crate::sim::renown::{data, level_at};
use crate::sim::trek::{Stage, Trek};
use glam::vec2;

/// A campfire with a bench, a kitchen, three beds in the open and a small farm.
pub(super) fn camp(g: &mut Game) {
    let (hx, hy) = g.world.hearth;
    for (dx, t) in
        [(-8, tile::WORKBENCH), (7, tile::KITCHEN), (10, tile::BED), (13, tile::BED), (-12, tile::BED)]
    {
        for k in 0..3 {
            g.world.put(hx + dx + 1 - k, hy, tile::AIR);
            g.world.put(hx + dx + 1 - k, hy + 1, tile::STONE);
        }
        g.world.set(hx + dx, hy, t);
    }
    for x in hx - 22..hx - 14 {
        for y in hy - 3..=hy {
            g.world.put(x, y, tile::AIR);
        }
        g.world.put(x, hy + 1, tile::FARMSOIL);
    }
    g.stores.add(item::BARLEY, 6);
}

fn pass(g: &mut Game, until: impl Fn(&Game) -> bool, day: u32) {
    while g.day < day && !until(g) {
        for _ in 0..(1.0 / DT) as usize {
            g.step(&Input::default());
            g.fx.clear();
        }
    }
}

/// A gallery whose floor gave way: two at the edge, and somebody down in the hole with no way out.
fn pit(g: &mut Game, s: &mut Studio, secs: f32) {
    let (x, y) = (g.world.hearth.0 + 40, g.world.hearth.1 + 34);
    g.hollow(x - 16, y - 4, x + 9, y);
    g.hollow(x - 2, y + 5, x + 9, y + 11);
    for yy in y + 1..=y + 4 {
        for xx in x..=x + 3 {
            g.world.put(xx, yy, tile::AIR);
        }
    }
    for (dx, dy) in [(-12, -1), (-4, -2), (7, 10)] {
        g.world.put(x + dx, y + dy, tile::TORCH);
    }
    g.mobs.clear();
    let at = [(x - 1, y), (x - 4, y), (x + 6, y + 11)];
    for (k, p) in g.kin.iter_mut().zip(at) {
        k.reset_task();
        (k.food, k.rest, k.spirits) = (100.0, 100.0, 90.0);
        k.body.pos = vec2(p.0 as f32 + 0.5, p.1 as f32 + 1.0);
        k.body.was = k.body.pos;
    }
    let ids: Vec<u32> = g.kin.iter().map(|k| k.id).collect();
    g.kin[2].gear.lost = 9;
    let (who, aim) = (ids[..2].to_vec(), Aim::Lost(ids[2]));
    let (since, left) = (g.tick, g.tick);
    g.ext.mind.trek = Some(Trek {
        who,
        aim,
        goal: at[0],
        stage: Stage::Look,
        since,
        left,
        seen: true,
        ..Default::default()
    });
    g.time = 0.3;
    g.player.body.pos = vec2(x as f32 - 11.0, y as f32 + 1.0);
    let hangs = |g: &Game| g.ext.mind.trek.as_ref().is_some_and(|t| t.haul.is_some());
    for _ in 0..600 {
        if hangs(g) {
            break;
        }
        s.run(g, DT * 1.5, &Input::default());
    }
    s.run(g, secs, &Input::default());
    s.cam.pos = vec2(x as f32, y as f32 + 2.0);
}

/// `rope_<tenths>`: somebody lost comes up on a rope, that long after the first pull. `built<n>_<day>`: the n-th room of the colony as it stands on that day. `trek_<day>`: the first
/// party out since that day. `way_<day>`: the first way over a cliff since then, all but laid.
pub fn stage(name: &str, g: &mut Game, s: &mut Studio) {
    let (what, day) = name.split_once('_').unwrap_or((name, "8"));
    let day: u32 = day.parse().unwrap_or(8);
    if what == "rope" {
        pit(g, s, day as f32 / 10.0);
        return;
    }
    camp(g);
    g.next_tide = g.day + 2;
    if what == "trek" {
        for k in &mut g.kin {
            k.rest = 100.0;
        }
        pass(g, |g| g.day >= day && g.ext.mind.trek.as_ref().is_some_and(|t| t.stage == Stage::Look), 40);
        let who = g.ext.mind.trek.as_ref().and_then(|t| t.who.first().copied());
        let at = g.kin.iter().find(|k| Some(k.id) == who).map(|k| k.body.center());
        eprintln!("day {} trek {:?}", g.day, g.ext.mind.trek);
        s.cam.pos = at.unwrap_or(s.cam.pos);
        g.player.body.pos = s.cam.pos + vec2(60.0, 0.0);
        return;
    }
    if what == "way" {
        let near = |g: &Game| g.ext.mind.way.as_ref().is_some_and(|w| w.size >= 6 && w.left <= 1);
        pass(g, |g| g.day >= day && near(g), 40);
        let Some(w) = g.ext.mind.way.clone() else { return };
        eprintln!("day {} way {w:?}", g.day);
        s.cam.pos = (vec2(w.from.0 as f32, w.from.1 as f32) + vec2(w.to.0 as f32, w.to.1 as f32)) * 0.5;
        g.player.body.pos = s.cam.pos + vec2(60.0, 0.0);
        return;
    }
    pass(g, |_| false, day);
    // On to the morning, so the picture is a bright one.
    while g.time < 0.12 || g.time > 0.4 {
        g.step(&Input::default());
        g.fx.clear();
    }
    let n: usize = what.trim_start_matches("built").parse().unwrap_or(0);
    let mut rooms: Vec<_> = g.ext.rooms.list.iter().map(|r| (r.kind, r.center(), r.stars)).collect();
    let (hx, hy) = g.world.hearth;
    rooms.sort_by_key(|r| (r.1.0 - hx).abs() + (r.1.1 - hy).abs());
    eprintln!("day {} rooms {rooms:?} built {}", g.day, g.ext.mind.built);
    let c = rooms.get(n).map_or((hx, hy), |r| r.1);
    s.cam.pos = vec2(c.0 as f32 + 0.5, c.1 as f32 - 2.0);
}

/// Renown at level 40, every perk taken, some many times over, and made goals on show.
pub fn grand(g: &mut Game, offer: bool) {
    g.ext.rooms.ready = false;
    let r = &mut g.ext.renown;
    r.done = data().goals.iter().map(|q| q.id.clone()).collect();
    r.level = 40;
    r.points = level_at(40) + 9;
    r.perks = data().perks.iter().map(|p| p.id.clone()).collect();
    r.more = r.perks.iter().enumerate().map(|(i, p)| (p.clone(), (i as u32 * 7) % 5)).collect();
    r.more.retain(|m| m.1 > 0);
    r.offer = if offer { vec!["pathfinders".into(), "thrift".into(), "rise".into()] } else { vec![] };
    r.owed = if offer { 2 } else { 0 };
    r.coming = 1;
    r.chains = vec![("have".into(), 9), ("far".into(), 4), ("slain".into(), 6)];
    r.made = 1;
    r.primed = true;
    g.ext.mind.far = 640;
    g.ext.mind.treks = 14;
    let (hx, hy) = g.world.hearth;
    let day = g.day;
    for (n, woe) in [crate::sim::mind::Woe::Beast, crate::sim::mind::Woe::Lava].into_iter().enumerate() {
        g.ext.mind.scars.push(crate::sim::mind::Scar { at: (hx - 90 + n as i32 * 220, hy + 120), woe, day });
    }
    for (n, it) in [item::SILVER_ORE, item::AMBER, item::COPPER_ORE].into_iter().enumerate() {
        g.ext.mind.finds.push(crate::sim::mind::Find {
            at: (hx + 40 + n as i32 * 50, hy + 90),
            item: it,
            day,
        });
    }
    g.refresh();
}
