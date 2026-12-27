//! Tests of Kin who think ahead: whole days watched for the big plans, and small staged moments
//! for the rest.
use super::aims::Aim;
use super::balance::village;
use super::body::DT;
use super::brain::Aid;
use super::db::{creature, item, tile, tile_def};
use super::game::{Cmd, Game};
use super::kin::{Role, Task, Trait};
use super::path::{self, P};
use super::player::Input;
use super::renown::{Boon, Test, data, level_at, perk};
use super::rooms::Kind;
use super::trek::{Stage, Trek};
use glam::vec2;

fn run(g: &mut Game, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
    }
}
fn far(a: P, b: P) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}
/// A quiet morning with a full larder, and everyone well.
fn calm(g: &mut Game) {
    g.next_tide = 99;
    g.ext.next_raid = 99;
    g.time = 0.05;
    g.day = 4;
    g.stores.add(item::BREAD, 400);
    g.stores.add(item::TORCH, 40);
    g.stores.add(item::PICK_FLINT, 2);
    for k in &mut g.kin {
        well(k);
    }
}
fn well(k: &mut super::kin::Kin) {
    (k.food, k.rest, k.spirits) = (100.0, 100.0, 90.0);
    k.hp = k.max_hp();
}
fn stand(g: &mut Game, i: usize, p: P) {
    let k = &mut g.kin[i];
    k.body.pos = vec2(p.0 as f32 + 0.5, p.1 as f32 + 1.0);
    k.body.was = k.body.pos;
    k.body.vel = glam::Vec2::ZERO;
    k.reset_task();
    k.wait = 0.0;
}
/// A lit hall cut from the rock with the first `n` Kin in it, a tile or two apart.
fn hall(g: &mut Game, n: usize) -> P {
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 24, hy + 60);
    g.hollow(x, y - 6, x + 36, y);
    for c in 0..5 {
        g.world.put(x + 2 + c * 8, y - 3, tile::TORCH);
    }
    g.kin.truncate(n);
    for i in 0..n {
        stand(g, i, (x + 4 + i as i32 * 2, y));
        g.kin[i].traits = [Trait::Cheerful, Trait::Nimble];
        g.kin[i].gear.jobs = [0; 5];
        well(&mut g.kin[i]);
    }
    g.mobs.clear();
    (x, y)
}

/// Work and life share the day. After a good stint with nothing pressing they take a breather,
/// which is when a scene may begin. Then they go on. With empty Stores they do not.
#[test]
fn after_a_good_stint_they_take_a_breather() {
    let breaks = |hungry: bool| {
        let mut g = village(7);
        calm(&mut g);
        g.tick = 40_000;
        hall(&mut g, 1);
        if hungry {
            let all: Vec<_> = g.stores.iter().collect();
            for (it, n) in all {
                g.stores.take(it, n);
            }
        }
        // Long enough ago for one, not for a second.
        g.kin[0].gear.breath = g.tick - 9000;
        let (mut on, mut times) = (false, 0);
        for _ in 0..(40.0 / DT) as usize {
            g.step(&Input::default());
            let now = g.kin[0].gear.aid == Aid::Break;
            times += u32::from(now && !on);
            on = now;
        }
        (times, on)
    };
    assert_eq!(breaks(false), (1, false), "one breather, and back to work");
    assert_eq!(breaks(true), (0, false), "food comes first");
}

// ---- homes ---------------------------------------------------------------------------------------

/// With a player who does nothing but own a hut: the Kin find ground, build rooms with beds, move
/// in, open a mine for stone, and never touch the hut.
#[test]
fn kin_raise_their_own_rooms_and_leave_what_a_player_built_alone() {
    let mut g = village(8);
    let (hx, hy) = g.world.hearth;
    // A roof with a beam under it, open below so nobody is shut out by it.
    let mut hut: Vec<P> = (hx + 18..=hx + 23).map(|x| (x, hy - 6)).collect();
    hut.push((hx + 20, hy - 5));
    for p in &hut {
        g.world.put(p.0, p.1, tile::PLANKS);
        g.ext.placed.insert(*p);
    }
    let mut shown = 0;
    let (mut over, mut stone) = (false, false);
    while g.day < 8 && (g.ext.mind.built < 2 || g.homes() < 2 || !stone) {
        run(&mut g, 5.0);
        if let Some(site) = &g.ext.mind.site {
            let trees = g
                .marks
                .iter()
                .filter(|(p, m)| m.mark == super::kin::Mark::Build(item::SAPLING) && site.covers(**p));
            assert_eq!(trees.count(), 0, "a tree goes in where a room goes up");
        }
        stone |= g.stores.get(item::STONE) > 0;
        shown = shown.max(g.ext.mind.plans.iter().filter(|p| g.marks.contains_key(p)).count());
        over |= g.ext.mind.plans.iter().any(|p| hut.contains(p));
    }
    assert!(g.ext.mind.built >= 2, "built {} by day {}", g.ext.mind.built, g.day);
    assert!(g.homes() >= 2, "{} with a home", g.homes());
    assert!(shown > 5 && !over);
    assert!(hut.iter().all(|p| g.world.get(p.0, p.1) == tile::PLANKS), "the hut stands");
    assert!(g.ext.mind.mines > 0 || g.ext.mind.mine.is_some(), "and dug for stone");
    assert!(stone, "no stone in all that time");
}

#[test]
fn the_rock_a_room_is_cut_from_is_never_quarried() {
    let mut g = Game::new(3);
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 24, hy + 70);
    g.build_home(x, y, 8, &[3]);
    g.rooms_tick();
    let (under, away) = ((x + 5, y + 1), (x + 5, y + 4));
    for p in [under, away] {
        g.world.put(p.0, p.1, tile::STONE);
    }
    assert_eq!(g.may_dig(under, None, false), Err(super::manners::Never::Holds));
    assert_ne!(g.may_dig(away, None, false), Err(super::manners::Never::Holds));
    assert_eq!(g.may_dig(under, None, true), Ok(()), "a player's mark is an order");
}

#[test]
fn every_tree_gives_a_little_fibre() {
    let mut g = Game::new(3);
    let x = g.world.hearth.0 + 12;
    let y = g.world.surface_at(x) - 1;
    super::worldgen::grow_tree(&mut g.world, x, y, 6);
    g.kin.clear();
    g.fell(x, y, x as f32 - 1.0, true);
    run(&mut g, 6.0);
    assert!(g.drops.iter().any(|d| d.id == item::FIBER) || g.player.bag.count(item::FIBER) > 0);
}

// ---- expeditions ---------------------------------------------------------------------------------

/// A colony of six with a way down into a long lit tunnel, about to send people out.
fn setting_out(seed: u64) -> Game {
    let mut g = village(seed);
    calm(&mut g);
    let (hx, hy) = g.world.hearth;
    while g.kin.len() < 6 {
        let i = g.spawn_kin(vec2(hx as f32 + 0.5, hy as f32 + 1.0));
        well(&mut g.kin[i]);
    }
    for k in &mut g.kin {
        k.traits = [Trait::Explorer, Trait::Nimble];
    }
    // A shaft with a ladder, and a gallery at its foot with copper in the wall.
    let (x, y) = (hx + 14, hy + 40);
    g.hollow(x, y - 4, x + 60, y);
    for yy in g.world.surface_at(x)..=y {
        g.world.put(x, yy, tile::LADDER);
    }
    for c in 0..6 {
        g.world.put(x + 50 + c, y + 1, tile::COPPER);
    }
    g.mobs.clear();
    g.reach_now();
    g
}
fn off(g: &mut Game) -> bool {
    for _ in 0..12 {
        run(g, 1.0);
        if g.ext.mind.trek.is_some() {
            return true;
        }
    }
    false
}

