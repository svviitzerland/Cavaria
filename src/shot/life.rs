//! Kin life caught frame by frame: `cavaria shot life:<what> out.png 7 480x300` writes
//! `out-0.png`, `out-1.png`... What: `scene:<name>,<name>` for any rows of scenes.ron, `ill:<name>` for
//! any of ails.ron, `ill:all` and `ill:bed` for the six beside each other, `tired`, `builds`,
//! `sleep`, `down`, `me`, `ask`, `flee`, `beast:<name>`, `death:<where>`,
//! `weather:<cold|coat|heat|straw|dress|walk|fire>` (with `@0.62` for another hour),
//! `ready:<home|field|roof|coat|wood>` for the last days of autumn (life/ready.rs) and `rod`,
//! `mood`, `fish` and `told` (life/angle.rs). Set `LIFE_ZOOM` for another zoom, `LIFE_FRAMES` for
//! the number of frames and `LIFE_WORN` for clothes on everybody in any of these: 3 is a coat and a
//! warm hat, 4 a straw hat.
//!
//! Where: `surface` (home), a country (woods, snow, red, dunes, heath, fens, peaks, ash) or a layer
//! (rootways, chime, glow, drowned, frost, ember, ossuary, hush, weft, salt, stonewood, rust).
//! A death takes more after a plus: night, dusk, rain, tunnel, water, slope, bed, friend, crowd,
//! two, own (this screen's own person). `death:snow+night+friend`, say.
mod angle;
mod ready;

use super::{Studio, go_climate, series_path, teleport};
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::sim::asks::Want;
use crate::sim::body::DT;
use crate::sim::clime::STRETCH;
use crate::sim::db::{BiomeId, creature, item, tile};
use crate::sim::game::Game;
use crate::sim::kin::{Role, Task, Trait};
use crate::sim::player::Input;
use crate::sim::stage::{scene_named, scenes};
use crate::ui::pen::{Pen, Pointer};
use glam::{Vec2, vec2};

