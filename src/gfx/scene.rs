//! Turns the simulation into sprites, light and globals for one frame.
use super::air::{Now, Season, lum, smooth};
use super::anim::{self, Blow, Ctx, Face, Fig};
use super::arrive::{self as arrival, Pose};
use super::art::{self, Hold};
use super::atlas::{Atlas, Spr};
use super::backdrop::{Backdrop, Sight, around};
use super::camera::{Camera, PX, level};
use super::canvas::mix;
use super::flora::turf::paints;
use super::fx::Effects;
use super::ground::Ground;
use super::ice::Sheets;
use super::light::{Lamp, Light};
use super::moments::Moment;
use super::renderer::{Batch, Globals, Look, MAX_RINGS};
use super::rest::Outfit;
use super::year::Looks;
use crate::sim::ails::Cause;
use crate::sim::anew;
use crate::sim::body::DT;
use crate::sim::db::{Ai, BiomeId, ItemId, ItemKind, TileId, item_def, tile, tile_def};
use crate::sim::game::Game;
use crate::sim::kin::{Kin, Mark, Role, Task};
use crate::sim::mobs::{Mob, ShotKind};
use crate::sim::rng::hash2;
use crate::sim::world::World;
use glam::{Vec2, vec2};
use std::f32::consts::FRAC_PI_2;

/// How the tiles of the world are drawn. Their cover is a little under full: that tells the shader that snow lies on
/// them (cover.wgsl), and not on people, creatures and trees.
pub(super) const OPEN_AIR: Look =
    Look { color: [255, 255, 255, 250], rot: 0.0, flip: false, glow: 0.0, white: 0.0, ground: 0 };
/// Tiles on either side of a border over which one land gives way to the next.
const MEET: f32 = 18.0;

#[derive(Default)]
pub struct Frame {
    pub world: Batch,
    pub glow: Batch,
    pub light: Light,
    /// -1..1, leans trees, grass and weather.
    pub wind: f32,
    /// Wind, rain and thunder eased over many seconds, so that the sky never jumps with the weather.
    calm: Option<[f32; 3]>,
    /// Wind integrated over time: how far what hangs in the air has drifted. Using time x wind instead
    /// makes every change of wind fling it across the screen.
    drift: f32,
    /// The far country.
    pub far: Backdrop,
    /// What the year has made of every land.
    pub year: Looks,
    /// Trembling air, a blizzard, lights in the northern sky.
    pub moment: Moment,
    /// life: where the tip of the rod drawn last is, in pixels.
    pub(super) rod_tip: Option<Vec2>,
    /// While a film is made: everybody as they are drawn.
    pub stands: Vec<Stand>,
    /// Where in `world` the first of the people begins: what is put in there is behind them.
    pub below: usize,
    /// The ice on the water.
    ice: Sheets,
    /// The trees of the near one.
    pub grove: super::flora::grove::Grove,
    /// The ground in view, as it was laid last.
    ground: Ground,
    /// Turf, snow and sand of the ground, and what is low on it.
    pub turf: super::flora::turf::Turf,
}
/// Overlays chosen by the interface.
#[derive(Clone)]
pub struct Overlay {
    pub target: Option<(i32, i32)>,
    pub ghost: Option<(i32, i32, TileId, bool)>,
    pub drag: Option<((i32, i32), (i32, i32))>,
    /// Rooms to outline: every one (planning), or only the one under the pointer.
    pub rooms: RoomShow,
    pub hide_player: bool,
    /// 0..=1: how strongly the Hush may drain colour.
    pub drain: f32,
    /// 0..=1: how far this frame lies between the last two ticks.
    pub between: f32,
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay {
            target: None,
            ghost: None,
            drag: None,
            rooms: RoomShow::None,
            hide_player: false,
            drain: 1.0,
            between: 1.0,
        }
    }
}

/// Which rooms are outlined.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomShow {
    None,
    All,
    At((i32, i32)),
}

impl RoomShow {
    /// The rooms of `g` to outline, with their places in its list.
    pub fn pick(self, g: &Game) -> Vec<&crate::sim::rooms::Room> {
        match self {
            RoomShow::None => vec![],
            RoomShow::All => g.ext.rooms.list.iter().collect(),
            RoomShow::At(p) => g.ext.rooms.at(p).into_iter().collect(),
        }
    }
}

pub const HAIR: [[u8; 3]; 7] = [
    [214, 120, 62],
    [92, 62, 56],
    [232, 196, 120],
    [196, 190, 200],
    [66, 58, 86],
    [172, 74, 66],
    [128, 92, 60],
];
/// Skin tones, as tints over a near-white face.
pub const SKIN: [[u8; 3]; 6] =
    [[255, 222, 192], [240, 190, 150], [214, 156, 112], [170, 114, 80], [126, 84, 62], [255, 206, 178]];
/// Dungarees and trousers.
pub(super) const DENIM: [[u8; 3]; 6] =
    [[92, 118, 170], [74, 96, 140], [130, 104, 84], [104, 124, 96], [150, 96, 76], [96, 96, 118]];
/// Hard hats.
pub const HATS: [[u8; 3]; 6] =
    [[255, 206, 64], [250, 150, 52], [226, 84, 64], [246, 244, 236], [96, 160, 220], [134, 200, 112]];
pub const CLOTH: [[u8; 3]; 8] = [
    [196, 84, 78],
    [88, 136, 186],
    [126, 160, 92],
    [214, 162, 82],
    [152, 108, 176],
    [92, 162, 152],
    [204, 122, 150],
    [140, 120, 104],
];

/// Where the hips are over the feet, in rig space.
const HIPS: f32 = -5.6;

/// A posed figure: places parts relative to the feet, with flip and whole-body rotation.
pub(super) struct Rig<'a> {
    pub(super) out: &'a mut Batch,
    pub(super) feet: Vec2,
    pub(super) dir: f32,
    pub(super) tilt: f32,
    pub(super) white: f32,
    pub(super) glow: f32,
    squash: f32,
    /// Opacity, used by the faint copies that trail a swing.
    pub(super) alpha: u8,
    /// life: how broad the body is, 1 being ordinary.
    pub(super) wide: f32,
    /// How far the upper body is bent forward, and the hips it bends round.
    pub(super) bend: f32,
    hips: Vec2,
}
/// Where somebody was drawn, in pixels, which way they look and how far they are tipped over.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stand {
    pub id: u32,
    pub feet: Vec2,
    pub head: Vec2,
    pub hand: Vec2,
    /// The far end of what the hand holds.
    pub tip: Vec2,
    pub dir: f32,
    pub tilt: f32,
}

impl<'a> Rig<'a> {
    /// Upright and as they are.
    pub(super) fn plain(out: &'a mut Batch, feet: Vec2, dir: f32) -> Self {
        Rig {
            out,
            feet,
            dir,
            tilt: 0.0,
            white: 0.0,
            glow: 0.0,
            squash: 1.0,
            alpha: 255,
            wide: 1.0,
            bend: 0.0,
            hips: Vec2::ZERO,
        }
    }
    /// How far a part is turned that sits straight on the body.
    fn turn(&self) -> f32 {
        self.tilt + self.bend * self.dir
    }
    fn look(&self, tint: [u8; 3]) -> Look {
        Look {
            rot: self.turn(),
            flip: self.dir < 0.0,
            white: self.white,
            glow: self.glow,
            color: [tint[0], tint[1], tint[2], self.alpha],
            ..Default::default()
        }
    }
    /// A part of the trunk, as broad as they are.
    fn wide_part(&mut self, s: Spr, off: Vec2, tint: [u8; 3]) {
        let p = self.world(off).round();
        let (w, h) = ((f32::from(s.w) * self.wide).round(), f32::from(s.h));
        self.out.rect(s, p.x - w * 0.5, p.y - h * 0.5, w, h, self.look(tint));
    }
    /// Where a rig-space offset lands in world pixels.
    pub(super) fn world(&self, off: Vec2) -> Vec2 {
        let off = self.hips + Vec2::from_angle(self.bend).rotate(off - self.hips);
        self.feet + Vec2::from_angle(self.tilt).rotate(vec2(off.x * self.dir, off.y * self.squash))
    }
    /// The angle in the world of a direction on the rig.
    pub(super) fn turned(&self, a: f32) -> f32 {
        Vec2::from_angle(self.tilt).rotate(vec2(a.cos() * self.dir, a.sin())).to_angle()
    }
    /// The rig-space offset of a world pixel: the way back from `world`.
    pub(super) fn inside(&self, p: Vec2) -> Vec2 {
        let d = Vec2::from_angle(-self.tilt).rotate(p - self.feet);
        let d = vec2(d.x * self.dir, d.y / self.squash.max(0.1));
        self.hips + Vec2::from_angle(-self.bend).rotate(d - self.hips)
    }
    pub(super) fn part(&mut self, s: Spr, off: Vec2, rot: f32, tint: [u8; 3]) {
        let p = self.world(off);
        let look = self.look(tint);
        self.out.at(s, p.round(), Look { rot: rot * self.dir + self.turn(), ..look });
    }
    /// A limb that hangs `drop` pixels below its joint at `joint`.
    pub(super) fn limb(&mut self, s: Spr, joint: Vec2, drop: f32, rot: f32, tint: [u8; 3]) {
        self.part(s, joint + Vec2::from_angle(rot).rotate(vec2(0.0, drop)), rot, tint);
    }
    fn tool(&mut self, s: Spr, hand: Vec2, angle: f32, reach: f32) {
        let d = Vec2::from_angle(angle);
        self.part(s, hand + d * reach, angle + std::f32::consts::FRAC_PI_4, [255; 3]);
    }
    /// An upright held sprite (grip near the bottom) pointing along `dir`, centred `reach` from the hand.
    pub(super) fn held(&mut self, s: Spr, hand: Vec2, dir: f32, reach: f32) {
        self.part(s, hand + Vec2::from_angle(dir) * reach, dir + FRAC_PI_2, [255; 3]);
    }
    /// `held`, squashed along its length by `k` (1 is as drawn) and widened to match: the head
    /// of a tool at the instant it hits. The grip stays in the hand.
    fn held_squashed(&mut self, s: Spr, hand: Vec2, dir: f32, reach: f32, k: f32) {
        if k >= 1.0 {
            self.held(s, hand, dir, reach);
            return;
        }
        let (w, h) = (f32::from(s.w) * (1.0 + (1.0 - k) * 0.6), f32::from(s.h) * k);
        let c = self.world(hand + Vec2::from_angle(dir) * (reach - f32::from(s.h) * (1.0 - k) * 0.5)).round();
        let look = Look { rot: (dir + FRAC_PI_2) * self.dir + self.turn(), ..self.look([255; 3]) };
        self.out.rect(s, c.x - w * 0.5, c.y - h * 0.5, w, h, look);
    }
    /// An item's icon, `size` pixels across, centred at `off`.
    pub(super) fn icon(&mut self, s: Spr, off: Vec2, size: f32) {
        let c = self.world(off).round();
        let look = Look {
            rot: self.turn(),
            white: self.white,
            color: [255, 255, 255, self.alpha],
            ..Default::default()
        };
        self.out.rect(s, c.x - size * 0.5, c.y - size * 0.5, size, size, look);
    }
    /// One pixel of colour at `off`.
    pub(super) fn dot(&mut self, white: Spr, off: Vec2, c: [u8; 3]) {
        let p = self.world(off).floor();
        self.out.rect(white, p.x, p.y, 1.0, 1.0, Look::tint(c));
    }
}

