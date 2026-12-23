//! More than one Lantern: other people in the same world, each steering a Kin of their own.
//!
//! The rules for a steered person all live on `Game::player` (movement, digging, reach,
//! cooldowns, the pack). Rather than teach every system about many players, a guest's `Player` is
//! swapped into `Game::player` for the moment their own controls are applied, and swapped back
//! out afterwards. Everything the one Lantern can do, a guest can do the same way, checked by the
//! same code. What runs once a tick for the whole world (creatures, Kin, weather) still looks at
//! the first Lantern only; see docs/DECISIONS.md.
use super::db::{ItemId, ItemKind, db, item_def};
use super::fishing::Fight;
use super::game::{Cmd, Fx, Game, MarkKind, Sfx};
use super::kin::{Kin, Task};
use super::nature::Line;
use super::player::{Input, Player};
use glam::vec2;
use serde::{Deserialize, Serialize};
use std::ops::Range;

/// Someone who joined from elsewhere: the Kin they steer, kept out of the colony while they play.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Guest {
    /// Who is steering, as the host numbers its connections.
    pub peer: u32,
    pub me: Option<Kin>,
    pub player: Player,
    /// Their own fishing line, which `Nature` holds while their turn runs.
    #[serde(skip)]
    pub line: Option<Line>,
    #[serde(skip)]
    pub floating: bool,
    #[serde(skip)]
    pub flight: f32,
    #[serde(skip)]
    pub coming: Option<super::landing::Coming>,
}

/// Whose effect something is: the first Lantern's, or a guest's by peer. Effects of nobody in
/// particular (the world's) have no `Who`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Host,
    Guest(u32),
}

/// Someone playing, as the others are told: the Kin they steer, their name and their colour
/// (`arrive::guest_color` of that Kin, so tags and arrivals agree on every screen), and whether
/// they are the host, who alone chooses perks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub kin: u32,
    pub name: String,
    pub color: [u8; 3],
    pub host: bool,
    /// May use every command (words.rs): whoever runs the server named them.
    pub keeper: bool,
}

impl Game {
    /// Whether the person at this screen may choose perks: always alone, and online only the
    /// host.
    pub fn may_choose_perk(&self) -> bool {
        let me = self.ext.me.as_ref().map(|m| m.id);
        self.ext.seats.is_empty() || self.ext.seats.iter().any(|s| s.host && Some(s.kin) == me)
    }
    /// The seat of whoever steers Kin `id` on this copy of a shared world, if anyone does.
    pub fn seat(&self, id: u32) -> Option<&Seat> {
        self.ext.seats.iter().find(|s| s.kin == id)
    }
}

/// Largest side of a marked area a remote command may cover.
const MARK_SIDE: i32 = 96;
/// Most of one recipe crafted by one remote command.
const CRAFT_MAX: u32 = 99;

impl Game {
    pub fn guest_index(&self, peer: u32) -> Option<usize> {
        self.ext.guests.iter().position(|g| g.peer == peer)
    }

    /// Exchanges the first Lantern with guest `i`. Calling it twice puts everything back.
    pub fn swap_guest(&mut self, i: usize) {
        let g = &mut self.ext.guests[i];
        std::mem::swap(&mut self.player, &mut g.player);
        std::mem::swap(&mut self.ext.me, &mut g.me);
        let n = &mut self.ext.nature;
        std::mem::swap(&mut n.line, &mut g.line);
        std::mem::swap(&mut n.floating, &mut g.floating);
        std::mem::swap(&mut n.flight, &mut g.flight);
        std::mem::swap(&mut n.coming, &mut g.coming);
    }

    /// Everyone playing who can be hurt or helped right now: `None` for the first Lantern,
    /// `Some(i)` for guest `i`.
    pub fn persons(&self) -> Vec<Option<usize>> {
        let mut v = vec![];
        if self.player.dead <= 0.0 {
            v.push(None);
        }
        let live = |g: &Guest| g.me.is_some() && g.player.dead <= 0.0;
        v.extend((0..self.ext.guests.len()).filter(|i| live(&self.ext.guests[*i])).map(Some));
        v
    }

