//! Looking after each other: rounds at night, getting ready for a bad day, tending the hurt,
//! carrying for those who dig, passing on a skill, and handing gear to whoever will use it best.
use super::brain::{Aid, Situation};
use super::db::{ItemId, ItemKind, item, item_def, tile};
use super::game::{Game, Sfx};
use super::kin::{Role, Task, Trait};
use super::path::{self, P};
use super::renown::Boon;
use super::tales::short;

/// Ticks before the same patient is seen to again.
const TEND_EVERY: u64 = 2400;
/// Load a digger has before someone comes to take it off them.
const LOAD: u32 = 12;
/// How far a guard's rounds go from the first campfire.
const ROUND: i32 = 30;

fn far(a: P, b: P) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}

impl super::kin::Kin {
    /// How strong this body is, 1 being ordinary. Everything that asks about strength, digging,
    /// blows and who is sent where, asks here.
    pub fn might(&self) -> f32 {
        if self.has(Trait::Strong) { 1.4 } else { 1.0 }
    }
}

impl Game {
    /// Is a raid or a Hush Tide due later today?
    pub fn trouble_due(&self) -> bool {
        let raid = self.ext.next_raid == self.day && self.time < Self::RAID_TIME && !self.storm_on();
        raid || self.next_tide == self.day && self.time < self.night_start() + 0.02
    }
    /// A raid or a Hush Tide is only minutes off.
    pub(super) fn trouble_near(&self) -> bool {
        let n = self.night_start();
        self.ext.next_raid == self.day
            && self.ext.raid.is_none()
            && (Self::RAID_TIME - 0.05..Self::RAID_TIME).contains(&self.time)
            || self.next_tide == self.day && self.tide.is_none() && (n - 0.1..n + 0.02).contains(&self.time)
    }

    /// The stops on a guard's rounds: the doors of rooms near the surface, both ends of the
    /// village and the mouth of the mine, west to east.
    fn posts(&self) -> Vec<P> {
        let (hx, hy) = self.world.hearth;
        let mut v: Vec<P> = vec![(hx - 16, hy), (hx + 16, hy)];
        for r in &self.ext.rooms.list {
            let c = r.center();
            if (c.0 - hx).abs() <= ROUND && (c.1 - hy).abs() <= 12 {
                v.push((r.min.0 - 2, r.max.1));
                v.push((r.max.0 + 2, r.max.1));
            }
        }
        if let Some(m) = self.ext.mind.mine
            && (m.at.0 - m.dir * i32::from(m.len) - hx).abs() <= ROUND + 10
        {
            v.push((m.at.0 - m.dir * i32::from(m.len), m.top));
        }
        v.sort_unstable();
        v.dedup_by(|a, b| (a.0 - b.0).abs() < 7);
        v
    }

    /// A guard walks the rounds, post to post, with a moment at each to look out. Before a raid
    /// they keep to the side it can be stopped at: the doors nearest home.
    pub(super) fn patrol(&mut self, i: usize, from: P) -> bool {
        let posts = self.posts();
        let k = &self.kin[i];
        let n = (k.gear.post as usize + k.id as usize) % posts.len();
        for step in 0..3 {
            let post = posts[(n + step) % posts.len()];
            let top = self.world.surface_at(post.0);
            let w = &self.world;
            let r = self.way(from, post, 3000, |p| {
                (p.0 - post.0).abs() <= 2
                    && (p.1 - post.1).abs().min((p.1 - top).abs()) <= 3
                    && path::stands(w, p.0, p.1, true)
            });
            let k = &mut self.kin[i];
            k.gear.post = k.gear.post.wrapping_add(1);
            let Some(r) = r else { continue };
            k.think(
                ["All quiet on this side.", "Who goes there? A bush. Fine.", "Next post.", "Eyes open."]
                    [k.gear.post as usize % 4],
            );
            k.go(r, Task::Walk);
            k.gear.aid = Aid::Patrol;
            k.gear.why = "a guard walks the rounds while others rest".into();
            return true;
        }
        false
    }

