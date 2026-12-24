//! Staged scenes for the store page and the README: `cavaria shot show:<name> out.png 7 3200x1440`.
//! Each one builds its own set, places the crew, runs the game a little so swings, sparks and
//! flames are live, and frames the camera on the action. `land<n>`, `cave_<biome>` and `lake` stand
//! in ground as the seed made it.
use super::{Studio, far, go_climate};
use crate::sim::body::DT;
use crate::sim::db::{BiomeId, creature, db, item, tile};
use crate::sim::feel::{COAT, WARM_HAT};
use crate::sim::fishing::{Fight, Mood};
use crate::sim::game::Game;
use crate::sim::kin::{Kin, Role, Task};
use crate::sim::player::Input;
use crate::sim::rng::hash2;
use crate::sim::stage::Do;
use crate::sim::world::FULL;
use glam::{Vec2, vec2};

/// One Kin as the scene wants them: where they stand and what they are doing.
struct Actor {
    x: f32,
    y: i32,
    facing: i8,
    role: Role,
    look: u32,
    tool: Option<u16>,
    weapon: Option<u16>,
    garb: Option<u16>,
    task: Task,
    climbing: bool,
    walking: bool,
    /// Blows a second, for swings the game would not start on its own (hammers, fights).
    swing: f32,
    /// Tiles above the floor, for a leap.
    lift: f32,
}

fn actor(x: f32, y: i32, facing: i8, role: Role, look: u32) -> Actor {
    Actor {
        x,
        y,
        facing,
        role,
        look,
        tool: None,
        weapon: None,
        garb: None,
        task: Task::Idle,
        climbing: false,
        walking: false,
        swing: 0.0,
        lift: 0.0,
    }
}
impl Actor {
    fn tool(mut self, t: u16) -> Self {
        self.tool = Some(t);
        self
    }
    fn weapon(mut self, w: u16) -> Self {
        self.weapon = Some(w);
        self
    }
    fn garb(mut self, g: u16) -> Self {
        self.garb = Some(g);
        self
    }
    fn task(mut self, t: Task) -> Self {
        self.task = t;
        self
    }
    fn climbing(mut self) -> Self {
        self.climbing = true;
        self
    }
    fn swing(mut self, rate: f32) -> Self {
        self.swing = rate;
        self
    }
    fn lift(mut self, h: f32) -> Self {
        self.lift = h;
        self
    }
    fn walking(mut self) -> Self {
        self.walking = true;
        self
    }
}

/// Replaces the colony with the cast.
fn cast(g: &mut Game, actors: &[Actor]) {
    g.kin.clear();
    for a in actors {
        let i = g.spawn_kin(vec2(a.x, a.y as f32 + 1.0));
        g.kin[i].look = a.look;
    }
    pin(g, actors);
}

/// Holds every Kin to their mark and task; their swings and the sparks run on their own.
fn pin(g: &mut Game, actors: &[Actor]) {
    let t = g.tick as f32 * DT;
    for (k, a) in g.kin.iter_mut().zip(actors) {
        hold(k, a, t);
    }
    // Strikes crack the rock but never break it, so the vein is still there for the picture.
    let w = &mut g.world;
    let hits: Vec<_> = w.damage.keys().copied().collect();
    for p in hits {
        let hard = crate::sim::db::tile_def(w.get(p.0, p.1)).hard;
        if let Some(d) = w.damage.get_mut(&p) {
            *d = d.min(hard * 0.6);
        }
    }
}
fn hold(k: &mut Kin, a: &Actor, t: f32) {
    k.body.pos = vec2(a.x, a.y as f32 + 1.0 - a.lift);
    k.body.was = k.body.pos;
    k.body.vel = Vec2::ZERO;
    k.role = a.role;
    k.facing = a.facing;
    k.gear.tool = a.tool;
    k.gear.weapon = a.weapon;
    k.gear.garb = a.garb;
    if k.task != a.task {
        k.task = a.task;
        k.work = 0.0;
    }
    k.route.clear();
    k.step = 0;
    if a.walking || a.climbing {
        // Walk in place: the legs (or hands on the rungs) keep moving while the body stays put.
        k.route.push(((a.x as i32) + i32::from(a.facing) * 6, a.y));
        k.walk += DT * 3.0;
    }
    if a.swing > 0.0 {
        // Each swinger keeps their own beat.
        k.swing = 1.0 - (t * a.swing + (a.look % 7) as f32 * 0.13).fract();
    }
    k.asleep = false;
    k.climbing = a.climbing;
    k.hp = k.max_hp();
    k.food = 90.0;
    k.rest = 90.0;
    k.downed = 0.0;
    k.follow = false;
}

/// The tiles in view of the camera, for weather and ambient motes.
pub(super) fn view(s: &Studio) -> (i32, i32, i32, i32) {
    let t = vec2(s.size.0 as f32, s.size.1 as f32) / (s.cam.zoom * 16.0);
    let c = s.cam.pos - t * 0.5;
    (c.x as i32, c.y as i32, t.x as i32 + 1, t.y as i32 + 1)
}

/// Runs the game with the cast held in place and the player standing still. Set the camera first:
/// rain, snow and motes fall only where it looks.
fn roll(g: &mut Game, s: &mut Studio, secs: f32, actors: &[Actor], input: &Input) {
    roll_with(g, s, secs, actors, input, &mut |_, _| {});
}
/// `roll` with a hook run every tick, for scenes that steer more than the Kin.
fn roll_with(
    g: &mut Game,
    s: &mut Studio,
    secs: f32,
    actors: &[Actor],
    input: &Input,
    beat: &mut dyn FnMut(&mut Game, &mut Studio),
) {
    let me = g.player.body.pos;
    for _ in 0..(secs / DT) as usize {
        pin(g, actors);
        let before: Vec<f32> = g.kin.iter().map(|k| k.swing).collect();
        g.step(input);
        // A blow on ore throws bright sparks, more than the game's own few.
        for (k, b) in g.kin.iter().zip(before) {
            if let Task::Dig(p) = k.task
                && k.swing > b + 0.5
            {
                let d = crate::sim::db::tile_def(g.world.get(p.0, p.1));
                let at = vec2(p.0 as f32 + 0.5 - f32::from(k.facing) * 0.4, p.1 as f32 + 0.5);
                s.fx.burst(at, d.color, 5, 2.0, if d.ore { 0.6 } else { 0.0 }, 5.0);
                if d.ore {
                    s.fx.burst(at, [255, 232, 170], 7, 2.5, 1.0, 8.0);
                }
            }
        }
        pin(g, actors);
        g.player.body.pos = me;
        g.player.body.was = me;
        g.player.body.vel = Vec2::ZERO;
        g.player.hp = 100.0;
        beat(g, s);
        for f in std::mem::take(&mut g.fx) {
            s.fx.handle(&f);
        }
        s.fx.tick(&g.world);
        s.fx.watch(g);
        let v = view(s);
        s.fx.weather(&g.world, &g.ext.nature.weather, v);
        if g.tick.is_multiple_of(2) {
            s.fx.ambient(g, v);
        }
    }
}

/// Clears a box to air, with a back wall (0 for open sky).
pub(super) fn carve(g: &mut Game, x0: i32, y0: i32, x1: i32, y1: i32, wall: u8) {
    for x in x0..=x1 {
        for y in y0..=y1 {
            g.world.put(x, y, tile::AIR);
            g.world.set_liquid(x, y, 0, false);
            g.world.put_wall(x, y, wall);
        }
    }
}
fn fill(g: &mut Game, x0: i32, y0: i32, x1: i32, y1: i32, t: u8) {
    for x in x0..=x1 {
        for y in y0..=y1 {
            g.world.put(x, y, t);
        }
    }
}
fn water(g: &mut Game, x0: i32, y0: i32, x1: i32, y1: i32, lava: bool) {
    for x in x0..=x1 {
        for y in y0..=y1 {
            if !g.world.solid(x, y) {
                g.world.set_liquid(x, y, FULL, lava);
            }
        }
    }
}

