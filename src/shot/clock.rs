//! Tick and frame times, one scene a run: `cavaria shot perf clock <scene>` prints one line of a table, so two versions of
//! the game can be laid side by side. `list` names the scenes, `road` walks far and watches the memory.
use crate::audio::Audio;
use crate::client::{Client, Keys};
use crate::shot::Studio;
use crate::sim::body::DT;
use crate::sim::db::{item, tile};
use crate::sim::game::{DAY_SECS, Game, MarkKind};
use crate::sim::player::Input;
use crate::sim::save;
use crate::sim::world::R;
use crate::ui::menu::Settings;
use glam::{Vec2, vec2};
use std::time::Instant;

const SCENES: [&str; 11] =
    ["summer", "winter", "storm", "blizzard", "forest", "lake", "ice", "village", "ten", "forty", "run"];
/// Seconds of ticks and of frames that are timed.
const SECS: usize = 60;
const SHOWN: usize = 15;

/// What only this version knows: the days of the year and the lakes.
mod year {
    use super::{Game, vec2};
    use crate::sim::waters::Kind;
    pub(super) fn date(g: &mut Game, day: f32) -> bool {
        g.set_date(day);
        true
    }
    /// Stands the player on the bank of the first lake there is a winter at.
    pub(super) fn lake(g: &mut Game) -> bool {
        let h = g.world.hearth.0;
        let mut all = g.world.waters_near(h - 6000, h + 6000);
        all.retain(|k| k.kind == Kind::Lake && matches!(g.world.climate_at(k.x), 0 | 2 | 4 | 5));
        let Some(k) = all.into_iter().min_by_key(|k| (k.x - h).abs()) else { return false };
        g.player.teleport(vec2((k.x - k.half - 2) as f32 + 0.5, (k.level - 1) as f32));
        g.keep_world();
        true
    }
}
/// Where the time of a tick went, for a build that notes it.
fn laps() -> Vec<(&'static str, f32)> {
    vec![]
}

/// So many Kin a day into a colony with beds, stations, stores and work. Made once and kept.
fn colony(n: usize) -> Game {
    let path = save::dir().join(format!("clock-{n}.cav"));
    if let Ok(g) = save::load(&path) {
        return g;
    }
    let mut g = Game::new(7);
    let (hx, hy) = g.world.hearth;
    while g.kin.len() < n {
        let at = vec2((hx - 9 + g.kin.len() as i32 % 19) as f32 + 0.5, hy as f32);
        g.spawn_kin(at);
    }
    for (dx, t) in
        [(-9, tile::WORKBENCH), (-6, tile::FORGE), (6, tile::KITCHEN), (9, tile::BED), (11, tile::BED)]
    {
        g.world.set(hx + dx, hy, t);
    }
    for (i, k) in [(item::BREAD, 60), (item::WOOD, 40), (item::STONE, 40), (item::TORCH, 6)] {
        g.stores.add(i, k * n as u32);
    }
    g.mark(MarkKind::Dig, (hx + 14, hy + 2), (hx + 30, hy + 8));
    g.mark(MarkKind::Dig, (hx - 30, hy + 2), (hx - 16, hy + 6));
    for _ in 0..(DAY_SECS / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
    }
    let _ = std::fs::create_dir_all(save::dir());
    let _ = save::write_atomic(&path, &save::encode(&g));
    g
}
/// The spot with the most trees around it within a walk of home.
fn wood(g: &mut Game) {
    let h = g.world.hearth.0;
    let mut best = (0, h);
    for r in -12..12 {
        g.world.ensure((h.div_euclid(R) + r, 0));
        let feet: Vec<i32> = (0..R)
            .map(|x| (h.div_euclid(R) + r) * R + x)
            .filter(|x| g.world.get(*x, g.world.surface_at(*x) - 1) == tile::TRUNK)
            .collect();
        for x in &feet {
            best = best.max((feet.iter().filter(|o| (**o - x).abs() < 45).count(), *x + 1));
        }
        if r.abs() > 2 {
            g.world.take_region((h.div_euclid(R) + r, 0));
        }
    }
    stand(g, best.1);
}
fn stand(g: &mut Game, x: i32) {
    g.world.ensure((x.div_euclid(R), 0));
    g.player.teleport(vec2(x as f32 + 0.5, g.world.surface_at(x) as f32));
    g.keep_world();
}

