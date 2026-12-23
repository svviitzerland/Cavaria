//! The air over the far country: the colours of the sky and the light on the land, by the hour and the weather.
//! The hours are a table, `assets/data/sky.ron`.
use crate::sim::rng::Rng;
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, vec2};
use serde::Deserialize;
use std::f32::consts::PI;
use std::sync::LazyLock;

/// The air at one hour, as the table has it. Colours are turned into light when it is read.
#[derive(Clone, Copy, Deserialize)]
struct Hour {
    at: f32,
    sky: [[f32; 3]; 4],
    haze: [f32; 3],
    mist: [f32; 3],
    thick: f32,
    reach: f32,
    even: [f32; 3],
    beam: [f32; 3],
    glow: [f32; 3],
    stars: f32,
}
/// How one evening differs from the next: shares of red, green and blue that are left of the sky overhead, of the
/// sky at the horizon, and of the light of the low sun.
#[derive(Clone, Copy, Deserialize)]
struct Mood {
    high: [f32; 3],
    low: [f32; 3],
    beam: [f32; 3],
}
/// The light of a season at its middle. The shares count all day long.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Season {
    high: [f32; 3],
    low: [f32; 3],
    beam: [f32; 3],
    /// Of the daylight on what is close by.
    pub near: [f32; 3],
    /// How high the sun gets, 1 to the top of the picture.
    climbs: f32,
    /// How much of the afternoon the evening takes.
    pub evening: f32,
    mist: f32,
    /// How much of the sky high thin cloud makes pale on a common day.
    veil: f32,
}
impl Season {
    /// A world without a year.
    const NONE: Season = Season {
        high: [1.0; 3],
        low: [1.0; 3],
        beam: [1.0; 3],
        near: [1.0; 3],
        climbs: 1.0,
        evening: 0.0,
        mist: 1.0,
        veil: 0.0,
    };
    /// The light at a part of the year, 0 to 1. None: every day is like every other.
    pub fn at(turn: Option<f32>) -> Season {
        let Some(turn) = turn else { return Season::NONE };
        let p = turn * 4.0 - 0.5;
        let k = |d: i32| &TABLE.seasons[(p.floor() as i32 + d).rem_euclid(4) as usize];
        let (a, b, t) = (k(0), k(1), smooth(0.0, 1.0, p - p.floor()));
        Season {
            high: mix(a.high, b.high, t),
            low: mix(a.low, b.low, t),
            beam: mix(a.beam, b.beam, t),
            near: mix(a.near, b.near, t),
            climbs: lerp(a.climbs, b.climbs, t),
            evening: lerp(a.evening, b.evening, t),
            mist: lerp(a.mist, b.mist, t),
            veil: lerp(a.veil, b.veil, t),
        }
    }
}
#[derive(Deserialize)]
struct Table {
    hours: Vec<Hour>,
    rain: Hour,
    sand: Hour,
    seasons: [Season; 4],
    moods: Vec<Mood>,
}
static TABLE: LazyLock<Table> = LazyLock::new(|| {
    let src = include_str!("../../assets/data/sky.ron");
    let mut t: Table = ron::from_str(src).unwrap_or_else(|e| panic!("sky.ron: {e}"));
    t.hours.iter_mut().chain([&mut t.rain, &mut t.sand]).for_each(Hour::develop);
    t
});

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| lerp(a[i], b[i], t))
}
pub(super) fn lum(c: [f32; 3]) -> f32 {
    c[0] * 0.26 + c[1] * 0.60 + c[2] * 0.14
}
pub fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Hour {
    /// Turns the colours of the table into light.
    fn develop(&mut self) {
        for c in self.sky.iter_mut().chain([&mut self.haze, &mut self.mist]) {
            *c = c.map(|v| (v / 255.0).powf(2.2));
        }
    }
    /// The hour as this day has it, `much` of it.
    fn tint(mut self, mood: &Mood, much: f32) -> Hour {
        let by = |c: &mut [f32; 3], m: [f32; 3]| *c = std::array::from_fn(|i| c[i] * lerp(1.0, m[i], much));
        for (i, c) in self.sky.iter_mut().enumerate() {
            by(c, mix(mood.high, mood.low, i as f32 / 3.0));
        }
        by(&mut self.haze, mix(mood.high, mood.low, 0.6));
        by(&mut self.mist, mood.low);
        by(&mut self.beam, mood.beam);
        self
    }
    fn mix(&self, b: &Hour, t: f32) -> Hour {
        Hour {
            at: lerp(self.at, b.at, t),
            sky: std::array::from_fn(|i| mix(self.sky[i], b.sky[i], t)),
            haze: mix(self.haze, b.haze, t),
            mist: mix(self.mist, b.mist, t),
            thick: lerp(self.thick, b.thick, t),
            reach: lerp(self.reach, b.reach, t),
            even: mix(self.even, b.even, t),
            beam: mix(self.beam, b.beam, t),
            glow: mix(self.glow, b.glow, t),
            stars: lerp(self.stars, b.stars, t),
        }
    }
    /// The same air with `k` times the light in it.
    fn dimmed(&self, k: f32) -> Hour {
        let f = |c: [f32; 3]| c.map(|v| v * k);
        Hour {
            sky: self.sky.map(f),
            haze: f(self.haze),
            mist: f(self.mist),
            even: f(self.even),
            beam: f(self.beam),
            glow: f(self.glow),
            ..*self
        }
    }
    /// The air at an hour of the table, from 0 to 2.
    fn of(at: f32) -> Hour {
        let h = &TABLE.hours;
        let i = h.iter().rposition(|k| k.at <= at).unwrap_or(0);
        let (a, b) = (&h[i], &h[(i + 1) % h.len()]);
        let end = if b.at > a.at { b.at } else { b.at + 2.0 };
        a.mix(b, ((at - a.at) / (end - a.at)).clamp(0.0, 1.0))
    }
}

