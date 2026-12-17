//! Drives the whole client without a window: keys in, behaviour out.
use crate::audio::Audio;
use crate::client::{Client, Keys, parse_seed};
use crate::sim::body::DT;
use crate::sim::db::{Station, db, item, tile};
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
    assert_eq!(c.panels.open, Some(Screen::Station(Station::Workbench)), "a station opens its own view");
    press(&mut c, &mut k, KeyCode::KeyC);
    assert_eq!(c.panels.open, Some(Screen::Pack), "C always opens the pack and the hands");
}

#[test]
fn a_station_make_takes_a_moment_then_lands_in_the_pack() {
    let (mut c, mut k) = (client(), Keys::default());
    let (x, y) = c.game.player.body.tile();
    c.game.world.set(x, y, tile::WORKBENCH);
    c.game.player.bag.add(item::PLANKS, 6);
    press(&mut c, &mut k, KeyCode::KeyE);
    let door = db().recipes.iter().position(|r| r.out == item::DOOR).unwrap();
    c.panels.pick = Some(door);
    c.panels.making = Some(crate::ui::craft::Making { r: door, times: 1, start: f32::NAN });
    run(&mut c, &mut k, 20);
    assert_eq!(c.game.player.bag.count(item::DOOR), 0, "still at work");
    assert!(!c.panels.strikes.is_empty() || c.panels.making.is_some());
    run(&mut c, &mut k, 60);
    assert_eq!(c.game.player.bag.count(item::DOOR), 1);
    assert!(c.panels.making.is_none());
    // Leaving the view mid-work costs nothing.
    c.game.player.bag.add(item::PLANKS, 6);
    c.panels.making = Some(crate::ui::craft::Making { r: door, times: 1, start: f32::NAN });
    run(&mut c, &mut k, 10);
    press(&mut c, &mut k, KeyCode::Escape);
    run(&mut c, &mut k, 80);
    assert_eq!(c.game.player.bag.count(item::DOOR), 1);
}

#[test]
fn layout_survives_odd_windows() {
    let (mut c, mut k) = (client(), Keys::default());
    for win in [vec2(800.0, 500.0), vec2(1024.0, 768.0), vec2(3840.0, 1600.0), vec2(5120.0, 2880.0)] {
        for s in [
            Screen::Pack,
            Screen::Station(Station::Workbench),
            Screen::Station(Station::Forge),
            Screen::Station(Station::Kitchen),
            Screen::Station(Station::Loom),
            Screen::Songs,
            Screen::Kin,
            Screen::Map,
            Screen::Saga,
            Screen::Travel,
        ] {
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
            c.update(DT * 0.5, &k, WIN);
            k.end_frame();
            if f == 6 {
                k.held.clear();
            }
            top = top.min(c.game.player.body.pos.y);
        }
        assert!(top < y - 0.9, "tap {tap}: the jump was lost");
    }
}

/// Clicks at a point given in logical units (the test window is at scale 1).
fn click(c: &mut Client, k: &mut Keys, at: Vec2) {
    k.mouse = at;
    run(c, k, 1);
    (k.left, k.left_hit) = (true, true);
    run(c, k, 1);
    k.left = false;
    run(c, k, 1);
}
/// Where the New World dialog puts things, mirroring `menu::draw`.
fn new_world_at(what: &str) -> Vec2 {
    let (fx, fy) = (WIN.x * 0.5 - 280.0, WIN.y * 0.5 - 170.0);
    match what {
        "field" => vec2(fx + 200.0, fy + 156.0),
        "dice" => vec2(fx + 504.0, fy + 156.0),
        _ => vec2(fx + 174.0, fy + 292.0),
    }
}

#[test]
fn the_seed_box_can_be_clicked_typed_in_and_started_with_enter() {
    let (mut c, mut k) = (client(), Keys::default());
    c.menus = vec![Menu::Title, Menu::NewWorld];
    c.state.focus = false;
    k.text = "zz".into();
    run(&mut c, &mut k, 1);
    assert_eq!(c.state.seed, "", "typing goes nowhere until the box is focused");
    click(&mut c, &mut k, new_world_at("field"));
    assert!(c.state.focus, "clicking the box focuses it");
    k.text = "mossy".into();
    run(&mut c, &mut k, 1);
    press(&mut c, &mut k, KeyCode::Backspace);
    assert_eq!(c.state.seed, "moss");
    // Panel hotkeys are plain letters: they must not fire while typing.
    k.text = "k".into();
    k.hit.push(KeyCode::KeyK);
    run(&mut c, &mut k, 1);
    assert_eq!(c.state.seed, "mossk");
    press(&mut c, &mut k, KeyCode::Backspace);
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(c.menus.is_empty(), "Enter begins the world");
    assert_eq!(c.game.world.seed, parse_seed("moss"));
    assert_eq!(c.state.seed, "", "the box is cleared for next time");
}

