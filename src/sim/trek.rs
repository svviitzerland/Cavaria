//! Going out to look. Two or three of the fittest take food and torches, go somewhere the
//! colony has not been, light the way, bring back what they can carry and tell what they found.
//! They never pass a closed seal or go deeper than their tools and arms are good for, and they
//! turn round when hurt, hungry, full, outmatched or late. A Kin left underground by a player
//! looks around there in the same way. What they go out for and what they tell is in aims.rs.
use super::aims::Aim;
use super::brain::{Aid, Situation};
use super::db::{ItemId, ItemKind, Tool, item, item_def, tile, tile_def};
use super::game::{DAY_SECS, Game, tile_center};
use super::kin::{Role, Task, Trait};
use super::mind::Woe;
use super::path::{self, P};
use super::renown::Boon;
use super::tales::{Tone, short};
use super::world::{PlaceKind, World};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;

/// Fewest Kin a colony needs before anyone is spared, and days of food in the Stores.
const LEAST: usize = 5;
const FOOD: f32 = 5.0;
/// Days between expeditions.
const EVERY: u32 = 2;
/// Tiles walked in one go before looking up again.
const LEG: usize = 22;
/// Steps along the way one may get ahead of the last of the party.
const AHEAD: usize = 9;
/// Seconds spent looking around at the far end, and the longest whole trip.
const LOOK: f32 = 90.0;
const LONGEST: f32 = DAY_SECS * 0.5;
/// Torches and meals each takes along.
const TORCHES: u32 = 6;
const MEALS: u32 = 2;
/// Longest way to a goal.
pub(super) const WAY: usize = 420;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Stage {
    /// Fetching food and torches from the Stores.
    #[default]
    Pack,
    Out,
    Look,
    Back,
}

/// The party that is away, saved in the colony's shared mind.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Trek {
    pub who: Vec<u32>,
    pub goal: P,
    /// Over the hills rather than down.
    pub far: bool,
    pub stage: Stage,
    /// Tick this stage began, and the tick they set out.
    pub since: u64,
    pub left: u64,
    /// Those who have packed, and later those who are home.
    pub ready: Vec<u32>,
    /// What they brought home, and the places they came upon.
    pub got: Vec<(ItemId, u32)>,
    pub places: Vec<String>,
    /// Why they turned back.
    pub why: String,
    /// What they went out for (aims.rs).
    pub aim: Aim,
    /// They got to where they were going, and found whom they were looking for.
    pub seen: bool,
    pub found: bool,
    /// Ore they came upon that nobody has the pick for.
    pub saw: Option<(ItemId, P)>,
    /// The rope somebody hangs on right now.
    pub haul: Option<super::aims::Haul>,
}

pub(super) fn far(a: P, b: P) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

impl Game {
    /// Away with the party. Whoever is back home and has unpacked is free again.
    pub fn on_trek(&self, id: u32) -> bool {
        let home = |t: &Trek| t.stage == Stage::Back && t.ready.contains(&id);
        self.ext.mind.trek.as_ref().is_some_and(|t| t.who.contains(&id) && !home(t))
    }

    /// The lowest row the Kin go to on their own: above the first closed seal, and no deeper
    /// than the layer their best pick was made for. With only wood, the upper half of the first.
    pub fn trek_floor(&self) -> i32 {
        let w = &self.world;
        let open = self.opened.iter().take_while(|o| **o).count();
        let pick = self.best_owned(Tool::Pick);
        let fit = pick.map_or(0, |t| usize::from(t.max(1)) - 1);
        if fit < w.layers.len() {
            let Some(l) = w.layers.get(open.min(fit)) else { return w.hearth.1 };
            return if pick.is_none_or(|t| t == 0) { l.top.midpoint(l.bottom) } else { l.bottom - 12 };
        }
        // Down in the Below it is the temper of pick and weapon that says how far: a stratum each.
        let seal = w.seal_row(open).unwrap_or_else(|| w.below());
        seal.min(w.stratum_top(self.keenest().cast_signed())) - 12
    }

