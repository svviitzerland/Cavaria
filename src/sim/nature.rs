//! The open world: fishing, weather, great beasts called with lures, sunken crates and old maps,
//! fire, and the nights that are not like the others.
use super::body::{Body, DT, GRAVITY, Move};
use super::clime::Falls;
use super::db::{Ai, BiomeId, ItemId, ItemKind, Trick, creature, db, item, item_def, tile};
use super::game::{DAY_SECS, Fx, Game, Sfx, tile_center};
use super::mobs::{Mob, Shot, ShotKind};
use super::player::{Input, Player};
use super::rng::hash2;
use super::world::{FULL, PlaceKind, R};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// What the sky is doing. Written by the simulation (nature.rs), read by graphics and sound.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Weather {
    /// 0 dry .. 1 downpour. Falls as snow over snow country and sand-haze over dunes.
    pub rain: f32,
    /// -1 hard westward .. 1 hard eastward.
    pub wind: f32,
    /// Thunder and lightning while true.
    pub storm: bool,
    /// 0 clear .. 1 thick.
    pub fog: f32,
    /// Seconds until the next lightning strike, for flashes and thunder.
    pub flash: f32,
}

/// A fishing line in the water.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub bobber: Vec2,
    pub vel: Vec2,
    /// Seconds until something bites; negative while it is biting.
    pub wait: f32,
    pub lava: bool,
}

/// What kind of night it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Night {
    #[default]
    Plain,
    /// The Kiln Moon: the moon glows like a forge mouth, everything with teeth is out and carrying.
    Kiln,
    /// Wickwake: old lights rise where the old folk once stood and nothing hunts.
    Wick,
}

/// A patch of burning ground.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Flame {
    pub at: Vec2,
    pub left: f32,
}

/// A light drifting up on a Wickwake night.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Wisp {
    pub at: Vec2,
    pub vel: Vec2,
    pub life: f32,
}

/// What a great beast is doing between its phases: chosen move and how many it has made.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mind {
    pub id: u32,
    pub act: u8,
    pub n: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Nature {
    pub fished: u32,
    /// Great beasts defeated.
    pub giants: u32,
    pub weather: Weather,
    pub line: Option<Line>,
    /// The bobber has landed and floats.
    pub floating: bool,
    /// Seconds the cast has been flying.
    pub flight: f32,
    /// Weather spell: 0 clear, 1 rain, 2 storm; and seconds until the sky changes its mind.
    pub sky: u8,
    pub spell: f32,
    pub wind_to: f32,
    pub fog_day: u32,
    pub seen_day: u32,
    /// Great beasts beaten, by creature name.
    pub beaten: Vec<String>,
    /// The great beast called most recently and still about.
    pub giant: Option<u32>,
    pub minds: Vec<Mind>,
    /// Moth-dust in the eyes: 0 clear .. seconds left.
    pub blind: f32,
    pub fires: Vec<Flame>,
    pub night: Night,
    pub next_night: u32,
    pub night_slain: u32,
    pub star_done: bool,
    pub wisps: Vec<Wisp>,
    /// An old map being read: region and seconds until it is made out.
    pub map: Option<(i32, f32)>,
}

/// Lured beasts, in the order of their lures.
pub const GIANTS: [&str; 4] = ["thunderhog", "rime_mother", "dune_maw", "moth_regent"];
const COUNTRY: [&str; 4] = ["the green woods", "snow country", "the red woods", "the dunes"];
const WINDOW: f32 = 0.8;

// Phases of a great beast.
const WALK: u8 = 0;
const WIND: u8 = 1;
const ACT: u8 = 2;
const REST: u8 = 3;
const DIZZY: u8 = 4;
const DIVE: u8 = 5;
const TUNNEL: u8 = 6;
const WARN: u8 = 7;
const RISE: u8 = 8;

impl Mob {
    /// Under the sand and not to be drawn.
    pub fn hidden(&self) -> bool {
        matches!(self.phase, TUNNEL | WARN) && self.def().name == "dune_maw"
    }
}

fn climate_ok(want: u8, have: u8) -> bool {
    // Truffles grow in both kinds of wood.
    want == 9 || want == have || want == 0 && have == 2
}

fn lure_for(climate: u8) -> ItemId {
    [item::LURE_HOG, item::LURE_WOLF, item::LURE_HOG, item::LURE_MAW][climate as usize % 4]
}

impl Game {
    // ---- tick ----------------------------------------------------------------------------------

    pub(super) fn nature_tick(&mut self) {
        self.weather_tick();
        self.line_tick();
        self.fires_tick();
        self.wisps_tick();
        let n = &mut self.ext.nature;
        n.blind = (n.blind - DT).max(0.0);
        if let Some((r, t)) = n.map {
            n.map = Some((r, t - DT));
            if t - DT <= 0.0 {
                n.map = None;
                self.read_map_in(r);
            }
        }
        if let Some(id) = self.ext.nature.giant
            && !self.mobs.iter().any(|m| m.id == id)
        {
            self.ext.nature.giant = None;
            self.toast("It has gone", "The beast lost interest. The lure is spent.", [200, 190, 170]);
        }
        if self.tick.is_multiple_of(60) {
            let mobs = &self.mobs;
            self.ext.nature.minds.retain(|m| mobs.iter().any(|b| b.id == m.id));
        }
    }

    fn near_sky(&self) -> bool {
        let p = self.player.body.pos;
        p.y < self.world.surface_at(p.x as i32) as f32 + 25.0
    }

    // ---- weather -------------------------------------------------------------------------------

    pub(super) fn weather_tick(&mut self) {
        let me = self.player.body.pos;
        let falls = self.world.falls(me.x as i32);
        let near = self.near_sky();
        if self.ext.nature.seen_day != self.day {
            // Fog comes most mornings after rain, and some mornings anyway.
            let wet = self.ext.nature.weather.rain > 0.2;
            self.ext.nature.seen_day = self.day;
            // Autumn and the fens have more of it (season.rs).
            let land = usize::from(self.world.climate_at(me.x as i32)) % super::season::LANDS;
            let more = self.world.now.fog * super::season::table().lands[land].fog;
            if self.day > 1 && self.rng.chance((if wet { 0.6 } else { 0.25 } * more).min(0.9)) {
                self.ext.nature.fog_day = self.day;
                if near {
                    self.toast("Morning fog", "The hill is only a rumour until noon.", [200, 206, 214]);
                }
            }
        }
        let n = &mut self.ext.nature;
        n.spell -= DT;
        if n.spell <= 0.0 {
            let was = n.sky;
            // Wet spells are usually followed by a dry one.
            let calm = was > 0 && self.rng.chance(0.5);
            let roll = self.rng.f();
            let early = self.day == 1 && self.time < 0.35;
            let (storm, rain) = (self.world.now.storm, self.world.now.rain);
            let (sky, lo, hi) = if early || calm {
                (0, 150.0, 420.0)
            } else if roll < storm {
                (2, 60.0, 150.0)
            } else if roll < storm + rain {
                (1, 90.0, 240.0)
            } else {
                (0, 150.0, 420.0)
            };
            n.sky = sky;
            n.spell = self.rng.range(lo, hi);
            n.wind_to = self.rng.range(-0.6, 0.6) * if sky == 2 { 1.6 } else { 1.0 } * self.world.now.wind;
            if sky == 2 && falls == Falls::Snow {
                // A blizzard always blows.
                n.wind_to = n.wind_to.signum() * n.wind_to.abs().max(0.8);
            }
            n.wind_to = n.wind_to.clamp(-1.0, 1.0);
            if sky != was && sky > 0 && near {
                let (t, b) = match (sky, falls) {
                    (2, Falls::Snow) => {
                        ("A blizzard is coming", "You will not see far in it. Stay near a fire.")
                    }
                    (2, _) => {
                        ("A storm is coming", "Lightning looks for tall trees. The Dimmers will stay home.")
                    }
                    (_, Falls::Snow) => ("Snow", "Soft and silent. Even the Kin whisper."),
                    (_, Falls::Sand) => ("Sand-haze", "The dunes are on the move."),
                    _ => ("Rain", "The barley drinks and the ponds fill."),
                };
                self.toast(t, b, [170, 196, 230]);
            }
        }
        let n = &mut self.ext.nature;
        let want = match n.sky {
            2 => 1.0,
            1 => 0.6,
            _ => 0.0,
        };
        let w = &mut n.weather;
        w.rain += (want - w.rain).clamp(-0.05 * DT, 0.05 * DT);
        w.wind += (n.wind_to - w.wind).clamp(-0.04 * DT, 0.04 * DT);
        w.storm = n.sky == 2 && w.rain > 0.5;
        let t = self.time;
        let morning = !(0.1..=0.96).contains(&t);
        let fog = if n.fog_day == self.day && morning { 0.8 } else { 0.0 };
        w.fog += (fog - w.fog).clamp(-0.02 * DT, 0.05 * DT);
        // No lightning in the snow.
        if w.storm && falls != Falls::Snow {
            w.flash -= DT;
            if w.flash <= 0.0 {
                w.flash = self.rng.range(5.0, 16.0);
                if near {
                    self.lightning();
                }
            }
        } else {
            w.flash = 20.0;
        }
        if self.tick.is_multiple_of(10) && self.ext.nature.weather.rain > 0.3 {
            self.rain_falls();
        }
    }

