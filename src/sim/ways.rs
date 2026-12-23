//! Ways the Kin lay for everybody. A cliff or a gorge may shut the land they can walk to, and come
//! back from, in to a few hills without a tree left on them. Then somebody lays platforms, step by
//! step, until the ground beyond is theirs to walk as well. One way a day at the most, and never
//! with the last of the wood.
use super::brain::{Aid, Situation};
use super::db::item;
use super::game::Game;
use super::kin::Task;
use super::path::{self, P};
use super::tales::{Tone, short};
use serde::{Deserialize, Serialize};

/// Columns on each side of home they want to be able to walk to.
const LAND: i32 = 120;
/// How far past the edge a way has to lead, and the most platforms in one.
const BEYOND: i32 = 14;
const LONGEST: usize = 30;
/// Tiles without a roof that make open sky.
const SKY: i32 = 24;
/// Platforms a way needs to be worth telling of.
const NEWS: u32 = 4;
/// Tiles looked at in one search, and how near its beginning someone has to be to go on with it.
const LOOKS: usize = 5000;
const NEAR: i32 = 12;
/// Days without a platform laid after which a way is given up.
const PATIENCE: u32 = 1;
/// Wood that stays in the Stores.
const SPARE: u32 = 10;

/// A way being laid.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Way {
    /// The ground it begins on, and the ground it leads to.
    pub from: P,
    pub to: P,
    /// Platforms it takes in all, and those still to lay.
    pub size: u32,
    pub left: u32,
    /// The last day anything was laid.
    pub day: u32,
}

fn apart(a: P, b: P) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

impl Game {
    /// Once for every new map of where they can walk: does their land end close by on one side,
    /// and would a few platforms open it? One side a map, so no tick has to think of both.
    pub(super) fn ways_tick(&mut self) {
        let (today, made) = (self.day, self.ext.brain.reach.made);
        if let Some(w) = &self.ext.mind.way {
            if today > w.day + PATIENCE {
                self.ext.mind.way = None;
            }
            return;
        }
        if !self.ext.brain.reach.ready || self.ext.brain.way_map == made {
            return;
        }
        self.ext.brain.way_map = made;
        if today < self.ext.mind.way_day || self.tense() || self.trouble_near() || !self.wood_for_ways() {
            return;
        }
        self.ext.mind.way = self.way_beyond(if made.is_multiple_of(2) { 1 } else { -1 });
        if self.ext.mind.way.is_some() {
            self.ext.mind.way_day = today + 1;
        }
    }

    fn wood_for_ways(&self) -> bool {
        self.stores.get(item::WOOD) > SPARE && self.platforms() as usize >= LONGEST
    }

    /// Where the land they know to walk ends on this side, and how it could go on.
    fn way_beyond(&self, side: i32) -> Option<Way> {
        let hx = self.world.hearth.0;
        let spots = self.ext.brain.reach.spots().iter().copied();
        let mut at = spots.filter(|p| self.outside(*p)).max_by_key(|p| p.0 * side)?;
        // The map is wary: some drops at its edge can be climbed after all.
        for _ in 0..6 {
            if (at.0 - hx) * side >= LAND {
                return None;
            }
            let far = at.0 + side * BEYOND * 2;
            let (route, lay) = self.lay_out(at, (far, self.world.surface_at(far) - 1), |g, p| {
                (p.0 - at.0) * side >= BEYOND && path::floor(&g.world, p.0, p.1) && g.outside(p)
            })?;
            let to = *route.last()?;
            if let Some((k, _)) = lay.first() {
                let from = route[k.saturating_sub(1)];
                let n = lay.len() as u32;
                return (lay.len() <= LONGEST).then_some(Way { from, to, size: n, left: n, day: self.day });
            }
            at = to;
        }
        None
    }
    /// Under the open sky?
    fn outside(&self, p: P) -> bool {
        (1..=SKY).all(|k| !self.world.solid(p.0, p.1 - k))
    }

    /// A way that can be walked there and back, with platforms where the ground gives out.
    fn lay_out(&self, from: P, to: P, goal: impl Fn(&Game, P) -> bool) -> Option<path::Laid> {
        let ok = |b: P| !self.ext.repairs.iter().any(|r| (r.0, r.1) == b) && !self.marks.contains_key(&b);
        let rules = path::Rules {
            max: LOOKS,
            build: Some(&ok),
            both: true,
            spent: Some(&self.ext.brain.nodes),
            ..Default::default()
        };
        path::route(&self.world, from, to, &rules, |p, laid| !laid && goal(self, p))
    }

    /// Is Kin `i` the one at work on it, out there already?
    pub(super) fn on_way(&self, i: usize, from: P) -> bool {
        let w = self.ext.mind.way.as_ref();
        w.is_some_and(|w| self.kin[i].gear.goal == Some(w.to) || apart(from, w.from) <= NEAR)
    }

    /// Somebody goes on with the way: to where it begins, then one platform after the other.
    pub(super) fn lay_way(&mut self, i: usize, from: P, s: Situation) -> bool {
        let Some(w) = self.ext.mind.way.clone() else { return false };
        let late = s.dusk || s.evening || s.night || s.hungry;
        if late || self.taken(i, w.to) || self.shunned(w.from) || !self.wood_for_ways() {
            return false;
        }
        let side = if w.to.0 > self.world.hearth.0 { "east" } else { "west" };
        let why = format!("a cliff shuts the land in to the {side}");
        if apart(from, w.from) > NEAR && apart(from, w.to) > NEAR + BEYOND {
            let Some(r) = self.way(from, w.from, 6000, |p| apart(p, w.from) <= 2) else {
                // A house going up may stand in between today: they look again in a while, and give the
                // way up only when nobody has laid anything for a day.
                if !self.ext.brain.refused.get() {
                    self.skip(w.from);
                }
                return false;
            };
            let me = &mut self.kin[i];
            me.think(format!("There is more land to the {side}. It only lacks a way."));
            me.go(r, Task::Walk);
            me.gear.aid = Aid::Way;
            me.gear.goal = Some(w.to);
            me.gear.why = why;
            return true;
        }
        let found = self.lay_out(from, w.to, |_, p| p == w.to);
        match found.as_ref().map(|(r, lay)| (r, lay.first(), lay.len())) {
            Some((route, Some(&(k, b)), n)) if k > 0 && n <= LONGEST => {
                let me = &mut self.kin[i];
                me.think("One more step. Then another.");
                me.go(route[..k].to_vec(), Task::Build(b));
                me.gear.scaffold = Some(b);
                me.gear.goal = Some(w.to);
                me.gear.why = why;
                self.ext.mind.way = Some(Way { left: n as u32, day: self.day, ..w });
                true
            }
            Some((_, None, _)) => {
                let name = self.kin[i].name.clone();
                self.ext.mind.way = None;
                self.ext.brain.reach.stale();
                self.kin[i].spirits = (self.kin[i].spirits + 6.0).min(100.0);
                // A step or two up a bank is no news.
                if w.size >= NEWS {
                    self.toast(
                        format!("A way to the {side}"),
                        format!("{} laid it. The land beyond can be walked now.", short(&name)),
                        [170, 220, 200],
                    );
                    self.chronicle.push((self.day, format!("{name} laid a way to the {side}."), Tone::Work));
                }
                false
            }
            _ => {
                self.ext.mind.way = None;
                false
            }
        }
    }
}