    /// Far from the campfire with trouble minutes away: back in time, whatever they were at.
    pub(super) fn come_in(&mut self, i: usize, from: P) -> bool {
        if !self.trouble_near() || far(from, self.world.hearth) <= 40 || self.at_home(i, from) {
            return false;
        }
        let ok = self.walk_home(i, from, Task::Rest, "Trouble today. Best be near home.");
        if ok {
            self.kin[i].gear.why = "trouble is minutes away and they want to be near home".into();
        }
        ok
    }

    /// Before a raid the hurt lie down. The rest is stocking up, which
    /// asks for twice the arrows on such a day.
    pub(super) fn prepare(&mut self, i: usize, from: P) -> bool {
        if !self.trouble_due() {
            return false;
        }
        let k = &self.kin[i];
        if k.hp < k.max_hp() * 0.7 && !self.at_home(i, from) {
            let ok = self.walk_home(i, from, Task::Rest, "I should be fit for tonight.");
            if ok {
                self.kin[i].gear.why = "trouble is due today and they are hurt".into();
            }
            return ok;
        }
        false
    }

    /// In the Hush, with a player at the first campfire: those who live further off come and keep
    /// the fire with them. More hands make it burn hotter, and nobody faces the night alone.
    pub(super) fn stand_by(&mut self, i: usize, from: P) -> bool {
        let fire = self.world.hearth;
        let c = tile_at(fire);
        let k = &self.kin[i];
        let fit = !k.has(Trait::Timid) && !k.follow && k.hp > k.max_hp() * 0.4;
        if !fit || far(self.home_of(i), fire) <= 14 || !self.players().iter().any(|p| p.distance(c) < 14.0) {
            return false;
        }
        let goal = (fire.0 + (k.id % 9) as i32 - 4, fire.1);
        let w = &self.world;
        let r = self.way(from, goal, 9000, |p| {
            (p.0 - goal.0).abs() <= 2 && (p.1 - goal.1).abs() <= 2 && path::spot(w, p.0, p.1)
        });
        let Some(r) = r else { return false };
        let k = &mut self.kin[i];
        k.think("You will not face this night alone.");
        k.go(r, Task::Rest);
        k.gear.why = "the Hush is here and you are at the campfire".into();
        true
    }

    /// Work that can be done indoors after dark, before turning in: things the Stores are short
    /// of, made from what they hold.
    pub(super) fn indoors(&mut self, i: usize, from: P, s: Situation) -> bool {
        if !(s.evening || s.night) || s.raid || self.tide.is_some() || self.ext.rally {
            return false;
        }
        let k = &self.kin[i];
        let owl = k.has(Trait::NightOwl);
        if k.spirits < 25.0 || !owl && k.rest < 40.0 {
            return false;
        }
        let (hx, hy) = self.world.hearth;
        if (from.0 - hx).abs() > 40 || (from.1 - hy).abs() > 20 {
            return false;
        }
        let ok = self.make_stock(i, from);
        if ok {
            self.kin[i].gear.why = "there is an hour before bed".into();
        }
        ok
    }