    /// How often both the best tempered pick and the best tempered weapon at hand have been through
    /// the Forge.
    fn keenest(&self) -> u32 {
        let held = self.kin.iter().flat_map(|k| [k.gear.tool, k.gear.weapon]).flatten();
        let all: Vec<ItemId> = self.stores.iter().map(|(it, _)| it).chain(held).collect();
        let best = |fits: fn(&ItemKind) -> bool| {
            all.iter().filter(|i| fits(&item_def(**i).kind)).map(|i| self.temper(*i)).max().unwrap_or(0)
        };
        let pick = best(|k| k.tool().is_some_and(|t| t.0 == Tool::Pick));
        pick.min(best(|k| matches!(k, ItemKind::Blade { .. } | ItemKind::Bow { .. })))
    }

    /// Everyone away turns for home.
    pub(super) fn trek_home(&mut self, why: &str) {
        let tick = self.tick;
        let Some(t) = &mut self.ext.mind.trek else { return };
        if t.stage == Stage::Back {
            return;
        }
        t.stage = Stage::Back;
        t.since = tick;
        t.why = why.into();
        t.ready.clear();
        let who = t.who.clone();
        for k in self.kin.iter_mut().filter(|k| who.contains(&k.id) && k.downed <= 0.0) {
            k.reset_task();
            k.think(why.to_string());
        }
    }

    /// Twice a second: sends a party out on a good morning, and watches over the one away.
    pub(super) fn trek_tick(&mut self) {
        if !self.tick.is_multiple_of(30) {
            return;
        }
        let Some(mut t) = self.ext.mind.trek.take() else {
            if self.tick.is_multiple_of(300) {
                self.start_trek();
            }
            return;
        };
        // Whoever died, left or was asked along by a player is no longer of the party.
        t.who.retain(|id| self.kin.iter().any(|k| k.id == *id && !k.follow));
        if t.who.is_empty() {
            self.ext.brain.trek_path.clear();
            return;
        }
        let here = |id: &u32| self.kin.iter().find(|k| k.id == *id);
        let party: Vec<_> = t.who.iter().filter_map(here).collect();
        let secs = |from: u64| (self.tick - from.min(self.tick)) as f32 / 60.0;
        let n = self.night_start();
        // A seam takes longer than a look around.
        let look = if matches!(t.aim, Aim::Ore(_)) { LOOK * 2.0 } else { LOOK };
        let look = look * (1.0 + self.boons.of(Boon::Trek));
        let turn = if t.stage == Stage::Back {
            None
        } else if self.ext.rally {
            Some("You called us back.")
        } else if self.ext.raid.is_some() || self.tide.is_some() {
            Some("Trouble at home. Back we go.")
        } else if party.iter().any(|k| k.downed > 0.0) {
            Some("Somebody is down. This is over.")
        } else if party.iter().any(|k| k.hp < k.max_hp() * 0.55) {
            Some("We are hurt. Home.")
        } else if party.iter().any(|k| k.food < 25.0 && !k.carry.iter().any(|s| eatable(s.id))) {
            Some("We ate the last of it. Home.")
        } else if party.iter().any(|k| k.carried() >= self.pockets(k)) {
            Some("Pockets full. Home.")
        } else if matches!(t.aim, Aim::Lost(id) if !t.found && here(&id).is_none_or(|k| k.gear.lost == 0)) {
            Some("They found the way without us. Home.")
        } else if self.time > n - 0.17 || secs(t.left) > LONGEST {
            Some("It is getting late. Home.")
        } else if t.stage == Stage::Look && secs(t.since) > look {
            Some("That will do. Home.")
        } else if t.stage == Stage::Out && self.ext.brain.trek_path.is_empty() && !t.far {
            Some("We lost the way there. Home.")
        } else {
            None
        };
        let packed = t.stage == Stage::Pack && (t.ready.len() == t.who.len() || secs(t.since) > 60.0);
        if packed {
            t.stage = Stage::Out;
            t.since = self.tick;
            t.left = self.tick;
        }
        let home = t.stage == Stage::Back && t.who.iter().all(|id| t.ready.contains(id));
        // Nobody can stay lost for ever: after a day the colony stops waiting.
        let lost = secs(t.left) > DAY_SECS;
        self.ext.mind.trek = Some(t);
        if home || lost {
            self.trek_report();
        } else if let Some(why) = turn {
            self.trek_home(why);
        }
    }

