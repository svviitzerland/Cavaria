//! Open water on a day of the year: `cavaria shot water:<kind>:<day> out.png 7 1280x720`. Kinds are
//! pond, lake, river, spring, sea and fens. Day 9 is high summer, day 21 the depth of winter.
//!
//! And its ice frame by frame, `ice:<what>` writes `out-0.png`, `out-1.png`...: grow, thaw, crack, hole, line, snag, cut, bore, fire.
//! `ICE_ZOOM` sets another zoom than 4.
use super::{Studio, go_climate, series_path};
use crate::gfx::renderer::Batch;
use crate::gfx::scene::Overlay;
use crate::sim::body::DT;
use crate::sim::db::{ItemId, item, tile};
use crate::sim::fishing::{Fight, Mood, data};
use crate::sim::game::Game;
use crate::sim::ice::is_ice;
use crate::sim::inv::Stack;
use crate::sim::nature::Line;
use crate::sim::player::Input;
use crate::sim::waters::Water;
use glam::{Vec2, vec2};

fn nearest(g: &Game, kind: &str) -> Option<Water> {
    let home = g.world.hearth.0;
    let all = g.world.waters_near(home - 20_000, home + 20_000).into_iter();
    all.filter(|k| format!("{:?}", k.kind).eq_ignore_ascii_case(kind)).min_by_key(|k| (k.x - home).abs())
}

