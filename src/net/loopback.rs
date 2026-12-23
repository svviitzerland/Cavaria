//! A server and one guest in one process, with no sockets: the server's half of each tick as the
//! dedicated server runs it (one tick of the guest's controls a tick, effects routed by
//! `heard_by`, an update every `SNAP_EVERY` ticks and the slow part every `FULL_EVERY`), and the
//! guest's half through the real `Remote`. Messages wait `lag` ticks each way. For tests and the
//! shot tool, to hold what a guest sees against a world of one.
use super::remote::Remote;
use super::wire::{Sent, ground_diff};
use super::{Down, FULL_EVERY, SNAP_EVERY, Up, frame, heard_by, whose};
use crate::sim::game::{Fx, Game};
use crate::sim::guests::Who;
use crate::sim::player::Input;
use crate::sim::save;
use crate::sim::world::Chunk;
use std::collections::{HashMap, HashSet, VecDeque};

/// The peer number of the one guest.
pub const PEER: u32 = 1;

pub struct Loopback {
    /// The server's world. Its own `player` is a first Lantern nobody steers.
    pub server: Game,
    pub remote: Remote,
    /// The guest's copy of the world.
    pub client: Game,
    /// Ticks each message spends on the way, each way.
    pub lag: usize,
    /// Bytes sent down to the guest so far, as they would go over the wire.
    pub bytes: usize,
    sent: Sent,
    /// Changed ground as it was last sent, by chunk.
    shadow: HashMap<(i32, i32), Chunk>,
    inputs: VecDeque<(u32, Input)>,
    ack: u32,
    fx: Vec<Fx>,
    down: VecDeque<(u64, Down)>,
    up: VecDeque<(u64, Up)>,
    now: u64,
}

impl Loopback {
    /// A new world of `seed` with one guest joined.
    pub fn new(seed: u64) -> Loopback {
        let mut server = Game::new(seed);
        let i = server.add_guest(PEER);
        server.fx.clear();
        server.world.dirty = Some(HashSet::new());
        let bytes = server.view_as(Some(i), save::encode);
        let client = save::decode(&bytes).expect("a world reads back");
        Loopback {
            server,
            remote: Remote::unplugged(PEER),
            client,
            lag: 0,
            bytes: 0,
            sent: Sent::default(),
            shadow: HashMap::new(),
            inputs: VecDeque::new(),
            ack: 0,
            fx: vec![],
            down: VecDeque::new(),
            up: VecDeque::new(),
            now: 0,
        }
    }

    /// The guest's index on the server.
    pub fn guest(&self) -> usize {
        self.server.guest_index(PEER).expect("the guest is in")
    }

    /// One tick on both sides: the guest's controls, the server's step, and whatever arrives.
    /// The effects the guest's copy received or showed are left in `client.fx`.
    pub fn tick(&mut self, input: &Input, sel: usize) {
        self.now += 1;
        self.remote.input(&mut self.client, input, sel);
        let out = self.remote.outbox.as_mut().map(std::mem::take).unwrap_or_default();
        self.up.extend(out.into_iter().map(|m| (self.now + self.lag as u64, m)));
        let i = self.guest();
        let mut owned = vec![];
        while self.up.front().is_some_and(|m| m.0 <= self.now) {
            let Some((_, m)) = self.up.pop_front() else { break };
            match m {
                Up::Input { seq, sel, pads } => {
                    let slots = self.server.ext.guests[i].player.bag.0.len();
                    self.server.ext.guests[i].player.sel = usize::from(sel).min(slots - 1);
                    for (k, p) in pads.iter().enumerate() {
                        self.inputs.push_back((seq.wrapping_add(k as u32), p.input()));
                    }
                }
                Up::Cmd(c) => owned.push((self.server.guest_command(i, c), Who::Guest(PEER))),
                _ => {}
            }
        }
        // What a command did to somebody else.
        owned.append(&mut self.server.ext.owned);
        let input = match self.inputs.pop_front() {
            Some((n, inp)) => {
                self.ack = n;
                inp
            }
            None => Input::default(),
        };
        owned.extend(self.server.step_with(&Input::default(), &[input]));
        let me = self.server.ext.guests[i].player.body.center();
        for (k, f) in std::mem::take(&mut self.server.fx).iter().enumerate() {
            self.fx.extend(heard_by(f, whose(&owned, k), Who::Guest(PEER), me));
        }
        if self.server.tick.is_multiple_of(SNAP_EVERY) {
            self.send_step();
        }
        while self.down.front().is_some_and(|m| m.0 <= self.now) {
            let Some((_, m)) = self.down.pop_front() else { break };
            self.remote.take(&mut self.client, m);
        }
    }

