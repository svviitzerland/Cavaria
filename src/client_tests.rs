//! Drives the whole client without a window: keys in, behaviour out.
use crate::audio::Audio;
use crate::client::{Client, Keys, parse_seed};
use crate::sim::body::DT;
use crate::sim::db::{Station, db, item, tile};
use crate::sim::game::{Cmd, Fx, Game};
use crate::sim::talk::Way;
use crate::ui::menu::{Field, Menu, Settings, SlotInfo};
use crate::ui::screens::Screen;
use glam::{Vec2, vec2};
use winit::keyboard::KeyCode;

const WIN: Vec2 = vec2(1280.0, 720.0);

fn client() -> Client {
    let mut c = Client::new(Audio::recorder(), Settings::default());
    c.save_enabled = false;
    c.enter(Game::new(7), None);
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
fn f3_shows_and_hides_the_frame_rate_even_in_menus() {
    let (mut c, mut k) = (client(), Keys::default());
    assert!(!c.settings.fps);
    press(&mut c, &mut k, KeyCode::F3);
    assert!(c.settings.fps, "F3 turns the readout on");
    c.menus.push(Menu::Pause);
    press(&mut c, &mut k, KeyCode::F3);
    assert!(!c.settings.fps, "and off again, from the pause menu too");
}

#[test]
fn keys_open_and_close_every_panel() {
    let (mut c, mut k) = (client(), Keys::default());
    for (key, s) in [
        (KeyCode::KeyC, Screen::Pack),
        (KeyCode::KeyT, Screen::Colony),
        (KeyCode::KeyK, Screen::Kin),
        (KeyCode::KeyM, Screen::Map),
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
    assert_eq!(c.panels.open, Some(Screen::Colony), "the first campfire opens the colony");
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
            Screen::Colony,
            Screen::Kin,
            Screen::Map,
            Screen::Travel,
        ] {
            c.panels.show(s);
            c.update(DT, &k, win);
            k.end_frame();
        }
        c.panels.open = None;
        for m in [
            Menu::Title,
            Menu::Worlds,
            Menu::NewWorld,
            Menu::Loading,
            Menu::Pause,
            Menu::Settings,
            Menu::Help,
        ] {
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
fn new_world_at(_c: &Client, what: &str) -> Vec2 {
    let tall = 510.0;
    let (fx, fy) = (WIN.x * 0.5 - 330.0, (WIN.y * 0.5 - tall * 0.5).round());
    let (name, seed) = (fy + 72.0 + 150.0 + 48.0, fy + 72.0 + 150.0 + 48.0 + 66.0);
    match what {
        "name" => vec2(fx + 300.0, name + 26.0),
        "seed" => vec2(fx + 300.0, seed + 26.0),
        "dice" => vec2(fx + 660.0 - 56.0, seed + 26.0),
        _ => vec2(fx + 200.0, fy + tall - 50.0),
    }
}
/// Opens New World the way the title does.
fn new_world(c: &mut Client) {
    c.menus = vec![Menu::Title, Menu::NewWorld];
    c.state.new_world(0);
}
/// Runs until the loading screen has stepped into the world.
fn settle(c: &mut Client, k: &mut Keys) {
    // The world is made on another thread: wait in real time, not just in frames.
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < 60 {
        if c.menus.is_empty() {
            return;
        }
        run(c, k, 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the world never finished loading: {:?}", c.menus);
}

#[test]
fn the_seed_box_can_be_clicked_typed_in_and_started_with_enter() {
    let (mut c, mut k) = (client(), Keys::default());
    new_world(&mut c);
    c.state.seed.clear();
    k.text = "zz".into();
    run(&mut c, &mut k, 1);
    assert_eq!(c.state.seed, "", "typing goes nowhere until a box is focused");
    let at = new_world_at(&c, "seed");
    click(&mut c, &mut k, at);
    assert_eq!(c.state.focus, Some(Field::Seed), "clicking the box focuses it");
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
    assert_eq!(c.menus.last(), Some(&Menu::Loading), "Enter starts preparing the world");
    settle(&mut c, &mut k);
    assert_eq!(c.game.world.seed, parse_seed("moss"));
    assert_eq!(c.state.seed, "", "the box is cleared for next time");
}

#[test]
fn a_typed_name_names_the_world() {
    let (mut c, mut k) = (client(), Keys::default());
    new_world(&mut c);
    let at = new_world_at(&c, "name");
    click(&mut c, &mut k, at);
    assert_eq!(c.state.focus, Some(Field::Name));
    k.text = "Hollowmere".into();
    run(&mut c, &mut k, 1);
    press(&mut c, &mut k, KeyCode::Tab);
    assert_eq!(c.state.focus, Some(Field::Seed), "Tab moves to the seed");
    press(&mut c, &mut k, KeyCode::Enter);
    settle(&mut c, &mut k);
    assert_eq!(c.game.world.name, "Hollowmere");
}

#[test]
fn the_dice_rolls_a_seed_and_begin_starts_it() {
    let (mut c, mut k) = (client(), Keys::default());
    new_world(&mut c);
    c.state.seed.clear();
    let at = new_world_at(&c, "dice");
    click(&mut c, &mut k, at);
    let seed = c.state.seed.clone();
    assert!(!seed.is_empty(), "the dice fills in a seed");
    assert_eq!(c.state.focus, None, "rolling does not grab the keyboard");
    let at = new_world_at(&c, "begin");
    click(&mut c, &mut k, at);
    settle(&mut c, &mut k);
    assert_eq!(c.game.world.seed, parse_seed(&seed));
}

#[test]
fn escape_leaves_the_new_world_dialog() {
    let (mut c, mut k) = (client(), Keys::default());
    new_world(&mut c);
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.menus, vec![Menu::Title]);
}

/// The interface as drawn this frame, as bytes.
fn ui(c: &Client) -> Vec<u8> {
    bytemuck::cast_slice(&c.hud.0).to_vec()
}

#[test]
fn nothing_blinks_on_the_new_world_screen_until_a_box_is_focused() {
    let (mut c, mut k) = (client(), Keys { mouse: vec2(5.0, 5.0), ..Default::default() });
    new_world(&mut c);
    for seed in ["", "amber stone"] {
        c.state.seed = seed.into();
        run(&mut c, &mut k, 60);
        let first = ui(&c);
        for _ in 0..12 {
            run(&mut c, &mut k, 10);
            assert!(ui(&c) == first, "the screen changed on its own with seed {seed:?}");
        }
    }
    // Focused, only the caret may come and go, and no faster than once a second.
    c.state.focus = Some(Field::Seed);
    let mut flips = 0;
    let mut last = ui(&c);
    for _ in 0..120 {
        run(&mut c, &mut k, 1);
        let now = ui(&c);
        flips += u32::from(now != last);
        last = now;
    }
    assert!((1..=5).contains(&flips), "the caret changed {flips} times in two seconds");
}

#[test]
fn keys_alone_walk_the_title_menu() {
    let (mut c, mut k) = (client(), Keys::default());
    c.menus = vec![Menu::Title];
    c.state.slots = vec![None; 4];
    run(&mut c, &mut k, 1);
    // Singleplayer, Multiplayer, Settings, Quit.
    press(&mut c, &mut k, KeyCode::ArrowUp);
    press(&mut c, &mut k, KeyCode::ArrowUp);
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::Settings));
    press(&mut c, &mut k, KeyCode::Escape);
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::Worlds));
    c.state.slots = vec![None; 4];
    // The first slot is empty: Enter there opens New World with a rolled seed to look at.
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::NewWorld));
    assert_ne!(c.state.seed, "");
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
fn the_title_has_the_season_of_the_world_played_last() {
    let mut c = client();
    let slot = |date: u32, stamp: u64, broken: bool| {
        let (name, detail) = (String::new(), String::new());
        Some(SlotInfo { name, detail, broken, land: None, date, stamp })
    };
    c.state.slots = vec![slot(9, 5, false), slot(21, 8, false), slot(15, 9, true), None];
    c.dress_title();
    assert_eq!(c.game.world.now.season, crate::sim::season::Season::Winter);
    // Nobody has played yet: spring.
    let new = crate::client::title_world(3);
    assert_eq!((new.world.now.season, new.world.now.part), (crate::sim::season::Season::Spring, 1));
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
    // The first job cell of the first row.
    let l = crate::ui::kin::KinLayout::new(WIN.x, WIN.y);
    let half = crate::ui::kin::CELL * 0.5;
    click(&mut c, &mut k, vec2(l.roster.x + l.jobs_x + half, l.roster.y + 6.0 + half));
    let k0 = c.game.kin.iter().find(|x| x.id == id).unwrap();
    assert_eq!(k0.gear.jobs[0], (before + 1) % 4, "clicking a job cell cycles its priority");
    // Follow, then Lead, are on the row and not hidden under the detail pane.
    assert!(
        l.roster.x + l.lead_x + crate::ui::kin::LEAD_W < l.detail.x,
        "the Lead button fits beside the detail pane"
    );
    click(&mut c, &mut k, vec2(l.roster.x + l.follow_x + 20.0, l.roster.y + 28.0));
    assert!(c.game.kin.iter().find(|x| x.id == id).unwrap().follow, "Follow brings them along");
    // Rally, top right.
    click(&mut c, &mut k, l.rally.center());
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
        c.game.command(Cmd::Travel(hx + i * crate::sim::world::R, hy - 20));
        c.game.world.reveal_all();
    }
    c.game.command(Cmd::Travel(hx, hy - 2));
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

