//! Goals without end. When the written goals run short, more are made from what the colony has
//! done so far: a little deeper, a little further, one room more. Each is made against how things
//! stand at that moment, so it can always be reached, and stays the same until it is.
use super::db::{ItemId, Tool, item, item_def};
use super::game::Game;
use super::renown::{Goal, Test, level_at};
use super::rooms::Kind;
use super::strata::SEALS;

/// Sorts of generated goal, in the order they take turns.
const SORTS: [&str; 18] = [
    "have", "far", "slain", "fine", "depth", "treks", "homes", "raids", "places", "felled", "outpost",
    "fished", "tides", "farhome", "rescued", "holds", "seals", "giants",
];
/// Goals of one level: about this many bring the next, at any level.
const PER_LEVEL: u32 = 6;

/// Up to the next multiple of `to`.
fn round(n: i32, to: i32) -> i32 {
    (n + to - 1).div_euclid(to) * to
}

impl Game {
    /// How far along a count is, and what it needs.
    pub fn goal_count(&self, t: &Test) -> (u32, u32) {
        let rooms = &self.ext.rooms.list;
        let hx = self.world.hearth.0;
        let whole = |n: i32| n.max(0).cast_unsigned();
        match t {
            Test::Have(it, n) => (self.stores.get(*it), *n),
            Test::Fine(s, n) => (rooms.iter().filter(|r| r.stars >= *s).count() as u32, *n as u32),
            Test::Far(n) => (whole(self.ext.mind.far), whole(*n)),
            Test::FarHome(n) => (whole(self.far_home(hx)), whole(*n)),
            Test::Treks(n) => (self.ext.mind.treks, *n),
            Test::Places(n) => (self.places_found() as u32, *n as u32),
            _ => (0, 1),
        }
    }
    fn places_found(&self) -> usize {
        self.world.places.iter().filter(|p| p.found).count()
    }
    fn far_home(&self, hx: i32) -> i32 {
        let homes = self.ext.rooms.list.iter().filter(|r| r.kind == Kind::Bedroom);
        homes.map(|r| (r.center().0 - hx).abs()).max().unwrap_or(0)
    }
    /// The deepest anyone can get with the seals as they are, in fathoms.
    fn depth_open(&self) -> i32 {
        let open = self.opened.iter().take_while(|o| **o).count();
        let row = self.world.seal_row(open).unwrap_or_else(|| self.world.below());
        self.world.depth_m(row as f32 - 12.0)
    }

    /// Takes off what is done, and keeps three goals on show.
    pub(super) fn tasks_tick(&mut self, quiet: bool) {
        for k in (0..self.ext.renown.tasks.len()).rev() {
            if self.ext.mind.no_trek && matches!(self.ext.renown.tasks[k].test, Test::Treks(_)) {
                self.ext.renown.tasks.remove(k);
                continue;
            }
            if !self.goal_met(&self.ext.renown.tasks[k].test) {
                continue;
            }
            let g = self.ext.renown.tasks.remove(k);
            let sort = g.id.split('-').next().unwrap_or("").to_string();
            let r = &mut self.ext.renown;
            r.points = r.points.saturating_add(g.points);
            match r.chains.iter_mut().find(|c| c.0 == sort) {
                Some(c) => c.1 += 1,
                None => r.chains.push((sort, 1)),
            }
            if !quiet {
                self.toast("Goal reached", format!("{}  +{} renown", g.text, g.points), [170, 230, 150]);
            }
        }
        let written = self.written_goals().take(3).count();
        let mut tries = 0;
        while written + self.ext.renown.tasks.len() < 3 && tries < SORTS.len() * 2 {
            tries += 1;
            let n = self.ext.renown.made as usize;
            self.ext.renown.made += 1;
            let sort = SORTS[n % SORTS.len()];
            let shown = self.ext.renown.tasks.iter().any(|t| t.id.starts_with(&format!("{sort}-")));
            if !shown
                && let Some(g) = self.make_goal(sort)
                && !self.goal_met(&g.test)
            {
                self.ext.renown.tasks.push(g);
            }
        }
    }

