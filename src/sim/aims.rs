//! What an expedition goes out for, and what it tells at home. Nobody sets out without an aim: one
//! of their own who is lost, something the Stores are short of, a place somebody found, or ground
//! nobody has seen. Without any of these the Kin stay and work.
use super::db::{ItemId, Tool, db, item, item_def, tile_def};
use super::game::{Fx, Game};
use super::mind::Woe;
use super::path::P;
use super::tales::short;
use super::trek::{Stage, Trek, WAY, far, list};
use super::world::PlaceKind;
use serde::{Deserialize, Serialize};

/// How near a party has to have been for a spot to count as seen.
const SEEN: i32 = 26;
/// Nearer than this to a home it is everyday work and no journey.
const AWAY: i32 = 44;
/// Blocks of an ore that have to show in one place to be worth the way.
const SEAM: usize = 3;
/// Fewer of a plain thing than this are not worth telling of.
const HANDFUL: u32 = 5;
/// How far a rope reaches, and how far from the end of a way someone may sit and still be found.
const ROPE: i32 = 30;
/// Tries to find the way home before someone counts as lost, and before they stop waiting for
/// others to come. A try takes two seconds.
pub(super) const LOST: u16 = 5;
pub(super) const WAITS: u16 = 90;
/// Journeys over the hills: how far the first goes, how much further each next one, and the last.
const HILLS: [i32; 5] = [160, 230, 300, 360, 420];

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub enum Aim {
    /// Ground nobody has seen.
    #[default]
    Unseen,
    /// Something the Stores are short of, where it shows.
    Ore(ItemId),
    /// One of their own who cannot find the way home.
    Lost(u32),
    /// A place somebody found and nobody from home has looked into since.
    Place(String),
}
impl Aim {
    /// To go after "two Kin are going 40 fathoms down".
    pub fn words(&self, g: &Game) -> String {
        match self {
            Aim::Unseen => "to see what nobody has seen yet".into(),
            Aim::Ore(it) => format!("for {}", item_def(*it).label),
            Aim::Lost(id) => format!("to find {}", g.called(*id)),
            Aim::Place(name) => format!("to look into {name}"),
        }
    }
    /// To go after "because".
    pub fn why(&self, g: &Game) -> String {
        match self {
            Aim::Unseen => "nobody has seen what is out there".into(),
            Aim::Ore(it) => format!("the Stores are short of {}", item_def(*it).label),
            Aim::Lost(id) => format!("{} cannot find the way home", g.called(*id)),
            Aim::Place(name) => format!("somebody found {name} and nobody has looked into it"),
        }
    }
}

impl Game {
    /// The first name of one of the Kin, for a line about them.
    fn called(&self, id: u32) -> String {
        self.kin.iter().find(|k| k.id == id).map_or("someone".into(), |k| short(&k.name).into())
    }

    /// What there is to go out for on an ordinary morning, the way there, and whether it leads over
    /// the hills. Every third time they look over the hills first, so that it is not always down.
    pub(super) fn trek_aim(&mut self) -> Option<(Aim, P, bool)> {
        if self.ext.mind.treks % 3 == 2
            && let Some(a) = self.aim_hills()
        {
            return Some(a);
        }
        let spots = self.trek_spots();
        self.aim_ore()
            .or_else(|| self.aim_place())
            .or_else(|| self.aim_down(spots))
            .or_else(|| self.aim_hills())
    }

    /// Floors under ground a party may go to: away from every home, no deeper than they should,
    /// nowhere that went badly or belongs to something huge, and not looked at lately.
    pub(super) fn trek_spots(&self) -> Vec<P> {
        let floor = self.trek_floor();
        let spots = self.ext.brain.reach.spots().iter().copied();
        spots.filter(|p| p.1 <= floor && p.1 > self.world.surface_at(p.0) + 8 && self.may_look(*p)).collect()
    }
    fn may_look(&self, p: P) -> bool {
        self.bases().iter().all(|b| far(*b, p) >= AWAY)
            && self.scarred(p).is_none()
            && !self.in_lair(p, 10)
            && !self.ext.mind.been.iter().any(|q| far(*q, p) < SEEN)
    }

    /// Ore that shows beside the ground they can walk, of a kind the Stores are short of and their
    /// picks can win: the biggest seam, the nearer the better.
    fn aim_ore(&self) -> Option<(Aim, P, bool)> {
        let pick = self.best_owned(Tool::Pick)?;
        let floor = self.trek_floor();
        let seams: Vec<(P, P, ItemId)> = self
            .ext
            .brain
            .reach
            .seams()
            .iter()
            .filter_map(|(stand, at)| {
                let d = tile_def(self.world.get(at.0, at.1));
                Some((*stand, *at, d.item.filter(|_| d.ore && d.tier <= pick)?))
            })
            .filter(|(stand, _, it)| stand.1 <= floor && self.short_of(*it))
            .collect();
        let size = |s: &(P, P, ItemId)| seams.iter().filter(|o| o.2 == s.2 && far(o.1, s.1) <= 10).count();
        let mut good: Vec<(usize, P, ItemId)> =
            seams.iter().map(|s| (size(s), s.0, s.2)).filter(|s| s.0 >= SEAM && self.may_look(s.1)).collect();
        good.sort_by_key(|s| (std::cmp::Reverse(s.0.min(8)), far(self.world.hearth, s.1)));
        good.iter().take(12).find(|s| self.trek_way(s.1)).map(|s| (Aim::Ore(s.2), s.1, false))
    }

