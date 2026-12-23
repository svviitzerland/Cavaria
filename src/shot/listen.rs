//! What a player hears, written to a WAV file without a sound card, for measuring and listening:
//! `cavaria shot listen:<scene> <out.wav> [seed] [seconds]`. The whole client runs, so the music, the
//! places, the digging and the volumes are the game's own.
//!
//! `cavaria shot sounds:<folder>` writes the sounds one hears most, one file each, and measures them.
//!
//! `cavaria shot page:<file> <out.wav>` is for who writes music: one page as the band plays it, at the
//! level of its desk.
use crate::audio::band::BLOCK;
use crate::audio::bank::AMB;
use crate::audio::desk::Band;
use crate::audio::meter::Meter;
use crate::audio::page::Piece;
use crate::audio::seats::SEATS;
use crate::audio::{Audio, Sound, Synth, bounce_with, score, write_wav};
use crate::client::{Client, Keys, title_world};
use crate::sim::body::DT;
use crate::sim::db::{Station, item, tile};
use crate::sim::game::{Fx, Game, Sfx};
use crate::sim::inv::Stack;
use crate::ui::menu::{Menu, Settings};
use glam::{Vec2, vec2};

const RATE: usize = 48000;

/// The world a scene plays in.
fn world(scene: &str, seed: u64) -> Game {
    let mut g = Game::new(seed);
    g.ext.next_raid = u32::MAX;
    g.next_tide = u32::MAX;
    let (hx, hy) = g.world.hearth;
    // Down a shaft of one's own, with stone all around.
    let mut shaft = |down: i32| {
        g.player.bag.0[0] = Some(Stack { id: item::PICK_COPPER, n: 1 });
        for x in hx + 8..hx + 13 {
            for y in hy + 1..hy + down + 60 {
                g.world.set(x, y, tile::STONE);
            }
        }
        g.world.set(hx + 10, hy + down - 1, tile::AIR);
        g.world.set(hx + 10, hy + down - 2, tile::AIR);
        g.player.teleport(vec2(hx as f32 + 10.5, (hy + down) as f32));
    };
    match scene {
        "dig" => shaft(1),
        "deep" => shaft(700),
        "evening" => g.time = 0.57,
        "night" => g.time = 0.675,
        // The warning at dusk, the tide, and the silence after it.
        "tide" => (g.time, g.next_tide) = (0.585, g.day),
        _ => {}
    }
    g
}

pub fn run(scene: &str, out: &str, seed: u64, secs: f32) {
    let (audio, heard) = Audio::piped();
    let mut c = Client::new(audio, Settings::default());
    c.save_enabled = false;
    if scene == "title" {
        c.game = title_world(seed);
        c.menus = vec![Menu::Title];
    } else {
        c.enter(world(scene, seed), None);
    }
    let win = vec2(1280.0, 720.0);
    let mut syn = Synth::new(RATE as f32);
    let frame = RATE / 60;
    let mut pcm = vec![0.0f32; (secs * 60.0) as usize * frame * 2];
    let mut now = None;
    for (i, part) in pcm.chunks_mut(frame * 2).enumerate() {
        let mut keys = Keys { mouse: win * 0.5, ..Default::default() };
        if matches!(scene, "dig" | "deep") {
            keys.left = true;
            keys.mouse = c.cam.to_screen(c.game.player.body.center() + vec2(0.0, 1.6), win);
        }
        // The mountain wakes once the first piece is under way.
        if scene == "stir" && i > 50 * 60 {
            c.game.stir = 80.0;
        }
        c.update(DT, &keys, win);
        for m in heard.try_iter() {
            syn.obey(m);
        }
        syn.render(part);
        let plays = syn.score.playing();
        if plays != now {
            let name = plays.map_or("silence", |p| score::PAGES[p].0);
            println!("{:7.1} s  day {} {:.3}  {name}", i as f32 / 60.0, c.game.day, c.game.time);
            now = plays;
        }
    }
    println!(
        "ambience {:.2?}, depth {}",
        c.audio.amb,
        c.game.player.body.pos.y as i32 - c.game.world.hearth.1
    );
    write_wav(std::path::Path::new(out), &pcm, RATE as u32).expect("write wav");
}

