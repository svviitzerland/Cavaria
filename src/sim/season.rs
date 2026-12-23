//! The year. Four seasons worked out from the day count and one saved number, the day the year
//! began, so everyone sees the same season and nothing drifts. Lengths and curves are data
//! (`assets/data/seasons.ron`).
//!
//! `Now` is this moment of the year: every value the rest of the game asks for, worked out again a
//! few times a second and kept on the `World`, where the land, the weather and the drawing can
//! reach it. It is a pure function of the seed and the time. Nothing else may be put in it.
use super::body::DT;
use super::game::Game;
use super::rng::hash2;
use super::world::World;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Kinds of country on the surface (`World::climate_at`).
pub const LANDS: usize = 8;
/// Hours in a day: how finely the cold laid up in water is counted.
const HOURS: i64 = 24;
/// How far back the count starts when it is made afresh. Any land has either thawed right through
/// or frozen as hard as it ever does within this many days, so older days change nothing.
const LOOK_BACK: i64 = 60;

/// The season, in order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Season {
    #[default]
    Spring,
    Summer,
    Autumn,
    Winter,
}
impl Season {
    pub const ALL: [Season; 4] = [Season::Spring, Season::Summer, Season::Autumn, Season::Winter];
    pub fn def(self) -> &'static SeasonDef {
        &table().seasons[self as usize]
    }
}

/// What is said about a season.
#[derive(Clone, Debug, Deserialize)]
pub struct SeasonDef {
    pub name: String,
    /// Told when it begins.
    pub news: String,
    /// What to look forward to, and what to look out for.
    pub good: String,
    pub risk: String,
    pub color: [u8; 3],
}
/// How a land takes the year.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct LandDef {
    pub base: f32,
    pub up: f32,
    pub down: f32,
    pub noon: f32,
    pub night: f32,
    /// Share of its trees that shed their leaves.
    pub sheds: f32,
    /// How far its grass and herbs follow the year.
    pub grass: f32,
    pub bloom: f32,
    pub fog: f32,
}
/// The spring a world begins with.
#[derive(Clone, Copy, Debug, Deserialize)]
struct First {
    snow: f32,
    ahead: f64,
    until: f64,
}
#[derive(Clone, Copy, Debug, Deserialize)]
struct Oddity {
    one_in: u32,
    by: f32,
}
/// A line through the year, early to late in each season.
type Line = [f32; 12];
#[derive(Clone, Debug, Deserialize)]
pub struct Table {
    pub days: u32,
    pub freeze: f32,
    warm: Line,
    light: Line,
    rain: Line,
    storm: Line,
    fog: Line,
    wind: Line,
    grow: Line,
    berry: Line,
    leaf: Line,
    turned: Line,
    fresh: Line,
    bloom: Line,
    first: First,
    odd: Oddity,
    seasons: [SeasonDef; 4],
    pub lands: [LandDef; LANDS],
    /// What people call the warmth of the air, each up to so much of it, from bitter to scorching.
    air: Vec<(f32, String)>,
}
impl Table {
    pub fn air_name(&self, warm: f32) -> &str {
        self.air.iter().find(|a| warm < a.0).or(self.air.last()).map_or("", |a| &a.1)
    }
    /// Days in a year.
    pub fn year(&self) -> u32 {
        self.days * 4
    }
}
pub fn table() -> &'static Table {
    static T: OnceLock<Table> = OnceLock::new();
    T.get_or_init(|| {
        let src = include_str!("../../assets/data/seasons.ron");
        ron::from_str(src).unwrap_or_else(|e| panic!("seasons.ron: {e}"))
    })
}

