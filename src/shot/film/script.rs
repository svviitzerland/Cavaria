//! What a film is written in: `assets/film/<name>.ron`. Everything is counted in beats, so picture and music share a clock.
use crate::gfx::anim::Face;
use crate::sim::db::BiomeId;
use crate::sim::game::Sfx;
use crate::sim::kin::Role;
use crate::sim::stage::Do;
use serde::Deserialize;

/// From this beat on: steps to a beat, and tiles to a step, negative to the left.
pub type Gait = Vec<(f32, f32, f32)>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Script {
    /// Beats a minute, and beats to a bar.
    pub pace: f32,
    pub bar: u32,
    /// Pixels of the world from the top of the picture to its bottom.
    pub rows: f32,
    /// How far down the picture the feet of the walker are, 0 to 1.
    pub feet: f32,
    pub walker: Who,
    pub takes: Vec<Take>,
}

/// Somebody in the picture.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Who {
    /// Their hair, skin and clothes, as in `Kin::look`.
    pub look: u32,
    pub role: Role,
    /// Tiles right of the walker as the take begins, and above the path.
    pub x: f32,
    pub up: f32,
    /// Without one they keep step with the walker.
    pub gait: Option<Gait>,
    pub tool: Option<String>,
    pub garb: Option<String>,
    /// Something on the shoulder.
    pub load: Option<String>,
    pub asleep: bool,
}
impl Default for Who {
    fn default() -> Self {
        Who {
            look: 0,
            role: Role::Helper,
            x: 0.0,
            up: 0.0,
            gait: None,
            tool: None,
            garb: None,
            load: None,
            asleep: false,
        }
    }
}

/// One picture between two cuts.
#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Take {
    pub scene: u32,
    pub name: String,
    pub beats: f32,
    pub set: Set,
    /// Day of the year, with the hour as its fraction.
    pub date: f32,
    /// The hour by the beat, where the light changes within a take.
    pub hours: Vec<(f32, f32)>,
    pub rain: f32,
    pub wind: f32,
    pub fog: f32,
    /// How near the picture is, by the beat: 1 is as everywhere, 2 twice as near.
    pub near: Vec<(f32, f32)>,
    /// How far the picture is moved from its usual place, in tiles right and down, by the beat.
    pub pan: Vec<(f32, f32, f32)>,
    pub gait: Gait,
    pub fall: Option<Fall>,
    pub with: Vec<Who>,
    pub acts: Vec<Cue>,
    pub things: Vec<Thing>,
    pub sounds: Vec<(f32, Sfx)>,
    /// Seconds all this has been going on before the first picture.
    pub before: f32,
}
impl Default for Take {
    fn default() -> Self {
        Take {
            scene: 0,
            name: String::new(),
            beats: 4.0,
            set: Set::On,
            date: 9.4,
            hours: vec![],
            rain: 0.0,
            wind: 0.2,
            fog: 0.0,
            near: vec![],
            pan: vec![],
            gait: vec![(0.0, 2.0, 1.0)],
            fall: None,
            with: vec![],
            acts: vec![],
            things: vec![],
            sounds: vec![],
            before: 3.0,
        }
    }
}

/// Where a take plays.
#[derive(Clone, Debug, Default, Deserialize)]
pub enum Set {
    /// Where the take before it ended.
    #[default]
    On,
    /// The `nth` best stretch of wood in a country, made even over `wide` tiles.
    Wood { climate: u8, nth: usize, wide: i32 },
    /// The same, and the ground ends `after` tiles from where the walker begins, for `gap` tiles.
    Pit { climate: u8, nth: usize, after: i32, gap: i32 },
    /// The `nth` best cavern of a kind, with an even path through it.
    Deep { biome: BiomeId, nth: usize, wide: i32 },
    /// A way straight down through one kind of ground.
    Shaft { biome: BiomeId, wide: i32 },
    /// A small hollow to sleep in, without any light.
    Hole,
    /// The village in the evening, with a fire in its middle.
    Home,
}

/// From beat `at` on they fall, `speed` tiles a second and faster by `pull` every second. With `follow` the picture
/// goes down with them.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Fall {
    pub at: f32,
    pub speed: f32,
    pub pull: f32,
    pub follow: bool,
}

/// From beat `at` to beat `to`, `who` (0 is the walker, 1 the first of `with`) does something.
#[derive(Clone, Copy, Deserialize)]
pub struct Cue {
    #[serde(default)]
    pub who: usize,
    pub at: f32,
    pub to: f32,
    pub d: Deed,
}

#[derive(Clone, Copy, Deserialize)]
pub enum Deed {
    /// Anything the Kin do in their small scenes.
    Do(Do),
    /// Looks out of the picture, at us.
    Us(Face),
    Face(Face),
    /// Looks back over the shoulder.
    Over,
    /// Turned to the left (-1) or right (1), whichever way they go.
    Turn(i8),
    Bare,
    /// The lamp on the hat is out.
    Dark,
    Light(f32, f32, f32),
    Match,
    Lantern,
    /// Back and front arm.
    Arms(f32, f32),
    Pose(Shape),
}

