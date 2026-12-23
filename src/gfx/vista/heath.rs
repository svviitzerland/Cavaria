//! The plan of a stretch of heath. Dice set by the seed of the world and the stretch draw it before anything is painted: what stands at the
//! end of the land, where rock breaks out of it, how much of the heather is in flower, where water stands and what grows
//! there. One thing leads and stands off the middle, nothing comes at even steps, and there is room to rest the eye.

use super::base::{Rgb, lerp, mix, rgb};
use super::brush::Canvas;
use super::fell::{Lay, Scarp};
use super::moor::{self, Coat, Moor};
use super::plants::Plant;
use super::relief::{Hill, Mass, Range, Wear};
use super::strew::Strewn;
use super::tree::Dice;
use super::verge::{self, Stand, Verge};
use super::water::{Pool, Stream, Water};
use super::{Place, W};

/// What stands at the end of the heath.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// Hills worn round, with a tor on the highest.
    Tors,
    /// A high moor with dark pools, and hardly a hill.
    Pools,
    /// A valley with a river in bends.
    River,
    /// A long steep edge of rock.
    Scarp,
    /// The heath breaks off to a far sea.
    Sea,
    /// A low plain with single old pines.
    Pines,
    /// One great bare hill over a lake.
    Ben,
}
use View::{Ben, Pines, Pools, River, Sea, Tors};

impl View {
    pub const ALL: [Self; 7] = [Tors, Pools, Self::Scarp, Pines, River, Sea, Ben];
    /// No two stretches of a world side by side have the same one, and over seven stretches each comes up once.
    pub fn of(place: Place) -> Self {
        let mut dice = Dice::new(Place { stretch: 0, ..place }.salt() ^ 0x51AF_33C7);
        let (first, step) = ((dice.roll() * 7.0) as i64, 1 + (dice.roll() * 6.0) as i64);
        Self::ALL[(first + i64::from(place.stretch) * step).rem_euclid(7) as usize]
    }
    /// On level land one looks down on the ground a little, so that its water and its paths are seen.
    fn level(self) -> bool {
        matches!(self, Pools | River | Pines)
    }
}

/// What all layers of a stretch have in common.
struct Look {
    view: View,
    coat: Coat,
    /// How much grows and lies about here: from 0, hardly a bush, to 1.
    full: f32,
    /// The tree that leads.
    lead: Plant,
    salt: u32,
}
impl Look {
    fn new(place: Place) -> Self {
        let salt = place.salt();
        let mut dice = Dice::new(salt ^ 0x77);
        let pick = |dice: &mut Dice, of: &[Rgb]| of[(dice.roll() * of.len() as f32) as usize % of.len()];
        // Granite is grey, warm or cool, gritstone nearly black, quartzite nearly white, old red sandstone brown.
        let rock = pick(
            &mut dice,
            &[
                rgb(156, 148, 134),
                rgb(140, 142, 140),
                rgb(122, 112, 100),
                rgb(178, 172, 160),
                rgb(158, 124, 104),
            ],
        );
        // Some heaths flower in violet, some in rose, some in the dark red of wine.
        let flower =
            pick(&mut dice, &[rgb(130, 86, 144), rgb(154, 88, 132), rgb(136, 68, 100), rgb(142, 98, 142)]);
        // The other kind among it is paler, or deeper and redder.
        let other = if dice.roll() < 0.5 {
            mix(flower, rgb(196, 158, 190), 0.55)
        } else {
            mix(flower, rgb(150, 44, 100), 0.55)
        };
        let straw = mix(rgb(192, 174, 122), rgb(178, 152, 104), dice.roll());
        let coat = Coat {
            flower,
            other,
            wood: mix(rgb(104, 72, 62), rgb(80, 66, 52), dice.roll()),
            straw,
            green: mix(rgb(122, 134, 62), rgb(104, 118, 66), dice.roll()),
            fern: mix(rgb(102, 126, 54), rgb(158, 104, 54), dice.roll()),
            rock,
            bloom: dice.from(0.55, 1.05),
            grass: dice.from(-0.6, 0.15),
            ferns: dice.from(-0.8, 0.4),
            wind: if dice.roll() < 0.5 { -1.0 } else { 1.0 },
        };
        let lead = pick_plant(&mut dice);
        Self { view: View::of(place), coat, full: dice.roll(), lead, salt }
    }
    fn dice(&self, part: u32) -> Dice {
        Dice::new(self.salt ^ part.wrapping_mul(0x9E37_79B9))
    }
    /// Plain ground of a layer, for its painter to fill.
    fn land(&self, part: u32, lay: Lay, deep: usize, rise: f32) -> Moor {
        Moor {
            lay,
            deep,
            rise,
            relief: (2.4, 26.0),
            scarps: Vec::new(),
            pools: Vec::new(),
            streams: Vec::new(),
            water: Water::PEAT,
            sea: false,
            tors: Vec::new(),
            stones: 0,
            strewn: Vec::new(),
            cushion: (0.0, 0.0),
            bare: 900.0,
            crag: 5.0,
            tracks: 0,
            coat: self.coat,
            mist: (0.32, 10.0),
            seed: self.salt.wrapping_add(part * 20 + 5),
        }
    }
}

