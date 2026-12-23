//! What lies far behind the play field: which layers there are this moment, and where each of them stands.
//!
//! Every layer has a space of its own that moves by a share of the camera's way. A layer stands in it by whole art
//! pixels, so its shapes never change, and the last pass moves it by the fraction that is left over. The layers are
//! drawn by `layers.rs`. The land on them is painted by `vista.rs`, on a thread of its own.
use super::air::{Air, Now, smooth};
use super::vista::{self, LAYERS, Place, Strip};
use crate::sim::game::DAY_SECS;
use crate::sim::rng::Rng;
use crate::sim::world::World;
use bytemuck::{Pod, Zeroable};
use glam::{DVec2, Vec2, dvec2};
use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Mutex, PoisonError};

/// Layers there can be at once: the sky, clouds, birds, two countries, and what lies below the ground.
pub const MOST: usize = 19;
/// Strips of clouds.
pub const CLOUDS: usize = 3;
/// The sheets of strips on the GPU: one for each of two countries, and one for the clouds.
pub const SHEETS: usize = 3;
const SKY_SHEET: usize = 2;

/// Kinds of layer, as in `air.wgsl`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Dome,
    Cloud,
    Land,
    DeepAir,
    DeepFar,
    DeepNear,
    Specks,
    Birds,
}

/// Rows of a picture or a strip: the first one, and the one after the last.
type Rows = [f32; 2];

/// One layer as the shaders want it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct Lay {
    /// Where it stands in its own space: whole art pixels, and what is left over.
    pub whole: [f32; 2],
    pub frac: [f32; 2],
    kind: f32,
    /// The strip on its sheet.
    slot: f32,
    haze: f32,
    foot: f32,
    /// A border between two countries: its place in the picture, how soft it is, and the side it shows.
    edge: f32,
    soft: f32,
    side: f32,
    shown: f32,
    /// 1 when it lies beside the next layer, not before it.
    pair: f32,
    more: [f32; 3],
    /// Between which rows of the picture there is anything to see of it. Nothing is drawn above and below.
    rows: Rows,
    pad: [f32; 2],
    /// Its own share of the year: fresh green, turned leaves, bare boughs, snow. Each 0 to 1.
    year: [f32; 4],
    /// A tone that lies over its colours, and how much of it.
    tone: [f32; 4],
}

/// The air and all layers, nearest first, the open country before what lies below.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug, Default)]
pub struct Sheet {
    air: Air,
    lays: [Lay; MOST],
    open_n: f32,
    all_n: f32,
    pad: [f32; 2],
}

impl Sheet {
    /// How many of the layers belong to the open country. The rest lies below the ground.
    pub fn open_count(&self) -> usize {
        self.open_n as usize
    }
    /// Between which rows of the picture there is anything to see of a layer.
    pub fn rows(&self, layer: usize) -> Rows {
        self.lays[layer].rows
    }
}

/// What the far country depends on.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sight {
    /// The middle of the picture, in art pixels of the world.
    pub at: DVec2,
    /// The level of the land around, in art pixels.
    pub ground: f64,
    /// The countries west and east of the nearest border, and where that is, in art pixels.
    pub lands: [Place; 2],
    pub border: f64,
    /// The next one on the other side, to be painted ahead.
    pub beyond: Option<Place>,
    pub now: Now,
    pub wind: f32,
    /// Between which rows of the picture the open sky, and the far views below, can be seen, if at all.
    pub open: Option<Rows>,
    pub deep: Option<Rows>,
}

/// The land around a column: both sides of the nearest border, and what comes on the other side.
pub struct Around {
    pub lands: [Place; 2],
    /// The first column of the eastern one, in tiles.
    pub border: i32,
    pub beyond: Option<Place>,
}
/// Looks at the world around column `x`. Every stretch of land has a view of its own, for everybody in this world.
pub fn around(w: &World, x: i32) -> Around {
    let here = w.stretch_at(x);
    let place = |x: i32| Place { seed: w.seed, land: w.climate_at(x), stretch: w.stretch_at(x) };
    // The first column of the next stretch to one side.
    let next = |side: i32| {
        let far = (1..=30).map(|d| d * 8).find(|d| w.stretch_at(x + d * side) != here)?;
        (far - 7..=far).find(|d| w.stretch_at(x + d * side) != here)
    };
    let (west, east) = (next(-1), next(1));
    let (beyond, side) = match (west, east) {
        (Some(a), Some(b)) if a < b => (Some(x + b), -a),
        (Some(a), None) => (None, -a),
        (a, Some(b)) => (a.map(|a| x - a), b),
        _ => return Around { lands: [place(x); 2], border: i32::MAX / 32, beyond: None },
    };
    let (own, other) = (place(x), place(x + side));
    let (lands, border) = if side > 0 { ([own, other], x + side) } else { ([other, own], x + side + 1) };
    Around { lands, border, beyond: beyond.map(place) }
}
impl Around {
    /// How much of the picture belongs to one kind of country.
    pub fn share(&self, x: f32, land: u8) -> f32 {
        let m = smooth(-34.0, 34.0, x - self.border as f32);
        let is = |p: Place| f32::from(u8::from(p.land == land));
        is(self.lands[0]) * (1.0 - m) + is(self.lands[1]) * m
    }
}