    /// Whether anyone who plays reaches into this space, whoever's turn it is.
    pub(super) fn player_in(&self, space: &super::body::Body) -> bool {
        space.overlaps(&self.player.body) || self.ext.guests.iter().any(|g| space.overlaps(&g.player.body))
    }

    /// Runs `f` with person `who` (see `persons`) as `player`, and marks the effects it made as
    /// theirs, so a server shows that person their own hurt, pickups and words.
    pub fn as_person<T>(&mut self, who: Option<usize>, f: impl FnOnce(&mut Game) -> T) -> T {
        let from = self.fx.len();
        let Some(i) = who else {
            let out = f(self);
            self.ext.owned.push((from..self.fx.len(), Who::Host));
            return out;
        };
        let peer = self.ext.guests[i].peer;
        self.swap_guest(i);
        let was = self.ext.acting.replace(peer);
        let out = f(self);
        self.ext.acting = was;
        self.swap_guest(i);
        self.ext.owned.push((from..self.fx.len(), Who::Guest(peer)));
        out
    }

    /// The person Kin `id` follows, if they are about: the guest who asked them, or else the
    /// first Lantern. Gives where they stand.
    pub fn leader_of(&self, id: u32) -> Option<glam::Vec2> {
        let peer = self.ext.leads.iter().find(|l| l.0 == id).map(|l| l.1);
        let p = match peer.and_then(|p| self.guest_index(p)) {
            Some(i) => &self.ext.guests[i].player,
            None => &self.player,
        };
        (p.dead <= 0.0).then_some(p.body.pos)
    }
    /// Whether Kin `id` keeps up with the person whose turn it is (`ext.acting`).
    pub fn leads_now(&self, id: u32) -> bool {
        let peer = self.ext.leads.iter().find(|l| l.0 == id).map(|l| l.1);
        peer.filter(|p| self.guest_index(*p).is_some()) == self.ext.acting
    }

    /// Person `who` (see `persons`) and their greatest health.
    pub fn person(&self, who: Option<usize>) -> (&Player, f32) {
        let p = match who {
            None => &self.player,
            Some(i) => &self.ext.guests[i].player,
        };
        let vigor = if p.charm(super::db::Charm::Vigor) { 40.0 } else { 0.0 };
        let own = if self.player.charm(super::db::Charm::Vigor) { 40.0 } else { 0.0 };
        (p, self.max_hp() - own + vigor)
    }

    /// Hurts everyone playing for whom `hit` holds, each as themselves.
    pub fn hurt_people(&mut self, hit: impl Fn(&Player) -> bool, dmg: f32, from: glam::Vec2, cause: &str) {
        for who in self.persons() {
            self.as_person(who, |g| {
                if hit(&g.player) {
                    g.hurt_player(dmg, from, cause);
                }
            });
        }
    }