    /// A place somebody found that no party has looked into: a gallery, a ruin, old workings.
    fn aim_place(&self) -> Option<(Aim, P, bool)> {
        use PlaceKind::{Bones, Bridge, Camp, Gallery, Garden, Ruin, Vault, Works};
        let floor = self.trek_floor();
        let spots = self.ext.brain.reach.spots();
        let kinds = [Bones, Bridge, Camp, Gallery, Garden, Ruin, Vault, Works];
        let places = self.world.places.iter().filter(|q| q.found && !q.is_gap() && kinds.contains(&q.kind));
        places
            .filter(|q| self.may_look((q.x, q.y)))
            .filter_map(|q| {
                let at = |p: &&P| far(**p, (q.x, q.y));
                let p = spots.iter().filter(|p| p.1 <= floor).min_by_key(at)?;
                (at(&p) <= q.r + 8 && self.trek_way(*p)).then(|| (Aim::Place(q.name.clone()), *p, false))
            })
            .min_by_key(|(_, p, _)| far(self.world.hearth, *p))
    }

    /// The dark under home where no lamp of anybody's hangs yet, the deeper the better.
    fn aim_down(&mut self, spots: Vec<P>) -> Option<(Aim, P, bool)> {
        let hx = self.world.hearth.0;
        let mut good: Vec<(i32, P)> = spots
            .into_iter()
            .filter(|p| !self.lit_still(p.0, p.1))
            .map(|p| (p.1 - (p.0 - hx).abs() / 4, p))
            .collect();
        // Not always the very deepest: the same colony should not take the same way twice.
        for g in &mut good {
            g.0 += self.rng.int(0, 24);
        }
        good.sort_unstable_by_key(|g| (std::cmp::Reverse(g.0), g.1));
        good.into_iter().map(|g| g.1).take(24).find(|p| self.trek_way(*p)).map(|p| (Aim::Unseen, p, false))
    }

    /// Over the hills, further each time, to the side the colony knows least of.
    pub(super) fn aim_hills(&self) -> Option<(Aim, P, bool)> {
        let hx = self.world.hearth.0;
        let known = |s: i32| self.world.places.iter().filter(|p| p.found && (p.x - hx) * s > 60).count();
        let side = if known(1) <= known(-1) { 1 } else { -1 };
        let tries = HILLS.iter().flat_map(|out| [side, -side].map(|s| hx + s * out));
        tries
            .map(|x| (x, self.world.surface_at(x) - 1))
            .find(|p| {
                self.may_look(*p)
                    && !self.ext.mind.been.iter().any(|q| (q.0 - p.0).abs() < 50 && q.1 <= p.1 + 12)
            })
            .map(|p| (Aim::Unseen, p, true))
    }

    /// Is there a known way there, neither next door nor too far for a day?
    fn trek_way(&self, p: P) -> bool {
        (2..=WAY).contains(&self.ext.brain.reach.path(p).len())
    }

    // ---- someone lost --------------------------------------------------------------------------

    /// Somebody who cannot find the way home, and the end of the way that leads nearest to them.
    pub(super) fn aim_lost(&self) -> Option<(Aim, P, bool)> {
        let lost =
            |k: &&super::kin::Kin| (LOST + 1..WAITS).contains(&k.gear.lost) && !k.follow && k.downed <= 0.0;
        self.kin.iter().filter(lost).find_map(|k| {
            let at = k.tile();
            let end = self.ext.brain.reach.spots().iter().copied().min_by_key(|p| far(*p, at))?;
            (far(end, at) <= ROPE && self.trek_way(end)).then_some((Aim::Lost(k.id), end, false))
        })
    }

    /// Whoever is lost sits still while others are on their way to them, or could be soon.
    pub(super) fn waits_for_help(&self, i: usize) -> bool {
        let id = self.kin[i].id;
        let out = |t: &Trek| t.aim == Aim::Lost(id);
        self.ext.mind.trek.as_ref().is_some_and(out)
            || self.kin[i].gear.lost < WAITS && self.can_seek() && self.aim_lost().is_some()
    }

