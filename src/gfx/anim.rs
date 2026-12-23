//! How people move on screen beyond walking: blows with a wind-up, an impact and a recoil, hard
//! landings, idle fidgets, waves, cheers and the poses of their work. All of it is presentation:
//! `Effects::watch` reads the world once a tick and never writes to it, so the game plays the
//! same with or without it, online or not.
use super::arrive::{Pose, STAND, arc, smooth};
use super::art::Hold;
use super::fx::{Effects, Part};
use crate::sim::body::DT;
use crate::sim::db::{ItemId, ItemKind, Station, db, item_def};
use crate::sim::game::Game;
use crate::sim::kin::Task;
use crate::sim::rng::hash2;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::{FRAC_PI_2, PI};

/// Fall speed (tiles a second) that sits someone down: about eight tiles of drop.
pub const HARD: f32 = 26.0;
/// Kin fall slower and are hurt from this speed on: that sits them down.
const HARD_KIN: f32 = 19.0;
/// Fall speed of a landing worth a real squash.
const SOFT: f32 = 10.0;
/// How long a hard landing keeps someone on the ground, from the bump to standing.
pub const SIT: f32 = 0.75;
/// From here on, moving gets the player straight up. The controls themselves are never held.
pub const SIT_HOLD: f32 = 0.25;
/// Impact frames held still at the moment of a blow: the hit-stop.
pub const HIT: f32 = 2.0 * DT;
/// The recoil after an impact.
const RECOIL: f32 = 0.08;
/// A long time ago.
const NEVER: f32 = 99.0;

/// Something to do while standing about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fidget {
    #[default]
    None,
    Look,
    Stretch,
    Scratch,
    Yawn,
    Shiver,
    Wipe,
}
impl Fidget {
    fn len(self) -> f32 {
        match self {
            Fidget::None => 0.0,
            Fidget::Look => 1.4,
            Fidget::Stretch => 1.5,
            Fidget::Scratch => 1.3,
            Fidget::Yawn => 1.8,
            Fidget::Shiver => 1.6,
            Fidget::Wipe => 1.2,
        }
    }
}

/// What the screen remembers about one person between ticks.
#[derive(Clone, Debug)]
pub struct Fig {
    pub id: u32,
    pub pos: Vec2,
    /// Which way they look, 1 or -1.
    pub facing: f32,
    seen: bool,
    swing: f32,
    /// Seconds since the last blow, between the last two, and how many so far.
    pub blow: f32,
    pub gap: f32,
    pub blows: u32,
    /// The last blow was a fight, not work on a block.
    pub fight: bool,
    /// Fastest fall this time in the air, and seconds in the air.
    fall: f32,
    pub air: f32,
    ground: bool,
    /// Seconds since landing, and how fast that landing was.
    pub land: f32,
    pub thud: f32,
    /// That landing was hard enough to sit them down.
    pub sat: bool,
    pub still: f32,
    pub fidget: Fidget,
    pub fidget_t: f32,
    rest: f32,
    fidgets: u32,
    hp: f32,
    pub flinch: f32,
    pub cheer: f32,
    pub wave: f32,
    pub wave_dir: i8,
    apart: f32,
    downed: bool,
    pub rescued: f32,
    /// Seconds of work lately: long enough and the brow gets wiped.
    pub busy: f32,
}
impl Fig {
    fn new(id: u32, s: &Seen) -> Fig {
        Fig {
            id,
            pos: s.pos,
            facing: 1.0,
            seen: true,
            swing: s.swing,
            blow: NEVER,
            gap: 0.35,
            blows: 0,
            fight: false,
            fall: 0.0,
            air: 0.0,
            ground: s.ground,
            land: NEVER,
            thud: 0.0,
            sat: false,
            still: 0.0,
            fidget: Fidget::None,
            fidget_t: 0.0,
            rest: 1.0 + (hash2(id as i32, 5) % 30) as f32 * 0.1,
            fidgets: 0,
            hp: s.hp,
            flinch: NEVER,
            cheer: NEVER,
            wave: NEVER,
            wave_dir: 1,
            apart: 0.0,
            downed: s.downed,
            rescued: NEVER,
            busy: 0.0,
        }
    }
    pub fn blow(&self) -> Option<Blow> {
        (self.blow < 3.0).then_some(Blow { t: self.blow, gap: self.gap, n: self.blows })
    }
}

/// Kin walk their routes without the body's physics, so its ground flag only means something
/// while they fall: anyone not dropping counts as standing.
pub fn kin_ground(b: &crate::sim::body::Body) -> bool {
    b.ground || b.vel.y.abs() < 0.5
}

/// Where the weather and the hour leave someone.
#[derive(Clone, Copy, Default)]
struct Mood {
    cold: bool,
    hot: bool,
    night: bool,
}

/// What is known about someone this tick.
struct Seen {
    pos: Vec2,
    vel: Vec2,
    ground: bool,
    /// In water or on a wall: neither falling nor landing.
    held_up: bool,
    swing: f32,
    hp: f32,
    busy: bool,
    still: bool,
    downed: bool,
    /// Blows land with bare fists, here.
    fist: Option<Vec2>,
    mood: Mood,
    /// Distance to the player and which way they are.
    near: Option<(f32, i8)>,
    /// Landing speed that sits them down.
    hard: f32,
    /// Blows now would be a fight.
    fight: bool,
}

