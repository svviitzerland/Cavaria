//! The colony's story: what happened, told in a line for the chronicle and the Kin's memories.
//!
//! `OldTale` and `Lost` are what saves from 0.1 and 0.2 still hold. Nothing reads them any more;
//! they stay so those saves load byte for byte (see docs/DECISIONS.md, "Renown, not songs").
use serde::{Deserialize, Serialize};

/// The mood of a line in the chronicle, for its colour. Saved by position in the chronicle, so
/// the order never changes.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Tone {
    Work,
    Fight,
    Loss,
    Home,
    Wonder,
    Mishap,
}
impl Tone {
    pub fn color(self) -> [u8; 3] {
        [[226, 158, 92], [232, 92, 84], [112, 138, 226], [255, 192, 88], [104, 222, 204], [202, 124, 232]]
            [self as usize]
    }
}

/// What happened. Saved inside old `OldTale`s by position, so the order never changes.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum Tale {
    Depth,
    Riches,
    GreatDig,
    Place,
    Rescue,
    Slain,
    Warden,
    Tide,
    Downed,
    Death,
    Fell,
    Feast,
    Friends,
    Home,
    Newcomer,
    Tumble,
    Swim,
    CaveIn,
    Bomb,
    BadMushroom,
    Listener,
    Seal,
    Quarrel,
    Memory,
    Quake,
    Craft,
    Raid,
}
impl Tale {
    pub fn tone(self) -> Tone {
        use Tale::{
            BadMushroom, Bomb, CaveIn, Craft, Death, Depth, Downed, Feast, Fell, Friends, GreatDig, Home,
            Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Seal, Slain, Swim, Tide,
            Tumble, Warden,
        };
        match self {
            Depth | Riches | GreatDig | Craft => Tone::Work,
            Slain | Warden | Tide | Rescue | Raid => Tone::Fight,
            Downed | Death | Fell | Quake => Tone::Loss,
            Feast | Friends | Home | Newcomer => Tone::Home,
            Place | Listener | Seal | Memory => Tone::Wonder,
            Tumble | Swim | CaveIn | Bomb | BadMushroom | Quarrel => Tone::Mishap,
        }
    }
    /// Whether it is big enough to tell everyone at once.
    pub fn big(self) -> bool {
        use Tale::{Death, Feast, Fell, Listener, Raid, Rescue, Seal, Tide, Warden};
        matches!(self, Rescue | Tide | Feast | Fell | Listener | Raid | Death | Warden | Seal)
    }
    pub fn title(self) -> &'static str {
        use Tale::{
            BadMushroom, Bomb, CaveIn, Craft, Death, Depth, Downed, Feast, Fell, Friends, GreatDig, Home,
            Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Seal, Slain, Swim, Tide,
            Tumble, Warden,
        };
        match self {
            Depth => "Deeper than before",
            Riches => "A rich vein",
            GreatDig => "The great dig",
            Place => "A place found",
            Rescue => "Pulled from the dark",
            Slain => "The beast brought down",
            Warden => "A Warden falls",
            Tide => "We held",
            Downed => "A near thing",
            Death => "One of us is gone",
            Fell => "A bad fall",
            Feast => "The feast",
            Friends => "Two at one fire",
            Home => "A roof and a bed",
            Newcomer => "A new face",
            Tumble => "A long way down",
            Swim => "An unplanned swim",
            CaveIn => "The ceiling came down",
            Bomb => "A loud idea",
            BadMushroom => "Not that mushroom",
            Listener => "It passed us by",
            Seal => "A seal breaks",
            Quarrel => "The quarrel",
            Memory => "An old memory",
            Quake => "The mountain shrugged",
            Craft => "Made by hand",
            Raid => "The Dimmers turned back",
        }
    }
    /// One line for the chronicle.
    pub fn line(self, w: &str, t: &str, p: &str, n: i32) -> String {
        use Tale::{
            BadMushroom, Bomb, CaveIn, Craft, Death, Depth, Downed, Feast, Fell, Friends, GreatDig, Home,
            Listener, Memory, Newcomer, Place, Quake, Quarrel, Raid, Rescue, Riches, Seal, Slain, Swim, Tide,
            Tumble, Warden,
        };
        match self {
            Depth => format!("{w} reached {n} fathoms."),
            Riches => format!("{w} struck {t}."),
            GreatDig => format!("{w} broke {n} stones without a pause."),
            Place => format!("{w} discovered {p}."),
            Rescue => format!("{w} saved {t}."),
            Slain => format!("{w} brought down a {t}."),
            Warden => format!("{w} defeated {t}."),
            Tide => format!("The Kin held out against the Hush, night {n}."),
            Downed => format!("{w} nearly died. Nearly."),
            Death => format!("{w} died. {t}"),
            Fell => format!("{w} fell. {t}"),
            Feast => format!("The Kin feasted. {w} danced."),
            Friends => format!("{w} and {t} {p}."),
            Home => format!("{w} has a bed of their own."),
            Newcomer => format!("{w} joined the Kin."),
            Tumble => format!("{w} fell a very long way."),
            Swim => format!("{w} went swimming, not on purpose."),
            CaveIn => format!("{w} made a noise and the ceiling came down."),
            Bomb => format!("{w} solved a problem with explosives."),
            BadMushroom => format!("{w} ate the wrong mushroom."),
            Listener => format!("{w} stood still while the Listener passed."),
            Seal => format!("The seal at {p} broke."),
            Quarrel => format!("{w} and {t} fell out {p}."),
            Memory => format!("{w} found an old memory in {p}."),
            Quake => format!("The mountain shook, day {n}."),
            Craft => format!("{w} made the first {t}."),
            Raid => format!("The Kin drove off the Dimmers, raid {n}."),
        }
    }
}

/// An event as saves from before 0.3 kept it. Read and ignored.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OldTale {
    pub id: u32,
    pub kind: Tale,
    pub who: String,
    pub what: String,
    pub place: String,
    pub n: i32,
    pub day: u32,
    pub weight: u32,
}

/// Something saves from before 0.3 kept beside those events, in this exact shape. Read and ignored.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lost {
    pub title: String,
    pub tone: Tone,
    pub power: u32,
    pub lines: Vec<[String; 2]>,
    pub refrain: [String; 2],
    pub seed: u64,
    pub by: String,
    pub bonus: String,
    pub day: u32,
    pub carried: bool,
}

/// "Bram Ashfoot" -> "Bram".
pub fn short(name: &str) -> &str {
    // Titles such as "The Warden" only make sense whole.
    if name.starts_with("The ") { name } else { name.split(' ').next().unwrap_or(name) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_tale_has_a_line_with_no_holes() {
        use Tale::*;
        for k in [
            Depth,
            Riches,
            GreatDig,
            Place,
            Rescue,
            Slain,
            Warden,
            Tide,
            Downed,
            Death,
            Fell,
            Feast,
            Friends,
            Home,
            Newcomer,
            Tumble,
            Swim,
            CaveIn,
            Bomb,
            BadMushroom,
            Listener,
            Seal,
            Quarrel,
            Memory,
            Quake,
            Craft,
            Raid,
        ] {
            let l = k.line("Wren", "a thing", "the Hall", 9);
            assert!(!l.contains('{') && !l.is_empty(), "{k:?}");
            assert!(!k.title().is_empty());
        }
    }
}
