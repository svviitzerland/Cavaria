//! Which piece of the score plays when.
//!
//! Silence is the rule and music the guest: one piece that fits the place and the hour, then minutes
//! of nothing. The night is served first. Danger and big moments send the music away, softly. All of
//! this belongs to one listener: nothing of it goes into the simulation or over the net.
//!
//! The director counts by itself how long a piece lasts, so it needs no word from the sound thread.
use super::score::{PAGES, pieces};
use super::{Mood, UNEASY};
use crate::sim::db::BiomeId;
use crate::sim::rng::Rng;
use serde::Deserialize;
use std::sync::OnceLock;

/// Where and when a piece may begin.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Place {
    /// The title screen. The first piece that names it opens the game.
    Title,
    /// On the land, early enough to be over before the light goes.
    Day,
    /// On the land in the last light.
    Evening,
    /// On the land at night.
    Night,
    /// By the Hearth in the evening and at night.
    Fire,
    /// In snow country, and anywhere in winter, at any hour.
    Winter,
    /// The first layers under the ground.
    Upper,
    /// The lower layers and the Below.
    Deep,
}

/// Seconds, from and to.
type Span = (f32, f32);

/// How long nothing is played after a piece.
#[derive(Deserialize)]
struct Silence {
    title: Span,
    land: Span,
    under: Span,
}

/// Five notes that go with all of a piece: a root (0 is C, 11 is B) and half tones above it.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Tune {
    pub root: i32,
    pub scale: [i32; 5],
}

#[derive(Deserialize)]
struct Entry {
    page: String,
    places: Vec<Place>,
    tune: Tune,
}

/// Seconds the hall still rings after the last bar.
const RING: f32 = 6.0;

/// `assets/data/score.ron`.
#[derive(Deserialize)]
struct Data {
    silence: Silence,
    pieces: Vec<Entry>,
}

/// What the director knows of a piece: where it belongs, and its length until the last of it has rung out.
struct Work {
    places: Vec<Place>,
    tune: Tune,
    secs: f32,
}

struct Book {
    silence: Silence,
    /// In the order of the pages.
    works: Vec<Work>,
}

fn book() -> &'static Book {
    static B: OnceLock<Book> = OnceLock::new();
    B.get_or_init(|| {
        let d: Data = ron::from_str(include_str!("../../assets/data/score.ron")).expect("score.ron");
        let works = PAGES.iter().zip(pieces()).map(|((name, _), p)| {
            let e = d.pieces.iter().find(|e| e.page == *name);
            let e = e.unwrap_or_else(|| panic!("score.ron: no place for {name}"));
            let secs = p.bars.last().map_or(0.0, |end| end + RING);
            Work { places: e.places.clone(), tune: e.tune, secs }
        });
        let works = works.collect();
        Book { silence: d.silence, works }
    })
}

/// What the mixer is asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// Begin this piece.
    Play(usize),
    /// Let what plays die away over so many seconds.
    Fade(f32),
}

/// Tiles below the surface from which the land and its hours no longer count.
const UNDER: f32 = 10.0;
/// The first of the lower layers.
const DEEP: usize = 2;
/// The last light, in days before nightfall.
const EVENING: f32 = 0.10;
/// A piece by day begins at least this long before nightfall, in days, so the night has room for its own.
const BEFORE_DARK: f32 = 0.36;
/// The hour after which no night piece begins any more, or the morning would hear most of it.
const LAST_CALL: f32 = 0.80;
/// Silence that is enough before the first piece of a night, in seconds.
const BEFORE_NIGHT: f32 = 60.0;
/// How long the listener is somewhere before music begins there. A night is short, so it takes less.
const SETTLE: Span = (8.0, 40.0);
const NIGHTFALL: Span = (4.0, 14.0);
/// Share of the evenings that have a piece of their own. The night after one has none.
const EVENINGS: f32 = 0.4;
/// Silence after danger, a loss or a big moment.
const AFTER: Span = (45.0, 100.0);
/// The Stir that ends a piece, just before something down there hears it.
const STIRRED: f32 = 50.0;