#[test]
fn a_party_sets_out_and_comes_home_with_something_to_tell() {
    let mut g = setting_out(5);
    assert!(off(&mut g), "nobody went");
    let t = g.ext.mind.trek.clone().unwrap();
    assert!((2..=3).contains(&t.who.len()), "{} of {} away", t.who.len(), g.kin.len());
    assert!(t.goal.1 <= g.trek_floor() || t.far);
    let floor = g.trek_floor();
    let (mut out, mut lowest) = (false, 0);
    while g.ext.mind.trek.is_some() && g.day < 6 {
        run(&mut g, 1.0);
        g.mobs.clear();
        for k in g.kin.iter().filter(|k| g.on_trek(k.id)) {
            out |= far(k.tile(), g.world.hearth) > 40;
            lowest = lowest.max(k.tile().1);
        }
    }
    assert!(out, "they really went");
    assert_eq!(g.ext.mind.treks, 1);
    assert!(lowest <= floor + 8, "{lowest} is below {floor}");
    assert!(g.kin.iter().all(|k| !t.who.contains(&k.id) || far(k.tile(), g.world.hearth) < 90));
    assert!(g.chronicle.iter().any(|c| c.1.contains("came home")), "and told of it");
}

/// Stores that lack nothing.
fn brim(g: &mut Game) {
    for s in &super::manners::kin_data().stock {
        let n = g.want(s.item).full;
        g.stores.add(s.item, n);
    }
    assert!(g.lacking().is_empty(), "{:?}", g.lacking());
}

/// The Stores lack copper and nothing else, and copper shows in the gallery: that is where they
/// go, that is what the others hear, and that is what they bring.
#[test]
fn a_party_goes_for_what_the_stores_lack() {
    let mut g = setting_out(5);
    brim(&mut g);
    let have = g.stores.get(item::COPPER_ORE);
    g.stores.take(item::COPPER_ORE, have);
    assert!(off(&mut g), "nobody went");
    let t = g.ext.mind.trek.clone().unwrap();
    assert_eq!(t.aim, Aim::Ore(item::COPPER_ORE));
    let (hx, hy) = g.world.hearth;
    assert!(far(t.goal, (hx + 66, hy + 40)) < 16, "to {:?}", t.goal);
    assert!(t.aim.words(&g).contains("Copper"), "{}", t.aim.words(&g));
    while g.ext.mind.trek.is_some() && g.day < 6 {
        run(&mut g, 1.0);
        g.mobs.clear();
    }
    assert!(g.chronicle.iter().any(|c| c.1.contains("came home")), "and told of it");
    assert!(g.stores.get(item::COPPER_ORE) > 0);
}

/// Marks every spot there is to look at as seen.
fn seen_all(g: &mut Game) {
    while let Some(p) = g.trek_spots().first().copied().or_else(|| g.aim_hills().map(|a| a.1)) {
        g.ext.mind.been.push(p);
        assert!(g.ext.mind.been.len() < 60, "no end of new ground");
    }
}

/// Everything there and everywhere seen: they stay. One spot they do not know, and they go.
#[test]
fn nobody_sets_out_without_an_aim() {
    let mut g = setting_out(5);
    brim(&mut g);
    seen_all(&mut g);
    assert!(!off(&mut g), "went out for nothing: {:?}", g.ext.mind.trek);
    // The deepest one: any nearer, and somebody may hang a torch there before the party leaves.
    let deep = (0..g.ext.mind.been.len()).max_by_key(|k| g.ext.mind.been[*k].1).unwrap();
    g.ext.mind.been.remove(deep);
    assert!(off(&mut g), "there was something to see");
    assert_eq!(g.ext.mind.trek.as_ref().unwrap().aim, Aim::Unseen);
}

/// In a hole under a ceiling nobody can climb out of, dig out of or build out of: the others come
/// with a rope, and hand over hand it brings them up.
#[test]
fn someone_lost_is_fetched() {
    let mut g = setting_out(5);
    brim(&mut g);
    seen_all(&mut g);
    let (hx, hy) = g.world.hearth;
    // At the end of the gallery the floor is gone, and below is a wide hole.
    let (x, y) = (hx + 70, hy + 40);
    for px in x - 5..=x + 5 {
        for py in y + 1..=y + 12 {
            let air = (px - x).abs() <= 1 || py > y + 3 && py < y + 12 && (px - x).abs() < 5;
            g.world.put(px, py, if air && py < y + 12 { tile::AIR } else { tile::STILLSTONE });
            g.world.put_wall(px, py, tile::AIR);
        }
    }
    g.reach_now();
    let i = g.kin.len() - 1;
    let id = g.kin[i].id;
    let there = |g: &Game| g.kin.iter().find(|k| k.id == id).map(super::kin::Kin::tile).unwrap();
    stand(&mut g, i, (x, y + 11));
    // Has tried and tried.
    g.kin[i].gear.lost = 9;
    let (mut sought, mut was, mut hung) = (false, there(&g), 0);
    for n in 0..(400.0 / DT) as usize {
        if n % 60 == 0 {
            for it in [item::WOOD, item::PLATFORM] {
                let n = g.stores.get(it);
                g.stores.take(it, n);
            }
            g.mobs.clear();
        }
        g.step(&Input::default());
        g.fx.clear();
        sought |= g.ext.mind.trek.as_ref().is_some_and(|t| t.aim == Aim::Lost(id));
        hung += u32::from(g.hangs(id));
        let now = there(&g);
        assert!(far(now, was) <= 2, "whisked from {was:?} to {now:?}");
        was = now;
        if sought && g.ext.mind.trek.is_none() {
            break;
        }
    }
    assert!(sought, "nobody went to look");
    assert!((60..600).contains(&hung), "{hung} ticks on the rope");
    assert!(far(was, (hx, hy)) < 60, "still at {was:?}: {}", g.kin[i].thought);
    let told = &g.chronicle.iter().rfind(|c| c.1.contains("came home")).unwrap().1;
    assert!(told.contains("is back"), "{told}");
}

/// A thought put off for want of room is no failure: only who has really looked for the way home and found none is lost.
#[test]
fn nobody_is_lost_for_want_of_room_to_think() {
    let mut g = village(5);
    calm(&mut g);
    g.reach_now();
    let (x, y) = hall(&mut g, 1);
    for it in [item::WOOD, item::PLATFORM] {
        let n = g.stores.get(it);
        g.stores.take(it, n);
    }
    // Shut in behind what nobody can dig.
    for (xx, yy) in (x - 1..=x + 37).flat_map(|xx| (y - 7..=y + 1).map(move |yy| (xx, yy))) {
        if g.world.solid(xx, yy) {
            g.world.put(xx, yy, tile::STILLSTONE);
        }
    }
    let from = g.kin[0].tile();
    g.ext.brain.limit = Some(g.ext.brain.nodes.get());
    assert!(!g.walk_home(0, from, Task::Rest, "Home."));
    assert_eq!(g.kin[0].gear.lost, 0, "lost without having looked");
    g.ext.brain.limit = None;
    g.ext.brain.cut.set(false);
    assert!(!g.walk_home(0, from, Task::Rest, "Home."));
    assert_eq!(g.kin[0].gear.lost, 1);
}

/// From a tunnel dug since the map was made they find back to it, and from there everybody knows the way.
#[test]
fn a_new_tunnel_leads_back_to_the_known_way() {
    let mut g = setting_out(5);
    let (hx, hy) = g.world.hearth;
    // On from the end of the gallery, down and round a corner.
    let (x, y) = (hx + 74, hy + 40);
    for (xx, yy) in (0..14).flat_map(|n| [(x + 1 + n, y - 1 + n / 3), (x + 1 + n, y + n / 3)]) {
        g.world.put(xx, yy, tile::AIR);
        g.world.put(xx, y + 1 + (xx - x - 1) / 3, tile::STONE);
    }
    let from = (x + 14, y + 4);
    assert!(!g.ext.brain.reach.has(from) && path::floor(&g.world, from.0, from.1));
    let before = g.ext.brain.nodes.get();
    let near = |p: P| far(p, (hx, hy)) <= 4;
    let r = g.way(from, (hx, hy), 9000, near).expect("there is a way home");
    assert!(near(*r.last().unwrap()) && r[0] == from);
    let spent = g.ext.brain.nodes.get() - before;
    assert!(spent < 400, "{spent} tiles looked at");
}

