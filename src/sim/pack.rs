//! The tables of tiles, items, recipes and creatures, as a server gives them to a player whose
//! game has others.
//!
//! Tiles and items travel as numbers, and numbers are only added at the end (`ids!` in db.rs). So
//! two versions agree on all they both know. What only the server knows comes in this pack, with
//! its name, colour and rules. The player's game then plays by the tables of the server, also
//! where a number was changed, and draws what it has no picture for as a plain block of that
//! colour. What only the player's game knows stays at the end and never turns up.
//!
//! Every row is written on its own, by field names, with a plain copy of what matters most beside
//! it. A row this game cannot read in full (a kind of tool it has never heard of) falls back to
//! the plain copy, and all the others are as they should be.
use super::db::{
    Ai, CreatureDef, DBS, Db, IN_USE, ItemDef, ItemKind, Loose, Needs, Raw, RawRecipe, Station, TABLES,
    TileDef, Timbre, Tool, When, db,
};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::Ordering;

#[derive(Serialize, Deserialize)]
struct Pack {
    tiles: Vec<TileRow>,
    items: Vec<ItemRow>,
    creatures: Vec<CreatureRow>,
    recipes: Vec<String>,
}
#[derive(Serialize, Deserialize)]
struct TileRow {
    name: String,
    label: String,
    solid: bool,
    climb: bool,
    platform: bool,
    color: [u8; 3],
    light: [f32; 3],
    full: String,
}
#[derive(Serialize, Deserialize)]
struct ItemRow {
    name: String,
    label: String,
    desc: String,
    stack: u32,
    /// The tile it places, by name.
    tile: Option<String>,
    full: String,
}
#[derive(Serialize, Deserialize)]
struct CreatureRow {
    name: String,
    label: String,
    size: (f32, f32),
    hp: f32,
    full: String,
}

fn row<T: Serialize>(v: &T) -> String {
    ron::to_string(v).expect("table rows always serialise")
}
/// The row in full, or the plain one, when this game cannot read it or it goes by another name.
fn read<T: for<'a> Deserialize<'a>>(full: &str, same: impl Fn(&T) -> bool, plain: impl FnOnce() -> T) -> T {
    ron::from_str(full).ok().filter(same).unwrap_or_else(plain)
}

impl TileRow {
    fn of(t: &TileDef) -> Self {
        TileRow {
            name: t.name.clone(),
            label: t.label.clone(),
            solid: t.solid,
            climb: t.climb,
            platform: t.platform,
            color: t.color,
            light: t.light,
            full: row(t),
        }
    }
    fn def(self) -> TileDef {
        let TileRow { name, label, solid, climb, platform, color, light, full } = self;
        read(
            &full,
            |t: &TileDef| t.name == name,
            || TileDef {
                name: name.clone(),
                label,
                tool: Tool::default(),
                hard: 1.0,
                tier: 0,
                solid,
                opaque: solid,
                light,
                drop: None,
                n: 1,
                timbre: Timbre::default(),
                note: 0,
                needs: Needs::default(),
                loose: Loose::default(),
                ore: false,
                climb,
                platform,
                wide: false,
                frail: false,
                choppable: false,
                color,
                item: None,
            },
        )
    }
}
impl ItemRow {
    fn of(i: &ItemDef, tiles: &[TileDef]) -> Self {
        ItemRow {
            name: i.name.clone(),
            label: i.label.clone(),
            desc: i.desc.clone(),
            stack: i.stack,
            tile: i.tile.map(|t| tiles[t as usize].name.clone()),
            full: row(i),
        }
    }
    fn def(self) -> ItemDef {
        let ItemRow { name, label, desc, stack, tile, full } = self;
        read(
            &full,
            |i: &ItemDef| i.name == name,
            || ItemDef {
                name: name.clone(),
                label,
                kind: tile.map_or(ItemKind::Material, ItemKind::Place),
                stack: stack.max(1),
                desc,
                tile: None,
            },
        )
    }
}
impl CreatureRow {
    fn of(c: &CreatureDef) -> Self {
        CreatureRow { name: c.name.clone(), label: c.label.clone(), size: (c.w, c.h), hp: c.hp, full: row(c) }
    }
    fn def(self) -> CreatureDef {
        let CreatureRow { name, label, size, hp, full } = self;
        read(
            &full,
            |c: &CreatureDef| c.name == name,
            || CreatureDef {
                name: name.clone(),
                label,
                hp,
                dmg: 0.0,
                speed: 0.0,
                w: size.0,
                h: size.1,
                ai: Ai::Walk,
                hear: 0.0,
                biomes: vec![],
                weight: 0,
                drops: vec![],
                when: When::Any,
                armor: 0.0,
                light: [0.0; 3],
                climates: vec![],
                year: [1.0; 4],
                coat: None,
                roams: vec![],
                lavaproof: false,
                boss: false,
                drop_ids: vec![],
            },
        )
    }
}

fn mark_of(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}
fn packed() -> &'static (Vec<u8>, u64) {
    let d = db();
    d.packed.get_or_init(|| {
        let item = |i: u16| d.items[i as usize].name.clone();
        let recipe = |r: &super::db::Recipe| RawRecipe {
            out: item(r.out),
            n: r.n,
            at: r.at,
            needs: r.needs.iter().map(|(i, n)| (item(*i), *n)).collect(),
        };
        let p = Pack {
            tiles: d.tiles.iter().map(TileRow::of).collect(),
            items: d.items.iter().map(|i| ItemRow::of(i, &d.tiles)).collect(),
            creatures: d.creatures.iter().map(CreatureRow::of).collect(),
            recipes: d.recipes.iter().map(|r| row(&recipe(r))).collect(),
        };
        let b = postcard::to_stdvec(&p).expect("tables always serialise");
        let mark = mark_of(&b);
        (b, mark)
    })
}
/// The tables in use, to send.
pub fn pack() -> &'static [u8] {
    &packed().0
}
/// A number for the tables in use. Two sides with the same one need not send any.
pub fn mark() -> u64 {
    packed().1
}

