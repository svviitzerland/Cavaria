//! A repeatable performance check: `cavaria shot perf`. Times world making, saving, a busy
//! colony's ticks and the CPU side of drawing frames, and prints a checksum of the world after the
//! ticks so a faster build can be shown to play the same game.
use super::{Studio, quiet_client};
use crate::client::Keys;
use crate::gfx::flora::grove::Grove;
use crate::gfx::flora::turf::Turf;
use crate::sim::body::DT;
use crate::sim::db::{item, tile};
use crate::sim::game::{Game, MarkKind};
use crate::sim::player::Input;
use crate::sim::save;
use crate::ui::menu::Menu;
use glam::vec2;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// A colony some days in: many Kin, stations, marks to dig, stores. Made once and kept in the
/// data folder, so every build is measured on the same world.
fn colony() -> Game {
    let path = save::dir().join("perf_colony.cav");
    if let Ok(g) = save::load(&path) {
        return g;
    }
    let mut g = Game::new(7);
    let (hx, hy) = g.world.hearth;
    for i in 0..12 {
        g.spawn_kin(vec2((hx - 6 + i) as f32 + 0.5, hy as f32));
    }
    for (dx, t) in
        [(-9, tile::WORKBENCH), (-6, tile::FORGE), (6, tile::KITCHEN), (9, tile::BED), (11, tile::BED)]
    {
        g.world.set(hx + dx, hy, t);
    }
    for (i, n) in [(item::BREAD, 200), (item::WOOD, 300), (item::TORCH, 40)] {
        g.stores.add(i, n);
    }
    g.mark(MarkKind::Dig, (hx + 14, hy + 2), (hx + 30, hy + 8));
    g.mark(MarkKind::Dig, (hx - 30, hy + 2), (hx - 16, hy + 6));
    let idle = Input::default();
    for _ in 0..(2.0 * crate::sim::game::DAY_SECS / DT) as usize {
        g.step(&idle);
        g.fx.clear();
    }
    let _ = std::fs::create_dir_all(save::dir());
    let _ = save::write_atomic(&path, &save::encode(&g));
    g
}

/// Rain and a storm, a raid at the Hearth and a flooded pit: every system busy at once.
fn stir(g: &mut Game) {
    let w = &mut g.ext.nature.weather;
    (w.rain, w.wind, w.storm) = (1.0, -0.8, true);
    let (hx, hy) = g.world.hearth;
    let h = vec2(hx as f32, hy as f32);
    g.spawn_raid("hushling", 6, h, 14.0);
    g.spawn_raid("muffler", 2, h, 12.0);
    for x in hx + 20..hx + 32 {
        for y in hy - 6..hy {
            g.world.set(x, y, tile::AIR);
            g.world.set_liquid(x, y, 200, false);
            g.world.wake(x, y);
        }
    }
}

fn ms(d: Duration) -> f32 {
    d.as_secs_f32() * 1000.0
}
/// Median and 99th percentile of a list of times in milliseconds.
fn spread(mut v: Vec<f32>) -> (f32, f32) {
    v.sort_by(f32::total_cmp);
    (v[v.len() / 2], v[(v.len() * 99 / 100).min(v.len() - 1)])
}
/// FNV-1a, enough to tell two worlds apart.
fn checksum(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, &x| (h ^ u64::from(x)).wrapping_mul(0x0100_0000_01b3))
}

pub fn run() {
    if std::env::var_os("CAVARIA_DATA").is_none() {
        eprintln!("set CAVARIA_DATA to a scratch folder first: the bench keeps its colony there");
        return;
    }
    let mut made = vec![];
    for seed in 1..=5 {
        let t = Instant::now();
        let g = Game::new(seed);
        made.push(ms(t.elapsed()));
        drop(g);
    }
    let t = Instant::now();
    let base = colony();
    println!(
        "colony ready in {:.1?}: day {}, {} Kin, {} creatures",
        t.elapsed(),
        base.day,
        base.kin.len(),
        base.mobs.len()
    );
    let (mut enc, mut dec) = (vec![], vec![]);
    let mut bytes = vec![];
    for _ in 0..5 {
        let t = Instant::now();
        bytes = save::encode(&base);
        enc.push(ms(t.elapsed()));
        let t = Instant::now();
        let _ = save::decode(&bytes);
        dec.push(ms(t.elapsed()));
    }
    println!(
        "world gen {:.1} ms (median of 5 seeds), save {:.1} ms, load {:.1} ms, save size {} KB",
        spread(made).0,
        spread(enc).0,
        spread(dec).0,
        bytes.len() / 1024
    );

    // The simulation alone, as a server or a fast-forward would run it.
    let mut g = save::decode(&bytes).expect("colony");
    stir(&mut g);
    let idle = Input::default();
    let mut ticks = vec![];
    let t = Instant::now();
    for _ in 0..3600 {
        let a = Instant::now();
        g.step(&idle);
        g.fx.clear();
        ticks.push(ms(a.elapsed()));
    }
    let all = t.elapsed();
    let (m, p) = spread(ticks);
    println!(
        "sim: {:.0} ticks/s over 3600 ticks (tick median {m:.3} ms, p99 {p:.3} ms), {} Kin, {} creatures, {} active liquid cells",
        3600.0 / all.as_secs_f32(),
        g.kin.len(),
        g.mobs.len(),
        g.world.active_count()
    );
    println!("sim checksum {:016x}", checksum(&save::encode(&g)));

    let mut s = Studio::new((1280, 720));
    for size in [(1280u32, 720u32), (2560, 1440)] {
        frames(&mut s, &bytes, size, false);
    }
    frames(&mut s, &bytes, (1280, 720), true);
    parts(&mut s, &bytes);
    stroll();
    mixer(&bytes);
}