/// How the strips stand. The wind keeps the air over open land clear: hills far off are blue, not grey.
pub fn stand(place: Place, layer: usize) -> super::Stand {
    let far = if View::of(place) == Sea { 0.30 } else { 0.46 };
    super::Stand {
        pace: [0.02, 0.045, 0.10, 0.24, 0.48][layer],
        foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
        haze: [far, 0.27, 0.17, 0.12, 0.09][layer],
    }
}
pub fn paint(place: Place, layer: usize) -> Canvas {
    let look = Look::new(place);
    let mut dice = look.dice(layer as u32 + 1);
    match layer {
        0 => moor::paint(&far(&look, &mut dice)),
        1 => moor::paint(&ridge(&look, &mut dice)),
        2 => moor::paint(&country(&look, &mut dice)),
        3 => moor::paint(&slopes(&look, &mut dice)),
        _ => verge::paint(&edge(&look, &mut dice)),
    }
}

fn pick_plant(dice: &mut Dice) -> Plant {
    [Plant::Birch, Plant::Rowan, Plant::Birch, Plant::Pine][(dice.roll() * 4.0) as usize % 4]
}

/// Three places round the strip at uneven steps, so that something stands in every view.
fn thirds(dice: &mut Dice) -> [f32; 3] {
    let from = dice.from(0.0, W as f32);
    [0.0, 1.0, 2.0].map(|k| (from + (k + dice.from(-0.17, 0.17)) * W as f32 / 3.0).rem_euclid(W as f32))
}

/// Broad hills at uneven steps, each with a steep and a gentle side. The first one leads.
fn rounds(dice: &mut Dice, wide: (f32, f32), high: (f32, f32)) -> Vec<Hill> {
    let (mut x, mut all) = (dice.from(0.0, W as f32), Vec::new());
    let end = x + W as f32;
    while x < end - wide.0 * 0.6 {
        let (west, east) = (dice.from(wide.0, wide.1) * 0.5, dice.from(wide.0, wide.1) * 0.5);
        let tall = if all.is_empty() { high.1 } else { lerp(high.0, high.1 * 0.86, dice.roll()) };
        all.push(Hill(x % W as f32, west, east, dice.from(0.58, 0.84), dice.from(0.45, 0.62), tall));
        x += (west + east) * dice.from(0.42, 0.86);
    }
    all
}

/// The end of the land: strip 0.
fn far(look: &Look, dice: &mut Dice) -> Moor {
    let (wide, high, rise) = match look.view {
        Tors => ((420.0, 900.0), (22.0, dice.from(44.0, 66.0)), 0.13),
        Pools => ((380.0, 900.0), (4.0, dice.from(20.0, 66.0)), 0.18),
        River => ((260.0, 560.0), (34.0, dice.from(66.0, 96.0)), 0.18),
        View::Scarp => ((360.0, 800.0), (16.0, dice.from(36.0, 60.0)), 0.13),
        Pines => ((400.0, 1000.0), (6.0, dice.from(14.0, 56.0)), 0.18),
        _ => ((300.0, 640.0), (28.0, dice.from(48.0, 78.0)), 0.13),
    };
    if look.view == Sea {
        return sea(look, dice);
    }
    let mut m = look.land(1, Lay::Hills(rounds(dice, wide, high), 8.0, 6), 200, rise);
    m.mist = (dice.from(0.35, 0.75), 14.0);
    m
}

