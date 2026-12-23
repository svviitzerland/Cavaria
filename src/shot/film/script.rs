//! What a film is written in: `assets/film/<name>.ron`. Everything is counted in beats, so picture and music share a clock.
use crate::gfx::anim::Face;
use crate::sim::db::BiomeId;
use crate::sim::game::Sfx;
use crate::sim::kin::Role;
use crate::sim::stage::Do;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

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
    /// The same film for a picture that stands upright.
    #[serde(default)]
    pub story: Option<Story>,
    /// Small pictures only a film needs, from `art.ron` beside the script.
    #[serde(skip)]
    pub album: Album,
}

/// A second film out of the takes of the first: shorter, and looked at anew.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub rows: f32,
    pub feet: f32,
    pub cuts: Vec<Cut>,
}
/// A take of the film once more. What is not said is as it was.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cut {
    pub scene: u32,
    pub take: String,
    /// The beat of the take it begins on, and how many it lasts.
    pub from: f32,
    pub beats: Option<f32>,
    pub near: Option<Vec<(f32, f32)>>,
    pub pan: Option<Vec<(f32, f32, f32)>>,
    pub dip: Option<f32>,
    /// How high the name stands here, and how large.
    pub name: Option<(f32, f32)>,
}

/// Pictures written as letters, a pixel each, and the colour of every letter. What has none is empty.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Album {
    pub ink: HashMap<char, (u8, u8, u8)>,
    pub art: HashMap<String, Art>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Art {
    /// The point of it that is put in its place, from its upper left corner.
    pub at: (f32, f32),
    pub rows: Vec<String>,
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
    /// Off their way: by the beat so many tiles ahead of it, and up.
    pub path: Vec<(f32, f32, f32)>,
    pub tool: Option<String>,
    /// In the hand from this beat on.
    pub weapon: Option<String>,
    pub drawn: f32,
    /// Clothes for the weather, as bits: 1 a coat, 2 a warm hat, 4 a straw hat.
    pub worn: u8,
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
            path: vec![],
            tool: None,
            weapon: None,
            drawn: -99.0,
            worn: 0,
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
    /// The seed of another world than that of the film, for this set alone.
    pub world: Option<u64>,
    /// Pixels of the world by which the far land stands lower: more of the sky.
    pub dip: f32,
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
    /// What the walker has with them here. Who they are stands at the top of the script.
    pub me: Who,
    pub with: Vec<Who>,
    pub foes: Vec<Foe>,
    pub acts: Vec<Cue>,
    pub things: Vec<Thing>,
    pub sounds: Vec<(f32, Sfx)>,
    /// Seconds all this has been going on before the first picture.
    pub before: f32,
    /// What is done to the land before the first picture, and on its beat.
    pub lay: Vec<Lay>,
    pub work: Vec<(f32, Lay)>,
    /// From one beat to another a house of the set goes up, the first that was laid being 0.
    pub grow: Vec<(f32, f32, usize)>,
    pub lights: Vec<Lit>,
    /// The first night from this date on with lights in the northern sky.
    pub northern: bool,
    /// The picture trembles from this beat on, by so many pixels at first.
    pub shake: Vec<(f32, f32)>,
    /// The beat it is cut in on: other than 0 only where a second film takes a part of it.
    #[serde(skip)]
    pub start: f32,
}
impl Default for Take {
    fn default() -> Self {
        Take {
            scene: 0,
            name: String::new(),
            beats: 4.0,
            set: Set::On,
            world: None,
            dip: 0.0,
            date: 9.4,
            hours: vec![],
            rain: 0.0,
            wind: 0.2,
            fog: 0.0,
            near: vec![],
            pan: vec![],
            gait: vec![(0.0, 2.0, 1.0)],
            fall: None,
            me: Who::default(),
            with: vec![],
            foes: vec![],
            acts: vec![],
            things: vec![],
            sounds: vec![],
            before: 3.0,
            lay: vec![],
            work: vec![],
            grow: vec![],
            lights: vec![],
            northern: false,
            shake: vec![],
            start: 0.0,
        }
    }
}

/// Where a take plays.
#[derive(Clone, Debug, Default, Deserialize)]
pub enum Set {
    /// Where the take before it ended.
    #[default]
    On,
    /// The `nth` best stretch of wood in a country, made even over `wide` tiles from where the walker begins, and over `back`
    /// tiles behind them.
    Wood {
        climate: u8,
        nth: usize,
        wide: i32,
        #[serde(default = "behind")]
        back: i32,
    },
    /// The same, and the ground ends `after` tiles from where the walker begins, for `gap` tiles.
    Pit { climate: u8, nth: usize, after: i32, gap: i32 },
    /// The same in a grove of wild cherries.
    Blossom { nth: usize, wide: i32 },
    /// Open water. The walker begins `at` tiles from its western bank, on the bank (negative) or on its ice.
    Lake { kind: String, nth: usize, at: i32 },
    /// The `nth` best cavern of a kind, with an even path through it.
    Deep { biome: BiomeId, nth: usize, wide: i32 },
    /// A way straight down through one kind of ground.
    Shaft { biome: BiomeId, wide: i32 },
    /// A small hollow to sleep in, without any light.
    Hole,
    /// Level ground at home with a fire on it.
    Home,
}