/// Flat land from `x0` to `x1` with grass at `top`: soil, then stone with seams of coal and clay,
/// walled behind so dug rooms show rock and not sky.
pub(super) fn ground(g: &mut Game, x0: i32, x1: i32, top: i32, depth: i32, sky: i32) {
    for x in x0..=x1 {
        let (grass, soil) = match g.world.climate_at(x) {
            1 => (tile::SNOW, tile::DIRT),
            3 => (tile::SAND, tile::SAND),
            _ => (tile::GRASS, tile::DIRT),
        };
        for y in top - sky..top {
            g.world.put(x, y, tile::AIR);
            g.world.set_liquid(x, y, 0, false);
            g.world.put_wall(x, y, 0);
        }
        for y in top..=top + depth {
            let d = y - top;
            let h = hash2(x / 3, y / 2) % 100;
            let t = match d {
                0 => grass,
                1..=3 => soil,
                4 if h < 50 => soil,
                _ if h < 3 => tile::COPPER,
                _ if h < 9 && d < 10 => tile::CLAY,
                _ if h < 12 => tile::GRANITE,
                _ => tile::STONE,
            };
            g.world.put(x, y, t);
            g.world.set_liquid(x, y, 0, false);
            g.world.put_wall(x, y, if d < 4 { tile::DIRT } else { tile::STONE });
        }
        g.world.set_surface(x, top);
    }
}

/// A tunnel with a ragged roof: `y` is its floor, `h` its height.
fn tunnel(g: &mut Game, x0: i32, x1: i32, y: i32, h: i32) {
    for x in x0..=x1 {
        let bump = i32::from(hash2(x, y).is_multiple_of(5)) - i32::from(hash2(x, y + 1).is_multiple_of(6));
        let edge = i32::from(x == x0 || x == x1);
        carve(g, x, y - h + 1 - bump + edge, x, y, tile::STONE);
        g.world.put(
            x,
            y + 1,
            if g.world.get(x, y + 1) == tile::AIR { tile::STONE } else { g.world.get(x, y + 1) },
        );
    }
}

/// The scenes. Returns false for an unknown name.
pub fn stage(name: &str, g: &mut Game, s: &mut Studio) -> bool {
    // `name@secs` runs the scene longer, to pick the moment. A land takes the hour.
    let (name, extra) = name.split_once('@').map_or((name, 0.0), |(n, t)| (n, t.parse().unwrap_or(0.0)));
    // High summer unless a day was asked for: a new world begins with frost, and water would have ice on it.
    if g.world.now.t < 1.0 {
        g.set_date(9.3);
    }
    g.next_tide = 99;
    g.mobs.clear();
    match name {
        n if n.starts_with("fight_") => fight(g, s, &n[6..], extra),
        "hero" => hero(g, s, false),
        "colony" => hero(g, s, true),
        "deep" => deep(g, s),
        "raid" => raid(g, s, extra),
        "home" => home(g, s),
        "fell_snow" => fell(g, s, 1, extra),
        "fell_red" => fell(g, s, 2, extra),
        "works" => works(g, s),
        "nursery" => nursery(g, s, 0),
        "nursery_snow" => nursery(g, s, 1),
        "fishing" => fishing(g, s, extra, false),
        "angler" => fishing(g, s, extra, true),
        "fireside" => fireside(g, s, extra),
        "farewell" => farewell(g, s, extra),
        "lake" => lake(g, s, false),
        "icefish" => lake(g, s, true),
        "coats" => coats(g, s),
        n if n.starts_with("cave_") => cavern(g, s, &n[5..], extra),
        n if n.starts_with("land") => match n[4..].parse() {
            Ok(climate) => land(g, s, climate, extra),
            Err(_) => return false,
        },
        _ => return false,
    }
    true
}

/// Key art: the colony in cross-section at dusk (`cavaria shot show:hero out.png 7 3200x1440`). The Hearth and a lit house above, a tree being
/// cut, and below a shaft, a cellar where someone sleeps, a miner on a vein, a glowing pool, lava
/// and something watching from the dark.
/// `close` frames the surface and the first level only, at 16:9.
fn hero(g: &mut Game, s: &mut Studio, close: bool) {
    use crate::sim::db::item::{
        AXE_SILVER, GARB_COPPER, HAMMER_COPPER, PICK_COPPER, PICK_SILVER, SHOVEL_STEEL, SPEAR_COPPER,
    };
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let l = hx - 4;
    ground(g, l - 8, l + 48, top, 16, 16);
    g.world.put(hx, hy, tile::HEARTH);
    let y = top - 1;
    // The house: brick walls, a roof, lamps, and the rooms people use.
    let (h0, h1) = (l + 8, l + 19);
    carve(g, h0, top - 5, h1, y, tile::PLANKS);
    for x in h0 - 1..=h1 + 1 {
        g.world.put(x, top - 6, tile::ROOF);
    }
    for x in h0..=h1 {
        g.world.put(x, top - 5, tile::PLANKS);
    }
    for yy in top - 4..top {
        g.world.put(h0, yy, if (top - 3..=top - 2).contains(&yy) { tile::GLASS } else { tile::BRICK });
        g.world.put(h1, yy, if yy >= top - 2 { tile::AIR } else { tile::BRICK });
    }
    g.world.put(h1, y, tile::DOOR_OPEN);
    for (dx, t) in [(2, tile::BOOKCASE), (4, tile::TABLE), (6, tile::KITCHEN), (9, tile::WORKBENCH)] {
        g.world.put(h0 + dx, y, t);
    }
    for dx in [3, 8] {
        g.world.put(h0 + dx, top - 4, tile::PAPERLAMP);
    }
    g.world.put(h0 + 6, top - 3, tile::PAINTING);
    // Trees by the house: one being cut, others beyond.
    crate::sim::worldgen::grow_tree(&mut g.world, l + 24, y, 4);
    crate::sim::worldgen::grow_tree(&mut g.world, l + 34, y, 5);
    crate::sim::worldgen::grow_tree(&mut g.world, l + 40, y, 4);
    g.world.put(l + 1, y, tile::LAMPPOST);
    g.world.put(l + 6, y, tile::BARREL);
    for (dx, t) in [(26, tile::TALLGRASS), (27, tile::FLOWER), (32, tile::TALLGRASS), (37, tile::FLOWER)] {
        g.world.put(l + dx, y, t);
    }
    // The shaft: a ladder from the yard down to the deep level.
    let sx = l + 30;
    carve(g, sx - 1, top, sx + 1, top + 9, tile::STONE);
    for yy in top..top + 2 {
        for x in sx - 1..=sx + 1 {
            g.world.put_wall(x, yy, tile::DIRT);
        }
    }
    for yy in top..=top + 9 {
        g.world.put(sx, yy, tile::LADDER);
    }
    // Upper level: a cellar under the house, a gallery with copper in its roof.
    tunnel(g, l + 1, l + 39, top + 4, 3);
    g.world.put(l + 2, top + 4, tile::BED);
    for (dx, t) in [(6, tile::CHEST), (7, tile::BARREL), (9, tile::TABLE)] {
        g.world.put(l + dx, top + 4, t);
    }
    g.world.put(l + 5, top + 2, tile::BANNER);
    vein(g, l + 20, top + 1, l + 24, top + 1, &[tile::COPPER, tile::COPPER, tile::GARNET]);
    for dx in [4, 13, 26, 36] {
        g.world.put(l + dx, top + 2, tile::TORCH);
    }
    // Lower level, ending at a rich vein on the right, lava glowing beneath.
    tunnel(g, l + 16, l + 36, top + 9, 3);
    vein(g, l + 37, top + 6, l + 42, top + 10, &[tile::SILVER, tile::GARNET, tile::SILVER, tile::SAPPHIRE]);
    for dx in [21, 34] {
        g.world.put(l + dx, top + 7, tile::TORCH);
    }
    carve(g, l + 23, top + 10, l + 29, top + 11, tile::EMBERROCK);
    water(g, l + 23, top + 10, l + 29, top + 11, true);
    fill(g, l + 22, top + 12, l + 30, top + 12, tile::OBSIDIAN);
    // A cave pool down to the left, lit by glowcaps and crystal.
    for x in l - 6..l + 15 {
        let dx = (x - (l + 5)) as f32 / 10.0;
        let roof = top + 6 + (dx * dx * 2.0) as i32 + (hash2(x, 3) % 2) as i32;
        let floor = top + 12 - (dx * dx * 2.0) as i32;
        carve(g, x, roof, x, floor, tile::STONE);
    }
    water(g, l + 2, top + 10, l + 9, top + 13, false);
    for x in [l - 1, l, l + 11, l + 12, l + 13] {
        let yy =
            (top + 6..top + 14).find(|&yy| g.world.solid(x, yy + 1) && !g.world.solid(x, yy)).unwrap_or(top);
        g.world.put(x, yy.min(top + 10), if x == l + 12 { tile::CRYSTAL } else { tile::GLOWCAP });
    }

    let actors = [
        actor(hx as f32 - 1.6, y, 1, Role::Helper, 11).task(Task::Rest),
        actor(hx as f32 + 1.8, y, -1, Role::Guard, 23).weapon(SPEAR_COPPER).garb(GARB_COPPER),
        actor((h0 + 5) as f32 + 0.5, y, 1, Role::Helper, 31).task(Task::Cook(item::STEW)),
        actor((l + 22) as f32 + 0.3, y, 1, Role::Helper, 47).tool(AXE_SILVER).task(Task::Chop((l + 24, y))),
        actor(sx as f32 + 0.5, top + 6, 1, Role::Digger, 53).climbing(),
        actor((l + 3) as f32 + 0.6, top + 4, 1, Role::Digger, 61),
        actor((l + 15) as f32 + 0.5, top + 4, 1, Role::Builder, 71).tool(SHOVEL_STEEL).walking(),
        actor((l + 21) as f32 + 0.5, top + 4, 1, Role::Digger, 13)
            .tool(PICK_COPPER)
            .task(Task::Dig((l + 22, top + 1))),
        actor((l + 35) as f32 + 0.5, top + 4, 1, Role::Builder, 29)
            .task(Task::Build((l + 37, top + 4)))
            .tool(HAMMER_COPPER)
            .swing(1.1),
        actor((l + 35) as f32 + 0.5, top + 9, 1, Role::Digger, 83)
            .tool(PICK_SILVER)
            .task(Task::Dig((l + 37, top + 8))),
        actor((l + 18) as f32 + 0.5, top + 9, -1, Role::Digger, 97)
            .tool(PICK_COPPER)
            .task(Task::Dig((l + 15, top + 8))),
    ];
    cast(g, &actors);
    g.player.teleport(vec2(hx as f32 - 3.5, y as f32 + 1.0));
    g.player.facing = 1;
    g.time = g.night_start() + 0.01;
    sky(g, 0.0, 0.2, 0.0);
    g.keep_world();
    s.cam.zoom = if close { 4.0 } else { 5.0 };
    s.cam.pos =
        if close { vec2((l + 20) as f32, top as f32 + 2.0) } else { vec2((l + 20) as f32, top as f32 + 2.4) };
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    act(g, 5, Do::Stretch);
    roll(g, s, 3.0, &actors, &idle);
    let lurk = g.spawn_mob(creature("shade"), vec2((l + 1) as f32 + 0.5, (top + 10) as f32), false);
    roll(g, s, 0.05, &actors, &idle);
    anchor(g, lurk, vec2((l + 1) as f32 + 0.5, (top + 10) as f32), 1);
    s.fx.rings.clear();
}

