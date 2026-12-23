//! What the weather does to people, whoever steers them: how cold or hot they are, what they put
//! on against it, and what Kin do about it by themselves.
//!
//! `Game::comfort` says how the air feels to somebody at a spot this moment. Here it sinks in.
//! `Own::chill` and `Own::heat` drift, over minutes, to what the air makes of them and never
//! past it: a crisp day makes people rub their hands, and only bitter weather that is ignored for
//! long makes anyone ill (ails.rs). The warmest thing to do about it is always close by: a fire,
//! four walls, a coat.
use super::clime::Falls;
use super::db::{BiomeId, ItemId, ItemKind, db, item, item_def, tile};
use super::game::Game;
use super::kin::{Kin, Role, Task};
use super::life::{Dice, Own};
use super::path::{self, P};
use super::ready::About;
use super::season::LANDS;
use glam::vec2;

/// Clothes for the weather. Someone's are a set of bits, in this order.
pub const CLOTHES: [ItemId; 3] = [item::WARM_COAT, item::WARM_HAT, item::STRAW_HAT];
pub const COAT: u8 = 1;
pub const WARM_HAT: u8 = 2;
pub const STRAW_HAT: u8 = 4;

/// Chill or heat from which it shows, from which it slows people down, and from which it gets to
/// their health, of 100.
pub const SHOWS: u8 = 15;
pub const BITES: u8 = 35;
pub const HARD: u8 = 60;
/// Kin leave their work for a fire or the shade from here on, and go back below `EASED`.
const GO_IN: u8 = 45;
const EASED: u8 = 20;
/// How far the air goes with someone: a chill of this times what `comfort` says.
const DEPTH: f32 = 250.0;
/// Seconds between changes of clothes, and between two breaks for the weather.
const DWELL: u64 = 20;
const APART: u64 = 100;
/// Seconds after which someone who is in a bad way looks for a fire once more.
const AGAIN: u64 = 10;
/// What is left of the cold behind walls or by a fire, and of the heat in the shade.
const LEFT: f32 = 0.12;
/// Warmth that hard work adds.
const TOIL: f32 = 0.08;
/// Warm things are due where the days are colder than this, straw hats where they are hotter.
const COLD_DAYS: f32 = -0.2;
const HOT_DAYS: f32 = 0.27;
/// How many days before the cold a coat is thought of, and before the heat a straw hat.
const AHEAD: (f64, f64) = (4.0, 2.0);
/// Days unused after which clothes go back to the Stores.
const UNUSED: u32 = 2;
/// How far from a fire people still go about in a blizzard.
const IN_REACH: i32 = 12;

/// How the air feels to someone (`Game::comfort`). 0 is nothing to speak of, 0.15 makes people
/// shiver or wipe their brow, 0.4 is hard weather, and wet skin in cold air adds 0.9.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Comfort {
    pub cold: f32,
    pub hot: f32,
    /// Behind walls and a roof.
    pub snug: bool,
    /// Out of the sun, or beside water.
    pub shade: bool,
}

/// What the air meets: skin, clothes and how hard they are at it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dress {
    pub wet: bool,
    /// Garb over the shirt.
    pub garb: bool,
    /// Bits of `CLOTHES`.
    pub worn: u8,
    /// Digging, chopping, building or running.
    pub toil: bool,
}

/// How far the cold or the heat has got to someone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Felt {
    #[default]
    Fine,
    Mild,
    Strong,
    Severe,
}
impl Felt {
    fn of(v: u8) -> Felt {
        match v {
            v if v < SHOWS => Felt::Fine,
            v if v < BITES => Felt::Mild,
            v if v < HARD => Felt::Strong,
            _ => Felt::Severe,
        }
    }
}

impl Own {
    /// How the weather has got to them, and whether it is the heat.
    pub fn felt(&self) -> (Felt, bool) {
        (Felt::of(self.chill.max(self.heat)), self.heat > self.chill)
    }
    /// One look at someone: the air sinks in. `eased` is a place that helps against the cold, and
    /// one that helps against the heat.
    fn sink(&mut self, air: Comfort, eased: (bool, bool), dice: &mut Dice) {
        for (v, feels, eased) in [(&mut self.chill, air.cold, eased.0), (&mut self.heat, air.hot, eased.1)] {
            let gap = (feels * DEPTH).min(100.0) - f32::from(*v);
            if gap.abs() >= 1.0 {
                let by = if gap > 0.0 {
                    0.06 + 0.35 * feels
                } else if eased {
                    -1.2
                } else {
                    -0.3
                };
                dice.nudge(v, by, 100);
            }
        }
    }
    /// Puts on or packs away one of what they `have`, by how the air feels without any of it.
    /// Nobody undresses before they are warm through.
    fn dress(&mut self, bare: Comfort, have: u8, tick: u64, day: u32) {
        if tick < self.dressed + DWELL * 60 {
            return;
        }
        let cold = (bare.cold > 0.06, bare.cold < 0.03 && self.chill < SHOWS);
        let hot = (bare.hot > 0.10, bare.hot < 0.02 && self.heat < SHOWS);
        for (n, (on, off)) in [cold, cold, hot].into_iter().enumerate() {
            let bit = 1 << n;
            let has = self.worn & bit != 0;
            if has {
                self.used[usize::from(bit == STRAW_HAT)] = day;
            }
            // One hat at a time.
            let other = bit != COAT && self.worn & !bit & (WARM_HAT | STRAW_HAT) != 0;
            if has && (off || have & bit == 0) || !has && on && !other && have & bit != 0 {
                self.worn ^= bit;
                self.dressed = tick;
                return;
            }
        }
    }
}