impl Frame {
    /// Builds everything for the camera's view. `win` is the output size in pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        &mut self,
        g: &mut Game,
        at: &Atlas,
        cam: &mut Camera,
        fx: &Effects,
        ov: &Overlay,
        win: Vec2,
        player: Vec2,
        dt: f32,
    ) -> Globals {
        self.world.0.clear();
        self.glow.0.clear();
        self.stands.clear();
        self.year.follow(g, dt);
        (self.far.year, self.grove.season) = (self.year.far, self.year.trees());
        self.moment.follow(Moment::at(g, &self.year, cam.pos.x as i32), dt);
        // Leaves and grass follow the wind, but never snap to a new one.
        let wx0 = g.ext.nature.weather;
        let ease = |v: &mut f32, to: f32, secs: f32| *v += (to - *v) * (dt / secs).min(1.0);
        ease(&mut self.wind, wx0.wind, 6.0);
        let c = self.calm.get_or_insert([wx0.wind, wx0.rain, 0.0]);
        ease(&mut c[0], wx0.wind, 25.0);
        ease(&mut c[1], wx0.rain, 10.0);
        ease(&mut c[2], f32::from(u8::from(wx0.storm)), 5.0);
        let calm = *c;
        self.drift = (self.drift + calm[0] * dt.min(0.25)) % 100_000.0;
        let z = cam.zoom;
        let view = win / z;
        let res = view.ceil() + 2.0;
        // The middle of the picture and its upper left, in art pixels.
        let mid = cam.exact() * f64::from(PX) + (fx.shake() / z.max(1.0) * 1.5).as_dvec2();
        let tl = mid - view.as_dvec2() * 0.5;
        let origin = tl.floor().as_vec2();
        let sub = (tl - tl.floor()).as_vec2();
        let (x0, y0) = ((origin.x / PX).floor() as i32 - 1, (origin.y / PX).floor() as i32 - 1);
        let (nx, ny) = ((res.x / PX) as i32 + 3, (res.y / PX) as i32 + 3);

        let day = g.daylight();
        let t = g.time;
        let n = g.night_start();
        let bump = |c: f32, w: f32| (1.0 - ((t - c) / w).abs()).clamp(0.0, 1.0);
        let turn = (!g.ext.year.still).then_some(g.world.now.turn);
        let season = Season::at(turn);
        let dusk = bump(n - 0.03, 0.10 + 0.05 * season.evening).max(bump(0.0, 0.05)).max(bump(1.0, 0.04));
        let warm = [1.0 + dusk * 0.15, 0.96 - dusk * 0.26, 0.90 - dusk * 0.42];
        let wx = g.ext.nature.weather;
        // Cloud cover dims and cools daylight; lightning floods the open air for an instant.
        let overcast = 1.0 - wx.rain * 0.38 - if wx.storm { 0.14 } else { 0.0 };
        let strike = fx.bolt[2] * fx.bolt[2];
        let sky: [f32; 3] = std::array::from_fn(|i| {
            let c = (warm[i] * season.near[i] * day + [0.30, 0.36, 0.58][i] * (1.0 - day)).max(0.0) * 0.90;
            let grey = (warm[0] + warm[1] + warm[2]) / 3.0 * day * 0.9;
            let north = [0.0, 0.045, 0.012][i] * self.moment.lights;
            (c + (grey - c) * wx.rain * 0.5) * overcast + [0.9, 0.95, 1.2][i] * strike + north
        });
        let lamps = self.lamps(ov.between, g, player, fx);
        self.light.compute(&g.world, (x0, y0, nx, ny), sky, &lamps, fx.time);
        // What has been lit has been seen.
        for y in y0..y0 + ny {
            for x in x0..x0 + nx {
                if World::inside(x, y) && self.light.seen(x, y) > 0.16 {
                    g.world.see(x, y);
                }
            }
        }

        let land = around(&g.world, cam.pos.x as i32);
        let lands = land.lands.map(|l| usize::from(l.land));
        // Two lands meet softly, over as many tiles as in the shaders.
        let year = self.year;
        let between =
            |x: i32, v: [f32; 2]| v[0] + (v[1] - v[0]) * smooth(-MEET, MEET, (x - land.border) as f32 + 0.5);
        let snow =
            |x| [between(x, lands.map(|l| year.ground[l][3])), between(x, lands.map(|l| year.woods[l][2]))];
        super::cover::lay(&mut self.light, &g.world, snow);
        self.tracks(at.white, &fx.tracks);
        self.ice.look(g, &mut self.light, dt);
        // The light knows which holes are closed.
        let (light, ice) = (std::mem::take(&mut self.light), std::mem::take(&mut self.ice));
        self.grove.tend(&g.world, &g.ext.trees, [x0, y0, x0 + nx, y0 + ny], at.rows());
        self.turf.season = self.year.turf();
        let sprouts = fx.life.rites.iter().flat_map(|r| r.sprouts(&g.world));
        self.turf.sprouts = sprouts.filter(|s| paints(s.1)).collect();
        self.turf.tend(&g.world, [x0, y0, x0 + nx, y0 + ny], at.rows(), &mut self.grove.fresh);
        self.tiles(&g.world, at, &light, &ice, (x0, y0, nx, ny), fx.time);
        (self.light, self.ice) = (light, ice);
        self.icicles(&g.world, at, (x0, y0, nx, ny), |x| between(x, lands.map(|l| year.drips[l])));
        self.puddles(at, g, (x0, x0 + nx), fx.wet, fx.time);
        self.steam(g, at, (x0, y0, nx, ny), fx.time);
        self.falling(g, fx.time);
        self.marks(g, at, x0, y0, nx, ny, ov, fx.time);
        self.things(g, at, fx, player, ov);
        self.arrivals(at, fx);
        fx.draw(at.white, &mut self.world, &mut self.glow);
        if let Some((x, y)) = ov.target {
            self.frame(at.white, x, y, 1, 1, [255, 236, 190, 110]);
        }

        let ground = level(&g.world, cam.exact().x, 48);
        // The rows of the picture behind which something far can be seen, with a tile to spare.
        let row = |y: i32| (y as f32 * PX - origin.y).clamp(0.0, res.y);
        let [open, deep] = self.light.behind().map(|r| r.map(|r| [row(r.start - 1), row(r.end + 1)]));
        let sight = Sight {
            at: mid,
            ground: ground * f64::from(PX),
            lands: land.lands,
            border: f64::from(land.border) * f64::from(PX),
            beyond: land.beyond,
            now: Now {
                clock: t,
                night: n,
                turn,
                rain: calm[1],
                storm: calm[2],
                fog: wx.fog,
                north: self.moment.lights,
                dune: land.share(cam.pos.x, 3),
                seed: g.world.seed,
                day: g.day,
                bolt: [fx.bolt[0], fx.bolt[1], fx.bolt[2]],
                ..Default::default()
            },
            wind: calm[0],
            open,
            deep,
        };
        self.far.plan(&sight, view, dt);

        let c = cam.pos;
        let b = g.world.biome_def_at(c.x as i32, c.y as i32);
        let hue = g.world.region_name(c.x as i32, c.y as i32).1;
        let under = ((c.y - g.world.surface_at(c.x as i32) as f32) / 20.0).clamp(0.0, 1.0);
        let k = 1.0 - (-dt * 1.5).exp();
        for i in 0..3 {
            cam.hue[i] += (hue[i] - cam.hue[i]) * k;
        }
        cam.hue[3] = under;
        let shape = match b.id {
            BiomeId::Surface | BiomeId::Rootways => 0.0,
            BiomeId::Chime => 1.0,
            BiomeId::Glowmoss => 2.0,
            BiomeId::Drowned => 3.0,
            BiomeId::Ember => 4.0,
            BiomeId::Ossuary => 5.0,
            BiomeId::Hush => 6.0,
            BiomeId::Weft => 7.0,
            BiomeId::Salt => 8.0,
            BiomeId::Stonewood => 9.0,
            BiomeId::Rust => 10.0,
            BiomeId::Frost => 11.0,
        };
        if shape != cam.cave[1] && cam.cave[2] >= 1.0 {
            cam.cave = [cam.cave[1], shape, 0.0, 0.0];
        }
        cam.cave[2] = (cam.cave[2] + dt * 0.8).min(1.0);
        let hushed = if b.id == BiomeId::Hush { 0.8 } else { 0.0 };
        let near = g
            .mobs
            .iter()
            .filter(|m| matches!(m.def().ai, Ai::Hush | Ai::Listener) || m.def().name == "silence")
            .map(|m| 1.0 - (m.body.pos.distance(player) / 12.0).min(1.0))
            .fold(0.0f32, f32::max);
        let tide = if g.tide.is_some() { 0.25 } else { 0.0 };
        let want = (hushed + near * 0.5 + tide).min(0.92f32);
        cam.hush += (want - cam.hush) * k;

        let mut rings = [[0.0; 4]; MAX_RINGS];
        let mut ring_c = [[0.0; 4]; MAX_RINGS];
        for (i, r) in fx.rings.iter().take(MAX_RINGS).enumerate() {
            let (rad, s) = Effects::ring_state(r);
            rings[i] = [r.at.x * PX, r.at.y * PX, rad * PX, s];
            ring_c[i] = [r.color[0], r.color[1], r.color[2], f32::from(u8::from(r.ping))];
        }
        let dead = if g.player.dead > 0.0 { ((4.0 - g.player.dead) / 3.0).clamp(0.0, 0.85) } else { 0.0 };
        // life: in the quiet after the last fall the view opens again, for the farewell.
        let lull = if g.ext.me.is_none() { g.player.dead - anew::LULL } else { -1.0 };
        let dead = dead.max((lull / 0.9 + 1.0).clamp(0.0, 1.0) * 0.85);
        let low = (1.0 - g.player.hp / (g.max_hp() * 0.35)).clamp(0.0, 1.0) * 0.35;
        Globals {
            cam: origin.into(),
            res: res.into(),
            win: win.into(),
            sub: sub.into(),
            light_at: [self.light.x as f32, self.light.y as f32],
            light_n: [self.light.w as f32, self.light.h as f32],
            time: fx.time,
            zoom: z,
            day,
            dusk,
            hue: cam.hue,
            hush: cam.hush * ov.drain,
            hurt: (fx.hurt + low).min(1.0),
            fade: dead,
            surface: ground as f32,
            ring_n: fx.rings.len().min(MAX_RINGS) as f32,
            flash: fx.flash,
            lamp: self.far.lamp(),
            cave: cam.cave,
            weather: [calm[1], calm[0], wx.fog, calm[2]],
            bolt: [fx.bolt[0], fx.bolt[1], fx.bolt[2], self.drift],
            clim: [
                f32::from(land.lands[0].land),
                f32::from(land.lands[1].land),
                land.border as f32 * PX,
                MEET * PX,
            ],
            year: lands.map(|l| self.year.ground[l]),
            fall: {
                let [a, b] = lands;
                let row = ground as i32;
                [year.flakes(a, row), year.flakes(b, row), year.bloom[a], year.bloom[b]]
            },
            moment: [self.moment.heat, self.moment.blizzard, self.moment.lights, lum(sky)],
            eye: {
                let p = player * PX - origin;
                [p.x, p.y, 0.0, 0.0]
            },
            rings,
            ring_c,
        }
    }

    fn lamps(&self, k01: f32, g: &Game, player: Vec2, fx: &Effects) -> Vec<Lamp> {
        let mut v = vec![];
        // Everyone wears a hat lamp; in the dark a second, dimmer lamp lights where they look.
        if g.player.dead <= 0.0 {
            let c = player - vec2(0.0, 0.8);
            // Moth-dust in the eyes dims the Lantern bearer's light.
            let dim = 1.0 - (g.ext.nature.blind / 5.0).min(1.0) * 0.75;
            let l = g.player_light().map(|v| v * dim);
            v.push(Lamp { x: c.x, y: c.y, color: l });
            let dark = dark_at(g, player);
            if dark > 0.05 {
                let d = (g.player.aim - c).normalize_or(vec2(f32::from(g.player.facing), 0.0));
                let p = c + d * 2.6;
                v.push(Lamp { x: p.x, y: p.y, color: l.map(|v| v * 0.6 * dark) });
            }
        }
        for f in &g.ext.nature.fires {
            let k = (f.left / 2.0).min(1.0) * (0.85 + 0.15 * (fx.time * 13.0 + f.at.x).sin());
            v.push(Lamp { x: f.at.x, y: f.at.y, color: [0.85 * k, 0.45 * k, 0.15 * k] });
        }
        for w in &g.ext.nature.wisps {
            v.push(Lamp { x: w.at.x, y: w.at.y, color: [0.25, 0.35, 0.5] });
        }
        for k in &g.kin {
            let c = k.body.shown(k01) - vec2(0.0, 1.15);
            if let Some(color) = fx.life.staged(k.id).and_then(|s| s.light) {
                v.push(Lamp { x: c.x, y: c.y, color });
                continue;
            }
            let on = !k.asleep && k.downed <= 0.0;
            let dark = if on { dark_at(g, k.body.pos) } else { 0.0 };
            let color = if on {
                std::array::from_fn(|i| {
                    [0.52, 0.40, 0.26][i] + ([0.68, 0.62, 0.48][i] - [0.52, 0.40, 0.26][i]) * dark
                })
            } else {
                [0.10, 0.08, 0.06]
            };
            v.push(Lamp { x: c.x, y: c.y, color });
            if dark > 0.05 {
                let p = c + vec2(f32::from(k.facing) * 2.2, 0.7);
                v.push(Lamp { x: p.x, y: p.y, color: [0.40, 0.36, 0.27].map(|v| v * dark) });
            }
        }
        for r in &fx.life.rites {
            v.extend(r.lamps());
        }
        v.extend(fx.life.lamps.iter().copied());
        for m in &g.mobs {
            let l = m.def().light;
            if l != [0.0; 3] {
                let c = m.body.shown(k01) - vec2(0.0, m.body.h * 0.5);
                v.push(Lamp { x: c.x, y: c.y, color: l });
            }
        }
        for s in &g.shots {
            let color = match s.kind {
                ShotKind::Arrow { burn: true } => [0.7, 0.35, 0.1],
                ShotKind::Pot(_) => [0.5, 0.35, 0.2],
                ShotKind::Spit => [0.45, 0.28, 0.2],
                ShotKind::Note => [0.35, 0.45, 0.6],
                ShotKind::Chatter => [0.5, 0.4, 0.2],
                ShotKind::Arrow { .. } => continue,
            };
            v.push(Lamp { x: s.pos.x, y: s.pos.y, color });
        }
        if let Some(s) = &g.siege {
            let p = 0.9 + 0.2 * (fx.time * 2.0).sin();
            let c = if s.muffled { [0.4, 0.4, 0.5] } else { [1.3 * p, 1.0 * p, 0.55 * p] };
            v.push(Lamp { x: s.shrine.0 as f32 + 0.5, y: s.shrine.1 as f32 - 1.5, color: c });
        }
        v
    }

    fn tiles(
        &mut self,
        w: &World,
        at: &Atlas,
        light: &Light,
        ice: &Sheets,
        view: (i32, i32, i32, i32),
        time: f32,
    ) {
        let (x0, y0, nx, ny) = view;
        // Background walls. The first rows under the turf have none, for a pit to show the sky. In a hole that is
        // closed all round one sees the earth of the rows below, as far as under the worn edge of the turf over it.
        // Ice in a sheet is painted by `ice.wgsl`, and a bank ends at it as it does at water.
        let what = |x: i32, y: i32| if ice.holds(x, y) { tile::AIR } else { w.get(x, y) };
        self.ground.tend(w, at, [x0, y0, nx, ny], what, |x, y| match w.wall(x, y) {
            0 if light.earth(x, y) || light.earth(x, y + 1) && w.solid(x, y) => {
                (y + 1..y + 5).map(|y| w.wall(x, y)).find(|&b| b != 0).unwrap_or(0)
            }
            b => b,
        });
        self.world.0.extend_from_slice(&self.ground.walls.out.0);
        self.pool(w, at, ice, view, time);
        self.trees([x0, y0, x0 + nx, y0 + ny], time);
        self.herbs([x0, y0, x0 + nx, y0 + ny]);
        // Hearth, beds and friends sit behind terrain so hills can overlap them.
        for y in y0 - 1..y0 + ny + 2 {
            for x in x0 - 2..x0 + nx + 2 {
                let t = w.get(x, y);
                if t != tile::AIR {
                    self.object(w, at, x, y, t, time);
                }
            }
        }
        self.world.0.extend_from_slice(&self.ground.front.out.0);
        for y in y0..y0 + ny {
            for x in x0..x0 + nx {
                self.edge(x, y);
            }
        }
        for (&(x, y), dm) in &w.damage {
            let t = w.get(x, y);
            let shown = (x0..x0 + nx).contains(&x) && (y0..y0 + ny).contains(&y);
            if shown && tile_def(t).solid && t != tile::DOOR && !ice.holds(x, y) {
                let k = ((dm / w.hard(x, y, t).max(0.01)) * 4.0).clamp(0.0, 3.0) as usize;
                self.world.rect(at.cracks[k], x as f32 * PX, y as f32 * PX, PX, PX, OPEN_AIR);
            }
        }
    }

    /// The picture a thing at a spot wears, where its middle goes, and how it leans.
    pub(super) fn stands(
        &self,
        w: &World,
        at: &Atlas,
        (x, y): (i32, i32),
        t: TileId,
        time: f32,
    ) -> Option<(Spr, Vec2, Look)> {
        let set = &at.objects[t as usize];
        if set.is_empty() {
            return None;
        }
        // All parts of a door open to the same side.
        let row = if matches!(t, tile::DOOR | tile::DOOR_OPEN) { 0 } else { y };
        let h = hash2(x, row) as usize;
        let m = w.meta(x, y) as usize;
        let beat = (time * 8.0) as usize + h % 7;
        let v = match t {
            tile::TORCH | tile::HEARTH | tile::CAMPFIRE => beat % 4,
            tile::BARLEY => m.min(3),
            tile::BERRYBUSH | tile::ECHOSTONE => (h % 4) + if m > 0 { 4 } else { 0 },
            // Broken or mended, full or empty, still or awake.
            tile::CART | tile::LIFT | tile::CALLSTONE | tile::LIGHTSTONE => m.min(1),
            _ => h % set.len(),
        };
        let land = w.climate_at(x) as usize % at.saplings.len();
        let s = match t {
            tile::LEAVES => at.leaves[land % 3][h % 4],
            // Every country has its own.
            tile::SAPLING => at.saplings[land][m.min(at.saplings[land].len() - 1)],
            _ => set[v.min(set.len() - 1)],
        };
        let (cx, floor) = (x as f32 * PX + 8.0, (y + 1) as f32 * PX);
        let sway = match t {
            tile::BARLEY | tile::REED | tile::SKYBLOOM => {
                (time * (1.6 + self.wind.abs() * 2.0) + x as f32 * 0.7).sin()
                    * (0.07 + self.wind.abs() * 0.08)
                    + self.wind * 0.3
            }
            tile::ROOTS | tile::CHIME | tile::CAGE | tile::BANNER | tile::THREADPOD => {
                (time * 1.1 + x as f32).sin() * 0.04
            }
            _ => 0.0,
        };
        let hangs = matches!(t, tile::BANNER | tile::ROOTS | tile::SPIKE | tile::CHIME | tile::THREADPOD);
        let cy = match t {
            tile::LEAVES => floor - 8.0,
            tile::WEB => floor - 8.0,
            _ if hangs => y as f32 * PX + f32::from(s.h) * 0.5,
            _ => floor - f32::from(s.h) * 0.5,
        };
        let mut look = Look { flip: h & 8 == 8 && !tile_def(t).wide, rot: sway, ..OPEN_AIR };
        // No snow on a flame.
        if t == tile::TORCH {
            look.color[3] = 255;
        }
        // A torch on a wall leans out from it.
        if t == tile::TORCH && !w.solid(x, y + 1) {
            if w.solid(x - 1, y) {
                look.rot = 0.35;
            } else if w.solid(x + 1, y) {
                look.rot = -0.35;
            }
        }
        Some((s, vec2(cx, cy), look))
    }

    fn object(&mut self, w: &World, at: &Atlas, x: i32, y: i32, t: TileId, time: f32) {
        // These are painted with the trees and with the ground they stand on.
        if matches!(t, tile::TRUNK | tile::LEAVES | tile::STUMP) || paints(t) {
            return;
        }
        if crate::sim::works::holds(t) {
            self.machine(w, at, (x, y), t, time);
            return;
        }
        let Some((s, c, look)) = self.stands(w, at, (x, y), t, time) else { return };
        self.world.at(s, c, look);
        if matches!(t, tile::CALLSTONE | tile::LIGHTSTONE) && w.meta(x, y) > 0 {
            let l = tile_def(t).color;
            self.halo(at.soft, c, 60.0 + (time * 3.0).sin() * 4.0, [l[0], l[1], l[2], 70]);
        }
        let l = tile_def(t).light;
        if l != [0.0; 3] && l[0].max(l[2]) > 0.3 {
            let [r, g, b] = l.map(|v| (v * 255.0).min(255.0) as u8);
            let flicker = (time * 7.0 + hash2(x, y) as f32).sin() * 1.5;
            let wide = if t == tile::HEARTH { 90.0 } else { 44.0 } + flicker;
            let p = c - vec2(0.0, if t == tile::HEARTH { 0.0 } else { 3.0 });
            self.halo(at.soft, p, wide, [r, g, b, 26]);
        }
    }
    /// Machines point somewhere, move while they run and light up with a signal.
    fn machine(&mut self, w: &World, at: &Atlas, (x, y): (i32, i32), t: TileId, time: f32) {
        use crate::sim::works;
        use std::f32::consts::FRAC_PI_2;
        let set = &at.objects[t as usize];
        let m = w.meta(x, y);
        let on = m & 128 != 0;
        let mid = vec2(x as f32 * PX + 8.0, y as f32 * PX + 8.0);
        let beat = (time * 14.0) as usize;
        let warm = |k: f32| Look { glow: k, ..OPEN_AIR };
        match t {
            tile::FUSE | tile::CHIMEWIRE => {
                let glow = if on { 0.9 } else { 0.0 };
                let color = if on { [255, 236, 170, 255] } else { [255; 4] };
                let look = Look { color, glow, ..OPEN_AIR };
                let mut arms = 0;
                for (k, (dx, dy)) in [(1, 0), (-1, 0), (0, 1), (0, -1)].into_iter().enumerate() {
                    let o = w.get(x + dx, y + dy);
                    let joins = if t == tile::FUSE {
                        matches!(o, tile::FUSE | tile::BLASTKEG)
                    } else {
                        works::holds(o)
                            && !matches!(o, tile::FUSE | tile::MIXSTONE | tile::FUNNEL | tile::SPRING)
                            || matches!(o, tile::DOOR | tile::DOOR_OPEN)
                    };
                    if joins {
                        arms += 1;
                        self.world.at(set[k + 1], mid, look);
                    }
                }
                if arms != 2 {
                    self.world.at(set[0], mid, look);
                }
                if on {
                    self.halo(at.soft, mid, 20.0, [255, 214, 130, 40]);
                }
            }
            tile::BELT | tile::DRILL | tile::MUTER => {
                let v = match t {
                    tile::BELT => beat % set.len(),
                    tile::DRILL if on => beat % set.len(),
                    tile::DRILL => 0,
                    _ => usize::from(on),
                };
                let (rot, flip) = match m & 3 {
                    0 => (0.0, false),
                    1 => (0.0, true),
                    2 => (FRAC_PI_2, false),
                    _ => (-FRAC_PI_2, false),
                };
                self.world.at(set[v], mid, Look { rot, flip, ..OPEN_AIR });
            }
            _ => {
                let lit = if t == tile::BLASTKEG { m != 0 && beat % 4 < 2 } else { on };
                let s = set[usize::from(lit).min(set.len() - 1)];
                let c = vec2(mid.x, (y + 1) as f32 * PX - f32::from(s.h) * 0.5);
                self.world.at(s, c, warm(if lit { 0.3 } else { 0.0 }));
                if t == tile::ECHOGATE {
                    let [r, g, b] = works::tone(m).map(|v| (v * 255.0) as u8);
                    let c = c + vec2(0.0, 2.0);
                    for k in 0..3 {
                        let wave = (time * 1.7 + k as f32 * 2.1).sin();
                        self.halo(
                            at.soft,
                            c + vec2(wave * 1.5, k as f32 * 7.0 - 8.0),
                            22.0 + wave * 3.0,
                            [r, g, b, 110],
                        );
                    }
                    self.halo(at.soft, c, 70.0, [r, g, b, 34]);
                } else if t == tile::PULSELAMP_ON || lit && t != tile::PLATE && t != tile::LEVER {
                    let [r, g, b] = tile_def(t).color;
                    self.halo(at.soft, mid, 46.0, [r, g, b, 50]);
                }
            }
        }
    }
    /// What goes with an arrival besides the person: the ember's streak and glow, the scorch it
    /// leaves, the pod and its shell, the cocoon, dizzy stars.
    fn arrivals(&mut self, at: &Atlas, fx: &Effects) {
        use crate::sim::arrive::Style;
        let hot = if fx.flashes { 1.0 } else { 0.45 };
        for v in &fx.arrivals {
            if v.t < 0.0 {
                continue;
            }
            let feet = (v.feet() * PX).round();
            let land = v.at * PX;
            let l = v.t - v.fall;
            let [r, gr, b] = v.color;
            match v.style {
                Style::Hero | Style::Guest => {
                    if l < 0.0 {
                        // A streak back up the way it came, widest and brightest at the figure.
                        // The streak starts above the head so the figure stays readable.
                        let c = feet - vec2(0.0, 20.0);
                        let len = (c.y - (v.top * PX - 20.0)).clamp(0.0, 80.0);
                        let n = (len / 2.0) as i32;
                        for i in 0..n {
                            let k = i as f32 / n.max(1) as f32;
                            let w = (6.0 * (1.0 - k)).max(1.0).round();
                            let a = ((1.0 - k) * 200.0 * hot) as u8;
                            let y = c.y - i as f32 * 2.0;
                            self.glow.rect(
                                at.white,
                                c.x - w * 0.5,
                                y,
                                w,
                                2.0,
                                Look { color: [r, gr, b, a], ..Default::default() },
                            );
                            if k < 0.6 {
                                let core = [255, 248, 226, (f32::from(a) * 0.8) as u8];
                                self.glow.rect(
                                    at.white,
                                    c.x - 0.5,
                                    y,
                                    1.0,
                                    2.0,
                                    Look { color: core, ..Default::default() },
                                );
                            }
                        }
                        self.halo(at.soft, c, 40.0, [r, gr, b, (90.0 * hot) as u8]);
                    } else {
                        // A flash on impact, then a scorch on the ground that fades.
                        if l < 0.3 {
                            let k = 1.0 - l / 0.3;
                            self.halo(
                                at.soft,
                                land - vec2(0.0, 4.0),
                                40.0 + 60.0 * (1.0 - k),
                                [r, gr, b, (k * 170.0 * hot) as u8],
                            );
                        }
                        // Faint alpha reads as a pale slab once lit, so the scorch ends while dark.
                        let k = 1.0 - l / 0.9;
                        if k > 0.45 {
                            let a = (k * 150.0) as u8;
                            let soot = Look { color: [40, 30, 30, a], ..Default::default() };
                            self.world.rect(at.white, land.x - 9.0, land.y - 1.0, 18.0, 2.0, soot);
                            self.world.rect(at.white, land.x - 5.0, land.y - 2.0, 10.0, 1.0, soot);
                            let ember = Look { glow: k, color: [r, gr, b, a], ..Default::default() };
                            self.world.rect(at.white, land.x - 3.0, land.y - 1.0, 6.0, 1.0, ember);
                        }
                    }
                }
                Style::Pod => {
                    let burst = v.t - v.burst();
                    if burst < 0.0 {
                        // Spins a little as it drops; squashes, bounces, wobbles, cracks.
                        let (mut rot, mut lift, mut sq) = ((v.t * 13.0).sin() * 0.3, 0.0, 1.0);
                        if l >= 0.0 {
                            let bounce = |t: f32, len: f32| {
                                if (0.0..len).contains(&t) {
                                    (t / len * std::f32::consts::PI).sin()
                                } else {
                                    0.0
                                }
                            };
                            lift = bounce(l - 0.05, 0.2) * 5.0;
                            sq = 1.0 - bounce(l, 0.07) * 0.22 - bounce(l - 0.25, 0.06) * 0.1;
                            let shake = ((l - 0.28) / 0.2).clamp(0.0, 1.0);
                            rot = (l * 38.0).sin() * 0.25 * shake * (1.0 - rot.abs() * 0.0);
                            if l < 0.05 {
                                rot *= 0.0;
                            }
                        }
                        let s = at.parts[if l > 0.3 { "egg_crack" } else { "egg" }];
                        let (w, h) = (16.0 * (2.0 - sq), 16.0 * sq);
                        let c = feet - vec2(0.0, h * 0.5 - 0.5 + lift);
                        self.world.rect(
                            s,
                            c.x - w * 0.5,
                            c.y - h * 0.5,
                            w,
                            h,
                            Look { rot, ..Default::default() },
                        );
                    } else if burst < 0.5 {
                        let k = 1.0 - burst / 0.5;
                        let a = (k.min(0.5) * 2.0 * 255.0) as u8;
                        let lo = feet - vec2(0.0, 7.5);
                        self.world.at(
                            at.parts["egg_lo"],
                            lo,
                            Look { color: [255, 255, 255, a], ..Default::default() },
                        );
                        // The cap flies off and tumbles.
                        let hi = lo + vec2(burst * 34.0, -burst * 70.0 + burst * burst * 160.0);
                        self.world.at(
                            at.parts["egg_hi"],
                            hi.round(),
                            Look { rot: burst * 14.0, color: [255, 255, 255, a], ..Default::default() },
                        );
                    }
                    if let Some(s) = arrival::dizzy(v) {
                        self.stars(at.white, feet - vec2(1.0, 24.0), s * 2.0, (1.0 - s / 0.5).min(1.0));
                    }
                }
                Style::Cocoon => {
                    let k = v.t / v.burst().max(DT);
                    if k < 1.0 {
                        let Some(&s) = at.objects[tile::CAGE as usize].first() else { continue };
                        let rot = (v.t * (16.0 + 46.0 * v.t)).sin() * 0.14 * (0.3 + k);
                        let swell = 1.0 + ((k - 0.75) / 0.25).clamp(0.0, 1.0) * 0.22;
                        let (w, h) =
                            (f32::from(s.w) * swell, f32::from(s.h) * (1.0 + (v.t * 28.0).sin() * 0.04));
                        let c = land - vec2(0.0, h * 0.5);
                        self.world.rect(
                            s,
                            c.x - w * 0.5,
                            c.y - h * 0.5,
                            w,
                            h,
                            Look { rot, ..Default::default() },
                        );
                    }
                }
                Style::Hop => {}
            }
        }
    }

    pub(super) fn halo(&mut self, soft: Spr, c: Vec2, size: f32, color: [u8; 4]) {
        self.glow.rect(
            soft,
            c.x - size * 0.5,
            c.y - size * 0.5,
            size,
            size,
            Look { color, ..Default::default() },
        );
    }
    fn frame(&mut self, white: Spr, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        let (px, py) = (x as f32 * PX, y as f32 * PX);
        let (pw, ph) = (w as f32 * PX, h as f32 * PX);
        let l = Look { color: c, ..Default::default() };
        self.glow.rect(white, px, py, pw, 1.0, l);
        self.glow.rect(white, px, py + ph - 1.0, pw, 1.0, l);
        self.glow.rect(white, px, py + 1.0, 1.0, ph - 2.0, l);
        self.glow.rect(white, px + pw - 1.0, py + 1.0, 1.0, ph - 2.0, l);
    }

    #[allow(clippy::too_many_arguments)]
    fn marks(&mut self, g: &Game, at: &Atlas, x0: i32, y0: i32, nx: i32, ny: i32, ov: &Overlay, time: f32) {
        let pulse = (90.0 + 50.0 * (time * 4.0).sin()) as u8;
        for ((x, y), m) in &g.marks {
            if *x < x0 || *y < y0 || *x > x0 + nx || *y > y0 + ny {
                continue;
            }
            match m.mark {
                // What the Kin plan themselves is only hinted at, so that it is not taken for the
                // player's own.
                Mark::Dig if g.own_plan((*x, *y)) => {
                    let l = Look { color: [150, 170, 190, pulse / 2], ..Default::default() };
                    let (px, py) = (*x as f32 * PX, *y as f32 * PX);
                    self.glow.rect(at.white, px + PX / 2.0 - 1.0, py + PX / 2.0 - 1.0, 2.0, 2.0, l);
                }
                Mark::Dig => self.frame(at.white, *x, *y, 1, 1, [255, 190, 90, pulse]),
                Mark::Build(i) => {
                    self.ghost(at, *x, *y, item_def(i).tile.unwrap_or(0), [120, 200, 255, pulse]);
                }
            }
        }
        if let Some((x, y, t, ok)) = ov.ghost {
            self.ghost(at, x, y, t, if ok { [190, 255, 190, 150] } else { [255, 90, 80, 110] });
        }
        for r in ov.rooms.pick(g) {
            if r.max.0 < x0 || r.max.1 < y0 || r.min.0 > x0 + nx || r.min.1 > y0 + ny {
                continue;
            }
            let c = r.kind.color();
            let fill = Look { color: [c[0], c[1], c[2], 26], ..Default::default() };
            let l = Look { color: [c[0], c[1], c[2], 200], ..Default::default() };
            for &(x, y) in &r.tiles {
                let (px, py) = (x as f32 * PX, y as f32 * PX);
                self.glow.rect(at.white, px, py, PX, PX, fill);
                // A line on each edge that borders something outside the room.
                if !r.has((x, y - 1)) {
                    self.glow.rect(at.white, px, py, PX, 1.0, l);
                }
                if !r.has((x, y + 1)) {
                    self.glow.rect(at.white, px, py + PX - 1.0, PX, 1.0, l);
                }
                if !r.has((x - 1, y)) {
                    self.glow.rect(at.white, px, py, 1.0, PX, l);
                }
                if !r.has((x + 1, y)) {
                    self.glow.rect(at.white, px + PX - 1.0, py, 1.0, PX, l);
                }
            }
        }
        if let Some((a, b)) = ov.drag {
            let (x, y) = (a.0.min(b.0), a.1.min(b.1));
            self.frame(at.white, x, y, (a.0 - b.0).abs() + 1, (a.1 - b.1).abs() + 1, [255, 240, 200, 220]);
        }
    }
    fn ghost(&mut self, at: &Atlas, x: i32, y: i32, t: TileId, color: [u8; 4]) {
        let l = Look { color, ..Default::default() };
        if let Some(s) = at.objects[t as usize].first() {
            let h = f32::from(s.h);
            let top = if tile_def(t).needs == crate::sim::db::Needs::Above {
                y as f32 * PX
            } else {
                (y + 1) as f32 * PX - h
            };
            self.glow.rect(*s, x as f32 * PX + 8.0 - f32::from(s.w) * 0.5, top, f32::from(s.w), h, l);
        } else {
            self.glow.rect(at.sheets[t as usize].sub(0, 0, 16, 16), x as f32 * PX, y as f32 * PX, PX, PX, l);
            self.frame(at.white, x, y, 1, 1, color);
        }
    }

    fn things(&mut self, g: &Game, at: &Atlas, fx: &Effects, player: Vec2, ov: &Overlay) {
        let time = fx.time;
        for d in &g.drops {
            let s = at.items[d.id as usize];
            let bob = if d.body.ground { (time * 3.0 + d.body.pos.x * 2.0).sin() * 1.2 - 1.5 } else { 0.0 };
            let c = (d.body.shown(ov.between) - vec2(0.0, d.body.h * 0.5)) * PX + vec2(0.0, bob);
            self.world.rect(
                s,
                (c.x - 5.0).round(),
                (c.y - 5.0).round(),
                10.0,
                10.0,
                Look { glow: 0.06, ..Default::default() },
            );
            if matches!(item_def(d.id).kind, ItemKind::Charm(_)) {
                self.halo(at.soft, c, 30.0 + (time * 4.0).sin() * 4.0, [255, 220, 120, 70]);
            }
        }
        // What lies on a Mixing Table floats over it.
        for (p, id) in &g.ext.works.bowls {
            let c = vec2(p.0 as f32 * PX + 8.0, p.1 as f32 * PX - 4.0 + (time * 2.0).sin() * 1.5);
            let look = Look { glow: 0.2, ..Default::default() };
            self.world.rect(at.items[*id as usize], c.x - 5.0, c.y - 5.0, 10.0, 10.0, look);
            self.halo(at.soft, c, 26.0, [150, 220, 255, 60]);
        }
        fx.wakes(&mut self.world, &mut self.glow, at);
        self.below = self.world.0.len();
        self.ropes(g, at, fx, ov.between);
        for k in &g.kin {
            let moving = k.step < k.route.len();
            let pose = fx.visit(k.id).and_then(|v| arrival::pose(v, moving, fx.flashes));
            let feet = k.body.shown(ov.between);
            self.rod_tip = None;
            let _ = self.kin(k, at, fx, g, feet * PX, pose, fx.fig(k.id), None);
            // Another player with a line out.
            if let Some(c) = g.ext.casts.iter().find(|c| c.who == k.id)
                && let Some(l) = fx.life.lines.iter().find(|l| l.0 == k.id)
            {
                self.fishing_line(g, at, c, feet, &l.2);
            }
        }
        // Folk of the other clans: drawn like the Kin, with a sash in their clan's colour.
        for (k, c) in g.ext.clans.people() {
            let feet = k.body.shown(ov.between) * PX;
            let _ = self.kin(k, at, fx, g, feet, None, None, None);
            if !k.asleep {
                self.world.rect(
                    at.white,
                    (feet.x - 3.0).round(),
                    (feet.y - 8.0).round(),
                    6.0,
                    2.0,
                    Look::tint(c),
                );
            }
        }
        self.rites(g, at, fx);
        if g.player.dead <= 0.0 && !ov.hide_player {
            self.rod_tip = None;
            self.player(g, at, fx, player);
            if let Some(c) = g.own_cast() {
                self.fishing_line(g, at, &c, player, &fx.life.hooked);
            }
            self.passes_by(g, at);
        }
        self.big_ones(g, at);
        for m in &g.mobs {
            if m.hidden() {
                continue;
            }
            let d = m.def();
            let rate = if d.boss { 5.0 } else { 7.0 };
            let f = ((m.t * rate) as usize) % 4;
            // Under the rock it shows only as dust.
            let c = m.body.center();
            if d.ai == Ai::Burrow && m.phase == 0 && g.world.opaque(c.x.floor() as i32, c.y.floor() as i32) {
                continue;
            }
            if d.ai == Ai::Tether {
                self.threads(g, at, m, ov.between, time);
            }
            let still = Some(&at.rests[m.kind as usize]).filter(|r| m.phase == 0 && !r.is_empty());
            let sleeps = still.is_some() && d.ai == Ai::Giant;
            let breath = super::beasts::breath(m.t);
            let coat = at.coats[m.kind as usize].as_ref().and_then(|c| {
                let snowland = g.world.climate_at(m.body.pos.x as i32) == 1;
                let year = !g.ext.year.still || snowland;
                super::season::wears(m.id, &g.world.now, snowland)
                    .checked_sub(1)
                    .filter(|_| year)
                    .map(|k| c[k])
            });
            let s = match still {
                Some(r) if sleeps => r[(breath.0 * (r.len() - 1) as f32).round() as usize],
                Some(r) => r[f],
                None => coat.unwrap_or(at.mobs[m.kind as usize])[f],
            };
            let feet = m.body.shown(ov.between) * PX;
            let wind = if d.boss && m.phase == 1 { ((time * 50.0).sin() * 1.5).round() } else { 0.0 };
            let look = Look {
                flip: m.facing < 0,
                white: if m.hurt > 0.06 { if fx.flashes { 0.85 } else { 0.4 } } else { 0.0 },
                glow: if m.burn > 0.0 { 0.35 } else { 0.0 },
                ..Default::default()
            };
            let p = vec2(feet.x + wind, feet.y - f32::from(s.h) * 0.5 + 1.0).round();
            // A blow squashes it flat and wide for an instant, feet on the ground.
            let hit = (m.hurt / 0.18).clamp(0.0, 1.0);
            // life: small reactions (beasts.rs).
            let b = fx.beast(m.id);
            let (w, hh) =
                (f32::from(s.w) * (1.0 + 0.2 * hit) * b.w, f32::from(s.h) * (1.0 - 0.16 * hit) * b.h);
            let bottom = p.y + f32::from(s.h) * 0.5 - b.lift;
            self.beast_marks(at, vec2(p.x, bottom - hh), b, time, m.id);
            self.world.rect(s, (p.x - w * 0.5).round(), (bottom - hh).round(), w.round(), hh.round(), look);
            if sleeps {
                self.puffs(at, vec2(p.x + 25.0 * f32::from(m.facing), bottom - 7.0), m.facing, breath.1);
            }
            if d.light != [0.0; 3] {
                let c = d.light.map(|v| (v * 255.0).min(255.0) as u8);
                self.halo(at.soft, p, 40.0 + d.w * 20.0, [c[0], c[1], c[2], 60]);
            }
            let max = g.mob_max(m);
            if m.hp < max && !d.boss {
                let w = (d.w * 14.0).max(12.0);
                let y = p.y - f32::from(s.h) * 0.5 - 4.0;
                self.world.rect(
                    at.white,
                    (p.x - w * 0.5).round(),
                    y,
                    w,
                    2.0,
                    Look { glow: 0.2, ..Look::tint([40, 24, 44]) },
                );
                let fill = (w * m.hp / max).ceil();
                self.world.rect(
                    at.white,
                    (p.x - w * 0.5).round(),
                    y,
                    fill,
                    2.0,
                    Look { glow: 0.7, ..Look::tint([240, 96, 84]) },
                );
            }
        }
        for s in &g.shots {
            let c = (s.pos - s.vel * DT * (1.0 - ov.between)) * PX;
            match s.kind {
                ShotKind::Arrow { burn } => {
                    let rot = s.vel.to_angle() + std::f32::consts::FRAC_PI_4;
                    let i = at.items[crate::sim::db::item::ARROW as usize];
                    self.world.rect(
                        i,
                        c.x - 6.0,
                        c.y - 6.0,
                        12.0,
                        12.0,
                        Look { rot, glow: if burn { 0.8 } else { 0.1 }, ..Default::default() },
                    );
                }
                ShotKind::Pot(p) => {
                    let i = at.items[crate::sim::db::item::THUNDERPOT as usize + p as usize];
                    self.world.rect(
                        i,
                        c.x - 5.0,
                        c.y - 5.0,
                        10.0,
                        10.0,
                        Look { rot: time * 12.0, ..Default::default() },
                    );
                }
                ShotKind::Spit | ShotKind::Note => {
                    let col = if s.kind == ShotKind::Spit { [255, 176, 110] } else { [170, 220, 255] };
                    self.world.rect(
                        at.white,
                        c.x - 2.0,
                        c.y - 2.0,
                        4.0,
                        4.0,
                        Look { rot: time * 6.0, glow: 1.0, ..Look::tint(col) },
                    );
                    self.halo(at.soft, c, 22.0, [col[0], col[1], col[2], 120]);
                }
                ShotKind::Chatter => self.halo(at.soft, c, 26.0, [255, 210, 120, 130]),
            }
        }
    }

    /// Steam over every vent that is blowing, up as far as it lifts and burns.
    fn steam(&mut self, g: &Game, at: &Atlas, (x0, y0, nx, ny): (i32, i32, i32, i32), time: f32) {
        let w = &g.world;
        for y in y0..y0 + ny + 5 {
            for x in x0..x0 + nx {
                if w.get(x, y) != tile::VENT || !w.blowing(x, y, g.tick) {
                    continue;
                }
                let high = (1..=5).take_while(|d| !w.solid(x, y - d)).count() as f32 * PX;
                for k in 0..14 {
                    let seed = hash2(x * 31 + k, y);
                    let up = (time * 2.2 + (seed % 100) as f32 * 0.01).fract();
                    let sway = ((seed >> 8) % 100) as f32 * 0.01 - 0.5;
                    let size = (2.0 + up * 6.0).round();
                    let p = vec2(
                        x as f32 * PX + 8.0 + sway * (4.0 + up * 14.0),
                        (y + 1) as f32 * PX - 6.0 - up * high,
                    );
                    let a = ((1.0 - up) * 150.0) as u8;
                    let look = Look { color: [240, 226, 218, a], glow: 0.18, ..Default::default() };
                    self.world.rect(at.white, (p.x - size * 0.5).round(), p.y.round(), size, size, look);
                }
            }
        }
    }

    /// The thread a Tetherling hangs by, and the one it has thrown.
    fn threads(&mut self, g: &Game, at: &Atlas, m: &Mob, between: f32, time: f32) {
        let feet = m.body.shown(between);
        let c = feet - vec2(0.0, m.body.h * 0.5);
        let x = c.x.floor() as i32;
        let head = (feet.y - m.body.h).floor() as i32;
        let look = Look::tint([206, 190, 222]);
        if let Some(up) = (0..9).find(|d| g.world.solid(x, head - d)) {
            let top = (head - up + 1) as f32 * PX;
            let h = (c.y * PX - top).max(0.0);
            self.world.rect(at.white, (c.x * PX).round(), top, 1.0, h, look);
        }
        let caught = g.nearest_person(c, 11.0).filter(|_| m.phase == 1);
        if let Some((p, _)) = caught {
            let (a, b) = (c * PX, p * PX);
            let n = (a.distance(b) / 1.5) as i32;
            for k in 0..=n {
                let u = k as f32 / n.max(1) as f32;
                let q = a.lerp(b, u) + vec2((u * 14.0 + time * 30.0).sin() * 1.2 * (1.0 - u), 0.0);
                self.world.rect(at.white, q.x.round(), q.y.round(), 1.0, 1.0, look);
            }
        }
    }

    /// The one you steer is drawn as who they are: a Kin like the rest, with the Lantern at the hip.
    fn player(&mut self, g: &Game, at: &Atlas, fx: &Effects, pos: Vec2) {
        use crate::sim::kin::Task;
        let time = fx.time;
        let p = &g.player;
        let Some(me) = &g.ext.me else { return };
        let moving = p.body.vel.x.abs() > 0.5 || !p.body.ground;
        let pose = fx.visit(me.id).and_then(|v| arrival::pose(v, moving, fx.flashes));
        let mut k = me.clone();
        k.body = p.body.clone();
        k.facing = p.facing;
        k.walk = p.walk;
        k.climbing = p.climbing;
        k.swing = p.swing;
        k.asleep = false;
        k.downed = 0.0;
        k.muted = 0.0;
        k.follow = false;
        k.hurt = if p.invuln > 0.0 && (time * 24.0).sin() > 0.3 { 0.5 } else { 0.0 };
        let running = p.body.ground && p.body.vel.x.abs() > 0.8;
        k.route = if running { vec![(0, 0)] } else { vec![] };
        k.step = 0;
        let held = p.held().map(|s| s.id);
        let hold = held.map_or(Hold::Other, art::hold);
        let tool = matches!(hold, Hold::Pick | Hold::Shovel | Hold::Axe | Hold::Hammer);
        k.gear.tool = if tool || hold == Hold::Other { held } else { None };
        k.gear.weapon = if tool || hold == Hold::Other { None } else { held };
        let at_tile = (p.aim.x.floor() as i32, p.aim.y.floor() as i32);
        k.task = match hold {
            Hold::Pick | Hold::Shovel => g.dig_target(p.aim).map_or(Task::Idle, Task::Dig),
            Hold::Axe => g.dig_target(p.aim).map_or(Task::Idle, Task::Chop),
            Hold::Hammer if p.swing > 0.0 => Task::Build(at_tile),
            _ => Task::Idle,
        };
        k.carry.clear();
        let turning = hold == Hold::Auger && p.swing > 0.0;
        let bore = if turning { g.bore_at(p.aim) } else { None };
        let bore = bore.map(|((x, y), deep)| (vec2(x as f32 + 0.5, y as f32) * PX, deep));
        let steer = Steer { held, aim: p.aim, bore };
        let hips = self.kin(&k, at, fx, g, pos * PX, pose, fx.fig(me.id), Some(steer));
        // Mid-air or not yet here, the Lantern is lost in the glow.
        if pose.is_some_and(|p| p.hidden || p.lift > 0.5) {
            return;
        }
        // The Lantern: a warm light at the hip that marks who you are steering.
        let dir = f32::from(p.facing);
        let sway = (p.walk * std::f32::consts::PI).sin() * 1.2;
        let l = (pos * PX + vec2(-4.0 * dir + sway * dir, -6.0 + hips)).round();
        self.world.rect(at.white, l.x - 1.0, l.y - 4.0, 3.0, 1.0, Look::tint([70, 50, 40]));
        self.world.rect(
            at.white,
            l.x - 1.5,
            l.y - 3.0,
            4.0,
            4.0,
            Look { glow: 0.9, ..Look::tint([255, 214, 120]) },
        );
        let beat = 0.5 + 0.5 * (time * 3.0).sin();
        self.halo(at.soft, l + vec2(0.5, -1.0), 18.0 + beat * 4.0, [255, 200, 110, 90]);
        self.halo(at.soft, pos * PX - vec2(0.0, 8.0), 46.0, [255, 200, 120, 22]);
        if p.home_t > 0.0 {
            self.halo(
                at.soft,
                pos * PX - vec2(0.0, 8.0),
                60.0 + p.home_t * 120.0,
                [255, 214, 130, (p.home_t * 160.0) as u8],
            );
        }
    }

    /// Lens glint and a soft beam from a hat lamp at `at_px`, pointing `ang` in mirrored space.
    fn headlamp(&mut self, at: &Atlas, lamp: Vec2, ang: f32, dir: f32, dark: f32, strength: f32) {
        if dark <= 0.02 {
            return;
        }
        self.halo(at.soft, lamp, 12.0, [255, 236, 190, (dark * 150.0 * strength) as u8]);
        let a = if dir < 0.0 { std::f32::consts::PI - ang } else { ang };
        let (len, wide) = (64.0 * strength, 34.0 * strength);
        let c = lamp + Vec2::from_angle(a) * (len * 0.5 - 1.0);
        self.glow.rect(
            at.beam,
            c.x - len * 0.5,
            c.y - wide * 0.5,
            len,
            wide,
            Look { rot: a, color: [255, 232, 180, (dark * 46.0 * strength) as u8], ..Default::default() },
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn kin(
        &mut self,
        k: &Kin,
        at: &Atlas,
        fx: &Effects,
        g: &Game,
        feet: Vec2,
        arriving: Option<Pose>,
        fig: Option<&Fig>,
        steer: Option<Steer>,
    ) -> f32 {
        use crate::sim::db::item::{
            BREAD, HAMMER_COPPER, HAMMER_SILVER, SPEAR_COPPER, SPEAR_FLINT, SPEAR_STEEL,
        };
        if arriving.is_some_and(|p| p.hidden) {
            return 0.0;
        }
        let time = fx.time;
        let part = |n: &str| at.parts[n];
        let ph = k.walk * std::f32::consts::TAU * 0.5;
        let moving = k.step < k.route.len();
        let down = k.downed > 0.0;
        let resting = k.task == Task::Rest;
        let tier = g.best_tier.min(6) as usize;
        let target = match k.task {
            Task::Dig(p) | Task::Build(p) | Task::Chop(p) | Task::Gather(p) | Task::Plant(p) => Some(p),
            _ => None,
        };
        // The blow under way: a watched person keeps their rhythm, anyone else goes by the swing.
        let rate = if steer.is_some() { 5.5 } else { 5.0 };
        let crafting = matches!(
            k.task,
            Task::Dig(_) | Task::Build(_) | Task::Chop(_) | Task::Gather(_) | Task::Plant(_) | Task::Cook(_)
        );
        // A Kin's blow plays out only while they still do what it was for: one done with a block
        // walks off with the pick at rest, not finishing a swing with a club.
        let blow = fig
            .map_or_else(|| Blow::from_swing(k.swing, rate), Fig::blow)
            .filter(|_| steer.is_some() || fig.is_none_or(|f| f.fight != crafting));
        let work = blow.is_some_and(|b| b.t < 1.0) || k.swing > 0.0;
        let fighting = work && !crafting;
        let ctx = Ctx {
            time,
            id: k.id,
            moving: moving || k.body.vel.x.abs() > 0.5,
            ground: if steer.is_some() { k.body.ground } else { anim::kin_ground(&k.body) },
            wet: k.body.wet,
            climbing: k.climbing,
            vel: k.body.vel,
            walk: ph,
            task: k.task,
            asleep: k.asleep,
            downed: down,
            striking: work,
            load: k.carry.first().map(|s| s.id),
        };
        let act = fx.live(anim::act(fig, &ctx), &ctx);
        if act.pose.is_some_and(|p| p.hidden) {
            return 0.0;
        }
        if k.asleep {
            let (x, y) = k.tile();
            self.sleeper(at, k, &act, feet, g.world.get(x, y) == tile::BED, time);
            return 0.0;
        }
        if down {
            self.fallen(at, k, &act.more, feet, time);
            // A red pulse over them, not so strong that it takes their colours away.
            let a = (64.0 + 44.0 * (time * 6.0).sin()) as u8;
            self.halo(at.soft, feet - vec2(0.0, 18.0), 40.0, [255, 90, 80, a]);
            return 0.0;
        }
        let life = act.more;
        let who = Outfit::of(k, life.worn);
        let (hair, skin, shirt, accent) = (who.hair, who.skin, who.shirt, who.accent);
        let grey = if k.muted > 0.0 { 0.65 } else { super::ailing::faded(&life) };
        let t = |c: [u8; 3]| mix(c, [120, 120, 134], grey);
        let m = if moving { life.gait } else { 0.0 };
        let shape = arriving.or(act.pose).unwrap_or_default();
        let bend = |plain: f32, to: f32| plain + (to - plain) * shape.limbs;
        let mut dir = f32::from(act.face_to.unwrap_or(k.facing));
        if act.turn {
            dir = -dir;
        }
        let bob = if resting {
            (time * 1.2 + k.id as f32).sin() * 0.4
        } else {
            (time * 2.0 + k.id as f32).sin() * 0.5
        };
        let up = bob + (ph * 2.0).sin().abs() * m * 1.2 - shape.sink;
        // Arriving, the upper body may lean forward of the hips.
        let lean_px = vec2(shape.lean, 0.0);
        let is = |id: Option<ItemId>, want: &[Hold]| id.filter(|i| want.contains(&art::hold(*i)));
        let weapon = k.gear.weapon.or(if k.role == Role::Guard {
            Some(
                [SPEAR_FLINT, SPEAR_FLINT, SPEAR_COPPER, SPEAR_COPPER, SPEAR_STEEL, SPEAR_STEEL, SPEAR_STEEL]
                    [tier],
            )
        } else {
            None
        });
        let tap = act.tap;
        let in_hand: Option<ItemId> = if life.busy || arriving.is_some_and(|p| p.limbs > 0.5) {
            None
        } else if let Some(s) = steer {
            s.held
        } else if let Some(c) = g.ext.casts.iter().find(|c| c.who == k.id) {
            Some(c.rod)
        } else if tap.is_some() {
            Some(if tier >= 3 { HAMMER_SILVER } else { HAMMER_COPPER })
        } else if fighting {
            weapon
        } else if work || target.is_some() {
            match k.task {
                Task::Dig(_) => is(k.gear.tool, &[Hold::Pick, Hold::Shovel]),
                Task::Chop(_) => is(k.gear.tool, &[Hold::Axe]),
                Task::Build(_) => Some(if tier >= 3 { HAMMER_SILVER } else { HAMMER_COPPER }),
                Task::Gather(_) | Task::Plant(_) => is(k.gear.tool, &[Hold::Shovel]),
                _ => None,
            }
        } else if k.role == Role::Guard || k.gear.weapon.is_some() && k.gear.tool.is_none() {
            weapon
        } else {
            k.gear.tool
        };
        let hold = in_hand.map_or(Hold::Other, art::hold);
        // Where the work is, in the rig's mirrored space.
        let c = k.body.center();
        let toward = |p: Vec2| {
            let d = p - (c - vec2(0.0, 0.3));
            d.y.atan2(d.x * dir).clamp(-1.4, 1.4)
        };
        let aim = match steer {
            Some(s) if (s.aim - c).length() > 0.3 => toward(s.aim),
            _ => target.map_or(0.35, |p| toward(vec2(p.0 as f32 + 0.5, p.1 as f32 + 0.5))),
        };
        let fist = in_hand.is_none()
            && (steer.is_some() || fighting || matches!(k.task, Task::Dig(_) | Task::Chop(_)));
        let strike = match tap {
            Some((hh, b)) => anim::strike(hh, false, b, 0.5),
            None => blow.and_then(|b| anim::strike(hold, fist, b, aim)),
        };
        let (carry_arm, carry_dir, carry_reach) = carry(hold, aim, m * ph.sin());
        let plain_arm = if k.climbing {
            -2.5 + ph.sin() * 0.5
        } else if in_hand.is_some() {
            carry_arm
        } else {
            -ph.sin() * m * 0.8 - 0.15
        };
        let mut arm = bend(plain_arm, shape.arms[1]);
        let mut back =
            bend(if k.climbing { -2.5 - ph.sin() * 0.5 } else { ph.sin() * m * 0.8 + 0.1 }, shape.arms[0]);
        if let Some((a, w)) = act.arms {
            back += (a[0] - back) * w;
            arm += (a[1] - arm) * w;
        }
        // The tool keeps its grip on the hand however the arm moves.
        let (mut tool_dir, mut extra) = (carry_dir + (arm - carry_arm), carry_reach);
        let (mut lean, mut lunge) = (0.0, 0.0);
        if let Some(s) = strike {
            let o = s.on;
            let to = |a: f32, b: f32| a + (b - a) * o;
            if s.fist {
                if s.swap {
                    (back, arm) = (to(back, s.arm), to(arm, anim::GUARD));
                } else {
                    (arm, back) = (to(arm, s.arm), to(back, anim::GUARD));
                }
            } else {
                (arm, tool_dir, extra) = (to(arm, s.arm), to(tool_dir, s.dir), to(extra, s.reach));
            }
            lean = dir * s.lean * o;
            lunge = s.lunge * o;
        } else if steer.is_some() && k.body.ground && k.body.vel.x.abs() > 4.0 {
            // Leaning into a run.
            lean = dir * 0.07;
        }
        let boring = steer
            .and_then(|s| s.bore)
            .map(|(top, deep)| super::season::Boring::new(top, feet, dir, deep, time));
        if let Some(b) = &boring {
            (back, arm, lean, lunge) = (b.back, b.arm, dir * b.lean, b.lunge);
        }
        // A blow that glanced off: the hand stings.
        let sting = if steer.is_some() { fx.time - fx.glanced } else { 9.0 };
        if sting < 0.3 {
            let k = 1.0 - sting / 0.3;
            arm += (sting * 60.0).sin() * 0.14 * k;
            if fist {
                back += (sting * 60.0).sin() * 0.1 * k;
            }
        }
        let face = if sting < 0.2 { Face::Shut } else { act.face };
        let lean_px = lean_px + vec2(lunge, 0.0);
        // A flip turns round the middle of the body, not the feet.
        let mid = vec2(0.0, -8.0);
        let spun = mid - Vec2::from_angle(dir * shape.spin).rotate(mid);
        let flash = if fx.flashes { 0.7f32 } else { 0.35 };
        let mut r = Rig {
            out: &mut self.world,
            feet: feet + vec2(life.slide * dir + act.jitter, -shape.lift) + spun,
            dir,
            tilt: lean + dir * (shape.tilt + shape.spin),
            white: if k.hurt > 0.1 { flash } else { 0.0 }.max(shape.white),
            glow: 0.0,
            squash: shape.squash * life.tall,
            alpha: 255,
            wide: 1.0 + life.girth,
            bend: shape.bend,
            hips: vec2(0.0, HIPS + shape.sink),
        };
        let nod = shape.nod;
        let role = k.role;
        let legs = who.legs;
        let pack = vec2(-3.6, -8.6 - up) + lean_px;
        match role {
            Role::Digger => r.part(part("k_pack"), pack, 0.0, t([255; 3])),
            Role::Grower => r.part(part("k_basket"), pack + vec2(-0.6, 0.0), 0.0, t([255; 3])),
            Role::Guard => r.part(part("k_shield"), pack + vec2(-0.4, 0.4), 0.0, t([255; 3])),
            _ => r.part(part("k_roll"), pack + vec2(0.4, -1.0), 0.0, t([255; 3])),
        }
        // Arms raised lift the shoulders too, so hands get above the hat.
        let shrug = |a: f32| vec2(0.0, -3.0 * (-a.cos()).max(0.0).powi(2));
        // Seen from the front the arms hang at both sides, and the beard lies over them.
        let (left, right) = if life.us { (-3.6, 3.6) } else { (0.8, -0.2) };
        // Arms round oneself are drawn across the body.
        let [far, near] = life.fold.map_or([None; 2], super::ailing::Fold::arms);
        let ride = lean_px - vec2(0.0, up);
        let joint = |x: f32, a: f32, held: Option<(Vec2, f32)>| {
            held.map_or((vec2(x, -10.4) + ride + shrug(a), a), |(p, a)| (p + ride, a))
        };
        let (back_shoulder, back) = joint(left, back, far);
        let (shoulder, arm) = joint(right, arm, near);
        let dim = |c: [u8; 3]| t(mix(c, [40, 30, 60], 0.35));
        // A jab with the back fist comes round in front of the body.
        let back_front = strike.is_some_and(|s| s.swap) || far.is_some();
        // The sleeves of a coat go over the hands' work.
        let sleeve = |r: &mut Rig, joint: Vec2, a: f32, far: bool| {
            let c = |v| if far { dim(v) } else { t(v) };
            if let Some(coat) = who.coat {
                r.limb(part("k_arm"), joint, 5.0, a, c(skin));
                r.limb(part("w_mitt"), joint, 5.0, a, c(accent));
                r.limb(part("w_sleeve"), joint, 5.0, a, c(coat));
                r.limb(part("w_cuff"), joint, 5.0, a, c([255; 3]));
            } else {
                r.limb(part("k_sleeve"), joint, 5.0, a, c(shirt));
                r.limb(part("k_arm"), joint, 5.0, a, c(skin));
            }
        };
        if !back_front {
            sleeve(&mut r, back_shoulder, back, true);
        }
        // Legs stand where they stand, however far the rest of them is bent.
        r.bend = 0.0;
        let strides =
            [(-1.6, -ph.sin() * m * 0.8, 0.75, shape.legs[0]), (1.6, ph.sin() * m * 0.8, 1.0, shape.legs[1])];
        for (x, a, c, to) in strides {
            let shade = |v: [u8; 3]| t(mix([30, 24, 50], v, c));
            let (hip, a) = (vec2(x, HIPS + shape.sink), bend(a, to));
            r.limb(part("k_leg"), hip, 6.0, a, shade(legs));
            r.limb(part("k_boot"), hip, 6.0, a, shade([255; 3]));
            if let Some((Cause::Wound, sev)) = life.ail
                && x > 0.0
            {
                super::ailing::dressing(&mut r, at, hip, a, sev);
            }
        }
        r.bend = shape.bend;
        let torso = vec2(0.0, -7.2 - up) + lean_px;
        r.wide_part(part("k_shirt"), torso, t(shirt));
        match role {
            Role::Digger | Role::Grower => r.wide_part(part("k_overalls"), torso, t(legs)),
            Role::Guard => r.wide_part(part("k_brig"), torso, t([255; 3])),
            Role::Builder => {
                r.part(part("k_belt"), torso, 0.0, t([255; 3]));
                r.part(part("k_apron"), torso, 0.0, t([255; 3]));
                if hold != Hold::Hammer {
                    r.part(part("k_hammer"), torso, 0.0, t([255; 3]));
                }
            }
            Role::Helper => r.part(part("k_belt"), torso, 0.0, t([255; 3])),
        }
        if let Some((n, c)) = who.garb {
            r.wide_part(part(n), torso, t(c));
        }
        if let Some(coat) = who.coat {
            // Sitting or kneeling, the hem is tucked under.
            let low = shape.sink > 2.2;
            r.wide_part(part(if low { "w_coat_sit" } else { "w_coat" }), torso, t(coat));
            r.wide_part(part(if low { "w_trim_sit" } else { "w_trim" }), torso, t([255; 3]));
        }
        if who.scarf {
            r.part(part("k_scarf"), torso, 0.0, t(accent));
        }
        if life.us {
            sleeve(&mut r, shoulder, arm, false);
        }
        let head = vec2(0.8, -15.2 - (up + shape.sink) * 1.3 + shape.sink) + lean_px * 1.2;
        // life: an illness shows in the cheeks before anyone reads about it.
        let skin = mix(skin, life.tint.0, life.tint.1);
        // Looking back over the shoulder turns the head alone.
        let turned = if life.over { -1.0 } else { 1.0 };
        r.dir *= turned;
        if life.us {
            r.part(part("k_us"), head, nod, t(skin));
            r.part(part("k_us_hair"), head, nod, t(hair));
            if who.beard.is_some() {
                r.part(part("k_us_beard"), head, nod, t(hair));
            }
        } else {
            r.part(part(who.head), head, nod, t(skin));
            r.part(part("k_hair"), head, nod, t(hair));
            if let Some(b) = who.beard {
                r.part(part(b), head, nod, t(hair));
            }
        }
        match face {
            _ if life.us => {
                let (eyes, brows, mouth) = match face {
                    Face::Open => ("k_us_open", "k_us_brow", "k_us_lip"),
                    Face::Shut => ("k_us_shut", "k_us_brow", "k_us_lip"),
                    Face::Wide => ("k_us_big", "k_us_brow_up", "k_us_jaw"),
                    Face::Big => ("k_us_big", "k_us_brow_up", "k_us_oh"),
                    Face::Cross => ("k_us_open", "k_us_brow_x", "k_us_frown"),
                    Face::Sad => ("k_us_down", "k_us_brow_in", "k_us_frown"),
                    Face::Pain => ("k_us_pinch", "k_us_brow_in", "k_us_jaw"),
                    Face::Grin => ("k_us_glad", "k_us_brow_up", "k_us_teeth"),
                };
                r.part(part(eyes), head, nod, [255; 3]);
                r.part(part(brows), head, nod, t(hair));
                r.part(part(mouth), head, nod, [255; 3]);
            }
            Face::Open => {}
            Face::Shut => r.part(part("k_shut"), head, nod, t(skin)),
            Face::Wide => r.part(part("k_wide"), head, nod, t(skin)),
            Face::Big => r.part(part("k_big"), head, nod, [255; 3]),
            Face::Cross => r.part(part("k_cross"), head, nod, [255; 3]),
            Face::Sad => r.part(part("k_sad"), head, nod, t(skin)),
            Face::Pain => r.part(part("k_pain"), head, nod, t(skin)),
            Face::Grin => r.part(part("k_grin"), head, nod, t(skin)),
        }
        if life.talk {
            r.part(part(if life.us { "k_us_oh" } else { "k_wide" }), head, nod, t(skin));
        }
        if !life.no_hat {
            // From the front it sits a little higher, so that the eyes are clear of the brim.
            let head = head - vec2(0.0, if life.us { 2.0 } else { 0.0 });
            r.part(part(who.hat.0), head, nod, t(who.hat.1));
            if who.hat.0 == "w_cap" {
                r.part(part("w_flaps"), head, nod, t([255; 3]));
            }
            let lamp = part(if life.us { "k_us_lamp" } else { "k_lamp" });
            r.part(lamp, head, nod, if life.dark { [96, 92, 104] } else { [255; 3] });
        }
        r.dir *= turned;
        if let Some(s) = life.tears {
            super::acts::tears(&mut r, at, head, s);
        }
        // A load on the shoulder, sticking out behind the head.
        if let Some((it, false)) = act.load {
            r.icon(at.items[it as usize], vec2(-4.8, -12.6 - up) + lean_px, 9.0);
        }
        let lamp = r.world(head + vec2(5.6, -4.0));
        let crown = r.world(head + vec2(-0.6, -8.0));
        let brow = r.world(head + vec2(3.4, -1.0));
        let mouth = r.world(head + vec2(5.0, 3.0));
        if life.dozing {
            // Little z's drifting up, each a bit bigger than the last.
            for i in 0..2 {
                let z = (time * 0.6 + k.id as f32 * 0.3 + i as f32 * 0.5).fract();
                let p = (feet + vec2(4.0 + z * 6.0, -10.0 - z * 14.0)).round();
                let a = (255.0 * (1.0 - z) * (z * 5.0).min(1.0)) as u8;
                letter_z(r.out, at.white, p, if z > 0.5 { 4.0 } else { 3.0 }, [200, 210, 255, a]);
            }
        }
        if back_front {
            sleeve(&mut r, back_shoulder, back, true);
        }
        let hand = shoulder + Vec2::from_angle(arm).rotate(vec2(0.0, 6.4));
        let mut tip = hand;
        if let Some(b) = &boring {
            b.draw(r.out, at, dir);
        } else if let Some(id) = in_hand
            && !k.climbing
        {
            let own = if life.sword { Some(part("k_sword")) } else { at.held[id as usize] };
            match own {
                _ if hold == Hold::Rod => {
                    let crank = if life.rod.out && life.rod.bend > 0.3 { time * 17.0 } else { 0.6 };
                    let tip = super::angling::rod(&mut r, at, hand, tool_dir, life.rod, (id, crank));
                    if !life.rod.out {
                        let swing = (time * 2.1).sin() * 0.1 + ph.sin() * m * 0.25 + k.body.vel.x * 0.04;
                        super::angling::dangle(r.out, at, tip, swing);
                    }
                    self.rod_tip = Some(tip);
                }
                Some(s) => {
                    let base = if hold == Hold::Bow { 0.0 } else { f32::from(s.h) * 0.5 - 5.0 };
                    let squash = strike.map_or(1.0, |s| s.squash);
                    r.held_squashed(s, hand, tool_dir, base + extra, squash);
                    tip = hand + Vec2::from_angle(tool_dir) * (base + extra + f32::from(s.h) * 0.5 - 2.0);
                    if let Some((d0, e0, k)) = strike.and_then(|s| s.smear).filter(|_| !life.sword) {
                        // The arc the head just swept, as a streak of pale pixels.
                        let len = base + f32::from(s.h) * 0.5 - 2.0;
                        let tip = |d: f32, e: f32| {
                            shoulder
                                + Vec2::from_angle(d - FRAC_PI_2).rotate(vec2(0.0, 6.4))
                                + Vec2::from_angle(d) * (len + e)
                        };
                        smear(
                            &mut r,
                            at.white,
                            (d0, e0),
                            (tool_dir, extra),
                            tip,
                            k * if fx.flashes { 1.0 } else { 0.6 },
                        );
                        let p = r.world(tip(tool_dir, extra - 2.5));
                        spark(r.out, at.white, p, k, fx.flashes);
                    }
                }
                None => r.tool(at.items[id as usize], hand, arm + FRAC_PI_2, 4.6),
            }
        }
        if let Some((d0, _, k)) = strike.filter(|s| s.fist).and_then(|s| s.smear) {
            // Speed streak behind the fist.
            let (to, joint) =
                if strike.is_some_and(|s| s.swap) { (back, back_shoulder) } else { (arm, shoulder) };
            let fist = |a: f32, _: f32| joint + Vec2::from_angle(a).rotate(vec2(0.0, 6.4));
            let from = d0 - FRAC_PI_2 + (to - (d0 - FRAC_PI_2)) * 0.55;
            smear(&mut r, at.white, (from, 0.0), (to, 0.0), fist, k * if fx.flashes { 0.7 } else { 0.4 });
            let p = r.world(joint + Vec2::from_angle(to).rotate(vec2(0.0, 8.4)));
            spark(r.out, at.white, p, k, fx.flashes);
        }
        let props = super::acts::Hands {
            hand,
            back: back_shoulder + Vec2::from_angle(back).rotate(vec2(0.0, 6.4)),
            head,
            arm,
            time,
            hat: who.hat,
            float: matches!(life.prop, super::acts::Prop::Rod(_))
                .then(|| crate::sim::fishing::floats(&g.world, feet / PX, f32::from(k.facing)))
                .flatten()
                .map(|p| p * PX),
            tip: self.rod_tip,
        };
        if fx.life.filmed {
            let (feet, tilt) = (r.world(Vec2::ZERO), r.tilt + nod * r.dir);
            let dir = r.dir * turned;
            let (head, hand, tip) = (r.world(head), r.world(hand), r.world(tip));
            self.stands.push(Stand { id: k.id, feet, head, hand, tip, dir, tilt });
        }
        super::acts::hold(&mut r, at, life.prop, &props);
        if act.food {
            r.icon(at.items[BREAD as usize], hand + vec2(0.6, 0.0), 7.0);
        }
        if act.ladle {
            let d = Vec2::from_angle(arm).rotate(vec2(0.0, 1.0));
            for i in 0..6 {
                r.dot(at.white, hand + d * i as f32, if i < 4 { [176, 128, 84] } else { [210, 210, 220] });
            }
        }
        if !life.us {
            sleeve(&mut r, shoulder, arm, false);
        }
        if who.coat.is_none() && matches!(role, Role::Guard | Role::Builder) {
            r.limb(part("k_glove"), shoulder, 5.0, arm, t([255; 3]));
        }
        if let Some(w) = life.wear {
            super::acts::wear(&mut r, at, w, &props);
        }
        if let Some((cause, _)) = life.ail {
            let brow = r.world(head);
            super::ailing::about(r.out, at, cause, (brow, dir), (time, k.id));
        }
        if let Some((it, true)) = act.load {
            r.icon(at.items[it as usize], head + vec2(-0.4, -9.0), 9.0);
        }
        if !down && !k.body.wet {
            let out = (&mut self.world, &mut self.glow);
            super::clothes::breath(out, (at.white, at.soft), mouth, (dir, k.body.vel), life.breath);
        }
        if act.stars > 0.0 {
            self.stars(at.white, crown - vec2(0.0, 2.0), time * 2.0, act.stars);
        }
        if let Some(s) = act.sweat {
            let p = (brow + vec2(dir * s, s * 6.0)).round();
            let a = (255.0 * (1.0 - s)) as u8;
            self.world.rect(
                at.white,
                p.x,
                p.y,
                1.0,
                2.0,
                Look { glow: 0.3, color: [170, 214, 255, a], ..Default::default() },
            );
        }
        // A lamp turned to us would only dazzle.
        let dark = if life.dark || life.us { 0.0 } else { dark_at(g, k.body.pos) };
        // In a film the beam goes with the head, up into the sky too.
        let (aim, up) = if fx.life.filmed { (aim + shape.nod, -1.5) } else { (aim, -0.9) };
        self.headlamp(at, lamp, aim.clamp(up, 0.9), dir, dark, 0.8);
        shape.sink - shape.lift
    }

    /// Dizzy stars wheeling round `c`, at `s` (in turns of a few seconds) and opacity `fade`.
    fn stars(&mut self, white: Spr, c: Vec2, s: f32, fade: f32) {
        for i in 0..3 {
            let a = s * 5.5 + i as f32 * std::f32::consts::TAU / 3.0;
            let p = (c + vec2(a.cos() * 6.0, a.sin() * 1.8)).round();
            let col = [255, 230, 120, (fade * 255.0) as u8];
            let look = Look { glow: 0.8, color: col, ..Default::default() };
            self.world.rect(white, p.x, p.y - 1.0, 1.0, 3.0, look);
            self.world.rect(white, p.x - 1.0, p.y, 3.0, 1.0, look);
        }
    }
}

/// The steered person's own say in how they are drawn: what is in hand and where they aim.
#[derive(Clone, Copy)]
pub(super) struct Steer {
    held: Option<ItemId>,
    aim: Vec2,
    /// The top of the ice they turn the auger in, in pixels, and how far through it is.
    bore: Option<(Vec2, f32)>,
}

/// A streak of pale pixels along a swept path, `at` giving the rig-space point for an angle
/// and reach between `from` and `to`. Brightest and widest where the sweep ends.
fn smear(r: &mut Rig, white: Spr, from: (f32, f32), to: (f32, f32), at: impl Fn(f32, f32) -> Vec2, k: f32) {
    let n = ((to.0 - from.0).abs() / 0.1).max((to.1 - from.1).abs() / 1.2).ceil().clamp(2.0, 30.0) as i32;
    for i in 1..=n {
        let f = i as f32 / n as f32;
        let p = r.world(at(from.0 + (to.0 - from.0) * f, from.1 + (to.1 - from.1) * f)).floor();
        let a = (k * 210.0 * f.powf(1.4)) as u8;
        let size = if f > 0.55 { 2.0 } else { 1.0 };
        r.out.rect(white, p.x, p.y, size, size, Look { color: [255, 250, 236, a], ..Default::default() });
    }
}

/// The little burst where a blow lands: a bright cross with four corner specks.
fn spark(out: &mut Batch, white: Spr, p: Vec2, k: f32, flashes: bool) {
    let p = p.floor();
    let a = (k * if flashes { 255.0 } else { 150.0 }) as u8;
    let look =
        Look { glow: if flashes { 0.9 } else { 0.3 }, color: [255, 248, 220, a], ..Default::default() };
    out.rect(white, p.x - 2.0, p.y, 5.0, 1.0, look);
    out.rect(white, p.x, p.y - 2.0, 1.0, 5.0, look);
    for (dx, dy) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
        out.rect(white, p.x + dx, p.y + dy, 1.0, 1.0, Look { color: [255, 236, 180, a / 2], ..look });
    }
}