    /// Someone hurt is lying at home: bring them something and sit with them a moment.
    pub(super) fn go_bandage(&mut self, i: usize, from: P) -> bool {
        let tick = self.tick;
        let patient = self
            .kin
            .iter()
            .enumerate()
            .filter(|(j, k)| {
                *j != i
                    && k.downed <= 0.0
                    && k.hp < k.max_hp() * 0.6
                    && matches!(k.task, Task::Rest | Task::Sleep | Task::Idle)
                    && k.arrived()
                    && (k.gear.tended == 0 || tick > k.gear.tended + TEND_EVERY)
                    && far(k.tile(), from) < 60
                    && !self.kin.iter().any(|o| o.gear.care == Some(k.id))
            })
            .min_by_key(|(_, k)| (k.hp as i32, k.id))
            .map(|(_, k)| (k.id, k.tile(), short(&k.name).to_string()));
        let Some((id, at, name)) = patient else { return false };
        let w = &self.world;
        let r = self.way(from, at, 3000, |p| {
            (p.0 - at.0).abs() <= 2 && (p.1 - at.1).abs() <= 1 && path::stands(w, p.0, p.1, true)
        });
        let Some(r) = r else { return false };
        let k = &mut self.kin[i];
        k.think(format!("Hold still, {name}. This will sting."));
        k.go(r, Task::Walk);
        k.gear.aid = Aid::Tend;
        k.gear.care = Some(id);
        k.gear.why = format!("{name} is hurt");
        true
    }
    /// The one who came to tend does so.
    pub(super) fn bandage(&mut self, i: usize) {
        let Some(id) = self.kin[i].gear.care.take() else { return };
        let at = self.kin[i].tile();
        let helper = self.kin[i].id;
        let tick = self.tick;
        let kind = if self.kin[i].has(Trait::Kindhearted) { 1.5 } else { 1.0 };
        let Some(k) = self.kin.iter_mut().find(|k| k.id == id && k.downed <= 0.0) else { return };
        if far(k.tile(), at) > 5 {
            return;
        }
        k.hp = (k.hp + k.max_hp() * 0.25 * kind).min(k.max_hp());
        k.spirits = (k.spirits + 6.0).min(100.0);
        k.gear.tended = tick;
        k.add_bond(helper, 8);
        k.think("Ow. Thank you. Ow.");
        self.kin[i].add_bond(id, 6);
        self.fx_at(Sfx::Pickup, tile_at(at));
    }

    /// Takes the load off someone digging far from the Stores, so they can keep at it.
    pub(super) fn haul(&mut self, i: usize, from: P) -> bool {
        if self.kin[i].carried() > 4 {
            return false;
        }
        let digger = self
            .kin
            .iter()
            .enumerate()
            .filter(|(j, k)| {
                *j != i
                    && k.downed <= 0.0
                    && !k.follow
                    && !self.on_trek(k.id)
                    && matches!(k.task, Task::Dig(_) | Task::Chop(_))
                    && k.carried() >= LOAD
                    && far(k.tile(), self.store_near(k.tile())) > 18
                    && far(k.tile(), from) < 50
                    && !self.kin.iter().any(|o| o.gear.care == Some(k.id))
            })
            .min_by_key(|(_, k)| (far(k.tile(), from), k.id))
            .map(|(_, k)| (k.id, k.tile(), short(&k.name).to_string()));
        let Some((id, at, name)) = digger else { return false };
        let w = &self.world;
        let r = self.way(from, at, 3000, |p| {
            (p.0 - at.0).abs() <= 2 && (p.1 - at.1).abs() <= 1 && path::stands(w, p.0, p.1, true)
        });
        let Some(r) = r else { return false };
        let k = &mut self.kin[i];
        k.think(format!("I'll take that, {name}. You dig."));
        k.go(r, Task::Walk);
        k.gear.aid = Aid::Haul;
        k.gear.care = Some(id);
        k.gear.why = format!("{name} is digging and their pockets are full");
        true
    }
    pub(super) fn take_load(&mut self, i: usize) {
        let Some(id) = self.kin[i].gear.care.take() else { return };
        let at = self.kin[i].tile();
        let Some(k) = self.kin.iter_mut().find(|k| k.id == id && far(k.tile(), at) <= 6) else { return };
        let load = std::mem::take(&mut k.carry);
        for s in load {
            self.kin[i].pocket(s.id, s.n);
        }
    }

