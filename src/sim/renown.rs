//! Colony Renown: how the colony grows. Goals from `renown.ron` bring renown; each level of it
//! brings a newcomer who walks in when a bed is free in a real room, room for one more Kin, and
//! a perk the host chooses from three, so no two colonies grow alike.
//!
//! Perks and rooms are where the colony's strengths come from: `Boons` adds them up for the
//! rest of the game to read.
use super::db::{find_item, find_tile, item};
use super::game::{Fx, Game, Sfx, tile_center};
use super::path::{self, P};
use super::rooms::Kind;
use super::tales::{Tale, Tone};
use glam::vec2;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Boon {
    Dig,
    Might,
    Tough,
    Mend,
    Crops,
    Light,
    Luck,
    Stride,
    Thrift,
    Calm,
    Appetite,
    Craft,
    /// The fallen may get up on their own.
    Rise,
    /// Practice teaches more.
    Teach,
    /// Bigger pockets.
    Carry,
    /// A new day may show a place nobody has been to.
    Maps,
    /// A felled tree may leave a sapling.
    Regrow,
    /// The campfire bites harder and further.
    Fire,
    /// Newcomers arrive skilled, with something for the Stores.
    Welcome,
    /// Longer and larger expeditions.
    Trek,
    /// Some of what goes into a thing comes back.
    Scrap,
}
const BOONS: usize = 21;

