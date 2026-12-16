//! Content database: typed views of `assets/data/*.ron`, resolved to indices once at startup.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub type TileId = u8;
pub type ItemId = u16;

macro_rules! ids {
    ($ty:ty; $($c:ident)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms, dead_code)]
        enum Order { $($c),* }
        $(pub const $c: $ty = Order::$c as $ty;)*
        /// Names in id order; data files are matched against this by name.
        pub const NAMES: &[&str] = &[$(stringify!($c)),*];
    };
}

#[rustfmt::skip]
pub mod tile {
    ids! { u8;
        AIR DIRT GRASS STONE CLAY SAND RUBBLE SNOW ICE PLANKS BRICK CHIMESTONE MOSSLOAM CHOIRSTONE
        FROSTSTONE EMBERROCK AMBERROCK HUSHSTONE STILLSTONE WOKENSTONE OBSIDIAN COAL COPPER SILVER
        DEEPSTEEL EMBERGLASS HEARTSONG QUARTZ AMBER TRUNK LEAVES SAPLING TALLGRASS FLOWER BERRYBUSH
        MUSHROOM GLOWCAP ROOTS SPIKE CRYSTAL EMBERBLOOM BONES URN TORCH LANTERN DOOR DOOR_OPEN ROPE
        PLATFORM BED WORKBENCH FORGE KITCHEN LOOM HEARTH WAYSTONE FARMSOIL BARLEY DECOY CHIME THORNS
        TABLE BANNER CHEST BELL GRAVE ECHOSTONE CAGE
    }
}