/// A strip of one sheet, ready for the GPU.
pub struct Painted {
    pub sheet: usize,
    pub layer: usize,
    pub strip: Strip,
}
/// A strip to paint, and the sheet that waits for it. Without one it is only put by for later.
#[derive(Clone, Copy)]
struct Job {
    sheet: Option<usize>,
    place: Place,
    layer: usize,
}
/// Strips that were painted before, packed. Who turns back sees the old land at once, and a new world has the land
/// ready that was shown in the menu.
static SHELF: Mutex<Shelf> = Mutex::new(Shelf(VecDeque::new()));
struct Shelf(VecDeque<(Place, usize, [Vec<u8>; 2])>);
impl Shelf {
    /// As many as six countries have.
    const ROOM: usize = 6 * LAYERS;

    fn take(&mut self, place: Place, layer: usize) -> Option<Strip> {
        let at = self.0.iter().position(|(p, l, _)| (*p, *l) == (place, layer))?;
        let kept = self.0.remove(at)?;
        let [color, form] = [0, 1].map(|i| {
            let raw = lz4_flex::decompress_size_prepended(&kept.2[i]).ok()?;
            Some(raw.as_chunks().0.to_vec())
        });
        self.0.push_back(kept);
        Some(Strip { color: color?, form: form? })
    }
    fn put(&mut self, place: Place, layer: usize, strip: &Strip) {
        let pack = |v: &[[u8; 4]]| lz4_flex::compress_prepend_size(v.as_flattened());
        self.0.push_back((place, layer, [pack(&strip.color), pack(&strip.form)]));
        if self.0.len() > Self::ROOM {
            self.0.pop_front();
        }
    }
}
/// The strip of a place, from the shelf or painted now. That takes a third of a second or so.
pub fn strip(place: Place, layer: usize) -> Strip {
    let shelf = || SHELF.lock().unwrap_or_else(PoisonError::into_inner);
    let kept = shelf().take(place, layer);
    kept.unwrap_or_else(|| {
        let strip = vista::paint(model(place), layer);
        shelf().put(place, layer, &strip);
        strip
    })
}

/// Does one piece of work after the other on a thread of its own.
pub struct Worker<J, R> {
    ask: Sender<J>,
    done: Receiver<(J, R)>,
    busy: bool,
}
impl<J: Copy + Send + 'static, R: Send + 'static> Worker<J, R> {
    pub fn new(work: impl Fn(J) -> R + Send + 'static) -> Self {
        let (ask, asked) = channel::<J>();
        let (tell, done) = channel();
        std::thread::spawn(move || {
            for job in asked {
                if tell.send((job, work(job))).is_err() {
                    break;
                }
            }
        });
        Worker { ask, done, busy: false }
    }
    /// Hands over a job, unless there is one in hand. So a change of plan costs at most one that nobody needs.
    pub fn give(&mut self, job: J) {
        if !self.busy {
            self.busy = self.ask.send(job).is_ok();
        }
    }
    /// The job that is done, if there is one. `wait` waits for the one in hand.
    pub fn take(&mut self, wait: bool) -> Option<(J, R)> {
        let got = if wait && self.busy { self.done.recv().ok() } else { self.done.try_recv().ok() };
        self.busy &= got.is_none();
        got
    }
}
fn work(job: Job) -> Strip {
    match job.sheet {
        Some(SKY_SHEET) => vista::clouds(job.place.seed, job.layer),
        _ => strip(job.place, job.layer),
    }
}