/// 0 to 1 without a corner at either end.
pub(super) fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}
/// A line of the table at `turn` (0 to 1 through the year). Each value holds at the middle of its
/// third of a season, and the year slides from one to the next without a corner.
fn along(l: &[f32], turn: f32) -> f32 {
    let n = l.len();
    let p = turn * n as f32 - 0.5;
    let i = p.floor();
    let at = |k: i32| l[(i as i32 + k).rem_euclid(n as i32) as usize];
    let f = p - i;
    at(0) + (at(1) - at(0)) * f32::midpoint(f, ease(f))
}
/// 1 by day, 0 at night, smooth between, for an hour (0 is sunrise) and the hour night falls.
pub fn daylight(time: f32, dusk: f32) -> f32 {
    let down = 1.0 - ((time - (dusk - 0.10)) / 0.12).clamp(0.0, 1.0);
    let up = ((time - 0.955) / 0.045).clamp(0.0, 1.0).max(if time < 0.5 { 1.0 } else { 0.0 });
    down.max(up)
}

/// Cold laid up in the standing water of a land: how much has frozen, and how much of that has
/// melted since. Thickness follows from the two and the shape of the water (ice.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frost {
    pub grown: f32,
    pub melted: f32,
}
/// The most cold water can lay up.
const DEEPEST: f32 = 3.0;
/// The first skin on the smallest puddle comes at this much.
pub const FIRST_SKIN: f32 = 0.02;
/// Tiles of ice for the square root of the cold, and tiles lost for each measure of thaw: over
/// all, and more along the cracks where it comes apart into floes.
const GROWS: f32 = 1.9;
const THAWS: f32 = 4.0;
const CRACKS: f32 = 2.6;
/// With growth under the open sky below this it is no use to sow or to wait for a harvest.
const RESTS: f32 = 0.3;
impl Frost {
    /// Some time, in days, in air this warm.
    fn pass(&mut self, air: f32, days: f32) {
        let f = table().freeze;
        if air < f {
            // What had begun to melt takes first, and quicker than new ice.
            let cold = (f - air) * days;
            let back = self.melted.min(cold * 2.0);
            self.melted -= back;
            self.grown = (self.grown + cold - back * 0.5).min(DEEPEST);
        } else if self.grown > 0.0 {
            self.melted += (air - f) * days;
            if self.melted >= GROWS * (self.grown - FIRST_SKIN).max(0.0).sqrt() / THAWS {
                *self = Frost::default();
            }
        }
    }
    /// How thick ice stands, in tiles, where water takes `need` cold before it freezes at all.
    /// `crack` is 1 where the ice comes apart first in a thaw and 0 in the heart of a floe.
    pub fn thick(self, need: f32, crack: f32) -> f32 {
        let g = self.grown - need;
        if g <= 0.0 {
            return 0.0;
        }
        (GROWS * g.sqrt() - self.melted * (THAWS + crack * CRACKS)).max(0.0)
    }
    pub fn none(self) -> bool {
        self.grown <= 0.0
    }
}

/// A day out of character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Odd {
    Snap,
    Mild,
    Heat,
    Cool,
}
impl Odd {
    pub fn label(self) -> &'static str {
        ["Cold snap", "Mild spell", "Heat wave", "Cool day"][self as usize]
    }
    fn news(self) -> &'static str {
        [
            "Far colder than it should be. It passes by tomorrow.",
            "Warm for the time of year. Ice will be thin today.",
            "The hottest day in a while. It passes by tomorrow.",
            "Clouds took the heat away for a day.",
        ][self as usize]
    }
}

