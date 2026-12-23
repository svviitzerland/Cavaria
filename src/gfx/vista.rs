//! The far country, painted once per strip on a worker thread, another one for every seed.
//!
//! First dice draw a plan from the seed (`plan.rs`): which horizon, which mountains, which trees, where water runs. Then it
//! is worked out as a landscape painter would: the land as a relief worn by water, the light that falls on it from the west
//! and from the east, and all that set down with a brush in a few tones. The same place always gives the same strips.

mod alps;
mod ash;
mod base;
mod brink;
mod brush;
mod cloud;
mod crag;
mod crest;
mod dunes;
mod edge;
mod fell;
mod fens;
mod firn;
mod floor;
mod heath;
mod massif;
mod mire;
mod moor;
mod plan;
mod plants;
mod relief;
mod sand;
mod stamp;
mod stone;
mod strew;
mod thorn;
mod tree;
mod vale;
mod verge;
mod waste;
mod water;
mod wild;
mod woods;

#[cfg(test)]
mod dry;
#[cfg(test)]
mod tests;

pub use brush::{Behind, Falls};

/// Size of every strip in art pixels. Strips repeat without a seam left and right.
pub const W: usize = 2048;
pub const H: usize = 320;
/// Strips of one country, from the farthest (0) to the nearest (4).
pub const LAYERS: usize = 5;

/// The last row of a strip.
const FOOT: f32 = (H - 1) as f32;

/// Which piece of far land. The same numbers always give the same picture, on every machine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Place {
    /// The seed of the world.
    pub seed: u64,
    /// 0 green woods, 1 snowfields, 2 red woods, 3 dunes, 4 heath, 5 fens, 6 high peaks, 7 ash fields.
    pub land: u8,
    /// Which stretch of the endless land, counted along x. Every stretch has a view of its own.
    pub stretch: i32,
}
impl Place {
    /// One number out of all three. Neighbours get numbers that have nothing in common.
    fn salt(self) -> u32 {
        let mut h = self.seed
            ^ (u64::from(self.land) << 56)
            ^ u64::from(self.stretch.cast_unsigned()).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (h ^ (h >> 31)) as u32
    }
}

pub struct Strip {
    /// Own colour (sRGB, in plain even daylight) and cover of each art pixel, row by row from the top.
    pub color: Vec<[u8; 4]>,
    /// Light on it from the west, light on it from the east (0 deep shade, 128 even, 255 full light),
    /// how readily snow lies there (0 never, 255 first), how much of it is leaf or grass that turns with the year.
    pub form: Vec<[u8; 4]>,
}

/// How a layer stands: `pace` share of the camera's way it moves, `foot` rows from the horizon down to its last row,
/// `haze` how much of it is lost in the air.
pub struct Stand {
    pub pace: f32,
    pub foot: f32,
    pub haze: f32,
}