impl Place {
    /// Where and when the listener is, as the score sees it. None where nothing begins.
    fn of(m: &Mood) -> Option<Place> {
        if m.title {
            return Some(Place::Title);
        }
        if m.depth > UNDER {
            return Some(if m.layer < DEEP { Place::Upper } else { Place::Deep });
        }
        // Thunder needs no company.
        if m.weather.storm {
            return None;
        }
        if m.time >= m.dusk {
            (m.time < LAST_CALL).then_some(Place::Night)
        } else if m.time >= m.dusk - EVENING {
            Some(Place::Evening)
        } else {
            (m.time < m.dusk - BEFORE_DARK).then_some(Place::Day)
        }
    }
}

impl Work {
    fn suits(&self, here: Place, m: &Mood) -> bool {
        self.places.iter().any(|p| match p {
            Place::Fire => m.home && matches!(here, Place::Evening | Place::Night),
            Place::Winter => m.snow && matches!(here, Place::Day | Place::Evening | Place::Night),
            p => *p == here,
        })
    }
}

pub struct Director {
    rng: Rng,
    works: &'static [Work],
    /// False while the player has turned the music off.
    on: bool,
    /// Pieces begun so far, and the number each had when it was begun last, 0 for never.
    count: u32,
    heard: Vec<u32>,
    /// The piece begun last, and the seconds it still has to go.
    last: Option<usize>,
    left: f32,
    /// Seconds since it ended, and how many there have to be before the next.
    quiet: f32,
    rest: f32,
    /// Where the listener is and for how long, how long they have to be there before music begins,
    /// and whether none has begun there yet.
    place: Option<Place>,
    here: f32,
    settle: f32,
    fresh: bool,
}

impl Director {
    pub fn new(seed: u64) -> Self {
        Self::with(seed, &book().works)
    }
    fn with(seed: u64, works: &'static [Work]) -> Self {
        Director {
            rng: Rng::new(seed),
            works,
            on: true,
            count: 0,
            heard: vec![0; works.len()],
            last: None,
            left: 0.0,
            quiet: 0.0,
            rest: 0.0,
            place: None,
            here: 0.0,
            settle: 0.0,
            fresh: true,
        }
    }
    fn within(&mut self, s: Span) -> f32 {
        self.rng.range(s.0, s.1)
    }

    /// Time goes by. While the game stands still under a menu this is all that happens: what plays
    /// plays on, and nothing begins.
    pub fn wait(&mut self, dt: f32) {
        self.here += dt;
        if self.left > 0.0 {
            self.left -= dt;
        } else {
            self.quiet += dt;
        }
    }

    pub fn tick(&mut self, dt: f32, m: &Mood) -> Option<Cue> {
        self.wait(dt);
        let place = Place::of(m);
        if place != self.place {
            (self.place, self.here, self.fresh) = (place, 0.0, true);
            self.settle = match place {
                Some(Place::Title) => 1.5,
                Some(Place::Night) => self.within(NIGHTFALL),
                Some(Place::Evening) if !self.rng.chance(EVENINGS) => f32::INFINITY,
                _ => self.within(SETTLE),
            };
        }
        // The Hush swallows music like every other sound.
        let mute = m.depth > UNDER && m.biome.id == BiomeId::Hush;
        if !m.title && (m.danger || m.still || mute || m.stir > STIRRED) {
            return self.hush(5.0);
        }
        let here = place.filter(|_| self.on && self.left <= 0.0 && m.stir <= UNEASY)?;
        // A night gets its piece even when the last one is not long over.
        let owed = here == Place::Night && self.fresh;
        let rest = if owed { self.rest.min(BEFORE_NIGHT) } else { self.rest };
        if self.quiet < rest || self.here < self.settle {
            return None;
        }
        let Some(p) = self.choose(here, m) else {
            // Nothing fits but what was just heard: wait until the listener or the hour moves on.
            self.settle = f32::INFINITY;
            return None;
        };
        let book = &book().silence;
        let span = match here {
            Place::Title => book.title,
            Place::Upper | Place::Deep => book.under,
            _ => book.land,
        };
        self.count += 1;
        self.heard[p] = self.count;
        (self.last, self.left, self.fresh) = (Some(p), self.works[p].secs, false);
        (self.quiet, self.rest) = (0.0, self.within(span));
        Some(Cue::Play(p))
    }

    /// The notes of the piece that plays.
    pub fn tune(&self) -> Option<Tune> {
        self.last.filter(|_| self.left > 0.0).map(|p| self.works[p].tune)
    }

