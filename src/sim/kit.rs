//! What a Kin has on them is what they work with. A tool is in their hand or in their pack, and one
//! they lack is fetched from the Stores or made at a bench first. Nothing turns up in a hand.
use super::colony::{Pack, is_tool, is_weapon};
use super::db::{ItemId, ItemKind, Station, Tool, db, item_def};
use super::game::Game;
use super::kin::{Mark, Task};
use super::path::P;

/// How long a tool somebody missed stays on their mind, in ticks.
const MISSED: u64 = 3600;
/// Rest at which even somebody with work to do lies down, and at which they get up for it again.
const SPENT: f32 = 8.0;
const RESTED: f32 = 35.0;

impl Game {
    fn pack_of(&self, id: u32) -> Option<&Pack> {
        self.ext.packs.iter().find(|p| p.0 == id).map(|p| &p.1)
    }
    fn pack_mut(&mut self, id: u32) -> &mut Pack {
        let n = self.ext.packs.iter().position(|p| p.0 == id).unwrap_or_else(|| {
            self.ext.packs.push((id, Pack::default()));
            self.ext.packs.len() - 1
        });
        &mut self.ext.packs[n].1
    }
    /// Tools Kin `i` has: the one in hand first, then those in their pack.
    pub(super) fn tools_of(&self, i: usize) -> impl Iterator<Item = ItemId> + '_ {
        let k = &self.kin[i];
        let pack = self.pack_of(k.id).into_iter().flat_map(|p| p.bag.0.iter().flatten());
        k.gear.tool.into_iter().chain(pack.map(|s| s.id).filter(|id| is_tool(*id)))
    }
    fn best_tool(&self, i: usize, want: Tool) -> Option<ItemId> {
        let of = |id: ItemId| self.keen_tool(id).filter(|t| t.0 == want).map(|t| (t.1, id));
        self.tools_of(i).filter_map(of).max_by(|a, b| a.0.total_cmp(&b.0)).map(|t| t.1)
    }
    /// The tool a Kin would use on a material: the best fitting one they have on them, or else
    /// whatever is in their hand.
    pub fn kin_tool(&self, i: usize, want: Tool) -> Option<(Tool, f32, u8)> {
        let hand = || self.kin[i].gear.tool.and_then(|t| self.keen_tool(t));
        self.best_tool(i, want).and_then(|t| self.keen_tool(t)).or_else(hand)
    }

    /// Takes the right tool for a material out of the pack, and puts the other away.
    pub(super) fn draw_tool(&mut self, i: usize, want: Tool) {
        let Some(best) = self.best_tool(i, want).filter(|t| self.kin[i].gear.tool != Some(*t)) else {
            return;
        };
        let id = self.kin[i].id;
        let old = self.kin[i].gear.tool.replace(best);
        let bag = &mut self.pack_mut(id).bag;
        bag.take(best, 1);
        if let Some(o) = old {
            let left = bag.add(o, 1);
            self.stores.add(o, left);
        }
    }
    /// A tool becomes theirs. A worse one of its kind goes to the Stores for somebody else.
    pub(super) fn own_tool(&mut self, i: usize, it: ItemId) {
        let kind = |id: ItemId| item_def(id).kind.tool().map(|t| t.0);
        let same: Vec<ItemId> = self.tools_of(i).filter(|t| kind(*t) == kind(it)).collect();
        let id = self.kin[i].id;
        for t in same {
            if self.kin[i].gear.tool == Some(t) {
                self.kin[i].gear.tool = None;
            } else {
                self.pack_mut(id).bag.take(t, 1);
            }
            self.stores.add(t, 1);
        }
        if self.kin[i].gear.tool.is_none() {
            self.kin[i].gear.tool = Some(it);
        } else {
            let left = self.pack_mut(id).bag.add(it, 1);
            self.stores.add(it, left);
        }
    }
    /// Is this better than what they have of its kind?
    fn better_tool(&self, i: usize, it: ItemId) -> bool {
        let Some(new) = self.keen_tool(it) else { return false };
        let have = self.best_tool(i, new.0).and_then(|t| self.keen_tool(t));
        have.is_none_or(|t| new.1 > t.1)
    }
    /// Whoever makes a tool for themselves keeps it. What a player ordered goes to the Stores.
    pub(super) fn keeps_made(&mut self, i: usize, it: ItemId, recipe: u16) -> bool {
        let mine = is_tool(it) && !self.ext.work.iter().any(|o| o.0 == recipe) && self.better_tool(i, it);
        if mine {
            self.own_tool(i, it);
        }
        let ordered = self.ext.work.iter().any(|o| o.0 == recipe);
        if is_weapon(it) && !ordered && self.punch(Some(it)) > self.punch(self.kin[i].gear.weapon) {
            if let Some(old) = self.kin[i].gear.weapon.replace(it) {
                self.stores.add(old, 1);
            }
            return true;
        }
        mine
    }

    // ---- arms ----------------------------------------------------------------------------------

    /// How hard a blade hits. Bows need arrows, and nobody makes one for want of anything better.
    fn punch(&self, it: Option<ItemId>) -> f32 {
        it.map_or(0.0, |it| match item_def(it).kind {
            ItemKind::Blade { dmg, .. } => dmg * self.keen(it),
            ItemKind::Bow { dmg, .. } => dmg * 0.8 * self.keen(it),
            _ => 0.0,
        })
    }
    /// Nobody meets a raid with bare hands: a blade from the Stores, or one made at a bench, going
    /// after what it takes. Later a better one when the Stores can spare it.
    pub(super) fn arm_self(&mut self, i: usize, from: P) -> bool {
        let have = self.punch(self.kin[i].gear.weapon);
        if have <= 0.0 && self.stores.iter().any(|(it, _)| is_weapon(it)) {
            return self.walk_home(i, from, Task::Deposit, "Something to hit back with. In the Stores.");
        }
        let mut rs: Vec<(u32, usize)> = db()
            .recipes
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(item_def(r.out).kind, ItemKind::Blade { .. }))
            .filter(|(_, r)| self.station_near_home(r.at) && self.punch(Some(r.out)) > have * 1.3)
            .map(|(j, r)| ((self.punch(Some(r.out)) * 10.0) as u32, j))
            .collect();
        rs.sort_unstable();
        // One at a time, so that not everybody runs for the same wood.
        let busy =
            |k: &super::kin::Kin| matches!(k.task, Task::Cook(j) if is_weapon(db().recipes[j as usize].out));
        if self.kin.iter().any(busy) {
            return false;
        }
        if let Some((_, r)) = rs.iter().rev().find(|(_, r)| self.may_make(*r)) {
            return self.kin_craft(i, from, *r);
        }
        have <= 0.0 && rs.first().is_some_and(|(_, r)| self.craft_or_gather(i, from, *r, false, 1))
    }

    // ---- what a player's plans take ------------------------------------------------------------

    /// A plan waits for something the Stores are out of: go and get it, or make it.
    pub(super) fn supply(&mut self, i: usize, from: P) -> bool {
        let mut short: Vec<(ItemId, u32)> = vec![];
        for (p, m) in &self.marks {
            let Mark::Build(it) = m.mark else { continue };
            if self.stores.get(it) > 0 || self.own_plan(*p) {
                continue;
            }
            match short.iter_mut().find(|s| s.0 == it) {
                Some(s) => s.1 += 1,
                None => short.push((it, 1)),
            }
        }
        // A few hands for each thing, the rest see to the others.
        let crowd = (self.kin.len() / 2).max(1);
        short.retain(|s| {
            let on = |(j, k): &(usize, &super::kin::Kin)| {
                *j != i && k.gear.duty == Some(s.0) && k.task != Task::Idle
            };
            self.kin.iter().enumerate().filter(on).count() < crowd
        });
        for (it, n) in short {
            if self.get_item(i, from, it, n, true, 2) {
                let k = &mut self.kin[i];
                k.gear.duty = Some(it);
                k.gear.why = format!("what you planned needs {}", item_def(it).label.to_lowercase());
                return true;
            }
        }
        false
    }

    /// Notes that Kin `i` found a job they lack the tool for.
    pub(super) fn lacks(&mut self, i: usize, t: Tool, tier: u8) {
        self.want_tool(t, tier);
        self.kin[i].gear.need = Some((t, tier, self.tick));
    }
    /// The best tool in the Stores of the kind they lack, good enough for the job.
    fn stored_for(&self, t: Tool, tier: u8) -> Option<ItemId> {
        let of = |id: ItemId| self.keen_tool(id).filter(|k| k.0 == t && k.2 >= tier).map(|k| (k.1, id));
        self.stores.iter().filter_map(|(id, _)| of(id)).max_by(|a, b| a.0.total_cmp(&b.0)).map(|t| t.1)
    }
    /// Do they still lack the tool they missed? Forgets it if not.
    fn needs(&mut self, i: usize) -> Option<(Tool, u8)> {
        let (t, tier, when) = self.kin[i].gear.need?;
        if t == Tool::Hand || self.tick > when + MISSED || self.has_tool(i, t, tier) {
            self.kin[i].gear.need = None;
            return None;
        }
        Some((t, tier))
    }
    /// First the tool, then the job: off to the Stores for one, or to a bench to make it.
    pub(super) fn get_tool(&mut self, i: usize, from: P) -> bool {
        let Some((t, tier)) = self.needs(i) else { return false };
        let what = t.label();
        if self.stored_for(t, tier).is_some() {
            return self.walk_home(
                i,
                from,
                Task::Deposit,
                &format!("I need {what}. There is one in the Stores."),
            );
        }
        let mut rs: Vec<(u8, usize)> = db()
            .recipes
            .iter()
            .enumerate()
            .filter_map(|(j, r)| {
                let k = item_def(r.out).kind.tool()?;
                (k.0 == t && k.2 >= tier && r.at != Station::Hand).then_some((k.2, j))
            })
            .filter(|(_, j)| self.may_make(*j))
            .collect();
        rs.sort_unstable();
        rs.into_iter().any(|(_, r)| self.kin_craft(i, from, r))
    }
    /// At the Stores they take the tool they came for.
    pub(super) fn pick_tool(&mut self, i: usize) {
        if self.kin[i].gear.weapon.is_none() {
            let blade = self.stores.iter().map(|s| s.0).filter(|it| is_weapon(*it));
            let best = blade.max_by(|a, b| self.punch(Some(*a)).total_cmp(&self.punch(Some(*b))));
            if let Some(it) = best {
                self.stores.take(it, 1);
                self.kin[i].gear.weapon = Some(it);
            }
        }
        let Some((t, tier)) = self.needs(i) else { return };
        let Some(it) = self.stored_for(t, tier) else { return };
        self.stores.take(it, 1);
        self.own_tool(i, it);
        self.kin[i].gear.need = None;
        self.kin[i].think(format!("{}. Now I can work.", item_def(it).label));
    }
    /// Are they away for a tool they need?
    pub(super) fn after_tool(&self, i: usize) -> bool {
        let k = &self.kin[i];
        k.gear.need.is_some() && matches!(k.task, Task::Deposit | Task::Cook(_))
    }

    // ---- work before sleep ---------------------------------------------------------------------

    /// Is there something a player asked for that Kin `i` could be doing now: a mark, or a thing to
    /// make at a station?
    pub(super) fn asked(&self, i: usize) -> bool {
        let jobs = self.kin[i].gear.jobs;
        let mark = |(p, m): (&P, &super::kin::MarkEntry)| {
            m.retry <= self.tick
                && !self.own_plan(*p)
                && match m.mark {
                    Mark::Dig => jobs[0] > 0 && self.exposed(p.0, p.1),
                    Mark::Build(it) => jobs[1] > 0 && self.stores.get(it) > 0,
                }
        };
        let order = |o: &(u16, u32)| {
            let r = &db().recipes[o.0 as usize];
            r.at.tile().is_some() && r.needs.iter().all(|(it, n)| self.stores.get(*it) >= *n)
        };
        self.kin[i].role != super::kin::Role::Guard
            && (self.marks.iter().any(mark) || jobs[3] > 0 && self.ext.work.iter().any(order))
    }
    /// Work asked for goes before the night. Only somebody quite worn out lies down all the same.
    pub(super) fn stays_up(&self, i: usize) -> bool {
        self.kin[i].rest > SPENT && self.tide.is_none() && !self.poorly(i) && self.asked(i)
    }
    /// A player has just asked for something: whoever sleeps, is off to bed or sits about gets up for
    /// it at once. Only the worn out and the ill sleep on, the worn out until they have had some rest.
    pub(super) fn rouse(&mut self) {
        for i in 0..self.kin.len() {
            let k = &self.kin[i];
            let lies = matches!(k.task, Task::Sleep | Task::Rest) && k.downed <= 0.0;
            if lies && self.ext.raid.is_none() && !self.ext.rally && self.stays_up(i) {
                self.kin[i].reset_task();
                self.kin[i].think("Up! There is work.");
            }
        }
    }
    /// Gets up again for it, once they have had some rest.
    pub(super) fn gets_up(&self, i: usize) -> bool {
        let turn = (self.tick + u64::from(self.kin[i].id) * 7).is_multiple_of(60);
        turn && self.kin[i].rest > RESTED && self.stays_up(i)
    }
}