    /// Rain grows crops and tops up pools; snow blankets the snow country.
    fn rain_falls(&mut self) {
        let k = self.tick as i32;
        for (r, _) in self.world.hot_regions().into_iter().filter(|k| k.1 == 0) {
            for s in 0..10 {
                let x = r * R + (hash2(k ^ (s * 7919), r) % R as u32) as i32;
                let top = self.world.surface_at(x);
                let falls = self.world.falls(x);
                if falls == Falls::Snow {
                    // It stays as ground only where it always has. Elsewhere it lies on the grass
                    // for the winter and melts (season.rs, drawn by gfx/season.rs).
                    let country = self.world.climate_at(x);
                    let stays = country == 1 || country == 6 && top < super::clime::COLD_ROW;
                    if s < 2
                        && stays
                        && self.world.get(x, top) == tile::GRASS
                        && self.world.get(x, top - 1) == tile::AIR
                    {
                        self.world.set(x, top, tile::SNOW);
                    }
                    continue;
                }
                if falls == Falls::Sand {
                    continue;
                }
                for y in top - 3..=top + 1 {
                    if self.world.get(x, y) == tile::BARLEY {
                        let m = self.world.meta(x, y);
                        if m < 3 && self.crop_pace(x, y) > self.rng.f() {
                            self.world.set_meta(x, y, m + 1);
                        }
                    }
                }
                // The highest water under open sky.
                if let Some(y) = (top - 2..top + 8).find(|y| self.world.liquid(x, *y).0 > 0) {
                    let (a, lava) = self.world.liquid(x, y);
                    // What falls on a full lake runs off as fast as it comes, and what falls on
                    // ice stays out of the water.
                    let brim = self.world.water_at(x).is_some_and(|w| y <= w.level) && a >= FULL;
                    let iced = (top - 3..y).any(|y| super::ice::is_ice(self.world.get(x, y)));
                    if lava || brim || iced || self.world.solid(x, y) {
                        continue;
                    }
                    if a < FULL {
                        self.world.set_liquid(x, y, (a + 8).min(FULL), false);
                        self.world.wake(x, y);
                    } else if !self.world.solid(x, y - 1)
                        && u8::from(self.world.solid(x - 1, y - 1)) + u8::from(self.world.solid(x + 1, y - 1))
                            > 0
                        && s < 3
                    {
                        self.world.set_liquid(x, y - 1, 6, false);
                        self.world.wake(x, y - 1);
                    }
                }
            }
        }
    }

    /// A bolt from the storm, into the tallest tree nearby if there is one.
    fn lightning(&mut self) {
        let px = self.player.body.pos.x.floor() as i32;
        let mut best: Option<(i32, i32, i32)> = None;
        for x in px - 45..=px + 45 {
            let base = self.world.surface_at(x) - 1;
            if self.world.get(x, base) != tile::TRUNK {
                continue;
            }
            let h = (0..40).take_while(|d| self.world.get(x, base - d) == tile::TRUNK).count() as i32;
            if h >= 6 && best.is_none_or(|b| h > b.2) {
                best = Some((x, base, h));
            }
        }
        let side = if self.rng.chance(0.5) { -1.0 } else { 1.0 };
        let (at, tree) = match best {
            Some((x, base, h)) if self.rng.chance(0.6) => {
                (vec2(x as f32 + 0.5, (base - h) as f32), Some((x, base)))
            }
            _ => {
                let x = px + self.rng.int(-40, 41);
                (vec2(x as f32 + 0.5, self.world.surface_at(x) as f32 - 0.5), None)
            }
        };
        self.fx.push(Fx::Burst { at, color: [240, 240, 255], n: 40, up: 8.0 });
        self.fx.push(Fx::Shake(0.5));
        self.fx_at(Sfx::Boom, at);
        self.noise(at, 1.4, false);
        if let Some((x, base)) = tree {
            self.fell(x, base, x as f32 + side, true);
            self.ext.felled = self.ext.felled.saturating_sub(1);
            self.fire_at(vec2(x as f32 + 0.5, base as f32 + 0.5));
            if self.near_sky() && self.tick.is_multiple_of(2) {
                self.say(at, "Struck!", [255, 250, 210]);
            }
        }
    }

    /// For the Dimmers, who would rather not walk through a storm.
    pub fn storm_on(&self) -> bool {
        self.ext.nature.weather.storm
    }

    // ---- fishing -------------------------------------------------------------------------------

    pub(super) fn fish(&mut self, input: &Input) {
        if !input.main_hit {
            return;
        }
        let at = self.player.body.center();
        let Some(line) = self.ext.nature.line else {
            // Cast in an arc toward the cursor.
            let hand = at + vec2(f32::from(self.player.facing) * 0.5, -0.4);
            let to = input.aim - hand;
            let v = to.normalize_or_zero() * (7.0 + to.length() * 1.1).min(20.0) + vec2(0.0, -5.0);
            self.ext.nature.line = Some(Line { bobber: hand, vel: v, wait: 99.0, lava: false });
            self.ext.nature.floating = false;
            self.ext.nature.flight = 0.0;
            self.fx_at(Sfx::Cast, at);
            self.player.swing = 1.0;
            return;
        };
        self.ext.nature.line = None;
        self.fx_at(Sfx::Splash, line.bobber);
        if !self.ext.nature.floating {
            return;
        }
        if line.wait > 0.0 {
            self.say(at - vec2(0.0, 1.6), "Too soon", [200, 210, 230]);
            return;
        }
        let what = self.catch(line);
        self.ext.nature.fished += 1;
        self.fx.push(Fx::Burst { at: line.bobber, color: [170, 210, 240], n: 14, up: 4.0 });
        self.fx.push(Fx::Got { id: what, n: 1 });
        self.fx_at(Sfx::Pickup, at);
        let left = self.player.bag.add(what, 1);
        self.drop_item(at, what, left);
        if what == item::CRATE || what == item::OLD_MAP {
            self.say(at - vec2(0.0, 1.6), item_def(what).label.clone(), [255, 220, 140]);
        }
    }

    fn rod_power(&self) -> Option<(ItemId, f32)> {
        let s = self.player.held()?;
        match item_def(s.id).kind {
            ItemKind::Rod(p) => Some((s.id, p)),
            _ => None,
        }
    }

    /// What comes up depends on the water, the rod and luck.
    fn catch(&mut self, line: Line) -> ItemId {
        let power = self.rod_power().map_or(1.0, |r| r.1);
        if line.lava {
            return *self.rng.pick(&[item::EMBERLING, item::EMBERLING, item::EMBERLING, item::OBSIDIAN]);
        }
        let luck = self.luck();
        let r = self.rng.f();
        if r < 0.08 + luck * 0.04 {
            return item::CRATE;
        }
        if r < 0.095 + luck * 0.05 + power * 0.003 {
            return item::OLD_MAP;
        }
        if self.rng.chance(0.10 / power) {
            return item::OLD_BOOT;
        }
        let (x, y) = (line.bobber.x as i32, line.bobber.y as i32);
        let biome = self.world.biome_at(x, y);
        let deep = self.world.layer_index(y) >= 2;
        let f = self.rng.f();
        match biome {
            BiomeId::Glowmoss | BiomeId::Chime => {
                if f < 0.7 {
                    item::GLOWFIN
                } else {
                    item::MUDCAT
                }
            }
            BiomeId::Drowned => {
                if f < 0.8 {
                    item::DEEPFISH
                } else {
                    item::GLOWFIN
                }
            }
            _ if deep => {
                if f < 0.7 {
                    item::DEEPFISH
                } else {
                    item::MUDCAT
                }
            }
            BiomeId::Surface if matches!(self.world.climate_at(x), 0 | 2) && f < 0.6 => item::TROUT,
            _ => item::MUDCAT,
        }
    }

    /// Counts connected cells of the same liquid, up to a cap.
    pub fn pool_size(&self, x: i32, y: i32, lava: bool, cap: usize) -> usize {
        let mut seen = std::collections::HashSet::new();
        let mut todo = vec![(x, y)];
        while let Some((x, y)) = todo.pop() {
            if seen.len() >= cap || seen.contains(&(x, y)) {
                continue;
            }
            let (a, l) = self.world.liquid(x, y);
            if a < 10 || l != lava {
                continue;
            }
            seen.insert((x, y));
            todo.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
        }
        seen.len()
    }

    /// Seconds until a bite, Terraria-style: rod, rain, the hour, the water and the Angler charm.
    fn bite_wait(&mut self, at: Vec2, lava: bool) -> f32 {
        let power = self.rod_power().map_or(1.0, |r| r.1);
        let size = self.pool_size(at.x as i32, at.y as i32, lava, 300);
        let t = self.time;
        let n = self.night_start();
        let twilight = !(0.08..=0.95).contains(&t) || (t > n - 0.08 && t < n + 0.03);
        let mut p = power * (size as f32 / 100.0).clamp(0.45, 1.0);
        if twilight {
            p *= 1.3;
        }
        if self.ext.nature.weather.rain > 0.3 && self.near_sky() {
            p *= 1.2;
        }
        if self.player.charm(super::db::Charm::Angler) {
            p *= 1.5;
        }
        (self.rng.range(5.0, 25.0) / p).max(1.2)
    }