/// Less way for the same work: what lies on the way is done in passing.
#[test]
fn a_dark_spot_is_lit_in_passing_and_the_larder_visited_once() {
    let mut g = village(5);
    calm(&mut g);
    let (x, y) = hall(&mut g, 1);
    for c in 0..5 {
        g.world.put(x + 2 + c * 8, y - 3, tile::AIR);
    }
    let dark = (x + 20, y);
    g.ext.brain.dark = vec![dark];
    g.kin[0].go((x + 4..=x + 30).map(|xx| (xx, y)).collect(), Task::Walk);
    for _ in 0..(8.0 / DT) as usize {
        // Nothing but the walk itself.
        g.kin[0].wait = 1.0;
        g.step(&Input::default());
        g.fx.clear();
    }
    assert_eq!(g.world.get(dark.0, dark.1), tile::TORCH, "walked past the dark");
    // At the larder with their hands full, and fit for a meal later: a bite now, if there is one that is not half wasted.
    for (food, bite) in [(60.0, true), (95.0, false)] {
        for it in g.stores.iter().map(|s| s.0).filter(|it| *it != item::BARLEY).collect::<Vec<_>>() {
            let n = g.stores.get(it);
            g.stores.take(it, n);
        }
        g.stores.add(item::BERRY, 9);
        g.kin[0].food = food;
        g.kin[0].pocket(item::STONE, 3);
        g.kin[0].go(vec![], Task::Deposit);
        run(&mut g, 1.0);
        assert_eq!(g.kin[0].task == Task::Eat, bite, "at {food}: {:?}", g.kin[0].task);
        g.kin[0].reset_task();
    }
}

/// Down below they need light, over the hills by day they do not.
#[test]
fn without_torches_they_only_go_over_the_hills() {
    let mut g = setting_out(5);
    let n = g.stores.get(item::TORCH);
    g.stores.take(item::TORCH, n);
    assert!(off(&mut g), "nobody went");
    let t = g.ext.mind.trek.clone().unwrap();
    assert!(t.far, "down in the dark to {:?}", t.goal);
}

/// The way home may run along bare walls with nothing underfoot. Whoever came off it climbs back to it and goes on, and
/// does not stop half way up: there one lets go, and climbs the same three tiles for ever.
#[test]
fn a_party_climbs_back_up_to_its_way_home() {
    let mut g = village(5);
    calm(&mut g);
    // A hall with a shaft in its roof. The way leads down the shaft and on right under the roof.
    let (hx, hy) = g.world.hearth;
    let (x, y) = (hx + 14, hy + 30);
    g.hollow(x, y - 5, x + 20, y);
    let top = g.world.surface_at(x) - 1;
    let shaft = (top..y - 5).map(|yy| (x, yy));
    let hall = (y - 5..=y).flat_map(|yy| (x..=x + 20).map(move |xx| (xx, yy)));
    for (xx, yy) in shaft.chain(hall) {
        g.world.put(xx, yy, tile::AIR);
        g.world.put_wall(xx, yy, tile::STONE);
    }
    let over = path::route(&g.world, (hx, hy), (x, top), &path::Rules::walk(4000), |p, _| p == (x, top));
    let mut way = over.expect("a way over the hill").0;
    way.extend((top + 1..=y - 5).map(|yy| (x, yy)));
    way.extend((x + 1..=x + 20).map(|xx| (xx, y - 5)));
    g.ext.brain.trek_path = way;
    let who = g.kin[..2].iter().map(|k| k.id).collect();
    let (goal, now) = ((x + 20, y - 5), g.tick);
    g.ext.mind.trek =
        Some(Trek { who, goal, stage: Stage::Back, since: now, left: now, seen: true, ..Default::default() });
    stand(&mut g, 0, (x + 6, y));
    stand(&mut g, 1, (x + 9, y));
    let secs = (0..90).take_while(|_| {
        run(&mut g, 1.0);
        g.ext.mind.trek.is_some()
    });
    let secs = secs.count();
    assert!(secs < 60, "after {secs} s they are at {:?} and {:?}", g.kin[0].tile(), g.kin[1].tile());
}

/// Whatever became of it, a party has something to say, in plain words and two sentences.
#[test]
fn a_party_always_has_something_to_tell() {
    let g = setting_out(5);
    let (hx, hy) = g.world.hearth;
    let goal = (hx + 70, hy + 40);
    let plain = || Trek { goal, seen: true, ..Default::default() };
    let all = [
        (Trek { got: vec![(item::COAL, 12)], ..plain() }, "They brought 12 Coal."),
        (Trek { places: vec!["the Old Bridge".into()], ..plain() }, "They found the Old Bridge."),
        (Trek { saw: Some((item::SILVER_ORE, goal)), ..plain() }, "too hard for our picks"),
        (plain(), "the way there is lit now"),
        (Trek { aim: Aim::Place("the Old Bridge".into()), ..plain() }, "the way to the Old Bridge"),
        (Trek { seen: false, why: "We are hurt. Home.".into(), ..plain() }, "turned back"),
        (Trek { far: true, goal: (hx + 300, hy), ..plain() }, "300 paces east there are"),
        (Trek { aim: Aim::Lost(99), ..plain() }, "No sign of"),
    ];
    for (t, want) in all {
        let told = g.trek_news(&t);
        assert!(told.contains(want), "{told:?} has no {want:?}");
        assert!(told.len() < 130, "{told}");
    }
}

/// Under a ledge nobody can climb round, their land ends: they lay a way up, and it can be walked
/// there and back.
#[test]
fn a_cliff_that_shuts_them_in_gets_a_way() {
    let mut g = village(8);
    calm(&mut g);
    g.stores.add(item::WOOD, 200);
    let (hx, hy) = g.world.hearth;
    let x = hx + 40;
    for px in hx + 16..x + 60 {
        for py in hy - 40..=hy + 8 {
            let rock = py > hy || px >= x && py >= hy - 9 || px >= x - 4 && py == hy - 9;
            g.world.put(px, py, if rock { tile::STONE } else { tile::AIR });
            g.world.put_wall(px, py, tile::AIR);
        }
    }
    g.reach_now();
    let up = (x + 20, hy - 10);
    assert!(!g.ext.brain.reach.has(up), "no cliff at all");
    for _ in 0..300 {
        run(&mut g, 1.0);
        g.mobs.clear();
        if g.chronicle.iter().any(|c| c.1.contains("laid a way to the east")) {
            break;
        }
    }
    assert!(g.chronicle.iter().any(|c| c.1.contains("laid a way to the east")), "{:?}", g.ext.mind.way);
    let foot = (x - 10, hy);
    for (a, b) in [(foot, up), (up, foot)] {
        assert!(path::find(&g.world, a, b, 9000, |p| p == b).is_some(), "no way {a:?} to {b:?}");
    }
    g.reach_now();
    assert!(g.ext.brain.reach.has(up));
}

/// With nothing left to do they practice, and it makes them no more than fair.
#[test]
fn free_hands_practice() {
    let mut g = village(8);
    calm(&mut g);
    let (hx, hy) = g.world.hearth;
    stand(&mut g, 0, (hx + 3, hy));
    g.kin[0].skills[4] = 1.0;
    assert!(g.practice(0, (hx + 3, hy)));
    let (mut swings, id) = (0, g.kin[0].id);
    for _ in 0..30 * 60 {
        g.step(&Input::default());
        let k = g.kin.iter().find(|k| k.id == id).unwrap();
        swings += i32::from(k.gear.aid == Aid::Drill && k.swing >= 1.0);
    }
    assert!(swings > 6, "{swings} swings");
    assert!(g.kin[0].skills[4] > 1.0);
    g.kin[0].skills[4] = 3.0;
    assert!(!g.practice(0, (hx + 3, hy)), "that will do");
}

