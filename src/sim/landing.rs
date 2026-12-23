//! How a catch comes ashore. Whatever the line brings up flies from the water to whoever hooked it: a little one
//! hops into the hand, a big one bursts out in an arc. What then becomes of the two is chosen by the fight and its
//! seed (`landings` in fish.ron), and every screen near shows the same (gfx/landing.rs).
use super::body::DT;
use super::db::{ItemId, creature, find_item, item, item_def};
use super::fishing::{Fight, Mood, data, fish_def, floats, kilos, surface};
use super::game::{Fx, Game, Sfx};
use super::kin::Task;
use super::life::Dice;
use super::nature::Line;
use super::path;
use super::stage::{Do, End, Play, roll, scenes};
use super::tales::{Tone, short};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// What becomes of a fish and its catcher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum How {
    /// A little one, or a thing: into the hand and away.
    #[default]
    Hop,
    /// Into the arms, and up for all to see.
    Arms,
    /// It slaps them with its tail, left and right.
    Slap,
    /// Out of wet hands, again and again.
    Slip,
    /// On the head, like a hat.
    Hat,
    /// Over them, on to the bank behind.
    Over,
    /// They sit down hard, and it lies in their lap.
    Seat,
    /// Flat on the back, and the fish on top.
    Flat,
}

/// A row of `landings` in fish.ron: how likely it is, and what comes of it.
#[derive(Debug, Deserialize)]
pub struct Landing {
    pub how: How,
    /// Its weight for any big fish, and what the fight adds to that. Each measure runs from 0 to 1.
    w: f32,
    #[serde(default)]
    heavy: f32,
    #[serde(default)]
    lively: f32,
    #[serde(default)]
    weary: f32,
    #[serde(default)]
    friends: f32,
    #[serde(default)]
    hot: f32,
    /// It takes them off their feet, and whoever holds on to them.
    #[serde(default)]
    pub fells: bool,
    /// What those who stand by do, and how the chronicle ends the line about it.
    crowd: Vec<Do>,
    tales: Vec<String>,
}

/// Seconds until it is in their hands: a little one, a big one and a giant.
pub const COMES: [f32; 3] = [0.4, 0.95, 1.15];
/// From so many kilos on nobody stays on their feet, nor from a giant of its kind.
const HEAVY: f32 = 14.0;

/// Something in the air between the water and whoever hooked it. It is theirs when it gets there.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Coming {
    t: f32,
    what: ItemId,
    /// Nothing for what is no fish.
    kg: f32,
    size: u8,
    how: How,
    /// The biggest of its kind so far.
    best: bool,
    /// Somebody else's line came up with it, and theirs had a fish on as well.
    two: bool,
}

impl Coming {
    /// Whoever hooked it is gone: it goes where the rest of their pack goes.
    pub(super) fn left(&self) -> (ItemId, u32) {
        (self.what, 1)
    }
}

impl Fight {
    /// How heavy it is in the arms: at 1 it knocks anybody over.
    fn heft(&self) -> f32 {
        (self.kg / self.def().giant).max(self.kg / HEAVY).min(1.0)
    }
    /// What becomes of the two ashore. `hot` is a fish out of lava.
    pub fn lands(&self, hot: bool) -> How {
        if self.size() == 0 {
            return How::Hop;
        }
        let heft = self.heft();
        let wild = if matches!(self.mood, Mood::Thrash | Mood::Jump) { 0.4 } else { 0.0 };
        let lively = (self.sta / 0.35 + wild).min(1.0);
        let weary = 1.0 - self.arms;
        let friends = f32::from(self.help.min(2)) * 0.5;
        let rows: Vec<&Landing> = data().landings.iter().filter(|l| heft < 1.0 || l.fells).collect();
        let w: Vec<f32> = rows
            .iter()
            .map(|l| {
                let fight = l.heavy * heft + l.lively * lively + l.weary * weary + l.friends * friends;
                (l.w + fight + if hot { l.hot } else { 0.0 }).max(0.0)
            })
            .collect();
        Dice::new(u64::from(self.seed)).weighted(&w).map_or(How::Seat, |n| rows[n].how)
    }
}

