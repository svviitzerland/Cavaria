//! Drives the whole client without a window: keys in, behaviour out.
use crate::audio::Audio;
use crate::client::{Client, Keys, parse_seed};
use crate::sim::body::DT;
use crate::sim::db::{item, tile};
use crate::sim::game::Game;
use crate::ui::menu::{Menu, Settings};
use crate::ui::screens::Screen;
use glam::{Vec2, vec2};
use winit::keyboard::KeyCode;

const WIN: Vec2 = vec2(1280.0, 720.0);

fn client() -> Client {
    let mut c = Client::new(Audio::recorder(), Settings::default());
    c.save_enabled = false;
    c.enter(Game::new(7, None), None);
    c
}
fn run(c: &mut Client, k: &mut Keys, frames: usize) {
    for _ in 0..frames {
        c.update(DT, k, WIN);
        k.end_frame();
    }
}
fn press(c: &mut Client, k: &mut Keys, key: KeyCode) {
    k.hit.push(key);
    run(c, k, 1);
}

#[test]
fn keys_open_and_close_every_panel() {
    let (mut c, mut k) = (client(), Keys::default());
    for (key, s) in [
        (KeyCode::KeyC, Screen::Pack),
        (KeyCode::KeyT, Screen::Songs),
        (KeyCode::KeyK, Screen::Kin),
        (KeyCode::KeyM, Screen::Map),
        (KeyCode::KeyJ, Screen::Saga),
    ] {
        press(&mut c, &mut k, key);
        assert_eq!(c.panels.open, Some(s));
        let t = c.game.tick;
        run(&mut c, &mut k, 5);
        assert_eq!(c.game.tick, t, "panels pause the world");
        press(&mut c, &mut k, KeyCode::Escape);
        assert_eq!(c.panels.open, None);
    }
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.menus.last(), Some(&Menu::Pause));
}

#[test]
fn walking_and_digging_through_the_client() {
    let (mut c, mut k) = (client(), Keys::default());
    let x = c.game.player.body.pos.x;
    k.held.insert(KeyCode::KeyD);
    run(&mut c, &mut k, 90);
    k.held.clear();
    assert!(c.game.player.body.pos.x > x + 4.0);
    // Aim straight down and hold the button, with a shovel.
    c.game.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::SHOVEL_FLINT, n: 1 });
    c.game.player.sel = 0;
    run(&mut c, &mut k, 60);
    let broken = c.game.stats.broken;
    k.left = true;
    for _ in 0..400 {
        k.mouse = c.cam.to_screen(c.game.player.body.center() + vec2(0.0, 2.0), WIN);
        run(&mut c, &mut k, 1);
    }
    assert!(c.game.stats.broken > broken + 3, "dug {}", c.game.stats.broken - broken);
    assert!(c.game.player.bag.count(item::DIRT) > 0);
}

#[test]
fn planning_marks_a_dragged_area() {
    let (mut c, mut k) = (client(), Keys::default());
    press(&mut c, &mut k, KeyCode::KeyB);
    let (hx, hy) = c.game.world.hearth;
    let at = |c: &Client, x: i32, y: i32| c.cam.to_screen(vec2(x as f32 + 0.5, y as f32 + 0.5), WIN);
    k.mouse = at(&c, hx + 4, hy + 2);
    run(&mut c, &mut k, 1);
    (k.left, k.left_hit) = (true, true);
    run(&mut c, &mut k, 1);
    k.mouse = at(&c, hx + 6, hy + 4);
    run(&mut c, &mut k, 1);
    k.left = false;
    run(&mut c, &mut k, 1);
    assert!(c.game.marks.len() >= 4, "{} marks", c.game.marks.len());
}

#[test]
fn stations_open_by_key() {
    let (mut c, mut k) = (client(), Keys::default());
    press(&mut c, &mut k, KeyCode::KeyE);
    assert_eq!(c.panels.open, Some(Screen::Songs), "the Hearth opens the songs");
    press(&mut c, &mut k, KeyCode::Escape);
    let (x, y) = c.game.player.body.tile();
    c.game.world.set(x, y, tile::WORKBENCH);
    press(&mut c, &mut k, KeyCode::KeyE);
    assert_eq!(c.panels.open, Some(Screen::Pack));
}

#[test]
fn layout_survives_odd_windows() {
    let (mut c, mut k) = (client(), Keys::default());
    for win in [vec2(800.0, 500.0), vec2(1024.0, 768.0), vec2(3840.0, 1600.0), vec2(5120.0, 2880.0)] {
        for s in [Screen::Pack, Screen::Songs, Screen::Kin, Screen::Map, Screen::Saga, Screen::Travel] {
            c.panels.show(s);
            c.update(DT, &k, win);
            k.end_frame();
        }
        c.panels.open = None;
        for m in
            [Menu::Title, Menu::Worlds, Menu::NewWorld, Menu::Pause, Menu::Settings, Menu::Help, Menu::Ending]
        {
            c.menus = vec![m];
            c.update(DT, &k, win);
        }
        c.menus.clear();
    }
}

#[test]
fn seeds_from_words() {
    assert_eq!(parse_seed("42"), 42);
    assert_eq!(parse_seed("moss"), parse_seed(" moss "));
    assert_ne!(parse_seed("moss"), parse_seed("mess"));
}

#[test]
fn every_jump_press_counts_on_a_fast_screen() {
    // A 120 Hz display draws two frames per world step; a tap may land on either.
    let (mut c, mut k) = (client(), Keys::default());
    run(&mut c, &mut k, 120);
    for tap in 0..12 {
        assert!(c.game.player.body.ground, "tap {tap}: not on the ground");
        let y = c.game.player.body.pos.y;
        let mut top = y;
        k.hit.push(KeyCode::Space);
        k.held.insert(KeyCode::Space);
        for f in 0..140 {
            c.update(DT * 0.5, &mut k, WIN);
            k.end_frame();
            if f == 6 {
                k.held.clear();
            }
            top = top.min(c.game.player.body.pos.y);
        }
        assert!(top < y - 0.9, "tap {tap}: the jump was lost");
    }
}