    pub(super) fn line_tick(&mut self) {
        let Some(mut line) = self.ext.nature.line else { return };
        let me = self.player.body.center();
        let rod = self.rod_power();
        if rod.is_none() || self.player.dead > 0.0 || line.bobber.distance(me) > 30.0 {
            self.ext.nature.line = None;
            return;
        }
        let (bx, by) = (line.bobber.x.floor() as i32, line.bobber.y.floor() as i32);
        if !self.ext.nature.floating {
            self.ext.nature.flight += DT;
            line.vel.y += 30.0 * DT;
            line.bobber += line.vel * DT;
            let (a, lava) = self.world.liquid(bx, by);
            if a >= 20 {
                if lava && rod.is_some_and(|r| r.0 != item::ROD_EMBER) {
                    self.ext.nature.line = None;
                    self.fx.push(Fx::Burst { at: line.bobber, color: [255, 140, 60], n: 10, up: 3.0 });
                    self.say(me - vec2(0.0, 1.6), "The line burnt through", [255, 170, 120]);
                    return;
                }
                line.vel = Vec2::ZERO;
                line.lava = lava;
                line.wait = self.bite_wait(line.bobber, lava);
                self.ext.nature.floating = true;
                self.fx_at(Sfx::Splash, line.bobber);
                self.fx.push(Fx::Burst { at: line.bobber, color: [170, 210, 240], n: 8, up: 2.0 });
            } else if self.world.solid(bx, by) || self.ext.nature.flight > 3.0 {
                self.ext.nature.line = None;
                self.fx.push(Fx::Burst { at: line.bobber, color: [200, 190, 170], n: 4, up: 1.0 });
                return;
            }
            self.ext.nature.line = Some(line);
            return;
        }
        // Floating: ride the top of the water.
        let mut y = by;
        while self.world.liquid(bx, y - 1).0 > 0 && y > by - 4 {
            y -= 1;
        }
        let (a, _) = self.world.liquid(bx, y);
        if a == 0 {
            self.ext.nature.line = None;
            return;
        }
        let before = line.wait;
        line.wait -= DT;
        if before > 0.0 && line.wait <= 0.0 {
            self.fx_at(Sfx::Nibble, line.bobber);
            self.fx.push(Fx::Burst { at: line.bobber, color: [190, 220, 245], n: 6, up: 2.5 });
        }
        if line.wait < -WINDOW {
            self.say(line.bobber - vec2(0.0, 1.0), "It got away", [200, 210, 230]);
            line.wait = self.bite_wait(line.bobber, line.lava);
        }
        let level = y as f32 + 1.0 - f32::from(a) / f32::from(FULL);
        let dip = if line.wait < 0.0 { 0.35 } else { 0.0 };
        let bob = (self.tick as f32 * 0.08).sin() * 0.05;
        line.bobber.y = level + 0.05 + bob + dip;
        self.ext.nature.line = Some(line);
    }

    // ---- crates, maps and lures ----------------------------------------------------------------

    pub(super) fn use_trick(&mut self, t: &Trick) {
        let at = self.player.body.center();
        let used = match t {
            Trick::Crate => {
                self.open_crate(at);
                true
            }
            Trick::Map => self.read_map(),
            Trick::Lure(name, climate) => self.lure(name, *climate),
        };
        if used {
            self.player.bag.take_slot(self.player.sel, 1);
        } else {
            self.fx_at(Sfx::Deny, at);
        }
    }

    fn open_crate(&mut self, at: Vec2) {
        let l = self.world.layer_index(at.y as i32).min(4);
        let luck = self.luck();
        self.fx_at(Sfx::Chest, at);
        self.fx.push(Fx::Ring { at, r: 5.0, color: [0.6, 0.85, 1.0], ping: false });
        let rolls = 2 + i32::from(self.rng.chance(luck));
        for _ in 0..rolls {
            self.loot(at, 0);
        }
        let bars =
            [item::COPPER_BAR, item::SILVER_BAR, item::DEEPSTEEL_BAR, item::EMBER_BAR, item::HEART_BAR];
        let n = self.rng.int(2, 5) as u32;
        self.drop_item(at, bars[l], n);
        if self.rng.chance(0.3) {
            let t =
                *self.rng.pick(&[item::TONIC_SIGHT, item::TONIC_SWIFT, item::TONIC_MIGHT, item::TONIC_RED]);
            self.drop_item(at, t, 1);
        }
        if self.rng.chance(0.10 + luck * 0.2) {
            let c = self.world.climate_at(at.x as i32);
            self.drop_item(at, lure_for(c), 1);
        }
        if self.rng.chance(0.08) {
            self.drop_item(at, item::OLD_MAP, 1);
        }
    }

    fn map_worthy(k: PlaceKind) -> bool {
        matches!(
            k,
            PlaceKind::Camp
                | PlaceKind::Vault
                | PlaceKind::Shrine
                | PlaceKind::Lake
                | PlaceKind::Gallery
                | PlaceKind::Garden
                | PlaceKind::Bones
                | PlaceKind::Hut
        )
    }

    /// Picks an undiscovered place two to six regions away. Land that does not exist yet is made on
    /// another thread first and read a moment later.
    fn read_map(&mut self) -> bool {
        if self.ext.nature.map.is_some() {
            return false;
        }
        let me = self.player.body.pos.x.div_euclid(R as f32) as i32;
        let mut far: Vec<i32> = (2..=6).flat_map(|d| [me - d, me + d]).collect();
        // Shuffle deterministically.
        for i in (1..far.len()).rev() {
            let j = self.rng.int(0, i as i32 + 1) as usize;
            far.swap(i, j);
        }
        let known = self.world.known_regions();
        let ready = far.iter().copied().find(|r| {
            known.contains(&(*r, 0))
                && self
                    .world
                    .places
                    .iter()
                    .any(|p| !p.found && Self::map_worthy(p.kind) && p.x.div_euclid(R) == *r)
        });
        let at = self.player.body.center();
        self.fx_at(Sfx::Whisper, at);
        if let Some(r) = ready.or_else(|| far.iter().copied().find(|r| !known.contains(&(*r, 0)))) {
            if !known.contains(&(r, 0)) {
                super::worldgen::prepare(&self.world, (r, 0));
            }
            self.ext.nature.map = Some((r, if known.contains(&(r, 0)) { 0.0 } else { 1.5 }));
            self.say(at - vec2(0.0, 1.6), "Reading the map...", [230, 210, 170]);
            true
        } else {
            self.toast("Old Map", "Everywhere it shows, you have already been.", [210, 190, 150]);
            false
        }
    }

    fn read_map_in(&mut self, r: i32) {
        self.world.ensure((r, 0));
        let me = self.player.body.center();
        let pick = (0..self.world.places.len()).find(|i| {
            let p = &self.world.places[*i];
            !p.found && Self::map_worthy(p.kind) && p.x.div_euclid(R) == r
        });
        let Some(i) = pick else {
            self.toast("Old Map", "Too faded to read. You keep it anyway.", [210, 190, 150]);
            let left = self.player.bag.add(item::OLD_MAP, 1);
            self.drop_item(me, item::OLD_MAP, left);
            return;
        };
        self.world.places[i].found = true;
        let (name, x, y) = {
            let p = &self.world.places[i];
            (p.name.clone(), p.x, p.y)
        };
        for ty in y - 9..=y + 9 {
            for tx in x - 14..=x + 14 {
                if (tx - x).pow(2) / 3 + (ty - y).pow(2) < 70 {
                    self.world.see(tx, ty);
                }
            }
        }
        let dx = x - me.x as i32;
        let side = if dx < 0 { "west" } else { "east" };
        let depth = self.world.depth_m(y as f32);
        let deep = if depth > 4 { format!(", {depth} fathoms down") } else { String::new() };
        let body = format!("{name}: {} paces {side}{deep}. It is on your map now.", dx.abs());
        self.chronicle.push((
            self.day,
            format!("An old map showed the way to {name}."),
            super::tales::Tone::Wonder,
        ));
        self.toast("Old Map", body, [230, 210, 160]);
    }

    /// Calls a great beast, if this is the kind of place it lives.
    fn lure(&mut self, name: &str, want: u8) -> bool {
        let me = self.player.body.center();
        let px = me.x.floor() as i32;
        let label = db().creatures[creature(name) as usize].label.clone();
        let here = self.world.climate_at(px);
        let open = self.open_sky(self.player.body.pos);
        let busy = self.siege.is_some() || self.ext.nature.giant.is_some();
        if busy {
            self.toast(label, "Not now. Something else has your attention.", [220, 190, 160]);
            return false;
        }
        if want == 9 {
            if !open || !self.is_night() {
                self.toast(label, "Only answers under the open sky, at night.", [220, 190, 160]);
                return false;
            }
        } else if !open || !climate_ok(want, here) {
            let way = (1..200)
                .flat_map(|k| [px - k * 25, px + k * 25])
                .find(|x| climate_ok(want, self.world.climate_at(*x)));
            let body = match way {
                Some(x) if open => {
                    let side = if x < px { "west" } else { "east" };
                    format!(
                        "It lives in {}. The nearest is about {} paces {side}.",
                        COUNTRY[want as usize % 4],
                        (x - px).abs()
                    )
                }
                _ => format!("It answers only under the sky of {}.", COUNTRY[want as usize % 4]),
            };
            self.toast(label, body, [220, 190, 160]);
            return false;
        }
        let side = if self.rng.chance(0.5) { -1.0 } else { 1.0 };
        let x = me.x + side * 34.0;
        let kind = creature(name);
        let d = &db().creatures[kind as usize];
        let ground = self.world.surface_at(x as i32) as f32;
        let mut at = match name {
            "moth_regent" => vec2(me.x + side * 26.0, me.y - 12.0),
            "dune_maw" => vec2(me.x + side * 18.0, ground + d.h + 4.0),
            _ => vec2(x, ground),
        };
        if name != "dune_maw" && name != "moth_regent" {
            let mut b = Body::new(at, d.w, d.h);
            while !b.fits(&self.world) && b.pos.y > ground - 30.0 {
                b.pos.y -= 1.0;
            }
            at = b.pos;
        }
        let i = self.spawn_mob(kind, at, false);
        self.mobs[i].goal = Some(me);
        self.mobs[i].mind = 30.0;
        self.mobs[i].cd = 2.0;
        if name == "dune_maw" {
            self.mobs[i].phase = TUNNEL;
        }
        let id = self.mobs[i].id;
        self.ext.nature.giant = Some(id);
        let body = match name {
            "thunderhog" => "The ground drums. Something heavy smelled the tart, and it does not share.",
            "rime_mother" => "One howl, and then many. She has come for her pup, and she brought family.",
            "dune_maw" => "The sand has started listening to your feet. Keep them moving.",
            _ => "Every flame on the hill leans one way. She is coming to the candle.",
        };
        self.toast(label, body, [255, 150, 110]);
        self.fx_at(Sfx::Boom, me);
        self.fx_at(Sfx::Roar, at);
        self.fx.push(Fx::Shake(0.6));
        self.fx.push(Fx::Ring { at: me, r: 18.0, color: [1.0, 0.55, 0.35], ping: false });
        true
    }