impl Effects {
    /// Watches everyone drawn on the person rig, once a tick after `tick`.
    pub fn watch(&mut self, g: &Game) {
        for f in &mut self.figs {
            f.seen = false;
        }
        let day = g.daylight();
        let w = &g.world;
        let mood = |p: Vec2| {
            let x = p.x.floor() as i32;
            let open = p.y < w.surface_at(x) as f32 + 6.0;
            // life: how it feels, walls and clothes counted (sim/life.rs).
            let f = g.comfort((x, (p.y - 0.5).floor() as i32), false, false);
            Mood { cold: f.cold > 0.15, hot: f.hot > 0.16, night: open && day < 0.3 }
        };
        let you = g.player.body.pos;
        if let Some(me) = &g.ext.me
            && g.player.dead <= 0.0
        {
            let p = &g.player;
            let b = &p.body;
            let fist = p
                .held()
                .is_none_or(|s| item_def(s.id).tile.is_some())
                .then(|| g.dig_target(p.aim).map_or(p.aim, |(x, y)| vec2(x as f32 + 0.5, y as f32 + 0.5)));
            let s = Seen {
                pos: b.pos,
                vel: b.vel,
                ground: b.ground,
                held_up: b.wet || p.climbing,
                swing: p.swing,
                hp: p.hp,
                busy: p.swing > 0.0,
                still: b.ground && b.vel.x.abs() < 0.3 && p.swing <= 0.0 && !p.climbing && !b.wet,
                downed: false,
                fist,
                mood: mood(b.pos),
                near: None,
                hard: HARD,
                fight: false,
            };
            self.observe(w, me.id, &s);
        }
        let me = g.ext.me.is_some() && g.player.dead <= 0.0;
        for k in &g.kin {
            let lying = k.asleep || k.downed > 0.0;
            let b = &k.body;
            let working = matches!(k.task, Task::Dig(_) | Task::Chop(_) | Task::Build(_) | Task::Cook(_));
            let s = Seen {
                pos: b.pos,
                vel: b.vel,
                ground: kin_ground(b),
                held_up: b.wet || k.climbing,
                swing: if matches!(k.task, Task::Cook(_)) { 0.0 } else { k.swing },
                hp: k.hp,
                busy: working,
                still: !lying
                    && b.ground
                    && k.step >= k.route.len()
                    && k.swing <= 0.0
                    && matches!(k.task, Task::Idle | Task::Walk | Task::Help(_)),
                downed: k.downed > 0.0,
                fist: None,
                mood: mood(b.pos),
                near: me.then(|| (b.pos.distance(you), if you.x < b.pos.x { -1 } else { 1 })),
                hard: HARD_KIN,
                fight: !matches!(
                    k.task,
                    Task::Dig(_)
                        | Task::Build(_)
                        | Task::Chop(_)
                        | Task::Gather(_)
                        | Task::Plant(_)
                        | Task::Cook(_)
                ),
            };
            self.observe(w, k.id, &s);
        }
        // A raid beaten: everyone still standing cheers.
        let raid = g.tide.is_some() || g.siege.is_some();
        if self.raid && !raid {
            for f in &mut self.figs {
                if f.seen && !f.downed {
                    f.cheer = 0.0;
                }
            }
        }
        self.raid = raid;
        self.figs.retain(|f| f.seen);
        // life: scenes, signs of illness and tiredness, and whoever has fallen.
        for k in g.kin.iter().chain(&g.ext.me) {
            if let Some(f) = self.figs.iter_mut().find(|f| f.id == k.id) {
                f.facing = f32::from(k.facing);
            }
        }
        self.watch_life(g);
        self.watch_fall(g);
        self.settle_rites(g);
        self.tracks.tick(g, DT);
    }

    fn observe(&mut self, w: &World, id: u32, s: &Seen) {
        let i = if let Some(i) = self.figs.iter().position(|f| f.id == id) {
            i
        } else {
            self.figs.push(Fig::new(id, s));
            self.figs.len() - 1
        };
        let f = &mut self.figs[i];
        f.seen = true;
        f.pos = s.pos;
        for t in [&mut f.blow, &mut f.land, &mut f.flinch, &mut f.cheer, &mut f.wave, &mut f.rescued] {
            *t = (*t + DT).min(NEVER);
        }
        let mut punch = None;
        if s.swing > f.swing + 0.05 {
            if f.blow < 1.5 {
                f.gap = f.blow.clamp(0.15, 1.2);
            }
            f.blow = 0.0;
            f.blows = f.blows.wrapping_add(1);
            f.fight = s.fight;
            punch = s.fist;
        }
        f.swing = s.swing;
        // Landings: how fast they came down decides between a squash and a bump on the bottom.
        let mut thump = false;
        if s.held_up {
            (f.fall, f.air) = (0.0, 0.0);
        } else if !s.ground {
            f.fall = f.fall.max(s.vel.y);
            f.air += DT;
        } else {
            if !f.ground && f.fall > 3.0 {
                f.thud = f.fall;
                f.land = 0.0;
                f.sat = f.fall >= s.hard;
                thump = f.sat;
            }
            (f.fall, f.air) = (0.0, 0.0);
        }
        f.ground = s.ground || s.held_up;
        if s.hp < f.hp - 0.5 {
            f.flinch = 0.0;
        }
        f.hp = s.hp;
        if f.downed && !s.downed {
            f.rescued = 0.0;
        }
        f.downed = s.downed;
        f.busy = if s.busy { (f.busy + DT).min(60.0) } else { (f.busy - DT * 0.1).max(0.0) };
        // Fidgets: now and then, never two in a row without a pause.
        if s.still {
            f.still += DT;
        } else {
            f.still = 0.0;
            f.fidget = Fidget::None;
        }
        if f.fidget == Fidget::None {
            if f.still > 2.0 {
                f.rest -= DT;
                if f.rest <= 0.0 {
                    f.fidgets = f.fidgets.wrapping_add(1);
                    let roll = hash2(id as i32, f.fidgets as i32);
                    let m = s.mood;
                    f.fidget = if m.cold && !roll.is_multiple_of(3) {
                        Fidget::Shiver
                    } else if (m.hot || f.busy > 20.0) && !roll.is_multiple_of(3) {
                        f.busy = 0.0;
                        Fidget::Wipe
                    } else if m.night && roll.is_multiple_of(2) {
                        Fidget::Yawn
                    } else {
                        [Fidget::Look, Fidget::Stretch, Fidget::Scratch, Fidget::Look]
                            [(roll >> 4) as usize % 4]
                    };
                    f.fidget_t = 0.0;
                }
            }
        } else {
            f.fidget_t += DT;
            if f.fidget_t > f.fidget.len() {
                f.fidget = Fidget::None;
                f.rest = 2.5 + (hash2(id as i32, f.fidgets as i32 + 7) % 40) as f32 * 0.1;
            }
        }
        // A wave for the player after a good while apart.
        if let Some((d, toward)) = s.near {
            if d > 16.0 {
                f.apart = (f.apart + DT).min(NEVER);
            } else if d < 4.5 && f.apart > 20.0 && f.wave > 3.0 && !s.downed {
                f.wave = 0.0;
                f.wave_dir = toward;
                f.apart = 0.0;
            } else if d < 8.0 {
                f.apart = 0.0;
            }
        }
        if let Some(at) = punch {
            // A small puff where the knuckles meet it, on the near face.
            let body = s.pos - vec2(0.0, 0.9);
            self.puff(at + (body - at).normalize_or_zero() * 0.6, [214, 204, 190], 2, 0.25);
        }
        if thump {
            self.dust(w, s.pos, 10, 3.5);
            self.puff(s.pos - vec2(0.0, 0.2), [200, 190, 176], 3, 0.45);
        }
    }

