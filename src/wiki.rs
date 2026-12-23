//! `cavaria export-wiki <dir>`: writes the game's own data and art for the website, so the wiki
//! never drifts from the rules. JSON goes to `<dir>/data`, icons as small PNGs to `<dir>/img/icons`.
use crate::gfx::atlas::{Atlas, SIZE, Spr};
use crate::sim::clans::CLANS;
use crate::sim::colony::JOBS;
use crate::sim::db::{
    Ai, Buff, ItemId, ItemKind, Station, TileId, Tool, Trick, When, biome_def, db, item, item_def, tile,
    tile_def,
};
use crate::sim::kin::{Role, SKILLS};
use crate::sim::words::{May, table};
use crate::sim::world::Omen;
use crate::ui::lore::{CATS, PLACE_KINDS, category, place_text};
use crate::ui::menu::CONTROLS;
use std::fmt::Write;
use std::path::Path;

/// A JSON string literal.
fn s(v: &str) -> String {
    let mut o = String::from("\"");
    for c in v.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
/// A JSON number, short.
fn n(v: f32) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v:.2}").trim_end_matches('0').to_string() }
}
fn arr(v: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", v.into_iter().collect::<Vec<_>>().join(","))
}
fn obj(v: &[(&str, String)]) -> String {
    let f: Vec<String> = v.iter().map(|(k, v)| format!("{}:{v}", s(k))).collect();
    format!("{{{}}}", f.join(","))
}
fn item_name(i: ItemId) -> String {
    item_def(i).name.clone()
}
fn tool_name(t: Tool) -> &'static str {
    ["hand", "pick", "axe", "shovel"][t as usize]
}
fn station_name(st: Station) -> &'static str {
    ["hand", "workbench", "forge", "kitchen", "loom"][st as usize]
}

/// Copies a sprite into its own RGBA buffer and writes it as a PNG at its own size.
fn sprite_png(at: &Atlas, sp: Spr, under: Option<Spr>, path: &Path) {
    let (w, h) = (sp.w as usize, sp.h as usize);
    let mut px = vec![0u8; w * h * 4];
    for layer in under.into_iter().chain([sp]) {
        for y in 0..h.min(layer.h as usize) {
            for x in 0..w.min(layer.w as usize) {
                let o = ((layer.y as usize + y) * SIZE + layer.x as usize + x) * 4;
                let p = &at.color[o..o + 4];
                if p[3] >= 128 {
                    let d = (y * w + x) * 4;
                    px[d..d + 3].copy_from_slice(&p[..3]);
                    px[d + 3] = 255;
                }
            }
        }
    }
    image::save_buffer(path, &px, w as u32, h as u32, image::ColorType::Rgba8).expect("write icon");
}