#[cfg(test)]
mod tests {
    use super::super::body::DT;
    use super::super::db::{item, tile};
    use super::super::game::{Cmd, MarkKind};
    use super::super::kin::Role;
    use super::super::player::Input;
    use super::*;
    use glam::vec2;

    /// One Kin on flat ground by the fire, well and with nothing on them, and a block of stone
    /// marked a few steps off.
    fn alone() -> (Game, P) {
        let mut g = Game::new(3);
        g.next_tide = 99;
        g.ext.next_raid = 99;
        g.time = 0.1;
        g.stores.add(item::BREAD, 200);
        g.kin.truncate(1);
        g.mobs.clear();
        let (hx, hy) = g.world.hearth;
        for x in hx - 14..=hx + 14 {
            g.world.put(x, hy + 1, tile::STONE);
            for y in hy - 5..=hy {
                if (x, y) != g.world.hearth {
                    g.world.put(x, y, tile::AIR);
                }
            }
        }
        let k = &mut g.kin[0];
        k.body.pos = vec2(hx as f32 + 5.5, hy as f32 + 1.0);
        k.reset_task();
        (k.food, k.rest, k.spirits) = (100.0, 100.0, 90.0);
        k.traits = [super::super::kin::Trait::Strong, super::super::kin::Trait::Brave];
        k.role = Role::Digger;
        k.gear.jobs = [3, 0, 0, 0, 0];
        k.gear.tool = None;
        let p = (hx + 9, hy);
        g.world.put(p.0, p.1, tile::STONE);
        (g, p)
    }
    fn mark(g: &mut Game, p: P) {
        g.command(Cmd::Mark(MarkKind::Dig, p, p));
    }
    fn play(g: &mut Game, secs: f32, done: impl Fn(&Game) -> bool) -> bool {
        (0..(secs / DT) as usize).any(|_| {
            g.step(&Input::default());
            g.fx.clear();
            done(g)
        })
    }

