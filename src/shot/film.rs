//! A film made of the game: `cavaria shot film:walk out.mp4 7 1280x720`. One of the Kin walks through it on the same
//! spot of the picture while the place around them changes at every cut. What happens stands in `assets/film/<name>.ron`:
//! takes one after the other, each with a set, an hour, the people in it and what they do on which beat. The world, the
//! figures, the light and the sound are the game's own, so a film can be made again whenever the game has changed.
//!
//! Every scene becomes a part of its own beside the film, and the parts are joined. `FILM_ONLY=2,5` makes these scenes anew
//! and takes the others from before, `FILM_FPS=15` makes a rough one, `FILM_CRF=20` smaller parts (14 is the usual, less is
//! finer), `FILM_SHEET=out.png` lays small pictures of it on one sheet, one every `FILM_EVERY` beats, and
//! `FILM_MUSIC=walk.txt` (a page for the band, or a sound file) puts music under it.
mod script;
mod set;
mod things;

use super::show::{sky, view};
use super::{Studio, listen};
use crate::audio::{Audio, Mood, Msg, Synth};
use crate::gfx::acts::{self, Prop, Staged};
use crate::gfx::anim::{Act, Face};
use crate::gfx::arrive::Pose;
use crate::gfx::atlas::{Atlas, Spr};
use crate::gfx::camera::Camera;
use crate::gfx::fx::Effects;
use crate::gfx::light::Lamp;
use crate::gfx::moments::Moment;
use crate::gfx::passing::Rite;
use crate::gfx::renderer::Batch;
use crate::gfx::scene::{Frame, HATS, Overlay, Stand};
use crate::gfx::year::Looks;
use crate::sim::body::DT;
use crate::sim::clime::Falls;
use crate::sim::colony::Gear;
use crate::sim::db::{creature, find_item, tile};
use crate::sim::game::{Fx, Game, Sfx, tile_center};
use crate::sim::inv::Stack;
use crate::sim::kin::{Role, Task, Trait};
use crate::sim::passing::Times;
use crate::sim::player::Input;
use glam::{Vec2, vec2};
use script::{Cue, Deed, Gait, On, Script, Set, Shape, Take, Thing, Who, along, between, gone, pace};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;

const RATE: usize = 48000;

fn setting(name: &str, or: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

pub fn run(name: &str, out: &str, seed: u64, size: (u32, u32)) {
    let script = Script::read(name).and_then(|s| if size.1 > size.0 { s.upright() } else { Ok(s) });
    let script = script.unwrap_or_else(|e| {
        eprintln!("{e}");
        std::process::exit(1);
    });
    let only = std::env::var("FILM_ONLY").unwrap_or_default();
    let only: Vec<u32> = only.split(',').filter_map(|n| n.trim().parse().ok()).collect();
    let fps = setting("FILM_FPS", 30.0) as u32;
    let mut strip = std::env::var("FILM_SHEET").ok().map(|path| Strip::new(path, size));
    let mut s = Studio::new(size);
    for n in script.scenes().into_iter().filter(|n| only.is_empty() || only.contains(n)) {
        let mut part = Part::open(out, n, size, fps);
        scene(&script, n, seed, &mut s, &mut part, &mut strip);
        part.close();
    }
    if let Some(strip) = strip {
        strip.save(&s.atlas);
    }
    join(&script, out);
}

/// Plays one scene, take after take, into its part.
fn scene(script: &Script, n: u32, seed: u64, s: &mut Studio, part: &mut Part, strip: &mut Option<Strip>) {
    let mut place: Option<set::Place> = None;
    let (mut audio, heard) = Audio::piped();
    audio.volumes(1.0, 1.0, 0.0);
    let mut ears = Ears { audio, heard, syn: Synth::new(RATE as f32), space: 0.12 };
    for (i, t) in script.takes.iter().enumerate().filter(|(_, t)| t.scene == n) {
        let clock = std::time::Instant::now();
        let p = match (&t.set, place.take()) {
            (Set::On, Some(p)) => p,
            (set, _) => {
                // Another place: nothing of the last one is left in the picture.
                s.frame = Frame::default();
                s.frame.far.patient = true;
                s.frame.grove.patient = true;
                s.frame.turf.patient = true;
                set::build(set, t.world.unwrap_or(seed))
            }
        };
        s.fx = Effects::default();
        s.fx.life.filmed = true;
        let mut play = Play::new(script, i, p);
        play.run(s, &mut ears, part, strip);
        println!(
            "{:>7} {}  {:.1} s to make",
            script.place(script.begins(i)),
            t.name,
            clock.elapsed().as_secs_f32()
        );
        place = Some(play.done());
    }
}

/// What the things of a take are told about this moment.
pub struct Now<'a> {
    pub beat: f32,
    /// The walker's feet now and when the take began, in pixels of the world.
    pub feet: Vec2,
    pub start: Vec2,
    /// What the picture holds on to: the feet, unless they fall and it stays.
    pub held: Vec2,
    /// Tiles a second.
    pub speed: f32,
    pub gait: &'a [(f32, f32, f32)],
    /// Everybody as they were drawn last, the walker first.
    pub who: Vec<Stand>,
    pub hat: (Spr, [u8; 3]),
    /// The lamp on it, from the side or from the front.
    pub lamp: Spr,
    /// The brow of a soul: where, which way, how far tipped over, how clear.
    pub soul: Option<(Vec2, f32, f32, f32)>,
    pub album: &'a script::Album,
}
impl Now<'_> {
    /// Where a place is in pixels of the world, which way it looks, and how far it is tipped over.
    pub fn at(&self, on: On) -> (Vec2, f32, f32) {
        let of = |who: usize| self.who.get(who).copied().unwrap_or_default();
        match on {
            On::Held => (self.held, 1.0, 0.0),
            On::Start => (self.start, 1.0, 0.0),
            On::Feet(w) => (of(w).feet, of(w).dir, of(w).tilt),
            On::Head(w) => (of(w).head, of(w).dir, of(w).tilt),
            On::Hand(w) => (of(w).hand, of(w).dir, of(w).tilt),
            On::Tip(w) => (of(w).tip, of(w).dir, of(w).tilt),
            On::Soul => self.soul.map_or((self.held, 1.0, 0.0), |s| (s.0, s.1, s.2)),
        }
    }
}

