//! The one you steer: movement, digging, building, fighting and calling.
use super::body::{Body, DT, GRAVITY, Move};
use super::db::{Buff, Charm, ItemId, ItemKind, Needs, Pot, Tool, db, item, item_def, tile, tile_def};
use super::game::{Fx, Game, Panel, Sfx, tile_center};
use super::inv::{Bag, Stack};
use super::mobs::{Shot, ShotKind};
use super::renown::Boon;
use super::rooms::Kind;
use super::tales::{Tale, Tone};
use super::world::{PlaceKind, World, exists, region_of};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

pub const REACH: f32 = 4.6;
const BUILD_REACH: f32 = 6.0;
/// Tool swings a second, before bonuses.
pub const SWINGS: f32 = 3.2;

/// Controls for one tick. `*_hit` is true only on the tick of the press.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Input {
    pub x: f32,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
    pub jump_hit: bool,
    pub dash: i8,
    pub main: bool,
    pub main_hit: bool,
    pub alt: bool,
    pub alt_hit: bool,
    pub use_hit: bool,
    pub call_hit: bool,
    /// Held to go home.
    pub home: bool,
    /// World position under the cursor, in tiles.
    pub aim: Vec2,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub body: Body,
    pub hp: f32,
    pub facing: i8,
    pub bag: Bag,
    pub sel: usize,
    pub garb: Option<ItemId>,
    pub charms: [Option<ItemId>; 3],
    pub buffs: Vec<(Buff, f32)>,
    pub breath: f32,
    pub flow: u32,
    pub flow_t: f32,
    /// Seconds until respawn while dead.
    pub dead: f32,
    /// How long the home key has been held, in halves of the two seconds it takes; -1 until it
    /// is let go.
    pub home_t: f32,
    pub call_cd: f32,
    pub climbing: bool,
    /// Swing progress: counts down from 1 to 0.
    pub swing: f32,
    pub aim: Vec2,
    pub invuln: f32,
    pub walk: f32,
    #[serde(skip)]
    pub(super) cooldown: f32,
    #[serde(skip)]
    coyote: f32,
    #[serde(skip)]
    jump_buf: f32,
    /// Seconds a jump keeps rising even if the key was only tapped.
    #[serde(skip)]
    hop: f32,
    #[serde(skip)]
    air_jump: bool,
    #[serde(skip)]
    pub dash_t: f32,
    #[serde(skip)]
    dash_cd: f32,
    #[serde(skip)]
    since_hurt: f32,
    #[serde(skip)]
    pub(super) fall_from: f32,
    #[serde(skip)]
    last_cause: String,
    #[serde(skip)]
    was_wet: bool,
}

impl Player {
    pub fn new(pos: Vec2) -> Self {
        Player {
            name: String::new(),
            body: Body::new(pos, super::kin::BODY.0, super::kin::BODY.1),
            hp: 100.0,
            facing: 1,
            bag: Bag::default(),
            sel: 0,
            garb: None,
            charms: [None; 3],
            buffs: vec![],
            breath: 1.0,
            flow: 0,
            flow_t: 0.0,
            dead: 0.0,
            home_t: 0.0,
            call_cd: 0.0,
            climbing: false,
            swing: 0.0,
            aim: pos,
            invuln: 0.0,
            walk: 0.0,
            cooldown: 0.0,
            coyote: 0.0,
            jump_buf: 0.0,
            hop: 0.0,
            air_jump: false,
            dash_t: 0.0,
            dash_cd: 0.0,
            since_hurt: 0.0,
            fall_from: pos.y,
            last_cause: String::new(),
            was_wet: false,
        }
    }
    /// Moves instantly, forgetting momentum and fall height.
    pub fn teleport(&mut self, pos: Vec2) {
        self.body.pos = pos;
        self.body.vel = Vec2::ZERO;
        self.fall_from = pos.y;
    }
    /// Hurt within the last moment.
    pub(super) fn freshly_hurt(&self) -> bool {
        self.since_hurt < 0.05
    }
    pub fn held(&self) -> Option<Stack> {
        self.bag.0[self.sel]
    }
    pub fn charm(&self, c: Charm) -> bool {
        self.charms.iter().flatten().any(|i| item_def(*i).kind == ItemKind::Charm(c))
    }
    pub fn buff(&self, b: Buff) -> bool {
        self.buffs.iter().any(|(k, t)| *k == b && *t > 0.0)
    }
    /// Everything about how this person moves, the hidden timers included.
    pub fn motion(&self) -> Motion {
        let b = &self.body;
        Motion {
            pos: b.pos,
            vel: b.vel,
            ground: b.ground,
            wall: b.wall,
            wet: b.wet,
            lava: b.lava,
            facing: self.facing,
            climbing: self.climbing,
            walk: self.walk,
            swing: self.swing,
            coyote: self.coyote,
            jump_buf: self.jump_buf,
            hop: self.hop,
            air_jump: self.air_jump,
            dash_t: self.dash_t,
            dash_cd: self.dash_cd,
            fall_from: self.fall_from,
            was_wet: self.was_wet,
        }
    }
    pub fn set_motion(&mut self, m: &Motion) {
        let b = &mut self.body;
        (b.pos, b.vel, b.ground, b.wall, b.wet, b.lava) = (m.pos, m.vel, m.ground, m.wall, m.wet, m.lava);
        (self.facing, self.climbing, self.walk, self.swing) = (m.facing, m.climbing, m.walk, m.swing);
        (self.coyote, self.jump_buf, self.hop, self.air_jump) = (m.coyote, m.jump_buf, m.hop, m.air_jump);
        (self.dash_t, self.dash_cd, self.fall_from, self.was_wet) =
            (m.dash_t, m.dash_cd, m.fall_from, m.was_wet);
    }
}

/// How the steered person moves: what a client guesses ahead of its server, and what the server
/// sends back to correct the guess.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub pos: Vec2,
    pub vel: Vec2,
    pub ground: bool,
    pub wall: i8,
    pub wet: bool,
    pub lava: bool,
    pub facing: i8,
    pub climbing: bool,
    pub walk: f32,
    pub swing: f32,
    pub coyote: f32,
    pub jump_buf: f32,
    pub hop: f32,
    pub air_jump: bool,
    pub dash_t: f32,
    pub dash_cd: f32,
    pub fall_from: f32,
    pub was_wet: bool,
}

impl Game {
    /// What the player's garb and food take off a blow, before halving.
    pub fn defence(&self) -> f32 {
        self.garb_of(self.player.garb) + if self.player.buff(Buff::Stout) { 5.0 } else { 0.0 }
    }
    pub fn max_hp(&self) -> f32 {
        100.0
            + self.boons.of(Boon::Tough) * 100.0
            + if self.player.charm(Charm::Vigor) { 40.0 } else { 0.0 }
            + self.opened.iter().filter(|r| **r).count() as f32 * 10.0
    }
    pub fn call_radius(&self) -> f32 {
        let carry = self.world.feel(self.player.body.pos.y as i32).hear;
        13.0 * carry * (1.0 + self.boons.of(Boon::Light))
            + if self.player.charm(Charm::Echo) { 11.0 } else { 0.0 }
    }
    /// Light the player carries: colour and reach.
    pub fn player_light(&self) -> [f32; 3] {
        let p = &self.player;
        let mut l: f32 = 0.66 + self.boons.of(Boon::Light) * 0.5;
        if p.charm(Charm::Lamp) {
            l += 0.35;
        }
        let holds = p.held().is_some_and(|s| s.id == item::TORCH || s.id == item::LANTERN);
        if holds {
            l = l.max(0.95);
        }
        let g = if p.buff(Buff::Glow) { 0.45 } else { 0.0 };
        [l, l * 0.80 + g, l * 0.56 + g * 0.8]
    }
    fn noise_scale(&self) -> f32 {
        if self.player.charm(Charm::Quiet) { 0.5 } else { 1.0 }
    }