/// How much of the cold and of the heat gets through these clothes.
fn through(worn: u8) -> (f32, f32) {
    let each = CLOTHES.iter().enumerate().filter(|(n, _)| worn & 1 << n != 0);
    each.fold((1.0, 1.0), |a, (_, it)| match item_def(*it).kind {
        ItemKind::Clothes { cold, hot } => (a.0 * cold, a.1 * hot),
        _ => a,
    })
}

/// The clothes for days as cold as `low` and as warm as `high`.
fn asks(low: f32, high: f32) -> u8 {
    let cold = if low < COLD_DAYS { COAT | WARM_HAT } else { 0 };
    cold | if high > HOT_DAYS { STRAW_HAT } else { 0 }
}

fn dist(a: P, b: P) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

impl Game {
    /// How cold or hot someone dressed like `d` feels at `at`: the air there (clime.rs), walls,
    /// shade, rain and wind, what they wear, wet skin and hard work. The one place that knows.
    /// Bodies, illness, clothes, scenes and the shivering on screen all ask here.
    pub fn comfort(&self, at: P, d: Dress) -> Comfort {
        let w = &self.world;
        let snug = self.ext.rooms.at(at).is_some();
        let open = !snug && at.1 < w.surface_at(at.0) + 4;
        let still = self.warmth(vec2(at.0 as f32 + 0.5, at.1 as f32 + 0.5));
        let air = still + if d.toil { TOIL } else { 0.0 };
        let mut cold = (-0.25 - air).max(0.0) * 0.77;
        // Rain and wet skin are a pleasure in warm air and a danger in cold air.
        let soaks = ((0.45 - still) / 0.5).clamp(0.15, 1.0);
        let sky = &self.ext.nature.weather;
        let rained = open && sky.rain > 0.3 && w.falls(at.0) == Falls::Rain;
        if rained {
            cold = cold.max(
                if sky.rain > 0.45 { 0.42 } else { 0.12 }
                    * if super::ready::mutant("rain") { 1.0 } else { soaks },
            );
        } else if open && self.blizzard(at.0) {
            cold += 0.25;
        }
        if snug {
            cold *= LEFT;
        }
        let shade = !open || self.in_shade(at);
        // Only the land or the deep makes anyone sweat. A fire is welcome at any hour.
        let mut hot = (air - 0.3).max(0.0) * 0.84;
        if !open {
            hot = if w.biome_at(at.0, at.1) == BiomeId::Ember { hot.min(0.2) } else { 0.0 };
        } else if w.land_warmth(at.0) <= 0.3 || d.wet || rained && !super::ready::mutant("rain") {
            hot = 0.0;
        } else if shade {
            hot *= LEFT;
        }
        let (c, h) = through(d.worn);
        cold *= c * if d.garb { 0.75 } else { 1.0 };
        if d.wet {
            cold += 0.9 * soaks;
        }
        Comfort { cold, hot: hot * h, snug, shade }
    }

    /// The one steered on this screen, as a Kin: their body and clothes are the player's.
    fn is_me(&self, k: &Kin) -> bool {
        self.ext.me.as_ref().is_some_and(|m| m.id == k.id)
    }
    /// Where someone is and what the air meets there.
    pub(super) fn dressed(&self, k: &Kin) -> (P, Dress) {
        let worn = self.ext.life.own(k.id).map_or(0, |o| o.worn);
        if self.is_me(k) {
            let p = &self.player;
            let toil = p.swing > 0.0 || p.body.vel.x.abs() > 5.0;
            return (p.body.tile(), Dress { wet: p.body.wet, garb: p.garb.is_some(), worn, toil });
        }
        let toil = matches!(k.task, Task::Dig(_) | Task::Chop(_) | Task::Build(_)) && k.arrived();
        // A Grower goes about in a straw hat all year.
        let worn = if k.role == Role::Grower && worn & WARM_HAT == 0 { worn | STRAW_HAT } else { worn };
        (k.tile(), Dress { wet: k.body.wet, garb: k.gear.garb.is_some(), worn, toil })
    }
    /// How the air feels to somebody where they are, dressed as they are.
    pub fn feels(&self, k: &Kin) -> Comfort {
        let (at, d) = self.dressed(k);
        self.comfort(at, d)
    }

    /// How well someone's breath shows in the air where they are, 0..1.
    pub fn frosty(&self, k: &Kin) -> f32 {
        let (x, y) = self.dressed(k).0;
        ((-0.08 - self.warmth(vec2(x as f32 + 0.5, y as f32 - 0.5))) / 0.4).clamp(0.0, 1.0)
    }

    /// Leaves, a roof or a ledge overhead, or water at one's feet.
    fn in_shade(&self, (x, y): P) -> bool {
        let w = &self.world;
        let water = |x: i32| {
            let (n, lava) = w.liquid(x, y + 1);
            n > 100 && !lava
        };
        self.shaded(x, y) || (2..=10).any(|d| w.solid(x, y - d)) || (x - 2..=x + 2).any(water)
    }
    /// Behind walls, or by a fire. Asked for everybody, so it only looks round about.
    fn sheltered(&self, at: P) -> bool {
        let fire = |x: i32, y: i32| (x, y) == self.world.hearth || self.world.get(x, y) == tile::CAMPFIRE;
        self.ext.rooms.at(at).is_some()
            || (at.1 - 4..=at.1 + 4).any(|y| (at.0 - 8..=at.0 + 8).any(|x| fire(x, y)))
    }

