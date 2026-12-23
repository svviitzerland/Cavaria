//! A film made of the game: `cavaria shot film:walk out.mp4 7 1280x720`. One of the Kin walks through it on the same
//! spot of the picture while the place around them changes at every cut. What happens stands in `assets/film/<name>.ron`:
//! takes one after the other, each with a set, an hour, the people in it and what they do on which beat. The world, the
//! figures, the light and the sound are the game's own, so a film can be made again whenever the game has changed.
//!
//! Every scene becomes a part of its own beside the film, and the parts are joined. `FILM_ONLY=2,5` makes these scenes anew
//! and takes the others from before, `FILM_FPS=12` makes a rough one, `FILM_SHEET=out.png` lays small pictures of it on one
//! sheet, one every `FILM_EVERY` beats, and `FILM_MUSIC=walk.txt` (a page for the band, or a sound file) puts music under it.
mod script;
mod set;
mod things;

use super::show::{sky, view};
use super::{Studio, listen};
use crate::audio::{Audio, Mood, Msg, Synth};
use crate::gfx::acts::{self, Prop, Staged};
use crate::gfx::anim::Act;
use crate::gfx::arrive::Pose;
use crate::gfx::atlas::{Atlas, Spr};
use crate::gfx::camera::Camera;
use crate::gfx::fx::Effects;
use crate::gfx::renderer::Batch;
use crate::gfx::scene::{Frame, HATS, Overlay};
use crate::sim::body::DT;
use crate::sim::clime::Falls;
use crate::sim::db::{find_item, tile};
use crate::sim::game::{Fx, Game, Sfx};
use crate::sim::inv::Stack;
use crate::sim::kin::{Role, Task};
use crate::sim::player::Input;
use glam::{Vec2, vec2};
use script::{Cue, Deed, Gait, Script, Set, Take, Who, between, gone, pace};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::Receiver;

const RATE: usize = 48000;

fn setting(name: &str, or: f32) -> f32 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

pub fn run(name: &str, out: &str, seed: u64, size: (u32, u32)) {
    let script = Script::read(name).unwrap_or_else(|e| {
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
                set::build(set, seed)
            }
        };
        s.fx = Effects::default();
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
    /// The feet of everybody, the walker first.
    pub who: Vec<Vec2>,
    pub hat: (Spr, [u8; 3]),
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
    g: Game,
    x: f32,
    floor: i32,
    /// Steps the walker had taken when the take began.
    steps: f32,
    cast: Vec<&'a Who>,
}

impl<'a> Play<'a> {
    fn new(script: &'a Script, take: usize, p: set::Place) -> Self {
        let steps = script.steps(take);
        let take = &script.takes[take];
        let cast: Vec<&Who> = std::iter::once(&script.walker).chain(&take.with).collect();
        let mut g = p.g;
        g.set_date(take.date);
        g.kin.clear();
        for w in &cast {
            let i = g.spawn_kin(vec2(p.x + w.x, p.floor as f32));
            let k = &mut g.kin[i];
            (k.look, k.role) = (w.look, w.role);
            k.carry = w.load.iter().map(|l| Stack { id: find_item(l), n: 1 }).collect();
        }
        Play { script, take, g, x: p.x, floor: p.floor, steps, cast }
    }
    /// The place as the take leaves it, the walker where they are now.
    fn done(self) -> set::Place {
        let x = self.x + gone(&self.take.gait, self.take.beats).0;
        set::Place { g: self.g, x, floor: self.floor }
    }