fn envf(name: &str, or: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

/// A frame with the words and prompts of life laid over it.
fn snap(g: &mut Game, s: &mut Studio, focus: Vec2, path: &str) {
    s.cam.pos = focus;
    let win = vec2(s.size.0 as f32, s.size.1 as f32);
    let mut ui = Batch::default();
    let mut p = Pen::new(&s.atlas, &mut ui, win, 1.0, Pointer::default(), s.fx.time);
    let mut taken = vec![];
    crate::ui::life::overlay(&mut p, g, &s.cam, win, &s.fx.life, &mut taken);
    crate::ui::say::words(&mut p, &s.cam, win, &s.fx.words, &s.fx.life.said, &taken);
    p.finish();
    s.snap(g, &Overlay::default(), &ui, path);
}

/// A flat stretch of ground, `up` tiles of air above it.
fn floor(g: &mut Game, x: i32, y: i32, up: i32, ground: crate::sim::db::TileId, wide: i32) {
    for dx in -wide..=wide {
        for ty in y - up..=y {
            g.world.set(x + dx, ty, tile::AIR);
            g.world.set_liquid(x + dx, ty, 0, false);
        }
        g.world.set(x + dx, y + 1, ground);
        for ty in y + 2..y + 6 {
            g.world.set(x + dx, ty, tile::DIRT);
        }
    }
}

/// Puts down what a scene is about near `at`, and says where its first person stands then.
fn beside(g: &mut Game, s: &mut Studio, at: Vec2, (thing, by): (&str, f32)) -> Vec2 {
    let (x, y) = (at.x.floor() as i32, at.y as i32 - 1);
    let mut put = |t| {
        g.world.set(x + 1, y, t);
        vec2(x as f32 + 1.5 - by, at.y)
    };
    match thing {
        "campfire" => put(tile::CAMPFIRE),
        "flower" => put(tile::FLOWER),
        "stump" => put(tile::STUMP),
        "mushroom" => put(tile::MUSHROOM),
        "puddle" => {
            s.fx.wet = 1.0;
            let mut all = (1..=9).chain(-1..=0).filter_map(|n| g.world.puddle(x + n * STRETCH));
            all.next().map_or(at, |p| vec2(p.x - by, p.y as f32))
        }
        _ => {
            let i = g.spawn_mob(creature("woolback"), at + vec2(by, 0.0), false);
            g.mobs[i].body.pos = at + vec2(by, 0.0);
            g.mobs[i].body.ground = true;
            at
        }
    }
}

/// The countries of the surface by number, and the layers.
const LANDS: [&str; 8] = ["woods", "snow", "red", "dunes", "heath", "fens", "peaks", "ash"];
const LAYERS: [(&str, BiomeId); 12] = [
    ("rootways", BiomeId::Rootways),
    ("chime", BiomeId::Chime),
    ("glow", BiomeId::Glowmoss),
    ("drowned", BiomeId::Drowned),
    ("frost", BiomeId::Frost),
    ("ember", BiomeId::Ember),
    ("ossuary", BiomeId::Ossuary),
    ("hush", BiomeId::Hush),
    ("weft", BiomeId::Weft),
    ("salt", BiomeId::Salt),
    ("stonewood", BiomeId::Stonewood),
    ("rust", BiomeId::Rust),
];

/// Room for a scene somewhere: open ground, or a hollow deep down.
fn set(g: &mut Game, s: &mut Studio, place: &str) -> (i32, i32) {
    g.next_tide = 99;
    g.day = g.day.max(4);
    // Summer, unless a day of the year was asked for: with no time gone by, the snow of last winter would lie yet.
    let day = g.world.now.t as f32;
    g.set_date(if day < 1.0 { 8.3 } else { day.floor() + 0.3 });
    g.ext.nature.weather.rain = 0.0;
    g.ext.life.stage.next = u64::MAX;
    g.ext.life.next_ask = u64::MAX;
    let (hx, _) = g.world.hearth;
    let (mut x, mut y) = (hx + 34, 0);
    let mut deep = false;
    if let Some(c) = LANDS.iter().position(|l| *l == place) {
        assert!(go_climate(g, s, c as u8), "no {place} in this world");
        x = g.player.body.tile().0;
    } else if let Some((_, want)) = LAYERS.iter().find(|l| l.0 == place) {
        let inside = |(x, y): &(i32, i32)| {
            let round = [(-24, 0), (24, 0), (0, -12), (0, 10)];
            round.iter().all(|d| g.world.biome_at(x + d.0, y + d.1) == *want)
        };
        let ways = (0..400).flat_map(|d| [hx + d * 60, hx - d * 60]);
        let spots = ways.flat_map(|x| (100..4000).step_by(20).map(move |y| (x, y)));
        let found = spots.into_iter().find(inside);
        (x, y) = found.unwrap_or_else(|| panic!("no {place} in this world"));
        deep = true;
        g.player.teleport(vec2(x as f32 + 0.5, y as f32));
        g.keep_world();
    }
    if !deep {
        y = g.world.surface_at(x) - 1;
    }
    let ground = if deep { g.world.biome_def_at(x, y).stone_id } else { g.world.get(x, y + 1) };
    floor(g, x, y, if deep { 8 } else { 14 }, ground, 14);
    if deep {
        // Shut on all sides, or whatever is behind the wall runs in.
        for d in -15..=15 {
            g.world.set(x + d, y - 9, ground);
        }
        for up in 0..9 {
            g.world.set(x - 15, y - up, ground);
            g.world.set(x + 15, y - up, ground);
        }
    }
    teleport(g, s, x - 6, y);
    g.player.teleport(vec2(x as f32 - 5.5, y as f32 + 1.0));
    for (n, k) in g.kin.iter_mut().enumerate() {
        k.reset_task();
        k.asleep = false;
        k.body.pos = vec2(x as f32 - 40.0 - n as f32, y as f32 + 1.0);
        k.body.was = k.body.pos;
        k.wait = 99.0;
    }
    (x, y)
}

/// The clothes asked for with `LIFE_WORN`, on everybody. They stay on for this step.
fn clothe(g: &mut Game) {
    let bits = envf("LIFE_WORN", 0.0) as u8;
    if bits > 0 {
        let me = g.ext.me.as_ref().map(|m| m.id);
        for id in g.kin.iter().map(|k| k.id).chain(me).collect::<Vec<_>>() {
            let tick = g.tick;
            let o = g.ext.life.own_mut(id);
            (o.worn, o.dressed) = (bits, tick);
        }
    }
}

/// One more step with everyone kept where they are, unless `free`.
fn step(g: &mut Game, s: &mut Studio, i: &Input, n: usize) {
    for _ in 0..n {
        clothe(g);
        // The weather asked for stays.
        let w = &mut g.ext.nature.weather;
        w.rain = if w.rain > 0.7 { 0.8 } else { 0.0 };
        s.run(g, DT * 1.01, i);
    }
}

fn crowd(g: &mut Game, n: usize) {
    while g.kin.len() < n {
        let at = g.player.body.pos;
        g.spawn_kin(at);
    }
}

pub fn series(what: &str, out: &str, g: &mut Game, s: &mut Studio) {
    let zoom = envf("LIFE_ZOOM", 5.0);
    let frames = envf("LIFE_FRAMES", 12.0) as usize;
    let (kind, rest) = what.split_once(':').unwrap_or((what, ""));
    let mut n = 0;
    let mut shot = |g: &mut Game, s: &mut Studio, f: Vec2| {
        s.cam.zoom = zoom;
        snap(g, s, f, &series_path(out, &n.to_string()));
        n += 1;
    };
    crowd(g, 4);
    match kind {
        "scene" => {
            let (name, place) = rest.split_once(':').unwrap_or((rest, "surface"));
            let (x, y) = set(g, s, place);
            if place == "rain" {
                g.ext.nature.weather.rain = 0.8;
            }
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            step(g, s, &i, 20);
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            // Several names with commas between them play one after the other.
            for name in name.split(',') {
                let fish = if name.starts_with("shore") { item::TROUT } else { 0 };
                if fish > 0 {
                    for dx in 2..9 {
                        for dy in 1..4 {
                            g.world.set(x + dx, y + dy, tile::AIR);
                            g.world.set_liquid(x + dx, y + dy, 255, false);
                        }
                    }
                }
                for (n, k) in g.kin.iter_mut().enumerate() {
                    k.reset_task();
                    k.carry.clear();
                    k.body.pos = vec2(x as f32 - 40.0 - n as f32, y as f32 + 1.0);
                }
                g.mobs.clear();
                g.world.set(at.x.floor() as i32 + 1, at.y as i32 - 1, tile::AIR);
                let at =
                    scene_named(name).and_then(|n| scenes()[n].about()).map_or(at, |a| beside(g, s, at, a));
                assert!(g.stage_now(name, at, 1, fish), "no scene called {name}");
                let len = scene_named(name).map_or(6.0, |n| scenes()[n].len);
                let each = (len * 60.0 / frames as f32) as usize;
                step(g, s, &i, each / 2);
                for _ in 0..frames {
                    let run = (g.kin[0].body.pos.x - at.x)
                        * if scenes()[scene_named(name).unwrap_or(0)].cast > 1 { 0.3 } else { 0.8 };
                    shot(g, s, at + vec2(0.7 + run, -1.2));
                    step(g, s, &i, each);
                }
                step(g, s, &i, 90);
            }
        }
        "ill" if rest == "all" || rest == "bed" => {
            // All six beside each other and somebody in good health at the end: on their feet and
            // then walking, or in bed. How bad it is: `LIFE_SEV`.
            let (x, y) = set(g, s, "surface");
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            crowd(g, 7);
            let (bed, apart) = (rest == "bed", if rest == "bed" { 3 } else { 2 });
            let sev = envf("LIFE_SEV", if bed { 60.0 } else { 40.0 }) as u8;
            g.time = 0.4;
            for f in 0..frames {
                for n in 0..7 {
                    let at = (x - 7 + n as i32 * apart, y);
                    let k = &mut g.kin[n];
                    if f == 0 {
                        k.reset_task();
                        k.body.pos = vec2(at.0 as f32 + 0.5, at.1 as f32 + 1.0);
                        (k.body.was, k.facing) = (k.body.pos, 1);
                    }
                    (k.wait, k.rest) = (99.0, 80.0);
                    if bed {
                        (k.task, k.asleep) = (Task::Sleep, n % 2 == 0);
                    } else if f == frames / 2 {
                        let t = k.tile();
                        k.go((1..=6).map(|d| (t.0 + d, t.1)).collect(), Task::Walk);
                    }
                    let id = k.id;
                    if bed {
                        g.world.set(at.0, at.1, tile::BED);
                    }
                    let life = g.ext.life.own_mut(id);
                    life.ill = (n < 6).then(|| crate::sim::ails::Ill {
                        ail: n as u8,
                        sev,
                        cared: n % 4 < 2,
                        ..Default::default()
                    });
                }
                step(g, s, &i, if f == 0 { 60 } else { 23 });
                let wide = if bed { 3.0 } else { 1.0 };
                shot(g, s, vec2(x as f32 + wide, y as f32 - 0.5));
            }
        }
        "ill" => {
            let (x, y) = set(g, s, "surface");
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            let a = crate::sim::ails::ails().iter().position(|a| a.name == rest).unwrap_or(0);
            g.kin[0].body.pos = at;
            g.kin[1].body.pos = at + vec2(1.6, 0.0);
            assert!(g.sicken(0, a), "{rest} did not take");
            let id = g.kin[0].id;
            for f in 0..frames {
                if let Some(q) = &mut g.ext.life.own_mut(id).ill {
                    q.sev = 40;
                }
                g.kin[0].wait = 99.0;
                if f % 4 == 3 {
                    // A few steps too: the gait tells as much as the pose.
                    let t = g.kin[0].tile();
                    g.kin[0].go(
                        (1..=3).map(|d| (t.0 + if f % 8 == 3 { d } else { -d }, t.1)).collect(),
                        Task::Walk,
                    );
                }
                step(g, s, &i, 41);
                shot(g, s, at + vec2(0.8, -1.4));
            }
        }
        "weather" => {
            // Four of the Kin and whoever carries the Lantern, on the right, in winter snow or in
            // summer dunes.
            let (rest, hour) = rest.split_once('@').unwrap_or((rest, "0.3"));
            let warm = matches!(rest, "heat" | "straw");
            g.set_date(if warm { 8.5 } else { 20.5 });
            let (x, y) = set(g, s, if warm { "dunes" } else { "snow" });
            for dx in -14..=14 {
                g.world.set(x + dx, y + 1, if warm { tile::SAND } else { tile::SNOW });
            }
            g.time = hour.parse().unwrap_or(0.3);
            let at = vec2(x as f32 - 1.5, y as f32 + 1.0);
            let bits = match rest {
                "coat" | "dress" | "walk" => 3,
                "straw" => 4,
                _ => 0,
            };
            let roles = [Role::Helper, Role::Digger, Role::Guard, Role::Builder];
            for (n, it) in crate::sim::feel::CLOTHES.into_iter().enumerate() {
                g.player.bag.add(it, u32::from(bits >> n & 1 == 1));
            }
            g.player.teleport(at + vec2(6.6, 0.0));
            let me = g.ext.me.as_ref().map_or(0, |m| m.id);
            let mut ids: Vec<u32> = g.kin.iter().take(4).map(|k| k.id).collect();
            ids.push(me);
            for k in 0..4 {
                g.kin[k].body.pos = at + vec2(k as f32 * 1.6, 0.0);
                g.kin[k].facing = 1;
                g.kin[k].role = roles[k];
                g.kin[k].rest = 90.0;
            }
            if rest == "fire" {
                // Come in from the cold, on both sides of it.
                g.world.set(x + 1, y, tile::CAMPFIRE);
                for k in 0..4 {
                    g.kin[k].body.pos = at + vec2([0.2, 1.7, 4.3, 5.6][k], 0.0);
                    g.kin[k].facing = if k < 2 { 1 } else { -1 };
                    g.kin[k].go(vec![], Task::Rest);
                }
            }
            let feel = |g: &mut Game, worn: u8| {
                for id in &ids {
                    let o = g.ext.life.own_mut(*id);
                    (o.chill, o.heat) = match (warm, bits) {
                        (true, 0) => (0, 66),
                        (true, _) => (0, 24),
                        (_, 0) => (52, 0),
                        _ => (20, 0),
                    };
                    (o.worn, o.closet, o.dressed) = (worn, if *id == me { 0 } else { bits }, g.tick);
                    o.airing = rest == "fire";
                }
            };
            let i = Input {
                aim: g.player.body.center() + vec2(3.0, 0.0),
                x: if rest == "walk" { 1.0 } else { 0.0 },
                ..Input::default()
            };
            let before = if rest == "dress" { 0 } else { bits };
            feel(g, before);
            step(g, s, &i, if rest == "walk" { 40 } else { 400 });
            for f in 0..frames {
                feel(g, if rest == "dress" && f > 0 { bits } else { before });
                for k in 0..4 {
                    g.kin[k].wait = 99.0;
                    if rest == "walk" && g.kin[k].arrived() {
                        let t = g.kin[k].tile();
                        g.kin[k].go((1..=8).map(|d| (t.0 + d, t.1)).collect(), Task::Walk);
                    }
                }
                step(g, s, &i, if rest == "dress" { 9 } else { 31 });
                let mid =
                    if rest == "walk" { g.kin[1].body.pos + vec2(1.5, 0.0) } else { at + vec2(3.2, 0.0) };
                shot(g, s, mid + vec2(0.0, -1.4));
            }
        }
        "sleep" => {
            // Three in beds and three on the bare floor, each of another trade.
            let (x, y) = set(g, s, if rest.is_empty() { "surface" } else { rest });
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            crowd(g, 6);
            g.time = 0.8;
            let roles = [Role::Digger, Role::Grower, Role::Guard, Role::Builder, Role::Helper, Role::Digger];
            for n in 0..6 {
                let at = (x - 4 + n as i32 * 3, y);
                if n % 2 == 0 {
                    g.world.set(at.0, at.1, tile::BED);
                }
                let k = &mut g.kin[n];
                k.reset_task();
                (k.role, k.task, k.asleep, k.rest) = (roles[n], Task::Sleep, true, 5.0);
                k.body.pos = vec2(at.0 as f32 + 0.5, at.1 as f32 + 1.0);
                (k.body.was, k.facing) = (k.body.pos, if n % 4 < 2 { 1 } else { -1 });
            }
            for _ in 0..frames {
                step(g, s, &i, 60);
                shot(g, s, vec2(x as f32 + 4.0, y as f32 - 0.5));
            }
        }
        "me" => {
            // The one steered here in what an illness puts on them: standing, running, in the air
            // and at work.
            let (x, y) = set(g, s, if rest.is_empty() { "surface" } else { rest });
            g.player.teleport(vec2(x as f32 - 3.0, y as f32 + 1.0));
            if let Some(id) = g.ext.me.as_ref().map(|m| m.id) {
                g.ext.life.own_mut(id).ill = Some(crate::sim::ails::Ill { sev: 40, ..Default::default() });
            }
            for f in 0..frames {
                let u = f * 4 / frames;
                let c = g.player.body.center();
                let i = Input {
                    x: f32::from(u8::from(u == 1 || u == 2)),
                    jump: u == 2,
                    jump_hit: u == 2 && f * 4 % frames < 4,
                    main: u == 3,
                    aim: c + if u == 3 { vec2(1.2, 1.4) } else { vec2(4.0, -0.4) },
                    ..Input::default()
                };
                step(g, s, &i, if f == 0 { 60 } else { 9 });
                shot(g, s, g.player.body.center() - vec2(0.0, 0.4));
            }
        }
        "down" => {
            // Two who cannot get up, one either way, and somebody on their way to help.
            let (x, y) = set(g, s, if rest.is_empty() { "surface" } else { rest });
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            for f in 0..frames {
                for n in 0..3 {
                    let k = &mut g.kin[n];
                    if f == 0 {
                        k.reset_task();
                        k.body.pos = vec2(x as f32 - 2.5 + n as f32 * 3.0, y as f32 + 1.0);
                        k.body.was = k.body.pos;
                        k.facing = if n == 0 { 1 } else { -1 };
                    }
                    (k.wait, k.rest) = (99.0, 80.0);
                    k.downed = if n < 2 { 20.0 } else { 0.0 };
                }
                step(g, s, &i, if f == 0 { 60 } else { 18 });
                shot(g, s, vec2(x as f32 + 1.0, y as f32 - 0.5));
            }
        }
        "tired" | "builds" => {
            let (x, y) = set(g, s, "surface");
            let at = vec2(x as f32 - 1.5, y as f32 + 1.0);
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            for k in 0..4 {
                g.kin[k].body.pos = at + vec2(k as f32 * 1.5, 0.0);
                g.kin[k].rest = [80.0, 34.0, 20.0, 5.0][k];
                g.kin[k].facing = 1;
                if kind == "builds" {
                    g.kin[k].rest = 90.0;
                    g.kin[k].traits = if k % 2 == 0 {
                        [Trait::Strong, Trait::Stubborn]
                    } else {
                        [Trait::Timid, Trait::Gloomy]
                    };
                    let id = g.kin[k].id;
                    g.ext.life.own_mut(id).trained = if k % 2 == 0 { [200; 3] } else { [0; 3] };
                }
            }
            for _ in 0..frames {
                step(g, s, &i, 37);
                for k in 0..4 {
                    g.kin[k].wait = 99.0;
                    g.kin[k].asleep = false;
                }
                shot(g, s, at + vec2(2.4, -1.4));
            }
        }
        "ask" => {
            let (x, y) = set(g, s, "surface");
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            g.player.teleport(at);
            g.kin[0].body.pos = at + vec2(7.0, 0.0);
            g.kin[0].wait = 0.0;
            let i = Input { aim: g.player.body.center() + vec2(2.0, 0.0), ..Input::default() };
            g.kin[0].reset_task();
            g.ask_now(0, Want::Food);
            for f in 0..frames {
                step(g, s, &i, 34);
                if f == frames * 2 / 3 {
                    if let Some(a) = g.ext.life.ask.clone() {
                        g.player.bag.add(a.it, a.n);
                    }
                    step(g, s, &Input { use_hit: true, ..i.clone() }, 1);
                }
                shot(g, s, at + vec2(1.6, -2.0));
            }
        }
        "flee" => {
            let (x, y) = set(g, s, "surface");
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            for (k, dx) in [(0usize, 0.0), (1, -4.5)] {
                g.kin[k].body.pos = at + vec2(dx, 0.0);
                g.kin[k].wait = 0.0;
            }
            g.kin[0].hp = 14.0;
            g.kin[1].wait = 2.5;
            g.kin[0].traits = [Trait::Timid, Trait::Gloomy];
            g.kin[1].role = Role::Guard;
            g.kin[1].traits[0] = Trait::Brave;
            step(g, s, &i, 10);
            g.spawn_mob(creature("shardback"), at + vec2(5.0, 0.0), false);
            for f in 0..frames {
                step(g, s, &i, 22);
                if f == frames * 5 / 8 {
                    // Gone: what is left is the shaking.
                    g.mobs.clear();
                }
                let c = g.kin[0].body.pos;
                shot(g, s, c + vec2(0.5, -1.6));
            }
        }
        "beast" => {
            let (x, y) = set(g, s, "surface");
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let i = Input { aim: at, ..Input::default() };
            g.player.teleport(at - vec2(13.0, 0.0));
            g.mobs.clear();
            g.kin.clear();
            g.spawn_mob(creature(if rest.is_empty() { "woolback" } else { rest }), at, false);
            step(g, s, &i, 660);
            let to = g.mobs.first().map_or(at, |m| m.body.pos);
            g.player.teleport(to - vec2(4.5, 0.0));
            for _ in 0..frames {
                step(g, s, &i, 4);
                let c = g.mobs.first().map_or(at, |m| m.body.pos);
                shot(g, s, c + vec2(-1.0, -1.4));
            }
        }
        "death" => {
            let (place, more) = rest.split_once('+').unwrap_or((rest, ""));
            let has = |c: &str| more.split('+').any(|m| m == c);
            let (x, y) = set(g, s, place);
            let mut at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            if has("night") || has("dusk") {
                g.time = if has("night") { 0.8 } else { g.night_start() - 0.04 };
            }
            if has("rain") {
                g.ext.nature.weather.rain = 0.8;
            }
            for dx in -14i32..=14 {
                for dy in 1..=4 {
                    if has("tunnel") {
                        g.world.set(x + dx, y - 1 - dy, tile::STONE);
                    }
                    if has("water") && dx.abs() < 7 && dy < 4 {
                        g.world.set(x + dx, y + dy, tile::AIR);
                        g.world.set_liquid(x + dx, y + dy, 127, false);
                    }
                    if has("slope") && dx > 0 && dy <= dx / 2 {
                        let ground = g.world.get(x + dx, y + dy);
                        g.world.set(x + dx, y + dy, tile::AIR);
                        g.world.set(x + dx, y + dy + 1, ground);
                    }
                }
            }
            at.y += if has("water") { 3.0 } else { 0.0 };
            g.kin[0].body.pos = at;
            let id = g.kin[0].id;
            if has("friend") || has("bed") {
                g.kin[1].body.pos = at + vec2(4.5, 0.0);
                g.kin[1].bonds = vec![(id, 60)];
                g.kin[1].wait = 0.0;
            }
            if has("bed") {
                g.world.set(x, y, tile::BED);
                g.kin[0].task = Task::Sleep;
                g.kin[0].asleep = true;
                g.kin[0].rest = 10.0;
                g.ext.life.own_mut(id).dying = true;
            }
            if has("crowd") {
                crowd(g, 7);
                for (n, dx) in [-6.5, -3.6, 3.2, 5.0, 8.2].into_iter().enumerate() {
                    let k = &mut g.kin[n + 1];
                    k.reset_task();
                    k.body.pos = vec2(at.x + dx, y as f32 + 1.0);
                    k.body.was = k.body.pos;
                    k.bonds = if n == 2 { vec![(id, 60)] } else { vec![] };
                    k.facing = if n % 2 == 0 { 1 } else { -1 };
                    k.wait = 0.0;
                }
                // One of them only passes by.
                let from = g.kin[5].tile();
                g.kin[5].go((1..12).map(|d| (from.0 - d, from.1)).collect(), Task::Walk);
            }
            step(g, s, &i, 8);
            if has("own") {
                let c = g.player.body.center();
                g.player.invuln = 0.0;
                g.hurt_player(9999.0, c, "Argued with a boulder.");
                at = g.player.body.pos;
            } else {
                g.lay_to_rest(0);
            }
            if has("two") {
                g.kin[0].body.pos = at + vec2(4.0, 0.0);
                g.lay_to_rest(0);
            }
            let each = envf("LIFE_SECS", 9.6) * 60.0 / frames as f32;
            let look = if has("friend") { 2.4 } else { 0.4 };
            for _ in 0..frames {
                if !has("own") {
                    g.player.hp = 100.0;
                }
                step(g, s, &i, each as usize);
                shot(g, s, at + vec2(look, -1.5));
            }
        }
        "rod" | "mood" | "fish" | "told" | "both" | "land" | "lands" | "sign" => {
            angle::series(kind, rest, g, s, &mut shot);
        }
        "ready" => ready::series(rest, g, s, &mut shot),
        _ => {}
    }
}