    /// A goal of one sort, a step past where the colony stands. None when that sort cannot be
    /// reached right now.
    #[allow(clippy::too_many_lines)] // one plain table of goal sorts
    fn make_goal(&self, sort: &str) -> Option<Goal> {
        let done = self.ext.renown.chains.iter().find(|c| c.0 == sort).map_or(0, |c| c.1);
        let step = done.min(20) as i32;
        let level = self.ext.renown.level;
        let base = ((level_at(level + 1) - level_at(level)) / PER_LEVEL).max(2);
        let s = &self.stats;
        let hx = self.world.hearth.0;
        let (test, text, hint, worth) = match sort {
            "have" => {
                let it = self.wanted_goods(done);
                let have = self.stores.get(it) as i32;
                // What is short is asked for up to where the colony wants it.
                let n =
                    round((have + 30 + step * 10).max(self.want(it).line.cast_signed()), 10).cast_unsigned();
                let label = &item_def(it).label;
                (
                    Test::Have(it, n),
                    format!("Have {n} {label} in the Stores"),
                    "What you and the Kin put away counts.",
                    2,
                )
            }
            "far" => {
                let n = round(self.ext.mind.far + 100 + step * 10, 50);
                let hint = "East or west along the hills. The land has no end.";
                (Test::Far(n), format!("Go {n} paces from home"), hint, 2)
            }
            "slain" => {
                let n = s.slain + 10 + step.cast_unsigned() * 2;
                (Test::Slain(n), format!("Beat {n} creatures in all"), "A weapon helps. So do friends.", 2)
            }
            "fine" => {
                let stars = (1 + done / 4).min(3) as u8;
                let n = self.ext.rooms.list.iter().filter(|r| r.stars >= stars).count() + 1;
                let grade = &super::rooms::data().grades[stars as usize];
                let rooms = if n == 1 { "room" } else { "rooms" };
                (
                    Test::Fine(stars, n),
                    format!("Have {n} {grade} {rooms} or better"),
                    "Size, two lights and nice things raise a room's quality.",
                    3,
                )
            }
            "depth" => {
                let n = round(s.max_depth + 20 + step, 10);
                if n > self.depth_open() {
                    return None;
                }
                (Test::Depth(n), format!("Reach {n} fathoms"), "Down. Light the way.", 2)
            }
            "treks" if !self.ext.mind.no_trek => {
                let n = self.ext.mind.treks + 2;
                (
                    Test::Treks(n),
                    format!("See {n} expeditions home in all"),
                    "The Kin set out on quiet mornings with 5 Kin, food for 5 days and torches.",
                    2,
                )
            }
            "homes" => {
                let n = self.homes() + 2;
                if n > self.kin_cap() {
                    return None;
                }
                (Test::Homes(n), format!("Give {n} Kin a home"), "One bed each, in rooms.", 3)
            }
            "raids" => {
                let n = self.ext.raids + 1 + done.min(2);
                (Test::Raids(n), format!("Live through {n} raids in all"), "They come in the afternoon.", 2)
            }
            "tides" => {
                let n = s.tides + 1;
                (Test::Tides(n), format!("Hold through {n} Hush Tides in all"), "Light and Guards help.", 3)
            }
            "places" => {
                let n = self.places_found() + 2;
                (Test::Places(n), format!("Know {n} places"), "Your Call answers from hidden ones.", 2)
            }
            "felled" => {
                let n = self.ext.felled + 25 + step.cast_unsigned() * 5;
                (Test::Felled(n), format!("Fell {n} trees in all"), "The Kin plant new ones.", 2)
            }
            "outpost" => {
                let deep = self.ext.rooms.list.iter().filter(|r| r.kind == Kind::Bedroom);
                let deep = deep.map(|r| self.world.depth_m(r.max.1 as f32)).max().unwrap_or(0);
                let n = round(deep.max(80) + 40, 20);
                if n > self.depth_open() {
                    return None;
                }
                (
                    Test::Outpost(n),
                    format!("Build a home {n} fathoms down"),
                    "Kin who live there work there.",
                    4,
                )
            }
            "farhome" => {
                let n = round(self.far_home(hx).max(60) + 80, 20);
                (
                    Test::FarHome(n),
                    format!("Build a home {n} paces from the first campfire"),
                    "A Bedroom far along the hills, east or west.",
                    4,
                )
            }
            "fished" => {
                let n = self.ext.nature.fished + 5;
                (Test::Fished(n), format!("Catch {n} fish in all"), "Click when the float dips.", 2)
            }
            "rescued" => {
                let n = s.rescued + 1;
                (Test::Rescued(n), format!("Rescue {n} lost Kin in all"), "Look for silk cocoons.", 3)
            }
            "holds" => {
                let n = self.ext.clans.met.len() + 1;
                let clans = if n == 1 { "clan" } else { "clans" };
                (Test::Holds(n), format!("Meet {n} {clans}"), "Walk far along the hills, east or west.", 3)
            }
            "seals" => {
                let n = self.seals_broken() + 1;
                self.world.seal_row(n - 1)?;
                let hint = if n > SEALS {
                    "A gate waits under every fourth layer of the Below."
                } else {
                    "Each shrine waits at the foot of a layer."
                };
                (Test::Seals(n), format!("Break {n} seals"), hint, 6)
            }
            "giants" => {
                let n = self.ext.nature.giants + 1;
                (
                    Test::Giants(n),
                    format!("Call up {n} great beasts in all"),
                    "Lures bring them. See the Almanac.",
                    4,
                )
            }
            _ => return None,
        };
        let points = (base * worth / 2).max(1);
        Some(Goal { id: format!("{sort}-{}", done + 1), text, hint: hint.into(), test, points, after: 0 })
    }