/// Solid rock around (`cx`, `cy`), darker and hotter further down.
fn bedrock(g: &mut Game, cx: i32, cy: i32, rx: i32, ry: i32) {
    for x in cx - rx..=cx + rx {
        for y in cy - ry..=cy + ry {
            let d = y - cy + (hash2(x / 4, 9) % 3) as i32;
            let h = hash2(x / 2, y / 2) % 100;
            let (rock, wall) = if d < -4 {
                (if h < 20 { tile::GRANITE } else { tile::STONE }, tile::STONE)
            } else if d < 4 {
                (if h < 8 { tile::AMBERROCK } else { tile::STONE }, tile::STONE)
            } else {
                (if h < 18 { tile::OBSIDIAN } else { tile::EMBERROCK }, tile::EMBERROCK)
            };
            g.world.put(x, y, rock);
            g.world.set_liquid(x, y, 0, false);
            g.world.put_wall(x, y, wall);
        }
    }
}

/// Puts a clump of ore into the rock: `kinds` cycle by a hash so the vein looks mixed.
fn vein(g: &mut Game, x0: i32, y0: i32, x1: i32, y1: i32, kinds: &[u8]) {
    for x in x0..=x1 {
        for y in y0..=y1 {
            if g.world.solid(x, y) {
                let h = hash2(x * 3, y * 5) as usize;
                if !h.is_multiple_of(5) {
                    g.world.put(x, y, kinds[h / 5 % kinds.len()]);
                }
            }
        }
    }
}

/// Digging deep: a shaft through the rock with a miner at every level, lamps, a rich vein and heat
/// from below.
fn deep(g: &mut Game, s: &mut Studio) {
    use crate::sim::db::item::{PICK_COPPER, PICK_SILVER, PICK_STEEL, SHOVEL_STEEL};
    let cx = g.world.hearth.0 + 70;
    let cy = g.world.surface_at(cx) + 60;
    bedrock(g, cx, cy, 30, 18);
    // The shaft, with a ladder all the way and a platform at each landing.
    tunnel(g, cx - 1, cx + 1, cy + 4, 24);
    for y in cy - 18..=cy + 4 {
        g.world.put(cx, y, tile::LADDER);
    }
    // Left gallery, ending at copper.
    tunnel(g, cx - 11, cx - 2, cy - 5, 4);
    vein(g, cx - 15, cy - 9, cx - 12, cy - 4, &[tile::COPPER, tile::COPPER, tile::GARNET]);
    vein(g, cx - 10, cy - 1, cx - 7, cy + 1, &[tile::COPPER, tile::QUARTZ]);
    // Right gallery, ending at silver and sapphire.
    tunnel(g, cx + 2, cx + 11, cy + 1, 4);
    vein(g, cx + 12, cy - 3, cx + 17, cy + 2, &[tile::SILVER, tile::SAPPHIRE, tile::SILVER, tile::GARNET]);
    // A pocket of crystal up on the right, cold light against the lamps.
    for x in cx + 5..=cx + 13 {
        let dx = (x - (cx + 9)) as f32 / 4.5;
        let h = (3.0 * (1.0 - dx * dx)).max(1.0) as i32;
        carve(g, x, cy - 6 - h, x, cy - 6, tile::STONE);
    }
    for (x, t) in [
        (cx + 6, tile::CRYSTAL),
        (cx + 7, tile::GLOWCAP),
        (cx + 9, tile::CRYSTAL),
        (cx + 10, tile::CRYSTAL),
        (cx + 12, tile::GLOWCAP),
    ] {
        g.world.put(x, cy - 6, t);
    }
    // The bottom chamber, with emberglass in its floor and lava beneath.
    tunnel(g, cx - 9, cx + 9, cy + 7, 4);
    vein(g, cx - 4, cy + 8, cx + 1, cy + 9, &[tile::EMBERGLASS, tile::EMBERROCK]);
    carve(g, cx + 4, cy + 9, cx + 22, cy + 11, tile::EMBERROCK);
    water(g, cx + 4, cy + 10, cx + 22, cy + 11, true);
    fill(g, cx + 3, cy + 8, cx + 9, cy + 8, tile::OBSIDIAN);
    for (x, y) in [
        (cx - 8, cy - 7),
        (cx - 3, cy - 7),
        (cx + 5, cy - 1),
        (cx + 9, cy - 1),
        (cx - 7, cy + 5),
        (cx + 7, cy + 5),
    ] {
        g.world.put(x, y, tile::TORCH);
    }
    for x in [cx - 1, cx + 1] {
        g.world.put(x, cy - 5, tile::PLATFORM);
        g.world.put(x, cy + 1, tile::PLATFORM);
    }
    for (x, y, t) in
        [(cx - 8, cy - 5, tile::CRYSTAL), (cx - 8, cy + 7, tile::CHEST), (cx + 4, cy + 1, tile::BARREL)]
    {
        g.world.put(x, y, t);
    }

    let actors = [
        actor((cx - 11) as f32 + 0.5, cy - 5, -1, Role::Digger, 13)
            .tool(PICK_COPPER)
            .task(Task::Dig((cx - 12, cy - 6))),
        actor((cx - 6) as f32 + 0.5, cy - 5, -1, Role::Builder, 29).tool(SHOVEL_STEEL).walking(),
        actor(cx as f32 + 0.5, cy - 2, 1, Role::Digger, 41).climbing(),
        actor((cx + 11) as f32 + 0.5, cy + 1, 1, Role::Digger, 57)
            .tool(PICK_SILVER)
            .task(Task::Dig((cx + 12, cy))),
        actor((cx + 6) as f32 + 0.5, cy + 1, 1, Role::Helper, 67).walking(),
        actor((cx - 5) as f32 + 0.5, cy + 7, 1, Role::Digger, 79)
            .tool(PICK_STEEL)
            .task(Task::Dig((cx - 4, cy + 8))),
    ];
    cast(g, &actors);
    g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: PICK_STEEL, n: 1 });
    g.player.sel = 0;
    g.player.teleport(vec2(cx as f32 - 0.5, (cy + 8) as f32));
    g.player.facing = -1;
    g.time = 0.4;
    g.keep_world();
    s.cam.zoom = 4.0;
    s.cam.pos = vec2(cx as f32 + 0.5, cy as f32 + 0.6);
    let dig = Input { aim: vec2(cx as f32 - 1.5, (cy + 8) as f32 + 0.5), main: true, ..Default::default() };
    roll(g, s, 2.6, &actors, &dig);
}

