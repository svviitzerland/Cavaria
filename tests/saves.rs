//! Creating, leaving and returning to a world through the real client and real files.
use cavaria::audio::Audio;
use cavaria::client::{Client, Keys};
use cavaria::sim::body::DT;
use cavaria::sim::game::Game;
use cavaria::sim::save;
use cavaria::ui::menu::Settings;
use glam::vec2;
use winit::keyboard::KeyCode;

#[test]
fn a_world_survives_leaving_and_returning() {
    let dir = std::env::temp_dir().join(format!("cavaria-test-{}", std::process::id()));
    // SAFETY: this is the only test in this process and no threads are running yet.
    unsafe { std::env::set_var("CAVARIA_DATA", &dir) };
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

    // A damaged file is reported, never loaded.
    std::fs::write(save::slot(2), b"CAVRgarbage").expect("write");
    assert!(save::load(&save::slot(2)).is_err());
    let _ = std::fs::remove_dir_all(dir);
}