/// What the sky depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Now {
    /// The world and its day: no two evenings are alike.
    pub seed: u64,
    pub day: u32,
    /// Part of the day, and the part at which night falls.
    pub clock: f32,
    pub night: f32,
    /// How far through the year it is, 0 to 1. None: a world without seasons.
    pub turn: Option<f32>,
    pub rain: f32,
    pub storm: f32,
    pub fog: f32,
    /// How bright the northern sky is lit.
    pub north: f32,
    /// How much of the land around is dunes: there the wind brings sand instead of rain.
    pub dune: f32,
    /// Lightning: x as a share of the picture, seed, strength.
    pub bolt: [f32; 3],
    /// Size of the picture, and the row of the horizon in it.
    pub view: Vec2,
    pub horizon: f32,
}

/// The air of one moment as the shaders want it. The fourth lanes hold single numbers.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct Air {
    /// w how much air the eye goes through on its way to the far country, 1 on a clear day.
    pub sky: [[f32; 4]; 4],
    /// w how much mist there is.
    pub haze: [f32; 4],
    /// w how many stars show.
    pub mist: [f32; 4],
    /// w where the light comes from: 0 all from the west .. 1 all from the east.
    pub even: [f32; 4],
    /// w the row of the horizon.
    pub beam: [f32; 4],
    /// w how wet it is.
    pub glow: [f32; 4],
    /// Sun and moon: place in the picture, how much of their light comes through, and for the moon its age.
    pub sun: [f32; 4],
    pub moon: [f32; 4],
    pub bolt: [f32; 4],
}

/// The sun comes up at this part of the day.
const DAWN: f32 = 0.955;

/// The hour of the table: 0 to 1 while the sun is up, 1 to 2 while it is not.
fn hour(clock: f32, night: f32) -> f32 {
    let set = night + 0.005;
    let day = set + 1.0 - DAWN;
    let gone = (clock - DAWN).rem_euclid(1.0);
    if gone < day { gone / day } else { 1.0 + (gone - day) / (1.0 - day) }
}
/// The hour of the table in a season where the evening takes more of the afternoon.
fn drawn(at: f32, evening: f32) -> f32 {
    if (0.5..1.0).contains(&at) { 0.5 + 0.5 * (at * 2.0 - 1.0).powf(1.0 - 0.42 * evening) } else { at }
}