    /// One look at somebody, once a second: the air sinks in, and they dress for it from what
    /// they `have`.
    pub(super) fn weather(&mut self, id: u32, (at, d): (P, Dress), have: u8) {
        let warm = self.sheltered(at);
        // Asleep on the ground round the fire is not out in the cold.
        let walls = |mut c: Comfort| {
            if warm && !c.snug {
                c.cold *= LEFT;
            }
            c
        };
        let air = walls(self.comfort(at, d));
        let bare = walls(self.comfort(at, Dress { worn: 0, wet: false, toil: false, ..d }));
        let (tick, day) = (self.tick, self.day);
        let mut dice = self.ext.life.dice.unwrap_or_default();
        let o = self.ext.life.own_mut(id);
        o.sink(air, (warm, air.shade || d.wet), &mut dice);
        o.dress(bare, have, tick, day);
        self.ext.life.dice = Some(dice);
    }

    /// The same for whoever carries the Lantern: they wear what is in their pack, and are told in
    /// good time.
    pub(super) fn weather_me(&mut self) {
        let Some((id, d)) = self.ext.me.as_ref().map(|m| (m.id, self.dressed(m))) else { return };
        // What they wore as one of the Kin is theirs to carry now.
        let had = std::mem::take(&mut self.ext.life.own_mut(id).closet);
        let mut have = 0;
        for (n, it) in CLOTHES.into_iter().enumerate() {
            if had & 1 << n != 0 {
                let left = self.player.bag.add(it, 1);
                self.stores.add(it, left);
            }
            have |= u8::from(self.player.bag.count(it) > 0) << n;
        }
        self.weather(id, d, have);
        let o = self.ext.life.own_mut(id);
        let (felt, hot) = o.felt();
        let was = o.told;
        o.told = if felt == Felt::Fine { felt } else { felt.max(was) };
        if felt <= was || felt < Felt::Strong {
            return;
        }
        let (title, body, color) = match (felt, hot) {
            (Felt::Strong, false) => {
                ("You are cold", "A fire, a room or a warm coat helps.", [170, 206, 250])
            }
            (_, false) => (
                "You are freezing",
                "Your hands are slow and wounds hardly heal. Get to a fire.",
                [130, 180, 255],
            ),
            (Felt::Strong, true) => ("You are hot", "Shade, water or a straw hat helps.", [255, 206, 120]),
            (_, true) => (
                "The heat gets to you",
                "Your arms are heavy and wounds hardly heal. Get out of the sun.",
                [255, 150, 90],
            ),
        };
        self.toast(title, body, color);
    }

    /// What the weather leaves of someone's speed at work.
    pub fn weathered(&self, id: u32) -> f32 {
        let felt = self.ext.life.own(id).map_or(Felt::Fine, |o| o.felt().0);
        [1.0, 1.0, 0.93, 0.84][felt as usize]
    }
    /// How much faster than usual the weather tires someone.
    pub(super) fn wears(&self, id: u32) -> f32 {
        let v = self.ext.life.own(id).map_or(0, |o| o.chill.max(o.heat));
        1.0 + f32::from(v.saturating_sub(SHOWS)) * 0.005
    }

    // ---- what Kin do about it ------------------------------------------------------------------

    /// A storm where it snows, the one the news speaks of and the picture shows. Nobody should be
    /// far out in it.
    pub fn blizzard(&self, x: i32) -> bool {
        self.storm_on() && self.world.falls(x) == Falls::Snow
    }
    /// Once a second: where the fires are, but only while it storms.
    pub(super) fn note_fires(&mut self) {
        self.ext.life.fires = if self.storm_on() { self.campfires() } else { vec![] };
    }
    /// Out in a blizzard, away from any fire: no place to go for a berry.
    pub(super) fn wild(&self, p: P) -> bool {
        let fires = &self.ext.life.fires;
        !fires.is_empty()
            && self.blizzard(p.0)
            && self.outdoors(p.0, p.1)
            && fires.iter().all(|f| dist(*f, p) > IN_REACH)
    }

    /// Kin by a fire or in the shade for the weather's sake.
    fn taking_cover(&self) -> usize {
        self.kin.iter().filter(|k| self.ext.life.own(k.id).is_some_and(|o| o.airing)).count()
    }
    /// Whoever came to the fire or into the shade for it stays until they are themselves again,
    /// `secs` in. Then not again for a while, so nobody spends the winter between the fire and the
    /// door. A sit down for its own sake is as short as ever.
    pub(super) fn still_mending(&mut self, i: usize, secs: f32) -> bool {
        let tick = self.tick;
        let o = self.ext.life.own_mut(self.kin[i].id);
        if o.airing && (secs >= 80.0 || o.chill.max(o.heat) <= EASED) {
            (o.aired, o.airing) = (tick, false);
        }
        o.airing
    }

