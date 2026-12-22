//! Kin life caught frame by frame: `cavaria shot life:<what> out.png 7 480x300` writes
//! `out-0.png`, `out-1.png`... What: `scene:<name>` for any row of scenes.ron, `ill:<name>` for
//! any of ails.ron, `tired`, `builds`, `ask`, `flee`, `beast:<name>`, `death:<where>` (surface, ember, glow, bed,
//! friend, snow) and `fish:<n>`, a big fish played by someone who reads it. Set `LIFE_ZOOM` for
//! another zoom and `LIFE_FRAMES` for the number of frames.
use super::{Studio, go_climate, series_path, teleport};
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::sim::asks::Want;
use crate::sim::body::DT;
use crate::sim::db::{creature, item, tile};
use crate::sim::fishing::{Fight, Mood, data};
use crate::sim::game::Game;
use crate::sim::inv::Stack;
use crate::sim::kin::{Role, Trait};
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
    for w in &s.fx.words {
        let at = s.cam.to_screen(w.at, win) / p.s;
        let lines = if w.big { p.wrap(&w.text, 260.0, 20.0) } else { vec![w.text.clone()] };
        for (i, l) in lines.iter().enumerate() {
            let y = at.y - (lines.len() - i) as f32 * 20.0;
            p.centered(at.x, y, 20.0, l, [w.color[0], w.color[1], w.color[2], 255]);
        }
    }
    crate::ui::life::overlay(&mut p, g, &s.cam, win, s.fx.life.catch.as_ref());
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

/// Room for a scene somewhere: open ground, or a hollow deep down.
fn set(g: &mut Game, s: &mut Studio, place: &str) -> (i32, i32) {
    g.time = 0.3;
    g.next_tide = 99;
    g.day = g.day.max(4);
    g.ext.nature.weather.rain = 0.0;
    g.ext.life.stage.next = u64::MAX;
    g.ext.life.next_ask = u64::MAX;
    let (hx, _) = g.world.hearth;
    let (mut x, mut y) = (hx + 34, 0);
    let mut deep = false;
    match place {
        "snow" => {
            go_climate(g, s, 1);
            x = g.player.body.tile().0;
        }
        "ember" | "glow" => {
            let want = if place == "ember" {
                crate::sim::db::BiomeId::Ember
            } else {
                crate::sim::db::BiomeId::Glowmoss
            };
            let found = (0..240)
                .flat_map(|d| [hx + d * 4, hx - d * 4])
                .flat_map(|x| (40..760).step_by(6).map(move |y| (x, y)))
                .find(|(x, y)| {
                    [(-12, 0), (12, 0), (0, -8), (0, 6)]
                        .iter()
                        .all(|d| g.world.biome_at(x + d.0, y + d.1) == want)
                });
            if let Some(p) = found {
                (x, y) = p;
                deep = true;
                g.player.teleport(vec2(x as f32 + 0.5, y as f32));
                g.keep_world();
            }
        }
        _ => {}
    }
    if !deep {
        y = g.world.surface_at(x) - 1;
    }
    let ground = if place == "ember" { tile::STONE } else { tile::GRASS };
    floor(g, x, y, if deep { 8 } else { 14 }, ground, 14);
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

/// One more step with everyone kept where they are, unless `free`.
fn step(g: &mut Game, s: &mut Studio, i: &Input, n: usize) {
    for _ in 0..n {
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
            let fish = if name.starts_with("shore") { item::TROUT } else { 0 };
            if fish > 0 {
                for dx in 2..9 {
                    for dy in 1..4 {
                        g.world.set(x + dx, y + dy, tile::AIR);
                        g.world.set_liquid(x + dx, y + dy, 255, false);
                    }
                }
            }
            assert!(g.stage_now(name, at, 1, fish), "no scene called {name}");
            let len = scene_named(name).map_or(6.0, |n| scenes()[n].len);
            let each = (len * 60.0 / frames as f32) as usize;
            step(g, s, &i, each / 2);
            for _ in 0..frames {
                let run = (g.kin[0].body.pos.x - at.x)
                    * if scenes()[scene_named(name).unwrap_or(0)].cast > 1 { 0.3 } else { 0.8 };
                shot(g, s, at + vec2(0.7 + run, -1.6));
                step(g, s, &i, each);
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
                        crate::sim::kin::Task::Walk,
                    );
                }
                step(g, s, &i, 41);
                shot(g, s, at + vec2(0.8, -1.4));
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
            let place = if matches!(rest, "ember" | "glow" | "snow") { rest } else { "surface" };
            let (x, y) = set(g, s, place);
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let i = Input { aim: g.player.body.center(), ..Input::default() };
            g.kin[0].body.pos = at;
            let id = g.kin[0].id;
            if rest == "friend" || rest == "bed" {
                g.kin[1].body.pos = at + vec2(4.0, 0.0);
                g.kin[1].bonds = vec![(id, 60)];
                g.kin[1].wait = 0.0;
                g.time = if rest == "bed" { 0.62 } else { 0.3 };
            }
            if rest == "bed" {
                g.world.set(x, y, tile::BED);
                g.kin[0].asleep = true;
                g.ext.life.own_mut(id).dying = true;
            }
            step(g, s, &i, 8);
            g.lay_to_rest(0);
            for _ in 0..frames {
                step(g, s, &i, (8.8 * 60.0 / frames as f32) as usize);
                shot(g, s, at + vec2(0.8, -2.2));
            }
        }
        "fish" => {
            let seed: u32 = rest.parse().unwrap_or(1);
            let (x, y) = set(g, s, "surface");
            for dx in 2..=13 {
                for dy in 1..6 {
                    g.world.set(x + dx, y + dy, tile::AIR);
                    g.world.set_liquid(x + dx, y + dy, 255, false);
                }
                g.world.set(x + dx, y + 6, tile::STONE);
            }
            let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
            g.player.teleport(at);
            g.player.bag.0[0] = Some(Stack { id: item::ROD_SILVER, n: 1 });
            g.player.sel = 0;
            g.kin[0].body.pos = at - vec2(1.6, 0.0);
            let aim = at + vec2(7.0, 0.0);
            let cast = Input { aim, main: true, main_hit: true, ..Input::default() };
            let still = Input { aim, ..Input::default() };
            step(g, s, &still, 5);
            step(g, s, &cast, 1);
            step(g, s, &still, 90);
            let row = seed as usize % data().fish.len().min(4);
            let d = &data().fish[row];
            let Some(line) = &mut g.ext.nature.line else { return shot(g, s, at) };
            let kg = if seed.is_multiple_of(3) { d.giant * 1.2 } else { d.big * 1.3 };
            line.wait = 0.0;
            line.fight = Some(Fight::new(row, kg, 7.0, line.bobber, seed));
            // Played by someone who reads the fish.
            let mut k = 0;
            while let Some(f) = g.ext.nature.line.and_then(|l| l.fight) {
                let mut i = Input { aim, main: f.ten < 0.8, ..Input::default() };
                match f.mood {
                    Mood::Run => i.x = -f32::from(f.side),
                    Mood::Jump => i.main = false,
                    Mood::Sulk => i.x = if (k / 12) % 2 == 0 { 1.0 } else { -1.0 },
                    _ => {}
                }
                step(g, s, &i, 1);
                if k % 55 == 20 {
                    shot(g, s, at + vec2(3.2, -1.3));
                }
                k += 1;
                if k > 60 * 40 {
                    break;
                }
            }
            for t in [6, 30, 60] {
                step(g, s, &still, t);
                shot(g, s, at + vec2(3.2, -1.3));
            }
        }
        _ => {}
    }
}