    /// Under the open sky: near the top of the land with nothing solid overhead but leaves.
    pub fn open_sky(&self, feet: Vec2) -> bool {
        let x = feet.x.floor() as i32;
        let head = (feet.y - 1.7).floor() as i32;
        feet.y < self.world.surface_at(x) as f32 + 12.0
            && (1..=24).all(|d| self.world.get(x, head - d) == tile::LEAVES || !self.world.solid(x, head - d))
    }

    /// Called whenever a creature dies, by any cause.
    pub(super) fn mob_fallen(&mut self, i: usize) {
        let (kind, c, id) = (self.mobs[i].kind, self.mobs[i].body.center(), self.mobs[i].id);
        let d = &db().creatures[kind as usize];
        if GIANTS.contains(&d.name.as_str()) {
            let n = &mut self.ext.nature;
            n.giants += 1;
            if !n.beaten.contains(&d.name) {
                n.beaten.push(d.name.clone());
            }
            if n.giant == Some(id) {
                n.giant = None;
            }
            self.chronicle.push((
                self.day,
                format!("{} was brought down.", d.label),
                super::tales::Tone::Fight,
            ));
            self.toast(d.label.clone(), "Brought down. The hill breathes out.", [255, 200, 130]);
            self.fx_at(Sfx::Gong, c);
            return;
        }
        let surface = c.y < self.world.surface_at(c.x as i32) as f32 + 12.0;
        if self.ext.nature.night == Night::Kiln && surface && d.dmg > 0.0 && !d.boss {
            self.ext.nature.night_slain += 1;
            // Everything is carrying something tonight.
            for (it, n, p) in &d.drop_ids {
                if self.rng.chance(*p) {
                    self.drop_item(c, *it, *n);
                }
            }
            if self.rng.chance(0.3) {
                let it = *self.rng.pick(&[
                    item::AMBER,
                    item::GLOWDUST,
                    item::QUARTZ,
                    item::GARNET,
                    item::EMBERBLOOM,
                ]);
                self.drop_item(c, it, 2);
            }
            if self.rng.chance(0.04) {
                let l = lure_for(self.world.climate_at(c.x as i32));
                self.drop_item(c, l, 1);
            }
            self.fx.push(Fx::Burst { at: c, color: [255, 120, 70], n: 12, up: 4.0 });
        }
    }

    // ---- great beasts --------------------------------------------------------------------------

    fn mind(&mut self, id: u32) -> Mind {
        if let Some(m) = self.ext.nature.minds.iter().find(|m| m.id == id) {
            *m
        } else {
            let m = Mind { id, act: 0, n: 0 };
            self.ext.nature.minds.push(m);
            m
        }
    }
    fn set_mind(&mut self, m: Mind) {
        if let Some(x) = self.ext.nature.minds.iter_mut().find(|x| x.id == m.id) {
            *x = m;
        }
    }

    /// A ring of force along the ground: hurts whoever stands on it.
    fn shockwave(&mut self, at: Vec2, r: f32, dmg: f32, cause: &str) {
        self.fx.push(Fx::Ring { at, r, color: [1.0, 0.6, 0.4], ping: false });
        self.fx.push(Fx::Burst { at, color: [170, 150, 130], n: (r * 4.0) as u32, up: 4.0 });
        self.fx.push(Fx::Shake(0.25 + r * 0.06));
        self.fx_at(Sfx::Boom, at);
        let on = |p: &Player| {
            let b = &p.body;
            b.ground && (b.pos.x - at.x).abs() < r && (b.pos.y - at.y).abs() < 2.5
        };
        self.hurt_people(on, dmg, at, cause);
        for k in 0..self.kin.len() {
            let b = &self.kin[k].body;
            if b.ground && (b.pos.x - at.x).abs() < r && (b.pos.y - at.y).abs() < 2.5 {
                self.hurt_kin(k, dmg * 0.6, cause);
            }
        }
    }

