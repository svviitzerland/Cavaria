//! What people say, on small dark plates. A plate stays close above the head it belongs to, goes
//! where that person goes, never leaves the view and never lies on another.
use super::pen::{Pen, Rect, rect};
use crate::gfx::acts::Said;
use crate::gfx::camera::Camera;
use crate::gfx::fx::Word;
use glam::{Vec2, vec2};

/// Height of a row of words, and the room a plate leaves for its pointer.
const ROW: f32 = 19.0;
const FOOT: f32 = 8.0;
/// How wide words run before they wrap.
const WIDE: f32 = 236.0;
/// Between two plates.
const APART: f32 = 4.0;

/// A plate of this size wants to be right above `to`.
#[derive(Clone, Copy, Debug)]
pub struct Want {
    pub to: Vec2,
    pub size: Vec2,
}

fn touch(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.w + APART && b.x < a.x + a.w + APART && a.y < b.y + b.h + APART && b.y < a.y + a.h + APART
}

/// Where the plates go, the oldest first: side by side while each still points at its own head,
/// else the newer above the older. `taken` is what already has its place.
pub fn settle(view: Rect, want: &[Want], taken: &[Rect]) -> Vec<Rect> {
    let right = view.x + view.w;
    let keep = |x: f32, w: f32| x.min(right - w).max(view.x);
    let mut out: Vec<Rect> = want
        .iter()
        .map(|w| {
            let y = (w.to.y - w.size.y - FOOT).min(view.y + view.h - w.size.y).max(view.y);
            rect(keep(w.to.x - w.size.x * 0.5, w.size.x), y, w.size.x, w.size.y)
        })
        .collect();
    for _ in 0..6 {
        for i in 0..out.len() {
            for j in i + 1..out.len() {
                if !touch(&out[i], &out[j]) {
                    continue;
                }
                let (l, r) = if want[i].to.x <= want[j].to.x { (i, j) } else { (j, i) };
                let need = out[l].x + out[l].w + APART - out[r].x;
                // As far as the pointer still leaves the plate above its own head.
                let left = out[l].x - keep(want[l].to.x + 11.0 - out[l].w, out[l].w);
                let more = keep(want[r].to.x - 11.0, out[r].w) - out[r].x;
                let (left, more) = (left.max(0.0), more.max(0.0));
                if need > 0.0 && left + more >= need {
                    let k = need * left / (left + more);
                    out[l].x -= k;
                    out[r].x += need - k;
                }
            }
        }
    }
    for i in 0..out.len() {
        let mut r = out[i];
        let block = |r: &Rect, out: &[Rect]| {
            taken.iter().chain(&out[..i]).filter(|o| touch(o, r)).map(|o| o.y).reduce(f32::min)
        };
        while let Some(y) = block(&r, &out) {
            r.y = y - r.h - APART - 1.0;
        }
        // No room above: the nearest free spot there is.
        if r.y < view.y {
            let (x0, y0) = (out[i].x, out[i].y);
            let spots = (0..24).flat_map(|n| {
                let y = view.y + n as f32 * 12.0;
                [0.0, -0.5, 0.5, -1.05, 1.05, -2.1, 2.1].map(|k| vec2(keep(x0 + k * r.w, r.w), y))
            });
            let free = spots
                .filter(|s| s.y + r.h <= view.y + view.h)
                .filter(|s| block(&rect(s.x, s.y, r.w, r.h), &out).is_none())
                .min_by(|a, b| a.distance(vec2(x0, y0)).total_cmp(&b.distance(vec2(x0, y0))));
            let s = free.unwrap_or(vec2(x0, view.y));
            (r.x, r.y) = (s.x, s.y);
        }
        out[i] = r;
    }
    out
}

/// A small dark plate with its corners off, and a pointer down to the head it belongs to.
pub fn plate(p: &mut Pen, r: Rect, to: Option<Vec2>, a: f32) {
    let c = |k: f32| [24, 18, 14, (k * a) as u8];
    p.fill(rect(r.x + 2.0, r.y, r.w - 4.0, 2.0), c(222.0));
    p.fill(rect(r.x, r.y + 2.0, r.w, r.h - 4.0), c(222.0));
    p.fill(rect(r.x + 2.0, r.y + r.h - 2.0, r.w - 4.0, 2.0), c(222.0));
    let Some(to) = to else { return };
    let (x, foot) = (to.x.clamp(r.x + 8.0, r.x + r.w - 8.0).round(), r.y + r.h);
    for (n, w) in [10.0, 6.0, 2.0].into_iter().enumerate() {
        p.fill(rect(x - w * 0.5, foot + n as f32 * 2.0, w, 2.0), c(222.0));
    }
    // Pushed up over somebody else's: a thin thread leads back down.
    let long = to.y - foot - 8.0;
    if long > 3.0 {
        p.fill(rect(x - 1.0, foot + 6.0, 2.0, long), c(150.0));
    }
}

