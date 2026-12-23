//! Asking: now and then one of the Kin wants something of a player and comes to say so, or waves
//! from where they are. One at a time, never in danger, with plenty of time to answer. Yes is E
//! beside them, no is a key, and walking off is an answer too. All three are remembered.
use super::db::{ItemId, ItemKind, find_item, item, item_def, tile};
use super::game::{Fx, Game, Sfx};
use super::kin::Task;
use super::path::P;
use super::stage::Do;
use super::tales::{Tone, short};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Want {
    #[default]
    Item,
    Food,
    Remedy,
    Walk,
    Bed,
    Race,
    Dare,
    Settle,
    Trapped,
}
#[derive(Debug, Deserialize)]
struct AskDef {
    kind: Want,
    w: f32,
    hours: u32,
    wants: Vec<(String, u32)>,
    say: Vec<String>,
    yes: Vec<String>,
    no: Vec<String>,
    done: Vec<String>,
    late: Vec<String>,
}
#[derive(Debug, Deserialize)]
struct Asks {
    kinds: Vec<AskDef>,
    gifts: Vec<(String, u32, f32)>,
    gift_words: Vec<String>,
}
fn data() -> &'static Asks {
    static A: OnceLock<Asks> = OnceLock::new();
    A.get_or_init(|| {
        ron::from_str(include_str!("../../assets/data/asks.ron")).unwrap_or_else(|e| panic!("asks.ron: {e}"))
    })
}
fn def(w: Want) -> &'static AskDef {
    data().kinds.iter().find(|a| a.kind == w).unwrap_or(&data().kinds[0])
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum At {
    /// On the way over.
    #[default]
    Coming,
    /// Has asked, and waits for a word.
    Waiting,
    /// You said yes.
    Agreed,
}

/// Something one person has asked of another.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    /// The Kin who asks, and the person asked, by Kin id.
    pub by: u32,
    pub to: u32,
    pub want: Want,
    pub it: ItemId,
    pub n: u32,
    /// Whoever else it is about.
    pub who: (u32, u32),
    /// What `#` stands for.
    pub about: String,
    pub at: At,
    /// Tick this runs out.
    pub until: u64,
    /// The words last said, for the prompt.
    pub line: String,
    /// Where a race ends, and the tick it begins.
    pub goal: Option<P>,
    pub start: u64,
    /// Counts what was there before: calls made, people freed, tiles walked.
    pub mark: u32,
}

/// Seconds between asks, before chance has its say.
const GAP: (f32, f32) = (130.0, 330.0);
/// Seconds they wait for an answer.
const PATIENT: u64 = 50;
/// How close is close enough to talk.
pub const NEAR: f32 = 3.2;

impl Game {
    fn ask_line(&mut self, v: &[String], about: &str) -> String {
        self.line(v).replace('#', about)
    }

    /// The person with this Kin id, if they are playing: where, and which guest.
    fn asked_person(&self, id: u32) -> Option<(Option<usize>, Vec2)> {
        self.persons().into_iter().find_map(|w| {
            let me = match w {
                None => self.ext.me.as_ref(),
                Some(i) => self.ext.guests[i].me.as_ref(),
            };
            (me?.id == id).then(|| (w, self.person(w).0.body.pos))
        })
    }

