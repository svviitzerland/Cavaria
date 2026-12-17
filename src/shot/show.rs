//! Staged scenes for the store page and the README: `cavaria shot show:<name> out.png 7 3200x1440`.
//! Each one builds its own set, places the crew, runs the game a little so swings, sparks and
//! flames are live, and frames the camera on the action.
use super::Studio;
use crate::sim::body::DT;
use crate::sim::db::{creature, item, tile};
use crate::sim::game::Game;
use crate::sim::kin::{Kin, Role, Task};
use crate::sim::player::Input;
use crate::sim::rng::hash2;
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
    asleep: bool,
    climbing: bool,
    walking: bool,
    /// Blows a second, for swings the game would not start on its own (hammers, fights).
    swing: f32,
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
        asleep: false,
        climbing: false,
        walking: false,
        swing: 0.0,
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
    fn asleep(mut self) -> Self {
        self.asleep = true;
        self.task = Task::Sleep;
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
    k.body.pos = vec2(a.x, a.y as f32 + 1.0);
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
    k.asleep = a.asleep;
    k.climbing = a.climbing;
    k.hp = k.max_hp();
    k.food = 90.0;
    k.rest = if a.asleep { 20.0 } else { 90.0 };
    k.downed = 0.0;
    k.follow = false;
}

/// The tiles in view of the camera, for weather and ambient motes.
fn view(s: &Studio) -> (i32, i32, i32, i32) {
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
        let v = view(s);
        s.fx.weather(&g.world, &g.ext.nature.weather, v);
        if g.tick.is_multiple_of(2) {
            s.fx.ambient(&g.world, v);
        }
    }
}

