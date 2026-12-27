//! The panel of a Hold of another clan: trade, favours, hiring, and how things stand with everyone.
use super::hud::item_tip;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, TEAL, rect};
use crate::gfx::renderer::Look;
use crate::sim::clans::{Ask, CLANS, ClanCmd, Hold, STEPS, TIERS, tier};
use crate::sim::db::{ItemId, item_def};
use crate::sim::game::{Cmd, Game};
use crate::sim::kin::SKILLS;

const TABS: [&str; 4] = ["Trade", "Requests", "Hire", "Relations"];

#[derive(Default)]
pub struct ClanView {
    tab: usize,
    scroll: [f32; 2],
}

fn row_fill(p: &mut Pen, r: Rect, h: bool) {
    p.solid(r, if h { super::theme::ROW_HOT } else { super::theme::ROW });
}

impl ClanView {
    pub fn draw(&mut self, p: &mut Pen, g: &Game, out: &mut Vec<Cmd>) {
        let (w, hh) = (1120.0f32.min(p.w - 40.0), 600.0);
        let f = rect((p.w - w) * 0.5, (p.h - hh) * 0.5 + 12.0, w, hh);
        p.panel(f);
        let Some((place, h)) = g.ext.clans.talk.and_then(|pl| Some((pl, g.ext.clans.hold(pl)?))) else {
            p.title(f, "Nobody here");
            return;
        };
        let c = h.clan as usize;
        let d = &CLANS[c];
        p.solid(rect(f.x + 3.0, f.y + 3.0, 6.0, f.h - 6.0), d.color);
        let name = &g.world.places[place as usize].name;
        p.text(f.x + 24.0, f.y + 12.0, 30.0, name, GOLD);
        let (temper, _) = d.temper.text();
        p.text(
            f.x + 24.0,
            f.y + 50.0,
            20.0,
            &p.lang.fill("A Hold of the {clan} · {temper}", &[("clan", &d.name), ("temper", &temper)]),
            d.color,
        );
        // How things stand.
        let trust = g.ext.clans.trust[c];
        let t = tier(trust) as usize;
        p.right(
            f.x + f.w - 24.0,
            f.y + 14.0,
            20.0,
            &p.lang.fill("{tier} · trust {trust}", &[("tier", &TIERS[t]), ("trust", &trust)]),
            d.color,
        );
        let (lo, hi) = (STEPS[t], STEPS.get(t + 1).copied().unwrap_or(100));
        let k = (trust - lo) as f32 / (hi - lo).max(1) as f32;
        let bar = rect(f.x + f.w - 224.0, f.y + 38.0, 200.0, 12.0);
        p.bar(bar, if t == 3 { 1.0 } else { k }, d.color);
        if p.hover(bar) {
            match TIERS.get(t + 1) {
                Some(n) => p.tip(
                    p.lang.fill(
                        "{more} more trust to be called {tier}",
                        &[("more", &(hi - trust)), ("tier", &n)],
                    ),
                    INK,
                ),
                None => p.tip("They would fight for you.", INK),
            }
            p.tip("Trade, favours and saving their Holds earn trust.", DIM);
        }
        let tally = g.ext.clans.tally[c];
        p.right(
            f.x + f.w - 24.0,
            f.y + 56.0,
            20.0,
            &p.lang.fill("On the tally: {tally}", &[("tally", &tally)]),
            INK,
        );

        let mut x = f.x + 24.0;
        for (i, n) in TABS.iter().enumerate() {
            let r = rect(x, f.y + 90.0, 132.0, 32.0);
            let on = self.tab == i;
            if p.chip(r, n, on) {
                self.tab = i;
                self.scroll = [0.0; 2];
            }
            x += 140.0;
        }
        let reach = g.clan_reach(place);
        if !reach {
            p.right(f.x + f.w - 24.0, f.y + 96.0, 20.0, "Too far away to deal with them.", BAD);
        }
        let body = rect(f.x + 24.0, f.y + 136.0, f.w - 48.0, f.h - 156.0);
        match self.tab {
            0 => self.trade(p, g, h, place, body, reach, out),
            1 => self.requests(p, g, place, body, reach, out),
            2 => self.hire(p, g, h, place, body, reach, out),
            _ => self.relations(p, g, body),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn trade(
        &mut self,
        p: &mut Pen,
        g: &Game,
        h: &Hold,
        place: u32,
        v: Rect,
        reach: bool,
        out: &mut Vec<Cmd>,
    ) {
        let c = h.clan as usize;
        let d = &CLANS[c];
        let t = g.ext.clans.tier(c);
        let tally = g.ext.clans.tally[c].max(0) as u32;
        let half = (v.w - 20.0) * 0.5;
        p.text(v.x, v.y, 20.0, "They offer", GOLD);
        p.right(v.x + half, v.y, 20.0, "Click to buy, shift for five", DIM);
        let rh = 44.0;
        let list = rect(v.x, v.y + 28.0, half, v.h - 60.0);
        let mut sc = self.scroll[0];
        p.scroll(list, d.wares.len() as f32 * rh, &mut sc);
        self.scroll[0] = sc;
        for (i, w) in d.wares.iter().enumerate() {
            let y = list.y + i as f32 * rh - sc;
            if y < list.y - 1.0 || y + rh > list.y + list.h + 1.0 {
                continue;
            }
            let r = rect(list.x, y, list.w - 10.0, rh - 4.0);
            let stock = h.stock.iter().find(|s| s.0 == w.id).map_or(0, |s| s.1);
            let price = g.ask_price(c, w.id);
            let open = w.tier <= t;
            let ok = open && reach && stock > 0 && price <= tally;
            let (hv, cl) = p.hit(r);
            row_fill(p, r, hv);
            let a = if open { 255 } else { 90 };
            let look = Look { color: [255, 255, 255, a], ..Default::default() };
            p.sprite(p.at.items[w.id as usize], rect(r.x + 6.0, r.y + 4.0, 32.0, 32.0), look);
            let label = p.clip(&item_def(w.id).label, r.w - 230.0);
            p.text(r.x + 48.0, r.y + 9.0, 20.0, &label, if open { INK } else { DIM });
            if open {
                p.right(r.x + r.w - 90.0, r.y + 9.0, 20.0, &format!("×{stock}"), DIM);
                p.right(
                    r.x + r.w - 10.0,
                    r.y + 9.0,
                    20.0,
                    &price.to_string(),
                    if price <= tally { GOLD } else { BAD },
                );
            } else {
                p.right(
                    r.x + r.w - 10.0,
                    r.y + 9.0,
                    20.0,
                    ["", "once Known", "Friends only", "Allies only"][w.tier as usize],
                    DIM,
                );
            }
            if hv {
                item_tip(p, g, w.id);
                if !open {
                    p.tip(
                        p.lang.fill(
                            "They sell this only to those they call {tier}.",
                            &[("tier", &TIERS[w.tier as usize])],
                        ),
                        BAD,
                    );
                } else if price > tally {
                    p.tip("Sell them something first: your tally is too low.", BAD);
                }
            }
            if cl && ok {
                out.push(Cmd::Clan(place, ClanCmd::Buy(w.id, if p.p.shift { 5 } else { 1 })));
            }
        }

        // What we could part with.
        let rx = v.x + half + 20.0;
        p.text(rx, v.y, 20.0, "They would take", GOLD);
        p.right(rx + half, v.y, 20.0, "Click to sell, shift for all", DIM);
        let mut mine: Vec<(ItemId, u32)> = vec![];
        let stores: Vec<(ItemId, u32)> = if g.at_stores() { g.stores.iter().collect() } else { vec![] };
        for (id, n) in g.player.bag.0.iter().flatten().map(|s| (s.id, s.n)).chain(stores) {
            match mine.iter_mut().find(|m| m.0 == id) {
                Some(m) => m.1 += n,
                None => mine.push((id, n)),
            }
        }
        let mut rows: Vec<(ItemId, u32, u32)> =
            mine.into_iter().map(|(i, n)| (i, n, g.bid_price(c, i))).collect();
        rows.sort_by_key(|r| (r.2 == 0, std::cmp::Reverse(r.2), r.0));
        let list = rect(rx, v.y + 28.0, half, v.h - 60.0);
        if rows.is_empty() {
            p.para(rx, list.y + 8.0, half - 20.0, "Your pack is empty. Bring them your surplus.", DIM);
        }
        let mut sc = self.scroll[1];
        p.scroll(list, rows.len() as f32 * rh, &mut sc);
        self.scroll[1] = sc;
        for (i, (id, n, bid)) in rows.into_iter().enumerate() {
            let y = list.y + i as f32 * rh - sc;
            if y < list.y - 1.0 || y + rh > list.y + list.h + 1.0 {
                continue;
            }
            let r = rect(list.x, y, list.w - 10.0, rh - 4.0);
            let (hv, cl) = p.hit(r);
            row_fill(p, r, hv);
            let look = Look { color: [255, 255, 255, if bid > 0 { 255 } else { 90 }], ..Default::default() };
            p.sprite(p.at.items[id as usize], rect(r.x + 6.0, r.y + 4.0, 32.0, 32.0), look);
            let label = p.clip(&item_def(id).label, r.w - 230.0);
            p.text(r.x + 48.0, r.y + 9.0, 20.0, &label, if bid > 0 { INK } else { DIM });
            p.right(r.x + r.w - 90.0, r.y + 9.0, 20.0, &format!("×{n}"), DIM);
            let liked = d.likes.contains(&id);
            let (txt, col) = if bid == 0 {
                ("no", BAD)
            } else if liked {
                ("", GOOD)
            } else {
                ("", GOLD)
            };
            let txt = if bid > 0 { bid.to_string() } else { txt.to_string() };
            p.right(r.x + r.w - 10.0, r.y + 9.0, 20.0, &txt, col);
            if hv {
                item_tip(p, g, id);
                if d.dislikes.contains(&id) {
                    p.tip(p.lang.fill("The {clan} will not have it in the Hold.", &[("clan", &d.name)]), BAD);
                } else if liked {
                    p.tip("They love this: it pays well and earns trust twice as fast.", GOOD);
                } else if bid == 0 {
                    p.tip("Worth nothing to them.", DIM);
                }
            }
            if cl && bid > 0 && reach {
                out.push(Cmd::Clan(place, ClanCmd::Sell(id, if p.p.shift { n } else { 1 })));
            }
        }
        let foot = p.lang.fill("They can spend {budget} more today. Selling fills your tally. Buying spends it. Green prices are things they love.", &[("budget", &h.budget)]);
        p.para(v.x, v.y + v.h - 24.0, v.w, &foot, DIM);
    }

    fn requests(&mut self, p: &mut Pen, g: &Game, place: u32, v: Rect, reach: bool, out: &mut Vec<Cmd>) {
        let reqs: Vec<_> = g.ext.clans.requests.iter().filter(|r| r.place == place).collect();
        let taken = g.ext.clans.requests.iter().filter(|r| r.taken).count();
        p.text(v.x, v.y, 20.0, "They would be grateful if you could...", GOLD);
        p.right(
            v.x + v.w,
            v.y,
            20.0,
            &p.lang.fill("{taken} of 3 favours under way", &[("taken", &taken)]),
            DIM,
        );
        if reqs.is_empty() {
            p.para(
                v.x,
                v.y + 40.0,
                v.w,
                "Nothing today. Come back tomorrow: there is always something.",
                DIM,
            );
        }
        let rh = 92.0;
        for (i, r) in reqs.iter().enumerate() {
            let y = v.y + 32.0 + i as f32 * rh;
            if y + rh > v.y + v.h {
                break;
            }
            let row = rect(v.x, y, v.w, rh - 8.0);
            row_fill(p, row, false);
            if r.taken {
                p.solid(rect(row.x, row.y, 5.0, row.h), GOLD);
            }
            p.para(row.x + 16.0, row.y + 8.0, row.w - 240.0, &p.lang.said(&r.text(g)), INK);
            let reward: Vec<String> =
                r.reward.iter().map(|(i, n)| p.lang.amount(&item_def(*i).label, *n)).collect();
            let line = p.lang.fill(
                "Reward: {reward} · +{trust} trust",
                &[("reward", &reward.join(", ")), ("trust", &r.trust)],
            );
            p.text(row.x + 16.0, row.y + 54.0, 20.0, &line, GOOD);
            let b = rect(row.x + row.w - 200.0, row.y + 24.0, 184.0, 36.0);
            match r.ask {
                Ask::Bring(it, n) => {
                    let have = g.clan_have(it);
                    p.right(
                        b.x - 12.0,
                        b.y + 7.0,
                        20.0,
                        &p.lang.fill("have {have}/{n}", &[("have", &have), ("n", &n)]),
                        if have >= n { GOOD } else { BAD },
                    );
                    if p.button(b, "Hand over", reach && have >= n) {
                        out.push(Cmd::Clan(place, ClanCmd::Hand(r.id)));
                    }
                }
                _ if r.taken => {
                    p.button(b, "Under way", false);
                }
                _ => {
                    if p.button(b, "Accept", reach && taken < 3) {
                        out.push(Cmd::Clan(place, ClanCmd::Take(r.id)));
                    }
                }
            }
        }
        let others = g.ext.clans.requests.iter().filter(|r| r.taken && r.place != place).count();
        if others > 0 {
            let t = p.lang.fill(
                "{others} more under way for other Holds. Finished favours pay out wherever you are.",
                &[("others", &others)],
            );
            p.para(v.x, v.y + v.h - 24.0, v.w, &t, DIM);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn hire(
        &mut self,
        p: &mut Pen,
        g: &Game,
        h: &Hold,
        place: u32,
        v: Rect,
        reach: bool,
        out: &mut Vec<Cmd>,
    ) {
        let c = h.clan as usize;
        let d = &CLANS[c];
        let terms = g.hire_terms(c);
        let tally = g.ext.clans.tally[c];
        let (head, col) = match terms {
            Ok((cost, Some(days))) => (
                p.lang.fill(
                    "Friends of the {clan} can hire one for {days} days, for {cost} on the tally.",
                    &[("clan", &d.name), ("days", &days), ("cost", &cost)],
                ),
                INK,
            ),
            Ok((_, None)) => (
                p.lang.fill(
                    "Allies: any of them might come to live with the Kin, for good, as a {role}.",
                    &[("role", &p.lang.tr(d.role.label()))],
                ),
                GOOD,
            ),
            Err(e) => (e.to_string(), BAD),
        };
        p.para(v.x, v.y, v.w, &head, col);
        let rh = 58.0;
        let folk: Vec<_> = h.folk.iter().filter(|f| !f.away).collect();
        for (i, f) in folk.iter().enumerate() {
            let y = v.y + 36.0 + i as f32 * rh;
            if y + rh > v.y + v.h {
                break;
            }
            let k = &f.kin;
            let row = rect(v.x, y, v.w, rh - 6.0);
            let (hv, _) = p.hit(rect(row.x, row.y, row.w - 220.0, row.h));
            row_fill(p, row, hv);
            p.text(row.x + 14.0, row.y + 4.0, 20.0, &k.name, INK);
            let traits = format!("{} · {}", p.lang.tr(k.traits[0].text().0), p.lang.tr(k.traits[1].text().0));
            p.text(row.x + 14.0, row.y + 26.0, 20.0, &traits, DIM);
            let best = (0..SKILLS.len()).max_by(|a, b| k.skills[*a].total_cmp(&k.skills[*b])).unwrap_or(0);
            p.text(
                row.x + 340.0,
                row.y + 4.0,
                20.0,
                &p.lang.fill("Best at {best}", &[("best", &SKILLS[best])]),
                TEAL,
            );
            let th = p.clip(&p.lang.said(&k.thought), row.w - 580.0);
            p.text(row.x + 340.0, row.y + 26.0, 20.0, &format!("\"{th}\""), DIM);
            if hv {
                for t in k.traits {
                    p.tip(format!("{}: {}", p.lang.tr(t.text().0), p.lang.tr(t.text().1)), INK);
                }
            }
            let b = rect(row.x + row.w - 200.0, row.y + 8.0, 184.0, 36.0);
            let (label, ok) = match terms {
                Ok((cost, Some(_))) => {
                    (p.lang.fill("Hire · {cost}", &[("cost", &cost)]), tally >= cost as i32)
                }
                Ok((_, None)) => ("Ask them to join".to_string(), true),
                Err(_) => ("Hire".to_string(), false),
            };
            if p.button(b, &label, ok && reach) {
                out.push(Cmd::Clan(place, ClanCmd::Hire(k.id)));
            }
        }
        if folk.is_empty() {
            p.para(v.x, v.y + 40.0, v.w, "Everyone is out. Try again tomorrow.", DIM);
        }
    }

    fn relations(&mut self, p: &mut Pen, g: &Game, v: Rect) {
        let rh = 64.0;
        for (c, d) in CLANS.iter().enumerate() {
            let y = v.y + c as f32 * rh;
            let row = rect(v.x, y, v.w, rh - 6.0);
            row_fill(p, row, false);
            p.solid(rect(row.x, row.y, 8.0, row.h), d.color);
            let met = g
                .ext
                .clans
                .met
                .iter()
                .filter(|pl| g.ext.clans.hold(**pl).is_some_and(|h| h.clan as usize == c))
                .count();
            if met == 0 {
                p.text(row.x + 20.0, row.y + 6.0, 20.0, d.name, DIM);
                p.text(
                    row.x + 20.0,
                    row.y + 28.0,
                    20.0,
                    "Not met yet. Their Holds stand somewhere on the surface.",
                    DIM,
                );
                continue;
            }
            let trust = g.ext.clans.trust[c];
            p.text(row.x + 20.0, row.y + 6.0, 20.0, d.name, d.color);
            let t = TIERS[tier(trust) as usize];
            p.text(
                row.x + 180.0,
                row.y + 6.0,
                20.0,
                &p.lang.fill("{tier} · Holds: {met}", &[("tier", &t), ("met", &met)]),
                INK,
            );
            p.bar(rect(row.x + 20.0, row.y + 34.0, 140.0, 10.0), trust as f32 / 100.0, d.color);
            let (tn, tt) = d.temper.text();
            p.text(
                row.x + 180.0,
                row.y + 28.0,
                20.0,
                &p.clip(&format!("{}: {}", p.lang.tr(tn), p.lang.tr(tt)), 420.0),
                DIM,
            );
            let names = |l: &[ItemId]| {
                l.iter().take(3).map(|i| item_def(*i).label.clone()).collect::<Vec<_>>().join(", ")
            };
            let likes = p.clip(&p.lang.fill("Love: {things}", &[("things", &names(d.likes))]), row.w - 640.0);
            let dis =
                p.clip(&p.lang.fill("Hate: {things}", &[("things", &names(d.dislikes))]), row.w - 640.0);
            p.text(row.x + 620.0, row.y + 6.0, 20.0, &likes, GOOD);
            p.text(row.x + 620.0, row.y + 28.0, 20.0, &dis, BAD);
            if p.hover(row) {
                p.tip(d.craft, INK);
            }
        }
        let mut y = v.y + 5.0 * rh + 6.0;
        for hd in &g.ext.clans.hired {
            let Some(k) = g.kin.iter().find(|k| k.id == hd.kin) else { continue };
            let d = &CLANS[hd.clan as usize];
            let when = match hd.until {
                Some(u) => p.lang.fill("until the end of day {u}", &[("u", &u)]),
                None => "for good".into(),
            };
            p.text(
                v.x,
                y,
                20.0,
                &p.lang.fill(
                    "{name} of the {clan} works with the Kin {when}.",
                    &[("name", &k.name), ("clan", &d.name), ("when", &when)],
                ),
                d.color,
            );
            y += 22.0;
        }
    }
}
