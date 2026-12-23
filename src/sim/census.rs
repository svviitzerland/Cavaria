//! A census of how the Kin spend their days, for tuning. Run by hand:
//! `SEEDS=1,2,3,4 DAYS=12 cargo test --release census -- --ignored --nocapture`
use super::balance::village;
use super::body::DT;
use super::db::item_def;
use super::game::{Cmd, DAY_SECS, Game, MarkKind};
use super::kin::{Role, Task};
use super::player::Input;
use std::collections::BTreeMap;

/// The land around a spot in letters, to see what the Kin have made of it. A backtick is open
/// ground they know they can walk.
pub fn map(g: &Game, cx: i32, cy: i32, rx: i32, ry: i32) -> String {
    use super::db::{tile, tile_def};
    let mut out = String::new();
    for y in cy - ry..=cy + ry {
        out.extend(format!("{y:4} ").chars());
        for x in cx - rx..=cx + rx {
            let t = g.world.get(x, y);
            let (l, lava) = g.world.liquid(x, y);
            let c = if g.kin.iter().any(|k| k.tile() == (x, y)) {
                'K'
            } else if let Some(m) = g.marks.get(&(x, y)) {
                if m.mark == super::kin::Mark::Dig { 'x' } else { '+' }
            } else {
                match t {
                    tile::AIR if l > 30 => {
                        if lava {
                            '!'
                        } else {
                            '~'
                        }
                    }
                    tile::AIR if g.ext.brain.reach.ready && g.ext.brain.reach.has((x, y)) => '`',
                    tile::AIR if g.world.wall(x, y) != 0 => ',',
                    tile::AIR => ' ',
                    tile::DIRT | tile::GRASS => ':',
                    tile::STONE => '#',
                    tile::CLAY => '%',
                    tile::PLANKS => '=',
                    tile::BRICK => 'H',
                    tile::DOOR | tile::DOOR_OPEN => 'D',
                    tile::BED => 'B',
                    tile::TORCH => 'i',
                    tile::TRUNK => 'T',
                    tile::LEAVES => '^',
                    tile::PLATFORM => '-',
                    tile::LADDER | tile::ROPE => 'L',
                    tile::WORKBENCH => 'W',
                    tile::FORGE => 'F',
                    tile::KITCHEN => 'C',
                    tile::STORECHEST | tile::BARREL => 'S',
                    tile::HEARTH | tile::CAMPFIRE => 'A',
                    tile::FARMSOIL => 'f',
                    _ if tile_def(t).ore => 'o',
                    _ if tile_def(t).solid => '@',
                    _ => '.',
                }
            };
            out.push(c);
        }
        out.push('\n');
    }
    out
}

/// Doing nothing useful: standing, strolling or chatting. A walk with a purpose (rounds, an
/// expedition, a hand to someone) is not idling, but every pause along it is. A breather after a
/// good stint counts as rest.
pub fn idle(k: &super::kin::Kin) -> bool {
    match k.task {
        Task::Idle => !k.gear.aid.light(),
        Task::Chat(_) => true,
        Task::Walk => k.gear.aid.none(),
        _ => false,
    }
}

/// What keeps someone who stands idle from the next thing: a scene they play in, a turn to think
/// that has to wait for a tick with room for it, a pause of their own, or the next time they look up.
fn held(g: &Game, k: &super::kin::Kin) -> &'static str {
    match k.task {
        Task::Idle if g.ext.life.stage.plays.iter().any(|p| p.cast.contains(&k.id)) => "scene",
        Task::Idle if g.ext.life.ask.as_ref().is_some_and(|a| a.by == k.id) => "asks",
        Task::Idle if k.gear.aid == super::brain::Aid::Defend => "door",
        Task::Idle if k.gear.due => "budget",
        Task::Idle if k.thought == "Timber!" => "timber",
        Task::Idle if k.wait > 0.0 && k.gear.stuck.starts_with("no ") => "found nothing",
        Task::Idle if k.wait > 0.0 && k.follow => "follows",
        Task::Idle if k.wait > 0.0 => "pause",
        Task::Idle => "blink",
        _ => "stroll or chat",
    }
}

