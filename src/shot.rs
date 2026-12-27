//! Windowless runs: play a scripted scenario and write PNG frames. Used to check the game's look
//! and behaviour automatically: `cavaria shot <scenario> <out.png> [seed] [WxH]`.
use crate::audio::Audio;
use crate::client::{Client, Keys};
use crate::gfx::atlas::Atlas;
use crate::gfx::camera::Camera;
use crate::gfx::fx::Effects;
use crate::gfx::renderer::{Batch, Gpu};
use crate::gfx::scene::{Frame, Overlay};
use crate::gfx::year::Looks;
use crate::sim::body::DT;
use crate::sim::db::{creature, item, tile};
use crate::sim::game::{Cmd, Fx, Game};
use crate::sim::player::Input;
use crate::sim::tales::Tale;
use crate::sim::world::PlaceKind;
use crate::ui::menu::{Menu, Settings, SlotInfo};
use crate::ui::screens::Screen;
use crate::ui::servers::Mode;
use glam::{Vec2, vec2};
use winit::keyboard::KeyCode;

mod anim;
mod arrive;
mod clock;
mod far;
mod film;
mod grove;
mod life;
mod listen;
mod moment;
mod perf;
mod settle;
mod show;
mod talk;
mod water;

pub struct Studio {
    pub gpu: Gpu,
    pub atlas: Atlas,
    pub frame: Frame,
    pub fx: Effects,
    pub cam: Camera,
    pub size: (u32, u32),
}

impl Studio {
    pub fn new(size: (u32, u32)) -> Self {
        let inst = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter =
            pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("a GPU");
        let atlas = Atlas::build();
        let gpu = Gpu::new(&adapter, wgpu::TextureFormat::Rgba8UnormSrgb, &atlas);
        let mut cam = Camera::new(Vec2::ZERO);
        cam.zoom = (size.1 as f32 / 340.0).round().max(1.0);
        let mut frame = Frame::default();
        frame.far.patient = true;
        frame.grove.patient = true;
        Studio { gpu, atlas, frame, fx: Effects::default(), cam, size }
    }
    /// Runs the game for a while with fixed input, feeding effects.
    pub fn run(&mut self, g: &mut Game, secs: f32, input: &Input) {
        for _ in 0..(secs / DT) as usize {
            g.step(input);
            self.fx.ear = Some(g.player.body.center());
            for f in std::mem::take(&mut g.fx) {
                self.fx.handle(&f);
            }
            self.fx.tick(&g.world);
            self.fx.watch(g);
            let (l, m) = (&self.frame.light, crate::gfx::light::MARGIN);
            let view = (l.x + m, l.y + m, l.w - 2 * m, l.h - 2 * m);
            self.fx.weather(&g.world, &g.ext.nature.weather, view);
            if view.2 > 0 && g.tick.is_multiple_of(2) {
                self.fx.ambient(g, view);
            }
            let at = g.player.body.center();
            self.cam.follow(g, at, input.aim - at, DT);
        }
    }
    pub fn snap(&mut self, g: &mut Game, ov: &Overlay, ui: &Batch, path: &str) {
        let win = vec2(self.size.0 as f32, self.size.1 as f32);
        let pos = g.player.body.pos;
        // A first pass with a long step lets slow colour fades settle.
        self.frame.build(g, &self.atlas, &mut self.cam, &self.fx, ov, win, pos, 60.0);
        self.take(g, ov, ui, path);
    }
    /// One frame as the game draws it, a tick after the one before.
    fn take(&mut self, g: &mut Game, ov: &Overlay, ui: &Batch, path: &str) {
        let win = vec2(self.size.0 as f32, self.size.1 as f32);
        let pos = g.player.body.pos;
        let globals = self.frame.build(g, &self.atlas, &mut self.cam, &self.fx, ov, win, pos, DT);
        let t = self.gpu.offscreen(self.size.0, self.size.1);
        let v = t.create_view(&wgpu::TextureViewDescriptor::default());
        let f = &mut self.frame;
        self.gpu.frame(&globals, &mut f.far, &mut f.grove, &f.light.map, [&f.world, &f.glow, ui], &v);
        let px = self.gpu.read(&t);
        write_png(path, &px, self.size);
    }
}

/// A client for pictures and measurements: it saves nothing, makes no sound and waits for the painter.
fn quiet_client() -> Client {
    let lang = std::env::var("CAVARIA_LANG").unwrap_or_default();
    let mut c = Client::new(Audio::recorder(), Settings { lang, ..Settings::default() });
    c.save_enabled = false;
    c.frame.far.patient = true;
    c.state.glimpses.patient = true;
    c.frame.grove.patient = true;
    c
}
fn teleport(g: &mut Game, s: &mut Studio, x: i32, y: i32) {
    g.command(Cmd::Travel(x, y));
    s.cam.pos = g.player.body.center();
}
pub fn to_place(g: &mut Game, s: &mut Studio, kind: PlaceKind, layer: usize) {
    let p = g
        .world
        .places
        .iter()
        .find(|p| p.kind == kind && g.world.layer_index(p.y) == layer)
        .map(|p| (p.x, p.y));
    if let Some((x, y)) = p {
        teleport(g, s, x + 3, y);
    }
}

/// Walks out from the Hearth, east first, to the nearest country of the given climate and stands
/// the player on its surface. Returns false if none was found.
pub fn go_climate(g: &mut Game, s: &mut Studio, climate: u8) -> bool {
    let h = g.world.hearth.0;
    let Some(x) = (0..16_000).step_by(10).flat_map(|d| [h + d, h - d]).find(|&x| {
        // Well inside the country, away from its borders.
        [x - 40, x, x + 40].iter().all(|&x| g.world.climate_at(x) == climate)
            && g.world.waters_near(x - 24, x + 24).is_empty()
    }) else {
        return false;
    };
    g.player.teleport(vec2(x as f32 + 0.5, 0.0));
    g.keep_world();
    // The flattest stretch nearby makes the clearest view.
    let rough =
        |x: i32| (-3..=3).map(|k| (g.world.surface_at(x + k * 5) - g.world.surface_at(x)).abs()).sum::<i32>();
    // Nothing is as flat as a lake, but nobody can stand on one.
    let inside = |x: &i32| {
        let dry = g.world.waters_near(x - 24, x + 24).is_empty();
        dry && [-24, 24].iter().all(|d| g.world.climate_at(x + d) == climate)
    };
    let x = (x - 60..x + 60).step_by(3).filter(inside).min_by_key(|&x| rough(x)).unwrap_or(x);
    let y = g.world.surface_at(x);
    g.player.teleport(vec2(x as f32 + 0.5, y as f32));
    g.keep_world();
    s.cam.pos = g.player.body.center();
    true
}

