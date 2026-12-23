//! The looks of cold and heat on people: a coat, a cap with ear flaps, mittens, and breath in the
//! air. The parts lie on the same grid as those in art.rs, so they fit every size and pose.
use super::atlas::Spr;
use super::canvas::{Canvas, Rgb, mix};
use super::renderer::{Batch, Look};
use crate::sim::db::{ItemId, item};
use glam::{Vec2, vec2};

/// Light grey, tinted per person.
const G: Rgb = [214, 210, 206];
pub(super) const FUR: Rgb = [238, 226, 204];
const HIDE: Rgb = [152, 104, 74];
const STRAW: Rgb = [228, 196, 116];

/// `w_coat` and `w_trim` for someone upright, the `sit` pair for someone down on the ground, where
/// a long hem would go through the floor.
pub const PARTS: [&str; 9] =
    ["w_coat", "w_trim", "w_coat_sit", "w_trim_sit", "w_sleeve", "w_cuff", "w_mitt", "w_cap", "w_flaps"];

pub fn part(name: &str) -> Option<Canvas> {
    let mut c = Canvas::new(16, 16);
    // The hem, and how wide the skirt is there.
    let (hem, out) = if name.ends_with("_sit") { (10.4, 0.4) } else { (12.8, 1.4) };
    match name {
        "w_coat" | "w_coat_sit" => {
            c.poly(&[(4.2, 1.6), (11.4, 1.6), (12.0 + out, hem), (4.0 - out, hem)], G);
            // Where it is closed, a little ahead of the middle, and a cord round the waist.
            c.line((9.4, 3.0), (9.8, hem - 0.6), 0.9, mix(G, [50, 36, 44], 0.42));
            c.rect(3, 8, 10, 1, mix(G, [50, 36, 44], 0.5));
        }
        "w_trim" | "w_trim_sit" => {
            c.oval(8.2, 2.0, 4.7, 1.5, FUR);
            let y = hem as i32 - 1;
            c.rect(3, y, 10, 2, FUR);
            let mut c = c.finish(1.2, true);
            for y in [5, 7] {
                c.px(8, y, FUR);
            }
            return Some(c);
        }
        "w_sleeve" => {
            c.line((8.0, 2.6), (8.0, 6.6), 4.0, G);
        }
        "w_cuff" => {
            c.oval(8.0, 7.3, 2.3, 1.1, FUR);
        }
        "w_mitt" => {
            c.oval(8.0, 9.4, 1.9, 1.7, G);
        }
        "w_cap" => {
            c.oval(7.4, 5.4, 5.2, 4.4, G);
            super::art::clip_below(&mut c, 6);
            c.line((7.6, 1.4), (8.8, 4.4), 1.0, mix(G, [255, 255, 255], 0.4));
        }
        "w_flaps" => {
            // A band of fur over the brow, a flap down over the ear and the hair behind it, and a
            // bobble.
            c.rect(2, 5, 12, 2, FUR);
            c.poly(&[(2.4, 6.4), (6.6, 6.4), (6.0, 12.0), (3.6, 11.6)], FUR);
            c.oval(6.6, 1.0, 1.7, 1.4, FUR);
        }
        _ => return None,
    }
    Some(c.finish(1.6, true))
}

