//! Worlds saved at any moment and in the middle of things, opened again and played on, and the
//! extras of a save as text: what happens when a field is not there, or is one nobody knows.
use super::aims::Aim;
use super::asks::Want;
use super::body::DT;
use super::colony::Ext;
use super::db::{ItemId, item, tile, tile_def};
use super::fishing::{Fight, Record, data};
use super::game::{Cmd, DAY_SECS, Fx, Game};
use super::ice::Hole;
use super::inv::Stack;
use super::life::Grief;
use super::nature::Line;
use super::player::Input;
use super::save;
use super::social::Grudge;
use super::trek::Trek;
use super::world::{Far, Parts, PlaceKind};
use glam::vec2;
use std::collections::BTreeMap;

struct Dice(u64);
impl Dice {
    fn u(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 16) as u32
    }
    fn below(&mut self, n: u32) -> u32 {
        self.u() % n.max(1)
    }
}

/// Somebody who runs about, digs, chops and hits whatever comes near.
struct Bot {
    dice: Dice,
    way: f32,
    until: u64,
    aim: (f32, f32),
}
impl Bot {
    fn new(seed: u64) -> Bot {
        Bot { dice: Dice(seed), way: 1.0, until: 0, aim: (1.0, 0.0) }
    }
    fn input(&mut self, g: &Game) -> Input {
        if g.tick >= self.until {
            self.way = [-1.0, 1.0, 0.0][self.dice.below(3) as usize];
            self.until = g.tick + 60 + u64::from(self.dice.below(240));
            self.aim =
                [(1.0, 0.0), (1.5, 1.0), (0.0, 1.5), (-1.0, 0.0), (1.2, -1.0)][self.dice.below(5) as usize];
        }
        let c = g.player.body.center();
        let foe = g.mobs.iter().find(|m| m.body.center().distance(c) < 3.0).map(|m| m.body.center());
        Input {
            x: self.way,
            jump: (g.tick / 20).is_multiple_of(3),
            jump_hit: g.tick.is_multiple_of(60),
            main: true,
            main_hit: g.tick.is_multiple_of(30),
            aim: foe.unwrap_or(c + vec2(self.aim.0 * if self.way < 0.0 { -1.0 } else { 1.0 }, self.aim.1)),
            ..Input::default()
        }
    }
}
fn go(g: &mut Game, secs: f32, mut f: impl FnMut(&mut Game) -> Input) {
    for _ in 0..(secs / DT) as u32 {
        let i = f(g);
        g.step(&i);
        g.fx.clear();
    }
}
fn give(g: &mut Game, slot: usize, id: ItemId, n: u32) {
    g.player.bag.0[slot] = Some(Stack { id, n });
}
fn colony(seed: u64, n: usize) -> Game {
    let mut g = Game::new(seed);
    let (hx, hy) = g.world.hearth;
    while g.kin.len() < n {
        let i = g.kin.len() as f32;
        g.spawn_kin(vec2(hx as f32 - 6.0 + i * 0.5, hy as f32 + 1.0));
    }
    for (id, k) in [
        (item::BREAD, 400),
        (item::STEW, 200),
        (item::BERRY, 200),
        (item::WOOD, 300),
        (item::PLANKS, 400),
        (item::STONE, 400),
        (item::COAL, 80),
        (item::COPPER_BAR, 60),
        (item::TORCH, 60),
        (item::ROPE, 40),
        (item::PICK_COPPER, 8),
        (item::AXE_COPPER, 6),
        (item::BLADE_COPPER, 8),
        (item::GARB_HIDE, 10),
        (item::BARLEY, 60),
        (item::LADDER, 60),
    ] {
        g.stores.add(id, k);
    }
    let mut left = n;
    for d in 6..90 {
        for x in [hx + d, hx - d] {
            let y = g.world.surface_at(x) - 1;
            if left > 0 && d % 3 == 0 && g.world.get(x, y) == tile::AIR && g.world.solid(x, y + 1) {
                g.world.set(x, y, tile::BED);
                left -= 1;
            }
        }
    }
    g
}