/// What a waking moment went on.
fn bucket(g: &Game, k: &super::kin::Kin) -> &'static str {
    let there = k.arrived();
    match k.task {
        Task::Idle | Task::Walk if k.gear.aid == super::brain::Aid::Break => "breather",
        Task::Idle | Task::Walk if k.gear.aid == super::brain::Aid::Drill => "practice",
        Task::Idle if k.role == Role::Guard => "guard-stand",
        Task::Walk if k.role == Role::Guard && k.gear.aid == super::brain::Aid::None => "guard-walk",
        Task::Idle if g.on_trek(k.id) => "trek-wait",
        Task::Idle => "idle-stand",
        Task::Walk if k.gear.aid == super::brain::Aid::Patrol => "patrol",
        Task::Walk if k.gear.aid == super::brain::Aid::Trek => "trek-walk",
        Task::Walk if k.gear.aid == super::brain::Aid::Haul => "haul",
        Task::Walk if k.gear.aid == super::brain::Aid::Tend => "tend",
        Task::Walk if k.gear.aid == super::brain::Aid::None => "idle-stroll",
        Task::Walk => "aid-walk",
        Task::Chat(_) => "chat",
        Task::Rest if g.tide.is_some() || g.ext.raid.is_some() => "shelter",
        Task::Rest if g.time < g.night_start() - 0.06 => "rest-day",
        Task::Rest => "rest-night",
        Task::Eat | Task::Sleep => "needs",
        Task::Help(_) => "rescue",
        _ if there => "work-hands",
        _ => "work-walk",
    }
}

/// What somebody is on their way for.
fn errand(g: &Game, k: &super::kin::Kin) -> String {
    let duty = k.gear.duty.map_or("", |d| item_def(d).name.as_str());
    let mark = |p| {
        let site = g.ext.mind.site.as_ref().is_some_and(|s| s.covers(p));
        if site {
            "site"
        } else if g.ext.mind.plans.contains(&p) {
            "own plan"
        } else if g.marks.contains_key(&p) {
            "mark"
        } else {
            duty
        }
    };
    let made = |p| match g.marks.get(&p).map(|m| m.mark) {
        Some(super::kin::Mark::Build(it)) => item_def(it).name.as_str(),
        _ => "",
    };
    match k.task {
        Task::Dig(p) => format!("dig {}", mark(p)),
        Task::Chop(p) => format!("chop {}", mark(p)),
        Task::Build(p) if mark(p) == "site" => "build site".into(),
        Task::Build(p) => format!("build {}", made(p)),
        Task::Cook(j) => format!("make {}", item_def(super::db::db().recipes[j as usize].out).name),
        Task::Walk | Task::Idle => format!("walk {:?}", k.gear.aid),
        Task::Rest | Task::Sleep => {
            format!("rest by {}", if g.situation().evening || g.is_night() { "night" } else { "day" })
        }
        Task::Gather(_) => "gather".into(),
        Task::Fetch(_) => "fetch".into(),
        Task::Deposit => "deposit".into(),
        Task::Eat => "eat".into(),
        Task::Plant(_) => "plant".into(),
        Task::Chat(_) => "chat".into(),
        Task::Help(_) => "help".into(),
    }
}

/// The map around home, moved and sized by `MX`, `MY`, `MW` and `MH`.
fn window(g: &Game) -> String {
    let r = |k: &str, d: i32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    let (hx, hy) = g.world.hearth;
    map(g, hx + r("MX", 0), hy + r("MY", 8), r("MW", 70), r("MH", 22))
}