    /// The person nearest `at` within `r` tiles, as `persons` names them.
    pub fn person_near(&self, at: glam::Vec2, r: f32) -> Option<Option<usize>> {
        let pos = |w: &Option<usize>| match w {
            None => self.player.body.center(),
            Some(i) => self.ext.guests[*i].player.body.center(),
        };
        self.persons()
            .into_iter()
            .map(|w| (pos(&w).distance(at), w))
            .filter(|(d, _)| *d < r)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|p| p.1)
    }

    /// Hands a Kin to a newly arrived person: someone idle near the Hearth if there is anyone,
    /// otherwise a newcomer walks in. Returns the guest's index.
    pub fn add_guest(&mut self, peer: u32) -> usize {
        let (hx, hy) = self.world.hearth;
        let home = vec2(hx as f32, hy as f32);
        let free = (0..self.kin.len())
            .filter(|i| {
                let k = &self.kin[*i];
                k.downed <= 0.0 && !k.follow && self.kin.len() > 2
            })
            .min_by(|a, b| {
                let d = |i: &usize| self.kin[*i].body.center().distance(home);
                d(a).total_cmp(&d(b))
            });
        let i = if let Some(i) = free {
            i
        } else {
            let (x, y) = self.home_spot();
            self.spawn_kin(vec2(x as f32 + 0.5, y as f32 + 1.0))
        };
        let mut me = self.kin.remove(i);
        me.reset_task();
        me.follow = false;
        let share = (me.hp / me.max_hp()).clamp(0.05, 1.0);
        let mut player = Player::new(me.body.pos);
        player.name.clone_from(&me.name);
        player.facing = me.facing;
        player.hp = 100.0 * share;
        player.invuln = 1.0;
        super::colony::unpack(&mut player, &mut me, &mut self.ext.packs, &mut self.stores, false);
        let at = player.body.center();
        let name = me.name.clone();
        self.ext.guests.push(Guest {
            peer,
            me: Some(me),
            player,
            line: None,
            floating: false,
            flight: 0.0,
            coming: None,
        });
        self.fx.push(Fx::Ring { at, r: 5.0, color: [1.0, 0.8, 0.45], ping: false });
        self.fx_at(Sfx::Pickup, at);
        self.toast(
            format!("{name} carries a Lantern"),
            "Someone from far away steers them now.",
            [255, 214, 130],
        );
        self.ext.guests.len() - 1
    }

    /// Someone left: their Kin goes back to the colony, keeping what they carried.
    pub fn drop_guest(&mut self, i: usize) {
        let g = self.ext.guests.remove(i);
        // Whoever kept up with them goes back to following the first Lantern.
        self.ext.leads.retain(|l| l.1 != g.peer);
        if let Some((it, n)) = g.coming.map(|c| c.left()) {
            self.stores.add(it, n);
        }
        let mut p = g.player;
        if let Some(mut k) = g.me {
            super::colony::stow(&mut p, &mut k, &mut self.ext.packs, &mut self.stores);
            k.body = super::body::Body::new(p.body.pos, k.body.w, k.body.h);
            k.facing = p.facing;
            k.hp = (k.max_hp() * (p.hp / 100.0)).clamp(1.0, k.max_hp());
            k.reset_task();
            k.think("Back to work.");
            self.kin.push(k);
        } else {
            for s in p.bag.0.iter().flatten() {
                self.stores.add(s.id, s.n);
            }
            for id in p.garb.into_iter().chain(p.charms.into_iter().flatten()) {
                self.stores.add(id, 1);
            }
        }
    }

    /// Guest `i` takes over the first Lantern; whoever had it becomes guest `i` instead.
    pub fn promote_guest(&mut self, i: usize) {
        self.swap_guest(i);
    }

    /// Guests left behind in a saved world (nobody is connected after loading) go home.
    pub(super) fn fold_guests(&mut self) {
        while !self.ext.guests.is_empty() {
            self.drop_guest(0);
        }
    }

    /// One tick for the whole world, then each guest's own controls. Returns the ranges of `fx`
    /// that belong to one person (what they did, what hurt them, what they picked up); the rest
    /// belongs to the world.
    pub fn step_with(&mut self, host: &Input, guests: &[Input]) -> Vec<(Range<usize>, Who)> {
        self.step(host);
        for (i, input) in guests.iter().enumerate().take(self.ext.guests.len()) {
            self.as_person(Some(i), |g| {
                g.player_tick(input);
                if g.player.dead <= 0.0 {
                    g.line_tick();
                }
                if g.tick.is_multiple_of(15) {
                    g.discover();
                }
            });
        }
        std::mem::take(&mut self.ext.owned)
    }

    /// A command from guest `i`, applied to their own pack and person. Returns their fx.
    pub fn guest_command(&mut self, i: usize, c: Cmd) -> Range<usize> {
        let from = self.fx.len();
        // Words are for others too: who gets what is marked on the way (`Ext::owned`).
        if let Cmd::Say(line) = &c {
            if self.allowed(&c) {
                self.typed(Some(i), line);
            }
            let end = self.fx.len();
            return end..end;
        }
        let peer = self.ext.guests[i].peer;
        let follow = if let Cmd::Follow(id) = c { Some(id) } else { None };
        // Perks are the host's to choose, not a guest's.
        let host_only = matches!(c, Cmd::Perk(_) | Cmd::Habit(..));
        self.as_person(Some(i), |g| {
            if g.allowed(&c) && !host_only {
                g.command(c);
            }
        });
        self.ext.owned.pop();
        // A Kin told to follow keeps up with whoever told them.
        if let Some(id) = follow {
            self.ext.leads.retain(|l| l.0 != id);
            if self.kin.iter().any(|k| k.id == id && k.follow) {
                self.ext.leads.push((id, peer));
            }
        }
        from..self.fx.len()
    }

    /// Whether a command from someone far away is well formed and possible for the current
    /// Lantern. Commands are otherwise checked by the rules they run; this only refuses what
    /// the interface could never send, so a hostile client cannot index out of bounds, teleport
    /// or mark half the world.
    pub fn allowed(&self, c: &Cmd) -> bool {
        let slots = self.player.bag.0.len();
        let item = |id: u16| (id as usize) < db().items.len();
        match c {
            Cmd::Craft(r, n) => *r < db().recipes.len() && *n <= CRAFT_MAX,
            Cmd::Order(r, n) => *r < db().recipes.len() && n.unsigned_abs() <= CRAFT_MAX,
            Cmd::Swap(a, b) => *a < slots && *b < slots,
            Cmd::DropSlot(i) | Cmd::Equip(i) => *i < slots,
            Cmd::Unequip(s) => *s <= self.player.charms.len(),
            Cmd::Withdraw(id, _) => item(*id),
            Cmd::Mark(kind, a, b) => {
                let side = |p: i32, q: i32| (i64::from(p) - i64::from(q)).abs() <= i64::from(MARK_SIDE);
                let fits = side(a.0, b.0) && side(a.1, b.1);
                let near =
                    |p: (i32, i32)| vec2(p.0 as f32, p.1 as f32).distance(self.player.body.center()) < 200.0;
                fits && near(*a) && (*kind == MarkKind::Clear || near(*b))
            }
            Cmd::Unseal => true,
            Cmd::Perk(i) => *i < self.ext.renown.offer.len(),
            Cmd::Travel(x, y) => {
                let (hx, hy) = self.world.hearth;
                let (px, py) = self.player.body.tile();
                let home = (px - hx).abs() < 30 && (py - hy).abs() < 22;
                let to = (*x, *y);
                home && (to == self.home_spot() || self.destinations().iter().any(|d| (d.1, d.2) == to))
            }
            Cmd::Temper(id) => item(*id),
            Cmd::Clan(place, what) => {
                use super::clans::ClanCmd;
                let ok = match what {
                    ClanCmd::Buy(id, n) | ClanCmd::Sell(id, n) => item(*id) && *n <= 999,
                    _ => true,
                };
                ok && (*place as usize) < self.world.places.len()
            }
            // Orders go to the colony's own Kin only, never to a Kin another person steers.
            Cmd::SetRole(id, _)
            | Cmd::Follow(id)
            | Cmd::SetJob(id, ..)
            | Cmd::Give(id)
            | Cmd::TakeGear(id, _) => self.kin.iter().any(|k| k.id == *id) && self.seat(*id).is_none(),
            Cmd::Rally | Cmd::Deposit | Cmd::Answer(_) | Cmd::Habit(..) => true,
            // What it says is looked at in talk.rs.
            Cmd::Say(line) => line.len() <= super::talk::SAY_MAX * 4,
            // Any colony Kin who stands and nobody steers; a Kin another person steers is not in
            // `kin` while they play, so it cannot be taken from them.
            Cmd::Take(id) => {
                self.kin.iter().any(|k| k.id == *id && k.downed <= 0.0) && self.seat(*id).is_none()
            }
        }
    }

    /// The colony as guest `i` sees it, or as the first Lantern with `None`: their own person in
    /// `player`, and everyone else who is steered walking among the Kin. `f` reads the view;
    /// the world is put back exactly as it was afterwards.
    pub fn view_as<T>(&mut self, guest: Option<usize>, f: impl FnOnce(&Game) -> T) -> T {
        self.view_as_mut(guest, |g| f(g))
    }
    /// `view_as` for readers that borrow parts of the view for a moment and put them back.
    pub fn view_as_mut<T>(&mut self, guest: Option<usize>, f: impl FnOnce(&mut Game) -> T) -> T {
        if let Some(i) = guest {
            self.swap_guest(i);
        }
        let n = self.kin.len();
        let others: Vec<Kin> = self.ext.guests.iter().filter_map(steered_kin).collect();
        self.kin.extend(others);
        let guests = std::mem::take(&mut self.ext.guests);
        let cast = |g: &Guest| Cast::of(g.me.as_ref()?.id, &g.player, g.line, g.floating);
        self.ext.casts = guests.iter().filter_map(cast).collect();
        let out = f(self);
        self.ext.casts.clear();
        self.ext.guests = guests;
        self.kin.truncate(n);
        if let Some(i) = guest {
            self.swap_guest(i);
        }
        out
    }
}