    /// Too cold or too hot to go on: to a fire, a room, the shade or the water. A third of the
    /// colony at a time and the rest after them, unless it is bad.
    pub(super) fn take_cover(&mut self, i: usize, from: P) -> bool {
        let id = self.kin[i].id;
        if self.kin[i].follow || self.tide.is_some() || self.ext.raid.is_some() {
            return false;
        }
        if self.wild(from) && self.walk_home(i, from, Task::Rest, "Inside. This is no weather for a walk.") {
            return true;
        }
        // A joke or a shout got them up, and it was over in the meantime: somebody else's turn.
        self.still_mending(i, 0.0);
        let Some(o) = self.ext.life.own(id) else { return false };
        let worst = o.chill.max(o.heat);
        let (cold, bad) = (o.chill >= o.heat, worst >= HARD);
        let since = |secs: u64| o.aired == 0 || self.tick >= o.aired + secs * 60;
        let turn = since(APART) && self.taking_cover() * 3 < self.kin.len().max(3);
        // Or it was not: back to where they were.
        if !o.airing && (worst < GO_IN || !(turn || bad && since(AGAIN))) {
            return false;
        }
        let words = match (cold, bad) {
            (true, false) => ["My fingers have gone on strike. Fire.", "Five minutes by the fire, then."],
            (true, true) => ["Fire. Now. Please.", "I cannot feel my nose. Is it there?"],
            (false, false) => ["Shade. Just for a moment.", "Too hot. Somebody turn it down."],
            (false, true) => ["The ground is swimming. Shade.", "I am soup. Hot soup."],
        };
        let say = words[self.ext.life.dice().index(words.len())];
        let went = if cold { self.seek_fire(i, from, say) } else { self.seek_shade(i, from, say) };
        let tick = self.tick;
        let o = self.ext.life.own_mut(id);
        o.airing = went;
        if !went {
            // Nothing near that helps: on with it, and look again later.
            o.aired = tick;
        }
        went
    }
    /// Those told to follow stay, and say when it is too much for them.
    pub(super) fn plead(&mut self, i: usize) {
        match self.ext.life.own(self.kin[i].id).map(Own::felt) {
            Some((Felt::Severe, false)) => self.kin[i].think("I am freezing. Can we find a fire?"),
            Some((Felt::Severe, true)) => self.kin[i].think("It is too hot here. Shade, please."),
            _ => {}
        }
    }
    /// Home, or to a fire on the way there if that is a good deal nearer.
    fn seek_fire(&mut self, i: usize, from: P, say: &str) -> bool {
        let (fire, home) = (self.campfire_near(from), self.home_of(i));
        // A long way back from the deep is for when it is bad.
        let bad = self.ext.life.own(self.kin[i].id).is_some_and(|o| o.chill >= HARD);
        if !bad && dist(fire, from).min(dist(home, from)) > 60 {
            return false;
        }
        if dist(home, from) <= dist(fire, from) + 12 {
            return self.walk_home(i, from, Task::Rest, say);
        }
        let goal = (fire.0 + (self.kin[i].id % 7) as i32 - 3, fire.1);
        let w = &self.world;
        let near = |p: P| (p.0 - goal.0).abs() <= 1 && (p.1 - goal.1).abs() <= 2 && path::spot(w, p.0, p.1);
        let Some(r) = self.way(from, goal, 6000, near) else { return false };
        self.kin[i].think(say);
        self.kin[i].go(r, Task::Rest);
        true
    }
    fn seek_shade(&mut self, i: usize, from: P, say: &str) -> bool {
        let w = &self.world;
        // A dark hole is cool as well, but it has things in it that bite.
        let seen = |p: P| p.1 < w.surface_at(p.0) + 4 || self.lit(p.0, p.1);
        let cool = |p: P| path::spot(w, p.0, p.1) && seen(p) && self.comfort(p, Dress::default()).hot < 0.12;
        let Some(r) = self.way(from, from, 500, cool) else { return false };
        self.kin[i].think(say);
        self.kin[i].go(r, Task::Rest);
        true
    }

    // ---- clothes -------------------------------------------------------------------------------

    /// What is worth making: what the air is usually like some days from now where the colony
    /// lives. Neither one odd day nor the last cold of a winter sends anyone to work.
    fn coming(&self) -> u8 {
        let (land, now) = (self.home_land(), &self.world.now);
        let then = |days: f64| if self.ext.year.still { now.mean[land] } else { now.usual(land, days) };
        asks(then(AHEAD.0), then(AHEAD.1))
    }
    /// What is good to have at hand now: that, and what today asks for.
    fn due(&self) -> u8 {
        let today = self.world.now.mean[self.home_land()];
        self.coming() | asks(today, today)
    }
    fn home_land(&self) -> usize {
        usize::from(self.world.climate) % LANDS
    }
    /// What Kin `k` should have at hand: what is due, and what they missed lately.
    fn wants(&self, k: &Kin, due: u8) -> u8 {
        let Some(o) = self.ext.life.own(k.id) else { return due };
        let mut v = due;
        for (state, last, bits) in [(o.chill, o.used[0], COAT | WARM_HAT), (o.heat, o.used[1], STRAW_HAT)] {
            if state >= BITES || last > 0 && self.day < last + UNUSED {
                v |= bits;
            }
        }
        if k.role == Role::Grower { v & !STRAW_HAT } else { v }
    }
    /// How many people have no piece `n` of `CLOTHES` that the days ahead ask for.
    pub(super) fn without(&self, n: usize) -> u32 {
        let (due, bit) = (self.coming(), 1 << n);
        if due & bit == 0 || super::ready::mutant("coats") {
            return 0;
        }
        let bare = |k: &&Kin| {
            self.wants(k, due) & bit != 0 && self.ext.life.own(k.id).is_none_or(|o| o.closet & bit == 0)
        };
        self.kin.iter().filter(bare).count() as u32
    }
    /// The fibre it takes to sew all that is still missing, if there is no hide.
    pub(super) fn to_sew(&self) -> u32 {
        let one = |it: ItemId| {
            let r = db().recipes.iter().rfind(|r| r.out == it);
            r.map_or(0, |r| r.needs.iter().map(|n| n.1).sum::<u32>())
        };
        let left =
            |(n, it): (usize, &ItemId)| self.without(n).saturating_sub(self.stores.get(*it)) * one(*it);
        CLOTHES.iter().enumerate().map(left).sum()
    }
    /// At the Stores: takes what they want for the weather, and puts back what has hung on its
    /// peg for days.
    pub(super) fn wardrobe(&mut self, i: usize) {
        let at = self.kin[i].tile();
        let id = self.kin[i].id;
        if self.kin[i].asleep || dist(self.store_near(at), at) > 8 {
            return;
        }
        let want = self.wants(&self.kin[i], self.due());
        let (closet, worn) = self.ext.life.own(id).map_or((0, 0), |o| (o.closet, o.worn));
        for (n, it) in CLOTHES.into_iter().enumerate() {
            let bit = 1 << n;
            if want & bit != 0 && closet & bit == 0 {
                let pack = self.ext.packs.iter_mut().find(|p| p.0 == id);
                let own = pack.is_some_and(|p| p.1.bag.take(it, 1) > 0);
                if own || self.stores.take(it, 1) > 0 {
                    self.ext.life.own_mut(id).closet |= bit;
                    return;
                }
            } else if want & bit == 0 && closet & bit != 0 && worn & bit == 0 {
                self.ext.life.own_mut(id).closet &= !bit;
                self.stores.add(it, 1);
                return;
            }
        }
    }
    /// The clothes of someone who is gone go to the Stores.
    pub(super) fn leave_clothes(&mut self, id: u32) {
        let had = std::mem::take(&mut self.ext.life.own_mut(id).closet);
        for (n, it) in CLOTHES.into_iter().enumerate() {
            self.stores.add(it, u32::from(had >> n & 1));
        }
    }

