//! A server and one guest in one process, with no sockets: the server's half of each tick as the
//! dedicated server runs it (one tick of the guest's controls a tick, effects routed by
//! `heard_by`, an update every `SNAP_EVERY` ticks and the slow part every `FULL_EVERY`), and the
//! guest's half through the real `Remote`. Messages wait `lag` ticks each way. For tests and the
//! shot tool, to hold what a guest sees against a world of one.
use super::remote::Remote;
use super::wire::{Ground, Sent};
use super::{Down, FULL_EVERY, SNAP_EVERY, Up, heard_by};
use crate::sim::game::{Fx, Game};
use crate::sim::guests::Who;
use crate::sim::player::Input;
use crate::sim::save;
use std::collections::{HashSet, VecDeque};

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
    sent: Sent,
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
            sent: Sent::default(),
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
            let who = owned.iter().find(|o| o.0.contains(&k)).map(|o| o.1);
            self.fx.extend(heard_by(f, who, Who::Guest(PEER), me));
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
        tick.ground =
            dirty.iter().filter_map(|c| self.server.world.chunk(c.0, c.1)).map(Ground::Whole).collect();
        tick.fx = std::mem::take(&mut self.fx);
        let at = self.now + self.lag as u64;
        self.down.push_back((at, Down::Tick(Box::new(tick))));
        if let Some(p) = patch {
            self.down.push_back((at, Down::Full(p)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::db::{item, tile, tile_def};
    use crate::sim::inv::Stack;
    use crate::sim::player::REACH;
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
        let line = Line { bobber: hook, vel: Vec2::ZERO, wait: 0.0, lava: false, fight };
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
        l.remote.command(crate::sim::game::Cmd::Answer(false));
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
}
