//! Illness: six ailments, each with a cause that really happened, signs anyone can see, a course
//! over days, and care that works. The kinds are data (assets/data/ails.ron).
//!
//! The rule that keeps it fair: an ailment only gets worse than its own peak through neglect,
//! which means no rest, no food and no warmth. A colony with beds, a fire and something in the
//! pot hardly ever loses anyone; one that leaves a sick friend in the rain is told twice and has
//! most of a day after the last warning.
use super::body::DT;
use super::db::{BiomeId, ItemId, find_item, item, item_def};
use super::game::{DAY_SECS, Game, Sfx};
use super::kin::{Task, Trait};
use super::path::P;
use super::stage::Do;
use super::tales::{Tone, short};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Looks (seconds) in an hour of the day.
const HOUR: f32 = 25.0;
/// From here on it shows; from `BED` on they keep to their bed; at `GRAVE` it is serious.
pub const SHOWS: u8 = 15;
pub const BED: u8 = 45;
pub const GRAVE: u8 = 72;
/// Hours at the very worst before it kills.
const LAST: u8 = 22;
/// Days before the same ailment can come back.
const SAFE_FOR: u32 = 8;
/// Nobody falls ill before this day.
const GRACE: u32 = 2;
/// Days between two illnesses with a cause of their own, in a colony of five.
const SPACED: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Cause {
    Cold,
    Food,
    Spores,
    Wound,
    Hush,
    Worn,
}

/// One kind of ailment, from ails.ron.
#[derive(Debug, Deserialize)]
pub struct Ail {
    pub name: String,
    pub label: String,
    pub cause: Cause,
    pub hours: f32,
    pub peak: f32,
    pub neglect: f32,
    pub deadly: bool,
    pub catching: f32,
    pub signs: Vec<Do>,
    /// What else must hold where they are for it to take, as for scenes. Empty for any time.
    #[serde(default)]
    when: Vec<super::stage::When>,
    /// The colour it puts in someone's cheeks.
    pub tint: [u8; 3],
    cure: Vec<String>,
    #[serde(skip)]
    pub cures: Vec<ItemId>,
    pub text: String,
    pub first: Vec<String>,
    pub worse: Vec<String>,
    pub better: Vec<String>,
    pub died: String,
}

pub fn ails() -> &'static [Ail] {
    static A: OnceLock<Vec<Ail>> = OnceLock::new();
    A.get_or_init(|| {
        let mut v: Vec<Ail> = ron::from_str(include_str!("../../assets/data/ails.ron"))
            .unwrap_or_else(|e| panic!("ails.ron: {e}"));
        for a in &mut v {
            a.cures = a.cure.iter().map(|c| find_item(c)).collect();
        }
        v
    })
}

/// Someone's illness, as far as it has come.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ill {
    pub ail: u8,
    pub day: u32,
    /// Hours through its course, in quarters.
    pub age: u8,
    /// How bad it is, 0..=100.
    pub sev: u8,
    /// Quarter hours until another dose helps.
    pub dosed: u8,
    /// Hours spent at the very worst.
    pub last: u8,
    /// Warnings given: 1 grave, 2 dying.
    pub told: u8,
    /// Someone has cared for them.
    pub cared: bool,
}
impl Ill {
    pub fn def(&self) -> &'static Ail {
        &ails()[(self.ail as usize).min(ails().len() - 1)]
    }
    /// Plain words for how it goes.
    pub fn words(&self) -> &'static str {
        match self.sev {
            0..=19 => "nearly over",
            20..=44 => "up and about",
            45..=71 => "should be in bed",
            72..=94 => "gravely ill",
            _ => "dying without care",
        }
    }
}

impl Game {
    /// How ill someone is, 0..=100.
    pub fn illness(&self, id: u32) -> u8 {
        self.ext.life.own(id).and_then(|o| o.ill.as_ref()).map_or(0, |i| i.sev)
    }
    pub fn ill(&self, id: u32) -> Option<&Ill> {
        self.ext.life.own(id).and_then(|o| o.ill.as_ref())
    }

