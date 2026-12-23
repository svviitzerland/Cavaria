//! Shots of the endless mountain: its rock, places, creatures and further lands.
use crate::gfx::camera::level;
use crate::shot::{Studio, go_climate};
use crate::sim::body::Body;
use crate::sim::db::{BiomeId, TileId, creature, db, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::player::Input;
use crate::sim::world::{EDGE, H, PlaceKind, R, region_of};
use glam::{Vec2, vec2};

const NEW: [&str; 13] = [
    "tetherling",
    "brinewalker",
    "stumpling",
    "gnawer",
    "latecomer",
    "burrower",
    "wayfly",
    "rustback",
    "heathfox",
    "reedback",
    "cragram",
    "ashling",
    "old_sleeper",
];

fn stand(g: &mut Game, s: &mut Studio, x: i32, y: i32) {
    g.world.ensure(region_of(x, y));
    g.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
    g.keep_world();
    s.cam.pos = g.player.body.center();
}
fn look(g: &Game, d: Vec2) -> Input {
    Input { aim: g.player.body.center() + d, ..Default::default() }
}
/// Lanterns on the floors around, so there is something to see.
fn light_up(g: &mut Game, x: i32, y: i32) {
    for xx in (x - 24..=x + 24).step_by(8) {
        let floor = |yy: &i32| {
            g.world.get(xx, *yy) == tile::AIR && g.world.solid(xx, *yy + 1) && g.world.liquid(xx, *yy).0 == 0
        };
        for yy in (y - 12..y + 12).filter(floor).collect::<Vec<_>>() {
            g.world.set(xx, yy, tile::LANTERN);
        }
    }
}
/// The roomiest bit of floor in a region where `ok` holds.
pub(super) fn floor_in(g: &Game, k: (i32, i32), ok: impl Fn(i32, i32) -> bool) -> Option<(i32, i32)> {
    let w = &g.world;
    let mut best = None;
    let mut most = 0;
    for x in (k.0 * R + 24..k.0 * R + R - 24).step_by(5) {
        for y in k.1 * H + 14..k.1 * H + H - 14 {
            if w.solid(x, y) || !w.solid(x, y + 1) || w.liquid(x, y).0 > 0 || !ok(x, y) {
                continue;
            }
            let open = (-9..=9)
                .flat_map(|dx| (-6..=3).map(move |dy| (x + dx * 2, y + dy)))
                .filter(|p| !w.solid(p.0, p.1))
                .count();
            // Rooms look best neither cramped nor empty.
            if open > most && open < 130 {
                (most, best) = (open, Some((x, y)));
            }
        }
    }
    best
}

/// An empty hall in a biome, dark but for the player's lamp: what the far view behind it is like.
fn hall(biome: &str, g: &mut Game, s: &mut Studio) {
    let named = |b: &BiomeId| format!("{b:?}").to_lowercase() == biome;
    let want = db().biomes.iter().map(|b| b.id).find(named).expect("a biome");
    for (r, y) in (0..40).flat_map(|r| [r, -r]).flat_map(|r| (0..24).map(move |k| (r, 150 + k * 90))) {
        let x = r * R + R / 2;
        if g.world.biome_at(x, y) != want || g.world.biome_at(x, y - 20) != want {
            continue;
        }
        for k in [(r, y.div_euclid(H)), (r, y.div_euclid(H) - 1)] {
            g.world.ensure(k);
        }
        stand(g, s, x, y);
        // A second hall under the first, as caverns are open below too, and no wall behind either.
        for (x0, y0, x1, y1) in [(x - 34, y - 20, x + 34, y), (x + 4, y + 2, x + 34, y + 16)] {
            g.hollow(x0, y0, x1, y1);
            (y0..=y1).for_each(|y| (x0..=x1).for_each(|x| g.world.put_wall(x, y, 0)));
        }
        g.mobs.clear();
        s.run(g, 2.0, &look(g, vec2(3.0, 0.0)));
        g.mobs.clear();
        return;
    }
}

/// Eight kinds of natural ground side by side, each with a lit hollow before its own back wall.
fn samples(page: usize, g: &mut Game, s: &mut Studio) {
    let kinds = (0..db().tiles.len()).map(|t| t as TileId).filter(|t| crate::gfx::stones::natural(*t));
    let kinds: Vec<TileId> = kinds.skip(page * 8).take(8).collect();
    let (x0, y0) = (R / 2 - 20, 400);
    g.world.ensure(region_of(x0, y0));
    for (y, x) in (-4..28i32).flat_map(|y| (-4..44i32).map(move |x| (y, x))) {
        let Some(t) = kinds.get(((x / 10).clamp(0, 3) + i32::from(y > 11) * 4) as usize) else { continue };
        // A round hollow with a step in it.
        let (dx, dy) = ((x.rem_euclid(10) - 4) as f32 - 0.5, (y.rem_euclid(12) - 5) as f32);
        let open = (dx / 3.4).powi(2) + (dy / 2.8).powi(2) < 1.0 && (0..40).contains(&x);
        g.world.put(x0 + x, y0 + y, if open { tile::AIR } else { *t });
        g.world.put_wall(x0 + x, y0 + y, *t);
        g.world.set_liquid(x0 + x, y0 + y, 0, false);
        if x % 10 == 3 && y.rem_euclid(12) == 4 {
            g.world.put(x0 + x, y0 + y, tile::TORCH);
        }
    }
    stand(g, s, x0 + 15, y0 + 7);
    g.mobs.clear();
    s.run(g, 1.0, &look(g, vec2(3.0, 0.0)));
}

/// Sets up one of these scenes. False when the name is not one of them. The part of the day can follow the name:
/// `land7:0.8` is the ash fields at night.
pub fn stage(name: &str, g: &mut Game, s: &mut Studio) -> bool {
    let (name, hour) = name.split_once(':').unwrap_or((name, "0.3"));
    let Ok(hour) = hour.parse() else { return false };
    let num = |p: &str| name.strip_prefix(p).and_then(|n| n.parse::<i32>().ok());
    g.time = hour;
    if let Some(d) = num("border") {
        // `d` tiles east of the first border in the east, less ten tens: border10 is right on it.
        let home = g.world.hearth.0;
        let edge = (home..home + 2000).find(|&x| g.world.climate_at(x) != g.world.climate_at(home));
        let x = edge.unwrap_or(home) + (d - 10) * 10;
        stand(g, s, x, g.world.surface_at(x) - 1);
        g.time = hour;
        s.run(g, 2.0, &look(g, vec2(3.0, 0.0)));
        return true;
    }
    if let "valley" | "hill" = name {
        // The place near home that lies deepest below the land around it, or highest above.
        let (home, side) = (g.world.hearth.0, if name == "hill" { 1.0 } else { -1.0 });
        let over = |x: i32| side * (level(&g.world, f64::from(x), 48) - f64::from(g.world.surface_at(x)));
        let best = (home - 400..home + 400).step_by(3).max_by(|&a, &b| over(a).total_cmp(&over(b)));
        let x = best.unwrap_or(home);
        stand(g, s, x, g.world.surface_at(x) - 1);
        s.run(g, 3.0, &look(g, vec2(3.0, 0.0)));
        return true;
    }
    if let Some(c) = num("land") {
        go_climate(g, s, c as u8);
        // On a dry day, to see far.
        let w = &mut g.ext.nature.weather;
        (w.rain, w.fog, w.storm) = (0.0, 0.0, false);
        s.run(g, 3.0, &look(g, vec2(3.0, 0.0)));
        return true;
    }
    if let Some(k) = num("stratum") {
        let st = g.world.stratum(k - 1);
        let mid = i32::midpoint(st.top, st.bottom);
        g.world.ensure(region_of(20, mid));
        let at = floor_in(g, region_of(20, mid), |_, y| (st.top + 12..st.bottom - 12).contains(&y));
        let (x, y) = at.unwrap_or((20, mid));
        stand(g, s, x, y);
        light_up(g, x, y);
        s.run(g, 2.0, &look(g, vec2(3.0, 0.0)));
        return true;
    }
    if let Some(k) = num("samples") {
        samples(k as usize - 1, g, s);
        return true;
    }
    if let Some(b) = name.strip_prefix("view_") {
        hall(b, g, s);
        return true;
    }
    if let Some(b) = name.strip_prefix("biome_") {
        let named = |id: &BiomeId| format!("{id:?}").to_lowercase().ends_with(b);
        let Some(want) = db().biomes.iter().map(|b| b.id).find(named) else { return false };
        for r in [0, 1, -1, 2, -2, 3, -3, 4, 5, 6, 7, 8] {
            for b in 0..4 {
                g.world.ensure((r, b));
                let at = floor_in(g, (r, b), |x, y| {
                    y > g.world.surface_at(x) + 30 && g.world.biome_at(x, y) == want
                });
                if let Some((x, y)) = at {
                    stand(g, s, x, y);
                    light_up(g, x, y);
                    s.run(g, 2.0, &look(g, vec2(3.0, 0.0)));
                    return true;
                }
            }
        }
        return true;
    }
    let kind = match name {
        "ruin" => PlaceKind::Ruin,
        "works" => PlaceKind::Works,
        "oldbridge" => PlaceKind::Bridge,
        "callvault" => PlaceKind::CallVault,
        "lightvault" => PlaceKind::LightVault,
        "sleeper" => PlaceKind::Sleeper,
        "tower" => PlaceKind::Tower,
        "loft" => PlaceKind::Loft,
        "denizens" => {
            let (hx, _) = g.world.hearth;
            stand(g, s, hx + 6, g.world.surface_at(hx + 6) - 1);
            let floor = g.world.surface_at(hx + 6);
            // Two shelves to stand on.
            for x in hx - 14..hx + 28 {
                for y in floor - 16..floor {
                    g.world.put(x, y, tile::AIR);
                }
                for y in [floor, floor - 8] {
                    g.world.put(x, y, tile::STONE);
                }
            }
            g.mobs.clear();
            for (i, n) in NEW.iter().enumerate() {
                let x = hx as f32 - 12.0 + i as f32 * 2.9;
                for (y, phase) in [(floor, 1), (floor - 8, 0)] {
                    let i = g.spawn_mob(creature(n), vec2(x, y as f32), true);
                    let m = &mut g.mobs[i];
                    m.phase = phase;
                    m.facing = 1;
                    m.t = 0.2;
                }
            }
            stand(g, s, hx + 6, floor - 1);
            return true;
        }
        "props" => {
            let (hx, _) = g.world.hearth;
            let floor = g.world.surface_at(hx + 6);
            stand(g, s, hx + 6, floor - 1);
            for x in hx - 16..hx + 30 {
                (floor - 16..floor).for_each(|y| g.world.put(x, y, tile::AIR));
                g.world.put(x, floor, tile::STONE);
                g.world.put(x, floor - 8, tile::STONE);
            }
            let all = [
                tile::WEB,
                tile::VENT,
                tile::SALTSPIRE,
                tile::STONEFERN,
                tile::REED,
                tile::RAIL,
                tile::CART,
                tile::LIFT,
                tile::CALLSTONE,
                tile::LIGHTSTONE,
                tile::SPYGLASS,
                tile::SKYBLOOM,
            ];
            for (i, t) in all.into_iter().enumerate() {
                let x = hx - 13 + i as i32 * 3;
                g.world.put(x, floor - 1, t);
                g.world.put(x, floor - 9, t);
                g.world.set_meta(x, floor - 9, 1);
            }
            for x in [hx - 12, hx + 24] {
                g.world.put(x, floor - 7, tile::THREADPOD);
            }
            for (i, t) in [
                tile::THREADSTONE,
                tile::SALTSTONE,
                tile::BARKSTONE,
                tile::RUSTSTONE,
                tile::CLOUDSTONE,
                tile::GATEBAR,
                tile::HARKSTONE,
            ]
            .into_iter()
            .enumerate()
            {
                for d in 0..9 {
                    let x = hx - 15 + i as i32 * 5 + d % 3;
                    g.world.put(x, floor - 6 + d / 3, t);
                    debug_assert!(tile_def(t).solid);
                }
            }
            g.mobs.clear();
            return true;
        }
        "sky" => PlaceKind::Loft,
        // The last ground in the east, or in the west, and the wall it ends in.
        "edge" | "westedge" => {
            let x = if name == "edge" { EDGE - 9 } else { 8 - EDGE };
            g.world.ensure(region_of(x, 60));
            stand(g, s, x, g.world.surface_at(x) - 1);
            s.run(g, 3.0, &look(g, vec2(3.0, 0.0)));
            return true;
        }
        "farout" => {
            let x = 1_000_000;
            g.world.ensure(region_of(x, 60));
            stand(g, s, x, g.world.surface_at(x) - 1);
            s.run(g, 3.0, &look(g, vec2(3.0, 0.0)));
            return true;
        }
        "gate" => {
            g.opened = vec![true; crate::sim::strata::SEALS];
            let row = g.world.seal_row(crate::sim::strata::SEALS).unwrap_or(0);
            for r in -2..3 {
                g.world.ensure(region_of(r * R, row - 10));
            }
            let at = g.world.places.iter().find(|p| p.kind == PlaceKind::Seal && p.y > g.world.below());
            if let Some((x, y)) = at.map(|p| (p.x, p.y)) {
                stand(g, s, x + 3, y);
                for (id, n) in g.seal_price(crate::sim::strata::SEALS) {
                    g.stores.add(id, n);
                }
                g.command(crate::sim::game::Cmd::Unseal);
                g.player.invuln = 99.0;
                for _ in 0..90 {
                    g.player.hp = 100.0;
                    s.run(g, 1.0, &look(g, vec2(-3.0, -1.0)));
                    if g.mobs.iter().any(|m| m.def().boss) {
                        break;
                    }
                }
                s.run(g, 1.5, &look(g, vec2(-3.0, -1.0)));
            }
            return true;
        }
        _ => return false,
    };
    // The nearest one, in ground made as far as it takes.
    let bands = if name == "sky" || name == "loft" { -1..0 } else { 0..5 };
    for r in (0..24).flat_map(|d| [d, -d]) {
        for b in bands.clone() {
            g.world.ensure((r, b));
        }
        if let Some((x, y)) = g.world.places.iter().find(|p| p.kind == kind).map(|p| (p.x, p.y)) {
            // Beside whoever sleeps there, not on top.
            let x = if kind == PlaceKind::Sleeper { x - 11 } else { x };
            let feet =
                (y - 2..y + 14).find(|yy| !g.world.solid(x, *yy) && g.world.solid(x, *yy + 1)).unwrap_or(y);
            stand(g, s, x, feet);
            g.player.body = Body::new(vec2(x as f32 + 0.5, feet as f32 + 1.0), 0.7, 1.7);
            if y > g.world.surface_at(x) + 10 {
                light_up(g, x, feet);
            }
            s.run(g, if kind == PlaceKind::Sleeper { 2.5 } else { 1.0 }, &look(g, vec2(3.0, 0.0)));
            return true;
        }
    }
    true
}