    /// How much a Kin carries before going to put it away: by strength of body, neatness and perks.
    pub(super) fn pockets(&self, k: &super::kin::Kin) -> u32 {
        let body = (24.0 * self.build_of(k).strength).clamp(16.0, 36.0);
        let tidy = if k.has(Trait::Tidy) { 1.25 } else { 1.0 };
        (body * tidy * (1.0 + self.boons.of(Boon::Carry))).round() as u32
    }

    /// A good morning to set out: nothing due today, no blizzard, food to spare, and some days since
    /// the last time. With nothing left to raise or dig at home they go every day.
    fn trek_morning(&self) -> bool {
        let m = &self.ext.mind;
        let every = if m.site.is_none() && m.mine.is_none() { 1 } else { EVERY };
        self.next_tide != self.day
            && self.ext.next_raid != self.day
            && !self.blizzard(self.world.hearth.0)
            && self.time > 0.02
            && self.time < 0.22
            && self.day >= m.trek_day + every
            && self.kin.len() >= LEAST
            && self.food_days() >= FOOD
    }
    /// Could two or more go and fetch someone who is lost, and be back before dark?
    pub(super) fn can_seek(&self) -> bool {
        !self.ext.mind.no_trek
            && !self.tense()
            && self.time < self.night_start() - 0.3
            && self.trek_party(true).len() >= 2
    }

    /// Who goes: whoever is fit, the keen ones first. Those who hate the idea stay at home, unless
    /// somebody is lost.
    fn trek_party(&self, urgent: bool) -> Vec<u32> {
        let mut fit: Vec<(i32, u32)> = self
            .kin
            .iter()
            .filter(|k| {
                let well = k.hp > k.max_hp() * 0.8 && k.food > 45.0 && k.rest > 55.0 && k.spirits > 25.0;
                let some = k.hp > k.max_hp() * 0.6 && k.food > 30.0 && k.rest > 30.0;
                k.downed <= 0.0
                    && !k.follow
                    && k.gear.lost == 0
                    && if urgent { some } else { well && !k.has(Trait::Timid) && !k.has(Trait::Homebody) }
            })
            .map(|k| {
                let keen =
                    if k.has(Trait::Explorer) { 60 } else { 0 } + if k.has(Trait::Brave) { 25 } else { 0 };
                let work = if k.role == Role::Digger { 10 } else { 0 };
                let able = k.skills[4] * 8.0 + k.skills[5] * 8.0 + k.skills[0] * 3.0 + k.might() * 10.0;
                (-(keen + work + able as i32), k.id)
            })
            .collect();
        fit.sort_unstable();
        // Never more than two in five away, and always a guard left if there was one.
        let most = (self.kin.len() * 2 / 5).clamp(2, 3 + self.boons.of(Boon::Trek) as usize);
        fit.truncate(most);
        let guards = |on: bool| {
            self.kin.iter().filter(|k| k.role == Role::Guard && fit.iter().any(|f| f.1 == k.id) == on).count()
        };
        if guards(true) > 0 && guards(false) == 0 && fit.len() > 2 {
            let g = self.kin.iter().find(|k| k.role == Role::Guard).map(|k| k.id);
            fit.retain(|f| Some(f.1) != g);
        }
        fit.into_iter().map(|f| f.1).collect()
    }