/// Puts the game into a named situation worth looking at.
pub fn stage(name: &str, g: &mut Game, s: &mut Studio) {
    let aim = |g: &Game, d: Vec2| Input { aim: g.player.body.center() + d, ..Default::default() };
    s.cam.pos = g.player.body.center();
    g.next_tide = 99;
    match name {
        "noon" => {
            g.time = 0.3;
            s.run(g, 3.0, &aim(g, vec2(3.0, 0.0)));
        }
        "morning" => {
            g.time = 0.02;
            s.run(g, 3.0, &aim(g, vec2(3.0, 0.0)));
        }
        "dusk" => {
            g.time = g.night_start() - 0.05;
            s.run(g, 8.0, &aim(g, vec2(3.0, 0.0)));
        }
        "night" => {
            g.time = 0.8;
            s.run(g, 3.0, &aim(g, vec2(3.0, 0.0)));
        }
        "tracks" => {
            // Somebody walks to and fro and comes to rest: with `day=21` their steps show in the snow.
            g.time = 0.3;
            for (x, secs) in [(1.0, 1.6), (-1.0, 0.5), (0.0, 0.8)] {
                s.run(g, secs, &Input { x, ..aim(g, vec2(3.0, 0.0)) });
            }
        }
        "dig" => {
            g.time = 0.3;
            let x = g.world.hearth.0 + 15;
            teleport(g, s, x, g.world.surface_at(x) - 1);
            for _ in 0..60 * 14 {
                let i = Input { main: true, ..aim(g, vec2(0.35, 2.0)) };
                s.run(g, DT * 1.01, &i);
            }
            for dy in [0, 6, 12] {
                let (px, py) = g.player.body.tile();
                if g.world.get(px, py - dy) == tile::AIR {
                    g.world.set(px, py - dy, tile::TORCH);
                }
            }
            for _ in 0..20 {
                let i = Input { main: true, ..aim(g, vec2(2.0, 0.3)) };
                s.run(g, DT * 1.01, &i);
            }
        }
        // A guest's own screen, through a real server step and client (`net::loopback`), with
        // 100 ms of lag each way: digging with a pick, caught mid-blow. The pick stays its size,
        // the block cracks, and the spark flies as on a player's screen alone.
        "guest_dig" => {
            use crate::net::loopback::Loopback;
            let mut l = Loopback::new(g.world.seed);
            l.lag = 6;
            l.server.time = 0.3;
            let i = l.guest();
            l.server.ext.guests[i].player.bag.0[0] =
                Some(crate::sim::inv::Stack { id: item::PICK_FLINT, n: 1 });
            // Out on plain ground, away from the fire's glow.
            let x = l.server.world.hearth.0 + 14;
            let y = l.server.world.surface_at(x);
            l.server.ext.guests[i].player.teleport(vec2(x as f32 + 0.5, y as f32));
            for _ in 0..40 {
                l.tick(&Input::default(), 0);
            }
            let c = l.client.player.body.center();
            let dig = Input { main: true, aim: c + vec2(1.2, 1.4), ..Default::default() };
            for t in 0..400 {
                l.tick(&dig, 0);
                for f in std::mem::take(&mut l.client.fx) {
                    s.fx.handle(&f);
                }
                s.fx.tick(&l.client.world);
                let at = l.client.player.body.center();
                s.cam.follow(&l.client, at, dig.aim - at, DT);
                let p = l.client.player.swing;
                if t > 150 && p > 0.55 && p < 0.75 && l.client.world.damage.values().any(|d| *d > 0.4) {
                    break;
                }
            }
            *g = l.client;
            s.cam.zoom *= 2.5;
            s.cam.pos = g.player.body.center();
        }
        "together" => {
            // Two friends join: each steers a Kin of their own, one digging, one walking off.
            g.time = 0.3;
            let host = g.player.body.pos;
            for (peer, dx) in [(1, 4.0), (2, -5.0)] {
                let i = g.add_guest(peer);
                let p = &mut g.ext.guests[i].player;
                p.teleport(host + vec2(dx, -1.0));
                p.bag.0[0] = Some(crate::sim::inv::Stack { id: item::PICK_FLINT, n: 1 });
            }
            for t in 0..60 * 4 {
                let dig = |p: &crate::sim::player::Player| Input {
                    main: true,
                    aim: p.body.center() + vec2(0.4, 1.6),
                    ..Default::default()
                };
                let walk = Input { x: if t < 90 { -1.0 } else { 0.0 }, ..Default::default() };
                let guests = [dig(&g.ext.guests[0].player), walk];
                g.step_with(&aim(g, vec2(3.0, 0.0)), &guests);
                s.fx.tick(&g.world);
                s.fx.watch(g);
                for f in std::mem::take(&mut g.fx) {
                    s.fx.handle(&f);
                }
            }
            // What the first player's screen shows: the others walk among the Kin.
            *g = crate::sim::save::decode(&g.view_as(None, crate::sim::save::encode)).expect("a view loads");
            s.cam.pos = g.player.body.center();
        }
        "call" => {
            to_place(g, s, PlaceKind::Gallery, 0);
            s.run(g, 2.0, &aim(g, vec2(2.0, 0.0)));
            s.run(g, DT * 1.5, &Input { call_hit: true, ..aim(g, vec2(2.0, 0.0)) });
            s.run(g, 0.55, &aim(g, vec2(2.0, 0.0)));
        }
        "tide" => {
            g.time = 0.72;
            let h = vec2(g.world.hearth.0 as f32, g.world.hearth.1 as f32);
            g.spawn_raid("hushling", 5, h, 11.0);
            g.spawn_raid("muffler", 1, h, 10.0);
            s.run(g, 1.6, &aim(g, vec2(4.0, -2.0)));
        }
        "siege" => {
            for i in 0..3 {
                g.kin[i].follow = true;
            }
            g.stores.add(item::KEY_ROOT, 1);
            to_place(g, s, PlaceKind::Seal, 0);
            g.command(Cmd::Unseal);
            g.player.bag.add(item::BLADE_SILVER, 1);
            for _ in 0..60 * 21 {
                g.player.hp = 100.0;
                s.run(g, DT * 1.01, &aim(g, vec2(4.0, -1.0)));
            }
        }
        // A home on the surface and an outpost far below, with Kin living in both.
        "outpost" => {
            g.time = 0.3;
            let (hx, hy) = g.world.hearth;
            let x = hx + 8;
            let top = g.world.surface_at(x) - 1;
            let mut beds = g.build_home(x, top - 1, 9, &[2, 6]);
            g.world.put(x + 4, top - 1, tile::TABLE);
            g.world.put(x + 8, top - 4, tile::PAINTING);
            let (ox, oy) = (hx - 26, hy + 46);
            beds.extend(g.build_home(ox, oy, 12, &[1, 4]));
            g.world.put(ox + 8, oy, tile::STORECHEST);
            g.world.put(ox + 10, oy, tile::RUG);
            g.world.put(ox + 10, oy - 3, tile::PAPERLAMP);
            g.hollow(ox + 14, oy - 3, ox + 23, oy);
            g.world.put(ox + 13, oy, tile::DOOR);
            g.world.put(ox + 24, oy, tile::DOOR);
            g.world.put(ox + 16, oy, tile::WORKBENCH);
            g.world.put(ox + 20, oy, tile::FORGE);
            g.world.put(ox + 18, oy - 3, tile::TORCH);
            g.world.put(ox + 22, oy - 3, tile::TORCH);
            // A shaft with a ladder down to it.
            for y in g.world.surface_at(ox - 3) - 1..=oy {
                g.world.put(ox - 3, y, tile::LADDER);
                g.world.put(ox - 2, y, tile::AIR);
            }
            for i in 0..beds.len().min(g.kin.len()) {
                g.kin[i].bed = Some(beds[i]);
            }
            g.ext.rooms.ready = false;
            g.rooms_tick();
            teleport(g, s, ox + 6, oy);
            for k in g.kin.iter_mut().take(2) {
                k.body.pos = vec2(ox as f32 + 9.0, oy as f32);
                k.body.was = k.body.pos;
            }
            s.run(g, 3.0, &aim(g, vec2(3.0, 0.0)));
        }
        "village" => {
            g.time = 0.45;
            let (hx, hy) = g.world.hearth;
            for (dx, t) in [(-9, tile::WORKBENCH), (-6, tile::FORGE), (6, tile::KITCHEN), (9, tile::BED)] {
                g.world.set(hx + dx, hy, t);
            }
            s.run(g, 12.0, &aim(g, vec2(2.0, -1.0)));
        }
        "house" | "house_snow" => {
            // A furnished room beside the hearth, to check the 0.2 furniture and blocks at scale. Or one built of snow.
            let snow = name == "house_snow";
            g.time = 0.45;
            let (hx, hy) = g.world.hearth;
            let (x0, x1) = (hx + 8, hx + 30);
            for x in x0 - 4..=x1 + 4 {
                for y in hy - 12..=hy {
                    g.world.set(x, y, tile::AIR);
                }
                for y in hy + 1..hy + 4 {
                    let floor = if snow { tile::SNOW } else { tile::POLISHED };
                    g.world.set(x, y, if y == hy + 1 { floor } else { tile::STONE });
                }
            }
            for x in x0..=x1 {
                g.world.set(x, hy - 7, if snow { tile::SNOW } else { tile::PLANKS });
                g.world.set(x, hy - 8, if snow { tile::SNOW } else { tile::ROOF });
            }
            for y in hy - 6..=hy {
                let side = if y < hy - 3 { tile::SANDBRICK } else { tile::BULWARK };
                g.world.set(x0, y, if snow { tile::SNOW } else { side });
                let far = if snow { tile::SNOW } else { tile::COPPERPLATE };
                g.world.set(x1, y, if (hy - 5..=hy - 4).contains(&y) { tile::GLASS } else { far });
            }
            for (dx, dy) in [(9, 0), (9, 1), (10, 0), (10, 1)] {
                g.world.set(x0 + dx, hy - 5 + dy, tile::GLASS);
            }
            for (dx, dy, t) in [
                (1, 0, tile::CLOCK),
                (2, 0, tile::BOOKCASE),
                (4, 0, tile::CHAIR),
                (5, 0, tile::RUG),
                (6, 0, tile::RUG),
                (7, 0, tile::BARREL),
                (8, 0, tile::VASE),
                (11, 0, tile::STATUE),
                (13, 0, tile::LAMPPOST),
                (15, 0, tile::TURRET),
                (17, 0, tile::CAMPFIRE),
                (19, 0, tile::LADDER),
                (19, -1, tile::LADDER),
                (19, -2, tile::LADDER),
                (19, -3, tile::LADDER),
                (19, -4, tile::LADDER),
                (19, -5, tile::LADDER),
                (19, -6, tile::LADDER),
                (1, -3, tile::SHELF),
                (1, -5, tile::PAINTING),
                (21, -3, tile::TROPHY),
                (6, -6, tile::PAPERLAMP),
                (15, -6, tile::PAPERLAMP),
                (-2, 0, tile::STUMP),
                (24, 0, tile::CACTUS),
                (24, -1, tile::CACTUS),
                (24, -2, tile::CACTUS),
                (25, 0, tile::CACTUS),
            ] {
                g.world.set(x0 + dx, hy + dy, t);
            }
            teleport(g, s, x0 + 9, hy);
            s.run(g, 2.0, &aim(g, vec2(2.0, -1.0)));
        }
        "hold" => {
            // Walk out until a Hold of another clan turns up, and stand by its fire at noon.
            g.time = 0.3;
            let hx = g.world.hearth.0;
            for d in [400, -400, 800, -800, 1200, -1200] {
                if g.world.places.iter().any(|p| p.kind == PlaceKind::Hold) {
                    break;
                }
                teleport(g, s, hx + d, 20);
            }
            let hold = g.world.places.iter().position(|p| p.kind == PlaceKind::Hold);
            if let Some(i) = hold {
                let (x, y) = (g.world.places[i].x, g.world.places[i].y);
                teleport(g, s, x + 3, y);
                s.run(g, 3.0, &aim(g, vec2(2.0, 0.0)));
                g.ext.clans.talk = Some(i as u32);
            }
        }
        "rain" | "storm" | "snowfall" | "dunes" => {
            // The sky is set directly; the simulation that drives it lives elsewhere.
            g.time = if name == "storm" { 0.42 } else { 0.3 };
            match name {
                "snowfall" => {
                    go_climate(g, s, 1);
                }
                "dunes" => {
                    go_climate(g, s, 3);
                }
                _ => {}
            }
            let w = &mut g.ext.nature.weather;
            (w.rain, w.wind, w.fog, w.storm) = match name {
                "rain" => (0.75, 0.35, 0.25, false),
                "storm" => (1.0, 0.8, 0.15, true),
                "snowfall" => (0.7, -0.3, 0.35, false),
                _ => (0.6, 0.9, 0.1, false),
            };
            w.flash = 9.0;
            s.run(g, 2.0, &aim(g, vec2(3.0, 0.0)));
            if name == "storm" {
                // Let the countdown run out so lightning strikes just before the picture.
                g.ext.nature.weather.flash = 0.01;
                s.run(g, DT, &aim(g, vec2(3.0, 0.0)));
                g.ext.nature.weather.flash = -0.01;
                s.run(g, 0.12, &aim(g, vec2(3.0, 0.0)));
            }
        }
        "zoo" => {
            // Every creature of a layer lined up for inspection.
            g.time = 0.3;
            let (hx, hy) = g.world.hearth;
            for (i, n) in [
                "woolback",
                "gloamling",
                "snapper",
                "shardback",
                "sporeling",
                "emberhound",
                "bonecaller",
                "hushling",
                "muffler",
                "listener",
            ]
            .iter()
            .enumerate()
            {
                g.spawn_mob(creature(n), vec2(hx as f32 - 15.0 + i as f32 * 3.2, hy as f32 + 1.0), true);
            }
            s.run(g, 0.05, &aim(g, vec2(2.0, -1.0)));
        }
        "crew" | "crew_dark" | "crew_dusk" | "tools" => crew(name, g, s),
        "zoo2" => {
            // The Dimmers, the new wildlife and the regional bosses.
            g.time = 0.3;
            s.cam.zoom = 3.0;
            let (hx, _) = g.world.hearth;
            let names = [
                "hare",
                "boar",
                "frostwolf",
                "scuttler",
                "dimmer",
                "dimmer_slinger",
                "dimmer_sapper",
                "dimmer_brute",
                "madam_snuff",
            ];
            let bosses = ["thunderhog", "rime_mother", "dune_maw", "moth_regent"];
            g.mobs.clear();
            g.kin.clear();
            let x0 = hx as f32 + 5.0;
            let put = |g: &mut Game, n: &str, x: f32| {
                let y = g.world.surface_at(x as i32) as f32;
                let i = g.spawn_mob(creature(n), vec2(x, y), false);
                g.mobs[i].facing = 1;
            };
            for (i, n) in names.iter().enumerate() {
                put(g, n, x0 + i as f32 * 2.2);
            }
            for (i, n) in bosses.iter().enumerate() {
                put(g, n, x0 + 1.0 + i as f32 * 4.6);
            }
            // Small folk in front, bosses lifted behind them so both rows read.
            for m in &mut g.mobs {
                if m.def().boss {
                    m.body.pos.y -= 3.6;
                }
                m.body.was = m.body.pos;
            }
            g.player.body.pos.x = x0 - 2.0;
            g.player.body.was = g.player.body.pos;
            s.cam.pos = vec2(x0 + 8.0, g.world.surface_at(hx) as f32 - 2.4);
        }
        "fishing" => {
            // A pond beside the Hearth, a cast, and the moment the float goes under.
            g.time = 0.93;
            let x0 = g.world.hearth.0 + 14;
            let top = g.world.surface_at(x0);
            for x in x0 - 3..x0 + 12 {
                for y in top - 8..top + 4 {
                    g.world.set(x, y, tile::AIR);
                }
                g.world.set(x, top + 4, tile::STONE);
                if x < x0 {
                    g.world.set(x, top, tile::GRASS);
                    g.world.set(x, top + 1, tile::DIRT);
                } else {
                    for y in top..top + 4 {
                        g.world.set_liquid(x, y, crate::sim::world::FULL, false);
                    }
                }
            }
            g.world.set(x0 + 11, top, tile::STONE);
            teleport(g, s, x0 - 3, top - 1);
            g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_WOOD, n: 1 });
            g.player.sel = 0;
            let water = vec2(x0 as f32 + 6.0, top as f32);
            s.run(g, 0.5, &Input { aim: water, ..Default::default() });
            s.run(g, DT * 1.01, &Input { aim: water, main: true, main_hit: true, ..Default::default() });
            s.run(g, 1.5, &Input { aim: water, ..Default::default() });
            if let Some(l) = g.ext.nature.line.as_mut() {
                l.wait = 0.05;
            }
            s.run(g, 0.3, &Input { aim: water, ..Default::default() });
        }
        n if n.starts_with("show:") => {
            show::stage(&n[5..], g, s);
        }
        n if n.starts_with("water:") => water::stage(&n[6..], g, s),
        n if n.starts_with("beast_") => {
            let name = &n[6..];
            let k = crate::sim::nature::GIANTS.iter().position(|b| *b == name).unwrap_or(0);
            g.stand_in([0, 1, 3, 2][k]);
            s.cam.pos = g.player.body.center();
            g.time = if k == 3 { 0.75 } else { 0.4 };
            let lure = [item::LURE_HOG, item::LURE_WOLF, item::LURE_MAW, item::LURE_MOTH][k];
            g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: lure, n: 1 });
            g.player.sel = 0;
            let me = g.player.body.center();
            s.run(g, DT * 1.01, &Input { aim: me, main: true, main_hit: true, ..Default::default() });
            // Bring it into view and let it start its routine.
            if let Some(m) = g.mobs.iter_mut().find(|m| m.def().name == name) {
                m.body.pos.x = me.x + 9.0;
                m.body.pos.y = if k == 3 { me.y - 6.0 } else { m.body.pos.y.min(me.y + 1.0) };
                if k == 2 {
                    m.phase = 0;
                    m.cd = 9.0;
                    m.body.pos.y = me.y + 1.0;
                }
            }
            s.run(g, 2.5, &aim(g, vec2(4.0, -1.0)));
        }
        "shaft" | "helpers" | "bridge" => kin_scene(name, g, s),
        n if ["built", "trek", "way_", "rope"].iter().any(|k| n.starts_with(k)) => settle::stage(n, g, s),
        n if far::stage(n, g, s) => {}
        n => {
            // "gallery2", "garden1", "lake3", "bones0", "seal4", "camp0", "vault1", "shrine1"
            let (kind, layer) = n.split_at(n.len() - 1);
            let layer: usize = layer.parse().unwrap_or(0);
            let kind = match kind {
                "garden" => PlaceKind::Garden,
                "lake" => PlaceKind::Lake,
                "bones" => PlaceKind::Bones,
                "camp" => PlaceKind::Camp,
                "vault" => PlaceKind::Vault,
                "shrine" => PlaceKind::Shrine,
                "seal" if layer == 4 => PlaceKind::LastSeal,
                "seal" => PlaceKind::Seal,
                _ => PlaceKind::Gallery,
            };
            to_place(g, s, kind, layer);
            s.run(g, 4.0, &aim(g, vec2(2.0, 0.0)));
        }
    }
}