    /// Patterns of the lured beasts, each with a tell before it strikes.
    pub(super) fn giant_think(&mut self, i: usize, to: Vec2) {
        let id = self.mobs[i].id;
        let mut mind = self.mind(id);
        let name = self.mobs[i].def().name.as_str();
        let me = self.player.body.center();
        let daylight = self.daylight();
        let dist = to.length();
        let r = self.rng.f();
        let w = &self.world;
        let m = &mut self.mobs[i];
        let d = m.def();
        let c = m.body.center();
        let rage = 1.0 + (1.0 - m.hp / d.hp).max(0.0) * 0.6;
        let dir = to.normalize_or_zero();
        let mut step = Move { step_up: true, ..Default::default() };
        let mut shots: Vec<(ShotKind, Vec2, f32, f32)> = vec![];
        let mut waves: Vec<(Vec2, f32, f32)> = vec![];
        let mut bursts: Vec<(Vec2, [u8; 3], u32, f32)> = vec![];
        let mut sounds: Vec<Sfx> = vec![];
        let mut wolves = 0;
        let mut blind = false;
        let mut erupt = None;
        let mut leave = false;
        let foot = m.body.pos;
        let tick = (m.t * 60.0) as u32;
        let walk_on = |m: &mut Mob, want: f32, k: f32| {
            m.body.vel.x += (want - m.body.vel.x) * k;
            m.body.vel.y += GRAVITY * DT;
        };
        match name {
            "thunderhog" => {
                const CHARGE: u8 = 0;
                const LEAP: u8 = 1;
                match m.phase {
                    WALK => {
                        if to.x.abs() > 0.5 {
                            m.facing = to.x.signum() as i8;
                        }
                        walk_on(m, f32::from(m.facing) * d.speed * 0.5 * rage, 0.08);
                        if m.body.ground && m.body.wall != 0 {
                            m.body.vel.y = -16.0;
                        }
                        if m.cd <= 0.0 && dist < 22.0 {
                            m.phase = WIND;
                            mind.act = if m.hp < d.hp * 0.6 && mind.n % 3 == 2 { LEAP } else { CHARGE };
                            m.cd = 0.85 / rage.sqrt();
                            sounds.push(Sfx::Growl);
                        }
                    }
                    WIND => {
                        walk_on(m, 0.0, 0.2);
                        if to.x.abs() > 0.5 {
                            m.facing = to.x.signum() as i8;
                        }
                        // Pawing the ground.
                        if tick.is_multiple_of(8) {
                            bursts.push((
                                foot - vec2(f32::from(m.facing) * 0.8, 0.1),
                                [160, 130, 100],
                                4,
                                3.0,
                            ));
                        }
                        if m.cd <= 0.0 {
                            m.phase = ACT;
                            mind.n += 1;
                            if mind.act == LEAP {
                                m.body.vel = vec2(to.x.clamp(-12.0, 12.0) * 1.1, -21.0);
                                m.cd = 2.0;
                            } else {
                                m.cd = 1.7;
                            }
                            sounds.push(Sfx::Roar);
                        }
                    }
                    ACT if mind.act == LEAP => {
                        m.body.vel.y += GRAVITY * DT;
                        if m.body.landed > 8.0 {
                            waves.push((foot, 7.0, d.dmg * 0.9));
                            m.phase = REST;
                            m.cd = 1.1;
                        } else if m.cd <= 0.0 {
                            m.phase = REST;
                            m.cd = 0.6;
                        }
                    }
                    ACT => {
                        walk_on(m, f32::from(m.facing) * d.speed * 3.0, 0.3);
                        if tick.is_multiple_of(18) && m.body.ground {
                            waves.push((foot, 2.6, d.dmg * 0.45));
                        }
                        if m.body.wall != 0 {
                            // Head first into something that did not move.
                            m.phase = DIZZY;
                            m.cd = 2.6;
                            m.stun = 2.6;
                            m.body.vel = vec2(f32::from(-m.facing) * 4.0, -5.0);
                            waves.push((foot, 3.0, d.dmg * 0.4));
                        } else if m.cd <= 0.0 {
                            m.phase = REST;
                            m.cd = 0.8;
                        }
                    }
                    DIZZY => {
                        walk_on(m, 0.0, 0.1);
                        if tick.is_multiple_of(12) {
                            bursts.push((c - vec2(0.0, d.h * 0.7), [255, 240, 140], 3, 1.0));
                        }
                        if m.cd <= 0.0 {
                            m.phase = WALK;
                            m.cd = 0.8;
                        }
                    }
                    _ => {
                        walk_on(m, 0.0, 0.12);
                        if m.cd <= 0.0 {
                            m.phase = WALK;
                            m.cd = 1.3 / rage;
                        }
                    }
                }
            }
            "rime_mother" => {
                const HOWL: u8 = 0;
                const BREATH: u8 = 1;
                const LEAP: u8 = 2;
                if m.phase != ACT && to.x.abs() > 0.5 {
                    m.facing = to.x.signum() as i8;
                }
                match m.phase {
                    WALK => {
                        let want = if to.x.abs() > 8.0 {
                            to.x.signum()
                        } else if to.x.abs() < 4.0 {
                            -to.x.signum() * 0.6
                        } else {
                            0.0
                        };
                        walk_on(m, want * d.speed * 0.7, 0.08);
                        if m.body.ground && m.body.wall != 0 {
                            m.body.vel.y = -16.0;
                        }
                        if m.cd <= 0.0 && dist < 22.0 {
                            m.phase = WIND;
                            mind.act = match mind.n % 4 {
                                0 => HOWL,
                                2 => LEAP,
                                _ => BREATH,
                            };
                            m.cd = [1.0, 0.8, 0.6][mind.act as usize] / rage.sqrt();
                            if mind.act == HOWL {
                                sounds.push(Sfx::Growl);
                                bursts.push((c, [200, 230, 255], 16, 3.0));
                            }
                        }
                    }
                    WIND => {
                        walk_on(m, 0.0, 0.2);
                        if mind.act == BREATH && tick.is_multiple_of(5) {
                            bursts.push((
                                c + vec2(f32::from(m.facing) * d.w * 0.5, -0.3),
                                [210, 235, 255],
                                3,
                                1.0,
                            ));
                        }
                        if m.cd <= 0.0 {
                            m.phase = ACT;
                            mind.n += 1;
                            match mind.act {
                                HOWL => {
                                    wolves = 2;
                                    sounds.push(Sfx::Roar);
                                    m.cd = 0.5;
                                }
                                LEAP => {
                                    m.body.vel = vec2(to.x.clamp(-14.0, 14.0) * 1.2, -19.0);
                                    m.cd = 1.8;
                                }
                                _ => m.cd = 1.3,
                            }
                        }
                    }
                    ACT => {
                        walk_on(m, if mind.act == LEAP { m.body.vel.x } else { 0.0 }, 0.2);
                        if mind.act == BREATH && tick.is_multiple_of(5) {
                            let a = dir.to_angle() + (m.t * 9.0).sin() * 0.35;
                            let mouth = c + vec2(f32::from(m.facing) * d.w * 0.5, -0.3);
                            shots.push((ShotKind::Note, Vec2::from_angle(a) * 13.0, d.dmg * 0.45, 1.1));
                            bursts.push((mouth, [220, 240, 255], 2, 1.0));
                        }
                        if mind.act == LEAP && m.body.landed > 8.0 {
                            waves.push((foot, 5.0, d.dmg * 0.7));
                            m.phase = REST;
                            m.cd = 0.9;
                        } else if m.cd <= 0.0 {
                            m.phase = REST;
                            m.cd = 0.9;
                        }
                    }
                    _ => {
                        walk_on(m, 0.0, 0.12);
                        if m.cd <= 0.0 {
                            m.phase = WALK;
                            m.cd = 1.2 / rage;
                        }
                    }
                }
            }
            "dune_maw" => {
                let sand = [222, 196, 140];
                match m.phase {
                    WALK => {
                        if to.x.abs() > 0.5 {
                            m.facing = to.x.signum() as i8;
                        }
                        walk_on(m, f32::from(m.facing) * d.speed * 0.25, 0.06);
                        if m.cd <= 0.0 && dist < 26.0 {
                            mind.n += 1;
                            if mind.n.is_multiple_of(3) {
                                m.phase = WIND;
                                m.cd = 0.7;
                                sounds.push(Sfx::Growl);
                            } else {
                                m.phase = DIVE;
                                m.cd = 2.5;
                                sounds.push(Sfx::Crumble);
                            }
                        }
                    }
                    WIND => {
                        walk_on(m, 0.0, 0.2);
                        if m.cd <= 0.0 {
                            m.phase = ACT;
                            m.cd = 0.5;
                            for k in -2..=2i32 {
                                let v = vec2(
                                    to.x.clamp(-14.0, 14.0) * 0.9 + k as f32 * 1.5,
                                    -9.0 - k.abs() as f32,
                                );
                                shots.push((ShotKind::Spit, v, d.dmg * 0.4, 3.0));
                            }
                        }
                    }
                    ACT => {
                        walk_on(m, 0.0, 0.2);
                        if m.cd <= 0.0 {
                            m.phase = REST;
                            m.cd = 0.6;
                        }
                    }
                    DIVE => {
                        step.no_clip = true;
                        m.body.vel = vec2(0.0, 7.0);
                        let top = w.surface_at(foot.x as i32) as f32;
                        if tick.is_multiple_of(4) {
                            bursts.push((vec2(foot.x, top - 0.2), sand, 5, 4.0));
                        }
                        if foot.y - d.h > top + 2.0 || m.cd <= 0.0 {
                            m.phase = TUNNEL;
                            m.cd = 3.0;
                        }
                    }
                    TUNNEL => {
                        step.no_clip = true;
                        let x = me.x;
                        let want_y = w.surface_at(x as i32) as f32 + d.h + 3.0;
                        let v = (vec2(x, want_y) - foot).clamp_length_max(d.speed * 1.1);
                        m.body.vel += (v - m.body.vel) * 0.15;
                        let top = w.surface_at(foot.x as i32) as f32;
                        if tick.is_multiple_of(15) {
                            bursts.push((vec2(foot.x, top - 0.1), sand, 2, 1.0));
                        }
                        if (foot.x - x).abs() < 0.8 || m.cd <= 0.0 {
                            m.phase = WARN;
                            m.cd = 1.1 / rage.sqrt();
                            m.body.vel = Vec2::ZERO;
                            sounds.push(Sfx::Crumble);
                        }
                    }
                    WARN => {
                        step.no_clip = true;
                        m.body.vel = Vec2::ZERO;
                        let top = w.surface_at(foot.x as i32) as f32;
                        if tick.is_multiple_of(3) {
                            let dx = (r - 0.5) * d.w;
                            bursts.push((vec2(foot.x + dx, top - 0.2), sand, 4, 7.0));
                        }
                        if m.cd <= 0.0 {
                            m.phase = RISE;
                            mind.act = 1;
                            m.body.vel = vec2(0.0, -22.0);
                            m.cd = 3.0;
                            erupt = Some(vec2(foot.x, top));
                            sounds.push(Sfx::Roar);
                        }
                    }
                    RISE => {
                        // Straight up through the ground, then a leap clear of it.
                        let free = m.body.fits(w);
                        if free {
                            if mind.act == 1 {
                                m.body.vel.y = -12.0;
                                mind.act = 0;
                            }
                            m.body.vel.y += GRAVITY * DT;
                        } else {
                            step.no_clip = true;
                            m.body.vel = vec2(0.0, -22.0);
                            mind.act = 1;
                        }
                        if free && m.body.landed > 4.0 || m.cd <= 0.0 {
                            m.phase = REST;
                            m.cd = 1.7;
                        }
                    }
                    _ => {
                        walk_on(m, 0.0, 0.12);
                        if m.cd <= 0.0 {
                            m.phase = WALK;
                            m.cd = 1.0 / rage;
                        }
                    }
                }
            }
            _ => {
                // The Moth Regent.
                const SPIRAL: u8 = 0;
                const DUST: u8 = 1;
                const SWOOP: u8 = 2;
                step.no_clip = true;
                if m.phase != ACT && to.x.abs() > 0.5 {
                    m.facing = to.x.signum() as i8;
                }
                if daylight > 0.75 && m.phase != DIZZY {
                    m.phase = DIZZY;
                    m.cd = 3.0;
                }
                match m.phase {
                    WALK => {
                        let hover = to + vec2((m.t * 0.7).sin() * 6.0, -7.0);
                        let want = hover.clamp_length_max(1.0) * d.speed * rage;
                        m.body.vel += (want - m.body.vel) * 0.05;
                        if tick.is_multiple_of(40) {
                            bursts.push((c, [230, 210, 170], 4, -1.0));
                        }
                        if m.cd <= 0.0 && dist < 26.0 {
                            m.phase = WIND;
                            mind.act = [SPIRAL, SWOOP, DUST, SWOOP][mind.n as usize % 4];
                            m.cd = 0.7 / rage.sqrt();
                            sounds.push(Sfx::Growl);
                        }
                    }
                    WIND => {
                        m.body.vel *= 0.9;
                        if tick.is_multiple_of(4) {
                            let col = if mind.act == DUST { [230, 220, 190] } else { [255, 170, 80] };
                            bursts.push((c + vec2((r - 0.5) * d.w * 1.4, 0.0), col, 3, 1.0));
                        }
                        if m.cd <= 0.0 {
                            m.phase = ACT;
                            mind.n += 1;
                            match mind.act {
                                SPIRAL => m.cd = 2.0,
                                DUST => {
                                    m.cd = 0.6;
                                    blind = dist < 11.0;
                                    bursts.push((c, [235, 225, 195], 50, 2.0));
                                }
                                _ => {
                                    m.body.vel = dir * 21.0;
                                    m.cd = 0.9;
                                    sounds.push(Sfx::Roar);
                                }
                            }
                        }
                    }
                    ACT => {
                        if mind.act == SPIRAL {
                            m.body.vel *= 0.9;
                            if tick.is_multiple_of(6) {
                                for k in 0..2 {
                                    let a = m.t * 5.0 + k as f32 * std::f32::consts::PI;
                                    shots.push((ShotKind::Spit, Vec2::from_angle(a) * 8.0, d.dmg * 0.4, 2.2));
                                }
                            }
                        }
                        let floor = w.solid(foot.x as i32, (foot.y + 0.2) as i32);
                        if mind.act == SWOOP && floor {
                            m.body.vel *= 0.2;
                            m.cd = 0.0;
                        }
                        if m.cd <= 0.0 {
                            m.phase = REST;
                            m.cd = if mind.act == SWOOP { 1.8 } else { 1.0 };
                        }
                    }
                    DIZZY => {
                        // The dawn sends her home.
                        m.body.vel += (vec2(f32::from(m.facing) * 4.0, -9.0) - m.body.vel) * 0.05;
                        if m.cd <= 0.0 {
                            leave = true;
                        }
                    }
                    _ => {
                        // Winded, she sinks into reach.
                        let want = (to - vec2(f32::from(m.facing) * 1.5, 0.4)) * 2.5;
                        m.body.vel += (want.clamp_length_max(6.0) - m.body.vel) * 0.08;
                        if m.cd <= 0.0 {
                            m.phase = WALK;
                            m.cd = 1.2 / rage;
                        }
                    }
                }
            }
        }
        m.body.step(w, step);
        if leave {
            m.hp = 0.0;
        }
        let label = d.label.clone();
        self.set_mind(mind);
        for (k, v, dmg, life) in shots {
            let mut s = Shot::new(k, c, v, dmg, false);
            s.life = life;
            self.shots.push(s);
        }
        for (at, col, n, up) in bursts {
            self.fx.push(Fx::Burst { at, color: col, n, up });
        }
        for s in sounds {
            self.fx_at(s, c);
        }
        let cause = format!("Trampled by {label}.");
        for (at, r, dmg) in waves {
            self.shockwave(at, r, dmg, &cause);
        }
        if let Some(at) = erupt {
            self.fx.push(Fx::Burst { at, color: [222, 196, 140], n: 60, up: 12.0 });
            self.fx.push(Fx::Shake(0.7));
            let w = d.w * 0.5 + 1.0;
            let over = |p: &Player| (p.body.pos.x - at.x).abs() < w && (p.body.pos.y - at.y).abs() < 3.0;
            self.hurt_people(over, d.dmg * 1.1, at + vec2(0.0, 2.0), "Swallowed by the Dune Maw.");
        }
        if blind {
            self.ext.nature.blind = 5.0;
            self.say(me - vec2(0.0, 1.8), "Dust in your eyes!", [235, 225, 195]);
        }
        if leave {
            self.ext.nature.giant = None;
            self.toast(label, "The dawn sends her home. She will come to a candle again.", [230, 200, 160]);
        }
        if wolves > 0 {
            let near = self.mobs.iter().filter(|m| m.def().name == "frostwolf" && m.raider).count();
            for _ in 0..wolves.min(4usize.saturating_sub(near)) {
                let k = self.spawn_mob(creature("frostwolf"), c, true);
                self.mobs[k].body.vel = vec2(self.rng.range(-7.0, 7.0), -9.0);
                self.mobs[k].goal = Some(me);
                self.mobs[k].mind = 30.0;
            }
        }
    }

