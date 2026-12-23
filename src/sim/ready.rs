//! Getting ready for winter, and coming through it. The colony counts the days ahead on which
//! nothing grows under the open sky. From the end of summer there are more of them every day, and
//! the Stores should hold that much more food and wood (stock.rs) and something warm for everyone
//! (feel.rs). Just before the frost the harvest comes in and holes in roofs are closed. The Kin
//! say what they are at in a few words, and the player hears how the colony stands.
use super::db::{TileId, tile, tile_def};
use super::game::Game;
use super::kin::Task;
use super::manners::kin_data;
use super::path::P;
use super::rooms::{Lack, detect_shut};
use super::season::Season;
use super::tales::{Tone, short};
use super::trek::list;
use super::world::World;
use serde::Deserialize;

/// How many days ahead the colony thinks, and how often a day it looks.
const DAYS: u32 = 8;
const LOOKS: u32 = 4;
/// Days before the land goes to rest from which the harvest comes in.
const HARVEST: f64 = 2.0;
/// Days before winter from which roofs are looked over.
const ROOFS: u32 = 5;
/// The widest gap in a roof, and the most blocks missing, that one takes for a hole.
const GAP: i32 = 3;
const MOST: usize = 6;
/// How far from a bed its roof is looked at, across and up.
const SPAN: (i32, i32) = (12, 8);

/// What a few words about the winter are about.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum About {
    Food,
    Wood,
    Field,
    Roof,
    Coat,
}
/// Getting ready for winter, in `kin.ron`.
#[derive(Deserialize)]
pub struct Winter {
    /// The share by which every lean day ahead raises wood, coal and torches.
    pub fire: f32,
    pub say: Vec<(About, Vec<String>)>,
}

/// What is missing in the roof over a bed to make its room whole again, and the block that goes
/// there: gaps between two blocks above the ground, with nothing but sky over them. A shaft into
/// the hill, a way in at the floor and a bed under the stars are nobody's mistake.
fn roof_gaps(w: &World, bed: P) -> Vec<(P, TileId)> {
    let block = |x: i32, y: i32| Some(w.get(x, y)).filter(|t| tile_def(*t).solid);
    let sky = |x: i32, y: i32| (y - 24..y).all(|up| block(x, up).is_none());
    let mut gaps: Vec<(P, TileId)> = vec![];
    // From the top down. What lies under a gap is inside.
    for y in bed.1 - SPAN.1..bed.1 - 1 {
        for x in bed.0 - SPAN.0..=bed.0 + SPAN.0 {
            let Some(laid) = block(x - 1, y) else { continue };
            let wide = (0..=GAP).take_while(|n| block(x + n, y).is_none()).count() as i32;
            let hole = |x: i32| y < w.surface_at(x) && sky(x, y) && gaps.iter().all(|g| g.0.0 != x);
            if (1..=GAP).contains(&wide) && (x..x + wide).all(hole) {
                gaps.extend((x..x + wide).map(|x| ((x, y), laid)));
            }
        }
    }
    let shut: Vec<P> = gaps.iter().map(|g| g.0).collect();
    let Ok(room) = detect_shut(w, bed, &shut) else { return vec![] };
    gaps.retain(|g| room.shell(g.0));
    if gaps.len() > MOST { vec![] } else { gaps }
}

impl Game {
    /// Of the days ahead, those on which nothing grows under the open sky. It goes up from the end
    /// of summer, is nearly six when winter begins, and goes down as winter passes.
    pub fn lean_days(&self) -> f32 {
        if self.ext.year.still {
            return 0.0;
        }
        let rests = |n: &u32| self.world.now.rests(f64::from(*n) / f64::from(LOOKS));
        (0..DAYS * LOOKS).filter(rests).count() as f32 / LOOKS as f32
    }
    /// Winter is coming, and there is something to be done about it.
    pub(super) fn before_winter(&self) -> bool {
        self.world.now.season != Season::Winter && self.lean_days() > 0.0
    }
    /// The last days before the land goes to rest.
    fn harvest_time(&self) -> bool {
        let now = &self.world.now;
        !self.ext.year.still && now.rests(HARVEST) && !now.rests(0.0)
    }

