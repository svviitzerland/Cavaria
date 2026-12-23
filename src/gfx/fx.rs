//! Client-side juice: particles, rings, floating words, shake and hit-stop.
use super::renderer::{Batch, Look, MAX_RINGS};
use crate::sim::body::{DT, glide};
use crate::sim::clime::Falls;
use crate::sim::db::tile_def;
use crate::sim::game::{Fx, Sfx};
use crate::sim::nature::Weather;
use crate::sim::rng::Rng;
use crate::sim::season::{LANDS, table};
use crate::sim::world::World;
use glam::{DVec2, Vec2, vec2};

pub struct Part {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max: f32,
    pub size: f32,
    pub color: [u8; 3],
    pub glow: f32,
    pub grav: f32,
    pub collide: bool,
}
pub struct Ring {
    pub at: Vec2,
    pub t: f32,
    pub r: f32,
    pub color: [f32; 3],
    pub ping: bool,
}
pub struct Word {
    pub at: Vec2,
    pub vel: Vec2,
    pub text: String,
    pub color: [u8; 3],
    pub t: f32,
    pub life: f32,
    pub big: bool,
    rest: DVec2,
}

pub struct Effects {
    pub parts: Vec<Part>,
    pub rings: Vec<Ring>,
    pub words: Vec<Word>,
    pub trauma: f32,
    pub stop: f32,
    pub hurt: f32,
    pub flash: f32,
    pub time: f32,
    /// 0 disables screen shake, 1 is full.
    pub shake_scale: f32,
    /// Lightning on screen: x as a fraction of the view, seed, strength, unused.
    pub bolt: [f32; 4],
    /// Wind the particles feel, -1..1.
    pub wind: f32,
    last_flash: f32,
    /// Seconds before the sky may flash again: storms stay rare flickers, never a strobe.
    bolt_rest: f32,
    /// People arriving (gfx/arrive.rs).
    pub arrivals: Vec<super::arrive::Visit>,
    /// The Flashes setting: off tones down white flashes and glowing sparks.
    pub flashes: bool,
    /// Steps in the snow (gfx/cover.rs).
    pub tracks: super::cover::Tracks,
    /// Where the listener is, so far-off landings shake the screen less. None shakes fully.
    pub ear: Option<Vec2>,
    /// Everyone on the person rig, as the screen remembers them (gfx/anim.rs).
    pub figs: Vec<super::anim::Fig>,
    /// A raid was on last tick: its end is cheered.
    pub(super) raid: bool,
    /// When a blow last glanced off something too hard.
    pub glanced: f32,
    /// Scenes, illness, passings and fish on show (gfx/acts.rs).
    pub life: super::acts::Life,
    pub(super) rng: Rng,
}
impl Default for Effects {
    fn default() -> Self {
        Effects {
            parts: vec![],
            rings: vec![],
            words: vec![],
            trauma: 0.0,
            stop: 0.0,
            hurt: 0.0,
            flash: 0.0,
            time: 0.0,
            tracks: super::cover::Tracks::default(),
            shake_scale: 1.0,
            bolt: [0.0; 4],
            wind: 0.0,
            last_flash: 0.0,
            bolt_rest: 0.0,
            arrivals: vec![],
            flashes: true,
            ear: None,
            figs: vec![],
            raid: false,
            glanced: -9.0,
            life: super::acts::Life::default(),
            rng: Rng::new(99),
        }
    }
}

impl Effects {
    pub fn burst(&mut self, at: Vec2, color: [u8; 3], n: u32, up: f32, glow: f32, spread: f32) {
        for _ in 0..n.min(100) {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let s = self.rng.range(0.5, 1.0) * spread;
            let shade = self.rng.range(0.72, 1.18);
            let life = self.rng.range(0.3, 0.85);
            self.parts.push(Part {
                pos: at + vec2(self.rng.range(-0.3, 0.3), self.rng.range(-0.3, 0.3)),
                vel: vec2(a.cos() * s, a.sin() * s * 0.7 - up),
                life,
                max: life,
                size: if self.rng.chance(0.3) { 2.0 } else { 1.0 },
                color: color.map(|c| (f32::from(c) * shade).min(255.0) as u8),
                glow,
                grav: 22.0,
                collide: true,
            });
        }
    }
    pub fn word(&mut self, at: Vec2, text: String, color: [u8; 3], life: f32, big: bool) {
        if self.words.len() > 30 {
            self.words.remove(0);
        }
        let vel = if big { vec2(0.0, -0.5) } else { vec2(self.rng.range(-0.6, 0.6), -2.2) };
        self.words.push(Word { at, vel, text, color, t: 0.0, life, big, rest: DVec2::ZERO });
    }

