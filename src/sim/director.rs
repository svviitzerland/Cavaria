//! Pacing: days, Hush Tides, story events and goals.
use super::body::DT;
use super::db::{find_item, find_tile};
use super::game::{Fx, Game, Sfx};
use super::songs::{DeedKind, Theme};
use super::world::{Omen, PlaceKind};
use glam::vec2;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Fragments of the old world, heard at echo shrines.
pub const LORE: &[&str] = &[
    "\"We did not build the bells to wake the mountain. We built them to say goodnight.\"",
    "\"It only wanted to hear how our day had been.\"",
    "\"When the last singer died the bells went on for a year, out of habit.\"",
    "\"The Hush is not a beast. It is what is left when a question is not answered.\"",
    "\"Sing it the sad ones too. It knows when you leave them out.\"",
    "\"Every stone down here was once the end of somebody's verse.\"",
    "\"The Listener was our best audience. We stopped. It did not.\"",
    "\"Do not sing it perfect. Sing it true.\"",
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

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Goals {
    pub done: Vec<bool>,
}
#[derive(Clone, Debug, Deserialize)]
pub enum Test {
    Broken(u32),
    Calls(u32),
    Placed(String),
    Crafted(String),
    Marks(u32),
    Songs(usize),
    BellFound(usize),
    Rung(usize),
    Rescued(u32),
    Tides(u32),
    Charms(usize),
    Depth(i32),
}
#[derive(Clone, Debug, Deserialize)]
pub struct Goal {
    pub text: String,
    pub hint: String,
    pub test: Test,
    pub after: usize,
}
pub fn goals() -> &'static [Goal] {
    static G: OnceLock<Vec<Goal>> = OnceLock::new();
    G.get_or_init(|| ron::from_str(include_str!("../../assets/data/goals.ron")).expect("goals.ron"))
}

