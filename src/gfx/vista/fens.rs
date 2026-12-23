//! The plan of a stretch of fens. Dice set by the seed of the world and the stretch draw it before anything is painted: open water or reeds, a
//! drowned wood or a bog, what stands at the end of it, how thick the mist lies. One thing leads and stands off the middle,
//! nothing comes at even steps, and there is room to rest the eye.

use super::base::{Rgb, lerp, mix, rgb};
use super::brush::Canvas;
use super::fell::{Lay, Scarp};
use super::mire::{self, Damp, Isle, Mire};
use super::plants::Plant;
use super::relief::{Hill, Mass, Range, Wear};
use super::strew::{Placed, Strewn, Woods};
use super::tree::Dice;
use super::water::{Bank, Pool, Stream, Veil, Water};
use super::{FOOT, W};
use super::{Place, Stand};

/// What kind of fen it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Open water with islands in it.
    Mere,
    /// A wood that has drowned: bare trunks stand in the water.
    Drowned,
    /// Reeds to the end of the land, with channels between them.
    Reeds,
    /// Alders on their roots, one behind the other.
    Alders,
    /// A raised bog: moss in green and red, small pools, dwarf pines, low hills far away.
    Bog,
    /// A slow river that widens, with willows on its banks.
    River,
    /// Wet meadows between two wooded ridges, with mist from one to the other.
    Vale,
}
use View::{Alders, Bog, Drowned, Mere, Reeds, River, Vale};

impl View {
    pub const ALL: [Self; 7] = [Mere, Alders, Reeds, Vale, Drowned, Bog, River];
    /// No two stretches of a world side by side have the same one, and over seven stretches each comes up once.
    pub fn of(place: Place) -> Self {
        let mut dice = Dice::new(Place { stretch: 0, ..place }.salt() ^ 0x3D4D_51CB);
        let (first, step) = ((dice.roll() * 7.0) as i64, 1 + (dice.roll() * 6.0) as i64);
        Self::ALL[(first + i64::from(place.stretch) * step).rem_euclid(7) as usize]
    }
}