    pub fn handle(&mut self, f: &Fx) {
        match f {
            Fx::Strike { at, tile, mine, .. } => {
                let d = tile_def(*tile);
                let from = if *mine { self.ear } else { None };
                self.burst(*at, d.color, if *mine { 2 } else { 1 }, 2.0, 0.0, 4.0);
                self.chips(*at, super::anim::chip(*tile), d.color, *mine, from);
                if *tile == crate::sim::db::tile::STILLSTONE && *mine {
                    self.glanced = self.time;
                }
            }
            Fx::Sound(Sfx::Craft, at) => self.crafted(*at),
            Fx::Break { at, tile, mine, .. } => {
                let d = tile_def(*tile);
                let n = if d.frail { 6 } else { 13 };
                self.burst(
                    *at,
                    d.color,
                    if *mine { n } else { n / 2 },
                    2.5,
                    if d.ore { 0.5 } else { 0.0 },
                    5.0,
                );
                if d.ore {
                    self.burst(*at, d.color, 10, 3.0, 1.0, 6.5);
                    let c = d.color.map(|c| f32::from(c) / 255.0);
                    self.ring(*at, 3.5, c, false);
                }
            }
            Fx::Placed { at, tile } => self.burst(*at, tile_def(*tile).color, 5, 0.6, 0.0, 2.5),
            Fx::Ring { at, r, color, ping } => self.ring(*at, *r, *color, *ping),
            Fx::Burst { at, color, n, up } => {
                let hot = color[0] > 240 && color[1] > 140;
                self.burst(*at, *color, *n, *up, if hot { 0.8 } else { 0.0 }, 3.0 + up * 0.6);
            }
            Fx::Number { at, v, color } => self.word(*at, v.to_string(), *color, 0.8, false),
            Fx::Say { at, text, color } => self.word(*at, text.clone(), *color, 3.2, true),
            Fx::Sound(Sfx::TreeCrack, at) => {
                // Splinters fly from the cut as the trunk gives.
                self.burst(*at - vec2(0.0, 0.3), [178, 134, 92], 12, 2.4, 0.0, 4.5);
                self.burst(*at - vec2(0.0, 0.3), [228, 196, 140], 5, 1.6, 0.0, 3.0);
            }
            Fx::Shake(s) => self.trauma = (self.trauma + s).min(1.3),
            Fx::Stop(s) => self.stop = self.stop.max(*s),
            Fx::Arrive { id, style, at, top, fall, wait, color, tag } => {
                self.arrive(super::arrive::Visit {
                    id: *id,
                    style: *style,
                    t: -wait,
                    at: *at,
                    top: *top,
                    fall: *fall,
                    color: *color,
                    tag: tag.clone(),
                });
            }
            _ => self.life_fx(f),
        }
    }
    pub fn ring(&mut self, at: Vec2, r: f32, color: [f32; 3], ping: bool) {
        if self.rings.len() >= MAX_RINGS {
            // Keep pings; drop the oldest small ring.
            let i = self.rings.iter().position(|r| !r.ping).unwrap_or(0);
            self.rings.remove(i);
        }
        self.rings.push(Ring { at, t: 0.0, r, color, ping });
    }
    /// Radius now and remaining strength.
    pub fn ring_state(r: &Ring) -> (f32, f32) {
        let life = 0.35 + r.r * if r.ping { 0.075 } else { 0.04 };
        let k = (r.t / life).min(1.0);
        (r.r * (1.0 - (1.0 - k).powf(1.7)), (1.0 - k).powf(0.7))
    }

