//! The moments of the year (gfx/moments.rs) as strips of pictures, some seconds apart.
use super::{Studio, go_climate, grove, series_path, teleport};
use crate::gfx::flora::kinds;
use crate::gfx::moments::Moment;
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::gfx::year::Looks;
use crate::sim::db::creature;
use crate::sim::game::Game;
use crate::sim::player::Input;
use glam::vec2;

/// Its name, the land, the day with its hour, and the seconds from one picture to the next.
const STRIPS: [(&str, u8, f32, f32); 7] = [
    ("blossom", 0, 3.30, 1.2),
    ("leaves", 0, 15.32, 1.2),
    ("fireflies", 0, 9.79, 0.8),
    ("heat", 3, 9.30, 0.25),
    ("blizzard", 0, 21.32, 7.0),
    ("lights", 1, 18.83, 4.0),
    // A blizzard that comes up on such a night.
    ("whiteout", 1, 18.83, 4.0),
];

/// Those who change their coat, and a wolf from the snowfields, side by side in the green woods: three of autumn, two of
/// winter, the last one by night, and one of the thaw.
fn coats(out: &str, g: &mut Game, s: &mut Studio) {
    go_climate(g, s, 0);
    g.kin.clear();
    s.cam.zoom = 4.0;
    for (k, day) in [12.3, 17.3, 18.3, 21.3, 21.83, 23.3].into_iter().enumerate() {
        g.set_date(day);
        g.mobs.clear();
        let row = ["hare", "hare", "hare", "woolback", "woolback", "heathfox", "cragram", "frostwolf"];
        for (i, name) in row.iter().enumerate() {
            // Four on each side of whoever looks at them.
            let x = g.player.body.pos.x + (i as f32 - 3.5) * 1.7 + if i < 4 { -0.7 } else { 0.7 };
            g.spawn_mob(creature(name), vec2(x, g.world.surface_at(x as i32) as f32), false);
        }
        s.run(g, 0.05, &Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() });
        s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, &format!("{k}")));
    }
}

/// `moment:<name>`: six pictures of it, or of the coats of the year.
pub fn series(name: &str, out: &str, g: &mut Game, s: &mut Studio) {
    if name == "coats" {
        coats(out, g, s);
        return;
    }
    let Some(&(_, land, day, secs)) = STRIPS.iter().find(|m| m.0 == name) else {
        println!("moments: coats, {}", STRIPS.map(|m| m.0).join(", "));
        return;
    };
    g.set_date(day);
    if !go_climate(g, s, land) {
        return;
    }
    let sky = |g: &mut Game, sky: u8| (g.ext.nature.sky, g.ext.nature.spell) = (sky, 900.0);
    sky(g, 0);
    g.ext.nature.weather = crate::sim::nature::Weather::default();
    match name {
        "blossom" => {
            // A row of trees on level ground, where the nearest grove of cherries grows.
            let (x, seed) = (g.player.body.pos.x as i32, g.world.seed);
            let white = |x: i32| kinds::blossom(seed, x, g.world.climate_at(x)).is_some();
            let much = |x: i32| (x - 14..x + 14).filter(|x| white(*x)).count();
            let near = (0..4000).step_by(4).flat_map(|d| [x + d, x - d]);
            let Some((x, land)) = near.map(|x| (x, g.world.climate_at(x))).find(|(x, _)| much(*x) > 18)
            else {
                return;
            };
            println!("{} tiles away, in land {land}", x - g.player.body.pos.x as i32);
            teleport(g, s, x, g.world.surface_at(x));
            g.keep_world();
            let y = grove::level(g, x, 41);
            teleport(g, s, x, y - 1);
        }
        "lights" | "whiteout" => {
            // The first night from here on that has them.
            for day in 18..60 {
                g.set_date(day as f32 + 0.83);
                if Moment::at(g, &Looks::of(g), g.player.body.pos.x as i32).lights > 0.6 {
                    println!("day {day}");
                    break;
                }
            }
        }
        "leaves" => {
            let x = g.player.body.pos.x as i32;
            let y = grove::level(g, x, 43);
            teleport(g, s, x, y - 1);
        }
        _ => {}
    }
    let storm = matches!(name, "blizzard" | "whiteout");
    if storm {
        sky(g, 2);
    }
    let idle = |g: &Game| Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    let i = idle(g);
    // What drifts and what glows needs a while until there is as much of it as there ever is.
    let first = if storm { 1.0 } else { 14.0 };
    s.run(g, 0.5, &i);
    s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, "0"));
    s.run(g, first, &i);
    for k in 0..6 {
        let i = idle(g);
        if storm && k == 5 {
            sky(g, 0);
        }
        s.run(g, secs, &i);
        s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, &format!("{k}")));
        let m = Moment::at(g, &Looks::of(g), g.player.body.pos.x as i32);
        println!("{k}: {m:.2?}, rain {:.2}", g.ext.nature.weather.rain);
    }
}