/// A giant beast in the middle of a fight with the crew: the player leaping in with a blade,
/// spears and axes swinging from both sides, burning arrows in the air and numbers flying off it.
/// `fight_hog`, `fight_wolf`, `fight_maw`, `fight_moth`.
fn fight(g: &mut Game, s: &mut Studio, beast: &str, extra: f32) {
    use crate::sim::db::item::{
        AXE_STEEL, BLADE_EMBER, BLADE_SILVER, BOW_SILVER, GARB_STEEL, SPEAR_STEEL, TORCH,
    };
    use crate::sim::mobs::{Shot, ShotKind};
    let (name, climate, time, rain) = match beast {
        "hog" => ("thunderhog", 0, 0.64, 0.0),
        "wolf" => ("rime_mother", 1, 0.8, 0.5),
        "maw" => ("dune_maw", 3, 0.62, 0.0),
        _ => ("moth_regent", 2, 0.8, 0.0),
    };
    let x0 = open_country(g, climate);
    g.player.teleport(vec2(x0 as f32 + 0.5, 0.0));
    g.keep_world();
    let top = g.world.surface_at(x0);
    ground(g, x0 - 30, x0 + 30, top, 10, 24);
    let y = top - 1;
    let flying = name == "moth_regent";
    // A camp behind the crew, a knoll for the archer, trees around.
    g.world.put(x0 - 6, y, tile::CAMPFIRE);
    let grass = g.world.get(x0, top);
    for x in x0 - 3..x0 {
        g.world.put(x, y, grass);
        g.world.put(x, top, g.world.get(x0, top + 1));
    }
    for (dx, h) in [(-10, 7), (13, 8), (17, 5)] {
        if climate == 3 {
            for k in 0..h / 2 {
                g.world.put(x0 + dx, y - k, tile::CACTUS);
            }
        } else {
            crate::sim::worldgen::grow_tree(&mut g.world, x0 + dx, y, h);
        }
    }
    let fx = x0 as f32;
    let actors = [
        actor(fx + 2.4, y, 1, Role::Guard, 23).weapon(SPEAR_STEEL).garb(GARB_STEEL).swing(1.7),
        actor(fx + 9.3, y, -1, Role::Builder, 37).weapon(AXE_STEEL).swing(1.4),
        actor(fx - 1.5, y - 1, 1, Role::Guard, 51).weapon(BOW_SILVER),
        actor(fx - 4.2, y, 1, Role::Helper, 66).tool(TORCH),
        actor(fx + 11.0, y, -1, Role::Guard, 81).weapon(BLADE_SILVER).swing(1.1),
    ];
    cast(g, &actors);
    g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: BLADE_EMBER, n: 1 });
    g.player.sel = 0;
    g.player.teleport(vec2(fx + 3.9, top as f32 - 1.3));
    g.player.facing = 1;
    g.time = time;
    sky(g, rain, 0.6, 0.0);
    g.keep_world();
    let anchor = if flying { vec2(fx + 6.4, top as f32 - 2.6) } else { vec2(fx + 6.4, top as f32) };
    let b = g.spawn_mob(creature(name), anchor, false);
    s.cam.zoom = 5.0;
    s.cam.pos = vec2(fx + 4.0, top as f32 - 4.4);
    let hit = Input { aim: anchor - vec2(0.0, 1.0), main: true, ..Default::default() };
    let mut n = 0u32;
    roll_with(g, s, 2.4 + extra, &actors, &hit, &mut |g, s| {
        n += 1;
        let m = &mut g.mobs[b];
        m.hp = m.def().hp;
        let bob = if flying { (n as f32 * DT * 3.0).sin() * 0.3 } else { 0.0 };
        m.body.pos = anchor + vec2(0.0, bob);
        m.body.was = m.body.pos;
        m.body.vel = Vec2::ZERO;
        m.facing = -1;
        let c = m.body.center();
        // The crew land blows in turn; the bow looses a burning arrow every so often.
        if n.is_multiple_of(31) {
            let side = if n.is_multiple_of(62) { -1.0 } else { 1.0 };
            let dmg = 18 + hash2(n as i32, 5) % 30;
            let at = c + vec2(side * 1.1, -0.4);
            s.fx.word(at, dmg.to_string(), [255, 236, 150], 0.8, false);
            s.fx.burst(at, [255, 220, 160], 8, 2.0, 1.0, 6.0);
        }
        if n % 36 == 5 {
            let from = vec2(fx - 1.0, top as f32 - 2.1);
            let v = (c - from).normalize() * 24.0 - vec2(0.0, 2.5);
            g.shots.push(Shot::new(ShotKind::Arrow { burn: true }, from, v, 0.0, true));
        }
    });
    // The white of a hit is too much for a still; keep the colours, and only the crew's numbers.
    g.mobs[b].hurt = 0.0;
    g.player.invuln = 0.0;
    s.fx.hurt = 0.0;
    s.fx.words.retain(|w| w.color != [255, 96, 88]);
    s.fx.rings.clear();
}

/// A spot well inside a country of the given climate, nearest the Hearth.
fn open_country(g: &Game, climate: u8) -> i32 {
    let h = g.world.hearth.0;
    (0..4000)
        .step_by(10)
        .flat_map(|d| [h + 60 + d, h - 60 - d])
        .find(|&x| (-50..=50).step_by(10).all(|d| g.world.climate_at(x + d) == climate))
        .unwrap_or(h + 40)
}

/// Floating numbers and words, drawn the way the game draws them over the world.
pub fn words(s: &Studio) -> crate::gfx::renderer::Batch {
    use crate::ui::pen::{Pen, Pointer};
    let mut b = crate::gfx::renderer::Batch::default();
    let win = vec2(s.size.0 as f32, s.size.1 as f32);
    let mut p = Pen::new(&s.atlas, &mut b, win, Pen::scale_for(win), Pointer::default(), 0.0);
    crate::ui::say::words(&mut p, &s.cam, win, &s.fx.words, &s.fx.life.said, &[]);
    p.finish();
    b
}

/// Sets the weather and holds it there for the length of the scene.
pub(super) fn sky(g: &mut Game, rain: f32, wind: f32, fog: f32) {
    let n = &mut g.ext.nature;
    n.sky = u8::from(rain > 0.05);
    n.spell = 1.0e6;
    n.wind_to = wind;
    n.fog_day = if fog > 0.0 { g.day } else { 0 };
    let w = &mut n.weather;
    (w.rain, w.wind, w.fog, w.storm, w.flash) = (rain, wind, fog, false, 99.0);
}