/// The rows of a strip that have anything on them. Clouds hold the deck of a rain front besides.
fn filled(strip: &Strip) -> Rows {
    let has = |y: &usize| {
        let row = y * vista::W..(y + 1) * vista::W;
        strip.color[row.clone()].iter().any(|c| c[3] > 0) || strip.form[row].iter().any(|f| f[2] > 0)
    };
    let first = (0..vista::H).find(has).unwrap_or(vista::H);
    let last = (first..vista::H).rfind(has).map_or(first, |y| y + 1);
    [first as f32, last as f32]
}

/// How far each strip of a sheet has come up out of the haze, and its rows. None: it is not painted yet.
#[derive(Clone, Copy, Default)]
struct Up {
    place: Place,
    shown: [Option<f32>; LAYERS],
    rows: [Rows; LAYERS],
}

#[derive(Default)]
pub struct Backdrop {
    pub sheet: Sheet,
    /// Which layer needs which sheet of strips, if any.
    pub uses: Vec<Option<usize>>,
    /// Strips that are painted and wait for the GPU.
    pub fresh: Vec<Painted>,
    /// Waits for the painter instead of letting the land come up out of the haze. For pictures.
    pub patient: bool,
    /// The year: fresh green, turned leaves, bare boughs, snow. Each 0 to 1.
    pub year: [f32; 4],
    painter: Option<Worker<Job, Strip>>,
    lands: [Option<Up>; 2],
    clouds: Up,
    /// The country that is painted ahead, and how many of its strips are put by.
    ahead: (Option<Place>, usize),
    /// How far the wind has carried the clouds, in art pixels.
    sail: f64,
}

/// A share of a way that comes to rest softly before `up` or `down` art pixels.
fn give(v: f64, up: f64, down: f64) -> f64 {
    let most = if v < 0.0 { up } else { down };
    most * (v / most).tanh()
}
/// Whole art pixels and the rest, in steps small enough for the eye and large enough for the shader's numbers. Else
/// a rest just under one would come out as one.
fn split(p: DVec2) -> ([f32; 2], [f32; 2]) {
    let p = (p * 4096.0).round() / 4096.0;
    let whole = p.floor();
    (whole.as_vec2().into(), (p - whole).as_vec2().into())
}
impl Lay {
    fn new(kind: Kind, at: DVec2) -> Self {
        let (whole, frac) = split(at);
        let rows = [f32::MIN, f32::MAX];
        Lay { whole, frac, kind: f32::from(kind as u8), shown: 1.0, rows, ..Default::default() }
    }
    /// There is something on these rows of its own space only.
    fn on(&mut self, rows: Rows) {
        self.rows = rows.map(|y| y - self.whole[1]);
    }
}

impl Backdrop {
    /// Works out all layers for this frame. `dt` is the time since the last one.
    pub fn plan(&mut self, s: &Sight, view: Vec2, dt: f32) {
        self.sail += f64::from(dt) * (1.5 + f64::from(s.wind) * 3.0);
        self.paint(s, dt);
        // How high the camera is over where it stands on level ground.
        let up = s.ground - s.at.y - 40.0;
        let horizon = f64::from(view.y) * 0.5 + give(up * 0.02, 10.0, 26.0);
        let half = view.as_dvec2() * 0.5;
        let now = Now { view, horizon: horizon as f32, ..s.now };
        self.sheet.air = Air::new(&now);
        self.uses.clear();
        if let Some(rows) = s.open {
            self.open(s, up, horizon, half);
            self.clip(0, rows);
        }
        self.sheet.open_n = self.uses.len() as f32;
        if let Some(rows) = s.deep {
            self.below(s.at - half, s.now.seed);
            self.clip(self.sheet.open_count(), rows);
        }
        self.sheet.all_n = self.uses.len() as f32;
    }

    /// Where the light of the hour comes from, 0 the west .. 1 the east, and how hard its shadows are.
    pub fn lamp(&self) -> [f32; 2] {
        let air = &self.sheet.air;
        [air.even[3], 1.0 - air.glow[3] * 0.8]
    }

    /// Of all layers from `first` on nothing is needed but these rows.
    fn clip(&mut self, first: usize, rows: Rows) {
        for l in &mut self.sheet.lays[first..self.uses.len()] {
            l.rows = [l.rows[0].max(rows[0]), l.rows[1].min(rows[1])];
        }
    }

    fn push(&mut self, l: Lay, sheet: Option<usize>) {
        self.sheet.lays[self.uses.len()] = l;
        self.uses.push(sheet);
    }