    /// The watched state of person `id`.
    pub fn fig(&self, id: u32) -> Option<&Fig> {
        self.figs.iter().find(|f| f.id == id)
    }

    /// Someone crafted something: whoever stands there cheers.
    pub(super) fn crafted(&mut self, at: Vec2) {
        if let Some(f) = self
            .figs
            .iter_mut()
            .filter(|f| f.pos.distance(at) < 3.0)
            .min_by(|a, b| a.pos.distance(at).total_cmp(&b.pos.distance(at)))
        {
            f.cheer = 0.0;
        }
    }

    /// Chips from a blow on a block, by what it is made of: wood chips, stone grit and sparks,
    /// clods of earth, glints off crystal. `from` is where the blow came from, if known.
    pub(super) fn chips(&mut self, at: Vec2, chip: Chip, color: [u8; 3], mine: bool, from: Option<Vec2>) {
        let out = from.map_or(vec2(0.0, -1.0), |f| (f - at).normalize_or(vec2(0.0, -1.0)));
        // Off the struck face, not out of the middle of the block.
        let at = at + out * 0.55;
        let n = if mine { 1.0 } else { 0.5 };
        let hot = if self.flashes { 1.0 } else { 0.35 };
        let fling =
            |fx: &mut Effects, k: u32, c: [u8; 3], speed: (f32, f32), size: f32, grav: f32, glow: f32| {
                for _ in 0..k {
                    let side = out + vec2(fx.rng.range(-1.1, 1.1), fx.rng.range(-1.3, 0.2));
                    let v = side.normalize_or(out) * fx.rng.range(speed.0, speed.1);
                    let life = fx.rng.range(0.25, 0.55);
                    let shade = fx.rng.range(0.8, 1.15);
                    fx.parts.push(Part {
                        pos: at + vec2(fx.rng.range(-0.2, 0.2), fx.rng.range(-0.25, 0.25)),
                        vel: v,
                        life,
                        max: life,
                        size,
                        color: c.map(|v| (f32::from(v) * shade).min(255.0) as u8),
                        glow,
                        grav,
                        collide: grav > 0.0,
                    });
                }
            };
        let few = |k: f32| (k * n).round() as u32;
        match chip {
            Chip::Wood => {
                fling(self, few(3.0), color, (3.0, 6.0), 2.0, 30.0, 0.0);
                fling(self, few(2.0), [236, 206, 150], (4.0, 7.0), 1.0, 26.0, 0.0);
            }
            Chip::Earth => {
                fling(self, few(3.0), color, (2.0, 4.5), 2.0, 26.0, 0.0);
                self.puff(at, color.map(|c| c / 2 + 100), few(2.0), 0.35);
            }
            Chip::Stone | Chip::Metal => {
                fling(self, few(3.0), color, (3.0, 6.5), 1.0, 28.0, 0.0);
                let sparks = if chip == Chip::Metal { 4.0 } else { 2.0 };
                fling(self, few(sparks), [255, 226, 150], (7.0, 12.0), 1.0, 14.0, hot);
            }
            Chip::Gem => {
                fling(self, few(2.0), color, (2.5, 5.0), 1.0, 22.0, 0.0);
                for _ in 0..few(3.0) {
                    let life = self.rng.range(0.3, 0.55);
                    self.parts.push(Part {
                        pos: at + vec2(self.rng.range(-0.4, 0.4), self.rng.range(-0.4, 0.4)),
                        vel: vec2(self.rng.range(-0.6, 0.6), self.rng.range(-1.2, -0.3)),
                        life,
                        max: life,
                        size: 1.0,
                        color: [236, 244, 255],
                        glow: hot,
                        grav: 0.0,
                        collide: false,
                    });
                }
            }
            Chip::Soft => self.puff(at, color, few(3.0), 0.3),
            Chip::Dull => {
                // It barely scratches: a clank, two sparks and a pinch of dust.
                fling(self, few(2.0), [255, 226, 150], (6.0, 10.0), 1.0, 14.0, hot);
                self.puff(at, [180, 176, 170], 1, 0.25);
            }
        }
    }
}