    /// Small things that live around lamps, water and caves.
    pub fn ambient(&mut self, w: &World, view: (i32, i32, i32, i32)) {
        use crate::sim::db::tile::{CRYSTAL, EMBERBLOOM, FORGE, GLOWCAP, HEARTH, LEAVES, TORCH, WAYSTONE};
        for _ in 0..40 {
            let x = view.0 + self.rng.int(0, view.2);
            let y = view.1 + self.rng.int(0, view.3);
            let at = vec2(x as f32 + 0.5, y as f32 + 0.5);
            let (color, vel, life, glow, p) = match w.get(x, y) {
                TORCH => ([255, 170, 80], vec2(0.0, -1.6), 0.7, 1.0, 0.5),
                HEARTH => ([255, 180, 90], vec2(self.rng.range(-0.5, 0.5), -3.0), 1.4, 1.0, 1.0),
                FORGE => ([255, 150, 60], vec2(self.rng.range(-0.4, 0.4), -2.2), 1.0, 1.0, 0.5),
                GLOWCAP => ([130, 255, 220], vec2(self.rng.range(-0.3, 0.3), -0.4), 2.4, 1.0, 0.10),
                CRYSTAL => ([200, 210, 255], vec2(0.0, -0.3), 1.2, 1.0, 0.10),
                EMBERBLOOM => ([255, 160, 70], vec2(self.rng.range(-0.3, 0.3), -0.9), 1.6, 1.0, 0.15),
                WAYSTONE => ([140, 240, 230], vec2(0.0, -0.8), 1.5, 1.0, 0.5),
                LEAVES => {
                    // Each country sheds what its trees carry: autumn leaves, snow, the odd green leaf. Bare boughs
                    // have nothing left to shed.
                    let drift = vec2(self.rng.range(-0.6, 0.4) + self.wind * 2.5, 1.0);
                    let land = w.climate_at(x);
                    let sheds = table().lands[usize::from(land) % LANDS].sheds;
                    if self.rng.f() > 1.0 - sheds * (1.0 - w.now.leaf) {
                        continue;
                    }
                    match land {
                        0 | 4 | 5 if self.rng.f() < w.now.turned * sheds => {
                            let c =
                                [[196, 150, 62], [168, 110, 52], [214, 176, 84]][self.rng.int(0, 3) as usize];
                            (c, drift, 3.0, 0.0, 0.02)
                        }
                        2 => {
                            let c =
                                [[222, 136, 60], [190, 70, 48], [240, 190, 90]][self.rng.int(0, 3) as usize];
                            (c, drift, 3.0, 0.0, 0.03)
                        }
                        1 => ([226, 234, 246], drift * vec2(1.0, 0.7), 2.5, 0.0, 0.012),
                        3 | 7 => continue,
                        4 => ([212, 156, 192], drift, 3.0, 0.0, 0.008),
                        _ => ([96, 152, 72], drift, 3.0, 0.0, 0.004),
                    }
                }
                _ => {
                    let (l, lava) = w.liquid(x, y);
                    if l > 20 && lava && w.liquid(x, y - 1).0 == 0 && !w.solid(x, y - 1) {
                        ([255, 150, 50], vec2(self.rng.range(-0.8, 0.8), -3.5), 1.0, 1.0, 0.08)
                    } else {
                        continue;
                    }
                }
            };
            if self.rng.chance(p) {
                self.parts.push(Part {
                    pos: at + vec2(self.rng.range(-0.2, 0.2), -0.2),
                    vel,
                    life,
                    max: life,
                    size: 1.0,
                    color,
                    glow,
                    grav: 0.0,
                    collide: false,
                });
            }
        }
    }

