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
    "Fairweather",
    "Coalwhistle",
    "Deepwater",
    "Emberhand",
    "Fogle",
    "Gravelsby",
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
    &["Rivetwell", "Anvilby", "Tinbright", "Copperkettle", "Hammerhay", "Bellowsby"],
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
    let a = rng.pick(&["Old", "Hollow", "High", "Deep", "Grey", "Low", "Far", "Silent", "Lost", "Broken"]);
    let b = rng.pick(&[
        "Cavar",
        "Tallen",
        "Murrow",
        "Harrow",
        "Fellmoor",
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
        "Hidden",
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
        PlaceKind::Hearth => return "The First Campfire".into(),
        PlaceKind::LastSeal => return "The Last Seal".into(),
        PlaceKind::Seal => *rng.pick(&["Seal", "Gate", "Lock", "Ward"]),
        PlaceKind::Camp => *rng.pick(&["Camp", "Rest", "Bivouac", "Landing"]),
        PlaceKind::Vault => *rng.pick(&["Vault", "Larder", "Coffer", "Cellar"]),
        PlaceKind::Shrine => *rng.pick(&["Shrine", "Chapel", "Alcove", "Memory"]),
        PlaceKind::Lake => *rng.pick(&["Mere", "Lake", "Font", "Basin"]),
        PlaceKind::Gallery => *rng.pick(&["Gallery", "Cathedral", "Hall", "Vault"]),
        PlaceKind::Garden => *rng.pick(&["Garden", "Orchard", "Meadow", "Bower"]),
        PlaceKind::Hut => *rng.pick(&["Homestead", "Cottage", "Lodge", "Croft"]),
        PlaceKind::Hold => *rng.pick(&["Hold", "Steading", "Market", "Crossing"]),
        PlaceKind::Warren => *rng.pick(&["Snuffery", "Warren", "Wickhouse", "Darkhouse"]),
        PlaceKind::Ruin => *rng.pick(&["House", "Priory", "Halls", "Manor"]),
        PlaceKind::Works => *rng.pick(&["Works", "Diggings", "Workings", "Pit"]),
        PlaceKind::Bridge => *rng.pick(&["Bridge", "Span", "Causeway", "Arches"]),
        PlaceKind::CallVault => *rng.pick(&["Ears", "Listeners", "Three Ears", "Hearkening"]),
        PlaceKind::LightVault => *rng.pick(&["Eyes", "Three Eyes", "Wicks", "Lamps"]),
        PlaceKind::Sleeper => *rng.pick(&["Bed", "Hoard", "Snore", "Den"]),
        PlaceKind::Tower => *rng.pick(&["Tower", "Watch", "Lookout", "Spire"]),
        PlaceKind::Loft => *rng.pick(&["Loft", "Perch", "Islet", "Stone"]),
        PlaceKind::Bones => *rng.pick(&["Giant", "Ribs", "Sleeper", "Colossus"]),
    };
    format!("The {adj} {noun}")
}
