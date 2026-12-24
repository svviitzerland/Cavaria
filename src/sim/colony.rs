//! Running a colony: gear, priorities, newcomers, homes, and the Dimmers who envy all of it.
use super::body::DT;
use super::db::{Ai, ItemId, ItemKind, creature, item, item_def, tile, tile_def};
use super::game::{Fx, Game, Sfx, tile_center};
use super::inv::{Bag, Stores};
use super::kin::{Kin, Role, Task};
use super::mobs::{Shot, ShotKind};
use super::path::P;
use super::player::Player;
use super::tales::{Tale, short};
use super::trees::Falling;
use super::world::PlaceKind;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};

/// Kinds of work, in the order shown on the Kin panel.
pub const JOBS: [(&str, &str); 5] = [
    ("Dig", "Clears ground and ore you marked with B."),
    ("Build", "Places blocks you planned with B, from the Stores."),
    ("Farm", "Harvests and plants barley, berries and mushrooms near home."),
    ("Cook", "Fills your station orders from the Stores, and cooks at a Kitchen."),
    ("Wood", "Fells trees near home and carries in what lies about."),
];

/// What one Kin has been given and told.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Gear {
    pub tool: Option<ItemId>,
    pub weapon: Option<ItemId>,
    pub garb: Option<ItemId>,
    /// 0 never, 1 if nothing else, 2 normal, 3 first. In `JOBS` order.
    pub jobs: [u8; 5],
    /// Why the last job could not be done.
    #[serde(default)]
    pub stuck: String,
    /// Seconds with the head under water.
    #[serde(skip)]
    pub under: f32,
    /// Tiles fallen since last holding on, while following a route.
    #[serde(skip)]
    pub fall: u8,
    /// Standing somewhere unlit, as last checked.
    #[serde(skip)]
    pub dark: bool,
    /// Seconds until lava bites again.
    #[serde(skip)]
    pub burn: f32,
    /// What brings them to the Lantern bearer, if anything.
    #[serde(default)]
    pub aid: super::brain::Aid,
    /// The tile they were last seen in on a route, and for how long, to notice being stuck.
    #[serde(skip)]
    pub at: (i32, i32),
    #[serde(skip)]
    pub still: f32,
    /// A platform this Kin is putting down to make a way, and the job it leads to, which
    /// nobody else takes meanwhile.
    #[serde(skip)]
    pub scaffold: Option<(i32, i32)>,
    #[serde(skip)]
    pub goal: Option<(i32, i32)>,
    /// How the last look at a creature turned out: what to do, when it was judged, and which.
    #[serde(skip)]
    pub stance: Option<(super::threat::Stance, u64, u32)>,
    /// When they last ran from something.
    #[serde(skip)]
    pub fled: u64,
    /// Was due to think, but the tick's budget was spent: thinks on the next tick.
    #[serde(skip)]
    pub due: bool,
    /// Has just finished a piece of work, and looks up at once rather than when their turn comes.
    #[serde(skip)]
    pub fresh: bool,
    /// Tick at which they last dug out a block a player had marked. They stay with that work.
    #[serde(skip)]
    pub stint: u64,
    /// The tool the last job wanted and they do not have, how good at least, and when that was.
    #[serde(skip)]
    pub need: Option<(super::db::Tool, u8, u64)>,
    /// Tick of their last breather.
    #[serde(skip)]
    pub breath: u64,
    /// Thinks in a row stopped at the search ceiling. After a few they make do.
    #[serde(skip)]
    pub cuts: u8,
    /// Where they last looked in vain for a plain way, and to what, as bits.
    #[serde(skip)]
    pub no_way: ((i32, i32), u8),
    /// The dig under way was asked for (a mark, or digging out when walled in).
    #[serde(skip)]
    pub ordered: bool,
    /// Searches in a row that found no way to the one they follow.
    #[serde(skip)]
    pub lost: u16,
    /// Why they chose what they are doing, in plain words, when nobody asked for it.
    #[serde(default)]
    pub why: String,
    /// The item of the usual stock they are out getting, so others get something else.
    #[serde(skip)]
    pub duty: Option<ItemId>,
    /// The next stop on a guard's rounds.
    #[serde(skip)]
    pub post: u16,
    /// Whom they are on their way to tend or carry for, and when they were last tended.
    #[serde(skip)]
    pub care: Option<u32>,
    /// A player took them down here and left them on their own.
    #[serde(default)]
    pub left: bool,
    #[serde(skip)]
    pub tended: u64,
}
impl Role {
    pub fn jobs(self) -> [u8; 5] {
        match self {
            Role::Helper => [2, 2, 2, 2, 2],
            Role::Digger => [3, 1, 0, 0, 2],
            Role::Builder => [1, 3, 0, 0, 2],
            Role::Grower => [0, 1, 3, 2, 1],
            Role::Guard => [0; 5],
        }
    }
    pub fn text(self) -> &'static str {
        match self {
            Role::Helper => "Does a bit of everything.",
            Role::Digger => "Digs what you mark, then cuts wood.",
            Role::Builder => "Builds what you plan, then cuts wood.",
            Role::Grower => "Farms and cooks for everyone.",
            Role::Guard => "Works near home, and stands in front when danger comes.",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Raid {
    pub left: f32,
    pub total: u32,
    pub captain: bool,
}

/// Colony state saved after the rest as named fields (RON), so adding a field never breaks a
/// save. New saved state goes here, with a default.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ext {
    pub trees: Vec<Falling>,
    pub felled: u32,
    /// Times the player told a Kin what to do.
    pub orders: u32,
    pub raid: Option<Raid>,
    pub next_raid: u32,
    /// Raids beaten or survived.
    pub raids: u32,
    /// Times Madam Snuff has been driven off.
    pub snuff: u32,
    /// Dimmer camps emptied; fewer raiders come.
    pub camps: u32,
    /// What raiders are running away with: creature, item, count.
    pub loot: Vec<(u32, ItemId, u32)>,
    pub wanderers: Vec<Kin>,
    /// Everyone to the Hearth until told otherwise.
    pub rally: bool,
    pub gear: Vec<(u32, Gear)>,
    pub clans: super::clans::Clans,
    pub nature: super::nature::Nature,
    /// The waters somebody has fished, and the big ones that live there.
    pub waters: Vec<super::residents::Water>,
    /// Machines, lit kegs, Portals and what is known of mixing.
    pub works: super::works::Works,
    /// Who carries the Lantern: the person you steer, kept as a Kin while out of the colony.
    pub me: Option<Kin>,
    /// Prompts the player has learned, by id from hints.ron; never shown again in this world.
    pub hints: Vec<String>,
    /// Other people steering Kin of their own in a shared world (multiplayer).
    pub guests: Vec<super::guests::Guest>,
    /// On a player's copy of a shared world: who is playing, themselves too, and which Kin they steer.
    #[serde(skip)]
    pub seats: Vec<super::guests::Seat>,
    #[serde(skip)]
    pub turrets: Vec<(P, f32)>,
    /// Orders left at stations for the Kin: recipe index and how many more to make.
    pub work: Vec<(u16, u32)>,
    /// Blocks raiders broke near home, to be put back: x, y, tile.
    pub repairs: Vec<(i32, i32, super::db::TileId)>,
    /// Blocks and saplings players put down, which no Kin takes unasked.
    pub placed: std::collections::BTreeSet<P>,
    pub planted: std::collections::BTreeSet<P>,
    /// What each Kin carries while nobody steers them, by Kin id. Leading a Kin hands you
    /// their pack; letting go leaves yours with them.
    pub packs: Vec<(u32, Pack)>,
    /// Renown, perks and goals (renown.rs).
    pub renown: super::renown::Renown,
    /// What the Kin know and plan together (mind.rs).
    pub mind: super::mind::Mind,
    /// What the raid under way is after: a storeroom or a home near the surface.
    pub raid_at: Option<P>,
    #[serde(skip)]
    pub brain: super::brain::Brain,
    /// People landing right now (arrive.rs); never saved.
    #[serde(skip)]
    pub arrivals: Vec<super::arrive::Arriving>,
    /// The rods and lines of the other players on this screen (`view_as` and the net fill it).
    #[serde(skip)]
    pub casts: Vec<super::guests::Cast>,
    /// The guest (by peer) whose turn the world is running right now, if any (`as_person`).
    #[serde(skip)]
    pub acting: Option<u32>,
    /// Effects that belong to one person, as ranges of `Game::fx`, for a server to route.
    #[serde(skip)]
    pub owned: Vec<(std::ops::Range<usize>, super::guests::Who)>,
    /// Following Kin who keep up with a guest rather than the first Lantern: Kin id, peer.
    #[serde(skip)]
    pub leads: Vec<(u32, u32)>,
    /// Rooms found in the ground (rooms.rs); worked out again after loading.
    #[serde(skip)]
    pub rooms: super::rooms::Rooms,
    /// How often each kind of item has been tempered, by its name in items.ron (deep.rs).
    pub temper: std::collections::BTreeMap<String, u32>,
    /// Every Waystone set down, wherever it is: the ground around it may be folded away.
    pub waystones: std::collections::BTreeSet<P>,
    /// Sleepers' hollows whose sleeper has been beaten.
    pub giants_down: std::collections::BTreeSet<P>,
    /// Which hollow each sleeper about belongs to, by creature id.
    pub dens: std::collections::BTreeMap<u32, P>,
    /// Times everyone was lost, and the last day of peace for the wanderer who came after (anew.rs).
    pub wipes: u32,
    pub calm_day: u32,
    /// Where each player was over the last few seconds, for what follows them (denizens.rs).
    #[serde(skip)]
    pub trails: Vec<std::collections::VecDeque<Vec2>>,
    /// Bodies, illness, feelings, scenes, asks, stones and catches (life.rs).
    pub life: super::life::Life,
    /// The year: when it began, the snow and the holes in the ice (season.rs, ice.rs).
    pub year: super::season::Year,
    /// Talk and commands (talk.rs).
    pub talk: super::talk::Talk,
}

/// The pack of a Kin nobody steers right now: what fills the bag and the charms they wear.
/// Their tool, weapon and garb live in their `Gear`, for the work they do alone.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Pack {
    pub bag: Bag,
    pub charms: [Option<ItemId>; 3],
}