    pub(super) fn player_tick(&mut self, input: &Input) {
        if self.player.dead > 0.0 {
            self.player.dead -= DT;
            if self.player.dead <= 0.0 {
                self.respawn();
            }
            return;
        }
        // While landing the controls wait; the aim still follows the mouse.
        let still;
        let input = if self.landing() {
            still = Input { aim: input.aim, ..Input::default() };
            &still
        } else {
            input
        };
        // life: with a big fish on, A and D lean on the rod instead of walking.
        let rod = self.angle(input);
        if rod.is_some() && (input.jump_hit || input.alt_hit && !self.keeps_hold()) {
            self.ext.nature.line = None;
            return;
        }
        let input = rod.as_ref().unwrap_or(input);
        self.movement(input);
        self.vitals();
        if self.player.dead > 0.0 {
            return;
        }
        self.homeward(input.home);
        let p = &mut self.player;
        p.aim = input.aim;
        p.cooldown -= DT;
        p.call_cd -= DT;
        p.swing = (p.swing - DT * 5.5).max(0.0);
        p.flow_t -= DT;
        if p.flow_t <= 0.0 && p.flow > 0 {
            if p.flow >= 60 {
                let (n, who) = (p.flow as i32, p.name.clone());
                self.tell(Tale::GreatDig, &who, "", "", n);
            }
            self.player.flow = 0;
        }
        if input.main || input.alt {
            let dx = input.aim.x - self.player.body.pos.x;
            if dx.abs() > 0.2 {
                self.player.facing = dx.signum() as i8;
            }
        }
        if input.call_hit && self.player.call_cd <= 0.0 {
            self.call();
        }
        if input.use_hit || input.alt_hit {
            let held_block = self.player.held().is_some_and(|s| item_def(s.id).tile.is_some());
            let used = self.interact(input.aim, input.use_hit);
            if !used && input.use_hit && !held_block {
                self.fx_at(Sfx::Deny, self.player.body.center());
            }
            if used {
                return;
            }
        }
        if input.main {
            self.use_held(input);
        } else if input.alt {
            self.use_alt(input);
        }
    }

    /// A client's guess at one tick of its own person, ahead of the server: the same movement
    /// the server runs, but nothing is hurt, recorded or heard, and nothing but the motion kept.
    /// The server's word replaces the guess when it arrives (see `net::remote`).
    pub fn predict(&mut self, input: &Input) {
        if self.player.dead > 0.0 {
            return;
        }
        // While landing the controls wait, as in `step`.
        let still = Input { aim: input.aim, ..Input::default() };
        let input = if self.landing() { &still } else { input };
        // life: the same for a guest's own guess (fishing.rs).
        let rod = self.angle(input);
        self.guess_line();
        let input = rod.as_ref().unwrap_or(input);
        let keep = self.player.clone();
        let marks = (self.fx.len(), self.chronicle.len(), self.noises.len(), self.next_id);
        self.movement(input);
        if input.main || input.alt {
            let dx = input.aim.x - self.player.body.pos.x;
            if dx.abs() > 0.2 {
                self.player.facing = dx.signum() as i8;
            }
        }
        self.fx.truncate(marks.0);
        self.chronicle.truncate(marks.1);
        self.noises.truncate(marks.2);
        self.next_id = marks.3;
        let m = std::mem::replace(&mut self.player, keep).motion();
        self.player.set_motion(&m);
    }

