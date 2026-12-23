//! Rows of trees on level ground, to look at how they grow: `grove:<land>`, or all lands in turn. With `:wind` or `:calm`
//! behind it, eight moments of a second follow.
use super::{Studio, go_climate, series_path, teleport};
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::sim::db::tile;
use crate::sim::game::Game;
use crate::sim::player::Input;
use crate::sim::rng::Rng;
use crate::sim::worldgen::grow_tree;
use glam::vec2;

pub fn series(which: &str, out: &str, g: &mut Game, s: &mut Studio) {
    let (which, wind) = which.split_once(':').unwrap_or((which, ""));
    let one: Option<u8> = which.parse().ok();
    for land in (0..8u8).filter(|c| one.is_none_or(|o| o == *c)) {
        if !go_climate(g, s, land) {
            continue;
        }
        let x0 = g.player.body.pos.x as i32;
        let y = level(g, x0, u64::from(land) + 40);
        g.time = 0.3;
        teleport(g, s, x0, y - 1);
        let still = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
        s.run(g, 1.0, &still);
        s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, &format!("land{land}")));
        // Eight moments of a second.
        for k in 0..if wind.is_empty() { 0 } else { 8 } {
            let blow = if wind == "calm" { 0.0 } else { 0.9 };
            (g.ext.nature.weather.wind, g.ext.nature.wind_to) = (blow, blow);
            s.run(g, if k == 0 { 9.0 } else { 0.13 }, &still);
            s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, &format!("{wind}{k}")));
        }
    }
}

/// Level ground with a row of trees on it, on the highest place around, so that there is nothing but sky behind.
/// Returns its row.
pub fn level(g: &mut Game, x0: i32, seed: u64) -> i32 {
    let ground = g.world.get(x0, g.world.surface_at(x0));
    let y = (x0 - 42..=x0 + 42).map(|x| g.world.surface_at(x)).min().unwrap_or(0);
    for x in x0 - 42..=x0 + 42 {
        for up in 1..24 {
            g.world.put(x, y - up, tile::AIR);
            g.world.put_wall(x, y - up, tile::AIR);
        }
        for down in 0..12 {
            g.world.put(x, y + down, if down == 0 { ground } else { tile::DIRT });
        }
    }
    let mut r = Rng::new(seed);
    let mut x = x0 - 36;
    while x < x0 + 37 {
        if (x - x0).abs() > 2 {
            grow_tree(&mut g.world, x, y - 1, r.int(5, 11));
        }
        x += r.int(4, 8);
    }
    y
}