/// What is planned and what everyone is at, to see where a colony got stuck.
fn trace(g: &Game) {
    let m = &g.ext.mind;
    let b = &g.ext.brain;
    println!(
        "  day {} {:.2}: site {:?} ({} left), hunt {}, mine {:?}, {} plans, {} marks, homes {}, beds {}, trek {:?}",
        g.day,
        g.time,
        m.site.as_ref().map(|s| (s.kind, s.at, s.day)),
        b.site_left,
        b.hunt.is_some(),
        m.mine.map(|m| (m.at, m.len)),
        m.plans.len(),
        g.marks.len(),
        g.homes(),
        g.beds(),
        m.trek.as_ref().map(|t| (t.stage, t.goal))
    );
    println!(
        "     trees {}, grass {}, ore {}, faces {}, dark {}, reach {} tiles",
        b.trees.len(),
        b.grass.len(),
        b.ore.len(),
        b.faces.len(),
        b.dark.len(),
        b.reach.len()
    );
    if b.reach.ready && b.reach.len() < 1500 && std::env::var_os("MAP").is_some() {
        println!("{}", window(g));
    }
    for k in &g.kin {
        println!("     {} {:?}: {} [{}] \"{}\"", k.name, k.tile(), g.doing(k).0, k.gear.stuck, k.thought);
    }
}