/// The sea from the edge of the heath: level to the end of the world, with an island or a far cape on it.
fn sea(look: &Look, dice: &mut Dice) -> Moor {
    let mut capes = Vec::new();
    for (k, x) in thirds(dice).into_iter().enumerate() {
        if k == 0 || dice.roll() < 0.6 {
            let long = dice.from(120.0, 420.0);
            capes.push(Scarp {
                x,
                long,
                side: look.coat.wind,
                high: dice.from(9.0, 24.0),
                wall: 0.8,
                z: dice.from(120.0, 170.0),
            });
        }
    }
    Moor {
        scarps: capes,
        sea: true,
        water: Water::SEA,
        mist: (0.2, 5.0),
        ..look.land(1, Lay::Hills(Vec::new(), 0.0, 0), 200, 0.09)
    }
}

/// Great hills in front of it: strip 1.
fn ridge(look: &Look, dice: &mut Dice) -> Moor {
    let at = thirds(dice);
    match look.view {
        Tors => {
            let top = dice.from(34.0, 52.0);
            let mut hills = rounds(dice, (300.0, 620.0), (14.0, top));
            let mut tors = Vec::new();
            for (k, x) in at.into_iter().enumerate() {
                let high = if k == 0 { dice.from(82.0, 108.0) } else { dice.from(46.0, 78.0) };
                hills.push(Hill(
                    x,
                    dice.from(230.0, 430.0),
                    dice.from(230.0, 430.0),
                    dice.from(0.62, 0.8),
                    0.60,
                    high,
                ));
                if k == 0 || dice.roll() < 0.75 {
                    let tall = if k == 0 { dice.from(17.0, 27.0) } else { dice.from(8.0, 15.0) };
                    tors.push((x + dice.swing() * 40.0, tall * dice.from(1.5, 2.6), tall));
                }
            }
            Moor {
                tors,
                stones: 30,
                cushion: (0.0, 0.0),
                ..look.land(2, Lay::Hills(hills, 11.0, 22), 208, 0.17)
            }
        }
        View::Scarp => {
            let side = look.coat.wind;
            let scarps = at.into_iter().enumerate().map(|(k, x)| {
                let high = if k == 0 { dice.from(84.0, 112.0) } else { dice.from(40.0, 70.0) };
                Scarp {
                    x,
                    long: high * dice.from(6.5, 9.5),
                    side,
                    high,
                    wall: dice.from(0.36, 0.54),
                    z: dice.from(70.0, 120.0),
                }
            });
            let scarps = scarps.collect();
            let top = dice.from(20.0, 34.0);
            let hills = rounds(dice, (300.0, 700.0), (8.0, top));
            Moor {
                scarps,
                stones: 60,
                mist: (0.18, 8.0),
                ..look.land(2, Lay::Hills(hills, 9.0, 16), 208, 0.17)
            }
        }
        Ben => {
            // Some are a jagged crest, some a bald back, some stand broad and some narrow.
            let (round, broad) = (dice.from(0.05, 0.95), dice.from(0.7, 1.5));
            let mut masses: Vec<Mass> = Vec::new();
            for (k, x) in at.into_iter().enumerate() {
                let (wide, high) = if k == 0 {
                    (dice.from(210.0, 300.0) * broad, 1.0)
                } else {
                    (dice.from(130.0, 230.0), dice.from(0.30, 0.62))
                };
                masses.push(Mass(x, 0.56, wide, 0.52, high));
                masses.push(Mass(
                    (x + dice.swing() * wide * 1.4).rem_euclid(W as f32),
                    0.44,
                    wide * 0.7,
                    0.40,
                    high * dice.from(0.3, 0.6),
                ));
            }
            let high = dice.from(84.0, 136.0);
            let water = Wear { bite: 0.075, spring: 9.0, steep: 1.0 };
            let range =
                Range { masses, deep: 208, ages: 40, water, high, round, seed: look.salt.wrapping_add(25) };
            Moor {
                bare: high * dice.from(0.45, 0.95),
                crag: lerp(0.9, 1.7, round),
                stones: 40,
                relief: (1.4, 14.0),
                ..look.land(2, Lay::Range(range), 208, 0.17)
            }
        }
        River => {
            // Spurs from both sides reach into the valley, one behind the other.
            let mut hills = Vec::new();
            for x in at {
                let high = dice.from(48.0, 86.0);
                hills.push(Hill(
                    x,
                    dice.from(220.0, 380.0),
                    dice.from(180.0, 320.0),
                    dice.from(0.72, 0.92),
                    0.5,
                    high,
                ));
                hills.push(Hill(
                    (x + dice.from(170.0, 320.0)) % W as f32,
                    dice.from(170.0, 280.0),
                    dice.from(220.0, 340.0),
                    dice.from(0.42, 0.62),
                    0.4,
                    high * dice.from(0.45, 0.75),
                ));
            }
            Moor { stones: 20, ..look.land(2, Lay::Hills(hills, 12.0, 22), 208, 0.24) }
        }
        Sea => coast(look, dice, at),
        Pools | Pines => {
            let top = dice.from(12.0, 28.0);
            let hills = rounds(dice, (240.0, 640.0), (4.0, top));
            let mut m = look.land(2, Lay::Hills(hills, 5.0, 9), 208, 0.29);
            if look.view == Pines {
                m.strewn = vec![
                    strewn(Plant::Pine, (17.0, 24.0), (6.0, 13.0), 0.42),
                    strewn(Plant::Birch, (19.0, 26.0), (5.0, 11.0), 0.34),
                ];
            } else {
                m.pools = puddles(dice, 16, (12.0, 50.0), (6.0, 14.0), (40.0, 180.0));
            }
            m.tracks = 2;
            m
        }
    }
}

