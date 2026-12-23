//! Fishing frame by frame. `life:rod:<n>` is the rod from carrying it to a tight line, `life:mood:<name>` one
//! mood of a hooked fish from just before it to its end, and `life:fish:<n>` a whole fight, played by someone
//! who reads the fish. `life:told:<n>` is the same with the words of the first fights, and in `life:both:<n>`
//! another player fishes beside them. A last word changes the place, as in `life:mood:run:night`: `night`, `ice`, `lava`, or `glow` for a cave.
use super::{set, step};
use crate::shot::Studio;
use crate::sim::db::{item, tile};
use crate::sim::fishing::{Fight, Mood, data};
use crate::sim::game::Game;
use crate::sim::guests::Cast;
use crate::sim::inv::Stack;
use crate::sim::nature::Line;
use crate::sim::player::Input;
use glam::{Vec2, vec2};

/// The player on the bank of a pond, a rod in hand and a friend beside them.
fn pond(g: &mut Game, s: &mut Studio, rod: u32, place: &str) -> Vec2 {
    let (x, y) = set(g, s, if place == "glow" { "glow" } else { "surface" });
    if place == "night" {
        g.time = g.night_start() + 0.1;
    }
    for dx in 2..=13 {
        for dy in 1..6 {
            g.world.set(x + dx, y + dy, tile::AIR);
            g.world.set_liquid(x + dx, y + dy, 255, place == "lava");
        }
        g.world.set(x + dx, y + 6, tile::STONE);
        if place == "ice" && dx != 8 {
            g.world.set_liquid(x + dx, y + 1, 0, false);
            g.world.set(x + dx, y + 1, tile::ICE);
        }
    }
    let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
    g.player.teleport(at);
    let id = [item::ROD_WOOD, item::ROD_SILVER, item::ROD_EMBER][rod as usize % 3];
    g.player.bag.0[0] = Some(Stack { id, n: 1 });
    g.player.sel = 0;
    g.kin[0].body.pos = at - vec2(1.6, 0.0);
    at
}

/// What someone does who reads the fish. `k` counts the ticks.
fn answer(f: &Fight, aim: Vec2, k: u32) -> Input {
    let mut i = Input { aim, main: f.ten < 0.8, ..Input::default() };
    match f.mood {
        Mood::Run => i.x = -f32::from(f.side),
        Mood::Jump => i.main = false,
        Mood::Sulk => i.x = if (k / 12).is_multiple_of(2) { 1.0 } else { -1.0 },
        _ => {}
    }
    i
}

pub fn series(
    kind: &str,
    rest: &str,
    g: &mut Game,
    s: &mut Studio,
    shot: &mut dyn FnMut(&mut Game, &mut Studio, Vec2),
) {
    let (rest, place) = rest.split_once(':').unwrap_or((rest, ""));
    let seed: u32 = rest.parse().unwrap_or(1);
    s.fx.life.tips = kind == "told";
    // Only the ember rod holds in lava.
    let at = pond(g, s, if kind == "rod" { seed } else { 1 + u32::from(place == "lava") }, place);
    let focus = at + vec2(4.4, -0.9);
    let aim = at + vec2(7.0, 0.0);
    let cast = Input { aim, main: true, main_hit: true, ..Input::default() };
    let still = Input { aim, ..Input::default() };
    step(g, s, &still, 5);
    if kind == "rod" {
        shot(g, s, focus);
        for x in [-1.0, 1.0] {
            step(g, s, &Input { x, ..still }, 12);
            shot(g, s, focus);
        }
        g.player.teleport(at);
        step(g, s, &still, 20);
    }
    step(g, s, &cast, 1);
    if kind == "rod" {
        for t in [1, 3, 3, 5, 9, 60] {
            step(g, s, &still, t);
            shot(g, s, focus);
        }
        if let Some(l) = &mut g.ext.nature.line {
            l.wait = 0.01;
        }
        step(g, s, &still, 14);
        shot(g, s, focus);
    } else {
        step(g, s, &still, 90);
    }
    let row = if place == "lava" { 4 } else { seed as usize % data().fish.len().min(4) };
    let d = &data().fish[row];
    let Some(line) = &mut g.ext.nature.line else { return shot(g, s, at) };
    let kg = if seed.is_multiple_of(3) { d.giant * 1.2 } else { d.big * 1.3 };
    line.wait = 0.0;
    let mut f = Fight::new(row, kg, 7.0, line.bobber, seed);
    (f.lid, f.under) = (place == "ice", u8::from(place == "ice"));
    if kind == "rod" {
        for ten in [0.2, 0.6, 1.0] {
            (f.mood, f.left, f.ten) = (Mood::Dive, 1.0, ten);
            if let Some(l) = &mut g.ext.nature.line {
                l.fight = Some(f);
            }
            step(g, s, &Input { main: true, ..still }, 2);
            shot(g, s, focus);
        }
        return;
    }
    if let Some(m) = Mood::ALL.iter().find(|m| format!("{m:?}").to_lowercase() == rest) {
        (f.mood, f.next, f.left) = (if *m == Mood::Rest { Mood::Dive } else { Mood::Rest }, *m, 1.1);
    }
    line.fight = Some(f);
    if kind == "both" {
        // With a big one of their own.
        let (who, hook) = (g.kin[0].id, line.bobber - vec2(2.5, 0.0));
        let fight = Some(Fight::new((row + 1) % 4, d.big * 1.6, 7.0, hook, seed + 1));
        let line = Some(Line { bobber: hook, fight, ..*line });
        g.ext.casts = vec![Cast { who, rod: item::ROD_EMBER, line, floats: true }];
    }
    let mut k = 0;
    let every = if kind == "mood" { 12 } else { 55 };
    while let Some(f) = g.ext.nature.line.and_then(|l| l.fight) {
        step(g, s, &answer(&f, aim, k), 1);
        g.guess_casts();
        if k % every == 20 % every {
            shot(g, s, focus);
        }
        k += 1;
        if k > if kind == "mood" { 200 } else { 60 * 40 } {
            return;
        }
    }
    for t in [6, 30, 60] {
        step(g, s, &still, t);
        shot(g, s, focus);
    }
}