pub(super) fn is_tool(id: ItemId) -> bool {
    matches!(item_def(id).kind, ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. })
}
pub(super) fn is_weapon(id: ItemId) -> bool {
    matches!(item_def(id).kind, ItemKind::Blade { .. } | ItemKind::Bow { .. })
}

/// Someone lets go of Kin `k`, whom they steered as `p`: everything stays with the Kin. The
/// tool in hand (or else the first in the bag) and the first weapon become their gear again,
/// the rest waits in their pack. Gear the Kin still wore is put in the bag first, so nothing
/// is lost.
pub(super) fn stow(p: &mut Player, k: &mut Kin, packs: &mut Vec<(u32, Pack)>, stores: &mut Stores) {
    for id in [k.gear.tool.take(), k.gear.weapon.take()].into_iter().flatten() {
        stores.add(id, p.bag.add(id, 1));
    }
    if let Some(g) = k.gear.garb.take() {
        if p.garb.is_none() {
            p.garb = Some(g);
        } else {
            stores.add(g, p.bag.add(g, 1));
        }
    }
    let slots = p.bag.0.len();
    let order: Vec<usize> = std::iter::once(p.sel.min(slots - 1)).chain(0..slots).collect();
    let mut first = |want: fn(ItemId) -> bool| {
        let i = order.iter().copied().find(|&i| p.bag.0[i].as_ref().is_some_and(|s| want(s.id)))?;
        let id = p.bag.0[i].as_ref().map(|s| s.id);
        p.bag.take_slot(i, 1);
        id
    };
    k.gear.tool = first(is_tool);
    k.gear.weapon = first(is_weapon);
    k.gear.garb = p.garb.take();
    let pack = Pack { bag: std::mem::take(&mut p.bag), charms: std::mem::take(&mut p.charms) };
    packs.retain(|(id, _)| *id != k.id);
    if pack.bag.0.iter().any(Option::is_some) || pack.charms.iter().any(Option::is_some) {
        packs.push((k.id, pack));
    }
}