/// Capes of the heath that stand in the sea.
fn coast(look: &Look, dice: &mut Dice, at: [f32; 3]) -> Moor {
    let scarps = at.into_iter().enumerate().map(|(k, x)| {
        let high = if k == 0 { dice.from(66.0, 92.0) } else { dice.from(26.0, 56.0) };
        Scarp {
            x,
            long: high * dice.from(4.5, 7.0),
            side: look.coat.wind,
            high,
            wall: dice.from(0.66, 0.86),
            z: dice.from(60.0, 130.0),
        }
    });
    Moor {
        scarps: scarps.collect(),
        sea: true,
        water: Water::SEA,
        mist: (0.15, 6.0),
        ..look.land(2, Lay::Hills(Vec::new(), 0.0, 0), 208, 0.155)
    }
}

fn strewn(what: Plant, gap: (f32, f32), tall: (f32, f32), share: f32) -> Strewn {
    Strewn { what, gap, tall, share, shore: (-1e9, -3.0) }
}

/// Pools of very different sizes: most small, one large.
fn puddles(dice: &mut Dice, many: i32, wide: (f32, f32), deep: (f32, f32), z: (f32, f32)) -> Vec<Pool> {
    let from = dice.from(0.0, W as f32);
    (0..many)
        .map(|k| {
            let size = if k == 0 { 1.0 } else { dice.roll().powf(2.0) };
            Pool {
                x: (from + (k as f32 + dice.from(-0.4, 0.4)) * W as f32 / many as f32).rem_euclid(W as f32),
                z: dice.from(z.0, z.1),
                wide: lerp(wide.0, wide.1, size),
                deep: lerp(deep.0, deep.1, size),
            }
        })
        .collect()
}