    /// Would somebody else who is free be the better one for this job: nearer, or more skilled?
    /// Then it is left to them. The best one never leaves it, so no job waits on two people being
    /// polite.
    /// Says who that would be. Those in `spared` have been left something already.
    pub(super) fn better_than(
        &self,
        i: usize,
        p: P,
        (skill, job): (usize, usize),
        spared: &[usize],
    ) -> Option<usize> {
        let cost = |k: &super::kin::Kin| far(k.tile(), p) as f32 - k.skills[skill] * 4.0;
        let mine = cost(&self.kin[i]);
        self.kin.iter().enumerate().find_map(|(j, k)| {
            let better = j != i
                && !spared.contains(&j)
                && k.task == Task::Idle
                && k.wait <= 0.0
                && k.downed <= 0.0
                && !k.follow
                && k.gear.jobs[job] > 0
                && k.role != Role::Guard
                && k.food >= 35.0
                && k.rest >= 25.0
                && !self.on_trek(k.id)
                && cost(k) + 6.0 < mine;
            better.then_some(j)
        })
    }

    /// Hard to Keep Down: with nothing near, the fallen may get up by themselves.
    pub(super) fn rise(&mut self, i: usize, lava: bool) {
        let luck = self.boons.of(Boon::Rise);
        if luck <= 0.0 || lava || self.kin[i].downed <= 0.0 || !self.tick.is_multiple_of(60) {
            return;
        }
        let at = self.kin[i].body.center();
        let safe = !self.mobs.iter().any(|m| super::threat::hostile(m) && m.body.center().distance(at) < 9.0);
        if safe && self.rng.chance(luck * 0.06) {
            let k = &mut self.kin[i];
            k.downed = 0.0;
            k.hp = k.max_hp() * 0.3;
            k.reset_task();
            k.think("Not today.");
        }
    }

    /// Practice, and more of it beside someone who knows the work.
    pub(super) fn learn(&mut self, i: usize, skill: usize, amount: f32) {
        let at = self.kin[i].tile();
        let have = self.kin[i].skills[skill];
        let mentor = self
            .kin
            .iter()
            .position(|k| {
                k.downed <= 0.0
                    && !k.asleep
                    && k.skills[skill] >= 4.0
                    && k.skills[skill] >= have + 2.0
                    && far(k.tile(), at) <= 10
            })
            .filter(|j| *j != i);
        let teach = self.boons.of(Boon::Teach);
        let Some(j) = mentor else {
            self.kin[i].train(skill, amount * (1.0 + teach));
            return;
        };
        self.kin[i].train(skill, amount * (2.0 + teach * 2.0));
        if self.rng.chance(0.04) {
            let (a, b) = (self.kin[i].id, self.kin[j].id);
            let (pupil, name) = (short(&self.kin[i].name).to_string(), short(&self.kin[j].name).to_string());
            self.kin[i].think(format!("So that is how {name} does it."));
            self.kin[j].think(format!("Not like that, {pupil}. Like this."));
            self.kin[i].add_bond(b, 4);
            self.kin[j].add_bond(a, 4);
        }
    }