/// The rod in the hands of someone who plays and their line, for every screen that shows them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cast {
    /// The Kin they steer.
    pub who: u32,
    pub rod: ItemId,
    /// The line if it is out, and whether it floats.
    pub line: Option<Line>,
    pub floats: bool,
}
impl Cast {
    fn of(who: u32, p: &Player, line: Option<Line>, floats: bool) -> Option<Cast> {
        let rod = p.held().map(|s| s.id).filter(|id| matches!(item_def(*id).kind, ItemKind::Rod(_)))?;
        (p.dead <= 0.0).then_some(Cast { who, rod, line, floats })
    }
    /// Can a screen that was sent `o` go on from it alone? It lets a float ride and a fish fight by
    /// itself, and only needs the fish's changes of mind and, when `o` is `old`, a word to stay true.
    pub fn follows(&self, o: &Cast, old: bool) -> bool {
        (self.who, self.rod) == (o.who, o.rod) && goes_on((self.line, self.floats), (o.line, o.floats), old)
    }
}
/// The same for a line alone and whether it floats: `a` is how it is, `b` what the screen was told.
pub fn goes_on(a: (Option<Line>, bool), b: (Option<Line>, bool), old: bool) -> bool {
    let stage = |l: &Line| (l.wait < 0.0, l.wait < 1.8);
    let lines = match (&a.0, &b.0) {
        (Some(x), Some(y)) => match (&x.fight, &y.fight) {
            (Some(x), Some(y)) => {
                let word = |f: &Fight| (f.n, f.bolts, f.help, f.bolting, f.stalked);
                !old && word(x) == word(y)
            }
            (None, None) if a.1 => (stage(x), x.who) == (stage(y), y.who),
            // On ice it slides by itself.
            (None, None) => x.vel.y == 0.0 && y.vel.y == 0.0,
            _ => false,
        },
        (x, y) => x.is_none() && y.is_none(),
    };
    lines && a.1 == b.1
}
impl Game {
    /// The rod in the hands of whoever sits at this screen.
    pub fn own_cast(&self) -> Option<Cast> {
        let who = self.ext.me.as_ref().map_or(0, |k| k.id);
        Cast::of(who, &self.player, self.ext.nature.line, self.ext.nature.floating)
    }
}