    /// A field in winter: nobody digs or sows there, for nothing would come of it before spring.
    pub(super) fn frozen_field(&self, (x, y): P) -> bool {
        !self.ext.year.still && self.world.now.rests(0.0) && self.outdoors(x, y)
    }

    /// Everything ripe out in the open comes in before the frost, however full the larder is.
    /// Half of them go at most, so that the other work goes on.
    pub(super) fn harvest(&mut self, i: usize, from: P) -> bool {
        let out = self.kin.iter().filter(|k| matches!(k.task, Task::Gather(_))).count();
        if !self.harvest_time() || out >= self.kin.len().div_ceil(2) {
            return false;
        }
        let Some(p) = self.ripe_near(i, from, true) else { return false };
        let Some(r) = self.way_to_ripe(from, p) else {
            self.skip(p);
            return false;
        };
        self.kin[i].think("This one too. And that one.");
        self.remark(i, About::Field);
        self.kin[i].go(r, Task::Gather(p));
        true
    }

    /// Kin `i` says something about the winter instead of what they were going to say. Every line
    /// is heard once a day at most, whoever says it.
    pub(super) fn remark(&mut self, i: usize, about: About) {
        let winter = &kin_data().winter;
        let lines = winter.say.iter().find(|s| s.0 == about).map_or(&[][..], |s| &s.1);
        if !self.before_winter() || lines.is_empty() {
            return;
        }
        let first = self.kin[i].id as usize + self.day as usize;
        let said = &mut self.ext.year.said;
        let mut turn = (0..lines.len()).map(|n| (first + n) % lines.len());
        if let Some(n) = turn.find(|n| !said.contains(&(about as u8, *n as u8))) {
            said.push((about as u8, n as u8));
            self.kin[i].think(lines[n].as_str());
        }
    }

    /// How the colony stands before the winter, for the news and the Colony panel.
    pub fn winter_words(&self) -> String {
        let (have, want) = (self.food_days().round() as u32, self.food_want().enough.round() as u32);
        let days = if have == 1 { "1 day".into() } else { format!("{have} days") };
        let bare = self.without(0).saturating_sub(self.stores.get(super::feel::CLOTHES[0]));
        let food = if have >= want {
            format!("Food for {days}, that will do.")
        } else {
            format!("Food for {days}, {want} would be better.")
        };
        match bare {
            0 => food,
            1 => format!("{food} One of us has no coat yet."),
            n => format!("{food} {n} of us have no coat yet."),
        }
    }

    /// What a morning brings from late autumn until spring.
    pub(super) fn winter_morning(&mut self) {
        self.ext.year.said.clear();
        let now = self.world.now;
        if self.kin.is_empty() {
            return;
        }
        match now.season {
            Season::Winter if now.day == 1 => {
                let t = format!("Winter began. The Stores held food for {:.0} days.", self.food_days());
                self.chronicle.push((self.day, t, Tone::Home));
            }
            Season::Spring => {
                if now.day == 1 && now.year > 1 {
                    self.winter_is_over();
                }
                self.ext.year.mended.clear();
            }
            _ => {}
        }
        if now.until(Season::Winter) <= ROOFS {
            self.look_over_roofs();
        }
    }
    fn winter_is_over(&mut self) {
        let began = self.day.saturating_sub(super::season::table().days);
        let gone = |c: &(u32, String, Tone)| Some(short(c.1.split_once(" died.")?.0).to_string());
        let lost: Vec<String> = self.chronicle.iter().filter(|c| c.0 >= began).filter_map(gone).collect();
        let (t, tone) = if lost.is_empty() {
            ("Everybody came through the winter.".to_string(), Tone::Home)
        } else {
            (format!("Winter is over. We lost {}.", list(&lost)), Tone::Loss)
        };
        self.chronicle.push((self.day, t.clone(), tone));
        self.toast("The first green", t, tone.color());
    }