/// Ways to get an item, as tagged records the site words in either language.
fn sources(id: ItemId) -> String {
    use item::{
        BARLEY, BURBOT, CRATE, EMBERLING, GLOWFIN, MUDCAT, OLD_BOOT, OLD_MAP, RESIN, RIME_PIKE, SMELT, TROUT,
    };
    let d = db();
    let mut out = vec![];
    let made = d.recipes.iter().any(|r| r.out == id);
    // Dug, chopped or picked; frail plants only count when nothing sturdier gives the item.
    let mut tiles: Vec<(usize, &crate::sim::db::TileDef)> = d
        .tiles
        .iter()
        .enumerate()
        .filter(|(t, def)| {
            let own = item_def(id).tile == Some(*t as TileId);
            def.item == Some(id) && def.hard >= 0.0 && !(made && own) && *t != tile::WOKENSTONE as usize
        })
        .collect();
    if tiles.iter().any(|t| !t.1.frail) {
        tiles.retain(|t| !t.1.frail);
    }
    for (t, def) in tiles {
        let homes: Vec<String> = if def.ore {
            d.biomes
                .iter()
                .filter(|b| b.ore_ids.iter().any(|o| o.0 == t as TileId))
                .map(|b| s(&b.label))
                .collect()
        } else {
            vec![]
        };
        out.push(obj(&[
            ("k", s("dig")),
            ("tile", s(&def.name)),
            ("tool", s(tool_name(def.tool))),
            ("tier", def.tier.to_string()),
            ("hand", (def.power(None).1).to_string()),
            ("in", arr(homes)),
        ]));
    }
    let mobs: Vec<String> =
        d.creatures.iter().filter(|c| c.drop_ids.iter().any(|x| x.0 == id)).map(|c| s(&c.name)).collect();
    if !mobs.is_empty() {
        out.push(obj(&[("k", s("drop")), ("from", arr(mobs))]));
    }
    if made {
        out.push(obj(&[("k", s("craft"))]));
    }
    let extra = match id {
        BARLEY => Some("farm"),
        RESIN => Some("tree"),
        TROUT | MUDCAT | GLOWFIN | SMELT | BURBOT | RIME_PIKE | OLD_BOOT | CRATE | OLD_MAP => Some("fish"),
        EMBERLING => Some("fish_lava"),
        _ => None,
    };
    if let Some(e) = extra {
        out.push(obj(&[("k", s(e))]));
    }
    let sellers: Vec<String> =
        CLANS.iter().filter(|c| c.wares.iter().any(|w| w.id == id)).map(|c| s(c.name)).collect();
    if !sellers.is_empty() {
        out.push(obj(&[("k", s("trade")), ("from", arr(sellers))]));
    }
    if out.is_empty() {
        out.push(obj(&[("k", s("find"))]));
    }
    arr(out)
}

/// Numbers and effects worth showing on an item card.
fn stats(id: ItemId) -> String {
    let d = item_def(id);
    let mut v: Vec<(&str, String)> = vec![];
    match &d.kind {
        ItemKind::Pick { power, tier, .. }
        | ItemKind::Shovel { power, tier }
        | ItemKind::Axe { power, tier } => {
            let (t, ..) = d.kind.tool().unwrap();
            v.push(("tool", s(tool_name(t))));
            v.push(("power", n(*power)));
            v.push(("tier", tier.to_string()));
        }
        ItemKind::Blade { dmg, rate, burn, .. } => {
            v.push(("dmg", n(*dmg)));
            v.push(("rate", n(*rate)));
            if *burn {
                v.push(("burn", "true".into()));
            }
        }
        ItemKind::Bow { dmg, .. } => {
            v.push(("dmg", n(*dmg)));
            v.push(("ammo", "true".into()));
        }
        ItemKind::Horn { dmg, .. } => v.push(("dmg", n(*dmg))),
        ItemKind::Garb(a) => v.push(("armor", n(*a))),
        ItemKind::Charm(c) => v.push(("charm", s(&format!("{c:?}")))),
        ItemKind::Rod(p) => v.push(("lure", n(*p))),
        ItemKind::Auger => v.push(("tool", s("Ice"))),
        ItemKind::Clothes { cold, .. } => v.push(("wear", s(if *cold < 1.0 { "Cold" } else { "Heat" }))),
        ItemKind::Food { heal, buff, secs, nourish } => {
            v.push(("heal", n(*heal)));
            v.push(("food", n(*nourish)));
            if *buff != Buff::None {
                v.push(("buff", s(&format!("{buff:?}"))));
                v.push(("secs", n(*secs)));
            }
        }
        ItemKind::Throw(p) => v.push(("pot", s(&format!("{p:?}")))),
        ItemKind::Use(Trick::Lure(m, c)) => {
            v.push(("calls", s(m)));
            v.push(("climate", c.to_string()));
        }
        ItemKind::Use(t) => v.push(("use", s(&format!("{t:?}").to_lowercase()))),
        ItemKind::Block(_) | ItemKind::Place(_) => {
            if let Some(t) = d.tile {
                let l = tile_def(t).light;
                if l[0] + l[1] + l[2] > 0.3 {
                    v.push(("light", "true".into()));
                }
            }
        }
        ItemKind::Ammo | ItemKind::Material => {}
    }
    obj(&v)
}

