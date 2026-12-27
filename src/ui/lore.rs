//! What the game knows about itself, in words: where things come from, what they are for, and who
//! lives where. Everything is worked out from the data files, so it never drifts from the rules.
use super::lang::{COUNT, Lang};
use crate::sim::db::{BiomeId, ItemId, ItemKind, Station, Tool, biome_def, db, item, item_def, tile_def};
use crate::sim::world::PlaceKind;
use std::sync::OnceLock;

/// Recipe and pack filters, in the order shown.
pub const CATS: [&str; 12] = [
    "All",
    "Tools",
    "Weapons",
    "Armour",
    "Building",
    "Furniture",
    "Light",
    "Food",
    "Charms",
    "Stations",
    "Fishing",
    "Materials",
];

/// Which filter an item belongs to.
pub fn category(id: ItemId) -> usize {
    use crate::sim::db::tile;
    let d = item_def(id);
    if let Some(t) = d.tile {
        if matches!(t, tile::WORKBENCH | tile::FORGE | tile::KITCHEN | tile::LOOM | tile::WAYSTONE) {
            return 9;
        }
        let l = tile_def(t).light;
        if l[0] + l[1] + l[2] > 0.3 {
            return 6;
        }
    }
    match &d.kind {
        ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. } => 1,
        ItemKind::Blade { .. }
        | ItemKind::Bow { .. }
        | ItemKind::Horn { .. }
        | ItemKind::Ammo
        | ItemKind::Throw(_) => 2,
        ItemKind::Garb(_) | ItemKind::Clothes { .. } => 3,
        ItemKind::Block(_) => 4,
        ItemKind::Place(_) => {
            let t = d.tile.map(tile_def);
            // Things you climb or walk through are building parts; the rest is furnishing.
            if t.is_some_and(|t| t.climb || t.platform || t.solid) || id == item::DOOR || id == item::THORNS {
                4
            } else {
                5
            }
        }
        ItemKind::Food { .. } => 7,
        ItemKind::Charm(c) if *c == crate::sim::db::Charm::Angler => 10,
        ItemKind::Charm(_) => 8,
        ItemKind::Rod(_) | ItemKind::Use(_) => 10,
        ItemKind::Auger => 1,
        ItemKind::Material => 11,
    }
}

pub fn climate_name(c: u8) -> &'static str {
    crate::sim::clime::land_name(c)
}

fn station_name(lang: Lang, s: Station) -> String {
    match s {
        Station::Hand => lang.tr("by hand").into(),
        s => lang.fill("at the {thing}", &[("thing", &lang.tr(s.label()))]),
    }
}

/// "4 Planks + 2 Wood".
pub fn needs_text(lang: Lang, needs: &[(ItemId, u32)]) -> String {
    needs.iter().map(|(i, n)| format!("{n} {}", lang.tr(&item_def(*i).label))).collect::<Vec<_>>().join(" + ")
}

/// How a tool class is described in a sentence.
pub fn tool_words(t: Tool) -> &'static str {
    match t {
        Tool::Hand => "bare hands",
        Tool::Pick => "a pick",
        Tool::Axe => "an axe",
        Tool::Shovel => "a shovel",
    }
}

/// Where the biomes that hold an ore lie.
fn ore_homes(t: u8) -> Vec<&'static str> {
    db().biomes.iter().filter(|b| b.ore_ids.iter().any(|o| o.0 == t)).map(|b| b.label.as_str()).collect()
}