/// Only what the processor does for a picture, without drawing one: `cavaria shot perf parts`. Quick, and steady where
/// the GPU is a slow one.
pub fn quick() {
    let bytes = save::encode(&colony());
    parts(&mut Studio::new((1280, 720)), &bytes);
    stroll();
}

/// The same wood in a wet summer and in a snowstorm: what a frame takes to put together, and to draw.
pub fn year() {
    use crate::gfx::renderer::Batch;
    use crate::gfx::scene::Overlay;
    let mut s = Studio::new((1280, 720));
    let mut g = Game::new(7);
    super::go_climate(&mut g, &mut s, 0);
    let (win, ov, ui) = (vec2(1280.0, 720.0), Overlay::default(), Batch::default());
    let target = s.gpu.offscreen(1280, 720);
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    for (name, day) in [("summer", 9.3), ("winter", 21.3), ("summer", 9.3), ("winter", 21.3)] {
        g.set_date(day);
        g.ext.nature.weather.rain = 0.8;
        let still = Input { aim: g.player.body.center(), ..Default::default() };
        s.run(&mut g, 2.0, &still);
        let (mut built, mut drawn) = (vec![], vec![]);
        for k in 0..70 {
            let t = Instant::now();
            let pos = g.player.body.pos;
            let long = if k == 0 { 60.0 } else { DT };
            let globals = s.frame.build(&mut g, &s.atlas, &mut s.cam, &s.fx, &ov, win, pos, long);
            let there = Instant::now();
            let f = &mut s.frame;
            s.gpu.frame(&globals, &mut f.far, &mut f.grove, &f.light.map, [&f.world, &f.glow, &ui], &view);
            s.gpu.read(&target);
            // The first frames wait for the painters.
            if k >= 10 {
                built.push(ms(there - t));
                drawn.push(ms(there.elapsed()));
            }
        }
        let ((b, b9), (d, d9)) = (spread(built), spread(drawn));
        println!("{name}: built in {b:.2} ms (slowest {b9:.2}), drawn in {d:.1} ms (slowest {d9:.1})");
    }
}

/// The sound thread: plays twenty seconds of what the busy colony asks for through the mixer
/// and reports its share of one core, with a checksum of the samples.
fn mixer(base: &[u8]) {
    use crate::audio::score::{PAGES, Score};
    use crate::audio::{Sound, Synth, Voice, Wave};
    let mut c = quiet_client();
    let mut g = save::decode(base).expect("colony");
    stir(&mut g);
    c.enter(g, None);
    let win = vec2(1280.0, 720.0);
    let keys = Keys { mouse: win * 0.6, ..Default::default() };
    let mut script = vec![];
    for _ in 0..1200 {
        c.panels.open = None;
        c.update(DT, &keys, win);
        let log = c.audio.log.as_mut().map(std::mem::take).unwrap_or_default();
        script.push((log, c.audio.amb));
    }
    let mut syn = Synth::new(48000.0);
    let mut out = vec![0.0f32; 1600];
    let (mut sum, mut most, mut n) = (0u64, 0usize, 0usize);
    let t = Instant::now();
    for (log, amb) in script {
        for s in log {
            n += 1;
            match s {
                Sound::Tone(v) => syn.play(v),
                Sound::Shot(s) => syn.shot(s),
            }
        }
        syn.ambience(amb);
        syn.render(&mut out);
        most = most.max(syn.voices() + syn.shots());
        sum = out.iter().fold(sum, |h, v| (h ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3));
    }
    let took = t.elapsed();
    println!(
        "mixer: {:.2}% of a core for 20 s of sound ({n} sounds, at most {most} at once), checksum {sum:016x}",
        took.as_secs_f32() / 20.0 * 100.0
    );
    // A crowd: 48 held voices, vowels and FM tones, for 5 seconds.
    let mut syn = Synth::new(48000.0);
    for i in 0..48 {
        let wave = if i % 2 == 0 { Wave::Vox((i % 5) as u8) } else { Wave::Fm(2.0, 1.5) };
        let freq = 110.0 * (1.0 + i as f32 * 0.07);
        syn.play(Voice {
            wave,
            freq,
            hold: 10.0,
            dec: 1.0,
            pan: i as f32 / 24.0 - 1.0,
            ..Default::default()
        });
    }
    let mut sum = 0u64;
    let t = Instant::now();
    for _ in 0..300 {
        syn.render(&mut out);
        sum = out.iter().fold(sum, |h, v| (h ^ u64::from(v.to_bits())).wrapping_mul(0x0100_0000_01b3));
    }
    println!(
        "mixer, 48 voices: {:.2}% of a core, checksum {sum:016x}",
        t.elapsed().as_secs_f32() / 5.0 * 100.0
    );
    // The score, which in the game is worked out on a thread of its own.
    for (i, (name, _)) in PAGES.iter().enumerate() {
        let mut score = Score::new(48000.0);
        score.play(i);
        let t = Instant::now();
        for _ in 0..1200 {
            score.render(&mut out);
        }
        println!("score, {name}: {:.2}% of a core", t.elapsed().as_secs_f32() / 20.0 * 100.0);
    }
}