#[test]
fn a_rally_calls_the_party_back_and_a_closed_seal_stops_it() {
    let mut g = setting_out(5);
    assert!(off(&mut g));
    g.command(Cmd::Rally);
    run(&mut g, 1.0);
    let back = g.ext.mind.trek.as_ref().is_none_or(|t| t.stage == Stage::Back);
    assert!(back, "still out: {:?}", g.ext.mind.trek);
    // However good the pick, nobody goes past the first closed seal.
    g.stores.add(item::PICK_HEART, 1);
    let first = g.world.layers[0].bottom;
    assert!(g.trek_floor() < first, "{} {first}", g.trek_floor());
    g.opened[0] = true;
    assert!(g.trek_floor() > first && g.trek_floor() < g.world.layers[1].bottom);
    // And never past what their gear is good for.
    g.stores.take(item::PICK_HEART, 1);
    assert!(g.trek_floor() < first);
}

#[test]
fn nobody_sets_out_hungry_in_danger_or_against_the_hosts_wish() {
    type Spoil = fn(&mut Game);
    let spoil: [(&str, Spoil); 5] = [
        ("no food", |g| {
            let all: Vec<_> = g.stores.iter().collect();
            for (it, n) in all {
                if g.food_days() > 0.0 && it != item::TORCH {
                    g.stores.take(it, n);
                }
            }
        }),
        ("a raid today", |g| g.ext.next_raid = g.day),
        ("a tide tonight", |g| g.next_tide = g.day),
        ("switched off", |g| g.command(Cmd::Habit(super::mind::Habit::Trek, false))),
        ("too few", |g| g.kin.truncate(3)),
    ];
    for (why, f) in spoil {
        let mut g = setting_out(5);
        f(&mut g);
        assert!(!off(&mut g), "went out with {why}");
    }
}

#[test]
fn a_kin_left_below_looks_around_there() {
    let mut g = setting_out(5);
    g.ext.mind.no_trek = true;
    g.kin.truncate(1);
    let (hx, hy) = g.world.hearth;
    let at = (hx + 60, hy + 40);
    stand(&mut g, 0, at);
    g.kin[0].follow = true;
    g.player.teleport(vec2(at.0 as f32 + 2.5, at.1 as f32 + 1.0));
    g.keep_world();
    run(&mut g, 1.0);
    let id = g.kin[0].id;
    g.command(Cmd::Follow(id));
    assert!(!g.kin[0].follow);
    let (mut looked, mut spots) = (0, std::collections::BTreeSet::new());
    for s in 0..60 {
        run(&mut g, 1.0);
        // Once all of it is seen they may look elsewhere.
        assert!(s > 30 || g.kin[0].tile().1 > hy + 20, "went straight home, after {s} s");
        looked += i32::from(g.kin[0].gear.aid == Aid::Trek || matches!(g.kin[0].task, Task::Dig(_)));
        spots.insert(g.kin[0].tile().0 / 6);
    }
    assert!(looked > 20, "only {looked} s of looking: {:?} {}", g.kin[0].task, g.kin[0].thought);
    assert!(spots.len() >= 3, "stood about at {spots:?}");
}

/// Up a ledge is a hop. The same way back must go round the corner, not through it.
#[test]
fn a_way_walked_back_never_cuts_through_a_corner() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    g.world.put(x + 20, y, tile::STONE);
    let up = [(x + 18, y), (x + 19, y), (x + 20, y - 1), (x + 21, y - 1)];
    g.world.put(x + 21, y, tile::STONE);
    let ok = |v: &[P]| v.windows(2).all(|s| path::step_ok(&g.world, s[0], s[1]));
    assert!(ok(&up));
    let mut naive = up.to_vec();
    naive.reverse();
    assert!(!ok(&naive), "a step through the corner");
    let back = path::back(&g.world, &up);
    assert!(ok(&back), "{back:?}");
    assert_eq!((back[0], *back.last().unwrap()), (up[3], up[0]));
}

// ---- together ------------------------------------------------------------------------------------

#[test]
fn work_goes_to_the_one_who_is_nearer_or_better_at_it() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 2);
    for k in &mut g.kin {
        k.gear.jobs = [2, 0, 0, 0, 0];
        k.role = Role::Helper;
        k.skills = [0.0; 6];
        k.wait = 0.0;
    }
    let p = (x + 30, y);
    let free = |g: &Game, i: usize| g.better_than(i, p, (0, 0), &[]).is_some();
    stand(&mut g, 0, (x + 4, y));
    stand(&mut g, 1, (x + 20, y));
    assert!(free(&g, 0) && !free(&g, 1), "the nearer one");
    // A good digger is worth some steps.
    stand(&mut g, 1, (x + 8, y));
    g.kin[0].skills[0] = 8.0;
    assert!(!free(&g, 0) && free(&g, 1), "the better one");
    g.kin[0].task = Task::Sleep;
    assert!(!free(&g, 1), "but not one who is asleep");
}

#[test]
fn a_full_digger_has_their_load_taken_and_the_hurt_are_seen_to() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 3);
    stand(&mut g, 0, (x + 4, y));
    stand(&mut g, 1, (x + 24, y));
    stand(&mut g, 2, (x + 14, y));
    g.kin[1].pocket(item::STONE, 16);
    g.kin[1].task = Task::Dig((x + 25, y));
    assert!(g.haul(0, (x + 4, y)), "nobody came for it");
    assert_eq!((g.kin[0].gear.aid, g.kin[0].gear.care), (Aid::Haul, Some(g.kin[1].id)));
    assert!(g.kin[0].gear.why.contains("pockets are full"), "{}", g.kin[0].gear.why);
    stand(&mut g, 0, (x + 23, y));
    g.kin[0].gear.care = Some(g.kin[1].id);
    g.take_load(0);
    assert_eq!((g.kin[0].carried(), g.kin[1].carried()), (16, 0));
    // The hurt one gets a bandage, once in a while.
    let hp = g.kin[2].max_hp() * 0.3;
    g.kin[2].hp = hp;
    g.kin[2].task = Task::Rest;
    g.tick = 5000;
    assert!(g.go_bandage(0, (x + 23, y)), "nobody tends them");
    stand(&mut g, 0, (x + 15, y));
    g.kin[0].gear.care = Some(g.kin[2].id);
    g.bandage(0);
    assert!(g.kin[2].hp > hp + 10.0);
    g.kin[2].hp = hp;
    assert!(!g.go_bandage(0, (x + 15, y)), "not again so soon");
}

#[test]
fn a_guard_with_nothing_else_walks_the_rounds() {
    let mut g = village(3);
    calm(&mut g);
    g.day = 1;
    g.mobs.clear();
    g.kin.truncate(1);
    g.kin[0].role = Role::Guard;
    g.kin[0].gear.jobs = [0; 5];
    // Nothing in the Stores to build or light with.
    let all: Vec<_> = g.stores.iter().filter(|s| s.0 != item::BREAD).collect();
    for (it, n) in all {
        g.stores.take(it, n);
    }
    g.time = g.night_start() + 0.01;
    let (mut lo, mut hi, mut walked) = (i32::MAX, i32::MIN, 0);
    for _ in 0..60 {
        run(&mut g, 1.0);
        let x = g.kin[0].tile().0;
        (lo, hi) = (lo.min(x), hi.max(x));
        walked += i32::from(g.kin[0].gear.aid == Aid::Patrol);
    }
    assert!(hi - lo >= 20, "kept to {lo}..{hi}");
    assert!(walked > 30, "stood for most of it: {walked}");
}

#[test]
fn everyone_far_off_comes_in_before_a_raid() {
    let mut g = setting_out(5);
    g.ext.mind.no_trek = true;
    g.kin.truncate(1);
    let (hx, hy) = g.world.hearth;
    stand(&mut g, 0, (hx + 60, hy + 40));
    g.ext.next_raid = g.day;
    g.time = Game::RAID_TIME - 0.04;
    run(&mut g, 3.0);
    let k = &g.kin[0];
    assert_eq!(k.task, Task::Rest, "{}", k.thought);
    assert!(k.gear.why.contains("trouble"), "{}", k.gear.why);
    run(&mut g, 20.0);
    assert!(far(g.kin[0].tile(), (hx, hy)) < 70, "on the way: {:?}", g.kin[0].tile());
}