fn build_sources(lang: Lang, id: ItemId) -> Vec<String> {
    use crate::sim::db::item::{
        BARLEY, BOW_LARK, BURBOT, CHARM_LARK, CHARM_PLAIT, CHARM_REED, CRATE, EMBERLING, FALCHION_BRASS,
        GLOWFIN, MUDCAT, OLD_BOOT, OLD_MAP, PAPERLAMP, RIME_PIKE, SMELT, TROUT,
    };
    let d = db();
    let mut out = vec![];
    let own = d.recipes.iter().any(|r| r.out == id);
    // Dug, chopped or picked.
    let mut tiles: Vec<(usize, &crate::sim::db::TileDef)> = d
        .tiles
        .iter()
        .enumerate()
        .filter(|(t, def)| {
            def.item == Some(id) && def.hard >= 0.0 && !(own && item_def(id).tile == Some(*t as u8))
        })
        .collect();
    if tiles.iter().any(|t| !t.1.frail) {
        tiles.retain(|t| !t.1.frail);
    }
    for (t, def) in tiles.into_iter().take(3) {
        let how = if crate::sim::ice::is_ice(t as u8) {
            "with anything at all, each at its own pace".to_string()
        } else if def.tool == Tool::Hand {
            "by hand, or with anything".to_string()
        } else if def.power(None).1 {
            lang.fill("{tool} is fastest. Bare hands work, slowly", &[("tool", &tool_words(def.tool))])
        } else if def.tier > 0 {
            lang.fill("needs {tool} of tier {tier}+", &[("tool", &tool_words(def.tool)), ("tier", &def.tier)])
        } else {
            lang.fill("needs {tool}", &[("tool", &tool_words(def.tool))])
        };
        let mut s = format!("{}: {}", lang.tr(&def.label), lang.tr(&how));
        if def.ore {
            let homes = ore_homes(t as u8);
            if !homes.is_empty() {
                s += ". ";
                s += &lang.fill("Found in {lands}", &[("lands", &homes.join(", "))]);
            }
        }
        out.push(s);
    }
    // Dropped by creatures.
    let mobs: Vec<String> = d
        .creatures
        .iter()
        .filter(|c| c.drop_ids.iter().any(|x| x.0 == id))
        .map(|c| c.label.clone())
        .take(4)
        .collect();
    if !mobs.is_empty() {
        out.push(lang.fill("Dropped by {beasts}", &[("beasts", &mobs.join(", "))]));
    }
    // Made.
    if let Some(r) = d.recipes.iter().find(|r| r.out == id) {
        out.push(lang.fill(
            "Made {at}: {needs}",
            &[("at", &station_name(lang, r.at)), ("needs", &(needs_text(lang, &r.needs)))],
        ));
    }
    // Everything else comes from places the data does not describe.
    let extra = match id {
        BARLEY => Some("Harvest ripe barley. Plant seeds on Farm Soil near home. Outside it rests in winter"),
        TROUT | MUDCAT | GLOWFIN | OLD_BOOT | CRATE | OLD_MAP => {
            Some("Caught with a fishing rod: hold it and click on water")
        }
        SMELT => Some("Caught through a hole in the ice, near the bank by day"),
        BURBOT => Some("Caught through a hole in the ice, over deep water at night"),
        RIME_PIKE => Some("Caught through a hole in the ice, far from the bank at dawn or dusk"),
        EMBERLING => Some("Caught in lava with an Emberglass Rod"),
        FALCHION_BRASS | BOW_LARK | CHARM_REED | CHARM_PLAIT | CHARM_LARK | PAPERLAMP => {
            Some("Traded from another clan at their Hold")
        }
        _ => None,
    };
    if let Some(e) = extra {
        out.push(e.into());
    }
    if out.is_empty() {
        out.push("Found in chests, vaults and old places underground".into());
    }
    out
}

/// Every way to get an item, as short sentences.
pub fn sources(lang: Lang, id: ItemId) -> &'static [String] {
    static ALL: [OnceLock<Vec<Vec<String>>>; COUNT] = [const { OnceLock::new() }; COUNT];
    let all = ALL[lang.index()]
        .get_or_init(|| (0..db().items.len()).map(|i| build_sources(lang, i as ItemId)).collect());
    &all[id as usize]
}