    #[test]
    fn a_tool_in_the_stores_is_fetched_before_it_is_used() {
        let (mut g, p) = alone();
        g.stores.add(item::PICK_FLINT, 1);
        assert_eq!(g.kin_tool(0, Tool::Pick), None, "it is in the Stores, not in their hand");
        mark(&mut g, p);
        assert!(play(&mut g, 30.0, |g| g.world.get(p.0, p.1) == tile::AIR), "{}", g.kin[0].thought);
        assert_eq!(g.kin[0].gear.tool, Some(item::PICK_FLINT));
        assert_eq!(g.stores.get(item::PICK_FLINT), 0, "there is one pick, not two");
    }

    #[test]
    fn a_missing_tool_is_made_at_a_bench_and_kept() {
        let (mut g, p) = alone();
        let (hx, hy) = g.world.hearth;
        g.world.set(hx - 6, hy, tile::WORKBENCH);
        for it in [item::STONE, item::WOOD, item::FIBER] {
            g.stores.add(it, 90);
        }
        g.ext.brain.surveyed = 0;
        g.survey();
        mark(&mut g, p);
        assert!(!play(&mut g, 2.0, |g| g.world.get(p.0, p.1) == tile::AIR), "with what?");
        assert!(play(&mut g, 60.0, |g| g.world.get(p.0, p.1) == tile::AIR), "{}", g.kin[0].thought);
        assert!(g.has_tool(0, Tool::Pick, 1));
        assert!(g.stores.get(item::STONE) < 90, "out of nothing");
    }