/// Something in every corner of the extras, on top of whatever `g` has.
fn busy(g: &mut Game) {
    if g.kin.len() < 9 {
        let n = g.kin.len();
        let (hx, hy) = g.world.hearth;
        for i in n..9 {
            g.spawn_kin(vec2(hx as f32 + i as f32 * 0.5, hy as f32 + 1.0));
        }
    }
    g.day = g.day.max(4);
    let at = g.player.body.pos;
    go(g, 30.0, |_| Input::default());
    let ids: Vec<u32> = g.kin.iter().map(|k| k.id).collect();
    give(g, 5, item::PICK_COPPER, 1);
    g.command(Cmd::Take(ids[1]));
    g.add_guest(3);
    let n = g.kin.len();
    g.sicken(n - 1, 0);
    g.sicken(n - 2, 1);
    for id in &ids {
        let o = g.ext.life.own_mut(*id);
        o.grief.push(Grief { name: "Ansa \"the, (loud)\"".into(), day: 2, close: true });
        o.habit = "flex".into();
        o.had.push((1, 2));
        o.bed = Some((-4, 7));
    }
    g.ext.life.grudges.push(Grudge {
        a: ids[2],
        b: ids[3],
        why: 1,
        it: item::BREAD,
        day: 3,
        heat: 40,
        sulk: true,
    });
    g.ext.life.records.push(Record { it: data().fish[0].id, kg: 3.25, who: "Oda".into(), day: 3, n: 4 });
    g.lay_to_rest(n - 3);
    g.ask_now(0, Want::Food);
    g.ext.year.holes.push(Hole { x: 12, y: 90, since: 1.5 });
    g.ext.temper.insert("pick_copper".into(), 2);
    g.ext.waystones.insert((3, 4));
    g.ext.giants_down.insert((5, 6));
    g.ext.dens.insert(77, (5, 6));
    g.ext.repairs.push((1, 2, tile::PLANKS));
    g.ext.work.push((3, 4));
    g.ext.placed.insert((9, 9));
    g.ext.planted.insert((9, 8));
    g.ext.loot.push((4, item::BREAD, 2));
    let w = g.kin[0].clone();
    g.ext.wanderers.push(w);
    g.ext.hints.push("dig".into());
    g.ext.mind.trek.get_or_insert(Trek {
        who: vec![ids[4]],
        goal: (300, 90),
        aim: Aim::Place("The Old, (Quiet) \"Hut\"".into()),
        why: "a \\ and a \n in it".into(),
        saw: Some((item::SILVER_ORE, (4, 5))),
        got: vec![(item::BREAD, 1)],
        places: vec!["Here".into()],
        ..Trek::default()
    });
    let hook = at + vec2(4.0, 1.0);
    let fight = Some(Fight::new(0, 4.0, 6.0, hook, 77));
    g.ext.nature.line = Some(Line { bobber: hook, fight, ..Line::default() });
    g.ext.nature.floating = true;
    g.ext.nature.map = Some((4, 2.5));
    g.begin_raid();
}

/// What differs between two saves, by part and field.
fn differs(a: &[u8], b: &[u8]) -> Vec<String> {
    let (x, y) = (open(a), open(b));
    let mut out = vec![];
    if x.game != y.game {
        let (g, h): (Game, Game) =
            (postcard::from_bytes(&x.game).unwrap(), postcard::from_bytes(&y.game).unwrap());
        out.extend(game_fields(&g, &h));
    }
    if postcard::to_stdvec(&x.parts).unwrap() != postcard::to_stdvec(&y.parts).unwrap() {
        out.push(format!("regions of band 0: {} and {}", x.parts.regions.len(), y.parts.regions.len()));
    }
    if x.named != y.named {
        let f = |s: &str| {
            fields(s).into_iter().map(|f| (f.path, s[f.value..f.end].to_string())).collect::<Vec<_>>()
        };
        let (p, q) = (f(&x.named), f(&y.named));
        let mut seen = BTreeMap::new();
        for ((n, v), (m, w)) in p.iter().zip(&q) {
            if (n, v) != (m, w) && !v.contains(':') {
                seen.entry(n.clone()).or_insert((v.clone(), format!("{m}={w}")));
            }
        }
        out.extend(seen.into_iter().map(|(n, (v, w))| format!("extras {n}: {} -> {}", cut(&v), cut(&w))));
        if out.is_empty() {
            out.push("extras differ somewhere".into());
        }
    }
    let (f, h) = (x.far.unwrap_or_default(), y.far.unwrap_or_default());
    if f.regions != h.regions || f.changes != h.changes {
        out.push(format!(
            "far ground: {}+{} and {}+{}",
            f.regions.len(),
            f.changes.len(),
            h.regions.len(),
            h.changes.len()
        ));
    }
    if x.generator != y.generator {
        out.push("generator".into());
    }
    out
}
fn cut(s: &str) -> String {
    s.chars().take(90).collect()
}
fn game_fields(g: &Game, h: &Game) -> Vec<String> {
    let mut out = vec![];
    macro_rules! f {
        ($($n:ident),*) => {$(
            if postcard::to_stdvec(&g.$n).unwrap() != postcard::to_stdvec(&h.$n).unwrap() {
                out.push(format!("game {}", stringify!($n)));
            }
        )*};
    }
    f!(
        world, rng, tick, time, day, player, kin, mobs, drops, shots, stores, marks, stir, quiet_t, opened,
        siege, shatter, tide, next_tide, director, stats, chronicle, best_tier, next_id, ended
    );
    out
}