fn one() -> f32 {
    1.0
}
/// Tiles of even ground behind where the walker begins: as many as the picture shows, and what they came along before.
pub fn behind() -> i32 {
    26
}

/// Something done to the land. Columns count from where the walker first stood in this set, rows up from the one
/// people stand in: 0 is that row, -1 the ground under it.
#[derive(Clone, Debug, Deserialize)]
pub enum Lay {
    /// From column to column, from row to row: tiles of one kind. `rock` is what the ground here is made of.
    Tiles(i32, i32, i32, i32, String),
    Walls(i32, i32, i32, i32, String),
    Air(i32, i32, i32, i32),
    Water(i32, i32, i32, i32),
    Lava(i32, i32, i32, i32),
    Tree(i32, i32),
    /// The land goes down (or up, below 0) from the first column to the second by so many rows, to either side, and stays there
    /// up to the third.
    Slope(i32, i32, i32, i32),
    /// From column to column, so many rows to a storey, so many storeys.
    House(i32, i32, i32, i32),
    /// A blow with a tool, and the one that breaks it.
    Strike(i32, i32),
    Break(i32, i32),
}

/// A creature.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Foe {
    pub kind: String,
    /// By the beat, tiles right of where the walker was when the take began, and up. In between it goes straight.
    pub way: Vec<(f32, f32, f32)>,
    /// Which way it looks from a beat on.
    pub face: Vec<(f32, i8)>,
    /// Asleep, or what it pretends to be, before this beat.
    pub wakes: f32,
    pub hurt: Vec<f32>,
    /// How fast it moves its legs.
    pub pace: f32,
    /// Hops to a beat, and how many tiles high.
    pub hops: (f32, f32),
    /// Only there from one beat to another.
    pub from: f32,
    pub until: f32,
}
impl Default for Foe {
    fn default() -> Self {
        Foe {
            kind: String::new(),
            way: vec![],
            face: vec![],
            wakes: -99.0,
            hurt: vec![],
            pace: 1.0,
            hops: (0.0, 0.0),
            from: -999.0,
            until: 999.0,
        }
    }
}

/// What a place is counted from, ahead and up, in pixels.
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub enum On {
    /// The spot of the picture the walker is on.
    #[default]
    Held,
    /// The ground where they were when the take began.
    Start,
    /// Somebody, 0 being the walker. It turns with them.
    Feet(usize),
    Head(usize),
    Hand(usize),
    /// The far end of the blade or tool they hold.
    Tip(usize),
    /// The brow of a soul on its way. What sits there is made of light too, and goes with it.
    Soul,
}