/// This moment of the year. See the top of the file.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    /// Days since the year began, with the hour as the fraction.
    pub t: f64,
    /// How far through the year, 0 to 1.
    pub turn: f32,
    pub season: Season,
    /// Early, full or late: 0, 1 or 2.
    pub part: u8,
    /// Day of the season, from 1, and the year, from 1.
    pub day: u32,
    pub year: i32,
    pub odd: Option<Odd>,
    /// Added to the hour night falls.
    pub light: f32,
    pub rain: f32,
    pub storm: f32,
    pub fog: f32,
    pub wind: f32,
    pub grow: f32,
    pub berry: f32,
    pub leaf: f32,
    pub turned: f32,
    pub fresh: f32,
    pub bloom: f32,
    /// 1 by day, 0 at night.
    pub day_k: f32,
    /// Warmth of the open air in each land at this hour.
    pub air: [f32; LANDS],
    /// The same without the hour, for things that go by the day.
    pub mean: [f32; LANDS],
    pub frost: [Frost; LANDS],
    /// The frost at the last full hour, and which hour that was.
    hour: i64,
    at_hour: [Frost; LANDS],
    /// What the hours were counted for. Another world is counted afresh.
    of: (u64, bool),
}
impl Default for Now {
    fn default() -> Self {
        Now {
            t: 0.0,
            turn: 0.0,
            season: Season::Spring,
            part: 0,
            day: 1,
            year: 1,
            odd: None,
            light: 0.0,
            rain: 0.27,
            storm: 0.18,
            fog: 1.0,
            wind: 1.0,
            grow: 1.0,
            berry: 1.0,
            leaf: 1.0,
            turned: 0.0,
            fresh: 0.0,
            bloom: 0.0,
            day_k: 1.0,
            air: std::array::from_fn(|i| table().lands[i].base),
            mean: std::array::from_fn(|i| table().lands[i].base),
            frost: [Frost::default(); LANDS],
            hour: -1_000_000,
            at_hour: [Frost::default(); LANDS],
            of: (0, false),
        }
    }
}

/// The hour night falls when days are neither long nor short.
fn plain_dusk(long_nights: bool) -> f32 {
    if long_nights { 0.58 } else { 0.68 }
}
/// How much later night falls on the day of `t`. It is the same all day long, so whatever waits for
/// dusk never sees it move.
fn light(t: f64) -> f32 {
    along(&table().light, turn_of(t.floor() + 0.5))
}
/// The hour night falls on the day of `t`.
fn dusk(long_nights: bool, t: f64) -> f32 {
    plain_dusk(long_nights) + light(t)
}
/// How far day `day` is out of character, and how. None in the first days of a world.
fn odd_day(seed: u64, day: i64) -> Option<(Odd, f32)> {
    let t = table();
    if day < 3 {
        return None;
    }
    let h = hash2(day as i32 ^ (seed as i32).rotate_left(9), (seed >> 32) as i32 ^ 0x5ea5);
    if !h.is_multiple_of(t.odd.one_in) {
        return None;
    }
    let h = h / t.odd.one_in;
    let warm = h.is_multiple_of(2);
    let by = t.odd.by * (0.7 + (h / 2 % 100) as f32 * 0.003);
    let summer = day.rem_euclid(i64::from(t.year())) / i64::from(t.days) == 1;
    Some(match (summer, warm) {
        (true, true) => (Odd::Heat, by),
        (true, false) => (Odd::Cool, -by),
        (false, true) => (Odd::Mild, by),
        (false, false) => (Odd::Snap, -by),
    })
}
fn turn_of(t: f64) -> f32 {
    let year = f64::from(table().year());
    (t.rem_euclid(year) / year) as f32
}
/// What the time of year adds to warmth at `t`, odd days and all. An odd day comes on through the
/// morning and is over by the next.
fn swing(seed: u64, t: f64) -> f32 {
    let day = t.floor();
    let f = (t - day) as f32;
    let odd = odd_day(seed, day as i64).map_or(0.0, |o| o.1 * ease(f * 5.0).min(ease((1.0 - f) * 5.0)));
    along(&table().warm, turn_of(t)) + odd
}
fn air(land: usize, swing: f32, day: f32) -> f32 {
    let l = &table().lands[land];
    let s = swing * if swing > 0.0 { l.up } else { l.down };
    l.base + s + l.night + (l.noon - l.night) * day
}
/// All lands at `t`: warmth of the air.
fn airs(seed: u64, long_nights: bool, t: f64) -> [f32; LANDS] {
    let day = daylight((t - t.floor()) as f32, dusk(long_nights, t));
    let s = swing(seed, t);
    std::array::from_fn(|i| air(i, s, day))
}