    // ---- fire ----------------------------------------------------------------------------------

    pub(super) fn fire_at(&mut self, at: Vec2) {
        let (cx, cy) = (at.x.floor() as i32, at.y.floor() as i32);
        for dx in -2..=2 {
            let x = cx + dx;
            let Some(y) = (cy - 2..cy + 5).find(|y| !self.world.solid(x, *y) && self.world.solid(x, y + 1))
            else {
                continue;
            };
            let (a, lava) = self.world.liquid(x, y);
            if a > 30 && !lava {
                continue;
            }
            if matches!(self.world.get(x, y), tile::TALLGRASS | tile::FLOWER) {
                self.world.set(x, y, tile::AIR);
            }
            let left = 4.0 + self.rng.range(0.0, 2.0) - dx.abs() as f32 * 0.4;
            self.ext.nature.fires.push(Flame { at: tile_center(x, y), left });
        }
        let n = self.ext.nature.fires.len();
        if n > 60 {
            self.ext.nature.fires.drain(0..n - 60);
        }
        self.fx.push(Fx::Burst { at, color: [255, 150, 60], n: 30, up: 5.0 });
        self.fx_at(Sfx::Boom, at);
        self.noise(at, 0.8, false);
    }

    fn fires_tick(&mut self) {
        if self.ext.nature.fires.is_empty() {
            return;
        }
        let rain = self.ext.nature.weather.rain;
        let mut fires = std::mem::take(&mut self.ext.nature.fires);
        for f in &mut fires {
            let (x, y) = (f.at.x.floor() as i32, f.at.y.floor() as i32);
            let open = y < self.world.surface_at(x) + 2;
            f.left -= DT * if open { 1.0 + rain * 1.5 } else { 1.0 };
            let (a, lava) = self.world.liquid(x, y);
            if a > 20 && !lava {
                f.left = 0.0;
                self.fx.push(Fx::Burst { at: f.at, color: [200, 200, 210], n: 6, up: 2.0 });
            }
        }
        fires.retain(|f| f.left > 0.0);
        let k = self.tick;
        for (j, f) in fires.iter().enumerate() {
            if (k + j as u64).is_multiple_of(7) {
                self.fx.push(Fx::Burst {
                    at: f.at,
                    color: [255, 140 + (j as u8 % 5) * 20, 50],
                    n: 2,
                    up: 3.0,
                });
            }
        }
        if k.is_multiple_of(15) {
            for f in &fires {
                for i in 0..self.mobs.len() {
                    let m = &self.mobs[i];
                    if m.hp > 0.0 && !m.def().lavaproof && m.body.dist_to_box(f.at) < 0.7 {
                        self.hurt_mob(i, 6.0, f.at, 0.0, true);
                        self.mobs[i].burn = self.mobs[i].burn.max(3.0);
                    }
                }
                self.hurt_people(|p| p.body.dist_to_box(f.at) < 0.45, 5.0, f.at, "Stood in the fire.");
                for i in 0..self.kin.len() {
                    if self.kin[i].downed <= 0.0 && self.kin[i].body.dist_to_box(f.at) < 0.45 {
                        self.hurt_kin(i, 4.0, "Caught in a fire.");
                    }
                }
            }
        }
        // Burning ground lights up anything sleeping nearby too.
        fires.retain(|f| f.left > 0.0);
        self.ext.nature.fires = fires;
    }

    // ---- nights --------------------------------------------------------------------------------

    /// Announces and runs the nights that are not like the others. Called by the director.
    pub(super) fn night_tick(&mut self) {
        let dusk = self.night_start();
        let before = self.time - DT / DAY_SECS;
        let call = dusk - 0.04;
        let n = &mut self.ext.nature;
        if n.next_night == 0 {
            n.next_night = self.day.max(3) + 1;
        }
        if self.time >= call && before < call {
            let tide = self.day == self.next_tide || self.tide.is_some() || self.siege.is_some();
            if self.day >= self.ext.nature.next_night && !tide && self.ext.nature.night == Night::Plain {
                let wick = self.rng.chance(0.5);
                self.ext.nature.next_night = self.day + self.rng.int(4, 8) as u32;
                self.begin_night(if wick { Night::Wick } else { Night::Kiln });
            }
        }
        let n = &self.ext.nature;
        if n.night == Night::Plain {
            return;
        }
        let on = self.time >= call - 0.01 && self.time < 0.97;
        if !on {
            self.end_night();
            return;
        }
        if n.night == Night::Wick {
            if !n.star_done && self.time > 0.84 && self.time < 0.9 {
                self.ext.nature.star_done = true;
                self.star_falls();
            }
            if self.tick.is_multiple_of(30) && self.ext.nature.wisps.len() < 24 && self.near_sky() {
                let x = self.player.body.pos.x + self.rng.range(-30.0, 30.0);
                let y = self.world.surface_at(x as i32) as f32 - 0.5;
                let vel = vec2(self.rng.range(-0.4, 0.4), -self.rng.range(0.6, 1.4));
                let life = self.rng.range(12.0, 24.0);
                self.ext.nature.wisps.push(Wisp { at: vec2(x, y), vel, life });
            }
        }
    }

    fn begin_night(&mut self, kind: Night) {
        let n = &mut self.ext.nature;
        n.night = kind;
        n.night_slain = 0;
        n.star_done = false;
        let me = self.player.body.center();
        if kind == Night::Kiln {
            self.toast(
                "The Kiln Moon",
                "The moon has the colour of a forge mouth. Everything with teeth is out tonight, and carrying something.",
                [255, 110, 70],
            );
            self.fx_at(Sfx::Gong, me);
        } else {
            self.toast(
                "Wickwake",
                "Old lights rise from where the old folk once stood. Nothing will hunt tonight.",
                [190, 220, 255],
            );
            self.fx_at(Sfx::Welcome, me);
            let day = self.day;
            for k in &mut self.kin {
                k.spirits = (k.spirits + 20.0).min(100.0);
                k.remember(day, "We watched the old lights rise.");
            }
            // The hunters on the hill go quiet and fade.
            for m in &mut self.mobs {
                let d = m.def();
                let up = m.body.pos.y < self.world.surface_at(m.body.pos.x as i32) as f32 + 6.0;
                if up && !m.raider && !d.boss && d.dmg > 0.0 && matches!(d.ai, Ai::Walk | Ai::Hop | Ai::Fly) {
                    m.hp = 0.0;
                    self.fx.push(Fx::Burst { at: m.body.center(), color: [190, 220, 255], n: 12, up: 3.0 });
                }
            }
        }
    }