fn moment(what: &str) -> (Game, Input) {
    let mut g = colony(7, 9);
    g.day = 5;
    g.next_tide = 99;
    go(&mut g, 20.0, |_| Input::default());
    let mut input = Input::default();
    let at = g.player.body.pos;
    match what {
        "scene" => {
            assert!(g.stage_now("high_five_miss", at, 1, 0));
            go(&mut g, 1.0, |_| Input::default());
        }
        "illness" => {
            for a in 0..5 {
                g.sicken(a, a);
            }
            go(&mut g, 60.0, |_| Input::default());
        }
        "ask" => {
            g.kin[3].body.pos = at + vec2(1.0, 0.0);
            g.ask_now(3, Want::Food);
            go(&mut g, 4.0, |_| Input::default());
        }
        "farewell" => {
            g.kin[4].body.pos = at;
            g.lay_to_rest(4);
            go(&mut g, 2.5, |_| Input::default());
        }
        "raid" => {
            g.time = 0.8;
            g.begin_raid();
            go(&mut g, 12.0, |_| Input::default());
        }
        "tide" => {
            g.next_tide = 1;
            let mut n = 0;
            while g.tide.is_none() && n < 40_000 {
                go(&mut g, DT * 1.5, |_| Input::default());
                n += 1;
            }
            go(&mut g, 10.0, |_| Input::default());
        }
        "siege" => {
            let s = g.world.places.iter().find(|p| p.kind == PlaceKind::Seal).map(|p| (p.x, p.y)).unwrap();
            g.world.ensure((s.0.div_euclid(200), 0));
            g.player.teleport(vec2(s.0 as f32 + 2.5, s.1 as f32));
            g.stores.add(item::KEY_ROOT, 1);
            g.player.bag.add(item::KEY_ROOT, 1);
            go(&mut g, 1.0, |_| Input::default());
            g.command(Cmd::Unseal);
            go(&mut g, 12.0, |_| Input::default());
        }
        "winter" | "thaw" => {
            g.set_date(if what == "winter" { 20.7 } else { 23.8 });
            g.ext.nature.weather.rain = 1.0;
            go(&mut g, 30.0, |_| Input::default());
        }
        "ice" | "fish" => {
            g.set_date(if what == "ice" { 20.5 } else { 8.3 });
            let h = g.world.hearth.0;
            let k = g.world.waters_near(h - 400, h + 400).into_iter().next().expect("some water");
            g.player.teleport(vec2(k.x as f32 + 0.5, k.level as f32 - 0.5));
            g.keep_world();
            go(&mut g, 1.0, |_| Input::default());
            if what == "fish" {
                let bank = vec2((k.x - k.half - 2) as f32 + 0.5, (k.level - 1) as f32);
                g.player.teleport(bank);
                give(&mut g, 0, item::ROD_SILVER, 1);
                g.player.sel = 0;
                go(&mut g, 1.0, |_| Input::default());
                let hook = vec2(k.x as f32 + 0.5, k.level as f32 + 0.4);
                let fight = Some(Fight::new(0, data().fish[0].big * 1.4, 6.0, hook, 77));
                g.ext.nature.line = Some(Line { bobber: hook, fight, ..Line::default() });
                g.ext.nature.floating = true;
                input = Input { aim: hook, ..Input::default() };
                go(&mut g, 2.0, |_| input.clone());
            }
        }
        "dead" => {
            g.player.invuln = 0.0;
            g.hurt_player(9999.0, at, "The test.");
            go(&mut g, 1.0, |_| Input::default());
        }
        "falling" => {
            g.player.teleport(at - vec2(0.0, 30.0));
            go(&mut g, 0.6, |_| Input::default());
        }
        "tree" => {
            let t = g
                .world
                .find_all(tile::TRUNK)
                .into_iter()
                .min_by_key(|t| (t.0 - at.x as i32).abs())
                .expect("a tree");
            let mut y = t.1;
            while g.world.get(t.0, y + 1) == tile::TRUNK {
                y += 1;
            }
            g.break_tile(t.0, y, 0, true);
            go(&mut g, 0.4, |_| Input::default());
        }
        _ => {}
    }
    (g, input)
}
const MOMENTS: [&str; 15] = [
    "quiet", "scene", "illness", "ask", "farewell", "raid", "tide", "siege", "winter", "thaw", "ice", "fish",
    "dead", "falling", "tree",
];
fn state(g: &Game) -> String {
    let l = &g.ext.life;
    format!(
        "kin {} (down {}, ill {}), hp {:.0} dead {:.1}, mobs {}, raid {} siege {} tide {}, ask {}, farewells {}, stones {}, line {} fight {}, holes {}, trees {}, at {:?}",
        g.kin.len(),
        g.kin.iter().filter(|k| k.downed > 0.0).count(),
        l.own.iter().filter(|o| o.ill.is_some()).count(),
        g.player.hp,
        g.player.dead,
        g.mobs.len(),
        g.ext.raid.is_some(),
        g.siege.is_some(),
        g.tide.is_some(),
        l.ask.is_some(),
        l.passing.len(),
        l.stones.len(),
        g.ext.nature.line.is_some(),
        g.ext.nature.line.is_some_and(|l| l.fight.is_some()),
        g.ext.year.holes.len(),
        g.ext.trees.len(),
        g.player.body.tile()
    )
}