/// What all layers of a stretch have in common.
struct Look {
    view: View,
    coat: Damp,
    /// How thick the mist lies, how much of the moss has turned, how much of the water carries lilies.
    misty: f32,
    turned: f32,
    lilies: f32,
    /// How much grows here: from 0, hardly a tree, to 1, a wood.
    full: f32,
    /// The tree that leads, what stands here dead, and how large the waters are compared with others of this kind.
    lead: Plant,
    dead: Plant,
    broad: f32,
    salt: u32,
}
impl Look {
    fn new(place: Place) -> Self {
        let salt = place.salt();
        let mut dice = Dice::new(salt ^ 0x77);
        let pick = |dice: &mut Dice, of: &[Rgb]| of[(dice.roll() * of.len() as f32) as usize % of.len()];
        // Bog water is brown, that of a mere takes the blue of the sky, and in some fens small weeds colour it green.
        let dark = pick(&mut dice, &[rgb(46, 44, 36), rgb(40, 52, 52), rgb(52, 58, 40)]);
        let near =
            mix(pick(&mut dice, &[rgb(112, 132, 144), rgb(96, 126, 142), rgb(122, 134, 120)]), dark, 0.10);
        let water = Water { sky: [rgb(182, 196, 202), near], dark, wind: dice.from(0.1, 0.5), surf: 0.0 };
        let coat = Damp {
            reed: pick(
                &mut dice,
                &[rgb(120, 130, 64), rgb(142, 142, 70), rgb(108, 124, 74), rgb(138, 128, 66)],
            ),
            straw: mix(rgb(190, 168, 118), rgb(170, 138, 96), dice.roll()),
            sedge: mix(rgb(120, 138, 66), rgb(146, 142, 78), dice.roll()),
            moss: mix(rgb(122, 134, 58), rgb(98, 120, 62), dice.roll()),
            red: pick(&mut dice, &[rgb(134, 68, 52), rgb(144, 92, 56), rgb(118, 62, 62)]),
            water,
            wind: if dice.roll() < 0.5 { -1.0 } else { 1.0 },
        };
        let view = View::of(place);
        let leaders = match view {
            River => [Plant::Willow, Plant::Willow, Plant::Alder, Plant::Birch],
            Vale => [Plant::Birch, Plant::Alder, Plant::Willow, Plant::Pine],
            Bog => [Plant::BogPine, Plant::BogPine, Plant::Birch, Plant::BogPine],
            Mere => [Plant::Alder, Plant::Willow, Plant::Birch, Plant::Pine],
            _ => [Plant::Willow, Plant::Alder, Plant::Birch, Plant::Willow],
        };
        let lead = leaders[(dice.roll() * 4.0) as usize % 4];
        let dead = if dice.roll() < 0.5 { Plant::DeadBirch } else { Plant::Snag };
        Self {
            view,
            coat,
            misty: dice.from(0.8, 1.6),
            turned: dice.from(-0.9, 0.9),
            lilies: dice.from(0.0, 0.6),
            full: dice.roll(),
            lead,
            dead,
            broad: dice.from(0.7, 1.6),
            salt,
        }
    }
    fn dice(&self, part: u32) -> Dice {
        Dice::new(self.salt ^ part.wrapping_mul(0x9E37_79B9))
    }
    /// Plain level land of a layer, for its painter to fill.
    fn land(&self, part: u32, deep: usize, rise: f32) -> Mire {
        Mire {
            lay: Lay::Hills(Vec::new(), 0.0, 0),
            scarps: Vec::new(),
            bare: 1e9,
            white: 1e9,
            deep,
            rise,
            wet: 0.0,
            wide: 300.0,
            pools: Vec::new(),
            streams: Vec::new(),
            isles: Vec::new(),
            reeds: (0.0, 0.0),
            belt: (10.0, 4.0),
            reedy: 0.2,
            tuft: (0.0, 0.0),
            mossy: -0.4,
            turned: self.turned,
            cotton: 0.0,
            woods: None,
            strewn: Vec::new(),
            placed: Vec::new(),
            lilies: (0.0, 0.0, 0.0),
            banks: Vec::new(),
            veils: Vec::new(),
            still: 0.0,
            coat: self.coat,
            seed: self.salt.wrapping_add(part * 20 + 5),
        }
    }
    fn bank(&self, z: f32, high: f32, much: f32) -> Bank {
        Bank(z, high, (much * self.misty).min(0.92))
    }
    /// Wisps of mist one above the other, the furthest first: how far back, how high they lie, how thick and how dense they are.
    fn veils(&self, dice: &mut Dice, z: (f32, f32), top: (f32, f32), thick: f32, much: f32) -> Vec<Veil> {
        let many = (self.misty * 2.4 + 0.6) as i32;
        (0..many)
            .map(|k| {
                let k = (k as f32 + dice.from(0.2, 0.8)) / many as f32;
                Veil(
                    lerp(z.1, z.0, k),
                    lerp(top.1, top.0, k),
                    thick * dice.from(0.7, 1.4),
                    (much * self.misty * dice.from(0.6, 1.1)).min(0.9),
                )
            })
            .collect()
    }
}

/// How the strips stand. Wet air takes far things sooner than on dry land.
pub fn stand(layer: usize) -> Stand {
    Stand {
        pace: [0.02, 0.045, 0.10, 0.24, 0.48][layer],
        foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
        haze: [0.54, 0.40, 0.25, 0.13, 0.06][layer],
    }
}
pub fn paint(place: Place, layer: usize) -> Canvas {
    let look = Look::new(place);
    let mut dice = look.dice(layer as u32 + 1);
    mire::paint(&match layer {
        0 => far(&look, &mut dice),
        1 => rim(&look, &mut dice),
        2 => middle(&look, &mut dice),
        3 => broad(&look, &mut dice),
        _ => near(&look, &mut dice),
    })
}

/// Three places round the strip at uneven steps, so that something stands in every view.
fn thirds(dice: &mut Dice) -> [f32; 3] {
    let from = dice.from(0.0, W as f32);
    [0.0, 1.0, 2.0].map(|k| (from + (k + dice.from(-0.17, 0.17)) * W as f32 / 3.0).rem_euclid(W as f32))
}
/// Low hills at uneven steps. The first one leads.
fn rounds(dice: &mut Dice, wide: (f32, f32), high: (f32, f32)) -> Vec<Hill> {
    let (mut x, mut all) = (dice.from(0.0, W as f32), Vec::new());
    let end = x + W as f32;
    while x < end - wide.0 * 0.6 {
        let (west, east) = (dice.from(wide.0, wide.1) * 0.5, dice.from(wide.0, wide.1) * 0.5);
        let tall = if all.is_empty() { high.1 } else { lerp(high.0, high.1 * 0.86, dice.roll()) };
        all.push(Hill(x % W as f32, west, east, dice.from(0.62, 0.84), dice.from(0.40, 0.58), tall));
        x += (west + east) * dice.from(0.45, 0.95);
    }
    all
}