#[test]
fn practice_beside_someone_skilled_teaches_twice_as_much() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 2);
    let mut gain = |mentor: f32, at: i32| {
        g.kin[0].skills[0] = 1.0;
        g.kin[1].skills[0] = mentor;
        stand(&mut g, 1, (x + at, y));
        g.learn(0, 0, 0.06);
        g.kin[0].skills[0] - 1.0
    };
    let alone = gain(1.0, 6);
    assert!((gain(8.0, 6) / alone - 2.0).abs() < 0.05);
    assert!((gain(8.0, 30) / alone - 1.0).abs() < 0.05, "too far off to learn from");
}

#[test]
fn spare_gear_goes_to_whoever_will_use_it_best() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 3);
    // Somebody down in the deep does not find it in their hand: they have to be at the Stores.
    stand(&mut g, 2, (x + 8, y));
    let (hx, hy) = g.world.hearth;
    for i in 0..2 {
        stand(&mut g, i, (hx + i as i32, hy));
    }
    for k in &mut g.kin {
        k.gear.weapon = None;
        k.skills[4] = 1.0;
        k.role = Role::Helper;
    }
    g.kin[1].role = Role::Guard;
    g.stores.add(item::BLADE_COPPER, 2);
    g.tick = 900;
    g.hand_out();
    assert_eq!(g.kin[1].gear.weapon, Some(item::BLADE_COPPER), "the guard");
    g.hand_out();
    assert_eq!(g.kin[0].gear.weapon, Some(item::BLADE_COPPER), "then whoever is there");
    g.stores.add(item::BLADE_COPPER, 1);
    g.hand_out();
    assert_eq!(
        (g.kin[2].gear.weapon, g.stores.get(item::BLADE_COPPER)),
        (None, 1),
        "not across the mountain"
    );
}

// ---- danger --------------------------------------------------------------------------------------

#[test]
fn they_strike_together_and_stand_up_for_the_weak() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 3);
    let beast = creature("gloamling");
    let at = |d: f32| vec2(x as f32 + d, y as f32 + 1.0);
    stand(&mut g, 0, (x + 10, y));
    stand(&mut g, 1, (x + 20, y));
    stand(&mut g, 2, (x + 30, y));
    let near = g.spawn_mob(beast, at(9.0), false);
    let other = g.spawn_mob(beast, at(12.5), false);
    let me = g.kin[0].body.center();
    assert_eq!(g.pick_foe(0, me, 11.0).map(|f| f.0), Some(near), "the nearest");
    g.ext.brain.focus = Some((g.mobs[other].id, g.tick));
    assert_eq!(g.pick_foe(0, me, 11.0).map(|f| f.0), Some(other), "the one a friend is striking");
    g.ext.brain.focus = None;
    let third = g.spawn_mob(beast, at(14.0), false);
    stand(&mut g, 1, (x + 14, y));
    assert_ne!(g.pick_foe(0, me, 11.0).map(|f| f.0), Some(third));
    g.kin[1].hp = 5.0;
    assert_ne!(g.pick_foe(0, me, 11.0).map(|f| f.0), Some(near), "the one at a hurt friend");
}

#[test]
fn a_guard_does_not_stand_all_day_over_a_beast_behind_rock() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    calm(&mut g);
    g.time = 0.3;
    g.kin[0].role = Role::Guard;
    stand(&mut g, 0, (x + 10, y));
    // Shut in a hole under the floor, near enough to hear. Creatures only stay near a player.
    g.player.teleport(vec2(x as f32 + 1.5, y as f32 + 1.0));
    g.world.put(x + 11, y + 4, tile::AIR);
    let m = g.spawn_mob(creature("gloamling"), vec2(x as f32 + 11.5, y as f32 + 5.0), false);
    let mut there = 0;
    for _ in 0..40 {
        run(&mut g, 1.0);
        g.mobs[m].hp = 20.0;
        there += i32::from(g.kin[0].tile() == (x + 10, y));
    }
    assert!(there < 15, "stood over it for {there} of 40 s: {}", g.kin[0].thought);
}

/// Whoever holds a shrine cannot be everywhere. While the Hush sits on it, those who walk with
/// them go and clear it, even when the player is somewhere else.
#[test]
fn those_who_walk_with_a_player_clear_the_shrine() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 3);
    calm(&mut g);
    g.player.teleport(vec2(x as f32 + 5.5, y as f32 + 1.0));
    for k in &mut g.kin {
        k.follow = true;
        k.gear.weapon = Some(item::BLADE_COPPER);
    }
    let shrine = (x + 26, y);
    g.siege = Some(super::siege::Siege {
        shrine,
        index: 0,
        progress: 0.0,
        strokes: 0,
        need: 5,
        wave_t: 99.0,
        warden: None,
        muffled: false,
        t: 0.0,
    });
    let at = super::game::tile_center(shrine.0, shrine.1);
    let sat = |g: &Game| g.mobs.iter().filter(|m| m.body.center().distance(at) < 3.0).count();
    for i in 0..4 {
        g.spawn_mob(creature("hushling"), at + vec2(i as f32 - 1.5, -1.0), true);
    }
    run(&mut g, 1.0);
    assert!(sat(&g) > 0, "the Hush wants the shrine quiet");
    run(&mut g, 19.0);
    let kin: Vec<_> = g.kin.iter().map(|k| (k.tile(), k.hp, k.thought.clone())).collect();
    assert_eq!(sat(&g), 0, "nobody went: {kin:?}");
    assert_eq!(g.post((shrine.0 + 60, shrine.1)), None, "not those of a player who is elsewhere");
}

/// A blow counts to a beast's hide, as a player's does. Nobody has to stand in the jaws of
/// something big to land one.
#[test]
fn a_blow_reaches_the_hide_of_something_big() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    calm(&mut g);
    stand(&mut g, 0, (x + 10, y));
    g.kin[0].traits = [Trait::Brave, Trait::Strong];
    g.kin[0].role = Role::Guard;
    g.kin[0].gear.weapon = Some(item::BLADE_COPPER);
    let from = g.kin[0].body.center();
    let m = g.spawn_mob(creature("muffler"), from + vec2(2.1, 0.45), false);
    g.player.teleport(vec2(x as f32 + 5.5, y as f32 + 1.0));
    (g.mobs[m].stun, g.mobs[m].hp) = (9.0, 30.0);
    run(&mut g, DT);
    assert!(!g.kin[0].body.overlaps(&g.mobs[m].body), "at arm's length");
    assert!(g.mobs[m].hp < 30.0 && g.shots.is_empty(), "a blow and no arrow: {}", g.kin[0].thought);
}

/// Beside a player a Warden is fought at arm's length: out of its jaws, and back for the next blow.
#[test]
fn a_warden_is_fought_at_arms_length() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 3);
    calm(&mut g);
    g.player.teleport(vec2(x as f32 + 19.5, y as f32 + 1.0));
    let lair = vec2(x as f32 + 15.0, y as f32 + 1.0);
    let m = g.spawn_mob(creature("mother_root"), lair, true);
    for i in 0..3 {
        stand(&mut g, i, (x + 14 + i as i32, y));
        g.kin[i].follow = true;
        g.kin[i].gear.weapon = Some(item::BLADE_COPPER);
    }
    let (mut caught, mut dealt) = (0, 0.0);
    for _ in 0..480 {
        g.kin.iter_mut().for_each(well);
        g.player.hp = 100.0;
        (g.mobs[m].hp, g.mobs[m].body.pos, g.mobs[m].body.vel) = (300.0, lair, glam::Vec2::ZERO);
        run(&mut g, DT);
        dealt += 300.0 - g.mobs[m].hp;
        caught += g.kin.iter().filter(|k| k.body.overlaps(&g.mobs[m].body)).count();
    }
    // Eight seconds, three Kin: they used to stand in its jaws for all of it.
    assert!(caught < 480, "in its jaws for {caught} of 1440 ticks");
    assert!(dealt > 100.0, "and they strike: {dealt}");
}