    /// Notes holes in the roofs people sleep under. Closing them is the same work as putting back
    /// what raiders broke.
    fn look_over_roofs(&mut self) {
        let sleeps = |p: P| self.kin.iter().any(|k| k.bed == Some(p));
        let beds: Vec<P> = self
            .ext
            .rooms
            .loose
            .iter()
            .filter(|(p, why)| *why == Lack::Walls && self.world.get(p.0, p.1) == tile::BED && sleeps(*p))
            .map(|l| l.0)
            .collect();
        for bed in beds {
            for (p, t) in roof_gaps(&self.world, bed) {
                if !self.ext.year.mended.contains(&p) {
                    self.ext.year.mended.push(p);
                    self.note_repair(p.0, p.1, t);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::item;
    use crate::sim::feel::tests::world;
    use crate::sim::player::Input;
    use crate::sim::season::table;
    use crate::sim::tales::Tale;
    use std::collections::BTreeSet;

    /// Hours of play in which nothing disturbs anybody, until `done` or the hours are over.
    fn wait(g: &mut Game, hours: usize, done: impl Fn(&Game) -> bool) -> bool {
        for _ in 0..hours * 15 {
            if done(g) {
                return true;
            }
            for _ in 0..100 {
                g.mobs.clear();
                g.step(&Input::default());
            }
        }
        done(g)
    }

    /// What the Stores should hold goes up from the end of summer, day by day, and down again as
    /// winter passes.
    #[test]
    fn the_days_ahead_ask_for_food_and_wood() {
        let mut g = world(0, 3.0, 4);
        let mut on = |day: f32| {
            g.set_date(day);
            (g.lean_days(), g.food_want(), g.want(item::WOOD).line as f32)
        };
        let (none, usual, wood) = on(3.0);
        assert_eq!((none, usual), (0.0, kin_data().larder));
        let rise: Vec<f32> = [9.0, 11.0, 13.0, 15.0, 17.0].map(|d| on(d).0).to_vec();
        assert!(rise.is_sorted() && rise[0] < 0.5 && rise[2] > 2.0 && rise[4] > 5.0, "{rise:?}");
        let (lean, ready, pile) = on(17.0);
        assert!((ready.enough - usual.enough - lean).abs() < 0.01 && ready.hungry == usual.hungry);
        assert!((ready.full - usual.full - lean).abs() < 0.01 && ready.most > ready.full);
        assert!(pile > wood * 1.4 && pile < wood * 1.6, "wood {wood} and then {pile}");
        let (left, ..) = on(21.5);
        assert!(left > 1.0 && left < 3.0, "{left} lean days left in the middle of winter");
        assert_eq!(on(24.5).0, 0.0, "spring again");
        g.ext.year.still = true;
        assert_eq!(g.lean_days(), 0.0, "a year that stands still has no winter");
    }

    /// Warm things count like all other goods: one for everyone without, and the grass for them.
    #[test]
    fn the_stores_ask_for_a_coat_for_everyone_without() {
        let mut g = world(0, 12.0, 5);
        let grass = g.want(item::FIBER).line;
        assert_eq!(g.want(item::WARM_COAT).line, 0);
        g.set_date(15.5);
        assert_eq!((g.want(item::WARM_COAT).line, g.want(item::WARM_HAT).line), (5, 5));
        assert_eq!(g.want(item::FIBER).line, grass + 5 * (14 + 6));
        assert!(g.lacking().contains(&(item::WARM_COAT, 5)), "{:?}", g.lacking());
        let id = g.kin[0].id;
        g.ext.life.own_mut(id).closet = crate::sim::feel::COAT;
        g.stores.add(item::WARM_COAT, 3);
        assert_eq!(g.want(item::WARM_COAT).line, 4);
        assert!(g.lacking().contains(&(item::WARM_COAT, 1)), "{:?}", g.lacking());
    }

    /// A row of ripe barley beside the fire, and more bread than anyone could eat.
    fn field(day: f32) -> (Game, Vec<P>) {
        let mut g = world(0, day, 6);
        let (hx, hy) = g.world.hearth;
        for x in hx + 5..hx + 22 {
            (0..6).for_each(|up| g.world.put(x, hy - up, tile::AIR));
            (2..5).for_each(|down| g.world.put(x, hy + down, tile::DIRT));
            g.world.put(x, hy + 1, tile::FARMSOIL);
        }
        let ears: Vec<P> = (hx + 6..hx + 20).map(|x| (x, hy)).collect();
        for e in &ears {
            g.world.put(e.0, e.1, tile::BARLEY);
            g.world.set_meta(e.0, e.1, 3);
        }
        g.stores.add(item::BREAD, 2000);
        (g, ears)
    }

    #[test]
    fn the_harvest_comes_in_before_the_frost_however_full_the_larder_is() {
        let ripe = |g: &Game, p: &P| g.world.get(p.0, p.1) == tile::BARLEY && g.world.meta(p.0, p.1) >= 3;
        // In summer it can wait: nobody needs it.
        let (mut g, ears) = field(8.1);
        assert!(!wait(&mut g, 8, |g| !ears.iter().all(|p| ripe(g, p))), "picked for a full larder");
        // A cut plant grows again and is soon ripe in these last mild days, so every ear counts once.
        let (mut g, mut ears) = field(16.1);
        let (mut most, mut looks) = (0, 0);
        while looks < 14 * 15 && !ears.is_empty() {
            for _ in 0..100 {
                g.mobs.clear();
                g.step(&Input::default());
            }
            ears.retain(|p| ripe(&g, p));
            most = most.max(g.kin.iter().filter(|k| matches!(k.task, Task::Gather(_))).count());
            looks += 1;
        }
        println!("in after {} hours, {most} at once", looks / 15);
        assert!(ears.is_empty(), "{} ears are still out there", ears.len());
        assert!(most <= 3, "{most} of 6 left their work for it");
    }

    /// Seed keeps in the Stores, and grows only in ground that is not frozen.
    #[test]
    fn nothing_is_sown_in_the_snow() {
        let sown = |day: f32| {
            let (mut g, ears) = field(day);
            for e in &ears {
                g.world.put(e.0, e.1, tile::AIR);
            }
            g.stores.add(item::BARLEY, 20);
            let at = g.kin[0].tile();
            g.job_grow(0, at) && matches!(g.kin[0].task, Task::Plant(_))
        };
        assert!(sown(3.3), "spring is the time for it");
        assert!(!sown(20.3), "sown in the snow");
    }

    /// A house on open, level ground with a bed for the first Kin, and the row of its roof.
    fn house(day: f32) -> (Game, P, i32) {
        let mut g = world(0, day, 3);
        let hx = g.world.hearth.0;
        let top = |x: i32| g.world.surface_at(x);
        let level = |x: &i32| (*x..x + 14).all(|c| (top(c) - top(x + 2)).abs() <= 1);
        let x = (hx + 4..hx + 60).chain(hx - 60..hx - 18).find(level).expect("level ground");
        let floor = top(x + 2) - 1;
        for c in x..x + 14 {
            (0..14).for_each(|up| g.world.put(c, floor - up, tile::AIR));
            (1..4).for_each(|down| g.world.put(c, floor + down, tile::DIRT));
        }
        let bed = g.build_home(x + 3, floor, 8, &[2])[0];
        // Walls behind the room, as in every house: the torch hangs on one and not on the roof.
        for c in x + 3..x + 11 {
            (0..4).for_each(|up| g.world.put_wall(c, floor - up, tile::PLANKS));
        }
        let roof = floor - 4;
        (x + 2..=x + 11).for_each(|c| g.world.put(c, roof, tile::PLANKS));
        g.kin[0].bed = Some(bed);
        g.stores.add(item::PLANKS, 40);
        g.rooms_now();
        assert!(g.ext.rooms.of(bed).is_some(), "it is a room to begin with");
        (g, bed, roof)
    }

    #[test]
    fn a_hole_in_the_roof_is_closed_before_winter() {
        let (mut g, bed, roof) = house(12.9);
        let hole = [(bed.0 + 1, roof), (bed.0 + 2, roof)];
        for p in hole {
            g.world.put(p.0, p.1, tile::AIR);
        }
        g.rooms_now();
        assert!(g.ext.rooms.of(bed).is_none(), "it rains in");
        assert_eq!(roof_gaps(&g.world, bed), hole.map(|p| (p, tile::PLANKS)));
        assert!(g.ext.repairs.is_empty(), "nobody looks up in summer");
        // The next morning winter is five days off.
        assert!(wait(&mut g, 36, |g| g.ext.rooms.of(bed).is_some()), "{:?}", g.ext.repairs);
        wait(&mut g, 1, |_| false);
        // Whoever opens it again wants it open.
        g.world.put(hole[0].0, hole[0].1, tile::AIR);
        g.rooms_now();
        g.winter_morning();
        assert!(g.ext.repairs.iter().all(|r| (r.0, r.1) != hole[0]), "closed against somebody's will");
    }

    #[test]
    fn a_way_in_is_no_hole_in_the_roof() {
        let (mut g, bed, _) = house(12.9);
        // A gap in the wall at the floor: somebody walks in and out there.
        g.world.put(bed.0 + 6, bed.1, tile::AIR);
        assert_eq!(roof_gaps(&g.world, bed), []);
        // A shaft from the open into a room in the hill.
        let x = g.world.hearth.0 + 30;
        let y = g.world.surface_at(x) + 12;
        let deep = g.build_home(x - 4, y, 8, &[2])[0];
        for up in 4..40 {
            g.world.put(deep.0 + 2, y - up, tile::AIR);
        }
        g.rooms_now();
        assert!(g.ext.rooms.of(deep).is_none(), "open to the sky");
        assert_eq!(roof_gaps(&g.world, deep), []);
    }

    /// Few and plain: no line comes twice on one day, and none out of season.
    #[test]
    fn nobody_repeats_a_line_about_the_winter_on_one_day() {
        let mut g = world(0, 14.4, 4);
        let all = |about| kin_data().winter.say.iter().find(|s| s.0 == about).map_or(0, |s| s.1.len());
        let heard = |g: &mut Game, about: About| {
            let said = |n: usize| {
                g.kin[n % 4].think("");
                g.remark(n % 4, about);
                Some(g.kin[n % 4].thought.clone()).filter(|t| !t.is_empty())
            };
            (0..12).filter_map(said).collect::<Vec<_>>()
        };
        for about in [About::Food, About::Wood, About::Field, About::Roof, About::Coat] {
            let day: Vec<String> = heard(&mut g, about);
            let once: BTreeSet<&String> = day.iter().collect();
            assert_eq!((day.len(), once.len()), (all(about), all(about)), "{about:?}: {day:?}");
        }
        g.winter_morning();
        assert_eq!(heard(&mut g, About::Food).len(), all(About::Food), "a new day");
        g.set_date(8.0);
        g.winter_morning();
        assert!(heard(&mut g, About::Food).is_empty(), "nobody thinks of winter in summer");
    }

    #[test]
    fn a_winter_is_told_from_its_first_day_to_its_last() {
        let last = |g: &Game| g.chronicle.last().map(|c| c.1.clone()).unwrap_or_default();
        let mut g = world(0, 18.0, 3);
        g.day = 60;
        g.set_date(18.0);
        g.winter_morning();
        assert!(last(&g).starts_with("Winter began. The Stores held food for"), "{}", last(&g));
        // Spring came round for the first time.
        let spring = table().year() as f32;
        g.day = 66;
        g.set_date(spring);
        g.winter_morning();
        assert_eq!(last(&g), "Everybody came through the winter.");
        g.day = 90;
        g.set_date(spring);
        g.chronicle.push((70, "Old Tam died. Fell in a hole.".into(), Tone::Loss));
        g.chronicle.push((86, Tale::Death.line("Bram Ashfoot", "Argued with a boulder.", "", 0), Tone::Loss));
        g.winter_morning();
        assert_eq!(last(&g), "Winter is over. We lost Bram.");
        // The very first spring of a world has no winter behind it.
        let n = g.chronicle.len();
        g.set_date(0.0);
        g.winter_morning();
        assert_eq!(g.chronicle.len(), n);
    }

    #[test]
    fn the_news_of_winter_says_how_the_colony_stands() {
        let mut g = world(0, 15.0, 4);
        g.stores = crate::sim::inv::Stores::default();
        while g.food_days() < 0.8 {
            g.stores.add(item::BREAD, 1);
        }
        let t = g.winter_words();
        assert!(t.starts_with("Food for 1 day, "), "{t}");
        g.stores.add(item::BREAD, 30);
        let t = g.winter_words();
        assert!(t.contains("would be better. 4 of us have no coat yet."), "{t}");
        g.stores.add(item::BREAD, 900);
        g.stores.add(item::WARM_COAT, 4);
        let t = g.winter_words();
        assert!(t.ends_with("days, that will do."), "{t}");
    }
}