/// Fireflies drifting over an area: small warm lights that live a few seconds.
fn fireflies(s: &mut Studio, x0: f32, y0: f32, x1: f32, y1: f32, n: u32) {
    for i in 0..n {
        let h = |k: u32| (hash2(i as i32, k as i32) % 1000) as f32 / 1000.0;
        s.fx.parts.push(crate::gfx::fx::Part {
            pos: vec2(x0 + (x1 - x0) * h(1), y0 + (y1 - y0) * h(2)),
            vel: vec2(h(3) - 0.5, h(4) - 0.5) * 0.6,
            life: 4.0,
            max: 5.0,
            size: if h(5) < 0.3 { 2.0 } else { 1.0 },
            color: [255, 236, 140],
            glow: 1.0,
            grav: 0.0,
            collide: false,
        });
    }
}

/// Holds a creature where the scene wants it while it keeps moving its limbs.
fn anchor(g: &mut Game, i: usize, at: Vec2, facing: i8) {
    let m = &mut g.mobs[i];
    m.hp = m.def().hp;
    m.body.pos = at;
    m.body.was = at;
    m.body.vel = Vec2::ZERO;
    m.facing = facing;
    m.hurt = 0.0;
}

/// A house that stands whole: a row of stone in the ground, brick walls from there up to the roof with a door at both
/// ends and a window on every floor, boards behind all of it, and a chimney. The floor is at `y` (the row people stand
/// in), with rooms of `storey` rows stacked `floors` high, at least 4 rows for a wall over the door. Returns the row of
/// each floor, bottom first.
pub(super) fn house(g: &mut Game, x0: i32, x1: i32, y: i32, storey: i32, floors: i32) -> Vec<i32> {
    let storey = storey.max(4);
    let mut rows = vec![];
    for x in x0..=x1 {
        g.world.put(x, y + 1, tile::GRANITE);
        g.world.put_wall(x, y + 1, tile::STONE);
    }
    for f in 0..floors {
        let fy = y - f * (storey + 1);
        rows.push(fy);
        // The row between two storeys belongs to the house like any other.
        carve(g, x0, fy - storey + 1, x1, fy + i32::from(f > 0), tile::PLANKS);
        if f > 0 {
            for x in x0 + 1..x1 {
                g.world.put(x, fy + 1, tile::PLATFORM);
            }
        }
        for yy in fy - storey + 1..=fy + i32::from(f > 0) {
            for x in [x0, x1] {
                let t = match fy - yy {
                    0 | 1 if f == 0 => tile::DOOR,
                    1 | 2 if f > 0 => tile::GLASS,
                    _ => tile::BRICK,
                };
                g.world.put(x, yy, t);
            }
        }
    }
    let roof = y - floors * (storey + 1) + 1;
    for x in x0..=x1 {
        g.world.put(x, roof, tile::PLANKS);
    }
    // A stepped roof.
    for k in 0..2 {
        for x in x0 - 1 + k * 2..=x1 + 1 - k * 2 {
            g.world.put(x, roof - 1 - k, tile::ROOF);
        }
    }
    for yy in roof - 4..roof - 2 {
        g.world.put(x1 - 2, yy, tile::BRICK);
    }
    rows
}

/// Night raid: Dimmers at the door of a lit house, the crew holding them back with torches and
/// spears, a firepot in the air.
fn raid(g: &mut Game, s: &mut Studio, extra: f32) {
    use crate::sim::db::item::{BLADE_SILVER, GARB_COPPER, GARB_STEEL, SPEAR_COPPER, SPEAR_STEEL, TORCH};
    use crate::sim::mobs::{Shot, ShotKind};
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let y = top - 1;
    ground(g, hx - 30, hx + 40, top, 10, 24);
    g.world.put(hx, y, tile::HEARTH);
    let (h0, h1) = (hx + 3, hx + 12);
    house(g, h0, h1, y, 4, 1);
    g.world.put(h1, y, tile::DOOR_OPEN);
    g.world.put(h1, y - 1, tile::DOOR_OPEN);
    for (dx, t) in [(2, tile::BED), (5, tile::TABLE), (7, tile::CHEST)] {
        g.world.put(h0 + dx, y, t);
    }
    g.world.put(h0 + 4, y - 3, tile::PAPERLAMP);
    g.world.put(h1 + 3, y, tile::LAMPPOST);
    crate::sim::worldgen::grow_tree(&mut g.world, h1 + 17, y, 7);
    crate::sim::worldgen::grow_tree(&mut g.world, hx - 4, y, 6);
    g.world.put(h1 + 10, y, tile::TALLGRASS);
    // A rock the slinger stands on.
    for xx in h1 + 12..=h1 + 13 {
        g.world.put(xx, y, tile::GRANITE);
    }
    let x = h1 as f32;
    let actors = [
        actor(x + 4.6, y, 1, Role::Guard, 23).weapon(SPEAR_STEEL).garb(GARB_STEEL).swing(1.6),
        actor(x + 2.2, y, 1, Role::Guard, 37).weapon(SPEAR_COPPER).garb(GARB_COPPER).swing(1.3).lift(0.9),
        actor(x + 0.6, y, 1, Role::Helper, 66).tool(TORCH),
        actor(x - 2.5, y, 1, Role::Builder, 81).weapon(BLADE_SILVER).swing(0.9),
    ];
    cast(g, &actors);
    g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: TORCH, n: 1 });
    g.player.sel = 0;
    g.player.teleport(vec2(x + 3.4, top as f32 - 1.5));
    g.player.facing = 1;
    g.time = 0.8;
    sky(g, 0.25, -0.5, 0.0);
    g.keep_world();
    let foes = [
        ("dimmer_brute", x + 6.5, 0.0),
        ("dimmer", x + 7.6, -1.7),
        ("dimmer", x + 9.6, 0.0),
        ("dimmer", x + 10.7, -0.9),
        ("dimmer_slinger", x + 12.8, -1.0),
        ("madam_snuff", x + 14.9, 0.0),
        ("dimmer", x + 16.6, 0.0),
    ];
    let ids: Vec<usize> =
        foes.iter().map(|f| g.spawn_mob(creature(f.0), vec2(f.1, top as f32), true)).collect();
    s.cam.zoom = 5.0;
    s.cam.zoom = 6.0;
    s.cam.pos = vec2(x + 6.0, top as f32 - 3.9);
    let hit = Input { aim: vec2(x + 6.0, top as f32 - 1.0), main: true, ..Default::default() };
    let mut n = 0u32;
    roll_with(g, s, 2.0 + extra, &actors, &hit, &mut |g, s| {
        n += 1;
        for (i, f) in ids.iter().zip(&foes) {
            anchor(g, *i, vec2(f.1, top as f32 + f.2), -1);
        }
        if n % 40 == 10 {
            let from = vec2(x + 12.6, top as f32 - 2.6);
            g.shots.push(Shot::new(ShotKind::Spit, from, vec2(-11.0, -3.0), 0.0, false));
        }
        if n.is_multiple_of(29) {
            let at = vec2(x + 6.4 - 0.4, top as f32 - 1.6);
            s.fx.word(at, (9 + hash2(n as i32, 2) % 14).to_string(), [255, 236, 150], 0.8, false);
            s.fx.burst(at, [255, 200, 140], 6, 2.0, 1.0, 5.0);
        }
    });
    g.player.invuln = 0.0;
    s.fx.hurt = 0.0;
    s.fx.words.retain(|w| w.color != [255, 96, 88]);
    s.fx.rings.clear();
}

