//! Generated names for worlds, places and people.
use super::rng::Rng;
use super::world::PlaceKind;

const KIN_A: &[&str] = &[
    "Bram", "Wren", "Odd", "Tam", "Pell", "Hob", "Isk", "Mar", "Fen", "Ull", "Dor", "Nim", "Sorr", "Ash",
    "Bel", "Cob", "Edda", "Gar", "Hesk", "Jun", "Lark", "Moss", "Nettle", "Orla", "Pip", "Quill", "Rue",
    "Sedge", "Thistle", "Yarrow",
];
const KIN_B: &[&str] =
    &["", "", "", "", "a", "in", "o", "wyn", "ric", "el", "kin", "da", "ley", "mund", "is", "ette"];
const EPITHET: &[&str] = &[
    "Ashfoot",
    "Bellweather",
    "Coalwhistle",
    "Deepwater",
    "Emberhand",
    "Fogle",
    "Gravelsong",
    "Hollowell",
    "Inkcap",
    "Lanternjaw",
    "Mudlark",
    "Oddstone",
    "Puddle",
    "Quickthimble",
    "Rootwise",
    "Stonesthrow",
    "Tallow",
    "Underhill",
    "Wick",
    "Yestermorrow",
];

pub fn kin(rng: &mut Rng) -> String {
    let a = *rng.pick(KIN_A);
    let mut b = *rng.pick(KIN_B);
    if a.ends_with(['a', 'e', 'o']) || a.len() > 4 {
        b = "";
    }
    format!("{a}{b} {}", rng.pick(EPITHET))
}

/// Family names of the surface clans, in `clans::CLANS` order.
const CLAN_NAMES: [&[&str]; 5] = [
    &["Rivetwell", "Anvilsong", "Tinbright", "Copperkettle", "Hammerhay", "Bellowsby"],
    &["Wickwhistle", "Glimmerfold", "Paperwing", "Candlemoss", "Lampwright", "Duskbloom"],
    &["Reedfoot", "Willowcast", "Mudwhistle", "Floatley", "Brookwhisker", "Ripplesby"],
    &["Larkspur", "Quillfeather", "Fletchmoor", "Swiftbow", "Highnest", "Arrowell"],
    &["Plumbline", "Cornerstone", "Mortarby", "Granitewell", "Trowelson", "Squareset"],
];

/// Someone born to one of the surface clans.
pub fn folk(clan: usize, rng: &mut Rng) -> String {
    let a = *rng.pick(KIN_A);
    let mut b = *rng.pick(KIN_B);
    if a.ends_with(['a', 'e', 'o']) || a.len() > 4 {
        b = "";
    }
    format!("{a}{b} {}", rng.pick(CLAN_NAMES[clan % CLAN_NAMES.len()]))
}

pub fn world(rng: &mut Rng) -> String {
    let a = rng.pick(&["Old", "Hollow", "High", "Deep", "Grey", "Low", "Far", "Singing", "Lost", "Broken"]);
    let b = rng.pick(&[
        "Cavar",
        "Tollen",
        "Murrow",
        "Harrow",
        "Bellmoor",
        "Skarn",
        "Undermere",
        "Dunmoll",
        "Corrow",
    ]);
    format!("{a} {b}")
}

pub fn place(kind: PlaceKind, rng: &mut Rng) -> String {
    let adj = *rng.pick(&[
        "Weeping",
        "Patient",
        "Crooked",
        "Humming",
        "Forgotten",
        "Gentle",
        "Hungry",
        "Last",
        "Golden",
        "Sunken",
        "Whispering",
        "Unfinished",
        "Listening",
        "Blue",
        "Kindly",
        "Breathless",
        "Seventh",
        "Laughing",
    ]);
    let noun = match kind {
        PlaceKind::Hearth => return "The Hearth".into(),
        PlaceKind::Heartbell => return "The Heartbell".into(),
        PlaceKind::Bell => *rng.pick(&["Belfry", "Toll", "Carillon", "Campanile"]),
        PlaceKind::Camp => *rng.pick(&["Camp", "Rest", "Bivouac", "Landing"]),
        PlaceKind::Vault => *rng.pick(&["Vault", "Larder", "Coffer", "Cellar"]),
        PlaceKind::Shrine => *rng.pick(&["Shrine", "Chapel", "Alcove", "Memory"]),
        PlaceKind::Lake => *rng.pick(&["Mere", "Lake", "Font", "Basin"]),
        PlaceKind::Gallery => *rng.pick(&["Gallery", "Cathedral", "Hall", "Choir"]),
        PlaceKind::Garden => *rng.pick(&["Garden", "Orchard", "Meadow", "Bower"]),
        PlaceKind::Hut => *rng.pick(&["Homestead", "Cottage", "Lodge", "Croft"]),
        PlaceKind::Hold => *rng.pick(&["Hold", "Steading", "Market", "Crossing"]),
        PlaceKind::Warren => *rng.pick(&["Snuffery", "Warren", "Wickhouse", "Darkhouse"]),
        PlaceKind::Bones => *rng.pick(&["Giant", "Ribs", "Sleeper", "Colossus"]),
    };
    format!("The {adj} {noun}")
}
