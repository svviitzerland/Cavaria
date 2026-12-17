//! The Kin panel: the colony's command centre. Who is doing what and why, their jobs, roles and
//! gear, a rally call, and the people on the road who would like to join.
use super::hud::item_tip;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, Rgb, TEAL, rect};
use super::screens::Panels;
use crate::gfx::renderer::Look;
use crate::gfx::scene::{CLOTH, HAIR, HATS, SKIN};
use crate::sim::colony::JOBS;
use crate::sim::game::{Cmd, Game};
use crate::sim::kin::{Kin, Role, SKILLS};

/// Short word and colour for an activity tag from `Game::doing`.
pub fn tag_style(tag: &str) -> (&'static str, Rgb) {
    match tag {
        "!" => ("Help!", BAD),
        "z" => ("Zz", [150, 168, 240]),
        "follow" => ("With you", GOLD),
        "guard" => ("Guard", [230, 150, 120]),
        "idle" => ("Idle", DIM),
        "dig" => ("Dig", [214, 170, 120]),
        "build" => ("Build", [226, 196, 140]),
        "wood" => ("Wood", [176, 140, 96]),
        "carry" => ("Carry", [200, 190, 160]),
        "farm" => ("Farm", GOOD),
        "cook" => ("Cook", [255, 170, 100]),
        "make" => ("Make", [236, 200, 120]),
        "light" => ("Light", [255, 214, 130]),
        "eat" => ("Eat", [255, 190, 120]),
        "sing" => ("Sing", TEAL),
        "chat" => ("Chat", [214, 190, 240]),
        _ => ("", INK),
    }
}

/// A small pill with the tag's word.
pub fn tag_pill(p: &mut Pen, x: f32, y: f32, tag: &str, alpha: u8) -> f32 {
    let (t, c) = tag_style(tag);
    if t.is_empty() {
        return 0.0;
    }
    let w = p.width(t, 20.0) + 12.0;
    p.fill(rect(x, y, w, 20.0), [20, 14, 32, (f32::from(alpha) * 0.85) as u8]);
    p.fill(rect(x, y, 3.0, 20.0), [c[0], c[1], c[2], alpha]);
    p.text_a(x + 7.0, y - 1.0, 20.0, t, [c[0], c[1], c[2], alpha]);
    w
}

/// Head and shoulders, drawn from the same parts and colours as in the world.
pub fn portrait(p: &mut Pen, r: Rect, look: u32, role: Role, grey: bool) {
    p.fill(r, [44, 34, 60, 255]);
    p.border(r, 2.0, [86, 70, 92, 255]);
    let h = look;
    let hair = HAIR[(h % 7) as usize];
    let skin = SKIN[(h >> 3) as usize % SKIN.len()];
    let shirt = CLOTH[(h >> 8 & 7) as usize];
    let hat = HATS[(h >> 14) as usize % HATS.len()];
    let accent = CLOTH[(h >> 21 & 7) as usize];
    let t = |c: [u8; 3]| {
        let c = if grey {
            [
                (u16::from(c[0]) + 120) as u8 / 2,
                (u16::from(c[1]) + 120) as u8 / 2,
                (u16::from(c[2]) + 134) as u8 / 2,
            ]
        } else {
            c
        };
        Look::tint(c)
    };
    let k = r.w / 16.0;
    // Shoulders, then the head on top.
    p.fill(
        rect(r.x + 3.0 * k, r.y + r.h - 4.0 * k, 10.0 * k, 4.0 * k - 2.0),
        [shirt[0], shirt[1], shirt[2], 255],
    );
    let head = rect(r.x + 1.0 * k, r.y + 1.5 * k, 14.0 * k, 14.0 * k);
    let part = |n: &str| p.at.parts[n];
    let soot = role == Role::Digger || (h >> 24).trailing_zeros() >= 2;
    let face = part(if soot { "k_head_soot" } else { "k_head" });
    p.sprite(face, head, t(skin));
    p.sprite(part("k_hair"), head, t(hair));
    let beard = match h >> 17 & 3 {
        1 => Some("k_beard0"),
        2 => Some("k_beard1"),
        3 if role != Role::Guard => Some("k_beard2"),
        _ => None,
    };
    if let Some(b) = beard {
        p.sprite(part(b), head, t(hair));
    }
    let (cap, c) = match role {
        Role::Grower => ("k_straw", [255; 3]),
        Role::Guard => ("k_helmet", [255; 3]),
        Role::Helper => ("k_knit", accent),
        _ => ("k_hardhat", hat),
    };
    p.sprite(part(cap), head, t(c));
    p.sprite(part("k_lamp"), head, Look::tint([255; 3]));
}

