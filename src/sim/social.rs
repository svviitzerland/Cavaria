//! How the Kin get on: grudges over things that really happened, the quarrels they lead to and
//! the making up after.
//!
//! What keeps it from spiralling: a grudge costs the two of them one quarrel's worth of temper
//! and no more, there are never more than a few at once, every one cools by itself, and most end
//! in a scene of making up that leaves the two better friends than before.
use super::db::{ItemId, ItemKind, item_def};
use super::game::Game;
use super::kin::Trait;
use super::tales::{Tale, short};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// One reason to fall out, from social.ron.
#[derive(Debug, Deserialize)]
pub struct Why {
    pub name: String,
    pub heat: u8,
    pub told: String,
    pub say: Vec<String>,
    pub reply: Vec<String>,
}
pub fn whys() -> &'static [Why] {
    static W: OnceLock<Vec<Why>> = OnceLock::new();
    W.get_or_init(|| {
        ron::from_str(include_str!("../../assets/data/social.ron"))
            .unwrap_or_else(|e| panic!("social.ron: {e}"))
    })
}

/// `a` has something against `b`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Grudge {
    pub a: u32,
    pub b: u32,
    pub why: u8,
    /// What it was about, for causes that name a thing.
    pub it: ItemId,
    pub day: u32,
    pub heat: u8,
    /// They have had it out, and now they are not speaking.
    pub sulk: bool,
}
impl Grudge {
    pub fn between(&self, a: u32, b: u32) -> bool {
        self.a == a && self.b == b || self.a == b && self.b == a
    }
}

/// The least a grudge can push a bond to: an old feud goes further on its own, this never does.
const FLOOR: i32 = -28;

impl Game {
    /// Kin `a` takes something `b` did badly. Nothing happens if there is enough of that about.
    pub fn grudge(&mut self, a: u32, b: u32, why: &str, it: ItemId) -> bool {
        let live = &self.ext.life.grudges;
        let busy = |id| live.iter().any(|g| g.a == id || g.b == id);
        if a == b || busy(a) || busy(b) || live.len() > self.kin.len() / 6 {
            return false;
        }
        let Some(w) = whys().iter().position(|w| w.name == why) else { return false };
        let kind = self.kin.iter().any(|k| k.id == a && k.has(Trait::Kindhearted));
        let heat = whys()[w].heat / if kind { 2 } else { 1 };
        let day = self.day;
        self.ext.life.grudges.push(Grudge { a, b, why: w as u8, it, day, heat, sulk: false });
        true
    }

    /// The grudge between two people, if there is one.
    pub fn between(&self, a: u32, b: u32) -> Option<&Grudge> {
        self.ext.life.grudges.iter().find(|g| g.between(a, b))
    }
    /// The grudge someone is sulking over.
    pub fn sulking(&self, id: u32) -> Option<&Grudge> {
        self.ext.life.grudges.iter().find(|g| g.sulk && g.heat > 15 && (g.a == id || g.b == id))
    }

    /// Working beside a friend goes a little better, and beside someone you are not speaking to
    /// a little worse.
    pub(super) fn company(&self, i: usize) -> f32 {
        let me = &self.kin[i];
        let near = |id: u32| {
            self.kin.iter().any(|k| k.id == id && k.downed <= 0.0 && k.body.pos.distance(me.body.pos) < 5.0)
        };
        if self.sulking(me.id).is_some_and(|g| near(if g.a == me.id { g.b } else { g.a })) {
            return 0.88;
        }
        if me.ties.iter().any(|t| t.1 && near(t.0)) { 1.05 } else { 1.0 }
    }

