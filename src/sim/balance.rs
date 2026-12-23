//! Plays the hard parts of the game with a simple bot, to keep the difficulty honest.
//! `cargo test --release balance -- --nocapture` prints the figures.
use super::body::DT;
use super::db::{Ai, ItemId, ItemKind, TileId, db, item, item_def, tile, tile_def};
use super::game::{Cmd, Game};
use super::inv::{HOTBAR, Stack};
use super::player::Input;
use super::world::PlaceKind;
use glam::{Vec2, vec2};

struct Fight {
    won: bool,
    secs: f32,
    /// Lowest health seen, as a fraction.
    low: f32,
    deaths: u32,
    /// Shrine strokes reached and the Warden's remaining health when it ended.
    strokes: u32,
    warden: f32,
}

/// A game in which the player stands at a seal shrine with gear fit for that layer.
fn ready(seed: u64, layer: usize) -> Game {
    let mut g = Game::new(seed);
    g.next_tide = 9999;
    for i in 0..layer {
        g.opened[i] = true;
    }
    let gear = [
        (item::BLADE_COPPER, item::GARB_HIDE),
        (item::BLADE_SILVER, item::GARB_COPPER),
        (item::BLADE_STEEL, item::GARB_SILVER),
        (item::BLADE_EMBER, item::GARB_STEEL),
        (item::BLADE_HEART, item::GARB_EMBER),
    ];
    let (blade, garb) = gear[layer];
    g.player.bag.add(blade, 1);
    g.player.sel = g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == blade)).unwrap_or(0);
    g.player.garb = Some(garb);
    g.best_tier = layer as u8 + 2;
    let rows = g.world.below().div_euclid(super::world::H);
    for k in (0..=rows).flat_map(|b| (-1..2).map(move |r| (r, b))) {
        g.world.ensure(k);
    }
    // The perks a colony has picked by the time it reaches this seal, and its key.
    let perks = ["hitters", "thick", "menders", "delvers", "lamps"];
    g.ext.renown.perks = perks.iter().take(1 + layer).map(|p| (*p).to_string()).collect();
    g.stores.add(super::siege::KEYS[layer], 1);
    g.refresh();
    for i in 0..3 {
        g.kin[i].follow = true;
    }
    let p = g
        .world
        .places
        .iter()
        .find(|p| {
            matches!(p.kind, PlaceKind::Seal | PlaceKind::LastSeal) && g.world.layer_index(p.y) == layer
        })
        .map(|p| (p.x, p.y));
    if let Some((x, y)) = p {
        g.command(Cmd::Travel(x + 2, y));
    }
    g.player.hp = g.max_hp();
    g
}

