//! What life asks of the screen: a small prompt when a Kin wants something, a word about whom
//! you could help or bring together, the fight with a big fish, and how someone's body is doing.
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, Rgb, TEAL, rect};
use crate::gfx::angling::{Banner, strain};
use crate::gfx::renderer::Look;
use crate::gfx::scene::Camera;
use crate::sim::asks::{At, Want};
use crate::sim::db::item_def;
use crate::sim::fishing::{Mood, kilos};
use crate::sim::game::Game;
use crate::sim::kin::Kin;
use crate::sim::life::{Tired, grade};
use crate::sim::tales::short;
use glam::{Vec2, vec2};

/// The prompt over whoever asks. It never takes the screen: E and X work while you go on.
fn ask(p: &mut Pen, g: &Game, cam: &Camera, win: Vec2) {
    let Some(a) = g.asking_me() else { return };
    let Some(k) = g.kin.iter().find(|k| k.id == a.by) else { return };
    let give = g.can_give(a);
    let (yes, no) = match (a.at, a.want) {
        (At::Waiting, Want::Settle) => ("Hear them out", true),
        (At::Waiting, Want::Race) => ("You are on", true),
        (At::Waiting, _) if give => ("Hand it over", true),
        (At::Waiting, _) => ("Agree", true),
        _ if give => ("Hand it over", false),
        _ => return,
    };
    let text = p.wrap(&format!("\"{}\"", a.line), 300.0, 20.0);
    let waiting = a.at == At::Waiting;
    let lines = if waiting { text.len() } else { 0 };
    let keys = 34.0 + p.width(yes, 20.0) + if no { 60.0 + p.width("Not now", 20.0) } else { 0.0 };
    let wide = text.iter().take(lines).map(|l| p.width(l, 20.0)).fold(keys, f32::max) + 28.0;
    let tall = 16.0 + lines as f32 * 21.0 + 28.0 + if waiting { 5.0 } else { 0.0 };
    let at = cam.to_screen(k.body.pos - vec2(0.0, 2.0), win) / p.s;
    let x = (at.x - wide * 0.5).clamp(12.0, (p.w - wide - 12.0).max(12.0));
    let y = (at.y - tall - 62.0).clamp(66.0, (p.h - tall - 150.0).max(66.0));
    let r = rect(x, y, wide, tall);
    p.fill(r, [24, 18, 14, 226]);
    p.fill(rect(r.x, r.y, r.w, 2.0), [GOLD[0], GOLD[1], GOLD[2], 255]);
    let mut ty = r.y + 7.0;
    for l in text.iter().take(lines) {
        p.text(r.x + 14.0, ty, 20.0, l, INK);
        ty += 21.0;
    }
    ty += 3.0;
    let w = p.keycap(r.x + 14.0, ty, "E", 255);
    let mut kx = r.x + 14.0 + w + 8.0;
    kx += p.text(kx, ty + 1.0, 20.0, yes, if give { GOOD } else { GOLD }) + 18.0;
    if no {
        let w = p.keycap(kx, ty, "X", 255);
        p.text(kx + w + 8.0, ty + 1.0, 20.0, "Not now", DIM);
    }
    if waiting {
        let left = (a.until.saturating_sub(g.tick) as f32 / (50.0 * 60.0)).clamp(0.0, 1.0);
        p.fill(rect(r.x, r.y + r.h - 3.0, r.w * left, 3.0), [GOLD[0], GOLD[1], GOLD[2], 130]);
    }
}

/// What E would do for the people right here, besides talking.
pub fn hint(g: &Game) -> Option<String> {
    let me = g.player.body.center();
    if g.asking_me().is_some() {
        // The prompt over their head says it.
        return Some(String::new());
    }
    if let Some(s) = g.player.held()
        && let Some(k) = g
            .kin
            .iter()
            .find(|k| k.downed <= 0.0 && k.body.center().distance(me) < 2.8 && g.helps(k.id, s.id))
    {
        return Some(format!("Give {} the {}", short(&k.name), item_def(s.id).label));
    }
    let (a, b) = g.to_settle(me)?;
    let name = |id: u32| g.kin.iter().find(|k| k.id == id).map_or("", |k| short(&k.name));
    Some(format!("Bring {} and {} together", name(a), name(b)))
}

/// A bar with a dark edge, thin enough to sit over the world.
fn slim(p: &mut Pen, r: Rect, k: f32, c: Rgb) {
    p.fill(rect(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0), [18, 12, 12, 200]);
    p.fill(r, [58, 48, 48, 220]);
    p.fill(rect(r.x, r.y, (r.w * k.clamp(0.0, 1.0)).round(), r.h), [c[0], c[1], c[2], 255]);
}

