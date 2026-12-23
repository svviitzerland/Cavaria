//! What the Kin know and plan together: the plans they marked out themselves, where things went
//! badly, where things were found, and the party that is away. One shared memory, so whoever
//! comes next acts on what the last one learned. Everything here is short lists with a limit,
//! because it is saved and sent to guests whole.
use super::build::{Mine, Site};
use super::db::ItemId;
use super::game::Game;
use super::kin::{Mark, MarkEntry};
use super::path::P;
use super::trek::Trek;
use super::ways::Way;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Most scars and finds kept, and the days one is remembered.
const KEPT: usize = 16;
const SCAR_DAYS: u32 = 6;
const FIND_DAYS: u32 = 10;
/// Spots parties looked at that are kept in mind.
const BEEN: usize = 24;
/// How near a new scar or find has to be to an old one to count as the same.
const SAME: i32 = 8;
/// How wide a berth a scar gets.
pub const SCAR_R: i32 = 7;
/// Days a spot whose plan was cleared is left alone.
const REFUSED_DAYS: u32 = 8;

/// Where something went badly.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Woe {
    /// Someone fell here.
    Fall,
    /// Something lives here that is too strong for us.
    Beast,
    Lava,
    /// No way on.
    DeadEnd,
}
impl Woe {
    pub fn text(self) -> &'static str {
        match self {
            Woe::Fall => "one of us went down there",
            Woe::Beast => "something too strong lives there",
            Woe::Lava => "there is lava there",
            Woe::DeadEnd => "there is no way on from there",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Scar {
    pub at: P,
    pub woe: Woe,
    pub day: u32,
}
/// Something worth going back for.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Find {
    pub at: P,
    pub item: ItemId,
    pub day: u32,
}

/// The colony's shared mind, saved in `Ext`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mind {
    /// The host asked them not to build rooms, or not to go on expeditions, on their own.
    pub no_build: bool,
    pub no_trek: bool,
    pub site: Option<Site>,
    /// Blocks it still needs, for the Colony panel of everyone who plays.
    pub site_left: usize,
    pub mine: Option<Mine>,
    /// Mines dug so far.
    pub mines: u32,
    /// Rooms finished by the Kin.
    pub built: u32,
    /// Marks the Kin made for themselves. Every rule for unasked work holds for these.
    pub plans: BTreeSet<P>,
    /// Where a player cleared a plan, and the day.
    pub refused: Vec<(P, u32)>,
    pub scars: Vec<Scar>,
    pub finds: Vec<Find>,
    pub trek: Option<Trek>,
    /// Where parties have looked, the newest last: seen ground is no reason to go again.
    pub been: Vec<P>,
    /// The way being laid over a cliff, and the first day the next one may be begun.
    pub way: Option<Way>,
    pub way_day: u32,
    /// Expeditions that came home, and the day the last one left.
    pub treks: u32,
    pub trek_day: u32,
    /// Tiles from home, sideways, of the furthest place an expedition or a player reached.
    pub far: i32,
}

fn close(a: P, b: P, r: i32) -> bool {
    (a.0 - b.0).abs() <= r && (a.1 - b.1).abs() <= r
}

impl Game {
    /// Did the Kin plan this mark themselves?
    pub fn own_plan(&self, p: P) -> bool {
        self.ext.mind.plans.contains(&p)
    }
    /// A mark of the mine or a nicety, rather than of the room being raised: it can wait until
    /// the room has what it needs.
    pub(super) fn side_plan(&self, p: P) -> bool {
        self.own_plan(p) && !self.ext.mind.site.as_ref().is_some_and(|s| s.covers(p))
    }
    /// Puts down a mark of the Kin's own, as an ordinary plan a player can see and clear. Never
    /// over a mark that is already there.
    pub(super) fn plan(&mut self, p: P, mark: Mark) {
        // A torch the Kin meant to put here gives way to the wall behind it. What a player marked
        // stays.
        let theirs = |m: &MarkEntry| self.ext.mind.plans.contains(&p) || m.by != 0;
        if self.marks.get(&p).is_some_and(|m| m.mark == mark || !theirs(m)) {
            return;
        }
        self.marks.insert(p, MarkEntry { mark, by: 0, retry: 0 });
        self.ext.mind.plans.insert(p);
    }
    /// Takes the Kin's own marks off the ground, those for which `which` holds.
    pub(super) fn unplan(&mut self, which: impl Fn(P) -> bool) {
        let gone: Vec<P> = self.ext.mind.plans.iter().copied().filter(|p| which(*p)).collect();
        for p in gone {
            self.ext.mind.plans.remove(&p);
            self.marks.remove(&p);
        }
    }
    /// A player cleared one of the Kin's plans: the whole of it goes, and they leave that spot
    /// alone for some days.
    pub(super) fn plan_refused(&mut self, p: P) {
        self.ext.mind.plans.remove(&p);
        if self.ext.mind.site.as_ref().is_some_and(|s| s.covers(p)) {
            self.drop_site(true);
        } else if self.ext.mind.mine.is_some() {
            self.ext.mind.mine = None;
            self.ext.mind.mines += 1;
            self.unplan(|_| true);
            self.refuse(p);
        }
    }
    pub(super) fn refuse(&mut self, p: P) {
        let r = &mut self.ext.mind.refused;
        r.push((p, self.day));
        if r.len() > KEPT {
            r.remove(0);
        }
    }
    pub(super) fn is_refused(&self, p: P, r: i32) -> bool {
        self.ext.mind.refused.iter().any(|x| close(x.0, p, r))
    }