fn items(dir: &Path, at: &Atlas) -> String {
    let d = db();
    let mut out = vec![];
    for (i, def) in d.items.iter().enumerate() {
        let id = i as ItemId;
        sprite_png(at, at.items[i], None, &dir.join(format!("img/icons/i_{}.png", def.name)));
        let uses: Vec<String> = {
            let mut u: Vec<ItemId> =
                d.recipes.iter().filter(|r| r.needs.iter().any(|x| x.0 == id)).map(|r| r.out).collect();
            u.dedup();
            u.into_iter().map(|u| s(&item_name(u))).collect()
        };
        out.push(obj(&[
            ("id", s(&def.name)),
            ("name", s(&def.label)),
            ("cat", s(&CATS[category(id)].to_lowercase())),
            ("desc", s(&def.desc)),
            ("stack", def.stack.to_string()),
            ("tile", def.tile.map_or("null".into(), |t| s(&tile_def(t).name))),
            ("stats", stats(id)),
            ("get", sources(id)),
            ("uses", arr(uses)),
        ]));
    }
    arr(out)
}

/// Every tile you can meet, with the art it is drawn with: blocks, ores, plants and objects.
fn tiles(dir: &Path, at: &Atlas) -> String {
    let d = db();
    let mut out = vec![];
    for (i, def) in d.tiles.iter().enumerate() {
        let t = i as TileId;
        if matches!(t, tile::AIR | tile::DOOR_OPEN | tile::WOKENSTONE) {
            continue;
        }
        let own = item::NAMES.iter().position(|nm| nm.eq_ignore_ascii_case(&def.name));
        let group = if def.ore {
            "ore"
        } else if !at.objects[i].is_empty()
            && own.is_none_or(|o| !matches!(item_def(o as ItemId).kind, ItemKind::Block(_)))
        {
            if def.choppable
                || matches!(
                    t,
                    tile::LEAVES
                        | tile::SAPLING
                        | tile::TALLGRASS
                        | tile::FLOWER
                        | tile::BERRYBUSH
                        | tile::MUSHROOM
                        | tile::GLOWCAP
                        | tile::ROOTS
                        | tile::EMBERBLOOM
                        | tile::BARLEY
                        | tile::CACTUS
                        | tile::STUMP
                        | tile::TRUNK
                )
            {
                "plant"
            } else {
                "object"
            }
        } else {
            "block"
        };
        let path = dir.join(format!("img/icons/t_{}.png", def.name));
        if def.ore {
            sprite_png(at, at.ores[i][0], Some(at.sheets[tile::STONE as usize].sub(0, 0, 16, 16)), &path);
        } else if let Some(o) = at.objects[i].first() {
            sprite_png(at, *o, None, &path);
        } else if let Some(o) = own {
            sprite_png(at, at.items[o], None, &path);
        } else if at.sheets[i] != Spr::default() {
            sprite_png(at, at.sheets[i].sub(0, 0, 16, 16), None, &path);
        } else {
            continue;
        }
        let homes: Vec<String> = d
            .biomes
            .iter()
            .filter(|b| b.ore_ids.iter().any(|o| o.0 == t) || b.stone_id == t)
            .map(|b| s(&format!("{:?}", b.id).to_lowercase()))
            .collect();
        let l = def.light;
        out.push(obj(&[
            ("id", s(&def.name)),
            ("name", s(&def.label)),
            ("group", s(group)),
            ("tool", s(tool_name(def.tool))),
            ("hard", n(def.hard)),
            ("tier", def.tier.to_string()),
            ("drop", def.item.map_or("null".into(), |i| s(&item_name(i)))),
            ("n", def.n.to_string()),
            ("light", (l[0] + l[1] + l[2] > 0.3).to_string()),
            ("loose", (def.loose != crate::sim::db::Loose::default()).to_string()),
            ("climb", def.climb.to_string()),
            ("in", arr(homes)),
            ("color", format!("[{},{},{}]", def.color[0], def.color[1], def.color[2])),
        ]));
    }
    arr(out)
}