/// What stands at the end of the land. It is drawn apart from what kind of fen it is, though not each goes with each.
#[derive(Clone, Copy, PartialEq)]
enum End {
    /// Nothing but a thin line of woods.
    Level,
    /// Low hills.
    Low,
    /// Wooded mountains with spurs and valleys.
    High,
    /// A long wooded edge with an even top that breaks off on one side.
    Edge,
    /// Bare mountains far beyond the mist.
    Peaks,
}
impl End {
    fn of(view: View, dice: &mut Dice) -> Self {
        use End::{Edge, High, Level, Low, Peaks};
        let all = match view {
            Vale => [High, High, Peaks, High, Edge, Low],
            Bog => [Low, Edge, Peaks, Peaks, High, Low],
            Alders => [Low, Level, High, Edge, Low, Peaks],
            Reeds => [Level, Peaks, Low, Edge, High, Low],
            _ => [Level, Low, Edge, Peaks, High, Low],
        };
        all[(dice.roll() * 6.0) as usize % 6]
    }
}
/// Mountains, one of them higher than the others. `round` is 0 for sharp crests and 1 for old backs.
fn range(look: &Look, dice: &mut Dice, part: u32, deep: usize, (high, round): (f32, f32)) -> Lay {
    let mut masses = Vec::new();
    for (k, x) in thirds(dice).into_iter().enumerate() {
        let (wide, tall) = if k == 0 {
            (dice.from(220.0, 400.0), 1.0)
        } else {
            (dice.from(160.0, 340.0), dice.from(0.30, 0.74))
        };
        masses.push(Mass(x, dice.from(0.52, 0.66), wide, 0.50, tall));
        // A shoulder on one side, and no two alike.
        masses.push(Mass(
            (x + dice.swing() * wide * 1.5).rem_euclid(W as f32),
            dice.from(0.36, 0.60),
            wide * dice.from(0.5, 0.9),
            0.40,
            tall * dice.from(0.3, 0.7),
        ));
    }
    let water = Wear { bite: 0.075, spring: 9.0, steep: lerp(1.0, 3.0, round) };
    Lay::Range(Range {
        masses,
        deep,
        ages: 26,
        water,
        high,
        round,
        seed: look.salt.wrapping_add(part * 20 + 25),
    })
}
/// Long edges with an even top at three places round the strip.
fn edges(look: &Look, dice: &mut Dice, high: f32, z: (f32, f32)) -> Vec<Scarp> {
    let mut all = Vec::new();
    for (k, x) in thirds(dice).into_iter().enumerate() {
        if k == 0 || dice.roll() < 0.65 {
            let high = if k == 0 { high } else { high * dice.from(0.35, 0.75) };
            all.push(Scarp {
                x,
                long: high * dice.from(8.0, 15.0),
                side: look.coat.wind,
                high,
                wall: dice.from(0.30, 0.55),
                z: dice.from(z.0, z.1),
            });
        }
    }
    all
}

/// The end of the land: strip 0.
fn far(look: &Look, dice: &mut Dice) -> Mire {
    let end = End::of(look.view, dice);
    let mut m = Mire {
        banks: vec![look.bank(30.0, 10.0, 0.62)],
        ..look.land(1, 200, if end == End::Level { 0.05 } else { 0.10 })
    };
    // How high it stands, compared with others of its form.
    let high = dice.roll();
    match end {
        End::Level => {
            m.lay = Lay::Hills(rounds(dice, (400.0, 900.0), (2.0, lerp(6.0, 18.0, high))), 3.0, 5);
        }
        End::Low => {
            m.lay = Lay::Hills(rounds(dice, (240.0, 620.0), (8.0, lerp(24.0, 54.0, high))), 3.0, 7);
        }
        End::High => m.lay = range(look, dice, 1, 200, (lerp(60.0, 106.0, high), 0.9)),
        End::Edge => {
            m.lay = Lay::Hills(rounds(dice, (300.0, 800.0), (3.0, 14.0)), 3.0, 5);
            m.scarps = edges(look, dice, lerp(30.0, 76.0, high), (70.0, 120.0));
        }
        End::Peaks => {
            let high = lerp(74.0, 124.0, high);
            m.lay = range(look, dice, 1, 200, (high, 0.25));
            m.bare = high * dice.from(0.30, 0.55);
            m.white = if dice.roll() < 0.5 { high * dice.from(0.62, 0.80) } else { 1e9 };
        }
    }
    let (what, share) = if matches!(end, End::High | End::Peaks) {
        (Plant::Pine, 0.95)
    } else {
        (Plant::Alder, dice.from(0.6, 1.0))
    };
    m.woods = Some(Woods { what, tall: (2.6, 3.8), share });
    m.veils = look.veils(dice, (40.0, 120.0), (9.0, 34.0), 5.0, 0.68);
    m
}

