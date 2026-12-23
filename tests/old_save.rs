//! A world saved by the released v0.1.0 opens, keeps everyone in it, and lives on with bodies,
//! moods and scenes it never had.
use cavaria::sim::body::DT;
use cavaria::sim::game::{DAY_SECS, Game};
use cavaria::sim::player::Input;
use cavaria::sim::save;

fn open() -> Game {
    save::decode(include_bytes!("fixtures/v0.1.0-two-seals.cav")).expect("a v0.1.0 world opens")
}

#[test]
fn a_released_world_opens_and_plays_on() {
    let mut g = open();
    assert_eq!((g.day, g.kin.len()), (3, 2));
    assert!(g.ext.life.own.is_empty() && g.ext.life.stones.is_empty(), "nothing of life was in it");
    // A whole day. Two people with a spring to live through have no time to play every hour of it.
    for _ in 0..(DAY_SECS / DT) as u32 {
        g.step(&Input::default());
        g.fx.clear();
    }
    assert!(!g.ext.life.own.is_empty(), "bodies have begun to change");
    assert!(g.ext.life.stage.shown > 0, "and they have been seen at something");
    let b = g.build_of(&g.kin[0]);
    assert!(b.strength > 0.5 && b.strength < 1.7);
    // What it has become is saved and read back whole.
    let again = save::decode(&save::encode(&g)).expect("it saves again");
    assert_eq!(again.ext.life.own.len(), g.ext.life.own.len());
    assert_eq!(again.ext.life.stage.shown, g.ext.life.stage.shown);
    assert_eq!(again.kin.len(), g.kin.len());
}
