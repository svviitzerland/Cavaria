#![cfg(feature = "client")]
//! A world saved by a later version cannot be opened. It is shown with a plain message, never
//! loaded, overwritten or deleted, and a new world can still be made in a free slot.
use cavaria::audio::Audio;
use cavaria::client::{Client, Keys};
use cavaria::sim::body::DT;
use cavaria::sim::save;
use cavaria::ui::menu::{Menu, Settings};
use glam::vec2;

fn click(c: &mut Client, k: &mut Keys, x: f32, y: f32) {
    k.mouse = vec2(x, y);
    (k.left, k.left_hit) = (true, true);
    c.update(DT, k, vec2(1280.0, 720.0));
    k.left = false;
    k.end_frame();
}

#[test]
fn a_newer_world_is_kept_and_another_goes_beside_it() {
    let dir = std::env::temp_dir().join(format!("cavaria-newer-world-{}", std::process::id()));
    // SAFETY: set once, before any thread of this test binary reads the environment.
    #[allow(unsafe_code)]
    unsafe {
        std::env::set_var("CAVARIA_DATA", &dir);
    }
    // The header of a save from a later version, then bytes this build cannot read.
    let mut later = b"CAVR".to_vec();
    later.extend(3u16.to_le_bytes());
    later.extend([7; 64]);
    save::write_atomic(&save::slot(0), &later).expect("write");
    assert_eq!(save::load(&save::slot(0)).err().as_deref(), Some(save::NEWER));

    let win = vec2(1280.0, 720.0);
    let mut c = Client::new(Audio::recorder(), Settings::load());
    let mut k = Keys::default();
    let s = c.state.slots[0].clone().expect("the slot is taken");
    assert!(s.broken);
    assert_eq!(s.name, "A newer world");
    assert_eq!(s.detail, save::NEWER);
    assert_eq!(c.state.last(), None, "nothing to continue");
    assert_eq!(c.state.free_slot(), Some(1));

    // Clicking that world does nothing; the empty slot below it starts a new one.
    c.menus = vec![Menu::Title, Menu::Worlds];
    c.update(DT, &k, win);
    click(&mut c, &mut k, 590.0, 212.0);
    assert_eq!(c.menus.last(), Some(&Menu::Worlds), "it does not open");
    click(&mut c, &mut k, 590.0, 302.0);
    assert_eq!(c.menus.last(), Some(&Menu::NewWorld));
    assert_eq!(c.state.slot, 1);
    click(&mut c, &mut k, 520.0, 0.0);
    let begin = (200..720).step_by(20).any(|y| {
        click(&mut c, &mut k, 500.0, y as f32);
        c.menus.last() == Some(&Menu::Loading)
    });
    assert!(begin, "Create starts making the world");
    let start = std::time::Instant::now();
    while !c.menus.is_empty() && start.elapsed().as_secs() < 60 {
        c.update(DT, &k, win);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(c.menus.is_empty(), "the new world opens");
    assert!(save::load(&save::slot(1)).is_ok());
    assert_eq!(std::fs::read(save::slot(0)).expect("still there"), later, "it is untouched");
    let _ = std::fs::remove_dir_all(dir);
}
