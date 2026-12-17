//! Pacing: days, Hush Tides, story events and goals.
use super::body::DT;

use super::game::{Fx, Game, Sfx};
use super::tales::{Tale, Tone};
use super::world::{Omen, PlaceKind};
use glam::vec2;
use serde::{Deserialize, Serialize};

/// Fragments of the old world, heard at echo shrines.
pub const LORE: &[&str] = &[
    "\"We did not make the seals to trap the mountain. We made them to say goodnight.\"",
    "\"It only wanted to hear how our day had been.\"",
    "\"When the last keeper died the shrines stayed lit for a year, out of habit.\"",
    "\"The Hush is not a beast. It is what is left when a question is not answered.\"",
    "\"Tell it the sad things too. It knows when you leave them out.\"",
    "\"Every stone down here was once the end of somebody's road.\"",
    "\"The Listener was our best audience. We stopped. It did not.\"",
    "\"We sealed it in to let it sleep. Not to let it be forgotten.\"",
    "\"We were small, and loud, and it loved us.\"",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Director {
    /// Recent hardship, 0..1, fading over minutes.
    pub strain: f32,
    pub next: f32,
    pub recent: Vec<u8>,
    pub stirred: bool,
    pub shaken: f32,
    pub crushed: bool,
    pub caved_day: u32,
    /// Someone the Kin have yet to say goodbye to, and the day they will.
    pub mourned: Option<(String, u32)>,
    /// The next day a star may fall.
    pub star_day: u32,
}
impl Director {
    pub fn strain(&mut self, d: f32) {
        self.strain = (self.strain + d * 0.5).min(1.0);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tide {
    pub left: f32,
    pub wave: f32,
    pub power: i32,
    pub harm: f32,
}

/// Goals as saves before 0.3 kept them: one tick per line of the old list. Read and ignored;
/// renown keeps its own.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Goals {
    pub done: Vec<bool>,
}

impl Game {
    pub(super) fn new_day(&mut self) {
        self.fx.push(Fx::Morning);
        self.new_wanderers();
        self.spoil();
        self.tidy_packs();
        for k in &mut self.kin {
            k.spirits = (k.spirits + 5.0).min(100.0);
        }
    }

    pub(super) fn director_tick(&mut self) {
        self.director.strain = (self.director.strain - DT / 240.0).max(0.0);
        self.director.shaken -= DT;
        if self.tick.is_multiple_of(120) {
            self.vigil();
        }
        if std::mem::take(&mut self.director.crushed) && self.director.caved_day != self.day {
            self.director.caved_day = self.day;
            let who = self.player.name.clone();
            self.tell(Tale::CaveIn, &who, "", "", 0);
        }
        self.tide_tick();
        self.night_tick();
        self.director.next -= DT;
        if self.director.next <= 0.0 {
            let calm = 1.0 - self.director.strain;
            self.director.next = self.rng.range(110.0, 190.0) * (1.3 - calm * 0.4);
            if self.stats.play_secs > 150.0 && self.siege.is_none() && self.tide.is_none() {
                self.story_beat();
            }
        }
    }

    fn tide_tick(&mut self) {
        let (hx, hy) = self.world.hearth;
        let fire = vec2(hx as f32 + 0.5, hy as f32);
        let dusk = self.night_start();
        // A warning at dusk, then the tide itself early in the night.
        if self.day == self.next_tide && self.tide.is_none() && self.siege.is_none() {
            let before = self.time - DT / super::game::DAY_SECS;
            if self.time >= dusk - 0.08 && before < dusk - 0.08 {
                self.toast("The Hush rises tonight", "Get home before dark.", [176, 160, 230]);
                self.fx_at(Sfx::Gong, self.player.body.center());
            }
            if self.time >= dusk + 0.02 && self.time < 0.95 {
                let bells = self.rung.iter().filter(|r| **r).count() as i32;
                self.tide =
                    Some(Tide { left: 75.0, wave: 2.0, power: 2 + bells + self.day as i32 / 5, harm: 0.0 });
                let gap = if self.world.omen == Omen::ThinVeil { 3 } else { 4 };
                self.next_tide = self.day + gap;
                self.toast("Hush Tide", "Stay home and hold.", [200, 170, 255]);
                self.fx_at(Sfx::Roar, self.player.body.center());
                for k in &mut self.kin {
                    k.reset_task();
                }
            }
        }
        let Some(mut t) = self.tide.take() else { return };
        t.left -= DT;
        t.wave -= DT;
        let raiders = self.mobs.iter().filter(|m| m.raider).count();
        if t.wave <= 0.0 && t.left > 12.0 && raiders < 10 {
            t.wave = 11.0;
            let n = 1 + t.power / 2 + self.rng.int(0, 2);
            self.spawn_raid("hushling", n, fire, 24.0);
            if t.power >= 4 && self.rng.chance(0.4) {
                self.spawn_raid("muffler", 1, fire, 26.0);
            }
        }
        // The fire itself fights, harder as the colony's renown grows.
        if self.tick.is_multiple_of(90) {
            let hands = self
                .kin
                .iter()
                .filter(|k| k.muted <= 0.0 && k.downed <= 0.0 && k.body.center().distance(fire) < 9.0)
                .count() as f32;
            let dmg = 2.0 + hands * 1.2 + self.ext.renown.level as f32 * 0.6;
            for i in 0..self.mobs.len() {
                if self.mobs[i].raider && self.mobs[i].body.center().distance(fire) < 10.0 {
                    self.hurt_mob(i, dmg, fire, 4.0, true);
                }
            }
            self.fx.push(Fx::Ring { at: fire, r: 10.0, color: [1.0, 0.75, 0.4], ping: false });
        }
        if t.left <= 0.0 {
            self.mobs.retain(|m| !m.raider);
            self.stats.tides += 1;
            let n = self.day as i32;
            self.tell(Tale::Tide, "", "", "", n);
            for k in &mut self.kin {
                k.spirits = (k.spirits + 15.0).min(100.0);
            }
            return;
        }
        self.tide = Some(t);
    }

    /// Picks one event whose conditions fit, avoiding repeats and kicking people who are down.
    fn story_beat(&mut self) {
        let strained = self.director.strain > 0.35;
        let deep =
            self.player.body.pos.y > self.world.surface_at(self.player.body.pos.x as i32) as f32 + 20.0;
        let happy = self.kin.iter().filter(|k| k.spirits > 60.0).count() >= 3;
        let plenty = if self.world.omen == Omen::Plenty { 2 } else { 1 };
        let mut pool: Vec<(u8, u32)> = vec![(0, 2)];
        if self.kin.len() >= 2 {
            pool.push((1, 2 * plenty));
        }
        if !strained && deep {
            pool.push((2, 3));
            pool.push((3, 2));
        }
        if self.kin.len() >= 2 {
            pool.push((4, 2));
        }
        if happy && self.food_days() > 3.0 {
            pool.push((5, 2));
        }
        if strained {
            pool.push((6, 5));
        }
        if self.kin.iter().any(|k| k.spirits < 12.0 && k.joined + 1 < self.day) && self.kin.len() > 2 {
            pool.push((7, 4));
        }
        if !strained && !self.is_night() {
            pool.push((8, 2));
        }
        if self.is_night() {
            if self.day >= self.director.star_day {
                pool.push((9, 2));
            }
        } else {
            pool.push((10, 2));
        }
        if self.kin.iter().any(|k| !k.follow && k.downed <= 0.0 && k.spirits > 40.0) {
            pool.push((11, 3));
        }
        pool.retain(|(e, _)| !self.director.recent.contains(e));
        let total: u32 = pool.iter().map(|p| p.1).sum();
        if total == 0 {
            self.director.recent.clear();
            return;
        }
        let mut roll = self.rng.int(0, total as i32);
        let e = pool
            .iter()
            .find(|p| {
                roll -= p.1 as i32;
                roll < 0
            })
            .map_or(0, |p| p.0);
        self.director.recent.push(e);
        if self.director.recent.len() > 3 {
            self.director.recent.remove(0);
        }
        self.run_event(e);
    }

    pub fn run_event(&mut self, e: u8) {
        use super::db::item::{ARROW, BERRY, BREAD, QUARTZ, ROAST, ROPE, TORCH};
        let me = self.player.body.center();
        let k = if self.kin.is_empty() { 0 } else { self.rng.int(0, self.kin.len() as i32) as usize };
        let day = self.day;
        match e {
            1 => {
                // A traveller passes, trades news for a meal, and leaves something behind.
                let gift = [(BREAD, 4), (TORCH, 8), (ROPE, 6), (ARROW, 12)][self.rng.int(0, 4) as usize];
                self.stores.add(gift.0, gift.1);
                let what = super::db::item_def(gift.0).label.clone();
                self.toast(
                    "A traveller passed",
                    format!("They heard of the Kin, and left {} {what}.", gift.1),
                    [230, 200, 150],
                );
            }
            2 => {
                // Quake: shakes ceilings, shows new ways.
                self.toast("The mountain shrugs", "Mind your head.", [220, 180, 150]);
                self.fx.push(Fx::Shake(1.5));
                self.fx_at(Sfx::Crumble, me);
                let (x, y) = self.player.body.tile();
                self.world.loosen(x, y, 26);
                let who = self.companion_or_me();
                let d = self.day as i32;
                self.tell(Tale::Quake, &who, "", "", d);
            }
            3 => {
                self.say(me - vec2(0.0, 2.2), "Wings, a lot of wings.", [220, 190, 170]);
                self.spawn_raid("clapperwing", 3 + self.world.layer_index(me.y as i32) as i32, me, 20.0);
            }
            4 => {
                // Something small and personal.
                if self.kin.is_empty() {
                    return;
                }
                let name = self.kin[k].name.clone();
                match self.rng.int(0, 4) {
                    0 => {
                        self.stores.add(QUARTZ, 2);
                        self.kin[k].remember(day, "I found two bright stones and shared them.");
                        self.toast(name, "found something shiny and put it in the Stores.", [230, 220, 250]);
                    }
                    1 => {
                        self.kin[k].train(5, 1.5);
                        self.kin[k].remember(day, "I practised all morning.");
                        self.toast(
                            name,
                            "has been practising. It is getting better. Mostly.",
                            [255, 210, 140],
                        );
                    }
                    2 if self.kin.len() > 1 => {
                        let j = (k + 1) % self.kin.len();
                        let (a, b) = (self.kin[k].id, self.kin[j].id);
                        self.kin[k].add_bond(b, -45);
                        let bond = self.kin[j].add_bond(a, -45);
                        self.tie(k, j, bond);
                    }
                    _ => {
                        self.kin[k].spirits = 100.0;
                        self.kin[k].remember(day, "I woke up happy, for no reason at all.");
                        self.toast(name, "woke up happy, for no reason at all.", [200, 230, 160]);
                    }
                }
            }
            5 => {
                let name = self.kin[k].name.clone();
                for q in &mut self.kin {
                    q.spirits = 100.0;
                    q.food = (q.food + 25.0).min(100.0);
                }
                for f in [BREAD, BERRY, ROAST] {
                    self.stores.take(f, 3);
                }
                self.tell(Tale::Feast, &name, "", "", 0);
            }
            6 => {
                self.toast(
                    "A parcel at the first campfire",
                    "No note. Roasts, rope and torches, and the smell of somewhere far away.",
                    [255, 214, 150],
                );
                for (i, n) in [(ROAST, 3), (ROPE, 10), (TORCH, 15), (ARROW, 20)] {
                    self.stores.add(i, n);
                }
            }
            7 => {
                if let Some(i) = self.kin.iter().position(|k| k.spirits < 12.0 && !k.follow) {
                    let k = self.kin.remove(i);
                    let line = format!("{} packed a bag and left before dawn.", k.name);
                    self.chronicle.push((day, line.clone(), Tone::Loss));
                    self.toast("Someone has gone", line, [150, 160, 220]);
                }
            }
            8 => {
                self.toast(
                    "Bellflowers",
                    "They have opened all over the hill. It means good luck.",
                    [200, 170, 240],
                );
                let (hx, _) = self.world.hearth;
                for x in hx - 50..hx + 50 {
                    let y = self.world.surface_at(x) - 1;
                    if self.world.get(x, y) == super::db::tile::AIR
                        && self.world.get(x, y + 1) == super::db::tile::GRASS
                        && self.rng.chance(0.4)
                    {
                        self.world.set(x, y, super::db::tile::FLOWER);
                    }
                }
                for q in &mut self.kin {
                    q.spirits = (q.spirits + 12.0).min(100.0);
                }
            }
            9 => self.star_falls(),
            10 => self.pedlar(),
            11 => self.lone_walk(k),
            _ => {
                // A glint from below: a hint towards the nearest secret.
                let near = self
                    .world
                    .places
                    .iter()
                    .filter(|p| !p.found)
                    .min_by_key(|p| (p.x - me.x as i32).abs() + (p.y - me.y as i32).abs())
                    .map(|p| (p.name.clone(), p.x - me.x as i32, self.world.depth_m(p.y as f32)));
                if let Some((name, dx, depth)) = near {
                    let side = if dx < 0 { "west" } else { "east" };
                    self.toast(
                        "A rumour",
                        format!("They say {name} lies to the {side}, around {depth} fathoms."),
                        [160, 230, 220],
                    );
                }
            }
        }
    }

    /// A star lands somewhere on the hill and leaves bright quartz.
    pub(super) fn star_falls(&mut self) {
        use super::db::tile::{AIR, QUARTZ, STONE};
        self.director.star_day = self.day + if self.world.omen == Omen::Starfall { 2 } else { 7 };
        let (hx, _) = self.world.hearth;
        let side = if self.rng.chance(0.5) { -1 } else { 1 };
        let x = hx + side * self.rng.int(35, 110);
        let y = self.world.surface_at(x);
        for dy in -3..=3i32 {
            for dx in -4..=4i32 {
                let d = dx * dx + dy * dy * 2;
                let (tx, ty) = (x + dx, y + dy);
                if d <= 9 {
                    self.world.set(tx, ty, AIR);
                } else if d <= 18 && self.world.solid(tx, ty) {
                    self.world.set(tx, ty, if self.rng.chance(0.55) { QUARTZ } else { STONE });
                }
            }
        }
        let at = vec2(x as f32, y as f32);
        self.fx.push(Fx::Ring { at, r: 40.0, color: [0.8, 0.85, 1.0], ping: true });
        self.fx.push(Fx::Burst { at, color: [255, 240, 200], n: 60, up: 12.0 });
        self.fx.push(Fx::Shake(0.7));
        self.fx_at(Sfx::Boom, at);
        let way = if side < 0 { "west" } else { "east" };
        let line = format!("A star came down on the {way}ern slope, still humming.");
        self.chronicle.push((self.day, line.clone(), Tone::Wonder));
        self.toast("A falling star", line, [200, 220, 255]);
    }

    /// Trades a pile of whatever the Stores have most of for something rarer.
    fn pedlar(&mut self) {
        use super::db::item::{
            AMBER, BONE, BREAD, CLAY, COAL, DIRT, FIBER, HIDE, PIE, QUARTZ, SAND, SILK, SILVER_BAR, STONE,
            THUNDERPOT, WOOD,
        };
        let goods = [DIRT, STONE, WOOD, CLAY, FIBER, SAND, COAL, HIDE, BONE];
        let best =
            goods.into_iter().max_by_key(|i| self.stores.get(*i)).filter(|i| self.stores.get(*i) >= 24);
        let Some(give) = best else {
            self.toast(
                "A pedlar",
                "looked over the Stores, sighed kindly, and left a loaf.",
                [230, 200, 150],
            );
            self.stores.add(BREAD, 1);
            return;
        };
        let (get, n) =
            *self.rng.pick(&[(SILVER_BAR, 2), (AMBER, 2), (QUARTZ, 5), (SILK, 4), (PIE, 3), (THUNDERPOT, 4)]);
        self.stores.take(give, 24);
        self.stores.add(get, n);
        let label = |i| super::db::item_def(i).label.to_lowercase();
        let body = format!("took 24 {} and left {n} {}. Everyone thinks they won.", label(give), label(get));
        self.toast("A pedlar", body, [230, 200, 150]);
    }

    /// A Kin goes off alone and comes back with news of a real place, or a bruise.
    fn lone_walk(&mut self, start: usize) {
        let n = self.kin.len();
        let who = (0..n)
            .map(|o| (start + o) % n)
            .find(|i| !self.kin[*i].follow && self.kin[*i].downed <= 0.0 && self.kin[*i].spirits > 40.0);
        let Some(k) = who else { return };
        let name = self.kin[k].name.clone();
        let h = self.world.hearth;
        let reach = 60 + self.stats.max_depth / 2;
        let lower = self.rung.iter().position(|r| !r).unwrap_or(4);
        let spot = (0..self.world.places.len()).find(|i| {
            let p = &self.world.places[*i];
            !p.found
                && self.world.layer_index(p.y) <= lower
                && !matches!(p.kind, PlaceKind::Bell | PlaceKind::Heartbell)
                && (p.x - h.0).abs() + (p.y - h.1).abs() < reach + 40
        });
        let day = self.day;
        match spot {
            Some(i) if self.rng.chance(0.7) => {
                self.world.places[i].found = true;
                let (place, x, y) = {
                    let p = &self.world.places[i];
                    (p.name.clone(), p.x, p.y)
                };
                // They describe it well enough to draw on the map.
                for ty in y - 7..=y + 7 {
                    for tx in x - 12..=x + 12 {
                        if (tx - x).pow(2) / 3 + (ty - y).pow(2) < 46 {
                            self.world.see(tx, ty);
                        }
                    }
                }
                self.kin[k].remember(day, format!("I found {place}, all by myself."));
                self.kin[k].spirits = 100.0;
                self.tell(Tale::Place, &name, "", &place, 0);
            }
            _ => {
                self.stores.add(super::db::item::COPPER_ORE, 6);
                self.kin[k].remember(day, "I got lost and found some copper.");
                self.toast(
                    name,
                    "went for a walk, got lost, and came home with copper in every pocket.",
                    [226, 158, 92],
                );
            }
        }
    }

    /// The morning after a death, the Kin plant a tree.
    fn vigil(&mut self) {
        use super::db::tile::{AIR, GRASS, SAPLING};
        let Some((name, day)) = self.director.mourned.clone() else { return };
        if self.day < day || self.is_night() || self.tide.is_some() {
            return;
        }
        self.director.mourned = None;
        let (hx, hy) = self.world.hearth;
        let spot = (6..40).flat_map(|d| [hx - d, hx + d]).find(|x| {
            let y = self.world.surface_at(*x);
            (y - hy).abs() < 8
                && self.world.get(*x, y) == GRASS
                && super::db::tile_def(self.world.get(*x, y - 1)).frail
                || self.world.get(*x, y) == GRASS && self.world.get(*x, y - 1) == AIR
        });
        if let Some(x) = spot {
            self.world.set(x, self.world.surface_at(x) - 1, SAPLING);
        }
        for k in &mut self.kin {
            k.spirits = (k.spirits + 14.0).min(100.0);
            k.remember(day, format!("We planted a tree for {name}."));
        }
        let line = format!("The Kin planted a tree for {name}.");
        self.chronicle.push((self.day, line.clone(), Tone::Loss));
        self.toast("A quiet morning", line, Tone::Loss.color());
        self.fx_at(Sfx::Welcome, vec2(hx as f32, hy as f32));
    }
}