/// The far shore: strip 1.
fn rim(look: &Look, dice: &mut Dice) -> Mire {
    let (high, tall, share) = match look.view {
        Mere => ((0.5, dice.from(3.0, 16.0)), (7.0, dice.from(12.0, 22.0)), dice.from(0.30, 0.70)),
        Drowned => ((0.5, dice.from(2.0, 12.0)), (11.0, dice.from(15.0, 25.0)), dice.from(0.50, 0.90)),
        Reeds => ((0.5, dice.from(2.0, 14.0)), (6.0, dice.from(10.0, 20.0)), dice.from(0.06, 0.50)),
        Alders => ((1.0, dice.from(3.0, 14.0)), (18.0, 30.0), 0.95),
        Bog => ((3.0, dice.from(9.0, 30.0)), (3.0, 6.0), dice.from(0.20, 0.60)),
        River => ((0.5, dice.from(4.0, 18.0)), (10.0, dice.from(16.0, 23.0)), dice.from(0.30, 0.70)),
        Vale => ((18.0, dice.from(34.0, 66.0)), (3.4, 6.0), 0.95),
    };
    let what = if matches!(look.view, River | Reeds) {
        Plant::Willow
    } else if matches!(look.view, Vale | Bog) {
        Plant::Pine
    } else {
        Plant::Alder
    };
    let wet = if matches!(look.view, Mere | Reeds | River) { 0.46 } else { 0.30 };
    let lay = if look.view == Vale {
        range(look, dice, 2, 208, (high.1, 0.95))
    } else {
        Lay::Hills(rounds(dice, (260.0, 640.0), high), 2.0, 10)
    };
    Mire {
        lay,
        veils: look.veils(dice, (30.0, 130.0), (6.0, 20.0), 4.5, 0.50),
        wet,
        wide: 420.0,
        reeds: (1.8, 3.2),
        woods: Some(Woods { what, tall, share }),
        banks: vec![look.bank(24.0, 8.0, 0.50), look.bank(110.0, 13.0, 0.62)],
        ..look.land(2, 208, 0.122)
    }
}

fn strewn(what: Plant, gap: (f32, f32), tall: (f32, f32), share: f32) -> Strewn {
    let shore = match what {
        Plant::Snag | Plant::Dead | Plant::DeadBirch => (-14.0, 1e9),
        Plant::Alder => (-34.0, 7.0),
        Plant::Willow => (-30.0, 1.0),
        _ => (-1e9, -3.0),
    };
    Strewn { what, gap, tall, share, shore }
}