/// The scene, or `None` where this version has no such thing.
fn place(name: &str) -> Option<Game> {
    let mut g = match name {
        "ten" | "village" => colony(10),
        "forty" => colony(40),
        _ => Game::new(7),
    };
    let there = match name {
        "winter" | "blizzard" => year::date(&mut g, 21.5),
        "lake" => year::date(&mut g, 9.5) && year::lake(&mut g),
        "ice" => year::date(&mut g, 21.5) && year::lake(&mut g),
        "village" => {
            year::date(&mut g, 9.93);
            true
        }
        _ => {
            year::date(&mut g, 9.5);
            true
        }
    };
    match name {
        "village" => g.time = 0.93,
        _ => g.time = 0.5,
    }
    if name == "forest" {
        wood(&mut g);
    }
    there.then_some(g)
}
/// What a scene is held at: its weather, the hour, and whoever runs.
fn hold(name: &str, g: &mut Game) {
    let w = &mut g.ext.nature.weather;
    (w.rain, w.wind, w.storm, w.fog) = match name {
        "storm" | "blizzard" => (1.0, -0.8, true, 0.0),
        "winter" => (0.6, 0.2, false, 0.0),
        _ => (0.0, 0.1, false, 0.0),
    };
    g.player.hp = 100.0;
    if name == "run" {
        // As fast as a rider, over the hills.
        let x = g.player.body.pos.x + 0.3;
        let y = g.world.surface_at(x as i32 + 1).min(g.world.surface_at(x as i32));
        g.player.teleport(vec2(x, y as f32));
    }
}

fn spread(v: &[f32]) -> String {
    let mut v = v.to_vec();
    v.sort_by(f32::total_cmp);
    let at = |k: usize| v[(v.len() * k / 1000).min(v.len() - 1)];
    format!("{:.3}\t{:.3}\t{:.3}", at(500), at(990), v[v.len() - 1])
}
fn ms(t: Instant) -> f32 {
    t.elapsed().as_secs_f32() * 1000.0
}