    /// Kin `i` falls ill with ailment `a`, unless they had it lately or too many are down already.
    pub fn sicken(&mut self, i: usize, a: usize) -> bool {
        let (id, day) = (self.kin[i].id, self.day);
        let sick = self.ext.life.own.iter().filter(|o| o.ill.is_some()).count();
        // At most a third at once: an illness is a worry, never the end of a colony.
        if day <= GRACE || sick * 3 >= self.kin.len().max(3) {
            return false;
        }
        let o = self.ext.life.own_mut(id);
        if o.ill.is_some() || o.had.iter().any(|h| h.0 as usize == a && day < h.1 + SAFE_FOR) {
            return false;
        }
        o.ill = Some(Ill { ail: a as u8, day, sev: 12, ..Ill::default() });
        self.ext.life.sick += 1;
        // One at a time: about every third day in a small colony, more often in a large one.
        let gap = SPACED * 8.0 / (self.kin.len() as f32 + 3.0);
        self.ext.life.well = self.tick + (gap * DAY_SECS / DT) as u64;
        let d = &ails()[a];
        let say = self.line(&d.first);
        let k = &mut self.kin[i];
        k.think(say);
        k.remember(day, format!("I came down with {}.", d.label.to_lowercase()));
        let name = short(&self.kin[i].name).to_string();
        self.toast(format!("{name} is unwell"), format!("{}. {}", d.label, d.text), d.tint);
        true
    }

    /// One of several lines, by life's own dice.
    pub(super) fn line(&mut self, v: &[String]) -> String {
        let n = self.ext.life.dice().index(v.len());
        v.get(n).cloned().unwrap_or_default()
    }

    /// Warm where Kin `i` is: a room of any kind, or by a fire.
    fn snug(&self, i: usize) -> bool {
        let t = self.kin[i].tile();
        self.ext.rooms.at(t).is_some() || self.at_home(i, t)
    }

    /// One look at Kin `i`: causes gather or fade, and an illness takes its course.
    pub(super) fn ail(&mut self, i: usize) {
        let k = &self.kin[i];
        let (id, at, hp) = (k.id, k.tile(), k.hp / k.max_hp());
        let snug = self.snug(i);
        let biome = self.world.biome_at(at.0, at.1);
        let air = self.comfort(at, k.body.wet, k.gear.garb.is_some());
        let muted = k.muted > 0.0;
        let tough = self.build_of(k).constitution.max(0.6);
        let mut dice = self.ext.life.dice.unwrap_or_default();
        let o = self.ext.life.own_mut(id);
        let chill = if snug { -1.2 } else { -0.25 } + air.cold;
        dice.nudge(&mut o.chill, chill, 100);
        dice.nudge(&mut o.spores, if biome == BiomeId::Glowmoss { 0.22 } else { -0.2 }, 100);
        // A rescue leaves a wound that wants seeing to: rest at home closes it.
        if o.fell {
            o.fell = false;
            o.sore = o.sore.max(48);
        }
        let sore = if hp < 0.45 { 0.4 } else { -0.15 } + if snug { -0.35 } else { 0.0 };
        dice.nudge(&mut o.sore, sore, 100);
        let risk = |v: u8, from: f32| ((f32::from(v) - from) / (100.0 - from)).max(0.0);
        let odds = [
            risk(o.chill, 62.0) * 0.006,
            0.0,
            risk(o.spores, 40.0) * 0.006,
            risk(o.sore, 38.0) * 0.012,
            if muted { 0.0012 } else { 0.0 },
            risk(o.owed, 65.0) * 0.008,
        ];
        let ill = o.ill;
        let struck = odds.iter().position(|p| dice.chance(p / (tough * tough)));
        self.ext.life.dice = Some(dice);
        match ill {
            Some(ill) => self.course(i, ill, snug, tough),
            None => {
                if self.tick >= self.ext.life.well
                    && let Some(c) = struck
                    && let Some(a) = ails()
                        .iter()
                        .position(|a| a.cause as usize == c && a.when.iter().all(|w| self.fits(i, w)))
                {
                    self.sicken(i, a);
                }
            }
        }
    }