/// The country on the other side: strip 2.
fn middle(look: &Look, dice: &mut Dice) -> Mire {
    let mut m = Mire {
        lay: Lay::Hills(rounds(dice, (200.0, 520.0), (0.5, 4.0)), 1.0, 5),
        reeds: (3.6, 7.6),
        belt: (9.0, 4.0),
        tuft: (1.8, 3.6),
        banks: vec![look.bank(24.0, 7.0, 0.32), look.bank(88.0, 11.0, 0.56)],
        veils: look.veils(dice, (30.0, 120.0), (5.0, 17.0), 4.0, 0.46),
        ..look.land(3, 170, 0.34)
    };
    let full = look.full;
    let alder = |share: f32| strewn(Plant::Alder, (7.0, 15.0), (9.0, 21.0), share);
    let lead = |share: f32| strewn(look.lead, (10.0, 21.0), (10.0, 25.0), share);
    let willow = |share: f32| strewn(Plant::Willow, (12.0, 24.0), (8.0, 17.0), share);
    let snag = |share: f32| strewn(look.dead, (8.0, 19.0), (9.0, 24.0), share);
    match look.view {
        Mere => {
            (m.wet, m.wide, m.reedy, m.strewn) =
                (0.74, 520.0, 0.3, vec![alder(lerp(-0.10, 0.10, full)), willow(0.0)]);
            m.isles = isles(look, dice, (70.0, 130.0), (30.0, 130.0), 16.0, (18.0, 34.0));
        }
        Drowned => {
            (m.wet, m.wide, m.reedy, m.strewn) =
                (0.66, 420.0, -0.2, vec![snag(lerp(0.34, 1.0, full)), alder(-0.02)]);
        }
        Reeds => {
            (m.wet, m.wide, m.reedy, m.belt, m.strewn) =
                (0.50, 360.0, 0.9, (70.0, 5.0), vec![lead(lerp(-0.16, 0.14, full))]);
            m.streams = vec![river(dice, 170.0, (6.0, 18.0), loops(3.0), (60.0, 24.0))];
        }
        Alders => {
            (m.wet, m.wide, m.strewn) =
                (0.40, 260.0, vec![strewn(Plant::Alder, (8.0, 17.0), (17.0, 38.0), 0.62)]);
        }
        Bog => {
            (m.wet, m.wide, m.reedy, m.mossy, m.cotton) =
                (lerp(0.18, 0.42, dice.roll()), 150.0 * look.broad, -0.6, 0.9, dice.from(0.0, 0.4));
            m.strewn =
                vec![strewn(look.lead, (8.0, 18.0), (6.0, lerp(12.0, 20.0, full)), lerp(-0.15, 0.62, full))];
        }
        River => {
            (m.wet, m.wide, m.reedy, m.strewn) = (
                0.08,
                300.0,
                0.2,
                vec![strewn(look.lead, (13.0, 26.0), (13.0, 28.0), lerp(0.10, 0.46, full)), alder(0.02)],
            );
            m.streams = vec![river(dice, 170.0, (4.0, 16.0), loops(2.6), (80.0, 26.0))];
        }
        Vale => {
            (m.wet, m.wide, m.reedy, m.strewn) =
                (0.34, 340.0, 0.0, vec![lead(lerp(0.0, 0.40, full)), alder(0.06)]);
        }
    }
    m
}
/// How many bends a river makes, for one that makes about `n` of them.
fn loops(n: f32) -> (f32, f32) {
    (n * 0.8, n * 1.25)
}
/// A river from the end of a layer to its front edge.
fn river(dice: &mut Dice, deep: f32, wide: (f32, f32), loops: (f32, f32), swing: (f32, f32)) -> Stream {
    let side = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
    let x = dice.from(0.0, W as f32);
    let span = dice.from(1100.0, 1500.0) * side;
    Stream::bends(
        (x, deep + 8.0),
        (x + span, -14.0),
        dice.from(loops.0, loops.1),
        (swing.0 * dice.from(0.7, 1.2), swing.1 * dice.from(0.7, 1.1)),
        wide,
        dice.from(0.0, 6.0),
    )
}

/// Wooded islands at three places round the strip, and small ones between them where much grows. The first one leads.
fn isles(
    look: &Look,
    dice: &mut Dice,
    z: (f32, f32),
    wide: (f32, f32),
    deep: f32,
    tall: (f32, f32),
) -> Vec<Isle> {
    let mut at = thirds(dice).to_vec();
    if look.full > 0.5 {
        at.extend(thirds(dice));
    }
    let one = |(k, x): (usize, f32)| {
        let size = if k == 0 {
            lerp(0.6, 1.1, look.full)
        } else if k < 3 {
            dice.roll() * 0.62
        } else {
            dice.roll() * 0.2
        };
        let wide = lerp(wide.0, wide.1, size);
        let what = if dice.roll() < 0.7 { look.lead } else { Plant::Alder };
        // An island carries what it has room for: a tree for every half height of one.
        let tall = lerp(tall.0, tall.1, (size + dice.from(-0.2, 0.2)).clamp(0.0, 1.0));
        Isle {
            x,
            z: dice.from(z.0, z.1),
            wide,
            deep: deep * lerp(0.7, 1.2, size),
            what,
            many: (wide * 3.4 / tall) as i32 + 1,
            tall,
        }
    };
    at.into_iter().enumerate().map(one).collect()
}