/// The player and six Kin, one per role and each differently equipped: by day on the surface
/// ("crew"), at night in a cave lit only by their hat lamps ("`crew_dark`"), or every held thing ("tools").
fn crew(name: &str, g: &mut Game, s: &mut Studio) {
    use crate::sim::db::item::{
        AXE_FLINT, AXE_SILVER, BLADE_EMBER, BOW_SILVER, GARB_COPPER, GARB_HIDE, GARB_STEEL, HAMMER_COPPER,
        PICK_COPPER, PICK_HEART, PICK_SILVER, SHOVEL_FLINT, SHOVEL_STEEL, SPEAR_COPPER, SPEAR_STEEL, TORCH,
    };
    type Kit = (Role, Option<u16>, Option<u16>, Option<u16>, Option<(i32, i32, u8)>, f32, i8);
    use crate::sim::kin::{Role, Task};
    let dark = name == "crew_dark";
    // `crew_dusk` is the website's hero: sunset, with the crew to the right of the title.
    g.time = if dark {
        0.8
    } else if name == "crew_dusk" {
        0.69
    } else {
        0.3
    };
    let (hx, _) = g.world.hearth;
    let x0 = if dark { hx + 40 } else { hx + 7 };
    let floor = if dark {
        // Carve a long low gallery well below the surface, walled with stone.
        let y = g.world.surface_at(x0) + 24;
        teleport(g, s, x0 + 2, y - 1);
        for x in x0 - 6..x0 + 30 {
            for dy in 0..7 {
                g.world.set(x, y - 1 - dy, tile::AIR);
                g.world.put_wall(x, y - 1 - dy, tile::STONE);
            }
            g.world.set(x, y, tile::STONE);
            g.world.set(x, y - 8, tile::STONE);
        }
        y
    } else {
        g.world.surface_at(x0)
    };
    for x in x0 - 6..x0 + 30 {
        if !dark && g.world.surface_at(x) != floor {
            continue;
        }
        for dy in 1..4 {
            if g.world.solid(x, floor - dy) && !dark {
                g.world.set(x, floor - dy, tile::AIR);
            }
        }
    }
    g.mobs.clear();
    // Role, tool, weapon, garb, task offset (dig target relative to feet) and swing.
    let kits: Vec<Kit> = if name == "tools" {
        [
            PICK_COPPER,
            AXE_SILVER,
            SHOVEL_STEEL,
            BLADE_EMBER,
            SPEAR_STEEL,
            HAMMER_COPPER,
            BOW_SILVER,
            TORCH,
            PICK_HEART,
        ]
        .iter()
        .map(|&t| (Role::Helper, Some(t), Some(t), None, None, 0.0, 1))
        .collect()
    } else {
        vec![
            (Role::Digger, Some(PICK_COPPER), None, None, Some((2, 0, 0)), 0.55, 1),
            (Role::Builder, None, None, Some(GARB_HIDE), Some((2, -1, 1)), 0.75, 1),
            (Role::Grower, Some(SHOVEL_FLINT), None, None, Some((1, 0, 2)), 0.45, 1),
            (Role::Guard, None, Some(SPEAR_COPPER), Some(GARB_COPPER), None, 0.0, 1),
            (Role::Helper, Some(AXE_FLINT), None, None, None, 0.0, -1),
            (Role::Guard, None, Some(BOW_SILVER), Some(GARB_STEEL), None, 0.0, -1),
        ]
    };
    g.kin.clear();
    let gap = if name == "tools" { 2.0 } else { 2.6 };
    for (i, kit) in kits.iter().enumerate() {
        let x = x0 as f32 + 3.0 + i as f32 * gap;
        let j = g.spawn_kin(vec2(x, floor as f32));
        let k = &mut g.kin[j];
        k.look = crate::sim::rng::hash2(i as i32 * 7 + 3, 11);
        k.role = kit.0;
        k.gear.tool = kit.1;
        k.gear.weapon = kit.2;
        k.gear.garb = kit.3;
        k.facing = kit.6;
    }
    s.cam.zoom = 4.0;
    g.player.bag.add(PICK_SILVER, 1);
    g.player.sel = g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == PICK_SILVER)).unwrap_or(0);
    g.player.body.pos = vec2(x0 as f32 + 0.5, floor as f32);
    s.run(g, 0.3, &Input { aim: g.player.body.center() + vec2(3.0, 1.0), ..Default::default() });
    // Pose everyone after the short run so the picture shows the work, not the walk there.
    for (i, kit) in kits.iter().enumerate() {
        let k = &mut g.kin[i];
        let x = x0 as f32 + 3.0 + i as f32 * gap;
        let floor = if dark { floor } else { g.world.surface_at(x as i32) };
        k.body.pos = vec2(x, floor as f32);
        k.body.was = k.body.pos;
        k.body.vel = Vec2::ZERO;
        k.route.clear();
        k.step = 0;
        k.asleep = false;
        k.climbing = false;
        k.facing = kit.6;
        k.task = match kit.4 {
            Some((dx, dy, 0)) => Task::Dig((x as i32 + dx, floor + dy)),
            Some((dx, dy, 1)) => Task::Build((x as i32 + dx, floor + dy)),
            Some((dx, dy, _)) => Task::Plant((x as i32 + dx, floor + dy)),
            None => Task::Idle,
        };
        k.swing = if name == "tools" { [0.0, 0.6][i % 2] } else { kit.5 };
    }
    g.player.body.pos = vec2(x0 as f32 + 0.5, floor as f32);
    g.player.body.was = g.player.body.pos;
    g.player.facing = 1;
    g.player.swing = 0.5;
    g.player.aim = g.player.body.center() + vec2(2.0, 0.8);
    s.cam.pos = vec2(x0 as f32 + 8.5, floor as f32 - 2.5);
    if name == "crew_dusk" {
        s.cam.pos.x -= 11.0;
    }
    s.fx.rings.clear();
}