/// Someone takes up Kin `k` as `p`: they get the Kin's own pack, wear their garb and hold
/// their tool, so leading a woodcutter puts their axe in your hand.
/// With `keep`, what `p` already carries stays and the Kin's things are added to it.
pub(super) fn unpack(
    p: &mut Player,
    k: &mut Kin,
    packs: &mut Vec<(u32, Pack)>,
    stores: &mut Stores,
    keep: bool,
) {
    let pack =
        packs.iter().position(|(id, _)| *id == k.id).map(|i| packs.swap_remove(i).1).unwrap_or_default();
    if keep {
        for s in pack.bag.0.iter().flatten() {
            stores.add(s.id, p.bag.add(s.id, s.n));
        }
        for (mine, theirs) in p.charms.iter_mut().zip(pack.charms) {
            match (mine.is_none(), theirs) {
                (true, Some(c)) => *mine = Some(c),
                (false, Some(c)) => stores.add(c, 1),
                _ => {}
            }
        }
        for id in [k.gear.tool.take(), k.gear.weapon.take(), k.gear.garb.take()].into_iter().flatten() {
            stores.add(id, p.bag.add(id, 1));
        }
        for s in std::mem::take(&mut k.carry) {
            stores.add(s.id, p.bag.add(s.id, s.n));
        }
        return;
    }
    p.bag = pack.bag;
    p.charms = pack.charms;
    p.garb = k.gear.garb.take();
    p.sel = 0;
    let mut held = None;
    for id in [k.gear.tool.take(), k.gear.weapon.take()].into_iter().flatten() {
        stores.add(id, p.bag.add(id, 1));
        if held.is_none() {
            held = p.bag.0.iter().position(|s| s.as_ref().is_some_and(|s| s.id == id));
        }
    }
    // What they dug and gathered since they were last at the Stores.
    for s in std::mem::take(&mut k.carry) {
        stores.add(s.id, p.bag.add(s.id, s.n));
    }
    if let Some(i) = held {
        p.sel = i;
    }
}

/// What a bed still lacks to be a home.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Home {
    pub roof: bool,
    pub walls: bool,
    pub light: bool,
}
impl Home {
    pub fn good(self) -> bool {
        self.roof && self.walls && self.light
    }
    pub fn missing(self) -> String {
        let mut v = vec![];
        for (ok, t) in [(self.roof, "a roof"), (self.walls, "walls on both sides"), (self.light, "a light")] {
            if !ok {
                v.push(t);
            }
        }
        v.join(" and ")
    }
}

/// Fresh food that goes off; the Kin cook it into something that keeps.
pub const SPOILS: [ItemId; 9] = [
    item::BERRY,
    item::RAW_MEAT,
    item::MUSHROOM,
    item::DEEPFISH,
    item::TROUT,
    item::MUDCAT,
    item::SMELT,
    item::BURBOT,
    item::RIME_PIKE,
];

