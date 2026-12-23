//! One palette for every in-game panel: dark walnut wood, parchment text, hearth gold for what is
//! chosen or pressed, teal for the Kin and friends, and a muted red for danger. Panels take their
//! colours from here and their widgets from `Pen`, so a change of look is a change in one file.
pub type Rgb = [u8; 3];

/// Parchment: the main text colour.
pub const INK: Rgb = [242, 230, 206];
/// Labels and secondary text.
pub const DIM: Rgb = [172, 154, 132];
/// Hints, disabled text and empty slots.
pub const FAINT: Rgb = [116, 101, 86];
/// Hearth gold: titles, the chosen thing, primary buttons.
pub const GOLD: Rgb = [250, 200, 110];
/// Something to look out for.
pub const WARN: Rgb = [255, 190, 130];
pub const GOOD: Rgb = [160, 210, 122];
pub const BAD: Rgb = [226, 106, 88];
/// The Kin and other friendly people.
pub const TEAL: Rgb = [112, 206, 188];

/// The darkened world behind an open panel.
pub const VEIL: [u8; 4] = [12, 8, 6, 150];
/// Walnut: the panel body.
pub const PANEL: Rgb = [34, 26, 21];
/// A slightly lifted area inside a panel: a detail pane or a card.
pub const CARD: Rgb = [45, 35, 28];
/// List rows: resting, pointed at and chosen.
pub const ROW: Rgb = [42, 33, 26];
pub const ROW_HOT: Rgb = [58, 45, 34];
pub const ROW_SEL: Rgb = [80, 58, 36];
/// Sunken troughs: bars, fields, slots.
pub const WELL: Rgb = [21, 16, 13];
/// Thin dividers and resting borders.
pub const LINE: Rgb = [74, 58, 44];
/// The bronze rim of a panel, and its lit top edge.
pub const RIM: Rgb = [122, 88, 58];
pub const RIM_HI: Rgb = [178, 132, 86];
/// Outlines and text shadow.
pub const OUTLINE: Rgb = [12, 9, 7];
/// A raised button face, resting and pointed at.
pub const FACE: Rgb = [66, 51, 39];
pub const FACE_HOT: Rgb = [88, 66, 47];
/// A gold button face, and the dark text on it.
pub const FACE_GOLD: Rgb = [214, 156, 72];
pub const ON_GOLD: Rgb = [44, 28, 14];

pub const fn a(c: Rgb, alpha: u8) -> [u8; 4] {
    [c[0], c[1], c[2], alpha]
}