    /// One look at Kin `i`: things others did that they would mind, and old grudges cooling.
    pub(super) fn notice(&mut self, i: usize) {
        let k = &self.kin[i];
        let (id, bed, at) = (k.id, k.bed, k.body.pos);
        let was = self.ext.life.own_mut(id).bed;
        if was != bed {
            self.ext.life.own_mut(id).bed = bed;
            // Lost to somebody, not to an axe.
            let thief = was.and_then(|b| self.kin.iter().find(|o| o.id != id && o.bed == Some(b)));
            if let Some(o) = thief.map(|o| o.id) {
                self.grudge(id, o, "bed", 0);
            }
        }
        // Someone ran while they lay there.
        if self.kin[i].downed > 0.0 && (self.tick / 60).is_multiple_of(5) {
            let ran = (0..self.kin.len())
                .find(|j| *j != i && self.fleeing(*j) && self.kin[*j].body.pos.distance(at) < 9.0)
                .map(|j| self.kin[j].id);
            if let Some(o) = ran {
                self.grudge(id, o, "left_behind", 0);
            }
        }
        // A night beside someone who cannot whisper even asleep.
        if self.kin[i].asleep && self.time > 0.9 && self.ext.life.dice().chance(0.0035) {
            let loud = self
                .kin
                .iter()
                .find(|o| o.id != id && o.asleep && o.has(Trait::Booming) && o.body.pos.distance(at) < 6.0)
                .map(|o| o.id);
            if let Some(o) = loud {
                self.grudge(id, o, "snoring", 0);
            }
        }
        // Muddy boots across a swept floor.
        if self.kin[i].has(Trait::Tidy)
            && self.ext.nature.weather.rain > 0.4
            && self.ext.rooms.at(self.kin[i].tile()).is_some()
            && self.ext.life.dice().chance(0.004)
        {
            let other = self
                .kin
                .iter()
                .find(|o| o.id != id && !o.asleep && !o.has(Trait::Tidy) && o.body.pos.distance(at) < 6.0)
                .map(|o| o.id);
            if let Some(o) = other {
                self.grudge(id, o, "mud", 0);
            }
        }
        // Everything cools: a day or two for most things.
        let mut dice = self.ext.life.dice.unwrap_or_default();
        for g in self.ext.life.grudges.iter_mut().filter(|g| g.a == id) {
            dice.nudge(&mut g.heat, -0.045, 100);
        }
        self.ext.life.dice = Some(dice);
        self.ext.life.grudges.retain(|g| g.heat > 0);
    }

    /// After a meal: the last of something good is noticed by whoever is hungry.
    pub(super) fn after_meal(&mut self, i: usize, it: ItemId) {
        let good = match item_def(it).kind {
            ItemKind::Food { nourish, .. } => nourish,
            _ => 0.0,
        };
        let (id, tick) = (self.kin[i].id, self.tick);
        self.ext.life.own_mut(id).fed = Some((tick, good));
        if good >= 4.0 && self.stores.get(it) == 0 {
            let at = self.kin[i].body.pos;
            let hungry = self
                .kin
                .iter()
                .filter(|o| o.id != id && o.downed <= 0.0 && o.food < 72.0)
                .min_by(|a, b| a.body.pos.distance(at).total_cmp(&b.body.pos.distance(at)))
                .map(|o| o.id);
            if let Some(o) = hungry {
                self.grudge(o, id, "last_bite", it);
            }
        }
    }

