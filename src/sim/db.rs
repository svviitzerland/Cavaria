//! Content database: typed views of `assets/data/*.ron`, resolved to indices once at startup.
use super::season::Now;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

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
        AIR DIRT GRASS STONE CLAY SAND RUBBLE SNOW ICE PLANKS BRICK CHIMESTONE MOSSLOAM DROWNSTONE
        FROSTSTONE EMBERROCK AMBERROCK HUSHSTONE STILLSTONE WOKENSTONE OBSIDIAN COAL COPPER SILVER
        DEEPSTEEL EMBERGLASS HEARTSTONE QUARTZ AMBER TRUNK LEAVES SAPLING TALLGRASS FLOWER BERRYBUSH
        MUSHROOM GLOWCAP ROOTS SPIKE CRYSTAL EMBERBLOOM BONES URN TORCH LANTERN DOOR DOOR_OPEN ROPE
        PLATFORM BED WORKBENCH FORGE KITCHEN LOOM HEARTH WAYSTONE FARMSOIL BARLEY DECOY CHIME THORNS
        TABLE BANNER CHEST SEAL_SHRINE GRAVE ECHOSTONE CAGE STUMP LADDER GLASS ROOF GRANITE SANDSTONE BULWARK
        BARREL CHAIR SHELF RUG LAMPPOST STATUE TURRET CACTUS CAMPFIRE GARNET SAPPHIRE
        POLISHED SANDBRICK COPPERPLATE CLOCK BOOKCASE VASE PAINTING TROPHY PAPERLAMP
        STORECHEST
        THREADSTONE SALTSTONE BARKSTONE RUSTSTONE HARKSTONE WEB VENT SALTSPIRE THREADPOD STONEFERN REED
        RAIL CART LIFT CALLSTONE LIGHTSTONE GATEBAR SPYGLASS CLOUDSTONE SKYBLOOM ASH
        THIN_ICE LAKE_ICE
        BLASTKEG FUSE CHIMEWIRE LEVER PLATE EARSTONE SUNSTONE MUTER PULSELAMP PULSELAMP_ON DRILL BELT FUNNEL
        SPRING ECHOGATE MIXSTONE
    }
}