    /// Sends a party out if there is something to go out for: someone lost at any hour that leaves
    /// time for it, everything else on a good morning.
    fn start_trek(&mut self) {
        if self.ext.mind.no_trek || self.tense() || !self.ext.brain.reach.ready {
            return;
        }
        let lost = if self.can_seek() { self.aim_rope() } else { None };
        // Nor is it a day for an outing while a player has work waiting.
        if lost.is_none() && (!self.trek_morning() || self.digs_wait()) {
            return;
        }
        let who = self.trek_party(lost.is_some());
        if who.len() < 2 {
            return;
        }
        // By day nobody needs a light on the hills. Down below they do.
        let light = self.stores.get(item::TORCH) >= TORCHES;
        let aim = lost.or_else(|| if light { self.trek_aim() } else { self.aim_hills() });
        let Some((aim, goal, over)) = aim else { return };
        self.ext.brain.trek_path = if over { vec![] } else { self.ext.brain.reach.path(goal) };
        for k in self.kin.iter_mut().filter(|k| who.contains(&k.id)) {
            k.reset_task();
        }
        let names: Vec<String> = who
            .iter()
            .filter_map(|id| self.kin.iter().find(|k| k.id == *id))
            .map(|k| short(&k.name).into())
            .collect();
        let to = if over {
            if goal.0 > self.world.hearth.0 { "east over the hills" } else { "west over the hills" }
                .to_string()
        } else {
            format!("{} fathoms down", self.world.depth_m(goal.1 as f32).max(1))
        };
        let words = aim.words(self);
        self.toast(
            "An expedition sets out",
            format!("{} are going {to} {words}.", list(&names)),
            [170, 220, 200],
        );
        let tick = self.tick;
        // Fetching someone is no outing: the next one goes when it would have gone.
        if !matches!(aim, Aim::Lost(_)) {
            self.ext.mind.trek_day = self.day;
        }
        self.ext.mind.trek =
            Some(Trek { who, goal, far: over, since: tick, left: tick, aim, ..Default::default() });
    }

    /// A warren, or the hollow of something huge that sleeps.
    pub(super) fn in_lair(&self, p: P, r: i32) -> bool {
        self.world.places.iter().any(|q| {
            let lair = q.kind == PlaceKind::Warren
                || q.kind == PlaceKind::Sleeper && !self.ext.giants_down.contains(&(q.x, q.y));
            lair && far((q.x, q.y), p) < q.r + r
        })
    }

    /// What a member of the party does next. True while they are on it.
    pub(super) fn trek_step(&mut self, i: usize, from: P) -> bool {
        let id = self.kin[i].id;
        if !self.on_trek(id) {
            return false;
        }
        let Some(t) = self.ext.mind.trek.clone() else { return false };
        self.trek_meal(i);
        let near_stores = self.stores_reach(from) && far(self.store_near(from), from) <= 8;
        match t.stage {
            Stage::Pack => {
                if t.ready.contains(&id) {
                    self.kin[i].wait = 0.6;
                } else if near_stores {
                    self.trek_pack(i);
                } else if !self.walk_home(i, from, Task::Deposit, "Packing for the road.") {
                    self.kin[i].wait = 1.0;
                }
            }
            Stage::Out => self.trek_out(i, from, &t),
            Stage::Look => {
                self.kin_discover(i);
                if let Aim::Lost(id) = t.aim {
                    self.find_lost(i, id);
                } else if !self.explore(i, from) {
                    self.kin[i].wait = 0.5;
                }
            }
            Stage::Back => {
                if near_stores || t.far && (from.0 - self.world.hearth.0).abs() < 8 {
                    self.trek_unpack(i);
                } else if !self.trek_back(i, from, &t) {
                    self.kin[i].wait = 1.0;
                }
            }
        }
        true
    }