/// Scenarios that need the whole client: `ui:<screen>[:<stage>]`.
/// Renown with goals behind it, perks taken and a choice waiting, for the Colony panel.
fn colony_setup(g: &mut Game) {
    let r = &mut g.ext.renown;
    r.done = ["tree", "workbench", "axe", "pick", "orders", "marks", "flint", "bed", "room", "bedroom"]
        .map(String::from)
        .to_vec();
    r.points = 13;
    r.level = 2;
    r.perks = vec!["delvers".into()];
    r.offer = vec!["menders".into(), "lamps".into(), "makers".into()];
    r.owed = 1;
    r.primed = true;
}

fn client_shot(spec: &str, out: &str, seed: u64, size: (u32, u32), date: Option<f32>) {
    let mut it = spec.split(':');
    let screen = it.next().unwrap_or("");
    // The Colony panel reads best over a colony with rooms in it.
    let scene = it.next().unwrap_or(if screen.starts_with("colony") { "outpost" } else { "village" });
    let mut s = Studio::new(size);
    let mut g = world(seed, date);
    stage(scene, &mut g, &mut s);
    to_hour(&mut g, &mut s, date);
    let win = vec2(size.0 as f32, size.1 as f32);
    for (i, n) in [(item::DIRT, 180), (item::COPPER_ORE, 14), (item::WOOD, 60), (item::THUNDERPOT, 3)] {
        g.player.bag.add(i, n);
        g.stores.add(i, n);
    }
    for (k, w, t, p) in [
        (Tale::Depth, "Bo Wick", "", ""),
        (Tale::Rescue, "Al Wick", "Bo Wick", ""),
        (Tale::Tumble, "Bo Wick", "", ""),
        (Tale::Place, "Wren", "", "the Weeping Stair"),
        (Tale::Death, "Old Marrow", "Crushed by falling rubble.", ""),
    ] {
        g.tell(k, w, t, p, 100);
    }
    if screen == "colony" {
        colony_setup(&mut g);
    }
    // The same panel at renown 40: `colony_rooms`, `colony_perks`, `colony_plans`, `colony_offer`.
    if screen.starts_with("colony_") {
        settle::grand(&mut g, screen == "colony_offer");
    }
    let mut c = quiet_client();
    let mut keys = Keys { mouse: win * 0.35, ..Default::default() };
    // Screens before play: the title world behind, made from the shot's seed so it is repeatable.
    let front = [
        "title",
        "worlds",
        "newworld",
        "loading",
        "options",
        "full",
        "multiplayer",
        "joinserver",
        "editserver",
        "connecting",
        "joinfail",
        "noservers",
    ]
    .contains(&screen);
    if front {
        c.game = crate::client::title_world(seed);
        keys.mouse = vec2(4.0, 4.0);
        c.state.slots = sample_slots(screen == "full");
        c.state.servers = sample_servers(screen == "noservers");
    } else {
        c.enter(g, None);
    }
    for _ in 0..90 {
        c.update(DT, &keys, win);
    }
    let menu = |c: &mut Client, m| c.menus.push(m);
    match screen {
        "pack" => c.panels.show(Screen::Pack),
        "colony" => c.panels.show(Screen::Colony),
        "colony_rooms" | "colony_perks" | "colony_plans" | "colony_offer" => {
            c.panels.show(Screen::Colony);
            c.panels.colony_tab = match screen {
                "colony_perks" => 1,
                "colony_plans" => 2,
                _ => 0,
            };
        }
        // Planning view over the rooms of the scene.
        "rooms" => keys.hit.push(KeyCode::KeyB),
        "kin" => c.panels.show(Screen::Kin),
        // Jobs at every priority and one Kin along with you: how the toggles read.
        "kin_mix" => {
            for (i, k) in c.game.kin.iter_mut().enumerate() {
                k.gear.jobs = [[3, 0, 2, 1, 0], [0, 2, 0, 0, 3], [1, 1, 0, 3, 2]][i % 3];
                k.follow = i == 1;
            }
            c.panels.show(Screen::Kin);
            keys.mouse = win - vec2(4.0, 4.0);
        }
        // The colony left alone for a few minutes: what each Kin took on, and why.
        "busy" => {
            c.game.time = 0.08;
            keys.mouse = vec2(win.x - 4.0, win.y - 4.0);
            for _ in 0..60 * 100 {
                c.update(DT, &keys, win);
            }
            c.panels.show(Screen::Kin);
        }
        "map" => {
            c.game.world.reveal_all();
            c.game.world.places.iter_mut().for_each(|p| p.found = true);
            c.panels.show(Screen::Map);
        }
        // The F3 readout in the corner.
        "fps" => {
            c.settings.fps = true;
            c.work_ms = 0.6;
            for _ in 0..120 {
                c.update(DT, &keys, win);
            }
        }
        "almanac" | "items" | "creatures" | "places" | "dangers" | "the_year" | "commands" | "controls" => {
            c.panels.show(Screen::Almanac);
            c.panels.page =
                ["almanac", "items", "creatures", "places", "dangers", "the_year", "commands", "controls"]
                    .iter()
                    .position(|n| *n == screen)
                    .unwrap_or(0);
        }
        "dig" => {
            // Hold a shovel against the ground: the ring and the timing show.
            c.game.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::SHOVEL_FLINT, n: 1 });
            c.game.player.sel = 0;
            keys.mouse = c.cam.to_screen(c.game.player.body.center() + vec2(1.2, 1.6), win);
            keys.left = true;
            for _ in 0..8 {
                c.update(DT, &keys, win);
            }
        }
        "newcomers" => {
            c.panels.show(Screen::Kin);
            c.panels.kin_tab = 1;
        }
        // Playing together: two Kin are other players, with name tags, a Player badge in the Kin
        // panel, and the ping (or "Reconnecting...") in the corner.
        s if s.starts_with("line") || s.starts_with("hear") => talk::stage(&mut c, &mut keys, win, s),
        "together" | "together_kin" | "together_lost" | "together_talk" => {
            let at = c.game.player.body.pos;
            let names = ["Tesbro", "Ada"];
            for (i, k) in c.game.kin.iter_mut().take(2).enumerate() {
                k.body.pos = at + vec2(3.0 + i as f32 * 4.0, 0.0);
                k.body.was = k.body.pos;
                k.task =
                    if i == 0 { crate::sim::kin::Task::Dig((0, 0)) } else { crate::sim::kin::Task::Idle };
                let color = crate::sim::arrive::guest_color(k.id);
                c.game.ext.seats.push(crate::sim::guests::Seat {
                    kin: k.id,
                    name: names[i].into(),
                    color,
                    host: i == 0,
                    keeper: i == 0,
                });
            }
            c.shown_net = Some((Some(48), screen == "together_lost"));
            for _ in 0..2 {
                c.update(DT, &keys, win);
            }
            if screen == "together_kin" {
                c.panels.show(Screen::Kin);
            }
            if screen == "together_talk" {
                // Everybody has just said something: the plates over their heads.
                c.game.ext.hints = crate::ui::hints::defs().iter().map(|d| d.id.clone()).collect();
                c.hints = crate::ui::hints::Hints::default();
                c.game.kin[0].body.pos.x = at.x - 5.0;
                c.game.kin[1].body.pos.x = at.x + 4.5;
                let long = "There is silver below the old shaft. Bring rope and a torch or two, it is a long way down.";
                for (i, text) in [long, "Coming!"].into_iter().enumerate() {
                    let (by, name) = (c.game.kin[i].id, names[i].to_string());
                    let color = crate::sim::arrive::guest_color(by);
                    let way = crate::sim::talk::Way::Aloud;
                    c.game.fx.push(Fx::Said { by, name, color, text: text.into(), way });
                }
                c.game.command(Cmd::Say("I have three torches left.".into()));
                for _ in 0..40 {
                    c.update(DT, &keys, win);
                }
            }
        }
        // People talk among others with name tags, under the whole HUD.
        "talk" => {
            let at = c.game.player.body.pos;
            c.game.next_tide = 99;
            assert!(c.game.stage_now("staring_contest", at + vec2(3.0, 0.0), 1, 0));
            for (n, k) in c.game.kin.iter_mut().enumerate().skip(2) {
                k.body.pos = at + vec2([5.6, -2.6, -5.0][n % 3], 0.0);
                (k.body.was, k.wait) = (k.body.pos, 9.0);
                if n == 2 {
                    let color = crate::sim::arrive::guest_color(k.id);
                    let name = "Ada".into();
                    c.game.ext.seats.push(crate::sim::guests::Seat {
                        kin: k.id,
                        name,
                        color,
                        host: false,
                        keeper: false,
                    });
                }
            }
            for _ in 0..60 * 4 {
                c.update(DT, &keys, win);
            }
        }
        "raid" => {
            c.game.begin_raid();
            for _ in 0..60 * 12 {
                c.update(DT, &keys, win);
            }
        }
        "hud" | "hud_open" => {
            c.feed.alerts.clear();
            // Underground with the Stir up and a raid and a tide on the way: every row of the column.
            c.game.stir = 46.0;
            c.game.ext.next_raid = c.game.day;
            c.game.next_tide = c.game.day;
            c.game.ext.felled = 1;
            if screen == "hud_open" {
                let s = crate::ui::pen::Pen::scale_for(win);
                keys.mouse = vec2(win.x - 90.0 * s, 136.0 * s);
            }
        }
        "hud_cold" | "hud_hot" => {
            // The sign under the day, and what it says when asked.
            c.feed.alerts.clear();
            if let Some(id) = c.game.ext.me.as_ref().map(|m| m.id) {
                let o = c.game.ext.life.own_mut(id);
                (o.chill, o.heat) = if screen == "hud_cold" { (48, 0) } else { (0, 72) };
            }
            let s = crate::ui::pen::Pen::scale_for(win);
            keys.mouse = vec2(win.x - 60.0 * s, 60.0 * s);
        }
        "toasts" => {
            let f = &mut c.feed;
            f.alerts.clear();
            f.toast(
                "Dimmers!".into(),
                "3 raiders from the east. They want the Stores and the light. Get home.".into(),
                [255, 130, 100],
            );
            f.toast("Goal reached".into(), "Build a Workbench".into(), [170, 230, 150]);
            f.toast("Bo Wick".into(), "woke up happy, for no reason at all.".into(), [200, 230, 160]);
            for _ in 0..3 {
                f.toast(
                    "Morning fog".into(),
                    "The hill is only a rumour until noon.".into(),
                    [200, 206, 214],
                );
            }
            f.toast("A rumour".into(), "They say a vault lies to the east.".into(), [160, 230, 220]);
        }
        "news" => {
            // What the next morning brings: `ui:news day=14` is three days before winter.
            c.feed.alerts.clear();
            let day = c.game.world.now.t.floor() as f32;
            c.game.set_date(day + 0.9999);
            for _ in 0..90 {
                c.update(DT, &keys, win);
            }
        }
        "hint" | "hint_bench" | "hint_walk" => {
            // A prompt over the thing it is about: a tree to chop, or the Workbench.
            c.feed.alerts.clear();
            let g = &mut c.game;
            g.ext.hints = match screen {
                "hint_walk" => vec![],
                _ => ["walk", "jump", "pack", "planks", "pickup"].map(String::from).to_vec(),
            };
            let (hx, hy) = g.world.hearth;
            match screen {
                "hint" => {
                    if let Some((x, y)) = tree_near(g, hx + 6) {
                        g.player.teleport(vec2(x as f32 - 2.5, y as f32 + 1.0));
                    }
                }
                "hint_bench" => {
                    g.world.set(hx - 9, hy, tile::WORKBENCH);
                    g.player.teleport(vec2(hx as f32 - 6.5, hy as f32 + 1.0));
                }
                _ => {}
            }
            g.keep_world();
            c.hints = crate::ui::hints::Hints::default();
            for _ in 0..150 {
                c.update(DT, &keys, win);
            }
        }
        "craft_hand" | "craft_bench" | "craft_bench_early" | "craft_bench_make" | "craft_furnace"
        | "craft_furnace_hit" | "craft_temper" | "craft_kitchen" | "craft_loom" | "craft_far" => {
            craft_setup(&mut c, screen);
            // Out of the way, so no tooltip covers the view.
            keys.mouse = win - vec2(4.0, 4.0);
        }
        "seal" => c.panels.show(Screen::Seal),
        "travel" => c.panels.show(Screen::Travel),
        "clan" => c.panels.show(Screen::Clan),
        "plan" => keys.hit.push(KeyCode::KeyB),
        "pause" => menu(&mut c, Menu::Pause),
        "settings" => menu(&mut c, Menu::Settings),
        "help" => menu(&mut c, Menu::Help),
        "new" => menu(&mut c, Menu::NewWorld),
        "worlds" | "full" => menu(&mut c, Menu::Worlds),
        "options" => menu(&mut c, Menu::Settings),
        "multiplayer" | "noservers" => {
            c.state.sel = usize::from(screen == "multiplayer");
            let said = |version: &str, protocol: u16, players: u32| crate::net::Answer {
                status: crate::net::ServerStatus {
                    version: version.into(),
                    protocol,
                    players,
                    max: 8,
                    ..Default::default()
                },
                oldest: protocol,
                ping: 34,
            };
            let ours = crate::net::PROTOCOL;
            c.state.watch.set("copper.example.net:7777", Some(said("0.2.1", 3, 2)));
            c.state.watch.set("192.168.1.20:7777", Some(said("9.0.0", ours + 1, 1)));
            c.state.watch.set("lantern.example.org:7800", Some(said(crate::net::VERSION, ours, 3)));
            menu(&mut c, Menu::Multiplayer);
        }
        "joinserver" | "editserver" => {
            menu(&mut c, Menu::Multiplayer);
            let mode = if screen == "editserver" { Mode::Edit(0) } else { Mode::Join };
            crate::ui::servers::open_form(&mut c.state, mode);
            if mode == Mode::Join {
                // A typo in the port, to show how a problem reads.
                c.state.form.addr = "copper.example.net:77x".into();
            }
            c.state.player = "Bo Wick".into();
            c.state.focus = Some(crate::ui::menu::Field::Address);
            menu(&mut c, Menu::ServerForm);
        }
        "connecting" | "joinfail" => {
            menu(&mut c, Menu::Multiplayer);
            c.state.conn = crate::ui::servers::ConnView {
                name: "Copper Hollow".into(),
                addr: "copper.example.net:7777".into(),
                t: 0.8,
                error: (screen == "joinfail")
                    .then(|| "Multiplayer server not available in this build.".into()),
            };
            menu(&mut c, Menu::Connecting);
        }
        "newworld" => {
            c.state.new_world(0);
            c.state.seed = "amber hearth".into();
            menu(&mut c, Menu::NewWorld);
        }
        // What is told on entering a stratum: from home straight into the scene's ground.
        "banner" => {
            let at = c.game.player.body.pos;
            let (hx, hy) = c.game.world.hearth;
            c.game.player.teleport(vec2(hx as f32 + 0.5, hy as f32 + 1.0));
            c.update(DT, &keys, win);
            c.feed.alerts.clear();
            c.game.player.teleport(at);
            for _ in 0..70 {
                c.update(DT, &keys, win);
            }
        }
        "loading" => {
            let name = crate::sim::worldgen::preview(seed).name;
            c.state.load = crate::ui::menu::LoadView { name, t: 1.2, ready: false, k: 0.55 };
            menu(&mut c, Menu::Loading);
        }
        _ => {}
    }
    let t = s.gpu.offscreen(size.0, size.1);
    let v = t.create_view(&wgpu::TextureViewDescriptor::default());
    for _ in 0..20 {
        c.update(DT, &keys, win);
        keys.end_frame();
        c.render(&mut s.gpu, &v, win, keys.mouse, DT);
    }
    write_png(out, &s.gpu.read(&t), size);
}