    fn open(&mut self, s: &Sight, up: f64, horizon: f64, half: DVec2) {
        let bordered = s.lands[0] != s.lands[1];
        for k in (0..LAYERS).rev() {
            let first = self.uses.len();
            for (i, side) in [-1.0f64, 1.0].into_iter().enumerate() {
                if !bordered && i == 1 {
                    continue;
                }
                let place = s.lands[i];
                let sheet = self.lands.iter().position(|u| u.is_some_and(|u| u.place == place));
                let Some((sheet, strips)) = sheet.and_then(|n| Some((n, self.lands[n]?))) else { continue };
                let Some(shown) = strips.shown[k] else { continue };
                let st = vista::stand(model(place), k);
                let pace = f64::from(st.pace);
                // The border crosses the picture within some hundred tiles, and is softer the farther off it is.
                let edge = half.x + (s.border - s.at.x) * pace.max(0.5);
                let soft = 270.0 - 210.0 * (pace / 0.5).min(1.0);
                let hidden = if side < 0.0 { edge < -soft } else { edge > half.x * 2.0 + soft };
                if bordered && hidden {
                    continue;
                }
                let foot = horizon + f64::from(st.foot) + give(up * pace * 0.14, 24.0, 60.0);
                let x = (s.at.x * pace - half.x + start(place, k)).rem_euclid(vista::W as f64);
                let mut l = Lay::new(Kind::Land, dvec2(x, vista::H as f64 - foot));
                (l.slot, l.foot, l.haze) = (k as f32, st.foot, st.haze);
                l.shown = smooth(0.0, 1.0, shown);
                // Under its last row there is mist, as far down as one can see.
                l.on([strips.rows[k][0], f32::MAX]);
                (l.year, l.tone) = fit(place.land, self.year);
                if bordered {
                    (l.edge, l.soft, l.side) = (edge as f32, soft as f32, side as f32);
                }
                self.push(l, Some(sheet));
            }
            if self.uses.len() == first + 2 {
                self.sheet.lays[first].pair = 1.0;
            }
        }
        self.birds(s, horizon, half.x * 2.0);
        for k in (0..CLOUDS).rev() {
            let Some(shown) = self.clouds.shown[k] else { continue };
            let (pace, drift) = ([0.010, 0.022, 0.045][k], [0.5, 0.75, 1.0][k]);
            let x = s.at.x * pace
                + self.sail * drift
                + start(Place { seed: s.now.seed, ..Default::default() }, LAYERS + k)
                - half.x;
            let at = dvec2(x.rem_euclid(vista::W as f64), vista::H as f64 - horizon);
            let mut l = Lay::new(Kind::Cloud, at);
            (l.slot, l.haze, l.shown) = (k as f32, [0.10, 0.34, 0.08][k], smooth(0.0, 1.0, shown));
            l.on(self.clouds.rows[k]);
            self.push(l, Some(SKY_SHEET));
        }
        // The stars turn a little in a night.
        self.push(Lay::new(Kind::Dome, dvec2(f64::from(s.now.clock) * 120.0, 400.0 - horizon)), None);
    }

    /// Birds far off, now and then while the sun is up and it is dry. The day and its hour say where they are, so
    /// that everybody in this world sees the same ones. A flock gives way to the next one outside of the picture.
    fn birds(&mut self, s: &Sight, horizon: f64, wide: f64) {
        const APART: f64 = 2200.0;
        let days = f64::from(s.now.day) + f64::from(s.now.clock);
        let secs = days * f64::from(DAY_SECS);
        // One way today, the other way tomorrow. They turn in the night: a new day is counted after sunrise.
        let way = if ((days + 0.2) as u32).is_multiple_of(2) { 1.0 } else { -1.0 };
        // Every world has them at other hours.
        let gone = way * secs * 13.0 + (s.now.seed % APART as u64) as f64 - s.at.x * 0.05;
        let mut die =
            Rng::new(s.now.seed ^ ((gone / APART).floor() as i64).cast_unsigned().wrapping_mul(0x9E37_79B9));
        let shown = smooth(0.25, 0.6, self.sheet.air.sun[2]);
        if shown <= 0.0 || die.chance(0.35) {
            return;
        }
        let high = f64::from(die.range(70.0, 125.0)) + (secs * 0.11).sin() * 4.0;
        let at = dvec2(gone.rem_euclid(APART) - (APART - wide) * 0.5, horizon - high);
        let mut l = Lay::new(Kind::Birds, -at);
        (l.shown, l.more) = (shown, [die.int(3, 10) as f32, die.range(1.0, 90.0), way as f32]);
        l.on([-40.0, 41.0]);
        self.push(l, None);
    }