impl Game {
    /// Something leaves the water on this line.
    pub(super) fn comes_up(&mut self, what: ItemId, kg: f32, line: Line) {
        if let Some(c) = self.ext.nature.coming.take() {
            self.ashore(c);
        }
        let from = match line.fight {
            Some(f) if f.lid => f.hook,
            _ => vec2(line.bobber.x, surface(&self.world, line.bobber).unwrap_or(line.bobber.y)),
        };
        let size = line.fight.map_or(0, |f| f.size());
        let how =
            self.fits_in(line.fight.map_or(How::Hop, |f| f.lands(line.lava)), self.player.body.pos, from);
        let who = short(&self.player.name).to_string();
        let best = kg > 0.0 && self.record(what, kg, &who);
        let seed = line.fight.map_or_else(|| self.ext.life.dice().u32(), |f| f.seed);
        let two = kg > 0.0 && self.tangled(line);
        let id = self.ext.me.as_ref().map_or(0, |k| k.id);
        self.fx.push(Fx::Caught { who: id, at: from, it: what, kg, size, best, how, seed });
        self.ext.nature.coming = Some(Coming { t: 0.0, what, kg, size, how, best, two });
    }
    /// Nobody falls into a wall, and no fish flies into one: that takes two steps of open, level ground on the
    /// side away from the water.
    fn fits_in(&self, how: How, feet: Vec2, from: Vec2) -> How {
        let (x, y) = (feet.x.floor() as i32, (feet.y - 0.1).floor() as i32);
        let back = if from.x < feet.x { 1 } else { -1 };
        let room = (1..=2).all(|d| path::spot(&self.world, x + back * d, y));
        match how {
            How::Over if !room => How::Arms,
            How::Flat if !room => How::Seat,
            how => how,
        }
    }

    /// What is in the air flies on, and then it is there.
    pub(super) fn coming_tick(&mut self) {
        let Some(mut c) = self.ext.nature.coming.take() else { return };
        c.t += DT;
        if c.t < COMES[usize::from(c.size.min(2))] {
            self.ext.nature.coming = Some(c);
        } else {
            self.ashore(c);
        }
    }

    /// It is theirs: weighed, told and seen by those who stand by.
    fn ashore(&mut self, c: Coming) {
        let at = self.player.body.center();
        let label = item_def(c.what).label.clone();
        let Some((_, d)) = fish_def(c.what) else {
            self.bring_in(c.what, 1);
            if c.what == item::CRATE || c.what == item::OLD_MAP {
                self.say(at - vec2(0.0, 1.6), label, [255, 220, 140]);
            }
            if c.what == item::OLD_BOOT && self.ext.life.dice().chance(0.3) {
                // Somebody lived in there.
                self.spawn_mob(creature("grubbin"), at + vec2(0.0, -0.4), false);
                self.say(at - vec2(0.0, 1.6), "Somebody lives in this boot", [230, 214, 180]);
                self.fx_at(Sfx::Chatter, at);
            }
            return;
        };
        let n = if c.kg < d.big { 1 } else { 1 + (c.kg / d.big * 1.6) as u32 };
        self.bring_in(c.what, n.min(8) + u32::from(c.two));
        if c.two {
            self.say(at - vec2(0.0, 2.2), "Tangled! Two for one", [255, 226, 150]);
        }
        let Some(l) = data().landings.iter().find(|l| l.how == c.how).filter(|_| c.size > 0) else { return };
        let who = short(&self.player.name).to_string();
        let tale = &l.tales[self.ext.life.dice().index(l.tales.len())];
        self.chronicle.push((
            self.day,
            format!("{who} caught a {label} of {} {tale}.", kilos(c.kg)),
            Tone::Wonder,
        ));
        if c.size == 2 {
            self.fx.push(Fx::Shake(0.3));
            if c.best {
                let left = self.player.bag.add(item::TROPHY, 1);
                self.stores.add(item::TROPHY, left);
                self.fx.push(Fx::Got { id: item::TROPHY, n: 1 });
            }
        }
        self.onlookers(None, at, l);
    }