/// A small pixel "z", `s` pixels wide, top left at `p`.
pub(super) fn letter_z(out: &mut Batch, white: Spr, p: Vec2, s: f32, c: [u8; 4]) {
    let look = Look { glow: 0.6, color: c, ..Default::default() };
    out.rect(white, p.x, p.y, s, 1.0, look);
    for i in 1..s as i32 - 1 {
        out.rect(white, p.x + s - 1.0 - i as f32, p.y + i as f32, 1.0, 1.0, look);
    }
    out.rect(white, p.x, p.y + s - 1.0, s, 1.0, look);
}

/// 0 in open daylight, 1 underground or at night.
pub(super) fn dark_at(g: &Game, p: Vec2) -> f32 {
    let under = ((p.y - g.world.surface_at(p.x as i32) as f32 - 2.0) / 4.0).clamp(0.0, 1.0);
    (1.0 - g.daylight()).max(under)
}

/// Arm angle, tool direction and extra reach for a held thing carried at rest. `aim` is the
/// direction of the work in the rig's mirrored space, `walk` sways it.
fn carry(h: Hold, aim: f32, walk: f32) -> (f32, f32, f32) {
    let along = |d: f32| (d - FRAC_PI_2, d, 0.0);
    let (arm, d) = match h {
        // Carried low and forward, head out in front where it reads.
        Hold::Pick | Hold::Hammer => (-0.35 - walk * 0.3, -0.6 - walk * 0.1),
        Hold::Axe => (-0.3 - walk * 0.3, -0.7 - walk * 0.1),
        Hold::Blade => (-0.75 - walk * 0.35, -0.95),
        Hold::Spear => (-1.35 - walk * 0.2, -1.5),
        Hold::Shovel => (-0.35 - walk * 0.3, -1.25),
        Hold::Torch => (-1.25 - walk * 0.15, -1.45),
        Hold::Rod => (-0.9, -0.9),
        // Over the shoulder, screw up.
        Hold::Auger => (-0.5 - walk * 0.25, -1.9),
        Hold::Bow => return (aim - FRAC_PI_2, aim - FRAC_PI_2, 0.0),
        Hold::Horn => return along(aim),
        Hold::Other => (-0.4 - walk * 0.5, -1.0),
    };
    (arm, d, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_parts_of_a_door_open_to_the_same_side() {
        let (f, at, w) = (Frame::default(), Atlas::build(), Game::new(3).world);
        for t in [tile::DOOR, tile::DOOR_OPEN] {
            for x in 40..80 {
                let side = |y| f.stands(&w, &at, (x, y), t, 0.0).expect("a picture").2.flip;
                assert!((21..24).all(|y| side(y) == side(20)), "a torn door at {x}");
            }
        }
    }
}