/// Where plates may lie: clear of the edges, the top line and the hotbar.
pub fn view(p: &Pen) -> Rect {
    rect(8.0, 36.0, p.w - 16.0, (p.h - 36.0 - 92.0).max(80.0))
}

fn fade(t: f32, life: f32) -> f32 {
    (t * 9.0).min((life - t) * 4.0).clamp(0.0, 1.0)
}

/// `text` in as few rows as fit, of about the same length: no word is left alone in the last.
pub fn rows(p: &Pen, text: &str, wide: f32) -> Vec<String> {
    let mut best = p.wrap(text, wide, 20.0);
    let mut w = wide;
    while best.len() > 1 && w > 80.0 {
        w -= 12.0;
        let v = p.wrap(text, w, 20.0);
        if v.len() > best.len() {
            break;
        }
        best = v;
    }
    best
}

/// Everything said just now: by people, and by the game about what the player does. Numbers that
/// fly off a blow stay bare.
pub fn words(p: &mut Pen, cam: &Camera, win: Vec2, list: &[Word], said: &[Said], taken: &[Rect]) {
    struct One<'a> {
        rows: Vec<String>,
        to: Vec2,
        color: [u8; 3],
        a: f32,
        by: Option<&'a Said>,
    }
    // Whoever is out of sight is out of earshot.
    let (wide, high) = (p.w, p.h);
    let near = |to: Vec2| to.x > -30.0 && to.x < wide + 30.0 && to.y > -10.0 && to.y < high + 40.0;
    let mut all: Vec<One> = vec![];
    for w in list {
        let to = cam.to_screen(w.at, win) / p.s;
        if !near(to) {
            continue;
        }
        if w.big {
            let rows = rows(p, &p.lang.said(&w.text), WIDE);
            all.push(One { rows, to, color: w.color, a: fade(w.t, w.life), by: None });
        } else {
            let a = ((w.t * 5.0).min((w.life - w.t) * 2.5).clamp(0.0, 1.0) * 255.0) as u8;
            let text = p.lang.said(&w.text);
            let half = p.width(&text, 20.0) * 0.5 + 6.0;
            let x = to.x.clamp(half, (p.w - half).max(half));
            p.centered(x, to.y - 20.0, 20.0, &text, [w.color[0], w.color[1], w.color[2], a]);
        }
    }
    for s in said {
        let to = cam.to_screen(s.at - vec2(0.0, s.up), win) / p.s;
        if near(to) {
            let rows = if s.typed {
                p.as_is(|p| rows(p, &s.text, WIDE))
            } else {
                rows(p, &p.lang.said(&s.text), WIDE)
            };
            all.push(One { rows, to, color: [250, 240, 214], a: fade(s.t, s.life), by: Some(s) });
        }
    }
    let want: Vec<Want> = all
        .iter()
        .map(|o| {
            let wide = o.rows.iter().map(|l| p.width(l, 20.0)).fold(12.0, f32::max);
            Want { to: o.to, size: vec2(wide.ceil() + 16.0, o.rows.len() as f32 * ROW + 6.0) }
        })
        .collect();
    let v = view(p);
    let mut at = settle(v, &want, taken);
    for ((r, o), w) in at.iter_mut().zip(&all).zip(&want) {
        let Some(s) = o.by else { continue };
        // Slides there, so nobody's words jump when somebody else speaks.
        let rest = vec2(w.to.x - w.size.x * 0.5, w.to.y - w.size.y - FOOT);
        let off = vec2(r.x, r.y) - rest;
        let (was, then) = s.off.get();
        let k = if s.t < 0.05 { 1.0 } else { 1.0 - (-24.0 * (s.t - then).max(0.0)).exp() };
        let now = was + (off - was) * k;
        s.off.set((now, s.t));
        r.x = (rest.x + now.x).min(v.x + v.w - r.w).max(v.x).round();
        r.y = (rest.y + now.y).min(v.y + v.h - r.h).max(v.y).round();
    }
    // The highest first: threads run down behind the plates below.
    let mut order: Vec<usize> = (0..all.len()).collect();
    order.sort_by(|a, b| at[*a].y.total_cmp(&at[*b].y));
    for i in order {
        let (o, r) = (&all[i], at[i]);
        plate(p, r, o.by.map(|_| o.to), o.a);
        let c = [o.color[0], o.color[1], o.color[2], (o.a * 255.0) as u8];
        for (n, l) in o.rows.iter().enumerate() {
            // Already in the right language, or a player's own words.
            p.as_is(|p| p.centered(r.x + r.w * 0.5, r.y + 2.0 + n as f32 * ROW, 20.0, l, c));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::atlas::Atlas;
    use crate::gfx::fx::Effects;
    use crate::gfx::renderer::Batch;
    use crate::sim::rng::Rng;
    use crate::ui::pen::Pointer;

    /// What is said far away is not written at the edge of the view.
    #[test]
    fn nobody_is_heard_from_out_of_sight() {
        let (at, win) = (Atlas::build(), vec2(1280.0, 720.0));
        let cam = Camera::new(vec2(100.0, 50.0));
        let drawn = |spots: &[Vec2]| {
            let mut fx = Effects::default();
            for s in spots {
                fx.word(*s, "A bedroom would fit here.".into(), [255; 3], 3.2, true);
            }
            fx.words.iter_mut().for_each(|w| w.t = 1.0);
            let mut out = Batch::default();
            let mut p = Pen::new(&at, &mut out, win, 1.0, Pointer::default(), 0.0);
            words(&mut p, &cam, win, &fx.words, &[], &[]);
            p.finish();
            out.0.len()
        };
        let none = drawn(&[]);
        assert!(drawn(&[vec2(100.0, 48.0)]) > none);
        assert_eq!(drawn(&[vec2(-60.0, 50.0), vec2(300.0, 50.0), vec2(100.0, 400.0)]), none);
    }

    /// However people stand, every line can be read: inside the view, over its own head where
    /// there is room, and never on top of another.
    #[test]
    fn no_line_leaves_the_view_or_lies_on_another() {
        let mut r = Rng::new(9);
        let view = rect(8.0, 36.0, 1264.0, 592.0);
        let (mut side, mut up, mut pairs) = (0, 0, 0);
        for _ in 0..3000 {
            let n = r.int(1, 6);
            let near = vec2(r.range(-20.0, 1300.0), r.range(20.0, 700.0));
            let want: Vec<Want> = (0..n)
                .map(|_| Want {
                    to: near + vec2(r.range(-160.0, 160.0), r.range(-30.0, 30.0)),
                    size: vec2(r.range(40.0, 250.0), [25.0, 44.0, 63.0][r.int(0, 3) as usize]),
                })
                .collect();
            let taken = [rect(near.x - 60.0, near.y - 90.0, 120.0, 40.0)];
            let taken = &taken[..usize::from(r.chance(0.4))];
            let got = settle(view, &want, taken);
            // Two with a step between them, clear of the edges: there is room for both.
            let room = |w: &Want| w.to.x > view.x + 250.0 && w.to.x < view.x + view.w - 250.0;
            let both = n == 2
                && taken.is_empty()
                && want.iter().all(room)
                && (want[0].to.x - want[1].to.x).abs() > 27.0;
            for (i, a) in got.iter().enumerate() {
                assert!(a.x >= view.x - 0.1 && a.x + a.w <= view.x + view.w + 0.1, "{a:?}");
                assert!(a.y >= view.y - 0.1 && a.y + a.h <= view.y + view.h + 0.1, "{a:?}");
                assert!(got[..i].iter().all(|b| !touch(a, b)), "{want:?} {got:?}");
                let low = a.y + a.h + FOOT + 0.5 >= want[i].to.y.min(view.y + view.h);
                assert!(low || !both, "{want:?} {got:?}");
                pairs += u32::from(both);
                side += u32::from(low);
                up += u32::from(!low);
            }
        }
        println!("{side} lines right over their head, {up} above somebody else's");
        assert!(pairs > 200 && side > up, "{pairs}");
        // Two people face to face speak side by side.
        let two = [180.0, 160.0].map(|w| vec2(w, 25.0));
        let want =
            [Want { to: vec2(600.0, 300.0), size: two[0] }, Want { to: vec2(650.0, 300.0), size: two[1] }];
        let got = settle(view, &want, &[]);
        assert!(got[0].y == got[1].y && got[0].x + got[0].w < got[1].x);
        assert!(got.iter().zip(&want).all(|(r, w)| w.to.x > r.x && w.to.x < r.x + r.w));
    }
}
