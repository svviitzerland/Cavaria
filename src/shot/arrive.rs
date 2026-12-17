//! Arrivals caught frame by frame: `cavaria shot arrive:<style> out.png 7 1280x720` writes
//! `out-0.png`, `out-1.png`... through one arrival, close up. Styles: hero, roof, guest, pod,
//! cocoon, hop, start.
use super::{Studio, series_path, teleport};
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::sim::arrive::Style;
use crate::sim::db::tile;
use crate::sim::game::Game;
use crate::sim::player::Input;
use crate::sim::save;
use glam::vec2;

/// Frame times, in seconds from the start of the arrival.
const HERO: [f32; 8] = [0.4, 0.48, 0.53, 0.57, 0.7, 0.95, 1.1, 1.3];
/// Under a roof the fall is short.
const ROOF: [f32; 8] = [0.06, 0.14, 0.22, 0.3, 0.45, 0.7, 0.95, 1.1];
const POD: [f32; 8] = [0.2, 0.5, 0.62, 0.85, 1.0, 1.15, 1.3, 1.55];
const COCOON: [f32; 6] = [0.1, 0.3, 0.42, 0.55, 0.75, 1.0];
const HOP: [f32; 4] = [0.05, 0.15, 0.3, 0.4];

pub fn series(style: &str, out: &str, g: &mut Game, s: &mut Studio) {
    g.time = 0.3;
    g.next_tide = 99;
    let (hx, _) = g.world.hearth;
    let x = hx + 8;
    let y = g.world.surface_at(x) - 1;
    teleport(g, s, x, y);
    let still = |g: &Game| Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Input::default() };
    let i = still(g);
    s.run(g, 1.0, &i);
    s.cam.zoom = std::env::var("ARRIVE_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(6.0);
    // A clean-shaven player in a bright shirt: the pose reads better without a big beard.
    if let Some(m) = &mut g.ext.me {
        m.look = (m.look & !(3 << 17) & !(7 << 8)) | (1 << 8);
    }
    let me = g.ext.me.as_ref().map_or(0, |m| m.id);
    let feet = g.player.body.pos;
    // Kin stand off to the side so the newcomer is alone in the frame.
    let park = |g: &mut Game| {
        for k in &mut g.kin {
            k.body.pos = feet + vec2(-14.0, -3.0);
            k.body.was = k.body.pos;
            k.reset_task();
        }
    };
    let mut guest = false;
    if style != "start" {
        park(g);
    }
    let times: &[f32] = match style {
        "hero" => {
            g.arrive(me, Style::Hero);
            &HERO
        }
        "roof" => {
            // A low stone roof five tiles up: the fall starts just under it.
            let (px, py) = (feet.x as i32, feet.y as i32);
            for dx in -6..=6 {
                g.world.set(px + dx, py - 5, tile::GRANITE);
            }
            g.arrive(me, Style::Hero);
            &ROOF
        }
        "guest" => {
            let i = g.add_guest(1);
            let p = &mut g.ext.guests[i].player;
            p.teleport(feet + vec2(3.0, 0.0));
            let id = g.ext.guests[i].me.as_ref().map_or(0, |m| m.id);
            g.arrive(id, Style::Guest);
            guest = true;
            &HERO
        }
        "pod" => {
            let id = g.kin[0].id;
            g.kin[0].body.pos = feet + vec2(3.0, 0.0);
            g.arrive(id, Style::Pod);
            &POD
        }
        "cocoon" => {
            let (cx, cy) = (feet.x as i32 + 3, feet.y as i32 - 1);
            g.free_captive(cx, cy);
            let id = g.kin.last().map_or(0, |k| k.id);
            g.arrive(id, Style::Cocoon);
            &COCOON
        }
        "hop" => {
            g.arrive(me, Style::Hop);
            &HOP
        }
        _ => {
            g.arrive_start(0.0);
            &POD
        }
    };
    s.cam.pos = feet - vec2(-1.5, 2.0) * 6.0 / s.cam.zoom;
    let mut now = 0.0;
    for (n, t) in times.iter().enumerate() {
        let i = still(g);
        s.run(g, t - now, &i);
        now = *t;
        s.cam.pos = feet - vec2(-1.5, 2.0) * 6.0 / s.cam.zoom;
        let path = series_path(out, &n.to_string());
        if guest {
            // The others' screen: guests walk among the Kin.
            let mut v = save::decode(&g.view_as(None, save::encode)).expect("a view loads");
            s.snap(&mut v, &Overlay::default(), &Batch::default(), &path);
        } else {
            s.snap(g, &Overlay::default(), &Batch::default(), &path);
        }
    }
}
