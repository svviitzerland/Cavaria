//! The tempering strip at the Forge: what you carry that can be made better for ever, and what
//! the next step costs.
use super::hud::item_tip;
use super::pen::{BAD, DIM, GOLD, GOOD, INK, Pen, Rect, TEAL, rect};
use crate::gfx::renderer::Look;
use crate::sim::db::item;
use crate::sim::deep::{TEMPER, temper_cost};
use crate::sim::game::{Cmd, Game};

/// How much of the Forge's table the strip takes.
pub const TALL: f32 = 112.0;

pub fn strip(p: &mut Pen, g: &Game, r: Rect, near: bool, out: &mut Vec<Cmd>) {
    p.fill(r, [10, 24, 24, 220]);
    p.border(r, 2.0, [110, 226, 206, 120]);
    p.text(r.x + 12.0, r.y + 6.0, 20.0, "Temper", GOLD);
    let have = g.have(item::HARKSTONE);
    let stone = p.at.items[item::HARKSTONE as usize];
    p.sprite(stone, rect(r.x + 84.0, r.y + 6.0, 22.0, 22.0), Look::default());
    p.text(r.x + 110.0, r.y + 6.0, 20.0, &p.lang.fill("{have} Harkstone", &[("have", &have)]), TEAL);
    let list = g.temper_list();
    if list.is_empty() {
        p.text(r.x + 12.0, r.y + 48.0, 20.0, "Carry or wear the gear you want to temper.", DIM);
        return;
    }
    let (w, gap) = (62.0, 8.0);
    let fit = ((r.w - 16.0) / (w + gap)).floor().max(1.0) as usize;
    for (k, id) in list.into_iter().take(fit).enumerate() {
        let c = rect(r.x + 12.0 + k as f32 * (w + gap), r.y + 34.0, w, 70.0);
        let (now, cost) = (g.temper(id), temper_cost(g.temper(id)));
        let ok = near && have >= cost;
        let (h, click) = p.hit(c);
        p.fill(c, if h { [20, 52, 50, 255] } else { [0, 0, 0, 110] });
        p.border(c, 2.0, if ok { [120, 220, 130, 220] } else { [255, 255, 255, 40] });
        let look = Look { color: [255, 255, 255, if ok { 255 } else { 170 }], ..Default::default() };
        p.sprite(p.at.items[id as usize], rect(c.x + 5.0, c.y + 11.0, 32.0, 32.0), look);
        if now > 0 {
            p.right(c.x + c.w - 5.0, c.y + 1.0, 20.0, &format!("+{now}"), TEAL);
        }
        p.sprite(stone, rect(c.x + 8.0, c.y + 47.0, 18.0, 18.0), Look::default());
        p.text(c.x + 29.0, c.y + 45.0, 20.0, &cost.to_string(), if have >= cost { GOOD } else { BAD });
        if h {
            item_tip(p, g, id);
            let pc = |n: u32| (n as f32 * TEMPER * 100.0).round() as i32;
            p.tip(
                p.lang.fill(
                    "Temper to +{step}: {better}% better than new",
                    &[("step", &(now + 1)), ("better", &(pc(now + 1)))],
                ),
                GOLD,
            );
            p.tip(
                p.lang.fill("Costs {cost} Harkstone. Every one the colony owns gets it.", &[("cost", &cost)]),
                INK,
            );
            if have < cost {
                p.tip("Harkstone is found only in the Below.", BAD);
            } else if !near {
                p.tip("Stand at the Forge to do it.", BAD);
            }
        }
        if click {
            out.push(Cmd::Temper(id));
        }
    }
}
