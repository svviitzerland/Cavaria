//! What a player hears, written to a WAV file without a sound card, for measuring and listening:
//! `cavaria shot listen:<scene> <out.wav> [seed] [seconds]`. The whole client runs, so the music, the
//! places, the digging and the volumes are the game's own.
//!
//! `cavaria shot page:<file> <out.wav>` is for who writes music: one page as the band plays it, at the
//! level of its desk.
use crate::audio::band::BLOCK;
use crate::audio::desk::Band;
use crate::audio::page::Piece;
use crate::audio::seats::SEATS;
use crate::audio::{Audio, Synth, score, write_wav};
use crate::client::{Client, Keys, title_world};
use crate::sim::body::DT;
use crate::sim::db::{item, tile};
use crate::sim::game::Game;
use crate::sim::inv::Stack;
use crate::ui::menu::{Menu, Settings};
use glam::vec2;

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