/// A light of its own.
#[derive(Clone, Debug, Deserialize)]
pub struct Lit {
    pub at: f32,
    pub to: f32,
    #[serde(default)]
    pub on: On,
    pub x: f32,
    pub up: f32,
    pub color: (f32, f32, f32),
    /// How unsteady it is.
    #[serde(default)]
    pub flicker: f32,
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
#[derive(Clone, Deserialize)]
pub struct Cue {
    #[serde(default)]
    pub who: usize,
    pub at: f32,
    pub to: f32,
    pub d: Deed,
}

#[derive(Clone, Deserialize)]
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
    /// One pose after the other, by the beat since it began.
    Moves(Vec<(f32, Shape)>),
    /// A blow that lands on its first beat, with whatever is in the hand.
    Blow,
    /// Instead of the blade they hold, a long bright one that is still a sword on a small screen.
    Sword,
    /// At work on a tile, columns and rows from where they stand.
    Dig(i32, i32),
    /// Not to be seen.
    Gone,
    /// A rod in the hand, how far it bends, and its float, pixels ahead and up from the feet.
    Line(f32, f32, f32),
    /// Something small in the hand, or held up in both, so many pixels wide.
    Hand(String, f32),
    Both(String, f32),
    /// The hat off, so many pixels ahead and up.
    HatAt(f32, f32),
    /// Looks after a soul.
    Behold,
    Talk,
    Tears,
    Doze,
    Sweat,
    /// Stars round the head.
    Stars,
    Blush(f32),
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
    /// Arms and legs go on with what they do.
    pub free: bool,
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
            free: false,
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
    /// Pictures of `art.ron`, one after the other, `rate` to a beat: by the beat so many pixels ahead and up, and turned.
    Pic {
        art: Vec<String>,
        #[serde(default)]
        rate: f32,
        #[serde(default)]
        on: On,
        way: Vec<(f32, f32, f32, f32)>,
        #[serde(default)]
        flip: bool,
        /// Behind the people instead of in front of them.
        #[serde(default)]
        behind: bool,
        #[serde(default)]
        glow: f32,
        /// How much of it stands out of the ground, by the beat.
        #[serde(default)]
        rises: Vec<(f32, f32)>,
    },
    /// Falls, rises or flies from a beat to another: `n` to a beat out of a strip `wide` pixels wide.
    Shower {
        at: f32,
        to: f32,
        #[serde(default)]
        on: On,
        x: f32,
        up: f32,
        wide: f32,
        n: f32,
        color: (u8, u8, u8),
        /// Tiles a second to the right and up, and how it falls.
        #[serde(default)]
        go: (f32, f32),
        #[serde(default)]
        fall: f32,
        lasts: f32,
        #[serde(default)]
        size: f32,
        #[serde(default)]
        glow: f32,
    },
    /// A soft light in the air.
    Halo {
        at: f32,
        to: f32,
        #[serde(default)]
        on: On,
        x: f32,
        up: f32,
        size: f32,
        color: (u8, u8, u8),
        strong: f32,
    },
    /// All of the picture in one colour, gone again after so many beats.
    Flash {
        at: f32,
        long: f32,
        color: (u8, u8, u8),
        strong: f32,
    },
    /// Somebody lies dead, `x` tiles right of where the walker began, and their soul goes: the farewell of the game, its
    /// moments (still, leave, risen, looked, visited, apart, gone, end) in beats of the take.
    Farewell {
        look: u32,
        role: Role,
        x: f32,
        /// Tiles right of that spot, to whom it goes.
        visit: Option<f32>,
        clock: (f32, f32, f32, f32, f32, f32, f32, f32),
        /// How many pixels further up it goes than in the game.
        climb: f32,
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
        #[serde(default)]
        glow: f32,
        #[serde(default)]
        on: On,
    },
    /// The name of the game, `y` pixels above the feet, from this beat on, and how many times as large as it is.
    Name {
        at: f32,
        y: f32,
        #[serde(default = "one")]
        size: f32,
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
        let mut script = Self::parse(&text).map_err(|e| format!("{file}: {e}"))?;
        let own = Path::new(&file).with_file_name("art.ron");
        let art = if own.exists() { own } else { "assets/film/art.ron".into() };
        let text = std::fs::read_to_string(&art).map_err(|e| format!("{}: {e}", art.display()))?;
        script.album = Self::pictures(&text).map_err(|e| format!("{}: {e}", art.display()))?;
        Ok(script)
    }
    pub fn pictures(text: &str) -> Result<Album, String> {
        ron::from_str(text).map_err(|e| e.to_string())
    }
    pub fn parse(text: &str) -> Result<Self, String> {
        let how = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
        how.from_str(text).map_err(|e| e.to_string())
    }
    /// The film for a picture that stands upright: its own cuts, each a take of this one looked at from nearer or farther.
    pub fn upright(mut self) -> Result<Self, String> {
        let Some(story) = self.story.take() else { return Ok(self) };
        let mut takes: Vec<Take> = vec![];
        for c in story.cuts {
            let n = self.takes.iter().position(|t| t.name == c.take).ok_or(format!("no take {}", c.take))?;
            let old = &self.takes[n];
            let mut t = old.clone();
            (t.scene, t.start) = (c.scene, c.from);
            t.beats = c.beats.unwrap_or(old.beats - c.from);
            t.near = c.near.unwrap_or_default();
            t.pan = c.pan.unwrap_or_default();
            t.dip = c.dip.unwrap_or(t.dip);
            for thing in &mut t.things {
                if let (Thing::Name { y, size, .. }, Some(own)) = (thing, c.name) {
                    (*y, *size) = own;
                }
            }
            if matches!(t.set, Set::On) && takes.last().is_none_or(|l| l.scene != c.scene) {
                // It went on from a take that is left out here: its place, and all that was built there.
                let first = self.takes[..n].iter().rposition(|t| !matches!(t.set, Set::On)).unwrap_or(0);
                (t.set, t.world) = (self.takes[first].set.clone(), self.takes[first].world);
                t.lay = self.takes[first..=n].iter().flat_map(|t| t.lay.iter().cloned()).collect();
            }
            takes.push(t);
        }
        (self.rows, self.feet, self.takes) = (story.rows, story.feet, takes);
        Ok(self)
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
    /// Steps the walker has taken when a take begins: the same foot is in front before the cut and after it. Whoever stood
    /// still sets out with a whole step again, so that every foot comes down on the beat.
    pub fn steps(&self, take: usize) -> f32 {
        let before = |t: &Take| gone(&t.gait, t.start).1;
        let mut n = 0.0f32;
        for t in &self.takes[..take] {
            let end = t.start + t.beats;
            n += gone(&t.gait, end).1 - before(t);
            if pace(&t.gait, end).0 == 0.0 {
                n = n.round();
            }
        }
        n - self.takes.get(take).map_or(0.0, before)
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
/// Where a way with straight lines between its marks is at a beat.
pub fn along<const N: usize>(marks: &[(f32, [f32; N])], beat: f32) -> [f32; N] {
    let Some(i) = marks.iter().rposition(|m| m.0 <= beat) else {
        return marks.first().map_or([0.0; N], |m| m.1);
    };
    let (a, b) = (marks[i], marks[(i + 1).min(marks.len() - 1)]);
    let k = if b.0 > a.0 { (beat - a.0) / (b.0 - a.0) } else { 0.0 };
    std::array::from_fn(|n| a.1[n] + (b.1[n] - a.1[n]) * k)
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