/// Times the CPU side of 600 frames: the client update (world steps, interface) and the frame
/// build (tiles, sprites, light, uploads, submit). The GPU is waited for outside the timings.
fn frames(s: &mut Studio, base: &[u8], size: (u32, u32), title: bool) {
    let mut c = quiet_client();
    // As the game does once the GPU has the atlas (here the studio's GPU has its own).
    c.atlas.release_pixels();
    if title {
        c.game = crate::client::title_world(7);
        c.menus = vec![Menu::Title];
    } else {
        let mut g = save::decode(base).expect("colony");
        stir(&mut g);
        c.enter(g, None);
    }
    let win = vec2(size.0 as f32, size.1 as f32);
    let keys = Keys { mouse: win * 0.6, ..Default::default() };
    let t = s.gpu.offscreen(size.0, size.1);
    let v = t.create_view(&wgpu::TextureViewDescriptor::default());
    let (mut up, mut draw, mut gpu) = (vec![], vec![], vec![]);
    let tick0 = c.game.tick;
    for i in 0..660 {
        if !title {
            // Hints and banners may open; the bench plays, it does not read.
            c.panels.open = None;
        }
        let a = Instant::now();
        c.update(DT, &keys, win);
        let b = Instant::now();
        c.render(&mut s.gpu, &v, win, keys.mouse, DT);
        let d = Instant::now();
        s.gpu.finish();
        if i >= 60 {
            up.push(ms(b - a));
            draw.push(ms(d - b));
            gpu.push(ms(d.elapsed()));
        }
    }
    let (um, up99) = spread(up);
    let (dm, dp99) = spread(draw);
    let (gm, _) = spread(gpu);
    println!(
        "{:6} {}x{}: update {um:.2} / {up99:.2} ms, frame build {dm:.2} / {dp99:.2} ms (median / p99), gpu wait {gm:.2} ms, {} ticks, {} world sprites",
        if title { "title" } else { "colony" },
        size.0,
        size.1,
        c.game.tick - tick0,
        c.frame.world.0.len()
    );
}

/// The frame build without the GPU, and the light flood alone, many times over one still scene:
/// steadier than whole frames for telling small changes apart.
fn parts(s: &mut Studio, base: &[u8]) {
    use crate::gfx::scene::Overlay;
    let mut g = save::decode(base).expect("colony");
    stir(&mut g);
    s.cam.pos = g.player.body.center();
    s.run(&mut g, 1.0, &Input::default());
    let win = vec2(1280.0, 720.0);
    let pos = g.player.body.pos;
    let ov = Overlay::default();
    let mut v = vec![];
    for _ in 0..2000 {
        let t = Instant::now();
        s.frame.build(&mut g, &s.atlas, &mut s.cam, &s.fx, &ov, win, pos, DT);
        v.push(ms(t.elapsed()));
    }
    let (bm, bp) = spread(v);
    let l = &s.frame.light;
    let m = crate::gfx::light::MARGIN;
    let view = (l.x + m, l.y + m, l.w - 2 * m, l.h - 2 * m);
    let mut v = vec![];
    for i in 0..2000 {
        let t = Instant::now();
        s.frame.light.compute(&g.world, view, [0.9, 0.9, 0.95], &[], i as f32 * DT);
        v.push(ms(t.elapsed()));
    }
    let (lm, lp) = spread(v);
    println!(
        "parts 1280x720: scene build {bm:.3} / {bp:.3} ms, of which light {lm:.3} / {lp:.3} ms ({} x {} cells), {} sprites",
        s.frame.light.w,
        s.frame.light.h,
        s.frame.world.0.len() + s.frame.glow.0.len()
    );
}