/// A crafting view staged with a mix of things ready, short and not yet found.
fn craft_setup(c: &mut Client, screen: &str) {
    use crate::sim::db::{Station, db};
    use crate::ui::craft::Making;
    let g = &mut c.game;
    let recipe = |id| db().recipes.iter().position(|r| r.out == id).unwrap_or(0);
    let take = |g: &mut Game, id| {
        let n = g.player.bag.count(id);
        g.player.bag.take(id, n);
        let n = g.stores.get(id);
        g.stores.take(id, n);
    };
    for id in [item::PLANKS, item::FIBER, item::STONE, item::RESIN, item::COAL] {
        take(g, id);
    }
    if screen == "craft_temper" {
        for id in [item::PICK_HEART, item::BLADE_HEART, item::BOW_EMBER] {
            g.player.bag.add(id, 1);
        }
        g.player.garb = Some(item::GARB_HEART);
        g.stores.add(item::HARKSTONE, 13);
        g.ext.temper.insert("pick_heart".into(), 3);
        g.ext.temper.insert("blade_heart".into(), 12);
    }
    let st = match screen {
        "craft_bench" | "craft_bench_early" | "craft_bench_make" | "craft_far" => Station::Workbench,
        "craft_furnace" | "craft_furnace_hit" | "craft_temper" => Station::Forge,
        "craft_kitchen" => Station::Kitchen,
        "craft_loom" => Station::Loom,
        _ => Station::Hand,
    };
    if st == Station::Hand {
        // The first evening: no stations yet, so the pouch points at the Workbench.
        let (hx, hy) = g.world.hearth;
        for y in hy - 30..hy + 30 {
            for x in hx - 60..hx + 60 {
                if Station::of_tile(g.world.get(x, y)).is_some() {
                    g.world.put(x, y, tile::AIR);
                }
            }
        }
        g.stats.placed.clear();
        g.stats.crafted.clear();
        g.player.bag.add(item::PLANKS, 6);
        g.player.bag.add(item::FIBER, 3);
        g.player.bag.add(item::STONE, 2);
        c.panels.show(Screen::Pack);
        return;
    }
    // The station stands beside the player, or for `craft_far`, at home while the player is away.
    let (px, py) = g.player.body.tile();
    let x = if screen == "craft_far" { px + 14 } else { px + 2 };
    let y = (py - 6..py + 8).find(|y| !g.world.solid(x, *y) && g.world.solid(x, y + 1)).unwrap_or(py);
    for t in [st.tile(), Some(tile::WORKBENCH)].into_iter().flatten() {
        let tx = if t == tile::WORKBENCH && st != Station::Workbench { x + 2 } else { x };
        g.world.put(tx, y, t);
        g.stats.placed.push(t);
    }
    if screen == "craft_far" {
        g.player.teleport(vec2(px as f32 + 0.5 - 30.0, py as f32));
    }
    if screen == "craft_bench_early" {
        // Just after the first Workbench: wood, planks, a little stone, and most still unknown.
        g.stores = crate::sim::inv::Stores::default();
        g.player.bag = crate::sim::inv::Bag::default();
        g.player.bag.add(item::WOOD, 9);
        g.player.bag.add(item::PLANKS, 8);
        g.player.bag.add(item::STONE, 5);
        c.panels = crate::ui::screens::Panels::default();
        c.panels.discover(&c.game);
        c.panels.show(Screen::Station(st));
        return;
    }
    for (id, n) in [
        (item::PLANKS, 26),
        (item::STONE, 9),
        (item::FIBER, 6),
        (item::COAL, 5),
        (item::CLAY, 3),
        (item::COPPER_BAR, 10),
        (item::BARLEY, 7),
        (item::BERRY, 6),
        (item::HIDE, 4),
        (item::SILK, 2),
    ] {
        g.stores.add(id, n);
    }
    g.command(Cmd::Order(recipe(item::DOOR), 2));
    c.panels.show(Screen::Station(st));
    let pick = match st {
        Station::Forge => item::COPPER_BAR,
        Station::Kitchen => item::BREAD,
        Station::Loom => item::GARB_COPPER,
        _ => item::PICK_WOOD,
    };
    c.panels.pick = Some(recipe(pick));
    // Everything already known except two lately found, so their reveal shows.
    c.panels.discover(&c.game);
    c.panels.fresh.clear();
    c.panels.fresh.extend([
        recipe(item::BED),
        recipe(item::BANNER),
        recipe(item::LANTERN),
        recipe(item::STEW),
    ]);
    if matches!(
        screen,
        "craft_bench_make" | "craft_furnace" | "craft_furnace_hit" | "craft_kitchen" | "craft_loom"
    ) {
        // The `_hit` picture is taken just as a blow lands.
        let start = if screen.ends_with("_hit") { -0.14 } else { f32::NAN };
        c.panels.making = Some(Making { r: recipe(pick), times: 1, start });
    }
}

