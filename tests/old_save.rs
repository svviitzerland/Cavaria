//! A world saved by the released v0.1.0 opens, keeps everyone in it, and lives on with bodies,
//! moods and scenes it never had.
use cavaria::sim::body::DT;
use cavaria::sim::game::{Cmd, DAY_SECS, Fx, Game};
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

/// Commands and talk are newer than the world: it takes them, and keeps the mark they leave.
#[test]
fn a_released_world_takes_a_command() {
    let mut g = open();
    assert!(!g.ext.talk.used, "nobody could use one then");
    let say = |g: &mut Game, line: &str| {
        g.fx.clear();
        g.command(Cmd::Say(line.into()));
        let answer = g.fx.iter().find_map(|f| match f {
            Fx::Said { text, .. } => Some(text.clone()),
            Fx::Answer { text, ok: true } => Some(text.clone()),
            _ => None,
        });
        g.step(&Input::default());
        answer.unwrap_or_else(|| panic!("{line}"))
    };
    assert_eq!(say(&mut g, "Hello?"), "Hello?");
    assert!(say(&mut g, "/where").contains("Day 3, "));
    assert_eq!(say(&mut g, "/give copper pick"), "1 Copper Pick for you.");
    assert!(say(&mut g, "/season winter").starts_with("It is winter, day "));
    assert!(say(&mut g, "/time night").starts_with("It is night, day "));
    assert!(say(&mut g, "/go down 60").starts_with("You are "));
    assert!(say(&mut g, "/kin 1").ends_with(" joined the Kin."));
    assert_eq!(say(&mut g, "/go home"), "You are at home.");
    let again = save::decode(&save::encode(&g)).expect("it saves again");
    assert!(again.ext.talk.used && again.kin.len() == g.kin.len());
}