/// Every sound of the hands ten times in a row at its usual pace, and every place for a while.
pub fn sounds(dir: &std::path::Path) {
    type Make = Box<dyn Fn(&mut Audio, u32)>;
    std::fs::create_dir_all(dir).expect("a folder for the sounds");
    let at = Vec2::ZERO;
    let grounds = [
        ("grass", tile::GRASS),
        ("dirt", tile::DIRT),
        ("sand", tile::SAND),
        ("snow", tile::SNOW),
        ("stone", tile::STONE),
        ("planks", tile::PLANKS),
    ];
    let more =
        [("copper", tile::COPPER), ("trunk", tile::TRUNK), ("leaves", tile::LEAVES), ("glass", tile::GLASS)];
    let mut all: Vec<(String, f32, Make)> = vec![];
    for (name, t) in grounds {
        let step = Fx::Sound(Sfx::Footstep(t), at);
        all.push((format!("step {name}"), 0.33, Box::new(move |a, _| a.handle(&step))));
    }
    for (name, tile) in grounds.into_iter().skip(1).chain(more) {
        let (hit, gone) =
            (Fx::Strike { at, tile, flow: 0, mine: true }, Fx::Break { at, tile, flow: 0, mine: true });
        all.push((format!("dig {name}"), 0.2, Box::new(move |a, _| a.handle(&hit))));
        all.push((format!("break {name}"), 0.8, Box::new(move |a, _| a.handle(&gone))));
    }
    for (name, tile) in [("dirt", tile::DIRT), ("stone", tile::STONE), ("planks", tile::PLANKS)] {
        let put = Fx::Placed { at, tile };
        all.push((format!("place {name}"), 0.35, Box::new(move |a, _| a.handle(&put))));
    }
    let things = [
        ("pickup", 0.25, Sfx::Pickup),
        ("craft", 0.9, Sfx::Craft),
        ("door", 0.9, Sfx::Door),
        ("chest", 0.9, Sfx::Chest),
        ("land", 0.7, Sfx::Land),
        ("swing", 0.4, Sfx::Swing),
        ("splash", 1.0, Sfx::Splash),
        ("eat", 0.8, Sfx::Eat),
        ("deny", 0.5, Sfx::Deny),
    ];
    for (name, gap, s) in things {
        let f = Fx::Sound(s, at);
        all.push((name.into(), gap, Box::new(move |a, _| a.handle(&f))));
    }
    for (name, s) in [("workbench", Station::Workbench), ("forge", Station::Forge)] {
        all.push((format!("work {name}"), 0.3, Box::new(move |a, i| a.work(s, i))));
    }
    all.push(("menu click".into(), 0.4, Box::new(|a, i| a.click(i.is_multiple_of(2)))));
    all.push(("menu hover".into(), 0.15, Box::new(|a, _| a.hover())));
    let tell = |name: &str, pcm: &[f32]| {
        let mut ear = Meter::default();
        ear.hear(pcm);
        let (peak, [whole, most]) = (20.0 * ear.peak.log10(), ear.loudness());
        println!(
            "{name:16} peak {peak:6.1} dB  {whole:6.1} LUFS, at most {most:6.1}  {:5.0} Hz",
            ear.brightness()
        );
        let file = dir.join(name.replace(' ', "_") + ".wav");
        write_wav(&file, pcm, RATE as u32).expect("write wav");
    };
    for (name, gap, make) in all {
        let mut a = Audio::recorder();
        let mut row: Vec<Sound> = vec![];
        for i in 0..10 {
            make(&mut a, i);
            for mut s in a.log.as_mut().map(std::mem::take).unwrap_or_default() {
                *s.delay_mut() += 0.1 + gap * i as f32;
                row.push(s);
            }
        }
        tell(&name, &bounce_with(&row, [0.0; AMB.len()], gap * 10.0 + 0.6));
    }
    for (i, g) in AMB.into_iter().enumerate() {
        let mut level = [0.0; AMB.len()];
        level[i] = 1.0;
        // The first seconds are the fading in.
        tell(&format!("{g:?}"), &bounce_with(&[], level, 45.0)[8 * RATE * 2..]);
    }
}

/// A page as the band plays it, at the level of its desk.
pub(super) fn play(file: &str) -> Vec<f32> {
    let text = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let mut band = Band::new(RATE as f32, &SEATS);
    let read = Piece::read(&text).and_then(|p| band.open(p, 0.0));
    if let Err(mistake) = read {
        eprintln!("{file}, {mistake}");
        std::process::exit(1);
    }
    let mut pcm = vec![];
    while !band.over() {
        let mut block = [[0.0; 2]; BLOCK];
        band.play(&mut block);
        pcm.extend_from_slice(block.as_flattened());
    }
    pcm
}

pub fn page(file: &str, out: &str) {
    let pcm = play(file);
    let peak = pcm.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    println!("{:.1} s, peak {:.1} dB", pcm.len() as f32 / 2.0 / RATE as f32, 20.0 * peak.log10());
    write_wav(std::path::Path::new(out), &pcm, RATE as u32).expect("write wav");
}