/// Three pips for a job priority: none, low, normal, high.
fn pips(p: &mut Pen, r: Rect, v: u8, hot: bool) {
    p.fill(r, if hot { [70, 54, 82, 255] } else { [30, 24, 44, 255] });
    p.border(r, 2.0, if hot { [255, 208, 120, 255] } else { [70, 56, 84, 255] });
    let col = match v {
        3 => GOLD,
        2 => INK,
        1 => [150, 140, 160],
        _ => [70, 60, 80],
    };
    let bx = r.x + r.w * 0.5 - 11.0;
    for i in 0..3u8 {
        let h = 6.0 + f32::from(i) * 5.0;
        let b = rect(bx + f32::from(i) * 8.0, r.y + r.h - 8.0 - h, 6.0, h);
        if i < v {
            p.solid(b, col);
        } else {
            p.fill(b, [60, 50, 72, 255]);
        }
    }
}
const PRIORITY: [&str; 4] = ["Off", "Low", "Normal", "High"];

fn needs(k: &Kin) -> [(&'static str, f32, Rgb); 4] {
    [
        ("Health", k.hp / k.max_hp(), [222, 84, 76]),
        ("Food", k.food / 100.0, [226, 168, 84]),
        ("Rest", k.rest / 100.0, [110, 150, 226]),
        ("Spirits", k.spirits / 100.0, [140, 210, 130]),
    ]
}
fn best_skill(k: &Kin) -> usize {
    (0..SKILLS.len()).max_by(|a, b| k.skills[*a].total_cmp(&k.skills[*b])).unwrap_or(0)
}

impl Panels {
    pub(super) fn kin(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let (w, h) = (1140.0f32.min(p.w - 40.0), 620.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.panel(f);
        p.text(f.x + 20.0, f.y + 10.0, 40.0, &format!("The Kin · {}", g.kin.len()), GOLD);
        let n = g.ext.wanderers.len();
        for (i, t) in ["Colony", &format!("Newcomers · {n}")].iter().enumerate() {
            if p.chip(
                rect(f.x + 210.0 + i as f32 * 156.0, f.y + 18.0, 148.0, 32.0),
                t,
                self.kin_tab == i as u8,
            ) {
                self.kin_tab = i as u8;
                self.scroll[0] = 0.0;
            }
        }
        // The rally call.
        let rally = g.ext.rally;
        let r = rect(f.x + f.w - 300.0, f.y + 18.0, 280.0, 32.0);
        let label = if rally { "Rally: all at the Hearth · On" } else { "Rally: everyone to the Hearth" };
        if p.chip(r, label, rally) {
            out.push(Cmd::Rally);
        }
        if p.hover(r) {
            p.tip("Rally", GOLD);
            p.tip("Everyone drops their work and gathers at the Hearth, where the fire protects them. Click again to send them back to work.", INK);
        }
        if self.kin_tab == 1 {
            self.newcomers(p, g, f, out);
            return;
        }
        let food = g.food_days();
        p.text(
            f.x + 20.0,
            f.y + 58.0,
            20.0,
            &format!("Food for {food:.1} days · {} beds · {} marked jobs", g.beds(), g.marks.len()),
            if food < 1.5 { BAD } else { DIM },
        );
        if g.kin.is_empty() {
            p.para(f.x + 20.0, f.y + 100.0, 600.0, "Nobody lives here yet. See Newcomers.", DIM);
            return;
        }
        self.roster(p, g, rect(f.x + 20.0, f.y + 86.0, 650.0, f.h - 100.0), out);
        let x = f.x + 690.0;
        self.kin = self.kin.min(g.kin.len() - 1);
        self.one(p, g, &g.kin[self.kin], rect(x, f.y + 58.0, f.x + f.w - 20.0 - x, f.h - 72.0), out);
    }

    /// One row per Kin: who, what they are doing, and their job priorities.
    fn roster(&mut self, p: &mut Pen, g: &Game, v: Rect, out: &mut Vec<Cmd>) {
        let jx = v.x + 300.0;
        let cw = 50.0;
        for (j, (name, desc)) in JOBS.iter().enumerate() {
            let cx = jx + j as f32 * cw + cw * 0.5;
            let hr = rect(cx - cw * 0.5, v.y, cw, 22.0);
            let on = p.hover(hr);
            p.centered(cx, v.y, 20.0, name, if on { [255, 226, 170, 255] } else { [206, 196, 208, 255] });
            if on {
                p.tip(*name, GOLD);
                p.tip(*desc, INK);
                p.tip("Click a cell to cycle: off, low, normal, high. Right-click goes back.", DIM);
            }
        }
        p.centered(jx + 5.0 * cw + 48.0, v.y, 20.0, "Follow", [206, 196, 208, 255]);
        let lv = rect(v.x, v.y + 26.0, v.w, v.h - 26.0);
        let rh = 56.0;
        let mut sc = self.scroll[0];
        p.scroll(lv, g.kin.len() as f32 * rh, &mut sc);
        self.scroll[0] = sc;
        for (i, k) in g.kin.iter().enumerate() {
            let y = lv.y + i as f32 * rh - sc;
            if y < lv.y - 1.0 || y + rh > lv.y + lv.h + 1.0 {
                continue;
            }
            let row = rect(lv.x, y, lv.w - 10.0, rh - 4.0);
            let body = rect(row.x, row.y, jx - row.x - 6.0, row.h);
            let (h, c) = p.hit(body);
            if c {
                self.kin = i;
            }
            let sel = self.kin == i;
            p.fill(
                row,
                if sel {
                    [74, 54, 68, 255]
                } else if h {
                    [56, 44, 70, 255]
                } else {
                    [36, 29, 52, 255]
                },
            );
            portrait(p, rect(row.x + 5.0, row.y + 5.0, 42.0, 42.0), k.look, k.role, k.muted > 0.0);
            p.text(row.x + 56.0, row.y + 2.0, 20.0, &k.name, if k.follow { GOLD } else { INK });
            let (what, tag) = g.doing(k);
            let tw = tag_pill(p, row.x + 56.0, row.y + 26.0, tag, 255);
            let what = p.clip(&what, body.w - 70.0 - tw);
            p.text(row.x + 62.0 + tw, row.y + 25.0, 20.0, &what, DIM);
            if h {
                p.tip(k.name.clone(), GOLD);
                p.tip(g.doing(k).0, INK);
                p.tip(format!("\"{}\"", k.thought), DIM);
            }
            for (j, v) in k.gear.jobs.iter().enumerate() {
                let cell = rect(jx + j as f32 * cw + 4.0, row.y + 5.0, cw - 8.0, 42.0);
                let (hot, c) = p.hit(cell);
                pips(p, cell, *v, hot);
                if hot {
                    p.tip(format!("{}: {}", JOBS[j].0, PRIORITY[*v as usize]), GOLD);
                    p.tip(JOBS[j].1, INK);
                }
                if c {
                    out.push(Cmd::SetJob(k.id, j, (*v + 1) % 4));
                } else if hot && p.p.rclick {
                    out.push(Cmd::SetJob(k.id, j, (*v + 3) % 4));
                    p.clicked = Some(false);
                }
            }
            let fb = rect(jx + 5.0 * cw + 6.0, row.y + 9.0, 86.0, 34.0);
            if p.chip(fb, if k.follow { "With you" } else { "Follow" }, k.follow) {
                out.push(Cmd::Follow(k.id));
            }
            let lb = rect(fb.x + fb.w + 6.0, fb.y, 64.0, 34.0);
            if k.downed <= 0.0 && p.chip(lb, "Lead", false) {
                out.push(Cmd::Take(k.id));
            }
            if p.hover(lb) {
                p.tip("Take the Lantern: steer this one yourself (Tab, or Alt+click them).", INK);
            }
            if p.hover(fb) {
                p.tip(
                    if k.follow {
                        "Click to send them back to work."
                    } else {
                        "Up to three Kin can come with you."
                    },
                    INK,
                );
            }
        }
    }

    /// Everything about the chosen Kin.
    fn one(&mut self, p: &mut Pen, g: &Game, k: &Kin, r: Rect, out: &mut Vec<Cmd>) {
        p.fill(r, [30, 23, 44, 255]);
        let (x, dw) = (r.x + 14.0, r.w - 28.0);
        portrait(p, rect(x, r.y + 12.0, 60.0, 60.0), k.look, k.role, k.muted > 0.0);
        let name = p.clip(&k.name, dw - 80.0);
        p.text(x + 72.0, r.y + 6.0, 30.0, &name, INK);
        p.text(
            x + 72.0,
            r.y + 40.0,
            20.0,
            &format!("{} · with the Kin since day {}", k.role.label(), k.joined),
            DIM,
        );
        // What they are doing, and why not something else.
        let (what, tag) = g.doing(k);
        let tw = tag_pill(p, x, r.y + 82.0, tag, 255);
        let what = p.clip(&what, dw - tw - 8.0);
        p.text(x + tw + 8.0, r.y + 81.0, 20.0, &what, INK);
        let mut y = r.y + 106.0;
        if !k.gear.stuck.is_empty() && tag != "idle" {
            let s = p.clip(&format!("Last held up: {}", k.gear.stuck), dw);
            p.text(x, y, 20.0, &s, BAD);
            y += 22.0;
        }
        let th = p.clip(&format!("\"{}\"", k.thought), dw);
        p.text(x, y, 20.0, &th, DIM);
        y += 28.0;
        // Needs.
        for (i, (n, v, c)) in needs(k).into_iter().enumerate() {
            let cx = x + (i % 2) as f32 * dw * 0.5;
            let cy = y + (i / 2) as f32 * 22.0;
            p.text(cx, cy, 20.0, n, DIM);
            let b = rect(cx + 62.0, cy + 5.0, dw * 0.5 - 76.0, 12.0);
            p.bar(b, v, c);
            if p.hover(rect(cx, cy, dw * 0.5, 22.0)) {
                p.tip(format!("{n} {:.0}%", v * 100.0), INK);
            }
        }
        y += 48.0;
        // Traits.
        for t in k.traits {
            let (n, d) = t.text();
            let w = p.text(x, y, 20.0, n, GOLD);
            let d = p.clip(d, dw - w - 10.0);
            p.text(x + w + 10.0, y, 20.0, &d, INK);
            y += 20.0;
        }
        y += 10.0;
        // Role presets.
        p.text(x, y, 20.0, "Role", DIM);
        p.text(x + 50.0, y, 20.0, k.role.text(), INK);
        y += 24.0;
        let bw = (dw - 4.0 * 6.0) / 5.0;
        for (i, role) in Role::ALL.iter().enumerate() {
            let b = rect(x + i as f32 * (bw + 6.0), y, bw, 30.0);
            if p.chip(b, role.label(), k.role == *role) && k.role != *role {
                out.push(Cmd::SetRole(k.id, *role));
            }
            if p.hover(b) {
                p.tip(role.label(), GOLD);
                p.tip(role.text(), INK);
                p.tip("Sets all job priorities at once.", DIM);
            }
        }
        y += 42.0;
        // Gear.
        p.text(x, y, 20.0, "Gear", DIM);
        y += 22.0;
        let gear = [("Tool", k.gear.tool), ("Weapon", k.gear.weapon), ("Garb", k.gear.garb)];
        for (i, (n, it)) in gear.iter().enumerate() {
            let s = rect(x + i as f32 * 52.0, y, 44.0, 44.0);
            if p.slot(s, it.map(|i| (i, 1)), false, false) {
                if let Some(id) = it {
                    item_tip(p, *id);
                    p.tip("Click to take it back.", GOOD);
                    if p.p.click {
                        out.push(Cmd::TakeGear(k.id, i as u8));
                        p.clicked = Some(true);
                    }
                } else {
                    p.tip(format!("No {}", n.to_lowercase()), GOLD);
                    p.tip(
                        "Hold one and click Give. Kin work and fight much better with the right things.",
                        INK,
                    );
                }
            }
        }
        let held = g.player.held();
        let label = match held {
            Some(s) => format!("Give {}", crate::sim::db::item_def(s.id).label),
            None => "Give what I'm holding".to_string(),
        };
        let gb = rect(x + 166.0, y + 6.0, dw - 166.0, 32.0);
        let label = p.clip(&label, gb.w - 16.0);
        if p.button(gb, &label, held.is_some()) {
            out.push(Cmd::Give(k.id));
        }
        if p.hover(gb) {
            p.tip(
                if held.is_some() {
                    "Tools, weapons and garb go in their slot; whatever they had comes back to you."
                } else {
                    "Choose a tool, weapon or garb on your hotbar first."
                },
                INK,
            );
        }
        y += 54.0;
        // Skills.
        for (i, s) in SKILLS.iter().enumerate() {
            let cx = x + (i % 3) as f32 * dw / 3.0;
            let cy = y + (i / 3) as f32 * 20.0;
            if cy + 20.0 > r.y + r.h {
                break;
            }
            p.text(cx, cy, 20.0, s, DIM);
            p.right(cx + dw / 3.0 - 16.0, cy, 20.0, &format!("{:.0}", k.skills[i].floor()), INK);
        }
    }

    fn newcomers(&mut self, p: &mut Pen, g: &Game, f: Rect, out: &mut Vec<Cmd>) {
        p.para(
            f.x + 20.0,
            f.y + 58.0,
            f.w - 40.0,
            "People on the road. Each morning a new group passes by. Invite one to stay.",
            DIM,
        );
        let ready = g.welcome().iter().all(|w| w.1);
        let why = g.welcome().iter().find(|w| !w.1).map(|w| w.0.clone());
        let n = g.ext.wanderers.len().max(1) as f32;
        let gap = 16.0;
        let cw = ((f.w - 40.0 - gap * (n - 1.0)) / n).min(360.0);
        let top = f.y + 88.0;
        let ch = 290.0f32.min(f.h - 300.0).max(220.0);
        for (i, k) in g.ext.wanderers.iter().enumerate() {
            let c = rect(f.x + 20.0 + i as f32 * (cw + gap), top, cw, ch);
            p.fill(c, [36, 29, 52, 255]);
            let x = c.x + 14.0;
            let w = cw - 28.0;
            portrait(p, rect(x, c.y + 12.0, 52.0, 52.0), k.look, k.role, false);
            let name = p.clip(&k.name, w - 64.0);
            p.text(x + 64.0, c.y + 12.0, 20.0, &name, INK);
            let b = best_skill(k);
            p.text(x + 64.0, c.y + 34.0, 20.0, &format!("Best at {} ({:.0})", SKILLS[b], k.skills[b]), GOOD);
            let mut y = c.y + 76.0;
            for t in k.traits {
                let (n, d) = t.text();
                p.text(x, y, 20.0, n, GOLD);
                y = p.para(x, y + 20.0, w, d, INK) + 4.0;
            }
            y += 4.0;
            p.text(x, y, 20.0, &format!("Would make a good {}", k.role.label()), TEAL);
            p.para(x, y + 20.0, w, k.role.text(), DIM);
            let b = rect(x, c.y + c.h - 46.0, w, 34.0);
            if p.button(b, &format!("Invite {}", crate::sim::songs::short(&k.name)), ready) {
                out.push(Cmd::Invite(i));
            }
            if p.hover(b)
                && let Some(w) = &why
            {
                p.tip("Not yet", BAD);
                p.tip(w.clone(), INK);
            }
        }
        if g.ext.wanderers.is_empty() {
            p.para(f.x + 20.0, top + 10.0, f.w - 40.0, "Nobody on the road today. Come back tomorrow.", DIM);
        }
        // What it takes.
        let mut y = top + ch + 16.0;
        p.text(f.x + 20.0, y, 20.0, "To welcome someone you need:", GOLD);
        y += 24.0;
        for (t, ok) in g.welcome() {
            p.check(f.x + 24.0, y + 3.0, ok);
            p.text(f.x + 48.0, y, 20.0, &t, if ok { INK } else { BAD });
            y += 22.0;
        }
        p.text(f.x + 20.0, y + 8.0, 20.0, "Other ways to find people:", GOLD);
        p.para(
            f.x + 20.0,
            y + 30.0,
            f.w - 40.0,
            "Silk Cocoons deep underground hold people the Hush wrapped up: press E beside one to cut them free, and they join for nothing. Each bell you ring makes room for two more Kin.",
            INK,
        );
    }
}