/// The pictures in the pack and the Stores.
pub fn icon(id: ItemId) -> Canvas {
    let mut c = Canvas::new(16, 16);
    match id {
        item::WARM_COAT => {
            c.poly(
                &[(1.0, 5.0), (5.0, 2.0), (11.0, 2.0), (15.0, 5.0), (14.0, 11.0), (12.2, 10.4), (13.0, 15.0)],
                HIDE,
            );
            c.poly(&[(1.0, 5.0), (5.0, 2.0), (12.0, 9.0), (13.0, 15.0), (3.0, 15.0), (3.8, 10.4)], HIDE);
            c.poly(&[(1.0, 5.0), (4.6, 3.6), (4.2, 11.0), (1.8, 11.0)], mix(HIDE, [50, 30, 40], 0.18));
            c.poly(&[(15.0, 5.0), (11.4, 3.6), (11.8, 11.0), (14.2, 11.0)], mix(HIDE, [50, 30, 40], 0.18));
            c.line((8.4, 4.0), (8.4, 14.0), 0.9, mix(HIDE, [40, 24, 30], 0.6));
            c.oval(8.0, 2.6, 4.4, 1.7, FUR);
            c.rect(3, 13, 10, 2, FUR).rect(1, 10, 3, 2, FUR).rect(12, 10, 3, 2, FUR);
            c.rect(4, 9, 8, 1, mix(HIDE, [40, 24, 30], 0.5));
        }
        item::WARM_HAT => {
            c.oval(8.0, 7.4, 6.0, 5.2, [176, 70, 62]);
            super::art::clip_below(&mut c, 8);
            c.line((8.6, 3.0), (10.2, 6.6), 1.0, [222, 120, 100]);
            c.rect(1, 7, 14, 3, FUR);
            c.poly(&[(1.4, 9.0), (5.6, 9.0), (5.0, 14.6), (2.4, 14.2)], FUR);
            c.poly(&[(10.4, 9.0), (14.6, 9.0), (13.6, 14.2), (11.0, 14.6)], FUR);
            c.oval(8.0, 1.8, 1.9, 1.6, FUR);
        }
        _ => {
            c.oval(8.0, 10.6, 7.6, 2.6, STRAW);
            c.poly(&[(3.8, 10.2), (4.6, 5.0), (7.2, 3.6), (9.6, 3.8), (11.6, 5.2), (12.2, 10.2)], STRAW);
            c.rect(4, 8, 8, 2, [184, 70, 58]);
            let mut c = c.finish(1.6, true);
            for k in 0..5 {
                c.px(2 + k * 3, 11 + k % 2, [196, 160, 90]);
            }
            return c;
        }
    }
    c.finish(1.6, true)
}

/// Breath in cold air: a small cloud from the mouth at `p`, `u` of the way through one breath and
/// `k` strong. It hangs where it was breathed, so whoever walks leaves it behind. A few pixels
/// with a soft light round them: the light alone is lost before snow, the pixels alone look hard.
pub fn breath(
    (world, glow): (&mut Batch, &mut Batch),
    (white, soft): (Spr, Spr),
    p: Vec2,
    (dir, vel): (f32, Vec2),
    (u, k): (f32, f32),
) {
    const OUT: f32 = 0.6;
    // How late each bit leaves, how far it goes and how high it ends.
    const BITS: [(f32, f32, f32); 5] =
        [(0.0, 9.0, 3.0), (0.06, 7.0, 0.5), (0.14, 8.0, 5.0), (0.2, 5.0, 2.0), (0.3, 6.0, 0.0)];
    if u >= OUT || k <= 0.0 {
        return;
    }
    let u = u / OUT;
    for (n, (late, far, high)) in BITS.into_iter().enumerate() {
        let u = (u - late) / (1.0 - late);
        if u <= 0.0 {
            continue;
        }
        let ease = 1.0 - (1.0 - u) * (1.0 - u);
        let at = p + vec2(dir * (1.0 + ease * far), -ease * high) - vel * vec2(1.0, 0.3) * (u * 18.0);
        if n < 3 {
            let s = 4.0 + 8.0 * ease;
            let color = [206, 224, 246, (110.0 * k * (1.0 - u) * (u * 7.0).min(1.0)) as u8];
            glow.rect(soft, at.x - s * 0.5, at.y - s * 0.5, s, s, Look { color, ..Default::default() });
        }
        // Gone bit by bit, the sooner the milder the air.
        if u < 0.35 + 0.5 * k - n as f32 * 0.05 {
            let size = if n < 2 && u < 0.5 { 2.0 } else { 1.0 };
            let at = at.floor();
            let color = [236, 243, 252, 255];
            world.rect(white, at.x, at.y, size, size, Look { color, glow: 0.12, ..Default::default() });
        }
    }
}