    /// One of each for everybody, of what the season calls for: from hide where there is some, and
    /// from grass where there is not. A wet day in spring is no reason to use up the grass. Then
    /// they make do with what hangs in the Stores.
    pub(super) fn make_clothes(&mut self, i: usize, from: P) -> bool {
        for it in CLOTHES.into_iter().filter(|it| self.short_of(*it)).collect::<Vec<_>>() {
            let rs: Vec<usize> = (0..db().recipes.len())
                .filter(|r| db().recipes[*r].out == it && self.station_near_home(db().recipes[*r].at))
                .collect();
            // One at the bench is enough, and one to cut the grass. The others go on with their work.
            if self.kin.iter().any(|k| matches!(k.task, Task::Cook(r) if rs.contains(&usize::from(r)))) {
                return false;
            }
            if let Some(r) = rs.iter().copied().find(|r| self.may_spend(&db().recipes[*r].needs, 1)) {
                let ok = self.kin_craft(i, from, r);
                if ok {
                    self.remark(i, About::Coat);
                }
                return ok;
            }
            let cuts =
                |k: &Kin| matches!(k.task, Task::Dig(p) if self.world.get(p.0, p.1) == tile::TALLGRASS);
            if self.kin.iter().any(cuts) {
                return false;
            }
            if let Some(r) = rs.last()
                && self.craft_or_gather(i, from, *r, false, 0)
            {
                return true;
            }
        }
        false
    }