    fn send_step(&mut self) {
        let i = self.guest();
        let full = self.server.tick.is_multiple_of(FULL_EVERY);
        let (ack, sent) = (self.ack, &mut self.sent);
        let (mut tick, patch) =
            self.server.view_as_mut(Some(i), |g| (sent.tick(g, ack), if full { sent.full(g) } else { None }));
        let dirty: Vec<(i32, i32)> =
            self.server.world.dirty.as_mut().map(|d| d.drain().collect()).unwrap_or_default();
        for cell in dirty {
            let Some(c) = self.server.world.chunk(cell.0, cell.1) else { continue };
            tick.ground.extend(ground_diff(self.shadow.get(&cell), &c));
            self.shadow.insert(cell, c);
        }
        tick.fx = std::mem::take(&mut self.fx);
        let at = self.now + self.lag as u64;
        for m in [Some(Down::Tick(Box::new(tick))), patch.map(Down::Full)].into_iter().flatten() {
            self.bytes += frame(&m).len();
            self.down.push_back((at, m));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::{TileId, item, tile, tile_def};
    use crate::sim::game::{Cmd, DAY_SECS, Sfx};
    use crate::sim::ice::is_ice;
    use crate::sim::inv::Stack;
    use crate::sim::player::REACH;
    use crate::sim::season::Season;
    use crate::sim::talk::Voice;
    use crate::sim::waters::{Kind, Water};
    use crate::sim::worldgen;
    use glam::{Vec2, vec2};
    use std::mem::discriminant;

    /// A plain block in reach to dig at, and where to aim.
    fn block(g: &Game) -> ((i32, i32), Vec2) {
        let c = g.player.body.center();
        for dy in [1, 2, 0, -1] {
            for dx in [1, -1, 2, -2] {
                let aim = vec2(c.x.floor() + dx as f32 + 0.5, c.y.floor() + dy as f32 + 0.5);
                if let Some(t) = g.dig_target(aim)
                    && matches!(g.world.get(t.0, t.1), tile::DIRT | tile::CLAY | tile::GRASS | tile::STONE)
                    && aim.distance(c) < REACH
                {
                    return (t, vec2(t.0 as f32 + 0.5, t.1 as f32 + 0.5));
                }
            }
        }
        panic!("nothing to dig near {c}");
    }

    fn pick(g: &mut Game) {
        g.player.bag.0[0] = Some(Stack { id: item::PICK_FLINT, n: 1 });
    }

    /// The kinds of effect (and, for blows, which tile) a run produced.
    fn kinds(fx: &[Fx]) -> Vec<String> {
        let mut v: Vec<String> = fx
            .iter()
            .map(|f| match f {
                Fx::Strike { tile, mine, .. } => format!("Strike {tile} {mine}"),
                Fx::Break { tile, mine, .. } => format!("Break {tile} {mine}"),
                Fx::Sound(s, _) => format!("Sound {s:?}"),
                Fx::Got { id, .. } => format!("Got {id}"),
                f => format!("{:?}", discriminant(f)),
            })
            .collect();
        v.sort();
        v.dedup();
        v
    }

    #[test]
    fn a_guest_digging_sees_what_a_player_alone_sees() {
        let mut l = Loopback::new(5);
        l.lag = 4;
        let i = l.guest();
        // Both stand on the same spot with the same pick: one alone, one as a guest.
        let mut alone = save::decode(&save::encode(&l.server)).unwrap();
        let at = l.server.ext.guests[i].player.body.pos;
        alone.player.teleport(at);
        alone.kin.clear();
        alone.mobs.clear();
        pick(&mut alone);
        l.server.ext.guests[i].player.bag.0[0] = Some(Stack { id: item::PICK_FLINT, n: 1 });
        for _ in 0..30 {
            l.tick(&Input::default(), 0);
        }
        l.client.fx.clear();
        let (t, aim) = block(&alone);
        let was = alone.world.get(t.0, t.1);
        assert_eq!(l.client.world.get(t.0, t.1), was, "both start from the same ground");
        let dig = Input { main: true, main_hit: true, aim, ..Default::default() };
        let (mut solo, mut guest) = (vec![], vec![]);
        let mut cracked = false;
        for _ in 0..240 {
            alone.step(&dig);
            solo.append(&mut alone.fx);
            l.tick(&dig, 0);
            guest.append(&mut l.client.fx);
            cracked |= l.client.world.damage.contains_key(&t);
        }
        assert_ne!(alone.world.get(t.0, t.1), was, "alone, the block broke");
        assert_ne!(l.client.world.get(t.0, t.1), was, "and on the guest's screen too");
        assert!(cracked, "the guest saw the block crack while digging");
        let want: Vec<String> = kinds(&solo)
            .into_iter()
            .filter(|k| k.starts_with("Strike") || k.starts_with("Break") || k.starts_with("Got"))
            .collect();
        let got = kinds(&guest);
        for k in &want {
            assert!(got.contains(k), "the guest missed {k}: alone {want:?}, guest {got:?}");
        }
        // Each blow is heard once, though shown ahead of the server.
        let strikes = |fx: &[Fx]| fx.iter().filter(|f| matches!(f, Fx::Strike { mine: true, .. })).count();
        let (a, b) = (strikes(&solo), strikes(&guest));
        assert!(b <= a + 1 && b + 2 >= a, "{a} blows alone, {b} on the guest's screen");
    }

    #[test]
    fn the_guest_swings_and_rests_like_a_player_alone() {
        let mut l = Loopback::new(5);
        l.lag = 5;
        let i = l.guest();
        l.server.ext.guests[i].player.bag.0[0] = Some(Stack { id: item::PICK_FLINT, n: 1 });
        for _ in 0..20 {
            l.tick(&Input::default(), 0);
        }
        let (_, aim) = block(&l.client);
        let dig = Input { main: true, aim, ..Default::default() };
        let mut swung = false;
        for _ in 0..90 {
            // A shove now and then, as a creature would, to make the server correct the guess.
            l.server.ext.guests[i].player.body.vel.x += 0.3;
            l.tick(&dig, 0);
            swung |= l.client.player.swing > 0.5;
        }
        assert!(swung, "blows show at once");
        assert!(l.remote.corrections > 0, "the server corrected the guess");
        for _ in 0..30 {
            l.tick(&Input { aim, ..Default::default() }, 0);
        }
        assert!(l.client.player.swing == 0.0, "the arm comes to rest: {}", l.client.player.swing);
        // Drawn once: as the player, never also as a Kin among the others.
        let me = l.client.ext.me.as_ref().map(|k| k.id);
        assert!(me.is_some() && l.client.kin.iter().all(|k| Some(k.id) != me), "the guest is drawn twice");
    }

    #[test]
    fn a_crack_shown_ahead_goes_when_the_server_took_no_blow() {
        let mut l = Loopback::new(5);
        for _ in 0..10 {
            l.tick(&Input::default(), 0);
        }
        let (t, aim) = block(&l.client);
        // The server hears nothing: the link is slow beyond measure.
        l.lag = 10_000;
        l.tick(&Input { main: true, main_hit: true, aim, ..Default::default() }, 0);
        assert!(l.client.world.damage.contains_key(&t), "the blow cracks at once");
        let hard = tile_def(l.client.world.get(t.0, t.1)).hard;
        assert!(l.client.world.damage[&t] < hard, "but never breaks here");
        for _ in 0..60 {
            l.tick(&Input { aim, ..Default::default() }, 0);
        }
        assert!(!l.client.world.damage.contains_key(&t), "unconfirmed, the crack heals");
    }

    /// What the Kin plan, who is away, why someone does what they do, and ranks of perks all come
    /// from the server. A guest may look, and only the host may switch habits.
    #[test]
    fn a_guest_sees_the_colonys_plans_but_does_not_set_its_habits() {
        use crate::sim::game::Cmd;
        use crate::sim::mind::Habit;
        let mut l = Loopback::new(7);
        let who = l.server.kin[0].id;
        let m = &mut l.server.ext.mind;
        m.built = 3;
        m.far = 210;
        m.site_left = 17;
        m.plans.insert((5, 5));
        m.trek = Some(crate::sim::trek::Trek { who: vec![who], goal: (40, 90), ..Default::default() });
        l.server.ext.renown.perks = vec!["delvers".into()];
        l.server.ext.renown.more = vec![("delvers".into(), 4)];
        l.server.kin[0].gear.why = "the way out is dark".into();
        // Not to be overwritten by the next decision in this short while.
        l.server.kin[0].wait = 30.0;
        for _ in 0..FULL_EVERY * 2 {
            l.tick(&Input::default(), 0);
        }
        let (a, b) = (&l.server.ext, &l.client.ext);
        assert_eq!((b.mind.built, b.mind.far), (3, 210));
        assert_eq!(b.mind.plans, a.mind.plans);
        assert_eq!(b.mind.site_left, 17, "the panel counts the same blocks");
        assert_eq!(b.renown.rank("delvers"), 5);
        assert!(l.client.boons.of(crate::sim::renown::Boon::Dig) > 0.2, "and it counts for them");
        assert_eq!(b.mind.trek.is_some(), a.mind.trek.is_some());
        let why = |g: &Game| g.kin.iter().find(|k| k.id == who).map(|k| k.gear.why.clone());
        assert!(why(&l.client).is_some_and(|w| !w.is_empty()), "the reason came along");
        // A guest asks to stop the building. Nothing changes.
        let g = l.guest();
        l.server.guest_command(g, Cmd::Habit(Habit::Build, false));
        assert!(!l.server.ext.mind.no_build);
        l.server.command(Cmd::Habit(Habit::Build, false));
        assert!(l.server.ext.mind.no_build);
        for _ in 0..FULL_EVERY * 2 {
            l.tick(&Input::default(), 0);
        }
        assert!(l.client.ext.mind.no_build, "the host's choice shows");
    }

    /// Somebody else fishing is seen: the rod in their hands, the float, and a fight that goes on here as it
    /// does there, for a few words a second.
    #[test]
    fn the_rod_and_line_of_another_player_are_seen() {
        use crate::sim::fishing::{Fight, Turned, data};
        use crate::sim::nature::Line;
        let mut l = Loopback::new(7);
        l.lag = 8;
        let i = l.guest();
        // Both on the bank of the pond near home, in early summer.
        l.server.keep_world();
        l.server.set_date(9.4);
        let h = l.server.world.hearth.0;
        let k = l.server.world.waters_near(h - 130, h + 130)[0];
        let bank = vec2((k.x - k.half - 2) as f32 + 0.5, k.level as f32 - 1.0);
        l.server.player.teleport(bank);
        l.server.ext.guests[i].player.teleport(bank - vec2(1.0, 0.0));
        l.server.player.bag.0[0] = Some(Stack { id: item::ROD_SILVER, n: 1 });
        l.server.player.sel = 0;
        let who = l.server.ext.me.as_ref().expect("the first player").id;
        for _ in 0..90 {
            l.tick(&Input::default(), 0);
        }
        let casts = &l.client.ext.casts;
        assert!(casts.len() == 1 && casts[0].who == who && casts[0].rod == item::ROD_SILVER, "{casts:?}");
        assert!(casts[0].line.is_none() && l.server.ext.casts.is_empty());
        let hook = vec2(k.x as f32 + 0.5, k.level as f32 + 0.1);
        let wait = Line { bobber: hook, wait: 5.0, ..Line::default() };
        // A fish that stays on for six seconds although nobody reels.
        let fight = (1..99).map(|s| Fight::new(0, data().fish[0].big * 1.4, 6.0, hook, s)).find(|f| {
            let mut f = *f;
            (0..370).all(|_| f.step(1.0).is_none_or(|e| matches!(e, Turned::Mood | Turned::Bolt)))
        });
        // Where the float or the fish was there over the last quarter of a second.
        let mut there = VecDeque::new();
        let (mut far, mut told, mut bytes) = (0.0f32, 0, 0);
        for t in 0..60 * 9 {
            if t < 180 {
                // Nothing bites, and there is nothing to say about it.
                (l.server.ext.nature.line, l.server.ext.nature.floating) = (Some(wait), true);
            } else if t == 180 {
                l.server.ext.nature.line = Some(Line { fight, ..wait });
            }
            let was = l.down.len();
            l.tick(&Input::default(), 0);
            if l.down.len() > was
                && let Some((_, Down::Tick(d))) = l.down.iter().rev().find(|d| matches!(d.1, Down::Tick(_)))
            {
                told += usize::from(d.casts.is_some());
                bytes += d.casts.as_ref().and_then(|c| postcard::to_stdvec(c).ok()).map_or(0, |v| v.len());
            }
            there.push_front(l.server.ext.nature.line.expect("the line is out").bobber);
            there.truncate(15);
            if t > 30 {
                let here = l.client.ext.casts.first().and_then(|c| c.line).expect("the line is seen");
                assert!(t < 200 || here.fight.is_some(), "the fight is seen");
                far = far.max(there.iter().map(|p| p.distance(here.bobber)).fold(9.0, f32::min));
            }
        }
        println!("{told} words in 9 s, {bytes} bytes, at most {far:.2} tiles off");
        assert!(told < 30 && far < 0.5, "{told} words, {far} tiles off");
        l.server.player.sel = 1;
        for _ in 0..30 {
            l.tick(&Input::default(), 0);
        }
        assert!(l.client.ext.casts.is_empty(), "the rod is put away");
    }

    /// A line that only waits goes on by itself on the screen of whoever holds it. It is told when it lies there,
    /// shortly before a bite, at the bite and when that is over.
    #[test]
    fn a_line_that_waits_is_hardly_told() {
        use crate::sim::nature::Line;
        let mut l = Loopback::new(5);
        l.lag = 8;
        let i = l.guest();
        l.server.keep_world();
        l.server.set_date(9.4);
        let h = l.server.world.hearth.0;
        let k = l.server.world.waters_near(h - 130, h + 130)[0];
        let bank = vec2((k.x - k.half - 2) as f32 + 0.5, k.level as f32 - 1.0);
        l.server.player.teleport(bank);
        let guest = &mut l.server.ext.guests[i].player;
        guest.teleport(bank);
        guest.bag.0[0] = Some(Stack { id: item::ROD_SILVER, n: 1 });
        guest.sel = 0;
        for _ in 0..90 {
            l.tick(&Input::default(), 0);
        }
        let hook = vec2(k.x as f32 + 0.5, k.level as f32 + 0.1);
        let wait = Line { bobber: hook, wait: 8.0, ..Line::default() };
        (l.server.ext.guests[i].line, l.server.ext.guests[i].floating) = (Some(wait), true);
        let (mut told, mut far, mut off) = (0, 0.0f32, 0.0f32);
        // A screen shows what was when the word left, so it is held against the line of that moment.
        let mut there = VecDeque::new();
        for t in 0..60 * 9 {
            let was = l.down.len();
            l.tick(&Input { aim: hook, ..Input::default() }, 0);
            if l.down.len() > was
                && let Some((_, Down::Tick(d))) = l.down.iter().rev().find(|d| matches!(d.1, Down::Tick(_)))
            {
                told += usize::from(d.line.is_some());
            }
            there.push_front(l.server.ext.guests[i].line);
            there.truncate(l.lag + 1);
            if let (Some(Some(a)), Some(b)) = (there.back(), l.client.ext.nature.line)
                && t > 20
                && a.wait < 7.9
            {
                far = far.max(a.bobber.distance(b.bobber));
                off = off.max((a.wait - b.wait).abs());
            }
        }
        println!("told {told} times in 9 s, at most {far:.2} tiles and {off:.2} s off");
        assert!((3..=6).contains(&told), "told {told} times");
        assert!(far < 0.25 && off < 0.35, "{far} tiles and {off} s off");
        assert!(l.client.ext.nature.line.is_some(), "it is still out");
    }

    #[test]
    fn a_guest_fights_a_big_fish_smoothly_over_a_slow_line() {
        use crate::sim::fishing::{Fight, Mood, data};
        use crate::sim::nature::Line;
        let mut l = Loopback::new(5);
        // A quarter of a second there and back.
        l.lag = 8;
        let i = l.guest();
        l.server.ext.guests[i].player.bag.0[0] = Some(Stack { id: item::ROD_SILVER, n: 1 });
        for _ in 0..30 {
            l.tick(&Input::default(), 0);
        }
        let at = l.server.ext.guests[i].player.body.center();
        let kg = data().fish[0].big * 1.4;
        let hook = at + vec2(6.0, 1.0);
        let fight = Some(Fight::new(0, kg, 6.0, hook, 77));
        let line = Line { bobber: hook, fight, ..Line::default() };
        (l.server.ext.guests[i].line, l.server.ext.guests[i].floating) = (Some(line), true);
        let (mut jump, mut last, mut felt, mut sent) = (0.0f32, None::<f32>, None, 0usize);
        let (mut caught, mut ticks) = (false, 0);
        for t in 0..60 * 40 {
            let f = l.client.ext.nature.line.and_then(|l| l.fight);
            let mut inp = Input { aim: hook, ..Input::default() };
            if let Some(f) = f {
                inp.main = f.ten < 0.75 && f.mood != Mood::Jump;
                inp.x = match f.mood {
                    Mood::Run => -f32::from(f.side),
                    Mood::Sulk => {
                        if t / 12 % 2 == 0 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    _ => 0.0,
                };
                if inp.main && felt.is_none() {
                    felt = Some(t);
                }
                if let Some(was) = last {
                    jump = jump.max((f.ten - was).abs());
                }
                last = Some(f.ten);
                ticks += 1;
            }
            let was = l.down.len();
            l.tick(&inp, 0);
            if l.down.len() > was
                && let Some((_, Down::Tick(d))) = l.down.iter().rev().find(|d| matches!(d.1, Down::Tick(_)))
            {
                sent += usize::from(d.line.is_some());
            }
            if let (Some(a), Some(b)) = (f, l.client.ext.nature.line.and_then(|l| l.fight))
                && felt == Some(t)
            {
                assert!(b.reel && !a.reel, "the reel answers in the same tick");
            }
            caught |= l.client.fx.iter().any(|f| matches!(f, Fx::Caught { size: 1.., .. }));
            l.client.fx.clear();
            if caught {
                break;
            }
        }
        println!("{ticks} ticks of fight, {sent} lines sent, the bar's biggest step {jump:.3}");
        assert!(caught, "the server gave the catch");
        assert!(jump < 0.12, "the tension jumps by {jump}");
        assert!(sent * 8 < ticks, "{sent} lines in {ticks} ticks is a flood");
        assert!(l.client.ext.life.records.is_empty() || l.server.ext.life.records.len() == 1);
    }

    #[test]
    fn a_guest_sees_scenes_illness_and_a_passing_and_answers_an_ask() {
        use crate::sim::asks::Want;
        let mut l = Loopback::new(5);
        l.lag = 6;
        let i = l.guest();
        l.server.day = 5;
        l.server.next_tide = 99;
        while l.server.kin.len() < 4 {
            let at = l.server.ext.guests[i].player.body.pos;
            l.server.spawn_kin(at);
        }
        let at = l.server.ext.guests[i].player.body.pos;
        for _ in 0..130 {
            l.tick(&Input::default(), 0);
        }
        l.client.fx.clear();
        let mut seen = vec![];
        let mut run = |l: &mut Loopback, n: usize, inp: &Input| {
            for _ in 0..n {
                l.tick(inp, 0);
                seen.append(&mut l.client.fx);
            }
            std::mem::take(&mut seen)
        };
        assert!(l.server.stage_now("high_five_miss", at, 1, 0));
        let fx = run(&mut l, 20, &Input::default());
        assert!(
            fx.iter().any(|f| matches!(f, Fx::Scene { cast, .. } if cast.len() == 2)),
            "the scene is told"
        );
        // Illness is on every screen within two seconds.
        assert!(l.server.sicken(2, 0));
        let id = l.server.kin[2].id;
        run(&mut l, 140, &Input::default());
        assert!(l.client.ill(id).is_some(), "the guest sees who is ill");
        // An ask made to the guest, answered by the guest.
        let me = l.client.ext.me.as_ref().unwrap().id;
        l.server.kin[3].body.pos = l.server.ext.guests[i].player.body.pos + vec2(1.0, 0.0);
        l.server.ask_now(3, Want::Food);
        l.server.ext.life.ask.as_mut().unwrap().to = me;
        run(&mut l, 200, &Input::default());
        assert!(l.client.asking_me().is_some(), "the prompt shows on their screen");
        l.remote.command(Cmd::Answer(false));
        run(&mut l, 60, &Input::default());
        assert!(l.server.ext.life.ask.is_none(), "and their no is heard");
        // Someone dies in sight.
        let who = l.server.kin[0].id;
        l.server.kin[0].body.pos = l.server.ext.guests[i].player.body.pos;
        l.server.lay_to_rest(0);
        let fx = run(&mut l, 20, &Input::default());
        assert!(fx.iter().any(|f| matches!(f, Fx::Passing { who: k, .. } if k.id == who)));
        run(&mut l, 130, &Input::default());
        assert!(l.client.ext.life.stones.len() == 1, "the stone can be read there too");
    }

    /// A guest on the bank of the pond near home in the green woods, on a day of the year, with
    /// nobody else about.
    fn by_the_pond(day: f32) -> (Loopback, Water) {
        let seed = (1..99).find(|s| worldgen::preview(*s).climate == 0).expect("the green woods");
        let mut l = Loopback::new(seed);
        let i = l.guest();
        let h = l.server.world.hearth.0;
        let k = l.server.world.waters_near(h - 130, h + 130).into_iter().find(|k| k.kind == Kind::Pond);
        let k = k.expect("a pond near home");
        l.server.mobs.clear();
        l.server.kin.clear();
        let bank = vec2((k.x - k.half - 2) as f32 + 0.5, (k.level - 1) as f32);
        l.server.ext.guests[i].player.teleport(bank);
        l.server.set_date(day);
        wait(&mut l, 3.0, &Input::default());
        (l, k)
    }
    fn wait(l: &mut Loopback, secs: f32, input: &Input) {
        for _ in 0..(secs * 60.0) as u32 {
            l.server.mobs.clear();
            l.tick(input, 0);
        }
    }
    fn top(g: &Game, k: &Water) -> Vec<TileId> {
        (k.x - k.half..=k.x + k.half).map(|x| g.world.get(x, k.level)).collect()
    }

    #[test]
    fn a_guest_sees_the_lake_freeze_and_goes_through_thin_ice() {
        let (mut l, k) = by_the_pond(17.6);
        l.lag = 4;
        let i = l.guest();
        // The calendar turns quickly, the ice comes at its own pace, and both see the same.
        let (mut some, mut n) = (0, 0);
        while top(&l.server, &k).iter().any(|t| !is_ice(*t)) {
            let t = l.server.time + 0.05;
            (l.server.day, l.server.time) = (l.server.day + t as u32, t.fract());
            wait(&mut l, 2.0, &Input::default());
            assert_eq!(top(&l.client, &k), top(&l.server, &k), "day {:.2}", l.server.world.now.t);
            some += usize::from(top(&l.client, &k).iter().any(|t| is_ice(*t)));
            n += 1;
            assert!(n < 120, "it never closed");
        }
        assert!(some > 3, "a guest saw it come: {some}");
        assert_eq!(l.client.world.now.season, Season::Winter);
        assert!((l.client.world.now.air[0] - l.server.world.now.air[0]).abs() < 0.02);
        // Standing on the thin middle it creaks for a guest too, and then they are in the water.
        assert_eq!(l.server.world.get(k.x, k.level), tile::THIN_ICE);
        l.server.ext.guests[i].player.teleport(vec2(k.x as f32 + 0.5, k.level as f32));
        l.client.fx.clear();
        let mut heard = vec![];
        for _ in 0..240 {
            l.tick(&Input::default(), 0);
            heard.append(&mut l.client.fx);
        }
        let heard = kinds(&heard);
        for want in [format!("Sound {:?}", Sfx::IceCreak), format!("Break {} false", tile::THIN_ICE)] {
            assert!(heard.contains(&want), "no {want} in {heard:?}");
        }
        assert!(l.client.player.body.wet && l.server.ext.guests[i].player.body.wet);
        assert_eq!(top(&l.client, &k), top(&l.server, &k));
        // It looks the same to both, the hole that begins to close too.
        let looks = |g: &Game| {
            (k.x - k.half..=k.x + k.half).map(|x| g.ice_looks(x).expect("water")).collect::<Vec<_>>()
        };
        let (a, b) = (looks(&l.client), looks(&l.server));
        assert!(b.iter().any(|l| l.hole), "{b:?}");
        for (a, b) in a.iter().zip(&b) {
            let near = [(a.thick, b.thick), (a.skin, b.skin), (a.old, b.old), (a.rot, b.rot)];
            assert!(
                (a.y, a.hole) == (b.y, b.hole) && near.iter().all(|v| (v.0 - v.1).abs() < 0.05),
                "{a:?} {b:?}"
            );
        }
    }

    #[test]
    fn a_guest_glides_on_ice_without_a_correction() {
        let (mut l, k) = by_the_pond(21.0);
        l.lag = 5;
        let i = l.guest();
        l.server.ext.guests[i].player.teleport(vec2(k.x as f32 + 0.5 - 3.0, k.level as f32));
        wait(&mut l, 1.0, &Input::default());
        let was = l.remote.corrections;
        let from = l.client.player.body.pos.x;
        for x in [1.0, 0.0, -1.0, 0.0] {
            wait(&mut l, 0.5, &Input { x, ..Default::default() });
        }
        assert!((l.client.player.body.pos.x - from).abs() > 0.5 || l.client.player.body.vel.x != 0.0);
        assert_eq!(l.remote.corrections, was, "the guess slides as the server does");
    }

    /// Cem has the first Lantern and keeps the world, Ada is the guest.
    fn talkers(seed: u64) -> Loopback {
        let mut l = Loopback::new(seed);
        l.server
            .seat_voices([Voice::new(None, "Cem", true, false), Voice::new(Some(PEER), "Ada", false, false)]);
        l
    }
    /// What reaches the guest's screen in so many ticks.
    fn hears(l: &mut Loopback, ticks: usize) -> Vec<String> {
        let mut out = vec![];
        for _ in 0..ticks {
            l.tick(&Input::default(), 0);
            for f in l.client.fx.drain(..) {
                match f {
                    Fx::Said { name, text, way, .. } => out.push(format!("{name} {way:?}: {text}")),
                    Fx::Answer { text, ok } => out.push(format!("{ok}: {text}")),
                    _ => {}
                }
            }
        }
        out
    }

    #[test]
    fn a_guest_talks_and_types_commands() {
        let mut l = talkers(7);
        l.lag = 5;
        l.remote.command(Cmd::Say("Hello!".into()));
        assert_eq!(hears(&mut l, 30), ["Ada Aloud: Hello!"]);
        l.server.command(Cmd::Say("Hello, Ada.".into()));
        l.server.command(Cmd::Say("/tell ada there is silver below".into()));
        assert_eq!(hears(&mut l, 30), ["Cem Aloud: Hello, Ada.", "Cem Quiet: there is silver below"]);
        // What Cem alone is told stays with Cem.
        l.server.command(Cmd::Say("/where".into()));
        l.server.command(Cmd::Say("/give torhc".into()));
        assert_eq!(hears(&mut l, 30), Vec::<String>::new());
        // A guest is no keeper, whatever their own copy of the game would say.
        let torches = |g: &Game| g.player.bag.count(item::TORCH);
        let had = torches(&l.client);
        l.remote.command(Cmd::Say("/give torch 10".into()));
        assert_eq!(hears(&mut l, 30), ["false: Only a keeper of this world can do that."]);
        assert_eq!(l.server.ext.guests[0].player.bag.count(item::TORCH), had);
        l.server.command(Cmd::Say("/give torch 10 ada".into()));
        hears(&mut l, 30);
        assert_eq!(torches(&l.client), had + 10, "Ada sees them in their pack");
        // Named by the owner, they may, and only they get the answer.
        let me = l.guest();
        l.server
            .seat_voices([Voice::new(None, "Cem", true, false), Voice::new(Some(PEER), "Ada", true, false)]);
        l.remote.command(Cmd::Say("/go east 200".into()));
        let said = hears(&mut l, 60);
        assert!(said.len() == 1 && said[0].starts_with("true: You are on the surface"), "{said:?}");
        let at = l.server.ext.guests[me].player.body.pos;
        assert!(l.client.player.body.pos.distance(at) < 1.0, "their own screen follows them there");
        assert!(at.distance(l.server.player.body.pos) > 80.0, "and Cem stays");
    }

    #[test]
    fn words_cost_nothing_while_nobody_talks() {
        const TICKS: usize = 1200;
        let bytes = |seated: bool, line: Option<&str>| {
            let mut l = if seated { talkers(7) } else { Loopback::new(7) };
            hears(&mut l, 240);
            l.bytes = 0;
            for t in 0..TICKS / 120 {
                if let Some(s) = line {
                    l.server.command(Cmd::Say(s.into()));
                }
                assert_eq!(hears(&mut l, 120).len(), usize::from(line.is_some()), "{t}");
            }
            l.bytes
        };
        let line = "There is silver below the old shaft.";
        let (alone, quiet, talk) = (bytes(false, None), bytes(true, None), bytes(true, Some(line)));
        println!("{alone} bytes in 20 s alone, {quiet} on a server, {talk} with a line every two seconds");
        assert_eq!(alone, quiet);
        assert!(talk > quiet && talk - quiet < TICKS / 120 * (line.len() + 40));
    }

    #[test]
    fn ice_and_snow_cost_a_guest_next_to_nothing() {
        // KB a second for a guest on the bank, a minute each.
        let rate = |day: f32, still: bool| {
            let (mut l, _) = by_the_pond(day);
            l.server.ext.year.still = still;
            l.server.ext.nature.weather.rain = 1.0;
            l.bytes = 0;
            wait(&mut l, 60.0, &Input::default());
            l.bytes as f32 / 60.0 / 1000.0
        };
        let all = [
            ("no year", 8.0, true),
            ("summer", 8.0, false),
            ("freezing", 19.6, false),
            ("thaw", 24.4, false),
        ]
        .map(|(name, day, still)| (name, rate(day, still)));
        println!("{all:?} at {DAY_SECS} s a day");
        assert!(all.iter().all(|a| a.1 < all[0].1 + 0.5), "{all:?}");
    }
}