    fn end_night(&mut self) {
        let n = &mut self.ext.nature;
        let (kind, slain) = (n.night, n.night_slain);
        n.night = Night::Plain;
        n.wisps.clear();
        if kind == Night::Kiln {
            let line = format!("The Kiln Moon cooled at dawn. {slain} creatures fell under it.");
            self.chronicle.push((self.day, line.clone(), super::tales::Tone::Fight));
            self.toast("The Kiln Moon cools", line, [255, 170, 120]);
        }
    }

    fn wisps_tick(&mut self) {
        if self.ext.nature.wisps.is_empty() {
            return;
        }
        let t = self.tick as f32 * DT;
        for (i, w) in self.ext.nature.wisps.iter_mut().enumerate() {
            w.life -= DT;
            w.at += (w.vel + vec2((t * 0.9 + i as f32).sin() * 0.5, 0.0)) * DT;
        }
        self.ext.nature.wisps.retain(|w| w.life > 0.0);
        if self.tick.is_multiple_of(20) {
            let at: Vec<Vec2> = self.ext.nature.wisps.iter().map(|w| w.at).collect();
            for a in at {
                self.fx.push(Fx::Burst { at: a, color: [200, 230, 255], n: 1, up: 0.5 });
            }
        }
    }

    /// How many more (or fewer) creatures the land holds tonight around the player.
    pub fn spawn_scale(&self, surface: bool) -> f32 {
        match self.ext.nature.night {
            Night::Kiln if surface => 2.2,
            Night::Wick if surface => 0.0,
            _ => 1.0,
        }
    }

