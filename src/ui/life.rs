//! What life asks of the screen: a small prompt when a Kin wants something, a word about whom
//! you could help or bring together, the fight with a big fish, and how someone's body is doing.
use super::lang::Lang;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, Rgb, TEAL, rect};
use super::say;
use crate::gfx::acts::Life;
use crate::gfx::angling::strain;
use crate::gfx::camera::Camera;
use crate::gfx::landing::Catch;
use crate::gfx::renderer::Look;
use crate::sim::asks::{Ask, At, Want};
use crate::sim::db::{ItemId, item_def};
use crate::sim::fishing::{Mood, kilos, surface};
use crate::sim::game::Game;
use crate::sim::kin::Kin;
use crate::sim::life::{Tired, grade};
use crate::sim::tales::short;
use glam::{Vec2, vec2};

/// What was asked for that can be carried: the thing, how many you have, how many it takes.
fn wanted(g: &Game, a: &Ask) -> Vec<(ItemId, u32, u32)> {
    let have = |it: ItemId| g.player.bag.count(it);
    match a.want {
        Want::Item | Want::Food => vec![(a.it, have(a.it), a.n)],
        // Any one of these helps.
        Want::Remedy => {
            let cures = g.ill(a.who.0).map_or(&[][..], |q| &q.def().cures);
            cures.iter().take(3).map(|i| (*i, have(*i), 1)).collect()
        }
        _ => vec![],
    }
}

/// The prompt over whoever asks. It never takes the screen: E and X work while you go on. Once
/// you have agreed to bring something, a small one keeps count.
fn ask(p: &mut Pen, g: &Game, cam: &Camera, win: Vec2, taken: &mut Vec<Rect>) {
    let me = g.ext.me.as_ref().map(|m| m.id);
    let Some(a) = g.ext.life.ask.as_ref().filter(|a| Some(a.to) == me && a.at != At::Coming) else { return };
    let Some(k) = g.kin.iter().find(|k| k.id == a.by) else { return };
    let near = g.asking_me().is_some();
    let (waiting, give) = (a.at == At::Waiting, g.can_give(a));
    let things = wanted(g, a);
    if waiting && !near || !waiting && things.is_empty() {
        return;
    }
    let yes = match a.want {
        _ if give => "Hand it over",
        Want::Settle => "Hear them out",
        Want::Race => "You are on",
        _ => "Agree",
    };
    let keys = waiting || give && near;
    let text = if waiting { say::rows(p, &format!("\"{}\"", p.lang.said(&a.line)), 300.0) } else { vec![] };
    let count = |t: &(ItemId, u32, u32)| format!("{}/{}", t.1, t.2);
    let icons = things.iter().map(|t| 28.0 + p.width(&count(t), 20.0) + 14.0).sum::<f32>() - 14.0;
    let foot = 34.0 + p.width(yes, 20.0) + if waiting { 60.0 + p.width("Not now", 20.0) } else { 0.0 };
    let foot = if keys { foot } else { 0.0 };
    let wide = text.iter().map(|l| p.width(l, 20.0)).fold(foot.max(icons), f32::max) + 28.0;
    let tall = 10.0
        + text.len() as f32 * 21.0
        + if things.is_empty() { 0.0 } else { 27.0 }
        + if keys { 29.0 } else { 0.0 }
        + if waiting { 6.0 } else { 0.0 };
    let head = cam.to_screen(k.body.pos - vec2(0.0, 1.95), win) / p.s;
    if head.x < -20.0 || head.x > p.w + 20.0 || head.y < -20.0 || head.y > p.h + 40.0 {
        return;
    }
    let want = say::Want { to: head, size: vec2(wide.ceil(), tall) };
    let r = say::settle(say::view(p), &[want], taken)[0];
    let r = rect(r.x.round(), r.y.round(), r.w, r.h);
    taken.push(r);
    say::plate(p, r, Some(head), 1.0);
    p.fill(rect(r.x + 2.0, r.y, r.w - 4.0, 2.0), [GOLD[0], GOLD[1], GOLD[2], 255]);
    let mut y = r.y + 6.0;
    for l in &text {
        p.centered(r.x + r.w * 0.5, y, 20.0, l, [INK[0], INK[1], INK[2], 255]);
        y += 21.0;
    }
    if !things.is_empty() {
        let mut x = r.x + (r.w - icons) * 0.5;
        for t in &things {
            p.sprite(p.at.items[t.0 as usize], rect(x, y + 1.0, 24.0, 24.0), Look::default());
            x += 28.0;
            x += p.text(x, y + 3.0, 20.0, &count(t), if t.1 >= t.2 { GOOD } else { [240, 178, 130] }) + 14.0;
        }
        y += 27.0;
    }
    if keys {
        y += 2.0;
        let mut x = r.x + (r.w - foot) * 0.5;
        x += p.keycap(x, y, "E", 255) + 8.0;
        x += p.text(x, y + 1.0, 20.0, yes, if give { GOOD } else { GOLD }) + 18.0;
        if waiting {
            x += p.keycap(x, y, "X", 255) + 8.0;
            p.text(x, y + 1.0, 20.0, "Not now", DIM);
        }
    }
    if waiting {
        let left = (a.until.saturating_sub(g.tick) as f32 / (50.0 * 60.0)).clamp(0.0, 1.0);
        let bar = rect(r.x + 2.0, r.y + r.h - 3.0, (r.w - 4.0) * left, 3.0);
        p.fill(bar, [GOLD[0], GOLD[1], GOLD[2], 130]);
    }
}