/// What flies off a struck block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chip {
    Wood,
    Stone,
    Metal,
    Earth,
    Gem,
    Soft,
    Dull,
}
/// The chips of a tile, from what it is cut with and how it sounds: data, not a list of names.
pub fn chip(t: crate::sim::db::TileId) -> Chip {
    use crate::sim::db::{Timbre, Tool, tile, tile_def};
    let d = tile_def(t);
    if t == tile::STILLSTONE {
        return Chip::Dull;
    }
    match (d.tool, d.timbre) {
        (_, Timbre::Crystal | Timbre::Glass) => Chip::Gem,
        (Tool::Axe, _) | (_, Timbre::Wood) if d.tool != Tool::Shovel => Chip::Wood,
        (Tool::Shovel, _) => Chip::Earth,
        (_, Timbre::Soft) => Chip::Soft,
        _ if d.ore || d.timbre == Timbre::Metal => Chip::Metal,
        _ => Chip::Stone,
    }
}

/// One blow as the screen sees it: seconds since it landed, seconds between blows, and which
/// blow it is (blades and fists alternate).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blow {
    pub t: f32,
    pub gap: f32,
    pub n: u32,
}
impl Blow {
    /// For someone not watched (a guest's view, a picture): the sim's own swing counter, which
    /// runs from 1 at the blow down to 0 at `rate` a second.
    pub fn from_swing(swing: f32, rate: f32) -> Option<Blow> {
        (swing > 0.0).then(|| Blow { t: (1.0 - swing) / rate, gap: 0.35, n: 0 })
    }
}

/// Arms and tool at one moment of a blow, in the rig's mirrored space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike {
    /// Working arm angle, tool direction and extra reach.
    pub arm: f32,
    pub dir: f32,
    pub reach: f32,
    /// A fist: the other arm keeps guard, and odd blows are thrown with the back arm.
    pub fist: bool,
    pub swap: bool,
    /// Whole body tipped into the blow, and the upper body pushed after it (pixels).
    pub lean: f32,
    pub lunge: f32,
    /// The tool squashed along its length at the impact.
    pub squash: f32,
    /// Ghosts of the arc just swept: the tool direction and reach it came from, and strength.
    pub smear: Option<(f32, f32, f32)>,
    /// 1 in the blow, easing to 0 as the arms go back to carrying.
    pub on: f32,
}
/// Arm angle of a raised guard, the fist by the chin.
pub const GUARD: f32 = -2.2;

/// A key pose of a blow: tool direction, extra reach, body lean, and how far the direction
/// follows the aim (1 is relative to it; less keeps a wind-up overhead wherever the work is).
#[derive(Clone, Copy)]
struct Key(f32, f32, f32, f32);
impl Key {
    fn to(self, o: Key, k: f32) -> Key {
        let m = |a: f32, b: f32| a + (b - a) * k;
        Key(m(self.0, o.0), m(self.1, o.1), m(self.2, o.2), m(self.3, o.3))
    }
    fn dir(self, aim: f32) -> f32 {
        aim * self.3 + self.0
    }
}

/// Wind-up, impact and recoil for each way of hitting. Blades and fists alternate.
fn keys(h: Hold, fist: bool, odd: bool) -> Option<[Key; 3]> {
    if fist {
        // Cocked by the hip, straight out, a little bounce back.
        return Some([Key(2.3, 0.0, -0.04, 1.0), Key(0.0, 0.0, 0.1, 1.0), Key(0.5, 0.0, 0.04, 1.0)]);
    }
    Some(match h {
        // Up over the shoulder and down so the point bites in.
        Hold::Pick => [Key(-2.0, 0.0, -0.06, 0.35), Key(0.2, 0.0, 0.14, 1.0), Key(-0.45, 0.0, 0.07, 1.0)],
        // Right overhead, a heavy chop with the whole body behind it.
        Hold::Axe => [Key(-2.25, 0.0, -0.08, 0.3), Key(0.15, 0.0, 0.2, 1.0), Key(-0.5, 0.0, 0.1, 1.0)],
        // A short, quick tap.
        Hold::Hammer => [Key(-1.5, 0.0, -0.03, 0.8), Key(0.05, 0.0, 0.07, 1.0), Key(-0.35, 0.0, 0.03, 1.0)],
        // Drawn back low, driven in, heaved up with its load.
        Hold::Shovel => [Key(0.45, -2.5, -0.04, 0.3), Key(0.15, 3.0, 0.12, 1.0), Key(-1.0, 1.0, 0.02, 0.6)],
        // Pulled back, thrust, slowly drawn in again.
        Hold::Spear => [Key(0.0, -7.0, -0.06, 1.0), Key(0.0, 6.0, 0.16, 1.0), Key(0.0, 3.5, 0.08, 1.0)],
        Hold::Blade | Hold::Torch | Hold::Other => {
            if odd {
                // A backhand slash rising.
                [Key(1.4, 0.0, 0.0, 1.0), Key(-1.4, 0.0, 0.06, 1.0), Key(-1.7, 0.0, 0.03, 1.0)]
            } else {
                // A downward slash that follows through.
                [Key(-2.3, 0.0, -0.05, 1.0), Key(0.9, 0.0, 0.1, 1.0), Key(1.15, 0.0, 0.08, 1.0)]
            }
        }
        Hold::Bow | Hold::Rod | Hold::Horn | Hold::Auger => return None,
    })
}

fn ease_out(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x) * (1.0 - x)
}