/// Colours the morning and the evening as this day of this world has them. By day and at night all are alike.
fn today(hour: Hour, at: f32, n: &Now) -> Hour {
    let evening = smooth(0.70, 0.90, at) * smooth(1.16, 1.06, at);
    let morning = smooth(1.84, 1.94, at) + smooth(0.24, 0.06, at);
    // The sun of a morning comes up before the day is counted.
    let (much, day) = if evening > 0.0 {
        (evening, n.day * 2)
    } else {
        (morning, (n.day + u32::from(n.clock > 0.5)) * 2 + 1)
    };
    if much <= 0.0 {
        return hour;
    }
    let mut die = Rng::new(n.seed ^ (u64::from(day) << 24));
    // Always two different ones, or every fifth evening would be one of the few plain ones.
    let n = TABLE.moods.len() as i32;
    let first = die.int(0, n);
    let [a, b] = [first, (first + die.int(1, n)) % n].map(|i| &TABLE.moods[i as usize]);
    let some = die.range(0.08, 0.5);
    let mood = Mood {
        high: mix(a.high, b.high, some),
        low: mix(a.low, b.low, some),
        beam: mix(a.beam, b.beam, some),
    };
    hour.tint(&mood, much)
}

/// How thick the high thin cloud of this hour is, 0 to 1, where a common day of the season has `veil` of it. Every day
/// draws its own share, and over night one goes over into the next.
fn thin(n: &Now, veil: f32) -> f32 {
    let share = |day: u32| Rng::new(n.seed ^ (u64::from(day) << 20) ^ 0x7E11).range(0.3, 1.7);
    (veil * lerp(share(n.day), share(n.day + 1), smooth(0.70, 0.95, n.clock))).min(1.0)
}

/// A place on the arch that sun and moon take across the picture, `way` of it gone.
fn arch(way: f32, view: Vec2, horizon: f32, top: f32) -> Vec2 {
    let low = horizon + 8.0;
    vec2(view.x * (0.08 + 0.84 * way), low - (way.clamp(0.0, 1.0) * PI).sin() * (low - top))
}