    /// What those who stand by make of it. `who` has the fish, if that is a Kin.
    fn onlookers(&mut self, who: Option<u32>, at: Vec2, l: &Landing) {
        let mut near = vec![];
        for k in self.kin.iter_mut().filter(|k| Some(k.id) != who) {
            let far = k.body.pos.distance(at);
            if far < 20.0 {
                k.spirits = (k.spirits + 5.0).min(100.0);
            }
            if far < 9.0 && !k.asleep && k.task == Task::Idle && k.downed <= 0.0 {
                near.push((k.id, far));
            }
        }
        for (id, far) in near.into_iter().take(4) {
            // Whoever held on to them goes down as well.
            let act = if l.fells && far < 2.8 {
                Do::Fall
            } else {
                l.crowd[self.ext.life.dice().index(l.crowd.len())]
            };
            self.act(id, act, 1.8);
        }
    }

    /// What a Kin has on the line comes ashore like anybody's: it leaves the water when the reeling ends, and is
    /// in the stores when it gets to them. `was` is where the scene stood a tick ago.
    pub(super) fn shore_catch(&mut self, p: &Play, was: f32) {
        let sc = &scenes()[p.scene];
        let Some(reel) = sc.beats.iter().find(|b| b.w == 0 && b.d == Do::Reel) else { return };
        let Some((what, kg, size)) = brings(p) else { return };
        let up = reel.t + reel.s;
        let passes = |t: f32| was < t && p.t >= t;
        let (leaves, arrives) = (passes(up), passes(up + COMES[usize::from(size)]));
        if !leaves && !arrives {
            return;
        }
        let Some(k) = self.kin.iter().find(|k| k.id == p.cast[0]) else { return };
        let (id, feet, who) = (k.id, k.body.pos, short(&k.name).to_string());
        let dir = f32::from(p.dir);
        let from = floats(&self.world, feet, dir).unwrap_or(feet + vec2(dir * 2.4, 0.5));
        let how = fish_def(what).filter(|_| size > 0).map_or(How::Hop, |(n, _)| {
            let mut f = Fight::new(n, kg, 7.0, from, p.seed);
            (f.sta, f.arms, f.help) = (roll(p.seed, 78) * 0.35, roll(p.seed, 79), p.cast.len() as u8 - 1);
            f.lands(false)
        });
        let how = self.fits_in(how, feet, from);
        if leaves {
            let best = kg > 0.0 && self.record(what, kg, &who);
            self.fx.push(Fx::Caught { who: id, at: from, it: what, kg, size, best, how, seed: p.seed });
            if best && size > 0 {
                let line =
                    format!("{who} caught a {} of {}, the biggest yet.", item_def(what).label, kilos(kg));
                self.chronicle.push((self.day, line, Tone::Wonder));
            }
        }
        if arrives && kg > 0.0 {
            self.stores.add(what, 1);
            self.ext.life.own_mut(id).deeds.caught += 1;
            if let Some(l) = data().landings.iter().find(|l| l.how == how).filter(|_| size > 0) {
                self.onlookers(Some(id), feet, l);
            }
        }
    }
}