/// Through the woods faster than anybody runs, in real time: what the trees cost a frame while they are painted ahead
/// on their thread, and how many came into the picture before they were ready. And what the ground costs.
fn stroll() {
    const PACE: f32 = 14.0;
    let mut g = Game::new(3);
    let (mut grove, mut turf, mut ground, mut tiles) = (Grove::default(), Turf::default(), vec![], vec![]);
    let from = g.world.hearth.0 as f32;
    let (mut spent, mut seen, mut late) = (vec![], BTreeSet::new(), 0);
    let start = Instant::now();
    for i in 0..1200u32 {
        let x = from + i as f32 / 60.0 * PACE;
        let y = g.world.surface_at(x as i32);
        g.player.teleport(vec2(x, y as f32));
        g.keep_world();
        let view = [x as i32 - 41, y - 24, x as i32 + 41, y + 24];
        let t = Instant::now();
        grove.tend(&g.world, &[], view, 1024);
        spent.push(ms(t.elapsed()));
        grove.fresh.clear();
        let t = Instant::now();
        turf.tend(&g.world, view, 1024, &mut tiles);
        ground.push(ms(t.elapsed()));
        for at in grove.stand.keys().filter(|at| at.0 >= view[0] && at.0 < view[2]) {
            late += u32::from(seen.insert(*at) && grove.plot(*at).is_none());
        }
        std::thread::sleep(
            (start + Duration::from_secs(1) * i / 60).saturating_duration_since(Instant::now()),
        );
    }
    let worst = spent[1..].iter().copied().fold(0.0, f32::max);
    let (m, p) = spread(spent);
    println!(
        "trees: {} seen on a run of {:.0} tiles, {late} not painted in time, {m:.3} / {p:.3} ms a frame, worst {worst:.2}",
        seen.len(),
        1200.0 / 60.0 * PACE
    );
    let worst = ground[1..].iter().copied().fold(0.0, f32::max);
    let (first, (m, p)) = (ground[0], spread(ground));
    println!(
        "ground: {} tiles painted, {m:.3} / {p:.3} ms a frame, worst {worst:.2}, the first picture {first:.2}",
        tiles.len()
    );
}

/// Memory footprint of this process in MB as macOS counts it (what Activity Monitor shows),
/// or resident memory from `ps` elsewhere.
fn rss_mb() -> f32 {
    use std::process::Command;
    let pid = std::process::id().to_string();
    if let Ok(o) = Command::new("footprint").arg(&pid).output() {
        let text = String::from_utf8_lossy(&o.stdout);
        if let Some(rest) = text.split("Footprint: ").nth(1) {
            let mut it = rest.split_whitespace();
            if let (Some(n), Some(unit)) = (it.next().and_then(|n| n.parse::<f32>().ok()), it.next()) {
                return match unit {
                    "KB" => n / 1024.0,
                    "GB" => n * 1024.0,
                    _ => n,
                };
            }
        }
    }
    let out = Command::new("ps").args(["-o", "rss=", "-p", &pid]).output();
    out.ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f32>().ok())
        .map_or(0.0, |kb| kb / 1024.0)
}

/// Memory as the game uses it: one client, a GPU made from its atlas, the busy colony, frames at
/// 2560x1440: `cavaria shot perf mem`.
pub fn memory() {
    let path = save::dir().join("perf_colony.cav");
    let Ok(g) = save::load(&path) else {
        eprintln!("run `shot perf` first: it makes the colony");
        return;
    };
    let start = rss_mb();
    let mut c = quiet_client();
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("a GPU");
    let mut gpu = crate::gfx::renderer::Gpu::new(&adapter, wgpu::TextureFormat::Rgba8UnormSrgb, &c.atlas);
    let setup = rss_mb();
    c.atlas.release_pixels();
    let mut g = g;
    stir(&mut g);
    c.enter(g, None);
    let (w, h) = (2560u32, 1440u32);
    let win = vec2(w as f32, h as f32);
    let keys = Keys { mouse: win * 0.6, ..Default::default() };
    let t = gpu.offscreen(w, h);
    let v = t.create_view(&wgpu::TextureViewDescriptor::default());
    for _ in 0..300 {
        c.panels.open = None;
        c.update(DT, &keys, win);
        c.render(&mut gpu, &v, win, keys.mouse, DT);
        gpu.finish();
    }
    println!(
        "memory: {start:.0} MB at start, {setup:.0} MB with atlas and GPU, {:.0} MB after 300 frames of the colony",
        rss_mb()
    );
}
