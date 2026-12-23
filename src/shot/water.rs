//! Open water on a day of the year: `cavaria shot water:<kind>:<day> out.png 7 1280x720`. Kinds are
//! pond, lake, river, spring, sea and fens. Day 9 is high summer, day 21 the depth of winter.
use super::{Studio, go_climate};
use crate::sim::game::Game;
use crate::sim::player::Input;
use glam::vec2;

pub fn stage(spec: &str, g: &mut Game, s: &mut Studio) {
    let (kind, day) = spec.split_once(':').unwrap_or((spec, "9"));
    let home = g.world.hearth.0;
    let all = g.world.waters_near(home - 20_000, home + 20_000).into_iter();
    let near =
        all.filter(|k| format!("{:?}", k.kind).eq_ignore_ascii_case(kind)).min_by_key(|k| (k.x - home).abs());
    // The west end of the water, the bank beside it, and how far its middle is.
    let (x, y, half) = if let Some(k) = near {
        (k.x - k.half, k.level - 1, k.half)
    } else {
        go_climate(g, s, 5);
        let me = g.player.body.tile().0;
        let top = |x: i32| g.world.surface_at(x);
        let x = (me..me + 150).find(|x| g.world.liquid(*x, top(*x) - 1).0 > 0).unwrap_or(me);
        (x, top(x - 2), 6)
    };
    g.player.teleport(vec2(x as f32 - 1.5, y as f32));
    g.keep_world();
    g.set_date(day.parse().unwrap_or(9.0) + 0.3);
    s.cam.pos = g.player.body.center();
    s.run(g, 3.0, &Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() });
    // The whole of it, not only the bank somebody stands on.
    s.cam.pos.x = ((x + half) as f32).min(s.cam.pos.x + 22.0);
}