    /// The Kin id of the nearest person playing, within `r`.
    fn listener_near(&self, at: Vec2, r: f32) -> Option<u32> {
        self.persons()
            .into_iter()
            .filter_map(|w| {
                let me = match w {
                    None => self.ext.me.as_ref(),
                    Some(i) => self.ext.guests[i].me.as_ref(),
                };
                Some((me?.id, self.person(w).0.body.pos.distance(at)))
            })
            .filter(|p| p.1 < r)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|p| p.0)
    }

    /// Twice a second: someone asks, waits, or has what they asked for.
    pub(super) fn ask_tick(&mut self) {
        if let Some(a) = &self.ext.life.ask
            && a.want == Want::Race
            && a.at == At::Agreed
        {
            self.race_on();
        }
        if !self.tick.is_multiple_of(30) {
            return;
        }
        let Some(mut a) = self.ext.life.ask.take() else {
            self.maybe_ask();
            return;
        };
        let by = self.kin.iter().position(|k| k.id == a.by && k.downed <= 0.0);
        let mut to = self.asked_person(a.to);
        // Whoever was asked has left: anybody else close by will do.
        if to.is_none()
            && a.at != At::Agreed
            && let Some(i) = by
            && let Some(id) = self.listener_near(self.kin[i].body.pos, 36.0)
        {
            (a.to, a.at, a.until) = (id, At::Coming, self.tick + 28 * 60);
            to = self.asked_person(id);
        }
        let (Some(i), Some((who, pos))) = (by, to) else {
            self.next_ask(1.0);
            return;
        };
        if self.tense() && a.at != At::Agreed {
            self.next_ask(0.5);
            return;
        }
        let d = self.kin[i].body.pos.distance(pos);
        let keep = match a.at {
            At::Coming => self.come_and_ask(i, &mut a, pos, d),
            At::Waiting => {
                // They stay put until they have their answer, unless something is after them.
                let k = &mut self.kin[i];
                if k.gear.stance.is_none() && !k.asleep && (d < 7.0 || !k.follow) {
                    if k.task != Task::Idle {
                        k.reset_task();
                    }
                    k.wait = k.wait.max(0.7);
                    k.facing = if pos.x >= k.body.pos.x { 1 } else { -1 };
                }
                if self.tick >= a.until || d > 30.0 {
                    // No answer is an answer, but a mild one: they may just have been busy.
                    self.warm_to(a.by, -2);
                    self.kin[i].think("Busy. I will ask again some time.");
                    self.act(a.by, Do::Shrug, 1.2);
                    self.ext.life.unheard = self.ext.life.unheard.saturating_add(1);
                    false
                } else {
                    if (a.until - self.tick).is_multiple_of(540) {
                        self.act(a.by, Do::Wave, 1.3);
                    }
                    true
                }
            }
            At::Agreed => {
                if self.kept(&a, who, pos) {
                    self.ask_done(i, &a, who);
                    false
                } else if self.tick >= a.until {
                    self.ask_late(i, &a);
                    false
                } else {
                    true
                }
            }
        };
        if keep {
            self.ext.life.ask = Some(a);
        } else {
            self.next_ask(1.0);
        }
    }

    /// Nobody keeps asking someone who does not answer: up to five times the wait.
    fn next_ask(&mut self, by: f32) {
        let patience = 1.0 + f32::from(self.ext.life.unheard.min(4));
        let s = self.ext.life.dice().range(GAP.0, GAP.1) * by * patience;
        self.ext.life.next_ask = self.tick + (s * 60.0) as u64;
    }

    /// Walks over; waves from where they are if there is no way.
    fn come_and_ask(&mut self, i: usize, a: &mut Ask, pos: Vec2, d: f32) -> bool {
        let late = self.tick + 8 * 60 >= a.until;
        if d < 3.0 || late && d < 24.0 {
            self.kin[i].reset_task();
            let line = self.ask_line(&def(a.want).say, &a.about);
            self.kin[i].wait = 1.0;
            self.kin[i].think(line.clone());
            a.line = line;
            a.at = At::Waiting;
            a.until = self.tick + PATIENT * 60;
            self.act(a.by, Do::Wave, 1.3);
            self.fx_at(Sfx::Chatter, self.kin[i].body.center());
            return true;
        }
        if self.tick >= a.until {
            return false;
        }
        let k = &self.kin[i];
        let loose = matches!(k.task, Task::Idle | Task::Walk | Task::Rest | Task::Chat(_));
        if !loose || k.gear.stance.is_some() {
            return false;
        }
        let me = (pos.x.floor() as i32, (pos.y - 0.1).floor() as i32);
        let stale = k.route.last().is_none_or(|g| (g.0 - me.0).abs() + (g.1 - me.1).abs() > 4);
        if stale && self.tick.is_multiple_of(60) && self.world.solid(me.0, me.1 + 1) {
            let r = self.way(k.tile(), me, 2500, |p| {
                (p.0 - me.0).abs() <= 2 && p.1 == me.1 && super::path::spot(&self.world, p.0, p.1)
            });
            if let Some(r) = r {
                self.kin[i].go(r, Task::Walk);
                self.kin[i].think("Oh, there you are. A word?");
            } else {
                a.until = a.until.min(self.tick + 8 * 60);
            }
        }
        self.kin[i].wait = self.kin[i].wait.max(0.7);
        true
    }

    fn maybe_ask(&mut self) {
        if self.ext.life.next_ask == 0 {
            self.next_ask(0.8);
        }
        if self.tick < self.ext.life.next_ask {
            return;
        }
        // Look again in a little while if this is not the time.
        self.ext.life.next_ask = self.tick + 6 * 60;
        if self.tense() || self.is_night() || !self.ext.life.stage.plays.is_empty() {
            return;
        }
        let people = self.persons();
        let n = self.ext.life.dice().index(people.len());
        let Some(who) = people.get(n).copied() else { return };
        let (p, line) = match who {
            None => (&self.player, self.ext.nature.line),
            Some(i) => (&self.ext.guests[i].player, self.ext.guests[i].line),
        };
        let pos = p.body.pos;
        // Not in a fight, not in mid-air, not with a fish on.
        if !p.body.ground || line.is_some_and(|l| l.fight.is_some()) || self.threatened(pos) {
            return;
        }
        let me = match who {
            None => self.ext.me.as_ref(),
            Some(i) => self.ext.guests[i].me.as_ref(),
        };
        let Some(to) = me.map(|m| m.id) else { return };
        let near: Vec<usize> = (0..self.kin.len())
            .filter(|i| self.at_ease(*i) && self.kin[*i].body.pos.distance(pos) < 36.0)
            .filter(|i| self.illness(self.kin[*i].id) < super::ails::BED)
            .collect();
        let w: Vec<f32> = near
            .iter()
            .map(|i| {
                1.0 + f32::from(self.ext.life.own(self.kin[*i].id).map_or(0, |o| o.fond)).max(-60.0) / 80.0
            })
            .collect();
        let Some(i) = self.ext.life.dice().weighted(&w).map(|n| near[n]) else { return };
        let Some(mut a) = self.think_of(i, pos) else { return };
        (a.by, a.to) = (self.kin[i].id, to);
        a.until = self.tick + 28 * 60;
        self.ext.life.asked.push((a.want as u8, a.by));
        if self.ext.life.asked.len() > 12 {
            self.ext.life.asked.remove(0);
        }
        // No job is taken up between wanting something and setting off to ask.
        self.kin[i].wait = self.kin[i].wait.max(1.2);
        self.ext.life.ask = Some(a);
    }

    /// Kin `i` wants something to eat, now: for tests and shots.
    pub fn ask_now(&mut self, i: usize, want: Want) {
        let (it, n) = (find_item("bread"), 2);
        let to = self.ext.me.as_ref().map_or(0, |m| m.id);
        let about = format!("{n} {}", item_def(it).label.to_lowercase());
        let until = self.tick + 28 * 60;
        self.kin[i].wait = 1.2;
        self.ext.life.ask = Some(Ask { by: self.kin[i].id, to, want, it, n, about, until, ..Ask::default() });
    }

    /// Something Kin `i` could fittingly ask for now, unlike the last few.
    fn think_of(&mut self, i: usize, pos: Vec2) -> Option<Ask> {
        let k = &self.kin[i];
        let (id, at) = (k.id, k.tile());
        let lately: Vec<u8> = self.ext.life.asked.iter().rev().take(3).map(|a| a.0).collect();
        let name = |g: &Game, id: u32| g.kin.iter().find(|k| k.id == id).map(|k| short(&k.name).to_string());
        let ill = self
            .ext
            .life
            .own
            .iter()
            .find(|o| o.id != id && o.ill.is_some_and(|q| q.sev >= 35 && q.dosed == 0))
            .filter(|o| self.kin.iter().any(|k| k.id == o.id))
            .map(|o| o.id);
        let row = self.ext.life.grudges.iter().find(|g| g.sulk && g.a != id && g.b != id).map(|g| (g.a, g.b));
        let cage = if self.day >= 2 { self.cage_near(at) } else { None };
        let mut odds = vec![];
        for d in &data().kinds {
            let fits = match d.kind {
                Want::Remedy => ill.is_some(),
                Want::Settle => row.is_some(),
                Want::Trapped => cage.is_some(),
                Want::Bed => self.day >= 2 && self.kin[i].bed.is_none(),
                Want::Walk | Want::Race | Want::Dare => {
                    self.ext.nature.weather.rain < 0.4 && self.kin[i].rest > 40.0 && !self.kin[i].follow
                }
                _ => true,
            };
            odds.push(if !fits || lately.contains(&(d.kind as u8)) { 0.0 } else { d.w });
        }
        let d = &data().kinds[self.ext.life.dice().weighted(&odds)?];
        let n = self.ext.life.dice().index(d.wants.len());
        let mut a = Ask { want: d.kind, ..Ask::default() };
        match d.kind {
            Want::Item | Want::Food => {
                let (it, n) = &d.wants[n];
                (a.it, a.n) = (find_item(it), *n);
                let label = item_def(a.it).label.to_lowercase();
                a.about = if a.n > 1 { format!("{} {label}", a.n) } else { format!("some {label}") };
            }
            Want::Remedy => {
                let o = ill?;
                (a.who, a.about) = ((o, 0), name(self, o)?);
            }
            Want::Settle => {
                let (x, y) = row?;
                (a.who, a.about) = ((x, y), format!("{} and {}", name(self, x)?, name(self, y)?));
            }
            Want::Trapped => {
                let c = cage?;
                let side = if c.0 < at.0 { "west" } else { "east" };
                let depth = if c.1 > at.1 + 6 { "below" } else { "on our level" };
                a.about = format!("to the {side}, {depth}");
                a.goal = Some(c);
            }
            Want::Dare => {
                a.n = n as u32;
                a.about = [
                    "Go for a swim with your boots on",
                    "Shout at the mountain",
                    "Dig ten blocks without a pause",
                ][n % 3]
                    .into();
            }
            Want::Race => a.goal = Some(self.race_goal(pos)?),
            Want::Walk | Want::Bed => {}
        }
        Some(a)
    }

    /// The nearest person still wrapped up in the dark.
    fn cage_near(&self, at: P) -> Option<P> {
        let d = |c: &P| (c.0 - at.0).abs() + (c.1 - at.1).abs();
        self.world.find_all(tile::CAGE).into_iter().filter(|c| d(c) < 110).min_by_key(d)
    }

    /// Somewhere along the open ground, a good run away.
    fn race_goal(&mut self, pos: Vec2) -> Option<P> {
        let x = pos.x.floor() as i32;
        if (pos.y as i32) > self.world.surface_at(x) + 3 {
            return None;
        }
        let far = 26 + self.ext.life.dice().index(14) as i32;
        let side = if self.ext.life.dice().chance(0.5) { 1 } else { -1 };
        [side, -side].into_iter().find_map(|s| {
            let gx = x + s * far;
            let gy = self.world.surface_at(gx) - 1;
            let from = (x, (pos.y - 0.1).floor() as i32);
            self.way(from, (gx, gy), 3000, |p| p == (gx, gy)).map(|_| (gx, gy))
        })
    }

    /// Is somebody waiting for a word from whoever acts now, close enough to give it?
    pub fn asking_me(&self) -> Option<&Ask> {
        let a = self.ext.life.ask.as_ref()?;
        let me = self.ext.me.as_ref()?;
        let k = self.kin.iter().find(|k| k.id == a.by)?;
        let far = if a.at == At::Waiting { 12.0 } else { NEAR };
        (a.to == me.id && a.at != At::Coming && k.body.pos.distance(self.player.body.pos) < far).then_some(a)
    }

    /// Whether the person acting has what was asked for in their pack.
    pub fn can_give(&self, a: &Ask) -> bool {
        match a.want {
            Want::Item | Want::Food => self.player.bag.count(a.it) >= a.n,
            Want::Remedy => self.player.bag.0.iter().flatten().any(|s| self.helps(a.who.0, s.id)),
            _ => false,
        }
    }

    /// E beside whoever asked: agree, or hand over what they wanted. False if there is nothing
    /// to answer here.
    pub(super) fn answer_near(&mut self) -> bool {
        let Some(a) = self.asking_me().cloned() else { return false };
        if a.at == At::Waiting {
            self.answer(true);
            return true;
        }
        if a.want == Want::Remedy || !self.can_give(&a) {
            return false;
        }
        self.hand_over(&a);
        true
    }

    fn hand_over(&mut self, a: &Ask) {
        self.player.bag.take(a.it, a.n);
        let Some(i) = self.kin.iter().position(|k| k.id == a.by) else { return };
        if matches!(item_def(a.it).kind, ItemKind::Food { .. }) {
            self.kin[i].food = (self.kin[i].food + 35.0).min(100.0);
            self.act(a.by, Do::Eat, 1.8);
        } else {
            self.act(a.by, Do::Cheer, 1.5);
        }
        self.ext.life.ask = None;
        self.ask_done(i, a, self.ext.acting.and_then(|p| self.guest_index(p)));
        self.next_ask(1.0);
    }

    /// A word from the person acting: yes or no.
    pub fn answer(&mut self, yes: bool) {
        let Some(mut a) = self.asking_me().cloned() else { return };
        let Some(i) = self.kin.iter().position(|k| k.id == a.by) else { return };
        let d = def(a.want);
        self.ext.life.unheard = 0;
        if a.at != At::Waiting {
            // Changed their mind: allowed, and taken well.
            if !yes {
                self.kin[i].think("Never mind, then.");
                self.warm_to(a.by, -2);
                self.stop_walk(&a);
                self.ext.life.ask = None;
                self.next_ask(1.0);
            }
            return;
        }
        if !yes {
            let say = self.ask_line(&d.no, &a.about);
            self.kin[i].think(say);
            self.kin[i].wait = 0.0;
            self.act(a.by, Do::Shrug, 1.3);
            self.warm_to(a.by, -1);
            self.ext.life.ask = None;
            self.next_ask(1.3);
            return;
        }
        if self.can_give(&a) && a.want != Want::Remedy {
            self.hand_over(&a);
            return;
        }
        let say = self.ask_line(&d.yes, &a.about);
        self.kin[i].think(say.clone());
        self.act(a.by, Do::Nod, 1.0);
        self.warm_to(a.by, 2);
        a.at = At::Agreed;
        a.line = say;
        a.until = self.tick + u64::from(d.hours) * 1500;
        a.mark = match a.want {
            Want::Trapped => self.stats.rescued,
            Want::Dare => self.stats.calls,
            _ => 0,
        };
        self.kin[i].wait = 0.0;
        match a.want {
            Want::Walk => {
                a.until = self.tick + 95 * 60;
                if !self.kin[i].follow {
                    self.command(super::game::Cmd::Follow(a.by));
                    if let Some(peer) = self.ext.acting {
                        self.ext.leads.push((a.by, peer));
                    }
                }
            }
            Want::Race => {
                a.start = self.tick + 150;
                a.until = self.tick + 60 * 60;
                self.kin[i].wait = 2.5;
            }
            _ => {}
        }
        self.ext.life.ask = Some(a);
    }

    /// A race: whoever is first at the mark, and the runner's legs do what they can.
    fn race_on(&mut self) {
        let Some(a) = self.ext.life.ask.clone() else { return };
        let (Some(goal), Some(i)) = (a.goal, self.kin.iter().position(|k| k.id == a.by)) else { return };
        if self.tick < a.start {
            self.kin[i].wait = 0.3;
            if self.tick + 1 == a.start {
                self.act(a.by, Do::Shout, 0.8);
                let from = self.kin[i].tile();
                if let Some(r) = self.way(from, goal, 4000, |p| p == goal) {
                    self.kin[i].go(r, Task::Walk);
                    self.kin[i].think("GO!");
                }
            }
            return;
        }
        let at = vec2(goal.0 as f32 + 0.5, goal.1 as f32 + 1.0);
        let won = |p: Vec2| (p.x - at.x).abs() < 1.6 && (p.y - at.y).abs() < 4.0;
        let person = self.asked_person(a.to);
        let mine = person.is_some_and(|p| won(p.1));
        if mine || won(self.kin[i].body.pos) {
            self.ext.life.ask = None;
            if mine {
                self.ask_done(i, &a, person.and_then(|p| p.0));
            } else {
                // Losing to a friend costs nothing and makes them very happy.
                let say = self.ask_line(&def(Want::Race).late, "");
                self.kin[i].think(say);
                self.kin[i].spirits = (self.kin[i].spirits + 14.0).min(100.0);
                self.kin[i].remember(self.day, "I won a race against a Lantern.");
                self.warm_to(a.by, 6);
                self.act(a.by, Do::Cheer, 2.4);
            }
            self.next_ask(1.0);
        }
    }
    /// Is Kin `id` running a race now?
    pub(super) fn racing(&self, id: u32) -> bool {
        self.ext
            .life
            .ask
            .as_ref()
            .is_some_and(|a| a.by == id && a.want == Want::Race && a.at == At::Agreed && self.tick >= a.start)
    }

    /// Whether what was agreed has come about.
    fn kept(&self, a: &Ask, who: Option<usize>, pos: Vec2) -> bool {
        let p = self.person(who).0;
        match a.want {
            Want::Remedy => self.ill(a.who.0).is_none_or(|q| q.dosed > 0),
            Want::Walk => self.tick + 5 * 60 >= a.until,
            Want::Bed => self.kin.iter().any(|k| k.id == a.by && k.bed.is_some()),
            Want::Settle => self.between(a.who.0, a.who.1).is_none(),
            Want::Trapped => self.stats.rescued > a.mark,
            Want::Dare => {
                let seen = self.kin.iter().any(|k| k.id == a.by && k.body.pos.distance(pos) < 60.0);
                seen && match a.n {
                    0 => p.body.wet,
                    1 => self.stats.calls > a.mark,
                    _ => p.flow >= 10,
                }
            }
            Want::Item | Want::Food | Want::Race => false,
        }
    }

    fn stop_walk(&mut self, a: &Ask) {
        if a.want == Want::Walk
            && let Some(k) = self.kin.iter_mut().find(|k| k.id == a.by && k.follow)
        {
            k.follow = false;
            k.reset_task();
            self.ext.leads.retain(|l| l.0 != a.by);
        }
    }

    /// Done as promised: thanks, and now and then something in return.
    fn ask_done(&mut self, i: usize, a: &Ask, who: Option<usize>) {
        let say = self.ask_line(&def(a.want).done, &a.about);
        let day = self.day;
        self.stop_walk(a);
        let name = short(&self.person(who).0.name).to_string();
        let k = &mut self.kin[i];
        k.think(say);
        k.spirits = (k.spirits + 14.0).min(100.0);
        k.remember(
            day,
            match a.want {
                Want::Walk => format!("Went for a walk with {name}."),
                Want::Race => format!("{name} beat me in a race. Just."),
                Want::Dare => format!("{name} took my dare!"),
                Want::Settle => format!("{name} got them talking again."),
                Want::Remedy | Want::Trapped => format!("{name} came when I asked."),
                _ => format!("{name} brought me {}.", a.about),
            },
        );
        let at = k.body.center();
        if a.want != Want::Item && a.want != Want::Food {
            self.act(a.by, Do::Cheer, 1.6);
        }
        self.warm_to(a.by, 10);
        self.ext.life.own_mut(a.by).deeds.favours += 1;
        self.fx_at(Sfx::Welcome, at);
        let d = self.ext.life.dice();
        let roll = d.f();
        if roll < 0.45 {
            let w: Vec<f32> = data().gifts.iter().map(|g| g.2).collect();
            if let Some(n) = d.weighted(&w) {
                let (it, n, _) = &data().gifts[n];
                let (it, n) = (find_item(it), *n);
                self.as_person(who, |g| {
                    let left = g.player.bag.add(it, n);
                    g.stores.add(it, left);
                    g.fx.push(Fx::Got { id: it, n });
                });
                let say = self.line(&data().gift_words);
                self.kin[i].think(say);
                self.act(a.by, Do::Offer, 1.6);
            }
        } else if roll < 0.6 {
            self.whisper_place(at);
        }
    }

    /// Instead of a gift, something they have seen and kept to themselves.
    fn whisper_place(&mut self, at: Vec2) {
        let d = |p: &super::world::Place| vec2(p.x as f32, p.y as f32).distance(at);
        let near = self.world.places.iter().filter(|p| !p.found && d(p) < 160.0);
        let Some(p) = near.min_by(|a, b| d(a).total_cmp(&d(b))) else { return };
        let side = if (p.x as f32) < at.x { "west" } else { "east" };
        let deep = self.world.depth_m(p.y as f32);
        let line = format!("There is a hollow place to the {side}, about {deep} fathoms down.");
        self.toast("They tell you a secret", line, Tone::Wonder.color());
    }

    fn ask_late(&mut self, i: usize, a: &Ask) {
        let say = self.ask_line(&def(a.want).late, &a.about);
        self.stop_walk(a);
        self.kin[i].think(say);
        self.warm_to(a.by, -4);
        let who = a.about.clone();
        if matches!(a.want, Want::Item | Want::Food) {
            let day = self.day;
            self.kin[i].remember(day, format!("I was promised {who}."));
        }
    }

    /// What the held item could do for an ill person right here: E gives it. Returns whether it
    /// was given.
    pub(super) fn treat_near(&mut self) -> bool {
        let Some(s) = self.player.held() else { return false };
        let me = self.player.body.center();
        let Some(id) = self
            .kin
            .iter()
            .filter(|k| k.downed <= 0.0 && k.body.center().distance(me) < 2.8)
            .map(|k| k.id)
            .find(|id| self.helps(*id, s.id))
        else {
            return false;
        };
        self.player.bag.take_slot(self.player.sel, 1);
        self.dose(id, 24.0);
        self.warm_to(id, 12);
        let (name, day) = (short(&self.player.name).to_string(), self.day);
        if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
            k.food = (k.food + 15.0).min(100.0);
            k.spirits = (k.spirits + 10.0).min(100.0);
            k.remember(day, format!("{name} looked after me."));
            k.think("That helps. That really helps.");
        }
        self.act(id, if s.id == item::RAG { Do::HoldArm } else { Do::Drink }, 1.8);
        self.fx_at(Sfx::Eat, me);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    fn asked(seed: u64, want: Want) -> Game {
        let mut g = Game::new(seed);
        g.step(&Input::default());
        g.player.body.ground = true;
        let (by, to) = (g.kin[0].id, g.ext.me.as_ref().expect("me").id);
        g.kin[0].body.pos = g.player.body.pos;
        let mut a = Ask { by, to, want, at: At::Waiting, until: g.tick + 3000, ..Ask::default() };
        if want == Want::Item {
            (a.it, a.n, a.about) = (item::ROPE, 4, "4 rope".into());
        }
        g.ext.life.ask = Some(a);
        g
    }

    #[test]
    fn all_three_answers_are_remembered() {
        let fond = |g: &Game| g.ext.life.own(g.kin[0].id).map_or(0, |o| o.fond);
        // Yes, with the thing in the pack: given at once.
        let mut g = asked(5, Want::Item);
        let had = g.player.bag.count(item::ROPE);
        assert!(had >= 4 && g.answer_near());
        assert!(g.ext.life.ask.is_none() && fond(&g) >= 10);
        assert!(
            g.kin[0].memories.iter().any(|m| m.1.contains("brought me 4 rope")),
            "{:?}",
            g.kin[0].memories
        );
        // No.
        let mut g = asked(5, Want::Item);
        g.answer(false);
        assert!(g.ext.life.ask.is_none() && fond(&g) == -1);
        // Not a word.
        let mut g = asked(5, Want::Item);
        for _ in 0..3100 {
            g.tick += 1;
            g.ask_tick();
        }
        assert!(g.ext.life.ask.is_none() && fond(&g) == -2);
        // A promise not kept is minded the most.
        let mut g = asked(5, Want::Item);
        g.player.bag.take(item::ROPE, 99);
        g.answer(true);
        g.tick = g.ext.life.ask.as_ref().expect("agreed").until / 30 * 30 + 30;
        g.ask_tick();
        assert!(g.ext.life.ask.is_none() && fond(&g) == -2, "{}", fond(&g));
    }

    /// Someone away from the keys is not asked every few minutes: each silence makes the next wait
    /// longer, and one answer makes it short again.
    #[test]
    fn nobody_keeps_asking_someone_who_does_not_answer() {
        let wait = |silences: u8| {
            let mut g = asked(5, Want::Item);
            g.ext.life.unheard = silences;
            g.ext.life.ask.as_mut().expect("asked").until = g.tick;
            g.tick = g.tick / 30 * 30 + 30;
            g.ask_tick();
            assert!(g.ext.life.ask.is_none() && g.ext.life.unheard == silences + 1);
            (g.ext.life.next_ask - g.tick) as f32 / 60.0
        };
        assert!(wait(0) >= GAP.0 * 2.0, "{}", wait(0));
        assert!(wait(3) >= GAP.0 * 5.0, "{}", wait(3));
        assert!(wait(200) <= GAP.1 * 5.0, "they never quite give up");
        let mut g = asked(5, Want::Item);
        g.ext.life.unheard = 4;
        g.answer(false);
        assert_eq!(g.ext.life.unheard, 0);
    }

    #[test]
    fn a_walk_ends_by_itself() {
        let mut g = asked(5, Want::Walk);
        g.answer(true);
        assert!(g.kin[0].follow);
        g.tick = g.ext.life.ask.as_ref().expect("agreed").until / 30 * 30;
        g.ask_tick();
        assert!(!g.kin[0].follow && g.ext.life.ask.is_none());
    }
}
