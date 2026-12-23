//! People's motion caught frame by frame, close up: `cavaria shot anim:<what> out.png 7 1280x720`
//! writes `out-0.png`, `out-1.png`... Set `ANIM_ZOOM` for another zoom (6 by default; the game
//! plays at about 2). What: pick, axe, shovel, hammer, blade, spear, punch, land, kinfall, hop, jump,
//! swim, climb, idle, haul, work, react, mob, auger.
use super::{Studio, series_path, teleport};
use crate::gfx::anim::Fidget;
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::sim::body::DT;
use crate::sim::db::{Station, TileId, creature, db, item, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::inv::Stack;
use crate::sim::kin::Task;
use crate::sim::player::Input;
use crate::sim::world::FULL;
use glam::{Vec2, vec2};

/// Runs exactly `n` ticks.
fn ticks(g: &mut Game, s: &mut Studio, n: usize, i: &Input) {
    if n > 0 {
        s.run(g, DT * (n as f32 + 0.01), i);
    }
}

/// A flat, empty patch of ground around (x, y), `up` tiles high.
fn clear(g: &mut Game, x: i32, y: i32, up: i32) {
    for dx in -12..=12 {
        for ty in y - up..=y {
            g.world.set(x + dx, ty, tile::AIR);
            g.world.set_liquid(x + dx, ty, 0, false);
        }
        g.world.set(x + dx, y + 1, tile::GRASS);
        for ty in y + 2..y + 6 {
            g.world.set(x + dx, ty, tile::DIRT);
        }
    }
}

pub fn series(what: &str, out: &str, g: &mut Game, s: &mut Studio) {
    g.time = 0.3;
    g.next_tide = 99;
    let (hx, _) = g.world.hearth;
    let x = hx + 14;
    let y = g.world.surface_at(x) - 1;
    clear(g, x, y, 18);
    teleport(g, s, x, y);
    // A clean-shaven player in a bright shirt reads best close up.
    if let Some(m) = &mut g.ext.me {
        m.look = (m.look & !(3 << 17) & !(7 << 8)) | (1 << 8);
    }
    let me = g.ext.me.as_ref().map_or(0, |m| m.id);
    // Empty hands, unless a scenario hands something over.
    g.player.bag.0[0] = None;
    g.player.sel = 0;
    let feet = g.player.body.pos;
    for k in &mut g.kin {
        k.body.pos = feet + vec2(-40.0, 0.0);
        k.body.was = k.body.pos;
        k.reset_task();
    }
    let still = |g: &Game, d: Vec2| Input { aim: g.player.body.center() + d, ..Input::default() };
    s.run(g, 0.5, &still(g, vec2(3.0, 0.0)));
    let zoom = if matches!(what, "haul" | "work" | "react") { 4.0 } else { 6.0 };
    s.cam.zoom = std::env::var("ANIM_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(zoom);
    let mut n = 0;
    let mut snap = |g: &mut Game, s: &mut Studio, focus: Vec2| {
        s.cam.pos = focus;
        g.drops.clear();
        s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, &n.to_string()));
        n += 1;
    };
    let focus = feet - vec2(-1.0, 0.9);
    match what {
        "pick" | "axe" | "shovel" | "hammer" | "blade" | "spear" | "punch" => {
            let (held, block, at): (Option<_>, TileId, (i32, i32)) = match what {
                "pick" => (Some(item::PICK_COPPER), tile::STONE, (x + 1, y - 1)),
                "axe" => (Some(item::AXE_COPPER), tile::PLANKS, (x + 1, y - 1)),
                "shovel" => (Some(item::SHOVEL_COPPER), tile::DIRT, (x + 1, y)),
                "hammer" => (Some(item::HAMMER_COPPER), tile::PLANKS, (x + 1, y - 1)),
                "blade" => (Some(item::BLADE_SILVER), tile::DIRT, (x + 1, y - 1)),
                "spear" => (Some(item::SPEAR_COPPER), tile::DIRT, (x + 2, y - 1)),
                _ => (None, tile::DIRT, (x + 1, y - 1)),
            };
            g.player.bag.0[0] = held.map(|id| Stack { id, n: 1 });
            g.player.sel = 0;
            g.world.set(at.0, at.1, block);
            let hit =
                Input { main: true, aim: vec2(at.0 as f32 + 0.5, at.1 as f32 + 0.5), ..Input::default() };
            // The block takes blows but never breaks, so its cracks show.
            let keep = |g: &mut Game| {
                if g.world.get(at.0, at.1) != block {
                    g.world.set(at.0, at.1, block);
                }
                let hard = tile_def(block).hard;
                if let Some(d) = g.world.damage.get_mut(&at) {
                    *d = d.min(hard * 0.7);
                }
            };
            for _ in 0..90 {
                ticks(g, s, 1, &hit);
                keep(g);
            }
            // Wait for a blow, then follow it through to the next.
            for _ in 0..120 {
                if s.fx.fig(me).is_some_and(|f| f.blow < DT * 0.5) {
                    break;
                }
                ticks(g, s, 1, &hit);
                keep(g);
            }
            let mut now = 0;
            for t in [0, 1, 3, 5, 8, 11, 14, 18, 22, 26] {
                for _ in now..t {
                    ticks(g, s, 1, &hit);
                    keep(g);
                }
                now = t;
                snap(g, s, focus);
            }
        }
        "auger" => {
            // Two rows of ice over water in midwinter, from the first turn until it is through.
            g.set_date(21.3);
            for dx in -12..=12 {
                for ty in y + 1..y + 6 {
                    g.world.put(x + dx, ty, if ty < y + 3 { tile::LAKE_ICE } else { tile::AIR });
                    let (ice, water) = if ty < y + 3 { (FULL, 0) } else { (0, FULL) };
                    g.world.set_meta(x + dx, ty, ice);
                    g.world.set_liquid(x + dx, ty, water, false);
                }
            }
            g.player.bag.0[0] = Some(Stack { id: item::ICE_AUGER, n: 1 });
            let turn = Input { main: true, aim: feet + vec2(2.0, 0.3), ..Input::default() };
            let mut now = 0;
            for t in [0, 4, 10, 14, 18, 22, 60, 90, 116, 124] {
                ticks(g, s, t - now, &turn);
                now = t;
                snap(g, s, focus);
            }
        }
        "land" | "hop" => {
            // Ten tiles: hard enough to sit down, short of a fall that hurts.
            let up = if what == "land" { 10.0 } else { 4.0 };
            g.player.teleport(feet - vec2(0.0, up));
            let i = still(g, vec2(3.0, 0.0));
            for _ in 0..240 {
                ticks(g, s, 1, &i);
                if g.player.body.ground {
                    break;
                }
            }
            let mut now = 0;
            let times: &[usize] =
                if what == "land" { &[0, 3, 7, 12, 18, 24, 30, 36, 41, 46] } else { &[0, 2, 4, 6, 9, 12] };
            for &t in times {
                ticks(g, s, t - now, &i);
                now = t;
                snap(g, s, focus);
            }
        }
        "kinfall" => {
            // A Kin dropped from ten tiles: sits, rubs their head, gets up.
            let k = &mut g.kin[0];
            k.body.pos = feet - vec2(-2.0, 10.0);
            k.body.was = k.body.pos;
            k.body.vel = Vec2::ZERO;
            k.reset_task();
            let i = still(g, vec2(3.0, 0.0));
            for _ in 0..240 {
                ticks(g, s, 1, &i);
                if s.fx.fig(g.kin[0].id).is_some_and(|f| f.land < DT * 0.5) {
                    break;
                }
            }
            let mut now = 0;
            for t in [0, 3, 7, 12, 18, 24, 30, 36, 41, 46] {
                ticks(g, s, t - now, &i);
                now = t;
                snap(g, s, focus + vec2(2.0, 0.0));
            }
        }
        "jump" => {
            let mut now = 0;
            for t in [0, 1, 4, 10, 18, 26, 32, 38, 44, 50] {
                for k in now..t {
                    let i = Input { jump: k < 12, jump_hit: k == 0, ..still(g, vec2(3.0, 0.0)) };
                    ticks(g, s, 1, &i);
                }
                now = t;
                let c = vec2(focus.x, g.player.body.pos.y - 1.0);
                snap(g, s, c);
            }
        }
        "swim" => {
            for dx in -12..=12 {
                for ty in y - 6..=y {
                    g.world.set_liquid(x + dx, ty, 255, false);
                }
            }
            g.player.teleport(feet - vec2(0.0, 3.0));
            for k in 0..10 {
                let i = Input { x: if k < 6 { 1.0 } else { 0.0 }, up: true, ..still(g, vec2(3.0, 0.0)) };
                ticks(g, s, if k == 0 { 20 } else { 5 }, &i);
                let c = g.player.body.pos - vec2(0.0, 1.0);
                snap(g, s, c);
            }
        }
        "climb" => {
            for ty in y - 10..=y {
                g.world.set(x + 1, ty, tile::ROPE);
            }
            g.player.teleport(vec2(x as f32 + 1.5, y as f32 + 1.0));
            for _ in 0..10 {
                let i = Input { up: true, ..still(g, vec2(3.0, 0.0)) };
                ticks(g, s, 5, &i);
                let c = g.player.body.pos - vec2(0.0, 1.0);
                snap(g, s, c);
            }
        }
        "idle" => {
            let i = still(g, vec2(3.0, 0.0));
            for f in
                [Fidget::Look, Fidget::Stretch, Fidget::Scratch, Fidget::Yawn, Fidget::Shiver, Fidget::Wipe]
            {
                if let Some(fg) = s.fx.figs.iter_mut().find(|fg| fg.id == me) {
                    fg.fidget = f;
                    fg.fidget_t = 0.0;
                    fg.still = 5.0;
                }
                ticks(g, s, 33, &i);
                snap(g, s, focus);
                if f == Fidget::Wipe {
                    ticks(g, s, 12, &i);
                    snap(g, s, focus);
                }
            }
        }
        "haul" | "work" | "react" => kin_line(what, g, s, &mut snap, x, y),
        "mob" => {
            g.player.bag.0[0] = Some(Stack { id: item::BLADE_SILVER, n: 1 });
            g.player.sel = 0;
            let m = g.spawn_mob(creature("grubbin"), feet + vec2(1.6, 0.0), false);
            let hit = Input { main: true, aim: g.player.body.center() + vec2(1.6, 0.0), ..Input::default() };
            let i = still(g, vec2(3.0, 0.0));
            // Tough for the one blow, so it is still there to flinch.
            g.mobs[m].hp = 999.0;
            ticks(g, s, 1, &hit);
            for t in [0, 2, 4, 7, 10, 14] {
                if t > 0 {
                    ticks(g, s, if t <= 2 { t } else { 3 }, &i);
                }
                if let Some(m) = g.mobs.get_mut(m) {
                    m.hp = m.def().hp;
                }
                snap(g, s, focus);
            }
        }
        _ => snap(g, s, focus),
    }
}