    /// Food and torches from the Stores, never the last of either.
    fn trek_pack(&mut self, i: usize) {
        // Nobody goes looking for ore without a pick if there is one to take.
        if !self.has_tool(i, Tool::Pick, 0) {
            self.lacks(i, Tool::Pick, 0);
        }
        self.pick_tool(i);
        let n = TORCHES.min(self.stores.get(item::TORCH).saturating_sub(2));
        let n = self.stores.take(item::TORCH, n);
        if n > 0 {
            self.kin[i].pocket(item::TORCH, n);
        }
        if let Some((it, _)) = self.best_food()
            && self.food_days() > 2.0
        {
            let n = self.stores.take(it, MEALS);
            self.kin[i].pocket(it, n);
        }
        let id = self.kin[i].id;
        self.kin[i].think("Food, torches, boots. Ready.");
        if let Some(t) = &mut self.ext.mind.trek {
            t.ready.push(id);
        }
    }
    fn trek_meal(&mut self, i: usize) {
        if self.kin[i].food > 50.0 {
            return;
        }
        let k = &mut self.kin[i];
        let Some(s) = k.carry.iter_mut().find(|s| eatable(s.id)) else { return };
        let ItemKind::Food { nourish, .. } = item_def(s.id).kind else { return };
        s.n -= 1;
        k.carry.retain(|s| s.n > 0);
        k.food = (k.food + nourish * 11.0).min(100.0);
        k.think("Better out here than at the table.");
    }

    fn trek_out(&mut self, i: usize, from: P, t: &Trek) {
        self.kin_discover(i);
        if far(from, t.goal) <= 4 || t.far && (from.0 - t.goal.0).abs() <= 6 {
            let tick = self.tick;
            self.went(t.goal);
            if let Some(t) = &mut self.ext.mind.trek {
                t.seen = true;
                t.stage = Stage::Look;
                t.since = tick;
            }
            self.kin[i].think("Here we are. Look about.");
            return;
        }
        if t.far {
            let dir = (t.goal.0 - from.0).signum();
            let last = self.party_tiles(t).into_iter().map(|p| p.0 * dir).min().unwrap_or(0);
            if from.0 * dir > last + AHEAD as i32 * 2 {
                self.kin[i].wait = 0.6;
            } else if !self.leg_over(i, from, dir, "What is over that hill?") && !self.ext.brain.cut.get() {
                self.trek_home("No way on from here. Home.");
                self.scar(from, Woe::DeadEnd);
                self.went(t.goal);
            }
            return;
        }
        let way = std::mem::take(&mut self.ext.brain.trek_path);
        let at = nearest(&way, from);
        // Wait for whoever is behind.
        let last = self.party_tiles(t).into_iter().map(|p| nearest(&way, p)).min().unwrap_or(at);
        if at > last + AHEAD {
            self.kin[i].wait = 0.6;
            self.kin[i].think("Wait for the others.");
        } else if !self.leg(i, from, &way, at, "Down we go. Stay close.") && !self.ext.brain.cut.get() {
            self.scar(from, Woe::DeadEnd);
            self.went(t.goal);
            self.trek_home("No way on from here. Home.");
        }
        self.ext.brain.trek_path = way;
    }

    fn party_tiles(&self, t: &Trek) -> Vec<P> {
        self.kin
            .iter()
            .filter(|k| t.who.contains(&k.id) && k.downed <= 0.0)
            .map(super::kin::Kin::tile)
            .collect()
    }

