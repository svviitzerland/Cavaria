//! How much of each thing the colony wants in its Stores. One place answers for everybody: those
//! who gather and dig, the farm and the kitchen, the mines, the expeditions, the goals and the
//! Colony panel. The usual amounts are in `kin.ron`.
use super::db::{ItemId, ItemKind, Tool, item, item_def};
use super::feel::CLOTHES;
use super::game::Game;
use super::manners::kin_data;
use serde::Deserialize;

/// What the colony wants of one thing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Want {
    /// With less than this it is short, and somebody sees to it.
    pub line: u32,
    /// With this much even free hands leave it alone.
    pub full: u32,
}

/// The food the colony wants, in days for everyone.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Larder {
    /// With less, food comes before any other chore.
    pub hungry: f32,
    /// With this much, building and digging come before the harvest.
    pub enough: f32,
    /// With this much nobody picks or sows for the Stores.
    pub full: f32,
    /// With this much not even what would spoil is cooked.
    pub most: f32,
}

/// What a thing is good for, as far as the days ahead are concerned.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Good {
    Food,
    Fire,
    Fight,
    /// What warm clothes are made of.
    Cloth,
    Other,
}
impl Good {
    fn of(it: ItemId) -> Good {
        match it {
            item::WOOD | item::COAL | item::TORCH => Good::Fire,
            item::ARROW => Good::Fight,
            item::FIBER => Good::Cloth,
            _ if matches!(item_def(it).kind, ItemKind::Food { .. }) => Good::Food,
            _ => Good::Other,
        }
    }
}

impl Game {
    /// How much of a thing the colony wants: its line in `kin.ron`, more for a big crew and when
    /// the days ahead ask for it. Nothing of what nobody here could win or use. Of warm things
    /// one for everybody without, once their season comes near.
    pub fn want(&self, it: ItemId) -> Want {
        if let Some(n) = CLOTHES.iter().position(|c| *c == it) {
            let line = self.without(n);
            return Want { line, full: line };
        }
        let data = kin_data();
        let Some(s) = data.stock.iter().find(|s| s.item == it) else { return Want::default() };
        let idle = it == item::ARROW && !self.anyone_shoots();
        if idle || s.tier > 1 && self.best_owned(Tool::Pick).is_none_or(|t| t < s.tier) {
            return Want::default();
        }
        let crew = 1.0 + (self.kin.len() as f32 / data.crew - 1.0).max(0.0) * 0.5;
        let line = self.ahead(Good::of(it), s.n as f32 * crew).round() as u32;
        Want { line, full: line * data.plenty }
    }

    /// How much food the colony wants. It is counted in days for everyone, so it grows with the
    /// crew by itself.
    pub fn food_want(&self) -> Larder {
        let (l, more) = (kin_data().larder, |days: f32| self.ahead(Good::Food, days));
        Larder { hungry: l.hungry, enough: more(l.enough), full: more(l.full), most: more(l.most) }
    }

    /// A usual amount and what the days ahead ask for on top of it. The one place for whatever is
    /// coming: a raid or a Hush Tide later today takes twice the arrows. Every day ahead on which
    /// nothing grows takes a day's food, and some more wood, coal and torches (ready.rs). Clothes
    /// that are still to be sewn take their fibre.
    fn ahead(&self, good: Good, usual: f32) -> f32 {
        match good {
            Good::Fight if self.trouble_due() => usual * 2.0,
            Good::Food => usual + self.lean_days(),
            Good::Fire => usual * (1.0 + kin_data().winter.fire * self.lean_days()),
            Good::Cloth => usual + self.to_sew() as f32,
            _ => usual,
        }
    }

    /// Is there less of it than the colony wants?
    pub fn short_of(&self, it: ItemId) -> bool {
        self.stores.get(it) < self.want(it).line
    }