    /// The far views below the ground. `corner` is the upper left of the picture in the world.
    fn below(&mut self, corner: DVec2, seed: u64) {
        // Every world has other caverns: it looks at another part of all there could be.
        let world = Place { seed, ..Default::default() };
        let from = dvec2(start(world, 20) * 16.0, start(world, 21) * 4.0);
        let haze = Lay::new(Kind::DeepAir, corner * 0.08 + from);
        self.push(Lay::new(Kind::Specks, corner * 0.6 + from), None);
        for (kind, pace) in [(Kind::DeepNear, 0.42), (Kind::DeepFar, 0.20)] {
            let mut l = Lay::new(kind, corner * pace + from);
            // The same mist drifts through all of it.
            l.more = [haze.whole[0] - l.whole[0], haze.whole[1] - l.whole[1], 0.0];
            self.push(l, None);
        }
        self.push(haze, None);
    }

    /// Sees to it that the strips of the countries around are painted, the one we are in first.
    fn paint(&mut self, s: &Sight, dt: f32) {
        let mut want = s.lands;
        if s.border < s.at.x {
            want.swap(0, 1);
        }
        for place in want {
            if !self.lands.iter().flatten().any(|u| u.place == place) {
                let free = self.lands.iter().position(|u| u.is_none_or(|u| !want.contains(&u.place)));
                self.lands[free.unwrap_or(1)] = Some(Up { place, ..Default::default() });
            }
        }
        let sky = Place { seed: s.now.seed, ..Default::default() };
        if self.clouds.place != sky {
            self.clouds = Up { place: sky, ..Default::default() };
        }
        for up in self.lands.iter_mut().flatten().chain([&mut self.clouds]) {
            up.shown.iter_mut().flatten().for_each(|v| *v = (*v + dt / 0.8).min(1.0));
        }
        if self.ahead.0 != s.beyond {
            self.ahead = (s.beyond, 0);
        }
        while let Some(job) = self.next(want) {
            let painter = self.painter.get_or_insert_with(|| Worker::new(work));
            painter.give(job);
            let Some((job, strip)) = painter.take(self.patient) else { break };
            let Some(sheet) = job.sheet else {
                self.ahead.1 += usize::from(self.ahead.0 == Some(job.place));
                continue;
            };
            let up = if sheet == SKY_SHEET { Some(&mut self.clouds) } else { self.lands[sheet].as_mut() };
            // The land may have changed while it was painted.
            if let Some(up) = up.filter(|u| u.place == job.place) {
                up.shown[job.layer] = Some(if self.patient { 1.0 } else { 0.0 });
                up.rows[job.layer] = filled(&strip);
                self.fresh.push(Painted { sheet, layer: job.layer, strip });
            }
        }
    }

    /// The strip that is missed the most. When all that can be seen is there, one of the next country.
    fn next(&self, want: [Place; 2]) -> Option<Job> {
        let first = |up: &Up, n: usize| up.shown[..n].iter().position(Option::is_none);
        let land = want.iter().find_map(|&place| {
            let n = self.lands.iter().position(|u| u.is_some_and(|u| u.place == place))?;
            Some(Job { sheet: Some(n), place, layer: first(self.lands[n].as_ref()?, LAYERS)? })
        });
        let sky = || {
            let layer = first(&self.clouds, CLOUDS)?;
            Some(Job { sheet: Some(SKY_SHEET), place: self.clouds.place, layer })
        };
        let ahead = || {
            let (place, layer) = self.ahead;
            place.filter(|_| layer < LAYERS && !self.patient).map(|place| Job { sheet: None, place, layer })
        };
        land.or_else(sky).or_else(ahead)
    }
}

/// The place whose painting is taken. The high peaks have none of their own yet and stand in the snow.
fn model(p: Place) -> Place {
    Place { land: if p.land == 6 { 1 } else { p.land }, ..p }
}
/// How the woods are made to fit a country that has no painting of its own yet: its share of the year, and a tone
/// over all of it. Behind sand lies sand.
fn fit(land: u8, year: [f32; 4]) -> ([f32; 4], [f32; 4]) {
    let (least, tone) = match land {
        3 => ([0.0, 0.0, 1.0, 0.0], [0.80, 0.56, 0.29, 0.85]),
        4 => ([0.0, 0.5, 0.0, 0.0], [0.42, 0.25, 0.28, 0.35]),
        5 => ([0.0, 0.2, 0.0, 0.0], [0.24, 0.27, 0.17, 0.30]),
        7 => ([0.0, 0.0, 1.0, 0.0], [0.23, 0.21, 0.22, 0.75]),
        _ => ([0.0; 4], [0.0; 4]),
    };
    (std::array::from_fn(|i| year[i].max(least[i])), tone)
}