/// The rows of the server, then those only this game has. Where both have one it must be the
/// same thing: numbers are never given away twice.
fn join<T>(what: &str, theirs: Vec<T>, own: Vec<T>, name: impl Fn(&T) -> &str) -> Result<Vec<T>, String> {
    if let Some((a, b)) = theirs.iter().zip(&own).find(|(a, b)| name(a) != name(b)) {
        return Err(format!("the {what} `{}` is `{}` here", name(a), name(b)));
    }
    let n = theirs.len();
    Ok(theirs.into_iter().chain(own.into_iter().skip(n)).collect())
}

/// Plays by the tables in `b` from now on. Call it where nothing of another world is being
/// stepped. On an error everything stays as it was.
pub fn adopt(b: &[u8]) -> Result<(), String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mark = mark_of(b);
    if mark == self::mark() {
        return Ok(());
    }
    // Met before, this game's own among them.
    let known = |d: &Db| d.packed.get().is_some_and(|p| p.1 == mark);
    if let Some(i) = DBS.iter().position(|d| d.get().is_some_and(known)) {
        IN_USE.store(i, Ordering::Release);
        return Ok(());
    }
    let free = (1..TABLES).find(|i| DBS[*i].get().is_none()).ok_or("restart the game to join this server")?;
    let p: Pack = postcard::from_bytes(b).map_err(|e| e.to_string())?;
    let own = Raw::own();
    let tiles = p.tiles.into_iter().map(TileRow::def).collect();
    let items = p.items.into_iter().map(ItemRow::def).collect();
    let creatures = p.creatures.into_iter().map(CreatureRow::def).collect();
    // One nobody here can read keeps its place in the list, as something that cannot be made.
    let never = || RawRecipe {
        out: "dirt".into(),
        n: 0,
        at: Station::Workbench,
        needs: vec![("heartstone".into(), u32::MAX)],
    };
    let raw = Raw {
        tiles: join("tile", tiles, own.tiles, |t: &TileDef| &t.name)?,
        items: join("item", items, own.items, |i: &ItemDef| &i.name)?,
        recipes: p.recipes.iter().map(|r| ron::from_str(r).unwrap_or_else(|_| never())).collect(),
        creatures: join("creature", creatures, own.creatures, |c: &CreatureDef| &c.name)?,
    };
    if raw.tiles.len() > 256 || raw.items.len() > usize::from(u16::MAX) {
        return Err("too many things".into());
    }
    let d = Db::of(raw)?;
    let _ = d.packed.set((b.to_vec(), mark));
    let _ = DBS[free].set(d);
    IN_USE.store(free, Ordering::Release);
    Ok(())
}
/// Back to the tables this game was built with, before it makes a world of its own.
pub fn own() {
    back_to(0);
}
/// Back to tables that were in use before (`db::tables`), when a server's did not work out.
pub(crate) fn back_to(tables: usize) {
    IN_USE.store(tables.min(TABLES - 1), Ordering::Release);
}

/// The tables of a later game, for trying what an older one makes of them: a stone, a lamp, a
/// tool of a kind nobody here knows, a creature and a dearer torch.
#[doc(hidden)]
pub fn of_tomorrow() -> Vec<u8> {
    let mut p: Pack = postcard::from_bytes(pack()).expect("our own pack");
    let tile = |name: &str, label: &str, solid: bool, color, full: &str| TileRow {
        name: name.into(),
        label: label.into(),
        solid,
        climb: false,
        platform: false,
        color,
        light: [0.0; 3],
        full: full.into(),
    };
    p.tiles.push(tile(
        "skystone",
        "Skystone",
        true,
        [92, 170, 214],
        "(name:\"skystone\",label:\"Skystone\",hard:1.5,drop:Some(\"skystone\"),color:(92,170,214),hums:true)",
    ));
    p.tiles.push(tile("star_lamp", "Star Lamp", false, [250, 220, 120], "(tool:Tongs)"));
    let item = |name: &str, label: &str, tile: Option<&str>, full: &str| ItemRow {
        name: name.into(),
        label: label.into(),
        desc: "From another day.".into(),
        stack: 99,
        tile: tile.map(Into::into),
        full: full.into(),
    };
    p.items.push(item("skystone", "Skystone", Some("skystone"), "(kind:Unheard(3))"));
    p.items.push(item("star_lamp", "Star Lamp", Some("star_lamp"), ""));
    p.items.push(item("star_hook", "Star Hook", None, "(name:\"star_hook\",kind:Hook(range:9.0))"));
    p.creatures.push(CreatureRow {
        name: "sky_hare".into(),
        label: "Sky Hare".into(),
        size: (0.8, 0.6),
        hp: 12.0,
        full: "(ai:Sings)".into(),
    });
    p.recipes.push("(out:\"star_lamp\",n:2,at:Workbench,needs:[(\"skystone\",3)])".into());
    p.recipes.push("(out:\"star_hook\",n:1,at:Observatory,needs:[])".into());
    if let Some(r) = p.recipes.iter_mut().find(|r| r.contains("out:\"torch\"")) {
        *r = "(out:\"torch\",n:1,at:Hand,needs:[(\"wood\",9)])".into();
    }
    postcard::to_stdvec(&p).expect("tables always serialise")
}