    /// Everything the Stores are short of and how much is missing, the emptiest line first.
    pub fn lacking(&self) -> Vec<(ItemId, u32)> {
        let mut v: Vec<(u32, ItemId, u32)> = kin_data()
            .stock
            .iter()
            .map(|s| s.item)
            .chain(CLOTHES)
            .map(|it| (it, self.stores.get(it), self.want(it).line))
            .filter(|(_, have, line)| have < line)
            .map(|(it, have, line)| (have * 100 / line, it, line - have))
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| (x.1, x.2)).collect()
    }

    /// Raw things there is still room for, the emptiest line first: what free hands gather.
    pub(super) fn room_for(&self) -> Vec<ItemId> {
        let raw = [
            item::WOOD,
            item::FIBER,
            item::STONE,
            item::COAL,
            item::CLAY,
            item::COPPER_ORE,
            item::SILVER_ORE,
        ];
        let mut v: Vec<(u32, ItemId)> = raw
            .into_iter()
            .map(|it| (self.stores.get(it), self.want(it), it))
            .filter(|(have, want, _)| *have < want.full)
            .map(|(have, want, it)| (have * 100 / want.line.max(1), it))
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }

    /// Does anything here shoot arrows: a Bolt Post, or a Kin with a bow?
    fn anyone_shoots(&self) -> bool {
        let bow = |it: ItemId| matches!(item_def(it).kind, ItemKind::Bow { .. });
        !self.ext.turrets.is_empty() || self.kin.iter().any(|k| k.gear.weapon.is_some_and(bow))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colony_wants_what_it_can_use_and_more_when_it_is_big() {
        let mut g = Game::new(3);
        let data = kin_data();
        let usual = |it: ItemId| data.stock.iter().find(|s| s.item == it).unwrap().n;
        let wood = usual(item::WOOD);
        assert_eq!(g.want(item::WOOD), Want { line: wood, full: wood * data.plenty });
        let at = g.kin[0].body.pos;
        while (g.kin.len() as f32) < data.crew * 2.0 {
            g.spawn_kin(at);
        }
        assert_eq!(g.want(item::WOOD).line, wood * 3 / 2);
        g.kin.truncate(3);
        // An ore once somebody has the pick for it, arrows once somebody shoots.
        assert_eq!(g.want(item::SILVER_ORE), Want::default());
        g.stores.add(item::PICK_COPPER, 1);
        assert_eq!(g.want(item::SILVER_ORE).line, usual(item::SILVER_ORE));
        assert_eq!(g.want(item::ARROW), Want::default());
        g.kin[0].gear.weapon = Some(item::BOW_WOOD);
        let arrows = g.want(item::ARROW).line;
        assert_eq!(arrows, usual(item::ARROW));
        // The days ahead have their say in the same place.
        g.ext.next_raid = g.day;
        g.time = 0.1;
        assert_eq!(g.want(item::ARROW).line, arrows * 2);
        // What nobody keeps count of is not wanted.
        assert_eq!(g.want(item::BED), Want::default());
    }

    /// Those who gather, the panel and the goals all look at the same numbers.
    #[test]
    fn what_is_shortest_comes_first() {
        let mut g = Game::new(3);
        // Among them the coats, for this colony begins in the snow.
        for it in kin_data().stock.iter().map(|s| s.item).chain(CLOTHES) {
            g.stores.add(it, g.want(it).full);
        }
        assert!(g.lacking().is_empty() && g.room_for().is_empty(), "{:?} {:?}", g.lacking(), g.room_for());
        for (it, left) in [(item::STONE, 60), (item::COAL, 10)] {
            let have = g.stores.get(it);
            g.stores.take(it, have - left);
        }
        let lines = [item::COAL, item::STONE].map(|it| (it, g.want(it).line - g.stores.get(it)));
        assert_eq!(g.lacking(), lines);
        assert_eq!(g.room_for(), [item::COAL, item::STONE]);
        assert!(g.short_of(item::COAL) && !g.short_of(item::WOOD));
        for turn in 0..6 {
            assert_eq!(g.wanted_goods(turn), item::COAL);
        }
    }
}
