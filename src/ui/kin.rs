//! The Kin panel: the colony's command centre. Who is doing what and why, their jobs, roles and
//! gear, a rally call, and the people on the road who would like to join.
use super::hud::item_tip;
use super::lang::Lang;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Icon, Pen, Rect, Rgb, TEAL, rect};
use super::screens::Panels;
use super::theme as th;
use crate::gfx::renderer::Look;
use crate::gfx::scene::{CLOTH, HAIR, HATS, SKIN};
use crate::sim::colony::JOBS;
use crate::sim::db::{ItemId, item};
use crate::sim::game::{Cmd, Game};
use crate::sim::kin::{Kin, Role, SKILLS, Task};

/// Short word and colour for an activity tag from `Game::doing`.
pub fn tag_style(tag: &str) -> (&'static str, Rgb) {
    match tag {
        "!" => ("Help!", BAD),
        "z" => ("Zz", [150, 168, 240]),
        "follow" => ("With you", GOLD),
        "guard" => ("Guard", [230, 150, 120]),
        "idle" => ("Idle", DIM),
        "player" => ("Player", [255, 214, 130]),
        "dig" => ("Dig", [214, 170, 120]),
        "build" => ("Build", [226, 196, 140]),
        "wood" => ("Wood", [176, 140, 96]),
        "carry" => ("Carry", [200, 190, 160]),
        "farm" => ("Farm", GOOD),
        "cook" => ("Cook", [255, 170, 100]),
        "make" => ("Make", [236, 200, 120]),
        "light" => ("Light", [255, 214, 130]),
        "eat" => ("Eat", [255, 190, 120]),
        "rest" => ("Rest", TEAL),
        "chat" => ("Chat", [230, 194, 150]),
        "ill" => ("Ill", [176, 214, 150]),
        _ => ("", INK),
    }
}

/// What a Kin someone else steers is up to: "Tesbro, digging".
fn steered(lang: Lang, k: &Kin, who: &str) -> String {
    let what = match k.task {
        Task::Dig(_) => "digging",
        Task::Chop(_) => "chopping",
        Task::Build(_) => "building",
        Task::Walk => "on the move",
        _ => "playing",
    };
    format!("{who}, {}", lang.tr(what))
}

/// A small pill with the tag's word.
pub fn tag_pill(p: &mut Pen, x: f32, y: f32, tag: &str, alpha: u8) -> f32 {
    let (t, c) = tag_style(tag);
    if t.is_empty() {
        return 0.0;
    }
    let w = p.width(t, 20.0) + 12.0;
    p.fill(rect(x, y, w, 20.0), th::a(th::WELL, (f32::from(alpha) * 0.85) as u8));
    p.fill(rect(x, y, 3.0, 20.0), [c[0], c[1], c[2], alpha]);
    p.text_a(x + 7.0, y - 1.0, 20.0, t, [c[0], c[1], c[2], alpha]);
    w
}