impl Now {
    /// Noon of a day of a world, counted from its first one, and the snow that lies in each land then, for a world nobody
    /// plays yet.
    pub fn noon(seed: u64, day: u32) -> (Now, [f32; LANDS]) {
        let now = Now::at(&Now::default(), seed, false, f64::from(day) + 0.3);
        let snow = now.snow();
        (now, snow)
    }
    /// How deep snow lies in each land when nobody has kept count: what the frost there says. A world does not begin with
    /// a winter: where its first day thaws little is left of it, and nothing on the next.
    fn snow(&self) -> [f32; LANDS] {
        let y = table();
        let (early, left) = (self.t < f64::from(y.days), (y.first.snow * (1.0 - self.t as f32)).max(0.0));
        let first = airs(self.of.0, self.of.1, 0.3);
        std::array::from_fn(|i| {
            let f = self.frost[i];
            let lies = ((f.grown * 1.4).min(1.0) - f.melted * 5.0).clamp(0.0, 1.0);
            if early && first[i] > y.freeze { lies.min(left) } else { lies }
        })
    }
    /// Its day of the year, from 0.
    pub fn date(&self) -> u32 {
        table().days * self.season as u32 + self.day - 1
    }
    /// The year at `t` days in a world. `was` saves counting from the start when it is close by.
    pub fn at(was: &Now, seed: u64, long_nights: bool, t: f64) -> Now {
        let y = table();
        let turn = turn_of(t);
        // Leaves and young green are ahead in the first spring of a world.
        let ahead = turn_of(t + y.first.ahead * (1.0 - t / y.first.until).clamp(0.0, 1.0));
        let third = ((turn * 12.0) as usize).min(11);
        let day = t.floor() as i64;
        let day_k = daylight((t - t.floor()) as f32, dusk(long_nights, t));
        let s = swing(seed, t);
        let hour = (t * HOURS as f64).floor() as i64;
        let of = (seed, long_nights);
        // On from where the last count was, or again from long enough ago.
        let near = was.of == of && (0..=HOURS).contains(&(hour - was.hour));
        let (mut h, mut frost) = if near {
            (was.hour, was.at_hour)
        } else {
            (hour - LOOK_BACK * HOURS, [Frost::default(); LANDS])
        };
        while h < hour {
            let a = airs(seed, long_nights, (h as f64 + 0.5) / HOURS as f64);
            for (f, a) in frost.iter_mut().zip(a) {
                f.pass(a, 1.0 / HOURS as f32);
            }
            h += 1;
        }
        let at_hour = frost;
        let part = (t * HOURS as f64 - hour as f64) as f32 / HOURS as f32;
        let a: [f32; LANDS] = std::array::from_fn(|i| air(i, s, day_k));
        for (f, a) in frost.iter_mut().zip(a) {
            f.pass(a, part);
        }
        Now {
            t,
            turn,
            season: Season::ALL[third / 3],
            part: (third % 3) as u8,
            day: (day.rem_euclid(i64::from(y.days))) as u32 + 1,
            year: day.div_euclid(i64::from(y.year())) as i32 + 1,
            odd: odd_day(seed, day).map(|o| o.0),
            light: light(t),
            rain: along(&y.rain, turn),
            storm: along(&y.storm, turn),
            fog: along(&y.fog, turn),
            wind: along(&y.wind, turn),
            grow: along(&y.grow, turn),
            berry: along(&y.berry, turn),
            leaf: along(&y.leaf, ahead),
            turned: along(&y.turned, turn),
            fresh: along(&y.fresh, ahead),
            bloom: along(&y.bloom, turn),
            day_k,
            air: a,
            mean: std::array::from_fn(|i| air(i, s, 0.5)),
            frost,
            hour,
            at_hour,
            of,
        }
    }
    /// A world without seasons: every day like every other. Only the hour is felt.
    fn still(long_nights: bool, time: f32) -> Now {
        let day_k = daylight(time, plain_dusk(long_nights));
        Now {
            day_k,
            air: std::array::from_fn(|i| table().lands[i].base + (day_k - 0.5) * 0.3),
            ..Now::default()
        }
    }
    /// How warm a land usually is so many days from now, without the odd days.
    pub fn usual(&self, land: usize, days: f64) -> f32 {
        air(land, along(&table().warm, turn_of(self.t + days)), 0.5)
    }
    /// "Early spring", "Summer", "Late autumn".
    pub fn title(&self) -> String {
        let name = &self.season.def().name;
        match self.part {
            0 => format!("Early {}", name.to_lowercase()),
            1 => name.clone(),
            _ => format!("Late {}", name.to_lowercase()),
        }
    }
    /// A line of four values, each for the middle of a season, at this moment.
    pub fn along(&self, l: &[f32; 4]) -> f32 {
        along(l, self.turn)
    }
    /// Days until a season next begins; 0 while it lasts.
    pub fn until(&self, s: Season) -> u32 {
        let (t, today) = (table(), self.date());
        let first = t.days * s as u32;
        if self.season == s { 0 } else { (first + t.year() - today) % t.year() }
    }
    /// Is it a time of rest for everything under the open sky, so many days from now?
    pub fn rests(&self, days: f64) -> bool {
        along(&table().grow, turn_of(self.t + days)) < RESTS
    }
}