#[rustfmt::skip]
pub mod item {
    ids! { u16;
        DIRT STONE CLAY SAND SNOW ICE PLANKS BRICK CHIMESTONE MOSSLOAM DROWNSTONE FROSTSTONE EMBERROCK
        AMBERROCK HUSHSTONE OBSIDIAN TORCH LANTERN DOOR ROPE PLATFORM BED WORKBENCH FORGE KITCHEN LOOM
        WAYSTONE FARMSOIL DECOY CHIME THORNS TABLE BANNER SAPLING WOOD FIBER COAL COPPER_ORE SILVER_ORE
        DEEPSTEEL_ORE EMBERGLASS HEARTSTONE COPPER_BAR SILVER_BAR DEEPSTEEL_BAR EMBER_BAR HEART_BAR QUARTZ
        AMBER HIDE CHITIN SILK BONE GLOWDUST HUSHSILK EMBERBLOOM BERRY MUSHROOM GLOWCAP RAW_MEAT BARLEY
        DEEPFISH ROAST BREAD STEW PIE SOUP FEAST PICK_FLINT PICK_COPPER PICK_SILVER PICK_STEEL PICK_EMBER
        PICK_HEART CLUB BLADE_COPPER BLADE_SILVER BLADE_STEEL BLADE_EMBER BLADE_HEART BOW_WOOD BOW_SILVER
        BOW_EMBER HORN_BONE HORN_STEEL ARROW GARB_HIDE GARB_COPPER GARB_SILVER GARB_STEEL GARB_EMBER
        GARB_HEART CHARM_LEAP CHARM_CLOUD CHARM_GALE CHARM_GLIDE CHARM_QUIET CHARM_LAMP CHARM_GILLS
        CHARM_EMBER CHARM_LODE CHARM_ECHO CHARM_HEART CHARM_THIEF THUNDERPOT GLOWPOT CHATTERPOT
        PICK_WOOD AXE_WOOD AXE_FLINT AXE_COPPER AXE_SILVER AXE_STEEL AXE_EMBER AXE_HEART SHOVEL_FLINT
        SHOVEL_COPPER SHOVEL_SILVER SHOVEL_STEEL SHOVEL_EMBER SHOVEL_HEART
        LADDER GLASS ROOF GRANITE SANDSTONE BULWARK BARREL CHAIR SHELF RUG LAMPPOST STATUE TURRET CAMPFIRE
        GARNET SAPPHIRE SNUFF_CAP RAG DAGGER_FLINT SPEAR_FLINT SPEAR_COPPER SPEAR_STEEL HAMMER_COPPER
        HAMMER_SILVER HOOK_SNUFF CROSSBOW GARB_MINER CHARM_DELVER CHARM_FEATHER CHARM_BRAMBLE CACTUS_FRUIT
        JAM MEAT_PIE FISH_SKEWER TEA TONIC_RED TONIC_STONE
        POLISHED SANDBRICK COPPERPLATE CLOCK BOOKCASE VASE PAINTING TROPHY PAPERLAMP ROD_WOOD ROD_SILVER
        ROD_EMBER TROUT MUDCAT GLOWFIN EMBERLING OLD_BOOT CRATE OLD_MAP LURE_HOG LURE_WOLF LURE_MAW
        LURE_MOTH TUSK RIME_FANG MAW_TOOTH REGENT_SCALE TUSK_MAUL FANG_BLADE MAW_PICK GARB_MOTH
        FALCHION_BRASS BOW_LARK CHARM_REED CHARM_PLAIT CHARM_LARK TONIC_SIGHT TONIC_SWIFT TONIC_MIGHT
        FIREPOT CHOWDER TROUT_ROAST
        RESIN
        STORECHEST KEY_ROOT KEY_VEIN KEY_DEEP KEY_EMBER KEY_HEART
        THREADSTONE SALTSTONE BARKSTONE RUSTSTONE CLOUDSTONE HARKSTONE SALT SKYBLOOM SALT_MEAT ASH
        ICE_AUGER WARM_COAT WARM_HAT STRAW_HAT SMELT BURBOT RIME_PIKE
        BLASTKEG FUSE CHIMEWIRE LEVER PLATE EARSTONE SUNSTONE MUTER PULSELAMP DRILL BELT FUNNEL SPRING ECHOGATE
        MIXSTONE FLINT_STRIKER BRASS_GEAR TORCH_CLUB THORN_CLUB SALT_DAGGER EMBER_SPEAR GEAR_BOW GEAR_PICK
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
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
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Needs {
    #[default]
    Nothing,
    Below,
    Above,
    Any,
}
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Loose {
    #[default]
    No,
    Sand,
    Rubble,
}

/// What breaks a material properly. Anything else is slow, or useless on stone.
#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Hand,
    Pick,
    Axe,
    Shovel,
}
impl TileDef {
    /// Damage per second dealt by a tool, and whether it can break this at all.
    pub fn power(&self, tool: Option<(Tool, f32, u8)>) -> (f32, bool) {
        let (have, p, tier) = tool.unwrap_or((Tool::Hand, 0.0, 0));
        if self.tier > tier {
            return (0.0, false);
        }
        // Bare hands are about five times slower than a flint tool, and useless on stone.
        let bare = match self.tool {
            Tool::Hand => 0.6,
            Tool::Shovel => 0.3,
            Tool::Axe => 0.18,
            Tool::Pick => 0.0,
        };
        let p = match (self.tool, have) {
            (Tool::Hand, _) => p.max(0.6),
            (want, have) if want == have => p,
            (Tool::Pick, _) => 0.0,
            (Tool::Shovel, Tool::Pick) => p * 0.45,
            (Tool::Shovel, Tool::Axe) => p * 0.4,
            (Tool::Axe, _) => p * 0.3,
            _ => 0.0,
        };
        let p = p.max(bare);
        (p, p > 0.0)
    }
}
impl Tool {
    pub fn label(self) -> &'static str {
        ["bare hands", "a pick", "an axe", "a shovel"][self as usize]
    }
}