    /// Stands the player on open ground in a country of the given climate (tests and screenshots).
    pub fn stand_in(&mut self, climate: u8) {
        let h = self.world.hearth.0;
        let x = (0..400)
            .flat_map(|k| [h + k * 20, h - k * 20])
            .find(|x| self.world.climate_at(*x) == climate)
            .unwrap_or(h);
        // Well inside the border, not on it.
        let x = [x + 80 * (x - h).signum(), x]
            .into_iter()
            .find(|x| self.world.climate_at(*x) == climate)
            .unwrap_or(x);
        self.player.teleport(vec2(x as f32 + 0.5, 0.0));
        self.keep_world();
        let stand = |g: &Self, x: i32| {
            let mut b = Body::new(vec2(x as f32 + 0.5, g.world.surface_at(x) as f32), 0.7, 1.7);
            while !b.fits(&g.world) && b.pos.y > 2.0 {
                b.pos.y -= 1.0;
            }
            b
        };
        let b = (0..40)
            .flat_map(|d| [x + d, x - d])
            .map(|x| stand(self, x))
            .find(|b| self.open_sky(b.pos))
            .unwrap_or_else(|| stand(self, x));
        self.player.teleport(b.pos);
        self.keep_world();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(g: &mut Game, secs: f32, input: &Input) {
        for _ in 0..(secs / DT) as usize {
            g.step(input);
            g.fx.clear();
        }
    }

    fn go_to(g: &mut Game, climate: u8) {
        g.stand_in(climate);
    }

    fn hold(g: &mut Game, id: ItemId, n: u32) {
        g.player.bag.0[0] = Some(crate::sim::inv::Stack { id, n });
        g.player.sel = 0;
    }

    #[test]
    fn weather_is_deterministic_and_changes() {
        let mut a = Game::new(3);
        let mut b = Game::new(3);
        for g in [&mut a, &mut b] {
            // Every day like every other. What the seasons make of it has a test of its own.
            g.ext.year.still = true;
            g.now_fit();
        }
        let (mut rain, mut storm, mut fog) = (false, false, false);
        for _ in 0..(DAY_SECS * 4.0 / DT) as usize {
            for g in [&mut a, &mut b] {
                g.tick += 1;
                g.time += DT / DAY_SECS;
                if g.time >= 1.0 {
                    g.time -= 1.0;
                    g.day += 1;
                }
                g.weather_tick();
                g.fx.clear();
            }
            let (wa, wb) = (a.ext.nature.weather, b.ext.nature.weather);
            assert_eq!(wa.rain, wb.rain);
            assert_eq!(wa.wind, wb.wind);
            assert_eq!(wa.storm, wb.storm);
            rain |= wa.rain > 0.5;
            storm |= wa.storm;
            fog |= wa.fog > 0.3;
        }
        assert!(rain && storm, "three days without rain {rain} or storm {storm}");
        println!("fog seen: {fog}");
    }

    #[test]
    fn rain_does_not_lift_a_lake_over_its_banks() {
        let mut g = Game::new(5);
        let h = g.world.hearth.0;
        let k = g.world.waters_near(h - 130, h + 130).remove(0);
        // In summer, so that it is rain.
        g.set_date(8.5);
        g.player.teleport(vec2(k.x as f32, k.level as f32 - 3.0));
        (0..30).for_each(|_| g.step(&Input::default()));
        let (from, to) = ((k.x - k.half - 12, k.level - 12), (k.x + k.half + 12, k.level + k.deep + 8));
        let water = g.world.water_in(from, to);
        for _ in 0..4000 {
            g.tick += 1;
            g.rain_falls();
        }
        assert_eq!(g.world.falls(k.x), Falls::Rain);
        assert_eq!(g.world.water_in(from, to), water, "what falls on a full lake runs off");
    }

    #[test]
    fn every_season_has_its_own_weather() {
        let mut g = Game::new(3);
        g.stand_in(0);
        // Seconds of storm, of lightning in it, of snow and of fog, by season, over some years.
        let mut n = [[0.0f32; 4]; 4];
        for _ in 0..(DAY_SECS * 24.0 * 6.0 / DT) as usize {
            g.tick += 1;
            g.time += DT / DAY_SECS;
            if g.time >= 1.0 {
                g.time -= 1.0;
                g.day += 1;
            }
            if g.tick.is_multiple_of(60) {
                g.now_fit();
            }
            g.weather_tick();
            g.fx.clear();
            let w = g.ext.nature.weather;
            let snow = g.world.falls(g.player.body.pos.x as i32) == Falls::Snow && w.rain > 0.2;
            let of = &mut n[g.world.now.season as usize];
            for (n, on) in of.iter_mut().zip([w.storm, w.storm && snow && w.flash < 20.0, snow, w.fog > 0.3])
            {
                *n += f32::from(u8::from(on)) * DT;
            }
        }
        let [spring, summer, autumn, winter] = n;
        assert!(
            summer[0] > spring[0] * 1.3 && summer[0] > winter[0] * 1.3,
            "storms build in the heat: {n:?}"
        );
        assert!(summer[2] == 0.0 && winter[2] > DAY_SECS, "snow is for the winter: {n:?}");
        assert!(winter[1] == 0.0, "no lightning in a blizzard: {n:?}");
        assert!(autumn[3] > summer[3] * 1.4, "mist is for the autumn: {n:?}");
        assert!(n.iter().all(|s| s[0] > 60.0), "and none is without a storm: {n:?}");
    }

    #[test]
    fn rain_grows_barley() {
        let mut g = Game::new(4);
        // Late in spring: it rests while it is cold.
        g.set_date(5.0);
        let (hx, _) = g.world.hearth;
        let x = hx + 6;
        let y = g.world.surface_at(x) - 1;
        g.world.set(x, y, tile::BARLEY);
        g.ext.nature.weather.rain = 1.0;
        for t in 0..20000u64 {
            g.tick = t * 10;
            g.rain_falls();
        }
        assert_eq!(g.world.meta(x, y), 3);
    }

    /// A pond beside the player, holding a rod.
    fn pond(seed: u64) -> (Game, Vec2) {
        let mut g = Game::new(seed);
        g.next_tide = 9999;
        g.ext.next_raid = 9999;
        let (hx, _) = g.world.hearth;
        let x0 = hx + 20;
        let top = g.world.surface_at(x0);
        for x in x0..x0 + 14 {
            for y in top - 6..top + 4 {
                g.world.set(x, y, tile::AIR);
            }
            g.world.set(x, top + 4, tile::STONE);
        }
        g.world.set(x0, top + 3, tile::STONE);
        for y in top..top + 4 {
            g.world.set(x0, y, tile::STONE);
            g.world.set(x0 + 13, y, tile::STONE);
            for x in x0 + 1..x0 + 13 {
                g.world.set_liquid(x, y, FULL, false);
            }
        }
        for x in x0 - 4..x0 {
            g.world.set(x, top, tile::STONE);
            for y in top - 4..top {
                g.world.set(x, y, tile::AIR);
            }
        }
        g.player.teleport(vec2(x0 as f32 - 1.5, top as f32));
        hold(&mut g, item::ROD_WOOD, 1);
        (g, vec2(x0 as f32 + 7.0, top as f32 + 0.5))
    }

    #[test]
    fn fishing_needs_timing() {
        let (mut g, water) = pond(11);
        let cast = Input { aim: water, main: true, main_hit: true, ..Default::default() };
        let idle = Input { aim: water, ..Default::default() };
        let mut caught = 0;
        let mut early = 0;
        let mut late = 0;
        for round in 0..9 {
            g.step(&cast);
            for _ in 0..30 {
                g.step(&idle);
            }
            assert!(g.ext.nature.floating, "the bobber lands on the water");
            let line = g.ext.nature.line.expect("a line");
            assert!(line.wait > 0.0 && line.wait < 60.0, "{}", line.wait);
            let had = g.ext.nature.fished;
            match round % 3 {
                0 => {
                    // Too soon.
                    g.step(&cast);
                    assert_eq!(g.ext.nature.fished, had);
                    early += 1;
                }
                1 => {
                    // Wait out the bite: it gets away and the line stays in.
                    let mut n = 0;
                    while g.ext.nature.line.is_some_and(|l| l.wait > 0.0) && n < 6000 {
                        g.step(&idle);
                        n += 1;
                    }
                    let mut bit = 0;
                    while g.ext.nature.line.is_some_and(|l| l.wait <= 0.0) && bit < 200 {
                        g.step(&idle);
                        bit += 1;
                    }
                    assert!((40..=60).contains(&bit), "bite window of {bit} ticks");
                    assert_eq!(g.ext.nature.fished, had);
                    g.step(&cast);
                    late += 1;
                }
                _ => {
                    let mut n = 0;
                    while g.ext.nature.line.is_some_and(|l| l.wait > 0.0) && n < 6000 {
                        g.step(&idle);
                        n += 1;
                    }
                    for _ in 0..10 {
                        g.step(&idle);
                    }
                    g.step(&cast);
                    assert_eq!(g.ext.nature.fished, had + 1);
                    caught += 1;
                }
            }
            for _ in 0..30 {
                g.step(&idle);
            }
        }
        let fish = [item::TROUT, item::MUDCAT, item::OLD_BOOT, item::CRATE, item::OLD_MAP];
        let got: u32 = fish.iter().map(|f| g.player.bag.count(*f)).sum();
        assert_eq!(got, caught);
        assert_eq!((early, late, caught), (3, 3, 3));
    }

    #[test]
    fn catches_follow_the_water() {
        let (mut g, water) = pond(12);
        let mut seen = std::collections::BTreeMap::new();
        for _ in 0..400 {
            let l = Line { bobber: water, vel: Vec2::ZERO, wait: -0.1, lava: false };
            *seen.entry(item_def(g.catch(l)).name.clone()).or_insert(0) += 1;
        }
        println!("{seen:?}");
        assert!(seen.get("crate").is_some_and(|n| (12..60).contains(n)), "crates about 8%");
        assert!(seen.contains_key("old_boot"));
        assert!(!seen.contains_key("deepfish"));
        let l = Line { bobber: water, vel: Vec2::ZERO, wait: -0.1, lava: true };
        let lava = g.catch(l);
        assert!(lava == item::EMBERLING || lava == item::OBSIDIAN);
    }

    #[test]
    fn crates_and_maps_reveal() {
        let mut g = Game::new(6);
        hold(&mut g, item::CRATE, 2);
        let before = g.drops.len();
        g.use_trick(&Trick::Crate);
        assert!(g.drops.len() > before);
        assert_eq!(g.player.bag.count(item::CRATE), 1);
        hold(&mut g, item::OLD_MAP, 3);
        let me = g.player.body.pos.x.div_euclid(R as f32) as i32;
        let found = g.world.places.iter().filter(|p| p.found).count();
        assert!(g.read_map());
        run(&mut g, 2.0, &Input::default());
        let now: Vec<_> = g.world.places.iter().filter(|p| p.found).collect();
        assert_eq!(now.len(), found + 1, "one place is marked");
        let far = |x: i32| (2..=6).contains(&(x.div_euclid(R) - me).abs());
        let p = g.world.places.iter().find(|p| p.found && far(p.x)).expect("far away");
        let (px, py) = (p.x, p.y);
        let mut lit = 0;
        g.world.survey((px.div_euclid(R), 0), |x, y, _, _, _, _| {
            if (x - px).abs() < 3 && (y - py).abs() < 3 {
                lit += 1;
            }
        });
        assert!(lit > 0);
    }

    #[test]
    fn lures_only_work_at_home() {
        let lures = [
            (item::LURE_HOG, "thunderhog", 0u8),
            (item::LURE_WOLF, "rime_mother", 1),
            (item::LURE_MAW, "dune_maw", 3),
            (item::LURE_MOTH, "moth_regent", 9),
        ];
        for (lure, name, climate) in lures {
            let mut g = Game::new(9);
            g.time = 0.3;
            let wrong = if climate == 1 { 3 } else { 1 };
            go_to(&mut g, wrong);
            hold(&mut g, lure, 1);
            g.step(&Input { main: true, main_hit: true, aim: g.player.body.center(), ..Default::default() });
            assert!(!g.mobs.iter().any(|m| m.def().name == name), "{name} came to the wrong country");
            assert_eq!(g.player.bag.count(lure), 1);
            go_to(&mut g, if climate == 9 { 2 } else { climate });
            if climate == 9 {
                // By day she will not come.
                g.player.sel = 0;
                g.use_trick(&Trick::Lure(name.into(), climate));
                assert!(!g.mobs.iter().any(|m| m.def().name == name));
                g.time = 0.8;
            }
            g.mobs.clear();
            run(&mut g, 0.5, &Input::default());
            g.step(&Input { main: true, main_hit: true, aim: g.player.body.center(), ..Default::default() });
            assert!(g.mobs.iter().any(|m| m.def().name == name), "{name} did not come");
            assert_eq!(g.player.bag.count(lure), 0);
            assert!(g.ext.nature.giant.is_some());
        }
    }

    /// A strong bot fights each beast to the end.
    #[test]
    fn every_beast_fights_and_falls() {
        for (k, name) in GIANTS.iter().enumerate() {
            let mut g = Game::new(30 + k as u64);
            g.next_tide = 9999;
            g.ext.next_raid = 9999;
            let climate = [0u8, 1, 3, 2][k];
            go_to(&mut g, climate);
            g.time = if k == 3 { 0.75 } else { 0.3 };
            g.player.bag.add(item::BLADE_HEART, 1);
            g.player.garb = Some(item::GARB_HEART);
            let lure = [item::LURE_HOG, item::LURE_WOLF, item::LURE_MAW, item::LURE_MOTH][k];
            hold(&mut g, lure, 1);
            g.step(&Input { main: true, main_hit: true, aim: g.player.body.center(), ..Default::default() });
            assert!(g.ext.nature.giant.is_some(), "{name} came");
            g.player.sel =
                g.player.bag.0.iter().position(|s| s.is_some_and(|s| s.id == item::BLADE_HEART)).unwrap();
            let mut phases = std::collections::BTreeSet::new();
            let mut secs = 0.0;
            while g.ext.nature.giants == 0 && secs < 240.0 {
                let me = g.player.body.center();
                if let Some(m) = g.mobs.iter().find(|m| m.def().name == *name) {
                    phases.insert(m.phase);
                }
                let foe = g
                    .mobs
                    .iter()
                    .filter(|m| m.hp > 0.0 && m.def().dmg > 0.0 && !m.hidden())
                    .map(|m| m.body.center())
                    .min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
                let mut i = Input::default();
                if let Some(c) = foe {
                    i.aim = c;
                    i.main = c.distance(me) < 3.5;
                    let go = c.x - me.x;
                    i.x = if go.abs() > 1.5 { go.signum() } else { 0.0 };
                    i.jump = c.y < me.y - 1.6;
                    i.jump_hit = i.jump && g.tick.is_multiple_of(24);
                }
                // The hills are none of its business: no fall ends the fight.
                g.player.hp = g.max_hp();
                g.player.fall_from = g.player.body.pos.y;
                g.step(&i);
                g.fx.clear();
                secs += DT;
            }
            println!("{name}: {secs:.0} s, phases {phases:?}");
            assert_eq!(g.ext.nature.giants, 1, "{name} still stands after {secs:.0} s");
            assert!(g.ext.nature.beaten.contains(&name.to_string()));
            assert!(g.drops.iter().any(|d| d.id == item::TROPHY) || g.player.bag.count(item::TROPHY) > 0);
            assert!(g.chronicle.iter().any(|c| c.1.contains("defeated")), "the win is told");
            assert!(phases.len() >= 3, "{name} never changed its mind: {phases:?}");
        }
    }

    #[test]
    fn fire_burns_creatures() {
        let mut g = Game::new(7);
        let (hx, _) = g.world.hearth;
        let x = hx + 25;
        let y = g.world.surface_at(x);
        let i = g.spawn_mob(creature("woolback"), vec2(x as f32 + 0.5, y as f32), false);
        let hp = g.mobs[i].hp;
        g.fire_at(vec2(x as f32 + 0.5, y as f32 - 0.5));
        assert!(!g.ext.nature.fires.is_empty());
        g.fires_tick();
        for t in 0..30 {
            g.tick = 1000 + t;
            g.fires_tick();
        }
        assert!(g.mobs[i].hp < hp, "it burned");
        assert!(g.mobs[i].burn > 0.0, "it caught");
        for t in 0..600 {
            g.tick = 2000 + t;
            g.fires_tick();
        }
        assert!(g.ext.nature.fires.is_empty(), "fire goes out");
    }

    #[test]
    fn nights_come_and_go() {
        let mut g = Game::new(5);
        g.next_tide = 9999;
        g.ext.nature.next_night = 1;
        g.time = g.night_start() - 0.05;
        run(&mut g, 0.05 * DAY_SECS, &Input::default());
        assert_ne!(g.ext.nature.night, Night::Plain);
        g.time = 0.965;
        run(&mut g, 0.01 * DAY_SECS, &Input::default());
        assert_eq!(g.ext.nature.night, Night::Plain);
    }
}