impl Game {
    fn goal_met(&self, t: &Test) -> bool {
        let s = &self.stats;
        let rung = self.rung.iter().filter(|r| **r).count();
        match t {
            Test::Broken(n) => s.broken >= *n,
            Test::Calls(n) => s.calls >= *n,
            Test::Placed(p) => s.placed.contains(&find_tile(p)),
            Test::Crafted(i) => s.crafted.contains(&find_item(i)),
            Test::Marks(n) => s.marks >= *n,
            Test::Songs(n) => self.songs.len() >= *n,
            Test::BellFound(i) => self.world.places.iter().any(|p| {
                matches!(p.kind, PlaceKind::Bell | PlaceKind::Heartbell)
                    && p.found
                    && self.world.layer_index(p.y) == *i
            }),
            Test::Rung(n) => rung >= *n,
            Test::Rescued(n) => s.rescued >= *n,
            Test::Tides(n) => s.tides >= *n,
            Test::Charms(n) => self.player.charms.iter().flatten().count() >= *n,
            Test::Depth(m) => s.max_depth >= *m,
        }
    }
    /// The next few unfinished goals.
    pub fn current_goals(&self) -> Vec<&'static Goal> {
        let rung = self.rung.iter().filter(|r| **r).count();
        goals()
            .iter()
            .enumerate()
            .filter(|(i, g)| !self.goals.done.get(*i).copied().unwrap_or(false) && g.after <= rung)
            .map(|(_, g)| g)
            .take(3)
            .collect()
    }

    pub(super) fn new_day(&mut self) {
        self.fx.push(Fx::Morning);
        for k in &mut self.kin {
            k.spirits = (k.spirits + 5.0).min(100.0);
        }
    }

    pub(super) fn director_tick(&mut self) {
        self.director.strain = (self.director.strain - DT / 240.0).max(0.0);
        self.director.shaken -= DT;
        if std::mem::take(&mut self.director.crushed) && self.director.caved_day != self.day {
            self.director.caved_day = self.day;
            let who = self.player.name.clone();
            self.record(DeedKind::CaveIn, &who, "", "", 0);
        }
        if self.tick.is_multiple_of(30) {
            self.goals.done.resize(goals().len(), false);
            for (i, g) in goals().iter().enumerate() {
                if !self.goals.done[i] && self.goal_met(&g.test) {
                    self.goals.done[i] = true;
                    self.toast("Goal reached", g.text.clone(), [170, 230, 150]);
                }
            }
        }
        self.tide_tick();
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
                self.toast("The Hush rises tonight", "Gather at the Hearth before dark.", [176, 160, 230]);
                self.fx_at(Sfx::Gong, self.player.body.center());
            }
            if self.time >= dusk + 0.02 && self.time < 0.95 {
                let bells = self.rung.iter().filter(|r| **r).count() as i32;
                self.tide =
                    Some(Tide { left: 75.0, wave: 2.0, power: 2 + bells + self.day as i32 / 5, harm: 0.0 });
                let gap = if self.world.omen == Omen::ThinVeil { 3 } else { 4 };
                self.next_tide = self.day + gap;
                self.toast("Hush Tide", "Hold the Hearth.", [200, 170, 255]);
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
        // The fire itself fights, as strongly as the songs the Kin know.
        if self.tick.is_multiple_of(90) {
            let voices = self
                .kin
                .iter()
                .filter(|k| k.muted <= 0.0 && k.downed <= 0.0 && k.body.center().distance(fire) < 9.0)
                .count() as f32;
            let dmg = 2.0 + voices * 1.2 + self.powers.0.iter().sum::<f32>() * 5.0;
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
            self.record(DeedKind::Tide, "", "", "", n);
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
        let rung = self.rung.iter().filter(|r| **r).count();
        let room = self.kin.len() < 5 + rung * 2;
        let deep =
            self.player.body.pos.y > self.world.surface_at(self.player.body.pos.x as i32) as f32 + 20.0;
        let happy = self.kin.iter().filter(|k| k.spirits > 60.0).count() >= 3;
        let plenty = if self.world.omen == Omen::Plenty { 2 } else { 1 };
        let mut pool: Vec<(u8, u32)> = vec![(0, 2)];
        if room && self.kin.len() >= 2 {
            pool.push((1, 3 * plenty));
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
        use super::db::item::*;
        let me = self.player.body.center();
        let k = if self.kin.is_empty() { 0 } else { self.rng.int(0, self.kin.len() as i32) as usize };
        let day = self.day;
        match e {
            1 => self.arrive_newcomer("followed the singing"),
            2 => {
                // Quake: shakes ceilings, shows new ways.
                self.toast("The mountain shrugs", "Mind your head.", [220, 180, 150]);
                self.fx.push(Fx::Shake(1.5));
                self.fx_at(Sfx::Crumble, me);
                let (x, y) = self.player.body.tile();
                self.world.loosen(x, y, 26);
                let who = self.companion_or_cantor();
                let d = self.day as i32;
                self.record(DeedKind::Quake, &who, "", "", d);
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
                        let other = super::songs::short(&self.kin[j].name).to_string();
                        let id = self.kin[j].id;
                        self.kin[k].add_bond(id, -35);
                        self.record(DeedKind::Quarrel, &name, &other, "", 0);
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
                self.record(DeedKind::Feast, &name, "", "", 0);
            }
            6 => {
                self.toast(
                    "A parcel at the Hearth",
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
                    self.chronicle.push((day, line.clone(), Theme::Sorrow));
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

    /// The whole story of this world as plain text, for sharing.
    pub fn saga(&self) -> String {
        let mut s = format!(
            "THE SAGA OF {}\n{} — seed {}\n\n",
            self.world.name.to_uppercase(),
            self.world.omen.text().0,
            self.world.seed
        );
        let mut day = 0;
        for (d, line, _) in &self.chronicle {
            if *d != day {
                day = *d;
                s += &format!("\nDay {day}\n");
            }
            s += &format!("  {line}\n");
        }
        s += "\n\nSONGS OF THE KIN\n";
        for g in &self.songs {
            s += &format!(
                "\n\"{}\"\na song of {}, power {}, sung by {}\n\n",
                g.title,
                g.theme.label(),
                g.power,
                g.singer
            );
            for v in &g.verses {
                s += &format!("{}\n{}\n\n", v[0], v[1]);
            }
            s += &format!("    {}\n    {}\n", g.chorus[0], g.chorus[1]);
        }
        s
    }
}