/// What the line of a Kin brings up in this scene: how heavy, nothing for a thing, and 0 for small or 1 for big.
fn brings(p: &Play) -> Option<(ItemId, f32, u8)> {
    scenes()[p.scene].end.iter().find_map(|(_, e)| match e {
        End::Fish(big) => {
            let (_, d) = fish_def(p.it)?;
            let r = roll(p.seed, 77);
            let kg = if *big > 0 { d.big * (1.0 + 0.6 * r) } else { d.min + (d.big * 0.95 - d.min) * r * r };
            Some((p.it, kg, u8::from(*big > 0)))
        }
        End::Find(it, ..) => Some((find_item(it), 0.0, 0)),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::fishing::tests::at_the_pond;
    use super::super::guests::Who;
    use super::super::player::Input;
    use super::*;
    use std::collections::BTreeSet;

    /// What becomes of four hundred fish of one kind and weight, fought like this.
    fn ways(kg: f32, fought: impl Fn(&mut Fight)) -> Vec<How> {
        let one = |i: u32| {
            let mut f = Fight::new(3, kg, 7.0, Vec2::ZERO, i * 7919 + 13);
            (f.sta, f.mood) = (0.05, Mood::Rest);
            fought(&mut f);
            f.lands(false)
        };
        let all: Vec<How> = (0..400).map(one).collect();
        assert!((0..400).map(one).eq(all.iter().copied()), "the same fight ends the same way");
        all
    }

    #[test]
    fn the_fight_and_the_fish_decide_how_a_catch_ends() {
        let d = &data().fish[3];
        let share = |v: &[How], h: How| v.iter().filter(|x| **x == h).count();
        assert!(ways(d.big * 0.6, |_| ()).iter().all(|h| *h == How::Hop), "a little one is simply theirs");
        let calm = ways(d.big * 1.05, |_| ());
        let kinds: BTreeSet<String> = calm.iter().map(|h| format!("{h:?}")).collect();
        let wild = ways(d.big * 1.05, |f| (f.sta, f.mood) = (0.34, Mood::Thrash));
        let hauled = ways(d.big * 1.05, |f| f.help = 2);
        let heavy = ways(d.giant, |_| ());
        println!("calm {kinds:?}");
        for h in [How::Arms, How::Slap, How::Slip, How::Hat, How::Over, How::Seat, How::Flat] {
            let n = [&calm, &wild, &hauled, &heavy].map(|v| share(v, h));
            println!("{h:?}: calm {}, wild {}, with friends {}, a giant {}", n[0], n[1], n[2], n[3]);
        }
        assert!(kinds.len() >= 6, "{kinds:?}");
        assert!(calm.iter().all(|h| share(&calm, *h) < 220), "one way is too common");
        assert!(share(&wild, How::Slap) > share(&calm, How::Slap) * 3 / 2, "a lively one slaps more");
        assert!(share(&hauled, How::Seat) > share(&calm, How::Seat) * 3 / 2, "friends go down together");
        assert!(heavy.iter().all(|h| matches!(h, How::Seat | How::Flat)), "nobody stands under a giant");
        assert!(share(&heavy, How::Seat).min(share(&heavy, How::Flat)) > 40);
    }

    /// It leaves the water first and is theirs when it gets there, a little one soon. Everybody near sees it go.
    #[test]
    fn a_catch_flies_to_whoever_hooked_it() {
        let (mut g, x0, top) = at_the_pond(7);
        let at = vec2(x0 as f32 + 4.0, top as f32 + 0.5);
        let d = &data().fish[1];
        // Whoever has just come into the world still counts as hurt a moment ago, and would let go.
        for _ in 0..10 {
            g.step(&Input::default());
        }
        for (part, size) in [(0.5, 0), (1.1, 1), (d.giant / d.big * 1.1, 2)] {
            let mut f = Fight::new(1, d.big * part, 7.0, at, 9);
            (f.dist, f.sta, f.changed) = (0.7, 0.05, true);
            g.ext.nature.line =
                Some(Line { bobber: at, vel: Vec2::ZERO, wait: 0.0, lava: false, fight: Some(f) });
            g.ext.nature.floating = true;
            g.fx.clear();
            let had = g.player.bag.count(d.id);
            g.step(&Input::default());
            assert!(g.ext.nature.line.is_none(), "ashore");
            let told = g.fx.iter().find(|x| matches!(x, Fx::Caught { .. })).expect("it is told");
            let near = crate::net::heard_by(told, Some(Who::Host), Who::Guest(4), at + vec2(9.0, 0.0));
            assert!(near.is_some(), "a guest beside them sees it");
            let n = (1..200).find(|_| {
                assert_eq!(g.player.bag.count(d.id), had, "still in the air");
                g.step(&Input::default());
                g.player.bag.count(d.id) > had
            });
            let secs = n.expect("it arrives") as f32 * DT;
            assert!((secs - COMES[size]).abs() < 0.05, "size {size}: {secs} s");
        }
    }
}