    /// An illness goes on for one look. Untended it climbs, tended it runs its course.
    fn course(&mut self, i: usize, mut ill: Ill, snug: bool, tough: f32) {
        let d = ill.def();
        let k = &self.kin[i];
        let (id, day) = (k.id, self.day);
        let still = k.asleep || matches!(k.task, Task::Rest | Task::Sleep | Task::Idle) && k.arrived();
        let hungry = k.food < 20.0;
        let lack = f32::from(u8::from(!snug)) * 0.35
            + f32::from(u8::from(!still)) * if k.follow { 0.4 } else { 0.25 }
            + f32::from(u8::from(hungry)) * 0.4;
        let mut dice = self.ext.life.dice.unwrap_or_default();
        // Its own course: up to the peak in the first third, down again after. Neglect holds it
        // near the peak, rest hurries it along.
        let through = f32::from(ill.age) / 4.0 / d.hours;
        let own = if through < 0.35 { through / 0.35 } else { (1.0 - through) / 0.65 }.clamp(0.0, 1.0);
        let own = d.peak * own / tough.clamp(0.8, 1.25);
        let sev = f32::from(ill.sev);
        let ageing = if lack > 0.55 && through > 0.4 { 0.15 } else { 1.0 + if still { 0.35 } else { 0.0 } };
        dice.nudge(&mut ill.age, ageing * 4.0 / HOUR, 250);
        dice.nudge(&mut ill.dosed, -4.0 / HOUR, 255);
        let mut by = (own - sev).clamp(-5.0, 6.0) / HOUR;
        if lack > 0.55 {
            by = by.max(0.0) + d.neglect * lack / tough / HOUR;
        } else if sev > d.peak {
            by = -6.0 / HOUR;
        }
        dice.nudge(&mut ill.sev, by, if d.deadly { 100 } else { 70 });
        // A turn for the better or the worse, now and then.
        let turn = dice.chance(1.0 / (HOUR * 7.0));
        let up = turn && dice.chance(if lack > 0.3 { 0.6 } else { 0.35 });
        if turn {
            dice.nudge(&mut ill.sev, if up { 8.0 } else { -9.0 }, if d.deadly { 96 } else { 70 });
        }
        if ill.sev >= 96 && dice.chance(1.0 / HOUR) {
            ill.last += 1;
        } else if ill.sev < 80 {
            ill.last = 0;
        }
        self.ext.life.dice = Some(dice);
        if turn {
            let say = self.line(if up { &d.worse } else { &d.better });
            self.kin[i].think(say);
        }
        let name = short(&self.kin[i].name).to_string();
        if ill.sev >= GRAVE && ill.told == 0 {
            ill.told = 1;
            let want = item_def(d.cures[0]).label.to_lowercase();
            self.toast(
                format!("{name} is gravely ill"),
                format!("They need a bed, a warm room and care. Bring {want}."),
                [255, 150, 110],
            );
        } else if ill.sev >= 95 && ill.told == 1 {
            ill.told = 2;
            self.toast(
                format!("{name} may not last the day"),
                "Get them home, feed them and stay near. There is still time.",
                [255, 110, 100],
            );
            self.fx_at(Sfx::Whisper, self.kin[i].body.center());
        }
        if ill.last >= LAST {
            self.ext.life.lost += 1;
            self.kin[i].remember(day, d.died.trim_end_matches('.').to_string());
            self.ext.life.own_mut(id).ill = None;
            self.kin[i].downed = f32::MIN_POSITIVE;
            self.kin[i].hp = 0.0;
            self.ext.life.own_mut(id).dying = true;
            return;
        }
        if ill.sev == 0 && ill.age > 12 || through >= 1.0 && ill.sev < SHOWS {
            self.mend(i, ill);
            return;
        }
        self.ext.life.own_mut(id).ill = Some(ill);
        self.pass_on(i, d);
    }

    /// Well again.
    fn mend(&mut self, i: usize, ill: Ill) {
        let (id, day) = (self.kin[i].id, self.day);
        let o = self.ext.life.own_mut(id);
        o.ill = None;
        o.had.retain(|h| h.0 != ill.ail);
        o.had.push((ill.ail, day));
        // What did not kill them leaves them a little harder to knock down.
        o.trained[2] = o.trained[2].saturating_add(6).min(200);
        (o.chill, o.sore, o.owed, o.spores) = (0, 0, o.owed / 2, 0);
        self.ext.life.mended += 1;
        let say = self.line(&ill.def().better);
        let k = &mut self.kin[i];
        k.think(say);
        k.spirits = (k.spirits + 14.0).min(100.0);
        k.remember(day, format!("Over {} at last.", ill.def().label.to_lowercase()));
        if ill.told > 0 {
            let line = format!("{} pulled through {}.", short(&k.name), ill.def().label.to_lowercase());
            self.chronicle.push((day, line, Tone::Home));
        }
    }

    /// Some ailments pass to whoever is close by.
    fn pass_on(&mut self, i: usize, d: &Ail) {
        if d.catching <= 0.0 || !self.ext.life.dice().chance(d.catching / HOUR) {
            return;
        }
        let at = self.kin[i].body.pos;
        let near = (0..self.kin.len())
            .find(|j| *j != i && self.kin[*j].downed <= 0.0 && self.kin[*j].body.pos.distance(at) < 3.0);
        if let (Some(j), Some(a)) = (near, ails().iter().position(|a| a.name == d.name)) {
            self.sicken(j, a);
        }
    }

