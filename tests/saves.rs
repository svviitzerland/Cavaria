#![cfg(feature = "client")]
//! Creating, leaving and returning to a world through the real client and real files.
use cavaria::audio::Audio;
use cavaria::client::{Client, Keys};
use cavaria::sim::body::DT;
use cavaria::sim::game::{Cmd, Fx, Game};
use cavaria::sim::save;
use cavaria::sim::songs::DeedKind;
use cavaria::ui::menu::{Menu, Settings};
use glam::vec2;
use winit::keyboard::KeyCode;

fn click(c: &mut Client, k: &mut Keys, x: f32, y: f32) {
    k.mouse = vec2(x, y);
    (k.left, k.left_hit) = (true, true);
    c.update(DT, k, vec2(1280.0, 720.0));
    k.left = false;
    k.end_frame();
}

#[test]
fn a_world_survives_leaving_and_returning() {
    let dir = std::env::temp_dir().join(format!("cavaria-test-{}", std::process::id()));
    // SAFETY: this is the only test in this process and no threads are running yet.
    // SAFETY: set once, before any thread of this test binary reads the environment.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("CAVARIA_DATA", &dir);
    }
    let win = vec2(1280.0, 720.0);
    let mut c = Client::new(Audio::recorder(), Settings::load());
    let mut k = Keys::default();
    c.enter(Game::new(5, None), Some(1));
    k.held.insert(KeyCode::KeyD);
    for _ in 0..120 {
        c.update(DT, &k, win);
    }
    k.held.clear();
    let (pos, kin) = (c.game.player.body.pos, c.game.kin.len());
    // Opening the pause menu saves.
    k.hit.push(KeyCode::Escape);
    c.update(DT, &k, win);
    k.end_frame();
    assert!(save::slot(1).exists());

    let g = save::load(&save::slot(1)).expect("readable");
    assert!(g.player.body.pos.distance(pos) < 1.0);
    assert_eq!(g.kin.len(), kin);

    c.settings.music = 0.25;
    c.settings.save();
    assert_eq!(Settings::load().music, 0.25);

    // The story ends: pick a song with the mouse, write the saga, and quit.
    k.held.clear();
    c.menus.clear();
    c.game.record(DeedKind::Depth, "Bo Wick", "", "", 100);
    let id = c.game.deeds.last().expect("a deed").id;
    c.game.command(Cmd::Weave(vec![id]));
    let title = c.game.songs[0].title.clone();
    c.game.ended = true;
    c.game.fx.push(Fx::Ending);
    for _ in 0..60 * 9 {
        c.update(DT, &k, win);
    }
    assert_eq!(c.menus.last(), Some(&Menu::Ending));
    click(&mut c, &mut k, 500.0, 304.0);
    assert_eq!(c.state.carried.as_ref().map(|s| &s.title), Some(&title));
    click(&mut c, &mut k, 640.0, 613.0);
    let saga = dir.join(format!("{}.txt", c.game.world.name.replace(' ', "_")));
    assert!(std::fs::read_to_string(saga).expect("a saga file").contains(&title));
    // Staying must not lose the ending: the pause menu leads back to it.
    click(&mut c, &mut k, 355.0, 613.0);
    assert!(c.menus.is_empty());
    k.hit.push(KeyCode::Escape);
    c.update(DT, &k, win);
    k.end_frame();
    click(&mut c, &mut k, 640.0, (720.0f32 * 0.32).round() + 5.0 * 60.0 + 25.0);
    assert_eq!(c.menus.last(), Some(&Menu::Ending));
    drop(c);

    // A fresh launch still has the song, and a new world takes it exactly once.
    let mut c = Client::new(Audio::recorder(), Settings::load());
    assert_eq!(c.state.carried.as_ref().map(|s| &s.title), Some(&title));
    c.state.slot = 3;
    c.menus.push(Menu::NewWorld);
    click(&mut c, &mut k, 520.0, 0.0);
    let begin = (200..720).step_by(20).any(|y| {
        click(&mut c, &mut k, 500.0, y as f32);
        c.menus.last() == Some(&Menu::Loading)
    });
    assert!(begin, "Create starts making the world");
    // It is made on another thread; the loading screen steps into it when it is ready.
    let start = std::time::Instant::now();
    while !c.menus.is_empty() && start.elapsed().as_secs() < 60 {
        c.update(DT, &k, win);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(c.menus.is_empty(), "the new world opens");
    assert!(c.game.songs.iter().any(|s| s.carried && s.title == title));
    assert!(Client::new(Audio::recorder(), Settings::load()).state.carried.is_none());
    assert!(save::load(&save::slot(3)).expect("readable").songs[0].carried);

    // A damaged file is reported, never loaded.
    std::fs::write(save::slot(2), b"CAVRgarbage").expect("write");
    assert!(save::load(&save::slot(2)).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