struct Ears {
    audio: Audio,
    heard: Receiver<Msg>,
    syn: Synth,
    space: f32,
}

/// One take while it is played.
struct Play<'a> {
    script: &'a Script,
    take: &'a Take,
    p: set::Place,
    /// Steps the walker had taken when the take began.
    steps: f32,
    cast: Vec<Who>,
}

impl<'a> Play<'a> {
    fn new(script: &'a Script, take: usize, mut p: set::Place) -> Self {
        let steps = script.steps(take);
        let take = &script.takes[take];
        let me = Who { look: script.walker.look, role: script.walker.role, ..take.me.clone() };
        let cast: Vec<Who> = std::iter::once(me).chain(take.with.iter().cloned()).collect();
        p.g.set_date(take.date);
        for lay in &take.lay {
            let first = p.houses.len();
            p.lay(lay);
            // A house nobody sees growing stands from the start.
            for n in first..p.houses.len() {
                if !script.takes.iter().any(|t| t.scene == take.scene && t.grow.iter().any(|g| g.2 == n)) {
                    p.houses[n].raise(&mut p.g.world, 1.0);
                }
            }
        }
        if take.northern {
            let lit = |g: &Game| Moment::at(g, &Looks::of(g), p.x as i32).lights > 0.6;
            if let Some(day) = (0..60).map(|d| take.date + d as f32).find(|d| {
                p.g.set_date(*d);
                lit(&p.g)
            }) {
                println!("lights in the night of day {day}");
            }
        }
        let g = &mut p.g;
        g.kin.clear();
        for w in &cast {
            let i = g.spawn_kin(vec2(p.x + w.x, p.floor as f32));
            let k = &mut g.kin[i];
            (k.look, k.role) = (w.look, w.role);
            k.carry = w.load.iter().map(|l| Stack { id: find_item(l), n: 1 }).collect();
        }
        Play { script, take, p, steps, cast }
    }
    /// The place as the take leaves it, the walker where they are now.
    fn done(mut self) -> set::Place {
        self.p.x += gone(&self.take.gait, self.take.start + self.take.beats).0;
        self.p
    }