impl Air {
    pub fn new(n: &Now) -> Self {
        let year = Season::at(n.turn);
        let gone = hour(n.clock, n.night);
        let at = drawn(gone, year.evening);
        let tint = Mood { high: year.high, low: year.low, beam: year.beam };
        let mut clear = today(Hour::of(at), at, n).tint(&tint, 1.0);
        clear.thick *= year.mist;
        // High thin cloud takes the light of the horizon up over the whole sky and spreads the sunlight.
        let veil = thin(n, year.veil);
        let milk = mix(clear.sky[3], [lum(clear.sky[3]); 3], 0.5).map(|v| v * 0.8);
        for (c, share) in clear.sky.iter_mut().zip([0.60, 0.52, 0.36, 0.15]) {
            *c = mix(*c, milk, veil * share);
        }
        clear.even = std::array::from_fn(|i| clear.even[i] + 0.10 * veil * clear.beam[i]);
        clear.beam = clear.beam.map(|v| v * (1.0 - 0.22 * veil));
        clear.stars *= 1.0 - 0.5 * veil;
        // Rain takes the light of the hour with it. Over the dunes it is sand that flies.
        let bright = lum(clear.sky[3]) / lum(Hour::of(0.5).sky[3]);
        // Even a little rain falls from a covered sky.
        let cover = |v: f32| 1.0 - (1.0 - v).powi(2);
        let (wet, sand) = (cover(n.rain * (1.0 - n.dune * 0.85)), cover(n.rain * n.dune));
        let grey = TABLE
            .rain
            .mix(&clear.dimmed(1.0 / bright.max(0.02)), 0.12)
            .dimmed(bright * (1.0 - 0.3 * n.storm));
        let mut a = clear.mix(&grey, wet).mix(&TABLE.sand.dimmed(bright), sand * 0.7);
        a.thick += n.fog * 1.5;
        a.reach += n.fog * 5.0 + n.storm;
        // Fog has no colour of its own.
        let pale = lum(a.mist);
        a.haze = mix(a.haze, mix([pale; 3], a.mist, 0.5), n.fog * 0.6);
        // The land under the northern lights takes a breath of their green.
        for (c, v) in a.even.iter_mut().zip([0.002, 0.018, 0.008]) {
            *c += v * n.north;
        }
        let flash = n.bolt[2] * n.bolt[2];
        let lit = |c: [f32; 3], w: f32| [c[0] + 0.30 * flash, c[1] + 0.32 * flash, c[2] + 0.42 * flash, w];
        let through = (1.0 - wet).powf(1.5) * (1.0 - sand * 0.7) * (1.0 - n.fog * 0.5);
        // Before sunrise it is still under the east.
        let top = lerp(n.horizon, 34.0, year.climbs);
        let sun = arch(if gone > 1.5 { gone - 2.0 } else { gone }, n.view, n.horizon, top);
        let moon_way = (n.clock - (n.night - 0.04)).rem_euclid(1.0) / (1.04 - n.night);
        let moon = arch(moon_way, n.view, n.horizon, 44.0);
        // One of them lights the land. Between the two there is only the light of the sky.
        let day = !(1.06..=1.94).contains(&gone);
        let lamp = if day { sun } else { moon };
        let side = smooth(-0.8, 0.8, (lamp.x - n.view.x * 0.5) / (n.view.x * 0.35));
        let risen = |y: f32| smooth(8.0, -10.0, y - n.horizon) * through;
        let night = smooth(1.02, 1.12, at) * smooth(1.98, 1.90, at);
        Air {
            sky: a.sky.map(|c| lit(c, a.reach)),
            haze: lit(a.haze, a.thick),
            mist: lit(a.mist, a.stars * (1.0 - wet) * (1.0 - n.fog * 0.6)),
            even: lit(a.even, side),
            beam: [a.beam[0], a.beam[1], a.beam[2], n.horizon],
            glow: [a.glow[0], a.glow[1], a.glow[2], wet],
            sun: [sun.x, sun.y, risen(sun.y), 0.0],
            moon: [moon.x, moon.y, risen(moon.y) * night, 0.0],
            bolt: [n.bolt[0], n.bolt[1], n.bolt[2], f32::from(u8::from(day))],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(clock: f32) -> Now {
        Now {
            seed: 7,
            day: 3,
            clock,
            night: 0.68,
            view: vec2(640.0, 360.0),
            horizon: 180.0,
            ..Default::default()
        }
    }

    #[test]
    fn the_table_of_hours_goes_once_round() {
        let h = &TABLE.hours;
        assert_eq!(h[0].at, 0.0);
        assert!(h.windows(2).all(|w| w[0].at < w[1].at) && h[h.len() - 1].at < 2.0);
        // Sunrise, noon, sunset and the middle of the night.
        for (clock, at) in [(0.955, 0.0), (0.32, 0.5), (0.6849, 1.0), (0.82, 1.5)] {
            assert!((hour(clock, 0.68) - at).abs() < 0.01, "{clock}: {}", hour(clock, 0.68));
        }
    }

    #[test]
    fn the_light_never_jumps_in_a_day() {
        let all = |a: &Air| -> Vec<f32> {
            let c = [a.haze, a.mist, a.even, a.beam, a.glow].into_iter().chain(a.sky);
            c.flat_map(|c| [c[0], c[1], c[2]]).collect()
        };
        // In steps of a tenth of a second or so, in every season and in a world without any.
        let n = 9000;
        let turns = [None, Some(0.125), Some(0.375), Some(0.625), Some(0.875)];
        for (i, turn) in turns.iter().flat_map(|t| (0..=n).map(move |i| (i, *t))) {
            let now = |i: i32| Now { turn, ..now(i as f32 / n as f32) };
            let (was, a) = (Air::new(&now((i - 1).max(0))), Air::new(&now(i)));
            for (x, y) in all(&was).iter().zip(all(&a)) {
                assert!((x - y).abs() < 0.012, "at {}: {x} {y}", i as f32 / n as f32);
            }
            // The light changes sides only while there is none from sun or moon.
            if (was.even[3] - a.even[3]).abs() > 0.02 {
                assert!(lum([a.beam[0], a.beam[1], a.beam[2]]) < 0.01);
            }
            // Never two of them at once.
            assert!(a.sun[2] * a.moon[2] < 0.05, "at {}", i as f32 / n as f32);
        }
    }

    #[test]
    fn the_sun_is_low_in_winter_and_summer_evenings_are_long() {
        let at = |day: f32, clock: f32| Air::new(&Now { turn: Some(day / 24.0), ..now(clock) });
        let (summer, winter) = (9.0, 21.0);
        // The row of the sun at noon, and how blue its light is against red.
        assert!(at(winter, 0.32).sun[1] > at(summer, 0.32).sun[1] + 60.0);
        let cool = |a: Air| a.beam[2] / a.beam[0];
        assert!(cool(at(winter, 0.32)) > cool(at(summer, 0.32)) * 1.2);
        // How long the light is that of an evening.
        let evening = |day: f32| {
            let warm = |i: &i32| {
                let a = at(day, 0.32 + *i as f32 * 0.001);
                a.beam[0] > a.beam[2] * 1.9 && a.beam[0] > 0.2
            };
            (0..360).filter(warm).count()
        };
        assert!(evening(summer) > evening(winter) * 3 / 2, "{} and {}", evening(summer), evening(winter));
        // One year goes over into the next, and day after day nothing jumps.
        for hour in 0..24 * 24 {
            let near = |h: i32| Season::at(Some(h.rem_euclid(576) as f32 / 576.0)).near;
            assert!(near(hour).iter().zip(near(hour + 1)).all(|(a, b)| (a - b).abs() < 0.004), "hour {hour}");
        }
    }

    #[test]
    fn a_winter_sky_is_pale_and_every_day_of_it_has_its_own_veil() {
        let noon = |turn: f32, day: u32| {
            let [r, _, b, _] = Air::new(&Now { turn: Some(turn), day, ..now(0.3) }).sky[0];
            r / b
        };
        // Spring, summer, autumn and winter at their middle: how much red there is beside the blue overhead.
        let mean = |turn: f32| (1..13).map(|d| noon(turn, d)).sum::<f32>() / 12.0;
        let [summer, winter] = [mean(0.375), mean(0.875)];
        assert!(winter > summer * 2.0, "blue overhead: {summer:.3} in summer, {winter:.3} in winter");
        let days = (1..13).map(|d| noon(0.875, d));
        let (least, most) = days.fold((f32::MAX, 0.0f32), |a, v| (a.0.min(v), a.1.max(v)));
        assert!(most > least * 1.6, "one winter day is like the other: {least:.3} to {most:.3}");
        // It comes and goes over night and is never there at once.
        let at = |h: i32| {
            let (day, clock) = (h.div_euclid(48) as u32, h.rem_euclid(48) as f32 / 48.0);
            thin(&Now { day, clock, ..now(clock) }, 0.5)
        };
        assert!((48..480).all(|h| (at(h + 1) - at(h)).abs() < 0.12));
    }

    #[test]
    fn no_two_evenings_are_alike() {
        let low =
            |seed, day, clock| Air::new(&Now { seed, day, ..now(clock) }).sky[3].map(|v| (v * 500.0) as i32);
        for clock in [0.67, 0.99] {
            // Every player of a world sees the same one. Another day or another world has its own.
            assert_eq!(low(7, 3, clock), low(7, 3, clock));
            let days: std::collections::HashSet<_> = (1..13).map(|d| low(7, d, clock)).collect();
            let worlds: std::collections::HashSet<_> = (1..13).map(|s| low(s, 3, clock)).collect();
            assert_eq!((days.len(), worlds.len()), (12, 12));
        }
        // Noon and midnight are the same for all, so one mood never jumps to the next.
        for clock in [0.32, 0.82] {
            assert_eq!(low(7, 3, clock), low(8, 5, clock));
        }
    }

    #[test]
    fn rain_hides_the_sun_and_takes_no_light_the_hour_does_not_have() {
        for clock in [0.3, 0.64, 0.8] {
            let dry = Air::new(&now(clock));
            let wet = Air::new(&Now { rain: 1.0, ..now(clock) });
            assert!(wet.sun[2] < 0.02 && wet.moon[2] < 0.02 && wet.mist[3] < 0.02);
            let l = |a: &Air| lum([a.sky[3][0], a.sky[3][1], a.sky[3][2]]);
            assert!(l(&wet) < l(&dry) * 1.05 && l(&wet) > l(&dry) * 0.3, "{clock}: {} {}", l(&wet), l(&dry));
        }
    }
}