    /// Plain words for someone who sees to themselves, for the Kin panel.
    pub(super) fn weather_words(&self, k: &Kin) -> Option<(String, &'static str)> {
        let o = self.ext.life.own(k.id).filter(|_| k.task == Task::Rest)?;
        let (_, hot) = o.felt();
        if o.chill.max(o.heat) <= SHOWS {
            return None;
        }
        Some((if hot { "Cooling off in the shade" } else { "Getting warm" }.into(), "rest"))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::sim::player::Input;
    use crate::sim::season::Season;

    /// A home in country `land` on a day of the year, by day and in calm weather, with `n` Kin
    /// round the first fire and nothing coming.
    pub(in crate::sim) fn world(land: u8, day: f32, n: usize) -> Game {
        let home = |g: &Game| g.world.climate_at(g.world.hearth.0);
        let mut g = (1..60).map(Game::new).find(|g| home(g) == land).expect("somebody lives there");
        g.day = 4;
        g.set_date(day);
        g.kin.clear();
        for i in 0..n {
            let (x, y) = g.world.hearth;
            let k = g.spawn_kin(vec2((x + i as i32 % 5 - 2) as f32 + 0.5, y as f32 + 1.0));
            g.kin[k].bed = None;
        }
        (g.next_tide, g.ext.next_raid) = (999, 999);
        g.ext.life.next_ask = u64::MAX;
        calm(&mut g);
        g
    }
    /// High summer in the dunes, with one Kin at `at` on a level stretch of dry land, far from
    /// anybody's home.
    fn dunes() -> (Game, P) {
        let mut g = world(0, 8.5, 1);
        g.stand_in(3);
        let near = g.player.body.tile().0;
        let w = &g.world;
        // The most level stretches are ponds, and what is laid over one sinks.
        let wet = |x: i32| (-1..4).any(|k| w.liquid(x, w.surface_at(x) + k).0 > 0);
        let uneven = |x: &i32| (-8..=18).map(|dx| (w.surface_at(x + dx) - w.surface_at(*x)).abs()).max();
        let x = (near + 15..near + 120)
            .filter(|x| !(-10..=20).any(|dx| wet(x + dx)))
            .min_by_key(uneven)
            .expect("dry land");
        let y = w.surface_at(x) - 1;
        for dx in -8..=18 {
            (0..14).for_each(|up| g.world.set(x + dx, y - up, tile::AIR));
            (1..4).for_each(|down| g.world.set(x + dx, y + down, tile::DIRT));
        }
        g.kin[0].body.pos = vec2(x as f32 + 0.5, y as f32 + 1.0);
        g.kin[0].reset_task();
        g.set_date(8.5);
        calm(&mut g);
        (g, (x, y))
    }
    fn calm(g: &mut Game) {
        (g.time, g.ext.nature.weather.rain) = (0.3, 0.0);
        g.world.now.day_k = 1.0;
    }
    fn own(g: &Game, i: usize) -> &Own {
        g.ext.life.own(g.kin[i].id).expect("everybody has a body")
    }
    /// How many of each piece there are, in the Stores and on people.
    fn pieces(g: &Game) -> [u32; 3] {
        let mut v = CLOTHES.map(|it| g.stores.get(it) + g.player.bag.count(it));
        for (n, v) in v.iter_mut().enumerate() {
            *v += g.ext.life.own.iter().filter(|o| o.closet >> n & 1 == 1).count() as u32;
            *v += g.ext.packs.iter().map(|p| p.1.bag.count(CLOTHES[n])).sum::<u32>();
        }
        v
    }

    #[test]
    fn cold_sinks_in_over_minutes_and_no_further_than_the_air_goes() {
        let mut dice = Dice::new(5);
        let mut look = |o: &mut Own, cold: f32, eased: bool, secs: usize| {
            for _ in 0..secs {
                o.sink(Comfort { cold, ..Comfort::default() }, (eased, false), &mut dice);
            }
            o.chill
        };
        // A mild winter noon is felt and no more, however long.
        let mut o = Own::default();
        let v = look(&mut o, 0.09, false, 3000);
        assert!((SHOWS..BITES).contains(&v), "{v}");
        // Bitter air takes minutes to bite, and is dangerous in the end.
        let mut o = Own::default();
        assert!(look(&mut o, 0.5, false, 60) < BITES, "a minute out of doors is nothing");
        let v = look(&mut o, 0.5, false, 180);
        assert!((GO_IN..90).contains(&v), "after four minutes {v}");
        assert!(look(&mut o, 0.5, false, 900) > 95);
        // By a fire it is gone within a minute or two, in mild air it takes much longer.
        let mut away = o.clone();
        assert!(look(&mut o, 0.0, true, 90) < SHOWS);
        assert!(look(&mut away, 0.0, false, 90) > HARD);
    }

    #[test]
    fn the_same_air_for_everybody_and_every_help_helps() {
        let g = world(1, 20.5, 1);
        let (hx, _) = g.world.hearth;
        let x = hx + 60;
        let at = (x, g.world.surface_at(x) - 1);
        let bare = Dress::default();
        let cold = |d: Dress| g.comfort(at, d).cold;
        assert!(cold(bare) > 0.4, "winter in snow country: {}", cold(bare));
        assert!(cold(Dress { worn: COAT, ..bare }) < cold(bare) * 0.6);
        assert!(cold(Dress { worn: COAT | WARM_HAT, ..bare }) < cold(Dress { worn: COAT, ..bare }));
        assert!(cold(Dress { toil: true, ..bare }) < cold(bare), "work warms");
        assert!(cold(Dress { wet: true, ..bare }) > cold(bare) + 0.8, "and a wet shirt does not");
        assert!(g.comfort((hx + 1, g.world.hearth.1), bare).cold < 0.1, "nor is it cold by the fire");
        let (g, at) = dunes();
        let hot = |d: Dress| g.comfort(at, d).hot;
        assert!(hot(bare) > 0.4, "summer in the dunes: {}", hot(bare));
        assert!(hot(Dress { worn: STRAW_HAT, ..bare }) < hot(bare) * 0.7);
        assert!(hot(Dress { wet: true, ..bare }) <= 0.0, "a swim cools");
        assert!(g.comfort(at, Dress { wet: true, ..bare }).cold < 0.2, "and does no harm in the heat");
    }

    /// The same rain on the same meadow, as far as it would get to someone who stays out in it.
    #[test]
    fn rain_is_welcome_at_a_summer_noon_and_bitter_in_late_autumn() {
        let out = |day: f32| {
            let mut g = world(0, day, 0);
            let x = g.world.hearth.0 + 60;
            let at = (x, g.world.surface_at(x) - 1);
            let dry = g.comfort(at, Dress::default());
            g.ext.nature.weather.rain = 0.6;
            let c = g.comfort(at, Dress::default());
            println!("day {day}: {dry:?}, in the rain {c:?}");
            ((dry.cold * DEPTH, dry.hot * DEPTH), (c.cold * DEPTH, c.hot * DEPTH))
        };
        let (dry, wet) = out(8.5);
        assert!(dry.1 > f32::from(SHOWS) && wet.1 <= 0.0, "it takes the heat away: {dry:?} {wet:?}");
        assert!(wet.0 < f32::from(BITES), "and slows nobody down: {wet:?}");
        let (dry, wet) = out(15.5);
        assert!(dry.0 < f32::from(SHOWS) && wet.0 > f32::from(GO_IN), "{dry:?} {wet:?}");
    }

    /// The one who carries the Lantern stands beside a Kin out in the snow, neither with a coat.
    #[test]
    fn a_player_and_a_kin_get_cold_alike_and_the_player_is_told_in_time() {
        let mut g = world(1, 20.5, 1);
        let x = g.world.hearth.0 + 60;
        let at = vec2(x as f32 + 0.5, g.world.surface_at(x) as f32);
        g.kin[0].role = Role::Helper;
        let me = g.ext.me.as_ref().expect("someone carries the Lantern").id;
        let (mut told, mut worst) = (0, 1.0f32);
        for _ in 0..5 * 60 * 60 {
            calm(&mut g);
            g.mobs.clear();
            g.player.teleport(at);
            g.kin[0].reset_task();
            (g.kin[0].body.pos, g.kin[0].wait) = (at + vec2(1.0, 0.0), 9.0);
            g.step(&Input::default());
            worst = worst.min(g.player.hp / g.max_hp());
            told += g
                .fx
                .drain(..)
                .filter(|f| matches!(f, crate::sim::game::Fx::Toast { title, .. } if title.contains("cold")))
                .count();
        }
        let (a, b) = (own(&g, 0).chill, g.ext.life.own(me).expect("the player has a body too").chill);
        println!("after five minutes: Kin {a}, player {b}");
        assert!(a > GO_IN && a.abs_diff(b) < 12, "{a} and {b}");
        assert_eq!(told, 1, "told once");
        assert!(worst > 0.99, "the cold never wounds");
        assert!(g.dig_speed() < 0.97, "but it slows the hands");
        // By the fire it passes.
        let (hx, hy) = g.world.hearth;
        for _ in 0..100 * 60 {
            calm(&mut g);
            g.player.teleport(vec2(hx as f32 + 1.5, hy as f32 + 1.0));
            g.step(&Input::default());
        }
        assert!(g.ext.life.own(me).is_some_and(|o| o.felt().0 == Felt::Fine));
    }

    #[test]
    fn clothes_go_on_in_the_cold_and_back_to_the_stores_when_it_is_over() {
        let mut g = world(2, 20.5, 3);
        for it in CLOTHES {
            g.stores.add(it, 3);
        }
        for _ in 0..90 * 60 {
            calm(&mut g);
            g.step(&Input::default());
        }
        for i in 0..3 {
            assert_eq!(own(&g, i).closet, COAT | WARM_HAT, "everyone took a coat and a warm hat");
        }
        assert_eq!(pieces(&g), [3; 3]);
        // Out of the warmth of the fire they are on.
        let x = g.world.hearth.0 + 40;
        let at = vec2(x as f32 + 0.5, g.world.surface_at(x) as f32);
        for _ in 0..50 * 60 {
            calm(&mut g);
            for k in &mut g.kin {
                (k.body.pos, k.wait) = (at, 9.0);
                k.reset_task();
            }
            g.step(&Input::default());
        }
        assert!((0..3).all(|i| own(&g, i).worn == COAT | WARM_HAT));
        // Spring: off at once, and back on their pegs some days after.
        g.set_date(3.0);
        let (hx, hy) = g.world.hearth;
        for n in 0..150 * 60 {
            calm(&mut g);
            g.world.now.mean = [0.1; LANDS];
            if n == 60 * 60 {
                assert!((0..3).all(|i| own(&g, i).worn == 0 && own(&g, i).closet == COAT | WARM_HAT));
                g.day += UNUSED;
            }
            for k in &mut g.kin {
                (k.body.pos, k.wait) = (vec2(hx as f32 + 0.5, hy as f32 + 1.0), 9.0);
                k.reset_task();
            }
            g.step(&Input::default());
        }
        assert!((0..3).all(|i| own(&g, i).closet == 0), "put away");
        assert_eq!(pieces(&g), [3; 3], "and none lost");
    }

    #[test]
    fn a_coat_goes_along_when_the_lantern_is_passed_on() {
        let mut g = world(1, 20.5, 2);
        let (a, b) = (g.kin[0].id, g.kin[1].id);
        g.ext.life.own_mut(a).closet = COAT | WARM_HAT;
        let all = pieces(&g);
        let wait = |g: &mut Game| {
            for _ in 0..130 {
                calm(g);
                g.step(&Input::default());
            }
        };
        g.take_lantern(a);
        wait(&mut g);
        assert!(g.player.bag.count(item::WARM_COAT) == 1 && g.player.bag.count(item::WARM_HAT) == 1);
        assert_eq!(pieces(&g), all);
        g.take_lantern(b);
        for _ in 0..8 {
            wait(&mut g);
        }
        assert_eq!(pieces(&g), all, "nothing lost");
        assert_eq!(g.ext.life.own(a).map(|o| o.closet), Some(COAT | WARM_HAT), "and theirs again");
    }

    #[test]
    fn they_warm_themselves_in_turns_and_go_back_to_work() {
        let mut g = world(1, 20.5, 6);
        let x = g.world.hearth.0 + 24;
        let y = g.world.surface_at(x);
        for i in 0..6 {
            g.kin[i].body.pos = vec2((x + i as i32) as f32 + 0.5, y as f32);
            g.kin[i].reset_task();
            let id = g.kin[i].id;
            g.ext.life.own_mut(id).chill = GO_IN + 1 + i as u8;
        }
        let (mut most, mut warmed) = (0, std::collections::BTreeSet::new());
        let (mut stay, mut long) = ([0; 6], 0);
        let mut there = 0;
        for _ in 0..4 * 60 * 60 {
            calm(&mut g);
            g.mobs.clear();
            g.step(&Input::default());
            there += g.taking_cover();
            let bad = (0..6).any(|i| own(&g, i).chill >= HARD);
            if !bad {
                most = most.max(g.taking_cover());
            }
            warmed.extend((0..6).filter(|i| own(&g, *i).chill <= EASED));
            for (i, t) in stay.iter_mut().enumerate() {
                let there = g.kin[i].task == Task::Rest && own(&g, i).chill > EASED;
                *t = if there { *t + 1 } else { 0 };
                long = long.max(*t);
            }
        }
        println!("at most {most} of 6 at a time, {} have been, {} s at the longest", warmed.len(), long / 60);
        assert!((1..=2).contains(&most), "a third at a time: {most}");
        assert!(warmed.len() >= 4, "and one after the other they get warm: {}", warmed.len());
        assert!(long < 110 * 60, "nobody spends the winter there");
        let share = there as f32 / (6 * 4 * 60 * 60) as f32;
        assert!(share < 0.3, "the rest of the time they work: {share}");
        assert!((0..6).all(|i| g.illness(g.kin[i].id) == 0));
    }

    #[test]
    fn nobody_walks_into_a_blizzard_for_a_berry() {
        let mut g = world(1, 20.5, 1);
        let x = g.world.hearth.0 + 50;
        let berry = (x, g.world.surface_at(x) - 1);
        g.world.put(berry.0, berry.1, tile::BERRYBUSH);
        g.kin[0].food = 90.0;
        let from = g.kin[0].tile();
        let ripe = |g: &mut Game| {
            g.survey();
            g.ext.brain.ripe = vec![berry];
            g.ripe_near(0, from, false)
        };
        assert_eq!(ripe(&mut g), Some(berry), "on a quiet day they do");
        // Nor does snow in a hard wind keep them in. A storm of it does.
        (g.ext.nature.weather.rain, g.ext.nature.weather.wind) = (0.6, 0.7);
        g.note_fires();
        assert_eq!(ripe(&mut g), Some(berry));
        (g.ext.nature.weather.rain, g.ext.nature.weather.storm) = (0.9, true);
        g.note_fires();
        assert!(g.blizzard(x));
        assert_eq!(ripe(&mut g), None);
        // Whoever is out there comes in.
        g.kin[0].body.pos = vec2(berry.0 as f32 + 0.5, berry.1 as f32 + 1.0);
        g.kin[0].reset_task();
        let from = g.kin[0].tile();
        assert!(g.take_cover(0, from) && g.kin[0].task == Task::Rest, "{}", g.kin[0].thought);
    }

    #[test]
    fn they_look_for_shade_in_the_heat() {
        let (mut g, (x, y)) = dunes();
        // A bit of roof fifteen steps to the right. Steps down to where it is cool and dark are
        // nearer, on the left.
        for dx in 15..=17 {
            g.world.set(x + dx, y - 4, tile::PLANKS);
        }
        for d in 1..=6 {
            (1..=d).for_each(|k| g.world.set(x - d, y + k, tile::AIR));
            g.world.set(x - d, y + d + 1, tile::DIRT);
        }
        let id = g.kin[0].id;
        g.ext.life.own_mut(id).heat = 55;
        for _ in 0..40 * 60 {
            calm(&mut g);
            g.mobs.clear();
            g.step(&Input::default());
            if g.kin[0].task == Task::Rest && g.kin[0].arrived() {
                break;
            }
        }
        let t = g.kin[0].tile();
        assert!(
            g.kin[0].task == Task::Rest && g.in_shade(t),
            "{:?} at {t:?}: {}",
            g.kin[0].task,
            g.kin[0].thought
        );
        let roof = (15..=17).contains(&(t.0 - x)) && t.1 == y;
        assert!(roof, "under the roof and not down a dark hole: {t:?} from {:?}", (x, y));
        assert_eq!(g.doing(&g.kin[0]).0, "Cooling off in the shade");
        for _ in 0..50 * 60 {
            calm(&mut g);
            g.step(&Input::default());
        }
        assert!(own(&g, 0).heat < BITES, "it helps: {}", own(&g, 0).heat);
    }

    /// What a colony sets out to make goes by what the season usually brings.
    #[test]
    fn nobody_sews_for_a_winter_that_is_over() {
        let warm = COAT | WARM_HAT;
        let mut g = world(0, 0.1, 0);
        // The last cold days, in which every colony begins, then summer, autumn and winter.
        for (day, made) in [(0.1, 0), (7.0, STRAW_HAT), (12.0, 0), (15.5, warm), (23.0, 0)] {
            g.set_date(day);
            assert_eq!(g.coming(), made, "on day {day} of the year");
        }
        // One bitter day in spring gets the coats out, not the needles.
        g.set_date(3.0);
        g.world.now.mean = [-0.5; LANDS];
        assert_eq!((g.coming(), g.due()), (0, warm));
        assert_eq!(world(1, 0.1, 0).coming(), warm, "snow country is another matter");
    }

    /// Late autumn, a bench, and grass in the Stores: by the first days of winter everybody has
    /// something warm.
    #[test]
    fn the_colony_makes_warm_things_before_the_winter() {
        let mut g = world(0, 15.5, 4);
        let (hx, hy) = g.world.hearth;
        g.world.put(hx + 3, hy, tile::WORKBENCH);
        for (it, n) in [(item::FIBER, 200), (item::WOOD, 400), (item::BREAD, 60), (item::TORCH, 40)] {
            g.stores.add(it, n);
        }
        let mut hours = 0;
        let clad = |g: &Game| {
            let has = |k: &Kin| g.ext.life.own(k.id).is_some_and(|o| o.closet & COAT != 0);
            g.kin.iter().filter(|k| has(k)).count()
        };
        while hours < 24 * 4 && clad(&g) < g.kin.len() {
            for _ in 0..1500 {
                g.mobs.clear();
                g.step(&Input::default());
            }
            hours += 1;
        }
        let left = g.world.now.until(Season::Winter);
        println!("{hours} hours until {} of {} had a coat, winter in {left}", clad(&g), g.kin.len());
        assert_eq!(clad(&g), g.kin.len(), "someone has none");
        assert!(left > 0, "in time");
    }
}