/// Home at dusk: a two-storey house cut open, someone cooking, someone at the bench, someone at
/// the table. Upstairs one reads and one is ready for bed.
fn home(g: &mut Game, s: &mut Studio) {
    use crate::sim::db::item::HAMMER_COPPER;
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let y = top - 1;
    ground(g, hx - 30, hx + 50, top, 10, 30);
    g.world.put(hx, y, tile::HEARTH);
    let (h0, h1) = (hx + 6, hx + 19);
    let rows = house(g, h0, h1, y, 4, 2);
    let up = rows[1];
    // Downstairs: kitchen, table, workbench, stores. Upstairs: beds, books, a clock.
    for (dx, t) in [(1, tile::KITCHEN), (4, tile::TABLE), (9, tile::WORKBENCH), (12, tile::BARREL)] {
        g.world.put(h0 + dx, y, t);
    }
    for (dx, t) in [
        (1, tile::BED),
        (4, tile::BED),
        (6, tile::RUG),
        (7, tile::RUG),
        (9, tile::BOOKCASE),
        (11, tile::CLOCK),
    ] {
        g.world.put(h0 + dx, up, t);
    }
    for (dx, yy, t) in [
        (3, y - 3, tile::PAPERLAMP),
        (10, y - 3, tile::PAPERLAMP),
        (7, up - 3, tile::PAPERLAMP),
        (12, up - 1, tile::PAINTING),
        (3, up - 1, tile::SHELF),
        (12, y - 1, tile::SHELF),
    ] {
        g.world.put(h0 + dx, yy, t);
    }
    for yy in up + 1..=y {
        g.world.put(h0 + 7, yy, tile::LADDER);
    }
    g.world.put(h1 + 2, y, tile::LAMPPOST);
    crate::sim::worldgen::grow_tree(&mut g.world, h1 + 5, y, 6);
    crate::sim::worldgen::grow_tree(&mut g.world, h0 - 4, y, 7);
    let x = h0 as f32;
    let actors = [
        actor(x + 3.3, y, -1, Role::Helper, 31).task(Task::Cook(item::STEW)),
        actor(x + 6.0, y, -1, Role::Grower, 45).task(Task::Eat),
        actor(x + 11.6, y, -1, Role::Builder, 57)
            .task(Task::Build((h0 + 10, y)))
            .tool(HAMMER_COPPER)
            .swing(1.2),
        actor(x + 6.2, up, -1, Role::Digger, 61),
        actor(x + 10.7, up, -1, Role::Helper, 73),
        actor(x + 7.5, y - 2, 1, Role::Digger, 87).climbing(),
    ];
    cast(g, &actors);
    g.player.teleport(vec2(hx as f32 + 2.0, top as f32));
    g.player.facing = 1;
    g.time = g.night_start() + 0.03;
    sky(g, 0.0, 0.2, 0.0);
    g.keep_world();
    s.cam.zoom = 6.0;
    s.cam.pos = vec2(x + 6.5, y as f32 - 3.4);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    act(g, 3, Do::Yawn);
    act(g, 4, Do::Read);
    roll(g, s, 2.0, &actors, &idle);
}

/// Every size of a growing tree side by side, from a sprout to a grown one.
fn nursery(g: &mut Game, s: &mut Studio, climate: u8) {
    let x0 = open_country(g, climate);
    g.player.teleport(vec2(x0 as f32 + 0.5, 0.0));
    g.keep_world();
    let top = g.world.surface_at(x0);
    ground(g, x0 - 30, x0 + 30, top, 10, 26);
    for step in 0..crate::sim::growth::SAPLING_STEPS {
        let x = x0 - 16 + i32::from(step) * 3;
        g.world.put(x, top - 1, tile::SAPLING);
        g.world.set_meta(x, top - 1, step);
    }
    for (dx, h) in [(-3, 3), (3, 4), (9, 5), (15, 7)] {
        crate::sim::worldgen::grow_tree(&mut g.world, x0 + dx, top - 1, h);
    }
    s.run(g, 0.2, &Input { aim: vec2(x0 as f32, top as f32 - 2.0), ..Default::default() });
    s.cam.zoom = 2.6;
    s.cam.pos = vec2(x0 as f32, top as f32 - 6.0);
}

/// Machines at work under a hill: a lever, wires, a drill, belts, a lamp, a funnel, gates and a mixing stone.
fn works(g: &mut Game, s: &mut Studio) {
    let x0 = open_country(g, 0);
    g.player.teleport(vec2(x0 as f32 - 9.5, 0.0));
    g.keep_world();
    let top = g.world.surface_at(x0);
    ground(g, x0 - 30, x0 + 30, top, 10, 26);
    let y = top - 1;
    g.player.teleport(vec2(x0 as f32 - 9.5, top as f32));
    let mut put = |dx: i32, up: i32, t, m: u8| {
        g.world.put(x0 + dx, y - up, t);
        g.world.set_meta(x0 + dx, y - up, m);
    };
    put(-11, 0, tile::LEVER, 128);
    for dx in -10..=-4 {
        put(dx, 0, tile::CHIMEWIRE, 0);
    }
    put(-4, 1, tile::CHIMEWIRE, 0);
    put(-4, 2, tile::PULSELAMP, 0);
    put(-7, 1, tile::MUTER, 3);
    put(-7, 2, tile::PULSELAMP, 0);
    put(-3, 0, tile::DRILL, 0);
    for dx in 2..6 {
        put(dx, 0, tile::STONE, 0);
        put(dx, 1, tile::STONE, 0);
    }
    for (k, dx) in (8..12).enumerate() {
        put(dx, 2, tile::BELT, 0);
        put(dx, 0, [tile::BLASTKEG, tile::FUSE, tile::FUSE, tile::FUSE][k], 0);
    }
    put(8, 1, tile::BLASTKEG, 1);
    put(12, 1, tile::FUNNEL, 0);
    put(12, 0, tile::STONE, 0);
    put(-14, 0, tile::ECHOGATE, 1);
    put(16, 0, tile::ECHOGATE, 1);
    put(-17, 0, tile::MIXSTONE, 0);
    put(14, 0, tile::SPRING, 0);
    put(-19, 0, tile::EARSTONE, 0);
    put(-20, 0, tile::SUNSTONE, 0);
    put(-21, 0, tile::PLATE, 0);
    g.ext.works.bowls.push(((x0 - 17, y), item::CLUB));
    g.drop_item(vec2(x0 as f32 + 8.5, y as f32 - 2.4), item::COAL, 3);
    s.run(g, 0.7, &Input { aim: vec2(x0 as f32, y as f32), ..Default::default() });
    s.cam.zoom = 2.6;
    s.cam.pos = vec2(x0 as f32 - 2.0, top as f32 - 4.0);
}

/// Felling in a country of the given climate: the tree mid-fall, the cutter by the stump, others
/// at work and something watching from the trees.
fn fell(g: &mut Game, s: &mut Studio, climate: u8, extra: f32) {
    use crate::sim::db::item::{AXE_STEEL, SHOVEL_STEEL, SPEAR_COPPER};
    let x0 = open_country(g, climate);
    g.player.teleport(vec2(x0 as f32 + 0.5, 0.0));
    g.keep_world();
    let top = g.world.surface_at(x0);
    let y = top - 1;
    ground(g, x0 - 30, x0 + 30, top, 10, 26);
    for (dx, h) in [(-9, 6), (-5, 7), (4, 7), (12, 5), (15, 6)] {
        crate::sim::worldgen::grow_tree(&mut g.world, x0 + dx, y, h);
    }
    g.world.put(x0 - 1, y, tile::STUMP);
    g.world.put(x0 + 9, y, tile::CAMPFIRE);
    g.world.put(x0 - 2, y, tile::TALLGRASS);
    let fx = x0 as f32;
    let actors = [
        actor(fx + 2.4, y, 1, Role::Helper, 47).tool(AXE_STEEL),
        actor(fx - 3.0, y, 1, Role::Builder, 59).tool(SHOVEL_STEEL).walking(),
        actor(fx + 8.0, y, 1, Role::Guard, 71).weapon(SPEAR_COPPER),
        actor(fx + 10.3, y, -1, Role::Grower, 83).task(Task::Rest),
    ];
    cast(g, &actors);
    g.player.teleport(vec2(fx - 7.0, top as f32));
    g.player.facing = 1;
    g.time = if climate == 1 { 0.5 } else { 0.64 };
    if climate == 1 {
        sky(g, 0.7, -0.4, 0.0);
    } else {
        sky(g, 0.0, 0.3, 0.0);
    }
    g.keep_world();
    s.cam.zoom = 5.0;
    s.cam.pos = vec2(fx + 3.0, top as f32 - 4.6);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    roll(g, s, 2.0, &actors, &idle);
    // The last blow, and the tree starts to go.
    g.kin[0].swing = 0.0;
    g.fell(x0 + 4, y, fx + 2.0, true);
    roll(g, s, if climate == 1 { 1.6 } else { 1.8 } + extra, &actors, &idle);
    g.kin[0].swing = 0.35;
    if climate == 1 {
        let wolf = g.spawn_mob(creature("frostwolf"), vec2(fx + 15.5, top as f32), false);
        anchor(g, wolf, vec2(fx + 15.5, top as f32), -1);
    }
}