/// How another steered person is drawn: their Kin, standing where their Lantern is.
fn steered_kin(g: &Guest) -> Option<Kin> {
    let mut k = g.me.clone()?;
    let p = &g.player;
    k.body.pos = p.body.pos;
    k.body.vel = p.body.vel;
    k.body.was = p.body.pos;
    k.facing = p.facing;
    k.hp = k.max_hp() * (p.hp / 100.0).clamp(0.0, 1.0);
    k.climbing = p.climbing;
    k.swing = p.swing;
    k.walk = p.walk;
    k.downed = if p.dead > 0.0 { p.dead } else { 0.0 };
    k.follow = false;
    k.asleep = false;
    k.thought = String::new();
    k.task = doing(p);
    Some(k)
}

/// What a steered person is busy with, told the way a Kin's task is, so others see them dig,
/// chop or build.
fn doing(p: &Player) -> Task {
    let held = p.held().map(|s| &item_def(s.id).kind);
    if p.swing <= 0.0 || p.dead > 0.0 {
        return if p.body.vel.x.abs() > 1.0 { Task::Walk } else { Task::Idle };
    }
    let at = (p.aim.x.floor() as i32, p.aim.y.floor() as i32);
    match held {
        Some(ItemKind::Pick { .. } | ItemKind::Shovel { .. }) => Task::Dig(at),
        Some(ItemKind::Axe { .. }) => Task::Chop(at),
        Some(ItemKind::Block(_) | ItemKind::Place(_)) => Task::Build(at),
        _ => Task::Idle,
    }
}