    /// A client's guess at its own blows, ahead of the server, for feel only: the swing runs
    /// down and starts again as `use_held` would, and a blow on ground shows its spark, sound
    /// and crack at once. `cd` is the client's own copy of the swing timer. Nothing breaks here
    /// and nothing is taken; the server's word on the ground and the pack follows. Returns the
    /// effects shown, so the server's copies of them can be left out when they come.
    pub fn predict_work(&mut self, input: &Input, cd: &mut f32) -> Vec<Fx> {
        let p = &mut self.player;
        p.swing = (p.swing - DT * 5.5).max(0.0);
        *cd -= DT;
        if p.dead > 0.0 || !input.main || *cd > 0.0 || input.use_hit || input.alt_hit || self.landing() {
            return vec![];
        }
        let at = self.player.body.center();
        let kind = self.player.held().map(|s| item_def(s.id).kind.clone());
        let (tool, rate) = match &kind {
            None | Some(ItemKind::Material | ItemKind::Ammo) => (None, None),
            Some(k @ (ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. })) => {
                (self.player.held().and_then(|s| self.keen_tool(s.id)).or(k.tool()), None)
            }
            Some(ItemKind::Blade { rate, .. }) => (None, Some(*rate)),
            Some(ItemKind::Throw(_)) => {
                *cd = 0.45;
                self.player.swing = 1.0;
                let f = Fx::Sound(Sfx::Swing, at);
                self.fx.push(f.clone());
                return vec![f];
            }
            Some(ItemKind::Rod(_)) => {
                if input.main_hit && self.ext.nature.line.is_none() {
                    self.player.swing = 1.0;
                }
                return vec![];
            }
            _ => return vec![],
        };
        *cd = rate.map_or_else(|| 1.0 / (SWINGS * self.dig_speed()), |r| 1.0 / r);
        self.player.swing = 1.0;
        let target = self.dig_target(input.aim);
        let mut out = vec![];
        // A blade always swishes; a tool only when it meets nothing.
        if rate.is_some() || target.is_none() {
            out.push(Fx::Sound(Sfx::Swing, at));
        }
        if let Some((x, y)) = target {
            let t = self.world.get(x, y);
            let (power, ok) = self.blow(t, tool);
            let hard = self.world.hard(x, y, t);
            let c = tile_center(x, y);
            if ok {
                // The crack grows at once, but the block is left for the server to break.
                let dmg = self.world.damage.entry((x, y)).or_insert(0.0);
                *dmg = (*dmg + power / rate.unwrap_or(SWINGS)).min(hard * 0.999);
                out.push(Fx::Strike { at: c, tile: t, flow: self.player.flow, mine: true });
            } else if rate.is_none() {
                out.push(Fx::Strike { at: c, tile: tile::STILLSTONE, flow: 0, mine: true });
            }
        }
        self.fx.extend(out.iter().cloned());
        out
    }

    fn movement(&mut self, input: &Input) {
        let mischief = self.boons.of(Boon::Stride);
        // How much everything weighs here, webs on the way, and steam from below.
        let pull = self.world.feel(self.player.body.pos.y as i32).pull;
        let (tx, ty) = self.player.body.tile();
        let webbed = [ty, ty - 1].iter().any(|y| self.world.get(tx, *y) == tile::WEB);
        let blown = self.vent_under();
        let slick = self.player.body.ground && self.world.on_ice(&self.player.body);
        let step = self.bore_step(input);
        let p = &mut self.player;
        let swift = if p.buff(Buff::Swift) { 1.2 } else { 1.0 };
        let speed = 8.0
            * (1.0 + mischief * 0.25)
            * swift
            * if p.body.wet { 0.65 } else { 1.0 }
            * if webbed { 0.4 } else { 1.0 };
        let b = &mut p.body;
        let mut accel = if b.ground { 75.0 } else { 48.0 };
        let mut want = input.x.clamp(-1.0, 1.0) * speed;
        if slick {
            // Ice: slow to start, a long glide, and braking always answers faster than gliding.
            want *= 1.2;
            accel = if input.x == 0.0 {
                7.0
            } else if want * b.vel.x < 0.0 {
                30.0
            } else {
                19.0
            };
        }
        if let Some(v) = step {
            (want, accel) = (v, 40.0);
        }
        p.dash_t -= DT;
        p.dash_cd -= DT;
        if p.dash_t <= 0.0 {
            let dv = want - b.vel.x;
            b.vel.x += dv.clamp(-accel * DT, accel * DT);
        }
        if input.x != 0.0 {
            p.facing = input.x.signum() as i8;
        }
        p.coyote = if b.ground { 0.1 } else { p.coyote - DT };
        p.jump_buf = if input.jump_hit { 0.12 } else { p.jump_buf - DT };
        let rope = b.on_rope(&self.world);
        let hugging = b.wall != 0 && input.x != 0.0 && input.x.signum() as i8 == b.wall;
        // Hold towards a wall, or be on a rope, to cling and climb.
        p.climbing = p.dash_t <= 0.0
            && !b.wet
            && (rope && (input.up || input.down || p.climbing)
                || hugging && !b.ground && (input.up || b.vel.y > 0.0))
            && !(rope && b.ground && input.down);
        let jump = 16.6 * (1.0 + mischief * 0.18);
        if p.climbing {
            let v = if rope { 6.5 } else { 4.2 };
            b.vel.y = if input.up {
                -v
            } else if input.down {
                v * 1.4
            } else if rope {
                0.0
            } else {
                1.2
            };
            if rope && input.x == 0.0 {
                b.vel.x *= 0.7;
            }
            p.air_jump = true;
            p.fall_from = b.pos.y;
            if input.jump_hit {
                b.vel.y = -jump * 0.92;
                if !rope {
                    b.vel.x = -f32::from(b.wall) * 7.5;
                }
                p.jump_buf = 0.0;
                p.climbing = false;
                self.fx.push(Fx::Sound(Sfx::Jump, b.pos));
            }
        } else if b.wet {
            b.vel.y += GRAVITY * 0.28 * DT;
            b.vel.y = b.vel.y.clamp(-9.0, 4.0);
            if input.jump || input.up {
                b.vel.y = (b.vel.y - 46.0 * DT).max(-6.0);
                if !b.head_under(&self.world) && input.jump {
                    b.vel.y = -12.5;
                }
            }
            p.air_jump = true;
            p.fall_from = b.pos.y;
        } else {
            // Lighter at the top of the arc, heavier when jump is released.
            p.hop -= DT;
            let g = if b.vel.y < 0.0 && !input.jump && p.hop <= 0.0 {
                2.0
            } else if b.vel.y.abs() < 2.5 {
                0.65
            } else {
                1.0
            };
            b.vel.y += GRAVITY * g * pull * DT;
            let glide = p.charms.iter().flatten().any(|i| *i == item::CHARM_GLIDE) && input.jump;
            b.vel.y = b.vel.y.min(if glide && b.vel.y > 0.0 { 3.5 } else { 30.0 });
            if glide && b.vel.y > 0.0 {
                p.fall_from = b.pos.y;
            }
            let leap = if p.charms.iter().flatten().any(|i| *i == item::CHARM_LEAP) { 1.16 } else { 1.0 };
            if p.jump_buf > 0.0 && p.coyote > 0.0 {
                b.vel.y = -jump * leap;
                p.jump_buf = 0.0;
                p.coyote = 0.0;
                p.hop = 0.13;
                self.fx.push(Fx::Sound(Sfx::Jump, b.pos));
                self.fx.push(Fx::Burst { at: b.pos, color: [190, 180, 170], n: 4, up: 1.0 });
            } else if p.jump_buf > 0.11
                && p.air_jump
                && !b.ground
                && p.charms.iter().flatten().any(|i| *i == item::CHARM_CLOUD)
            {
                b.vel.y = -jump * 0.9;
                p.air_jump = false;
                p.jump_buf = 0.0;
                p.fall_from = b.pos.y;
                self.fx.push(Fx::Sound(Sfx::Jump, b.pos));
                self.fx.push(Fx::Burst { at: b.pos, color: [210, 230, 255], n: 14, up: 2.0 });
            }
        }
        if webbed {
            b.vel.y = b.vel.y.clamp(-7.0, 2.5);
            p.fall_from = b.pos.y;
        }
        if blown {
            b.vel.y = (b.vel.y - 110.0 * DT).max(-17.0);
            p.fall_from = b.pos.y;
        }
        if input.dash != 0 && p.dash_cd <= 0.0 && p.charms.iter().flatten().any(|i| *i == item::CHARM_GALE) {
            p.dash_t = 0.16;
            p.dash_cd = 0.8;
            p.invuln = p.invuln.max(0.2);
            b.vel = vec2(f32::from(input.dash) * 26.0, 0.0);
            self.fx.push(Fx::Burst { at: b.center(), color: [200, 240, 255], n: 16, up: 0.5 });
            self.fx.push(Fx::Sound(Sfx::Swing, b.pos));
        }
        b.step(&self.world, Move { drop_through: input.down, step_up: true, no_clip: false });
        if b.ground {
            if b.vel.x.abs() > 1.0 {
                let before = p.walk;
                p.walk += b.vel.x.abs() * DT * 0.62;
                if before.floor() != p.walk.floor() {
                    let (x, y) = (b.pos.x.floor() as i32, (b.pos.y + 0.1).floor() as i32);
                    let under = self.world.get(x, y);
                    self.fx.push(Fx::Sound(Sfx::Footstep(under), b.pos));
                }
            }
            p.air_jump = true;
        } else if p.climbing {
            p.walk += b.vel.y.abs() * DT * 0.5;
        }
        let wet = b.wet || b.lava;
        if wet && !p.was_wet && b.vel.y > 6.0 {
            self.fx.push(Fx::Sound(Sfx::Splash, b.pos));
            self.fx.push(Fx::Burst { at: b.pos, color: [150, 210, 240], n: 18, up: 6.0 });
        }
        p.was_wet = wet;
        if b.vel.y <= 0.0 && !b.ground {
            p.fall_from = b.pos.y;
        }
        let (landed, fell, at) = (b.landed, b.pos.y - p.fall_from, b.pos);
        if landed > 0.0 {
            p.fall_from = at.y;
            if landed > 14.0 {
                self.fx.push(Fx::Sound(Sfx::Land, at));
                self.fx.push(Fx::Burst { at, color: [180, 170, 160], n: 8, up: 1.5 });
            }
            // Heavier people fall harder.
            let fell = fell * pull;
            if fell > 11.0 {
                let soft = if self.player.charm(Charm::Feather) { 0.3 } else { 1.0 };
                let dmg = (fell - 10.0) * 5.0 * soft;
                self.fx.push(Fx::Shake(0.35));
                self.hurt_player(dmg, at, "Fell a very long way.");
                if self.player.dead <= 0.0 && fell > 15.0 {
                    let who = self.player.name.clone();
                    self.tell(Tale::Tumble, &who, "", "", fell as i32);
                }
            }
        }
        // Frail plants rustle away underfoot is annoying; they simply stay.
    }

    fn vitals(&mut self) {
        let max = self.max_hp();
        let hearth = self.boons.of(Boon::Mend);
        let near_fire = self.near_tile(tile::HEARTH, 10) || self.near_tile(tile::CAMPFIRE, 6);
        let under = self.player.body.head_under(&self.world);
        let gills = self.player.charm(Charm::Gills);
        let depth_food = self.player.buff(Buff::Depth);
        let vigor = self.player.charm(Charm::Vigor);
        let ward = self.player.charm(Charm::LavaWard);
        let numb = self.numb();
        let p = &mut self.player;
        p.invuln -= DT;
        p.since_hurt += DT;
        for b in &mut p.buffs {
            b.1 -= DT;
        }
        p.buffs.retain(|b| b.1 > 0.0);
        let rate = if p.since_hurt > 6.0 { 2.0 } else { 0.3 }
            * (1.0 + hearth)
            * if vigor { 1.8 } else { 1.0 }
            * if near_fire { 4.0 } else { 1.0 }
            * numb.powi(4);
        p.hp = (p.hp + rate * DT).min(max);
        if under && !gills {
            p.breath -= DT / if depth_food { 45.0 } else { 14.0 };
        } else {
            p.breath = (p.breath + DT * 0.6).min(1.0);
        }
        let at = p.body.center();
        if p.breath <= 0.0 {
            p.breath = 0.08;
            p.invuln = 0.0;
            self.hurt_player(9.0, at, "Ran out of breath.");
        }
        if self.player.body.lava && self.player.invuln <= 0.0 {
            self.hurt_player(if ward { 6.0 } else { 26.0 }, at, "Went for a swim in lava.");
            self.player.body.vel.y = -9.0;
        }
        self.vents_burn();
        let (x, y) = self.player.body.tile();
        if self.world.get(x, y) == tile::THORNS && self.player.body.vel.y > 5.0 {
            self.hurt_player(8.0, at, "Forgot where the spikes were.");
        }
    }

    pub fn hurt_player(&mut self, dmg: f32, from: Vec2, cause: &str) {
        let guard = 1.0 - self.boons.of(Boon::Tough);
        let armour = self.defence();
        let p = &mut self.player;
        if p.invuln > 0.0 || p.dead > 0.0 {
            return;
        }
        let fall = cause.starts_with("Fell") || cause.starts_with("Ran");
        let d = if fall { dmg } else { ((dmg - armour * 0.55).max(dmg * 0.2)) * guard };
        p.hp -= d;
        p.invuln = 0.65;
        p.since_hurt = 0.0;
        p.home_t = 0.0;
        p.flow = p.flow.min(10);
        let c = p.body.center();
        if !fall {
            p.body.vel = vec2((c.x - from.x).signum() * 8.0, -7.0);
        }
        p.last_cause = cause.into();
        let max = self.max_hp();
        self.director.strain(d / max);
        self.fx.push(Fx::Number { at: c - vec2(0.0, 1.0), v: d.ceil() as i32, color: [255, 96, 88] });
        self.fx.push(Fx::Shake(0.3 + d / max));
        self.fx.push(Fx::Stop(0.05));
        self.fx.push(Fx::Burst { at: c, color: [214, 64, 72], n: 10, up: 3.0 });
        self.fx_at(Sfx::Hurt, c);
        if self.player.charm(Charm::Bramble) && !fall {
            let near = (0..self.mobs.len()).find(|i| self.mobs[*i].body.center().distance(from) < 1.5);
            if let Some(i) = near {
                self.hurt_mob(i, d * 0.6 + 4.0, c, 3.0, true);
            }
        }
        if self.player.hp <= 0.0 {
            self.die();
        }
    }

    fn die(&mut self) {
        let at = self.player.body.pos;
        self.player.hp = 0.0;
        self.player.dead = 4.0;
        self.player.flow = 0;
        self.stats.deaths += 1;
        self.fx.push(Fx::Burst { at, color: [255, 220, 160], n: 40, up: 6.0 });
        // Loose materials stay where you fell; gear comes home with you.
        for s in &mut self.player.bag.0 {
            if let Some(k) = s
                && matches!(item_def(k.id).kind, ItemKind::Material | ItemKind::Block(_))
            {
                let body = Body::new(at + vec2(0.0, -0.3), 0.45, 0.45);
                self.drops.push(super::game::Drop { body, id: k.id, n: k.n, age: -2.0 });
                *s = None;
            }
        }
        let cause = std::mem::take(&mut self.player.last_cause);
        let who = self.player.name.clone();
        self.tell(Tale::Fell, &who, &cause, "", 0);
        // life: what their stone will say, should nobody bring them home.
        if let Some(id) = self.ext.me.as_ref().map(|m| m.id) {
            self.ext.life.own_mut(id).blow = cause;
        }
        for k in &mut self.kin {
            k.spirits = (k.spirits - 8.0).max(0.0);
        }
    }

    /// Firm ground by the first campfire to arrive on, so a pit dug under the doorstep is never a
    /// death trap.
    pub fn home_spot(&self) -> (i32, i32) {
        self.spot_by(self.world.hearth)
    }
    /// Firm ground next to a place, to arrive on.
    pub fn spot_by(&self, (hx, hy): (i32, i32)) -> (i32, i32) {
        let w = &self.world;
        let ok = |x: i32, y: i32| w.solid(x, y + 1) && !w.solid(x, y) && !w.solid(x, y - 1);
        (0..14)
            .flat_map(|d| [hx + 1 + d, hx - 1 - d])
            .flat_map(|x| (-3..=3).map(move |dy| (x, hy + dy)))
            .find(|(x, y)| ok(*x, *y))
            .unwrap_or((hx + 1, hy))
    }
    fn respawn(&mut self) {
        if self.ext.me.is_none() {
            // Nobody was left, and the quiet after it is over.
            self.wanderer_comes();
            return;
        }
        self.raid_beats_all();
        if self.pass_on_fall() {
            if let Some(id) = self.ext.me.as_ref().map(|m| m.id) {
                self.arrive(id, super::arrive::Style::Hop);
            }
            return;
        }
        // Others are still up, if only guests: this one is carried home. Otherwise it is over
        // for all of them, though not for the world.
        self.player.dead = 0.01;
        if self.nobody_stands() {
            self.everyone_gone();
            return;
        }
        self.player.dead = 0.0;
        let (x, y) = self.wake_spot();
        self.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
        self.player.hp = self.max_hp() * 0.6;
        self.player.breath = 1.0;
        self.player.invuln = if self.ext.raid.is_some() || self.tide.is_some() { 5.0 } else { 2.0 };
        self.stir *= 0.3;
        // Followers walk home after you; nobody is pulled through the rock.
        if let Some(id) = self.ext.me.as_ref().map(|m| m.id) {
            self.arrive(id, super::arrive::Style::Hero);
        }
    }

    /// Where the one you steer wakes after a fall: their own bed if it is still in a room, else
    /// the campfire nearest to where they fell, else the first campfire.
    pub fn wake_spot(&self) -> (i32, i32) {
        if let Some(b) = self.ext.me.as_ref().and_then(|m| m.bed).filter(|b| self.is_home(*b)) {
            return self.spot_by(b);
        }
        self.spot_by(self.campfire_near(self.player.body.tile()))
    }

    /// Holding the home key a moment takes you and your company home: to your bed, or to the
    /// first campfire. At home it opens the list of places to go instead.
    fn homeward(&mut self, held: bool) {
        let p = &mut self.player;
        if !held || p.body.vel.length() > 2.5 {
            p.home_t = 0.0;
            return;
        }
        if p.home_t < 0.0 {
            return; // already used, wait for release
        }
        let before = p.home_t;
        p.home_t += DT / 2.0;
        let at = p.body.center();
        if (before * 5.0).floor() != (p.home_t * 5.0).floor() {
            self.fx.push(Fx::Ring { at, r: 2.0 + before * 5.0, color: [1.0, 0.85, 0.5], ping: false });
            self.fx_at(Sfx::Whisper, at);
        }
        if self.player.home_t < 1.0 {
            return;
        }
        self.player.home_t = -1.0;
        if self.siege.is_some() {
            self.say(at, "The shrine holds you here.", [255, 200, 120]);
            return;
        }
        let (hx, hy) = self.wake_spot();
        if (at.x - hx as f32).abs() < 20.0 && (at.y - hy as f32).abs() < 14.0 {
            self.fx.push(Fx::Open(Panel::Travel));
        } else {
            self.command(super::game::Cmd::Travel(hx, hy));
        }
    }
    /// Waystones, open seals and the first campfire: places to travel to from home.
    pub fn destinations(&self) -> Vec<(String, i32, i32)> {
        let mut out = vec![];
        for p in &self.world.places {
            let open = matches!(p.kind, PlaceKind::Seal | PlaceKind::LastSeal)
                && self.opened.get(self.world.seal_under(p.y)).copied().unwrap_or(false);
            if open {
                out.push((p.name.clone(), p.x + 2, p.y));
            }
        }
        for &(x, y) in &self.ext.waystones {
            out.push((format!("Waystone, {} fathoms", self.world.depth_m(y as f32)), x, y));
        }
        // Outposts: homes and storerooms well down in the mountain.
        let mut deep: Vec<(i32, i32)> = vec![];
        for r in &self.ext.rooms.list {
            let (x, y) = r.center();
            let d = self.world.depth_m(y as f32);
            if matches!(r.kind, Kind::Bedroom | Kind::Storeroom)
                && d >= 40
                && !deep.iter().any(|q| (q.0 - x).abs() + (q.1 - y).abs() < 30)
            {
                deep.push((x, y));
                out.push((format!("{}, {d} fathoms", r.kind.label()), x, y));
            }
        }
        let (hx, hy) = self.home_spot();
        out.push(("The first campfire".into(), hx, hy));
        out
    }

    fn call(&mut self) {
        let at = self.player.body.center();
        let r = self.call_radius();
        self.player.call_cd = 1.6;
        self.stats.calls += 1;
        self.fx.push(Fx::Ring { at, r, color: [1.0, 0.82, 0.42], ping: true });
        let loud = 1.0 * self.noise_scale();
        self.noise(at, loud, true);
        self.stones_hear(at, r);
        // An undiscovered place answers faintly.
        let near = self
            .world
            .places
            .iter()
            .filter(|p| !p.found)
            .map(|p| (vec2(p.x as f32, p.y as f32), p.kind))
            .filter(|(v, _)| v.distance(at) < r * 2.6)
            .min_by(|a, b| a.0.distance(at).total_cmp(&b.0.distance(at)));
        if let Some((v, kind)) = near {
            let d = v - at;
            let h = if d.x.abs() < 6.0 {
                ""
            } else if d.x < 0.0 {
                " to the west"
            } else {
                " to the east"
            };
            let vdir = if d.y.abs() < 6.0 {
                ""
            } else if d.y < 0.0 {
                " above"
            } else {
                " below"
            };
            let what = match kind {
                PlaceKind::Camp => "Old smoke drifts",
                PlaceKind::Seal | PlaceKind::LastSeal => "An old shrine glows",
                PlaceKind::Shrine => "An old voice answers",
                _ => "A hollow place answers",
            };
            let place = if h.is_empty() && vdir.is_empty() { " close by" } else { "" };
            self.say(at - vec2(0.0, 2.0), format!("{what}{vdir}{h}{place}."), [160, 235, 225]);
            let toward = at + d.normalize_or_zero() * (r * 0.9);
            self.fx.push(Fx::Ring { at: toward, r: 4.0, color: [0.5, 0.95, 0.9], ping: false });
        }
        for k in &mut self.kin {
            if k.follow {
                k.reset_task();
            }
        }
    }

    /// The tile a blow lands on: the first solid tile on the line from the eye towards the cursor,
    /// within reach. Only what is in front of you can be struck; a corner sealed by two blocks
    /// stops the line too.
    pub fn dig_target(&self, aim: Vec2) -> Option<(i32, i32)> {
        let eye = self.player.body.center();
        if let Some(p) = self.ice_meant(eye, aim) {
            return Some(p);
        }
        let diggable = |c: (i32, i32)| {
            self.world.get(c.0, c.1) != tile::AIR && tile_def(self.world.get(c.0, c.1)).hard >= 0.0
        };
        let to = aim - eye;
        let len = to.length().min(REACH);
        if len < 0.01 {
            return None;
        }
        let dir = to / to.length();
        let a = (aim.x.floor() as i32, aim.y.floor() as i32);
        let wall = self.first_solid(eye, dir, len + 0.01);
        // Trunks, plants and torches are not solid: they can be struck when nothing solid is in front.
        if to.length() <= REACH && diggable(a) && !self.world.solid(a.0, a.1) && wall.is_none() {
            return Some(a);
        }
        wall.filter(|c| diggable(*c) && !self.ice_spared(*c, aim))
    }

    /// Walks the grid cell by cell (DDA) from `from` along `dir` for `max` tiles and returns the
    /// first solid cell. Passing exactly between two solid diagonal neighbours counts as a hit.
    pub fn first_solid(&self, from: Vec2, dir: Vec2, max: f32) -> Option<(i32, i32)> {
        let mut c = (from.x.floor() as i32, from.y.floor() as i32);
        let step = (if dir.x > 0.0 { 1 } else { -1 }, if dir.y > 0.0 { 1 } else { -1 });
        let next = |p: f32, d: f32, i: i32| {
            if d.abs() < 1e-6 {
                f32::INFINITY
            } else {
                let edge = if d > 0.0 { (i + 1) as f32 } else { i as f32 };
                (edge - p) / d
            }
        };
        let (dx, dy) = (
            if dir.x.abs() < 1e-6 { f32::INFINITY } else { 1.0 / dir.x.abs() },
            if dir.y.abs() < 1e-6 { f32::INFINITY } else { 1.0 / dir.y.abs() },
        );
        let (mut tx, mut ty) = (next(from.x, dir.x, c.0), next(from.y, dir.y, c.1));
        loop {
            let t = tx.min(ty);
            if t > max {
                return None;
            }
            if (tx - ty).abs() < 1e-4 {
                // Through a corner: both side cells block, and the nearer of them is struck.
                let (a, b) = ((c.0 + step.0, c.1), (c.0, c.1 + step.1));
                if self.world.solid(a.0, a.1) {
                    return Some(a);
                }
                if self.world.solid(b.0, b.1) {
                    return Some(b);
                }
                c = (c.0 + step.0, c.1 + step.1);
                tx += dx;
                ty += dy;
            } else if tx < ty {
                c.0 += step.0;
                tx += dx;
            } else {
                c.1 += step.1;
                ty += dy;
            }
            if self.world.solid(c.0, c.1) {
                return Some(c);
            }
        }
    }
    pub fn dig_speed(&self) -> f32 {
        let p = &self.player;
        (1.0 + p.flow.min(25) as f32 * 0.016
            + self.boons.of(Boon::Dig)
            + if p.buff(Buff::Swift) { 0.1 } else { 0.0 })
            * if p.charm(Charm::Delver) { 1.2 } else { 1.0 }
            * self.numb()
    }
    /// What cold hands or a hot day leave of the usual pace (feel.rs).
    fn numb(&self) -> f32 {
        self.ext.me.as_ref().map_or(1.0, |m| self.weathered(m.id))
    }
    fn damage_scale(&self) -> f32 {
        1.0 + self.boons.of(Boon::Might) + if self.player.buff(Buff::Might) { 0.25 } else { 0.0 }
    }

    fn use_held(&mut self, input: &Input) {
        if self.player.cooldown > 0.0 {
            return;
        }
        let at = self.player.body.center();
        let dir = (input.aim - at).normalize_or_zero();
        let Some(s) = self.player.held() else {
            // Bare hands: slow on earth and wood, useless on stone.
            self.player.cooldown = 1.0 / (SWINGS * self.dig_speed());
            self.player.swing = 1.0;
            self.strike_mobs(dir, 1.6, 3.0, 3.0, false);
            self.work_tile(input.aim, None, 0.3);
            return;
        };
        match &item_def(s.id).kind {
            k @ (ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. }) => {
                let tool = self.keen_tool(s.id);
                let power = tool.map_or(0.0, |t| t.1);
                let noise = if let ItemKind::Pick { noise, .. } = k { *noise } else { 0.3 };
                self.player.cooldown = 1.0 / (SWINGS * self.dig_speed());
                self.player.swing = 1.0;
                self.strike_mobs(dir, 2.1, 4.0 + power * 2.5, 5.0, false);
                self.work_tile(input.aim, tool, noise);
            }
            ItemKind::Blade { dmg, rate, reach, kb, burn } => {
                self.player.cooldown = 1.0 / rate;
                self.player.swing = 1.0;
                self.fx_at(Sfx::Swing, at);
                self.strike_mobs(dir, *reach, *dmg * self.keen(s.id), *kb, *burn);
                // A blade works like a hand on earth and wood, for as fast as it swings, and like
                // every blow it lands on the first block in the way, never one behind it.
                if let Some((x, y)) = self.dig_target(input.aim) {
                    let (p, ok) = self.blow(self.world.get(x, y), None);
                    if ok {
                        self.strike_tile(x, y, p / rate, 0, 0.3, false);
                    }
                }
            }
            ItemKind::Rod(_) => self.fish(input),
            ItemKind::Auger => self.bore(input),
            ItemKind::Use(t) => {
                if input.main_hit {
                    self.player.cooldown = 0.4;
                    self.use_trick(t);
                }
            }
            ItemKind::Bow { dmg, rate, speed } => {
                self.player.cooldown = 1.0 / rate;
                if self.player.bag.take(item::ARROW, 1) == 0 {
                    self.say(at - vec2(0.0, 1.4), "No arrows", [230, 200, 170]);
                    self.fx_at(Sfx::Deny, at);
                    self.player.cooldown = 0.6;
                    return;
                }
                let dmg = dmg * self.damage_scale() * self.keen(s.id);
                let burn = s.id == item::BOW_EMBER;
                self.shots.push(Shot::new(ShotKind::Arrow { burn }, at, dir * *speed, dmg, true));
                self.fx_at(Sfx::Bow, at);
                self.noise(at, 0.15, true);
            }
            ItemKind::Horn { dmg, range, cool } => {
                self.player.cooldown = *cool;
                let dmg = dmg * self.damage_scale() * self.keen(s.id);
                for i in 0..self.mobs.len() {
                    let to = self.mobs[i].body.center() - at;
                    if to.length() < *range && to.normalize_or_zero().dot(dir) > 0.35 {
                        self.hurt_mob(i, dmg, at, 18.0, true);
                        self.mobs[i].stun = 1.0;
                    }
                }
                self.fx.push(Fx::Ring {
                    at: at + dir * 2.0,
                    r: *range,
                    color: [1.0, 0.6, 0.35],
                    ping: false,
                });
                self.fx.push(Fx::Shake(0.4));
                self.fx_at(Sfx::Horn, at);
                self.noise(at, 2.2, true);
            }
            ItemKind::Food { heal, buff, secs, .. } => {
                self.player.cooldown = 0.6;
                if self.player.hp >= self.max_hp() && *buff == Buff::None {
                    self.say(at - vec2(0.0, 1.4), "Not hurt", [200, 220, 190]);
                    return;
                }
                self.player.hp = (self.player.hp + heal).min(self.max_hp());
                self.player.buffs.retain(|b| b.0 != *buff);
                if *buff != Buff::None {
                    self.player.buffs.push((*buff, *secs));
                }
                if s.id == item::MUSHROOM && self.rng.chance(0.06) {
                    let who = self.player.name.clone();
                    self.tell(Tale::BadMushroom, &who, "", "", 0);
                    self.player.buffs.push((Buff::Glow, 60.0));
                }
                self.player.bag.take_slot(self.player.sel, 1);
                self.fx.push(Fx::Number { at: at - vec2(0.0, 1.0), v: *heal as i32, color: [130, 230, 130] });
                self.fx_at(Sfx::Eat, at);
            }
            ItemKind::Throw(pot) => {
                self.player.cooldown = 0.45;
                self.player.swing = 1.0;
                self.player.bag.take_slot(self.player.sel, 1);
                let v = dir * (9.0 + (input.aim - at).length() * 1.3).min(22.0) + vec2(0.0, -3.0);
                self.shots.push(Shot::new(ShotKind::Pot(*pot), at, v, 0.0, true));
                self.fx_at(Sfx::Swing, at);
            }
            ItemKind::Block(_) | ItemKind::Place(_) => self.place_held(input.aim, false),
            ItemKind::Garb(_) | ItemKind::Charm(_) => {
                if input.main_hit {
                    self.command(super::game::Cmd::Equip(self.player.sel));
                }
            }
            ItemKind::Material | ItemKind::Ammo | ItemKind::Clothes { .. } => {
                self.player.cooldown = 1.0 / (SWINGS * self.dig_speed());
                self.player.swing = 1.0;
                self.work_tile(input.aim, None, 0.3);
            }
        }
    }

    /// One blow of a tool, or a hand, on whatever the cursor points at.
    fn work_tile(&mut self, aim: Vec2, tool: Option<(Tool, f32, u8)>, noise: f32) {
        let at = self.player.body.center();
        let Some((x, y)) = self.dig_target(aim) else {
            let end = self.first_solid(at, (aim - at).normalize_or_zero(), REACH);
            if let Some((x, y)) = end.filter(|c| !exists(region_of(c.0, c.1))) {
                let c = tile_center(x, y);
                self.fx.push(Fx::Strike { at: c, tile: tile::STILLSTONE, flow: 0, mine: true });
                if self.tick % 40 < 12 {
                    self.say(c - vec2(0.0, 1.0), "The world ends here".to_string(), [206, 190, 250]);
                }
            } else if let Some((x, y)) = end.filter(|c| self.world.get(c.0, c.1) == tile::STILLSTONE) {
                let c = tile_center(x, y);
                self.fx.push(Fx::Strike { at: c, tile: tile::STILLSTONE, flow: 0, mine: true });
                if self.tick % 60 < 12 {
                    self.say(c - vec2(0.0, 1.0), self.sealed(x, y), [206, 190, 250]);
                }
            } else {
                self.fx_at(Sfx::Swing, at);
            }
            return;
        };
        let t = self.world.get(x, y);
        let (p, ok) = self.blow(t, tool);
        if !ok {
            let c = tile_center(x, y);
            self.fx.push(Fx::Strike { at: c, tile: tile::STILLSTONE, flow: 0, mine: true });
            self.player.flow = 0;
            if self.tick % 40 < 12 {
                // No advice on which tool to bring: finding that out is part of the game.
                self.say(c - vec2(0.0, 1.0), "Too hard".to_string(), [230, 190, 170]);
            }
            return;
        }
        self.strike_tile(x, y, p / SWINGS, 255, noise, false);
    }

    /// Right mouse: place or dig background walls.
    fn use_alt(&mut self, input: &Input) {
        if self.player.cooldown > 0.0 {
            return;
        }
        let Some(s) = self.player.held() else { return };
        match item_def(s.id).kind {
            ItemKind::Block(_) => self.place_held(input.aim, true),
            ItemKind::Pick { power, tier, noise } => {
                let (power, noise) = (power * self.keen(s.id) * 0.66, noise);
                let (x, y) = (input.aim.x.floor() as i32, input.aim.y.floor() as i32);
                let at = self.player.body.center();
                if tile_center(x, y).distance(at) > REACH
                    || self.world.solid(x, y)
                    || self.world.wall(x, y) == 0
                {
                    return;
                }
                self.player.cooldown = 1.0 / (SWINGS * self.dig_speed());
                self.player.swing = 1.0;
                self.strike_tile(x, y, power / SWINGS, tier, noise * 0.7, true);
            }
            _ => {}
        }
    }

    fn strike_tile(&mut self, x: i32, y: i32, power: f32, tier: u8, noise: f32, wall: bool) {
        let t = if wall { self.world.wall(x, y) } else { self.world.get(x, y) };
        let d = tile_def(t);
        let at = tile_center(x, y);
        if d.tier > tier && tier != 255 {
            self.fx.push(Fx::Strike { at, tile: tile::STILLSTONE, flow: 0, mine: true });
            self.player.flow = 0;
            if self.tick % 40 < 12 {
                self.say(at - vec2(0.0, 1.0), "Too hard".to_string(), [230, 190, 170]);
            }
            return;
        }
        let hard = self.world.hard(x, y, t);
        let flow = self.player.flow;
        let noise = noise * self.noise_scale();
        if !wall {
            // Free Kin notice what a player is working on.
            self.ext.brain.note_strike((x, y), t, self.tick);
        }
        if wall {
            let dmg = self.world.damage.entry((x, y)).or_insert(0.0);
            *dmg += power;
            if *dmg >= hard {
                self.world.damage.remove(&(x, y));
                self.world.put_wall(x, y, 0);
                self.world.wake(x, y);
                self.fx.push(Fx::Break { at, tile: t, flow: 0, mine: true });
            } else {
                self.fx.push(Fx::Strike { at, tile: t, flow: 0, mine: true });
            }
            return;
        }
        self.ice_struck(x, y);
        let dmg = self.world.damage.entry((x, y)).or_insert(0.0);
        *dmg += power;
        let broke = *dmg >= hard - 0.001;
        self.noise(at, noise * if d.solid { 1.0 } else { 0.4 }, true);
        if !broke {
            self.fx.push(Fx::Strike { at, tile: t, flow, mine: true });
            return;
        }
        if d.solid || t == tile::TRUNK {
            self.player.flow += 1;
            self.player.flow_t = 1.7;
        }
        if d.ore && !self.stats.seen_ores.contains(&t) {
            self.stats.seen_ores.push(t);
            let who = self.companion_or_me();
            let what = d.label.to_lowercase().replace(" vein", "").replace(" seam", "");
            self.tell(Tale::Riches, &who, &what, "", 0);
        }
        self.fx.push(Fx::Shake(if d.ore { 0.16 } else { 0.05 + d.hard * 0.02 }));
        if d.ore || d.hard > 1.4 {
            self.fx.push(Fx::Stop(0.025));
        }
        self.break_tile(x, y, flow, true);
    }

    fn strike_mobs(&mut self, dir: Vec2, reach: f32, dmg: f32, kb: f32, burn: bool) {
        let at = self.player.body.center();
        let dmg = dmg * self.damage_scale();
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            let to = m.body.center() - at;
            if m.body.dist_to_box(at) < reach && (to.normalize_or_zero().dot(dir) > 0.15 || to.length() < 1.1)
            {
                let lark = self.player.charm(Charm::Crit) && self.rng.chance(1.0 / 6.0);
                let roll = self.rng.range(0.85, 1.2) * if lark { 2.0 } else { 1.0 };
                self.hurt_mob(i, dmg * roll, at, kb, true);
                if burn {
                    self.mobs[i].burn = 4.0;
                }
            }
        }
    }

    pub fn can_place(&self, id: ItemId, x: i32, y: i32, as_wall: bool) -> bool {
        let Some(t) = item_def(id).tile else { return false };
        if as_wall {
            return self.world.wall(x, y) == 0
                && (self.anchored(x, y))
                && !self.world.solid(x, y)
                && tile_def(t).solid;
        }
        let cur = self.world.get(x, y);
        let d = tile_def(t);
        if cur != tile::AIR && !tile_def(cur).frail || !World::inside(x, y - 1) {
            return false;
        }
        if d.needs == Needs::Nothing && !self.anchored(x, y) && t != tile::ROPE {
            return false;
        }
        if t == tile::ROPE
            && !(self.world.solid(x, y - 1)
                || self.world.get(x, y - 1) == tile::ROPE
                || self.world.get(x, y + 1) == tile::ROPE
                || tile_def(self.world.get(x, y - 1)).platform
                || self.anchored(x, y))
        {
            return false;
        }
        if t == tile::SAPLING && !matches!(self.world.get(x, y + 1), tile::GRASS | tile::DIRT | tile::SNOW) {
            return false;
        }
        if d.wide
            && [-1, 1]
                .iter()
                .any(|dx| tile_def(self.world.get(x + dx, y)).wide || self.world.solid(x + dx, y))
        {
            return false;
        }
        if t == tile::DOOR && self.world.solid(x, y - 1) && !self.world.solid(x, y + 1) {
            return false;
        }
        if d.solid && t != tile::DOOR {
            let c = tile_center(x, y) + vec2(0.0, 0.5);
            let b = Body::new(c, 0.98, 0.98);
            // Never inside anybody: someone playing, a Kin (standing or fallen) or a creature.
            if self.player_in(&b)
                || self.kin.iter().any(|k| k.body.overlaps(&b))
                || self.mobs.iter().any(|m| m.body.overlaps(&b))
            {
                return false;
            }
        }
        self.world.supported(x, y, t)
    }
    fn anchored(&self, x: i32, y: i32) -> bool {
        self.world.wall(x, y) != 0
            || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(a, b)| {
                let t = self.world.get(x + a, y + b);
                self.world.solid(x + a, y + b)
                    || self.world.wall(x + a, y + b) != 0
                    || t == tile::PLATFORM
                    || t == tile::TRUNK
                    || super::works::holds(t)
                    || t == tile::LADDER && *a == 0
            })
    }

    fn place_held(&mut self, aim: Vec2, as_wall: bool) {
        let Some(s) = self.player.held() else { return };
        let (x, y) = (aim.x.floor() as i32, aim.y.floor() as i32);
        let reach = if self.player.charm(Charm::Mason) { BUILD_REACH + 5.0 } else { BUILD_REACH };
        if tile_center(x, y).distance(self.player.body.center()) > reach
            || !self.can_place(s.id, x, y, as_wall)
        {
            return;
        }
        self.player.cooldown = 0.09;
        if !self.thrifty() {
            self.player.bag.take_slot(self.player.sel, 1);
        }
        self.put_item(s.id, x, y, as_wall);
        if !as_wall {
            let look = tile_center(x, y) - self.player.body.center();
            self.machine_placed(x, y, Some(look));
            self.note_placed(s.id, x, y);
        }
    }
    /// Places an item's tile, with effects. Shared by the player and the Kin.
    pub fn put_item(&mut self, id: ItemId, x: i32, y: i32, as_wall: bool) {
        let Some(t) = item_def(id).tile else { return };
        let at = tile_center(x, y);
        if as_wall {
            self.world.put_wall(x, y, t);
            self.world.wake(x, y);
        } else {
            self.world.set(x, y, t);
            self.stones_see(x, y, t);
            if (tile::WORKBENCH..=tile::LOOM).contains(&t) {
                self.ext.brain.stations.push((t, (x, y)));
            }
            if t == tile::TURRET {
                self.ext.turrets.push(((x, y), 0.0));
            }
            if !self.stats.placed.contains(&t) {
                self.stats.placed.push(t);
            }
        }
        self.fx.push(Fx::Placed { at, tile: t });
        self.noise(at, 0.1, true);
    }

    /// Use the thing under the cursor or, with the key, the nearest usable thing.
    fn interact(&mut self, aim: Vec2, by_key: bool) -> bool {
        let me = self.player.body.center();
        // Help a fallen Kin first.
        if let Some(i) = self.kin.iter().position(|k| k.downed > 0.0 && k.body.center().distance(me) < 2.6) {
            self.revive(i);
            return true;
        }
        // life: care for the ill with what is in hand, answer whoever asks, step into a quarrel.
        if by_key && (self.treat_near() || self.answer_near() || self.step_in(me)) {
            return true;
        }
        let (ax, ay) = (aim.x.floor() as i32, aim.y.floor() as i32);
        let mut spots = vec![];
        if tile_center(ax, ay).distance(me) < REACH + 0.8 {
            spots.extend([(ax, ay), (ax, ay + 1), (ax - 1, ay), (ax + 1, ay)]);
        }
        if self.clan_talk(aim, by_key) {
            return true;
        }
        if by_key {
            if let Some(k) = self.kin.iter().find(|k| k.body.center().distance(aim) < 0.9)
                && k.body.center().distance(me) < 8.0
            {
                self.fx.push(Fx::Open(Panel::Kin));
                return true;
            }
            let (px, py) = self.player.body.tile();
            let mut near: Vec<(i32, i32)> =
                (-3..=3).flat_map(|dx| (-2..=1).map(move |dy| (px + dx, py + dy))).collect();
            // Things that turn round only do so when they are pointed at.
            near.retain(|p| !super::works::turns(self.world.get(p.0, p.1)));
            near.sort_by_key(|(x, y)| (x - px).abs() + (y - py).abs());
            spots.extend(near);
        }
        spots.into_iter().any(|(x, y)| self.use_tile(x, y))
    }

    fn use_tile(&mut self, x: i32, y: i32) -> bool {
        let t = self.world.get(x, y);
        let at = tile_center(x, y);
        match t {
            tile::DOOR | tile::DOOR_OPEN => self.toggle_door(x, y),
            tile::CHEST | tile::CAGE => {
                self.break_tile(x, y, 0, true);
            }
            tile::WORKBENCH | tile::FORGE | tile::KITCHEN | tile::LOOM => {
                if let Some(s) = super::db::Station::of_tile(t) {
                    self.fx.push(Fx::Open(Panel::Station(s)));
                }
            }
            tile::HEARTH => self.fx.push(Fx::Open(Panel::Colony)),
            tile::BED => return self.use_bed((x, y)),
            _ if super::works::holds(t) => return self.use_machine(x, y),
            tile::WAYSTONE => {
                let (x, y) = self.wake_spot();
                self.command(super::game::Cmd::Travel(x, y));
            }
            tile::SEAL_SHRINE => {
                if self.siege.is_some() {
                    return false;
                }
                if self.opened.get(self.seal_index(x, y)) == Some(&true) {
                    self.fx_at(Sfx::Gong, at);
                    self.fx.push(Fx::Ring { at, r: 22.0, color: [1.0, 0.85, 0.5], ping: true });
                } else {
                    self.fx.push(Fx::Open(Panel::Seal));
                }
            }
            tile::ECHOSTONE => {
                if self.world.meta(x, y) != 0 {
                    return false;
                }
                self.world.set_meta(x, y, 1);
                let who = self.companion_or_me();
                let place = self
                    .world
                    .places
                    .iter()
                    .min_by_key(|p| p.off(x, y))
                    .map_or("the dark".into(), |p| p.name.clone());
                self.fx_at(Sfx::Gong, at);
                self.fx.push(Fx::Ring { at, r: 30.0, color: [0.7, 0.6, 1.0], ping: true });
                self.tell(Tale::Memory, &who, "", &place, 0);
                let lore = *self.rng.pick(super::director::LORE);
                self.toast("The shrine remembers", lore, [186, 170, 255]);
            }
            tile::BERRYBUSH if self.world.meta(x, y) == 0 => {
                self.world.set_meta(x, y, 1);
                self.drop_item(at, item::BERRY, 3);
                self.fx_at(Sfx::Pickup, at);
            }
            tile::BARLEY if self.world.meta(x, y) >= 3 => {
                self.world.set_meta(x, y, 0);
                self.drop_item(at, item::BARLEY, 3);
                self.fx_at(Sfx::Pickup, at);
            }
            tile::FARMSOIL if self.world.get(x, y - 1) == tile::AIR => {
                if self.player.bag.take(item::BARLEY, 1) == 0 {
                    return false;
                }
                self.world.set(x, y - 1, tile::BARLEY);
                self.fx.push(Fx::Placed { at, tile: tile::BARLEY });
            }
            tile::CART | tile::LIFT | tile::SPYGLASS | tile::CALLSTONE | tile::LIGHTSTONE => {
                return self.use_works(x, y);
            }
            tile::GRAVE if self.read_stone((x, y)) => {}
            tile::GRAVE => {
                let txt = self
                    .chronicle
                    .iter()
                    .rev()
                    .find(|c| c.2 == Tone::Loss && c.1.contains(" died."))
                    .map_or("Somebody rests here.".to_string(), |c| c.1.clone());
                self.toast("A grave", txt, [160, 170, 220]);
            }
            _ => return false,
        }
        true
    }
    pub fn toggle_door(&mut self, x: i32, y: i32) {
        let open = self.world.get(x, y) == tile::DOOR_OPEN;
        let (a, b) = if open { (tile::DOOR_OPEN, tile::DOOR) } else { (tile::DOOR, tile::DOOR_OPEN) };
        // A doorway is as tall as the doors stacked in it.
        let mut ys = vec![y];
        ys.extend((1..4).map(|d| y - d).take_while(|y| self.world.get(x, *y) == a));
        ys.extend((1..4).map(|d| y + d).take_while(|y| self.world.get(x, *y) == a));
        if b == tile::DOOR && ys.iter().any(|y| self.player.body.dist_to_box(tile_center(x, *y)) < 0.5) {
            return;
        }
        for y in ys {
            self.world.put(x, y, b);
            self.world.wake(x, y);
        }
        self.fx_at(Sfx::Door, tile_center(x, y));
    }

    /// E on a bed: it is yours from now on, or free again. Whoever had it finds another.
    fn use_bed(&mut self, p: (i32, i32)) -> bool {
        let at = tile_center(p.0, p.1);
        let Some(me) = self.ext.me.as_mut() else { return false };
        let mine = me.bed == Some(p);
        me.bed = (!mine).then_some(p);
        if !mine {
            for k in self.kin.iter_mut().filter(|k| k.bed == Some(p)) {
                k.bed = None;
            }
        }
        let line = match (mine, self.is_home(p)) {
            (true, _) => "Anyone may sleep here now",
            (false, true) => "Your bed. You wake up here",
            (false, false) => "Your bed. In a room you would wake up here",
        };
        self.say(at - vec2(0.0, 1.0), line, [220, 214, 240]);
        self.fx_at(Sfx::Pickup, at);
        true
    }

    /// Detonates a thunderpot.
    pub fn explode(&mut self, at: Vec2, r: f32) {
        self.kindle(at, r);
        let (cx, cy) = (at.x.floor() as i32, at.y.floor() as i32);
        let n = r.ceil() as i32;
        let tier = self.best_tier;
        for y in cy - n..=cy + n {
            for x in cx - n..=cx + n {
                let c = tile_center(x, y);
                let t = self.world.get(x, y);
                let d = tile_def(t);
                if c.distance(at) <= r
                    && t != tile::AIR
                    && t != tile::BLASTKEG
                    && d.hard >= 0.0
                    && d.tier <= tier
                {
                    self.break_tile(x, y, 0, false);
                }
            }
        }
        for i in 0..self.mobs.len() {
            let d = self.mobs[i].body.center().distance(at);
            if d < r + 1.5 {
                self.hurt_mob(i, 70.0 * (1.2 - d / (r + 2.0)), at, 16.0, true);
            }
        }
        for i in 0..self.kin.len() {
            if self.kin[i].body.center().distance(at) < r {
                self.hurt_kin(i, 28.0, "Stood too close to a Bomb.");
            }
        }
        let near = |p: &Player| p.body.center().distance(at) < r;
        self.hurt_people(near, 30.0, at, "Stood too close to a Bomb.");
        self.fx.push(Fx::Burst { at, color: [255, 190, 90], n: 60, up: 8.0 });
        self.fx.push(Fx::Ring { at, r: r * 5.0, color: [1.0, 0.6, 0.3], ping: true });
        self.fx.push(Fx::Shake(1.0));
        self.fx.push(Fx::Stop(0.06));
        self.fx_at(Sfx::Boom, at);
        self.noise(at, 3.0, true);
        if !self.chronicle.iter().any(|c| c.0 == self.day && c.1.contains("explosives")) {
            let who = self.player.name.clone();
            self.tell(Tale::Bomb, &who, "", "", 0);
        }
    }

    pub fn pot_lands(&mut self, p: Pot, at: Vec2) {
        match p {
            Pot::Bomb => self.explode(at, 3.2),
            Pot::Glow => {
                let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
                let spot = [(x, y), (x, y - 1), (x - 1, y), (x + 1, y)].into_iter().find(|(x, y)| {
                    self.world.get(*x, *y) == tile::AIR && self.world.supported(*x, *y, tile::TORCH)
                });
                match spot {
                    Some((x, y)) => {
                        self.world.set(x, y, tile::TORCH);
                        self.fx.push(Fx::Burst { at, color: [120, 255, 210], n: 14, up: 2.0 });
                    }
                    None => self.drop_item(at, item::GLOWPOT, 1),
                }
            }
            Pot::Fire => self.fire_at(at),
            Pot::Decoy => {
                self.fx.push(Fx::Ring { at, r: 9.0, color: [1.0, 0.8, 0.4], ping: false });
                self.fx_at(Sfx::Chatter, at);
                self.noise(at, 2.0, false);
                let body = Body::new(at, 0.3, 0.3);
                let mut s = Shot::new(ShotKind::Chatter, body.pos, Vec2::ZERO, 0.0, true);
                s.life = 7.0;
                self.shots.push(s);
            }
        }
    }

    /// Which hotbar slot best matches the tile kind, used by UI hints.
    pub fn recipe_for(&self, id: ItemId) -> Option<usize> {
        db().recipes.iter().position(|r| r.out == id)
    }
}