impl Game {
    /// Fills in what a new or loaded world works out rather than saves.
    pub(super) fn ext_fit(&mut self) {
        if self.ext.next_raid == 0 {
            self.ext.next_raid = (self.day + 1).max(2);
        }
        // Worlds that v0.1.0 closed, by the last seal or otherwise, go on.
        self.ended = false;
        // Nobody is connected to a world that was just loaded.
        self.fold_guests();
        for (id, g) in std::mem::take(&mut self.ext.gear) {
            if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                k.gear = g;
            }
        }
        for k in &mut self.kin {
            if k.gear.jobs == [0; 5] {
                k.gear.jobs = k.role.jobs();
            }
        }
        self.ext.turrets = self.world.find_all(tile::TURRET).into_iter().map(|p| (p, 0.0)).collect();
        if self.ext.wanderers.is_empty() {
            self.new_wanderers();
        }
        // Everyone is one people: the one you steer is a Kin like the rest, rolled here for a new
        // world.
        // Not in the quiet after everyone was lost: a wanderer is on the way.
        let quiet = self.ext.wipes > 0 && self.player.dead > 0.0;
        if self.ext.me.is_none() && !quiet {
            let i = self.spawn_kin(self.player.body.pos);
            let mut me = self.kin.remove(i);
            me.role = Role::Digger;
            me.gear.jobs = Role::Digger.jobs();
            if !self.player.name.is_empty() {
                me.name.clone_from(&self.player.name);
            }
            self.player.name.clone_from(&me.name);
            self.ext.me = Some(me);
        }
        let (w, h) = super::kin::BODY;
        self.player.body.w = w;
        self.player.body.h = h;
        self.year_fit();
    }

    /// The Hearth burns whatever hostile thing comes close while people shelter by it, harder the
    /// more of them stand there. Great beasts and Wardens shrug it off. Safety by the fire is
    /// what makes fleeing to it worth anything.
    pub(super) fn hearth_guard(&mut self) {
        if !self.tick.is_multiple_of(90) {
            return;
        }
        let (hx, hy) = self.world.hearth;
        let fire = vec2(hx as f32 + 0.5, hy as f32);
        let voices =
            self.kin.iter().filter(|k| k.downed <= 0.0 && k.body.center().distance(fire) < 9.0).count();
        if voices == 0 && self.ext.raid.is_none() {
            return;
        }
        let heat = 1.0 + self.boons.of(super::renown::Boon::Fire);
        let reach = 9.0 + (heat - 1.0) * 4.0;
        let dmg = (4.0 + voices as f32 * 1.5) * heat;
        let mut hit = false;
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            let d = m.def();
            if d.boss || d.dmg <= 0.0 || m.hp <= 0.0 || m.body.center().distance(fire) >= reach {
                continue;
            }
            if matches!(d.ai, Ai::Moth | Ai::Boar | Ai::Graze | Ai::Swim) && m.anger <= 0.0
                || d.ai == Ai::Warden
            {
                continue;
            }
            self.hurt_mob(i, dmg, fire, 5.0, true);
            hit = true;
        }
        if hit {
            self.fx.push(Fx::Ring { at: fire, r: reach, color: [1.0, 0.7, 0.35], ping: false });
        }
    }

    /// Passes the Lantern to Kin `id`. The pack goes with the Lantern; health carries over as a
    /// share of each person's own maximum.
    pub(super) fn take_lantern(&mut self, id: u32) {
        let Some(i) = self.kin.iter().position(|k| k.id == id && k.downed <= 0.0) else { return };
        let Some(mut old) = self.ext.me.take() else { return };
        let share = (self.player.hp / self.max_hp()).clamp(0.05, 1.0);
        stow(&mut self.player, &mut old, &mut self.ext.packs, &mut self.stores);
        old.body = super::body::Body::new(self.player.body.pos, old.body.w, old.body.h);
        old.facing = self.player.facing;
        old.hp = old.max_hp() * share;
        old.follow = false;
        old.asleep = false;
        old.reset_task();
        old.think("Back to work.");
        self.kin.push(old);
        self.bear(i, false);
    }

    /// When the one you steer falls and someone else still stands, the Lantern passes to the
    /// nearest of them and the fallen lies hurt where they fell, for the others to carry home.
    /// With no one left, see anew.rs.
    pub(super) fn pass_on_fall(&mut self) -> bool {
        let at = self.player.body.pos;
        let near = self
            .kin
            .iter()
            .enumerate()
            .filter(|(_, k)| k.downed <= 0.0)
            .min_by(|a, b| a.1.body.pos.distance(at).total_cmp(&b.1.body.pos.distance(at)))
            .map(|(i, _)| i);
        let Some(i) = near else { return false };
        let Some(mut old) = self.ext.me.take() else { return false };
        let t = (at.x.floor() as i32, (at.y - 0.5).floor() as i32);
        let safe = self.world.solid(t.0, t.1 + 1) && self.world.liquid(t.0, t.1).0 < 50;
        let spot = if safe {
            at
        } else {
            let (x, y) = self.home_spot();
            vec2(x as f32 + 0.5, y as f32 + 1.0)
        };
        old.body = super::body::Body::new(spot, old.body.w, old.body.h);
        old.hp = 0.0;
        old.downed = 90.0;
        old.follow = false;
        old.asleep = false;
        old.reset_task();
        old.think("Help...");
        let (fallen, heir) = (old.name.clone(), self.kin[i].name.clone());
        self.kin.push(old);
        // The pack goes with the Lantern when someone falls, so a fall never costs the game.
        self.bear(i, true);
        self.player.hp = self.player.hp.max(self.max_hp() * 0.3);
        self.player.invuln = if self.ext.raid.is_some() || self.tide.is_some() { 5.0 } else { 2.0 };
        self.chronicle.push((
            self.day,
            format!("{} fell. {} took up the Lantern.", short(&fallen), short(&heir)),
            super::tales::Tone::Loss,
        ));
        true
    }

    /// Kin `i` becomes the one you steer. With `keep` the pack stays, theirs added to it.
    fn bear(&mut self, i: usize, keep: bool) {
        let mut new = self.kin.remove(i);
        unpack(&mut self.player, &mut new, &mut self.ext.packs, &mut self.stores, keep);
        new.asleep = false;
        new.follow = false;
        new.reset_task();
        let share = (new.hp / new.max_hp()).clamp(0.05, 1.0);
        self.player.body = super::body::Body::new(new.body.pos, new.body.w, new.body.h);
        self.player.facing = new.facing;
        self.player.climbing = false;
        self.player.dead = 0.0;
        self.player.name.clone_from(&new.name);
        self.ext.me = Some(new);
        self.player.hp = self.max_hp() * share;
        self.player.invuln = self.player.invuln.max(0.5);
        let at = self.player.body.center();
        self.fx.push(Fx::Ring { at, r: 4.0, color: [1.0, 0.8, 0.45], ping: false });
        self.fx_at(Sfx::Pickup, at);
    }

    /// Packs of Kin who are gone (buried, left, sent home) go to the Stores.
    pub(super) fn tidy_packs(&mut self) {
        let here = |g: &Game, id: u32| {
            g.kin
                .iter()
                .chain(&g.ext.me)
                .chain(g.ext.guests.iter().filter_map(|x| x.me.as_ref()))
                .any(|k| k.id == id)
        };
        let (keep, gone): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.ext.packs).into_iter().partition(|(id, _)| here(self, *id));
        self.ext.packs = keep;
        for (_, p) in gone {
            for s in p.bag.0.iter().flatten() {
                self.stores.add(s.id, s.n);
            }
            for id in p.charms.into_iter().flatten() {
                self.stores.add(id, 1);
            }
        }
    }

    /// Fresh food goes off overnight: a sixth of it each dawn, more in the heat, and none of it in
    /// the frost or beside enough ice. Cooked food keeps.
    pub(super) fn spoil(&mut self) {
        let fresh = SPOILS.iter().map(|it| self.stores.get(*it)).sum();
        let air = self.world.now.mean[usize::from(self.world.climate) % super::season::LANDS];
        if air < super::season::table().freeze || self.ice_keeps(fresh) {
            return;
        }
        let part = if air > 0.35 { 5 } else { 6 };
        for it in SPOILS {
            let n = self.stores.get(it) / part;
            self.stores.take(it, n);
        }
    }

    // ---- newcomers -----------------------------------------------------------------------------

    /// Three people on the road, each good at something.
    pub(super) fn new_wanderers(&mut self) {
        let at = tile_center(self.world.hearth.0, self.world.hearth.1);
        let n = self.kin.len();
        for i in 0..3 {
            let k = self.spawn_kin(at);
            let best = (self.day as usize + i * 2) % 5;
            let lift = self.rng.range(2.0, 4.0) + self.day as f32 * 0.05;
            let role = [Role::Digger, Role::Builder, Role::Grower, Role::Grower, Role::Guard][best];
            let k = &mut self.kin[k];
            k.skills[best] = (k.skills[best] + lift).min(8.0);
            k.role = role;
            k.gear.jobs = role.jobs();
        }
        self.ext.wanderers = self.kin.drain(n..).collect();
    }
    /// Beds in real rooms: homes the colony can offer.
    pub fn beds(&self) -> usize {
        self.ext
            .rooms
            .list
            .iter()
            .filter(|r| r.kind == super::rooms::Kind::Bedroom)
            .map(|r| r.beds.len())
            .sum()
    }
    pub fn larder(&self) -> f32 {
        let v = self.stores.iter().map(|(i, n)| match item_def(i).kind {
            ItemKind::Food { nourish, .. } => nourish * n as f32,
            _ => 0.0,
        });
        v.sum()
    }
    // ---- gear ----------------------------------------------------------------------------------

    /// Hands the item in the player's hand to a Kin.
    pub(super) fn give(&mut self, id: u32) {
        let at = self.player.body.center();
        let Some(s) = self.player.held() else { return };
        let Some(i) = self.kin.iter().position(|k| k.id == id) else { return };
        let k = &mut self.kin[i];
        let slot = match item_def(s.id).kind {
            ItemKind::Pick { .. } | ItemKind::Axe { .. } | ItemKind::Shovel { .. } => &mut k.gear.tool,
            ItemKind::Blade { .. } | ItemKind::Bow { .. } => &mut k.gear.weapon,
            ItemKind::Garb(_) => &mut k.gear.garb,
            _ => {
                self.toast(
                    "They look at it politely",
                    "Kin can use tools, weapons and garb.",
                    [220, 200, 160],
                );
                return;
            }
        };
        let old = slot.replace(s.id);
        k.spirits = (k.spirits + 10.0).min(100.0);
        k.think("For me? Really?");
        self.player.bag.take_slot(self.player.sel, 1);
        if let Some(o) = old {
            let left = self.player.bag.add(o, 1);
            self.stores.add(o, left);
        }
        self.ext.orders += 1;
        self.fx_at(Sfx::Pickup, at);
    }
    pub(super) fn take_gear(&mut self, id: u32, slot: u8) {
        let Some(k) = self.kin.iter_mut().find(|k| k.id == id) else { return };
        let g = match slot {
            0 => &mut k.gear.tool,
            1 => &mut k.gear.weapon,
            _ => &mut k.gear.garb,
        };
        if let Some(i) = g.take() {
            let left = self.player.bag.add(i, 1);
            self.stores.add(i, left);
        }
    }

    // ---- homes ---------------------------------------------------------------------------------

    pub fn home_at(&self, b: P) -> Home {
        let w = &self.world;
        let wall = |dx: i32| {
            (1..14).any(|d| {
                let x = b.0 + dx * d;
                w.solid(x, b.1) || w.solid(x, b.1 - 1) || w.get(x, b.1) == tile::DOOR_OPEN
            })
        };
        Home {
            roof: (2..10).any(|d| w.solid(b.0, b.1 - d)),
            walls: wall(-1) && wall(1),
            light: (-9..=9).any(|dx: i32| {
                (-7..=3).any(|dy: i32| {
                    let l = tile_def(w.get(b.0 + dx, b.1 + dy)).light;
                    l[0] + l[1] + l[2] > 1.0
                })
            }),
        }
    }

    // ---- what they are up to -------------------------------------------------------------------

    /// Plain words for what a Kin is doing, and an icon-sized tag for it.
    pub fn doing(&self, k: &Kin) -> (String, &'static str) {
        let there = k.route.len() > k.step;
        if k.gear.scaffold.is_some() && k.downed <= 0.0 {
            return ("Laying platforms to make a way".into(), "build");
        }
        if k.downed <= 0.0
            && !k.asleep
            && let Some(w) = self.chore_words(k.task, there)
        {
            return w;
        }
        let what = |p: P| tile_def(self.world.get(p.0, p.1)).label.to_lowercase();
        if k.downed > 0.0 {
            return ("Down! Needs help".into(), "!");
        }
        if let Some(w) = self.life_words(k) {
            return w;
        }
        if k.asleep {
            return ("Sleeping".into(), "z");
        }
        if !k.follow && matches!(k.task, Task::Idle | Task::Walk) {
            let party = self.ext.mind.trek.as_ref().filter(|_| self.on_trek(k.id));
            match k.gear.aid {
                _ if party.is_some() => {
                    let words = match party.map(|t| t.stage) {
                        Some(super::trek::Stage::Pack) => "Packing for an expedition",
                        Some(super::trek::Stage::Back) => "Coming home from an expedition",
                        _ => "Away on an expedition",
                    };
                    return (words.into(), "follow");
                }
                super::brain::Aid::Trek => return ("Looking around underground".into(), "follow"),
                super::brain::Aid::Patrol => return ("Walking the rounds".into(), "guard"),
                super::brain::Aid::Tend => return ("Going to help someone hurt".into(), "!"),
                super::brain::Aid::Haul => return ("Taking a load off someone".into(), "carry"),
                super::brain::Aid::Break => return ("Taking a breather".into(), "idle"),
                super::brain::Aid::Drill => return ("Practicing their swing".into(), "guard"),
                super::brain::Aid::Way => return ("Off to lay a path over a cliff".into(), "build"),
                _ => {}
            }
        }
        match k.task {
            Task::Idle if k.follow => ("Following you".into(), "follow"),
            Task::Walk if k.follow => ("Keeping up with you".into(), "follow"),
            Task::Idle if k.role == Role::Guard => ("Keeping watch".into(), "guard"),
            Task::Walk if k.role == Role::Guard => ("On patrol".into(), "guard"),
            Task::Idle | Task::Walk => {
                let why = if k.gear.stuck.is_empty() { "nothing to do" } else { &k.gear.stuck };
                (format!("Resting: {why}"), "idle")
            }
            Task::Dig(p) if there => (format!("Walking to dig {}", what(p)), "dig"),
            Task::Dig(p) => (format!("Digging {}", what(p)), "dig"),
            Task::Build(_) => ("Building".into(), "build"),
            Task::Chop(_) if there => ("Walking to a tree".into(), "wood"),
            Task::Chop(_) => ("Felling a tree".into(), "wood"),
            Task::Fetch(_) => ("Picking up what lies about".into(), "carry"),
            Task::Gather(_) => ("Harvesting".into(), "farm"),
            Task::Plant(_) => ("Planting barley".into(), "farm"),
            Task::Cook(j) if super::db::db().recipes[j as usize].at != super::db::Station::Kitchen => {
                (format!("Making {}", item_def(super::db::db().recipes[j as usize].out).label), "build")
            }
            Task::Cook(_) => ("Cooking".into(), "cook"),
            Task::Deposit => ("Bringing things to the Stores".into(), "carry"),
            Task::Eat => ("Going to eat".into(), "eat"),
            Task::Sleep => ("Going to bed".into(), "z"),
            Task::Rest if self.tide.is_some() || self.ext.raid.is_some() => {
                ("Sheltering at home".into(), "guard")
            }
            Task::Rest if k.bed.is_some_and(|b| self.is_home(b)) => ("Resting at home".into(), "rest"),
            Task::Rest => ("Resting by the fire".into(), "rest"),
            Task::Chat(id) => {
                let n = self.kin.iter().find(|o| o.id == id).map_or("someone", |o| short(&o.name));
                (format!("Chatting with {n}"), "chat")
            }
            Task::Help(_) => ("Running to help".into(), "!"),
        }
    }

    // ---- the Dimmers ---------------------------------------------------------------------------

    /// Time of day raids begin: mid-afternoon, with light left to fight by.
    pub const RAID_TIME: f32 = 0.44;

    /// Days and seconds until the next raid and the next Hush Tide.
    pub fn forecast(&self) -> [(u32, f32); 2] {
        let until = |day: u32, at: f32| {
            let t = (day as f32 - self.day as f32) + at - self.time;
            (day.saturating_sub(self.day), t.max(0.0) * super::game::DAY_SECS)
        };
        [until(self.ext.next_raid, Self::RAID_TIME), until(self.next_tide, self.night_start() + 0.02)]
    }

    pub(super) fn raid_tick(&mut self) {
        let Some(mut r) = self.ext.raid.take() else {
            if self.ext.next_raid < self.day || self.ext.next_raid == self.day && self.time > 0.6 {
                self.ext.next_raid = self.day + 1;
            }
            if self.ext.next_raid == self.next_tide {
                self.ext.next_raid += 1;
            }
            // The Dimmers stay home in a storm and come the day after.
            if self.day == self.ext.next_raid && self.time >= Self::RAID_TIME && self.storm_on() {
                self.ext.next_raid += 1;
                self.toast("No raid today", "The Dimmers will not walk through a storm.", [190, 200, 230]);
            }
            if self.day == self.ext.next_raid
                && self.time >= Self::RAID_TIME
                && self.siege.is_none()
                && self.tide.is_none()
            {
                self.begin_raid();
            }
            return;
        };
        r.left -= DT;
        let alive = self.mobs.iter().filter(|m| m.def().ai == Ai::Raider && m.raider && m.hp > 0.0).count();
        if r.left <= 0.0 {
            for m in self.mobs.iter_mut().filter(|m| m.def().ai == Ai::Raider) {
                m.phase = 1;
            }
        }
        if alive == 0 || r.left < -25.0 {
            self.end_raid(alive == 0);
            return;
        }
        self.ext.raid = Some(r);
    }

    pub fn begin_raid(&mut self) {
        let n = self.ext.raids;
        let opened = self.opened.iter().filter(|r| **r).count() as u32;
        let size = (2 + n / 2 + opened * 2 + self.day / 6).saturating_sub(self.ext.camps * 2).clamp(2, 14);
        let captain = n >= 3 && n.is_multiple_of(3) && self.ext.snuff < 3;
        let side = if self.rng.chance(0.5) { -1 } else { 1 };
        let target = self.raid_target(side);
        self.ext.raid_at = Some(target);
        let hx = target.0;
        for i in 0..size {
            let kind = match self.rng.int(0, 10) {
                0..=1 if n >= 3 => "dimmer_brute",
                2 if n >= 2 => "dimmer_sapper",
                3..=5 if n >= 1 => "dimmer_slinger",
                _ => "dimmer",
            };
            self.raider(kind, hx + side * (44 + i as i32 * 2));
        }
        if captain {
            let i = self.raider("madam_snuff", hx + side * 50);
            self.mobs[i].hp *= 1.0 + self.ext.snuff as f32 * 0.8;
        }
        self.ext.raid = Some(Raid { left: 110.0, total: size + u32::from(captain), captain });
        self.ext.next_raid = self.day + 3;
        let way = if side < 0 { "west" } else { "east" };
        let title = if captain { "Madam Snuff is coming" } else { "Dimmers!" };
        let what = match self.ext.rooms.at(target).map(|r| r.kind) {
            Some(super::rooms::Kind::Storeroom) => "the storeroom",
            Some(_) => "a home",
            None => "the Stores",
        };
        self.toast(
            title,
            format!("{size} raiders from the {way}. They are after {what}. Get home."),
            [255, 130, 100],
        );
        self.fx_at(Sfx::Horn, self.player.body.center());
        for k in &mut self.kin {
            if !k.follow {
                k.reset_task();
            }
        }
        self.allies_answer();
    }
    /// What a raid goes for: a storeroom or home near the surface, the side it comes from first;
    /// the first campfire if there is none.
    fn raid_target(&self, side: i32) -> P {
        let (hx, hy) = self.world.hearth;
        self.ext
            .rooms
            .list
            .iter()
            .filter(|r| matches!(r.kind, super::rooms::Kind::Storeroom | super::rooms::Kind::Bedroom))
            .map(super::rooms::Room::center)
            .filter(|c| (c.0 - hx).abs() < 90 && c.1 - self.world.surface_at(c.0) < 12)
            .chain(std::iter::once((hx, hy)))
            .max_by_key(|c| ((c.0 - hx) * side, c.0, c.1))
            .unwrap_or((hx, hy))
    }
    fn raider(&mut self, kind: &str, x: i32) -> usize {
        let y = self.world.surface_at(x);
        let y = (0..40).map(|d| y - d).find(|y| !self.world.solid(x, y - 1) && !self.world.solid(x, y - 2));
        let at = vec2(x as f32 + 0.5, y.unwrap_or(40) as f32);
        self.spawn_mob(creature(kind), at, true)
    }

    /// With everybody down there is nobody left to fight: the thieves go with what they have.
    pub(super) fn raid_beats_all(&mut self) {
        let up = self.persons().iter().any(Option::is_some) || self.kin.iter().any(|k| k.downed <= 0.0);
        if !up && self.ext.raid.take().is_some() {
            self.end_raid(false);
        }
    }

    fn end_raid(&mut self, won: bool) {
        self.mobs.retain(|m| m.def().ai != Ai::Raider || !m.raider);
        // Thieves, not butchers: once they are gone, whoever they knocked down near home gets up.
        let (hx, hy) = self.ext.raid_at.take().unwrap_or(self.world.hearth);
        let home = tile_center(hx, hy);
        for k in &mut self.kin {
            if k.downed > 0.0 && k.body.center().distance(home) < 40.0 {
                k.downed = 0.0;
                k.hp = k.max_hp() * 0.25;
                k.think("Did they take everything?");
            }
        }
        self.ext.loot.clear();
        self.ext.raids += 1;
        if won {
            let n = self.ext.raids as i32;
            self.tell(Tale::Raid, "", "", "", n);
            for k in &mut self.kin {
                k.spirits = (k.spirits + 12.0).min(100.0);
            }
        } else {
            self.toast("The Dimmers are gone", "So are some of our things.", [220, 180, 150]);
        }
    }

    /// The villain leaves the stage twice before she stays down.
    pub(super) fn snuff_falls(&mut self, at: Vec2) {
        self.ext.snuff += 1;
        let line = match self.ext.snuff {
            1 => "\"Enjoy your little lamp. I have the rest of the dark.\"",
            2 => "\"Twice! I shall have to start taking you seriously.\"",
            _ => "\"Leave one candle. Just the one.\"",
        };
        self.toast("Madam Snuff", line, [255, 190, 140]);
        self.fx.push(Fx::Burst { at, color: [90, 80, 96], n: 60, up: 4.0 });
        if self.ext.snuff >= 3 {
            self.drop_item(at, item::HOOK_SNUFF, 1);
        }
        if self.ext.snuff >= 3 {
            let who = self.companion_or_me();
            self.tell(Tale::Warden, &who, "Madam Snuff", "", 0);
        } else {
            self.chronicle.push((
                self.day,
                "Madam Snuff got away, laughing.".into(),
                super::tales::Tone::Mishap,
            ));
        }
    }

    /// One Dimmer's thinking: rob the Stores, hit whoever is close, break what is in the way.
    pub(super) fn raider_think(&mut self, i: usize) {
        let (hx, hy) = self.ext.raid_at.unwrap_or(self.world.hearth);
        let m = &self.mobs[i];
        let (c, id, kind) = (m.body.center(), m.id, m.def().name.as_str());
        let fleeing = m.phase == 1;
        // Thieves first: they only fight whoever stands right in the way, or guards their camp.
        let prey = if fleeing { None } else { self.nearest_person(c, if m.raider { 4.5 } else { 14.0 }) };
        let prey = prey.filter(|(p, _)| self.world.sees(c.x, c.y, p.x, p.y)).map(|p| p.0);
        let home = tile_center(hx, hy);
        let slings = kind == "dimmer_slinger";
        let away = if c.x < hx as f32 { -1.0 } else { 1.0 };
        let to = match prey {
            Some(p) => p - c,
            None if fleeing => vec2(away * 50.0, 0.0),
            None if m.raider => home - c,
            None => Vec2::ZERO,
        };
        let want = if slings && prey.is_some() && to.length() < 6.0 {
            -to.x.signum()
        } else if slings && prey.is_some() && to.length() < 9.0 || to.x.abs() < 0.4 {
            0.0
        } else {
            to.x.signum()
        };
        // Robbing the Stores.
        if !fleeing && self.mobs[i].raider && c.distance(home) < 1.8 && prey.is_none() {
            let pile: Vec<(ItemId, u32)> = self.stores.iter().filter(|(_, n)| *n >= 3).collect();
            self.mobs[i].phase = 1;
            if !pile.is_empty() {
                let (it, n) = *self.rng.pick(&pile);
                let n = self.stores.take(it, (n / 4).clamp(1, 15));
                self.ext.loot.push((id, it, n));
                self.fx_at(Sfx::Chest, c);
                let what = item_def(it).label.to_lowercase();
                self.say(c - vec2(0.0, 1.4), format!("Took {n} {what}!"), [255, 170, 130]);
            }
        }
        if fleeing && (c.x - hx as f32).abs() > 52.0 {
            self.mobs[i].hp = 0.0;
            self.ext.loot.retain(|l| l.0 != id);
            return;
        }
        let m = &mut self.mobs[i];
        let d = m.def();
        let free = m.stun <= 0.0;
        if free {
            m.body.vel.x += (want * d.speed * if fleeing { 1.3 } else { 1.0 } - m.body.vel.x) * 0.14;
            if want != 0.0 {
                m.facing = want as i8;
            }
        }
        let blocked = m.body.wall != 0 && want != 0.0;
        m.mind = if blocked { m.mind.max(0.0) + DT * 2.0 } else { (m.mind - DT).max(0.0) };
        if m.body.ground
            && free
            && (blocked && m.mind < 3.0 || to.y < -2.5 && (self.tick + u64::from(id)).is_multiple_of(70))
        {
            m.body.vel.y = -14.5;
        }
        m.body.vel.y += super::body::GRAVITY * DT;
        let step = super::body::Move { step_up: true, drop_through: to.y > 1.5, ..Default::default() };
        m.body.step(&self.world, step);
        // Stuck at a wall: take it apart.
        let (stuck, cd) = (m.mind > 1.2, m.cd);
        if stuck && cd <= 0.0 && free {
            let (x, y) = m.body.tile();
            let dir = i32::from(m.facing);
            m.cd = 0.55;
            if kind == "dimmer_sapper" {
                m.cd = 4.0;
                self.raider_blast(vec2(x as f32 + 0.5 + dir as f32, y as f32));
                return;
            }
            let force = if kind == "dimmer_brute" || d.hp > 200.0 { 0.9 } else { 0.32 };
            let spot = [(x + dir, y - 1), (x + dir, y), (x + dir, y - 2)]
                .into_iter()
                .find(|p| self.world.solid(p.0, p.1) && tile_def(self.world.get(p.0, p.1)).hard >= 0.0);
            if let Some((tx, ty)) = spot {
                let t = self.world.get(tx, ty);
                let hurt = self.world.damage.entry((tx, ty)).or_insert(0.0);
                *hurt += force;
                let broke = *hurt >= tile_def(t).hard;
                let at = tile_center(tx, ty);
                if broke {
                    self.note_repair(tx, ty, t);
                    self.break_tile(tx, ty, 0, false);
                } else {
                    self.fx.push(Fx::Strike { at, tile: t, flow: 0, mine: false });
                }
            }
            return;
        }
        if slings && free && cd <= 0.0 && prey.is_some() && to.length() < 13.0 {
            self.mobs[i].cd = 2.4;
            let v = to.normalize_or_zero() * 13.0 + vec2(0.0, -to.length() * 0.3);
            self.shots.push(Shot::new(ShotKind::Spit, c - vec2(0.0, 0.3), v, d.dmg, false));
            self.fx_at(Sfx::Swing, c);
        }
        if (self.tick + u64::from(id)).is_multiple_of(25) {
            self.snuff(c);
        }
    }
    fn raider_blast(&mut self, at: Vec2) {
        self.kindle(at, 2.0);
        for y in -2..=2i32 {
            for x in -2..=2i32 {
                let (tx, ty) = (at.x.floor() as i32 + x, at.y.floor() as i32 + y);
                let d = tile_def(self.world.get(tx, ty));
                let t = self.world.get(tx, ty);
                if x * x + y * y <= 4
                    && d.hard >= 0.0
                    && d.hard < 4.0
                    && !matches!(t, tile::AIR | tile::BLASTKEG)
                {
                    self.note_repair(tx, ty, t);
                    self.break_tile(tx, ty, 0, false);
                }
            }
        }
        if self.player.body.center().distance(at) < 2.6 {
            self.hurt_player(16.0, at, "Opened the door to a Dimmer Sapper.");
        }
        for i in 0..self.kin.len() {
            if self.kin[i].body.center().distance(at) < 2.6 {
                self.hurt_kin(i, 14.0, "Caught in a Sapper's blast.");
            }
        }
        self.fx.push(Fx::Burst { at, color: [255, 170, 80], n: 50, up: 6.0 });
        self.fx.push(Fx::Shake(0.7));
        self.fx_at(Sfx::Boom, at);
    }

    /// Bolt Posts shoot whatever means harm, with arrows from the Stores.
    pub(super) fn turrets_tick(&mut self) {
        let power = 9.0 + f32::from(self.best_tier) * 5.0;
        for i in 0..self.ext.turrets.len() {
            let (p, cd) = self.ext.turrets[i];
            self.ext.turrets[i].1 = (cd - DT).max(0.0);
            if cd > 0.0 || !(self.tick + i as u64).is_multiple_of(6) {
                continue;
            }
            if self.world.get(p.0, p.1) != tile::TURRET {
                self.ext.turrets.swap_remove(i);
                return;
            }
            let at = tile_center(p.0, p.1) - vec2(0.0, 0.4);
            let foe = self
                .mobs
                .iter()
                .filter(|m| {
                    m.hp > 0.0 && m.def().dmg > 0.0 && (m.raider || m.anger > 0.0 || m.def().ai != Ai::Boar)
                })
                .map(|m| m.body.center())
                .filter(|c| c.distance(at) < 14.0 && self.world.sees(at.x, at.y, c.x, c.y))
                .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
            if let Some(c) = foe
                && self.stores.take(item::ARROW, 1) == 1
            {
                let to = c - at;
                let v = to.normalize_or_zero() * 26.0 + vec2(0.0, -to.length() * 0.24);
                self.shots.push(Shot::new(ShotKind::Arrow { burn: false }, at, v, power, true));
                self.fx_at(Sfx::Bow, at);
                self.ext.turrets[i].1 = 1.3;
            }
        }
    }

    /// Walking into a Dimmer camp wakes everybody in it.
    pub(super) fn wake_camp(&mut self, x: i32, y: i32) {
        self.toast("A Dimmer camp", "Empty their chests and fewer will come to ours.", [255, 150, 110]);
        let kinds = ["dimmer", "dimmer", "dimmer_slinger", "dimmer_brute"];
        for (i, k) in kinds.into_iter().enumerate() {
            let at = vec2(x as f32 - 6.0 + i as f32 * 4.0, y as f32);
            self.spawn_mob(creature(k), at, false);
        }
    }
    pub(super) fn camp_chest(&mut self, x: i32, y: i32) {
        let camp = |p: &super::world::Place| {
            p.kind == PlaceKind::Warren && (p.x - x).abs() < 14 && (p.y - y).abs() < 8
        };
        let Some(p) = self.world.places.iter().find(|p| camp(p)) else { return };
        let (cx, cy, name) = (p.x, p.y, p.name.clone());
        let left =
            (cx - 13..=cx + 13).any(|tx| (cy - 4..cy + 4).any(|ty| self.world.get(tx, ty) == tile::CHEST));
        if !left {
            self.ext.camps += 1;
            self.toast(name, "Their larder is empty. Raids will be smaller.", [190, 230, 150]);
        }
    }
}