    /// Notes where something went badly. The same trouble nearby only makes the memory fresh.
    pub(super) fn scar(&mut self, at: P, woe: Woe) {
        let day = self.day;
        let v = &mut self.ext.mind.scars;
        if let Some(s) = v.iter_mut().find(|s| s.woe == woe && close(s.at, at, SAME)) {
            s.day = day;
            return;
        }
        v.push(Scar { at, woe, day });
        if v.len() > KEPT {
            v.remove(0);
        }
    }
    /// The reason to keep away from a spot, if the colony remembers one.
    pub fn scarred(&self, p: P) -> Option<Woe> {
        self.ext.mind.scars.iter().find(|s| close(s.at, p, SCAR_R)).map(|s| s.woe)
    }
    /// A party has seen this spot.
    pub(super) fn went(&mut self, p: P) {
        let v = &mut self.ext.mind.been;
        v.push(p);
        if v.len() > BEEN {
            v.remove(0);
        }
    }
    pub(super) fn note_find(&mut self, at: P, item: ItemId) {
        let day = self.day;
        let v = &mut self.ext.mind.finds;
        if let Some(f) = v.iter_mut().find(|f| f.item == item && close(f.at, at, SAME)) {
            f.day = day;
            return;
        }
        v.push(Find { at, item, day });
        if v.len() > KEPT {
            v.remove(0);
        }
    }

    /// Once a second: old memories fade, plans whose marks are done are forgotten, and with
    /// nobody left at home everything half done is put away until someone comes.
    pub(super) fn mind_tick(&mut self) {
        if !self.tick.is_multiple_of(60) {
            return;
        }
        let day = self.day;
        let m = &mut self.ext.mind;
        m.scars.retain(|s| day <= s.day + SCAR_DAYS);
        m.finds.retain(|f| day <= f.day + FIND_DAYS);
        m.refused.retain(|r| day <= r.1 + REFUSED_DAYS);
        let marks = &self.marks;
        m.plans.retain(|p| marks.contains_key(p));
        let x = self.player.body.pos.x as i32 - self.world.hearth.0;
        m.far = m.far.max(x.abs());
    }

    /// The host turns one of the Kin's own habits on or off: building rooms, or expeditions.
    pub(super) fn habit(&mut self, h: Habit, on: bool) {
        match h {
            Habit::Build => {
                self.ext.mind.no_build = !on;
                if !on {
                    self.drop_site(false);
                    self.ext.mind.mine = None;
                    self.unplan(|_| true);
                }
            }
            Habit::Trek => {
                self.ext.mind.no_trek = !on;
                if !on {
                    self.trek_home("You called us back.");
                }
            }
        }
    }
}

/// Things the Kin do of their own accord that the host may switch off.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Habit {
    Build,
    Trek,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memories_are_shared_bounded_and_fade() {
        let mut g = Game::new(3);
        for i in 0..40 {
            g.scar((i * 40, 90), Woe::Beast);
            g.note_find((i * 40, 90), 1);
        }
        g.scar((39 * 40 + 3, 92), Woe::Beast);
        assert_eq!(g.ext.mind.scars.len(), KEPT, "the oldest go first and near ones join");
        assert_eq!(g.ext.mind.finds.len(), KEPT);
        assert_eq!(g.scarred((39 * 40 + 2, 91)), Some(Woe::Beast));
        assert_eq!(g.scarred((0, 90)), None);
        g.day += SCAR_DAYS + 1;
        g.tick = 60;
        g.mind_tick();
        assert!(g.ext.mind.scars.is_empty(), "fears fade");
        assert!(!g.ext.mind.finds.is_empty(), "good news lasts longer");
    }
}