/// Kin in a row beside the player, each pinned to one doing.
fn kin_line(
    what: &str,
    g: &mut Game,
    s: &mut Studio,
    snap: &mut dyn FnMut(&mut Game, &mut Studio, Vec2),
    x: i32,
    y: i32,
) {
    let recipe = |at: Station| db().recipes.iter().position(|r| r.at == at).unwrap_or(0) as u16;
    let tasks: Vec<Task> = match what {
        "haul" => vec![Task::Deposit, Task::Deposit, Task::Walk, Task::Walk],
        "work" => vec![
            Task::Cook(recipe(Station::Kitchen)),
            Task::Cook(recipe(Station::Workbench)),
            Task::Plant((x, y + 1)),
            Task::Eat,
            Task::Rest,
            Task::Chat(0),
        ],
        _ => vec![Task::Idle; 4],
    };
    while g.kin.len() < tasks.len() {
        g.spawn_kin(vec2(x as f32, y as f32));
    }
    if what == "work" {
        g.world.set(x - 5, y, tile::KITCHEN);
        g.world.set(x - 2, y, tile::WORKBENCH);
        g.world.set(x + 7, y, tile::CAMPFIRE);
    }
    let place = |g: &mut Game, k: usize| {
        let kx = (x - 6 + k as i32 * 3) as f32 + 0.5;
        let kk = &mut g.kin[k];
        kk.body.pos = vec2(kx, (y + 1) as f32);
        kk.body.was = kk.body.pos;
        kk.body.vel = Vec2::ZERO;
        kk.task = tasks[k];
        kk.route.clear();
        kk.step = 0;
        kk.facing = 1;
        kk.swing = 0.0;
        kk.carry.clear();
        if what == "haul" {
            let id = if k.is_multiple_of(2) { item::STONE } else { item::WOOD };
            kk.carry.push(Stack { id, n: 3 });
            if tasks[k] == Task::Walk {
                kk.route = vec![(0, 0); 2];
            }
        }
    };
    g.player.teleport(vec2((x + 11) as f32 + 0.5, (y + 1) as f32));
    for k in 0..tasks.len() {
        place(g, k);
    }
    let i = Input { aim: g.player.body.center() + vec2(-3.0, 0.0), ..Input::default() };
    s.run(g, 0.5, &i);
    // Newcomers' arrival poses would cover what is shown here.
    s.fx.arrivals.clear();
    for f in 0..8 {
        for k in 0..tasks.len() {
            place(g, k);
        }
        if what == "react" && f == 0 {
            // Waving, flinching, cheering and getting up after a rescue.
            let ids: Vec<u32> = g.kin.iter().take(4).map(|k| k.id).collect();
            for (j, id) in ids.iter().enumerate() {
                if let Some(fg) = s.fx.figs.iter_mut().find(|fg| fg.id == *id) {
                    match j {
                        0 => (fg.wave, fg.wave_dir) = (0.0, 1),
                        1 => fg.flinch = 0.0,
                        2 => fg.cheer = 0.0,
                        _ => fg.rescued = 0.0,
                    }
                }
            }
        }
        ticks(g, s, 1, &i);
        for k in 0..tasks.len() {
            place(g, k);
        }
        let c = vec2(x as f32 + 2.5, y as f32 - 1.0);
        snap(g, s, c);
        ticks(g, s, 6, &i);
    }
}