    fn gait(&self, who: usize) -> &'a Gait {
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
        let w = self.cast[who];
        let fall = if who == 0 { self.fallen(beat).0 } else { 0.0 };
        vec2(self.x + w.x + gone(self.gait(who), beat).0, self.floor as f32 - w.up + fall)
    }

    /// Puts everybody where the script has them.
    fn hold(&mut self, beat: f32) {
        let me = self.feet(0, beat);
        for who in 0..self.cast.len() {
            let (at, gait) = (self.feet(who, beat), self.gait(who));
            let (rate, tiles) = pace(gait, beat);
            let (_, steps) = gone(gait, beat);
            let down = if who == 0 { self.fallen(beat).1 } else { 0.0 };
            let w = self.cast[who];
            let k = &mut self.g.kin[who];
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
            (k.task, k.asleep, k.climbing) = (Task::Idle, w.asleep, false);
            (k.swing, k.hurt, k.downed, k.muted, k.follow) = (0.0, 0.0, 0.0, 0.0, false);
            (k.hp, k.food, k.rest, k.spirits) = (k.max_hp(), 90.0, 90.0, 80.0);
            k.gear.tool = w.tool.as_deref().map(find_item);
            k.gear.garb = w.garb.as_deref().map(find_item);
        }
        let p = &mut self.g.player;
        (p.body.pos, p.body.was, p.body.vel) = (me, me, Vec2::ZERO);
        (p.hp, p.invuln) = (100.0, 9.0);
        let hours: Vec<_> = self.take.hours.iter().map(|h| (h.0, [h.1])).collect();
        self.g.time = between(&hours, beat, [self.take.date.fract()])[0];
        sky(&mut self.g, self.take.rain, self.take.wind, self.take.fog);
    }

    /// What the script has somebody do now, if anything.
    fn staged(&self, who: usize, beat: f32) -> Option<Staged> {
        let id = self.g.kin[who].id;
        let mut now =
            self.take.acts.iter().filter(|c| c.who == who && (c.at..c.to).contains(&beat)).peekable();
        now.peek()?;
        let mut st = Staged { id, act: Act::default(), light: None };
        for c in now {
            self.does(&mut st, c, beat, id);
        }
        Some(st)
    }
    fn does(&self, st: &mut Staged, c: &Cue, beat: f32, id: u32) {
        let (t, len) = ((beat - c.at) * self.script.beat(), (c.to - c.at) * self.script.beat());
        let more = st.act.more;
        match c.d {
            Deed::Do(d) => {
                let mut a = acts::played(d, t, len, id);
                (a.more.us, a.more.over, a.more.no_hat, a.more.dark) =
                    (more.us, more.over, more.no_hat, more.dark);
                if a.more.prop == Prop::None {
                    a.more.prop = more.prop;
                }
                a.face_to = a.face_to.or(st.act.face_to);
                st.act = a;
            }
            Deed::Pose(p) => {
                let p = Pose {
                    lift: p.lift,
                    sink: p.sink,
                    lean: p.lean,
                    legs: p.legs.into(),
                    arms: p.arms.into(),
                    tilt: p.tilt,
                    spin: p.spin,
                    squash: p.squash,
                    nod: p.nod,
                    limbs: 1.0,
                    ..Default::default()
                };
                st.act.pose = Some(acts::held(p, t, len, 0.12));
            }
            Deed::Us(f) => (st.act.more.us, st.act.face) = (true, f),
            Deed::Face(f) => st.act.face = f,
            Deed::Over => st.act.more.over = true,
            Deed::Turn(d) => st.act.face_to = Some(d),
            Deed::Bare => st.act.more.no_hat = true,
            Deed::Dark => (st.act.more.dark, st.light) = (true, Some([0.0; 3])),
            Deed::Light(r, g, b) => st.light = Some([r, g, b]),
            Deed::Arms(back, front) => st.act.arms = Some(([back, front], 1.0)),
            Deed::Match => {
                // Up in a flash, then small and unsteady.
                let k = (t / 0.12).min(1.0) * (1.0 + 0.5 * (-t * 5.0).exp());
                let flicker = 1.0 + 0.07 * (t * 21.0).sin() + 0.05 * (t * 47.0).sin();
                st.act.more.prop = Prop::Match(k.min(1.0));
                (st.act.more.dark, st.act.more.busy) = (true, true);
                st.light = Some([0.95, 0.60, 0.28].map(|v| v * k * flicker));
            }
            Deed::Lantern => {
                let sway = (self.g.kin[id_of(&self.g, id)].walk * std::f32::consts::PI).sin() * 0.12;
                st.act.more.prop = Prop::Lantern;
                st.act.more.busy = true;
                st.act.arms = Some(([0.3 + sway * 2.0, -1.25 + sway], 1.0));
                st.light = Some([1.0, 0.74, 0.40]);
            }
        }
    }

    /// The picture is as near as the script has it: art pixels to screen pixels.
    fn zoom(&self, size: (u32, u32), beat: f32) -> f32 {
        let (w, h) = (size.0 as f32, size.1 as f32);
        // An upright picture shows as much to the left and right as half a wide one.
        let whole = if w < h { w / (self.script.rows * 0.9) } else { h / self.script.rows };
        let marks: Vec<_> = self.take.near.iter().map(|m| (m.0, [m.1])).collect();
        whole * between(&marks, beat, [1.0])[0]
    }
    /// What the picture holds on to, in tiles: the feet of the walker, unless they fall and it stays.
    fn held(&self, beat: f32) -> Vec2 {
        let feet = self.feet(0, beat);
        if self.take.fall.is_some_and(|f| !f.follow) { vec2(feet.x, self.floor as f32) } else { feet }
    }
    /// Puts the camera where the walker's feet are on their line of the picture.
    fn aim(&self, cam: &mut Camera, size: (u32, u32), beat: f32) {
        cam.zoom = self.zoom(size, beat);
        let marks: Vec<_> = self.take.pan.iter().map(|m| (m.0, [m.1, m.2])).collect();
        let pan = between(&marks, beat, [0.0; 2]);
        let rows = size.1 as f32 / (cam.zoom * 16.0);
        cam.pos = self.held(beat) + vec2(pan[0], pan[1] - (self.script.feet - 0.5) * rows);
    }

    fn now(&self, beat: f32, at: &Atlas) -> Now<'a> {
        let w = &self.script.walker;
        let (hat, tint) = match w.role {
            Role::Grower => ("k_straw", [255; 3]),
            Role::Guard => ("k_helmet", [255; 3]),
            Role::Helper => ("k_knit", [255; 3]),
            _ => ("k_hardhat", HATS[(w.look >> 14) as usize % HATS.len()]),
        };
        let (rate, tiles) = pace(&self.take.gait, beat);
        Now {
            beat,
            feet: self.feet(0, beat) * 16.0,
            start: vec2(self.x, self.floor as f32) * 16.0,
            held: self.held(beat) * 16.0,
            speed: rate * tiles / self.script.beat(),
            gait: &self.take.gait,
            who: (0..self.cast.len()).map(|w| self.feet(w, beat) * 16.0).collect(),
            hat: (at.parts[hat], tint),
        }
    }

    fn run(&mut self, s: &mut Studio, ears: &mut Ears, part: &mut Part, strip: &mut Option<Strip>) {
        let one = self.script.beat() * 60.0;
        let before = (self.take.before * 60.0) as i32;
        let every = (60 / part.fps).max(1) as i32;
        let ticks = (self.take.beats * one).round() as i32;
        for tick in -before..ticks {
            let beat = tick as f32 / one;
            self.tick(s, ears, beat, beat - 1.0 / one, (tick >= 0).then_some(&mut part.pcm));
            if tick < 0 || tick % every != 0 {
                continue;
            }
            let px = self.shoot(s, beat, if tick == 0 { 60.0 } else { every as f32 * DT });
            part.film.stdin.as_mut().expect("a pipe").write_all(&px).expect("ffmpeg takes the picture");
            if let Some(strip) = strip {
                strip.add(self.script, self.script.begins(self.index()) + beat, beat, &px);
            }
        }
    }
    fn index(&self) -> usize {
        self.script.takes.iter().position(|t| std::ptr::eq(t, self.take)).unwrap_or(0)
    }

    /// A sixtieth of a second: the game, what the script adds to it, and what is heard.
    fn tick(&mut self, s: &mut Studio, ears: &mut Ears, beat: f32, was: f32, pcm: Option<&mut Vec<f32>>) {
        self.hold(beat);
        self.g.step(&Input { aim: self.feet(0, beat) + vec2(3.0, -1.0), ..Default::default() });
        self.hold(beat);
        let g = &mut self.g;
        // Nothing of what the game does by itself may walk into the picture or be heard.
        g.mobs.clear();
        g.drops.clear();
        g.shots.clear();
        g.fx.clear();
        self.aim(&mut s.cam, s.size, beat);
        let hits = |at: f32| was < at && beat >= at;
        let me = self.feet(0, beat);
        let mut told: Vec<Fx> = vec![];
        for (at, sfx) in &self.take.sounds {
            if hits(*at) {
                told.push(Fx::Sound(*sfx, me - vec2(0.0, 1.0)));
            }
        }
        for c in self.take.acts.iter().filter(|c| hits(c.at)) {
            if let Deed::Do(act) = c.d {
                let secs = (c.to - c.at) * self.script.beat();
                told.push(Fx::Act { id: self.g.kin[c.who].id, act, secs, at: self.feet(c.who, beat) });
            }
        }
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
        let now = self.now(beat, &s.atlas);
        for t in &self.take.things {
            things::tick(t, was, &now, &mut s.fx);
        }
        s.fx.tick(&self.g.world);
        s.fx.watch(&self.g);
        let v = view(s);
        s.fx.weather(&self.g.world, &self.g.ext.nature.weather, v);
        if self.g.tick.is_multiple_of(2) {
            s.fx.ambient(&self.g, v);
        }
        s.fx.life.staged = (0..self.cast.len()).filter_map(|w| self.staged(w, beat)).collect();
        for (c, at, id) in std::mem::take(&mut s.fx.life.cues) {
            ears.audio.pose(c, at, id);
        }
        self.listen(ears, pcm);
    }
    /// What they step on, snow before anything else.
    fn under(&self, at: Vec2) -> u8 {
        let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
        let winter = self.g.world.falls(x) == Falls::Snow && self.take.date >= 18.0;
        if winter { tile::SNOW } else { self.g.world.get(x, y) }
    }

    /// The air of the place, as the game has it, and every sound that was told.
    fn listen(&self, ears: &mut Ears, pcm: Option<&mut Vec<f32>>) {
        let g = &self.g;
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
        let globals = s.frame.build(&mut self.g, &s.atlas, &mut s.cam, &s.fx, &ov, win, away, dt);
        let now = self.now(beat, &s.atlas);
        let half = win / s.cam.zoom * 0.5;
        let mid = s.cam.pos * 16.0;
        let f = &mut s.frame;
        let mut sheet = things::Sheet {
            at: &s.atlas,
            out: &mut f.world,
            glow: &mut f.glow,
            view: [mid.x - half.x, mid.y - half.y, mid.x + half.x, mid.y + half.y],
            time: s.fx.time,
        };
        for t in &self.take.things {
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
            .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "14", "-pix_fmt", "yuv420p"])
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