#[cfg(test)]
mod tests {
    use super::super::db::item;
    use super::super::inv::Stack;
    use super::super::save;
    use super::*;

    #[test]
    fn a_guest_digs_with_their_own_pack_and_goes_home_on_leaving() {
        let mut g = Game::new(5);
        let kin = g.kin.len();
        let i = g.add_guest(9);
        assert_eq!(g.kin.len(), kin - 1, "a Kin from the colony carries the guest's Lantern");
        let me = g.ext.guests[i].me.as_ref().unwrap().id;
        g.ext.guests[i].player.bag.0[0] = Some(Stack { id: item::PICK_COPPER, n: 1 });
        let host_at = g.player.body.pos;
        // Clear of the Hearth's floor, where the ground is plain.
        g.ext.guests[i].player.body.pos = host_at + vec2(14.0, 0.0);
        let start = g.ext.guests[i].player.body.pos.y;
        for _ in 0..60 * 20 {
            let aim = g.ext.guests[i].player.body.pos + vec2(0.0, 1.5);
            g.step_with(&Input::default(), &[Input { main: true, aim, ..Default::default() }]);
            g.fx.clear();
        }
        let p = &g.ext.guests[i].player;
        assert!(p.body.pos.y > start + 8.0, "the guest dug down: {start} -> {}", p.body.pos.y);
        assert!(p.bag.0.iter().flatten().any(|s| s.id != item::PICK_COPPER), "and picked up what broke");
        assert!(g.player.body.pos.distance(host_at) < 2.0, "the first Lantern stood still");
        assert_eq!(g.player.bag.count(item::PICK_COPPER), 0, "packs are not shared");
        // Saved while they play, and loaded with nobody connected: they are home again.
        let mut back = save::decode(&save::encode(&g)).unwrap();
        assert!(back.ext.guests.is_empty());
        assert!(back.kin.iter().any(|k| k.id == me));
        let home = back.kin.iter().find(|k| k.id == me).unwrap();
        assert_eq!(home.gear.tool, Some(item::PICK_COPPER), "their Kin kept the pick");
        back.step(&Input::default());
        g.drop_guest(i);
        assert_eq!(g.kin.len(), kin);
    }

    /// Not by Kin who build where someone stands, and not by one player on top of another.
    #[test]
    fn nobody_who_plays_is_built_into_a_wall() {
        let mut g = Game::new(5);
        g.kin.clear();
        g.mobs.clear();
        let i = g.add_guest(9);
        let (host, (x, y)) = (g.player.body.pos, g.player.body.tile());
        g.ext.guests[i].player.teleport(host + vec2(4.0, 0.0));
        let there = g.ext.guests[i].player.body.tile();
        for p in [(x, y), there] {
            g.world.set(p.0, p.1, crate::sim::db::tile::AIR);
            g.world.set(p.0, p.1 + 1, crate::sim::db::tile::STONE);
            assert!(g.tile_taken(p), "someone stands in {p:?}");
            assert!(!g.can_place(item::PLANKS, p.0, p.1, false), "built into whoever stands in {p:?}");
            let turn = g.as_person(Some(i), |g| g.can_place(item::PLANKS, p.0, p.1, false));
            assert!(!turn, "a guest built into whoever stands in {p:?}");
        }
        g.ext.guests[i].player.teleport(host + vec2(4.0, -30.0));
        assert!(g.can_place(item::PLANKS, there.0, there.1, false), "free again once they are gone");
    }