    /// The next stretch of a known way: straight along it when standing on it, else back to it and on from there.
    fn leg(&mut self, i: usize, from: P, way: &[P], at: usize, line: &str) -> bool {
        let Some(&here) = way.get(at) else { return false };
        let w = &self.world;
        let on = stretch(w, &way[at..]);
        let stands = |p: P| path::stands(w, p.0, p.1, true);
        let (mut route, mut at) = (vec![from], at);
        if here != from || on == 0 {
            // Past what is in the way there, or else to where they left it.
            let next = (at + 3..way.len()).find(|n| stands(way[*n])).unwrap_or(way.len() - 1);
            let (to, back) = (way[next], here != from && (on > 0 || stands(here)));
            let Some(r) = self.way(from, to, 3000, |p| p == to || back && p == here) else { return false };
            if r.last() != Some(&here) {
                at = next;
            }
            route = r;
        }
        route.extend(&way[at + 1..=at + stretch(w, &way[at..])]);
        let why = self.trek_reason();
        let k = &mut self.kin[i];
        k.think(line);
        k.go(route, Task::Walk);
        k.gear.aid = Aid::Trek;
        k.gear.why = why;
        true
    }
    fn trek_reason(&self) -> String {
        self.ext.mind.trek.as_ref().map_or_else(String::new, |t| t.aim.why(self))
    }
    /// The next stretch over the hills to one side.
    fn leg_over(&mut self, i: usize, from: P, dir: i32, line: &str) -> bool {
        let to = (from.0 + dir * LEG as i32, self.world.surface_at(from.0 + dir * LEG as i32) - 1);
        let w = &self.world;
        let r = self.way(from, to, 4000, |p| {
            (p.0 - to.0) * dir >= -4 && path::stands(w, p.0, p.1, true) && p.1 <= w.surface_at(p.0) + 6
        });
        let Some(r) = r.filter(|r| r.len() > 1) else { return false };
        let why = self.trek_reason();
        let k = &mut self.kin[i];
        k.think(line);
        k.go(r, Task::Walk);
        k.gear.aid = Aid::Trek;
        k.gear.why = why;
        true
    }

    fn trek_back(&mut self, i: usize, from: P, t: &Trek) -> bool {
        let line = "Homeward. My feet know the way.";
        let hx = self.world.hearth.0;
        if t.far && (from.0 - hx).abs() > 40 {
            return self.leg_over(i, from, (hx - from.0).signum(), line)
                || self.walk_home(i, from, Task::Deposit, line);
        }
        let way = path::back(&self.world, &self.ext.brain.trek_path);
        let at = nearest(&way, from);
        let on = !way.is_empty() && far(way[at], from) < 16 && at + 1 < way.len();
        let ok = on && self.leg(i, from, &way, at, line);
        ok || self.walk_home(i, from, Task::Deposit, line)
    }

    /// Home: what they carried goes in the Stores and on the list, and the day goes on for them.
    fn trek_unpack(&mut self, i: usize) {
        let id = self.kin[i].id;
        let carry = std::mem::take(&mut self.kin[i].carry);
        for s in carry {
            self.stores.add(s.id, s.n);
            // What is left of the torches and the meals is nothing to tell of.
            let plain = s.id == item::TORCH || eatable(s.id) && s.n <= MEALS;
            if let Some(t) = self.ext.mind.trek.as_mut().filter(|_| !plain) {
                match t.got.iter_mut().find(|g| g.0 == s.id) {
                    Some(g) => g.1 += s.n,
                    None => t.got.push((s.id, s.n)),
                }
            }
        }
        if let Some(t) = &mut self.ext.mind.trek
            && !t.ready.contains(&id)
        {
            t.ready.push(id);
        }
        self.kin[i].wait = 0.6;
        self.kin[i].train(5, 0.6);
        self.kin[i].spirits = (self.kin[i].spirits + 12.0).min(100.0);
        self.kin[i].think("Home. Wait until you hear this.");
    }

    /// The party is home: they tell what they found.
    fn trek_report(&mut self) {
        let Some(mut t) = self.ext.mind.trek.take() else { return };
        self.ext.brain.trek_path.clear();
        let hx = self.world.hearth.0;
        match t.aim {
            // Looked for in vain once: nobody goes again, and home calls them back.
            Aim::Lost(id) if !t.found => {
                if let Some(k) = self.kin.iter_mut().find(|k| k.id == id && k.gear.lost > 0) {
                    k.gear.lost = super::aims::WAITS;
                }
            }
            _ => self.ext.mind.treks += 1,
        }
        if t.far {
            self.ext.mind.far = self.ext.mind.far.max((t.goal.0 - hx).abs());
        }
        let names: Vec<String> =
            self.kin.iter().filter(|k| t.who.contains(&k.id)).map(|k| short(&k.name).to_string()).collect();
        t.got.sort_by_key(|g| Reverse(g.1));
        let told = self.trek_news(&t);
        self.toast(format!("{} are home", list(&names)), told.clone(), [170, 220, 200]);
        self.chronicle.push((self.day, format!("{} came home. {told}", list(&names)), Tone::Work));
        let day = self.day;
        for k in self.kin.iter_mut().filter(|k| t.who.contains(&k.id)) {
            k.remember(day, "We went to look, and we came back.");
        }
    }