/// Clears a box to air, with a back wall (0 for open sky).
fn carve(g: &mut Game, x0: i32, y0: i32, x1: i32, y1: i32, wall: u8) {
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
fn ground(g: &mut Game, x0: i32, x1: i32, top: i32, depth: i32, sky: i32) {
    for x in x0..=x1 {
        let (grass, soil) = match g.world.climate_at(x) {
            1 => (tile::SNOW, tile::SNOW),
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
    // `name@secs` runs the scene longer, to pick the moment.
    let (name, extra) = name.split_once('@').map_or((name, 0.0), |(n, t)| (n, t.parse().unwrap_or(0.0)));
    g.next_tide = 99;
    g.mobs.clear();
    match name {
        n if n.starts_with("fight_") => fight(g, s, &n[6..], extra),
        "hero" => hero(g, s),
        "deep" => deep(g, s),
        _ => return false,
    }
    true
}

/// Key art: the colony in cross-section at dusk. The Hearth and a lit house above, a tree being
/// cut, and below a shaft, a cellar where someone sleeps, a miner on a vein, a glowing pool, lava
/// and something watching from the dark.
fn hero(g: &mut Game, s: &mut Studio) {
    use crate::sim::db::item::{
        AXE_SILVER, GARB_COPPER, PICK_COPPER, PICK_SILVER, SHOVEL_STEEL, SPEAR_COPPER,
    };
    let (hx, hy) = g.world.hearth;
    let top = hy + 1;
    let l = hx - 6;
    ground(g, l - 8, l + 58, top, 22, 16);
    g.world.put(hx, hy, tile::HEARTH);
    let y = top - 1;
    // The house: brick walls, a roof, lamps, and the rooms people use.
    let (h0, h1) = (l + 11, l + 23);
    carve(g, h0, top - 6, h1, y, tile::PLANKS);
    for x in h0 - 1..=h1 + 1 {
        g.world.put(x, top - 7, tile::ROOF);
    }
    for x in h0..=h1 {
        g.world.put(x, top - 6, tile::PLANKS);
    }
    for yy in top - 5..top {
        g.world.put(h0, yy, if (top - 4..=top - 3).contains(&yy) { tile::GLASS } else { tile::BRICK });
        g.world.put(h1, yy, if yy >= top - 2 { tile::AIR } else { tile::BRICK });
    }
    g.world.put(h1, y, tile::DOOR_OPEN);
    for (dx, t) in [(2, tile::BOOKCASE), (4, tile::TABLE), (7, tile::KITCHEN), (10, tile::WORKBENCH)] {
        g.world.put(h0 + dx, y, t);
    }
    for dx in [3, 9] {
        g.world.put(h0 + dx, top - 5, tile::PAPERLAMP);
    }
    g.world.put(h0 + 6, top - 4, tile::PAINTING);
    // Trees by the house: one being cut, others beyond.
    crate::sim::worldgen::grow_tree(&mut g.world, l + 28, y, 5);
    crate::sim::worldgen::grow_tree(&mut g.world, l + 42, y, 6);
    crate::sim::worldgen::grow_tree(&mut g.world, l + 48, y, 4);
    g.world.put(l + 1, y, tile::LAMPPOST);
    g.world.put(l + 9, y, tile::BARREL);
    for (dx, t) in [(31, tile::TALLGRASS), (33, tile::FLOWER), (38, tile::TALLGRASS), (45, tile::FLOWER)] {
        g.world.put(l + dx, y, t);
    }
    // The shaft: a ladder from the yard down to the deep level.
    let sx = l + 35;
    carve(g, sx - 1, top, sx + 1, top + 11, tile::STONE);
    for yy in top..top + 4 {
        for x in sx - 1..=sx + 1 {
            g.world.put_wall(x, yy, tile::DIRT);
        }
    }
    for yy in top..=top + 11 {
        g.world.put(sx, yy, tile::LADDER);
    }
    // Upper level: a cellar under the Hearth, a gallery on to the shaft.
    tunnel(g, l + 1, l + 47, top + 5, 4);
    g.world.put(l + 3, top + 5, tile::BED);
    g.world.put(l + 6, top + 3, tile::BANNER);
    for (dx, t) in [(8, tile::CHEST), (9, tile::BARREL), (11, tile::SHELF)] {
        g.world.put(l + dx, top + 5, t);
    }
    for dx in [3, 17, 30, 44] {
        g.world.put(l + dx, top + 2, tile::TORCH);
    }
    // Lower level, ending at a rich vein on the right.
    tunnel(g, l + 22, l + 46, top + 11, 4);
    for dy in -4..=1 {
        for dx in 1..=6 {
            let h = hash2(dx, dy) % 7;
            let t = [
                tile::SILVER,
                tile::GARNET,
                tile::SILVER,
                tile::SAPPHIRE,
                tile::STONE,
                tile::SILVER,
                tile::GARNET,
            ][h as usize];
            g.world.put(l + 46 + dx, top + 11 + dy, t);
        }
    }
    for dx in [27, 41] {
        g.world.put(l + dx, top + 8, tile::TORCH);
    }
    // A cave pool down to the left, lit by glowcaps and crystal.
    for x in l + 1..l + 21 {
        let dx = (x - (l + 10)) as f32 / 10.0;
        let roof = top + 8 + (dx * dx * 3.0) as i32 + (hash2(x, 3) % 2) as i32;
        let floor = top + 15 - (dx * dx * 3.0) as i32;
        carve(g, x, roof, x, floor, tile::STONE);
    }
    water(g, l + 6, top + 12, l + 15, top + 16, false);
    for x in [l + 4, l + 16, l + 17, l + 18, l + 19] {
        let yy =
            (top + 8..top + 18).find(|&yy| g.world.solid(x, yy + 1) && !g.world.solid(x, yy)).unwrap_or(top);
        g.world.put(x, yy, if x == l + 18 { tile::CRYSTAL } else { tile::GLOWCAP });
    }
    // A lava pocket under the deep level, glowing up through the floor.
    carve(g, l + 26, top + 13, l + 44, top + 15, tile::STONE);
    water(g, l + 26, top + 14, l + 44, top + 15, true);
    g.world.put(l + 30, top + 13, tile::EMBERGLASS);
    g.world.put(l + 39, top + 13, tile::EMBERGLASS);

    let actors = [
        actor(hx as f32 - 2.0, y, 1, Role::Helper, 11).task(Task::Fireside),
        actor(hx as f32 + 2.5, y, -1, Role::Guard, 23).weapon(SPEAR_COPPER).garb(GARB_COPPER),
        actor((h0 + 6) as f32 + 0.5, y, 1, Role::Helper, 31).task(Task::Cook(item::STEW)),
        actor((l + 26) as f32 + 0.3, y, 1, Role::Helper, 47).tool(AXE_SILVER).task(Task::Chop((l + 28, y))),
        actor(sx as f32 + 0.5, top + 8, 1, Role::Digger, 53).climbing(),
        actor((l + 3) as f32 + 0.8, top + 5, -1, Role::Digger, 61).asleep(),
        actor((l + 22) as f32 + 0.5, top + 5, 1, Role::Builder, 71).tool(SHOVEL_STEEL).walking(),
        actor((l + 45) as f32 + 0.5, top + 11, 1, Role::Digger, 83)
            .tool(PICK_SILVER)
            .task(Task::Dig((l + 47, top + 10))),
        actor((l + 24) as f32 + 0.5, top + 11, -1, Role::Digger, 97)
            .tool(PICK_COPPER)
            .task(Task::Dig((l + 21, top + 10))),
    ];
    cast(g, &actors);
    g.player.teleport(vec2(hx as f32 - 4.5, y as f32 + 1.0));
    g.player.facing = 1;
    g.time = g.night_start() + 0.01;
    g.keep_world();
    s.cam.zoom = 4.0;
    s.cam.pos = vec2((l + 25) as f32, top as f32 + 3.4);
    let idle = Input { aim: g.player.body.center() + vec2(3.0, 0.0), ..Default::default() };
    roll(g, s, 3.0, &actors, &idle);
    let lurk = g.spawn_mob(creature("shade"), vec2((l + 3) as f32, (top + 13) as f32), false);
    roll(g, s, 0.05, &actors, &idle);
    g.mobs[lurk].body.pos = vec2((l + 3) as f32 + 0.5, (top + 13) as f32);
    g.mobs[lurk].body.was = g.mobs[lurk].body.pos;
    g.mobs[lurk].facing = 1;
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

/// A giant beast in the middle of a fight with the crew: the Cantor leaping in with a blade,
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
    let w = &mut g.ext.nature.weather;
    (w.rain, w.wind, w.fog, w.storm, w.flash) = (rain, 0.6, 0.05, false, 99.0);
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
    for w in &s.fx.words {
        let at = s.cam.to_screen(w.at, win) / p.s;
        let a = ((w.t * 5.0).min((w.life - w.t) * 2.5).clamp(0.0, 1.0) * 255.0) as u8;
        p.centered(at.x, at.y - 20.0, 20.0, &w.text, [w.color[0], w.color[1], w.color[2], a]);
    }
    p.finish();
    b
}