    #[test]
    fn views_show_each_person_themselves_and_the_others_as_kin() {
        let mut g = Game::new(5);
        let host = g.ext.me.as_ref().unwrap().id;
        g.add_guest(1);
        let gid = g.ext.guests[0].me.as_ref().unwrap().id;
        let n = g.kin.len();
        let (me, ids) = g.view_as(Some(0), |v| {
            (v.ext.me.as_ref().unwrap().id, v.kin.iter().map(|k| k.id).collect::<Vec<_>>())
        });
        assert_eq!(me, gid);
        assert!(ids.contains(&host) && !ids.contains(&gid));
        let ids: Vec<u32> = g.view_as(None, |v| v.kin.iter().map(|k| k.id).collect());
        assert!(ids.contains(&gid) && !ids.contains(&host));
        assert_eq!(g.kin.len(), n, "a view leaves the world as it was");
        assert_eq!(g.ext.me.as_ref().unwrap().id, host);
    }

    #[test]
    fn only_the_host_chooses_perks() {
        let mut g = Game::new(5);
        let i = g.add_guest(1);
        g.ext.renown.offer = vec!["thick".into(), "lamps".into(), "green".into()];
        g.ext.renown.owed = 1;
        g.guest_command(i, Cmd::Perk(0));
        assert!(g.ext.renown.perks.is_empty(), "a guest cannot choose");
        g.command(Cmd::Perk(1));
        assert_eq!(g.ext.renown.perks, vec!["lamps".to_string()]);
        // On a player's screen: alone, or the host, may choose; a guest may not.
        assert!(g.may_choose_perk());
        let me = g.ext.me.as_ref().unwrap().id;
        g.ext.seats = vec![
            Seat { kin: me, host: false, ..Default::default() },
            Seat { kin: 99, host: true, ..Default::default() },
        ];
        assert!(!g.may_choose_perk());
        g.ext.seats[0].host = true;
        assert!(g.may_choose_perk());
    }

    #[test]
    fn remote_commands_are_checked() {
        let mut g = Game::new(5);
        let i = g.add_guest(1);
        for c in [
            Cmd::Swap(0, 999),
            Cmd::DropSlot(999),
            Cmd::Craft(usize::MAX, 1),
            Cmd::Unequip(9),
            Cmd::Withdraw(u16::MAX, 1),
            Cmd::Travel(100_000, 10),
            Cmd::Temper(60_000),
            Cmd::Mark(MarkKind::Clear, (i32::MIN, 0), (i32::MAX, 0)),
        ] {
            assert!(!g.allowed(&c), "{c:?}");
            g.guest_command(i, c);
        }
        assert!(g.allowed(&Cmd::Swap(0, 1)));
        assert!(!g.ended);
    }

    #[test]
    fn a_guest_can_lead_a_free_kin_but_not_someone_else_steers() {
        let mut g = Game::new(5);
        let host = g.ext.me.as_ref().unwrap().id;
        let i = g.add_guest(1);
        let was = g.ext.guests[i].me.as_ref().unwrap().id;
        assert!(!g.allowed(&Cmd::Take(host)), "the host's Kin is not free");
        let k = g.kin.iter().find(|k| k.downed <= 0.0).unwrap().id;
        g.kin.iter_mut().find(|x| x.id == k).unwrap().gear.tool = Some(item::AXE_COPPER);
        g.guest_command(i, Cmd::Take(k));
        assert_eq!(g.ext.guests[i].me.as_ref().map(|m| m.id), Some(k), "the guest leads them now");
        assert_eq!(g.ext.guests[i].player.held().map(|s| s.id), Some(item::AXE_COPPER));
        assert!(g.kin.iter().any(|x| x.id == was), "their old Kin went back to work");
        assert_eq!(g.ext.me.as_ref().unwrap().id, host, "the host is untouched");
    }
}