    /// They have had it out: tempers cost a little, once, and now they sulk.
    pub(super) fn fell_out(&mut self, a: u32, b: u32) {
        let Some(g) = self.ext.life.grudges.iter_mut().find(|g| g.between(a, b)) else { return };
        let first = !g.sulk;
        g.sulk = true;
        g.heat = g.heat.saturating_sub(8).max(10);
        let (why, it) = (g.why as usize, g.it);
        if !first {
            return;
        }
        self.bond_both(a, b, -12);
        for id in [a, b] {
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                k.spirits = (k.spirits - 3.0).max(0.0);
            }
        }
        let told = whys()[why.min(whys().len() - 1)].told.replace("{it}", &item_def(it).label.to_lowercase());
        let name = |id: u32| self.kin.iter().find(|k| k.id == id).map(|k| k.name.clone()).unwrap_or_default();
        let (na, nb) = (name(a), name(b));
        self.tell(Tale::Quarrel, &na, short(&nb), &told, 0);
    }

    /// Peace, and a bit more than before.
    pub fn made_up(&mut self, a: u32, b: u32) {
        let before = self.ext.life.grudges.len();
        self.ext.life.grudges.retain(|g| !g.between(a, b));
        if self.ext.life.grudges.len() == before {
            return;
        }
        self.bond_both(a, b, 20);
        let day = self.day;
        let name = |g: &Game, id: u32| g.kin.iter().find(|k| k.id == id).map(|k| short(&k.name).to_string());
        for (id, other) in [(a, b), (b, a)] {
            let Some(o) = name(self, other) else { continue };
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                k.spirits = (k.spirits + 8.0).min(100.0);
                k.remember(day, format!("{o} and I are fine again."));
            }
        }
    }

    /// Moves how two people feel about each other, never below what a small row can do.
    pub(super) fn bond_both(&mut self, a: u32, b: u32, d: i32) {
        for (id, other) in [(a, b), (b, a)] {
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                let now = k.bond(other);
                let to = if d < 0 { (now + d).max(FLOOR.min(now)) } else { now + d };
                k.add_bond(other, to - now);
            }
        }
        let at = |id| self.kin.iter().position(|k| k.id == id);
        if d > 0
            && let (Some(i), Some(j)) = (at(a), at(b))
        {
            let now = self.kin[i].bond(b);
            self.tie(i, j, now);
        }
    }

    /// Two people having words, or sulking within sight of each other, near a player who could
    /// step in.
    pub fn to_settle(&self, at: glam::Vec2) -> Option<(u32, u32)> {
        self.ext.life.grudges.iter().filter(|g| g.heat > 10).find_map(|g| {
            let near = |id: u32| {
                self.kin
                    .iter()
                    .any(|k| k.id == id && !k.asleep && k.downed <= 0.0 && k.body.center().distance(at) < 4.5)
            };
            let row = self.on_stage(g.a) && self.on_stage(g.b);
            ((g.sulk || row) && near(g.a) && near(g.b)).then_some((g.a, g.b))
        })
    }

    /// E beside two who are not speaking: a word from a player settles it.
    pub(super) fn step_in(&mut self, me: glam::Vec2) -> bool {
        let Some((a, b)) = self.to_settle(me) else { return false };
        self.settle_row(a, b);
        true
    }

    /// The player steps in. It nearly always helps, and both remember who did.
    pub(super) fn settle_row(&mut self, a: u32, b: u32) {
        self.made_up(a, b);
        let who = short(&self.player.name).to_string();
        let day = self.day;
        for id in [a, b] {
            let o = self.ext.life.own_mut(id);
            o.fond = o.fond.saturating_add(8).min(100);
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                k.remember(day, format!("{who} talked sense into the pair of us."));
            }
        }
        self.cut_for(a);
        if !self.play_with("make_up", &[a, b]) {
            self.act(a, super::stage::Do::Nod, 1.2);
            self.act(b, super::stage::Do::Nod, 1.2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::item;
    use crate::sim::player::Input;

    #[test]
    fn a_row_has_a_cause_costs_once_and_ends() {
        let mut g = Game::new(6);
        g.step(&Input::default());
        let (a, b) = (g.kin[0].id, g.kin[1].id);
        (g.kin[0].bonds, g.kin[1].bonds) = (vec![], vec![]);
        (g.kin[0].food, g.kin[2].food) = (30.0, 90.0);
        // The last pie, eaten by somebody else.
        g.after_meal(1, item::PIE);
        let w = g.between(a, b).expect("somebody minds").clone();
        assert_eq!((whys()[w.why as usize].name.as_str(), w.it), ("last_bite", item::PIE));
        let spirits = g.kin[0].spirits;
        for _ in 0..5 {
            g.fell_out(a, b);
        }
        assert_eq!(g.kin[0].bond(b), -12, "it costs once");
        assert!(g.kin[0].spirits > spirits - 4.0);
        assert!(g.chronicle.iter().any(|c| c.1.contains("over the last berry pie")), "{:?}", g.chronicle);
        g.made_up(a, b);
        assert!(g.between(a, b).is_none() && g.kin[0].bond(b) == 8);
        // And one left to itself cools within two or three days.
        assert!(g.grudge(a, b, "left_behind", 0));
        let mut secs = 0;
        while g.between(a, b).is_some() {
            g.notice(0);
            secs += 1;
            assert!(secs < 600 * 4, "it never ends");
        }
        println!("the worst grudge is gone by itself after {:.1} days", secs as f32 / 600.0);
    }

    #[test]
    fn rows_never_pile_up() {
        let mut g = Game::new(6);
        for _ in 0..9 {
            let at = g.player.body.pos;
            g.spawn_kin(at);
        }
        let ids: Vec<u32> = g.kin.iter().map(|k| k.id).collect();
        for a in &ids {
            for b in &ids {
                g.grudge(*a, *b, "mud", 0);
            }
        }
        assert!(g.ext.life.grudges.len() <= 3, "{} rows at once", g.ext.life.grudges.len());
        // However often it happens, it does not push two people into a feud.
        for _ in 0..30 {
            g.bond_both(ids[0], ids[1], -12);
        }
        assert!(g.kin[0].bond(ids[1]) > -30);
    }
}