#[rustfmt::skip]
pub mod item {
    ids! { u16;
        DIRT STONE CLAY SAND SNOW ICE PLANKS BRICK CHIMESTONE MOSSLOAM CHOIRSTONE FROSTSTONE EMBERROCK
        AMBERROCK HUSHSTONE OBSIDIAN TORCH LANTERN DOOR ROPE PLATFORM BED WORKBENCH FORGE KITCHEN LOOM
        WAYSTONE FARMSOIL DECOY CHIME THORNS TABLE BANNER SAPLING WOOD FIBER COAL COPPER_ORE SILVER_ORE
        DEEPSTEEL_ORE EMBERGLASS HEARTSONG COPPER_BAR SILVER_BAR DEEPSTEEL_BAR EMBER_BAR HEART_BAR QUARTZ
        AMBER HIDE CHITIN SILK BONE GLOWDUST HUSHSILK EMBERBLOOM BERRY MUSHROOM GLOWCAP RAW_MEAT BARLEY
        DEEPFISH ROAST BREAD STEW PIE SOUP FEAST PICK_FLINT PICK_COPPER PICK_SILVER PICK_STEEL PICK_EMBER
        PICK_HEART CLUB BLADE_COPPER BLADE_SILVER BLADE_STEEL BLADE_EMBER BLADE_HEART BOW_WOOD BOW_SILVER
        BOW_EMBER HORN_BONE HORN_STEEL ARROW GARB_HIDE GARB_COPPER GARB_SILVER GARB_STEEL GARB_EMBER
        GARB_HEART CHARM_LEAP CHARM_CLOUD CHARM_GALE CHARM_GLIDE CHARM_QUIET CHARM_LAMP CHARM_GILLS
        CHARM_EMBER CHARM_LODE CHARM_ECHO CHARM_HEART CHARM_THIEF THUNDERPOT GLOWPOT CHATTERPOT
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Timbre {
    Soft,
    Wood,
    #[default]
    Stone,
    Metal,
    Crystal,
    Glass,
    Mute,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Needs {
    #[default]
    Nothing,
    Below,
    Above,
    Any,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Loose {
    #[default]
    No,
    Sand,
    Rubble,
}

fn yes() -> bool {
    true
}
fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Deserialize)]
pub struct TileDef {
    pub name: String,
    pub label: String,
    /// Seconds to break with a pick of power 1. Negative means unbreakable.
    #[serde(default)]
    pub hard: f32,
    #[serde(default)]
    pub tier: u8,
    #[serde(default = "yes")]
    pub solid: bool,
    /// Solid but see-through when false.
    #[serde(default = "yes")]
    pub opaque: bool,
    #[serde(default)]
    pub light: [f32; 3],
    #[serde(default)]
    drop: Option<String>,
    #[serde(default = "one")]
    pub n: u32,
    #[serde(default)]
    pub timbre: Timbre,
    #[serde(default)]
    pub note: i32,
    #[serde(default)]
    pub needs: Needs,
    #[serde(default)]
    pub loose: Loose,
    #[serde(default)]
    pub ore: bool,
    #[serde(default)]
    pub climb: bool,
    #[serde(default)]
    pub platform: bool,
    #[serde(default)]
    pub wide: bool,
    /// Can be swept away by any attack or a placed block.
    #[serde(default)]
    pub frail: bool,
    #[serde(default)]
    pub choppable: bool,
    pub color: [u8; 3],
    #[serde(skip)]
    pub item: Option<ItemId>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Buff {
    #[default]
    None,
    Might,
    Stout,
    Swift,
    Depth,
    Glow,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Charm {
    Leap,
    DoubleJump,
    Dash,
    Glide,
    Quiet,
    Lamp,
    Gills,
    LavaWard,
    Magnet,
    Echo,
    Vigor,
    Luck,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Pot {
    Bomb,
    Glow,
    Decoy,
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub enum ItemKind {
    Block(String),
    Place(String),
    Material,
    Food { heal: f32, buff: Buff, secs: f32, nourish: f32 },
    Pick { power: f32, tier: u8, noise: f32 },
    Blade { dmg: f32, rate: f32, reach: f32, kb: f32, burn: bool },
    Bow { dmg: f32, rate: f32, speed: f32 },
    Horn { dmg: f32, range: f32, cool: f32 },
    Ammo,
    Garb(f32),
    Charm(Charm),
    Throw(Pot),
}
#[derive(Clone, Debug, Deserialize)]
pub struct ItemDef {
    pub name: String,
    pub label: String,
    pub kind: ItemKind,
    pub stack: u32,
    pub desc: String,
    /// Tile this item places, resolved from `kind`.
    #[serde(skip)]
    pub tile: Option<TileId>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Station {
    Hand,
    Workbench,
    Forge,
    Kitchen,
    Loom,
}
impl Station {
    pub fn tile(self) -> Option<TileId> {
        match self {
            Station::Hand => None,
            Station::Workbench => Some(tile::WORKBENCH),
            Station::Forge => Some(tile::FORGE),
            Station::Kitchen => Some(tile::KITCHEN),
            Station::Loom => Some(tile::LOOM),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Station::Hand => "By hand",
            Station::Workbench => "Workbench",
            Station::Forge => "Forge",
            Station::Kitchen => "Kitchen",
            Station::Loom => "Charm Loom",
        }
    }
}
#[derive(Clone, Debug, Deserialize)]
struct RawRecipe {
    out: String,
    n: u32,
    at: Station,
    needs: Vec<(String, u32)>,
}
#[derive(Clone, Debug)]
pub struct Recipe {
    pub out: ItemId,
    pub n: u32,
    pub at: Station,
    pub needs: Vec<(ItemId, u32)>,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
pub enum BiomeId {
    Surface,
    Rootways,
    Chime,
    Glowmoss,
    Choir,
    Frost,
    Ember,
    Ossuary,
    Hush,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum PoolKind {
    Water,
    Lava,
}
#[derive(Clone, Debug, Deserialize)]
pub struct BiomeDef {
    pub id: BiomeId,
    pub label: String,
    stone: String,
    pub hue: [f32; 3],
    pub scale: [i32; 5],
    pub root: i32,
    ores: Vec<(String, f32)>,
    floor: Vec<String>,
    ceil: Vec<String>,
    pub liquid: PoolKind,
    pub pools: f32,
    #[serde(skip)]
    pub stone_id: TileId,
    #[serde(skip)]
    pub ore_ids: Vec<(TileId, f32)>,
    #[serde(skip)]
    pub floor_ids: Vec<TileId>,
    #[serde(skip)]
    pub ceil_ids: Vec<TileId>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Ai {
    Graze,
    Walk,
    Hop,
    Fly,
    Moth,
    Swim,
    Ghost,
    Caster,
    Hush,
    Listener,
    Warden,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum When {
    Any,
    Day,
    Night,
}
#[derive(Clone, Debug, Deserialize)]
pub struct CreatureDef {
    pub name: String,
    pub label: String,
    pub hp: f32,
    pub dmg: f32,
    pub speed: f32,
    pub w: f32,
    pub h: f32,
    pub ai: Ai,
    /// How far away a noise of loudness 1 is heard, in tiles.
    pub hear: f32,
    pub biomes: Vec<BiomeId>,
    pub weight: u32,
    drops: Vec<(String, u32, f32)>,
    pub when: When,
    #[serde(default)]
    pub armor: f32,
    #[serde(default)]
    pub light: [f32; 3],
    #[serde(default)]
    pub lavaproof: bool,
    #[serde(default)]
    pub boss: bool,
    #[serde(skip)]
    pub drop_ids: Vec<(ItemId, u32, f32)>,
}

pub struct Db {
    pub tiles: Vec<TileDef>,
    pub items: Vec<ItemDef>,
    pub recipes: Vec<Recipe>,
    pub creatures: Vec<CreatureDef>,
    pub biomes: Vec<BiomeDef>,
}

fn load<T: for<'a> Deserialize<'a>>(what: &str, src: &str) -> Vec<T> {
    ron::from_str(src).unwrap_or_else(|e| panic!("{what}: {e}"))
}

/// Reorders `defs` to match `names`, so file order never matters.
fn order<T>(what: &str, names: &[&str], mut defs: Vec<T>, name: impl Fn(&T) -> &str) -> Vec<T> {
    assert_eq!(names.len(), defs.len(), "{what}: ids and data differ in length");
    names
        .iter()
        .map(|n| {
            let want = n.to_lowercase();
            let i = defs.iter().position(|d| name(d) == want);
            defs.swap_remove(i.unwrap_or_else(|| panic!("{what}: `{want}` missing from data")))
        })
        .collect()
}

pub fn find_item(name: &str) -> ItemId {
    let i = item::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name));
    i.unwrap_or_else(|| panic!("unknown item `{name}`")) as ItemId
}
pub fn find_tile(name: &str) -> TileId {
    let i = tile::NAMES.iter().position(|n| n.eq_ignore_ascii_case(name));
    i.unwrap_or_else(|| panic!("unknown tile `{name}`")) as TileId
}

impl Db {
    fn build() -> Self {
        let mut tiles = order(
            "tiles",
            tile::NAMES,
            load::<TileDef>("tiles.ron", include_str!("../../assets/data/tiles.ron")),
            |t| &t.name,
        );
        for t in &mut tiles {
            t.item = t.drop.as_deref().map(find_item);
            t.opaque &= t.solid;
        }
        let mut items = order(
            "items",
            item::NAMES,
            load::<ItemDef>("items.ron", include_str!("../../assets/data/items.ron")),
            |t| &t.name,
        );
        for i in &mut items {
            i.tile = match &i.kind {
                ItemKind::Block(t) | ItemKind::Place(t) => Some(find_tile(t)),
                _ => None,
            };
        }
        let recipes = load::<RawRecipe>("recipes.ron", include_str!("../../assets/data/recipes.ron"))
            .into_iter()
            .map(|r| Recipe {
                out: find_item(&r.out),
                n: r.n,
                at: r.at,
                needs: r.needs.iter().map(|(i, n)| (find_item(i), *n)).collect(),
            })
            .collect();
        let mut creatures =
            load::<CreatureDef>("creatures.ron", include_str!("../../assets/data/creatures.ron"));
        for c in &mut creatures {
            c.drop_ids = c.drops.iter().map(|(i, n, p)| (find_item(i), *n, *p)).collect();
        }
        let mut biomes = load::<BiomeDef>("biomes.ron", include_str!("../../assets/data/biomes.ron"));
        for (i, b) in biomes.iter_mut().enumerate() {
            assert_eq!(b.id as usize, i, "biomes.ron must follow BiomeId order");
            b.stone_id = find_tile(&b.stone);
            b.ore_ids = b.ores.iter().map(|(t, w)| (find_tile(t), *w)).collect();
            b.floor_ids = b.floor.iter().map(|t| find_tile(t)).collect();
            b.ceil_ids = b.ceil.iter().map(|t| find_tile(t)).collect();
        }
        Db { tiles, items, recipes, creatures, biomes }
    }
}

pub fn db() -> &'static Db {
    static DB: OnceLock<Db> = OnceLock::new();
    DB.get_or_init(Db::build)
}
pub fn tile_def(t: TileId) -> &'static TileDef {
    &db().tiles[t as usize]
}
pub fn item_def(i: ItemId) -> &'static ItemDef {
    &db().items[i as usize]
}
pub fn biome_def(b: BiomeId) -> &'static BiomeDef {
    &db().biomes[b as usize]
}
/// Index of a creature by data name; panics on typos, which tests catch.
pub fn creature(name: &str) -> u16 {
    let i = db().creatures.iter().position(|c| c.name == name);
    i.unwrap_or_else(|| panic!("unknown creature `{name}`")) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn content_loads_and_every_craftable_is_reachable() {
        let d = db();
        // Everything you can obtain without crafting.
        let mut have: HashSet<ItemId> = d.tiles.iter().filter_map(|t| t.item).collect();
        have.retain(|i| !d.recipes.iter().any(|r| r.out == *i));
        have.extend(d.creatures.iter().flat_map(|c| c.drop_ids.iter().map(|x| x.0)));
        have.insert(item::BARLEY);
        loop {
            let before = have.len();
            for r in &d.recipes {
                let station = r.at.tile().and_then(|t| tile_def(t).item);
                if station.is_none_or(|s| have.contains(&s)) && r.needs.iter().all(|(i, _)| have.contains(i))
                {
                    have.insert(r.out);
                }
            }
            if have.len() == before {
                break;
            }
        }
        for r in &d.recipes {
            assert!(have.contains(&r.out), "unreachable: {}", item_def(r.out).name);
        }
    }
}
