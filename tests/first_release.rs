//! Worlds saved by v0.1.0 open, keep their land, play on, and go on below their old bottom.
use cavaria::sim::db::{item, tile};
use cavaria::sim::game::{Cmd, DAY_SECS, Game};
use cavaria::sim::player::Input;
use cavaria::sim::save;
use cavaria::sim::season::Season;
use cavaria::sim::siege::KEYS;
use cavaria::sim::world::{H, PlaceKind, R};

struct Notes {
    day: u32,
    kin: usize,
    opened: String,
    layers: Vec<String>,
    regions: Vec<(i32, String)>,
}
fn notes(text: &str) -> Notes {
    let mut n = Notes { day: 0, kin: 0, opened: String::new(), layers: vec![], regions: vec![] };
    for line in text.lines() {
        let (k, v) = line.split_once(' ').expect("a key and a value");
        match k {
            "day" => n.day = v.parse().expect("a number"),
            "kin" => n.kin = v.parse().expect("a number"),
            "opened" => n.opened = v.into(),
            "layer" => n.layers.push(v.into()),
            "region" => {
                let f: Vec<&str> = v.split(' ').collect();
                n.regions.push((f[0].parse().expect("a number"), f[1].into()));
            }
            _ => {}
        }
    }
    n
}
fn hash(g: &Game, r: i32) -> String {
    let w = &g.world;
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for y in 0..H {
        for x in r * R..r * R + R {
            for b in [w.get(x, y), w.wall(x, y), w.liquid(x, y).0] {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    format!("{h:016x}")
}
fn open(name: &str) -> (Game, Notes) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/");
    let bytes = std::fs::read(format!("{dir}{name}.cav")).expect("the save");
    let n = notes(&std::fs::read_to_string(format!("{dir}{name}.txt")).expect("its notes"));
    let g = save::decode(&bytes).expect("v0.1.0 worlds open");
    assert_eq!(g.day, n.day);
    assert_eq!(g.kin.len(), n.kin);
    assert_eq!(format!("{:?}", g.opened), n.opened);
    let layers: Vec<String> =
        g.world.layers.iter().map(|l| format!("{:?} {} {}", l.biome, l.top, l.bottom)).collect();
    assert_eq!(layers, n.layers, "the layers keep their thickness");
    assert!(!g.ended, "no world is over");
    (g, n)
}
fn play(g: &mut Game, secs: f32) {
    for _ in 0..(secs * 60.0) as u32 {
        g.player.hp = g.player.hp.max(80.0);
        g.step(&Input::default());
        g.fx.clear();
    }
}
/// The land is as it was, two days pass, and what is saved now opens again.
fn lives_on(g: &mut Game, n: &Notes) {
    let mut far = save::decode(&save::encode(g)).expect("round trip");
    for (r, h) in &n.regions {
        far.world.ensure((*r, 0));
        assert_eq!(hash(&far, *r), *h, "region {r}");
    }
    let day = g.day;
    play(g, DAY_SECS * 2.0);
    assert_eq!(g.day, day + 2);
    assert!(!g.kin.is_empty());
    let mut again = save::decode(&save::encode(g)).expect("saved in the new way");
    // Land nobody went to is still what v0.1.0 left.
    for (r, h) in n.regions.iter().filter(|r| r.0 >= 5) {
        again.world.ensure((*r, 0));
        assert_eq!(hash(&again, *r), *h, "region {r}");
    }
}
/// Digs straight down through where the last seal was, out of the old world.
fn goes_below(g: &mut Game) {
    assert_eq!(g.world.below(), H);
    let last = g.world.places.iter().find(|p| p.kind == PlaceKind::LastSeal).expect("a shrine");
    let (x, y) = (last.x + 9, last.y);
    g.command(Cmd::Travel(x, y));
    g.player.bag.add(item::PICK_HEART, 1);
    g.player.sel =
        g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == item::PICK_HEART)).expect("it");
    let at_seal = (x - 40..x + 40).filter(|x| g.world.get(*x, H - 2) == tile::STILLSTONE).count();
    assert_eq!(at_seal, 0, "the last seal is gone");
    for _ in 0..60 * 90 {
        let aim = g.player.body.pos + glam::vec2(0.0, 0.6);
        g.player.hp = 100.0;
        g.step(&Input { main: true, aim, ..Default::default() });
        g.fx.clear();
        if g.player.body.pos.y > H as f32 + 30.0 {
            break;
        }
    }
    let (px, py) = g.player.body.tile();
    assert!(py > H + 25, "stuck at {py}");
    assert_eq!(g.world.level(py), 1, "the first stratum of the Below");
    assert!((-20..20).any(|d| g.world.solid(px + d, py + 20)), "there is ground");
    assert!(g.stats.max_depth > (H - 60) * 3 / 2);
}

#[test]
fn the_year_begins_in_spring_when_an_old_world_is_opened() {
    for name in ["v0.1.0-two-seals", "v0.1.0-ended"] {
        let (mut g, n) = open(name);
        assert_eq!((g.ext.year.start, g.world.now.title().as_str()), (Some(n.day as i32), "Early spring"));
        // Its land stays as it is: no lakes come up where there were none.
        assert!(g.world.waters_near(-3000, 3000).is_empty());
        // Four days on it is still the same year, and a save in between does not begin it again.
        g.day += 4;
        let mut g = save::decode(&save::encode(&g)).expect("round trip");
        assert_eq!((g.ext.year.start, g.world.now.season), (Some(n.day as i32), Season::Spring));
        assert_eq!(g.world.now.day, 5);
        // Midwinter in it, and what lies about then is saved like anything else.
        g.set_date(20.5);
        play(&mut g, 20.0);
        let g = save::decode(&save::encode(&g)).expect("round trip");
        assert_eq!((g.world.now.season, g.world.now.day), (Season::Winter, 3));
        assert!(!g.kin.is_empty());
    }
}

#[test]
fn a_world_with_two_seals_broken_goes_on() {
    let (mut g, n) = open("v0.1.0-two-seals");
    lives_on(&mut g, &n);
    for k in 2..5 {
        g.stores.add(KEYS[k], 1);
        let seal = |p: &&cavaria::sim::world::Place| {
            matches!(p.kind, PlaceKind::Seal | PlaceKind::LastSeal) && g.world.layer_index(p.y) == k
        };
        let (x, y) = g.world.places.iter().find(seal).map(|p| (p.x, p.y)).expect("a shrine");
        g.command(Cmd::Travel(x + 2, y));
        g.command(Cmd::Unseal);
        assert!(g.siege.is_some());
        for _ in 0..60 * 400 {
            if g.is_open(k) {
                break;
            }
            g.mobs.iter_mut().for_each(|m| m.hp = 0.0);
            g.player.hp = 100.0;
            g.step(&Input::default());
            g.fx.clear();
        }
        assert!(g.is_open(k));
        play(&mut g, 25.0);
    }
    assert!(!g.ended && g.siege.is_none());
    goes_below(&mut g);
}
#[test]
fn a_world_closed_by_the_last_seal_opens_again() {
    let (mut g, n) = open("v0.1.0-ended");
    lives_on(&mut g, &n);
    goes_below(&mut g);
}