fn yes() -> bool {
    true
}
fn one() -> u32 {
    1
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TileDef {
    pub name: String,
    pub label: String,
    #[serde(default)]
    pub tool: Tool,
    /// Seconds to break with the right tool of power 1. Negative means unbreakable.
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
    pub(super) drop: Option<String>,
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
    /// Ore shows through stone.
    Sight,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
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
    Delver,
    Feather,
    Bramble,
    Angler,
    Mason,
    Crit,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum Pot {
    Bomb,
    Glow,
    Decoy,
    Fire,
}
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum ItemKind {
    Block(String),
    Place(String),
    Material,
    Food {
        heal: f32,
        buff: Buff,
        secs: f32,
        nourish: f32,
    },
    Pick {
        power: f32,
        tier: u8,
        noise: f32,
    },
    Axe {
        power: f32,
        tier: u8,
    },
    Shovel {
        power: f32,
        tier: u8,
    },
    Blade {
        dmg: f32,
        rate: f32,
        reach: f32,
        kb: f32,
        burn: bool,
    },
    Bow {
        dmg: f32,
        rate: f32,
        speed: f32,
    },
    Horn {
        dmg: f32,
        range: f32,
        cool: f32,
    },
    Ammo,
    Garb(f32),
    Charm(Charm),
    Throw(Pot),
    Rod(f32),
    Use(Trick),
    Auger,
    /// Worn over everything when the weather asks for it (feel.rs): how much of the cold and of the
    /// heat still gets through.
    Clothes {
        cold: f32,
        hot: f32,
    },
}
/// Things used up by a click.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub enum Trick {
    Crate,
    Map,
    /// Calls a boss, in one climate only (9 for any open night).
    Lure(String, u8),
}
impl ItemKind {
    /// Tool type, power and tier of anything made for breaking things.
    pub fn tool(&self) -> Option<(Tool, f32, u8)> {
        match *self {
            ItemKind::Pick { power, tier, .. } => Some((Tool::Pick, power, tier)),
            ItemKind::Axe { power, tier } => Some((Tool::Axe, power, tier)),
            ItemKind::Shovel { power, tier } => Some((Tool::Shovel, power, tier)),
            _ => None,
        }
    }
}
#[derive(Clone, Debug, Deserialize, Serialize)]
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
    /// The station a tile is, if any.
    pub fn of_tile(t: TileId) -> Option<Station> {
        [Station::Workbench, Station::Forge, Station::Kitchen, Station::Loom]
            .into_iter()
            .find(|s| s.tile() == Some(t))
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
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct RawRecipe {
    pub out: String,
    pub n: u32,
    pub at: Station,
    pub needs: Vec<(String, u32)>,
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
    Drowned,
    Frost,
    Ember,
    Ossuary,
    Hush,
    Weft,
    Salt,
    Stonewood,
    Rust,
}
impl BiomeId {
    /// Biomes that share a layer's place, this one among them: patches of each lie side by side.
    pub fn sisters(self) -> &'static [BiomeId] {
        match self {
            BiomeId::Rootways | BiomeId::Stonewood => &[BiomeId::Rootways, BiomeId::Stonewood],
            BiomeId::Chime | BiomeId::Glowmoss | BiomeId::Weft => {
                &[BiomeId::Chime, BiomeId::Glowmoss, BiomeId::Weft]
            }
            BiomeId::Drowned | BiomeId::Frost | BiomeId::Salt => {
                &[BiomeId::Drowned, BiomeId::Frost, BiomeId::Salt]
            }
            BiomeId::Ember | BiomeId::Ossuary | BiomeId::Rust => {
                &[BiomeId::Ember, BiomeId::Ossuary, BiomeId::Rust]
            }
            BiomeId::Hush => &[BiomeId::Hush],
            BiomeId::Surface => &[BiomeId::Surface],
        }
    }
    /// The only other biome of the layer in a world made by v0.1.0.
    pub fn sister(self) -> Self {
        match self {
            BiomeId::Chime => BiomeId::Glowmoss,
            BiomeId::Glowmoss => BiomeId::Chime,
            BiomeId::Drowned => BiomeId::Frost,
            BiomeId::Frost => BiomeId::Drowned,
            BiomeId::Ember => BiomeId::Ossuary,
            BiomeId::Ossuary => BiomeId::Ember,
            b => b,
        }
    }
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

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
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
    /// Peaceful until struck.
    Boar,
    /// Dimmers: rob, burn and break their way in.
    Raider,
    /// Hangs from a ceiling, throws a thread and reels you in.
    Tether,
    /// Shut in its shell nothing hurts it. It opens to strike.
    Shell,
    /// Looks like a stump until you are close.
    Lurk,
    /// Snatches what you carry and runs. Catch it to have it back.
    Thief,
    /// Walks where you walked, a few seconds later.
    Trail,
    /// Swims through rock and bursts out under you.
    Burrow,
    /// Harmless. Follow it and it leads to a place nobody has found.
    Guide,
    /// Asleep until it hears you.
    Giant,
}
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub enum When {
    Any,
    Day,
    Night,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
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
    pub(super) drops: Vec<(String, u32, f32)>,
    pub when: When,
    #[serde(default)]
    pub armor: f32,
    #[serde(default)]
    pub light: [f32; 3],
    /// Surface climates it lives in; empty means all.
    #[serde(default)]
    pub climates: Vec<u8>,
    /// How common it is in the middle of spring, summer, autumn and winter, against its weight.
    #[serde(default = "all_year")]
    pub year: [f32; 4],
    /// Further lands it comes to in winter, when there is little to eat at home.
    #[serde(default)]
    pub roams: Vec<u8>,
    /// The colour its coat has in winter, and in a land where snow lies all year.
    #[serde(default)]
    pub coat: Option<[u8; 3]>,
    #[serde(default)]
    pub lavaproof: bool,
    #[serde(default)]
    pub boss: bool,
    #[serde(skip)]
    pub drop_ids: Vec<(ItemId, u32, f32)>,
}

fn all_year() -> [f32; 4] {
    [1.0; 4]
}
impl CreatureDef {
    /// How common those are that roam, against how common they are at home.
    const ROAMS: f32 = 0.5;

    /// Its weight in a land at this moment of the year. 0: it is not there. `now` is None in a world without seasons.
    pub fn weight(&self, now: Option<&Now>, land: u8) -> u32 {
        let share = if self.climates.is_empty() || self.climates.contains(&land) {
            now.map_or(1.0, |n| n.along(&self.year))
        } else if self.roams.contains(&land) {
            now.map_or(0.0, |n| n.along(&[0.0, 0.0, 0.0, Self::ROAMS]))
        } else {
            0.0
        };
        (self.weight as f32 * share).round() as u32
    }
}

pub struct Db {
    pub tiles: Vec<TileDef>,
    pub items: Vec<ItemDef>,
    pub recipes: Vec<Recipe>,
    pub creatures: Vec<CreatureDef>,
    pub biomes: Vec<BiomeDef>,
    pub strata: super::strata::Tables,
    /// What follows from the tables and is worked out once: what items are worth (clans.rs).
    pub(super) values: OnceLock<Vec<u32>>,
    /// How to come by each item, in words (ui/lore.rs).
    pub sources: OnceLock<Vec<Vec<String>>>,
    /// These tables as one side sends them to the other (pack.rs), and their mark.
    pub(super) packed: OnceLock<(Vec<u8>, u64)>,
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

/// The tables as they are written, before names become numbers.
pub(super) struct Raw {
    pub tiles: Vec<TileDef>,
    pub items: Vec<ItemDef>,
    pub recipes: Vec<RawRecipe>,
    pub creatures: Vec<CreatureDef>,
}
impl Raw {
    /// The tables this game was built with, in id order.
    pub(super) fn own() -> Raw {
        Raw {
            tiles: order(
                "tiles",
                tile::NAMES,
                load::<TileDef>("tiles.ron", include_str!("../../assets/data/tiles.ron")),
                |t| &t.name,
            ),
            items: order(
                "items",
                item::NAMES,
                load::<ItemDef>("items.ron", include_str!("../../assets/data/items.ron")),
                |t| &t.name,
            ),
            recipes: load("recipes.ron", include_str!("../../assets/data/recipes.ron")),
            creatures: load("creatures.ron", include_str!("../../assets/data/creatures.ron")),
        }
    }
}

impl Db {
    fn build() -> Self {
        Db::of(Raw::own()).unwrap_or_else(|e| panic!("assets/data: {e}"))
    }
    /// Puts numbers in place of names. An unknown name is an error, never a panic: the tables may
    /// come from a server.
    pub(super) fn of(raw: Raw) -> Result<Self, String> {
        let Raw { mut tiles, mut items, recipes, mut creatures } = raw;
        let places: HashMap<String, TileId> =
            tiles.iter().enumerate().map(|(i, t)| (t.name.clone(), i as TileId)).collect();
        let things: HashMap<String, ItemId> =
            items.iter().enumerate().map(|(i, t)| (t.name.clone(), i as ItemId)).collect();
        let the_item = |n: &str| things.get(n).copied().ok_or_else(|| format!("unknown item `{n}`"));
        let the_tile = |n: &str| places.get(n).copied().ok_or_else(|| format!("unknown tile `{n}`"));
        for t in &mut tiles {
            t.item = t.drop.as_deref().map(the_item).transpose()?;
            t.opaque &= t.solid;
        }
        for i in &mut items {
            i.tile = match &i.kind {
                ItemKind::Block(t) | ItemKind::Place(t) => Some(the_tile(t)?),
                _ => None,
            };
        }
        let recipes = recipes
            .into_iter()
            .map(|r| {
                let needs =
                    r.needs.iter().map(|(i, n)| Ok((the_item(i)?, *n))).collect::<Result<_, String>>()?;
                Ok(Recipe { out: the_item(&r.out)?, n: r.n, at: r.at, needs })
            })
            .collect::<Result<_, String>>()?;
        for c in &mut creatures {
            let drops = c.drops.iter().map(|(i, n, p)| Ok((the_item(i)?, *n, *p)));
            c.drop_ids = drops.collect::<Result<_, String>>()?;
        }
        let mut biomes = load::<BiomeDef>("biomes.ron", include_str!("../../assets/data/biomes.ron"));
        for (i, b) in biomes.iter_mut().enumerate() {
            assert_eq!(b.id as usize, i, "biomes.ron must follow BiomeId order");
            b.stone_id = find_tile(&b.stone);
            b.ore_ids = b.ores.iter().map(|(t, w)| (find_tile(t), *w)).collect();
            b.floor_ids = b.floor.iter().map(|t| find_tile(t)).collect();
            b.ceil_ids = b.ceil.iter().map(|t| find_tile(t)).collect();
        }
        Ok(Db {
            tiles,
            items,
            recipes,
            creatures,
            biomes,
            strata: super::strata::load(),
            values: OnceLock::new(),
            sources: OnceLock::new(),
            packed: OnceLock::new(),
        })
    }
}

/// The tables in use. The first place is this game's own, the others hold those of servers of
/// other versions that were joined (pack.rs). A table once made is never changed or dropped.
pub(super) const TABLES: usize = 24;
pub(super) static DBS: [OnceLock<Db>; TABLES] = [const { OnceLock::new() }; TABLES];
pub(super) static IN_USE: AtomicUsize = AtomicUsize::new(0);

pub fn db() -> &'static Db {
    DBS[IN_USE.load(Ordering::Acquire)].get_or_init(Db::build)
}
/// Which tables are in use, so that pictures made from others are made again.
pub fn tables() -> usize {
    IN_USE.load(Ordering::Acquire)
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
        // Caught on a line, bought from other clans, or found.
        have.extend([
            item::TROUT,
            item::MUDCAT,
            item::GLOWFIN,
            item::EMBERLING,
            item::SMELT,
            item::BURBOT,
            item::RIME_PIKE,
            item::OLD_BOOT,
            item::CRATE,
            item::OLD_MAP,
            item::FALCHION_BRASS,
            item::BOW_LARK,
            item::CHARM_REED,
            item::CHARM_PLAIT,
            item::CHARM_LARK,
            item::PAPERLAMP,
        ]);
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

    #[test]
    fn creatures_come_and_go_with_the_year() {
        let c = |name: &str| &db().creatures[creature(name) as usize];
        let on = |name: &str, day: u32, land: u8| c(name).weight(Some(&Now::noon(7, day).0), land);
        let [spring, summer, autumn, winter] = [3, 9, 15, 21];
        // Wolves of the snowfields hunt in the green woods in winter and are gone by summer.
        assert!(on("frostwolf", winter, 0) > 0 && on("frostwolf", winter, 0) < on("frostwolf", winter, 1));
        assert_eq!([spring, summer, autumn].map(|d| on("frostwolf", d, 0)), [0; 3]);
        assert_eq!(on("frostwolf", winter, 3), 0, "never in the dunes");
        // Each season has something of its own.
        assert!(on("hare", spring, 0) > on("hare", winter, 0));
        assert!(on("scuttler", summer, 3) > on("scuttler", winter, 3));
        assert!(on("boar", autumn, 0) >= on("boar", summer, 0) * 2);
        // A world without seasons is as it always was, and so is everything below the grass.
        for d in &db().creatures {
            let home = d.climates.first().copied().unwrap_or(0);
            assert_eq!(d.weight(None, home), d.weight, "{}", d.name);
            if !d.biomes.contains(&BiomeId::Surface) {
                assert!((0..24).all(|day| d.weight(Some(&Now::noon(7, day).0), 0) == d.weight), "{}", d.name);
            }
        }
        let lonely = db().creatures[creature("frostwolf") as usize].weight(None, 0);
        assert_eq!(lonely, 0, "without a winter nobody roams");
    }
}
