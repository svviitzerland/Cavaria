//! Kin lending a player a hand: running to a fight, bringing food to the hurt, and working beside
//! anyone digging or chopping nearby. Conservative on purpose. A helper takes the same seam or the
//! next tree, never the block a player strikes or stands on, never what a player built or put
//! down (see `manners`), and leaves a player's spoils alone until they are done with them.
use super::brain::{Aid, BUSY_FOR, LIGHT_R};
use super::db::{TileId, Tool, item, item_def, tile, tile_def};
use super::game::Game;
use super::kin::{Mark, MarkEntry, Role, Task, Trait};
use super::manners::{kin_data, wild};
use super::path::{self, P};
use glam::Vec2;

/// Seconds a player's own spoils are left for them while they are near. After that the Kin
/// carry them to the Stores, where the player can still craft with them: longer only starves
/// the Stores (it slowed the bot's forge by a minute on seed 21).
pub const SPOILS_FOR: f32 = 40.0;
/// How near a player has to be for their spoils to count as theirs.
pub const SPOILS_R: f32 = 12.0;

impl Game {
    /// The nearest player within `r` tiles of a tile, if any.
    fn player_near(&self, from: P, r: i32) -> Option<P> {
        self.players()
            .into_iter()
            .map(|c| (c.x.floor() as i32, c.y.floor() as i32))
            .filter(|p| (p.0 - from.0).abs() <= r && (p.1 - from.1).abs() <= r)
            .min_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs())
    }
    fn aiding(&self, a: Aid) -> usize {
        self.kin.iter().filter(|k| k.gear.aid == a).count()
    }
    /// A creature at a player's throat.
    pub(super) fn player_threatened(&self, at: Vec2) -> bool {
        self.mobs.iter().any(|m| super::threat::hostile(m) && m.body.center().distance(at) < 7.0)
    }
    fn go_to_player(&mut self, i: usize, from: P, me: P, aid: Aid, line: &str) -> bool {
        let spots = self.work_spots();
        let w = &self.world;
        let r = self.way(from, me, 3000, |q| {
            (q.0 - me.0).abs() <= 2
                && (q.1 - me.1).abs() <= 2
                && q != me
                && !spots.contains(&q)
                && path::stands(w, q.0, q.1, true)
        });
        let Some(r) = r else { return false };
        let k = &mut self.kin[i];
        k.think(line);
        k.go(r, Task::Walk);
        k.gear.aid = aid;
        true
    }

    /// A player in trouble comes first: a hand in a fight, food when hurt.
    pub(super) fn aid_player(&mut self, i: usize, from: P) -> bool {
        let k = &self.kin[i];
        if k.gear.aid != Aid::None || k.downed > 0.0 {
            return false;
        }
        let brave = !k.has(Trait::Timid) && k.hp > k.max_hp() * 0.5;
        let r = kin_data().help_range * 2;
        let Some(me) = self.player_near(from, r) else { return false };
        let at = super::game::tile_center(me.0, me.1);
        if brave && self.aiding(Aid::Defend) < 3 && self.player_threatened(at) {
            return self.go_to_player(i, from, me, Aid::Defend, "Hold on, I'm coming!");
        }
        // Food goes to whoever is hurt, the first Lantern or a guest alike.
        let hurt = self.persons().into_iter().any(|w| {
            let (p, max) = self.person(w);
            p.body.tile() == me && p.hp < max * 0.5
        });
        if hurt
            && self.aiding(Aid::Feed) == 0
            && let Some((it, _)) = self.best_food()
            && self.go_to_player(i, from, me, Aid::Feed, "You look hurt. Food's coming.")
        {
            let n = self.stores.take(it, 2);
            self.kin[i].pocket(it, n);
            return true;
        }
        false
    }

    /// Hands over the food a Kin brought to whoever is nearest, if anyone is in reach.
    pub(super) fn hand_food(&mut self, i: usize) {
        let Some(who) = self.person_near(self.kin[i].body.pos, 3.5) else { return };
        let carry = std::mem::take(&mut self.kin[i].carry);
        let mut gave = false;
        for s in carry {
            let food = matches!(item_def(s.id).kind, super::db::ItemKind::Food { .. });
            let bag = match who {
                None => &mut self.player.bag,
                Some(g) => &mut self.ext.guests[g].player.bag,
            };
            let left = if food { bag.add(s.id, s.n) } else { s.n };
            gave |= left < s.n;
            if left > 0 {
                self.kin[i].pocket(s.id, left);
            }
        }
        if gave {
            self.kin[i].think("Here. Eat something.");
            let at = self.kin[i].body.center();
            self.fx_at(super::game::Sfx::Pickup, at);
        }
    }

    /// Works beside a player at work nearby: the same seam or face, the next tree, a torch in
    /// their dark. At most a couple of helpers per player; the rest keep the colony going.
    pub(super) fn help_player(&mut self, i: usize, from: P) -> bool {
        if self.kin[i].role == Role::Guard {
            return false;
        }
        let range = kin_data().help_range;
        let tick = self.tick;
        let site = self
            .ext
            .brain
            .strikes
            .iter()
            .filter(|s| tick < s.2 + BUSY_FOR)
            .filter(|s| (s.0.0 - from.0).abs() <= range && (s.0.1 - from.1).abs() <= range)
            .max_by_key(|s| s.2)
            .copied();
        let Some((at, t, _)) = site else { return false };
        let Some(me) = self.player_near(at, 5) else { return false };
        let helping = self
            .kin
            .iter()
            .filter(|k| {
                k.gear.aid == Aid::Work
                    && k.route.last().is_some_and(|g| (g.0 - at.0).abs() + (g.1 - at.1).abs() < 14)
            })
            .count();
        if helping >= kin_data().helpers {
            return false;
        }
        self.survey();
        let d = tile_def(t);
        let started = if d.choppable {
            self.help_chop(i, from, at)
        } else if wild(t) {
            self.help_mine(i, from, at, t)
        } else {
            false
        };
        let started = started || self.help_light(i, from, me);
        if started {
            self.kin[i].gear.aid = Aid::Work;
        }
        started
    }

    /// With nothing to do at home, a free Kin or two go along with a player who is out, the
    /// first Lantern or a guest, to be at hand for the next seam, tree or dark corner.
    pub(super) fn keep_company(&mut self, i: usize, from: P) -> bool {
        if self.kin[i].role == Role::Guard || self.aiding(Aid::Company) >= kin_data().helpers {
            return false;
        }
        let r = kin_data().help_range * 2;
        let (hx, hy) = self.world.hearth;
        let out = |me: &P| {
            let away = (me.0 - hx).abs() > 14 || (me.1 - hy).abs() > 6;
            let far = (me.0 - from.0).abs() > r || (me.1 - from.1).abs() > r;
            let close = (me.0 - from.0).abs() <= 6 && (me.1 - from.1).abs() <= 4;
            away && !far && !close
        };
        let mut people: Vec<P> = self.persons().into_iter().map(|w| self.person(w).0.body.tile()).collect();
        people.retain(out);
        people.sort_by_key(|me| (me.0 - from.0).abs() + (me.1 - from.1).abs());
        let Some(me) = people.first().copied() else { return false };
        self.go_to_player(i, from, me, Aid::Company, "I'll come along.")
    }

    /// The same stuff as the player is mining, a few tiles off: ore anywhere it shows, plain
    /// rock and earth only from the side of a passage, so no floor or step is taken away.
    fn help_mine(&mut self, i: usize, from: P, at: P, t: TileId) -> bool {
        let d = tile_def(t);
        if !d.power(self.kin_tool(i, d.tool)).1 {
            self.want_tool(d.tool, d.tier);
            self.kin[i].think(format!("Need {}.", d.tool.label()));
            return false;
        }
        let same = |u: TileId| u == t || !d.ore && wild(u) && tile_def(u).item == d.item;
        let w = &self.world;
        let players = self.players();
        let clear = |p: P| {
            players
                .iter()
                .all(|c| (c.x - p.0 as f32 - 0.5).abs() > 2.0 || (c.y - p.1 as f32 - 0.5).abs() > 2.0)
        };
        let mut c: Vec<P> = (at.1 - 4..=at.1 + 4)
            .flat_map(|y| (at.0 - 6..=at.0 + 6).map(move |x| (x, y)))
            .filter(|p| *p != at && same(w.get(p.0, p.1)) && clear(*p))
            .filter(|p| if d.ore { self.exposed(p.0, p.1) } else { self.face(p.0, p.1) })
            .filter(|p| !self.taken(i, *p) && !self.skipped(*p) && self.may_dig(*p, None, false).is_ok())
            .collect();
        c.sort_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        for p in c.into_iter().take(3) {
            match self.route_beside(from, p, 3000) {
                Some(r) => {
                    self.kin[i].think("I'll take this side.");
                    self.kin[i].go(r, Task::Dig(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    /// Rock that can be taken from the side of a passage: open beside it, firm beneath it, and
    /// the open side has a floor, so the passage only grows wider.
    pub(super) fn face(&self, x: i32, y: i32) -> bool {
        let w = &self.world;
        w.solid(x, y + 1)
            && tile_def(w.get(x, y)).loose == super::db::Loose::No
            && [-1, 1].iter().any(|s| path::open(w, x + s, y) && path::floor(w, x + s, y))
    }

    fn help_chop(&mut self, i: usize, from: P, at: P) -> bool {
        if !self.has_tool(i, Tool::Axe, 0) {
            self.want_tool(Tool::Axe, 0);
            self.kin[i].think("Need an axe.");
            return false;
        }
        let mut trees: Vec<P> = self
            .ext
            .brain
            .trees
            .iter()
            .copied()
            .filter(|p| (p.0 - at.0).abs() <= 14 && p.0 != at.0 && (p.1 - at.1).abs() <= 8)
            .collect();
        trees.sort_by_key(|p| (p.0 - from.0).abs() + (p.1 - from.1).abs());
        for p in trees.into_iter().take(3) {
            if self.world.get(p.0, p.1) != tile::TRUNK
                || self.taken(i, p)
                || self.skipped(p)
                || self.may_chop(p, false).is_err()
            {
                continue;
            }
            match self.route_beside(from, p, 3000) {
                Some(r) => {
                    self.kin[i].think("I'll get this one.");
                    self.kin[i].go(r, Task::Chop(p));
                    return true;
                }
                None => self.skip(p),
            }
        }
        false
    }

    /// A torch where a player works in the dark, so the way back stays lit.
    fn help_light(&mut self, i: usize, from: P, me: P) -> bool {
        if me.1 <= self.world.surface_at(me.0) + 2 || self.lit_still(me.0, me.1) {
            return false;
        }
        if self.stores.get(item::TORCH) == 0 {
            self.kin[i].think("Need a torch.");
            return false;
        }
        let lighting = self.marks.iter().any(|(p, m)| {
            m.mark == Mark::Build(item::TORCH)
                && (p.0 - me.0).abs() <= LIGHT_R
                && (p.1 - me.1).abs() <= LIGHT_R
        });
        if lighting {
            return false;
        }
        let spot = (me.1 - 2..=me.1 + 2)
            .flat_map(|y| (me.0 - 3..=me.0 + 3).map(move |x| (x, y)))
            .filter(|p| self.world.solid(p.0, p.1 + 1) && self.can_place(item::TORCH, p.0, p.1, false))
            .filter(|p| !self.tile_taken(*p) && !self.skipped(*p))
            .min_by_key(|p| (p.0 - me.0).abs() + (p.1 - me.1).abs());
        let Some(p) = spot else { return false };
        let Some(r) = self.route_beside(from, p, 3000) else {
            self.skip(p);
            return false;
        };
        let id = self.kin[i].id;
        self.marks.insert(p, MarkEntry { mark: Mark::Build(item::TORCH), by: id, retry: 0 });
        self.kin[i].think("Dark here. I'll light it.");
        self.kin[i].go(r, Task::Build(p));
        true
    }

    /// Is this drop a player's own, still to be picked up by them?
    pub(super) fn players_spoils(&self, at: Vec2, age: f32) -> bool {
        age < SPOILS_FOR && self.players().iter().any(|p| p.distance(at) < SPOILS_R)
    }
}