/// Head and shoulders, drawn from the same parts and colours as in the world.
pub fn portrait(p: &mut Pen, r: Rect, look: u32, role: Role, grey: bool) {
    p.solid(r, [58, 46, 36]);
    p.border(r, 2.0, th::a(th::LINE, 255));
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

/// The item that stands for each job in `JOBS`, so a row of toggles reads at a glance.
const JOB_ICONS: [ItemId; 5] =
    [item::PICK_WOOD, item::HAMMER_COPPER, item::BARLEY, item::STEW, item::AXE_WOOD];
const PRIORITY: [&str; 4] = ["Off", "Low", "Normal", "High"];

/// One job toggle: dark and faded when off, lit with one to three pips for its priority when on.
fn job_cell(p: &mut Pen, r: Rect, job: usize, v: u8, hot: bool) {
    let face = match v {
        0 => th::WELL,
        1 => [62, 48, 34],
        2 => [92, 68, 40],
        _ => [128, 92, 44],
    };
    let edge = if hot {
        INK
    } else if v == 3 {
        GOLD
    } else if v > 0 {
        th::RIM
    } else {
        th::LINE
    };
    p.solid(r, face);
    p.border(r, 2.0, th::a(edge, 255));
    let k = (r.w - 14.0).min(28.0);
    let ic = rect(r.x + (r.w - k) * 0.5, r.y + 4.0, k, k);
    let look =
        if v == 0 { Look { color: [120, 110, 100, 90], ..Default::default() } } else { Look::default() };
    p.sprite(p.at.items[JOB_ICONS[job] as usize], ic, look);
    for i in 0..3u8 {
        let b = rect(r.x + r.w * 0.5 - 11.0 + f32::from(i) * 8.0, r.y + r.h - 8.0, 6.0, 4.0);
        p.solid(b, if i < v { GOLD } else { [52, 40, 30] });
    }
}

/// A small action button with an icon: lit when `on`.
fn action(p: &mut Pen, r: Rect, icon: Icon, label: &str, on: bool, c: Rgb) -> bool {
    let (h, click) = p.hit(r);
    let face = if on {
        c.map(|v| (u16::from(v) * 2 / 5) as u8)
    } else if h {
        th::FACE_HOT
    } else {
        th::FACE
    };
    p.raised(r, face, if h || on { Some(c) } else { None });
    let w = p.width(label, 20.0) + 22.0;
    let x = r.x + (r.w - w) * 0.5;
    p.icon(icon, x, r.y + (r.h - 16.0) * 0.5, 16.0, th::a(if on || h { c } else { DIM }, 255));
    p.text(x + 22.0, r.y + (r.h - 22.0) * 0.5 - 1.0, 20.0, label, if on { c } else { INK });
    click
}

fn needs(k: &Kin) -> [(&'static str, f32, Rgb); 4] {
    [
        ("Health", k.hp / k.max_hp(), [214, 84, 72]),
        ("Food", k.food / 100.0, [222, 164, 78]),
        ("Rest", k.rest / 100.0, [104, 150, 214]),
        ("Spirits", k.spirits / 100.0, [140, 200, 120]),
    ]
}
fn best_skill(k: &Kin) -> usize {
    (0..SKILLS.len()).max_by(|a, b| k.skills[*a].total_cmp(&k.skills[*b])).unwrap_or(0)
}

/// Where the Kin panel's parts sit, shared with the tests.
pub struct KinLayout {
    pub frame: Rect,
    pub roster: Rect,
    pub detail: Rect,
    /// Height of one roster row, and the row's first job cell and action buttons, relative to the row.
    pub row_h: f32,
    pub jobs_x: f32,
    pub follow_x: f32,
    pub lead_x: f32,
    pub rally: Rect,
}
pub const CELL: f32 = 44.0;
pub const FOLLOW_W: f32 = 104.0;
pub const LEAD_W: f32 = 78.0;

impl KinLayout {
    pub fn new(w: f32, h: f32) -> Self {
        let (fw, fh) = (1140.0f32.min(w - 40.0), 620.0f32.min(h - 70.0));
        let frame = rect(((w - fw) * 0.5).round(), (58.0 + (h - 70.0 - fh) * 0.5).round(), fw, fh);
        let top = frame.y + 70.0;
        let dw = (fw * 0.33).clamp(320.0, 400.0);
        let detail = rect(frame.x + fw - 16.0 - dw, top, dw, frame.y + fh - 16.0 - top);
        let roster = rect(frame.x + 16.0, top + 32.0, detail.x - 16.0 - frame.x - 16.0, detail.h - 32.0);
        // Laid out from the right edge, so the actions are never cut off.
        let row_w = roster.w - 10.0;
        let lead_x = row_w - 8.0 - LEAD_W;
        let follow_x = lead_x - 6.0 - FOLLOW_W;
        let jobs_x = follow_x - 14.0 - 5.0 * CELL - 4.0 * 4.0;
        let rally = rect(frame.x + fw - 20.0 - 168.0, frame.y + 14.0, 168.0, 34.0);
        KinLayout { frame, roster, detail, row_h: 60.0, jobs_x, follow_x, lead_x, rally }
    }
}

impl Panels {
    pub(super) fn kin(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let l = KinLayout::new(p.w, p.h);
        let f = l.frame;
        p.panel(f);
        let tw = p.text(f.x + 22.0, f.y + 14.0, 30.0, "Kin", GOLD);
        p.text(f.x + 30.0 + tw, f.y + 22.0, 20.0, &g.kin.len().to_string(), DIM);
        p.divider(f.x + 16.0, f.y + 58.0, f.w - 32.0);
        let n = g.ext.wanderers.len();
        let tabs = [
            "Colony".to_string(),
            if n > 0 { p.lang.fill("Newcomers  {n}", &[("n", &n)]) } else { "Newcomers".into() },
        ];
        for (i, t) in tabs.iter().enumerate() {
            if p.chip(
                rect(f.x + 120.0 + i as f32 * 158.0, f.y + 14.0, 150.0, 34.0),
                t,
                self.kin_tab == i as u8,
            ) {
                self.kin_tab = i as u8;
                self.scroll[0] = 0.0;
            }
        }
        // The rally call.
        let rally = g.ext.rally;
        if action(p, l.rally, Icon::Flag, if rally { "Rallied" } else { "Rally" }, rally, GOLD) {
            out.push(Cmd::Rally);
        }
        if p.hover(l.rally) {
            p.tip("Rally", GOLD);
            p.tip("Everyone stops work and goes home to shelter. Click again to send them back.", INK);
        }
        if self.kin_tab == 1 {
            self.newcomers(p, g, f, out);
            return;
        }
        if g.kin.is_empty() {
            p.para(f.x + 22.0, f.y + 80.0, 600.0, "Nobody lives here yet. See Newcomers.", DIM);
            return;
        }
        self.roster(p, g, &l, out);
        self.kin = self.kin.min(g.kin.len() - 1);
        self.one(p, g, &g.kin[self.kin], l.detail, out);
    }

    /// One row per Kin: who, what they are doing, their jobs, and Follow and Lead.
    fn roster(&mut self, p: &mut Pen, g: &Game, l: &KinLayout, out: &mut Vec<Cmd>) {
        let v = l.roster;
        // Colony facts in the header, left of the rally button.
        let food = g.food_days();
        let facts = [
            (p.lang.fill("Marked {marks}", &[("marks", &g.marks.len())]), DIM),
            (p.lang.fill("Homes {homes}", &[("homes", &g.homes())]), DIM),
            (
                p.lang.fill("Food {food} days", &[("food", &format!("{food:.1}"))]),
                if food < 1.5 { BAD } else { DIM },
            ),
        ];
        let total: f32 = facts.iter().map(|(t, _)| p.width(t, 20.0) + 22.0).sum();
        let mut x = l.rally.x - 20.0;
        // On a narrow window they give way to the tabs.
        if x - total > l.frame.x + 440.0 {
            for (t, c) in facts {
                x -= p.width(&t, 20.0);
                p.text(x, l.rally.y + 6.0, 20.0, &t, c);
                x -= 22.0;
            }
        }
        let hy = v.y - 30.0;
        for (j, (name, desc)) in JOBS.iter().enumerate() {
            let cx = v.x + l.jobs_x + j as f32 * (CELL + 4.0) + CELL * 0.5;
            let hr = rect(cx - CELL * 0.5, hy, CELL, 22.0);
            let on = p.hover(hr);
            p.centered_in(cx, hy, CELL, p.lang.tr_in(name, "job"), th::a(if on { INK } else { DIM }, 255));
            if on {
                p.tip(p.lang.tr_in(name, "job"), GOLD);
                p.tip(*desc, INK);
                p.tip("Click a job to raise it: off, low, normal, high. Right-click lowers it.", DIM);
            }
        }
        let rh = l.row_h;
        let mut sc = self.scroll[0];
        p.scroll(v, g.kin.len() as f32 * rh, &mut sc);
        self.scroll[0] = sc;
        for (i, k) in g.kin.iter().enumerate() {
            let y = v.y + i as f32 * rh - sc;
            if y < v.y - 1.0 || y + rh > v.y + v.h + 1.0 {
                continue;
            }
            let row = rect(v.x, y, v.w - 10.0, rh - 4.0);
            let body = rect(row.x, row.y, l.jobs_x - 8.0, row.h);
            let (h, c) = p.hit(body);
            if c {
                self.kin = i;
            }
            p.row_bg(row, self.kin == i, h);
            portrait(p, rect(row.x + 8.0, row.y + 6.0, 44.0, 44.0), k.look, k.role, k.muted > 0.0);
            let room = body.w - 62.0;
            let name = p.clip(&k.name, room);
            let seat = g.seat(k.id);
            let color = seat.map_or(if k.follow { TEAL } else { INK }, |s| s.color);
            p.text(row.x + 62.0, row.y + 4.0, 20.0, &name, color);
            if let Some(s) = seat {
                // Someone else steers this Kin: no jobs or orders, just who and what.
                let tw = tag_pill(p, row.x + 62.0, row.y + 29.0, "player", 255);
                let what = p.clip(&steered(p.lang, k, &s.name), room - tw - 6.0);
                p.text(row.x + 68.0 + tw, row.y + 28.0, 20.0, &what, DIM);
                if h {
                    p.tip(k.name.clone(), s.color);
                    p.tip(p.lang.fill("Steered by {name}.", &[("name", &s.name)]), INK);
                }
                continue;
            }
            let (what, tag) = g.doing(k);
            let what = p.lang.said(&what);
            let tw = tag_pill(p, row.x + 62.0, row.y + 29.0, tag, 255);
            let short = p.clip(&what, room - tw - 6.0);
            p.text(row.x + 68.0 + tw, row.y + 28.0, 20.0, &short, DIM);
            if h {
                p.tip(k.name.clone(), GOLD);
                p.tip(what, INK);
                p.tip(format!("\"{}\"", p.lang.said(&k.thought)), DIM);
            }
            for (j, v) in k.gear.jobs.iter().enumerate() {
                let cell = rect(row.x + l.jobs_x + j as f32 * (CELL + 4.0), row.y + 6.0, CELL, CELL);
                let (hot, c) = p.hit(cell);
                job_cell(p, cell, j, *v, hot);
                if hot {
                    p.tip(
                        format!("{}: {}", p.lang.tr_in(JOBS[j].0, "job"), p.lang.tr(PRIORITY[*v as usize])),
                        GOLD,
                    );
                    p.tip(JOBS[j].1, INK);
                }
                if c {
                    out.push(Cmd::SetJob(k.id, j, (*v + 1) % 4));
                } else if hot && p.p.rclick {
                    out.push(Cmd::SetJob(k.id, j, (*v + 3) % 4));
                    p.clicked = Some(false);
                }
            }
            let fb = rect(row.x + l.follow_x, row.y + 10.0, FOLLOW_W, 36.0);
            let label = if k.follow { "With you" } else { "Follow" };
            if action(p, fb, Icon::Person, label, k.follow, TEAL) {
                out.push(Cmd::Follow(k.id));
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
            let lb = rect(row.x + l.lead_x, fb.y, LEAD_W, 36.0);
            if k.downed <= 0.0 {
                if action(p, lb, Icon::Lantern, "Lead", false, GOLD) {
                    out.push(Cmd::Take(k.id));
                }
                if p.hover(lb) {
                    p.tip("Lead", GOLD);
                    p.tip("Take the Lantern and steer this Kin yourself. Tab, or Alt+click them.", INK);
                }
            }
        }
    }

    /// Everything about the chosen Kin.
    fn one(&mut self, p: &mut Pen, g: &Game, k: &Kin, r: Rect, out: &mut Vec<Cmd>) {
        p.card(r);
        let (x, dw) = (r.x + 16.0, r.w - 32.0);
        let bottom = r.y + r.h - 8.0;
        portrait(p, rect(x, r.y + 16.0, 64.0, 64.0), k.look, k.role, k.muted > 0.0);
        let name = p.clip(&k.name, dw - 80.0);
        let seat = g.seat(k.id);
        p.text(x + 78.0, r.y + 14.0, 20.0, &name, seat.map_or(INK, |s| s.color));
        p.text(
            x + 78.0,
            r.y + 36.0,
            20.0,
            &p.lang.fill(
                "{role}  ·  day {joined}",
                &[("role", &p.lang.tr(k.role.label())), ("joined", &k.joined)],
            ),
            DIM,
        );
        // What they are doing, and what held them up.
        let (what, tag) = if let Some(s) = seat {
            (steered(p.lang, k, &s.name), "player")
        } else {
            let (what, tag) = g.doing(k);
            (p.lang.said(&what), tag)
        };
        let tw = tag_pill(p, x + 78.0, r.y + 60.0, tag, 255);
        let what = p.clip(&what, dw - 78.0 - tw - 6.0);
        p.text(x + 84.0 + tw, r.y + 59.0, 20.0, &what, INK);
        let mut y = r.y + 94.0;
        if !k.gear.stuck.is_empty() && tag != "idle" && seat.is_none() {
            let s = p.clip(&p.lang.fill("Held up: {stuck}", &[("stuck", &p.lang.said(&k.gear.stuck))]), dw);
            p.text(x, y, 20.0, &s, BAD);
            y += 22.0;
        } else if !k.gear.why.is_empty() && seat.is_none() {
            // Nobody asked for this: they say why.
            let s = p.lang.fill("Because {why}", &[("why", &p.lang.said(&k.gear.why))]);
            p.text(x, y, 20.0, &p.clip(&s, dw), TEAL);
            if p.hover(rect(x, y, dw, 20.0)) {
                p.tip(s, INK);
            }
            y += 22.0;
        }
        if seat.is_none() {
            let th_ = p.clip(&format!("\"{}\"", p.lang.said(&k.thought)), dw);
            p.text(x, y, 20.0, &th_, DIM);
        }
        y += 32.0;
        // Needs.
        for (i, (n, v, c)) in needs(k).into_iter().enumerate() {
            let cx = x + (i % 2) as f32 * (dw * 0.5 + 8.0);
            let cy = y + (i / 2) as f32 * 24.0;
            p.text_in(cx, cy, 60.0, n, DIM);
            p.bar(rect(cx + 64.0, cy + 5.0, dw * 0.5 - 72.0, 12.0), v, c);
            if p.hover(rect(cx, cy, dw * 0.5, 22.0)) {
                p.tip(format!("{} {:.0}%", p.lang.tr(n), v * 100.0), INK);
            }
        }
        y += 54.0;
        // Traits, as names: the pointer tells the rest.
        let mut tx = x;
        for t in k.traits {
            let (n, d) = t.text();
            let w = p.width(n, 20.0) + 16.0;
            let b = rect(tx, y, w, 24.0);
            p.solid(b, th::ROW);
            p.border(b, 1.0, th::a(th::LINE, 255));
            p.text(b.x + 8.0, b.y, 20.0, n, GOLD);
            if p.hover(b) {
                p.tip(n, GOLD);
                p.tip(d, INK);
            }
            tx += w + 6.0;
        }
        y += 34.0;
        y = super::life::body(p, g, k, x, y, dw);
        // Another player's Kin takes no orders.
        if seat.is_some() {
            return;
        }
        // Role presets.
        p.text(x, y, 20.0, "Role", DIM);
        y += 24.0;
        // Each as wide as its word needs.
        let wide = Role::ALL.map(|r| p.width(r.label(), 20.0) + 16.0);
        let k_w = (dw - 4.0 * 6.0) / wide.iter().sum::<f32>();
        let mut bx = x;
        for (i, role) in Role::ALL.iter().enumerate() {
            let b = rect(bx, y, wide[i] * k_w, 30.0);
            bx += b.w + 6.0;
            if p.chip(b, role.label(), k.role == *role) && k.role != *role {
                out.push(Cmd::SetRole(k.id, *role));
            }
            if p.hover(b) {
                p.tip(role.label(), GOLD);
                p.tip(role.text(), INK);
                p.tip("Sets all their jobs at once.", DIM);
            }
        }
        y += 44.0;
        // Gear.
        p.text(x, y, 20.0, p.lang.tr_in("Gear", "worn"), DIM);
        y += 24.0;
        let gear = [("Tool", k.gear.tool), ("Weapon", k.gear.weapon), ("Garb", k.gear.garb)];
        for (i, (n, it)) in gear.iter().enumerate() {
            let s = rect(x + i as f32 * 50.0, y, 44.0, 44.0);
            if p.slot(s, it.map(|i| (i, 1)), false, false) {
                if let Some(id) = it {
                    item_tip(p, g, *id);
                    p.tip("Click to take it back.", GOOD);
                    if p.p.click {
                        out.push(Cmd::TakeGear(k.id, i as u8));
                        p.clicked = Some(true);
                    }
                } else {
                    p.tip(p.lang.fill("No {gear}", &[("gear", &n.to_lowercase())]), GOLD);
                    p.tip(
                        "Hold one and click Give. Kin work and fight much better with the right things.",
                        INK,
                    );
                }
            }
        }
        let held = g.player.held();
        let label = match held {
            Some(s) => {
                p.lang.fill("Give {thing}", &[("thing", &p.lang.tr(&crate::sim::db::item_def(s.id).label))])
            }
            None => "Give".to_string(),
        };
        let gb = rect(x + 164.0, y + 4.0, dw - 164.0, 36.0);
        let label = p.clip(&label, gb.w - 16.0);
        if p.primary(gb, &label, held.is_some()) {
            out.push(Cmd::Give(k.id));
        }
        if p.hover(gb) {
            p.tip(
                if held.is_some() {
                    "It goes in its slot. Whatever they had comes back to you."
                } else {
                    "Hold a tool, weapon or garb first."
                },
                INK,
            );
        }
        y += 50.0;
        // The rest of what they have on them.
        let pack = g.ext.packs.iter().find(|q| q.0 == k.id);
        let pack = pack.into_iter().flat_map(|q| q.1.bag.0.iter().flatten());
        let things: Vec<String> = pack
            .chain(&k.carry)
            .map(|s| {
                let l = p.lang.tr(&crate::sim::db::item_def(s.id).label);
                if s.n > 1 { format!("{} {l}", s.n) } else { l.to_string() }
            })
            .collect();
        if !things.is_empty() {
            let t = p.clip(&p.lang.fill("Pack: {things}", &[("things", &things.join(", "))]), dw);
            p.text(x, y, 20.0, &t, DIM);
            y += 24.0;
        }
        y += 10.0;
        // Skills: the best one lit.
        let best = best_skill(k);
        for (i, s) in SKILLS.iter().enumerate() {
            let cx = x + (i % 3) as f32 * dw / 3.0;
            let cy = y + (i / 3) as f32 * 22.0;
            if cy + 20.0 > bottom {
                break;
            }
            let c = if i == best && k.skills[i] >= 1.0 { GOLD } else { DIM };
            p.text_in(cx, cy, dw / 3.0 - 42.0, s, c);
            p.right(cx + dw / 3.0 - 14.0, cy, 20.0, &format!("{:.0}", k.skills[i].floor()), INK);
        }
    }

    fn newcomers(&mut self, p: &mut Pen, g: &Game, f: Rect, out: &mut Vec<Cmd>) {
        let _ = out;
        let head =
            "People on the road who have heard of the Kin. The first comes at the next level of renown.";
        p.text(f.x + 22.0, f.y + 70.0, 20.0, head, DIM);
        let n = g.ext.wanderers.len().max(1) as f32;
        let gap = 16.0;
        let cw = ((f.w - 40.0 - gap * (n - 1.0)) / n).min(360.0);
        let top = f.y + 100.0;
        let ch = 290.0f32.min(f.h - 300.0).max(220.0);
        for (i, k) in g.ext.wanderers.iter().enumerate() {
            let c = rect(f.x + 20.0 + i as f32 * (cw + gap), top, cw, ch);
            p.card(c);
            let x = c.x + 14.0;
            let w = cw - 28.0;
            portrait(p, rect(x, c.y + 12.0, 52.0, 52.0), k.look, k.role, false);
            let name = p.clip(&k.name, w - 64.0);
            p.text(x + 64.0, c.y + 12.0, 20.0, &name, INK);
            let b = best_skill(k);
            p.text(
                x + 64.0,
                c.y + 34.0,
                20.0,
                &p.lang.fill(
                    "Best at {skill} ({n})",
                    &[("skill", &SKILLS[b]), ("n", &format!("{:.0}", k.skills[b]))],
                ),
                GOOD,
            );
            let mut y = c.y + 76.0;
            for t in k.traits {
                let (n, d) = t.text();
                p.text(x, y, 20.0, n, GOLD);
                y = p.para(x, y + 20.0, w, d, INK) + 4.0;
            }
            y += 4.0;
            p.text(
                x,
                y,
                20.0,
                &p.lang.fill("Would make a good {role}", &[("role", &p.lang.tr(k.role.label()))]),
                TEAL,
            );
            p.para(x, y + 20.0, w, k.role.text(), DIM);
            if i == 0 {
                p.text(x, c.y + c.h - 34.0, 20.0, "Next to come", GOLD);
            }
        }
        if g.ext.wanderers.is_empty() {
            p.para(f.x + 20.0, top + 10.0, f.w - 40.0, "Nobody on the road today. Come back tomorrow.", DIM);
        }
        // What it takes.
        let mut y = top + ch + 16.0;
        p.text(f.x + 20.0, y, 20.0, "For someone to come", GOLD);
        y += 24.0;
        let cap = g.kin_cap();
        let need = [
            ("A new level of renown. Reach goals to earn it.".to_string(), g.ext.renown.coming > 0),
            ("A free bed in a room.".to_string(), g.free_bed().is_some()),
            (
                p.lang.fill(
                    "Room in the colony ({kin} of {cap} Kin).",
                    &[("kin", &g.kin.len()), ("cap", &cap)],
                ),
                g.kin.len() < cap,
            ),
        ];
        for (t, ok) in need {
            p.check(f.x + 24.0, y + 3.0, ok);
            p.text(f.x + 48.0, y, 20.0, &t, if ok { INK } else { BAD });
            y += 22.0;
        }
        p.text(f.x + 20.0, y + 8.0, 20.0, "Other ways", GOLD);
        p.para(
            f.x + 20.0,
            y + 30.0,
            f.w - 40.0,
            "Cut people free from Silk Cocoons deep below (press E). They need no renown, only a bed.",
            DIM,
        );
    }
}