/// Two found at the bottom of a shaft, starved between a beast at the top and one another's calls.
#[test]
fn nobody_starves_in_a_hole_for_fear_of_the_way_out() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 2);
    stand(&mut g, 0, (x + 10, y));
    stand(&mut g, 1, (x + 30, y));
    g.kin[0].hp = 20.0;
    let at = |d: f32| vec2(x as f32 + d, y as f32 + 1.0);
    let m = g.spawn_mob(creature("sporeling"), at(14.0), false);
    assert_eq!(g.judge(0, m), super::threat::Stance::Flee);
    g.flee(0, m);
    let from = g.kin[0].tile();
    assert!(!g.answer_alarm(0, from), "back into what they ran from");
    let from = g.kin[1].tile();
    assert!(g.answer_alarm(1, from), "a friend comes");
    g.kin[0].hp = 60.0;
    g.kin[0].food = 5.0;
    assert_eq!(g.judge(0, m), super::threat::Stance::Fight, "hungry enough to try");
    // Behind rock it is no reason to run at all.
    let me = g.kin[0].body.center();
    assert!(g.pick_foe(0, me, 6.5).is_some());
    g.world.put(x + 12, y, tile::STONE);
    g.world.put(x + 12, y - 1, tile::STONE);
    assert!(g.pick_foe(0, me, 6.5).is_none());
}

/// Across a chasm a spot may be near on the map and half a day away on foot. Nobody goes there
/// for work of their own, only for a player's mark.
#[test]
fn a_long_way_round_is_only_walked_when_asked() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    // A second hall right under the first, joined to it only at the far end.
    g.hollow(x, y + 6, x + 36, y + 9);
    for yy in y..=y + 9 {
        g.world.put(x + 36, yy, tile::LADDER);
    }
    let from = (x + 1, y);
    let ore = (x + 1, y + 10);
    g.world.put(ore.0, ore.1, tile::COPPER);
    assert!(g.route_beside(from, ore, 8000).is_none_or(|r| r.len() <= 80), "a long walk for nothing");
    let near = (x + 30, y + 10);
    g.world.put(near.0, near.1, tile::COPPER);
    assert!(g.route_beside(from, near, 8000).is_some(), "this one is on the way");
    g.world.put(x + 18, y + 9, tile::STONE);
    for yy in y + 6..=y + 9 {
        for xx in x + 2..x + 9 {
            g.world.put(xx, yy, tile::STONE);
        }
    }
    let ore = (x + 9, y + 10);
    g.world.put(ore.0, ore.1, tile::COPPER);
    g.command(Cmd::Mark(super::game::MarkKind::Dig, ore, ore));
    assert!(g.route_beside(from, ore, 8000).is_some(), "a player wants it");
}

/// A forge falls when any of the three tiles under it goes.
#[test]
fn nobody_digs_beside_the_foot_of_a_forge() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    let p = (x + 13, y + 1);
    assert!(g.may_dig(p, None, false).is_ok());
    g.world.put(p.0 + 1, y, tile::FORGE);
    assert!(g.may_dig(p, None, false).is_err(), "the forge would fall");
}

/// Whatever dropped in the deep caves used to draw one Kin after another down there alone.
#[test]
fn loose_things_in_the_deep_are_left_unless_a_player_works_there() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    calm(&mut g);
    // Within the stretch the colony looks after, but far under it.
    let y = y - 15;
    g.hollow(x, y - 4, x + 36, y);
    let (from, p) = ((x + 4, y), (x + 30, y));
    g.drops.clear();
    g.drop_item(vec2(p.0 as f32 + 0.5, p.1 as f32 + 0.8), item::COAL, 3);
    for _ in 0..180 {
        g.step(&Input::default());
        stand(&mut g, 0, from);
    }
    assert!(!g.fetch(0, from, None), "went down for a lump of coal");
    g.command(Cmd::Mark(super::game::MarkKind::Dig, (p.0 + 3, y + 1), (p.0 + 3, y + 1)));
    g.ext.brain.skip.clear();
    assert!(g.marked_near(p), "the mark is down");
    assert!(g.fetch(0, from, None), "a player works here");
}

/// A tree stood where a wall was to go. The mark on its trunk was never taken up, and the house
/// waited on it for days.
#[test]
fn a_tree_in_the_way_of_a_house_is_felled() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    calm(&mut g);
    let p = (x + 12, y);
    for k in 0..4 {
        g.world.put(p.0, p.1 - k, tile::TRUNK);
    }
    g.plan(p, super::kin::Mark::Dig);
    let from = g.kin[0].tile();
    assert!(
        g.job_mark(0, from, true, false) || g.job_mark(0, from, true, true),
        "left standing: {}",
        g.kin[0].gear.stuck
    );
    assert_eq!(g.kin[0].task, Task::Dig(p));
    run(&mut g, 60.0);
    assert_ne!(g.world.get(p.0, p.1), tile::TRUNK);
}

/// The Hush blew out the lamps of a room the Kin had raised, and without light it was no
/// home any more. Someone lights them again.
#[test]
fn lamps_the_hush_put_out_are_lit_again() {
    let mut g = Game::new(3);
    let hx = g.world.hearth.0;
    calm(&mut g);
    let at = (hx + 3, g.world.surface_at(hx + 3) - 2);
    g.world.put_wall(at.0, at.1, tile::PLANKS);
    g.world.put(at.0, at.1, tile::TORCH);
    g.snuff(super::game::tile_center(at.0, at.1));
    assert_eq!(g.world.get(at.0, at.1), tile::AIR);
    assert!(!g.ext.repairs.is_empty(), "nobody took note");
    run(&mut g, 200.0);
    assert_eq!(g.world.get(at.0, at.1), tile::TORCH, "left in the dark");
}

/// A corner beside a tile lets someone step past it, but nobody can stop there and work. Whole
/// groups used to climb to such a spot to lay a platform, fall, and climb again until they starved.
#[test]
fn platforms_are_only_laid_from_where_a_kin_can_hold_on() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    // A ledge to one side: beside it at head height there is a corner and nothing else.
    g.world.put(x + 10, y, tile::STONE);
    g.world.put(x + 9, y, tile::ROOTS);
    let can = |_: P| true;
    let rules = path::Rules { max: 4000, build: Some(&can), ..Default::default() };
    let to = (x + 9, y - 4);
    let (r, lay) = path::route(&g.world, (x + 8, y), to, &rules, |p, _| p == to).expect("a way up");
    let mut laid: Vec<P> = Vec::new();
    for (k, b) in lay {
        let p = r[k - 1];
        let on = laid.contains(&(p.0, p.1 + 1));
        assert!(on || path::holds(&g.world, p.0, p.1), "laid from thin air at {p:?}: {r:?}");
        laid.push(b);
    }
}

/// Two floors joined by a hole one tile wide. They once tried to leap across it and in under
/// the far lip, hit the rock, were set back, and tried again until they starved.
#[test]
fn a_hole_in_the_floor_is_climbed_and_not_leapt_through() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    g.hollow(x, y + 2, x + 20, y + 4);
    g.world.put(x + 10, y + 1, tile::AIR);
    for from in [x + 8, x + 12] {
        g.kin[0].body.pos = vec2(from as f32 + 0.5, y as f32 + 1.0);
        g.kin[0].reset_task();
        let to = (x + 3, y + 4);
        let r = g.way((from, y), to, 6000, |p| p == to).expect("there is a way down");
        for s in r.windows(2).filter(|s| (s[0].0 - s[1].0).abs() > 1 && s[1].1 > s[0].1) {
            assert!(!g.world.solid(s[1].0, s[0].1 + 1) || s[1].1 == s[0].1, "a leap under a roof: {s:?}");
        }
        g.kin[0].go(r, Task::Walk);
        for _ in 0..60 * 20 {
            g.step(&Input::default());
            g.kin[0].food = 90.0;
            if g.kin[0].tile().1 >= y + 3 {
                break;
            }
        }
        assert!(g.kin[0].tile().1 >= y + 3, "stuck at {:?}", g.kin[0].tile());
    }
}

