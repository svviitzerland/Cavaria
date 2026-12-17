//! More than one Lantern: other people in the same world, each steering a Kin of their own.
//!
//! The rules for a steered person all live on `Game::player` (movement, digging, reach,
//! cooldowns, the pack). Rather than teach every system about many players, a guest's `Player` is
//! swapped into `Game::player` for the moment their own controls are applied, and swapped back
//! out afterwards. Everything the one Lantern can do, a guest can do the same way, checked by the
//! same code. What runs once a tick for the whole world (creatures, Kin, weather) still looks at
//! the first Lantern only; see docs/DECISIONS.md.
use super::db::ItemKind;
use super::db::db;
use super::game::{Cmd, Fx, Game, MarkKind, Sfx};
use super::kin::{Kin, Task};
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
}

/// Someone playing, as the others are told: the Kin they steer, their name and their colour
/// (`arrive::guest_color` of that Kin, so tags and arrivals agree on every screen).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub kin: u32,
    pub name: String,
    pub color: [u8; 3],
}

impl Game {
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
        self.ext.guests.push(Guest { peer, me: Some(me), player });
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

    /// One tick for the whole world, then each guest's own controls. Returns, for each guest,
    /// the range of `fx` that belongs to them alone (panels they opened, things they picked up).
    pub fn step_with(&mut self, host: &Input, guests: &[Input]) -> Vec<Range<usize>> {
        self.step(host);
        let mut own = vec![];
        for (i, input) in guests.iter().enumerate().take(self.ext.guests.len()) {
            let from = self.fx.len();
            self.swap_guest(i);
            self.player_tick(input);
            self.pick_up();
            if self.tick.is_multiple_of(15) {
                self.discover();
            }
            self.swap_guest(i);
            own.push(from..self.fx.len());
        }
        own
    }

    /// A command from guest `i`, applied to their own pack and person. Returns their fx.
    pub fn guest_command(&mut self, i: usize, c: Cmd) -> Range<usize> {
        let from = self.fx.len();
        self.swap_guest(i);
        if self.allowed(&c) {
            self.command(c);
        }
        self.swap_guest(i);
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
            Cmd::Weave(ids) => ids.len() <= 3,
            Cmd::ToggleSong(i) | Cmd::Perform(i) => *i < self.songs.len(),
            Cmd::Travel(x, y) => {
                let (hx, hy) = self.world.hearth;
                let (px, py) = self.player.body.tile();
                let home = (px - hx).abs() < 30 && (py - hy).abs() < 22;
                let to = (*x, *y);
                home && (to == self.home_spot() || self.destinations().iter().any(|d| (d.1, d.2) == to))
            }
            // Ending the world is for whoever owns it, never a remote player.
            Cmd::Finish(_) => false,
            Cmd::Clan(place, what) => {
                use super::clans::ClanCmd;
                let ok = match what {
                    ClanCmd::Buy(id, n) | ClanCmd::Sell(id, n) => item(*id) && *n <= 999,
                    _ => true,
                };
                ok && (*place as usize) < self.world.places.len()
            }
            Cmd::Invite(i) => *i < self.ext.wanderers.len(),
            // Orders go to the colony's own Kin only, never to a Kin another person steers.
            Cmd::SetRole(id, _)
            | Cmd::Follow(id)
            | Cmd::SetJob(id, ..)
            | Cmd::Give(id)
            | Cmd::TakeGear(id, _) => self.kin.iter().any(|k| k.id == *id) && self.seat(*id).is_none(),
            Cmd::Rally | Cmd::Deposit => true,
            // Any colony Kin who stands and nobody steers; a Kin another person steers is not in
            // `kin` while they play, so it cannot be taken from them.
            Cmd::Take(id) => {
                self.kin.iter().any(|k| k.id == *id && k.downed <= 0.0) && self.seat(*id).is_none()
            }
        }
    }

    /// A guest has no magnet for drops; whatever they stand on they pick up.
    fn pick_up(&mut self) {
        if self.player.dead > 0.0 {
            return;
        }
        let p = self.player.body.center();
        let mut i = 0;
        while i < self.drops.len() {
            let d = &self.drops[i];
            if d.age > 0.35 && d.body.center().distance(p) < 1.1 && self.player.bag.has_room(d.id) {
                let d = self.drops.swap_remove(i);
                let left = self.player.bag.add(d.id, d.n);
                self.fx.push(Fx::Got { id: d.id, n: d.n - left });
                self.fx_at(Sfx::Pickup, p);
                if left > 0 {
                    self.drop_item(d.body.pos, d.id, left);
                }
                continue;
            }
            i += 1;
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
        let out = f(self);
        self.ext.guests = guests;
        self.kin.truncate(n);
        if let Some(i) = guest {
            self.swap_guest(i);
        }
        out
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
    let held = p.held().map(|s| &super::db::item_def(s.id).kind);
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
        let mut g = Game::new(5, None);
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

    #[test]
    fn views_show_each_person_themselves_and_the_others_as_kin() {
        let mut g = Game::new(5, None);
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
    fn remote_commands_are_checked() {
        let mut g = Game::new(5, None);
        let i = g.add_guest(1);
        for c in [
            Cmd::Swap(0, 999),
            Cmd::DropSlot(999),
            Cmd::Craft(usize::MAX, 1),
            Cmd::Unequip(9),
            Cmd::Withdraw(u16::MAX, 1),
            Cmd::Travel(100_000, 10),
            Cmd::Finish(true),
            Cmd::Weave(vec![1, 2, 3, 4, 5]),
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
        let mut g = Game::new(5, None);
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