    /// Follows the sky once per tick: wind, lightning when a storm's countdown runs out, and
    /// splashes or blown sand where the weather meets the ground. `view` is in tiles.
    pub fn weather(&mut self, w: &World, sky: &Weather, view: (i32, i32, i32, i32)) {
        self.wind += (sky.wind - self.wind) * 0.02;
        let crossed = self.last_flash > 0.0 && sky.flash <= 0.0;
        let reset = sky.flash > self.last_flash + 0.5 && self.last_flash < 0.3;
        self.bolt_rest -= DT;
        if sky.storm && (crossed || reset) && self.bolt[2] < 0.3 && self.bolt_rest <= 0.0 {
            self.bolt = [self.rng.range(0.15, 0.85), self.rng.range(0.0, 100.0), 0.7, 0.0];
            self.flash = self.flash.max(0.03);
            self.bolt_rest = 25.0;
        }
        self.last_flash = sky.flash;
        // A bright stroke, a flicker, then gone.
        let b = &mut self.bolt[2];
        *b = (*b - DT * 2.6).max(0.0);
        if sky.rain < 0.15 || view.2 <= 0 {
            return;
        }
        for _ in 0..(sky.rain * 6.0) as usize {
            let x = view.0 + self.rng.int(0, view.2.max(1));
            let y = w.surface_at(x);
            if y < view.1 || y > view.1 + view.3 || w.falls(x) != Falls::Rain {
                continue;
            }
            if !w.solid(x, y) || w.solid(x, y - 1) {
                continue;
            }
            let at = vec2(x as f32 + self.rng.range(0.0, 1.0), y as f32 - 0.05);
            for _ in 0..2 {
                let life = self.rng.range(0.15, 0.3);
                self.parts.push(Part {
                    pos: at,
                    vel: vec2(self.rng.range(-1.6, 1.6) + sky.wind * 2.0, self.rng.range(-3.5, -2.0)),
                    life,
                    max: life,
                    size: 1.0,
                    color: [150, 176, 206],
                    glow: 0.0,
                    grav: 30.0,
                    collide: false,
                });
            }
        }
    }

    pub fn tick(&mut self, w: &World) {
        self.time += DT;
        self.trauma = (self.trauma - DT * 1.9).max(0.0);
        self.hurt = (self.hurt - DT * 1.6).max(0.0);
        self.flash = (self.flash - DT * 0.8).max(0.0);
        if !self.arrivals.is_empty() {
            self.arrivals_tick(w);
        }
        self.life_tick(w);
        let wind = self.wind * 6.0;
        for p in &mut self.parts {
            p.life -= DT;
            if p.grav < 1.0 && p.glow < 0.5 {
                p.vel.x += (wind - p.vel.x) * DT * 1.5;
            }
            p.vel.y += p.grav * DT;
            let n = p.pos + p.vel * DT;
            if p.collide && w.solid(n.x.floor() as i32, n.y.floor() as i32) {
                p.vel = vec2(p.vel.x * 0.5, -p.vel.y * 0.3);
            } else {
                p.pos = n;
            }
        }
        self.parts.retain(|p| p.life > 0.0);
        if self.parts.len() > 1500 {
            let n = self.parts.len() - 1500;
            self.parts.drain(..n);
        }
        for r in &mut self.rings {
            r.t += DT;
        }
        self.rings.retain(|r| Self::ring_state(r).1 > 0.01);
        for t in &mut self.words {
            t.t += DT;
            glide(&mut t.at, &mut t.rest, t.vel * DT);
            t.vel *= 0.95;
        }
        self.words.retain(|t| t.t < t.life);
    }

    pub fn shake(&self) -> Vec2 {
        let s = self.trauma.min(1.0).powi(2) * 9.0 * self.shake_scale;
        let t = self.time * 43.0;
        vec2((t * 1.3).sin() + (t * 2.1 + 1.0).sin() * 0.5, (t * 1.7 + 2.0).sin() + (t * 2.9).cos() * 0.5) * s
    }

    pub fn draw(&self, white: super::atlas::Spr, world: &mut Batch, glow: &mut Batch) {
        for p in &self.parts {
            let k = p.life / p.max;
            let s = if k < 0.3 { 1.0 } else { p.size };
            let at = (p.pos * 16.0).floor();
            world.rect(white, at.x, at.y, s, s, Look { glow: p.glow * k, ..Look::tint(p.color) });
            if p.glow > 0.5 {
                let a = (k * 70.0) as u8;
                let c = [p.color[0], p.color[1], p.color[2], a];
                glow.rect(white, at.x - 1.0, at.y - 1.0, 3.0, 3.0, Look { color: c, ..Default::default() });
            }
        }
    }
}