fn creatures(dir: &Path, at: &Atlas) -> String {
    let d = db();
    let mut out = vec![];
    for (i, c) in d.creatures.iter().enumerate() {
        sprite_png(at, at.mobs[i][0], None, &dir.join(format!("img/icons/c_{}.png", c.name)));
        let lure =
            d.items.iter().find(|it| matches!(&it.kind, ItemKind::Use(Trick::Lure(m, _)) if *m == c.name));
        let comes = match (c.ai, lure) {
            _ if !c.biomes.is_empty() => "wild",
            (_, Some(_)) => "lure",
            (Ai::Raider, _) => "raid",
            (Ai::Hush, _) => "tide",
            (Ai::Listener, _) => "stir",
            (Ai::Warden, _) => "seal",
            _ => "deep",
        };
        let temper = match c.ai {
            Ai::Graze => "calm",
            Ai::Boar => "boar",
            Ai::Raider => "thief",
            Ai::Hush => "hush",
            Ai::Listener => "listener",
            Ai::Warden => "giant",
            Ai::Caster => "caster",
            Ai::Swim => "swim",
            Ai::Ghost => "ghost",
            Ai::Tether => "tether",
            Ai::Shell => "shell",
            Ai::Lurk => "lurk",
            Ai::Thief => "cutpurse",
            Ai::Trail => "trail",
            Ai::Burrow => "burrow",
            Ai::Guide => "guide",
            Ai::Giant => "sleeper",
            _ => "hostile",
        };
        let drops: Vec<String> =
            c.drop_ids.iter().map(|(it, k, p)| format!("[{},{},{}]", s(&item_name(*it)), k, n(*p))).collect();
        out.push(obj(&[
            ("id", s(&c.name)),
            ("name", s(&c.label)),
            ("hp", n(c.hp)),
            ("dmg", n(c.dmg)),
            ("armor", n(c.armor)),
            ("speed", n(c.speed)),
            ("hear", n(c.hear)),
            ("boss", c.boss.to_string()),
            (
                "when",
                s(match c.when {
                    When::Any => "any",
                    When::Day => "day",
                    When::Night => "night",
                }),
            ),
            ("biomes", arr(c.biomes.iter().map(|b| s(&format!("{b:?}").to_lowercase())))),
            ("climates", arr(c.climates.iter().map(ToString::to_string))),
            ("comes", s(comes)),
            ("lure", lure.map_or("null".into(), |l| s(&l.name))),
            ("temper", s(temper)),
            ("lava", c.lavaproof.to_string()),
            ("drops", arr(drops)),
        ]));
    }
    arr(out)
}

fn recipes() -> String {
    arr(db().recipes.iter().map(|r| {
        obj(&[
            ("out", s(&item_name(r.out))),
            ("n", r.n.to_string()),
            ("at", s(station_name(r.at))),
            ("needs", arr(r.needs.iter().map(|(i, k)| format!("[{},{k}]", s(&item_name(*i)))))),
        ])
    }))
}