/// Where arms and tool are `b.t` seconds after a blow. The blow itself is instant in the
/// simulation, so the swing is drawn backwards from it: the impact frames are held, the tool
/// recoils, then winds up for the next blow, ready just before it is due, and holds there a
/// moment before going back to carrying. None once it is fully back.
pub fn strike(h: Hold, fist: bool, b: Blow, aim: f32) -> Option<Strike> {
    let odd = b.n % 2 == 1;
    let now = keys(h, fist, odd)?;
    let next = keys(h, fist, !odd)?;
    let [from, hit, back] = now;
    let wind = next[0];
    let t = b.t;
    let ready = (b.gap * 0.85).clamp(HIT + RECOIL + 0.06, 0.9);
    let hold = ready + 0.3 + b.gap * 0.5;
    let (k, on) = if t < HIT {
        (hit, 1.0)
    } else if t < HIT + RECOIL {
        (hit.to(back, ease_out((t - HIT) / RECOIL)), 1.0)
    } else if t < ready {
        (back.to(wind, smooth((t - HIT - RECOIL) / (ready - HIT - RECOIL))), 1.0)
    } else {
        (wind, 1.0 - smooth((t - hold) / 0.25))
    };
    if on <= 0.0 {
        return None;
    }
    let dir = k.dir(aim);
    let smear = (t < HIT + DT).then(|| (from.dir(aim), from.1, 1.0 - t / (HIT + DT) * 0.5));
    Some(Strike {
        arm: dir - FRAC_PI_2,
        dir,
        reach: k.1,
        fist,
        swap: fist && odd,
        lean: k.2,
        lunge: k.2.max(0.0) * if fist { 18.0 } else { 8.0 },
        squash: if t < HIT {
            0.8
        } else if t < HIT + DT {
            0.92
        } else {
            1.0
        },
        smear,
        on,
    })
}

/// Eyes and mouth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    #[default]
    Open,
    Shut,
    /// Mouth wide: a yawn or a cheer.
    Wide,
    /// life: eyes big and round, brows down, brows up, squeezed shut, and happy arcs.
    Big,
    Cross,
    Sad,
    Pain,
    Grin,
}

/// What the rig needs to know about someone to pose them.
pub struct Ctx {
    pub time: f32,
    pub id: u32,
    pub moving: bool,
    pub ground: bool,
    pub wet: bool,
    pub climbing: bool,
    pub vel: Vec2,
    /// Walk phase in radians, as the rig swings legs by it.
    pub walk: f32,
    pub task: Task,
    pub asleep: bool,
    pub downed: bool,
    pub striking: bool,
    /// Something carried home.
    pub load: Option<ItemId>,
}

/// How someone is drawn this frame besides their tool: a body pose, arms alone, the face and
/// little props.
#[derive(Clone, Copy, Debug, Default)]
pub struct Act {
    pub pose: Option<Pose>,
    /// Back and front arm on their own, legs left walking, with a weight.
    pub arms: Option<([f32; 2], f32)>,
    pub face: Face,
    /// Looking the other way for a moment.
    pub turn: bool,
    /// Pixels of sideways shake.
    pub jitter: f32,
    /// Dizzy stars, 0..1.
    pub stars: f32,
    /// A drop of sweat on its way down, 0..1.
    pub sweat: Option<f32>,
    /// A load carried: overhead (true) or on the shoulder.
    pub load: Option<(ItemId, bool)>,
    /// Food at the mouth.
    pub food: bool,
    /// A ladle stirring.
    pub ladle: bool,
    /// Turned to face this way.
    pub face_to: Option<i8>,
    /// A blow drawn from the clock rather than the simulation: hammer taps at a bench, a hoe.
    pub tap: Option<(Hold, Blow)>,
    /// life: what a scene, an illness or a long day adds (gfx/acts.rs).
    pub more: super::acts::More,
}

/// Up over `a` seconds, held, down over `a` seconds before `len`.
fn plateau(t: f32, a: f32, len: f32) -> f32 {
    smooth(t / a) * (1.0 - smooth((t - (len - a)) / a))
}

/// A sit on the ground: hips down, legs out in front.
const SITTING: Pose = Pose { sink: 5.0, lean: -0.6, legs: [-1.25, -1.5], limbs: 1.0, ..STAND };