    fn gait(&self, who: usize) -> &Gait {
        self.cast[who].gait.as_ref().unwrap_or(&self.take.gait)
    }
    /// Tiles they have fallen, and tiles a second they fall.
    fn fallen(&self, beat: f32) -> (f32, f32) {
        let Some(f) = self.take.fall else { return (0.0, 0.0) };
        let t = (beat - f.at) * self.script.beat();
        if t < 0.0 {
            return (f.speed * t, f.speed);
        }
        (f.speed * t + 0.5 * f.pull * t * t, f.speed + f.pull * t)
    }
    /// The feet of somebody, in tiles.
    fn feet(&self, who: usize, beat: f32) -> Vec2 {
        let w = &self.cast[who];
        let way: Vec<_> = w.path.iter().map(|m| (m.0, [m.1, m.2])).collect();
        let off = if way.is_empty() { [0.0; 2] } else { along(&way, beat) };
        self.line(who, beat) + vec2(w.x + off[0], -w.up - off[1])
    }
    /// The same without anything that takes them off their way.
    fn line(&self, who: usize, beat: f32) -> Vec2 {
        let fall = if who == 0 { self.fallen(beat).0 } else { 0.0 };
        vec2(self.p.x + gone(self.gait(who), beat).0, self.p.floor as f32 + fall)
    }
    /// The first cue of somebody now that is of a kind.
    fn cue(&self, who: usize, beat: f32, is: impl Fn(&Deed) -> bool) -> Option<&'a Cue> {
        self.take.acts.iter().find(|c| c.who == who && (c.at..c.to).contains(&beat) && is(&c.d))
    }

    /// Puts everybody where the script has them.
    fn hold(&mut self, beat: f32) {
        let me = self.feet(0, beat);
        for who in 0..self.cast.len() {
            let (at, gait) = (self.feet(who, beat), self.gait(who));
            let (rate, tiles) = pace(gait, beat);
            let (_, steps) = gone(gait, beat);
            let down = if who == 0 { self.fallen(beat).1 } else { 0.0 };
            let w = &self.cast[who];
            let blow = self.cue(who, beat, |d| matches!(d, Deed::Blow));
            let swing = blow.map_or(0.0, |c| (0.35 - (beat - c.at) * self.script.beat()).max(0.0));
            let dig = self.cue(who, beat, |d| matches!(d, Deed::Dig(..))).map(|c| &c.d);
            let task = if let Some(Deed::Dig(x, r)) = dig {
                Task::Dig((at.x.floor() as i32 + x, at.y as i32 - 1 - r))
            } else {
                Task::Idle
            };
            let k = &mut self.p.g.kin[who];
            k.body.pos = at;
            k.body.was = at;
            k.body.vel = vec2(rate * tiles / self.script.beat(), down);
            k.body.ground = down <= 0.0;
            k.body.wet = false;
            // On the beat a foot touches the ground, the legs widest apart.
            k.walk = (self.steps + steps + 0.5).rem_euclid(64.0);
            if tiles != 0.0 {
                k.facing = tiles.signum() as i8;
            }
            k.route.clear();
            k.step = 0;
            if rate > 0.0 && down <= 0.0 && !w.asleep {
                k.route.push((at.x as i32 + i32::from(k.facing) * 6, at.y as i32 - 1));
            }
            (k.task, k.asleep, k.climbing) = (task, w.asleep, false);
            (k.swing, k.hurt, k.downed, k.muted, k.follow) = (swing, 0.0, 0.0, 0.0, false);
            (k.hp, k.food, k.rest, k.spirits) = (k.max_hp(), 90.0, 90.0, 80.0);
            k.gear.tool = w.tool.as_deref().map(find_item);
            k.gear.garb = w.garb.as_deref().map(find_item);
            k.gear.weapon = w.weapon.as_deref().filter(|_| beat >= w.drawn).map(find_item);
            let (id, tick) = (k.id, self.p.g.tick);
            let o = self.p.g.ext.life.own_mut(id);
            (o.worn, o.closet, o.dressed) = (w.worn, w.worn, tick);
            (o.chill, o.heat) = (0, 0);
        }
        let hours: Vec<_> = self.take.hours.iter().map(|h| (h.0, [h.1])).collect();
        let g = &mut self.p.g;
        let p = &mut g.player;
        (p.body.pos, p.body.was, p.body.vel) = (me, me, Vec2::ZERO);
        (p.hp, p.invuln) = (100.0, 9.0);
        g.time = between(&hours, beat, [self.take.date.fract()])[0];
        sky(g, self.take.rain, self.take.wind, self.take.fog);
    }

    /// The creatures of the take, where the script has them.
    fn beasts(&mut self, beat: f32) {
        self.p.g.mobs.clear();
        for (i, f) in self.take.foes.iter().enumerate().filter(|(_, f)| (f.from..f.until).contains(&beat)) {
            let way: Vec<_> = f.way.iter().map(|m| (m.0, [m.1, m.2])).collect();
            let [x, up] = along(&way, beat);
            let up = up + (beat * f.hops.0 * std::f32::consts::PI).sin().abs() * f.hops.1;
            let at = vec2(self.p.x + x, self.p.floor as f32 - up);
            let n = self.p.g.spawn_mob(creature(&f.kind), at, true);
            let m = &mut self.p.g.mobs[n];
            m.id = 70_000 + i as u32;
            m.body.pos = at;
            m.body.was = at;
            m.body.ground = up <= 0.0;
            m.t = 1.3 * i as f32 + (beat + 40.0) * self.script.beat() * f.pace;
            m.facing = f.face.iter().rev().find(|m| m.0 <= beat).or(f.face.first()).map_or(-1, |m| m.1);
            m.phase = u8::from(beat >= f.wakes);
            let hit =
                f.hurt.iter().map(|h| (beat - h) * self.script.beat()).find(|t| (0.0..0.18).contains(t));
            m.hurt = hit.map_or(0.0, |t| 0.18 - t);
        }
    }

    /// What the script has somebody do now, if anything.
    fn staged(&self, who: usize, beat: f32) -> Option<Staged> {
        let id = self.p.g.kin[who].id;
        let mut now =
            self.take.acts.iter().filter(|c| c.who == who && (c.at..c.to).contains(&beat)).peekable();
        now.peek()?;
        let mut st = Staged { id, act: Act::default(), light: None, follow: false, blush: 0.0 };
        for c in now {
            self.does(&mut st, c, beat, id);
        }
        Some(st)
    }
    fn does(&self, st: &mut Staged, c: &Cue, beat: f32, id: u32) {
        let (t, len) = ((beat - c.at) * self.script.beat(), (c.to - c.at) * self.script.beat());
        let more = st.act.more;
        match &c.d {
            Deed::Do(d) => {
                let mut a = acts::played(*d, t, len, id);
                (a.more.us, a.more.over, a.more.no_hat, a.more.dark, a.more.sword) =
                    (more.us, more.over, more.no_hat, more.dark, more.sword);
                if a.more.prop == Prop::None {
                    a.more.prop = more.prop;
                }
                a.face_to = a.face_to.or(st.act.face_to);
                st.act = a;
            }
            Deed::Pose(p) => st.act.pose = Some(acts::held(posed(*p), t, len, 0.12)),
            Deed::Moves(keys) => {
                let i = keys.iter().rposition(|k| k.0 <= beat - c.at).unwrap_or(0);
                let (a, b) = (&keys[i], &keys[(i + 1).min(keys.len() - 1)]);
                let k = if b.0 > a.0 { ((beat - c.at - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
                st.act.pose = Some(posed(a.1).to(posed(b.1), k * k * (3.0 - 2.0 * k)));
            }
            Deed::Us(f) => {
                // Whoever looks at us for a while blinks.
                let blink =
                    matches!(f, Face::Open | Face::Big | Face::Cross) && (0.62..0.72).contains(&(t % 1.7));
                (st.act.more.us, st.act.face) = (true, if blink { Face::Shut } else { *f });
            }
            Deed::Face(f) => st.act.face = *f,
            Deed::Over => st.act.more.over = true,
            Deed::Turn(d) => st.act.face_to = Some(*d),
            Deed::Bare => st.act.more.no_hat = true,
            Deed::Dark => (st.act.more.dark, st.light) = (true, Some([0.0; 3])),
            Deed::Light(r, g, b) => st.light = Some([*r, *g, *b]),
            Deed::Arms(back, front) => st.act.arms = Some(([*back, *front], 1.0)),
            Deed::Blow | Deed::Dig(..) => {}
            Deed::Sword => st.act.more.sword = true,
            Deed::Gone => st.act.pose = Some(Pose { hidden: true, ..Pose::default() }),
            Deed::Line(bend, x, up) => {
                (st.act.more.prop, st.act.more.busy) = (Prop::Line(*bend, *x, -*up), true);
            }
            Deed::Hand(it, size) => {
                (st.act.more.prop, st.act.more.busy) = (Prop::Hand(find_item(it), *size), true);
            }
            Deed::Both(it, size) => {
                (st.act.more.prop, st.act.more.busy) = (Prop::Both(find_item(it), *size), true);
            }
            Deed::HatAt(x, up) => {
                (st.act.more.prop, st.act.more.no_hat) = (Prop::Hat(*x, -*up), true);
            }
            Deed::Behold => st.follow = true,
            Deed::Talk => st.act.more.talk = (t * 7.0).sin() > -0.2,
            Deed::Tears => st.act.more.tears = Some(t),
            Deed::Doze => (st.act.more.dozing, st.act.face) = (true, Face::Shut),
            Deed::Sweat => st.act.sweat = Some((t * 1.6).fract()),
            Deed::Stars => st.act.stars = (1.0 - t / len.max(0.1)).clamp(0.0, 1.0),
            Deed::Blush(k) => st.blush = *k,
            Deed::Match => {
                // Up in a flash, then small and unsteady.
                let k = (t / 0.12).min(1.0) * (1.0 + 0.5 * (-t * 5.0).exp());
                let flicker = 1.0 + 0.07 * (t * 21.0).sin() + 0.05 * (t * 47.0).sin();
                st.act.more.prop = Prop::Match(k.min(1.0));
                (st.act.more.dark, st.act.more.busy) = (true, true);
                st.light = Some([0.95, 0.60, 0.28].map(|v| v * k * flicker));
            }
            Deed::Lantern => {
                let sway = (self.p.g.kin[id_of(&self.p.g, id)].walk * std::f32::consts::PI).sin() * 0.12;
                st.act.more.prop = Prop::Lantern;
                st.act.more.busy = true;
                st.act.arms = Some(([0.3 + sway * 2.0, -1.25 + sway], 1.0));
                st.light = Some([1.0, 0.74, 0.40]);
            }
        }
    }

    /// The picture is as near as the script has it: art pixels to screen pixels.
    fn zoom(&self, size: (u32, u32), beat: f32) -> f32 {
        let marks: Vec<_> = self.take.near.iter().map(|m| (m.0, [m.1])).collect();
        size.1 as f32 / self.script.rows * between(&marks, beat, [1.0])[0]
    }
    /// What the picture holds on to, in tiles: the feet of the walker, unless they fall and it stays.
    fn held(&self, beat: f32) -> Vec2 {
        let line = self.line(0, beat);
        if self.take.fall.is_some_and(|f| !f.follow) { vec2(line.x, self.p.floor as f32) } else { line }
    }
    /// Puts the camera where the walker's feet are on their line of the picture.
    fn aim(&self, cam: &mut Camera, size: (u32, u32), beat: f32) {
        cam.zoom = self.zoom(size, beat);
        let marks: Vec<_> = self.take.pan.iter().map(|m| (m.0, [m.1, m.2])).collect();
        let pan = between(&marks, beat, [0.0; 2]);
        let rows = size.1 as f32 / (cam.zoom * 16.0);
        let shook = self.take.shake.iter().map(|s| (beat - s.0, s.1)).filter(|s| s.0 >= 0.0);
        let shook: Vec2 =
            shook.map(|(t, k)| vec2((t * 61.0).sin(), (t * 83.0).cos()) * k * (-t * 5.0).exp() / 16.0).sum();
        cam.pos = self.held(beat) + vec2(pan[0], pan[1] - (self.script.feet - 0.5) * rows) + shook;
    }

    fn now(&self, beat: f32, s: &Studio) -> Now<'a> {
        let (at, drawn) = (&s.atlas, &s.frame.stands);
        let w = &self.script.walker;
        let (hat, tint) = match w.role {
            Role::Grower => ("k_straw", [255; 3]),
            Role::Guard => ("k_helmet", [255; 3]),
            Role::Helper => ("k_knit", [255; 3]),
            _ => ("k_hardhat", HATS[(w.look >> 14) as usize % HATS.len()]),
        };
        let front = self.cue(0, beat, |d| matches!(d, Deed::Us(_))).is_some();
        let (rate, tiles) = pace(&self.take.gait, beat);
        let who = (0..self.cast.len()).map(|w| {
            let feet = self.feet(w, beat) * 16.0;
            let head = feet - vec2(0.0, 15.0);
            let plain = Stand { id: 0, feet, head, hand: feet, tip: feet, dir: 1.0, tilt: 0.0 };
            drawn.iter().find(|d| d.id == self.p.g.kin[w].id).copied().unwrap_or(plain)
        });
        Now {
            beat,
            feet: self.feet(0, beat) * 16.0,
            start: vec2(self.p.x, self.p.floor as f32) * 16.0,
            held: self.held(beat) * 16.0,
            speed: rate * tiles / self.script.beat(),
            gait: &self.take.gait,
            who: who.collect(),
            hat: (at.parts[hat], tint),
            lamp: at.parts[if front { "k_us_lamp" } else { "k_lamp" }],
            soul: s.fx.life.rites.last().and_then(Rite::brow),
            album: &self.script.album,
        }
    }

    fn run(&mut self, s: &mut Studio, ears: &mut Ears, part: &mut Part, strip: &mut Option<Strip>) {
        let one = self.script.beat() * 60.0;
        let before = (self.take.before * 60.0) as i32;
        let every = (60 / part.fps).max(1) as i32;
        let ticks = (self.take.beats * one).round() as i32;
        for tick in -before..ticks {
            let beat = self.take.start + tick as f32 / one;
            self.tick(s, ears, beat, beat - 1.0 / one, (tick >= 0).then_some(&mut part.pcm));
            if tick < 0 || tick % every != 0 {
                continue;
            }
            let px = self.shoot(s, beat, if tick == 0 { 60.0 } else { every as f32 * DT });
            part.film.stdin.as_mut().expect("a pipe").write_all(&px).expect("ffmpeg takes the picture");
            if let Some(strip) = strip {
                let at = beat - self.take.start;
                strip.add(self.script, self.script.begins(self.index()) + at, at, &px);
            }
        }
    }
    fn index(&self) -> usize {
        self.script.takes.iter().position(|t| std::ptr::eq(t, self.take)).unwrap_or(0)
    }

    /// A sixtieth of a second: the game, what the script adds to it, and what is heard.
    fn tick(&mut self, s: &mut Studio, ears: &mut Ears, beat: f32, was: f32, pcm: Option<&mut Vec<f32>>) {
        self.hold(beat);
        self.p.g.mobs.clear();
        self.p.g.step(&Input { aim: self.feet(0, beat) + vec2(3.0, -1.0), ..Default::default() });
        self.hold(beat);
        let g = &mut self.p.g;
        // Nothing of what the game does by itself may walk into the picture or be heard.
        g.drops.clear();
        g.shots.clear();
        g.fx.clear();
        self.beasts(beat);
        self.aim(&mut s.cam, s.size, beat);
        let hits = |at: f32| was < at && beat >= at;
        let me = self.feet(0, beat);
        let mut told: Vec<Fx> = vec![];
        for (at, work) in &self.take.work {
            if hits(*at) {
                told.extend(self.p.lay(work));
            }
        }
        for (from, to, n) in &self.take.grow {
            let share = (beat - from) / (to - from).max(0.1);
            if let Some(house) = self.p.houses.get_mut(*n).filter(|_| share > 0.0) {
                let new = house.raise(&mut self.p.g.world, share);
                // Not a thud for every single brick.
                told.extend(
                    new.iter()
                        .step_by(7)
                        .map(|(p, tile)| Fx::Placed { at: tile_center(p.0, p.1), tile: *tile }),
                );
            }
        }
        for (at, sfx) in &self.take.sounds {
            if hits(*at) {
                told.push(Fx::Sound(*sfx, me - vec2(0.0, 1.0)));
            }
        }
        for c in self.take.acts.iter().filter(|c| hits(c.at)) {
            if let Deed::Do(act) = c.d {
                let secs = (c.to - c.at) * self.script.beat();
                told.push(Fx::Act { id: self.p.g.kin[c.who].id, act, secs, at: self.feet(c.who, beat) });
            }
        }
        self.farewells(s, beat);
        for who in 0..self.cast.len() {
            let (gait, at) = (self.gait(who), self.feet(who, beat));
            let step = gone(gait, beat).1.floor() > gone(gait, was).1.floor();
            // From here on it would be a crowd of steps.
            if step && (at.x - me.x).abs() < 9.0 && !self.cast[who].asleep && self.fallen(beat).1 <= 0.0 {
                told.push(Fx::Sound(Sfx::Footstep(self.under(at)), at));
            }
        }
        s.fx.ear = Some(me - vec2(0.0, 1.0));
        ears.audio.ear = me - vec2(0.0, 1.0);
        for f in told {
            ears.audio.handle(&f);
            s.fx.handle(&f);
        }
        let now = self.now(beat, s);
        for t in &self.take.things {
            things::tick(t, was, &now, &mut s.fx);
        }
        let g = &self.p.g;
        s.fx.life.lamps = self.lamps(&now);
        s.fx.tick(&g.world);
        s.fx.watch(g);
        let v = view(s);
        s.fx.weather(&g.world, &g.ext.nature.weather, v);
        if g.tick.is_multiple_of(2) {
            s.fx.ambient(g, v);
        }
        s.fx.life.staged = (0..self.cast.len()).filter_map(|w| self.staged(w, beat)).collect();
        for (c, at, id) in std::mem::take(&mut s.fx.life.cues) {
            ears.audio.pose(c, at, id);
        }
        self.listen(ears, pcm);
    }
    /// The lights of the script.
    fn lamps(&self, now: &Now) -> Vec<Lamp> {
        let lit = self.take.lights.iter().filter(|l| (l.at..l.to).contains(&now.beat));
        lit.map(|l| {
            let t = now.beat * self.script.beat();
            let k = 1.0 + l.flicker * ((t * 17.0).sin() * 0.6 + (t * 41.0).sin() * 0.4);
            let p = (now.at(l.on).0 + vec2(l.x, -l.up)) / 16.0;
            Lamp { x: p.x, y: p.y, color: [l.color.0 * k, l.color.1 * k, l.color.2 * k] }
        })
        .collect()
    }
    /// Whoever lies dead here: the farewell of the game, with its moments on the beats of the take.
    fn farewells(&self, s: &mut Studio, beat: f32) {
        if !s.fx.life.rites.is_empty() {
            return;
        }
        for t in &self.take.things {
            let Thing::Farewell { look, role, x, visit, clock: c, climb } = t else { continue };
            if beat >= c.7 {
                continue;
            }
            let secs = self.script.beat();
            let from = c.0.min(0.0) - 4.0;
            let on = |at: f32| (at - from) * secs;
            let mut who = self.p.g.kin[0].clone();
            // They lie looking right, and wave as they go.
            (who.id, who.look, who.role, who.facing) = (60_000, *look, *role, -1);
            (who.gear, who.traits) = (Gear::default(), [Trait::Explorer; 2]);
            who.body.pos = vec2(self.p.x + x, self.p.floor as f32);
            who.body.was = who.body.pos;
            let visit = visit.map(|v| who.body.pos + vec2(v, 0.0));
            let who = Box::new(who);
            s.fx.handle(&Fx::Passing { who, garb: None, seed: 11, quiet: false, visit, grow: vec![] });
            if let Some(r) = s.fx.life.rites.last_mut() {
                r.times = Times {
                    still: on(c.0),
                    leave: on(c.1),
                    risen: on(c.2),
                    looked: on(c.3),
                    visited: on(c.4),
                    apart: on(c.5),
                    gone: on(c.6),
                    end: on(c.7),
                };
                (r.t, r.climb, r.lift) = ((beat - from) * secs, *climb, 5.0);
            }
        }
    }
    /// What they step on, snow before anything else.
    fn under(&self, at: Vec2) -> u8 {
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        let w = &self.p.g.world;
        let winter = w.falls(x) == Falls::Snow && self.take.date >= 18.0;
        if winter && !crate::sim::ice::is_ice(w.get(x, y)) { tile::SNOW } else { w.get(x, y) }
    }

    /// The air of the place, as the game has it, and every sound that was told.
    fn listen(&self, ears: &mut Ears, pcm: Option<&mut Vec<f32>>) {
        let g = &self.p.g;
        let c = g.player.body.center();
        let (x, y) = (c.x.floor() as i32, c.y.floor() as i32);
        let depth = c.y - g.world.surface_at(x) as f32;
        let wet = (-6..=6).flat_map(|dx| (-4..=4).map(move |dy| (x + dx, y + dy)));
        let wet = wet.filter(|p| matches!(g.world.liquid(p.0, p.1), (1.., false))).count();
        ears.space += (if depth > 3.0 { 0.55 } else { 0.12 } - ears.space) * 0.04;
        ears.audio.tick(
            DT,
            &Mood {
                title: false,
                biome: g.world.biome_def_at(x, y),
                layer: g.world.layer_index(y),
                snow: g.world.falls(x) == Falls::Snow,
                stir: 0.0,
                danger: false,
                foe: false,
                still: false,
                time: g.time,
                dusk: g.night_start(),
                space: ears.space,
                hush: 0.0,
                weather: g.ext.nature.weather,
                depth,
                water: (wet as f32 / 14.0).min(1.0),
                fire: (0.0, 0.0),
                home: matches!(self.take.set, Set::Home),
                life: g.wild_noise(c.x),
            },
        );
        for m in ears.heard.try_iter() {
            ears.syn.obey(m);
        }
        let mut block = [0.0f32; RATE / 60 * 2];
        ears.syn.render(&mut block);
        if let Some(pcm) = pcm {
            pcm.extend_from_slice(&block);
        }
    }

    /// One picture.
    fn shoot(&mut self, s: &mut Studio, beat: f32, dt: f32) -> Vec<u8> {
        self.aim(&mut s.cam, s.size, beat);
        let win = vec2(s.size.0 as f32, s.size.1 as f32);
        let feet = self.feet(0, beat);
        // Whoever would play is not seen, and their lamp shines far away.
        let away = feet - vec2(0.0, 900.0);
        let ov = Overlay { hide_player: true, ..Overlay::default() };
        s.frame.far.dip = f64::from(self.take.dip);
        let globals = s.frame.build(&mut self.p.g, &s.atlas, &mut s.cam, &s.fx, &ov, win, away, dt);
        let now = self.now(beat, s);
        let half = win / s.cam.zoom * 0.5;
        let mid = s.cam.pos * 16.0;
        let f = &mut s.frame;
        let view = [mid.x - half.x, mid.y - half.y, mid.x + half.x, mid.y + half.y];
        let (at, time) = (&s.atlas, s.fx.time);
        let mut under = Batch::default();
        let mut sheet = things::Sheet { at, out: &mut under, glow: &mut f.glow, view, time };
        let (behind, over): (Vec<_>, Vec<_>) =
            self.take.things.iter().partition(|t| matches!(t, Thing::Pic { behind: true, .. }));
        for t in behind {
            things::draw(t, &now, &mut sheet);
        }
        let first = f.below.min(f.world.0.len());
        f.world.0.splice(first..first, under.0);
        let mut sheet = things::Sheet { at, out: &mut f.world, glow: &mut f.glow, view, time };
        for t in over {
            things::draw(t, &now, &mut sheet);
        }
        let t = s.gpu.offscreen(s.size.0, s.size.1);
        let v = t.create_view(&wgpu::TextureViewDescriptor::default());
        s.gpu.frame(
            &globals,
            &mut f.far,
            &mut f.grove,
            &f.light.map,
            [&f.world, &f.glow, &Batch::default()],
            &v,
        );
        s.gpu.read(&t)
    }
}

/// A pose of the script as one of the game.
fn posed(p: Shape) -> Pose {
    Pose {
        lift: p.lift,
        sink: p.sink,
        lean: p.lean,
        legs: p.legs.into(),
        arms: p.arms.into(),
        tilt: p.tilt,
        spin: p.spin,
        squash: p.squash,
        nod: p.nod,
        limbs: if p.free { 0.0 } else { 1.0 },
        ..Default::default()
    }
}

fn id_of(g: &Game, id: u32) -> usize {
    g.kin.iter().position(|k| k.id == id).unwrap_or(0)
}

/// One scene on its way to a file: the pictures go straight into ffmpeg, the sound is kept until the end.
struct Part {
    film: Child,
    sound: PathBuf,
    pcm: Vec<f32>,
    fps: u32,
}
/// Where the parts of a film are.
fn parts(out: &str) -> PathBuf {
    PathBuf::from(format!("{out}.parts"))
}
impl Part {
    fn open(out: &str, n: u32, (w, h): (u32, u32), fps: u32) -> Self {
        let dir = parts(out);
        std::fs::create_dir_all(&dir).expect("a folder for the parts");
        let film = Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{w}x{h}"), "-r", &fps.to_string(), "-i", "-", "-threads", "2"])
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", &setting("FILM_CRF", 14.0).to_string()])
            .args(["-pix_fmt", "yuv420p"])
            .arg(dir.join(format!("{n:02}.mp4")))
            .stdin(Stdio::piped())
            .spawn()
            .expect("ffmpeg is installed");
        Part { film, sound: dir.join(format!("{n:02}.pcm")), pcm: vec![], fps }
    }
    fn close(mut self) {
        drop(self.film.stdin.take());
        self.film.wait().expect("ffmpeg ends well");
        // A cut in the sound must not click.
        let soft = RATE / 200;
        let n = self.pcm.len() / 2;
        for (i, v) in self.pcm.chunks_mut(2).enumerate() {
            let k = (i.min(n - 1 - i) as f32 / soft as f32).min(1.0);
            for v in v {
                *v *= k;
            }
        }
        let bytes: Vec<u8> = self.pcm.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(&self.sound, bytes).expect("write the sound");
    }
}

/// 32 bit samples, two to a frame, as written by `Part::close` and by ffmpeg.
fn samples(bytes: &[u8]) -> Vec<f32> {
    bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
}

/// The music of a film: a page as the band plays it, or any sound file.
fn music(file: &str) -> Vec<f32> {
    if Path::new(file).extension().is_some_and(|e| e == "txt") {
        return listen::play(file);
    }
    let out = Command::new("ffmpeg")
        .args(["-loglevel", "error", "-i", file, "-f", "f32le", "-ac", "2", "-ar", &RATE.to_string(), "-"])
        .output()
        .expect("ffmpeg is installed");
    samples(&out.stdout)
}

/// Joins all the parts there are, in their order, and lays the sound and the music under them.
fn join(script: &Script, out: &str) {
    let dir = parts(out);
    let tune = std::env::var("FILM_MUSIC").ok().map(|f| music(&f));
    let (loud, soft) = (setting("FILM_TUNE", 1.0), setting("FILM_SOUND", 0.8));
    let (mut list, mut pcm) = (vec![], vec![]);
    let of = |i: usize| tune.as_ref().and_then(|t| t.get(i)).copied().unwrap_or(0.0) * loud;
    // Where the music would go on, had the scene before not been the last one before a gap.
    let mut rings = 0;
    for n in script.scenes() {
        let Ok(bytes) = std::fs::read(dir.join(format!("{n:02}.pcm"))) else { continue };
        list.push(format!("file '{n:02}.mp4'"));
        let first = script.takes.iter().position(|t| t.scene == n).unwrap_or(0);
        let from = (f64::from(script.begins(first) * script.beat()) * RATE as f64).round() as usize * 2;
        let sound = samples(&bytes);
        let gap = rings != from && rings > 0;
        for (i, v) in sound.iter().enumerate() {
            // Its last notes ring out over the cut instead of breaking off.
            let k = if gap { (1.0 - i as f32 / RATE as f32).max(0.0) } else { 0.0 };
            pcm.push((v * soft + of(from + i) + of(rings + i) * k * k).clamp(-1.0, 1.0));
        }
        rings = from + sound.len();
    }
    let (names, wav) = (dir.join("list.txt"), dir.join("all.wav"));
    std::fs::write(&names, list.join("\n")).expect("write the list");
    crate::audio::write_wav(&wav, &pcm, RATE as u32).expect("write the sound");
    let made = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "concat", "-safe", "0", "-i"])
        .arg(&names)
        .arg("-i")
        .arg(&wav)
        .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", out])
        .status();
    println!("{out}: {:.1} s, {}", pcm.len() as f32 / 2.0 / RATE as f32, made.expect("ffmpeg is installed"));
}