/// A pose written by hand: what is not named is as when standing.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shape {
    pub lift: f32,
    pub sink: f32,
    pub lean: f32,
    pub legs: (f32, f32),
    pub arms: (f32, f32),
    pub tilt: f32,
    pub spin: f32,
    pub squash: f32,
    pub nod: f32,
}
impl Default for Shape {
    fn default() -> Self {
        Shape {
            lift: 0.0,
            sink: 0.0,
            lean: 0.0,
            legs: (0.0, 0.0),
            arms: (0.1, -0.15),
            tilt: 0.0,
            spin: 0.0,
            squash: 1.0,
            nod: 0.0,
        }
    }
}

/// Things no simulation would bring in on the beat. Places are in pixels ahead of and above the walker's feet.
#[derive(Clone, Debug, Deserialize)]
pub enum Thing {
    /// Comes from the left and meets the hat on this beat.
    Snowball {
        at: f32,
    },
    /// A hat without a head: beat, ahead, up, turned. Between two marks it goes straight.
    Hat(Vec<(f32, f32, f32, f32)>),
    /// Comes with the wind, sticks to the face at one beat and goes with the wind at the other.
    Leaf {
        at: f32,
        to: f32,
    },
    /// One sees them breathe.
    Breath,
    Butterflies(u32),
    Fireflies(u32),
    /// Something big opens its eyes in the dark, `x` tiles ahead of where the walker is then and `y` tiles up.
    Eyes {
        at: f32,
        x: f32,
        y: f32,
    },
    /// A long tree on the shoulder of `who`: how far its end reaches, in tiles, by the beat.
    Log {
        who: usize,
        reach: Vec<(f32, f32)>,
    },
    /// Lines of speed.
    Streaks,
    /// A puff of something: how many, of which colour, how far it goes.
    Puff {
        at: f32,
        x: f32,
        y: f32,
        n: u32,
        color: (u8, u8, u8),
        wide: f32,
    },
    /// The name of the game, `y` pixels above the feet, from this beat on.
    Name {
        at: f32,
        y: f32,
    },
    /// All is black before this beat.
    Black {
        to: f32,
    },
    /// A round picture closes on the face.
    Iris {
        at: f32,
        to: f32,
    },
}

impl Script {
    pub fn read(name: &str) -> Result<Self, String> {
        let file = if name.contains('.') { name.to_string() } else { format!("assets/film/{name}.ron") };
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
        Self::parse(&text).map_err(|e| format!("{file}: {e}"))
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let how = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        how.from_str(text).map_err(|e| e.to_string())
    }
    /// Seconds a beat lasts.
    pub fn beat(&self) -> f32 {
        60.0 / self.pace
    }
    /// The numbers of the scenes, in order.
    pub fn scenes(&self) -> Vec<u32> {
        let mut v: Vec<u32> = self.takes.iter().map(|t| t.scene).collect();
        v.dedup();
        v
    }
    /// The beat a take begins on, counted from the start of the film.
    pub fn begins(&self, take: usize) -> f32 {
        self.takes[..take].iter().map(|t| t.beats).sum()
    }
    /// Steps the walker has taken when a take begins: the same foot is in front before the cut and after it.
    pub fn steps(&self, take: usize) -> f32 {
        self.takes[..take].iter().map(|t| gone(&t.gait, t.beats).1).sum()
    }
    /// `9.3` for the third beat of bar 9.
    pub fn place(&self, beat: f32) -> String {
        let bar = (beat / self.bar as f32).floor();
        format!("{}.{:.1}", bar as i32 + 1, beat - bar * self.bar as f32 + 1.0)
    }
}

/// Tiles gone and steps taken since a take began. Before its first beat they went on as they begin it.
pub fn gone(gait: &[(f32, f32, f32)], beat: f32) -> (f32, f32) {
    if beat <= 0.0 {
        let (steps, tiles) = pace(gait, 0.0);
        return (beat * steps * tiles, beat * steps);
    }
    let (mut x, mut n) = (0.0, 0.0);
    for (i, g) in gait.iter().enumerate() {
        let to = gait.get(i + 1).map_or(f32::MAX, |g| g.0).min(beat);
        let steps = (to - g.0.max(0.0)).max(0.0) * g.1;
        n += steps;
        x += steps * g.2;
    }
    (x, n)
}
/// Steps to a beat and tiles to a step at this moment.
pub fn pace(gait: &[(f32, f32, f32)], beat: f32) -> (f32, f32) {
    let now = gait.iter().rev().find(|g| g.0 <= beat.max(0.0) + 1e-3);
    now.or(gait.first()).map_or((0.0, 0.0), |g| (g.1, g.2))
}
/// The value at a beat between marks, eased from one to the next.
pub fn between<const N: usize>(marks: &[(f32, [f32; N])], beat: f32, or: [f32; N]) -> [f32; N] {
    let Some(first) = marks.first() else { return or };
    let mut now = *first;
    for m in marks {
        if m.0 <= beat {
            now = *m;
        } else if beat > now.0 {
            let k = (beat - now.0) / (m.0 - now.0);
            let k = k * k * (3.0 - 2.0 * k);
            return std::array::from_fn(|i| now.1[i] + (m.1[i] - now.1[i]) * k);
        } else {
            break;
        }
    }
    now.1
}