/// The first, most useful way to get an item.
pub fn first_source(lang: Lang, id: ItemId) -> &'static str {
    sources(lang, id).first().map_or("", |s| s.as_str())
}

/// Recipes that use an item.
pub fn uses(id: ItemId) -> Vec<ItemId> {
    let mut v: Vec<ItemId> =
        db().recipes.iter().filter(|r| r.needs.iter().any(|n| n.0 == id)).map(|r| r.out).collect();
    v.dedup();
    v
}

/// What a tool is for, which materials it breaks well and which slowly.
pub fn tool_lines(lang: Lang, t: Tool, tier: u8) -> [String; 2] {
    let well = |want: Tool| -> String {
        let mut names: Vec<&str> = db()
            .tiles
            .iter()
            // Natural ground only: built things are listed elsewhere.
            .filter(|d| d.tool == want && d.hard > 0.3 && !d.frail && d.tier <= tier)
            .filter(|d| d.item.is_none_or(|i| !db().recipes.iter().any(|r| r.out == i)))
            .map(|d| d.label.as_str())
            .collect();
        names.dedup();
        names.truncate(4);
        names.join(", ")
    };
    match t {
        Tool::Pick => [
            lang.fill("For stone and ore: {things}", &[("things", &(well(Tool::Pick)))]),
            "Slow on earth. Poor on wood. Right-click digs background walls.".into(),
        ],
        Tool::Axe => [
            lang.fill("For trees and wooden things: {things}", &[("things", &(well(Tool::Axe)))]),
            "Slow on earth and sand. Useless on stone and ore.".into(),
        ],
        Tool::Shovel => [
            lang.fill("For earth, sand, snow and rubble: {things}", &[("things", &(well(Tool::Shovel)))]),
            "Slow on wood. Useless on stone and ore.".into(),
        ],
        Tool::Hand => [String::new(), String::new()],
    }
}

/// The first material a tool is too weak for.
pub fn too_weak_for(lang: Lang, t: Tool, tier: u8) -> Option<String> {
    let next =
        db().tiles.iter().filter(|d| d.tool == t && d.tier > tier && d.hard >= 0.0).map(|d| d.tier).min()?;
    let names: Vec<&str> = db()
        .tiles
        .iter()
        .filter(|d| d.tool == t && d.tier == next)
        .map(|d| d.label.as_str())
        .take(2)
        .collect();
    Some(lang.fill("Too weak for {things} (tier {next})", &[("things", &names.join(", ")), ("next", &next)]))
}

pub fn biome_names(b: &[BiomeId]) -> String {
    b.iter().map(|b| biome_def(*b).label.as_str()).collect::<Vec<_>>().join(", ")
}