/// What a save keeps of the year.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Year {
    /// The day the first year began, so that a new world and an old save both begin in spring.
    pub start: Option<i32>,
    /// No seasons: every day is like every other. For comparing the two.
    pub still: bool,
    /// How deep the snow lies in each land, 0 to 1.
    pub snow: [f32; LANDS],
    /// The last day anything about the year was told.
    pub told: u32,
    /// Openings somebody made in the ice (ice.rs).
    pub holes: Vec<super::ice::Hole>,
    /// Holes in roofs seen to since autumn (ready.rs). Whoever opens one again wants it open.
    pub mended: Vec<(i32, i32)>,
    /// What was said about the winter today: what it was about, and which line.
    #[serde(skip)]
    pub said: Vec<(u8, u8)>,
    /// When thin ice was last told of in words.
    #[serde(skip)]
    pub warned: Option<u64>,
}

/// Air colder than this brings snow instead of rain.
pub const SLEET: f32 = -0.18;
/// Seconds between looks at the snow.
const SNOW_EVERY: u64 = 120;

impl Game {
    /// The year as the world has it now. Asked for on loading, on a guest's copy, and a few times a
    /// second while the world runs.
    pub fn now_fit(&mut self) {
        let long = self.world.omen == super::world::Omen::LongNights;
        let y = &self.ext.year;
        self.world.now = if y.still {
            Now::still(long, self.time)
        } else {
            let start = y.start.unwrap_or(self.day as i32);
            let t = f64::from(self.day as i32 - start) + f64::from(self.time);
            Now::at(&self.world.now, self.world.seed, long, t)
        };
    }
    /// Sets the year going in a world that has none yet.
    pub(super) fn year_fit(&mut self) {
        if self.ext.year.start.is_none() {
            self.ext.year.start = Some(self.day as i32);
            self.ext.year.told = self.day;
            self.now_fit();
            self.ext.year.snow = self.world.now.snow();
            self.ice_settle_all();
        }
        self.now_fit();
    }
    /// Moves the world to a day of the year (0 is the first of spring), for looking at and testing.
    /// The snow and the ice become what they would be.
    pub fn set_date(&mut self, day: f32) {
        self.time = day.fract();
        self.ext.year.start = Some(self.day as i32 - day as i32);
        self.ext.year.told = self.day;
        self.now_fit();
        self.ext.year.snow = self.world.now.snow();
        self.ice_settle_all();
    }