/// Servers to show in the list; the times are relative to now so the labels stay meaningful.
fn sample_servers(empty: bool) -> crate::ui::servers::Servers {
    use crate::ui::servers::{Server, Servers, now};
    let t = now();
    let one = |n: &str, a: &str, ago: u64| Server {
        name: n.into(),
        addr: a.into(),
        last: if ago == 0 { 0 } else { t - ago },
    };
    let list = if empty {
        vec![]
    } else {
        vec![
            one("Copper Hollow", "copper.example.net:7777", 3 * 3600),
            one("Friday Night Dig", "192.168.1.20:7777", 2 * 86_400),
            one("Lantern Folk", "lantern.example.org:7800", 0),
        ]
    };
    Servers { list }
}

/// Worlds to show in the list without touching any real saves.
fn sample_slots(full: bool) -> Vec<Option<SlotInfo>> {
    let one = |seed: u64, day: u32, kin: usize, seals: usize| {
        let land = crate::sim::worldgen::preview(seed);
        Some(SlotInfo {
            name: land.name.clone(),
            detail: SlotInfo::line(crate::ui::lang::Lang::ENGLISH, day, kin, seals, day == 3),
            broken: false,
            land: Some(land),
            date: day - 1,
            stamp: seed,
        })
    };
    // A world a later build saved: shown plainly, never opened.
    let newer = Some(SlotInfo {
        name: "A newer world".into(),
        detail: crate::sim::save::NEWER.into(),
        broken: true,
        land: None,
        date: 0,
        stamp: 0,
    });
    let mut v = vec![one(11, 14, 7, 2), one(4242, 3, 4, 0), newer, None];
    if full {
        v[2] = one(90, 31, 12, 4);
        v[3] = one(5, 1, 3, 0);
    }
    v
}

fn write_png(path: &str, px: &[u8], size: (u32, u32)) {
    if let Some(d) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(d);
    }
    image::save_buffer(path, px, size.0, size.1, image::ColorType::Rgba8).expect("write PNG");
    println!("{path}");
}

/// The wordmark and icon as PNGs: whole-number scales only, so every pixel stays square.
fn logo(dir: &str) {
    use crate::gfx::logo::{icon, icon_small, scaled, wordmark};
    let mark = wordmark();
    for k in [1, 2, 4, 8] {
        let (px, w, h) = scaled(&mark, k);
        write_png(&format!("{dir}/cavaria-logo@{k}x.png"), &px, (w, h));
    }
    let (big, small) = (icon(), icon_small());
    for n in [16, 32, 64, 128, 256, 512] {
        let (px, w, h) = if n == 16 { scaled(&small, 1) } else { scaled(&big, n / 32) };
        write_png(&format!("{dir}/cavaria-icon-{n}.png"), &px, (w, h));
    }
    // A banner for link previews: night sky, the hearth's glow, the land, the word.
    let (w, h) = (1280usize, 640usize);
    let land = crate::sim::worldgen::preview(7);
    let mut px = vec![0u8; w * h * 4];
    let k = 6usize;
    let (lw, lh) = (mark.w as usize * k, mark.h as usize * k);
    let (lx, ly) = ((w - lw) / 2, (h - lh) / 2 - 60);
    let n = land.ground.len();
    let lo = land.ground.iter().map(|g| g.0).min().unwrap_or(0) as f32;
    for y in 0..h {
        for x in 0..w {
            let t = y as f32 / h as f32;
            let mut c = crate::gfx::canvas::mix([20, 12, 32], [46, 26, 44], t);
            let d = ((x as f32 - w as f32 * 0.5) / 620.0).hypot((y as f32 - h as f32 * 0.42) / 300.0);
            let glow = (1.0 - d).max(0.0).powi(2) * 0.55;
            c = crate::gfx::canvas::mix(c, [255, 150, 70], glow);
            // The land along the bottom, from a real seed, in two shades of night.
            let i = (x * n / w).min(n - 1);
            let ground = h as f32 - 120.0 + (land.ground[i].0 as f32 - lo) * 1.6;
            let far = h as f32 - 180.0 + (land.ground[(i * 7 / 5 + n / 3) % n].0 as f32 - lo) * 1.6;
            if (y as f32) > ground {
                c = [18, 10, 22];
            } else if (y as f32) > ground - 4.0 {
                c = [44, 70, 44];
            } else if (y as f32) > far {
                c = crate::gfx::canvas::mix(c, [30, 18, 38], 0.75);
            }
            px[(y * w + x) * 4..][..4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    let (lp, _, _) = scaled(&mark, k);
    for y in 0..lh {
        for x in 0..lw {
            let s = &lp[(y * lw + x) * 4..][..4];
            if s[3] > 0 {
                px[((ly + y) * w + lx + x) * 4..][..4].copy_from_slice(s);
            }
        }
    }
    write_png(&format!("{dir}/cavaria-social.png"), &px, (w as u32, h as u32));
}

/// The application icon (the logo's cave mouth) at 1024 px, then contact sheets of every item,
/// tile and creature beside it.
fn icon(out: &str) {
    let (px, w, h) = crate::gfx::logo::scaled(&crate::gfx::logo::icon(), 32);
    write_png(out, &px, (w, h));
    contact_sheets(out.trim_end_matches(".png"));
}

/// A plain RGBA image for contact sheets, drawn from the atlas on the CPU.
struct Sheet {
    w: usize,
    h: usize,
    px: Vec<u8>,
}
impl Sheet {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        Sheet { w, h, px: (0..w * h).flat_map(|_| [bg[0], bg[1], bg[2], 255]).collect() }
    }
    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, c: [u8; 3]) {
        for j in y..(y + h).min(self.h) {
            for i in x..(x + w).min(self.w) {
                let o = (j * self.w + i) * 4;
                self.px[o..o + 3].copy_from_slice(&c);
            }
        }
    }
    /// Copies a sprite scaled by `k`, skipping transparent texels.
    fn blit(&mut self, at: &Atlas, s: crate::gfx::atlas::Spr, x: usize, y: usize, k: usize) {
        use crate::gfx::atlas::SIZE;
        for sy in 0..s.h as usize {
            for sx in 0..s.w as usize {
                let o = ((s.y as usize + sy) * SIZE + s.x as usize + sx) * 4;
                let p = &at.color[o..o + 4];
                if p[3] < 128 {
                    continue;
                }
                let c = [p[0], p[1], p[2]];
                self.fill(x + sx * k, y + sy * k, k, k, c);
            }
        }
    }
    fn text(&mut self, at: &Atlas, s: &str, x: usize, y: usize) {
        use crate::gfx::atlas::SIZE;
        let f = &at.fonts[0];
        let mut pen = x as f32;
        for ch in s.chars() {
            let Some(g) = f.glyphs.get(&ch) else { continue };
            let (gx, gy) = ((pen + g.ox) as i32, (y as f32 + f.ascent + g.oy) as i32);
            for j in 0..i32::from(g.spr.h) {
                for i in 0..i32::from(g.spr.w) {
                    let o = ((g.spr.y as usize + j as usize) * SIZE + g.spr.x as usize + i as usize) * 4;
                    if at.color[o + 3] > 0 && gx + i >= 0 && gy + j >= 0 {
                        self.fill((gx + i) as usize, (gy + j) as usize, 1, 1, [236, 228, 214]);
                    }
                }
            }
            pen += g.adv;
        }
    }
    fn save(&self, path: &str) {
        write_png(path, &self.px, (self.w as u32, self.h as u32));
    }
}

/// Contact sheets of every item icon, and of every object and block texture, with names.
fn contact_sheets(stem: &str) {
    use crate::sim::db::db;
    let at = Atlas::build();
    let (cols, cw, ch) = (10, 150, 92);
    let n = item::NAMES.len();
    let mut s = Sheet::new(cols * cw, n.div_ceil(cols) * ch, [34, 28, 46]);
    for (i, name) in item::NAMES.iter().enumerate() {
        let (x, y) = ((i % cols) * cw, (i / cols) * ch);
        s.fill(x + 41, y + 4, 68, 68, [58, 50, 74]);
        s.blit(&at, at.items[i], x + 43, y + 6, 4);
        s.text(&at, &name.to_lowercase(), x + 4, y + 72);
    }
    s.save(&format!("{stem}_items.png"));

    // Objects: every variant at x3. Blocks: the inner texture at x2 and the edge shapes at x1.
    let mut rows: Vec<(String, Vec<crate::gfx::atlas::Spr>, u8)> = vec![];
    for (t, d) in db().tiles.iter().enumerate() {
        if !at.objects[t].is_empty() {
            rows.push((d.name.clone(), at.objects[t].clone(), 0));
        } else if d.ore {
            rows.push((d.name.clone(), at.ores[t].to_vec(), 1));
        } else if at.sheets[t] != crate::gfx::atlas::Spr::default() {
            rows.push((d.name.clone(), vec![at.sheets[t]], 2));
        }
    }
    let (cols, cw) = (4, 520);
    let heights: Vec<usize> = rows
        .iter()
        .map(
            |(_, v, kind)| {
                if *kind == 2 { 128 } else { v.iter().map(|s| s.h as usize * 3).max().unwrap_or(0) }
            },
        )
        .collect();
    let row_h: Vec<usize> = heights.chunks(cols).map(|c| c.iter().max().unwrap_or(&0) + 34).collect();
    let mut s = Sheet::new(cols * cw, row_h.iter().sum(), [34, 28, 46]);
    let mut y0 = 0;
    for (r, chunk) in rows.chunks(cols).enumerate() {
        for (c, (name, sprs, kind)) in chunk.iter().enumerate() {
            let x0 = c * cw;
            s.text(&at, name, x0 + 6, y0 + 2);
            let top = y0 + 28;
            if *kind == 2 {
                let sp = sprs[0];
                s.blit(&at, sp.sub(0, 0, 64, 64), x0 + 6, top, 2);
                s.blit(&at, sp, x0 + 140, top, 1);
                // The item icon for the block, if there is one.
                if let Some(i) = item::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name)) {
                    s.blit(&at, at.items[i], x0 + 272, top + 70, 3);
                }
            } else {
                let mut x = x0 + 6;
                for sp in sprs {
                    if x + sp.w as usize * 3 > x0 + cw - 4 {
                        break;
                    }
                    if *kind == 1 {
                        s.blit(&at, at.sheets[tile::STONE as usize].sub(0, 0, 16, 16), x, top, 3);
                    }
                    s.blit(&at, *sp, x, top + heights[r * cols + c] - sp.h as usize * 3, 3);
                    x += sp.w as usize * 3 + 6;
                }
            }
        }
        y0 += row_h[r];
    }
    s.save(&format!("{stem}_objects.png"));
    println!("atlas fill {:.0}%", at.fill() * 100.0);
}