    /// Of the pieces that belong here, the one not heard for longest, and never the last one again. Of
    /// those never heard, one made for this very hour goes first: a first night is a night.
    fn choose(&mut self, here: Place, m: &Mood) -> Option<usize> {
        let fits = |i: &usize| Some(*i) != self.last && self.works[*i].suits(here, m);
        let fits: Vec<usize> = (0..self.works.len()).filter(fits).collect();
        // The game opens with its own piece.
        if here == Place::Title && self.fresh {
            return fits.first().copied();
        }
        let turn = |i: &usize| (self.heard[*i], !self.works[*i].places.contains(&here));
        let first = fits.iter().map(turn).min()?;
        let fits: Vec<usize> = fits.iter().copied().filter(|i| turn(i) == first).collect();
        Some(*self.rng.pick(&fits))
    }

    /// Something else needs to be heard: what plays dies away over `secs`, and it stays quiet for a while.
    pub fn hush(&mut self, secs: f32) -> Option<Cue> {
        let plays = self.left > 0.0;
        if plays || self.quiet > 0.0 {
            self.rest = self.within(AFTER);
        }
        (self.left, self.quiet) = (0.0, if plays { -secs } else { self.quiet.min(0.0) });
        plays.then_some(Cue::Fade(secs))
    }

    /// Another world, or back to the title screen: what plays dies away with the old one.
    pub fn travel(&mut self) -> Option<Cue> {
        let cue = self.hush(6.0);
        (self.place, self.rest) = (None, 0.0);
        cue
    }