    pub(super) fn season_tick(&mut self) {
        if self.tick.is_multiple_of(10) {
            self.now_fit();
        }
        if self.ext.year.still {
            return;
        }
        if self.tick.is_multiple_of(SNOW_EVERY) {
            self.snow_tick();
        }
        if self.ext.year.told != self.day {
            self.ext.year.told = self.day;
            self.now_fit();
            self.year_news();
            self.winter_morning();
        }
    }
    /// Snow piles up where it falls and goes when it is warm, sooner in the rain.
    fn snow_tick(&mut self) {
        let (now, rain) = (self.world.now, self.ext.nature.weather.rain);
        let secs = SNOW_EVERY as f32 * DT;
        for (i, s) in self.ext.year.snow.iter_mut().enumerate() {
            let a = now.air[i];
            if a < SLEET && rain > 0.2 && i != 3 {
                *s = (*s + rain * 0.0065 * secs).min(1.0);
            }
            let warm = a - table().freeze;
            if warm > 0.0 && *s > 0.0 {
                *s = (*s - warm * 0.0085 * (1.0 + rain) * secs).max(0.0);
            }
        }
    }
    /// What the morning brings: a new season, a warning, a day out of character.
    fn year_news(&mut self) {
        let now = self.world.now;
        let blue = Season::Winter.def().color;
        if now.day == 1 {
            let s = now.season.def();
            self.toast(s.name.clone(), s.news.clone(), s.color);
            return;
        }
        match now.until(Season::Winter) {
            3 => {
                let t = format!("{} Nothing grows outside until spring.", self.winter_words());
                self.toast("Winter in three days", t, blue);
            }
            1 => {
                let t = format!("{} New ice is thin, so stay off the lakes at first.", self.winter_words());
                self.toast("Winter tomorrow", t, blue);
            }
            _ => {
                if let Some(o) = now.odd {
                    let c = if matches!(o, Odd::Snap | Odd::Cool) { blue } else { [255, 206, 120] };
                    self.toast(o.label(), o.news(), c);
                }
            }
        }
    }
}