/// Everything the colony is good at right now, from its perks. Read by the rest of the game.
#[derive(Clone, Copy, Default, Debug)]
pub struct Boons(pub [f32; BOONS]);
impl Boons {
    pub fn of(&self, b: Boon) -> f32 {
        self.0[b as usize]
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Test {
    Felled(u32),
    Placed(String),
    Crafted(String),
    Orders(u32),
    Marks(u32),
    Calls(u32),
    /// Rooms of any kind.
    Rooms(usize),
    Room(Kind),
    /// A room of at least this many stars.
    Stars(u8),
    /// Kin with a bed in a real room.
    Homes(usize),
    /// A Bedroom at least this many fathoms down.
    Outpost(i32),
    Depth(i32),
    Food(u32),
    Slain(u32),
    Rescued(u32),
    /// Different things made.
    Made(usize),
    Raids(u32),
    Tides(u32),
    Seals(usize),
    Charms(usize),
    Holds(usize),
    Fished(u32),
    Giants(u32),
    Allies(usize),
    Kin(usize),
    // Asked for by generated goals (goals.rs).
    /// This many of a thing in the Stores.
    Have(super::db::ItemId, u32),
    /// Rooms of at least so many stars.
    Fine(u8, usize),
    /// Tiles from the first campfire, east or west.
    Far(i32),
    /// A Bedroom this many tiles from the first campfire.
    FarHome(i32),
    Treks(u32),
    Places(usize),
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Goal {
    pub id: String,
    pub text: String,
    pub hint: String,
    pub test: Test,
    pub points: u32,
    /// Seals that must be broken first.
    #[serde(default)]
    pub after: usize,
}
#[derive(Clone, Debug, Deserialize)]
pub struct Perk {
    pub id: String,
    pub label: String,
    pub text: String,
    pub boon: Boon,
    /// What the first rank gives, and what no number of ranks ever reaches.
    pub amount: f32,
    pub most: f32,
}
impl Perk {
    /// What `rank` ranks of this perk add up to: `most * r / (r + most / amount - 1)`. The first
    /// rank gives `amount`, each one after a little less than the last, and the sum stays under
    /// `most` for ever.
    pub fn at(&self, rank: u32) -> f32 {
        let r = rank as f32;
        if rank == 0 { 0.0 } else { self.most * r / (r + self.most / self.amount - 1.0) }
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct Data {
    pub levels: Vec<u32>,
    pub kin_base: usize,
    /// Most Kin a colony holds, whatever its renown.
    pub kin_most: usize,
    pub goals: Vec<Goal>,
    pub perks: Vec<Perk>,
}
pub fn data() -> &'static Data {
    static D: OnceLock<Data> = OnceLock::new();
    D.get_or_init(|| ron::from_str(include_str!("../../assets/data/renown.ron")).expect("renown.ron"))
}
pub fn perk(id: &str) -> Option<&'static Perk> {
    data().perks.iter().find(|p| p.id == id)
}

/// Total renown at which a level is reached. The first ones are written in `renown.ron`. After
/// that each level asks one more than the level before it did, as the written ones do, for ever.
pub fn level_at(level: u32) -> u32 {
    let v = &data().levels;
    let n = v.len() as u32;
    if level == 0 {
        return 0;
    }
    if level <= n {
        return v[level as usize - 1];
    }
    let last = u64::from(v[v.len() - 1]);
    let step = u64::from(v[v.len() - 1] - v[v.len() - 2]);
    let k = u64::from(level - n);
    u32::try_from(last + k * step + k * (k + 1) / 2).unwrap_or(u32::MAX)
}

/// The colony's standing, saved in `Ext`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Renown {
    /// Goals reached, by id.
    pub done: Vec<String>,
    pub points: u32,
    pub level: u32,
    /// Perks taken, by id, each once, and the ranks beyond the first.
    pub perks: Vec<String>,
    pub more: Vec<(String, u32)>,
    /// The perks to choose between now, by id. Empty when no choice is waiting.
    pub offer: Vec<String>,
    /// Levels reached whose perk is not chosen yet.
    pub owed: u32,
    /// Newcomers on their way, waiting for a free bed in a room.
    pub coming: u32,
    /// Generated goals on show, how many of each sort were done, and how many were ever made.
    pub tasks: Vec<Goal>,
    pub chains: Vec<(String, u32)>,
    pub made: u32,
    /// Goals were looked at once since loading: what is done then is done quietly.
    #[serde(skip)]
    pub primed: bool,
}

impl Renown {
    /// How many times a perk was taken.
    pub fn rank(&self, id: &str) -> u32 {
        let more = self.more.iter().find(|m| m.0 == id).map_or(0, |m| m.1);
        if self.perks.iter().any(|p| p == id) { 1 + more } else { 0 }
    }
    fn raise(&mut self, id: &str) {
        if !self.perks.iter().any(|p| p == id) {
            self.perks.push(id.into());
        } else if let Some(m) = self.more.iter_mut().find(|m| m.0 == id) {
            m.1 += 1;
        } else {
            self.more.push((id.into(), 1));
        }
    }
}

/// Newcomers who can wait at once for a bed. More would only pile up.
const QUEUE: u32 = 3;

impl Game {
    pub fn seals_broken(&self) -> usize {
        self.opened.iter().filter(|r| **r).count()
    }
    pub fn kin_cap(&self) -> usize {
        (data().kin_base + self.ext.renown.level as usize).min(data().kin_most)
    }
    /// Renown at which the next level comes. There always is one.
    pub fn next_level_at(&self) -> u32 {
        level_at(self.ext.renown.level.saturating_add(1))
    }

    pub(super) fn goal_met(&self, t: &Test) -> bool {
        let s = &self.stats;
        let rooms = &self.ext.rooms.list;
        match t {
            Test::Felled(n) => self.ext.felled >= *n,
            Test::Placed(p) => s.placed.contains(&find_tile(p)),
            Test::Crafted(i) => s.crafted.contains(&find_item(i)),
            Test::Orders(n) => self.ext.orders >= *n,
            Test::Marks(n) => s.marks >= *n,
            Test::Calls(n) => s.calls >= *n,
            Test::Rooms(n) => rooms.len() >= *n,
            Test::Room(k) => rooms.iter().any(|r| r.kind == *k),
            Test::Stars(n) => rooms.iter().any(|r| r.stars >= *n),
            Test::Homes(n) => self.homes() >= *n,
            Test::Outpost(m) => rooms.iter().any(|r| {
                r.kind == Kind::Bedroom && r.beds.iter().any(|b| self.world.depth_m(b.1 as f32) >= *m)
            }),
            Test::Depth(m) => s.max_depth >= *m,
            Test::Food(d) => self.food_days() >= *d as f32,
            Test::Slain(n) => s.slain >= *n,
            Test::Rescued(n) => s.rescued >= *n,
            Test::Made(n) => s.crafted.len() >= *n,
            Test::Raids(n) => self.ext.raids >= *n,
            Test::Tides(n) => s.tides >= *n,
            Test::Seals(n) => self.seals_broken() >= *n,
            Test::Charms(n) => self.player.charms.iter().flatten().count() >= *n,
            Test::Holds(n) => self.ext.clans.met.len() >= *n,
            Test::Fished(n) => self.ext.nature.fished >= *n,
            Test::Giants(n) => self.ext.nature.giants >= *n,
            Test::Allies(n) => self.ext.clans.allies() >= *n,
            Test::Kin(n) => self.kin.len() + 1 >= *n,
            Test::Have(..)
            | Test::Fine(..)
            | Test::Far(_)
            | Test::FarHome(_)
            | Test::Treks(_)
            | Test::Places(_) => {
                let (have, want) = self.goal_count(t);
                have >= want
            }
        }
    }
    /// Written goals open now, in order.
    pub(super) fn written_goals(&self) -> impl Iterator<Item = &'static Goal> {
        let seals = self.seals_broken();
        data().goals.iter().filter(move |g| g.after <= seals && !self.ext.renown.done.contains(&g.id))
    }
    /// The three goals on show: written ones first, then generated ones.
    pub fn current_goals(&self) -> Vec<Goal> {
        let written = self.written_goals().take(3).cloned();
        written.chain(self.ext.renown.tasks.iter().cloned()).take(3).collect()
    }

    /// Looks at the goals twice a second, and brings what each new level brings.
    pub(super) fn renown_tick(&mut self) {
        if !self.tick.is_multiple_of(30) {
            return;
        }
        let quiet = !self.ext.renown.primed;
        self.ext.renown.primed = true;
        let seals = self.seals_broken();
        for g in &data().goals {
            if g.after > seals || self.ext.renown.done.contains(&g.id) || !self.goal_met(&g.test) {
                continue;
            }
            self.ext.renown.done.push(g.id.clone());
            self.ext.renown.points += g.points;
            if !quiet {
                self.toast("Goal reached", format!("{}  +{} renown", g.text, g.points), [170, 230, 150]);
            }
        }
        self.tasks_tick(quiet);
        while self.ext.renown.points >= self.next_level_at() {
            self.level_up(quiet);
        }
        if self.ext.renown.owed > 0 && self.ext.renown.offer.is_empty() {
            self.offer_perks();
        }
        self.newcomers();
    }

    fn level_up(&mut self, quiet: bool) {
        let full = self.kin_cap() >= data().kin_most;
        let r = &mut self.ext.renown;
        r.level += 1;
        r.owed += 1;
        // A colony as big as it gets is sent gifts instead of people.
        if !full || self.kin.len() + (r.coming as usize) < data().kin_most {
            r.coming = (r.coming + 1).min(QUEUE);
        }
        let level = r.level;
        let gift = if full { self.gift() } else { String::new() };
        let line = format!("The colony's renown grew to level {level}.");
        self.chronicle.push((self.day, line, Tone::Home));
        if !quiet {
            let body = if full {
                format!("{gift} Choose a perk: press T.")
            } else if self.free_bed().is_some() {
                "Someone has heard of us and is on the way. Choose a perk: press T.".into()
            } else {
                "Someone wants to join us. Make a bed in a room for them. Choose a perk: press T.".into()
            };
            self.toast(format!("Renown {level}"), body, [255, 214, 120]);
            self.fx_at(Sfx::Gong, self.player.body.center());
        }
    }

    /// Goods from far off for a colony that has all the people it can hold: what its best pick
    /// digs, and more of it the higher its renown.
    fn gift(&mut self) -> String {
        let sorts = [item::PLANKS, item::COPPER_BAR, item::SILVER_BAR, item::DEEPSTEEL_BAR, item::EMBERGLASS];
        let it = sorts[usize::from(self.best_tier).min(sorts.len() - 1)];
        let n = (10 + self.ext.renown.level / 2).min(60);
        self.stores.add(it, n);
        format!("Traders brought {n} {} as a gift.", super::db::item_def(it).label)
    }

    /// Three perks to choose from, drawn from the world's own dice. One already taken may come up
    /// again, a rank higher.
    fn offer_perks(&mut self) {
        let mut free: Vec<String> = data().perks.iter().map(|p| p.id.clone()).collect();
        let mut offer = vec![];
        while offer.len() < 3 && !free.is_empty() {
            let i = self.rng.int(0, free.len() as i32) as usize;
            offer.push(free.swap_remove(i));
        }
        self.ext.renown.offer = offer;
    }

    /// The host takes one of the perks on offer.
    pub fn choose_perk(&mut self, i: usize) {
        let Some(id) = self.ext.renown.offer.get(i).cloned() else { return };
        let r = &mut self.ext.renown;
        r.raise(&id);
        let rank = r.rank(&id);
        r.offer.clear();
        r.owed = r.owed.saturating_sub(1);
        self.refresh();
        if let Some(p) = perk(&id) {
            let name = if rank > 1 { format!("{}, rank {rank}", p.label) } else { p.label.clone() };
            self.toast(name, p.text.clone(), [255, 214, 120]);
            if rank == 1 {
                let line = format!("The Kin became known as {}.", p.label);
                self.chronicle.push((self.day, line, Tone::Home));
            }
        }
        self.fx_at(Sfx::Craft, self.player.body.center());
    }

    /// Thrifty Builders: does this block come free?
    pub fn thrifty(&mut self) -> bool {
        let t = self.boons.of(Boon::Thrift);
        t > 0.0 && self.rng.chance(t)
    }

    /// Adds up the perks taken.
    pub fn boons_now(&self) -> Boons {
        let mut b = Boons::default();
        for id in &self.ext.renown.perks {
            if let Some(p) = perk(id) {
                b.0[p.boon as usize] += p.at(self.ext.renown.rank(id));
            }
        }
        b
    }

    // ---- homes and newcomers -------------------------------------------------------------------

    /// Beds claimed by anyone, the people steered by players included.
    pub(super) fn claimed(&self) -> Vec<P> {
        let guests = self.ext.guests.iter().filter_map(|g| g.me.as_ref());
        self.kin.iter().chain(&self.ext.me).chain(guests).filter_map(|k| k.bed).collect()
    }
    /// A bed in a real room that nobody has claimed.
    pub fn free_bed(&self) -> Option<P> {
        let taken = self.claimed();
        let (hx, hy) = self.world.hearth;
        self.ext
            .rooms
            .list
            .iter()
            .filter(|r| r.kind == Kind::Bedroom)
            .flat_map(|r| r.beds.iter().copied())
            .filter(|b| !taken.contains(b))
            .min_by_key(|b| (b.0 - hx).abs() + (b.1 - hy).abs())
    }
    /// People with a bed in a real room.
    pub fn homes(&self) -> usize {
        let guests = self.ext.guests.iter().filter_map(|g| g.me.as_ref());
        self.kin
            .iter()
            .chain(&self.ext.me)
            .chain(guests)
            .filter(|k| k.bed.is_some_and(|b| self.is_home(b)))
            .count()
    }
    /// Is this bed in a room right now?
    pub fn is_home(&self, bed: P) -> bool {
        self.ext.rooms.of(bed).is_some_and(|r| r.beds.contains(&bed))
    }

    /// A new day: with Old Maps, somebody may know of a place nobody has been to.
    pub(super) fn old_maps(&mut self) {
        let luck = self.boons.of(Boon::Maps);
        if luck <= 0.0 || !self.rng.chance(luck) {
            return;
        }
        let (hx, hy) = self.world.hearth;
        let near = (0..self.world.places.len())
            .filter(|i| {
                let p = &self.world.places[*i];
                !p.found && !matches!(p.kind, super::world::PlaceKind::Hold | super::world::PlaceKind::Warren)
            })
            .min_by_key(|i| {
                let p = &self.world.places[*i];
                ((p.x - hx).abs() + (p.y - hy).abs(), *i)
            });
        let Some(i) = near else { return };
        self.world.places[i].found = true;
        let name = self.world.places[i].name.clone();
        self.toast("An old map", format!("It shows the way to {name}."), [150, 230, 220]);
    }

    /// Someone on the way arrives when there is a bed for them and room in the colony.
    fn newcomers(&mut self) {
        if self.ext.renown.coming == 0 || self.kin.len() >= self.kin_cap() {
            return;
        }
        let Some(bed) = self.free_bed() else { return };
        self.ext.renown.coming -= 1;
        self.walk_in(bed);
    }

    /// A newcomer arrives where they can be seen coming: on the hill a short walk from a home near
    /// the surface, or out of a tunnel near one deep down. Then they walk to their bed.
    pub fn walk_in(&mut self, bed: P) {
        let w = &self.world;
        let near_top = bed.1 - w.surface_at(bed.0) < 30;
        let side = if self.rng.chance(0.5) { 1 } else { -1 };
        let (spot, style) = if near_top {
            let x = bed.0 + side * 34;
            ((x, w.surface_at(x) - 1), super::arrive::Style::Pod)
        } else {
            (self.tunnel_mouth(bed).unwrap_or(bed), super::arrive::Style::Hop)
        };
        let at = vec2(spot.0 as f32 + 0.5, spot.1 as f32 + 1.0);
        // The first of those on the road this morning, if anyone is.
        let i = if self.ext.wanderers.is_empty() {
            self.spawn_kin(at)
        } else {
            let k = self.ext.wanderers.remove(0);
            self.kin.push(k);
            self.kin.len() - 1
        };
        let day = self.day;
        let k = &mut self.kin[i];
        k.body.pos = at;
        k.body.was = at;
        k.joined = day;
        k.bed = Some(bed);
        k.remember(day, "I heard of the Kin and came to stay.");
        k.think("So this is the place. Which bed is mine?");
        // Warm Welcome: word gets round, and the good ones come.
        let warm = self.boons.of(Boon::Welcome);
        if warm > 0.0 {
            for s in &mut k.skills {
                *s = (*s + warm * 3.0).min(9.0);
            }
            self.stores.add(item::BREAD, (warm * 10.0) as u32);
        }
        let k = &mut self.kin[i];
        let (name, id) = (k.name.clone(), k.id);
        self.tell(Tale::Newcomer, &name, "", "", 0);
        self.arrive(id, style);
        let from = self.kin[i].tile();
        if let Some(r) = self.way(from, bed, 9000, |p| (p.0 - bed.0).abs() <= 1 && p.1 == bed.1) {
            self.kin[i].go(r, super::kin::Task::Walk);
        }
        self.fx.push(Fx::Ring {
            at: tile_center(bed.0, bed.1),
            r: 3.0,
            color: [1.0, 0.85, 0.6],
            ping: false,
        });
    }

    /// A place to stand some way off along the tunnels from a deep room, to walk in from.
    fn tunnel_mouth(&self, from: P) -> Option<P> {
        let w = &self.world;
        let mut seen = std::collections::BTreeSet::from([from]);
        let mut ring = vec![from];
        let mut best = None;
        for step in 0..40 {
            let mut next = vec![];
            for p in ring {
                for n in [(p.0 + 1, p.1), (p.0 - 1, p.1), (p.0, p.1 - 1), (p.0, p.1 + 1)] {
                    if path::open(w, n.0, n.1) && seen.insert(n) && seen.len() < 4000 {
                        next.push(n);
                    }
                }
            }
            if let Some(&p) =
                next.iter().find(|p| path::stands(w, p.0, p.1, true) && self.ext.rooms.at(**p).is_none())
            {
                best = Some(p);
                if step >= 14 {
                    break;
                }
            }
            if next.is_empty() {
                break;
            }
            ring = next;
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::Cmd;

    /// Runs the renown check once, as on a tick that has it.
    fn check(g: &mut Game) {
        g.tick = (g.tick / 30 + 1) * 30;
        g.renown_tick();
    }

    #[test]
    fn a_goal_names_what_its_recipe_asks_for() {
        use crate::sim::db::{db, item_def};
        let mut told = 0;
        for goal in &data().goals {
            let (Test::Placed(out) | Test::Crafted(out)) = &goal.test else { continue };
            if !goal.hint.contains(|c: char| c.is_ascii_digit()) {
                continue;
            }
            let r = db().recipes.iter().find(|r| item_def(r.out).name == *out).expect("a recipe");
            for (i, n) in &r.needs {
                let want = format!("{n} {}", item_def(*i).label);
                assert!(goal.hint.contains(&want), "{}: \"{}\" without {want}", goal.id, goal.hint);
            }
            told += 1;
        }
        assert!(told >= 3, "only {told} goals name numbers");
    }

    #[test]
    fn a_newcomer_comes_only_when_a_bed_in_a_room_is_free() {
        let mut g = Game::new(3);
        check(&mut g);
        g.ext.renown.level = 6;
        g.ext.renown.coming = 1;
        g.ext.wanderers.clear();
        let n = g.kin.len();
        assert!(n < g.kin_cap());
        check(&mut g);
        assert_eq!(g.kin.len(), n, "nobody comes without a bed in a room");
        let (hx, hy) = g.world.hearth;
        let beds = g.build_home(hx + 24, hy + 70, 8, &[3]);
        g.rooms_tick();
        assert_eq!(g.free_bed(), Some(beds[0]));
        check(&mut g);
        assert_eq!(g.kin.len(), n + 1, "someone walks in");
        assert_eq!(g.kin[n].bed, Some(beds[0]), "and the free bed is theirs");
        assert_eq!(g.ext.renown.coming, 0);
        assert!(g.chronicle.iter().any(|c| c.1.contains(&*g.kin[n].name)));
        // At the cap, nobody else comes, bed or not.
        g.ext.renown.coming = 1;
        g.ext.renown.level = 0;
        g.build_home(hx - 40, hy + 70, 8, &[3]);
        g.rooms_tick();
        check(&mut g);
        assert_eq!(g.kin.len(), n + 1);
    }

    #[test]
    fn a_level_offers_three_perks_and_a_chosen_one_takes_hold() {
        let mut g = Game::new(3);
        check(&mut g);
        let at = data().levels[0];
        g.ext.renown.points = at;
        check(&mut g);
        assert_eq!(g.ext.renown.level, 1);
        assert_eq!(g.ext.renown.offer.len(), 3);
        let mut seen = g.ext.renown.offer.clone();
        seen.dedup();
        assert_eq!(seen.len(), 3, "three different perks");
        // Thick Skins: more health and less harm.
        g.ext.renown.offer[0] = "thick".into();
        let hp = g.max_hp();
        g.command(Cmd::Perk(0));
        assert_eq!(g.ext.renown.perks, vec!["thick".to_string()]);
        assert!(g.ext.renown.offer.is_empty() && g.ext.renown.owed == 0);
        assert!(g.boons.of(Boon::Tough) > 0.19);
        assert!(g.max_hp() > hp, "{} > {hp}", g.max_hp());
        // The next level offers three again.
        g.ext.renown.points = data().levels[1];
        check(&mut g);
        assert_eq!(g.ext.renown.offer.len(), 3);
    }

    #[test]
    fn the_data_reads_and_every_goal_can_be_named() {
        let d = data();
        assert!(d.levels.windows(2).all(|w| w[0] < w[1]));
        let mut ids: Vec<&str> = d.goals.iter().map(|g| g.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), d.goals.len(), "goal ids are unique");
        let g = Game::new(1);
        for goal in &d.goals {
            // Names in the tests resolve, or this panics.
            let _ = g.goal_met(&goal.test);
        }
        assert!(d.perks.len() >= 6);
    }
}