#[test]
fn joining_a_server_saves_it_and_reports_a_plain_error() {
    let (mut c, mut k) = (client(), Keys { mouse: vec2(5.0, 5.0), ..Default::default() });
    c.menus = vec![Menu::Title];
    c.state.servers = crate::ui::servers::Servers::default();
    c.state.player.clear();
    run(&mut c, &mut k, 1);
    // Title: Singleplayer, Multiplayer. Then the list is empty, so Join a Server is first.
    press(&mut c, &mut k, KeyCode::ArrowDown);
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::Multiplayer));
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::ServerForm));
    assert_eq!(c.state.focus, Some(Field::Address), "the address is the one box that must be filled");
    assert!(c.state.form.keep, "saving to the list is on by default");
    k.text = "copper.example:abc".into();
    run(&mut c, &mut k, 1);
    press(&mut c, &mut k, KeyCode::Tab);
    k.text = "Copper".into();
    run(&mut c, &mut k, 1);
    press(&mut c, &mut k, KeyCode::Tab);
    k.text = "Bo".into();
    run(&mut c, &mut k, 1);
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::ServerForm), "a bad port does not join");
    c.state.form.addr = "copper.example".into();
    // Join connects right away and keeps the server in the list.
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::Connecting));
    assert_eq!(c.settings.player, "Bo", "the player name is kept");
    assert_eq!(c.state.servers.list.len(), 1);
    assert_eq!(c.state.servers.list[0].addr, "copper.example:7777", "the default port is added");
    assert_eq!(c.state.servers.list[0].name, "Copper");
    assert!(c.state.servers.list[0].last > 0, "joining remembers when");
    let start = std::time::Instant::now();
    while c.state.conn.error.is_none() && start.elapsed().as_secs() < 10 {
        run(&mut c, &mut k, 1);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(c.state.conn.error.is_some(), "without a network the join fails with a message");
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.menus.last(), Some(&Menu::ServerForm), "back to the form to fix the address");
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.menus.last(), Some(&Menu::Multiplayer));
    // Enter on the saved row joins it again.
    c.state.sel = 0;
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::Connecting));
    press(&mut c, &mut k, KeyCode::Escape);
    assert_eq!(c.menus.last(), Some(&Menu::Multiplayer));
}

