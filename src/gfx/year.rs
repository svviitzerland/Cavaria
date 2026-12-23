//! The year as the painters see it: for every land how young its green is, how much of it has turned, how bare the
//! boughs are and how much snow lies there, and what falls from its sky. It follows `World.now` and the snow of the
//! land (sim/season.rs) and is eased, so that nothing ever jumps, whatever the calendar does.
use super::air::smooth;
use super::cover::{LEVEL, left_at};
use super::flora::kinds::TREES;
use crate::sim::clime::lapse;
use crate::sim::game::Game;
use crate::sim::season::{LANDS, Now, SLEET, table};

/// Fresh green, turned leaves, bare boughs, snow. Each 0 to 1.
pub type Dress = [f32; 4];

/// The same for a tree near by, and how much of it is in blossom.
pub type Wear = [f32; 5];

/// Seconds in which the picture comes after the world.
const EASES: f32 = 5.0;

/// Of the snow that lies on the trees of a cold land all year, how much lies on its ground at least.
const KEEPS: f32 = 0.6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Looks {
    /// What woods wear, near by. Where only some trees shed their leaves this is the share of all of them.
    pub woods: [Dress; LANDS],
    /// The same for the far land. It knows itself which of its trees shed, so they are as bare as the year is.
    pub far: [Dress; LANDS],
    /// What grass, herbs and bushes wear. Bare means withered here.
    pub ground: [Dress; LANDS],
    /// How warm the air is.
    air: [f32; LANDS],
    /// How long the icicles are.
    pub drips: [f32; LANDS],
    /// Blossom on bushes and herbs.
    pub bloom: [f32; LANDS],
    seen: bool,
}