/// Stations, biomes, places, omens, clans, roles, jobs and keys: the smaller lists.
fn world() -> String {
    let stations =
        [Station::Hand, Station::Workbench, Station::Forge, Station::Kitchen, Station::Loom].map(|st| {
            let it = st.tile().and_then(|t| tile_def(t).item);
            obj(&[
                ("id", s(station_name(st))),
                ("name", s(st.label())),
                ("item", it.map_or("null".into(), |i| s(&item_name(i)))),
            ])
        });
    let biomes = db().biomes.iter().map(|b| {
        obj(&[
            ("id", s(&format!("{:?}", b.id).to_lowercase())),
            ("name", s(&b.label)),
            ("stone", s(&tile_def(b.stone_id).name)),
            ("ores", arr(b.ore_ids.iter().map(|o| s(&tile_def(o.0).name)))),
            ("liquid", s(&format!("{:?}", b.liquid).to_lowercase())),
            ("sister", s(&format!("{:?}", b.id.sister()).to_lowercase())),
            ("hue", format!("[{},{},{}]", n(b.hue[0]), n(b.hue[1]), n(b.hue[2]))),
        ])
    });
    let _ = biome_def;
    let places = PLACE_KINDS.iter().map(|k| {
        let (name, text) = place_text(*k);
        obj(&[("id", s(&format!("{k:?}").to_lowercase())), ("name", s(name)), ("text", s(text))])
    });
    let omens = Omen::ALL.iter().map(|o| {
        let (name, text) = o.text();
        obj(&[("id", s(&format!("{o:?}").to_lowercase())), ("name", s(name)), ("text", s(text))])
    });
    let twists = db().strata.twists.iter().map(|t| {
        let word = t.words.first().map_or("", |w| w.as_str());
        obj(&[("id", s(&t.id)), ("name", s(word)), ("text", s(&t.line))])
    });
    let clans = CLANS.iter().map(|c| {
        obj(&[
            ("name", s(c.name)),
            ("craft", s(c.craft)),
            ("color", format!("[{},{},{}]", c.color[0], c.color[1], c.color[2])),
            ("wares", arr(c.wares.iter().map(|w| s(&item_name(w.id))))),
            ("wants", arr(c.wants.iter().map(|w| s(&item_name(w.0))))),
            ("role", s(c.role.label())),
        ])
    });
    let roles = Role::ALL.iter().map(|r| {
        obj(&[("name", s(r.label())), ("text", s(r.text())), ("jobs", arr(r.jobs().map(|j| j.to_string())))])
    });
    let jobs = JOBS.iter().map(|(a, b)| obj(&[("name", s(a)), ("text", s(b))]));
    let keys = CONTROLS.iter().map(|(a, b)| obj(&[("keys", s(a)), ("does", s(b))]));
    obj(&[
        ("stations", arr(stations)),
        ("biomes", arr(biomes)),
        ("places", arr(places)),
        ("omens", arr(omens)),
        ("twists", arr(twists)),
        ("clans", arr(clans)),
        ("roles", arr(roles)),
        ("jobs", arr(jobs)),
        ("skills", arr(SKILLS.iter().map(|k| s(k)))),
        ("controls", arr(keys)),
        ("day_secs", n(crate::sim::game::DAY_SECS)),
        ("cats", arr(CATS.iter().skip(1).map(|c| s(&c.to_lowercase())))),
    ])
}

/// What can be typed in the line for talk and commands, in the order of its table.
fn commands() -> String {
    arr(table().rows.iter().map(|r| {
        // The console of a server needs no slash.
        let bare = |t: &str| if r.who == May::Server { s(t.trim_start_matches('/')) } else { s(t) };
        let who = match r.who {
            May::Anyone => "everybody",
            May::Keeper => "keeper",
            May::Server => "server",
        };
        obj(&[
            ("word", s(&r.word)),
            ("also", arr(r.also.iter().map(|w| s(w)))),
            ("usage", bare(&r.usage())),
            ("help", s(&r.help)),
            ("example", bare(&r.say)),
            ("who", s(who)),
        ])
    }))
}

pub fn export(dir: &str) {
    let dir = Path::new(dir);
    for sub in ["data", "img/icons"] {
        std::fs::create_dir_all(dir.join(sub)).expect("make wiki folders");
    }
    let at = Atlas::build();
    let files = [
        ("items", items(dir, &at)),
        ("tiles", tiles(dir, &at)),
        ("creatures", creatures(dir, &at)),
        ("recipes", recipes()),
        ("world", world()),
        ("commands", commands()),
    ];
    for (name, body) in files {
        let path = dir.join(format!("data/{name}.json"));
        std::fs::write(&path, body + "\n").expect("write wiki data");
        println!("{}", path.display());
    }
}