#[test]
fn joining_without_saving_leaves_the_list_alone() {
    let (mut c, mut k) = (client(), Keys { mouse: vec2(5.0, 5.0), ..Default::default() });
    c.menus = vec![Menu::Title, Menu::Multiplayer];
    c.state.servers = crate::ui::servers::Servers::default();
    c.state.player = "Bo".into();
    run(&mut c, &mut k, 1);
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::ServerForm));
    c.state.form.addr = "127.0.0.1:9".into();
    c.state.form.keep = false;
    press(&mut c, &mut k, KeyCode::Enter);
    assert_eq!(c.menus.last(), Some(&Menu::Connecting));
    assert!(c.state.servers.list.is_empty(), "a one-off join is not saved");
    press(&mut c, &mut k, KeyCode::Escape);
}

/// Playing in a shared world: a stand-in server on 127.0.0.1 that welcomes one player, moves
/// them, digs a tile, and records what the client sends.
#[test]
fn a_joined_client_sends_controls_and_shows_the_servers_world() {
    use crate::net::wire::{Ground, MotionQ, Tick};
    use crate::net::{self, Down, Up};
    use std::io::{BufReader, BufWriter, Write};
    use std::sync::mpsc::channel;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let (heard, ups) = channel::<Up>();
    let server = std::thread::spawn(move || {
        let (s, _) = listener.accept().unwrap();
        let mut r = BufReader::new(s.try_clone().unwrap());
        let mut w = BufWriter::new(s);
        let hello: Up = net::decode(&net::read_frame(&mut r, net::MAX_UP, false).unwrap()).unwrap();
        assert!(matches!(hello, Up::Hello { ref name, .. } if name == "Ada"));
        let mut g = Game::new(7);
        let save = crate::sim::save::encode(&g);
        net::write_msg(
            &mut w,
            &Down::Welcome {
                peer: 1,
                save,
                token: 5,
                resumed: false,
                protocol: net::PROTOCOL,
                version: net::VERSION.into(),
                more: vec![],
            },
        )
        .unwrap();
        w.flush().unwrap();
        // The world moves on without the player's help: they are carried, and a tile breaks.
        g.player.body.pos.x += 3.0;
        let (hx, hy) = g.world.hearth;
        g.world.dirty = Some(std::collections::HashSet::default());
        g.world.set(hx + 6, hy + 2, tile::AIR);
        let chunks = g.world.dirty.take().unwrap().into_iter().filter_map(|(x, y)| g.world.chunk(x, y));
        let me = Some(MotionQ::of(&g.player.motion()));
        let tick = Tick { tick: g.tick, me, ground: chunks.map(Ground::Whole).collect(), ..Tick::default() };
        net::write_msg(&mut w, &Down::Tick(Box::new(tick))).unwrap();
        w.flush().unwrap();
        while let Ok(f) = net::read_frame(&mut r, net::MAX_UP, false) {
            let m: Up = net::decode(&f).unwrap();
            let bye = matches!(m, Up::Bye);
            let _ = heard.send(m);
            if bye {
                break;
            }
        }
    });
    let (mut c, mut k) = (client(), Keys::default());
    c.start_join(&addr, "Ada");
    let start = std::time::Instant::now();
    while c.joining() {
        assert!(start.elapsed().as_secs() < 10, "joined in time");
        run(&mut c, &mut k, 1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(c.online(), "{:?}", c.join_error);
    let mut alone = Game::new(7);
    let (hx, hy) = alone.world.hearth;
    alone.player.body.pos.x += 3.0;
    k.held.insert(KeyCode::KeyD);
    for _ in 0..30 {
        run(&mut c, &mut k, 1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(c.game.world.get(hx + 6, hy + 2), tile::AIR, "the server's digging shows");
    // The server carried the player; walking right was guessed here on top of that.
    let (now, there) = (c.game.player.body.pos, alone.player.body.pos);
    assert!(now.x > there.x + 0.1 && (now.y - there.y).abs() < 0.5, "{now} against the server's {there}");
    c.leave_shared();
    server.join().unwrap();
    let got: Vec<Up> = ups.try_iter().collect();
    assert!(
        got.iter().any(|u| matches!(u, Up::Input { pads, .. } if pads.iter().any(|p| p.x == 127))),
        "controls reached the server"
    );
    assert!(matches!(got.last(), Some(Up::Bye)), "leaving says goodbye");
    assert!(!c.online());
}

/// Plays for a while at so many pictures a second. For each of them: how far down the picture and the body are, in
/// tiles, and the row of the horizon, in art pixels.
fn film(c: &mut Client, k: &mut Keys, hz: f32, secs: f32) -> Vec<[f64; 3]> {
    (0..(secs * hz).round() as usize)
        .map(|_| {
            c.game.mobs.clear();
            c.update(1.0 / hz, k, WIN);
            k.end_frame();
            let horizon = f64::from(c.frame.far.sheet.air.beam[3]);
            [c.cam.exact().y, f64::from(c.game.player.body.center().y), horizon]
        })
        .collect()
}
/// How far apart the smallest and the largest of these numbers are.
fn span(v: &[[f64; 3]], i: usize) -> f64 {
    let of = |f: fn(f64, f64) -> f64, from: f64| v.iter().map(|v| v[i]).fold(from, f);
    of(f64::max, f64::MIN) - of(f64::min, f64::MAX)
}

#[test]
fn a_jump_leaves_the_picture_still() {
    for hz in [30.0, 60.0, 144.0] {
        let (mut c, mut k) = (client(), Keys::default());
        // The pointer waits up in a corner, as when somebody aims at something.
        k.mouse = vec2(1150.0, 90.0);
        film(&mut c, &mut k, hz, 4.0);
        let mut all = vec![];
        for _ in 0..3 {
            k.hit.push(KeyCode::Space);
            k.held.insert(KeyCode::Space);
            all.extend(film(&mut c, &mut k, hz, 0.4));
            k.held.clear();
            all.extend(film(&mut c, &mut k, hz, 0.6));
        }
        assert!(span(&all, 1) > 3.0, "{hz}: they jump {} tiles high", span(&all, 1));
        let (near, far) = (span(&all, 0) * 16.0, span(&all, 2));
        assert!(near < 0.25 && far < 0.01, "{hz}: the picture moves {near} art pixels, the horizon {far}");
    }
}

#[test]
fn a_fall_looks_the_same_at_any_number_of_pictures_a_second() {
    /// Half the height of the picture in tiles.
    const HALF: f64 = 11.25;
    // Down a shaft to the ground, and onto a platform half way.
    for platform in [false, true] {
        let seen = [30.0, 60.0, 144.0].map(|hz| {
            let (mut c, mut k) = (client(), Keys::default());
            film(&mut c, &mut k, hz, 3.0);
            c.game.player.invuln = 99.0;
            let (x, y) = c.game.player.body.tile();
            for x in x - 2..=x + 2 {
                (y + 1..y + 34).for_each(|y| c.game.world.set(x, y, tile::AIR));
                if platform {
                    c.game.world.set(x, y + 17, tile::PLATFORM);
                }
            }
            let all = film(&mut c, &mut k, hz, 4.0);
            assert!(span(&all, 1) > if platform { 14.0 } else { 30.0 }, "{hz}: fell {}", span(&all, 1));
            // They stay in the middle half of the picture, and it never has to come back.
            let off = all.iter().map(|v| (v[1] - v[0]).abs()).fold(0.0, f64::max);
            assert!(off < HALF * 0.5, "{hz}: {off} tiles from the middle");
            let back = all.iter().map(|v| v[0]).fold(f64::MIN, f64::max) - all.last().unwrap()[0];
            assert!(back < 0.1, "{hz}, platform {platform}: {back} tiles too far");
            // What is far off never leaps.
            let leap = all.windows(2).map(|v| (v[1][2] - v[0][2]).abs()).fold(0.0, f64::max) * f64::from(hz);
            assert!(leap < 20.0, "{hz}: the horizon runs {leap} art pixels a second");
            all.chunks(hz as usize / 6).filter_map(|v| v.last().map(|v| v[0])).collect::<Vec<_>>()
        });
        for (i, ((a, b), c)) in seen[0].iter().zip(&seen[1]).zip(&seen[2]).enumerate() {
            // One picture earlier or later is half a tile in the fastest fall.
            let off = (a - b).abs().max((b - c).abs());
            assert!(off < 0.55, "platform {platform}, after {} sixths of a second: {a} {b} {c}", i + 1);
        }
    }
}

/// Words say what to do in the first three fights with a big fish, and after that only for those
/// who ask for them.
#[test]
fn words_about_a_big_fish_stop_after_three_fights() {
    use crate::sim::fishing::Fight;
    use crate::sim::nature::Line;
    let (mut c, mut k) = (client(), Keys::default());
    c.game.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_WOOD, n: 1 });
    c.game.player.sel = 0;
    run(&mut c, &mut k, 2);
    let mut told = vec![];
    for n in 0..5 {
        c.settings.fishing_tips = n == 4;
        let hook = c.game.player.body.center() + vec2(4.0, 0.0);
        let fight = Some(Fight::new(0, 3.0, 4.0, hook, n + 1));
        c.game.ext.nature.line = Some(Line { bobber: hook, fight, ..Line::default() });
        c.game.ext.nature.floating = true;
        run(&mut c, &mut k, 4);
        assert!(c.game.ext.nature.line.is_some_and(|l| l.fight.is_some()), "still on");
        told.push(c.fx.life.tips);
        c.game.ext.nature.line = None;
        run(&mut c, &mut k, 2);
    }
    assert_eq!(told, [true, true, true, false, true]);
    assert_eq!(c.settings.fights, 5);
}

/// Types on the open line, as fingers do: a few signs a frame.
fn write(c: &mut Client, k: &mut Keys, text: &str) {
    k.text = text.into();
    run(c, k, 1);
}
fn says(c: &mut Client, name: &str, text: &str) {
    let (name, text) = (name.to_string(), text.to_string());
    c.game.fx.push(Fx::Said { by: 0, name, color: [250, 200, 110], text, way: Way::Aloud });
}

#[test]
fn the_open_line_has_every_key_and_the_world_goes_on() {
    let (mut c, mut k) = (client(), Keys::default());
    run(&mut c, &mut k, 90);
    let (at, tick, bearer) = (c.game.player.body.pos, c.game.tick, c.game.ext.me.as_ref().unwrap().id);
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(c.line.open && c.line.text.is_empty(), "Enter opens it empty");
    // Letters that open panels, walk and hand on the Lantern are only letters now.
    k.held.insert(KeyCode::KeyD);
    for (key, t) in [(KeyCode::KeyK, "k"), (KeyCode::KeyC, "c"), (KeyCode::KeyD, "d"), (KeyCode::Digit7, "7")]
    {
        k.hit.push(key);
        write(&mut c, &mut k, t);
    }
    press(&mut c, &mut k, KeyCode::Tab);
    run(&mut c, &mut k, 60);
    assert_eq!((c.line.text.as_str(), c.panels.open, c.game.player.sel), ("kcd7", None, 0));
    assert!(c.game.tick >= tick + 60, "the world does not wait");
    assert!((c.game.player.body.pos.x - at.x).abs() < 0.1, "nobody walks while they write");
    assert_eq!(c.game.ext.me.as_ref().unwrap().id, bearer);
    // Escape shuts it and nothing else.
    press(&mut c, &mut k, KeyCode::Escape);
    assert!(!c.line.open && c.menus.is_empty());
    run(&mut c, &mut k, 30);
    assert!((c.game.player.body.pos.x - at.x).abs() > 0.5, "and the feet are free again");
    k.held.clear();
    // The slash is found by its sign, wherever it lies: here it is Shift and 7.
    k.hit.push(KeyCode::Digit7);
    write(&mut c, &mut k, "/");
    assert!(c.line.open && c.line.text == "/" && c.game.player.sel == 0);
    // Nothing is typed into a world one has left, or behind a menu.
    c.menus.push(Menu::Pause);
    run(&mut c, &mut k, 1);
    c.menus.clear();
    assert!(!c.line.open || c.line.text.is_empty());
    c.line.shut();
    press(&mut c, &mut k, KeyCode::KeyC);
    write(&mut c, &mut k, "/");
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(!c.line.open, "a panel has the keys to itself");
}

#[test]
fn a_command_is_helped_along_and_sent() {
    let (mut c, mut k) = (client(), Keys::default());
    run(&mut c, &mut k, 60);
    let has = |c: &Client, id| c.game.player.bag.count(id);
    let torches = has(&c, item::TORCH);
    write(&mut c, &mut k, "/");
    write(&mut c, &mut k, "give cop pi");
    assert_eq!(c.line.help.list[0].name, "Copper Pick");
    press(&mut c, &mut k, KeyCode::Tab);
    assert_eq!((c.line.text.as_str(), c.line.help.next), ("/give Copper Pick ", "how many"));
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(!c.line.open);
    run(&mut c, &mut k, 2);
    assert_eq!((has(&c, item::PICK_COPPER), c.line.shown()), (1, 1), "it is there, and one line says so");
    // A mistake stays in the line and says what is wrong. Tab mends it.
    write(&mut c, &mut k, "/");
    write(&mut c, &mut k, "give torhc 10");
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(c.line.open && has(&c, item::TORCH) == torches);
    press(&mut c, &mut k, KeyCode::Tab);
    assert_eq!(c.line.text, "/give Torch ");
    write(&mut c, &mut k, "10");
    press(&mut c, &mut k, KeyCode::Enter);
    run(&mut c, &mut k, 2);
    assert_eq!((c.line.open, has(&c, item::TORCH)), (false, torches + 10));
    // What the world may know better goes off when one insists.
    write(&mut c, &mut k, "/xyzzy");
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(c.line.open);
    press(&mut c, &mut k, KeyCode::Enter);
    assert!(!c.line.open);
    // Chosen with the arrows, Enter means that one.
    c.game.time = 0.3;
    write(&mut c, &mut k, "/");
    write(&mut c, &mut k, "time ");
    for _ in 0..3 {
        press(&mut c, &mut k, KeyCode::ArrowDown);
    }
    press(&mut c, &mut k, KeyCode::ArrowUp);
    assert_eq!(c.line.help.list[c.line.pick].name, "Dusk");
    press(&mut c, &mut k, KeyCode::ArrowDown);
    press(&mut c, &mut k, KeyCode::Enter);
    run(&mut c, &mut k, 2);
    assert!(!c.line.open && c.game.is_night());
    // Up brings back what was sent, the last first, and down leads back to where one was.
    press(&mut c, &mut k, KeyCode::Enter);
    let mut seen = vec![];
    for _ in 0..5 {
        press(&mut c, &mut k, KeyCode::ArrowUp);
        seen.push(c.line.text.clone());
    }
    let first = "/give Copper Pick";
    assert_eq!(seen, ["/time Night", "/xyzzy", "/give Torch 10", first, first]);
    for _ in 0..4 {
        press(&mut c, &mut k, KeyCode::ArrowDown);
    }
    assert!(c.line.open && c.line.text.is_empty());
}

#[test]
fn the_caret_goes_where_it_is_led() {
    let (mut c, mut k) = (client(), Keys::default());
    run(&mut c, &mut k, 30);
    press(&mut c, &mut k, KeyCode::Enter);
    write(&mut c, &mut k, "one three");
    for _ in 0..5 {
        press(&mut c, &mut k, KeyCode::ArrowLeft);
    }
    write(&mut c, &mut k, "two ");
    assert_eq!(c.line.text, "one two three");
    press(&mut c, &mut k, KeyCode::Home);
    press(&mut c, &mut k, KeyCode::Delete);
    write(&mut c, &mut k, "O");
    press(&mut c, &mut k, KeyCode::End);
    press(&mut c, &mut k, KeyCode::Backspace);
    // Held down, a key strikes again and again.
    k.again.push(KeyCode::Backspace);
    run(&mut c, &mut k, 1);
    assert_eq!((c.line.text.as_str(), c.line.caret), ("One two thr", 11));
    k.held.insert(KeyCode::AltLeft);
    press(&mut c, &mut k, KeyCode::ArrowLeft);
    assert_eq!(c.line.caret, 8);
    press(&mut c, &mut k, KeyCode::Backspace);
    assert_eq!((c.line.text.as_str(), c.line.caret), ("One thr", 4));
    press(&mut c, &mut k, KeyCode::ArrowRight);
    assert_eq!(c.line.caret, 7);
    k.held.clear();
    write(&mut c, &mut k, &"é".repeat(300));
    assert_eq!(c.line.text.chars().count(), crate::sim::talk::SAY_MAX);
    run(&mut c, &mut k, 1);
}

/// Nothing that was said is there for good, whatever goes on meanwhile.
#[test]
fn words_leave_the_screen_by_themselves() {
    let long = "There is silver below the old shaft and it is a very long way down, so bring rope, food and two torches.";
    let most = ((9.0 + 0.5) / DT) as usize;
    let quiet = |c: &mut Client, k: &mut Keys| {
        run(c, k, 2);
        assert_eq!(c.line.shown(), 0);
    };
    for what in ["play", "pause", "pack", "map", "window", "line"] {
        let (mut c, mut k) = (client(), Keys::default());
        run(&mut c, &mut k, 30);
        assert_eq!(c.line.shown(), 0, "nothing is there while one plays");
        for (n, t) in [("Ada", long), ("Bram", "Coming!"), ("Ada", long)] {
            says(&mut c, n, t);
        }
        run(&mut c, &mut k, 3);
        assert_eq!(c.line.shown(), 3, "{what}");
        let mut win = WIN;
        match what {
            "pause" => c.menus.push(Menu::Pause),
            "pack" => c.panels.show(Screen::Pack),
            "map" => c.panels.show(Screen::Map),
            "window" => win = vec2(2560.0, 1440.0),
            "line" => c.line.open(""),
            _ => {}
        }
        for _ in 0..most {
            c.update(DT, &k, win);
        }
        assert_eq!(c.line.shown(), if what == "line" { 3 } else { 0 }, "{what}");
        c.menus.clear();
        c.panels.open = None;
        c.line.shut();
        run(&mut c, &mut k, 12);
        quiet(&mut c, &mut k);
        // Short words do not stay as long, and never less than one needs.
        says(&mut c, "Ada", "hi");
        run(&mut c, &mut k, (3.9 / DT) as usize);
        assert_eq!(c.line.shown(), 1);
        run(&mut c, &mut k, (0.7 / DT) as usize);
        quiet(&mut c, &mut k);
    }
}

#[test]
fn at_most_four_lines_and_one_answer_at_a_time() {
    let (mut c, mut k) = (client(), Keys::default());
    run(&mut c, &mut k, 30);
    for i in 0..15 {
        says(&mut c, "Ada", &format!("line {i}"));
        run(&mut c, &mut k, 1);
    }
    run(&mut c, &mut k, 40);
    assert_eq!(c.line.shown(), 4);
    c.line.open("");
    run(&mut c, &mut k, 20);
    assert_eq!(c.line.shown(), 12, "with the line open one sees the last twelve");
    c.line.shut();
    run(&mut c, &mut k, 700);
    for _ in 0..5 {
        c.game.command(Cmd::Say("/where".into()));
        run(&mut c, &mut k, 20);
        assert_eq!(c.line.shown(), 1, "an answer takes the place of the one before");
    }
    // Another world knows nothing of it.
    c.enter(Game::new(8), None);
    c.line.open("");
    run(&mut c, &mut k, 20);
    assert_eq!(c.line.shown(), 0);
}

#[test]
fn the_list_of_worlds_says_that_commands_were_used() {
    let mut c = client();
    let line = |c: &mut Client, typed: &str| {
        c.game.command(Cmd::Say(typed.into()));
        SlotInfo::line(crate::ui::lang::Lang::ENGLISH, c.game.day, c.game.kin.len(), 0, c.game.ext.talk.used)
    };
    for harmless in ["Hello!", "/where", "/help give", "/give nothing at all"] {
        assert!(!line(&mut c, harmless).contains("ommand"), "{harmless}");
    }
    assert!(line(&mut c, "/give torch").ends_with("0 of 5 seals  ·  Commands used"));
}