/// Dawn at a lake: the player fishing off a pier, a Kin by the fire, fireflies over the water.
/// `big`: later in the day, with a heavy trout at the top of its leap.
fn fishing(g: &mut Game, s: &mut Studio, extra: f32, big: bool) {
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let y = top - 1;
    let x0 = hx + 14;
    ground(g, hx - 30, hx + 60, top, 10, 26);
    // The lake: a long bowl of water a step below the bank.
    for x in x0..x0 + 34 {
        let d = ((x - (x0 + 17)) as f32 / 17.0).abs();
        let depth = (6.0 * (1.0 - d.powi(4))).round() as i32 + 1;
        g.world.put(x, top, tile::AIR);
        g.world.put_wall(x, top, 0);
        for yy in top + 1..top + 1 + depth {
            g.world.put(x, yy, tile::AIR);
            g.world.put_wall(x, yy, 0);
            g.world.set_liquid(x, yy, FULL, false);
        }
        g.world.put(x, top + 1 + depth, tile::SAND);
    }
    // A pier out over the water.
    for x in x0..x0 + 6 {
        g.world.put(x, top, tile::PLATFORM);
    }
    for (dx, t) in [(-1, tile::TALLGRASS), (-3, tile::FLOWER), (-9, tile::FLOWER), (35, tile::TALLGRASS)] {
        g.world.put(x0 + dx, y, t);
    }
    g.world.put(x0 - 3, y, tile::CAMPFIRE);
    g.world.put(x0 - 6, y, tile::LAMPPOST);
    crate::sim::worldgen::grow_tree(&mut g.world, x0 - 8, y, 6);
    crate::sim::worldgen::grow_tree(&mut g.world, x0 + 36, y, 8);
    let fx = x0 as f32;
    let actors = [
        actor(fx - 4.4, y, 1, Role::Grower, 19).task(Task::Rest),
        actor(fx - 1.4, y, if big { 1 } else { -1 }, Role::Helper, 33).task(Task::Eat),
    ];
    cast(g, &actors);
    g.player.teleport(vec2(fx + 5.2, top as f32));
    g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_WOOD, n: 1 });
    g.player.sel = 0;
    g.player.facing = 1;
    g.time = if big { 0.1 } else { 0.975 };
    sky(g, 0.0, 0.1, 0.0);
    g.keep_world();
    s.cam.zoom = 6.0;
    s.cam.pos = vec2(fx + if big { 6.4 } else { 4.0 }, top as f32 - 2.6);
    let water = vec2(fx + 13.0, top as f32 + 1.0);
    let look = Input { aim: water, ..Default::default() };
    roll(g, s, 0.5, &actors, &look);
    roll(g, s, DT * 1.01, &actors, &Input { aim: water, main: true, main_hit: true, ..Default::default() });
    roll(g, s, 1.6 + if big { 0.0 } else { extra }, &actors, &look);
    if !big {
        fireflies(s, fx - 5.0, top as f32 - 4.0, fx + 14.0, top as f32 - 0.5, 22);
        return;
    }
    if let Some(l) = &mut g.ext.nature.line {
        let mut f = Fight::new(0, 8.6, 7.0, l.bobber, 3);
        (f.mood, f.next, f.left, f.ten) = (Mood::Jump, Mood::Run, 1.0, 0.55);
        l.fight = Some(f);
    }
    pose(g, &[Do::Point, Do::Cheer], 3.0);
    roll(g, s, 0.5 + extra, &actors, &look);
}

/// Has one of the cast do something for as long as a scene runs.
fn act(g: &mut Game, n: usize, what: Do) {
    let id = g.kin[n].id;
    g.act(id, what, 30.0);
}

/// Has the crew do something for a while, the first in the cast the first thing and so on.
fn pose(g: &mut Game, what: &[Do], secs: f32) {
    let ids: Vec<u32> = g.kin.iter().map(|k| k.id).collect();
    for (id, act) in ids.into_iter().zip(what) {
        g.act(id, *act, secs);
    }
}

/// An evening by the fire. Two dance, others clap, laugh and warm their hands. One sulks further
/// off, and a friend is on the way with something to eat.
fn fireside(g: &mut Game, s: &mut Studio, extra: f32) {
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let y = top - 1;
    ground(g, hx - 30, hx + 30, top, 10, 26);
    g.world.put(hx, y, tile::HEARTH);
    for (dx, h) in [(-15, 6), (-10, 8), (11, 7), (16, 6)] {
        crate::sim::worldgen::grow_tree(&mut g.world, hx + dx, y, h);
    }
    for (dx, t) in [
        (-8, tile::TALLGRASS),
        (-7, tile::BARREL),
        (3, tile::TABLE),
        (6, tile::FLOWER),
        (9, tile::LAMPPOST),
        (13, tile::TALLGRASS),
    ] {
        g.world.put(hx + dx, y, t);
    }
    let x = hx as f32 + 0.5;
    let actors = [
        actor(x - 4.9, y, 1, Role::Digger, 13),
        actor(x - 3.5, y, -1, Role::Helper, 31),
        actor(x - 1.5, y, 1, Role::Grower, 45),
        actor(x + 1.6, y, -1, Role::Builder, 29),
        actor(x + 2.9, y, -1, Role::Guard, 23),
        actor(x + 5.6, y, 1, Role::Helper, 66),
        actor(x + 7.3, y, 1, Role::Digger, 97),
    ];
    cast(g, &actors);
    g.ext.life.stage.next = u64::MAX;
    g.player.teleport(vec2(x - 6.6, top as f32));
    g.player.facing = 1;
    g.time = g.night_start() + 0.02;
    sky(g, 0.0, 0.2, 0.0);
    g.keep_world();
    s.cam.zoom = 6.0;
    s.cam.pos = vec2(x + 0.4, top as f32 - 2.9);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    roll(g, s, 1.0, &actors, &idle);
    let acts = [Do::Dance, Do::Dance, Do::WarmHands, Do::Clap, Do::Laugh, Do::Offer, Do::Sulk];
    pose(g, &acts, 9.0);
    roll(g, s, 1.5 + extra, &actors, &idle);
}

/// A farewell at nightfall: the light leaves the body and rises, two friends beside it.
fn farewell(g: &mut Game, s: &mut Studio, extra: f32) {
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let y = top - 1;
    ground(g, hx - 10, hx + 60, top, 10, 26);
    let x0 = hx + 24;
    for (dx, h) in [(-11, 7), (-6, 8), (8, 9), (13, 6)] {
        crate::sim::worldgen::grow_tree(&mut g.world, x0 + dx, y, h);
    }
    for (dx, t) in [(-4, tile::FLOWER), (4, tile::TALLGRASS), (6, tile::FLOWER), (-9, tile::TALLGRASS)] {
        g.world.put(x0 + dx, y, t);
    }
    let x = x0 as f32 + 0.5;
    let actors = [
        actor(x, y, 1, Role::Digger, 61),
        actor(x - 2.2, y, 1, Role::Helper, 31),
        actor(x + 2.3, y, -1, Role::Grower, 45),
    ];
    cast(g, &actors);
    g.ext.life.stage.next = u64::MAX;
    g.player.teleport(vec2(x - 4.4, top as f32));
    g.player.facing = 1;
    g.time = g.night_start() + 0.03;
    sky(g, 0.0, 0.1, 0.0);
    g.keep_world();
    s.cam.zoom = 6.0;
    s.cam.pos = vec2(x + 0.6, top as f32 - 2.9);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    roll(g, s, 0.5, &actors, &idle);
    g.lay_to_rest(0);
    pose(g, &[Do::Mourn, Do::Mourn], 9.0);
    roll(g, s, 3.0 + extra, &actors[1..], &idle);
}