    #[test]
    fn what_they_carry_is_in_the_pack_of_whoever_leads_them() {
        let (mut g, _) = alone();
        let (id, me) = (g.kin[0].id, g.ext.me.as_ref().map(|m| m.id));
        g.own_tool(0, item::PICK_FLINT);
        g.own_tool(0, item::AXE_FLINT);
        g.kin[0].pocket(item::STONE, 7);
        g.draw_tool(0, Tool::Axe);
        assert_eq!(g.kin[0].gear.tool, Some(item::AXE_FLINT), "the right one comes to hand");
        assert!(g.has_tool(0, Tool::Pick, 1), "and the other is still theirs");
        g.command(Cmd::Take(id));
        for (it, n) in [(item::PICK_FLINT, 1), (item::AXE_FLINT, 1), (item::STONE, 7)] {
            assert_eq!(g.player.bag.count(it), n, "{}", item_def(it).label);
        }
        g.command(Cmd::Take(me.expect("a bearer")));
        let i = g.kin.iter().position(|k| k.id == id).expect("back with the others");
        assert!(g.has_tool(i, Tool::Pick, 1) && g.has_tool(i, Tool::Axe, 1));
        assert!(g.kin[i].carry.is_empty(), "nothing twice");
        let b = super::super::save::decode(&super::super::save::encode(&g)).expect("loads");
        assert!(b.has_tool(i, Tool::Pick, 1) && b.has_tool(i, Tool::Axe, 1), "and in the save");
    }