#[test]
fn the_dice_rolls_a_seed_and_begin_starts_it() {
    let (mut c, mut k) = (client(), Keys::default());
    c.menus = vec![Menu::Title, Menu::NewWorld];
    click(&mut c, &mut k, new_world_at("dice"));
    let seed = c.state.seed.clone();
    assert!(!seed.is_empty(), "the dice fills in a seed");
    click(&mut c, &mut k, new_world_at("begin"));
    assert!(c.menus.is_empty(), "Begin starts the world");
    assert_eq!(c.game.world.seed, parse_seed(&seed));
}

#[test]
fn escape_leaves_the_new_world_dialog() {
    let (mut c, mut k) = (client(), Keys::default());
    c.menus = vec![Menu::Title, Menu::NewWorld];
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.menus, vec![Menu::Title]);
}

#[test]
fn the_almanac_opens_with_l_and_every_page_draws() {
    let (mut c, mut k) = (client(), Keys::default());
    press(&mut c, &mut k, KeyCode::KeyL);
    assert_eq!(c.panels.open, Some(Screen::Almanac));
    for page in 0..crate::ui::almanac::PAGES.len() {
        c.panels.page = page;
        run(&mut c, &mut k, 2);
    }
    press(&mut c, &mut k, KeyCode::KeyL);
    assert_eq!(c.panels.open, None);
}

#[test]
fn searching_the_almanac_does_not_trigger_hotkeys() {
    let (mut c, mut k) = (client(), Keys::default());
    press(&mut c, &mut k, KeyCode::KeyL);
    c.panels.focus = true;
    k.text = "work".into();
    for key in [KeyCode::KeyW, KeyCode::KeyO, KeyCode::KeyR, KeyCode::KeyK] {
        k.hit.push(key);
    }
    run(&mut c, &mut k, 1);
    assert_eq!(c.panels.open, Some(Screen::Almanac));
    assert_eq!(c.panels.search, "work");
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.panels.open, Some(Screen::Almanac), "the first Escape only leaves the box");
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.panels.open, None);
}

#[test]
fn kin_jobs_roles_and_rally_through_the_panel() {
    let (mut c, mut k) = (client(), Keys::default());
    press(&mut c, &mut k, KeyCode::KeyK);
    let id = c.game.kin[0].id;
    let before = c.game.kin[0].gear.jobs[0];
    // The first job cell of the first row: panel left + roster offset + half a cell.
    let (w, h) = (1140.0f32.min(WIN.x - 40.0), 620.0f32.min(WIN.y - 70.0));
    let (fx, fy) = ((WIN.x - w) * 0.5, 58.0 + (WIN.y - 70.0 - h) * 0.5);
    click(&mut c, &mut k, vec2(fx + 20.0 + 300.0 + 25.0, fy + 86.0 + 26.0 + 26.0));
    let k0 = c.game.kin.iter().find(|x| x.id == id).unwrap();
    assert_eq!(k0.gear.jobs[0], (before + 1) % 4, "clicking a job cell cycles its priority");
    // Rally, top right.
    click(&mut c, &mut k, vec2(fx + w - 160.0, fy + 34.0));
    assert!(c.game.ext.rally);
}

#[test]
fn every_new_screen_survives_odd_windows() {
    let (mut c, mut k) = (client(), Keys::default());
    c.game.begin_raid();
    for win in [vec2(800.0, 500.0), vec2(1180.0, 700.0), vec2(3840.0, 1600.0)] {
        for tab in 0..2 {
            c.panels.show(Screen::Kin);
            c.panels.kin_tab = tab;
            c.update(DT, &k, win);
            k.end_frame();
        }
        for page in 0..crate::ui::almanac::PAGES.len() {
            c.panels.show(Screen::Almanac);
            c.panels.page = page;
            c.update(DT, &k, win);
            k.end_frame();
        }
        c.panels.open = None;
        c.update(DT, &k, win);
    }
}

#[test]
fn the_map_stays_quick_with_many_regions() {
    let (mut c, mut k) = (client(), Keys::default());
    let (hx, hy) = c.game.world.hearth;
    // Walk far both ways so many regions are made and folded away.
    for i in -12..=12 {
        c.game.command(crate::sim::game::Cmd::Travel(hx + i * crate::sim::world::R, hy - 20));
        c.game.world.reveal_all();
    }
    c.game.command(crate::sim::game::Cmd::Travel(hx, hy - 2));
    assert!(c.game.world.known_regions().len() >= 20);
    c.panels.show(Screen::Map);
    let t = std::time::Instant::now();
    run(&mut c, &mut k, 1);
    let first = t.elapsed();
    let t = std::time::Instant::now();
    run(&mut c, &mut k, 10);
    let each = t.elapsed() / 10;
    eprintln!("map: first frame {first:?}, then {each:?} a frame");
    assert!(each.as_millis() < 30, "map frame {each:?} (first {first:?})");
}