    /// Those steered by a player shake an illness off by being up and about: it shows, but it is
    /// never a chore for whoever holds the Lantern.
    pub(super) fn steered_mend(&mut self) {
        let ids: Vec<u32> = self
            .ext
            .me
            .iter()
            .chain(self.ext.guests.iter().filter_map(|g| g.me.as_ref()))
            .map(|k| k.id)
            .collect();
        for id in ids {
            let mut dice = self.ext.life.dice.unwrap_or_default();
            if let Some(o) = self.ext.life.own.iter_mut().find(|o| o.id == id)
                && let Some(ill) = &mut o.ill
            {
                dice.nudge(&mut ill.sev, -0.25, 60);
                if ill.sev == 0 {
                    o.ill = None;
                }
            }
            self.ext.life.dice = Some(dice);
        }
    }

    /// What was eaten can disagree with someone.
    pub(super) fn ate(&mut self, i: usize, it: ItemId) {
        let odds = match it {
            item::RAW_MEAT => 0.10,
            item::MUSHROOM => 0.035,
            item::DEEPFISH | item::MUDCAT | item::TROUT => 0.03,
            item::GLOWCAP => 0.012,
            _ => 0.0,
        };
        if odds > 0.0
            && self.tick >= self.ext.life.well
            && self.ext.life.dice().chance(odds)
            && let Some(a) = ails().iter().position(|a| a.cause == Cause::Food)
        {
            self.sicken(i, a);
        }
        self.after_meal(i, it);
    }

    /// Too ill to work: home and to bed. Those told to follow keep up as best they can.
    pub(super) fn sick_bed(&mut self, i: usize, from: P) -> bool {
        let Some(ill) = self.ill(self.kin[i].id).copied() else { return false };
        // Lack of sleep is mended by sleep, and nobody ill stands watch. The rest work on until it
        // gets bad.
        let k = &self.kin[i];
        let soon = ill.def().cause == Cause::Worn || k.role == super::kin::Role::Guard;
        if ill.sev < if soon { SHOWS } else { BED } || k.follow {
            return false;
        }
        let say = self.line(&ill.def().worse);
        if self.kin[i].rest < 90.0 && self.kin[i].bed.is_some() && self.go_to_bed(i, from) {
            self.kin[i].think(say);
            return true;
        }
        self.walk_home(i, from, Task::Rest, &say)
    }

    /// Someone who wants looking after and whom nobody is on the way to.
    fn patient(&self, i: usize, from: P) -> Option<usize> {
        let near = |j: &usize| {
            let t = self.kin[*j].tile();
            (t.0 - from.0).abs() + (t.1 - from.1).abs()
        };
        (0..self.kin.len())
            .filter(|j| *j != i && self.kin[*j].downed <= 0.0 && near(j) < 90)
            .filter(|j| self.ill(self.kin[*j].id).is_some_and(|q| q.sev >= 25 && q.dosed == 0))
            .filter(|j| !self.kin.iter().any(|k| k.task == Task::Help(self.kin[*j].id)))
            .min_by_key(near)
    }

    /// Takes a sick friend something warm. Kind ones and friends go first, anyone goes when it is
    /// serious.
    pub(super) fn tend(&mut self, i: usize, from: P) -> bool {
        let Some(j) = self.patient(i, from) else { return false };
        let (k, o) = (&self.kin[i], &self.kin[j]);
        let sev = self.illness(o.id);
        let close = k.has(Trait::Kindhearted) || k.bond(o.id) >= 20;
        if self.illness(k.id) >= SHOWS
            || !close && sev < BED
            || k.role == super::kin::Role::Guard && sev < GRAVE
        {
            return false;
        }
        let (id, t, name) = (o.id, o.tile(), short(&o.name).to_string());
        let Some(r) = self.way(from, t, 4000, |p| (p.0 - t.0).abs() <= 1 && p.1 == t.1) else {
            return false;
        };
        self.kin[i].think(format!("Something warm for {name}."));
        self.kin[i].go(r, Task::Help(id));
        true
    }

    /// Kin `i` has reached a patient: a dose if the Stores have one, company if not.
    pub(super) fn nursed(&mut self, i: usize, id: u32) {
        let Some(j) = self.kin.iter().position(|k| k.id == id) else { return };
        let Some(ill) = self.ill(id).copied() else { return };
        let dose = ill.def().cures.iter().copied().find(|c| self.stores.get(*c) > 0);
        if let Some(c) = dose {
            self.stores.take(c, 1);
        }
        let (day, helper) = (self.day, short(&self.kin[i].name).to_string());
        let hid = self.kin[i].id;
        self.dose(id, if dose.is_some() { 16.0 } else { 6.0 });
        self.ext.life.own_mut(hid).deeds.nursed += 1;
        self.kin[i].add_bond(id, 8);
        let now = self.kin[j].add_bond(hid, 12);
        self.tie(j, i, now);
        let k = &mut self.kin[j];
        k.spirits = (k.spirits + 8.0).min(100.0);
        k.food = (k.food + if dose.is_some() { 20.0 } else { 0.0 }).min(100.0);
        if !ill.cared {
            k.remember(day, format!("{helper} sat with me when I was ill."));
        }
        self.play_with("nurse", &[hid, id]);
    }