/// Plays a busy scene headless and reports where each frame's time goes.
fn bench(size: (u32, u32)) {
    use std::time::Instant;
    let t = Instant::now();
    let g = Game::new(7);
    let made = t.elapsed();
    let t = Instant::now();
    let bytes = crate::sim::save::encode(&g);
    let saved = t.elapsed();
    let t = Instant::now();
    let _ = crate::sim::save::decode(&bytes);
    println!("new world {made:.1?}, save {saved:.1?} ({} KB), load {:.1?}", bytes.len() / 1024, t.elapsed());
    let t = Instant::now();
    let mut s = Studio::new(size);
    println!("atlas and GPU setup {:.1?}, atlas {:.0}% full", t.elapsed(), s.atlas.fill() * 100.0);
    for scene in ["village", "call", "siege", "gallery2"] {
        let mut g = Game::new(7);
        stage(scene, &mut g, &mut s);
        let mut c = quiet_client();
        c.enter(g, None);
        let win = vec2(size.0 as f32, size.1 as f32);
        let keys = Keys { mouse: win * 0.4, ..Default::default() };
        let t = s.gpu.offscreen(size.0, size.1);
        let v = t.create_view(&wgpu::TextureViewDescriptor::default());
        let mut rows = [vec![], vec![], vec![]];
        for _ in 0..300 {
            let a = Instant::now();
            c.update(DT, &keys, win);
            let b = Instant::now();
            c.render(&mut s.gpu, &v, win, keys.mouse, DT);
            let d = Instant::now();
            s.gpu.finish();
            let times = [b - a, d - b, d.elapsed()];
            for (r, t) in rows.iter_mut().zip(times) {
                r.push(t.as_secs_f32() * 1000.0);
            }
        }
        for r in &mut rows {
            r.sort_by(f32::total_cmp);
        }
        let f = |r: &[f32]| format!("{:5.2} / {:5.2}", r[150], r[297]);
        println!(
            "{scene:9} sim+ui {}   scene+light+submit {}   gpu {}   (median / p99 ms), {} sprites",
            f(&rows[0]),
            f(&rows[1]),
            f(&rows[2]),
            c.frame.world.0.len()
        );
    }
}

/// Finds a standing tree near `x`: its trunk column and base tile.
fn tree_near(g: &Game, x: i32) -> Option<(i32, i32)> {
    (0..200).flat_map(|d| [x + d, x - d]).find_map(|tx| {
        let y = g.world.surface_at(tx) - 1;
        (g.world.get(tx, y) == tile::TRUNK).then_some((tx, y))
    })
}

/// Names with a suffix for each frame of a series.
fn series_path(out: &str, tag: &str) -> String {
    match out.rsplit_once('.') {
        Some((a, b)) => format!("{a}-{tag}.{b}"),
        None => format!("{out}-{tag}"),
    }
}

/// A new world, moved to a day of the year if one is asked for (0 is the first of spring, 21 the depth of winter).
/// The hour stays with the scene.
fn world(seed: u64, date: Option<f32>) -> Game {
    let mut g = Game::new(seed);
    if let Some(day) = date {
        let hour = g.time;
        g.set_date(day.floor() + hour);
    }
    g
}
/// The hour of a date that has one, as in `day=21.4`, after the scene has been set.
fn to_hour(g: &mut Game, s: &mut Studio, date: Option<f32>) {
    if let Some(hour) = date.map(f32::fract).filter(|h| *h > 0.0) {
        g.time = hour;
        s.run(g, 0.5, &Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() });
    }
}

/// Scenarios that write several frames. Returns false for any other name.
fn series(name: &str, out: &str, seed: u64, size: (u32, u32), date: Option<f32>) -> bool {
    let mut s = Studio::new(size);
    let mut g = world(seed, date);
    let idle = |g: &Game| Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    match name {
        "fell" => {
            // A tree is cut and caught at moments through its fall.
            g.time = 0.3;
            let Some((x, y)) = tree_near(&g, g.world.hearth.0 + 6) else { return true };
            teleport(&mut g, &mut s, x - 4, y);
            let i = idle(&g);
            s.run(&mut g, 1.0, &i);
            s.snap(&mut g, &Overlay::default(), &Batch::default(), &series_path(out, "0"));
            g.fell(x, y, x as f32 - 3.0, true);
            for (t, tag) in [(0.3, "1"), (0.5, "2"), (0.4, "3"), (0.4, "4")] {
                let i = idle(&g);
                s.run(&mut g, t, &i);
                s.snap(&mut g, &Overlay::default(), &Batch::default(), &series_path(out, tag));
            }
        }
        "glide" => {
            // Every frame of a slow walk of the camera and then of a jump: what lies behind has to glide
            // and keep its shape.
            g.time = 0.3;
            let (x, y) = g.world.hearth;
            teleport(&mut g, &mut s, x + 4, y);
            let i = idle(&g);
            s.run(&mut g, 2.0, &i);
            let (ov, ui) = (Overlay::default(), Batch::default());
            s.snap(&mut g, &ov, &ui, &series_path(out, "000"));
            for k in 1..120 {
                if k < 72 {
                    s.cam.pos.x += 0.02;
                } else {
                    let i = Input { jump: (73..90).contains(&k), jump_hit: k == 73, ..idle(&g) };
                    s.run(&mut g, if k == 72 { 3.0 } else { DT }, &i);
                }
                s.take(&mut g, &ov, &ui, &series_path(out, &format!("{k:03}")));
            }
        }
        "calm" => {
            // The same spot seen from a jump's height, from the ground and from a dug pit: the
            // land behind should stay where it is. Then rain coming on, sampled over twenty seconds.
            g.time = 0.32;
            let (hx, hy) = g.world.hearth;
            teleport(&mut g, &mut s, hx + 4, hy);
            for (tag, dy) in [("up", -6.0), ("mid", 0.0), ("down", 6.0)] {
                let i = idle(&g);
                s.run(&mut g, 1.0, &i);
                s.cam.pos.y += dy;
                s.snap(&mut g, &Overlay::default(), &Batch::default(), &series_path(out, tag));
                s.cam.pos.y -= dy;
            }
            for k in 0..4 {
                g.ext.nature.weather.rain = (k as f32 * 0.3).min(1.0);
                g.ext.nature.weather.wind = if k >= 2 { -0.9 } else { 0.2 };
                let i = idle(&g);
                s.run(&mut g, 5.0, &i);
                s.snap(
                    &mut g,
                    &Overlay::default(),
                    &Batch::default(),
                    &series_path(out, &format!("rain{k}")),
                );
            }
        }
        n if n.starts_with("arrive:") => arrive::series(&n["arrive:".len()..], out, &mut g, &mut s),
        n if n.starts_with("moment:") => moment::series(&n["moment:".len()..], out, &mut g, &mut s),
        n if n.starts_with("life:") => life::series(&n["life:".len()..], out, &mut g, &mut s),
        n if n.starts_with("anim:") => anim::series(&n["anim:".len()..], out, &mut g, &mut s),
        n if n.starts_with("ice:") => water::series(&n["ice:".len()..], out, &mut g, &mut s),
        n if n.starts_with("grove") => grove::series(n.trim_start_matches("grove:"), out, &mut g, &mut s),
        n if n.starts_with("year") => {
            // The same place on twelve days of the year, one for each third of a season: `year` near the Hearth, or
            // `year:<land>`.
            let land = n.split_once(':').and_then(|(_, l)| l.parse().ok());
            if land.is_some_and(|c| !go_climate(&mut g, &mut s, c)) {
                return true;
            }
            for day in (1..24).step_by(2) {
                g.set_date(day as f32 + 0.3);
                g.keep_world();
                let i = idle(&g);
                s.run(&mut g, 1.5, &i);
                let (looks, land) = (Looks::of(&g), g.world.climate_at(g.player.body.pos.x as i32));
                println!("day {day}: {:.2?}", looks.woods[usize::from(land)]);
                let to = series_path(out, &format!("d{day:02}"));
                s.snap(&mut g, &Overlay::default(), &Batch::default(), &to);
            }
        }
        n if n.starts_with("travel") => {
            // Each country in turn: `travel` at noon, or `travel:<day fraction>`.
            let time = n.split_once(':').and_then(|(_, t)| t.parse().ok()).unwrap_or(0.3);
            for c in 0..8u8 {
                if !go_climate(&mut g, &mut s, c) {
                    continue;
                }
                g.time = time;
                let i = idle(&g);
                s.run(&mut g, 1.5, &i);
                s.snap(&mut g, &Overlay::default(), &Batch::default(), &series_path(out, &format!("c{c}")));
            }
        }
        _ => return false,
    }
    true
}