impl Looks {
    /// What it all comes to at this moment.
    pub fn of(g: &Game) -> Self {
        Self::on(&g.world.now, &g.ext.year.snow)
    }
    /// The same from the year alone, and how much snow lies in each land.
    pub fn on(now: &Now, lies: &[f32; LANDS]) -> Self {
        // The cold lands never lose all of it, nor do their trees. Boughs and open land are free before the shade is.
        let keeps = |i: usize, snow: f32| snow.max(TREES.lands[i].year[3] * KEEPS);
        let snow: [f32; LANDS] = std::array::from_fn(|i| keeps(i, lies[i]));
        let open: [f32; LANDS] = std::array::from_fn(|i| keeps(i, left_at(lies[i], LEVEL)));
        let lands = &table().lands;
        // The last leaves are gone before the depth of winter, and none come before spring.
        let bare = ((1.0 - now.leaf) * 1.1).min(1.0);
        let by = |f: &dyn Fn(usize) -> f32| std::array::from_fn(f);
        let dress = |share: &dyn Fn(usize) -> f32, snow: [f32; LANDS]| {
            std::array::from_fn(|i| {
                let k = share(i);
                [now.fresh * k, now.turned * k, bare * k, snow[i]]
            })
        };
        let woods: [Dress; LANDS] = dress(&|i| lands[i].sheds, open);
        Looks {
            woods,
            far: std::array::from_fn(|i| {
                let [fresh, turned, some, snow] = woods[i];
                [fresh, turned, if some > 0.0 { bare } else { 0.0 }, snow]
            }),
            ground: dress(&|i| lands[i].grass, snow),
            air: now.air,
            // They grow where snow melts by day and freezes again by night, and are gone with the snow.
            drips: by(&|i| smooth(0.05, 0.35, snow[i]) * smooth(0.36, 0.10, (now.mean[i] + 0.24).abs())),
            bloom: by(&|i| now.bloom * lands[i].bloom),
            seen: true,
        }
    }
    /// What the trees near by wear.
    pub fn trees(&self) -> [Wear; LANDS] {
        std::array::from_fn(|i| {
            let [fresh, turned, bare, snow] = self.woods[i];
            [fresh, turned, bare, snow, self.bloom[i]]
        })
    }
    /// How much of what falls from the sky of a land is snow, where the ground lies at row `y`. The land goes by the same
    /// warmth (`World::falls`). Close to freezing both come down.
    pub fn flakes(&self, land: usize, y: i32) -> f32 {
        smooth(SLEET + 0.03, SLEET - 0.03, self.air[land] - lapse(y))
    }
    /// The year of the turf (`flora/turf.rs`): it has no snow of its own, that lies on it (`cover.rs`), but it flowers.
    pub fn turf(&self) -> [[f32; 4]; LANDS] {
        std::array::from_fn(|i| {
            let [fresh, turned, withered, _] = self.ground[i];
            [fresh, turned, withered, self.bloom[i]]
        })
    }
    /// Goes after the world, `dt` seconds on. The first time it is there at once.
    pub fn follow(&mut self, g: &Game, dt: f32) {
        let to = Looks::of(g);
        if !self.seen {
            *self = to;
            return;
        }
        let k = (dt / EASES).min(1.0);
        let ease = |a: &mut f32, b: &f32| *a += (b - *a) * k;
        for (a, b) in [(&mut self.woods, &to.woods), (&mut self.far, &to.far), (&mut self.ground, &to.ground)]
        {
            a.as_flattened_mut().iter_mut().zip(b.as_flattened()).for_each(|(a, b)| ease(a, b));
        }
        for (a, b) in [(&mut self.air, &to.air), (&mut self.drips, &to.drips), (&mut self.bloom, &to.bloom)] {
            a.iter_mut().zip(b).for_each(|(a, b)| ease(a, b));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::clime::Falls;

    /// A world on a day of the year, without weather of its own.
    fn on(day: f32) -> Game {
        let mut g = Game::new(7);
        g.set_date(day);
        g
    }

    #[test]
    fn the_picture_turns_with_the_year_and_never_jumps() {
        let mut g = on(0.0);
        let first = g.day;
        let mut was = Looks::of(&g);
        // Every hour of a year, midnights and the turn of the year among them.
        for hour in 1..=24 * 24 {
            (g.day, g.time) = (first + hour / 24, (hour % 24) as f32 / 24.0);
            g.now_fit();
            let is = Looks::of(&g);
            for (a, b) in [(was.woods, is.woods), (was.ground, is.ground)] {
                let step = |(a, b): (&f32, &f32)| (a - b).abs();
                let most = a.as_flattened().iter().zip(b.as_flattened()).map(step).fold(0.0, f32::max);
                assert!(most < 0.02, "a jump of {most} at hour {hour}");
            }
            was = is;
        }
        let green = |day: f32| Looks::of(&on(day)).woods[0];
        let (spring, summer, autumn, winter) = (green(3.0), green(9.0), green(15.5), green(21.0));
        assert!(spring[0] > 0.9 && spring[1] == 0.0 && spring[2] < 0.15, "{spring:?}");
        assert!(summer.iter().all(|v| *v < 0.05), "{summer:?}");
        assert!(autumn[1] > 0.85 && autumn[2] < 0.3, "{autumn:?}");
        assert!(winter[2] > 0.95 && winter[3] > 0.6, "{winter:?}");
        // Firs keep their needles, and palms their fronds.
        let far = Looks::of(&on(21.0));
        // Some trees of the heath keep their needles, and the others are as bare there as anywhere.
        assert!(far.woods[4][2] < 0.75 && far.far[4][2] > 0.95, "{:?} {:?}", far.woods[4], far.far[4]);
        assert!([1, 3, 6, 7].iter().all(|l| far.woods[*l][2] == 0.0), "{:?}", far.woods);
    }

    #[test]
    fn the_first_morning_is_green_and_only_the_shade_keeps_snow() {
        let looks = Looks::of(&Game::new(7));
        for land in [0, 2, 4, 5] {
            let [ground, woods, far] = [looks.ground, looks.woods, looks.far].map(|l| l[land]);
            assert!(ground[3] > 0.25 && woods[3] < 0.2 && far[3] < 0.2, "{ground:?} {woods:?} {far:?}");
            assert!(ground[0] > 0.5 && ground[2] < 0.5, "young green, not last year's grass: {ground:?}");
        }
    }

    #[test]
    fn it_snows_in_the_picture_when_it_snows_in_the_world() {
        let mut snowed = [0; 2];
        for day in 0..24 {
            for hour in [0.1, 0.4, 0.8] {
                let g = on(day as f32 + hour);
                let looks = Looks::of(&g);
                let (hx, _) = g.world.hearth;
                for x in (hx - 900..hx + 900).step_by(150) {
                    let land = usize::from(g.world.climate_at(x));
                    let y = g.world.surface_at(x);
                    if land == 3 || (g.world.air_at(x, y) - SLEET).abs() < 0.05 {
                        continue;
                    }
                    let snow = g.world.falls(x) == Falls::Snow;
                    snowed[usize::from(snow)] += 1;
                    assert_eq!(looks.flakes(land, y), f32::from(u8::from(snow)), "day {day} in land {land}");
                }
            }
        }
        assert!(snowed.iter().all(|n| *n > 20), "rain and snow: {snowed:?}");
    }

    #[test]
    fn a_jump_of_the_calendar_is_eased_but_the_first_picture_is_right_at_once() {
        let (summer, winter) = (on(9.0), on(21.0));
        let mut looks = Looks::default();
        looks.follow(&summer, 0.016);
        assert_eq!(looks, Looks::of(&summer));
        looks.follow(&winter, 0.016);
        assert!(looks.woods[0][2] < 0.02, "{:?}", looks.woods[0]);
        (0..60 * 30).for_each(|_| looks.follow(&winter, 0.016));
        assert!(looks.woods[0][2] > 0.95, "{:?}", looks.woods[0]);
    }
}