/// `how`: "quick" to see whether it runs at all, "ticks" for the simulation without a picture.
pub(super) fn main(name: &str, how: &str) {
    let quick = how == "quick";
    match name {
        "list" => return println!("{}", SCENES.join(" ")),
        // Without a clock in it, so it can be done before the machine is free.
        "ready" => return println!("{} and {} Kin", colony(10).kin.len(), colony(40).kin.len()),
        "road" => return road(if quick { 20 } else { 400 }),
        _ => {}
    }
    let Some(mut g) = place(name) else { return println!("{name}\t-") };
    let (secs, shown) = if quick { (2, 1) } else { (SECS, SHOWN) };
    // The simulation alone. The first seconds after a jump are no part of it.
    for _ in 0..240 {
        hold(name, &mut g);
        g.step(&Input::default());
        g.fx.clear();
    }
    let bytes = save::encode(&g);
    let mut ticks = vec![];
    let (mut worst, mut sums) = ((0.0f32, 0u64, vec![]), std::collections::BTreeMap::<&str, f32>::new());
    laps();
    for _ in 0..secs * 60 {
        hold(name, &mut g);
        let t = Instant::now();
        g.step(&Input::default());
        g.fx.clear();
        ticks.push(ms(t));
        let l = laps();
        for (n, t) in &l {
            *sums.entry(n).or_default() += t;
        }
        if ticks[ticks.len() - 1] > worst.0 {
            worst = (ticks[ticks.len() - 1], g.tick, l);
        }
    }
    let mark = save::encode(&g).iter().fold(0u64, |h, b| h.wrapping_mul(0x0100_0000_01b3) ^ u64::from(*b));
    let (kin, mobs, land) = (g.kin.len(), g.mobs.len(), g.world.hot_regions().len());
    drop(g);
    if how == "ticks" {
        println!("{name}\t{kin}\t{mobs}\t{land}\t{}\t{:016x}", spread(&ticks), mark);
        return;
    }

    // The same from the start as a player sees it.
    let mut s = Studio::new((1280, 720));
    let mut c = Client::new(Audio::recorder(), Settings::default());
    c.save_enabled = false;
    c.atlas.release_pixels();
    c.enter(save::decode(&bytes).expect("it was just saved"), None);
    let win = Vec2::new(1280.0, 720.0);
    let keys = Keys { mouse: win * 0.6, ..Default::default() };
    let t = s.gpu.offscreen(1280, 720);
    let v = t.create_view(&wgpu::TextureViewDescriptor::default());
    let (mut up, mut build, mut all, mut gpu) = (vec![], vec![], vec![], vec![]);
    for i in 0..120 + shown * 60 {
        c.panels.open = None;
        hold(name, &mut c.game);
        let a = Instant::now();
        c.update(DT, &keys, win);
        let u = ms(a);
        let b = Instant::now();
        c.render(&mut s.gpu, &v, win, keys.mouse, DT);
        let d = ms(b);
        let e = Instant::now();
        s.gpu.finish();
        if i >= 120 {
            up.push(u);
            build.push(d);
            all.push(u + d);
            gpu.push(ms(e));
        }
    }
    println!(
        "{name}\t{kin}\t{mobs}\t{land}\t{}\t{}\t{}\t{}\t{}",
        spread(&ticks),
        spread(&up),
        spread(&build),
        spread(&all),
        spread(&gpu)
    );
    if !sums.is_empty() {
        let list = |mut l: Vec<(&str, f32)>, by: f32| {
            l.sort_by(|a, b| b.1.total_cmp(&a.1));
            l.iter().take(7).map(|(n, t)| format!("{n} {:.3}", t / by)).collect::<Vec<_>>().join(", ")
        };
        println!("# {name}, a tick on average: {}", list(sums.into_iter().collect(), ticks.len() as f32));
        println!(
            "# {name}, the worst ({:.2} ms, tick {}, {} in twenty): {}",
            worst.0,
            worst.1,
            worst.1 % 20,
            list(worst.2, 1.0)
        );
    }
}

/// Memory of the whole game along a way of a good 60,000 tiles: every stop is new land.
fn road(stops: i32) {
    let rss = || {
        let s = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let kb = s
            .lines()
            .find(|l| l.starts_with("VmRSS"))
            .and_then(|l| l.split_whitespace().nth(1)?.parse::<f32>().ok());
        kb.unwrap_or(0.0) / 1024.0
    };
    let mut s = Studio::new((1280, 720));
    let mut c = Client::new(Audio::recorder(), Settings::default());
    c.save_enabled = false;
    c.atlas.release_pixels();
    let mut g = Game::new(7);
    let h = g.world.hearth.0;
    year::date(&mut g, 21.5);
    c.enter(g, None);
    let win = Vec2::new(1280.0, 720.0);
    let keys = Keys { mouse: win * 0.6, ..Default::default() };
    let t = s.gpu.offscreen(1280, 720);
    let v = t.create_view(&wgpu::TextureViewDescriptor::default());
    for i in 0..=stops {
        stand(&mut c.game, h + i * 160);
        c.game.player.hp = 100.0;
        for _ in 0..8 {
            c.panels.open = None;
            c.update(DT, &keys, win);
            c.render(&mut s.gpu, &v, win, keys.mouse, DT);
            s.gpu.finish();
        }
        if i % (stops / 10) == 0 {
            let size = save::encode(&c.game).len() / 1024;
            println!(
                "road\t{}\t{:.0} MB\t{} whole\t{size} KB saved",
                i * 160,
                rss(),
                c.game.world.folded_count()
            );
        }
    }
}