#[test]
fn caves_far_from_home_are_left_dark() {
    let mut g = Game::new(3);
    let (hx, hy) = g.world.hearth;
    let (near, away) = ((hx + 10, hy + 20), (hx + 120, hy + 60));
    for p in [near, away] {
        g.hollow(p.0, p.1 - 3, p.0 + 12, p.1);
        let way: Vec<P> = (0..12).map(|d| (p.0 + d, p.1)).collect();
        g.note_trail(&way);
    }
    let t = &g.ext.brain.trail;
    assert!(t.iter().any(|p| far(*p, near) < 20) && t.iter().all(|p| far(*p, away) > 20), "{t:?}");
}

#[test]
fn an_archer_gives_ground() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 2);
    calm(&mut g);
    g.time = 0.3;
    stand(&mut g, 0, (x + 14, y));
    stand(&mut g, 1, (x + 12, y));
    g.kin[0].gear.weapon = Some(item::BOW_WOOD);
    g.stores.add(item::ARROW, 60);
    let m = g.spawn_mob(creature("gloamling"), vec2(x as f32 + 17.0, y as f32 + 1.0), false);
    let gap = |g: &Game| g.kin[0].body.center().distance(g.mobs[m].body.center());
    // Someone about, or the beast would be gone.
    g.player.teleport(vec2(x as f32 + 34.5, y as f32 + 1.0));
    let mut least = 99.0f32;
    let mut most = 0.0f32;
    for _ in 0..90 {
        g.mobs[m].hp = 20.0;
        g.mobs[m].body.vel = glam::Vec2::ZERO;
        g.mobs[m].body.pos = vec2(x as f32 + 17.0, y as f32 + 1.0);
        run(&mut g, DT);
        least = least.min(gap(&g));
        most = most.max(gap(&g));
    }
    assert!(most > least + 1.0 && most > 4.0, "stood at {least}..{most}");
}

#[test]
fn a_place_that_went_badly_is_left_alone_for_a_while() {
    let mut g = Game::new(3);
    let (x, y) = hall(&mut g, 1);
    g.kin[0].gear.tool = Some(item::PICK_COPPER);
    let ore = (x + 12, y + 1);
    g.world.put(ore.0, ore.1, tile::COPPER);
    g.reach_now();
    g.ext.brain.reach.ready = false;
    let from = g.kin[0].tile();
    let dig = |g: &mut Game| g.go_dig(0, from, &[ore], |t| tile_def(t).ore, "Mine.");
    g.scar((ore.0 + 1, y), super::mind::Woe::Beast);
    assert!(!dig(&mut g), "went where a beast lives");
    g.ext.mind.scars.clear();
    assert!(dig(&mut g), "nothing against it now");
}

/// A Kin lies among beasts. One friend alone would only lie down beside them, so nobody goes
/// alone. Three together do, and with the beasts gone one is enough.
#[test]
fn nobody_goes_alone_into_the_same_jaws() {
    let helpers = |friends: usize, beasts: usize| {
        let mut g = Game::new(3);
        while g.kin.len() < 4 {
            let at = g.kin[0].body.pos;
            g.spawn_kin(at);
        }
        let (x, y) = hall(&mut g, friends + 1);
        calm(&mut g);
        g.player.teleport(vec2(g.world.hearth.0 as f32, g.world.hearth.1 as f32));
        for k in &mut g.kin {
            k.traits = [Trait::Nimble; 2];
        }
        stand(&mut g, 0, (x + 30, y));
        (g.kin[0].downed, g.kin[0].hp) = (60.0, 0.0);
        g.mobs.clear();
        for b in 0..beasts {
            g.spawn_mob(creature("gloamling"), vec2((x + 28) as f32 + b as f32, y as f32 + 1.0), false);
        }
        let id = g.kin[0].id;
        g.tick = 30 * 40;
        g.rescue_call();
        g.kin.iter().filter(|k| k.task == Task::Help(id)).count()
    };
    assert_eq!(helpers(1, 0), 1);
    assert_eq!(helpers(1, 3), 0, "one more to lie there");
    assert_eq!(helpers(3, 1), 1, "one is enough for one");
    assert!(helpers(3, 3) > 1, "they go together");
}

#[test]
fn a_perk_lifts_the_fallen() {
    let up = |perks: &[&str]| {
        let mut g = Game::new(3);
        while g.kin.len() < 6 {
            let at = g.kin[0].body.pos;
            g.spawn_kin(at);
        }
        hall(&mut g, 6);
        calm(&mut g);
        g.ext.renown.perks = perks.iter().map(|p| (*p).to_string()).collect();
        g.ext.renown.more = perks.iter().map(|p| ((*p).to_string(), 9)).collect();
        g.refresh();
        for k in &mut g.kin {
            (k.downed, k.hp) = (60.0, 0.0);
        }
        g.player.teleport(vec2(g.world.hearth.0 as f32, g.world.hearth.1 as f32));
        run(&mut g, 40.0);
        g.kin.iter().any(|k| k.downed <= 0.0 && k.hp > 0.0)
    };
    assert!(up(&["rise"]));
    assert!(!up(&[]));
}

// ---- growth --------------------------------------------------------------------------------------

#[test]
fn levels_go_on_for_ever_and_each_asks_a_little_more() {
    let n = data().levels.len() as u32;
    let mut last = 1;
    for l in 1..=5000 {
        let step = level_at(l) - level_at(l - 1);
        assert!(step >= last && step <= last + 3, "level {l}: {last} then {step}");
        if l > n {
            assert_eq!(step, last + 1);
        }
        last = step;
    }
    assert_eq!(level_at(u32::MAX), u32::MAX, "no overflow");
    println!("{} {} {}", level_at(10), level_at(50), level_at(200));
}

#[test]
fn perks_never_break_however_often_they_are_taken() {
    assert!(data().perks.len() >= 20);
    for p in &data().perks {
        assert!((p.at(1) - p.amount).abs() < 1e-4, "{}: the first rank gives what it says", p.id);
        let mut last = p.at(1);
        let mut step = p.at(1);
        for r in 2..=1000 {
            let now = p.at(r);
            assert!(now > last && now < p.most, "{} rank {r}: {now} of {}", p.id, p.most);
            assert!(now - last <= step + 1e-5, "{} rank {r} gives more than the one before", p.id);
            (step, last) = (now - last, now);
        }
    }
    // What would break the game if it reached one: harm, hunger, free blocks and noise.
    for id in ["thick", "cooks", "thrift", "hush", "savers"] {
        assert!(perk(id).unwrap().most <= 0.7, "{id}");
    }
}

#[test]
fn a_perk_taken_again_grows_and_a_full_colony_gets_gifts() {
    let mut g = Game::new(3);
    g.ext.renown.perks = vec!["delvers".into()];
    g.refresh();
    let one = g.boons.of(Boon::Dig);
    g.ext.renown.owed = 2;
    g.ext.renown.offer = vec!["delvers".into()];
    g.command(Cmd::Perk(0));
    assert_eq!(g.ext.renown.rank("delvers"), 2);
    assert!(g.boons.of(Boon::Dig) > one);
    assert_eq!(g.ext.renown.perks.len(), 1, "listed once");
    // Past the most a colony holds, a level brings goods.
    g.ext.renown.primed = true;
    g.ext.renown.level = data().kin_most as u32 + 5;
    g.ext.renown.points = level_at(g.ext.renown.level + 1);
    assert_eq!(g.kin_cap(), data().kin_most);
    let had: u32 = g.stores.iter().map(|s| s.1).sum();
    g.tick = 30;
    g.renown_tick();
    assert_eq!(g.ext.renown.level, data().kin_most as u32 + 6);
    assert!(g.stores.iter().map(|s| s.1).sum::<u32>() >= had + 10, "no gift came");
}