/// The country on the other side: strip 2.
fn country(look: &Look, dice: &mut Dice) -> Moor {
    let level = look.view.level();
    let (wide, high) = match look.view {
        Tors => ((220.0, 480.0), (8.0, dice.from(30.0, 50.0))),
        View::Scarp => ((240.0, 520.0), (6.0, dice.from(22.0, 40.0))),
        Ben => ((260.0, 520.0), (2.0, dice.from(16.0, 34.0))),
        Sea => ((200.0, 460.0), (1.0, dice.from(20.0, 38.0))),
        River => ((260.0, 420.0), (10.0, dice.from(26.0, 44.0))),
        Pools | Pines => ((200.0, 520.0), (1.0, dice.from(5.0, 12.0))),
    };
    let mut hills = rounds(dice, wide, high);
    if look.view == River {
        // The river needs its valley: the hills stand behind it.
        for h in &mut hills {
            (h.3, h.4) = (dice.from(0.98, 1.10), 0.24);
        }
    }
    let mut m = look.land(
        3,
        Lay::Hills(hills, if level { 5.0 } else { 12.0 }, 12),
        170,
        if level || look.view == Ben {
            0.52
        } else if look.view == Sea {
            0.27
        } else {
            0.30
        },
    );
    m.cushion = (1.6, 3.6);
    m.tracks = 3;
    m.stones = 50;
    m.mist = (dice.from(0.10, 0.42), 9.0);
    let birch = strewn(look.lead, (13.0, 26.0), (8.0, 18.0), lerp(-0.06, 0.32, look.full));
    let gorse = strewn(Plant::Gorse, (9.0, 15.0), (2.4, 5.5), dice.from(0.05, 0.30));
    m.strewn = match look.view {
        Pines => vec![
            strewn(Plant::Juniper, (12.0, 22.0), (6.0, 15.0), 0.30),
            strewn(Plant::Pine, (24.0, 44.0), (13.0, 27.0), 0.34),
            birch,
        ],
        Pools => vec![strewn(Plant::BogPine, (26.0, 50.0), (6.0, 13.0), 0.18)],
        Ben => vec![birch, strewn(Plant::Pine, (20.0, 36.0), (11.0, 22.0), 0.22)],
        _ => vec![birch, gorse],
    };
    match look.view {
        Pools => m.pools = puddles(dice, 18, (12.0, 90.0), (6.0, 20.0), (24.0, 150.0)),
        River => {
            let side = if dice.roll() < 0.5 { 1.0 } else { -1.0 };
            let x = dice.from(0.0, W as f32);
            let span = dice.from(1250.0, 1500.0) * side;
            m.streams = vec![Stream::bends(
                (x, 136.0),
                (x + span, 20.0),
                dice.from(4.0, 5.6),
                (dice.from(46.0, 74.0), dice.from(20.0, 30.0)),
                (3.5, 11.0),
                dice.from(0.0, 6.0),
            )];
        }
        Ben => {
            let x = dice.from(0.0, W as f32);
            m.pools = vec![
                Pool { x, z: 118.0, wide: dice.from(280.0, 430.0), deep: 40.0 },
                Pool {
                    x: (x + W as f32 * dice.from(0.42, 0.58)) % W as f32,
                    z: 122.0,
                    wide: dice.from(120.0, 220.0),
                    deep: 26.0,
                },
            ];
        }
        _ => {}
    }
    m
}

/// Slopes nearer by: strip 3.
fn slopes(look: &Look, dice: &mut Dice) -> Moor {
    let level = matches!(look.view, Pools | Pines);
    let (wide, high) = match look.view {
        Tors => ((240.0, 520.0), (14.0, dice.from(38.0, 62.0))),
        View::Scarp => ((260.0, 560.0), (10.0, dice.from(30.0, 54.0))),
        Ben => ((260.0, 560.0), (6.0, dice.from(24.0, 48.0))),
        Sea => ((240.0, 520.0), (1.0, dice.from(26.0, 46.0))),
        River => ((260.0, 480.0), (4.0, dice.from(30.0, 52.0))),
        Pools | Pines => ((200.0, 560.0), (1.0, dice.from(8.0, 18.0))),
    };
    let mut m = look.land(
        4,
        Lay::Hills(rounds(dice, wide, high), if level { 7.0 } else { 14.0 }, 9),
        200,
        if level {
            dice.from(0.44, 0.64)
        } else if look.view == Sea {
            dice.from(0.30, 0.38)
        } else {
            dice.from(0.32, 0.48)
        },
    );
    m.cushion = (3.4, 8.5);
    m.tracks = 3;
    m.stones = 46;
    m.mist = (dice.from(0.08, 0.36), 10.0);
    let birch = strewn(look.lead, (30.0, 64.0), (22.0, 54.0), lerp(-0.12, 0.30, look.full));
    let gorse = strewn(Plant::Gorse, (22.0, 34.0), (6.0, 15.0), dice.from(0.0, 0.30));
    m.strewn = match look.view {
        Pines => vec![
            strewn(Plant::Pine, (70.0, 130.0), (36.0, 66.0), 0.34),
            strewn(Plant::Juniper, (28.0, 50.0), (14.0, 32.0), 0.26),
            birch,
        ],
        Pools => vec![strewn(Plant::BogPine, (54.0, 90.0), (14.0, 28.0), 0.16)],
        Ben => vec![birch, strewn(Plant::Pine, (60.0, 110.0), (32.0, 60.0), 0.26)],
        Sea => vec![strewn(Plant::Rowan, (60.0, 110.0), (13.0, 26.0), 0.16), gorse],
        _ => vec![birch, gorse, strewn(Plant::Rowan, (60.0, 110.0), (16.0, 32.0), 0.12)],
    };
    if look.view == Pools {
        m.pools = puddles(dice, 11, (24.0, 150.0), (9.0, 26.0), (40.0, 178.0));
    }
    if matches!(look.view, Tors | View::Scarp) {
        for x in thirds(dice) {
            if dice.roll() < 0.6 {
                let tall = dice.from(12.0, 26.0);
                m.tors.push((x, tall * dice.from(1.9, 3.6), tall));
            }
        }
    }
    m
}