struct Raw {
    game: Vec<u8>,
    parts: Parts,
    named: String,
    far: Option<Far>,
    generator: Option<u16>,
}
fn open(b: &[u8]) -> Raw {
    let version = u16::from_le_bytes([b[4], b[5]]);
    let raw = lz4_flex::decompress_size_prepended(&b[6..]).unwrap();
    let (_g, rest): (Game, _) = postcard::take_from_bytes(&raw).unwrap();
    let game = raw[..raw.len() - rest.len()].to_vec();
    let (parts, rest): (Parts, _) = postcard::take_from_bytes(rest).unwrap();
    let (named, rest): (String, _) = postcard::take_from_bytes(rest).unwrap();
    if version < 2 {
        return Raw { game, parts, named, far: None, generator: None };
    }
    let (far, rest): (Far, _) = postcard::take_from_bytes(rest).unwrap();
    let generator = if rest.is_empty() { None } else { Some(postcard::from_bytes(rest).unwrap()) };
    Raw { game, parts, named, far: Some(far), generator }
}
fn pack(r: &Raw) -> Vec<u8> {
    let mut raw = r.game.clone();
    raw.extend(postcard::to_stdvec(&r.parts).unwrap());
    raw.extend(postcard::to_stdvec(&r.named).unwrap());
    if let Some(f) = &r.far {
        raw.extend(postcard::to_stdvec(f).unwrap());
    }
    if let Some(n) = &r.generator {
        raw.extend(postcard::to_stdvec(n).unwrap());
    }
    let mut out = b"CAVR".to_vec();
    out.extend(if r.far.is_some() { 2u16 } else { 1 }.to_le_bytes());
    out.extend(lz4_flex::compress_prepend_size(&raw));
    out
}

