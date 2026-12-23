//! Small pictures of far lands for the menus: what will lie behind home in a world. They are painted by `vista.rs` as in
//! the game, on a thread of their own, and lit as on a clear noon.
use super::air::{Air, Now, smooth};
use super::backdrop::{Worker, start, strip};
use super::vista::{self, Behind, Falls, LAYERS, Place, Stand};
use super::year::{Dress, Looks};
use crate::sim::rng::hash2;
use crate::sim::season;
use glam::vec2;

/// Size in blocks. Home is in the middle, and the horizon lies on the upper edge of row `HORIZON`.
pub const W: usize = 261;
pub const H: usize = 34;
pub const HORIZON: usize = 26;
/// Art pixels to a block.
const BLOCK: usize = 4;

/// A world and where its home is, in tiles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Home {
    pub seed: u64,
    pub land: u8,
    pub x: i32,
    /// Days since the world began.
    pub day: u32,
}
impl Home {
    fn place(self) -> Place {
        Place { seed: self.seed, land: self.land, stretch: 0 }
    }
    /// The column of a layer's strip that is seen on the left edge.
    fn left(self, layer: usize) -> usize {
        let pace = f64::from(vista::stand(self.place(), layer).pace);
        let middle = (f64::from(self.x) + 0.5) * 16.0 * pace + start(self.place(), layer);
        (middle - (W * BLOCK / 2) as f64).rem_euclid(vista::W as f64) as usize
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Light on every block, multiplied by its cover, and the cover.
type Blocks = Vec<[f32; 4]>;

/// What the year has made of a colour: the rules of `year` in `far.wgsl`.
fn turned(own: [f32; 3], y: Dress, leaf: f32, lie: f32) -> [f32; 3] {
    let l = own[0] * 0.26 + own[1] * 0.60 + own[2] * 0.14;
    let snow = smooth(0.0, 0.20, lie + y[3] * 0.66 - 1.0);
    std::array::from_fn(|i| {
        let c = lerp(own[i], own[i] * [1.15, 1.25, 0.75][i], y[0] * leaf);
        let c = lerp(c, [2.60, 1.15, 0.30][i] * l, y[1] * leaf);
        let c = lerp(c, WITHERED[i] * l, y[2] * leaf);
        lerp(c, [0.56, 0.64, 0.78][i], snow)
    })
}
const WITHERED: [f32; 3] = [1.25, 1.02, 0.86];

/// One dot of a strip as the year has left it, its colour and the light on it: `dot_at` in `far.wgsl`. `falls` is the
/// place of its leaf in the order in which they come down, 0 to 1. None: nothing is left there.
fn dot(c: [u8; 4], f: [u8; 4], y: Dress, side: f32, falls: f32) -> Option<([f32; 3], f32)> {
    let light = (f32::from(f[0]) * (1.0 - side) + f32::from(f[1]) * side) / 255.0;
    let own = [c[0], c[1], c[2]].map(|v| (f32::from(v) / 255.0).powf(2.2));
    let there = c[3] > 127;
    let Some(bare) = Falls::told(c, f) else {
        return there.then(|| (turned(own, y, f32::from(f[3]) / 255.0, f32::from(f[2]) / 255.0), light));
    };
    if falls >= y[2] {
        return there.then(|| (turned(own, y, f32::from(u8::from(!bare.red)), 0.45), light));
    }
    let hue = match bare.behind {
        Behind::Air => return None,
        Behind::Ground => WITHERED,
        Behind::Wood | Behind::Twig => [1.08, 1.0, 0.90],
    };
    Some((turned(hue.map(|v| v * bare.own.powf(2.2)), y, 0.0, bare.snow), bare.light))
}

/// Light on one art pixel, `over` rows over the horizon: the rules of `far.wgsl`.
fn lit(air: &Air, st: &Stand, own: [f32; 3], share: f32, over: f32) -> [f32; 3] {
    let (open, beam) = (0.55 + 0.45 * (share * 2.0).min(1.0), (share * 1.12).powf(1.35));
    let near = 1.0 / (1.0 + (-over).max(0.0) / (st.foot * 1.2 + 20.0));
    let veil = 1.0 - (1.0 - st.haze).powf(air.sky[0][3] * near);
    let above = (-(over.max(0.0) / (20.0 + st.foot * 0.08)).powf(1.4)).exp();
    let mist = (1.0 - (1.0 - st.haze).powf(2.6 * air.haze[3])) * above
        / (1.0 + (-over).max(0.0) / (12.0 + st.foot * 0.14));
    std::array::from_fn(|i| {
        let own = own[i] * (air.even[i] * open + air.beam[i] * beam);
        let far = own + (air.haze[i] - own) * veil;
        far + (air.mist[i] - far) * mist
    })
}
/// One layer as it is seen from home.
fn seen(home: Home, layer: usize) -> Blocks {
    let (strip, st) = (strip(home.place(), layer), vista::stand(home.place(), layer));
    let (year, snow) = season::Now::noon(home.seed, home.day);
    let wears = Looks::on(&year, &snow).far[usize::from(home.land)];
    let now = Now {
        clock: 0.3,
        night: 0.68,
        turn: Some(year.turn),
        view: vec2(640.0, 360.0),
        horizon: 180.0,
        ..Default::default()
    };
    let (air, left) = (Air::new(&now), home.left(layer));
    let mut out = vec![[0.0; 4]; W * H];
    for y in 0..(H * BLOCK) as i32 {
        let over = (HORIZON * BLOCK) as i32 - y;
        let row = vista::H as i32 - st.foot as i32 - over;
        if row < 0 {
            continue;
        }
        let row = (row as usize).min(vista::H - 1) * vista::W;
        for x in 0..W * BLOCK {
            let i = row + (left + x) % vista::W;
            let cover = 1.0 / (BLOCK * BLOCK) as f32;
            let falls = (hash2((i % vista::W / 3) as i32, (i / vista::W / 3) as i32) % 100) as f32 / 101.0;
            if let Some((own, share)) = dot(strip.color[i], strip.form[i], wears, air.even[3], falls) {
                let [r, g, b] = lit(&air, &st, own, share, over as f32);
                let o = &mut out[y as usize / BLOCK * W + x / BLOCK];
                for (o, v) in o.iter_mut().zip([r, g, b, 1.0]) {
                    *o += v * cover;
                }
            }
        }
    }
    out
}

struct Glimpse {
    home: Home,
    /// What the grass wears there.
    ground: Dress,
    /// How many layers are in it. The farthest goes first.
    layers: usize,
    blocks: Blocks,
    /// The finished picture, and the time at which it was first asked for.
    done: Option<(Vec<[u8; 4]>, f32)>,
}

/// The pictures of the last few worlds that were looked at.
#[derive(Default)]
pub struct Glimpses {
    kept: Vec<Glimpse>,
    painter: Option<Worker<(Home, usize), Blocks>>,
    /// Waits until a picture is painted. For pictures of the menu.
    pub patient: bool,
}
impl Glimpses {
    /// As many as the list of worlds has, and a few more.
    const ROOM: usize = 6;

    /// What lies behind this home, row by row from the top, and how far it has come up out of the haze (0 to 1). None as
    /// long as it is not painted. It is painted when it is asked for again and again: one layer at a time, so
    /// that nothing is lost when somebody types another seed.
    pub fn of(&mut self, home: Home, time: f32) -> Option<(&[[u8; 4]], f32)> {
        if !self.kept.iter().any(|g| g.home == home) {
            if self.kept.len() == Self::ROOM {
                self.kept.remove(0);
            }
            let (now, snow) = season::Now::noon(home.seed, home.day);
            let ground = Looks::on(&now, &snow).ground[usize::from(home.land)];
            self.kept.push(Glimpse { home, ground, layers: 0, blocks: vec![[0.0; 4]; W * H], done: None });
        }
        let painter = self.painter.get_or_insert_with(|| Worker::new(|(home, layer)| seen(home, layer)));
        let at = self.kept.iter().position(|g| g.home == home)?;
        while self.kept[at].layers < LAYERS {
            painter.give((home, self.kept[at].layers));
            let Some(((whose, layer), blocks)) = painter.take(self.patient) else { break };
            if let Some(g) = self.kept.iter_mut().find(|g| g.home == whose && g.layers == layer) {
                g.add(&blocks);
            }
        }
        let (patient, g) = (self.patient, &mut self.kept[at]);
        if g.layers == LAYERS && g.done.is_none() {
            g.done = Some((g.colours(), if patient { time - 1.0 } else { time }));
        }
        g.done.as_ref().map(|(c, since)| (c.as_slice(), smooth(0.0, 0.6, time - since)))
    }
}
impl Glimpses {
    /// The colour of grass there, once somebody has asked for its picture. `high` is how far it lies above the rest, 0 to
    /// 1: up there the last snow holds out.
    pub fn grass(&self, home: Home, own: [u8; 3], high: f32) -> [u8; 3] {
        let Some(g) = self.kept.iter().find(|g| g.home == home) else { return own };
        let c = turned(own.map(|v| (f32::from(v) / 255.0).powf(2.2)), g.ground, 0.8, 0.8 + 0.2 * high);
        c.map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8)
    }
}
impl Glimpse {
    /// Lays the next layer over what is there.
    fn add(&mut self, near: &[[f32; 4]]) {
        for (o, n) in self.blocks.iter_mut().zip(near) {
            *o = std::array::from_fn(|i| n[i] + o[i] * (1.0 - n[3]));
        }
        self.layers += 1;
    }
    /// Colours as they are shown, in few steps, so that blocks of one colour can be drawn as one.
    fn colours(&self) -> Vec<[u8; 4]> {
        let show = |v: f32| ((v * 1.05).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8 & 0xF8 | 4;
        let block = |c: &[f32; 4]| {
            let k = 1.0 / c[3].max(0.01);
            [show(c[0] * k), show(c[1] * k), show(c[2] * k), (c[3] * 255.0) as u8 & 0xE0 | 0x1F]
        };
        self.blocks.iter().map(|c| if c[3] < 0.12 { [0; 4] } else { block(c) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_is_shown_with_its_own_far_land() {
        let of = |seed| {
            let mut all = Glimpses { patient: true, ..Default::default() };
            let home = Home { seed, land: 0, x: 40, day: 9 };
            all.of(home, 5.0).map(|(c, up)| (c.to_vec(), up)).expect("a picture")
        };
        let (a, up) = of(1);
        assert_eq!((a.len(), up), (W * H, 1.0));
        // Sky above, land without a gap below.
        assert!(a[..W].iter().filter(|c| c[3] == 0).count() > W / 2);
        assert!(a[(HORIZON + 2) * W..].iter().all(|c| c[3] == 255));
        // Another world has another outline, not only other colours.
        let top = |v: &[[u8; 4]], x: usize| (0..H).find(|y| v[y * W + x][3] > 0).unwrap_or(H) as i32;
        let (b, _) = of(2);
        let apart: i32 = (0..W).map(|x| (top(&a, x) - top(&b, x)).abs()).sum();
        assert!(apart > W as i32 * 2, "{apart}");
    }

    #[test]
    fn a_world_is_shown_in_its_season() {
        let mut all = Glimpses { patient: true, ..Default::default() };
        // How bright and how blue the land is, from the first of spring over summer to the depth of winter and on.
        let mut of = |day: u32| {
            let home = Home { seed: 5, land: 0, x: 40, day };
            let blocks = all.of(home, 5.0).map(|(c, _)| c[HORIZON * W..].to_vec()).expect("a picture");
            let mean = |k: usize| blocks.iter().map(|c| f32::from(c[k])).sum::<f32>() / blocks.len() as f32;
            (mean(1), mean(2) / mean(0), all.grass(home, [104, 174, 72], 0.0))
        };
        let [spring, summer, winter, thaw] = [0, 9, 21, 24].map(&mut of);
        assert!(winter.0 > summer.0 * 1.25 && winter.1 > summer.1 * 1.2, "{summer:?} {winter:?}");
        let own = summer.2.iter().zip([104u8, 174, 72]).all(|(v, own)| v.abs_diff(own) < 4);
        assert!(own, "in summer grass has its own colour: {summer:?}");
        assert!(winter.2[2] > 180 && spring.2 != summer.2, "{spring:?} {winter:?}");
        // A new world is green from the start. Only a year later there is a winter to thaw.
        let green = |[r, g, b]: [u8; 3]| g > r.saturating_add(20) && g > b.saturating_add(60);
        assert!(green(spring.2) && !green(thaw.2) && spring.1 < thaw.1, "{spring:?} {thaw:?}");
    }

    #[test]
    fn nobody_waits_for_a_picture() {
        let mut all = Glimpses::default();
        let home = |seed| Home { seed, land: 1, x: 40, day: 0 };
        assert!(all.of(home(1), 0.0).is_none());
        // Somebody types: the world they stop at comes up, the others are let go.
        for seed in 2..20 {
            assert!(all.of(home(seed), 0.0).is_none());
        }
        let begun = std::time::Instant::now();
        while all.of(home(19), 1.0).is_none() {
            assert!(begun.elapsed().as_secs() < 60);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // It comes up softly.
        let up = |all: &mut Glimpses, time| all.of(home(19), time).map(|v| v.1);
        assert_eq!((up(&mut all, 1.0), up(&mut all, 2.0)), (Some(0.0), Some(1.0)));
    }
}