    // ---- looking around ------------------------------------------------------------------------

    /// Places a Kin comes upon become known to everyone. A Dimmer Warren is only noted: rousing
    /// it is for a player to decide.
    pub(super) fn kin_discover(&mut self, i: usize) {
        let at = self.kin[i].body.center();
        for n in 0..self.world.places.len() {
            let p = &self.world.places[n];
            let c = tile_center(p.x, p.y);
            if p.found || c.distance(at) > p.r as f32 * 0.55 + 6.0 {
                continue;
            }
            if p.kind == PlaceKind::Warren {
                let spot = (p.x, p.y);
                self.scar(spot, Woe::Beast);
                continue;
            }
            let (name, who) = (p.name.clone(), self.kin[i].name.clone());
            self.come_upon(n, at, &who);
            self.kin[i].train(5, 0.5);
            if let Some(t) = &mut self.ext.mind.trek {
                t.places.push(name);
            }
        }
    }

    /// Left on their own deep down, away from every home, and fit to go on.
    pub(super) fn left_below(&self, i: usize, from: P, s: Situation) -> bool {
        let k = &self.kin[i];
        let deep = from.1 > self.world.surface_at(from.0) + 10;
        let calm = !s.evening && !s.night && !s.raid && self.tide.is_none() && !self.ext.rally;
        deep && calm
            && !k.follow
            && far(self.base_near(from), from) > 34
            && k.hp > k.max_hp() * 0.55
            && k.food > 35.0
            && k.rest > 25.0
            && k.carried() < self.pockets(k)
            && from.1 <= self.trek_floor() + 6
    }

    /// A mark a player set close enough to be the reason they were left here.
    pub(super) fn marked_near(&self, from: P) -> bool {
        self.marks.keys().any(|p| far(*p, from) < 40 && !self.ext.mind.plans.contains(p))
    }

    /// Explores where they are rather than stand about or walk home. Those a player left below do
    /// it before any chore, until the evening takes them home.
    pub(super) fn look_around(&mut self, i: usize, from: P, s: Situation) -> bool {
        let ok = self.left_below(i, from, s);
        self.kin[i].gear.left &= ok;
        ok && self.explore(i, from) && self.clear_stuck(i)
    }