#[test]
#[ignore = "a manual tool for tuning"]
fn census() {
    let var = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let seeds: Vec<u64> = var("SEEDS", "1,2,3,4").split(',').filter_map(|s| s.parse().ok()).collect();
    let days: i32 = var("DAYS", "12").parse().unwrap_or(12);
    let mut total = 0.0;
    for &seed in &seeds {
        let mut g = village(seed);
        let (hx, hy) = g.world.hearth;
        let mut by: BTreeMap<&'static str, f64> = BTreeMap::new();
        let mut idle_by_hour = [0.0f64; 10];
        let mut why: BTreeMap<String, u32> = BTreeMap::new();
        let mut last: BTreeMap<u32, &'static str> = BTreeMap::new();
        let mut holds: BTreeMap<(&'static str, &'static str), u32> = BTreeMap::new();
        let (mut awake, mut old_idle) = (0.0f64, 0.0f64);
        // Every walk: the share of the day, how many there were and how long they were.
        let mut walks: BTreeMap<String, (f64, u32, usize)> = BTreeMap::new();
        let mut going: BTreeMap<u32, (Task, Option<super::path::P>)> = BTreeMap::new();
        let roles = |g: &Game| g.kin.iter().filter(|k| k.role == Role::Guard).count();
        let g0 = roles(&g);
        for d in 0..days {
            g.command(Cmd::Mark(MarkKind::Dig, (hx + 18, hy + 1 + d * 2), (hx + 20, hy + 3 + d * 2)));
            for _ in 0..(DAY_SECS / DT) as usize {
                g.step(&Input::default());
                g.fx.clear();
                if g.tick.is_multiple_of(9000) && std::env::var_os("TRACE").is_some() {
                    trace(&g);
                }
                for k in g.kin.iter().filter(|k| !k.asleep && k.downed <= 0.0) {
                    awake += 1.0;
                    if k.arrived() {
                        going.remove(&k.id);
                    } else {
                        let e = walks.entry(errand(&g, k)).or_insert((0.0, 0, 0));
                        e.0 += 1.0;
                        let now = (k.task, k.route.last().copied());
                        if going.insert(k.id, now) != Some(now) {
                            e.1 += 1;
                            e.2 += k.route.len() - k.step;
                        }
                    }
                    let b = bucket(&g, k);
                    *by.entry(b).or_insert(0.0) += 1.0;
                    if idle(k) {
                        let after = last.get(&k.id).copied().unwrap_or("");
                        *holds.entry((held(&g, k), after)).or_insert(0) += 1;
                        old_idle += 1.0;
                        idle_by_hour[((g.time * 10.0) as usize).min(9)] += 1.0;
                        if b.starts_with("idle") {
                            *why.entry(format!("{} | {}", k.gear.stuck, k.thought)).or_insert(0) += 1;
                        }
                    } else {
                        last.insert(k.id, b);
                    }
                }
            }
        }
        if std::env::var_os("MAP").is_some() {
            println!("{}", window(&g));
            for r in &g.ext.rooms.list {
                println!("   {:?} {:?}..{:?} stars {}", r.kind, r.min, r.max, r.stars);
            }
        }
        let died: Vec<String> = g
            .chronicle
            .iter()
            .filter(|c| c.1.contains(" died."))
            .map(|c| format!("d{} {}", c.0, c.1))
            .collect();
        let mut v: Vec<_> = by.into_iter().collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        let split: Vec<String> = v.iter().map(|(k, n)| format!("{k} {:.1}", n / awake * 100.0)).collect();
        total += old_idle / awake;
        println!("seed {seed}: idle {:.1}%  | {}", old_idle / awake * 100.0, split.join(", "));
        let mut w: Vec<_> = walks.into_iter().collect();
        w.sort_by(|a, b| b.1.0.total_cmp(&a.1.0));
        let per = f64::from(days) * g.kin.len() as f64;
        let w = w.iter().take(22).map(|(k, v)| {
            let (n, long) = (f64::from(v.1) / per, v.2 as f64 / f64::from(v.1));
            format!("{k} {:.1}% ({n:.1} a day, {long:.0} tiles)", v.0 / awake * 100.0)
        });
        println!("   ways: {}", w.collect::<Vec<_>>().join(", "));
        let mut h: Vec<_> = holds.into_iter().collect();
        h.sort_by_key(|x| std::cmp::Reverse(x.1));
        let h = h
            .iter()
            .take(12)
            .map(|(k, n)| format!("{} after {} {:.1}", k.0, k.1, f64::from(*n) / awake * 100.0));
        println!("   idle for: {}", h.collect::<Vec<_>>().join(", "));
        let hours: Vec<String> = idle_by_hour.iter().map(|h| format!("{:.1}", h / awake * 100.0)).collect();
        println!("   idle by tenth of day: {}", hours.join(" "));
        println!(
            "   kin {} (guards {g0}->{}), died {} {died:?}; renown {} ({} pts), rooms {}, homes {}, beds {}, felled {}, food {:.1}, tier {}, explored {}, max depth {}, built {}, mines {}, treks {}, far {}",
            g.kin.len(),
            roles(&g),
            died.len(),
            g.ext.renown.level,
            g.ext.renown.points,
            g.ext.rooms.list.len(),
            g.homes(),
            g.beds(),
            g.ext.felled,
            g.food_days(),
            g.best_tier,
            g.world.places.iter().filter(|p| p.found).count(),
            g.stats.max_depth,
            g.ext.mind.built,
            g.ext.mind.mines,
            g.ext.mind.treks,
            g.ext.mind.far
        );
        for c in
            g.chronicle.iter().filter(|c| std::env::var_os("TELL").is_some() || c.1.contains(" came home."))
        {
            println!("   d{} {}", c.0, c.1);
        }
        let mut st: Vec<(String, u32)> =
            g.stores.iter().map(|(i, n)| (item_def(i).label.clone(), n)).collect();
        st.sort();
        println!("   stores {}", st.iter().map(|(a, b)| format!("{a} {b}")).collect::<Vec<_>>().join(", "));
        let mut w: Vec<_> = why.into_iter().collect();
        w.sort_by_key(|x| std::cmp::Reverse(x.1));
        for (t, n) in w.into_iter().take(8) {
            println!("     {:.1}%  {t}", f64::from(n) / awake * 100.0);
        }
    }
    println!("mean idle {:.1}%", total / seeds.len() as f64 * 100.0);
}

/// Writes a save made by this build after three days, for the test that old saves play on.
#[test]
#[ignore = "makes a fixture"]
fn make_save() {
    let mut g = village(7);
    let (hx, hy) = g.world.hearth;
    g.command(Cmd::Mark(MarkKind::Dig, (hx + 18, hy + 1), (hx + 20, hy + 5)));
    for _ in 0..(DAY_SECS * 3.0 / DT) as usize {
        g.step(&Input::default());
        g.fx.clear();
    }
    let b = super::save::encode(&g);
    println!("{} bytes, day {}, {} Kin", b.len(), g.day, g.kin.len());
    std::fs::write(std::env::var("OUT").expect("OUT"), b).expect("written");
}

/// Why no ground was good enough to build on, over a few seeds.
#[test]
#[ignore = "a manual tool for tuning"]
fn sites() {
    for seed in 1..=8 {
        let mut g = village(seed);
        g.reach_now();
        let (n, best) = g.survey_sites();
        println!("seed {seed} climate {}: {n:?} best {best:?}", g.world.climate);
    }
}