    /// Care given: it eases by `by`, and the worst is further off.
    pub(super) fn dose(&mut self, id: u32, by: f32) {
        if let Some(ill) = &mut self.ext.life.own_mut(id).ill {
            ill.sev = (f32::from(ill.sev) - by).max(0.0) as u8;
            ill.age = ill.age.saturating_add(by as u8 / 2);
            ill.dosed = 24;
            ill.last = 0;
            ill.cared = true;
        }
    }

    /// Whether what is in hand would help this person now.
    pub fn helps(&self, id: u32, it: ItemId) -> bool {
        self.ill(id).is_some_and(|q| q.dosed == 0 && q.def().cures.contains(&it))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    /// Someone ill, and a week of looks with the given care. Returns the worst it got and
    /// whether they lived, and hours until the end.
    fn week(ail: &str, seed: u64, cared: bool) -> (u8, bool, f32) {
        let mut g = Game::new(seed);
        g.day = 5;
        g.step(&Input::default());
        g.kin[0].traits = [Trait::Tidy, Trait::Cheerful];
        let a = ails().iter().position(|a| a.name == ail).expect("an ailment");
        assert!(g.sicken(0, a));
        let id = g.kin[0].id;
        let mut worst = 0;
        for s in 0..(HOUR * 24.0 * 7.0) as u32 {
            let k = &mut g.kin[0];
            k.route.clear();
            k.task = if cared { Task::Rest } else { Task::Dig((0, 0)) };
            k.food = if cared { 80.0 } else { 5.0 };
            if !cared {
                k.body.pos.x = g.world.hearth.0 as f32 + 60.0;
            }
            let Some(ill) = g.ill(id).copied() else { return (worst, true, s as f32 / HOUR) };
            worst = worst.max(ill.sev);
            g.ail(0);
            if g.kin[0].downed > 0.0 {
                return (worst, false, s as f32 / HOUR);
            }
        }
        (worst, true, 168.0)
    }

    #[test]
    fn care_saves_and_only_long_neglect_kills() {
        for a in ails() {
            let mut worst = 0;
            let mut long = 0.0f32;
            for seed in 0..12 {
                let (w, lived, hours) = week(&a.name, seed, true);
                assert!(lived, "{} killed someone in a warm bed", a.name);
                worst = worst.max(w);
                long = long.max(hours);
            }
            let left: Vec<(u8, bool, f32)> = (0..12).map(|s| week(&a.name, s, false)).collect();
            let dead = left.iter().filter(|l| !l.1).count();
            let soonest = left.iter().filter(|l| !l.1).map(|l| l.2).fold(999.0f32, f32::min);
            println!(
                "{}: tended, at worst {worst} and over in {long:.0} h; left alone, {dead} of 12 died, the soonest after {soonest:.0} h",
                a.name
            );
            assert!(long < 72.0, "{} drags on: {long} h", a.name);
            assert_eq!(dead > 0, a.deadly, "{}: {dead} died", a.name);
            // Never without most of two days to do something about it.
            assert!(soonest > 34.0, "{} kills in {soonest} h", a.name);
        }
    }

    #[test]
    fn a_warning_always_comes_first() {
        let mut g = Game::new(2);
        g.day = 5;
        g.step(&Input::default());
        g.fx.clear();
        let id = g.kin[0].id;
        assert!(g.sicken(0, 0));
        let mut told = vec![];
        for _ in 0..20_000 {
            let k = &mut g.kin[0];
            (k.task, k.food) = (Task::Dig((0, 0)), 0.0);
            k.route.clear();
            k.body.pos.x = g.world.hearth.0 as f32 + 60.0;
            g.ail(0);
            for f in std::mem::take(&mut g.fx) {
                if let crate::sim::game::Fx::Toast { title, .. } = f {
                    told.push(title);
                }
            }
            if g.kin[0].downed > 0.0 {
                break;
            }
        }
        assert!(g.ill(id).is_none(), "it ended");
        assert!(
            told.iter().any(|t| t.contains("gravely")) && told.iter().any(|t| t.contains("may not")),
            "{told:?}"
        );
    }
}