/// What E would do for the people right here, besides talking.
pub fn hint(lang: Lang, g: &Game) -> Option<String> {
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
        return Some(lang.fill(
            "Give {name} the {thing}",
            &[("name", &(short(&k.name))), ("thing", &lang.tr(&item_def(s.id).label))],
        ));
    }
    let (a, b) = g.to_settle(me)?;
    let name = |id: u32| g.kin.iter().find(|k| k.id == id).map_or("", |k| short(&k.name));
    Some(lang.fill("Bring {a_name} and {b_name} together", &[("a_name", &name(a)), ("b_name", &name(b))]))
}

/// A bar with a dark edge, thin enough to sit over the world.
fn slim(p: &mut Pen, r: Rect, k: f32, c: Rgb) {
    p.fill(rect(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0), [18, 12, 12, 200]);
    p.fill(r, [58, 48, 48, 220]);
    p.fill(rect(r.x, r.y, (r.w * k.clamp(0.0, 1.0)).round(), r.h), [c[0], c[1], c[2], 255]);
}

/// The fight: how tight the line is over your head with your arms under it, and at the fish what
/// strength it has left. The first few times, words say what to do about it as well.
fn fight(p: &mut Pen, g: &Game, cam: &Camera, win: Vec2, tips: bool) {
    let Some(l) = g.ext.nature.line else { return };
    let Some(f) = l.fight else { return };
    let me = cam.to_screen(g.player.body.pos - vec2(0.0, 2.3), win) / p.s;
    let w = 132.0;
    let jolt = if f.ten > 0.88 * f.holds() { (p.time * 60.0).sin() * 1.5 } else { 0.0 };
    let r = rect((me.x - w * 0.5 + jolt).round(), (me.y - 34.0).round(), w, 12.0);
    slim(p, r, f.ten, strain(f.ten));
    // Where it starts to be dangerous. A line the ice has worn takes less.
    p.fill(rect((r.x + w * 0.85 * f.holds()).round(), r.y - 2.0, 2.0, r.h + 4.0), [255, 120, 96, 255]);
    let tired = if f.arms < 0.3 { [240, 140, 110] } else { [226, 200, 160] };
    slim(p, rect(r.x, r.y + 17.0, w, 5.0), f.arms, tired);
    // Over the fish and over the water it is in.
    let top = surface(&g.world, l.bobber).map_or(l.bobber.y, |y| y.min(l.bobber.y));
    let mut at = cam.to_screen(vec2(l.bobber.x, top), win) / p.s;
    // A long run may leave the screen: what to do about it stays on.
    at.x = at.x.clamp(60.0, (win.x / p.s - 60.0).max(60.0));
    at.y = at.y.clamp(100.0, (win.y / p.s - 20.0).max(100.0));
    let up = if f.mood == Mood::Jump { 66.0 } else { 44.0 };
    let r = rect((at.x - 40.0).round(), (at.y - up).round(), 80.0, 6.0);
    let c = [[150, 206, 236], [255, 196, 110], [255, 132, 96]][usize::from(f.size().min(2))];
    slim(p, r, f.sta, c);
    if !tips {
        return;
    }
    let next = f.warns();
    let tip = next.unwrap_or(f.mood).tip();
    let tip = match next.unwrap_or(f.mood) {
        _ if f.snagged() => "Right mouse: widen the hole",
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

/// What was landed, over its catcher: its name, its weight, and whether it is the best yet.
fn catch(p: &mut Pen, c: &Catch, g: &Game, cam: &Camera, win: Vec2) {
    let a = (c.plate() * 255.0) as u8;
    let own = g.ext.me.as_ref().map_or(0, |m| m.id) == c.who;
    let feet = if own { Some(g.player.body.pos) } else { None };
    let feet = feet.or_else(|| g.kin.iter().find(|k| k.id == c.who).map(|k| k.body.pos));
    let Some(feet) = feet.filter(|_| a > 0) else { return };
    let at = cam.to_screen(feet - vec2(0.0, if c.size > 0 { 3.1 } else { 2.2 }), win) / p.s;
    let y = (at.y - 14.0 - c.plate() * 8.0).max(48.0);
    let text = format!("{}, {}", p.lang.tr(&item_def(c.it).label), kilos(c.kg));
    p.centered(at.x, y, 20.0, &text, [250, 240, 214, a]);
    if c.best {
        p.centered(at.x, y - 22.0, 20.0, "The biggest yet", [GOLD[0], GOLD[1], GOLD[2], a]);
    }
}

/// Everything of life that lies over the world.
pub fn overlay(p: &mut Pen, g: &Game, cam: &Camera, win: Vec2, life: &Life, taken: &mut Vec<Rect>) {
    if g.player.dead > 0.0 {
        return;
    }
    fight(p, g, cam, win, life.tips);
    for c in &life.catches {
        catch(p, c, g, cam, win);
    }
    if g.ext.nature.line.is_none_or(|l| l.fight.is_none()) {
        ask(p, g, cam, win, taken);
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
            p.tip(format!("{}: {} ({:.0})", p.lang.tr(n), p.lang.tr(grade(v)), v * 100.0), GOLD);
            p.tip(about, INK);
            p.tip(p.lang.fill("Training so far: {n}%", &[("n", &format!("{:.0}", train[i] * 100.0))]), DIM);
        }
    }
    y += 46.0;
    let ill = g.ill(k.id);
    let tired = g.tired(k);
    let line = match ill {
        Some(q) => (
            format!("{}: {}", p.lang.tr(&q.def().label), p.lang.tr(q.words())),
            if q.sev >= 45 { BAD } else { GOLD },
        ),
        None if tired >= Tired::Weary => (tired.text().to_string(), GOLD),
        None => (p.lang.fill("{tired}, and well", &[("tired", &tired.text())]), GOOD),
    };
    let t = p.clip(&line.0, dw);
    p.text(x, y, 20.0, &t, line.1);
    if let Some(q) = ill
        && p.hover(rect(x, y, dw, 22.0))
    {
        p.tip(q.def().label.clone(), GOLD);
        p.tip(q.def().text.clone(), INK);
        let c: Vec<&str> = q.def().cures.iter().map(|i| item_def(*i).label.as_str()).collect();
        p.tip(
            p.lang.fill("Helps: {things}. Hold it and press E beside them.", &[("things", &c.join(", "))]),
            TEAL,
        );
    }
    y + 28.0
}