    #[test]
    fn they_arm_themselves_and_get_what_a_plan_needs() {
        let (mut g, p) = alone();
        let (hx, hy) = g.world.hearth;
        g.world.set(hx - 6, hy, tile::WORKBENCH);
        for it in [item::STONE, item::WOOD, item::FIBER] {
            g.stores.add(it, 60);
        }
        g.ext.brain.surveyed = 0;
        g.survey();
        let from = g.kin[0].tile();
        assert!(g.arm_self(0, from));
        assert!(play(&mut g, 20.0, |g| g.kin[0].gear.weapon.is_some()), "{}", g.kin[0].thought);
        // Planks are planned and there are none: they are cut from the wood in the Stores.
        g.kin[0].gear.jobs = [0, 3, 0, 0, 0];
        let q = (p.0 - 2, hy);
        g.stores.take(item::PLANKS, 99);
        g.marks.insert(q, super::super::kin::MarkEntry { mark: Mark::Build(item::PLANKS), by: 0, retry: 0 });
        assert!(play(&mut g, 60.0, |g| g.world.get(q.0, q.1) == tile::PLANKS), "{}", g.kin[0].thought);
    }

    #[test]
    fn work_that_was_asked_for_goes_before_the_night() {
        let (mut g, p) = alone();
        g.kin[0].gear.tool = Some(item::PICK_FLINT);
        g.kin[0].rest = 35.0;
        g.time = g.night_start() + 0.05;
        mark(&mut g, p);
        assert!(play(&mut g, 20.0, |g| g.world.get(p.0, p.1) == tile::AIR), "{}", g.kin[0].thought);
        assert!(play(&mut g, 40.0, |g| g.kin[0].asleep), "nothing left to do: {}", g.kin[0].thought);
        // Something new gets them up again, there and then.
        g.kin[0].rest = 20.0;
        g.world.put(p.0, p.1, tile::STONE);
        mark(&mut g, p);
        assert!(!g.kin[0].asleep && g.kin[0].task == Task::Idle, "slept on");
        assert!(play(&mut g, 30.0, |g| g.world.get(p.0, p.1) == tile::AIR), "{}", g.kin[0].thought);
        // But not somebody at the end of their strength.
        g.kin[0].rest = 4.0;
        g.world.put(p.0, p.1, tile::STONE);
        mark(&mut g, p);
        assert!(play(&mut g, 40.0, |g| g.kin[0].asleep), "{}", g.kin[0].thought);
    }

    /// "With you" is more than walking along: what is marked around you gets done, whatever jobs
    /// they have, and they stay at it while you stand about.
    #[test]
    fn those_with_you_dig_what_is_marked_around_you() {
        let (mut g, p) = alone();
        g.kin[0].gear.tool = Some(item::PICK_FLINT);
        g.kin[0].gear.jobs = [0; 5];
        g.kin[0].follow = true;
        let (hx, hy) = g.world.hearth;
        g.player.teleport(vec2(hx as f32 - 0.5, hy as f32 + 1.0));
        let all: Vec<P> = (0..4).flat_map(|x| (0..2).map(move |y| (p.0 + x, p.1 - y))).collect();
        for q in &all {
            g.world.put(q.0, q.1, tile::STONE);
        }
        g.command(Cmd::Mark(MarkKind::Dig, p, (p.0 + 3, p.1 - 1)));
        let gone = |g: &Game| all.iter().all(|q| g.world.get(q.0, q.1) == tile::AIR);
        assert!(play(&mut g, 25.0, gone), "{:?} {}", g.kin[0].task, g.kin[0].thought);
        // Then back to you, and off with you when you go.
        let near = |g: &Game| g.kin[0].body.pos.distance(g.player.body.pos) < 6.5;
        assert!(play(&mut g, 10.0, near), "{}", g.kin[0].thought);
    }
}
