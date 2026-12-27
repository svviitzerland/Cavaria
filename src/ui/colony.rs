//! The Colony panel (T): renown, perks, goals and rooms. And the seal shrine's panel.
use super::hud::{goal_progress, renown_span};
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, TEAL, rect};
use super::screens::Panels;
use crate::gfx::renderer::Look;
use crate::sim::db::{ItemId, item_def};
use crate::sim::game::{Cmd, Game};
use crate::sim::mind::Habit;
use crate::sim::renown::{Perk, data, perk};
use crate::sim::rooms::Kind;
use crate::sim::season::Season;
use crate::sim::siege::KEYS;
use crate::sim::trek::Stage;
use crate::sim::words::many;

impl Panels {
    pub(super) fn colony(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let (w, h) = (1120.0f32.min(p.w - 40.0), 600.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.panel(f);
        let r = &g.ext.renown;
        let lw = w * 0.5 - 30.0;
        let lx = f.x + 20.0;
        let tw =
            p.text(lx + 2.0, f.y + 14.0, 30.0, &p.lang.fill("Renown {level}", &[("level", &r.level)]), GOLD);
        let (from, to) = renown_span(g);
        let bar = rect(lx + tw + 18.0, f.y + 26.0, lw - tw - 120.0, 14.0);
        let k = if to > from { r.points.saturating_sub(from) as f32 / (to - from) as f32 } else { 1.0 };
        p.bar(bar, k, GOLD);
        p.right(lx + lw, f.y + 22.0, 20.0, &format!("{}/{to}", r.points), DIM);
        p.divider(f.x + 16.0, f.y + 58.0, f.w - 32.0);

        // What the next level brings, and whether it can.
        let mut y = f.y + 68.0;
        let free = g.free_bed().is_some();
        let cap = g.kin_cap();
        let people = if cap < data().kin_most {
            format!("Kin {} of {cap}. Each level makes room for one more.", g.kin.len())
        } else {
            format!("Kin {} of {cap}. No colony holds more. Levels bring gifts now.", g.kin.len())
        };
        let lines = [
            (people, g.kin.len() < cap || cap == data().kin_most),
            (
                if free {
                    "A bed is free in a room, ready for whoever comes next.".to_string()
                } else {
                    "No free bed in a room. Newcomers wait until there is one.".to_string()
                },
                free,
            ),
        ];
        for (t, ok) in lines {
            y = p.para(lx, y, lw, &t, if ok { INK } else { BAD }) + 2.0;
        }
        if r.coming > 0 {
            let t = format!("{} on the way, waiting for a bed.", count(r.coming, "newcomer"));
            y = p.para(lx, y, lw, &t, GOLD) + 2.0;
        }
        y += 8.0;

        // A perk to choose, when one is owed.
        if !r.offer.is_empty() {
            let mine = g.may_choose_perk();
            let more = if r.owed > 1 { format!(", {} to go", r.owed) } else { String::new() };
            let ask = if mine { "Choose a perk" } else { "The host chooses a perk" };
            p.text(lx, y, 20.0, &format!("{ask}{more}"), GOLD);
            y += 26.0;
            let cw = (lw - 16.0) / 3.0;
            for (i, id) in r.offer.iter().enumerate() {
                let Some(k) = perk(id) else { continue };
                let c = rect(lx + i as f32 * (cw + 8.0), y, cw, 176.0);
                p.card(c);
                p.text(c.x + 10.0, c.y + 8.0, 20.0, &p.clip(&k.label, c.w - 20.0), GOLD);
                let rank = r.rank(id);
                if rank > 0 {
                    p.text(c.x + 10.0, c.y + 28.0, 20.0, &format!("Rank {rank} to {}", rank + 1), GOOD);
                }
                let ty = c.y + if rank > 0 { 48.0 } else { 34.0 };
                p.para(c.x + 10.0, ty, c.w - 20.0, &k.text, INK);
                if p.hover(c) {
                    p.tip(k.label.clone(), GOLD);
                    p.tip(k.text.clone(), INK);
                    p.tip(gain(k, rank), GOOD);
                }
                if mine && p.primary(rect(c.x + 10.0, c.y + c.h - 40.0, c.w - 20.0, 32.0), "Choose", true) {
                    out.push(Cmd::Perk(i));
                }
            }
            y += 186.0;
        }

        // The next goals.
        p.text(lx, y, 20.0, "Goals", GOLD);
        y += 24.0;
        for q in g.current_goals() {
            if y > f.y + f.h - 72.0 {
                break;
            }
            p.text(lx, y, 20.0, &p.clip(&q.text, lw - 40.0), INK);
            p.right(lx + lw, y, 20.0, &format!("+{}", q.points), GOLD);
            y += 20.0;
            if let Some((label, _)) = goal_progress(g, &q.test) {
                p.text(lx + 14.0, y, 20.0, &label, DIM);
                y += 20.0;
            }
            y = p.para(lx + 14.0, y, lw - 14.0, &q.hint, DIM) + 6.0;
        }
        let more: u32 = r.chains.iter().map(|c| c.1).sum();
        let line = format!("{} goals reached. There are always more.", r.done.len() as u32 + more);
        p.text(lx, f.y + f.h - 34.0, 20.0, &line, DIM);
        let record = p.lang.fill("Deepest so far: {depth} fathoms", &[("depth", &g.stats.max_depth.max(0))]);
        p.right(lx + lw, f.y + f.h - 34.0, 20.0, &record, TEAL);

        // The right half: rooms, perks taken, or what the Kin are planning.
        let rx = lx + lw + 20.0;
        for (i, name) in ["Rooms", "Perks", "Plans"].into_iter().enumerate() {
            let c = rect(rx + i as f32 * 128.0, f.y + 16.0, 120.0, 32.0);
            if p.chip(c, name, usize::from(self.colony_tab) == i) {
                self.colony_tab = i as u8;
                self.scroll[1] = 0.0;
            }
        }
        let v = rect(rx, f.y + 68.0, lw, f.h - 84.0);
        match self.colony_tab {
            1 => self.perks(p, g, v),
            2 => plans(p, g, v, out),
            _ => {
                let homes =
                    p.lang.fill("{homes} homes · {beds} beds", &[("homes", &g.homes()), ("beds", &g.beds())]);
                p.right(f.x + f.w - 22.0, f.y + 22.0, 20.0, &homes, DIM);
                self.rooms(p, g, v);
            }
        }
    }

    /// Every perk taken, with its rank and what it adds up to.
    fn perks(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        const ROW: f32 = 66.0;
        let r = &g.ext.renown;
        if r.perks.is_empty() {
            p.para(v.x, v.y, v.w, "Reach a new level of renown to choose the first.", DIM);
            return;
        }
        let mut list: Vec<_> = r.perks.iter().filter_map(|id| perk(id)).map(|k| (r.rank(&k.id), k)).collect();
        list.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
        let mut sc = self.scroll[1];
        p.scroll(v, list.len() as f32 * ROW, &mut sc);
        self.scroll[1] = sc;
        for (i, (rank, k)) in list.into_iter().enumerate() {
            let y = v.y + i as f32 * ROW - sc;
            if y < v.y - 1.0 || y + ROW > v.y + v.h + 1.0 {
                continue;
            }
            let row = rect(v.x, y, v.w - 12.0, ROW - 4.0);
            let (hov, _) = p.row(row, false);
            p.text(row.x + 14.0, row.y + 2.0, 20.0, &k.label, GOLD);
            p.right(row.x + row.w - 10.0, row.y + 2.0, 20.0, &format!("Rank {rank}"), GOLD);
            p.text(row.x + 14.0, row.y + 21.0, 20.0, &p.clip(&k.text, row.w - 28.0), INK);
            let full = k.at(rank) / k.most * 100.0;
            p.text(row.x + 14.0, row.y + 40.0, 20.0, &format!("{full:.0}% of the most it can be"), GOOD);
            if hov {
                p.tip(k.label.clone(), GOLD);
                p.tip(k.text.clone(), INK);
                p.tip(gain(k, rank), GOOD);
            }
        }
    }

    fn rooms(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let rooms = &g.ext.rooms.list;
        if rooms.is_empty() {
            p.para(
                v.x,
                v.y,
                v.w,
                "No rooms yet. A room is a space closed in by walls, floor and roof, with a door or a ladder as the way in and a light inside. Its furniture says what it is: a bed makes a Bedroom, a Workbench a Workshop, a Store Chest a Storeroom. Press B to see them.",
                DIM,
            );
            return;
        }
        let mut list: Vec<_> = rooms.iter().collect();
        list.sort_by_key(|r| (std::cmp::Reverse(r.stars), r.kind as u8, r.min.1));
        let mut sc = self.scroll[1];
        p.scroll(v, list.len() as f32 * 64.0, &mut sc);
        self.scroll[1] = sc;
        for (i, room) in list.into_iter().enumerate() {
            let y = v.y + i as f32 * 64.0 - sc;
            if y < v.y - 1.0 || y + 64.0 > v.y + v.h + 1.0 {
                continue;
            }
            let row = rect(v.x, y, v.w - 12.0, 60.0);
            let (hov, _) = p.row(row, false);
            let c = room.kind.color();
            p.solid(rect(row.x, row.y, 5.0, row.h), c);
            let depth = g.world.depth_m(room.max.1 as f32);
            let at = if depth > 10 { format!("{depth} fathoms down") } else { "On the surface".to_string() };
            p.text(row.x + 14.0, row.y + 2.0, 20.0, room.kind.label(), c);
            let stars = "*".repeat(room.stars as usize);
            p.right(row.x + row.w - 10.0, row.y + 2.0, 20.0, &format!("{} {stars}", room.grade()), GOLD);
            let mut info = format!("{} tiles · {at}", room.area());
            if room.kind == Kind::Bedroom {
                let who: Vec<&str> = room
                    .beds
                    .iter()
                    .filter_map(|b| g.kin.iter().find(|k| k.bed == Some(*b)))
                    .map(|k| crate::sim::tales::short(&k.name))
                    .collect();
                let free = room.beds.len() - who.len();
                info = if who.is_empty() {
                    format!("{info} · {} free", count(free as u32, "bed"))
                } else {
                    format!("{info} · {}", who.join(", "))
                };
            }
            p.text(row.x + 14.0, row.y + 20.0, 20.0, &p.clip(&info, row.w - 30.0), INK);
            p.text(
                row.x + 14.0,
                row.y + 38.0,
                20.0,
                &p.clip(&room.kind.text(room.stars), row.w - 30.0),
                GOOD,
            );
            if hov {
                p.tip(format!("{} · {}", room.kind.label(), room.grade()), c);
                p.tip(room.kind.text(room.stars), GOOD);
                if room.wet {
                    p.tip("Water on the floor spoils it.", BAD);
                } else if room.stars < 3 {
                    p.tip("More space, two lights and nice things to look at raise its quality.", DIM);
                }
            }
        }
    }

    pub(super) fn seal(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let Some((idx, at)) = g.seal_here() else {
            self.open = None;
            return;
        };
        let f = rect((p.w - 640.0) * 0.5, (p.h - 360.0) * 0.5, 640.0, 360.0);
        p.panel(f);
        let name = g.world.places.iter().find(|q| (q.x, q.y) == at).map_or("The shrine", |q| q.name.as_str());
        let y = p.title(f, name);
        if g.is_open(idx) {
            p.para(f.x + 24.0, y, 590.0, "This seal is broken. What lies below is open.", GOOD);
            return;
        }
        let have = g.has_key(idx);
        let mut y = if let Some(key) = KEYS.get(idx) {
            let label = &item_def(*key).label;
            let want = format!("A seal holds the layer below shut. It takes the {label}.");
            let y = p.para(f.x + 24.0, y, 590.0, &want, INK) + 6.0;
            let (t, c) = if have {
                (format!("You have the {label}."), GOOD)
            } else {
                (format!("Make the {label} at a Forge. The Colony panel shows what it needs."), BAD)
            };
            p.para(f.x + 24.0, y, 590.0, &t, c) + 6.0
        } else {
            // A gate of the Below takes what the strata above it are made of.
            let want = "A gate holds the strata below shut. It takes these, from your pack or the Stores.";
            let mut y = p.para(f.x + 24.0, y, 590.0, want, INK) + 6.0;
            for (id, n) in g.seal_price(idx) {
                let has = g.have(id);
                p.sprite(p.at.items[id as usize], rect(f.x + 24.0, y - 2.0, 24.0, 24.0), Look::default());
                let line = format!("{} {}/{n}", item_def(id).label, has.min(n));
                p.text(f.x + 54.0, y, 20.0, &line, if has >= n { GOOD } else { BAD });
                y += 24.0;
            }
            let w = g.world.gate_warden(idx);
            p.para(f.x + 24.0, y + 4.0, 590.0, &format!("{} guards it. {}", w.label, w.line()), INK) + 6.0
        };
        let warn = if idx + 1 == KEYS.len() {
            "This is the last of the five seals. The Hush will come for the shrine with everything it has. Bring everyone. Under it lies the Below, and that has no end."
        } else {
            "When it is set, the Hush comes for the shrine, then its Warden. Stay close until it breaks. Bring Kin, torches and walls."
        };
        y = y.max(f.y + 150.0);
        p.para(f.x + 24.0, y, 590.0, warn, DIM);
        if p.primary(
            rect(f.x + 210.0, f.y + f.h - 62.0, 220.0, 42.0),
            if idx < KEYS.len() { "Set the key" } else { "Offer it" },
            have,
        ) {
            out.push(Cmd::Unseal);
            self.open = None;
        }
    }
}

/// Days before winter from which the panel says how the colony stands.
const WINTER_NEWS: u32 = 6;
fn winter_when(g: &Game) -> String {
    let now = &g.world.now;
    if now.season == Season::Winter {
        return format!("Winter for {} more.", count(now.until(Season::Spring), "day"));
    }
    format!("Winter in {}.", count(now.until(Season::Winter), "day"))
}
fn count(n: u32, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}

/// What one more rank of a perk is worth.
fn gain(k: &Perk, rank: u32) -> String {
    let part = |n: u32| (k.at(n) / k.most * 100.0).round();
    if rank == 0 {
        format!("Can be taken again. The first rank gives {}% of the most it can be.", part(1))
    } else {
        format!("{}% of the most it can be now, {}% with one more rank.", part(rank), part(rank + 1))
    }
}

/// What the Kin are planning on their own, what they remember, and the switches for it.
fn plans(p: &mut Pen, g: &Game, v: Rect, out: &mut Vec<Cmd>) {
    let m = &g.ext.mind;
    let mine = g.may_choose_perk();
    let mut y = v.y;
    let habits = [
        ("Kin build rooms and dig for stone", Habit::Build, !m.no_build),
        ("Kin go on expeditions", Habit::Trek, !m.no_trek),
    ];
    for (label, h, on) in habits {
        let mut now = on;
        if mine {
            if p.toggle(rect(v.x, y + 6.0, v.w, 24.0), label, &mut now) {
                out.push(Cmd::Habit(h, now));
            }
        } else {
            p.text(v.x, y + 6.0, 20.0, label, INK);
            p.right(v.x + v.w, y + 6.0, 20.0, if on { "On" } else { "Off" }, DIM);
        }
        y += 34.0;
    }
    if !mine {
        p.text(v.x, y, 20.0, "Only the host can change these.", DIM);
        y += 22.0;
    }
    y += 6.0;
    let (hx, hy) = g.world.hearth;
    // Where something is from the first campfire, in plain words.
    let side = |x: i32| if x < hx { "west" } else { "east" };
    let place = |q: (i32, i32)| {
        let down = q.1 - hy;
        let deep = if down > 14 { format!(", {down} fathoms down") } else { String::new() };
        format!("{} paces {}{deep}", (q.0 - hx).abs(), side(q.0))
    };
    let head = |p: &mut Pen, y: &mut f32, t: &str| {
        p.text(v.x, *y, 20.0, t, GOLD);
        *y += 22.0;
    };
    head(p, &mut y, "Now");
    let mut now: Vec<String> = vec![];
    if let Some(s) = &m.site {
        let what = s.kind.label();
        now.push(format!("Building a {what}, {}. {} blocks to go.", place(s.at), m.site_left));
    }
    if let Some(d) = &m.mine {
        now.push(format!("Digging for stone, coal and ore, {}.", place(d.at)));
    }
    if let Some(t) = &m.trek {
        let n = count(t.who.len() as u32, "Kin").replace("Kins", "Kin");
        now.push(match t.stage {
            Stage::Pack => format!("{n} packing for an expedition {}.", t.aim.words(g)),
            Stage::Out => format!("{n} away {}, heading {}.", t.aim.words(g), place(t.goal)),
            Stage::Look => format!("{n} looking around, {}.", place(t.goal)),
            Stage::Back => format!("{n} coming home. {}", t.why),
        });
    }
    if g.world.now.until(Season::Winter) <= WINTER_NEWS && !g.ext.year.still {
        now.push(format!("{} {}", winter_when(g), g.winter_words()));
    }
    let amount = |(it, n): &(ItemId, u32)| format!("{n} {}", many(&item_def(*it).label, *n));
    let short: Vec<String> = g.lacking().iter().take(4).map(amount).collect();
    if !short.is_empty() {
        now.push(format!("The Stores are short of {}.", crate::sim::trek::list(&short)));
    }
    if now.is_empty() {
        now.push("Nothing of their own right now.".into());
    }
    for t in now {
        y = p.para(v.x + 14.0, y, v.w - 14.0, &t, INK) + 2.0;
    }
    y += 6.0;
    head(p, &mut y, "So far");
    let t = format!(
        "{} built, {} dug, {} back. Furthest from home: {} paces.",
        count(m.built, "room"),
        count(m.mines, "mine"),
        count(m.treks, "expedition"),
        m.far
    );
    y = p.para(v.x + 14.0, y, v.w - 14.0, &t, INK) + 8.0;
    head(p, &mut y, "What they remember");
    let bad = m.scars.iter().rev().map(|s| (format!("Keep away: {}, {}.", s.woe.text(), place(s.at)), BAD));
    let good = m.finds.iter().rev().map(|f| (format!("{} {}.", item_def(f.item).label, place(f.at)), GOOD));
    // The newest of both, as many as fit.
    let (bad, good): (Vec<_>, Vec<_>) = (bad.take(6).collect(), good.take(12).collect());
    if bad.is_empty() && good.is_empty() {
        p.para(v.x + 14.0, y, v.w - 14.0, "Nothing yet. They learn as they go.", DIM);
    }
    for (t, c) in bad.into_iter().chain(good) {
        if y > v.y + v.h - 22.0 {
            break;
        }
        p.text(v.x + 14.0, y, 20.0, &p.clip(&t, v.w - 20.0), c);
        y += 20.0;
    }
}