/// Land nearer by: strip 3.
fn broad(look: &Look, dice: &mut Dice) -> Mire {
    let mut m = Mire {
        reeds: (9.0, 19.0),
        belt: (16.0, 7.0),
        tuft: (4.0, 9.0),
        lilies: (look.lilies, 3.0, 6.0),
        banks: vec![look.bank(56.0, 9.0, 0.24), look.bank(120.0, 14.0, 0.50)],
        veils: look.veils(dice, (50.0, 150.0), (8.0, 28.0), 5.0, 0.50),
        still: 0.7,
        ..look.land(4, 200, dice.from(0.44, 0.58))
    };
    let full = look.full;
    let alder = |share: f32| strewn(Plant::Alder, (22.0, 46.0), (26.0, 58.0), share);
    let lead = |share: f32| strewn(look.lead, (34.0, 66.0), (30.0, 66.0), share);
    let willow = |share: f32| strewn(Plant::Willow, (44.0, 84.0), (24.0, 50.0), share);
    let snag = |share: f32| strewn(look.dead, (22.0, 48.0), (30.0, 74.0), share);
    match look.view {
        Mere => {
            (m.wet, m.wide, m.reedy, m.strewn) = (0.80, 620.0, 0.25, vec![willow(0.0)]);
            m.isles = isles(look, dice, (90.0, 190.0), (70.0, 150.0), 30.0, (52.0, 84.0));
        }
        Drowned => {
            (m.wet, m.wide, m.reedy, m.strewn) =
                (0.70, 460.0, -0.4, vec![snag(lerp(0.24, 0.95, full)), alder(-0.12)]);
        }
        Reeds => {
            (m.wet, m.wide, m.reedy, m.belt, m.strewn) =
                (0.56, 420.0, 0.9, (90.0, 8.0), vec![lead(lerp(-0.18, 0.12, full))]);
            m.streams = vec![river(dice, 200.0, (15.0, 42.0), loops(2.4), (90.0, 30.0))];
        }
        Alders => {
            (m.wet, m.wide, m.strewn) =
                (0.46, 300.0, vec![strewn(Plant::Alder, (24.0, 50.0), (50.0, 92.0), 0.52), snag(-0.10)]);
        }
        Bog => {
            (m.wet, m.wide, m.reedy, m.mossy, m.cotton) =
                (lerp(0.20, 0.50, dice.roll()), 200.0 * look.broad, -0.7, 0.9, dice.from(0.0, 0.5));
            m.strewn = vec![
                strewn(look.lead, (24.0, 50.0), (20.0, lerp(38.0, 70.0, full)), lerp(-0.10, 0.60, full)),
                strewn(Plant::Birch, (50.0, 90.0), (18.0, 36.0), 0.02),
            ];
        }
        River => {
            (m.wet, m.wide, m.reedy, m.strewn) = (
                0.10,
                380.0,
                0.1,
                vec![strewn(look.lead, (42.0, 82.0), (44.0, 82.0), lerp(0.10, 0.46, full)), alder(-0.04)],
            );
            m.streams = vec![river(dice, 200.0, (18.0, 44.0), loops(1.8), (120.0, 26.0))];
        }
        Vale => {
            (m.wet, m.wide, m.reedy, m.strewn) =
                (0.38, 420.0, 0.0, vec![lead(lerp(-0.04, 0.40, full)), alder(0.0), willow(-0.04)]);
        }
    }
    m
}

