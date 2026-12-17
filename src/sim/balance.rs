//! Plays the hard parts of the game with a simple bot, to keep the difficulty honest.
//! `cargo test --release balance -- --nocapture` prints the figures.
use super::body::DT;
use super::db::{Ai, db, item, tile, tile_def};
use super::game::{Cmd, Game};
use super::player::Input;
use super::songs::{DeedKind, Theme};
use super::world::PlaceKind;
use glam::vec2;

const THEMED: [DeedKind; 6] = [
    DeedKind::Depth,
    DeedKind::Rescue,
    DeedKind::CantorFell,
    DeedKind::Feast,
    DeedKind::Place,
    DeedKind::Tumble,
];

struct Fight {
    won: bool,
    secs: f32,
    /// Lowest health seen, as a fraction.
    low: f32,
    deaths: u32,
    /// Bell strokes reached and the Warden's remaining health when it ended.
    strokes: u32,
    warden: f32,
}

/// A game in which the player stands at a bell with gear fit for that layer.
fn ready(seed: u64, layer: usize) -> Game {
    let mut g = Game::new(seed, None);
    g.next_tide = 9999;
    for i in 0..layer {
        g.rung[i] = true;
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
    let mut song = |t: Theme, power: u32| {
        let kind = THEMED[t as usize];
        g.record(kind, "Bo Wick", "a thing", "the Deep", 100);
        let id = g.deeds.last().map_or(0, |d| d.id);
        g.command(Cmd::Weave(vec![id]));
        if let Some(s) = g.songs.last_mut() {
            s.power = power;
            s.theme = t;
        }
    };
    song(Theme::Valor, 3 + layer as u32 * 2);
    if layer > 0 {
        song(Theme::Sorrow, 2 + layer as u32 * 2);
    }
    let (want, power) = g.bell_wants(layer);
    g.record(DeedKind::Depth, "Bo Wick", "", "", 100);
    let id = g.deeds.last().map_or(0, |d| d.id);
    g.command(Cmd::Weave(vec![id]));
    if let Some(s) = g.songs.last_mut() {
        s.power = power.max(s.power);
        s.theme = want.first().copied().unwrap_or(s.theme);
    }
    g.refresh();
    for i in 0..3 {
        g.kin[i].follow = true;
    }
    let p = g
        .world
        .places
        .iter()
        .find(|p| {
            matches!(p.kind, PlaceKind::Bell | PlaceKind::Heartbell) && g.world.layer_index(p.y) == layer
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
    let last = g.songs.len() - 1;
    g.command(Cmd::Perform(last));
    let bell = g.siege.as_ref().map(|s| s.bell).expect("the siege begins");
    let home = vec2(bell.0 as f32 + 0.5, bell.1 as f32);
    let mut f = Fight { won: false, secs: 0.0, low: 1.0, deaths: 0, strokes: 0, warden: 1.0 };
    while f.secs < 300.0 {
        let me = g.player.body.center();
        // Whoever is smothering the bell first, then whoever is closest.
        let foe = g
            .mobs
            .iter()
            .filter(|m| m.raider)
            .map(|m| {
                let c = m.body.center();
                let near_bell = m.def().ai == Ai::Hush && c.distance(home) < 3.0;
                (c, c.distance(me) - if near_bell { 12.0 } else { 0.0 }, m.def().boss)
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
        f.warden = g.mobs.iter().find(|m| m.def().boss).map_or(f.warden, |m| m.hp / m.def().hp);
        f.low = f.low.min(g.player.hp / g.max_hp());
        if g.rung[layer] {
            f.won = true;
            assert_eq!(g.ended, layer == 4, "only the Heartbell ends the story");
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
fn balance_of_bells() {
    let mut wins = vec![];
    for layer in 0..5 {
        let fights: Vec<Fight> = (0..8).map(|s| fight(100 + s, layer)).collect();
        let won = fights.iter().filter(|f| f.won).count();
        let avg = |v: fn(&Fight) -> f32| fights.iter().map(v).sum::<f32>() / fights.len() as f32;
        println!(
            "bell {}: won {won}/8, {:.0} s, lowest health {:.0}%, deaths {}, strokes {:.1}, warden at {:.0}%",
            layer + 1,
            avg(|f| f.secs),
            avg(|f| f.low) * 100.0,
            fights.iter().map(|f| f.deaths).sum::<u32>(),
            avg(|f| f.strokes as f32),
            avg(|f| f.warden) * 100.0
        );
        wins.push(won);
    }
    // A plain bot with the right gear should usually hold the bell.
    assert!(wins.iter().all(|w| *w >= 4), "too hard for a prepared player: {wins:?}");
}

#[test]
fn balance_of_ore() {
    // Every mountain must hold several sets of gear of each tier.
    for seed in 0..4 {
        let g = Game::new(seed, None);
        for (name, t, need) in [
            ("coal", tile::COAL, 60),
            ("copper", tile::COPPER, 120),
            ("silver", tile::SILVER, 100),
            ("deepsteel", tile::DEEPSTEEL, 100),
            ("emberglass", tile::EMBERGLASS, 100),
            ("heartsong", tile::HEARTSONG, 60),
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

/// Twelve days with an idle Cantor who only builds a basic village.
fn colony(seed: u64) -> Game {
    let mut g = Game::new(seed, None);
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
    for d in 0..12 {
        // One marked shaft a day keeps the diggers busy.
        g.command(Cmd::Mark(
            super::game::MarkKind::Dig,
            (hx + 18, hy + 1 + d * 2),
            (hx + 20, hy + 3 + d * 2),
        ));
        for _ in 0..(super::game::DAY_SECS / DT) as usize {
            g.step(&Input::default());
            g.fx.clear();
        }
    }
    g
}

#[test]
fn balance_of_colony() {
    for seed in [1, 2, 3, 4] {
        let g = colony(seed);
        let died = g.chronicle.iter().filter(|c| c.1.contains(" died.")).count();
        println!(
            "seed {seed}: {} Kin, {died} died, {} story lines, {} deeds kept, food {:.1} days, spirits {:.0}",
            g.kin.len(),
            g.chronicle.len(),
            g.deeds.len(),
            g.food_days(),
            g.kin.iter().map(|k| k.spirits).sum::<f32>() / g.kin.len().max(1) as f32
        );
        if seed == 1 {
            println!("{}", g.saga());
        }
        if seed == 1 || g.kin.len() < 2 {
            for c in &g.chronicle {
                println!("  day {} {}", c.0, c.1);
            }
        }
        assert!(g.kin.len() >= 2, "seed {seed}: the colony collapsed");
        assert!(g.chronicle.len() > 10, "seed {seed}: nothing happens");
    }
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
fn hold(g: &mut Game, id: super::db::ItemId) {
    let i = g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == id)).expect("in the pack");
    if i >= super::inv::HOTBAR {
        g.command(Cmd::Swap(i, 5));
    }
    g.player.sel = if i >= super::inv::HOTBAR { 5 } else { i };
}
fn recipe(id: super::db::ItemId) -> usize {
    db().recipes.iter().position(|r| r.out == id).expect("a recipe")
}
/// Goes to the nearest tiles of a kind, as a player following a Call would, and mines them.
fn gather(g: &mut Game, t: u8, want: super::db::ItemId, n: u32) -> f32 {
    let mut secs = 0.0;
    let home = g.world.hearth;
    while g.player.bag.count(want) + g.stores.get(want) < n && secs < 900.0 {
        let spot =
            g.world.find_all(t).into_iter().min_by_key(|(x, y)| (x - home.0).abs() + (y - home.1).abs() * 2);
        let Some((x, y)) = spot else { break };
        // Stand in the nearest open tile or a little dug pocket.
        let stand = (-2..=2)
            .flat_map(|dx| (-1..=2).map(move |dy| (x + dx, y + dy)))
            .find(|(a, b)| !g.world.solid(*a, *b) && !g.world.solid(*a, *b - 1))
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
    let mut g = Game::new(21, None);
    g.next_tide = 9999;
    let (hx, hy) = g.world.hearth;
    let mut log = vec![];
    g.player.bag.add(item::PICK_FLINT, 1);
    g.player.bag.add(item::AXE_FLINT, 1);
    hold(&mut g, item::AXE_FLINT);
    log.push(("wood", gather(&mut g, tile::TRUNK, item::WOOD, 45)));
    hold(&mut g, item::PICK_FLINT);
    log.push(("stone", gather(&mut g, tile::STONE, item::STONE, 30)));
    log.push(("clay", gather(&mut g, tile::CLAY, item::CLAY, 10)));
    log.push(("coal", gather(&mut g, tile::COAL, item::COAL, 18)));
    log.push(("copper", gather(&mut g, tile::COPPER, item::COPPER_ORE, 45)));
    println!("gathering seconds: {log:?}");
    for (what, t) in &log {
        assert!(*t < 240.0, "{what} takes {t:.0} s");
    }
    // Build the first stations by hand, using real placement.
    for (id, t, dx) in [(item::WORKBENCH, tile::WORKBENCH, -3), (item::FORGE, tile::FORGE, 3)] {
        g.command(Cmd::Travel(hx, hy));
        g.command(Cmd::Craft(recipe(item::PLANKS), 6));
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
    // The first pick is a Deed, so a first song is always within reach.
    assert!(!g.deeds.is_empty());
    let mut ids: Vec<(u32, u32)> = g.deeds.iter().map(|d| (d.weight, d.id)).collect();
    ids.sort_unstable_by(|a, b| b.cmp(a));
    g.command(Cmd::Weave(ids.iter().take(3).map(|d| d.1).collect()));
    println!("first song: {:?} power {}", g.songs[0].title, g.songs[0].power);
    let done = g.goals.done.iter().filter(|d| **d).count();
    assert!(done >= 4, "{done} goals done: {:?}", g.goals.done);
}
fn item_name(id: super::db::ItemId) -> &'static str {
    &super::db::item_def(id).label
}

/// One fight with a lured beast, with the gear a player would have when they can make its lure.
fn beast(seed: u64, k: usize) -> Fight {
    let name = super::nature::GIANTS[k];
    let mut g = Game::new(seed, None);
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
    g.player.bag.0[0] = Some(super::inv::Stack { id: lure, n: 1 });
    g.player.bag.0[1] = Some(super::inv::Stack { id: blade, n: 1 });
    g.player.bag.0[2] = Some(super::inv::Stack { id: item::ROAST, n: 6 });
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
    let mut wins = vec![];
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
    }
    // Copper and silver should be enough, but not by much.
    assert!(wins.iter().all(|w| *w >= 3), "too hard: {wins:?}");
    assert!(wins.iter().any(|w| *w < 6) || cfg!(debug_assertions), "every beast is a pushover: {wins:?}");
}