    /// The player turns the music on or off. Back on, a piece begins soon, so they hear that it is.
    pub fn turn(&mut self, on: bool) -> Option<Cue> {
        if on == self.on {
            return None;
        }
        self.on = on;
        let cue = self.hush(1.0);
        (self.last, self.rest, self.settle) = (None, 3.0, 0.0);
        cue
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::mood;
    use super::*;
    use crate::sim::game::DAY_SECS;
    use crate::sim::nature::Weather;

    const DT: f32 = 0.1;

    /// Pieces as long as real ones, for every place.
    fn works() -> &'static [Work] {
        use Place::{Day, Deep, Evening, Fire, Night, Title, Upper, Winter};
        let tune = Tune { root: 2, scale: [0, 2, 4, 7, 9] };
        let w = |p: &[Place], secs| Work { places: p.to_vec(), tune, secs };
        Box::leak(Box::new([
            w(&[Title], 130.0),
            w(&[Evening, Title], 140.0),
            w(&[Day], 150.0),
            w(&[Day, Winter], 140.0),
            w(&[Night], 190.0),
            w(&[Night, Fire], 180.0),
            w(&[Upper], 160.0),
            w(&[Upper, Deep], 170.0),
            w(&[Deep], 150.0),
        ]))
    }
    /// The land at a moment counted in seconds from the first morning.
    fn land(t: f32) -> Mood<'static> {
        let time = (t / DAY_SECS).fract();
        Mood { time, ..mood(-1.0, time > 0.68 && time < 0.97, Weather::default()) }
    }
    /// Lets the time from `t0` to `t1` go by and notes what was asked for, and when.
    fn live(d: &mut Director, t0: f32, t1: f32, at: impl Fn(f32) -> Mood<'static>) -> Vec<(f32, Cue)> {
        (0..((t1 - t0) / DT) as u32)
            .map(|i| t0 + i as f32 * DT)
            .filter_map(|t| d.tick(DT, &at(t)).map(|c| (t, c)))
            .collect()
    }
    /// When each piece began, and which.
    fn begun(cues: &[(f32, Cue)]) -> Vec<(f32, usize)> {
        cues.iter().filter_map(|(t, c)| if let Cue::Play(p) = c { Some((*t, *p)) } else { None }).collect()
    }

    #[test]
    fn silence_is_the_rule() {
        let places: [fn(f32) -> Mood<'static>; 3] = [
            land,
            |t| Mood { depth: 60.0, ..land(t) },
            // Up and down all day.
            |t| Mood { depth: if t % 300.0 < 170.0 { -1.0 } else { 40.0 }, ..land(t) },
        ];
        for (i, at) in places.into_iter().enumerate() {
            let mut d = Director::with(7, works());
            let secs = 60.0 * DAY_SECS;
            let all = begun(&live(&mut d, 0.0, secs, at));
            for w in all.windows(2) {
                let end = w[0].0 + works()[w[0].1].secs;
                assert!(w[1].0 - end >= BEFORE_NIGHT - 1.0, "only {:.0} s of silence", w[1].0 - end);
                assert!(w[0].1 != w[1].1, "{:?} twice in a row", w[0].1);
            }
            let share = all.iter().map(|(_, p)| works()[*p].secs).sum::<f32>() / secs;
            println!("place {i}: {} pieces in 60 days, music {:.0}% of the time", all.len(), share * 100.0);
            assert!((0.2..0.5).contains(&share), "place {i}: music {share:.2} of the time");
        }
    }

    #[test]
    fn the_night_is_served_first() {
        let mut d = Director::with(11, works());
        let all = begun(&live(&mut d, 0.0, 60.0 * DAY_SECS, land));
        let (mut own, mut late) = (0, 0.0f32);
        for night in 0..60 {
            let dark = (night as f32 + 0.68) * DAY_SECS;
            let dawn = (night as f32 + 0.97) * DAY_SECS;
            let heard = |(t, p): &&(f32, usize)| *t < dawn && t + works()[*p].secs > dark + 30.0;
            let (t, p) = all.iter().find(heard).unwrap_or_else(|| panic!("night {night} has no music"));
            if *t >= dark {
                assert!(works()[*p].places.contains(&Place::Night), "night {night} begins with piece {p}");
                own += 1;
                late = late.max(t - dark);
            }
        }
        println!("{own} of 60 nights have their own piece, {late:.0} s after dark at the latest");
        assert!(own >= 30 && late < (LAST_CALL - 0.68) * DAY_SECS);
        // Nothing begins by day that would run into the evening's end.
        for (t, p) in &all {
            let day = (t / DAY_SECS).fract();
            assert!(!(0.68 - BEFORE_DARK + 0.01..0.58).contains(&day), "piece {p} begins at {day:.2}");
        }
    }

    /// The pieces there are now, out on the land and far from any fire.
    #[test]
    fn a_night_away_from_home_has_music_too() {
        let secs = |p: usize| book().works[p].secs;
        for seed in 0..6 {
            let mut d = Director::new(seed);
            let all = begun(&live(&mut d, 0.0, 60.0 * DAY_SECS, land));
            for night in 0..60 {
                let dark = (night as f32 + 0.68) * DAY_SECS;
                let dawn = (night as f32 + 0.97) * DAY_SECS;
                let heard = all.iter().any(|(t, p)| *t < dawn && t + secs(*p) > dark + 30.0);
                assert!(heard, "seed {seed}: night {night} has no music");
            }
            let still = all.windows(2).map(|w| w[1].0 - w[0].0 - secs(w[0].1)).fold(0.0, f32::max);
            println!("seed {seed}: silent for {still:.0} s at the longest");
            assert!(still < 9.0 * 60.0, "seed {seed}: silent for {still:.0} s");
        }
    }

    /// By the Hearth two pieces fit a first night, and the one made for the night goes first.
    #[test]
    fn a_first_night_is_a_night() {
        let night = 0.69 * DAY_SECS;
        for seed in 0..20 {
            let mut d = Director::new(seed);
            let all = begun(&live(&mut d, night, night + 30.0, |t| Mood { home: true, ..land(t) }));
            let (_, p) = all[0];
            assert!(book().works[p].places.contains(&Place::Night), "seed {seed}: {}", PAGES[p].0);
        }
    }

    #[test]
    fn danger_sends_it_away() {
        let grave: [fn(Mood<'static>) -> Mood<'static>; 4] = [
            |m| Mood { danger: true, ..m },
            |m| Mood { still: true, ..m },
            |m| Mood { stir: 60.0, ..m },
            |m| Mood { depth: 900.0, biome: hush(), ..m },
        ];
        for (i, grave) in grave.into_iter().enumerate() {
            let mut d = Director::with(3, works());
            let (t, _) = begun(&live(&mut d, 0.0, 100.0, land))[0];
            assert!(t >= SETTLE.0, "it waits until one has looked around");
            let during = live(&mut d, 100.0, 160.0, |t| grave(land(t)));
            assert_eq!(during, [(100.0, Cue::Fade(5.0))], "case {i}: one soft end and nothing more");
            let after = live(&mut d, 160.0, 160.0 + AFTER.0 - 1.0, land);
            assert_eq!(after, [], "case {i}: a while of silence");
        }
        // Where the mountain is only uneasy a piece plays on, but none begins.
        let mut d = Director::with(3, works());
        assert_eq!(live(&mut d, 0.0, 200.0, |t| Mood { stir: 40.0, ..land(t) }), []);
    }
    fn hush() -> &'static crate::sim::db::BiomeDef {
        let all = &crate::sim::db::db().biomes;
        all.iter().find(|b| b.id == BiomeId::Hush).expect("the Hush")
    }

    #[test]
    fn the_game_opens_with_its_own_piece() {
        let title = |t: f32| Mood { title: true, danger: true, ..land(t) };
        for seed in 0..20 {
            let mut d = Director::with(seed, works());
            let first = live(&mut d, 0.0, 60.0, title);
            assert_eq!(first.len(), 1);
            assert!(first[0].0 < 2.0 && first[0].1 == Cue::Play(0), "{first:?}");
            // Into a world: it dies away softly, and the land has a moment to itself.
            assert_eq!(d.travel(), Some(Cue::Fade(6.0)));
            let land = begun(&live(&mut d, 60.0, 160.0, land));
            assert!(land[0].0 - 60.0 > SETTLE.0 && works()[land[0].1].places.contains(&Place::Day));
            // And back. The title piece is not the last one heard, so it opens again.
            d.travel();
            let again = begun(&live(&mut d, 160.0, 600.0, title));
            assert!(again[0].0 - 160.0 > 5.0 && again[0].1 == 0);
            assert_eq!(again[1].1, 1, "then the other one that fits, after some silence");
        }
    }

    /// A chime that rings into a piece belongs to it: most of what the page sounds like are its five notes.
    #[test]
    fn the_chimes_are_at_home_in_the_piece() {
        for ((name, _), (work, piece)) in PAGES.iter().zip(book().works.iter().zip(pieces())) {
            let notes = work.tune.scale.map(|s| (work.tune.root + s) % 12);
            let sum = |of: &dyn Fn(i32) -> bool| -> f32 {
                let all = piece.events.iter().map(|e| e.note).filter(|n| of(n.key.round() as i32 % 12));
                all.map(|n| n.secs * n.touch).sum()
            };
            let share = sum(&|k| notes.contains(&k)) / sum(&|_| true);
            println!("{name}: {:.0}% of it lies on {:?}", share * 100.0, work.tune);
            assert!(share > 0.6, "{name}: {:?} is another key", work.tune);
        }
    }

    #[test]
    fn off_means_off() {
        let mut d = Director::with(5, works());
        live(&mut d, 0.0, 100.0, land);
        assert_eq!(d.turn(false), Some(Cue::Fade(1.0)));
        assert_eq!(d.turn(false), None);
        let t0 = 5.05 * DAY_SECS;
        assert_eq!(live(&mut d, 100.0, t0, land), []);
        assert_eq!(d.turn(true), None);
        let back = begun(&live(&mut d, t0, t0 + 10.0, land));
        assert_eq!(back.len(), 1, "one hears at once that it is back");
        // Under a menu time goes by, and nothing begins.
        d.travel();
        (0..9000).for_each(|_| d.wait(DT));
        assert!(live(&mut d, t0, t0 + 60.0, land)[0].0 - t0 >= SETTLE.0);
    }

    /// The pieces of the game leave no place without music.
    #[test]
    fn every_place_has_music() {
        use Place::{Day, Deep, Evening, Night, Title, Upper};
        let works = &book().works;
        for (places, need) in [(&[Title, Upper, Deep][..], 2), (&[Day, Evening, Night][..], 1)] {
            for place in places {
                let n = works.iter().filter(|w| w.places.contains(place)).count();
                assert!(n >= need, "{place:?} has {n} pieces and needs {need}");
            }
        }
        for (w, (name, _)) in works.iter().zip(PAGES) {
            assert!((60.0..200.0).contains(&w.secs), "{name} lasts {:.0} s", w.secs);
        }
    }
}