impl World {
    /// Cold in the air over a column since a moment (`Now::t`), as water counts it. Stops
    /// counting at `most`.
    pub fn chill(&self, x: i32, since: f32, most: f32) -> f32 {
        /// Looks a day.
        const FINE: f64 = 96.0;
        let land = usize::from(self.climate_at(x)) % LANDS;
        let long = self.omen == super::world::Omen::LongNights;
        let to = self.now.t;
        // Nothing takes longer than this to close, if it closes at all.
        let mut t = f64::from(since).max(to - 8.0);
        let mut sum = 0.0;
        while t < to && sum < most {
            let step = (to - t).min(1.0 / FINE);
            let at = t + step * 0.5;
            let day = daylight((at - at.floor()) as f32, dusk(long, at));
            let a = air(land, swing(self.seed, at), day);
            sum += (table().freeze - a).max(0.0) * step as f32;
            t += step;
        }
        sum
    }
    /// The frost in the water at a column. Where two lands meet it goes from one to the other over
    /// a few steps, so a lake across the border is not cut in two.
    pub fn frost_at(&self, x: i32) -> Frost {
        let mut f = Frost::default();
        for d in [-16, -8, 0, 8, 16] {
            let g = self.now.frost[usize::from(self.climate_at(x + d)) % LANDS];
            f.grown += g.grown * 0.2;
            f.melted += g.melted * 0.2;
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::clime::{COLD, HOT};
    use glam::vec2;

    fn at(seed: u64, t: f64) -> Now {
        Now::at(&Now::default(), seed, false, t)
    }

    #[test]
    fn the_year_goes_round_gently() {
        let y = table();
        assert_eq!(y.year(), 24);
        let names: Vec<String> = (0..12).map(|k| at(3, f64::from(k) * 2.0 + 0.5).title()).collect();
        assert_eq!(names[..3], ["Early spring", "Spring", "Late spring"]);
        assert_eq!(names[11], "Late winter");
        assert_eq!((at(3, 0.2).day, at(3, 6.2).day, at(3, 23.9).day), (1, 1, 6));
        assert_eq!((at(3, 25.0).year, at(3, 25.0).season), (2, Season::Spring));
        assert_eq!(at(3, 17.5).until(Season::Winter), 1);
        // No value jumps from one hour to the next, at the turn of the year least of all.
        let all = |n: &Now| {
            [n.light, n.rain, n.storm, n.fog, n.grow, n.berry, n.leaf, n.turned, n.fresh, n.bloom, n.mean[0]]
        };
        let mut was = all(&at(3, 0.0));
        for h in 1..=24 * 24 {
            let now = all(&at(3, f64::from(h) / 24.0));
            for (a, b) in was.iter().zip(now) {
                assert!((a - b).abs() < 0.09, "hour {h}: {a} to {b}");
            }
            was = now;
        }
        // Long days in summer and short ones in winter, never by much.
        let light: Vec<f32> = (0..24).map(|d| at(3, f64::from(d) + 0.5).light).collect();
        assert!(light[8] > 0.03 && light[20] < -0.04 && light.iter().all(|l| l.abs() < 0.06));
    }

    #[test]
    fn lands_take_the_year_each_in_their_own_way() {
        // Warmest and coldest hour of a land in summer and in winter, over some years.
        let span = |land: usize, from: u32, to: u32| {
            let (mut lo, mut hi) = (9.0f32, -9.0f32);
            for h in from * 24..to * 24 {
                let a = at(5, f64::from(h) / 24.0).air[land];
                (lo, hi) = (lo.min(a), hi.max(a));
            }
            (lo, hi)
        };
        let green = (span(0, 6, 12), span(0, 18, 24));
        assert!(green.0.0 > 0.0 && green.1.1 < 0.0, "green woods: {green:?}");
        assert!(green.1.0 < COLD, "a winter night in the green woods is bitter");
        let snow = (span(1, 6, 12), span(1, 18, 24));
        assert!(snow.0.1 < 0.35 && snow.1.1 < COLD, "snow country: {snow:?}");
        let dunes = span(3, 6, 12);
        assert!(dunes.1 > HOT + 0.2 && dunes.0 < 0.3, "dunes burn by day and cool by night: {dunes:?}");
        assert!(span(3, 18, 24).0 < COLD + 0.1, "and freeze on a winter night");
    }

    #[test]
    fn it_is_mild_below_all_year() {
        let mut g = (1..99).map(Game::new).find(|g| g.world.climate == 0).expect("a home in the green woods");
        let x = g.world.hearth.0 + 14;
        let top = g.world.surface_at(x) as f32;
        let deep = |g: &Game| g.warmth(vec2(x as f32 + 0.5, top + 12.0));
        let out = |g: &Game| g.warmth(vec2(x as f32 + 0.5, top - 0.5));
        g.set_date(20.8);
        let winter = (out(&g), deep(&g));
        g.set_date(8.4);
        let summer = (out(&g), deep(&g));
        assert!(winter.0 < COLD && winter.1 > -0.1, "winter: {winter:?}");
        assert!(summer.0 > summer.1 + 0.2 && summer.1 < 0.15, "summer: {summer:?}");
        assert!((winter.1 - summer.1).abs() < 1e-3, "the deep does not know the season");
        // It comes on over the first rows, never at one of them.
        g.set_date(20.8);
        let rows: Vec<f32> = (0..14).map(|d| g.warmth(vec2(x as f32 + 0.5, top + d as f32 + 0.5))).collect();
        for w in rows.windows(2) {
            assert!(w[1] >= w[0] - 1e-3 && w[1] - w[0] < 0.2, "{rows:?}");
        }
    }

    #[test]
    fn counting_on_and_counting_afresh_agree() {
        // The frost of a watched world is the frost of one that was away for years.
        for seed in [1, 9] {
            let mut n = at(seed, 0.0);
            for h in 1..24 * 24 * 3 * 2 {
                let t = f64::from(h) / 48.0;
                n = Now::at(&n, seed, false, t);
                if h % 37 == 0 {
                    assert_eq!(n.frost, at(seed, t).frost, "seed {seed} day {t}");
                }
            }
        }
    }

    #[test]
    fn water_freezes_in_winter_and_thaws_in_spring() {
        let grown = |land: usize, day: f64| {
            let f = at(4, day).frost[land];
            (f.grown, f.melted)
        };
        assert_eq!(grown(0, 9.0).0, 0.0, "nothing is frozen in the green woods in summer");
        assert!(grown(0, 22.5).0 > 0.6, "{:?}", grown(0, 22.5));
        assert_eq!(grown(0, 5.0).0, 0.0, "and it is over well before summer");
        assert!(grown(1, 22.5).0 > 2.5 && grown(1, 10.0).0 > 0.0, "snow country barely thaws");
        assert_eq!(grown(7, 21.0).0, 0.0, "the ash never freezes");
        // The dunes: a skin before dawn, gone by noon.
        assert!(grown(3, 20.96).0 > 0.0 && grown(3, 21.5).0 == 0.0);
    }

    #[test]
    fn a_world_begins_with_spring_and_not_with_the_end_of_a_winter() {
        let mut g = Game::new(7);
        // Little snow where the first day thaws. Snow country and the high peaks keep theirs.
        let (first, warm) = (g.ext.year.snow, [0, 2, 4, 5]);
        assert!(warm.iter().all(|i| (0.1..0.4).contains(&first[*i])), "{first:?}");
        assert!(first[1] == 1.0 && first[6] > 0.9, "{first:?}");
        assert!(g.world.now.leaf > 0.5 && g.world.now.fresh > 0.7);
        // It is gone before the first night.
        g.ext.nature.weather.rain = 0.0;
        while g.time < 0.68 {
            g.time += SNOW_EVERY as f32 * DT / crate::sim::game::DAY_SECS;
            g.now_fit();
            g.snow_tick();
        }
        assert!(warm.iter().all(|i| g.ext.year.snow[*i] == 0.0), "{:?}", g.ext.year.snow);
        // The next spring comes after a winter: snow and bare boughs on its first morning.
        g.set_date(24.03);
        assert!(warm.iter().all(|i| g.ext.year.snow[*i] > 0.9), "{:?}", g.ext.year.snow);
        assert!(g.world.now.leaf < 0.3);
    }

    #[test]
    fn some_days_are_out_of_character() {
        let kinds: std::collections::HashSet<_> =
            (0..200).filter_map(|d| odd_day(7, d).map(|o| o.0 as u8)).collect();
        assert_eq!(kinds.len(), 4, "every kind turns up");
        let n = (0..2400).filter(|d| odd_day(7, *d).is_some()).count();
        assert!((200..600).contains(&n), "{n} in a hundred years");
        assert_ne!(
            (0..60).map(|d| odd_day(1, d)).collect::<Vec<_>>(),
            (0..60).map(|d| odd_day(2, d)).collect::<Vec<_>>()
        );
        assert!((0..3).all(|d| odd_day(7, d).is_none()));
    }

    #[test]
    fn a_world_can_be_held_still() {
        let mut g = Game::new(3);
        g.ext.year.still = true;
        for day in [1, 8, 20] {
            g.day = day;
            g.time = 0.3;
            g.now_fit();
            assert!((g.world.now.air[0] - 0.25).abs() < 1e-5 && g.world.now.frost[1].none());
            assert!(
                (g.night_start()
                    - if g.world.omen == crate::sim::world::Omen::LongNights { 0.58 } else { 0.68 })
                .abs()
                    < 1e-6
            );
        }
    }

    #[test]
    fn people_are_told_of_winter_in_time() {
        let mut g = Game::new(3);
        let mut heard = vec![];
        for d in 1..24 {
            g.day = 1 + d;
            g.time = 0.0;
            g.season_tick();
            for f in g.fx.drain(..) {
                if let crate::sim::game::Fx::Toast { title, .. } = f {
                    heard.push((d, title));
                }
            }
        }
        let day = |what: &str| heard.iter().find(|h| h.1 == what).map(|h| h.0);
        assert_eq!(
            (day("Winter in three days"), day("Winter tomorrow"), day("Winter")),
            (Some(15), Some(17), Some(18))
        );
        assert_eq!((day("Summer"), day("Autumn")), (Some(6), Some(12)));
    }
}
