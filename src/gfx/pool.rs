//! What there is to see in standing water besides the water: weeds on the bed of ponds, lakes, rivers and the sea, and
//! fish that pass as shadows. They are worked out from the place and the time alone, and nobody can touch either.
use super::atlas::{Atlas, Spr};
use super::camera::PX;
use super::canvas::{Rgb, mix};
use super::ice::Sheets;
use super::renderer::Look;
use super::scene::Frame;
use crate::sim::ice::is_ice;
use crate::sim::rng::hash2;
use crate::sim::waters::{Kind, Water};
use crate::sim::world::World;

/// Rows looked at for a bed, and pixels in one joint of a weed.
const DEEPEST: i32 = 16;
const JOINT: f32 = 3.0;
const GREEN: [Rgb; 3] = [[126, 186, 92], [168, 196, 88], [98, 174, 130]];
const WITHERED: Rgb = [176, 150, 96];
const SHADOW: Rgb = [4, 7, 10];
const BACK: Rgb = [96, 122, 124];

/// Drawn as what lies behind, in the shade of the ground around it.
fn behind(c: Rgb) -> Look {
    Look { color: [c[0], c[1], c[2], 128], ..Default::default() }
}
fn part(x: i32, salt: i32) -> f32 {
    (hash2(x, salt) & 1023) as f32 / 1023.0
}
/// The first ground under the water of a column.
fn bed(w: &World, x: i32, level: i32) -> i32 {
    let firm = |y: &i32| w.solid(x, *y) && !is_ice(w.get(x, *y));
    (level..level + DEEPEST).find(firm).unwrap_or(level + DEEPEST)
}

impl Frame {
    pub(super) fn pool(
        &mut self,
        w: &World,
        at: &Atlas,
        ice: &Sheets,
        view: (i32, i32, i32, i32),
        time: f32,
    ) {
        let (x0, nx) = (view.0, view.2);
        for k in w.waters_near(x0, x0 + nx).into_iter().filter(|k| k.kind != Kind::Spring) {
            for x in (k.x - k.half).max(x0)..=(k.x + k.half).min(x0 + nx) {
                self.weeds(w, at.white, ice, &k, x, time);
            }
            for i in 0..(k.half / 5).clamp(1, 9) {
                self.fish(w, at.white, ice, &k, i, time);
            }
        }
    }
    /// Weeds grow in patches. They stand tall in summer, and brown and low under the ice.
    fn weeds(&mut self, w: &World, white: Spr, ice: &Sheets, k: &Water, x: i32, time: f32) {
        let ground = bed(w, x, k.level);
        let deep = (ground - k.level) as f32 * PX;
        if deep < 2.0 * PX || w.liquid(x, ground - 1).0 < 60 || part(x.div_euclid(5), 211) > 0.6 {
            return;
        }
        let full = 0.45 + 0.55 * w.now.leaf;
        for b in 0..=(hash2(x, 212) % 3) as i32 {
            let own = |salt: i32| part(x * 7 + b, salt);
            let tall = (deep * (0.30 + 0.45 * own(213)) * full).min(deep - ice.under(x) - 4.0).min(58.0);
            let joints = (tall / JOINT) as i32;
            let green = mix(WITHERED, GREEN[(own(214) * 2.99) as usize], full * full);
            let foot = x as f32 * PX + 1.0 + own(215) * 14.0;
            for j in 0..joints {
                let up = j as f32 / joints as f32;
                let sway =
                    (time * 0.8 + foot * 0.07 + up * 2.2).sin() * 3.4 * up * up + (own(216) - 0.5) * 7.0 * up;
                let c = mix(mix(green, [16, 22, 26], 0.55), green, up);
                let y = ground as f32 * PX - (j + 1) as f32 * JOINT;
                let x = (foot + sway).round();
                self.world.rect(white, x, y, if up < 0.4 { 2.0 } else { 1.0 }, JOINT, behind(c));
                // Leaves that point up, on both sides in turn. Some weeds are only a ribbon.
                if j % 2 == 0 && own(217) > 0.35 {
                    let side = if j % 4 == 0 { 1.0 } else { -1.0 };
                    let look = behind(mix(c, green, 0.6));
                    self.world.rect(white, x + side, y + 1.0, 1.0, 1.0, look);
                    self.world.rect(white, x + side * 2.0, y, 1.0, 1.0, look);
                    if up < 0.5 {
                        self.world.rect(white, x + side * 3.0, y - 1.0, 1.0, 1.0, look);
                    }
                }
            }
        }
    }
    /// A fish goes to and fro along its own way, and rests where it turns.
    fn fish(&mut self, w: &World, white: Spr, ice: &Sheets, k: &Water, i: i32, time: f32) {
        let own = |salt: i32| part(k.x * 13 + i, salt);
        let long = 12.0 + own(221) * own(227) * 14.0;
        let pace = 0.05 + 0.06 * own(222);
        let turn =
            |t: f32| (t * pace + own(223) * 6.3).sin() + 0.35 * (t * pace * 2.7 + own(224) * 6.3).sin();
        let room = (k.half as f32 - 1.5) * PX;
        let mid = (k.x as f32 + 0.5) * PX;
        let x = mid + turn(time) * room / 1.35;
        let speed = (turn(time + 0.05) - turn(time - 0.05)) * 10.0 * room / 1.35;
        let column = (x / PX).floor() as i32;
        let top = k.level as f32 * PX + ice.under(column).max(5.0) + 4.0;
        let low = bed(w, column, k.level) as f32 * PX - 6.0;
        if top > low || w.liquid(column, (low / PX) as i32).0 < 60 {
            return;
        }
        let y = top
            + (low - top)
                * (0.5 + 0.5 * (time * pace * 1.7 + own(225) * 6.3).sin())
                * (0.35 + 0.65 * own(226));
        let (ahead, beat) = (if speed < 0.0 { -1.0 } else { 1.0 }, time * (2.0 + speed.abs() * 0.35));
        for n in 0..long as i32 {
            // From the nose to the tail, which swings.
            let u = n as f32 / long;
            let high = match u {
                _ if u > 0.92 => 5.0,
                _ if u > 0.84 => 3.0,
                _ => (long * 0.36 * (0.35 + u * 4.0).min(1.0) * (1.12 - u * 0.95)).max(1.0),
            };
            let bend = (beat - u * 3.0).sin() * u * u * 1.8;
            let (px, py) = ((x - ahead * n as f32).round(), (y + bend - high * 0.5).round());
            self.world.rect(white, px, py, 1.0, high.round(), behind(SHADOW));
            // Light from above along the back.
            if (0.12..0.7).contains(&u) {
                self.world.rect(white, px, py, 1.0, 1.0, behind(BACK));
            }
        }
    }
}