    /// Now and then something useful goes from the Stores to whoever has none and will make the
    /// most of it: garb and weapons to the best fighters, a spare tool to the best hands. The last
    /// weapon or tool of a kind always stays where everyone can use it.
    pub(super) fn hand_out(&mut self) {
        if !self.tick.is_multiple_of(900) {
            return;
        }
        let mut all: Vec<(ItemId, u32)> = self.stores.iter().collect();
        all.sort_by_key(|s| std::cmp::Reverse(rank(s.0)));
        for (it, n) in all {
            let (slot, skill, spare) = match item_def(it).kind {
                ItemKind::Garb(_) => (2, 4, 1),
                ItemKind::Blade { .. } | ItemKind::Bow { .. } => (1, 4, 1),
                ItemKind::Pick { .. } => (0, 0, 2),
                ItemKind::Axe { .. } => (0, 1, 2),
                _ => continue,
            };
            if n < spare {
                continue;
            }
            let bare = |k: &super::kin::Kin| match slot {
                0 => k.gear.tool.is_none(),
                1 => k.gear.weapon.is_none(),
                _ => k.gear.garb.is_none(),
            };
            let fit = |k: &super::kin::Kin| {
                let guard = if skill == 4 && k.role == Role::Guard { 60 } else { 0 };
                let digger = if skill == 0 && k.role == Role::Digger { 60 } else { 0 };
                guard + digger + (k.skills[skill] * 10.0) as i32
            };
            let who = (0..self.kin.len())
                .filter(|j| {
                    self.kin[*j].downed <= 0.0
                        && bare(&self.kin[*j])
                        && self.stores_reach(self.kin[*j].tile())
                })
                .max_by_key(|j| (fit(&self.kin[*j]), std::cmp::Reverse(self.kin[*j].id)));
            let Some(j) = who else { continue };
            self.stores.take(it, 1);
            let g = &mut self.kin[j].gear;
            match slot {
                0 => g.tool = Some(it),
                1 => g.weapon = Some(it),
                _ => g.garb = Some(it),
            }
            let what = item_def(it).label.to_lowercase();
            self.kin[j].think(format!("Nobody was using the {what}. It suits me."));
            return;
        }
    }

    /// Lamps in every room are the last thing a tidy colony is short of: a spot in a home that
    /// could take something nice.
    pub(super) fn furnish(&mut self, i: usize, from: P) -> bool {
        if self.ext.mind.no_build || self.ext.mind.site.is_some() {
            return false;
        }
        let nice = [item::SHELF, item::RUG, item::CHAIR, item::PAINTING];
        let spot = self.ext.rooms.list.iter().filter(|r| r.decor < 2 && r.stars < 2).find_map(|r| {
            r.tiles
                .iter()
                .copied()
                .filter(|p| p.1 == r.max.1 && self.world.get(p.0, p.1) == tile::AIR)
                .filter(|p| !self.marks.contains_key(p) && !self.skipped(*p))
                .find(|p| {
                    [-1, 1]
                        .iter()
                        .all(|d| !matches!(self.world.get(p.0 + d, p.1), tile::DOOR | tile::DOOR_OPEN))
                })
                .map(|p| (p, r.decor))
        });
        let Some((p, n)) = spot else { return false };
        let it = nice[(p.0.unsigned_abs() as usize + n as usize) % nice.len()];
        let it = if self.stores.get(it) > 0 { it } else { nice[n as usize % 3] };
        if self.stores.get(it) == 0 {
            let r = super::db::db().recipes.iter().position(|r| r.out == it && self.station_near_home(r.at));
            return r.is_some_and(|r| self.may_make(r) && self.kin_craft(i, from, r));
        }
        if !self.can_place(it, p.0, p.1, false) {
            self.skip(p);
            return false;
        }
        let Some(r) = self.route_beside(from, p, 4000) else {
            self.skip(p);
            return false;
        };
        let id = self.kin[i].id;
        self.marks.insert(p, super::kin::MarkEntry { mark: super::kin::Mark::Build(it), by: id, retry: 0 });
        self.ext.mind.plans.insert(p);
        let k = &mut self.kin[i];
        k.think("This wall wants something on it.");
        k.go(r, Task::Build(p));
        k.gear.why = "a nicer room is a better rest".into();
        true
    }
}

/// How good a piece of gear is, among its own kind.
fn rank(it: ItemId) -> i32 {
    match item_def(it).kind {
        ItemKind::Garb(d) => (d * 10.0) as i32,
        ItemKind::Blade { dmg, .. } | ItemKind::Bow { dmg, .. } => (dmg * 10.0) as i32,
        ref k => k.tool().map_or(0, |t| (t.1 * 10.0) as i32),
    }
}
fn tile_at(p: P) -> glam::Vec2 {
    super::game::tile_center(p.0, p.1)
}