/// The slope behind the play field: strip 4. Between the few things that stand on it there is much open land.
fn edge(look: &Look, dice: &mut Dice) -> Verge {
    let view = look.view;
    // Now one looks over the near edge of a slope, now the heath rises before one.
    let crest = if view.level() {
        (dice.from(4.0, 60.0), dice.from(5.0, 18.0))
    } else {
        (dice.from(10.0, 64.0), dice.from(10.0, 36.0))
    };
    let mut v = Verge {
        crest,
        stands: Vec::new(),
        tors: Vec::new(),
        stones: Vec::new(),
        pools: Vec::new(),
        tracks: 3,
        bushes: Vec::new(),
        coat: look.coat,
        seed: look.salt.wrapping_add(85),
    };
    // Some of this land is full of things, and some has hardly a bush.
    let bare = lerp(1.75, 0.55, look.full);
    let mut x = dice.from(0.0, W as f32);
    let end = x + W as f32 - 120.0;
    while x < end {
        let single = |what: Plant, tall: (f32, f32)| Stand { what, x, wide: 10.0, many: 1, tall };
        let group = |what: Plant, many: i32, wide: f32, tall: (f32, f32)| Stand { what, x, wide, many, tall };
        let throw = dice.roll();
        match view {
            Pines if throw < 0.42 => v.stands.push(single(Plant::Pine, (88.0, 130.0))),
            Pines if throw < 0.75 => {
                v.stands.push(group(Plant::Juniper, 1 + (dice.roll() * 3.0) as i32, 60.0, (30.0, 58.0)));
            }
            Pools if throw < 0.30 => v.stands.push(single(Plant::BogPine, (46.0, 84.0))),
            Pools if throw < 0.42 => v.stands.push(single(Plant::Dead, (60.0, 110.0))),
            Sea if throw < 0.40 => v.stands.push(single(Plant::Rowan, (44.0, 72.0))),
            Tors | View::Scarp if throw < 0.30 => {
                let tall = dice.from(38.0, 66.0);
                v.tors.push((x, tall * dice.from(1.9, 3.2), tall));
            }
            Ben if throw < 0.34 => v.stands.push(single(Plant::Pine, (92.0, 124.0))),
            _ if throw < 0.58 => {
                let tall = if look.lead == Plant::Rowan { (48.0, 88.0) } else { (72.0, 120.0) };
                v.stands.push(group(look.lead, 1 + (dice.roll() * 3.5) as i32, 90.0, tall));
            }
            _ if throw < 0.70 => {
                v.stands.push(group(Plant::Gorse, 2 + (dice.roll() * 3.0) as i32, 90.0, (20.0, 36.0)));
            }
            _ if throw < 0.80 => v.stands.push(single(Plant::Rowan, (54.0, 86.0))),
            _ => v.stones.push((x, dice.from(26.0, 58.0))),
        }
        x += dice.from(130.0, 330.0) * bare;
    }
    if view == Pools {
        for x in thirds(dice) {
            v.pools.push(Pool {
                x,
                z: dice.from(196.0, 226.0),
                wide: dice.from(60.0, 130.0),
                deep: dice.from(14.0, 22.0),
            });
            v.pools.push(Pool {
                x: (x + dice.from(160.0, 420.0)) % W as f32,
                z: dice.from(60.0, 130.0),
                wide: dice.from(40.0, 110.0),
                deep: dice.from(12.0, 24.0),
            });
        }
    }
    v.bushes = vec![(Plant::Gorse, 14, (12.0, 26.0)), (Plant::Birch, 7, (40.0, 84.0))];
    if view == Pines {
        v.bushes = vec![(Plant::Juniper, 18, (18.0, 44.0)), (Plant::Birch, 5, (40.0, 80.0))];
    }
    v
}