/// Where in a layer's strip the middle of the world is, in whole art pixels. Another place, another view.
pub fn start(p: Place, layer: usize) -> f64 {
    let mut n = p.seed;
    for v in [u64::from(p.land), u64::from(p.stretch as u32), layer as u64] {
        n = (n ^ v).wrapping_add(0x9E37_79B9_7F4A_7C15).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n ^= n >> 29;
    }
    (n >> 20) as u32 as usize as f64 % vista::W as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEW: Vec2 = Vec2::new(640.0, 360.0);

    /// A backdrop whose strips are all there, without painting them.
    fn painted(lands: [u8; 2]) -> Backdrop {
        let up = |place| Up { place, shown: [Some(1.0); LAYERS], ..Default::default() };
        Backdrop { lands: lands.map(|l| Some(up(place(l)))), clouds: up(place(0)), ..Default::default() }
    }
    fn place(land: u8) -> Place {
        Place { land, ..Default::default() }
    }
    fn sight(at: DVec2) -> Sight {
        let now = Now { clock: 0.3, night: 0.68, ..Default::default() };
        Sight {
            at,
            ground: 0.0,
            lands: [place(0); 2],
            border: 1e9,
            now,
            open: Some([0.0, VIEW.y]),
            deep: Some([0.0, VIEW.y]),
            ..Default::default()
        }
    }
    /// Where each layer stands, whole and left over together.
    fn places(b: &Backdrop) -> Vec<DVec2> {
        let of = |v: [f32; 2]| Vec2::from(v).as_dvec2();
        b.sheet.lays[..b.uses.len()].iter().map(|l| of(l.whole) + of(l.frac)).collect()
    }
    /// The way from one place to the next in a strip that comes round again.
    fn step(a: DVec2, b: DVec2) -> DVec2 {
        let w = vista::W as f64;
        dvec2((b.x - a.x + w * 0.5).rem_euclid(w) - w * 0.5, b.y - a.y)
    }

    #[test]
    fn every_layer_glides_by_its_own_share() {
        // At home and a million tiles out, slower than a pixel a frame and faster.
        for x in [40.0, 16_000_040.0] {
            for v in [0.13, 0.4, 2.9] {
                let mut b = painted([0, 1]);
                b.plan(&sight(dvec2(x, -40.0)), VIEW, 0.0);
                let mut was = places(&b);
                let mut share: Vec<Option<f64>> = vec![None; was.len()];
                for i in 1..400 {
                    b.plan(&sight(dvec2(x + v * f64::from(i), -40.0)), VIEW, 0.0);
                    let now = places(&b);
                    assert_eq!(now.len(), was.len());
                    for (k, l) in b.sheet.lays[..now.len()].iter().enumerate() {
                        assert!(
                            l.whole.iter().all(|w| w.fract() == 0.0)
                                && l.frac.iter().all(|f| (0.0..1.0).contains(f))
                        );
                        let d = step(was[k], now[k]);
                        // The same way in every frame, never more than the ground makes, and none up or down.
                        let s = *share[k].get_or_insert(d.x / v);
                        assert!(
                            (d.x - s * v).abs() < 2e-3 && (0.0..0.7).contains(&s) && d.y.abs() < 1e-3,
                            "{k}: {d}"
                        );
                    }
                    was = now;
                }
            }
        }
    }

    #[test]
    fn every_world_and_every_stretch_has_a_view_of_its_own() {
        // Where the five layers stand in their strips.
        let of = |p: Place| (0..LAYERS).map(|k| start(p, k) as i32).collect::<Vec<_>>();
        let mut all = std::collections::HashSet::new();
        for seed in 0..60 {
            for stretch in -5..5 {
                all.insert(of(Place { seed, land: 2, stretch }));
            }
        }
        assert_eq!(all.len(), 600);
        // Two worlds that follow each other do not only slide by.
        let (a, b) = (of(Place { seed: 7, ..place(0) }), of(Place { seed: 8, ..place(0) }));
        let slid: std::collections::HashSet<_> =
            a.iter().zip(&b).map(|(a, b)| (a - b).rem_euclid(2048)).collect();
        assert_eq!(slid.len(), LAYERS);
    }

    #[test]
    fn a_guest_looks_at_the_same_land_as_the_host() {
        let l = crate::net::loopback::Loopback::new(7);
        let (host, guest) = (&l.server.world, &l.client.world);
        let mut seen = std::collections::HashSet::new();
        let home = host.hearth.0;
        for x in (home - 1500..home + 1500).step_by(7) {
            let (a, b) = (around(host, x), around(guest, x));
            assert_eq!((a.lands, a.border, a.beyond), (b.lands, b.border, b.beyond), "at {x}");
            // Both sides of the border are what the world says, and the nearest border is meant.
            assert_eq!(a.lands[0].stretch + 1, a.lands[1].stretch);
            assert_eq!(a.lands[0].land, host.climate_at(a.border - 1));
            assert_eq!(a.lands[1].land, host.climate_at(a.border));
            assert!((x - a.border).abs() <= 206);
            assert!(a.lands.iter().all(|p| p.seed == 7));
            seen.extend(a.lands);
        }
        assert!(seen.len() > 11, "{}", seen.len());
    }

    #[test]
    fn what_was_painted_is_kept() {
        let mut shelf = Shelf(VecDeque::new());
        assert!(shelf.take(place(0), 0).is_none());
        let new = strip(place(0), 0);
        shelf.put(place(0), 0, &new);
        let again = shelf.take(place(0), 0).expect("it was put there");
        assert!(new.color == again.color && new.form == again.form);
        assert!(shelf.take(place(1), 0).is_none() && shelf.take(place(0), 1).is_none());
        // What was not looked at for longest goes first.
        let none = Strip { color: Vec::new(), form: Vec::new() };
        for stretch in 1..100 {
            shelf.put(Place { stretch, ..place(0) }, 0, &none);
        }
        assert_eq!(shelf.0.len(), Shelf::ROOM);
        assert!(shelf.take(place(0), 0).is_none());
    }

    #[test]
    fn climbing_and_falling_hardly_moves_the_horizon() {
        let mut b = painted([0, 1]);
        let mut was: Option<Vec<DVec2>> = None;
        // From deep in a pit to the top of a tower, a tile at a time.
        for tile in -120..200 {
            b.plan(&sight(dvec2(40.0, -40.0 - 16.0 * f64::from(tile))), VIEW, 0.0);
            let now = places(&b);
            if let Some(was) = was {
                for (k, (a, b)) in was.iter().zip(&now).enumerate().take(LAYERS + CLOUDS + 1) {
                    let d = b.y - a.y;
                    // It sinks as one climbs, by a small share of the way, and never turns back.
                    assert!((-1.4..=0.0).contains(&d), "layer {k} at {tile}: {d}");
                }
            }
            was = Some(now);
        }
        // A jump of three tiles moves the farthest range by less than a pixel.
        let far = |y: f64| {
            let mut b = painted([0, 1]);
            b.plan(&sight(dvec2(40.0, -40.0 - y)), VIEW, 0.0);
            places(&b)[LAYERS - 1].y
        };
        assert!((far(48.0) - far(0.0)).abs() < 1.3);
    }

    #[test]
    fn birds_come_and_go_outside_of_the_picture() {
        let mut b = painted([0, 1]);
        let (mut was, mut seen, mut all) = (None, 0, 0);
        for i in 0..(3.0 * DAY_SECS * 2.0) as i32 {
            // Twice a second for three days, while somebody walks.
            let t = i as f32 / (DAY_SECS * 2.0);
            let mut s = sight(dvec2(f64::from(i) * 9.0, -40.0));
            (s.now.day, s.now.clock) = (t as u32, t.fract());
            b.plan(&s, VIEW, 0.0);
            let bird = b.sheet.lays[..b.uses.len()].iter().find(|l| l.kind == f32::from(Kind::Birds as u8));
            let x = bird.map(|l| (-l.whole[0] - l.frac[0], l.shown));
            let inside =
                |v: Option<(f32, f32)>| v.is_some_and(|(x, up)| up > 0.05 && x > -60.0 && x < VIEW.x + 60.0);
            if inside(x) || inside(was) {
                let (a, b) = (was.expect("they came from nowhere"), x.expect("they are gone at once"));
                assert!((a.0 - b.0).abs() < 9.0, "{a:?} {b:?}");
                seen += 1;
            }
            all += 1;
            was = x;
        }
        // Rare enough to look up for.
        let share = seen as f32 / all as f32;
        assert!((0.04..0.25).contains(&share), "{share}");
    }

    #[test]
    fn two_countries_share_every_layer_at_their_border() {
        let mut b = painted([0, 3]);
        for d in (-1700..1700).step_by(50) {
            let s = Sight {
                lands: [place(0), place(3)],
                border: 5000.0,
                ..sight(dvec2(5000.0 + f64::from(d), -40.0))
            };
            b.plan(&s, VIEW, 0.0);
            let lays = &b.sheet.lays[..b.sheet.open_count()];
            for k in 0..LAYERS {
                let of: Vec<&Lay> = lays.iter().filter(|l| l.kind == 2.0 && l.slot == k as f32).collect();
                for x in [0.0, 200.0, 640.0f32] {
                    let sum: f32 =
                        of.iter()
                            .map(|l| {
                                if l.side == 0.0 {
                                    1.0
                                } else {
                                    smooth(-l.soft, l.soft, (x - l.edge) * l.side)
                                }
                            })
                            .sum();
                    assert!((sum - 1.0).abs() < 1e-3, "layer {k} at {d}, {x}: {sum}");
                }
                assert_eq!(of[0].pair, if of.len() == 2 { 1.0 } else { 0.0 });
            }
        }
        // Far from the border there is only one of them.
        b.plan(
            &Sight { lands: [place(0), place(3)], border: 5000.0, ..sight(dvec2(3200.0, -40.0)) },
            VIEW,
            0.0,
        );
        let lands = b.sheet.lays[..b.sheet.open_count()].iter().filter(|l| l.kind == 2.0).count();
        assert_eq!(lands, LAYERS);
    }

    #[test]
    fn nothing_is_drawn_where_nothing_can_be_seen() {
        // A strip with one tree top on row 100 and land from row 250 on.
        let mut strip =
            Strip { color: vec![[0; 4]; vista::W * vista::H], form: vec![[0; 4]; vista::W * vista::H] };
        assert_eq!(filled(&strip), [vista::H as f32; 2]);
        strip.color[100 * vista::W + 7][3] = 200;
        strip.color[250 * vista::W..].fill([9, 9, 9, 255]);
        assert_eq!(filled(&strip), [100.0, vista::H as f32]);

        let mut b = painted([0, 1]);
        for up in b.lands.iter_mut().flatten().chain([&mut b.clouds]) {
            up.rows = [filled(&strip); LAYERS];
        }
        // The ground hides everything from row 220 on, and far below it there is a cavern.
        let s = Sight { open: Some([0.0, 220.0]), deep: Some([300.0, 340.0]), ..sight(dvec2(640.0, -40.0)) };
        b.plan(&s, VIEW, 0.0);
        let open = b.sheet.open_count();
        for (i, l) in b.sheet.lays[..b.uses.len()].iter().enumerate() {
            let [from, to] = b.sheet.rows(i);
            if i >= open {
                assert_eq!([from, to], [300.0, 340.0]);
                continue;
            }
            assert!(from >= 0.0 && to <= 220.0, "{i}: {from} {to}");
            if l.kind == 2.0 {
                // From the tip of the tree, or the upper edge of the picture, down to the ground.
                let foot = 180.0 + vista::stand(place(0), l.slot as usize).foot;
                assert!((from - (foot - 220.0).max(0.0)).abs() < 2.0 && to == 220.0, "{i}: {from} {to}");
            } else if l.kind == 1.0 {
                assert!(to < 182.0, "clouds end at the horizon: {to}");
            }
        }
        // Nothing far to be seen, nothing to draw.
        b.plan(&Sight { open: None, deep: None, ..s }, VIEW, 0.0);
        assert!(b.uses.is_empty());
    }

    #[test]
    fn a_change_of_country_paints_what_is_missing() {
        let mut b = Backdrop { patient: true, ..Default::default() };
        b.plan(&sight(dvec2(40.0, -40.0)), VIEW, 0.016);
        assert_eq!(b.fresh.len(), LAYERS + CLOUDS);
        b.fresh.clear();
        // The next one comes into reach: only its strips are new, on the free sheet.
        let s = Sight { lands: [place(0), place(3)], border: 900.0, ..sight(dvec2(40.0, -40.0)) };
        b.plan(&s, VIEW, 0.016);
        let sheets: Vec<usize> = b.fresh.iter().map(|p| p.sheet).collect();
        assert_eq!(sheets, vec![1; LAYERS]);
        // Another world paints all of it anew.
        b.fresh.clear();
        let mut s = sight(dvec2(40.0, -40.0));
        s.now.seed = 9;
        s.lands = [Place { seed: 9, ..place(0) }; 2];
        b.plan(&s, VIEW, 0.016);
        assert_eq!(b.fresh.len(), LAYERS + CLOUDS);
    }
}