/// The fight: how tight the line is over your head with your arms under it, and at the fish what
/// strength it has left and what to do about it.
fn fight(p: &mut Pen, g: &Game, cam: &Camera, win: Vec2) {
    let Some(l) = g.ext.nature.line else { return };
    let Some(f) = l.fight else { return };
    let me = cam.to_screen(g.player.body.pos - vec2(0.0, 2.3), win) / p.s;
    let w = 132.0;
    let jolt = if f.ten > 0.88 { (p.time * 60.0).sin() * 1.5 } else { 0.0 };
    let r = rect((me.x - w * 0.5 + jolt).round(), (me.y - 34.0).round(), w, 12.0);
    slim(p, r, f.ten, strain(f.ten));
    // Where it starts to be dangerous.
    p.fill(rect(r.x + w * 0.85, r.y - 2.0, 2.0, r.h + 4.0), [255, 120, 96, 255]);
    let tired = if f.arms < 0.3 { [240, 140, 110] } else { [226, 200, 160] };
    slim(p, rect(r.x, r.y + 17.0, w, 5.0), f.arms, tired);
    let mut at = cam.to_screen(l.bobber, win) / p.s;
    // A long run may leave the screen: what to do about it stays on.
    at.x = at.x.clamp(60.0, (win.x / p.s - 60.0).max(60.0));
    at.y = at.y.clamp(100.0, (win.y / p.s - 20.0).max(100.0));
    let up = if f.mood == Mood::Jump { 74.0 } else { 58.0 };
    let r = rect((at.x - 40.0).round(), (at.y - up).round(), 80.0, 6.0);
    let c = [[150, 206, 236], [255, 196, 110], [255, 132, 96]][usize::from(f.size().min(2))];
    slim(p, r, f.sta, c);
    let next = f.warns();
    let tip = next.unwrap_or(f.mood).tip();
    let tip = match next.unwrap_or(f.mood) {
        Mood::Run if next.is_none() => {
            if f.side > 0 {
                "Lean left"
            } else {
                "Lean right"
            }
        }
        _ => tip,
    };
    let blink = next.is_some() && (p.time * 9.0).sin() > 0.2;
    let col = if blink { [255, 244, 200, 255] } else { [244, 226, 176, 255] };
    let tw = p.width(tip, 20.0);
    p.fill(rect(at.x - tw * 0.5 - 7.0, r.y - 26.0, tw + 14.0, 21.0), [18, 12, 12, 190]);
    p.centered(at.x, r.y - 26.0, 20.0, tip, col);
}

/// What was landed, over the angler's head: the fish, its weight, and whether it is the best yet.
fn catch(p: &mut Pen, b: &Banner, g: &Game, cam: &Camera, win: Vec2) {
    let k = (b.t / 0.25).min(1.0);
    let out = ((b.long() - b.t) / 0.4).clamp(0.0, 1.0);
    let a = (out * 255.0) as u8;
    let pop = 1.0 + (1.0 - k) * 0.7;
    let at = cam.to_screen(g.player.body.pos - vec2(0.0, 2.2), win) / p.s;
    let size = [26.0, 48.0, 76.0][usize::from(b.size.min(2))] * pop;
    let y = (at.y - 30.0 - size - (1.0 - (1.0 - k) * (1.0 - k)) * 18.0).max(26.0);
    let l = Look { color: [255, 255, 255, a], ..Default::default() };
    p.sprite(p.at.items[b.it as usize], rect(at.x - size * 0.5, y, size, size), l);
    let name = &item_def(b.it).label;
    p.centered(at.x, y + size + 2.0, 20.0, &format!("{name}, {}", kilos(b.kg)), [250, 240, 214, a]);
    if b.best {
        p.centered(at.x, y - 22.0, 20.0, "The biggest yet", [GOLD[0], GOLD[1], GOLD[2], a]);
    }
}

/// Everything of life that lies over the world.
pub fn overlay(p: &mut Pen, g: &Game, cam: &Camera, win: Vec2, landed: Option<&Banner>) {
    if g.player.dead > 0.0 {
        return;
    }
    fight(p, g, cam, win);
    if let Some(b) = landed {
        catch(p, b, g, cam, win);
    }
    if g.ext.nature.line.is_none_or(|l| l.fight.is_none()) {
        ask(p, g, cam, win);
    }
}

/// The body lines of the Kin panel. Returns where the next thing goes.
pub fn body(p: &mut Pen, g: &Game, k: &Kin, x: f32, mut y: f32, dw: f32) -> f32 {
    let b = g.build_of(k);
    let train = g.training(k.id);
    let parts = [
        (
            "Strength",
            b.strength,
            "Harm dealt, blocks dug and how much they carry. Digging and building train it.",
        ),
        ("Stamina", b.stamina, "Pace, and how long before they tire. Walking trains it."),
        ("Health", b.constitution, "How illness takes them and how fast they mend. Good sleep trains it."),
    ];
    for (i, (n, v, about)) in parts.into_iter().enumerate() {
        let cx = x + i as f32 * dw / 3.0;
        p.text(cx, y, 20.0, n, DIM);
        let c = if v >= 1.06 {
            GOOD
        } else if v < 0.86 {
            BAD
        } else {
            INK
        };
        p.text(cx, y + 20.0, 20.0, grade(v), c);
        if p.hover(rect(cx, y, dw / 3.0 - 6.0, 42.0)) {
            p.tip(format!("{n}: {} ({:.0})", grade(v), v * 100.0), GOLD);
            p.tip(about, INK);
            p.tip(format!("Training so far: {:.0}%", train[i] * 100.0), DIM);
        }
    }
    y += 46.0;
    let ill = g.ill(k.id);
    let tired = g.tired(k);
    let line = match ill {
        Some(q) => (format!("{}: {}", q.def().label, q.words()), if q.sev >= 45 { BAD } else { GOLD }),
        None if tired >= Tired::Weary => (tired.text().to_string(), GOLD),
        None => (format!("{}, and well", tired.text()), GOOD),
    };
    let t = p.clip(&line.0, dw);
    p.text(x, y, 20.0, &t, line.1);
    if let Some(q) = ill
        && p.hover(rect(x, y, dw, 22.0))
    {
        p.tip(q.def().label.clone(), GOLD);
        p.tip(q.def().text.clone(), INK);
        let c: Vec<&str> = q.def().cures.iter().map(|i| item_def(*i).label.as_str()).collect();
        p.tip(format!("Helps: {}. Hold it and press E beside them.", c.join(", ")), TEAL);
    }
    y + 28.0
}