    /// Lights a torch where it is dark, takes the ore and mushrooms at hand, and walks on to
    /// somewhere new.
    pub(super) fn explore(&mut self, i: usize, from: P) -> bool {
        self.trail_torch(i);
        let why = if self.on_trek(self.kin[i].id) {
            self.trek_reason()
        } else {
            "they are looking around underground".into()
        };
        if self.fetch(i, from, Some(8)) {
            return true;
        }
        let w = &self.world;
        let near = (from.1 - 9..=from.1 + 9).flat_map(|y| (from.0 - 13..=from.0 + 13).map(move |x| (x, y)));
        let mut ore: Vec<P> = vec![];
        let mut pick: Vec<P> = vec![];
        for p in near {
            let t = w.get(p.0, p.1);
            if tile_def(t).ore && self.exposed(p.0, p.1) {
                ore.push(p);
            } else if matches!(t, tile::MUSHROOM | tile::GLOWCAP) {
                pick.push(p);
            }
        }
        // What nobody here has the tool for is worth remembering for later.
        let (can, not): (Vec<P>, Vec<P>) = ore.into_iter().partition(|p| {
            let d = tile_def(self.world.get(p.0, p.1));
            d.power(self.kin_tool(i, d.tool)).1
        });
        if let Some(p) = not.first()
            && let Some(it) = tile_def(self.world.get(p.0, p.1)).item
        {
            let p = *p;
            self.note_find(p, it);
            if self.on_trek(self.kin[i].id)
                && let Some(t) = &mut self.ext.mind.trek
            {
                t.saw = Some((it, p));
            }
        }
        if self.go_dig(i, from, &can, |t| tile_def(t).ore, "Look at that seam. Mine.") {
            self.kin[i].gear.why = why;
            return true;
        }
        pick.retain(|p| !self.taken(i, *p) && !self.skipped(*p));
        pick.sort_by_key(|p| far(*p, from));
        if let Some(&p) = pick.first() {
            if let Some(r) = self.route_beside(from, p, 1500) {
                self.kin[i].think("Supper, growing on a wall.");
                self.kin[i].go(r, Task::Gather(p));
                return true;
            }
            self.skip(p);
        }
        // On to somewhere else: a floor some way off that nobody has looked at, no lower than
        // they should go and nowhere that went badly.
        let floor = self.trek_floor();
        let side = if self.rng.chance(0.5) { 1 } else { -1 };
        for s in [side, -side] {
            let to = (from.0 + s * self.rng.int(8, 18), from.1 + self.rng.int(-4, 7));
            let w = &self.world;
            let r = self.way(from, to, 1200, |p| {
                (p.0 - from.0) * s >= 6
                    && p.1 <= floor
                    && path::floor(w, p.0, p.1)
                    && w.liquid(p.0, p.1).0 == 0
                    && self.scarred(p).is_none()
            });
            if let Some(r) = r {
                let k = &mut self.kin[i];
                k.think(
                    ["Has anyone been this way?", "Mind the drop.", "It goes on. Of course it does."]
                        [(self.tick % 3) as usize],
                );
                k.go(r, Task::Walk);
                k.gear.aid = Aid::Trek;
                k.gear.why = why;
                return true;
            }
        }
        false
    }

    /// Someone away puts up a torch from their pocket where the way is dark, so there is a lit
    /// way back and a mark for whoever comes after.
    pub(super) fn trail_torch(&mut self, i: usize) {
        let (x, y) = self.kin[i].tile();
        let deep = y > self.world.surface_at(x) + 3;
        if !deep || self.lit_still(x, y) || !path::floor(&self.world, x, y) {
            return;
        }
        if !self.can_place(item::TORCH, x, y, false) {
            return;
        }
        let k = &mut self.kin[i];
        let Some(s) = k.carry.iter_mut().find(|s| s.id == item::TORCH && s.n > 0) else { return };
        s.n -= 1;
        k.carry.retain(|s| s.n > 0);
        k.swing = 1.0;
        self.put_item(item::TORCH, x, y, false);
    }
}

fn eatable(it: ItemId) -> bool {
    matches!(item_def(it).kind, ItemKind::Food { .. }) && it != item::BARLEY
}
/// How many steps along a way to go at once: about a `LEG`, and only as far as the steps still hold, for the ground may
/// have changed since. It ends where one can stand. Whoever stops half way up a wall lets go of it.
fn stretch(w: &World, way: &[P]) -> usize {
    let mut end = 0;
    for (n, s) in way.windows(2).enumerate() {
        if n >= LEG && end > 0 || !path::step_ok(w, s[0], s[1]) {
            break;
        }
        if path::stands(w, s[1].0, s[1].1, true) {
            end = n + 1;
        }
    }
    end
}
/// Index of the step of a way nearest to a spot.
fn nearest(way: &[P], p: P) -> usize {
    (0..way.len()).min_by_key(|k| far(way[*k], p)).unwrap_or(0)
}
/// "a, b and c".
pub fn list(v: &[String]) -> String {
    match v {
        [] => String::new(),
        [a] => a.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}