/// Small pictures of a film on one sheet, for looking at it.
struct Strip {
    path: String,
    size: (usize, usize),
    /// Screen pixels to one of the small picture.
    k: usize,
    every: f32,
    cells: Vec<(String, Vec<u8>)>,
}
impl Strip {
    fn new(path: String, size: (u32, u32)) -> Self {
        let k = (size.0 as usize).div_ceil(setting("FILM_WIDE", 320.0) as usize).max(1);
        Strip {
            path,
            size: (size.0 as usize, size.1 as usize),
            k,
            every: setting("FILM_EVERY", 1.0),
            cells: vec![],
        }
    }
    fn add(&mut self, script: &Script, all: f32, beat: f32, px: &[u8]) {
        let n = beat / self.every;
        if (n - n.round()).abs() * self.every > 0.02 {
            return;
        }
        let (w, h, k) = (self.size.0 / self.k, self.size.1 / self.k, self.k);
        let mut small = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                for c in 0..3 {
                    let one =
                        |i: usize| u32::from(px[((y * k + i / k) * self.size.0 + x * k + i % k) * 4 + c]);
                    small.push(((0..k * k).map(one).sum::<u32>() / (k * k) as u32) as u8);
                }
                small.push(255);
            }
        }
        self.cells.push((script.place(all), small));
    }
    fn save(&self, at: &Atlas) {
        let (w, h) = (self.size.0 / self.k, self.size.1 / self.k);
        let cols = setting("FILM_COLS", 4.0) as usize;
        let mut sheet =
            super::Sheet::new(cols * (w + 4), self.cells.len().div_ceil(cols) * (h + 22), [24, 20, 30]);
        for (i, (name, px)) in self.cells.iter().enumerate() {
            let (x0, y0) = (i % cols * (w + 4), i / cols * (h + 22));
            sheet.text(at, name, x0 + 2, y0 + 1);
            for y in 0..h {
                let o = ((y0 + 20 + y) * sheet.w + x0) * 4;
                sheet.px[o..o + w * 4].copy_from_slice(&px[y * w * 4..(y + 1) * w * 4]);
            }
        }
        sheet.save(&self.path);
    }
}

#[cfg(test)]
mod tests;