/// The edge of the water right behind the play field: strip 4. Between the few things that stand there one looks far out.
fn near(look: &Look, dice: &mut Dice) -> Mire {
    let mut m = Mire {
        wet: 0.52,
        wide: 460.0,
        reeds: (dice.from(38.0, 60.0), 58.0),
        belt: (26.0, 12.0),
        reedy: 0.0,
        tuft: (12.0, 28.0),
        lilies: (look.lilies, 5.0, 13.0),
        banks: vec![look.bank(176.0, 15.0, 0.30)],
        still: 1.0,
        // Now its far shore is close to the horizon, now one looks over it to more land behind.
        ..look.land(5, 280, dice.from(0.56, 0.72))
    };
    match look.view {
        Mere => (m.wet, m.wide) = (0.66, 640.0),
        Drowned => (m.wet, m.reedy) = (0.68, -0.4),
        Reeds => {
            (m.wet, m.reedy, m.belt, m.reeds) = (0.60, 0.26, (70.0, 14.0), (dice.from(48.0, 70.0), 66.0));
            // A lane of open water leads the eye through them.
            m.streams = vec![river(dice, 280.0, (24.0, 64.0), loops(1.2), (120.0, 30.0))];
        }
        Alders => m.wide = 340.0,
        Bog => {
            (m.wet, m.wide, m.reedy, m.mossy, m.cotton) =
                (lerp(0.24, 0.56, dice.roll()), 270.0 * look.broad, -0.8, 0.9, dice.from(0.0, 0.5));
        }
        River => m.wet = 0.56,
        Vale => m.wet = 0.44,
    }
    // Some of this land is full of trees, and some has hardly one.
    let bare = lerp(1.15, 0.5, look.full);
    let mut x = dice.from(0.0, W as f32);
    let end = x + W as f32 - 110.0;
    while x < end {
        let throw = dice.roll();
        let (what, many, wide, tall) = match look.view {
            Drowned if throw < 0.72 => (look.dead, 1 + (dice.roll() * 4.0) as i32, 150.0, (54.0, 132.0)),
            Drowned if throw < 0.90 => (Plant::Dead, 1, 0.0, (80.0, 116.0)),
            Alders if throw < 0.80 => (Plant::Alder, 3 + (dice.roll() * 4.0) as i32, 230.0, (96.0, 140.0)),
            Bog if throw < 0.84 => (
                look.lead,
                1 + (dice.roll() * lerp(1.5, 6.0, look.full)) as i32,
                lerp(70.0, 260.0, look.full),
                (54.0, lerp(88.0, 118.0, look.full)),
            ),
            River if throw < 0.66 => (look.lead, 1 + (dice.roll() * 2.0) as i32, 150.0, (92.0, 134.0)),
            Mere | Reeds if throw < 0.50 => (look.lead, 1, 0.0, (56.0, 104.0)),
            Vale if throw < 0.50 => (look.lead, 1 + (dice.roll() * 3.0) as i32, 90.0, (78.0, 122.0)),
            _ if throw < 0.78 => (Plant::Alder, 1 + (dice.roll() * 2.0) as i32, 80.0, (84.0, 120.0)),
            _ => (look.dead, 1 + (dice.roll() * 2.6) as i32, 120.0, (54.0, 104.0)),
        };
        for k in 0..many {
            let at = if many == 1 { 0.0 } else { (k as f32 + dice.from(0.1, 0.9)) / many as f32 - 0.5 };
            // What is small stands on the far shore, or nobody on level ground would see it over the edge of the ground in front.
            let z = dice.from(if tall.0 < 60.0 { 238.0 } else { 196.0 }, 268.0);
            m.placed.push(Placed { what, x: x + at * wide, z, tall: dice.from(tall.0, tall.1) });
        }
        x += bare * if look.view == Drowned { dice.from(130.0, 300.0) } else { dice.from(150.0, 390.0) };
    }
    // Single ones further down, for whoever looks from a tower or over a valley.
    for x in thirds(dice) {
        let what = match look.view {
            Drowned => look.dead,
            Bog => Plant::BogPine,
            Reeds | River | Mere => Plant::Willow,
            _ => Plant::Alder,
        };
        m.placed.push(Placed { what, x, z: dice.from(50.0, 150.0), tall: dice.from(44.0, 92.0) });
    }
    // Beds of tall reeds on the far shore stand over the horizon for whoever is down on level ground.
    if !matches!(look.view, Bog | Reeds) {
        for x in [thirds(dice), thirds(dice)].concat() {
            if dice.roll() < 0.75 {
                let z = dice.from(222.0, 264.0);
                let under = FOOT - z * m.rise - (FOOT - stand(4).foot);
                m.isles.push(Isle {
                    x,
                    z,
                    wide: dice.from(24.0, 110.0),
                    deep: dice.from(6.0, 13.0),
                    what: look.lead,
                    many: 0,
                    tall: (under + dice.from(8.0, 34.0)).clamp(40.0, 74.0),
                });
            }
        }
    }
    if look.view == Bog {
        m.pools = thirds(dice)
            .map(|x| Pool {
                x,
                z: dice.from(60.0, 200.0),
                wide: dice.from(60.0, 130.0),
                deep: dice.from(16.0, 30.0),
            })
            .to_vec();
    }
    m
}