/// How someone is posed now, from what they are doing and what the screen remembers.
pub fn act(f: Option<&Fig>, c: &Ctx) -> Act {
    let mut a = Act::default();
    let time = c.time;
    let id = c.id as f32;
    // Blinks: every few seconds, each at their own pace.
    let period = 3.2 + (hash2(c.id as i32, 11) % 100) as f32 * 0.02;
    if (time + id * 0.37) % period < 0.11 {
        a.face = Face::Shut;
    }
    if c.downed {
        // Reaching out for help.
        a.arms = Some(([0.3, 2.4 + (time * 2.5 + id).sin() * 0.3], 1.0));
        a.face = Face::Shut;
        return a;
    }
    if c.asleep {
        a.face = Face::Shut;
        return a;
    }
    let Some(f) = f else { return a };
    // A hard landing: bump, dizzy shake, rub of the head, up again.
    if f.sat && f.land < SIT && c.ground {
        let t = f.land;
        let shake = if t > 0.1 { (t * 28.0).sin() * 0.3 * (1.0 - smooth((t - 0.15) / 0.35)) } else { 0.0 };
        let rub = if t > 0.15 { (t * 30.0).sin() * 0.15 } else { 0.0 };
        let mut p = Pose {
            arms: [0.9, -2.7 + rub],
            tilt: -0.1,
            squash: 1.0 - arc(t, 0.12) * 0.2,
            nod: shake,
            ..SITTING
        };
        p = p.to(Pose { limbs: 1.0, ..STAND }, smooth((t - 0.5) / 0.2));
        p.limbs *= 1.0 - smooth((t - 0.68) / 0.07);
        if c.moving {
            // Up and off as soon as they like.
            p = Pose { limbs: 0.0, ..STAND }.to(p, 1.0 - smooth((t - 0.12) / (SIT_HOLD - 0.12)));
        }
        a.pose = Some(p);
        a.stars = if c.moving { 0.0 } else { (1.0 - smooth((t - 0.45) / 0.15)) * smooth((t - 0.06) / 0.04) };
        if t < 0.35 {
            a.face = Face::Shut;
        }
        return a;
    }
    // Hit: flinch back, eyes screwed shut.
    if f.flinch < 0.32 {
        let t = f.flinch;
        let k = if t < 0.05 { t / 0.05 } else { 1.0 - smooth((t - 0.05) / 0.27) };
        a.pose = Some(Pose {
            tilt: -0.22 * k,
            nod: -0.35 * k,
            lean: -k,
            arms: [-1.0, -2.3],
            limbs: if c.striking { 0.0 } else { 0.8 * k },
            squash: 1.0 - 0.06 * k,
            ..STAND
        });
        if k > 0.4 {
            a.face = Face::Shut;
        }
        return a;
    }
    if c.wet && !c.ground {
        let p = if c.moving {
            // Front crawl: arms wheel over, legs flutter.
            let s = time * 7.0 + id;
            let kick = (time * 16.0).sin() * 0.35;
            Pose {
                spin: 1.2,
                arms: [-FRAC_PI_2 - (s + PI).cos() * FRAC_PI_2, -FRAC_PI_2 - s.cos() * FRAC_PI_2],
                legs: [kick, -kick],
                limbs: 1.0,
                ..STAND
            }
        } else {
            // Treading water.
            let s = (time * 5.0 + id).sin();
            Pose {
                tilt: 0.1,
                lift: (time * 3.0).sin(),
                arms: [-1.2 + s * 0.6, -1.4 - s * 0.6],
                legs: [s * 0.5 - 0.2, -s * 0.5 - 0.2],
                limbs: 1.0,
                ..STAND
            }
        };
        a.pose = Some(p);
        return a;
    }
    if c.climbing {
        // Hand over hand, feet finding holds.
        let s = c.walk.sin();
        a.pose = Some(Pose {
            arms: [-2.5 - s * 0.6, -2.5 + s * 0.6],
            legs: [s * 0.7 - 0.3, -s * 0.7 - 0.3],
            sink: s.abs() * 0.8,
            limbs: 1.0,
            ..STAND
        });
        return a;
    }
    if !c.ground {
        let vy = c.vel.y;
        // A push off the ground, a stretch going up, arms up and legs dangling coming down.
        let push = 1.0 - smooth(f.air / 0.06);
        let rise = Pose {
            squash: 1.0 + 0.1 * (1.0 - smooth(f.air / 0.3)) - push * 0.16,
            arms: [0.9, -2.5],
            legs: [0.7, -0.9],
            limbs: 1.0,
            ..STAND
        };
        let wild = smooth((vy - 14.0) / 10.0);
        let flail = (time * 20.0).sin() * 0.35 * wild;
        let fall = Pose {
            squash: 1.0 + smooth(vy / 30.0) * 0.05,
            arms: [-1.9 - wild * 0.6 + flail, -2.3 - wild * 0.4 - flail],
            legs: [0.35 + flail * 0.6, -0.45 - flail * 0.6],
            limbs: 1.0,
            ..STAND
        };
        let mut p = rise.to(fall, smooth((vy + 2.0) / 8.0));
        if c.striking {
            p.arms = STAND.arms;
        }
        a.pose = Some(p);
        if wild > 0.6 {
            a.face = Face::Wide;
        }
        return a;
    }
    // Any landing worth feeling: a squash, deeper the harder.
    if f.land < 0.18 && f.thud > 3.0 {
        let s = ((f.thud - 3.0) / (HARD_KIN - 3.0)).clamp(0.0, 1.0);
        let s = if f.thud >= SOFT { s } else { s * 0.5 };
        let k = arc(f.land, 0.18);
        a.pose = Some(Pose {
            squash: 1.0 - (0.08 + 0.14 * s) * k,
            sink: (1.0 + 2.0 * s) * k,
            legs: [0.5 * s * k, -0.6 * s * k],
            arms: [0.1 + 0.5 * k, -0.15 - 0.4 * k],
            limbs: if c.moving || c.striking { 0.0 } else { 1.0 },
            ..STAND
        });
        return a;
    }
    if c.striking {
        return a;
    }
    if f.cheer < 1.1 {
        // Two little hops, arms up.
        let t = f.cheer;
        let hop = arc(t, 0.32) + arc(t - 0.4, 0.32);
        let wiggle = (t * 18.0).sin() * 0.2;
        a.pose = Some(Pose {
            lift: hop * 4.0,
            squash: 1.0 - arc(t - 0.32, 0.07) * 0.12 - arc(t - 0.72, 0.07) * 0.12,
            arms: [-3.3 + wiggle, -3.0 - wiggle],
            legs: [0.35 * hop, -0.35 * hop],
            limbs: 1.0 - smooth((t - 0.95) / 0.15),
            nod: -0.15,
            ..STAND
        });
        a.face = Face::Wide;
        return a;
    }
    if f.rescued < 1.0 {
        // Up off the ground, arms up: still here.
        let t = f.rescued;
        let up = smooth(t / 0.35);
        let mut p = SITTING.to(STAND, up);
        p.arms = [0.4 - up * 3.0, -0.4 - up * 2.4];
        p.limbs = 1.0 - smooth((t - 0.8) / 0.2);
        a.pose = Some(p);
        a.face = if t > 0.35 { Face::Wide } else { Face::Shut };
        return a;
    }
    if f.wave < 1.8 && !c.moving {
        let t = f.wave;
        let w = smooth(t / 0.15) * (1.0 - smooth((t - 1.6) / 0.2));
        a.arms = Some(([0.1, -3.0 + (t * 13.0).sin() * 0.4], w));
        a.face_to = Some(f.wave_dir);
        a.face = Face::Wide;
        return a;
    }
    if let Some(it) = c.load
        && (c.moving || matches!(c.task, Task::Deposit | Task::Fetch(_)))
    {
        // Blocks go overhead, everything else on the shoulder.
        let over = matches!(item_def(it).kind, ItemKind::Block(_));
        let arms = if over { [-2.85, -2.95] } else { [-0.2 - c.walk.sin() * 0.6, -2.6] };
        a.arms = Some((arms, 1.0));
        a.load = Some((it, over));
        return a;
    }
    match c.task {
        Task::Rest => {
            // Sitting down at home, hands on the knees, nodding along to someone's story.
            let sway = (time * 0.9 + id).sin();
            a.pose = Some(Pose {
                arms: [-0.5, -0.7 + (time * 0.7 + id).sin() * 0.1],
                tilt: sway * 0.03,
                nod: -0.12 + sway * 0.04,
                ..SITTING
            });
            return a;
        }
        Task::Cook(j) => {
            let at = db().recipes.get(j as usize).map_or(Station::Hand, |r| r.at);
            if at == Station::Kitchen {
                // Stirring the pot.
                a.arms = Some(([0.1, -0.95 + (time * 7.0 + id).sin() * 0.25], 1.0));
                a.ladle = true;
                a.pose = Some(Pose { lean: 1.0, nod: 0.25, limbs: 0.0, ..STAND });
            } else if at == Station::Loom {
                let s = (time * 6.0 + id).sin();
                a.arms = Some(([-1.1 + s * 0.3, -1.3 - s * 0.3], 1.0));
            } else {
                // Hammer taps at the bench.
                let gap = 0.45;
                let n = ((time + id) / gap) as u32;
                a.tap = Some((Hold::Hammer, Blow { t: (time + id) % gap, gap, n }));
            }
            return a;
        }
        Task::Plant(_) | Task::Gather(_) => {
            // Down on one knee, patting the soil or picking.
            let pat = (time * 9.0 + id).sin();
            a.pose = Some(Pose {
                sink: 3.2,
                lean: 1.0,
                legs: [1.3, -1.1],
                arms: [0.2, -0.55 + pat * 0.3],
                nod: 0.35,
                limbs: 1.0,
                ..STAND
            });
            return a;
        }
        Task::Eat => {
            let k = smooth(((time * 1.6 + id).sin() + 0.2) * 1.5);
            a.arms = Some(([0.1, -0.4 - k * 2.15], 1.0));
            a.food = true;
            a.pose = Some(Pose { nod: (time * 14.0).sin() * 0.05 * k, limbs: 0.0, ..STAND });
            return a;
        }
        Task::Chat(_) if !c.moving => {
            a.arms = Some(([0.1, -1.1 + (time * 3.3 + id).sin() * 0.45], 0.8));
            a.pose = Some(Pose { nod: (time * 2.2 + id).sin() * 0.08, limbs: 0.0, ..STAND });
            return a;
        }
        _ => {}
    }
    let t = f.fidget_t;
    let len = f.fidget.len();
    match f.fidget {
        Fidget::None => {}
        Fidget::Look => {
            a.turn = t > 0.35 && t < 0.95;
            a.pose = Some(Pose { nod: if a.turn { -0.1 } else { 0.0 }, limbs: 0.0, ..STAND });
        }
        Fidget::Stretch => {
            let k = plateau(t, 0.35, len);
            a.pose = Some(Pose {
                arms: [-2.9, -2.95],
                legs: [0.15, -0.15],
                limbs: k,
                squash: 1.0 + 0.07 * k,
                nod: -0.25 * k,
                ..STAND
            });
            if k > 0.8 {
                a.face = Face::Shut;
            }
        }
        Fidget::Scratch => {
            let k = plateau(t, 0.2, len);
            a.arms = Some(([0.1, -2.75 + (t * 28.0).sin() * 0.12], k));
            a.pose = Some(Pose { nod: 0.15 * k, tilt: -0.03 * k, limbs: 0.0, ..STAND });
        }
        Fidget::Yawn => {
            let k = plateau(t, 0.4, len);
            a.pose = Some(Pose {
                arms: [-2.7, -2.5],
                limbs: k * 0.8,
                squash: 1.0 + 0.05 * k,
                nod: -0.3 * k,
                ..STAND
            });
            if k > 0.5 {
                a.face = Face::Wide;
            }
        }
        Fidget::Shiver => {
            let k = plateau(t, 0.2, len);
            a.jitter = if (time * 30.0) as i32 % 2 == 0 { 0.5 } else { -0.5 } * k;
            a.pose = Some(Pose { arms: [-1.0, -1.3], limbs: k, sink: 0.6 * k, squash: 0.97, ..STAND });
        }
        Fidget::Wipe => {
            let k = plateau(t, 0.2, len);
            a.arms = Some(([0.1, -2.9 + 0.55 * smooth((t - 0.35) / 0.4)], k));
            a.pose = Some(Pose { nod: -0.1 * k, limbs: 0.0, ..STAND });
            if t > 0.5 {
                a.sweat = Some(((t - 0.5) / 0.6).min(1.0));
            }
        }
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::game::Game;
    use crate::sim::player::Input;
    use crate::sim::save;

    fn ctx(f: &Fig, moving: bool) -> Ctx {
        Ctx {
            time: 1.0,
            id: f.id,
            moving,
            ground: true,
            wet: false,
            climbing: false,
            vel: Vec2::ZERO,
            walk: 0.0,
            task: Task::Idle,
            asleep: false,
            downed: false,
            striking: false,
            load: None,
        }
    }

    /// A scripted run: walking, jumping, digging and a long fall.
    fn script(g: &mut Game, t: usize) -> Input {
        let c = g.player.body.center();
        Input {
            x: if t % 300 < 120 {
                1.0
            } else if t % 300 < 200 {
                -1.0
            } else {
                0.0
            },
            jump: t % 97 < 10,
            jump_hit: t.is_multiple_of(97),
            main: t % 300 >= 200,
            main_hit: t % 300 == 200,
            aim: c + vec2(1.0, 1.5),
            ..Input::default()
        }
    }

    #[test]
    fn watching_never_changes_the_game() {
        let mut plain = Game::new(11);
        let mut shown = Game::new(11);
        let mut fx = Effects::default();
        for t in 0..60 * 20 {
            if t == 600 {
                // A long drop, to sit someone down on the way.
                for g in [&mut plain, &mut shown] {
                    let p = g.player.body.pos;
                    g.player.teleport(p - vec2(0.0, 14.0));
                }
            }
            let i = script(&mut plain, t);
            plain.step(&i);
            plain.fx.clear();
            let i = script(&mut shown, t);
            shown.step(&i);
            for f in std::mem::take(&mut shown.fx) {
                fx.handle(&f);
            }
            fx.tick(&shown.world);
            fx.watch(&shown);
            for k in &shown.kin {
                let c = Ctx { id: k.id, task: k.task, ..ctx(&Fig::new(k.id, &seen()), false) };
                let _ = act(fx.fig(k.id), &c);
            }
        }
        assert!(!fx.figs.is_empty(), "people were watched");
        assert_eq!(save::encode(&plain), save::encode(&shown), "same game with or without animation");
    }

    fn seen() -> Seen {
        Seen {
            pos: Vec2::ZERO,
            vel: Vec2::ZERO,
            ground: true,
            held_up: false,
            swing: 0.0,
            hp: 100.0,
            busy: false,
            still: true,
            downed: false,
            fist: None,
            mood: Mood::default(),
            near: None,
            hard: HARD,
            fight: false,
        }
    }

    #[test]
    fn a_hard_landing_sits_down_but_moving_gets_up_within_the_hold() {
        let mut f = Fig::new(1, &seen());
        (f.thud, f.sat) = (HARD + 2.0, true);
        // Standing still, they sit for a while.
        f.land = 0.3;
        let sat = act(Some(&f), &ctx(&f, false)).pose.expect("sitting");
        assert!(sat.sink > 3.0 && sat.limbs > 0.9);
        // Moving, the sit is gone by the hold.
        for land in [SIT_HOLD, SIT_HOLD + 0.1, 0.5] {
            f.land = land;
            let p = act(Some(&f), &ctx(&f, true)).pose.expect("a pose");
            assert!(p.limbs < 0.01 && p.sink < 0.01, "still sitting at {land}");
        }
        // And it ends on its own.
        f.land = SIT;
        let p = act(Some(&f), &ctx(&f, false)).pose;
        assert!(p.is_none_or(|p| p.sink < 0.5));
    }

    #[test]
    fn a_hard_fall_never_holds_the_controls() {
        // The sim knows nothing of the sit: holding right after a long drop moves at once.
        let mut g = Game::new(5);
        let mut fx = Effects::default();
        let p = g.player.body.pos;
        g.player.teleport(p - vec2(0.0, 12.0));
        let mut landed = None;
        for t in 0..240 {
            let i = Input { x: 1.0, aim: g.player.body.center(), ..Input::default() };
            let was = g.player.body.ground;
            g.step(&i);
            g.fx.clear();
            fx.tick(&g.world);
            fx.watch(&g);
            if g.player.body.ground && !was && landed.is_none() {
                landed = Some((t, g.player.body.pos.x));
            }
            if let Some((t0, x0)) = landed
                && t == t0 + 2
            {
                assert!(g.player.body.pos.x > x0, "moving right after landing");
                let id = g.ext.me.as_ref().expect("me").id;
                assert!(fx.fig(id).is_some_and(|f| f.sat), "it was a hard landing");
                return;
            }
        }
        panic!("never landed");
    }

    #[test]
    fn blows_wind_up_hit_and_come_back_to_rest() {
        for h in [Hold::Pick, Hold::Axe, Hold::Shovel, Hold::Hammer, Hold::Blade, Hold::Spear] {
            let b = |t: f32| Blow { t, gap: 0.31, n: 1 };
            let hit = strike(h, false, b(0.0), 0.3).expect("in the blow");
            assert!(hit.squash < 1.0 && hit.smear.is_some(), "{h:?} impact squashes and smears");
            let wound = strike(h, false, b(0.3), 0.3).expect("wound up");
            assert!(wound.smear.is_none() && wound.squash == 1.0);
            assert!(strike(h, false, b(2.0), 0.3).is_none(), "{h:?} back at rest");
        }
        // Fists alternate.
        let a = strike(Hold::Other, true, Blow { t: 0.0, gap: 0.3, n: 1 }, 0.0).expect("a punch");
        let b = strike(Hold::Other, true, Blow { t: 0.0, gap: 0.3, n: 2 }, 0.0).expect("a punch");
        assert_ne!(a.swap, b.swap);
    }

    #[test]
    fn a_blow_throws_only_a_few_chips() {
        for t in 0..db().tiles.len() as u8 {
            let mut fx = Effects::default();
            fx.chips(vec2(5.0, 5.0), chip(t), [120, 100, 90], true, Some(vec2(3.0, 5.0)));
            assert!(fx.parts.len() <= 8, "tile {t} threw {}", fx.parts.len());
        }
    }
}
