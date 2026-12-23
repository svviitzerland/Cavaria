//! The film of the game holds together: its beats, its cuts and the spot of its walker.
use super::script::{Deed, Script, Set, Thing, gone, pace};
use super::{Play, set};
use crate::gfx::camera::Camera;
use crate::sim::db::tile_def;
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
    assert_eq!(bars, [1, 3, 8, 11, 12, 14, 16, 17, 21, 23, 25, 27]);
    assert_eq!(f.begins(f.takes.len()), 28.0 * 4.0);
}

/// Every picture the film asks for is there, and every letter of it has a colour.
#[test]
fn the_small_pictures_of_the_film_can_be_drawn() {
    let album =
        Script::pictures(include_str!("../../../assets/film/art.ron")).expect("the pictures can be read");
    for (name, art) in &album.art {
        let wide = art.rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
        assert!(art.rows.iter().all(|r| r.chars().count() == wide), "{name} has rows of one length");
        let odd = art.rows.iter().flat_map(|r| r.chars()).find(|c| *c != '.' && !album.ink.contains_key(c));
        assert_eq!(odd, None, "a letter without a colour in {name}");
    }
    for t in &walk().takes {
        for thing in &t.things {
            if let Thing::Pic { art, .. } = thing {
                let gone = art.iter().find(|a| !album.art.contains_key(*a));
                assert_eq!(gone, None, "a picture that {} asks for", t.name);
            }
        }
    }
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

/// Both films last a minute, the upright one no longer than where it is shown allows, and no scene of it begins within a bar.
#[test]
fn the_upright_film_keeps_the_beat_and_ends_in_time() {
    let f = walk().upright().expect("every cut has its take");
    assert!(f.begins(f.takes.len()) * f.beat() < 60.0);
    assert_eq!(f.begins(f.takes.len()), walk().begins(walk().takes.len()));
    for n in f.scenes() {
        let first = f.takes.iter().position(|t| t.scene == n).expect("a take");
        assert_eq!(f.begins(first) % f.bar as f32, 0.0, "scene {n}");
        assert!(!matches!(f.takes[first].set, Set::On), "scene {n} has a place of its own");
    }
}

/// Every cut falls on a step: the walker stands on the same spot before and after it, with the same foot in front.
#[test]
fn the_walker_stays_on_their_spot_over_every_cut() {
    for size in [(1280, 720), (1920, 1080), (1080, 1920)] {
        let f = if size.1 > size.0 { walk().upright().expect("a film") } else { walk() };
        let win = vec2(size.0 as f32, size.1 as f32);
        let line = vec2(win.x * 0.5, win.y * f.feet);
        let mut place = set::Place { g: Game::new(1), x: 40.0, floor: 60, zero: 40, houses: vec![] };
        for (i, t) in f.takes.iter().enumerate() {
            let play = Play::new(&f, i, place);
            for beat in [0.0, t.beats * 0.5, t.beats].map(|b| t.start + b) {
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

/// A face that looks out of the picture is something rare: with the match, and in the air before the fall.
#[test]
fn the_walker_looks_at_us_in_two_places_only() {
    let f = walk();
    let looks = |t: &&super::script::Take| t.acts.iter().any(|c| matches!(c.d, Deed::Us(_)));
    let mut at: Vec<u32> = f.takes.iter().filter(looks).map(|t| t.scene).collect();
    at.dedup();
    assert_eq!(at, [1, 6]);
}

/// The ground of a walk through a wood: no hollow, no seam and no step in it, no leaves without a tree over it, nothing built.
#[test]
fn a_walk_through_a_wood_has_calm_ground_as_far_as_one_sees() {
    for (what, seed) in [
        (Set::Wood { climate: 0, nth: 1, wide: 40, back: 26 }, 7),
        (Set::Wood { climate: 1, nth: 0, wide: 30, back: 26 }, 7),
        (Set::Blossom { nth: 0, wide: 40 }, 7),
    ] {
        let p = set::build(&what, seed);
        let (w, from) = (&p.g.world, p.x as i32);
        for x in from - 26..from + 56 {
            assert_eq!(w.surface_at(x), p.floor, "{x}");
            for down in 0..14 {
                let d = tile_def(w.get(x, p.floor + down));
                assert!(d.solid && !d.ore, "{} at {x}, {down} down", d.name);
            }
            for up in 1..12 {
                assert_eq!(w.wall(x, p.floor - up), 0, "a wall at {x}, {up} up");
            }
        }
    }
}