/// One field of one struct in the text: its path without list places, and where it stands.
#[derive(Clone, Debug)]
struct Field {
    path: String,
    start: usize,
    value: usize,
    end: usize,
}
/// Every field of every struct, by walking the text once.
fn fields(s: &str) -> Vec<Field> {
    let mut out = vec![];
    value(s.as_bytes(), 0, "", &mut out);
    out
}
fn string(b: &[u8], mut i: usize) -> usize {
    i += 1;
    while b[i] != b'"' {
        i += if b[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}
/// Walks one value from `i`; gives the place after it.
fn value(b: &[u8], mut i: usize, path: &str, out: &mut Vec<Field>) -> usize {
    while i < b.len() {
        match b[i] {
            b'"' => i = string(b, i),
            b'\'' => i += if b[i + 1] == b'\\' { 4 } else { 3 },
            b'(' => i = list(b, i, b')', path, out),
            b'[' => i = list(b, i, b']', path, out),
            b'{' => i = list(b, i, b'}', path, out),
            b',' | b')' | b']' | b'}' | b':' => return i,
            _ => i += 1,
        }
    }
    i
}
fn list(b: &[u8], mut i: usize, close: u8, path: &str, out: &mut Vec<Field>) -> usize {
    let open = b[i];
    i += 1;
    loop {
        if b[i] == close {
            return i + 1;
        }
        // `name:` in round brackets is a field of a struct.
        let mut j = i;
        while b[j].is_ascii_alphanumeric() || b[j] == b'_' {
            j += 1;
        }
        if open == b'(' && j > i && b[j] == b':' && !b[i].is_ascii_digit() {
            let name = std::str::from_utf8(&b[i..j]).unwrap();
            let p = if path.is_empty() { name.to_string() } else { format!("{path}.{name}") };
            let k = out.len();
            out.push(Field { path: p.clone(), start: i, value: j + 1, end: 0 });
            i = value(b, j + 1, &p, out);
            out[k].end = i;
        } else {
            i = value(b, i, path, out);
            if b[i] == b':' {
                // The key of a map; its value follows.
                i = value(b, i + 1, path, out);
            }
        }
        if b[i] == b',' {
            i += 1;
        }
    }
}

/// Every moment, saved and opened: what is not the same, and how both go on for a minute.
#[test]
#[ignore = "prints what differs, for a person to read"]
fn saved_in_the_middle_of_anything() {
    for m in MOMENTS {
        let (mut g, input) = moment(m);
        let a = save::encode(&g);
        let mut h = save::decode(&a).expect("it opens");
        let b = save::encode(&h);
        println!("== {m}: {} KB. Not the same after opening: {:?}", a.len() / 1000, differs(&a, &b));
        println!("   before {}", state(&g));
        println!("   opened {}", state(&h));
        let mut told = [vec![], vec![]];
        for (g, told) in [&mut g, &mut h].into_iter().zip(&mut told) {
            for _ in 0..60 * 60 {
                g.step(&input);
                told.extend(g.fx.drain(..).filter_map(|f| match f {
                    Fx::Toast { title, .. } => Some(title),
                    Fx::Passing { .. } => Some("[farewell]".into()),
                    Fx::Caught { .. } => Some("[caught]".into()),
                    _ => None,
                }));
            }
        }
        println!("   a minute on, never closed {} {:?}", state(&g), told[0]);
        println!("   a minute on, opened again {} {:?}", state(&h), told[1]);
    }
}

/// A colony for a year, saved and opened now and then. `SAVE_DAYS` ends it sooner, `SAVE_OUT` keeps its worlds.
#[test]
#[ignore = "a year of a colony takes minutes"]
fn a_year_with_the_world_opened_again_every_minute() {
    let days: u32 = std::env::var("SAVE_DAYS").ok().and_then(|d| d.parse().ok()).unwrap_or(27);
    let seeds = std::env::var("SAVE_SEEDS").unwrap_or("1,2,3".into());
    let out = std::env::var_os("SAVE_OUT").map(std::path::PathBuf::from);
    for seed in seeds.split(',').map(|s| s.parse::<u64>().expect("a number")) {
        let mut g = colony(seed, 6 + (seed % 3) as usize * 9);
        let mut b = Bot::new(seed);
        let (mut n, mut seen, mut last) = (0, BTreeMap::<String, u32>::new(), 0);
        let start = std::time::Instant::now();
        while g.day < days {
            let secs = 20.0 + b.dice.below(80) as f32;
            let wild = g.day.is_multiple_of(2);
            go(&mut g, secs, |g| if wild { b.input(g) } else { Input::default() });
            if g.stores.get(item::BREAD) < 100 {
                g.stores.add(item::BREAD, 200);
            }
            let a = save::encode(&g);
            let h =
                save::decode(&a).unwrap_or_else(|e| panic!("seed {seed}, day {} {:.2}: {e}", g.day, g.time));
            for x in differs(&a, &save::encode(&h)) {
                let e = seen.entry(x.split(':').next().unwrap_or("").to_string()).or_insert(0);
                *e += 1;
                if *e == 1 {
                    println!("seed {seed}: day {} {:.2}: after opening: {x}", g.day, g.time);
                }
            }
            n += 1;
            // Every other time the opened one goes on.
            if n % 2 == 0 {
                g = h;
            }
            if g.day != last && [3, 6, 12, 19, 21, 25].contains(&g.day) {
                last = g.day;
                if let Some(d) = &out {
                    std::fs::write(d.join(format!("year{seed}-day{}.cav", g.day)), &a)
                        .expect("a place to write");
                }
                let (kb, secs) = (a.len() / 1000, start.elapsed().as_secs());
                println!(
                    "seed {seed}: day {} {}: {kb} KB, {secs} s; {}",
                    g.day,
                    g.world.now.title(),
                    state(&g)
                );
            }
        }
        println!("seed {seed}: {n} saves, not the same: {seen:?}; {}", state(&g));
    }
}

/// Every field of the extras left out once, one nobody knows put in everywhere, and a choice from later.
#[test]
#[ignore = "prints what differs, for a person to read"]
fn extras_with_missing_and_unknown_names() {
    let mut g = Game::new(9);
    busy(&mut g);
    let raw = open(&save::encode(&g));
    assert_eq!(open(&pack(&raw)).named, raw.named);
    let read = |s: &str| ron::from_str::<Ext>(s);
    read(&raw.named).expect("it reads what it wrote");
    let all = fields(&raw.named);
    let mut paths: BTreeMap<&str, Vec<&Field>> = BTreeMap::new();
    for f in &all {
        paths.entry(&f.path).or_default().push(f);
    }
    println!(
        "extras: {} bytes of text, {} fields, {} different ones",
        raw.named.len(),
        all.len(),
        paths.len()
    );
    let mut fatal = vec![];
    for (p, l) in &paths {
        let f = l[0];
        let mut s = raw.named.clone();
        let end = if s.as_bytes()[f.end] == b',' { f.end + 1 } else { f.end };
        s.replace_range(f.start..end, "");
        if let Err(e) = read(&s) {
            fatal.push(format!("{p}: {}", e.code));
        }
    }
    println!("left out: {} of {} make ALL extras unreadable:", fatal.len(), paths.len());
    for f in &fatal {
        println!("    {f}");
    }
    let strange = "zz_new:(a:1,b:Some(\"x, (y) \\\" ]\"),c:[(1,2.5),(3,-4.0)],d:Foo(3.5),e:{1:\"a\",2:\"b\"},f:'c',g:-1,h:Unit,i:Bar(a:1,b:[]),j:(),k:true,l:inf,m:Some(Some(1))),";
    let mut bad = 0;
    for (p, l) in &paths {
        let mut s = raw.named.clone();
        s.insert_str(l[0].start, strange);
        let back = read(&s).map(|e| ron::to_string(&e).expect("it writes"));
        if back.as_ref().ok() != Some(&raw.named) {
            bad += 1;
            println!("    unknown name before {p}: {:?}", back.err().map(|e| e.to_string()));
        }
    }
    println!("unknown name: tried in {} places, {bad} go wrong", paths.len());
    let mut lost = vec![];
    for (p, l) in &paths {
        let f = l[0];
        let v = &raw.named[f.value..f.end];
        if v.starts_with(|c: char| c.is_ascii_uppercase()) && !v.starts_with("Some") && !v.starts_with("None")
        {
            let mut r = Raw { named: raw.named.clone(), ..open(&save::encode(&g)) };
            r.named.replace_range(f.value..f.end, "SomethingLater");
            lost.push(format!("{p}: {:?}", save::decode(&pack(&r)).map(|h| h.ext.packs.len()).err()));
        }
    }
    println!("a choice from a later build, and what opening says: {lost:?}");
}

/// Worlds of v0.1.0 in a folder, `OLD_WORLDS`: is everything there, and do they live on? `OLD_DAYS` says how long.
#[test]
#[ignore = "needs worlds of v0.1.0"]
fn worlds_of_the_first_release_open_and_live_on() {
    let days: f32 = std::env::var("OLD_DAYS").ok().and_then(|d| d.parse().ok()).unwrap_or(1.0);
    let Some(d) = std::env::var_os("OLD_WORLDS") else { return };
    let mut files: Vec<_> = std::fs::read_dir(d).expect("the folder").flatten().map(|f| f.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "cav"));
    files.sort();
    for f in files {
        let name = f.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let b = std::fs::read(&f).expect("a file");
        let t = std::time::Instant::now();
        let mut g = save::decode(&b).unwrap_or_else(|e| panic!("{name}: {e}"));
        println!(
            "== {name}: {} KB, opened in {} ms, day {} at {:.2}",
            b.len() / 1000,
            t.elapsed().as_millis(),
            g.day,
            g.time
        );
        compare(&b, &mut g);
        let start = state(&g);
        let ticks = (days * DAY_SECS / DT) as u32;
        let mut told: BTreeMap<String, u32> = BTreeMap::new();
        let t = std::time::Instant::now();
        for i in 1..=ticks {
            g.step(&Input::default());
            for f in g.fx.drain(..) {
                if let Fx::Toast { title, .. } = f {
                    *told.entry(title).or_default() += 1;
                }
            }
            if i % (ticks / 6).max(1) == 0 {
                g = save::decode(&save::encode(&g)).expect("it opens again");
                if g.stores.get(item::BREAD) + g.stores.get(item::STEW) > 0 {
                    g.stores.add(item::BREAD, 50);
                }
            }
        }
        let n = g.kin.len().max(1) as f32;
        let mean = |f: fn(&super::kin::Kin) -> f32| g.kin.iter().map(f).sum::<f32>() / n;
        println!("   then {start}");
        println!("   {days} days on {}", state(&g));
        println!(
            "   mood {:.0}, food {:.0}, hp {:.0}, {:.2} ms a tick; told {told:?}",
            mean(|k| k.spirits),
            mean(|k| k.food),
            mean(|k| k.hp),
            t.elapsed().as_secs_f32() * 1000.0 / ticks as f32
        );
    }
}
/// An old save as it lies in the file, and what has become of it.
fn compare(b: &[u8], g: &mut Game) {
    let (x, y) = (open(b), open(&save::encode(g)));
    let read = |r: &Raw| postcard::from_bytes::<Game>(&r.game).expect("a game");
    let mut out = game_fields(&read(&x), &read(&y));
    let by_name = |s: &str| {
        let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for f in fields(s) {
            m.entry(f.path).or_default().push(s[f.value..f.end].to_string());
        }
        m
    };
    let (p, q) = (by_name(&x.named), by_name(&y.named));
    for (k, v) in &p {
        // Structs show up by their fields.
        if v.iter().all(|s| !s.contains(':')) && q.get(k) != Some(v) {
            let now = q.get(k).map_or("none".into(), |v| v.join("|"));
            out.push(format!("extras {k}: {} -> {}", cut(&v.join("|")), cut(&now)));
        }
    }
    println!("   after opening not the same: {out:?}");
    // The ground, every region v0.1.0 knew, before anything lives on it.
    let mut old = Game::new(1).world;
    old.set_parts(x.parts, Far::default()).expect("the ground opens");
    let mut diff: BTreeMap<String, u32> = BTreeMap::new();
    let known: Vec<i32> = old.known_regions().into_iter().filter(|k| k.1 == 0).map(|k| k.0).collect();
    let mut seams = vec![];
    for r in &known {
        old.ensure((*r, 0));
        g.world.ensure((*r, 0));
        for (y, x) in (0..super::world::H).flat_map(|y| (r * 200..r * 200 + 200).map(move |x| (y, x))) {
            let of = |w: &super::world::World| (w.get(x, y), w.wall(x, y), w.liquid(x, y), w.meta(x, y));
            let (a, b) = (of(&old), of(&g.world));
            if a != b {
                let line = format!("{} {:?} -> {} {:?}", tile_def(a.0).name, a.2, tile_def(b.0).name, b.2);
                *diff.entry(line).or_default() += 1;
            }
        }
        // Where the old ground ends and new ground begins: the step in the surface.
        for (next, a, b) in [(r + 1, r * 200 + 199, r * 200 + 200), (r - 1, r * 200, r * 200 - 1)] {
            if !known.contains(&next) {
                g.world.ensure((next, 0));
                seams.push((a, g.world.surface_at(b) - g.world.surface_at(a)));
            }
        }
    }
    let total: u32 = diff.values().sum();
    let mut v: Vec<_> = diff.into_iter().collect();
    v.sort_by_key(|d| std::cmp::Reverse(d.1));
    v.truncate(6);
    println!("   ground: {} regions, {total} tiles not the same: {v:?}", known.len());
    println!("   steps where new ground begins (x, rows): {seams:?}");
}