    /// Others are on their way to this one, who stays where they will look.
    pub(super) fn sits_tight(&mut self, i: usize) -> bool {
        let k = &self.kin[i];
        let out = |t: &Trek| t.aim == Aim::Lost(k.id) && !t.found && t.stage != Stage::Back;
        if k.gear.lost == 0 || k.follow || !self.ext.mind.trek.as_ref().is_some_and(out) {
            return false;
        }
        let k = &mut self.kin[i];
        k.think("Somebody is coming. I will stay right here.");
        k.wait = 2.0;
        true
    }

    /// The party stands where the way ends: a rope goes down, and whoever was lost comes home with
    /// them the way they came.
    pub(super) fn find_lost(&mut self, i: usize, id: u32) {
        let from = self.kin[i].tile();
        let Some(j) = self.kin.iter().position(|k| k.id == id) else {
            self.trek_home("Nobody here any more. Home.");
            return;
        };
        if far(self.kin[j].tile(), from) > ROPE + 6 {
            self.trek_home("They are not here. Home.");
            return;
        }
        let at = self.kin[i].body.pos;
        let k = &mut self.kin[j];
        k.body.pos = at;
        k.body.was = at;
        k.body.vel = glam::Vec2::ZERO;
        k.reset_task();
        k.gear.lost = 0;
        k.think("You came. I knew it. I was nearly sure.");
        self.fx.push(Fx::Ring { at, r: 6.0, color: [1.0, 0.9, 0.7], ping: false });
        let name = self.called(id);
        self.kin[i].think(format!("Got you, {name}. Hold the rope."));
        if let Some(t) = &mut self.ext.mind.trek {
            t.found = true;
            t.who.push(id);
        }
        self.trek_home("Together again. Home.");
    }

    // ---- what they tell ------------------------------------------------------------------------

    /// What a party has to tell, in two short sentences at most: whom and what they brought, what
    /// they found, what they saw, and failing all that how the land lies where they were.
    pub(super) fn trek_news(&self, t: &Trek) -> String {
        let mut news: Vec<String> = vec![];
        if let Aim::Lost(id) = t.aim {
            let name = self.called(id);
            let alone = self.kin.iter().any(|k| k.id == id && k.gear.lost == 0);
            news.push(match (t.found, alone) {
                (true, _) => format!("{name} is back."),
                (_, true) => format!("{name} found the way without them."),
                _ => format!("No sign of {name}."),
            });
        }
        // A handful of this and that from their pockets is nothing to tell of, ore always is.
        let ore = |it: ItemId| db().tiles.iter().any(|d| d.ore && d.item == Some(it));
        let dull = [item::DIRT, item::SAND, item::SNOW, item::ARROW, item::PLATFORM];
        let things = t.got.iter().filter(|g| !dull.contains(&g.0) && (g.1 >= HANDFUL || ore(g.0))).take(3);
        let things: Vec<String> = things.map(|(it, n)| format!("{n} {}", item_def(*it).label)).collect();
        if !things.is_empty() {
            news.push(format!("They brought {}.", list(&things)));
        }
        let mut places = t.places.clone();
        places.truncate(2);
        if !places.is_empty() {
            news.push(format!("They found {}.", list(&places)));
        }
        if let Aim::Place(name) = &t.aim
            && t.seen
        {
            news.push(format!("They lit the way to {name}."));
        }
        if let Some((it, at)) = t.saw {
            news.push(format!(
                "They saw {} {}, too hard for our picks.",
                item_def(it).label,
                self.whereabouts(at)
            ));
        }
        if news.is_empty() {
            news.push(self.lie_of_the_land(t));
        }
        news.truncate(2);
        news.join(" ")
    }

    /// How it looks where they were, or what stopped them on the way.
    fn lie_of_the_land(&self, t: &Trek) -> String {
        let at = self.whereabouts(t.goal);
        match self.scarred(t.goal) {
            _ if !t.seen => format!("They turned back on the way. \"{}\"", t.why),
            Some(Woe::DeadEnd) => format!("There is no way on {at}."),
            Some(w) => format!("Keep away {at}: {}.", w.text()),
            None if t.far => {
                format!("{at} there are {}.", super::clime::land_name(self.world.climate_at(t.goal.0)))
            }
            None => match &t.aim {
                Aim::Ore(it) => format!("The {} {at} is out of reach.", item_def(*it).label),
                _ => format!(
                    "{} {at}, and the way there is lit now.",
                    self.world.biome_def_at(t.goal.0, t.goal.1).label
                ),
            },
        }
    }

    /// Where something is, for a line of news: "60 fathoms down" or "200 paces east".
    fn whereabouts(&self, at: P) -> String {
        let deep = self.world.depth_m(at.1 as f32);
        if at.1 > self.world.surface_at(at.0) + 8 && deep > 0 {
            return format!("{deep} fathoms down");
        }
        let dx = at.0 - self.world.hearth.0;
        format!("{} paces {}", dx.abs(), if dx > 0 { "east" } else { "west" })
    }
}