/// Open land as it was made, on a dry day, with the player and two of the crew on the way through
/// it. `land<n>@<hour>`, from 0, green woods, to 7, ash.
fn land(g: &mut Game, s: &mut Studio, climate: u8, hour: f32) {
    go_climate(g, s, climate);
    let near = g.player.body.tile().0;
    let w = &g.world;
    let step = |x: i32| (w.surface_at(x) - w.surface_at(x + 1)).abs();
    let taken = |x: i32| {
        w.places.iter().any(|p| (p.x - x).abs() < 34 && p.y < w.surface_at(p.x) + 6)
            || (x - 34..x + 34).step_by(17).any(|x| w.climate_at(x) != climate)
            || (x - 6..x + 3).any(|x| step(x) > 1 || w.liquid(x, w.surface_at(x) - 1).0 > 0)
    };
    // Easy to walk where they are, a bit of up and down around them, and a few trees.
    let dull = |x: &i32| {
        let ups: i32 = (x - 15..x + 15).map(step).sum();
        let trees = (x - 15..x + 15).filter(|x| w.get(*x, w.surface_at(*x) - 1) == tile::TRUNK).count();
        (ups - 7).abs() + (trees as i32 - 4).abs() * 2
    };
    let x = (near - 150..near + 150).filter(|x| !taken(*x)).min_by_key(dull).unwrap_or(near);
    let row = |x: f32| w.surface_at(x.floor() as i32) - 1;
    let fx = x as f32 + 0.5;
    let actors = [
        actor(fx - 2.3, row(fx - 2.3), 1, Role::Guard, 23).walking(),
        actor(fx - 4.0, row(fx - 4.0), 1, Role::Digger, 13).walking(),
    ];
    let feet = row(fx) + 1;
    cast(g, &actors);
    g.mobs.clear();
    g.player.teleport(vec2(fx, feet as f32));
    g.player.facing = 1;
    g.time = if hour > 0.0 { hour } else { 0.22 };
    sky(g, 0.0, 0.2, 0.0);
    g.keep_world();
    s.cam.zoom = 4.0;
    s.cam.pos = vec2(fx + 2.0, feet as f32 - 3.6);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    roll(g, s, 3.0, &actors, &idle);
}

/// The green woods in winter, everybody in a warm coat and hat.
fn coats(g: &mut Game, s: &mut Studio) {
    land(g, s, 0, 0.0);
    for i in 0..g.kin.len() {
        let id = g.kin[i].id;
        g.ext.life.own_mut(id).worn = COAT | WARM_HAT;
    }
    for it in [item::WARM_COAT, item::WARM_HAT] {
        g.player.bag.add(it, 1);
    }
    s.cam.zoom = 6.0;
    s.cam.pos += vec2(-1.8, 1.2);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    for _ in 0..90 {
        g.player.facing = 1;
        s.run(g, DT * 1.01, &idle);
    }
}

/// The roomiest cavern of a biome that is not far from home, and three who have stopped there for
/// a rest by a fire.
fn cavern(g: &mut Game, s: &mut Studio, biome: &str, extra: f32) {
    let named = |b: &BiomeId| format!("{b:?}").to_lowercase() == biome;
    let want = db().biomes.iter().map(|b| b.id).find(named).expect("a biome");
    let regions = (0..30).flat_map(|r| [r, -r]).flat_map(|r| (0..8).map(move |k| (r, k)));
    // `cave_ember@2` is the second one found.
    let found = regions.filter_map(|k| {
        g.world.ensure(k);
        far::floor_in(g, k, |x, y| y > g.world.surface_at(x) + 30 && g.world.biome_at(x, y) == want)
    });
    let Some((x, y)) = found.take(extra.max(1.0) as usize).last() else { return };
    g.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
    g.keep_world();
    let w = &g.world;
    let floor =
        |x: i32| (y - 4..y + 5).find(|&y| !w.solid(x, y) && w.solid(x, y + 1) && w.liquid(x, y).0 == 0);
    let spots: Vec<_> = [2, -3, 4].into_iter().filter_map(|d| Some((x + d, floor(x + d)?))).collect();
    let actors: Vec<_> = spots[1.min(spots.len())..]
        .iter()
        .zip([23, 45])
        .map(|(p, look)| {
            let to = if p.0 < x { 1 } else { -1 };
            actor(p.0 as f32 + 0.5, p.1, to, Role::Digger, look).tool(item::PICK_STEEL).task(Task::Rest)
        })
        .collect();
    if let Some(p) = spots.first() {
        g.world.put(p.0, p.1, tile::CAMPFIRE);
    }
    cast(g, &actors);
    g.mobs.clear();
    g.player.facing = 1;
    s.cam.zoom = 4.0;
    s.cam.pos = vec2(x as f32 + 1.0, y as f32 - 2.2);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, -1.0), ..Default::default() };
    roll(g, s, 2.0, &actors, &idle);
}

/// The nearest lake or pond in the green woods, with a camp on its bank. In summer somebody swims, and with
/// `day=21` they cross the ice and drill it.
/// `angling`: with `day=21` the player fishes through a hole in the ice instead of drilling.
fn lake(g: &mut Game, s: &mut Studio, angling: bool) {
    let home = g.world.hearth.0;
    let woods = |x: i32| g.world.climate_at(x) == 0;
    let near = g.world.waters_near(home - 20_000, home + 20_000).into_iter();
    let Some(k) = near
        .filter(|k| matches!(format!("{:?}", k.kind).as_str(), "Pond" | "Lake"))
        .filter(|k| [k.x - k.half - 20, k.x, k.x + k.half + 20].into_iter().all(woods))
        .min_by_key(|k| (k.x - home).abs())
    else {
        return;
    };
    // The west bank: people stand a row higher there than on the ice.
    let (x0, ice) = (k.x - k.half, k.level);
    g.player.teleport(vec2(x0 as f32 - 1.5, ice as f32 - 1.0));
    g.keep_world();
    g.time = 0.12;
    let frozen = g.world.solid(x0 + 5, ice);
    let row = |x: i32| g.world.surface_at(x) - 1;
    let fx = x0 as f32;
    let mut actors = vec![actor(fx - 4.4, row(x0 - 5), 1, Role::Grower, 45).task(Task::Rest)];
    let fire = (x0 - 3, row(x0 - 3));
    if frozen {
        actors.push(actor(fx + 10.6, ice - 1, -1, Role::Digger, 13).walking());
        actors.push(actor(fx + 2.2, ice - 1, 1, Role::Helper, 31));
    } else {
        actors.push(actor(fx - 1.2, row(x0 - 2), 1, Role::Helper, 31));
    }
    g.world.put(fire.0, fire.1, tile::CAMPFIRE);
    cast(g, &actors);
    g.mobs.clear();
    sky(g, 0.0, 0.1, 0.0);
    s.cam.zoom = 5.0;
    s.cam.pos = vec2(fx + 4.5, ice as f32 - 2.6);
    if frozen && angling {
        let hole = x0 + 7;
        for x in hole..hole + 2 {
            for y in ice..ice + 3 {
                if crate::sim::ice::is_ice(g.world.get(x, y)) {
                    g.break_tile(x, y, 0, true);
                }
            }
        }
        g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ROD_WOOD, n: 1 });
        g.player.sel = 0;
        g.player.teleport(vec2(fx + 4.5, ice as f32));
        g.player.facing = 1;
        s.cam.zoom = 6.0;
        let water = vec2(hole as f32 + 1.0, ice as f32 + 1.5);
        let look = Input { aim: water, ..Default::default() };
        roll(g, s, 0.4, &actors, &look);
        roll(
            g,
            s,
            DT * 1.01,
            &actors,
            &Input { aim: water, main: true, main_hit: true, ..Default::default() },
        );
        return roll(g, s, 2.0, &actors, &look);
    }
    if frozen {
        g.player.bag.0[0] = Some(crate::sim::inv::Stack { id: item::ICE_AUGER, n: 1 });
        g.player.sel = 0;
        g.player.teleport(vec2(fx + 4.75, ice as f32));
    } else {
        g.player.teleport(vec2(fx + 4.5, ice as f32 + 0.8));
    }
    g.player.facing = 1;
    let turn = Input { aim: vec2(fx + 5.5, ice as f32 + 0.5), main: frozen, ..Default::default() };
    roll(g, s, 1.6, &actors, &turn);
}