fn fight(seed: u64, layer: usize) -> Fight {
    let mut g = ready(seed, layer);
    g.command(Cmd::Unseal);
    let shrine = g.siege.as_ref().map(|s| s.shrine).expect("the siege begins");
    let home = vec2(shrine.0 as f32 + 0.5, shrine.1 as f32);
    let mut f = Fight { won: false, secs: 0.0, low: 1.0, deaths: 0, strokes: 0, warden: 1.0 };
    while f.secs < 300.0 {
        let me = g.player.body.center();
        // Whoever is smothering the shrine first, then whoever is closest.
        let foe = g
            .mobs
            .iter()
            .filter(|m| m.raider)
            .map(|m| {
                let c = m.body.center();
                let near_shrine = m.def().ai == Ai::Hush && c.distance(home) < 3.0;
                (c, c.distance(me) - if near_shrine { 12.0 } else { 0.0 }, m.def().boss)
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let mut i = Input { aim: home, ..Default::default() };
        let mut go = home.x - me.x;
        if let Some((c, _, boss)) = foe {
            i.aim = c;
            i.main = c.distance(me) < 4.5;
            go = c.x - me.x;
            // Keep the length of a blade away from a Warden.
            if boss && go.abs() < 2.4 {
                go = -go;
            }
            i.jump = c.y < me.y - 1.6;
            i.jump_hit = i.jump && g.tick.is_multiple_of(24);
        }
        i.x = if go.abs() > 1.2 { go.signum() } else { 0.0 };
        g.step(&i);
        g.fx.clear();
        f.secs += DT;
        f.strokes = g.siege.as_ref().map_or(f.strokes, |s| s.strokes);
        f.warden = g.mobs.iter().find(|m| m.def().boss).map_or(f.warden, |m| m.hp / g.mob_max(m));
        f.low = f.low.min(g.player.hp / g.max_hp());
        if g.opened[layer] {
            f.won = true;
            assert!(!g.ended, "no seal ends the world");
            break;
        }
        if g.siege.is_none() {
            f.deaths = g.stats.deaths;
            break;
        }
    }
    f
}

#[test]
fn balance_of_seals() {
    let mut wins = vec![];
    // The last two are close fights: over eight worlds the dice decide, not the game.
    for (layer, worlds) in [8, 8, 8, 48, 48].into_iter().enumerate() {
        let fights: Vec<Fight> = (0..worlds).map(|s| fight(100 + s, layer)).collect();
        let won = fights.iter().filter(|f| f.won).count();
        let avg = |v: fn(&Fight) -> f32| fights.iter().map(v).sum::<f32>() / fights.len() as f32;
        println!(
            "seal {}: won {won}/{worlds}, {:.0} s, lowest health {:.0}%, deaths {}, strokes {:.1}, warden at {:.0}%",
            layer + 1,
            avg(|f| f.secs),
            avg(|f| f.low) * 100.0,
            fights.iter().map(|f| f.deaths).sum::<u32>(),
            avg(|f| f.strokes as f32),
            avg(|f| f.warden) * 100.0
        );
        wins.push((won, fights.len()));
    }
    // A plain bot with the right gear should usually hold the shrine.
    assert!(wins.iter().all(|(won, n)| won * 2 >= *n), "too hard for a prepared player: {wins:?}");
}

#[test]
fn balance_of_ore() {
    // Every mountain must hold several sets of gear of each tier.
    for seed in 0..4 {
        let mut g = Game::new(seed);
        let rows = g.world.below().div_euclid(super::world::H);
        for k in (0..=rows).flat_map(|b| (-1..2).map(move |r| (r, b))) {
            g.world.ensure(k);
        }
        for (name, t, need) in [
            ("coal", tile::COAL, 60),
            ("copper", tile::COPPER, 120),
            ("silver", tile::SILVER, 100),
            ("deepsteel", tile::DEEPSTEEL, 100),
            ("emberglass", tile::EMBERGLASS, 100),
            ("heartstone", tile::HEARTSTONE, 60),
            ("quartz", tile::QUARTZ, 60),
            ("clay", tile::CLAY, 60),
        ] {
            let n = g.world.find_all(t).len();
            if seed == 0 {
                println!("{name}: {n} {:?}", tile_def(t).tier);
            }
            assert!(n >= need, "seed {seed} has only {n} {name}");
        }
    }
    assert!(!db().recipes.is_empty());
}

/// A new world with the basic village an idle player would lay out: a workbench, a kitchen,
/// three beds and a row of planters with a handful of seed.
pub(super) fn village(seed: u64) -> Game {
    let mut g = Game::new(seed);
    let (hx, hy) = g.world.hearth;
    for (dx, t) in
        [(-8, tile::WORKBENCH), (7, tile::KITCHEN), (10, tile::BED), (13, tile::BED), (-12, tile::BED)]
    {
        for k in 0..3 {
            g.world.put(hx + dx + 1 - k, hy, tile::AIR);
            g.world.put(hx + dx + 1 - k, hy + 1, tile::STONE);
        }
        g.world.set(hx + dx, hy, t);
    }
    for x in hx - 22..hx - 14 {
        for y in hy - 3..=hy {
            g.world.put(x, y, tile::AIR);
        }
        g.world.put(x, hy + 1, tile::FARMSOIL);
    }
    g.stores.add(item::BARLEY, 6);
    g
}

/// Twelve days with an idle player who only builds a basic village, counting Kin-seconds spent idle and every reason a Kin gave for it.
/// Also the Kin-seconds spent at hands-on work, at the spot rather than walking to it.
type Watched = (Game, f32, f32, f32, std::collections::BTreeMap<String, u32>, f32);
fn colony_watched(seed: u64) -> Watched {
    colony_watched_days(seed, 12, 0)
}
/// Also counts Kin-seconds spent resting in daylight, which is free time but not work.
/// `nudge` spends a few throws of the dice first: the same world and people, another history.
fn colony_watched_days(seed: u64, days: i32, nudge: u32) -> Watched {
    let mut doing = std::collections::BTreeMap::<String, u32>::new();
    let mut resting = 0.0;
    let mut idle = 0.0;
    let mut awake = 0.0;
    let mut worked = 0.0;
    let mut why = std::collections::BTreeMap::new();
    let mut g = village(seed);
    for _ in 0..nudge {
        g.rng.chance(0.5);
    }
    let (hx, hy) = g.world.hearth;
    for d in 0..days {
        if std::env::var_os("KIN_TRACE").is_some() {
            let b = &g.ext.brain;
            for k in &g.kin {
                println!(
                    "  {} {:?} bed {:?} {:?} lost {} \"{}\"",
                    k.name,
                    k.body.tile(),
                    k.bed,
                    g.doing(k),
                    k.gear.lost,
                    k.thought
                );
            }
            println!(
                "day {d}: idle {idle:.0} of {awake:.0} s, route tiles {}, {} Kin",
                b.nodes.get(),
                g.kin.len()
            );
        }
        // One marked shaft a day keeps the diggers busy.
        g.command(Cmd::Mark(
            super::game::MarkKind::Dig,
            (hx + 18, hy + 1 + d * 2),
            (hx + 20, hy + 3 + d * 2),
        ));
        for _ in 0..(super::game::DAY_SECS / DT) as usize {
            g.step(&Input::default());
            g.fx.clear();
            for k in g.kin.iter().filter(|k| !k.asleep && k.downed <= 0.0) {
                if std::env::var_os("KIN_TRACE").is_some() {
                    let w = g.doing(k).0;
                    let w = w.split(':').next().unwrap_or("").to_string();

                    *doing.entry(w).or_insert(0) += 1;
                }
                awake += DT;
                if k.arrived()
                    && matches!(
                        k.task,
                        super::kin::Task::Dig(_)
                            | super::kin::Task::Chop(_)
                            | super::kin::Task::Build(_)
                            | super::kin::Task::Gather(_)
                            | super::kin::Task::Plant(_)
                            | super::kin::Task::Cook(_)
                            | super::kin::Task::Fetch(_)
                            | super::kin::Task::Deposit
                    )
                {
                    worked += DT;
                }
                if (k.task == super::kin::Task::Rest || k.gear.aid == super::brain::Aid::Break)
                    && g.time < g.night_start() - 0.06
                    && g.tide.is_none()
                    && g.ext.raid.is_none()
                {
                    resting += DT;
                }
                // A guard's round, an expedition or a hand to someone is a walk with a purpose. Every
                // pause along it, a guard's too, is idling.
                if super::census::idle(k) {
                    idle += DT;
                    if !k.gear.stuck.is_empty() {
                        *why.entry(k.gear.stuck.clone()).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    if !doing.is_empty() {
        let mut v: Vec<_> = doing.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("seed {seed} doing: {v:?}");
    }
    (g, idle, awake, resting, why, worked)
}

#[test]
fn balance_of_colony() {
    let mut idle_sum = 0.0;
    for seed in [1, 2, 3, 4] {
        let (g, idle, awake, resting, why, worked) = colony_watched(seed);
        println!(
            "seed {seed}: Kin idle {:.0}% of waking time, resting by day {:.0}%; stuck reasons (ticks): {why:?}",
            idle / awake * 100.0,
            resting / awake * 100.0
        );
        // Nobody hands them a tool: they make their own and find work, and with nothing asked
        // they gather and light the dark nearby. Idle was about a third of the day before homes
        // (30 to 39% on these seeds); it must stay well under that.
        let free = (idle + resting) / awake;
        assert!(resting / awake < 0.12, "seed {seed}: resting {:.0}% of the day", resting / awake * 100.0);
        assert!(free < 0.65, "seed {seed}: Kin free {:.0}% of the day", free * 100.0);
        // One history of one world swings by about seven points either way (36 to 43% on seed 1 with
        // nothing changed but the first throw). Over the limit once, it is the mean of three
        // histories that has to be under it.
        let mut share = idle / awake;
        if share >= 0.22 {
            for nudge in [1, 2] {
                let (_, idle, awake, ..) = colony_watched_days(seed, 12, nudge);
                println!("seed {seed}: again with nudge {nudge}: idle {:.0}%", idle / awake * 100.0);
                share += idle / awake;
            }
            share /= 3.0;
        }
        assert!(share < 0.22, "seed {seed}: Kin idle {:.0}% of the day", share * 100.0);
        idle_sum += share;
        assert!(g.food_days() > 0.0, "seed {seed}: the larder ran dry");
        let died = g.chronicle.iter().filter(|c| c.1.contains(" died.")).count();
        for c in g.chronicle.iter().filter(|c| c.1.contains(" died.")) {
            println!("seed {seed}: day {} {}", c.0, c.1);
        }
        println!(
            "seed {seed}: at work {:.0}% of waking time, {:.0} s of work per Kin-hour; felled {}, stuck {}, laid {}; \
             stores wood {} stone {} coal {} copper {}",
            worked / awake * 100.0,
            worked / awake * 3600.0,
            g.ext.felled,
            g.ext.brain.stuck,
            g.ext.brain.laid,
            g.stores.get(item::WOOD),
            g.stores.get(item::STONE),
            g.stores.get(item::COAL),
            g.stores.get(item::COPPER_ORE)
        );
        println!(
            "seed {seed}: {} Kin, {died} died, {} story lines, renown {}, food {:.1} days, spirits {:.0}",
            g.kin.len(),
            g.chronicle.len(),
            g.ext.renown.level,
            g.food_days(),
            g.kin.iter().map(|k| k.spirits).sum::<f32>() / g.kin.len().max(1) as f32
        );
        if seed == 1 || g.kin.len() < 2 {
            for c in &g.chronicle {
                println!("  day {} {}", c.0, c.1);
            }
        }
        assert!(g.kin.len() >= 2, "seed {seed}: the colony collapsed");
        assert!(g.chronicle.len() > 10, "seed {seed}: nothing happens");
    }
    // Version 0.1.0 averaged 27% here and as much as 37%. Eight seeds average under 10% now.
    let mean = idle_sum / 4.0;
    println!("mean idle {:.0}%", mean * 100.0);
    assert!(mean < 0.15, "Kin idle {:.0}% of the day on average", mean * 100.0);
}

/// Uses whatever is held on a tile until it changes. Returns the seconds it took.
fn work_on(g: &mut Game, x: i32, y: i32) -> f32 {
    let was = g.world.get(x, y);
    let mut t = 0.0;
    while g.world.get(x, y) == was && t < 30.0 {
        let aim = super::game::tile_center(x, y);
        g.step(&Input { aim, main: true, ..Default::default() });
        t += DT;
    }
    t
}
fn hold(g: &mut Game, id: ItemId) {
    let i = g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == id)).expect("in the pack");
    if i >= HOTBAR {
        g.command(Cmd::Swap(i, 5));
    }
    g.player.sel = if i >= HOTBAR { 5 } else { i };
}
fn recipe(id: ItemId) -> usize {
    db().recipes.iter().position(|r| r.out == id).expect("a recipe")
}
/// Goes to the nearest tiles of a kind, as a player following a Call would, and mines them.
fn gather(g: &mut Game, t: u8, want: ItemId, n: u32) -> f32 {
    let mut secs = 0.0;
    let home = g.world.hearth;
    while g.player.bag.count(want) + g.stores.get(want) < n && secs < 900.0 {
        let spot =
            g.world.find_all(t).into_iter().min_by_key(|(x, y)| (x - home.0).abs() + (y - home.1).abs() * 2);
        let Some((x, y)) = spot else { break };
        // A tree is cut at its foot. On a slope below home its top is the nearest part, where nobody
        // can stand.
        let y = if t == tile::TRUNK {
            (y..y + 40).take_while(|y| g.world.get(x, *y) == t).last().unwrap_or(y)
        } else {
            y
        };
        // Stand in the nearest open tile beside it or a little dug pocket.
        let stand = (-2..=2)
            .filter(|dx| *dx != 0)
            .flat_map(|dx| (-1..=2).map(move |dy| (x + dx, y + dy)))
            .filter(|(a, b)| !g.world.solid(*a, *b) && g.world.solid(*a, *b + 1))
            .min_by_key(|(a, b)| (a - x).abs() + (b - y).abs())
            .unwrap_or_else(|| {
                g.world.put(x - 1, y, tile::AIR);
                g.world.put(x - 1, y - 1, tile::AIR);
                (x - 1, y)
            });
        g.player.teleport(vec2(stand.0 as f32 + 0.5, stand.1 as f32 + 1.0));
        secs += work_on(g, x, y);
        for _ in 0..50 {
            g.step(&Input::default());
            secs += DT;
        }
    }
    secs
}

#[test]
fn balance_of_first_hour() {
    let mut g = Game::new(21);
    g.next_tide = 9999;
    let (hx, hy) = g.world.hearth;
    let mut log = vec![];
    g.player.bag.add(item::PICK_FLINT, 1);
    g.player.bag.add(item::AXE_FLINT, 1);
    hold(&mut g, item::AXE_FLINT);
    log.push(("wood", gather(&mut g, tile::TRUNK, item::WOOD, 45)));
    hold(&mut g, item::PICK_FLINT);
    log.push(("stone", gather(&mut g, tile::STONE, item::STONE, 40)));
    log.push(("clay", gather(&mut g, tile::CLAY, item::CLAY, 14)));
    log.push(("coal", gather(&mut g, tile::COAL, item::COAL, 22)));
    log.push(("copper", gather(&mut g, tile::COPPER, item::COPPER_ORE, 50)));
    println!("gathering seconds: {log:?}");
    for (what, t) in &log {
        assert!(*t < 360.0, "{what} takes {t:.0} s");
    }
    // Build the first stations by hand, using real placement.
    for (id, t, dx) in [(item::WORKBENCH, tile::WORKBENCH, -3), (item::FORGE, tile::FORGE, 3)] {
        g.command(Cmd::Travel(hx, hy));
        g.command(Cmd::Craft(recipe(item::PLANKS), 7));
        g.command(Cmd::Craft(recipe(id), 1));
        assert!(g.player.bag.count(id) == 1, "{} could not be crafted", item_name(id));
        hold(&mut g, id);
        for k in 0..3 {
            g.world.put(hx + dx - 1 + k, hy, tile::AIR);
        }
        work_on(&mut g, hx + dx, hy);
        assert_eq!(g.world.get(hx + dx, hy), t);
    }
    g.command(Cmd::Craft(recipe(item::COPPER_BAR), 15));
    g.command(Cmd::Craft(recipe(item::PICK_COPPER), 1));
    g.command(Cmd::Craft(recipe(item::BLADE_COPPER), 1));
    assert_eq!(g.player.bag.count(item::PICK_COPPER), 1);
    assert_eq!(g.player.bag.count(item::BLADE_COPPER), 1);
    for _ in 0..60 {
        g.step(&Input::default());
    }
    let r = &g.ext.renown;
    println!("renown {} ({} points): {:?}", r.level, r.points, r.done);
    assert!(r.done.len() >= 4, "{} goals done: {:?}", r.done.len(), r.done);
    assert!(r.level >= 1, "the first goals reach the first level");
}
fn item_name(id: ItemId) -> &'static str {
    &item_def(id).label
}

/// One fight with a lured beast, with the gear a player would have when they can make its lure.
fn beast(seed: u64, k: usize) -> Fight {
    let name = super::nature::GIANTS[k];
    let mut g = Game::new(seed);
    g.next_tide = 9999;
    g.ext.next_raid = 9999;
    g.stand_in([0, 1, 3, 2][k]);
    g.time = if k == 3 { 0.7 } else { 0.3 };
    let (blade, garb) = [
        (item::BLADE_COPPER, item::GARB_HIDE),
        (item::BLADE_COPPER, item::GARB_COPPER),
        (item::BLADE_SILVER, item::GARB_COPPER),
        (item::BLADE_SILVER, item::GARB_SILVER),
    ][k];
    let lure = [item::LURE_HOG, item::LURE_WOLF, item::LURE_MAW, item::LURE_MOTH][k];
    g.player.bag.0[0] = Some(Stack { id: lure, n: 1 });
    g.player.bag.0[1] = Some(Stack { id: blade, n: 1 });
    g.player.bag.0[2] = Some(Stack { id: item::ROAST, n: 6 });
    g.player.garb = Some(garb);
    g.player.sel = 0;
    let me = g.player.body.center();
    g.fx.clear();
    g.step(&Input { main: true, main_hit: true, aim: me, ..Default::default() });
    assert!(g.ext.nature.giant.is_some(), "{name} answers its lure: {:?}", g.fx);
    let mut f = Fight { won: false, secs: 0.0, low: 1.0, deaths: 0, strokes: 0, warden: 1.0 };
    while f.secs < 240.0 {
        let me = g.player.body.center();
        let boss =
            g.mobs.iter().find(|m| m.def().name == name).map(|m| (m.body.center(), m.phase, m.hidden()));
        let foe = g
            .mobs
            .iter()
            .filter(|m| m.hp > 0.0 && m.def().dmg > 0.0 && !m.hidden())
            .map(|m| (m.body.center(), m.def().boss))
            .min_by(|a, b| a.0.distance(me).total_cmp(&b.0.distance(me)));
        let mut i = Input { aim: me, ..Default::default() };
        let low = g.player.hp < g.max_hp() * 0.4 && g.player.bag.count(item::ROAST) > 0;
        g.player.sel = if low { 2 } else { 1 };
        let mut go = 0.0;
        if let Some((c, is_boss)) = foe {
            i.aim = c;
            i.main = low || c.distance(me) < 3.0;
            go = c.x - me.x;
            if is_boss && go.abs() < 2.0 {
                go = -go;
            }
            i.jump = c.y < me.y - 1.6;
        }
        if let Some((c, phase, hidden)) = boss {
            // Hop the charge, step out of the plume.
            if k == 0 && phase == 2 && (c.x - me.x).abs() < 6.0 {
                i.jump = true;
            }
            if hidden && phase == 7 {
                go = me.x - c.x + 0.01;
                i.main = false;
            }
        }
        i.jump_hit = i.jump && g.tick.is_multiple_of(20);
        i.main_hit = i.main;
        i.x = if go.abs() > 1.2 { go.signum() } else { 0.0 };
        g.step(&i);
        g.fx.clear();
        f.secs += DT;
        f.warden = g.mobs.iter().find(|m| m.def().name == name).map_or(f.warden, |m| m.hp / m.def().hp);
        f.low = f.low.min(g.player.hp / g.max_hp());
        if g.ext.nature.giants > 0 {
            f.won = true;
            break;
        }
        if g.stats.deaths > 0 || g.ext.nature.giant.is_none() {
            f.deaths = g.stats.deaths;
            break;
        }
    }
    f
}

#[test]
fn balance_of_beasts() {
    let (mut wins, mut lows) = (vec![], vec![]);
    for k in 0..4 {
        let fights: Vec<Fight> = (0..6).map(|s| beast(200 + s, k)).collect();
        let won = fights.iter().filter(|f| f.won).count();
        let avg = |v: fn(&Fight) -> f32| fights.iter().map(v).sum::<f32>() / fights.len() as f32;
        println!(
            "{}: won {won}/6, {:.0} s, lowest health {:.0}%, deaths {}, beast at {:.0}%",
            super::nature::GIANTS[k],
            avg(|f| f.secs),
            avg(|f| f.low) * 100.0,
            fights.iter().map(|f| f.deaths).sum::<u32>(),
            avg(|f| f.warden) * 100.0
        );
        wins.push(won);
        lows.push(avg(|f| f.low));
    }
    // Copper and silver should be enough, but not by much: each of them brings a player below half.
    // (A lost fight says little about that. The only one there was had the beast stuck in a hole.)
    assert!(wins.iter().all(|w| *w >= 3), "too hard: {wins:?}");
    assert!(lows.iter().all(|l| *l < 0.5), "a pushover among them, lowest health: {lows:?}");
}

// ---- a focused player, start to silver ---------------------------------------------------------

/// Plays the opening the way a focused player would: only through `Game::step` inputs and the
/// commands the panels send. It knows where things are (as a player who Calls often does), but has
/// to walk, climb, dig, chop and carry like anyone else.
struct Bot {
    g: Game,
    secs: f32,
    log: Vec<(&'static str, f32)>,
    /// Times it got wedged and was lifted out; counted so that a bad route shows up.
    lifts: u32,
    deaths: u32,
    /// The slot held before a fight.
    armed: Option<usize>,
    /// Stations put down, to notice if one goes missing.
    built: Vec<(i32, i32, TileId)>,
}

impl Bot {
    fn new(seed: u64) -> Self {
        let mut g = Game::new(seed);
        // Pacing only: raids and the Hush are measured elsewhere.
        g.next_tide = 9999;
        g.ext.next_raid = 9999;
        if std::env::var_os("BOT_NOKIN").is_some() {
            g.kin.clear();
        }
        Bot { g, secs: 0.0, log: vec![], lifts: 0, deaths: 0, armed: None, built: vec![] }
    }
    fn mark(&mut self, what: &'static str) {
        if std::env::var_os("BOT_TRACE").is_some() {
            let c = |id| (self.g.player.bag.count(id), self.g.stores.get(id));
            println!(
                "  {what} at {:.0}s: wood {:?} stone {:?} coal {:?} copper {:?}",
                self.secs,
                c(item::WOOD),
                c(item::STONE),
                c(item::COAL),
                c(item::COPPER_ORE)
            );
        }
        self.log.push((what, self.secs));
    }
    fn tick(&mut self, mut i: Input) {
        // Swat whatever comes to bite.
        let me = self.g.player.body.center();
        let foe = self
            .g
            .mobs
            .iter()
            .filter(|m| m.def().dmg > 0.0 && m.hp > 0.0 && m.body.dist_to_box(me) < 2.6)
            .filter(|m| !matches!(m.def().ai, Ai::Moth | Ai::Boar) || m.anger > 0.0)
            .map(|m| m.body.center())
            .next();
        if let Some(c) = foe.filter(|_| self.g.siege.is_none()) {
            // The best weapon in the pack, then back to work.
            let blade = self
                .g
                .player
                .bag
                .0
                .iter()
                .flatten()
                .filter_map(|s| match item_def(s.id).kind {
                    ItemKind::Blade { dmg, rate, .. } => Some((s.id, dmg * rate)),
                    _ => None,
                })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((id, _)) = blade {
                let was = self.g.player.sel;
                self.select(id);
                if self.g.player.sel != was {
                    self.armed = Some(was);
                }
            }
            i = Input {
                aim: c,
                main: true,
                x: if (c.x - me.x).abs() > 1.4 { (c.x - me.x).signum() } else { 0.0 },
                ..Default::default()
            };
        } else if let Some(was) = self.armed.take() {
            self.g.player.sel = was;
        }
        // Out of breath: up, towards air.
        if self.g.player.breath < 0.55 && self.g.player.body.wet {
            i = Input {
                up: true,
                jump: true,
                jump_hit: self.g.tick.is_multiple_of(20),
                aim: i.aim,
                ..Default::default()
            };
        }
        let dead = self.g.player.dead > 0.0;
        let hp = self.g.player.hp;
        self.g.step(&i);
        if let Some(k) = self.built.iter().position(|(x, y, t)| self.g.world.get(*x, *y) != *t) {
            let (x, y, _) = self.built.remove(k);
            println!(
                "  station at {x},{y} gone at {:.0}s, now {}; player at {:?} main {} aim {:?} drops {}",
                self.secs,
                tile_def(self.g.world.get(x, y)).name,
                self.g.player.body.tile(),
                i.main,
                i.aim,
                self.g.ext.trees.len()
            );
        }
        if self.g.player.hp < hp - 1.0 && std::env::var_os("BOT_TRACE").is_some_and(|v| v == "2") {
            let p = self.g.player.body.tile();
            println!("  hurt {:.0} at {:.0}s {p:?}", hp - self.g.player.hp, self.secs);
        }
        self.g.fx.clear();
        self.secs += DT;
        if std::env::var_os("BOT_TRACE").is_some_and(|v| v == "3") && self.g.tick.is_multiple_of(180) {
            let b = &self.g.player.body;
            println!(
                "    {:.0}s at {:?} ground {} wall {} sel {:?}",
                self.secs,
                b.tile(),
                b.ground,
                b.wall,
                self.g.player.held().map(|s| item_name(s.id))
            );
        }
        if std::env::var_os("BOT_TRACE").is_some_and(|v| v == "4") && self.g.tick.is_multiple_of(120) {
            let k: Vec<_> = self.g.kin.iter().map(|k| format!("{:?} {}", k.task, k.thought)).collect();
            println!(
                "    {:.0}s wood bag {} stores {} | {k:?}",
                self.secs,
                self.g.player.bag.count(item::WOOD),
                self.g.stores.get(item::WOOD)
            );
        }
        if !dead && self.g.player.dead > 0.0 {
            self.deaths += 1;
            if std::env::var_os("BOT_TRACE").is_some() {
                println!(
                    "  died at {:.0}s at {:?}: {:?}",
                    self.secs,
                    self.g.player.body.tile(),
                    self.g.chronicle.last()
                );
            }
        }
    }
    fn wait(&mut self, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            self.tick(Input::default());
        }
    }
    fn me(&self) -> Vec2 {
        self.g.player.body.pos
    }
    fn have(&self, id: ItemId) -> u32 {
        self.g.player.bag.count(id) + self.g.stores.get(id)
    }

    /// Puts an item in hand, moving it to the hotbar if need be.
    fn select(&mut self, id: ItemId) -> bool {
        let Some(i) = self.g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == id)) else {
            return false;
        };
        let i = if i >= HOTBAR {
            self.g.command(Cmd::Swap(i, HOTBAR - 1));
            HOTBAR - 1
        } else {
            i
        };
        self.g.player.sel = i;
        true
    }
    /// Empty hands, or something that works like them.
    fn bare(&mut self) {
        let bag = &self.g.player.bag.0;
        let ok = |s: &Option<Stack>| s.is_none_or(|s| item_def(s.id).kind == ItemKind::Material);
        if let Some(i) = (0..HOTBAR).find(|i| ok(&bag[*i])) {
            self.g.player.sel = i;
            return;
        }
        if let Some(j) = (HOTBAR..bag.len()).find(|j| bag[*j].is_none()) {
            self.g.command(Cmd::Swap(HOTBAR - 2, j));
            self.g.player.sel = HOTBAR - 2;
        }
    }
    /// The best thing in the pack for breaking a tile, and how fast it is.
    fn best_for(&self, t: TileId) -> (Option<ItemId>, f32) {
        let d = tile_def(t);
        let mut best = (None, d.power(None).0);
        for s in self.g.player.bag.0.iter().flatten() {
            if let Some(tool) = item_def(s.id).kind.tool() {
                let (p, ok) = d.power(Some(tool));
                if ok && p > best.1 {
                    best = (Some(s.id), p);
                }
            }
        }
        best
    }
    fn grip_for(&mut self, t: TileId) -> bool {
        match self.best_for(t) {
            (_, p) if p <= 0.0 => false,
            (Some(id), _) => self.select(id),
            (None, _) => {
                self.bare();
                true
            }
        }
    }

    /// Breaks one tile in reach. False if it would not break.
    fn dig(&mut self, x: i32, y: i32) -> bool {
        let was = self.g.world.get(x, y);
        if !self.grip_for(was) {
            return false;
        }
        let aim = super::game::tile_center(x, y);
        let mut t = 0.0;
        let mut off = 0.0;
        while self.g.world.get(x, y) == was && t < 40.0 && self.g.player.dead <= 0.0 && off < 0.5 {
            if self.g.dig_target(aim) != Some((x, y)) {
                off += DT;
            }
            self.tick(Input { aim, main: true, ..Default::default() });
            t += DT;
        }
        self.g.world.get(x, y) != was
    }

    /// Walks, climbs and digs until the feet stand within `near` tiles of a spot.
    fn go(&mut self, tx: i32, ty: i32, near: i32) -> bool {
        let mut best = f32::MAX;
        let mut since = 0.0;
        let mut jump_t = 0.0;
        for _ in 0..(240.0 / DT) as usize {
            if self.g.player.dead > 0.0 {
                self.wait(6.0);
                return false;
            }
            let b = &self.g.player.body;
            let (px, py) = b.tile();
            if (px - tx).abs() <= near && (py - ty).abs() <= near && b.ground {
                return true;
            }
            let pos = b.pos;
            let goal = vec2(tx as f32 + 0.5, ty as f32 + 1.0);
            let left = pos.distance(goal);
            if left < best - 0.5 {
                best = left;
                since = 0.0;
            }
            since += DT;
            if since > 8.0 {
                self.lift(tx, ty);
                return false;
            }
            let dx = goal.x - pos.x;
            let dy = goal.y - pos.y;
            let mut i = Input::default();
            let w = &self.g.world;
            let ground = b.ground;
            if dy > 1.2 && dx.abs() < 0.6 {
                // Straight down: centre on the column, then take the floor away.
                let col = pos.x.floor();
                let off = col + 0.5 - pos.x;
                if off.abs() > 0.12 {
                    i.x = off.signum() * 0.5;
                } else {
                    let floor = (col as i32, pos.y.floor() as i32);
                    // Keep falls short: break into a cave from the side instead.
                    let drop = (1..14).take_while(|k| !w.solid(floor.0, floor.1 + k)).count();
                    if drop > 9 && w.solid(floor.0, floor.1) || self.holds_up(floor.0, floor.1) {
                        self.side_step(tx);
                        continue;
                    }
                    i.aim = vec2(pos.x, pos.y + 0.5);
                    i.main = w.solid(floor.0, floor.1);
                }
            } else {
                let dir = if dx.abs() > 0.3 { dx.signum() } else { 0.0 };
                i.x = dir;
                let chest = b.center();
                // Aim along the way, at chest height, so the sweep cuts a walkable tunnel.
                let to = vec2(dx, dy.clamp(-2.0, 2.0)).normalize_or_zero();
                i.aim = chest + to * 1.6;
                let ahead = |dy: i32| w.solid((pos.x + dir * 0.6).floor() as i32, pos.y.floor() as i32 + dy);
                let blocked = dir != 0.0 && (ahead(-1) || ahead(-2) || b.wall != 0);
                let above = w.solid(pos.x.floor() as i32, pos.y.floor() as i32 - 2);
                if dy < -1.2 {
                    // Up: cling to a wall and climb, or hop up the steps we cut.
                    i.up = true;
                    i.main = above || blocked;
                    i.aim = if above && dir == 0.0 { chest - vec2(0.0, 1.5) } else { i.aim };
                    if ground && jump_t <= 0.0 {
                        i.jump_hit = true;
                        jump_t = 0.35;
                    }
                } else if blocked {
                    let wall_high = ahead(-1) && ahead(-2) && ahead(-3);
                    i.main = true;
                    if !wall_high && ground && jump_t <= 0.0 && !ahead(-2) {
                        i.jump_hit = true;
                        jump_t = 0.35;
                    }
                }
                if i.main {
                    match self.g.dig_target(i.aim) {
                        // Only rock and earth in the way; never the furniture.
                        Some((x, y)) if self.g.world.solid(x, y) && !self.holds_up(x, y) => {
                            let t = self.g.world.get(x, y);
                            if !self.grip_for(t) {
                                i.main = false;
                            }
                        }
                        _ => i.main = false,
                    }
                }
            }
            if jump_t > 0.0 {
                i.jump = true;
                jump_t -= DT;
            }
            // Falling: grab the nearest wall and slide, as anyone would.
            let b = &self.g.player.body;
            if !b.ground && b.vel.y > 9.0 {
                let c = b.center();
                let wall = |s: f32| self.g.world.solid((c.x + s * 0.6).floor() as i32, c.y.floor() as i32);
                if let Some(s) = [-1.0, 1.0].into_iter().find(|s| wall(*s)) {
                    i = Input { x: s, down: true, ..Default::default() };
                }
            }
            self.tick(i);
        }
        false
    }
    /// One tile sideways, towards x if there is a choice.
    fn side_step(&mut self, x: i32) {
        let (px, py) = self.g.player.body.tile();
        let s = if x < px { -1 } else { 1 };
        for y in [py - 1, py] {
            let t = self.g.world.get(px + s, y);
            if tile_def(t).solid && !self.dig(px + s, y) {
                self.lift(px + s, py);
                return;
            }
        }
        for _ in 0..40 {
            self.tick(Input { x: s as f32, ..Default::default() });
        }
    }
    /// Does this tile carry a station, a bed or a plant? The wide ones stand on three.
    fn holds_up(&self, x: i32, y: i32) -> bool {
        (-1..=1).any(|side| {
            let above = self.g.world.get(x + side, y - 1);
            let d = tile_def(above);
            (side == 0 || d.wide)
                && (above == tile::HEARTH
                    || above != tile::AIR && d.needs == super::db::Needs::Below && !d.frail)
        })
    }
    /// Gets out of a corner the bot cannot reason its way out of.
    fn lift(&mut self, x: i32, y: i32) {
        self.lifts += 1;
        if std::env::var_os("BOT_TRACE").is_some() {
            let me = self.g.player.body.tile();
            println!("  lift at {:.0}s from {me:?} to ({x}, {y}) hp {:.0}", self.secs, self.g.player.hp);
        }
        let w = &self.g.world;
        let spot = (0..6)
            .flat_map(|r| (-r..=r).flat_map(move |dx| (-r..=r).map(move |dy| (x + dx, y + dy))))
            .find(|(a, b)| !w.solid(*a, *b) && !w.solid(*a, *b - 1) && w.solid(*a, *b + 1));
        let (a, b) = spot.unwrap_or((x, y));
        self.g.player.teleport(vec2(a as f32 + 0.5, b as f32 + 1.0));
        self.wait(3.0);
    }
    /// Holds H to go home, or walks if home is close.
    fn home(&mut self) {
        let (hx, hy) = self.g.world.hearth;
        let (px, py) = self.g.player.body.tile();
        if (px - hx).abs() < 30 && (py - hy).abs() < 22 {
            self.go(hx + 2, hy, 1);
            return;
        }
        for _ in 0..(2.4 / DT) as usize {
            self.tick(Input { home: true, ..Default::default() });
        }
        self.tick(Input::default());
    }
    /// What a panel does, with a moment of reading for the person using it.
    fn craft(&mut self, out: ItemId, times: u32) -> bool {
        let before = self.g.player.bag.count(out);
        let r = recipe(out);
        if let Some(t) = db().recipes[r].at.tile()
            && !self.g.station_ok(db().recipes[r].at)
        {
            let (hx, hy) = self.g.world.hearth;
            let find = |b: &Bot| (hx - 14..=hx + 14).find(|x| b.g.world.get(*x, hy) == t);
            // Knocked over in a fight: anyone would pick it up and set it down again.
            if find(self).is_none()
                && let Some(it) = db().items.iter().position(|d| d.tile == Some(t))
                && self.have(it as ItemId) > 0
            {
                self.place(it as ItemId, 5);
            }
            let spot = find(self);
            if let Some(x) = spot {
                let ok = self.go(x + if x > hx { -1 } else { 1 }, hy, 1);
                if !self.g.station_ok(db().recipes[r].at) {
                    println!("  station at {x},{hy}; went {ok}, standing at {:?}", self.g.player.body.tile());
                }
            } else {
                println!("  no station for {}", item_name(out));
            }
        }
        self.g.command(Cmd::Craft(r, times));
        self.wait(1.5);
        let ok = self.g.player.bag.count(out) > before;
        if !ok && std::env::var_os("BOT_TRACE").is_some() {
            let r = &db().recipes[r];
            let have: Vec<(&str, u32, u32)> =
                r.needs.iter().map(|(i, n)| (item_name(*i), *n, self.have(*i))).collect();
            println!(
                "  could not make {} at {:.0}s: {have:?} station {} stores {}",
                item_name(out),
                self.secs,
                self.g.station_ok(r.at),
                self.g.at_stores()
            );
        }
        ok
    }
    /// Sets a station down a few steps from the Hearth, on the side `dx` points to.
    fn place(&mut self, id: ItemId, dx: i32) -> bool {
        let (hx, hy) = self.g.world.hearth;
        let t = item_def(id).tile.expect("a placeable");
        let spot = (4..14)
            .flat_map(|d| [dx.signum() * d, -dx.signum() * d])
            .map(|d| hx + d)
            .find(|x| self.g.can_place(id, *x, hy, false) && !self.g.world.solid(*x, hy - 1));
        let Some(x) = spot else {
            println!("  nowhere to put {}", item_name(id));
            return false;
        };
        self.go(x + if x > hx { -2 } else { 2 }, hy, 1);
        if !self.select(id) {
            return false;
        }
        for _ in 0..30 {
            self.tick(Input { aim: super::game::tile_center(x, hy), main: true, ..Default::default() });
            if self.g.world.get(x, hy) == t {
                self.built.push((x, hy, t));
                return true;
            }
        }
        println!("  could not put {} at {x}", item_name(id));
        false
    }

    /// Fells the nearest tree and carries off its wood.
    fn chop(&mut self) -> bool {
        let me = self.me();
        let Some((x, y)) = self
            .g
            .world
            .find_all(tile::TRUNK)
            .into_iter()
            .filter(|(x, y)| self.g.world.solid(*x, y + 1))
            .filter(|(x, _)| !self.g.ext.trees.iter().any(|t| t.at.x.floor() as i32 == *x))
            .min_by_key(|(x, y)| (x - me.x as i32).abs() + (y - me.y as i32).abs() * 3)
        else {
            return false;
        };
        let side = if me.x < x as f32 + 0.5 { -1 } else { 1 };
        self.go(x + side, y, 0);
        self.dig(x, y);
        // Stand clear until it is down.
        for _ in 0..(8.0 / DT) as usize {
            if self.g.ext.trees.is_empty() {
                break;
            }
            self.tick(Input::default());
        }
        self.collect(14.0);
        true
    }
    /// Picks up everything lying close by.
    fn collect(&mut self, r: f32) {
        for _ in 0..12 {
            self.wait(0.6);
            let me = self.me();
            let Some(p) = self
                .g
                .drops
                .iter()
                .filter(|d| d.body.pos.distance(me) < r)
                .map(|d| d.body.tile())
                .min_by_key(|(x, y)| (x - me.x as i32).abs() + (y - me.y as i32).abs())
            else {
                return;
            };
            self.go(p.0, p.1, 1);
        }
    }
    fn wood_until(&mut self, n: u32) {
        while self.have(item::WOOD) < n && self.secs < 7200.0 {
            if !self.chop() {
                break;
            }
        }
    }
    /// Goes to the nearest tiles of a kind and mines them until the pack holds `n` of an item.
    fn mine(&mut self, t: TileId, want: ItemId, n: u32) {
        let start = self.secs;
        let mut skip: Vec<(i32, i32)> = vec![];
        while self.have(want) < n && self.secs - start < 1500.0 {
            let me = self.me();
            let tier = self.best_for(t).1;
            if tier <= 0.0 {
                break;
            }
            let (hx, hy) = self.g.world.hearth;
            // Not under the Hearth: a shaft there swallows whoever goes home that way.
            let Some((x, y)) = self
                .g
                .world
                .find_all(t)
                .into_iter()
                .filter(|p| !skip.contains(p) && (p.0 - hx).abs() > 6)
                .min_by_key(|(x, y)| {
                    // Close to where we are; failing that, close to home.
                    ((x - me.x as i32).abs() + (y - me.y as i32).abs())
                        .min((x - hx).abs() + (y - hy).abs() + 12)
                })
            else {
                break;
            };
            let far = (x - me.x as i32).abs() + (y - me.y as i32).abs() > 40;
            if far && (me.y as i32 - hy).abs() > 20 {
                self.home();
            }
            self.shortcut(x, y);
            let deaths = self.deaths;
            self.approach(x, y);
            if !self.reach_and_dig(x, y) {
                // Something odd; do not try that one forever.
                skip.push((x, y));
            }
            self.collect(4.0);
            if self.deaths > deaths {
                // Nobody walks off the same ledge twice: the vein that cost a life is left alone.
                let vein = |p: &(i32, i32)| (p.0 - x).abs() + (p.1 - y).abs() < 16;
                skip.extend(self.g.world.find_all(t).into_iter().filter(vein));
            }
        }
    }
    /// From home, straight to the open seal nearest a spot, as the Travel panel offers.
    fn shortcut(&mut self, x: i32, y: i32) {
        let off = |a: i32, b: i32| (a - x).abs() + (b - y).abs();
        let (px, py) = self.g.player.body.tile();
        let near = self.g.destinations().into_iter().min_by_key(|d| off(d.1, d.2));
        if let Some((_, a, b)) = near.filter(|d| off(d.1, d.2) + 40 < off(px, py)) {
            self.g.command(Cmd::Travel(a, b));
            self.wait(1.0);
        }
    }
    /// Gets close enough to strike a tile.
    fn approach(&mut self, x: i32, y: i32) {
        let eye = self.g.player.body.center() - vec2(0.0, 0.25);
        if super::game::tile_center(x, y).distance(eye) < 3.6 {
            return;
        }
        // Stand beside it, on the near side.
        let me = self.me();
        let side = if me.x < x as f32 + 0.5 { -1 } else { 1 };
        self.go(x + side, y, 1);
    }
    /// Digs a tile once it is in reach, clearing what stands between.
    fn reach_and_dig(&mut self, x: i32, y: i32) -> bool {
        for _ in 0..4 {
            let aim = super::game::tile_center(x, y);
            match self.g.dig_target(aim) {
                Some(p) if p == (x, y) => return self.dig(x, y),
                Some(p) => {
                    if !self.g.world.solid(p.0, p.1) || !self.dig(p.0, p.1) {
                        return false;
                    }
                }
                None => {
                    let me = self.me();
                    let side = if me.x < x as f32 + 0.5 { -1 } else { 1 };
                    self.go(x + side, y, 0);
                }
            }
        }
        false
    }
}

#[test]
fn balance_of_progress() {
    let mut runs = vec![];
    let seeds: Vec<u64> = match std::env::var("BOT_SEED") {
        Ok(v) => vec![v.parse().unwrap_or(21)],
        Err(_) => vec![21, 5, 9],
    };
    for seed in seeds {
        let b = progress(seed);
        println!("seed {seed}: {:?} lifts {} deaths {}", b.log, b.lifts, b.deaths);
        runs.push(b.log);
    }
    // Minutes a focused player should need, with some room for an unlucky mountain.
    let want = [
        // Nobody alone is faster than 60 s. The Kin fell trees from the first moment on, and in one
        // world of ten their wood is at the fire before the second tree is needed: 40 to 44 s then.
        ("workbench", 0.6, 4.0),
        ("flint tools", 4.0, 10.0),
        ("copper pick", 11.0, 24.0),
        ("silver pick", 24.0, 55.0),
    ];
    for log in &runs {
        for (what, lo, hi) in want {
            let t = log.iter().find(|l| l.0 == what).map(|l| l.1 / 60.0);
            let t = t.unwrap_or_else(|| panic!("never reached {what}: {log:?}"));
            assert!((lo..=hi).contains(&t), "{what} after {t:.1} min, wanted {lo}..{hi}: {log:?}");
        }
    }
}

/// From nothing to the first silver.
fn progress(seed: u64) -> Bot {
    let mut b = Bot::new(seed);
    // Bare hands: a tree or two, planks, a workbench.
    b.make(item::WORKBENCH, 1);
    b.place(item::WORKBENCH, -5);
    b.mark("workbench");
    b.make(item::AXE_WOOD, 1);
    b.make(item::PICK_WOOD, 1);
    b.mark("wooden tools");
    b.make(item::PICK_FLINT, 1);
    b.make(item::AXE_FLINT, 1);
    b.mark("flint tools");
    b.make(item::FORGE, 1);
    b.place(item::FORGE, 5);
    b.mark("forge");
    b.make(item::PICK_COPPER, 1);
    b.mark("copper pick");
    // A blade for the Warden, a key, and the first seal; silver lies below it.
    b.make(item::BLADE_COPPER, 1);
    b.mark("ready for the seal");
    for _ in 0..4 {
        if b.g.opened[0] {
            break;
        }
        b.break_first_seal();
    }
    if b.g.opened[0] {
        b.mark("first seal");
        b.get(item::SILVER_ORE, 1);
        b.mark("first silver");
        b.make(item::PICK_SILVER, 1);
        if b.have(item::PICK_SILVER) > 0 {
            b.mark("silver pick");
        }
    }
    b
}

impl Bot {
    /// Gathers raw materials the way a player would: trees, veins, grass.
    fn get(&mut self, id: ItemId, n: u32) {
        if std::env::var_os("BOT_TRACE").is_some() {
            println!("  get {} {n} (have {}) at {:.0}s", item_name(id), self.have(id), self.secs);
        }
        match id {
            item::WOOD => self.wood_until(n),
            item::STONE => self.mine(tile::STONE, id, n),
            item::CLAY => self.mine(tile::CLAY, id, n),
            item::COAL => self.mine(tile::COAL, id, n),
            item::FIBER => self.mine(tile::TALLGRASS, id, n),
            item::COPPER_ORE => self.mine(tile::COPPER, id, n),
            item::SILVER_ORE => self.mine(tile::SILVER, id, n),
            item::QUARTZ => self.mine(tile::QUARTZ, id, n),
            _ => panic!("the bot cannot find {}", item_name(id)),
        }
    }
    /// Gathers, smelts and cuts whatever a recipe needs, then makes it at home.
    fn make(&mut self, out: ItemId, times: u32) {
        // The Kin use the Stores too, so what was there a minute ago may be gone: try again.
        for _ in 0..4 {
            if self.make_once(out, times) {
                return;
            }
        }
    }
    fn make_once(&mut self, out: ItemId, times: u32) -> bool {
        let r = &db().recipes[recipe(out)];
        let need: Vec<(ItemId, u32)> = r.needs.iter().map(|(i, n)| (*i, n * times)).collect();
        for _ in 0..3 {
            // Raw things first, then what is made from them.
            for &(i, n) in &need {
                let made = db().recipes.iter().any(|q| q.out == i);
                if !made {
                    let extra: u32 = need
                        .iter()
                        .filter(|(j, _)| *j != i)
                        .filter_map(|(j, m)| {
                            let q = db().recipes.iter().find(|q| q.out == *j)?;
                            let short = m.saturating_sub(self.have(*j)).div_ceil(q.n);
                            q.needs.iter().find(|(k, _)| *k == i).map(|(_, k)| k * short)
                        })
                        .sum();
                    if self.have(i) < n + extra {
                        self.get(i, n + extra);
                    }
                }
            }
            for &(i, n) in &need {
                if self.have(i) < n && db().recipes.iter().any(|q| q.out == i) {
                    let q = db().recipes.iter().find(|q| q.out == i).expect("a recipe");
                    let k = (n - self.have(i)).div_ceil(q.n);
                    self.make(i, k);
                }
            }
            if need.iter().all(|(i, n)| self.have(*i) >= *n) {
                break;
            }
        }
        self.home();
        self.craft(out, times)
    }

    fn break_first_seal(&mut self) {
        if !self.g.has_key(0) {
            self.make(item::KEY_ROOT, 1);
        }
        // Friends, and something to eat.
        self.home();
        let ids: Vec<u32> = self.g.kin.iter().filter(|k| !k.follow).map(|k| k.id).take(3).collect();
        for id in ids {
            self.g.command(Cmd::Follow(id));
        }
        for food in [item::BERRY, item::ROAST, item::BREAD] {
            let n = self.g.stores.get(food);
            self.g.command(Cmd::Withdraw(food, n.min(20)));
        }
        let Some(&(bx, by)) = self
            .g
            .world
            .places
            .iter()
            .find(|p| p.kind == PlaceKind::Seal && self.g.world.layer_index(p.y) == 0)
            .map(|p| (p.x, p.y))
            .as_ref()
        else {
            return;
        };
        for _ in 0..12 {
            if self.g.seal_here().is_some() || self.go(bx + 3, by, 1) {
                break;
            }
        }
        self.g.command(Cmd::Unseal);
        if self.g.siege.is_none() {
            println!("  the shrine would not take the key at {:.0}s", self.secs);
            return;
        }
        let home = vec2(bx as f32 + 0.5, by as f32);
        while self.g.siege.is_some() && !self.g.opened[0] {
            let me = self.g.player.body.center();
            let foe = self
                .g
                .mobs
                .iter()
                .filter(|m| m.raider)
                .map(|m| {
                    let c = m.body.center();
                    let near_shrine = m.def().ai == Ai::Hush && c.distance(home) < 3.0;
                    (c, c.distance(me) - if near_shrine { 12.0 } else { 0.0 }, m.def().boss)
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            self.select(item::BLADE_COPPER);
            let mut i = Input { aim: home, ..Default::default() };
            let mut go = home.x - me.x;
            if let Some((c, _, boss)) = foe {
                i.aim = c;
                i.main = c.distance(me) < 4.5;
                go = c.x - me.x;
                if boss && go.abs() < 2.4 {
                    go = -go;
                }
                i.jump = c.y < me.y - 1.6;
                i.jump_hit = i.jump && self.g.tick.is_multiple_of(24);
            }
            i.x = if go.abs() > 1.2 { go.signum() } else { 0.0 };
            if self.g.player.hp < self.g.max_hp() * 0.45 && self.g.player.dead <= 0.0 {
                let food = [item::ROAST, item::BREAD, item::BERRY]
                    .into_iter()
                    .find(|f| self.g.player.bag.count(*f) > 0);
                if let Some(f) = food {
                    self.select(f);
                    i.main = true;
                    i.main_hit = true;
                }
            }
            let st = self.g.siege.as_ref().map(|s| (s.strokes, s.t));
            let w = self.g.mobs.iter().find(|m| m.def().boss).map(|m| m.hp / m.def().hp);
            let foll = self
                .g
                .kin
                .iter()
                .filter(|k| k.follow && k.downed <= 0.0 && k.body.center().distance(me) < 12.0)
                .count();
            self.tick(i);
            if self.g.siege.is_none() && std::env::var_os("BOT_TRACE").is_some() {
                println!("  siege over: {st:?} warden {w:?} near kin {foll} hp {:.0}", self.g.player.hp);
            }
        }
        self.wait(5.0);
    }
}

/// `SEED=2 DAYS=6 KIN_TRACE=1 cargo test --release debug_colony -- --ignored --nocapture` shows
/// what the Kin spent their days on, what the Stores hold and how long a step takes.
#[test]
#[ignore = "a manual tool for watching Kin tasks"]
fn debug_colony_tasks() {
    let var = |k: &str, d: u64| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let t = std::time::Instant::now();
    let days = var("DAYS", 4);
    let (g, idle, awake, _, _, _) = colony_watched_days(var("SEED", 1), days as i32, 0);
    let per = t.elapsed().as_secs_f32() * 1000.0 / (days as f32 * super::game::DAY_SECS / DT);
    let mut st: Vec<(String, u32)> = g.stores.iter().map(|(i, n)| (item_name(i).to_string(), n)).collect();
    st.sort();
    println!("idle {:.0}%, {per:.4} ms per step; stores {st:?}", idle / awake * 100.0);
    if std::env::var_os("KIN_TRACE").is_some() {
        for k in &g.kin {
            println!("{} {:?} at {:?}: {:?} ({})", k.name, k.role, k.body.tile(), g.doing(k), k.gear.stuck);
        }
        let b = &g.ext.brain;
        println!(
            "nodes {} thinks {} waits {} stuck {} laid {}",
            b.nodes.get(),
            b.thinks,
            b.waits,
            b.stuck,
            b.laid
        );
        println!(
            "places {:?}",
            g.world.places.iter().map(|p| (p.kind, p.x, p.y, p.found)).collect::<Vec<_>>()
        );
        println!("ore {:?} trees {:?}", b.ore, b.trees);
    }
    let b = &g.ext.brain;
    println!(
        "trees {} grass {} ore {} dark {} soil {}",
        b.trees.len(),
        b.grass.len(),
        b.ore.len(),
        b.dark.len(),
        b.soil.len()
    );
}

/// However many think, no tick takes longer than a player would notice. Counted in route tiles, so
/// it comes out the same on every machine.
#[test]
fn forty_kin_think_within_their_budget() {
    let mut g = village(2);
    g.next_tide = 9999;
    let (hx, hy) = g.world.hearth;
    while g.kin.len() < 40 {
        g.spawn_kin(vec2(hx as f32 + (g.kin.len() % 9) as f32 - 4.0, hy as f32));
    }
    g.stores.add(item::BREAD, 2000);
    let mut worst = 0;
    for _ in 0..13_000 {
        let before = g.ext.brain.nodes.get();
        g.step(&Input::default());
        g.fx.clear();
        worst = worst.max(g.ext.brain.nodes.get() - before);
    }
    println!("{worst} route tiles in the worst tick");
    // All thinks of a tick stay under one ceiling. Half as much again is for whoever fights, runs or
    // is fetched at the same moment: those searches are never put off.
    assert!(worst <= super::brain::CAP * 3 / 2, "{worst} route tiles in one tick");
}

/// Times the whole simulation with a large colony: `KIN=30 DAYS=2 cargo test --release
/// bench_kin -- --ignored --nocapture`. Prints ticks per second, milliseconds per tick at the
/// median, the 99th centile and the worst, and the route tiles searched per tick and second.
#[test]
#[ignore = "a manual benchmark"]
fn bench_kin_thinking() {
    let var = |k: &str, d: u64| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let crews = if var("KIN", 0) > 0 { vec![var("KIN", 0) as usize] } else { vec![20, 40] };
    for n in crews {
        let day = (super::game::DAY_SECS / DT) as usize;
        let ticks = var("DAYS", 2) as usize * day;
        // The same days three times over, and of each tick the quickest: what else the machine does
        // meanwhile is no thinking of theirs.
        let mut times = vec![f64::MAX; ticks];
        let mut nodes = vec![0u64; ticks];
        let mut last = None;
        for _ in 0..3 {
            let mut g = village(var("SEED", 2));
            g.next_tide = 9999;
            let (hx, hy) = g.world.hearth;
            while g.kin.len() < n {
                let at = vec2(hx as f32 + (g.kin.len() % 9) as f32 - 4.0, hy as f32);
                g.spawn_kin(at);
            }
            g.stores.add(item::BREAD, 2000);
            for d in 0..ticks {
                if d % day == 0 {
                    let y = hy + 1 + (d / 3600) as i32 * 2;
                    g.command(Cmd::Mark(super::game::MarkKind::Dig, (hx + 18, y), (hx + 20, y + 2)));
                }
                let before = g.ext.brain.nodes.get();
                let t = std::time::Instant::now();
                g.step(&Input::default());
                let ms = t.elapsed().as_secs_f64() * 1000.0;
                nodes[d] = g.ext.brain.nodes.get() - before;
                times[d] = times[d].min(ms);
                g.fx.clear();
            }
            last = Some(g);
        }
        let g = last.unwrap();
        let over = |ms: f64| times.iter().filter(|t| **t > ms).count();
        let (four, eight) = (over(4.0), over(8.0));
        let all: f64 = times.iter().sum();
        let mut slow: Vec<usize> = (0..ticks).collect();
        slow.sort_by(|a, b| times[*b].total_cmp(&times[*a]));
        let slow = slow.iter().take(8).map(|d| format!("{:.1} ms for {} tiles", times[*d], nodes[*d]));
        let slow = slow.collect::<Vec<_>>().join(", ");
        times.sort_by(f64::total_cmp);
        let at = |q: f64| times[((times.len() - 1) as f64 * q) as usize];
        let game_secs = ticks as f64 * f64::from(DT);
        let total: u64 = nodes.iter().sum();
        let b = &g.ext.brain;
        println!(
            "{n} Kin: {:.0} ticks/s; ms per tick p50 {:.3} p99 {:.3} max {:.3}, {four} over 4 and {eight} over 8; route tiles {:.0}/tick avg, {} worst; thinks {:.1}/s, waited {} times; {} Kin left",
            ticks as f64 / all * 1000.0,
            at(0.5),
            at(0.99),
            at(1.0),
            total as f64 / ticks as f64,
            nodes.iter().max().unwrap_or(&0),
            b.thinks as f64 / game_secs,
            b.waits,
            g.kin.len()
        );
        println!("  slowest ticks: {slow}");
        let heap: usize = g
            .kin
            .iter()
            .map(|k| {
                k.route.capacity() * 8
                    + k.carry.capacity() * size_of::<Stack>()
                    + k.memories.iter().map(|m| m.1.capacity() + 32).sum::<usize>()
                    + k.bonds.capacity() * 8
                    + k.ties.capacity() * 12
                    + k.name.capacity()
                    + k.thought.capacity()
                    + k.gear.stuck.capacity()
            })
            .sum();
        println!(
            "  memory: {} bytes per Kin plus {} on the heap on average; the survey lists {} tiles",
            size_of::<super::kin::Kin>(),
            heap / g.kin.len().max(1),
            b.trees.len()
                + b.grass.len()
                + b.ripe.len()
                + b.ore.len()
                + b.buried.len()
                + b.faces.len()
                + b.dark.len()
        );
        if var("KIN", 0) > 0 {
            break;
        }
    }
}

/// `cargo test --release --lib -- --ignored --nocapture bench_regions`: the time to make one
/// region on one thread, the best of five, and a checksum of its ground. A change meant only to
/// be faster must leave every checksum as it was.
#[test]
#[ignore = "a manual benchmark"]
fn bench_regions() {
    for (what, bands) in [("sky", -1..0), ("surface", 0..1), ("layers", 1..2), ("Below", 3..5)] {
        let (mut best, mut sum, mut n) = (0.0, 0u64, 0);
        for seed in [1, 2, 3] {
            let w = super::worldgen::generate(seed);
            for band in bands.clone() {
                for col in [-7, -2, 0, 3, 11] {
                    let mut least = f64::MAX;
                    for _ in 0..5 {
                        let t = std::time::Instant::now();
                        let (g, places) = super::worldgen::region(&w, (col, band));
                        least = least.min(t.elapsed().as_secs_f64() * 1000.0);
                        if n % 5 == 0 {
                            for b in postcard::to_stdvec(&g).expect("a region") {
                                sum = (sum ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
                            }
                            sum ^= places.len() as u64;
                        }
                        n += 1;
                    }
                    best += least;
                }
            }
        }
        println!("{what}: {:.1} ms a region, checksum {sum:016x}", best / f64::from(n / 5));
    }
}

/// Figures for comparing builds: eight colonies over twelve days each.
/// `cargo test --release life_report -- --ignored --nocapture`.
#[test]
#[ignore = "a report, not a check"]
fn life_report() {
    let mut sum = [0.0f32; 8];
    let mut causes = std::collections::BTreeMap::<String, u32>::new();
    for seed in 1..=8 {
        let t = std::time::Instant::now();
        let (g, idle, awake, resting, _, worked) = colony_watched_days(seed, 12, 0);
        let ms = t.elapsed().as_secs_f32() * 1000.0 / (12.0 * super::game::DAY_SECS / DT);
        let died: Vec<&String> = g.chronicle.iter().map(|c| &c.1).filter(|c| c.contains(" died.")).collect();
        for d in &died {
            *causes.entry(d.split(" died. ").nth(1).unwrap_or("").to_string()).or_insert(0) += 1;
        }
        let spirits = g.kin.iter().map(|k| k.spirits).sum::<f32>() / g.kin.len().max(1) as f32;
        let row = [
            idle / awake * 100.0,
            resting / awake * 100.0,
            worked / awake * 100.0,
            spirits,
            g.food_days(),
            g.kin.len() as f32,
            died.len() as f32,
            ms,
        ];
        println!(
            "seed {seed}: idle {:.1}% resting {:.1}% at work {:.1}% spirits {:.0} food {:.1} d Kin {} died {} ill {} (mended {}, lost {}) step {:.4} ms; wood {} stone {} coal {} copper {} left {}",
            row[0],
            row[1],
            row[2],
            row[3],
            row[4],
            row[5],
            row[6],
            g.ext.life.sick,
            g.ext.life.mended,
            g.ext.life.lost,
            row[7],
            g.stores.get(item::WOOD),
            g.stores.get(item::STONE),
            g.stores.get(item::COAL),
            g.stores.get(item::COPPER_ORE),
            g.chronicle.iter().filter(|c| c.1.contains("packed a bag")).count()
        );
        for (s, r) in sum.iter_mut().zip(row) {
            *s += r / 8.0;
        }
    }
    println!(
        "mean: idle {:.1}% resting {:.1}% at work {:.1}% spirits {:.0} food {:.1} d Kin {:.1} died {:.2} step {:.4} ms; causes {causes:?}",
        sum[0], sum[1], sum[2], sum[3], sum[4], sum[5], sum[6], sum[7]
    );
}

/// One season of a colony that is left to itself.
struct Quarter {
    kin: usize,
    /// Food in days at its end, and the least there was.
    food: (f32, f32),
    wood: u32,
    /// Coats and warm hats, worn or hung up.
    warm: [u32; 2],
    idle: f32,
    ill: u32,
    /// Who died and of what.
    died: Vec<String>,
}

/// A village over `days` days, season by season, in a year that goes round or in one that stands
/// still: the same land, the same people.
fn year(seed: u64, days: u32, still: bool) -> Vec<Quarter> {
    let mut g = village(seed);
    g.ext.year.still = still;
    g.now_fit();
    let (hx, hy) = g.world.hearth;
    let mut v = vec![];
    let long = super::season::table().days;
    for q in 0..days.div_ceil(long) {
        let (sick, told, first) = (g.ext.life.sick, g.chronicle.len(), q * long);
        let (mut idle, mut awake, mut least) = (0.0f32, 0.0f32, f32::MAX);
        for d in first..(first + long).min(days) {
            // A shaft a day for the diggers, on one side of home and then on the other.
            let x = if d / 12 % 2 == 0 { hx + 18 } else { hx - 40 };
            let y = hy + 1 + d as i32 % 12 * 2;
            g.command(Cmd::Mark(super::game::MarkKind::Dig, (x, y), (x + 2, y + 2)));
            for t in 0..(super::game::DAY_SECS / DT) as usize {
                g.step(&Input::default());
                g.fx.clear();
                for k in g.kin.iter().filter(|k| !k.asleep && k.downed <= 0.0) {
                    awake += DT;
                    idle += if super::census::idle(k) { DT } else { 0.0 };
                }
                if t % 600 == 0 {
                    least = least.min(g.food_days());
                }
            }
        }
        let clad = |bit: u8| g.ext.life.own.iter().filter(|o| o.closet & bit != 0).count() as u32;
        v.push(Quarter {
            kin: g.kin.len(),
            food: (g.food_days(), least),
            wood: g.stores.get(item::WOOD),
            warm: [
                g.stores.get(item::WARM_COAT) + clad(super::feel::COAT),
                g.stores.get(item::WARM_HAT) + clad(super::feel::WARM_HAT),
            ],
            idle: idle / awake.max(1.0),
            ill: g.ext.life.sick - sick,
            died: g.chronicle[told.min(g.chronicle.len())..]
                .iter()
                .filter(|c| c.1.contains(" died. "))
                .map(|c| format!("day {} {}", c.0, c.1))
                .collect(),
        });
    }
    v
}

/// Several years side by side, each on a thread of its own: `(seed, still)` in the order asked.
fn years(of: &[(u64, bool)], days: u32) -> Vec<Vec<Quarter>> {
    let v = std::thread::scope(|s| {
        let runs: Vec<_> = of.iter().map(|&(seed, still)| s.spawn(move || year(seed, days, still))).collect();
        runs.into_iter().map(|r| r.join().expect("a year to its end")).collect::<Vec<_>>()
    });
    for ((seed, still), y) in of.iter().zip(&v) {
        for (q, name) in y.iter().zip(["spring", "summer", "autumn", "winter", "spring again"]) {
            println!(
                "seed {seed} {} {name}: {} Kin, food {:.1} days (least {:.1}), wood {}, coats {} hats {}, idle {:.0}%, ill {}, died {} {:?}",
                if *still { "still" } else { "year" },
                q.kin,
                q.food.0,
                q.food.1,
                q.wood,
                q.warm[0],
                q.warm[1],
                q.idle * 100.0,
                q.ill,
                q.died.len(),
                q.died
            );
        }
    }
    v
}

/// A colony that nobody helps lives through a whole year and into the next spring, winter and
/// all. On the same land with a year that stands still it does not do much better.
#[test]
fn balance_of_winter() {
    let seeds = [1, 2];
    let runs: Vec<(u64, bool)> = [false, true].iter().flat_map(|s| seeds.map(|n| (n, *s))).collect();
    let v = years(&runs, 26);
    for (n, seed) in seeds.into_iter().enumerate() {
        let (y, still) = (&v[n], &v[n + seeds.len()]);
        let (autumn, winter, end) = (&y[2], &y[3], &y[4]);
        assert!(y.iter().all(|q| q.food.1 > 0.0), "seed {seed}: the larder ran dry");
        assert!(
            autumn.warm[0] as usize >= autumn.kin,
            "seed {seed}: {} coats for {}",
            autumn.warm[0],
            autumn.kin
        );
        assert!(
            winter.kin * 3 >= autumn.kin * 2 && end.kin * 2 >= still[4].kin,
            "seed {seed}: {} went into winter, {} came out, {} in a still year",
            autumn.kin,
            winter.kin,
            still[4].kin
        );
    }
}

/// `SEEDS=1,2,3,4 DAYS=24 cargo test --release year_report -- --ignored --nocapture`: whole years,
/// season by season, with and without a winter.
#[test]
#[ignore = "a report, not a check"]
fn year_report() {
    let var = |n: &str, or: &str| std::env::var(n).unwrap_or_else(|_| or.into());
    let seeds: Vec<u64> = var("SEEDS", "1,2,3,4").split(',').filter_map(|s| s.parse().ok()).collect();
    let days = var("DAYS", "24").parse().unwrap_or(24);
    let arms = var("ARMS", "year,still");
    for pair in seeds.chunks(2) {
        for still in [false, true].into_iter().filter(|s| arms.contains(if *s { "still" } else { "year" })) {
            years(&pair.iter().map(|s| (*s, still)).collect::<Vec<_>>(), days);
        }
    }
}