pub fn stage(spec: &str, g: &mut Game, s: &mut Studio) {
    let (kind, day) = spec.split_once(':').unwrap_or((spec, "9"));
    // The west end of the water, the bank beside it, and how far its middle is.
    let (x, y, half) = if let Some(k) = nearest(g, kind) {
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

/// Runs `n` ticks, with a look at the ice now and then: what is drawn of it follows the game from picture to picture.
fn ticks(g: &mut Game, s: &mut Studio, n: usize, i: &Input) {
    for from in (0..n).step_by(6) {
        let some = (n - from).min(6) as f32;
        s.run(g, DT * (some + 0.01), i);
        let (win, at) = (vec2(s.size.0 as f32, s.size.1 as f32), g.player.body.pos);
        s.frame.build(g, &s.atlas, &mut s.cam, &s.fx, &Overlay::default(), win, at, DT * some);
    }
}

/// The pond near home through something that happens to its ice.
pub fn series(what: &str, out: &str, g: &mut Game, s: &mut Studio) {
    let Some(k) = nearest(g, "pond") else { return };
    s.cam.zoom = std::env::var("ICE_ZOOM").ok().and_then(|z| z.parse().ok()).unwrap_or(4.0);
    g.kin.clear();
    let bank = vec2((k.x - k.half - 2) as f32 + 0.5, (k.level - 1) as f32);
    let mid = vec2(k.x as f32 + 0.5, k.level as f32);
    g.player.teleport(bank);
    g.keep_world();
    let mut n = 0;
    let mut snap = |g: &mut Game, s: &mut Studio, focus: Vec2| {
        (s.cam.pos, g.drops) = (focus, vec![]);
        // Always in the light of a morning, whatever the hour of the ice.
        let hour = std::mem::replace(&mut g.time, 0.3);
        s.snap(g, &Overlay::default(), &Batch::default(), &series_path(out, &n.to_string()));
        g.time = hour;
        n += 1;
    };
    let hold = |g: &mut Game, id: ItemId| {
        g.player.bag.0[0] = Some(Stack { id, n: 1 });
        g.player.sel = 0;
    };
    let cut = |g: &mut Game, x: i32| {
        for y in (k.level..k.level + 4).filter(|y| is_ice(g.world.get(x, *y))).collect::<Vec<_>>() {
            g.break_tile(x, y, 0, true);
        }
    };
    let still = Input { aim: mid, ..Input::default() };
    match what {
        "grow" | "thaw" => {
            // The moments at which so many columns are frozen, and then some days on.
            let all = k.half * 2 + 1;
            let (from, later, counts) = if what == "grow" {
                (17.5, [0.4, 1.0, 1.8, 2.6], [2, 5, 8, 12, all, all])
            } else {
                (23.5, [0.02, 0.04, 0.07, 0.1], [all, all - 1, all - 3, all / 2, 3, 1])
            };
            let frozen =
                |g: &Game| (k.x - k.half..=k.x + k.half).filter(|x| is_ice(g.world.get(*x, k.level))).count();
            let mut t: f32 = from;
            for (f, n) in counts.into_iter().enumerate() {
                g.set_date(t);
                let there = |c: i32| if what == "grow" { c >= n } else { c <= n };
                while t < from + 6.0
                    && (!there(frozen(g) as i32) || f == 5 && what == "thaw" && frozen(g) > 1)
                {
                    t += 0.01;
                    g.set_date(t);
                }
                snap(g, s, mid + vec2(0.0, 0.5));
                t += 0.03;
            }
            for d in later {
                g.set_date(t + d);
                snap(g, s, mid + vec2(0.0, 0.5));
            }
        }
        "crack" => {
            // Stands still on the first skin until it gives way, and gets out again.
            let _ = (1800..2100).map(|t| t as f32 / 100.0).find(|t| {
                g.set_date(*t);
                (k.x - 6..=k.x + 6).all(|x| is_ice(g.world.get(x, k.level)))
            });
            g.player.teleport(mid);
            let out = Input { x: 1.0, up: true, jump: true, ..still.clone() };
            for t in [2, 24, 24, 18, 14, 12, 8, 12, 50, 60] {
                ticks(g, s, t, if t >= 50 { &out } else { &still });
                snap(g, s, mid);
            }
        }
        // A cast that slides on closed ice, an empty hole, and then each fish of the winter at the bait: far, near, and as
        // it bites.
        "line" => {
            g.set_date(21.0);
            hold(g, item::ROD_SILVER);
            let x = k.x - k.half + 4;
            let look = vec2(x as f32 - 1.5, k.level as f32 + 0.8);
            let shut = Input { aim: vec2(x as f32 - 1.5, k.level as f32), ..still };
            ticks(g, s, 30, &shut);
            ticks(g, s, 1, &Input { main: true, main_hit: true, ..shut });
            for n in [16, 14, 60] {
                ticks(g, s, n, &shut);
                snap(g, s, look);
            }
            g.ext.nature.line = None;
            cut(g, x);
            for _ in 0..2 {
                ticks(g, s, 100, &shut);
                snap(g, s, look);
            }
            let there = Input { aim: vec2(x as f32 + 0.5, k.level as f32 + 0.5), ..still };
            ticks(g, s, 1, &Input { main: true, main_hit: true, ..there });
            ticks(g, s, 60, &there);
            let winter = data().fish.iter().enumerate().filter(|f| f.1.ice.is_some());
            for (who, wait) in winter.flat_map(|f| [5.0, 1.6, 0.05].map(|w| (f.0 as u8, w))) {
                if let Some(l) = &mut g.ext.nature.line {
                    (l.who, l.wait) = (Some(who), wait);
                }
                ticks(g, s, 20, &there);
                snap(g, s, look);
            }
        }
        // A big one under the ice: off to a side with the line at the rim, below a hole too small for it, the hole being
        // hewn wider, and out of another hole.
        "snag" => {
            g.set_date(21.0);
            hold(g, item::ROD_SILVER);
            g.player.bag.0[1] = Some(Stack { id: item::PICK_COPPER, n: 1 });
            let x = k.x - k.half + 4;
            let look = vec2(x as f32, k.level as f32 + 0.8);
            cut(g, x);
            let there = Input { aim: vec2(x as f32 + 0.5, k.level as f32 + 0.5), ..still };
            ticks(g, s, 30, &there);
            ticks(g, s, 1, &Input { main: true, main_hit: true, ..there });
            ticks(g, s, 60, &there);
            let Some(l) = g.ext.nature.line else { return };
            let row = data().fish.len() - 1;
            let mut f = Fight::new(row, data().fish[row].big * 1.4, 6.0, l.bobber, 5);
            (f.lid, f.under) =
                (true, (0..4).filter(|d| is_ice(g.world.get(x + 1, k.level + d))).count() as u8);
            let set = |g: &mut Game, f: Fight| g.ext.nature.line = Some(Line { fight: Some(f), ..l });
            for (off, ten, fray) in [(1.5, 0.6, 0.0), (4.6, 0.85, 0.5)] {
                (f.off, f.ten, f.ice.fray, f.mood, f.left) = (off, ten, fray, Mood::Run, 1.5);
                (f.side, f.dist, f.deep) = (1, 6.0, 1.2);
                set(g, f);
                ticks(g, s, 12, &Input { main: true, ..there });
                snap(g, s, look);
            }
            (f.off, f.dist, f.sta, f.mood, f.left) = (0.2, 0.9, 0.2, Mood::Rest, 2.4);
            set(g, f);
            for n in [30, 40, 70, 60, 60] {
                ticks(g, s, n, &Input { alt: n != 30, main: g.tick % 40 < 20, ..there });
                snap(g, s, look);
            }
            cut(g, x + 5);
            (f.off, f.dist, f.sta, f.mood, f.left, f.ten) = (5.0, 6.0, 0.9, Mood::Jump, 0.62, 0.5);
            set(g, f);
            for n in [6, 14, 10] {
                ticks(g, s, n, &there);
                snap(g, s, look);
            }
        }
        "hole" => {
            g.set_date(21.0);
            (k.x - 1..=k.x + 1).for_each(|x| cut(g, x));
            ticks(g, s, 40, &still);
            for d in [0.0, 0.05, 0.09, 0.13, 0.16, 0.19, 0.22, 0.28, 0.45, 1.0] {
                g.set_date(21.0 + d);
                snap(g, s, mid + vec2(0.0, 0.5));
            }
        }
        "cut" | "bore" => {
            g.set_date(21.0);
            hold(g, if what == "cut" { item::PICK_COPPER } else { item::ICE_AUGER });
            g.player.teleport(mid - vec2(1.0, 0.0));
            for f in 0..10 {
                let y = (k.level..k.level + 4).find(|y| is_ice(g.world.get(k.x, *y))).unwrap_or(k.level);
                let hit = Input { main: true, aim: vec2(mid.x, y as f32 + 0.5), ..Input::default() };
                ticks(g, s, if f == 0 { 1 } else { 14 }, &hit);
                snap(g, s, mid);
            }
        }
        "fire" => {
            g.set_date(20.6);
            g.world.set(k.x, k.level - 1, tile::CAMPFIRE);
            for t in [1, 300, 400, 300, 130, 60, 300, 600, 1200, 1800] {
                ticks(g, s, t, &still);
                snap(g, s, mid + vec2(0.0, 0.5));
            }
        }
        _ => snap(g, s, mid),
    }
}