#[test]
fn the_newer_perks_do_what_they_say() {
    let with = |id: &str| {
        let mut g = Game::new(3);
        g.ext.renown.perks = vec![id.to_string()];
        g.ext.renown.more = vec![(id.to_string(), 20)];
        g.refresh();
        g
    };
    let plain = Game::new(3);
    // Deep Pockets.
    let g = with("pockets");
    assert!(g.pockets(&g.kin[0]) > plain.pockets(&plain.kin[0]) + 12);
    // Old Maps.
    let mut g = with("maps");
    let known = |g: &Game| g.world.places.iter().filter(|p| p.found).count();
    let before = known(&g);
    for _ in 0..10 {
        g.old_maps();
    }
    assert!(known(&g) > before);
    // Seed Droppers.
    let mut g = with("seedlings");
    g.kin.clear();
    let mut left = 0;
    for n in 0..10 {
        let x = g.world.hearth.0 + 12 + n * 3;
        let y = g.world.surface_at(x) - 1;
        g.world.put(x, y + 1, tile::GRASS);
        super::worldgen::grow_tree(&mut g.world, x, y, 5);
        g.fell(x, y, x as f32 - 1.0, true);
        left += i32::from(g.world.get(x, y) == tile::SAPLING);
    }
    assert!(left >= 5, "{left} saplings");
    // Warm Welcome.
    let mut g = with("welcome");
    let bed = g.world.hearth;
    let bread = g.stores.get(item::BREAD);
    g.walk_in(bed);
    assert!(g.stores.get(item::BREAD) > bread);
    assert!(g.kin.last().unwrap().skills.iter().all(|s| *s > 3.0));
    // Good Teachers.
    let learnt = |mut g: Game| {
        g.kin[0].skills[0] = 1.0;
        g.learn(0, 0, 0.06);
        g.kin[0].skills[0]
    };
    assert!(learnt(with("teach")) > learnt(Game::new(3)) + 0.03);
}

// ---- the world goes on ---------------------------------------------------------------------------

/// Everyone gone, with a room half built, a party away, goals on show and places remembered as
/// bad. Nothing breaks, nothing keeps waiting for the dead, and one newcomer takes it all up.
#[test]
fn a_colony_outlives_its_last_kin_and_starts_again_with_one() {
    let mut g = setting_out(5);
    assert!(off(&mut g));
    while g.ext.mind.site.is_none() && g.day < 6 {
        run(&mut g, 1.0);
    }
    g.ext.renown.done = data().goals.iter().map(|q| q.id.clone()).collect();
    g.scar((0, 0), super::mind::Woe::Beast);
    let (level, wipes) = (g.ext.renown.level, g.ext.wipes);
    // The last fall, the quiet after it, and a wanderer at the fire (anew.rs).
    g.kin.clear();
    g.player.hp = 0.0;
    g.player.invuln = 0.0;
    g.hurt_player(50.0, g.player.body.center(), "A test.");
    run(&mut g, 6.0);
    assert_eq!(g.ext.wipes, wipes + 1, "everyone is gone");
    assert!(g.kin.is_empty() && g.ext.mind.trek.is_none(), "nobody is away");
    let g2 = super::save::decode(&super::save::encode(&g)).expect("an empty colony saves");
    assert!(g2.kin.is_empty());
    run(&mut g, 120.0);
    assert!(g.player.dead <= 0.0, "someone took up the Lantern");
    assert_eq!(g.current_goals().len(), 3);
    assert!(g.current_goals().iter().all(|q| !matches!(q.test, Test::Kin(0))));
    g.command(Cmd::Rally);
    g.command(Cmd::Rally);
    // And then the first Kin to join them.
    g.kin.clear();
    let (hx, hy) = g.world.hearth;
    let i = g.spawn_kin(vec2(hx as f32 + 0.5, hy as f32 + 1.0));
    g.kin[i].role = Role::Helper;
    g.kin[i].gear.jobs = Role::Helper.jobs();
    well(&mut g.kin[i]);
    g.time = 0.05;
    g.day += 1;
    let wood = |g: &Game| g.ext.felled + g.ext.mind.built + g.stores.get(item::PLANKS);
    let before = wood(&g);
    let mut idle = 0;
    for _ in 0..120 {
        run(&mut g, 1.0);
        idle += i32::from(g.kin.first().is_some_and(super::census::idle));
    }
    assert_eq!(g.kin.len(), 1);
    assert!(idle < 60, "the newcomer stood about for {idle} of 120 s");
    assert!(wood(&g) != before || !g.marks.is_empty(), "and got to work");
    assert!(g.ext.renown.level >= level);
}

/// Far out and high up, where rows are below zero and past the old floor of the world: asking is
/// always safe.
#[test]
fn nothing_minds_where_the_edge_of_the_world_is() {
    let mut g = Game::new(3);
    let (hx, hy) = g.world.hearth;
    for p in [(hx, -40), (hx - 30_000, hy), (hx + 30_000, hy + 5000), (hx, 100_000)] {
        g.scar(p, super::mind::Woe::Fall);
        assert!(g.scarred(p).is_some());
        let _ = (g.may_dig(p, None, false), g.better_than(0, p, (0, 0), &[]), g.ext.brain.reach.near(p, 2));
        let _ = g.route_beside(g.kin[0].tile(), p, 200);
    }
    g.ext.mind.far = 1_000_000;
    g.stats.max_depth = 1_000_000;
    g.ext.renown.done = data().goals.iter().map(|q| q.id.clone()).collect();
    g.tick = 30;
    g.renown_tick();
    assert_eq!(g.current_goals().len(), 3);
}

/// A world saved by version 0.1.0 after three days opens as it was, and is lived in for two more
/// days by Kin who plan for themselves.
#[test]
fn a_world_from_the_first_release_opens_and_plays_on() {
    let old = include_bytes!("../../tests/fixtures/v0.1.0-colony.cav");
    let mut g = super::save::decode(old).expect("a save from 0.1.0 opens");
    let (day, kin) = (g.day, g.kin.len());
    assert!(day >= 3 && kin > 0);
    assert!(g.ext.mind.site.is_none() && g.ext.mind.scars.is_empty(), "nothing of the new sort in it");
    let ids: Vec<u32> = g.kin.iter().map(|k| k.id).collect();
    // They mourn someone in this save, which is not what is looked at here either.
    g.kin.iter_mut().for_each(|k| k.spirits = 80.0);
    let mut planned = false;
    while g.day < day + 2 {
        run(&mut g, 1.0);
        // The one at the keys stands idle all this time. That is not what is looked at here.
        g.player.hp = g.max_hp();
        planned |= !g.ext.mind.plans.is_empty();
    }
    assert!(g.kin.len() >= kin, "{} of {kin} left", g.kin.len());
    // The one at the keys was falling when it was saved, and somebody took up their Lantern.
    let passed = g.chronicle.iter().filter(|c| c.0 >= day && c.1.contains("took up the Lantern")).count();
    let gone = ids.iter().filter(|n| g.kin.iter().all(|k| k.id != **n)).count();
    assert!(gone <= passed, "{gone} gone: {:?}", g.chronicle);
    assert!(planned, "old Kin learn new ways");
    let again = super::save::decode(&super::save::encode(&g)).expect("saves again");
    assert_eq!(again.ext.mind.built, g.ext.mind.built);
    assert!(again.ext.rooms.list.iter().filter(|r| r.kind == Kind::Bedroom).count() <= 20);
}

/// The Kin's own marks stay near home and are not left lying about.
#[test]
fn no_mark_of_their_own_is_left_far_out() {
    let mut g = village(8);
    let (hx, hy) = g.world.hearth;
    let x = hx - 60;
    let y = g.world.surface_at(x) + 6;
    assert!(g.world.solid(x, y));
    // One that belongs to nothing goes. A player's stays, wherever it is.
    g.plan((x, y), super::kin::Mark::Dig);
    let mine = (x + 1, y);
    g.marks.insert(mine, super::kin::MarkEntry { mark: super::kin::Mark::Dig, by: 0, retry: u64::MAX });
    run(&mut g, 2.5);
    assert!(!g.marks.contains_key(&(x, y)) && !g.own_plan((x, y)), "a stray one stayed");
    assert!(g.marks.contains_key(&mine), "the player's own was taken away");
    let mut seen = 0;
    while g.day < 4 {
        run(&mut g, 5.0);
        for p in &g.ext.mind.plans {
            seen += 1;
            assert!((p.0 - hx).abs() <= 172 && (p.1 - hy).abs() < 90, "{p:?} is far from {:?}", (hx, hy));
        }
    }
    assert!(seen > 0, "they planned nothing at all");
}