    /// Something the colony's best pick can win: what the Stores are shortest of, else in turn.
    pub(super) fn wanted_goods(&self, turn: u32) -> ItemId {
        let tier = self.best_owned(Tool::Pick).unwrap_or(0).max(self.best_tier.min(5));
        let mut v = vec![item::WOOD, item::STONE, item::PLANKS, item::COAL];
        let by_tier = [
            (1, item::COPPER_BAR),
            (2, item::SILVER_BAR),
            (3, item::DEEPSTEEL_BAR),
            (4, item::EMBERGLASS),
            (5, item::HEARTSTONE),
        ];
        v.extend(by_tier.iter().filter(|t| t.0 <= tier).map(|t| t.1));
        let short = self.lacking().into_iter().map(|l| l.0).find(|it| v.contains(it));
        short.unwrap_or(v[turn as usize % v.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Meets a goal by hand, the way the count it looks at would grow.
    fn meet(g: &mut Game, t: &Test) {
        match t {
            Test::Have(it, n) => g.stores.add(*it, *n),
            Test::Far(n) => g.ext.mind.far = *n,
            Test::Slain(n) => g.stats.slain = *n,
            Test::Depth(n) => g.stats.max_depth = *n,
            Test::Treks(n) => g.ext.mind.treks = *n,
            Test::Raids(n) => g.ext.raids = *n,
            Test::Tides(n) => g.stats.tides = *n,
            Test::Felled(n) => g.ext.felled = *n,
            Test::Fished(n) => g.ext.nature.fished = *n,
            Test::Rescued(n) => g.stats.rescued = *n,
            Test::Giants(n) => g.ext.nature.giants = *n,
            _ => {}
        }
    }
    fn check(g: &mut Game) {
        g.tick = (g.tick / 30 + 1) * 30;
        g.renown_tick();
    }

    #[test]
    fn goals_never_run_out_and_stay_within_reach() {
        let mut g = Game::new(4);
        g.ext.renown.done = super::super::renown::data().goals.iter().map(|x| x.id.clone()).collect();
        check(&mut g);
        let mut sorts = std::collections::BTreeSet::new();
        for round in 0..400 {
            let now = g.current_goals();
            assert_eq!(now.len(), 3, "round {round}");
            let ids: std::collections::BTreeSet<_> = now.iter().map(|x| x.id.clone()).collect();
            assert_eq!(ids.len(), 3, "three different ones");
            for x in &now {
                assert!(!g.goal_met(&x.test), "{} is still to do", x.id);
                sorts.insert(x.id.split('-').next().unwrap().to_string());
                if let Test::Depth(n) | Test::Outpost(n) = x.test {
                    assert!(n <= g.depth_open(), "{n} fathoms are not open yet");
                }
            }
            for x in &now {
                meet(&mut g, &x.test);
            }
            // Those that take building are swapped out by hand here.
            check(&mut g);
            g.ext.renown.tasks.retain(|t| !now.iter().any(|x| x.id == t.id));
            check(&mut g);
        }
        assert!(sorts.len() >= 14, "{sorts:?}");
        assert!(
            sorts.contains("far") && sorts.contains("farhome") && sorts.contains("holds"),
            "sideways too"
        );
        assert!(g.ext.renown.level > 30, "and the levels keep coming: {}", g.ext.renown.level);
    }

    #[test]
    fn a_goal_keeps_its_id_and_target_through_a_save() {
        let mut g = Game::new(4);
        g.ext.renown.done = super::super::renown::data().goals.iter().map(|x| x.id.clone()).collect();
        check(&mut g);
        let before = g.current_goals();
        g.stores.add(item::STONE, 5);
        let mut h = crate::sim::save::decode(&crate::sim::save::encode(&g)).expect("loads");
        check(&mut h);
        assert_eq!(h.current_goals(), before);
    }
}