/// `1280x720` as two numbers.
fn size_of(arg: Option<&String>) -> (u32, u32) {
    let two = arg.and_then(|s| s.split_once('x'));
    two.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((1280, 720))
}

pub fn main(args: &[String]) {
    // `day=21.4` anywhere among the others: the day of the year, with the hour as its fraction.
    let (dates, args): (Vec<String>, Vec<String>) = args.iter().cloned().partition(|a| a.starts_with("day="));
    let date = dates.first().and_then(|d| d["day=".len()..].parse::<f32>().ok());
    if args.first().is_some_and(|a| a == "bench") {
        bench((2560, 1440));
        return;
    }
    if args.first().is_some_and(|a| a == "perf") {
        match args.get(1).map(String::as_str) {
            Some("mem") => perf::memory(),
            Some("parts") => perf::quick(),
            Some("year") => perf::year(),
            Some("clock") => clock::main(
                args.get(2).map_or("list", String::as_str),
                args.get(3).map_or("", String::as_str),
            ),
            _ => perf::run(),
        }
        return;
    }
    let name = args.first().map_or("noon", |s| s.as_str());
    if let Some(scene) = name.strip_prefix("listen:") {
        let out = args.get(1).cloned().unwrap_or_else(|| format!("shots/{scene}.wav"));
        let n = |i: usize| args.get(i).and_then(|s| s.parse::<f32>().ok());
        listen::run(scene, &out, n(2).map_or(7, |v| v as u64), n(3).unwrap_or(60.0));
        return;
    }
    if let Some(dir) = name.strip_prefix("sounds:") {
        listen::sounds(std::path::Path::new(dir));
        return;
    }
    if let Some(film) = name.strip_prefix("film:") {
        let n = |i: usize| args.get(i).and_then(|s| s.parse::<u64>().ok());
        let out = args.get(1).cloned().unwrap_or_else(|| format!("shots/{film}.mp4"));
        film::run(film, &out, n(2).unwrap_or(7), size_of(args.get(3)));
        return;
    }
    if let Some(file) = name.strip_prefix("page:") {
        listen::page(file, args.get(1).map_or("shots/page.wav", |s| s));
        return;
    }
    let out = args.get(1).cloned().unwrap_or_else(|| format!("shots/{name}.png"));
    let seed = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(7);
    let size = size_of(args.get(3));
    if name == "icon" {
        icon(&out);
        return;
    }
    if name == "logo" {
        logo(args.get(1).map_or("docs/img/logo", |s| s.as_str()));
        return;
    }
    if name == "hold" {
        client_shot("clan:hold", &out, seed, size, date);
        return;
    }
    if name.starts_with("rooms:") {
        client_shot(name, &out, seed, size, date);
        return;
    }
    if let Some(spec) = name.strip_prefix("ui:") {
        client_shot(spec, &out, seed, size, date);
        return;
    }
    if name.starts_with("craft_") {
        client_shot(name, &out, seed, size, date);
        return;
    }
    if series(name, &out, seed, size, date) {
        return;
    }
    let mut s = Studio::new(size);
    let mut g = world(seed, date);
    stage(name, &mut g, &mut s);
    to_hour(&mut g, &mut s, date);
    let ui = if name.starts_with("show:") { show::words(&s) } else { Batch::default() };
    s.snap(&mut g, &Overlay::default(), &ui, &out);
}

/// Kin around the Lantern bearer. "shaft": a Kin resting whose floor is dug away drops into the shaft
/// rather than hang over it. "helpers": free Kin come to a dark tunnel where the Lantern bearer
/// is mining coal, take the other side of the seam and put up a torch.
fn kin_scene(name: &str, g: &mut Game, s: &mut Studio) {
    use crate::sim::kin::Task;
    g.time = 0.3;
    let (hx, _) = g.world.hearth;
    let aim = |g: &Game| Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    if name == "shaft" {
        let x = hx + 6;
        let y = g.world.surface_at(x) - 1;
        teleport(g, s, x - 3, y);
        let k = &mut g.kin[0];
        k.body.pos = vec2(x as f32 + 0.5, (y + 1) as f32);
        k.body.was = k.body.pos;
        k.reset_task();
        k.task = Task::Rest;
        s.run(g, 1.0, &aim(g));
        for d in 1..=4 {
            g.world.set(x, y + d, tile::AIR);
            g.world.set(x + 1, y + d, tile::AIR);
        }
        s.run(g, 1.2, &aim(g));
        return;
    }
    if name == "bridge" {
        // A lava pit between a Kin and a marked block: they lay platforms over it.
        let x0 = hx + 12;
        let y = g.world.surface_at(x0) - 1;
        for x in x0 - 4..x0 + 22 {
            for ty in y - 8..=y {
                g.world.set(x, ty, tile::AIR);
                g.world.set_liquid(x, ty, 0, false);
            }
            for ty in y + 1..y + 6 {
                g.world.set(x, ty, tile::STONE);
            }
        }
        for x in x0 + 6..x0 + 12 {
            for ty in y + 1..=y + 3 {
                g.world.set(x, ty, tile::AIR);
                g.world.set_liquid(x, ty, 255, true);
            }
        }
        let rock = (x0 + 16, y);
        g.world.set(rock.0, rock.1, tile::COPPER);
        g.command(Cmd::Mark(crate::sim::game::MarkKind::Dig, rock, rock));
        g.stores.add(item::WOOD, 10);
        g.stores.add(item::BREAD, 40);
        teleport(g, s, x0 + 3, y);
        for i in 0..g.kin.len() {
            let k = &mut g.kin[i];
            k.gear.jobs = if i == 0 { [3, 0, 0, 0, 0] } else { [0; 5] };
            k.gear.tool = Some(item::PICK_COPPER);
            k.reset_task();
            if i == 0 {
                k.body.pos = vec2((x0 + 2) as f32 + 0.5, (y + 1) as f32);
            } else {
                k.body.pos = vec2((hx - 30 - 2 * i as i32) as f32 + 0.5, g.world.surface_at(hx - 30) as f32);
                k.role = crate::sim::kin::Role::Guard;
            }
            k.body.was = k.body.pos;
        }
        for _ in 0..(14.0 / DT) as usize {
            s.run(g, DT * 1.01, &aim(g));
            // Out over the lava, on a platform of their own.
            let (kx, ky) = g.kin[0].tile();
            if kx >= x0 + 8 && g.world.get(kx, ky + 1) == tile::PLATFORM && g.kin[0].task != Task::Walk {
                break;
            }
        }
        return;
    }
    // A tunnel two high under the hills, unlit, with a coal seam at its end.
    let x0 = hx + 40;
    let y = g.world.surface_at(x0) + 14;
    for x in x0 - 2..x0 + 22 {
        for ty in y - 3..=y + 2 {
            g.world.set(x, ty, tile::STONE);
        }
        for ty in y - 1..=y {
            g.world.set(x, ty, tile::AIR);
        }
    }
    for x in x0 + 16..x0 + 20 {
        for ty in y - 1..=y {
            g.world.set(x, ty, tile::COAL);
        }
    }
    teleport(g, s, x0 + 15, y);
    g.stores.add(item::TORCH, 10);
    g.stores.add(item::BREAD, 40);
    g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::PICK_FLINT, n: 1 });
    g.player.sel = 0;
    for (i, dx) in [(0, 2), (1, 4), (2, 0)] {
        let k = &mut g.kin[i];
        k.body.pos = vec2((x0 + dx) as f32 + 0.5, (y + 1) as f32);
        k.body.was = k.body.pos;
        k.gear.tool = Some(item::PICK_FLINT);
        k.gear.jobs = [0; 5];
        k.reset_task();
    }
    let strike =
        Input { main: true, aim: vec2((x0 + 16) as f32 + 0.5, y as f32 + 0.5), ..Default::default() };
    for _ in 0..(12.0 / DT) as usize {
        g.ext.brain.note_strike((x0 + 16, y), tile::COAL, g.tick);
        s.run(g, DT * 1.01, &strike);
    }
}
