//! Saves from before rooms and renown still load and play.
//!
//! `tests/saves/v3_songs.cav` was written by the build just before songs were taken out, with a
//! song kept in heart, deeds and goals. More files can be tried by listing them in
//! `CAVARIA_OLD_SAVES`, separated by colons.
use cavaria::sim::body::DT;
use cavaria::sim::game::Game;
use cavaria::sim::player::Input;
use cavaria::sim::save;

fn plays_two_days(name: &str, mut g: Game) {
    let kin = g.kin.len();
    let day = g.day;
    let start = std::time::Instant::now();
    let mut t = 0.0;
    while g.day < day + 2 && t < 3.0 * 1200.0 {
        g.step(&Input::default());
        g.fx.clear();
        t += DT;
    }
    println!(
        "{name}: day {} -> {}, {kin} -> {} Kin, renown {} in {:.1}s",
        day,
        g.day,
        g.kin.len(),
        g.ext.renown.level,
        start.elapsed().as_secs_f32()
    );
    assert!(g.day >= day + 2, "{name}: two days pass");
    assert!(g.ext.renown.primed, "{name}: renown looked at its goals");
    assert!(!g.kin.is_empty(), "{name}: the Kin live on");
    // It saves and loads again in the new shape.
    let again = save::decode(&save::encode(&g)).expect("reads back");
    let (a, b) = (&again.ext.renown, &g.ext.renown);
    assert_eq!(
        (&a.done, a.points, a.level, &a.perks, &a.offer),
        (&b.done, b.points, b.level, &b.perks, &b.offer)
    );
}

#[test]
fn a_save_with_songs_loads_and_plays_two_days() {
    let g = save::decode(include_bytes!("saves/v3_songs.cav")).expect("the old save reads");
    assert!(!g.lost.is_empty(), "the old song is kept, unread");
    plays_two_days("v3_songs", g);
}

#[test]
fn other_old_saves_load_and_play() {
    let Some(list) = std::env::var_os("CAVARIA_OLD_SAVES") else { return };
    for p in std::env::split_paths(&list) {
        let bytes = std::fs::read(&p).expect("readable");
        let g = save::decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
        plays_two_days(&p.display().to_string(), g);
    }
}
