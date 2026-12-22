//! The Colony panel (T): renown, perks, goals and rooms. And the seal shrine's panel.
use super::hud::{goal_progress, renown_span};
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, TEAL, rect};
use super::screens::Panels;
use crate::gfx::renderer::Look;
use crate::sim::db::item_def;
use crate::sim::game::{Cmd, Game};
use crate::sim::renown::{data, perk};
use crate::sim::rooms::Kind;
use crate::sim::siege::KEYS;

impl Panels {
    pub(super) fn colony(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let (w, h) = (1120.0f32.min(p.w - 40.0), 600.0f32.min(p.h - 70.0));
        let f = rect((p.w - w) * 0.5, 58.0 + (p.h - 70.0 - h) * 0.5, w, h);
        p.panel(f);
        let r = &g.ext.renown;
        let lw = w * 0.5 - 30.0;
        let lx = f.x + 20.0;
        let tw = p.text(lx + 2.0, f.y + 14.0, 30.0, &format!("Renown {}", r.level), GOLD);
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
        let lines = [
            (format!("Kin {} of {cap}. Each level makes room for one more.", g.kin.len()), g.kin.len() < cap),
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

        // A perk to choose, or the perks taken.
        if r.offer.is_empty() {
            p.text(lx, y, 20.0, "Perks", GOLD);
            y += 24.0;
            if r.perks.is_empty() {
                y = p.para(lx, y, lw, "Reach a new level of renown to choose the first.", DIM);
            }
            for id in &r.perks {
                let Some(k) = perk(id) else { continue };
                let row = rect(lx, y, lw, 22.0);
                p.text(lx, y, 20.0, &k.label, INK);
                if p.hover(row) {
                    p.tip(k.label.clone(), GOLD);
                    p.tip(k.text.clone(), INK);
                }
                y += 22.0;
            }
        } else {
            let mine = g.may_choose_perk();
            p.text(lx, y, 20.0, if mine { "Choose a perk" } else { "The host chooses a perk" }, GOLD);
            y += 26.0;
            let cw = (lw - 16.0) / 3.0;
            for (i, id) in r.offer.iter().enumerate() {
                let Some(k) = perk(id) else { continue };
                let c = rect(lx + i as f32 * (cw + 8.0), y, cw, 150.0);
                p.card(c);
                p.text(c.x + 10.0, c.y + 8.0, 20.0, &k.label, GOLD);
                p.para(c.x + 10.0, c.y + 34.0, c.w - 20.0, &k.text, INK);
                if mine && p.primary(rect(c.x + 10.0, c.y + c.h - 40.0, c.w - 20.0, 32.0), "Choose", true) {
                    out.push(Cmd::Perk(i));
                }
            }
            y += 160.0;
        }
        y += 10.0;

        // The next goals.
        p.text(lx, y, 20.0, "Goals", GOLD);
        y += 24.0;
        for q in g.current_goals() {
            if y > f.y + f.h - 48.0 {
                break;
            }
            p.text(lx, y, 20.0, &q.text, INK);
            p.right(lx + lw, y, 20.0, &format!("+{}", q.points), GOLD);
            y += 20.0;
            if let Some((label, _)) = goal_progress(g, &q.test) {
                p.text(lx + 14.0, y, 20.0, &label, DIM);
                y += 20.0;
            }
            y = p.para(lx + 14.0, y, lw - 14.0, &q.hint, DIM) + 6.0;
        }
        let total = data().goals.len();
        let line = format!("{} of {total} goals reached", r.done.len());
        p.text(lx, f.y + f.h - 34.0, 20.0, &line, DIM);
        let record = format!("Deepest so far: {} fathoms", g.stats.max_depth.max(0));
        p.right(lx + lw, f.y + f.h - 34.0, 20.0, &record, TEAL);

        // Rooms, best first.
        let rx = lx + lw + 20.0;
        p.text(rx, f.y + 14.0, 30.0, "Rooms", GOLD);
        let rooms = &g.ext.rooms.list;
        let homes = format!("{} homes · {} beds in rooms", g.homes(), g.beds());
        p.right(f.x + f.w - 22.0, f.y + 22.0, 20.0, &homes, DIM);
        let v = rect(rx, f.y + 68.0, lw, f.h - 84.0);
        if rooms.is_empty() {
            p.para(
                rx,
                v.y,
                lw,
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

fn count(n: u32, what: &str) -> String {
    if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") }
}