/// What a kind of place is, for the map and the Almanac.
pub fn place_text(k: PlaceKind) -> (&'static str, &'static str) {
    match k {
        PlaceKind::Hearth => (
            "First campfire",
            "Where the colony began. The Stores can be reached here, and Kin with no home yet sleep around it.",
        ),
        PlaceKind::Seal => (
            "Seal shrine",
            "An old shrine on a seal of stillstone. Set the layer's key in it and hold it against the Hush. Then the seal breaks and the layer below opens.",
        ),
        PlaceKind::LastSeal => {
            ("Last seal", "The shrine at the foot of the Hush. Break this seal and the Below opens.")
        }
        PlaceKind::Camp => ("Camp", "Someone camped here once. Look for a chest."),
        PlaceKind::Vault => ("Vault", "A sealed room with good things inside, often guarded."),
        PlaceKind::Shrine => ("Shrine", "A quiet place. Rest here."),
        PlaceKind::Lake => ("Lake", "Deep water: fish, and hold your breath."),
        PlaceKind::Gallery => ("Gallery", "A great open cavern with echoes and ore."),
        PlaceKind::Garden => ("Garden", "Underground growing things: mushrooms, glowcaps, berries."),
        PlaceKind::Bones => ("Bones", "Something big died here. Bone and old loot."),
        PlaceKind::Hut => ("Hut", "An empty house on the surface. Free shelter, sometimes supplies."),
        PlaceKind::Warren => ("Dimmer Warren", "Where the Dimmers live. Empty one and fewer raiders come."),
        PlaceKind::Hold => ("Hold", "A village of another clan. Trade with them, and they may help."),
        PlaceKind::Ruin => (
            "Ruin",
            "Three floors of a fallen house, with ladders between. There is a chest at the top and one at the bottom.",
        ),
        PlaceKind::Works => (
            "Old works",
            "A mine nobody works now. Its carts are full, and the lift can be mended with rope, planks and copper.",
        ),
        PlaceKind::Bridge => (
            "Buried bridge",
            "A stone bridge over a great hollow. The watch house in the middle is a safe place to rest.",
        ),
        PlaceKind::CallVault => (
            "Listening vault",
            "Barred. Three stones around it listen. Call near each one and the bars open.",
        ),
        PlaceKind::LightVault => (
            "Blind vault",
            "Barred. Three stones around it are dark. Set a torch beside each one and the bars open.",
        ),
        PlaceKind::Sleeper => (
            "Sleeper's hollow",
            "Something huge sleeps on its hoard. It wakes at noise. Tread and dig softly, or be ready.",
        ),
        PlaceKind::Tower => {
            ("Watchtower", "Climb it and use the spyglass. The land around goes on your map.")
        }
        PlaceKind::Loft => (
            "Floating stone",
            "High over the hills. Build up to it. Skybloom and cloudstone are found nowhere else.",
        ),
    }
}

pub const PLACE_KINDS: [PlaceKind; 21] = [
    PlaceKind::Hearth,
    PlaceKind::Seal,
    PlaceKind::LastSeal,
    PlaceKind::Hold,
    PlaceKind::Warren,
    PlaceKind::Hut,
    PlaceKind::Camp,
    PlaceKind::Vault,
    PlaceKind::Shrine,
    PlaceKind::Lake,
    PlaceKind::Gallery,
    PlaceKind::Garden,
    PlaceKind::Bones,
    PlaceKind::Ruin,
    PlaceKind::Works,
    PlaceKind::Bridge,
    PlaceKind::CallVault,
    PlaceKind::LightVault,
    PlaceKind::Sleeper,
    PlaceKind::Tower,
    PlaceKind::Loft,
];

/// Colour of a place's map icon.
pub fn place_color(k: PlaceKind) -> [u8; 3] {
    match k {
        PlaceKind::Hearth => [255, 170, 80],
        PlaceKind::Seal | PlaceKind::LastSeal => [255, 208, 120],
        PlaceKind::Hold => [166, 224, 140],
        PlaceKind::Warren => [240, 112, 100],
        PlaceKind::Hut => [214, 180, 140],
        PlaceKind::Lake => [110, 170, 240],
        PlaceKind::Vault | PlaceKind::Camp => [230, 200, 120],
        PlaceKind::Sleeper => [255, 150, 110],
        PlaceKind::Tower | PlaceKind::Loft => [176, 214, 255],
        PlaceKind::Works | PlaceKind::Ruin | PlaceKind::Bridge => [206, 176, 150],
        _ => [128, 226, 212],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_says_where_it_comes_from() {
        for i in 0..db().items.len() {
            assert!(!sources(Lang::ENGLISH, i as ItemId).is_empty(), "{}", item_def(i as ItemId).name);
        }
        assert!(
            sources(Lang::ENGLISH, item::WOOD).iter().any(|s| s.contains("Tree")),
            "{:?}",
            sources(Lang::ENGLISH, item::WOOD)
        );
        assert!(sources(Lang::ENGLISH, item::PLANKS).iter().any(|s| s.contains("Wood")));
        assert!(sources(Lang::ENGLISH, item::COPPER_ORE).iter().any(|s| s.contains("pick")));
    }
}
