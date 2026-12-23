//! The film of the game holds together: its beats, its cuts and the spot of its walker.
use super::script::{Script, Set, gone, pace};
use super::{Play, set};
use crate::gfx::camera::Camera;
use crate::sim::game::Game;
use glam::{Vec2, vec2};

fn walk() -> Script {
    Script::parse(include_str!("../../../assets/film/walk.ron")).expect("the film can be read")
}

#[test]
fn every_scene_begins_on_the_first_beat_of_its_bar() {
    let f = walk();
    let mut bars = vec![];
    for n in f.scenes() {
        let first = f.takes.iter().position(|t| t.scene == n).expect("a take");
        let beat = f.begins(first);
        assert_eq!(beat % f.bar as f32, 0.0, "scene {n} begins on beat {beat}");
        assert!(!matches!(f.takes[first].set, Set::On), "scene {n} has a place of its own");
        bars.push(beat as u32 / f.bar + 1);
    }
    // The bars the music is written for.
    assert_eq!(bars, [1, 3, 8, 10, 13, 17, 20, 22, 26, 29, 34, 38]);
    assert_eq!(f.begins(f.takes.len()), 39.0 * 4.0);
}

#[test]
fn a_gait_counts_steps_and_tiles_over_its_changes() {
    let gait = [(0.0, 2.0, 1.0), (4.0, 0.0, 0.0), (6.0, 4.0, -1.5)];
    assert_eq!(gone(&gait, 3.0), (6.0, 6.0));
    assert_eq!(gone(&gait, 5.5), (8.0, 8.0));
    assert_eq!(gone(&gait, 7.0), (2.0, 12.0));
    assert_eq!(gone(&gait, -1.0), (-2.0, -2.0));
    assert_eq!(pace(&gait, 6.0), (4.0, -1.5));
}

/// Every cut falls on a step: the walker stands on the same spot before and after it, with the same foot in front.
#[test]
fn the_walker_stays_on_their_spot_over_every_cut() {
    let f = walk();
    for size in [(1280, 720), (1920, 1080), (1080, 1920)] {
        let win = vec2(size.0 as f32, size.1 as f32);
        let line = vec2(win.x * 0.5, win.y * f.feet);
        let mut place = set::Place { g: Game::new(1), x: 40.0, floor: 60 };
        for (i, t) in f.takes.iter().enumerate() {
            let play = Play::new(&f, i, place);
            for beat in [0.0, t.beats * 0.5, t.beats] {
                let mut cam = Camera::new(Vec2::ZERO);
                play.aim(&mut cam, size, beat);
                let at = cam.to_screen(play.held(beat), win);
                assert!(
                    !t.pan.is_empty() || at.distance(line) <= 2.0,
                    "{} at {beat}: {at}, not {line}",
                    t.name
                );
            }
            let steps = f.steps(i) * 2.0;
            assert!((steps - steps.round()).abs() < 1e-3, "{} begins between two steps", t.name);
            place = play.done();
        }
    }
}