pub fn stand(place: Place, layer: usize) -> Stand {
    match place.land {
        3 => return dunes::stand(place, layer),
        4 => return heath::stand(place, layer),
        5 => return fens::stand(layer),
        7 => return ash::stand(place, layer),
        _ => {}
    }
    if place.land == 6 {
        // The air up here is thin and clear.
        return Stand {
            pace: [0.02, 0.045, 0.10, 0.24, 0.48][layer],
            foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
            haze: [0.28, 0.20, 0.14, 0.08, 0.05][layer],
        };
    }
    // Dark woods at the end of the land need more air before them than snow and rock.
    let far = match plan::Horizon::of(place) {
        plan::Horizon::Ridges | plan::Horizon::Woods | plan::Horizon::Plain => 0.60,
        _ => 0.50,
    };
    Stand {
        pace: [0.02, 0.045, 0.10, 0.24, 0.48][layer],
        foot: [6.0, 26.0, 60.0, 112.0, 205.0][layer],
        haze: [far, 0.35, 0.21, 0.11, 0.06][layer],
    }
}
pub fn paint(place: Place, layer: usize) -> Strip {
    match place.land {
        3 => return dunes::paint(place, layer),
        7 => return ash::paint(place, layer),
        _ => {}
    }
    if let 4 | 5 = place.land {
        let mut strip =
            if place.land == 4 { heath::paint(place, layer) } else { fens::paint(place, layer) }.strip();
        if layer >= 3 {
            clear(&mut strip, 0.2);
        }
        return strip;
    }
    if place.land == 6 {
        let mut strip = alps::paint(place, layer).strip();
        one_side(&mut strip, [0.42, 0.38, 0.25, 0.15, 0.10][layer]);
        if layer >= 2 {
            clear(&mut strip, 0.12);
            snow_over(&mut strip, 0.0, [0.0, 0.0, 14.0, 20.0, 26.0][layer]);
        }
        return strip;
    }
    let plan = plan::Plan::new(place);
    let mut strip = match layer {
        0 => massif::paint(&plan.far),
        1 => massif::paint(&plan.ridge),
        2 => vale::paint(&plan.hills),
        3 => vale::paint(&plan.slopes),
        _ => edge::paint(&plan.edge),
    }
    .strip();
    if layer >= 2 {
        clear(&mut strip, if layer == 2 { 0.12 } else { 0.2 });
    }
    if place.land == 1 {
        // Low ridges need it most, a great mountain has shade enough of its own.
        let low = matches!(
            plan::Horizon::of(place),
            plan::Horizon::Ridges | plan::Horizon::Woods | plan::Horizon::Plain
        );
        one_side(&mut strip, [if low { 0.75 } else { 0.40 }, 0.65, 0.30, 0.15, 0.0][layer]);
        snow_over(&mut strip, [0.0, 0.25, 0.55, 0.42, 0.16][layer], [8.0, 12.0, 26.0, 30.0, 34.0][layer]);
    }
    strip
}
/// What stands near is seen clearly: more light and shade, more colour, and warm where the sun falls on it.
fn clear(strip: &mut Strip, by: f32) {
    for (c, f) in strip.color.iter_mut().zip(&mut strip.form) {
        let warm = by * base::smooth(0.50, 0.85, f32::from(f[0].max(f[1])) / 255.0);
        let own = [0, 1, 2].map(|i| f32::from(c[i]));
        let grey = own[0] * 0.3 + own[1] * 0.6 + own[2] * 0.1;
        for (i, sun) in [1.0 + 0.30 * warm, 1.0 + 0.10 * warm, 1.0 - 0.45 * warm].into_iter().enumerate() {
            c[i] = ((grey + (own[i] - grey) * (1.0 + by)) * sun).clamp(0.0, 255.0) as u8;
        }
        for v in &mut f[..2] {
            *v = (112.0 + (f32::from(*v) - 112.0) * (1.0 + by)).clamp(0.0, 255.0) as u8;
        }
    }
}
/// At noon both sides of a ridge get as much light, and white on white shows no shape. So the sun over the snow never
/// stands quite in the middle: what looks east keeps some shade all day, what looks west some light.
fn one_side(strip: &mut Strip, by: f32) {
    for f in &mut strip.form {
        let turn = by * (f32::from(f[0]) - f32::from(f[1]));
        for v in &mut f[..2] {
            *v = (f32::from(*v) + turn).clamp(0.0, 255.0) as u8;
        }
    }
}
/// Snow on everything it can lie on. `frost` makes far woods and water pale. It throws light back into the shade, `back`
/// says how much: near things lie soft in it, far mountains keep one side in the light and one in the blue shade.
fn snow_over(strip: &mut Strip, frost: f32, back: f32) {
    for (c, f) in strip.color.iter_mut().zip(&mut strip.form) {
        if Falls::told(*c, *f).is_some() {
            // No leaf ever falls here, so nobody sees the twigs behind it.
            (c[3], f[2]) = (if c[3] > 127 { 255 } else { 0 }, 140);
        }
        let lies = base::smooth(0.42, 0.62, f32::from(f[2]) / 255.0);
        for ((c, white), pale) in c.iter_mut().zip([212.0, 221.0, 234.0]).zip([146.0, 160.0, 178.0]) {
            *c = base::lerp(base::lerp(f32::from(*c), pale, frost), white, lies) as u8;
        }
        for v in &mut f[..2] {
            *v = base::lerp(f32::from(*v), back + (1.0 - back / 170.0) * f32::from(*v), lies) as u8;
        }
        f[3] = 0;
    }
}
pub fn clouds(seed: u64, layer: usize) -> Strip {
    cloud::paint(Place { seed, land: 0, stretch: 0 }.salt(), layer)
}
