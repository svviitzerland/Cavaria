//! Whole-game state and the fixed-step tick. Rules live in sibling modules as `impl Game` blocks.
use super::body::DT;
use super::colony::Ext;
use super::db::{Charm, ItemId, ItemKind, Station, TileId, db, item, item_def, tile, tile_def};
use super::director::{Director, Tide};
use super::inv::{Bag, Stores};
use super::kin::{Kin, MarkEntry, Role};
use super::mobs::{Mob, Shot};
use super::player::{Input, Player};
use super::renown::{Boon, Boons};
use super::rng::Rng;
use super::siege::{Shatter, Siege};
use super::tales::{Tale, Tone};
use super::world::{H, Omen, PlaceKind, R, Rk, World};
use super::worldgen;
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DAY_SECS: f32 = 600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sfx {
    Step,
    Jump,
    Land,
    Swing,
    Hurt,
    MobHurt,
    MobDie,
    Pickup,
    Eat,
    Bow,
    Horn,
    Boom,
    Splash,
    Door,
    Craft,
    Deny,
    Whisper,
    Gong,
    Crumble,
    Chatter,
    Growl,
    Chest,
    Roar,
    TreeCrack,
    TreeFall,
    /// A step on this tile.
    Footstep(TileId),
    Cast,
    Nibble,
    Taunt,
    /// A warm chime: someone home, a friend made.
    Welcome,
    /// Thin ice under a weight, first groaning and then about to go.
    IceCreak,
    IceCrack,
    /// One turn of the auger.
    Auger,
    /// Ice going to water by a fire.
    Fizz,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panel {
    /// A crafting station's own view.
    Station(Station),
    /// The colony: renown, perks, goals and rooms.
    Colony,
    Kin,
    /// A seal shrine: the key it takes.
    Seal,
    Travel,
    /// The Hold in `ext.clans.talk`.
    Clan,
}
/// Everything the simulation tells the outside world.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Fx {
    Strike {
        at: Vec2,
        tile: TileId,
        flow: u32,
        mine: bool,
    },
    Break {
        at: Vec2,
        tile: TileId,
        flow: u32,
        mine: bool,
    },
    Placed {
        at: Vec2,
        tile: TileId,
    },
    Ring {
        at: Vec2,
        r: f32,
        color: [f32; 3],
        ping: bool,
    },
    Burst {
        at: Vec2,
        color: [u8; 3],
        n: u32,
        up: f32,
    },
    Number {
        at: Vec2,
        v: i32,
        color: [u8; 3],
    },
    Say {
        at: Vec2,
        text: String,
        color: [u8; 3],
    },
    Toast {
        title: String,
        body: String,
        color: [u8; 3],
    },
    Got {
        id: ItemId,
        n: u32,
    },
    Shake(f32),
    Stop(f32),
    Sound(Sfx, Vec2),
    Open(Panel),
    Morning,
    /// Nobody of the colony is left. A wanderer comes in a while (anew.rs).
    Alone,
    /// Someone appears: see arrive.rs. `top` is the feet height the fall starts from, `fall`
    /// its seconds, `wait` the delay before it begins, `tag` a name to pop up on landing.
    Arrive {
        id: u32,
        style: super::arrive::Style,
        at: Vec2,
        top: f32,
        fall: f32,
        wait: f32,
        color: [u8; 3],
        tag: String,
    },
    /// A scene begins (stage.rs): its number, its row in scenes.ron, who is in it by Kin id,
    /// where person 0 stands and which way it faces. The rest is worked out on each screen.
    Scene {
        n: u32,
        scene: u16,
        cast: Vec<u32>,
        at: Vec2,
        dir: i8,
        seed: u32,
        why: u8,
        it: ItemId,
        text: String,
    },
    /// A scene is broken off.
    Cut(u32),
    /// One person does one thing for a moment.
    Act {
        id: u32,
        act: super::stage::Do,
        secs: f32,
        at: Vec2,
    },
    /// Someone has died: see passing.rs. `visit` is where the soul stops on its way.
    Passing {
        who: Box<Kin>,
        garb: Option<ItemId>,
        seed: u32,
        quiet: bool,
        visit: Option<Vec2>,
        grow: Vec<((i32, i32), TileId)>,
    },
    /// Something leaves the water `at` for the hands of `who` (landing.rs): what, how heavy (nothing for a
    /// thing), 0 small, 1 big or 2 a giant, whether it is a record, and what becomes of the two.
    Caught {
        who: u32,
        at: Vec2,
        it: ItemId,
        kg: f32,
        size: u8,
        best: bool,
        how: super::landing::How,
        seed: u32,
    },
    /// Somebody said something (talk.rs), for the one it is sent to. `by` is the Kin they steer, for
    /// the plate over their head, and 0 for the server.
    Said {
        by: u32,
        name: String,
        color: [u8; 3],
        text: String,
        way: super::talk::Way,
    },
    /// The answer to a command, for whoever typed it. Not `ok` when nothing was done.
    Answer {
        text: String,
        ok: bool,
    },
    /// Somebody lost comes up on a rope (aims.rs): who pulls, who hangs on it, the tiles it runs over from below, and the
    /// seconds it takes.
    Haul {
        at: Vec2,
        by: u32,
        who: u32,
        way: Vec<(i32, i32)>,
        secs: f32,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Drop {
    pub body: super::body::Body,
    pub id: ItemId,
    pub n: u32,
    pub age: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Stats {
    pub broken: u32,
    pub slain: u32,
    pub rescued: u32,
    pub tides: u32,
    pub calls: u32,
    pub deposits: u32,
    pub marks: u32,
    pub deaths: u32,
    pub max_depth: i32,
    pub crafted: Vec<ItemId>,
    pub placed: Vec<TileId>,
    pub slain_kinds: Vec<u16>,
    pub seen_ores: Vec<TileId>,
    pub play_secs: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MarkKind {
    Dig,
    Build,
    Clear,
}
/// Requests from the interface.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Cmd {
    Craft(usize, u32),
    /// Ask the Kin to make a station recipe this many more times; negative takes orders back.
    Order(usize, i32),
    Swap(usize, usize),
    DropSlot(usize),
    Equip(usize),
    Unequip(usize),
    Deposit,
    Withdraw(ItemId, u32),
    Mark(MarkKind, (i32, i32), (i32, i32)),
    SetRole(u32, Role),
    Follow(u32),
    /// Set the key in the seal shrine beside you.
    Unseal,
    /// Take one of the perks on offer (the host only).
    Perk(usize),
    Travel(i32, i32),
    /// Temper this kind of item once more at the Forge.
    Temper(ItemId),
    /// Kin id, job index, priority 0..=3.
    SetJob(u32, usize, u8),
    /// Hand the held item to a Kin.
    Give(u32),
    /// Kin id and slot: 0 tool, 1 weapon, 2 garb.
    TakeGear(u32, u8),
    Rally,
    /// Clan commands, handled in clans.rs: place index and what.
    Clan(u32, super::clans::ClanCmd),
    /// Pass the Lantern: steer this Kin; whoever held it goes back to the colony.
    Take(u32),
    /// Yes or no to the Kin who asks something of you (asks.rs).
    Answer(bool),
    /// Let the Kin do something of their own accord, or not (the host only).
    Habit(super::mind::Habit, bool),
    /// A line somebody typed: words for everybody, or a command after a slash (talk.rs).
    Say(String),
}

#[derive(Serialize, Deserialize)]
pub struct Game {
    pub world: World,
    pub rng: Rng,
    pub tick: u64,
    /// Fraction of the day; 0 is sunrise.
    pub time: f32,
    pub day: u32,
    pub player: Player,
    pub kin: Vec<Kin>,
    pub mobs: Vec<Mob>,
    pub drops: Vec<Drop>,
    pub shots: Vec<Shot>,
    pub stores: Stores,
    pub marks: BTreeMap<(i32, i32), MarkEntry>,
    /// How loudly the deep is listening, 0..=100.
    pub stir: f32,
    pub quiet_t: f32,
    /// Seals broken, top to bottom.
    pub opened: Vec<bool>,
    pub siege: Option<Siege>,
    pub shatter: Option<Shatter>,
    pub tide: Option<Tide>,
    pub next_tide: u32,
    pub director: Director,
    pub stats: Stats,
    pub chronicle: Vec<(u32, String, Tone)>,
    pub best_tier: u8,
    pub next_id: u32,
    /// Unused since nothing ends a world. It stays because saves have it.
    pub ended: bool,
    /// Colony state saved after the rest as named fields (save.rs); new state goes here.
    #[serde(skip)]
    pub ext: Ext,
    #[serde(skip)]
    pub fx: Vec<Fx>,
    /// Noises made this tick: position and loudness.
    #[serde(skip)]
    pub noises: Vec<(Vec2, f32)>,
    /// What the colony's perks add up to; see renown.rs.
    #[serde(skip)]
    pub boons: Boons,
}

pub fn tile_center(x: i32, y: i32) -> Vec2 {
    vec2(x as f32 + 0.5, y as f32 + 0.5)
}

impl Game {
    pub fn new(seed: u64) -> Self {
        let world = worldgen::generate(seed);
        let (hx, hy) = world.hearth;
        let mut g = Game {
            player: Player::new(vec2(hx as f32 + 2.5, hy as f32 + 1.0)),
            world,
            rng: Rng::new(seed ^ 0xCAFE),
            tick: 0,
            time: 0.03,
            day: 1,
            kin: vec![],
            mobs: vec![],
            drops: vec![],
            shots: vec![],
            stores: Stores::default(),
            marks: BTreeMap::new(),
            stir: 0.0,
            quiet_t: 0.0,
            opened: vec![false; 5],
            siege: None,
            shatter: None,
            tide: None,
            next_tide: 3,
            director: Director::default(),
            stats: Stats::default(),
            chronicle: vec![],
            best_tier: 0,
            next_id: 1,
            ended: false,
            fx: vec![],
            noises: vec![],
            boons: Boons::default(),
            ext: Ext::default(),
        };
        // Nothing to dig stone with: the first tree comes down by hand.
        for (i, n) in [(item::CLUB, 1), (item::TORCH, 4), (item::ROPE, 6)] {
            g.player.bag.add(i, n);
        }
        for (i, n) in [(item::BERRY, 16), (item::FIBER, 4)] {
            g.stores.add(i, n);
        }
        for i in 0..3 {
            let at = vec2(hx as f32 - 3.0 + i as f32 * 2.2, hy as f32 + 1.0);
            g.spawn_kin(at);
        }
        g.refresh();
        g.ext_fit();
        g
    }

    /// Recomputes everything that is not saved.
    pub fn refresh(&mut self) {
        self.stores.fit();
        self.boons = self.boons_now();
        self.now_fit();
    }

    pub fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }
    pub fn night_start(&self) -> f32 {
        // Longer days in summer, shorter in winter (season.rs).
        self.world.now.light + if self.world.omen == Omen::LongNights { 0.58 } else { 0.68 }
    }
    pub fn is_night(&self) -> bool {
        self.time > self.night_start() && self.time < 0.97
    }
    /// 1 at noon, 0 at night, smooth between.
    pub fn daylight(&self) -> f32 {
        super::season::daylight(self.time, self.night_start())
    }
    pub fn fx_at(&mut self, s: Sfx, at: Vec2) {
        self.fx.push(Fx::Sound(s, at));
    }
    pub fn toast(&mut self, title: impl Into<String>, body: impl Into<String>, color: [u8; 3]) {
        self.fx.push(Fx::Toast { title: title.into(), body: body.into(), color });
    }
    pub fn say(&mut self, at: Vec2, text: impl Into<String>, color: [u8; 3]) {
        self.fx.push(Fx::Say { at, text: text.into(), color });
    }

    /// Makes a sound in the world. `loud` 1.0 is a shout.
    pub fn noise(&mut self, at: Vec2, loud: f32, people: bool) {
        let loud = if self.world.omen == Omen::Ringing { loud * 1.3 } else { loud };
        self.noises.push((at, loud));
        let layer = self.world.layer_index(at.y as i32);
        if people && at.y > self.world.surface_at(at.x as i32) as f32 + 14.0 {
            let deep = [0.28, 0.5, 0.75, 0.95, 1.15][layer.min(4)];
            let star = if self.world.omen == Omen::Starfall { 1.25 } else { 1.0 };
            self.stir = (self.stir + loud * deep * star * 0.75).min(100.0);
            self.quiet_t = 0.0;
        }
        if loud >= 0.95 {
            let n = self.world.loosen(at.x as i32, at.y as i32, (loud * 5.0) as i32 + 1);
            if n > 0 {
                self.fx_at(Sfx::Crumble, at);
                self.fx.push(Fx::Shake(0.25));
                self.director.shaken = 3.0;
            }
        }
    }

    /// Puts what happened in the chronicle, and tells everyone when it is big.
    pub fn tell(&mut self, kind: Tale, who: &str, what: &str, place: &str, n: i32) {
        let line = kind.line(who, what, place, n);
        let tone = kind.tone();
        self.chronicle.push((self.day, line.clone(), tone));
        if kind.big() {
            self.toast(kind.title(), line, tone.color());
        }
        if self.chronicle.len() > 400 {
            self.chronicle.remove(0);
        }
    }

    pub fn drop_item(&mut self, at: Vec2, id: ItemId, n: u32) {
        if n == 0 {
            return;
        }
        // Merge with a neighbour so big digs do not create hundreds of drops.
        if let Some(d) = self.drops.iter_mut().find(|d| d.id == id && d.body.pos.distance(at) < 1.2) {
            d.n += n;
            return;
        }
        let mut body = super::body::Body::new(at, 0.45, 0.45);
        body.vel = vec2(self.rng.range(-3.0, 3.0), self.rng.range(-8.0, -4.0));
        self.drops.push(Drop { body, id, n, age: 0.0 });
    }

    /// Removes a tile as if broken, yielding its drops. Returns the tile that was there.
    pub fn break_tile(&mut self, x: i32, y: i32, flow: u32, mine: bool) -> TileId {
        let t = self.world.get(x, y);
        let d = tile_def(t);
        if t == tile::AIR || d.hard < 0.0 {
            return tile::AIR;
        }
        if t == tile::TRUNK {
            // A tree comes down whole, away from whoever is nearest.
            let base = (0..40).map(|d| y + d).take_while(|y| self.world.get(x, *y) == tile::TRUNK).last();
            let at = tile_center(x, y);
            let mut from = self.player.body.center();
            for k in &self.kin {
                if k.body.center().distance(at) < from.distance(at) {
                    from = k.body.center();
                }
            }
            self.fell(x, base.unwrap_or(y), from.x, true);
            self.stats.broken += 1;
            return t;
        }
        let at = tile_center(x, y);
        let meta = self.world.meta(x, y);
        self.world.set(x, y, tile::AIR);
        self.unmark((x, y));
        self.fx.push(Fx::Break { at, tile: t, flow, mine });
        if super::ice::is_ice(t) {
            self.ice_opened(x, y);
        }
        let drop_at = at + vec2(0.0, 0.3);
        let luck = if mine { self.luck() } else { 0.0 };
        match t {
            tile::BARLEY => {
                if meta >= 3 {
                    let green = u32::from(self.boons.of(Boon::Crops) > 0.0);
                    self.drop_item(drop_at, item::BARLEY, 3 + green);
                } else {
                    self.drop_item(drop_at, item::BARLEY, 1);
                }
            }
            tile::BERRYBUSH if meta > 0 => {}
            tile::TALLGRASS => {
                if self.rng.chance(0.10) {
                    self.drop_item(drop_at, item::BARLEY, 1);
                } else if self.rng.chance(0.6) {
                    self.drop_item(drop_at, item::FIBER, 1);
                }
            }
            tile::LEAVES => {
                if self.rng.chance(0.07) {
                    self.drop_item(drop_at, item::SAPLING, 1);
                }
            }
            tile::URN => self.loot(drop_at, 0),
            tile::CHEST => {
                self.open_chest(x, y);
                self.camp_chest(x, y);
            }
            tile::CAGE => {
                self.free_captive(x, y);
                if let Some(id) = self.kin.last().map(|k| k.id) {
                    self.arrive(id, super::arrive::Style::Cocoon);
                }
            }
            _ => {
                if let Some(i) = d.item {
                    let mut n = d.n;
                    if d.ore && self.rng.chance(0.12 + luck * 0.4) {
                        n += 1;
                    }
                    let rich = if d.ore { self.world.plenty(x, y) } else { 1.0 };
                    let n = n as f32 * rich;
                    let more = u32::from(rich > 1.0 && self.rng.chance(n.fract()));
                    self.drop_item(drop_at, i, n as u32 + more);
                }
            }
        }
        // A felled trunk brings the rest of the tree down on its own; see World::step.
        self.stats.broken += 1;
        t
    }

    pub fn luck(&self) -> f32 {
        self.boons.of(Boon::Luck) + if self.player.charm(Charm::Luck) { 0.3 } else { 0.0 }
    }

    /// Ordinary loot for pots (tier 0) and chests (tier 1).
    pub fn loot(&mut self, at: Vec2, tier: u8) {
        let l = self.world.layer_index(at.y as i32).min(4);
        let ores =
            [item::COPPER_ORE, item::SILVER_ORE, item::DEEPSTEEL_ORE, item::EMBERGLASS, item::HEARTSTONE];
        let plenty = self.world.plenty(at.x as i32, at.y as i32);
        let below = self.world.level(at.y as i32) > 0;
        let mult = if tier > 0 { 2.0 } else { 1.0 } * plenty;
        let rolls = if tier > 0 { 3 } else { 1 + i32::from(self.rng.chance(self.luck())) };
        for _ in 0..rolls {
            let pool: [(ItemId, i32); 9] = [
                (ores[l], 2),
                (item::TORCH, 2),
                (item::ARROW, 4),
                (item::COAL, 2),
                (item::QUARTZ, 1),
                (item::GLOWDUST, 1),
                (item::THUNDERPOT, 1),
                (item::ROPE, 3),
                (item::RESIN, 1),
            ];
            let (i, n) = *self.rng.pick(&pool);
            let n = self.rng.int(n, n * 2 + 1) as f32 * mult;
            self.drop_item(at, i, n as u32);
        }
        if below && tier > 0 {
            let n = self.rng.int(2, 5) as f32 * plenty;
            self.drop_item(at, item::HARKSTONE, n as u32);
        }
    }

    fn open_chest(&mut self, x: i32, y: i32) {
        let at = tile_center(x, y);
        self.fx_at(Sfx::Chest, at);
        self.fx.push(Fx::Ring { at, r: 6.0, color: [1.0, 0.8, 0.4], ping: false });
        self.loot(at, 1);
        let charms = [
            item::CHARM_LEAP,
            item::CHARM_CLOUD,
            item::CHARM_GALE,
            item::CHARM_GLIDE,
            item::CHARM_LAMP,
            item::CHARM_THIEF,
            item::CHARM_QUIET,
            item::CHARM_LODE,
            item::CHARM_GILLS,
            item::CHARM_ECHO,
        ];
        let owned = |g: &Self, i: ItemId| {
            g.player.bag.count(i) > 0 || g.stores.get(i) > 0 || g.player.charms.contains(&Some(i))
        };
        let fresh: Vec<ItemId> = charms.into_iter().filter(|i| !owned(self, *i)).collect();
        if !fresh.is_empty() && self.rng.chance(0.5) {
            let c = *self.rng.pick(&fresh);
            self.drop_item(at, c, 1);
            self.toast(item_def(c).label.clone(), item_def(c).desc.clone(), [255, 214, 120]);
        } else {
            self.drop_item(at, item::AMBER, 2);
        }
    }

    // ---- crafting ------------------------------------------------------------------------------

    pub fn near_tile(&self, t: TileId, r: i32) -> bool {
        let (px, py) = self.player.body.tile();
        (py - r..=py + r).any(|y| (px - r..=px + r).any(|x| self.world.get(x, y) == t))
    }
    /// The Stores can be reached around the Hearth and any Waystone.
    pub fn at_stores(&self) -> bool {
        self.stores_reach(self.player.body.tile()) || self.near_tile(tile::WAYSTONE, 8)
    }
    pub fn station_ok(&self, s: Station) -> bool {
        s.tile().is_none_or(|t| self.near_tile(t, 7))
    }
    pub fn have(&self, id: ItemId) -> u32 {
        self.player.bag.count(id) + if self.at_stores() { self.stores.get(id) } else { 0 }
    }
    pub fn can_craft(&self, r: usize) -> bool {
        let r = &db().recipes[r];
        r.needs.iter().all(|(i, n)| self.have(*i) >= *n)
    }
    /// Has the player ever touched every ingredient, so the recipe should be shown?
    pub fn knows(&self, r: usize) -> bool {
        let r = &db().recipes[r];
        r.needs.iter().any(|(i, _)| self.have(*i) > 0) || self.stats.crafted.contains(&r.out)
    }
    pub fn craft(&mut self, r: usize, times: u32) {
        let rec = &db().recipes[r];
        let at = self.player.body.center();
        let mut made = 0;
        for _ in 0..times {
            if !self.can_craft(r) || !self.station_ok(rec.at) {
                break;
            }
            for (i, n) in &rec.needs {
                let left = n - self.player.bag.take(*i, *n);
                self.stores.take(*i, left);
            }
            let left = self.player.bag.add(rec.out, rec.n);
            if left > 0 {
                self.drop_item(at, rec.out, left);
            }
            made += 1;
        }
        if made == 0 {
            self.fx_at(Sfx::Deny, at);
            return;
        }
        self.fx_at(Sfx::Craft, at);
        self.fx.push(Fx::Got { id: rec.out, n: made * rec.n });
        self.note_crafted(rec.out);
    }
    /// Leaves an order for the Kin. Only station recipes: hands are the player's own.
    pub fn order(&mut self, r: usize, n: i32) {
        if db().recipes.get(r).is_none_or(|rec| rec.at == Station::Hand) {
            return;
        }
        let w = &mut self.ext.work;
        let i = w.iter().position(|o| o.0 as usize == r).unwrap_or_else(|| {
            w.push((r as u16, 0));
            w.len() - 1
        });
        w[i].1 = (i64::from(w[i].1) + i64::from(n)).clamp(0, 999) as u32;
        w.retain(|o| o.1 > 0);
    }
    pub fn note_crafted(&mut self, id: ItemId) {
        if let Some((_, _, tier)) = item_def(id).kind.tool() {
            self.best_tier = self.best_tier.max(tier);
        }
        if self.stats.crafted.contains(&id) {
            return;
        }
        self.stats.crafted.push(id);
        let k = &item_def(id).kind;
        if k.tool().is_some() || matches!(k, ItemKind::Garb(_) | ItemKind::Horn { .. }) {
            let maker = self.player.name.clone();
            self.tell(Tale::Craft, &maker, &item_def(id).label, "", 0);
        }
    }

    // ---- commands ------------------------------------------------------------------------------

    pub fn command(&mut self, c: Cmd) {
        let at = self.player.body.center();
        match c {
            Cmd::Craft(r, n) => self.craft(r, n),
            Cmd::Order(r, n) => {
                self.order(r, n);
                self.rouse();
            }
            Cmd::Swap(a, b) => {
                let bag = &mut self.player.bag.0;
                match (bag[a], bag[b]) {
                    (Some(x), Some(y)) if x.id == y.id && a != b => {
                        let m = x.n.min(item_def(x.id).stack.saturating_sub(y.n));
                        bag[b] = Some(super::inv::Stack { id: y.id, n: y.n + m });
                        self.player.bag.take_slot(a, m);
                    }
                    _ => bag.swap(a, b),
                }
            }
            Cmd::DropSlot(i) => {
                if let Some(s) = self.player.bag.0[i].take() {
                    let dir = f32::from(self.player.facing);
                    self.drop_item(at, s.id, s.n);
                    if let Some(d) = self.drops.last_mut() {
                        d.body.vel = vec2(dir * 9.0, -4.0);
                        d.age = -1.5;
                    }
                }
            }
            Cmd::Equip(i) => self.equip(i),
            Cmd::Unequip(s) => {
                let it = if s == 0 { self.player.garb.take() } else { self.player.charms[s - 1].take() };
                if let Some(id) = it
                    && self.player.bag.add(id, 1) > 0
                {
                    self.stores.add(id, 1);
                }
            }
            Cmd::Deposit => {
                if !self.at_stores() {
                    self.fx_at(Sfx::Deny, at);
                    return;
                }
                let mut any = false;
                for s in &mut self.player.bag.0 {
                    if let Some(k) = s {
                        let keep = match item_def(k.id).kind {
                            ItemKind::Material | ItemKind::Block(_) => false,
                            ItemKind::Food { heal, .. } => heal > 15.0,
                            _ => true,
                        };
                        if !keep {
                            self.stores.add(k.id, k.n);
                            *s = None;
                            any = true;
                        }
                    }
                }
                if any {
                    self.stats.deposits += 1;
                    self.fx_at(Sfx::Chest, at);
                }
            }
            Cmd::Withdraw(id, n) => {
                if self.at_stores() {
                    let n = self.stores.take(id, n);
                    let left = self.player.bag.add(id, n);
                    self.stores.add(id, left);
                    self.fx_at(Sfx::Pickup, at);
                }
            }
            Cmd::Mark(kind, a, b) => self.mark(kind, a, b),
            Cmd::SetRole(id, role) => {
                if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                    k.role = role;
                    k.gear.jobs = role.jobs();
                    k.reset_task();
                    self.ext.orders += 1;
                }
            }
            Cmd::Follow(id) => {
                self.ext.leads.retain(|l| l.0 != id);
                let n = self.kin.iter().filter(|k| k.follow).count();
                if let Some(k) = self.kin.iter_mut().find(|k| k.id == id) {
                    if k.follow || n < 3 {
                        k.follow = !k.follow;
                        k.gear.left = !k.follow;
                        k.gear.lost = 0;
                        k.reset_task();
                    } else {
                        self.toast("Three is a party", "Only three Kin can follow at once.", [220, 200, 160]);
                    }
                }
            }
            Cmd::Unseal => self.begin_siege(),
            Cmd::Perk(i) => self.choose_perk(i),
            Cmd::Travel(x, y) => {
                self.player.teleport(vec2(x as f32 + 0.5, y as f32 + 1.0));
                self.keep_world();
                self.bring_followers();
                self.arrive_fx();
            }
            Cmd::Temper(id) => self.do_temper(id),
            Cmd::SetJob(id, job, p) => {
                if let Some(k) = self.kin.iter_mut().find(|k| k.id == id)
                    && job < k.gear.jobs.len()
                {
                    k.gear.jobs[job] = p.min(3);
                    k.reset_task();
                    self.ext.orders += 1;
                }
            }
            Cmd::Habit(h, on) => self.habit(h, on),
            Cmd::Give(id) => self.give(id),
            Cmd::TakeGear(id, slot) => self.take_gear(id, slot),
            Cmd::Answer(yes) => self.answer(yes),
            Cmd::Take(id) => {
                self.take_lantern(id);
                if self.ext.me.as_ref().is_some_and(|m| m.id == id) {
                    self.arrive(id, super::arrive::Style::Hop);
                }
            }
            Cmd::Rally => {
                self.ext.rally = !self.ext.rally;
                for k in &mut self.kin {
                    if !k.follow {
                        k.reset_task();
                    }
                }
                let (t, b) = if self.ext.rally {
                    ("Everyone home!", "The Kin drop what they are doing and go home.")
                } else {
                    ("Back to work", "The Kin go back to their jobs.")
                };
                self.toast(t, b, [255, 200, 120]);
            }
            Cmd::Clan(place, what) => self.clan_command(place, what),
            Cmd::Say(line) => self.typed(None, &line),
        }
    }

    pub fn arrive_fx(&mut self) {
        let at = self.player.body.center();
        self.fx_at(Sfx::Whisper, at);
        self.fx.push(Fx::Ring { at, r: 12.0, color: [1.0, 0.85, 0.5], ping: false });
    }

    fn equip(&mut self, i: usize) {
        let Some(s) = self.player.bag.0[i] else { return };
        match item_def(s.id).kind {
            ItemKind::Garb(_) => {
                let old = self.player.garb.replace(s.id);
                self.player.bag.0[i] = old.map(|id| super::inv::Stack { id, n: 1 });
            }
            ItemKind::Charm(_) => {
                if self.player.charms.contains(&Some(s.id)) {
                    return;
                }
                let slot = self.player.charms.iter().position(Option::is_none).unwrap_or(0);
                let old = self.player.charms[slot].replace(s.id);
                self.player.bag.0[i] = old.map(|id| super::inv::Stack { id, n: 1 });
            }
            _ => return,
        }
        self.fx_at(Sfx::Door, self.player.body.center());
    }

    // ---- tick ----------------------------------------------------------------------------------

    pub fn step(&mut self, input: &Input) {
        self.tick += 1;
        self.stats.play_secs += DT;
        self.noises.clear();
        let kin = self.kin.iter_mut().map(|k| &mut k.body);
        let mobs = self.mobs.iter_mut().map(|m| &mut m.body);
        let drops = self.drops.iter_mut().map(|d| &mut d.body);
        for b in kin.chain(mobs).chain(drops) {
            b.was = b.pos;
        }
        self.time += DT / DAY_SECS;
        if self.time >= 1.0 {
            self.time -= 1.0;
            self.day += 1;
            self.new_day();
        }
        self.ext.owned.clear();
        self.as_person(None, |g| g.player_tick(input));
        self.kin_tick();
        self.life_tick();
        self.arrivals_tick();
        self.mobs_tick();
        self.shots_tick();
        self.drops_tick();
        self.trees_tick();
        self.raid_tick();
        self.hearth_guard();
        self.turrets_tick();
        self.works_tick();
        self.clans_tick();
        self.season_tick();
        self.nature_tick();
        self.ice_tick();
        self.rooms_tick();
        if self.tick.is_multiple_of(20) {
            self.keep_world();
        }
        if self.tick.is_multiple_of(3) {
            self.world.step(self.tick / 3);
            self.settle();
        }
        self.siege_tick();
        self.director_tick();
        self.renown_tick();
        // About as many tiles a second per region as the first, smaller world had in all.
        for r in self.world.hot_regions() {
            for _ in 0..75 {
                self.random_tick(r);
            }
        }
        self.stir_tick();
        if self.tick.is_multiple_of(15) {
            self.discover();
        }
    }

    /// Keeps the land around everyone in memory and folds away the rest.
    pub fn keep_world(&mut self) {
        let spot = |b: &super::body::Body| b.tile();
        let mut at = vec![spot(&self.player.body), self.world.hearth];
        at.extend(self.kin.iter().map(|k| spot(&k.body)));
        at.extend(self.ext.guests.iter().map(|g| spot(&g.player.body)));
        at.sort_unstable();
        at.dedup();
        // Before anything is folded away, note the Waystones in it: people travel to them from afar.
        let stones = self.world.find_all(tile::WAYSTONE);
        let w = &self.world;
        self.ext.waystones.retain(|p| !w.is_hot_at(p.0, p.1) || w.get(p.0, p.1) == tile::WAYSTONE);
        self.ext.waystones.extend(stones);
        let before = self.world.hot_regions();
        self.world.keep_near(&at);
        // Water in it freezes or thaws as if somebody had been watching.
        self.ice_settle();
        // Turrets of an outpost wake with the ground they stand on.
        if self.world.hot_regions().iter().any(|k| !before.contains(k)) {
            for p in self.world.find_all(tile::TURRET) {
                if !self.ext.turrets.iter().any(|t| t.0 == p) {
                    self.ext.turrets.push((p, 0.0));
                }
            }
        }
    }

    fn settle(&mut self) {
        let mut toppled = std::mem::take(&mut self.world.toppled);
        toppled.sort_unstable();
        toppled.dedup();
        for (x, y) in toppled {
            if self.world.get(x, y) == tile::TRUNK {
                self.fell(x, y, x as f32 - 1.0, false);
            }
        }
        for (x, y, t) in std::mem::take(&mut self.world.fallen) {
            let at = tile_center(x, y);
            if self.tick.is_multiple_of(2) {
                self.fx.push(Fx::Burst { at, color: tile_def(t).color, n: 2, up: 1.0 });
            }
            // Falling ground hurts whoever is under it.
            if self.world.meta(x, y) == 1 && t == tile::RUBBLE {
                let under = |p: &Player| p.body.dist_to_box(at) < 0.3;
                if self.player.dead <= 0.0 && under(&self.player) {
                    self.director.crushed = true;
                }
                self.hurt_people(under, 9.0, at, "Crushed by falling rubble.");
            }
            for i in 0..self.kin.len() {
                if self.kin[i].body.dist_to_box(at) < 0.3 && t == tile::RUBBLE {
                    self.hurt_kin(i, 12.0, "Crushed by falling rubble.");
                }
            }
            for i in 0..self.mobs.len() {
                if self.mobs[i].body.dist_to_box(at) < 0.4 && t == tile::RUBBLE {
                    self.hurt_mob(i, 25.0, at, 2.0, true);
                }
            }
        }
        for (x, y, t) in std::mem::take(&mut self.world.popped) {
            let at = tile_center(x, y);
            match t {
                tile::OBSIDIAN => {
                    self.fx_at(Sfx::Splash, at);
                    self.fx.push(Fx::Burst { at, color: [230, 230, 240], n: 10, up: 4.0 });
                }
                // A chest or urn that loses its floor spills what it held.
                tile::CHEST => {
                    self.open_chest(x, y);
                    self.camp_chest(x, y);
                }
                tile::URN => self.loot(at, 0),
                _ => {
                    self.fx.push(Fx::Break { at, tile: t, flow: 0, mine: false });
                    if t == tile::LEAVES {
                        if self.rng.chance(0.06) {
                            self.drop_item(at, item::SAPLING, 1);
                        }
                    } else if let Some(i) = tile_def(t).item {
                        self.drop_item(at, i, 1);
                    }
                }
            }
        }
    }

    fn drops_tick(&mut self) {
        // Everyone playing draws in what lies near them, each with their own pack and charms.
        let under_way: Vec<bool> = self.drops.iter().map(|d| self.under_way(&d.body)).collect();
        let people: Vec<(Option<usize>, Vec2, f32, Bag)> = self
            .persons()
            .into_iter()
            .map(|w| {
                let p = match w {
                    None => &self.player,
                    Some(i) => &self.ext.guests[i].player,
                };
                let reach = if p.charm(Charm::Magnet) { 9.0 } else { 3.0 };
                (w, p.body.center(), reach, p.bag.clone())
            })
            .collect();
        let mut got = vec![];
        for (i, d) in self.drops.iter_mut().enumerate() {
            d.age += DT;
            let c = d.body.center();
            let to = people
                .iter()
                // What rides on a machine goes where it is sent, unless somebody stands right there.
                .filter(|p| {
                    d.age > 0.35
                        && p.1.distance(c) < if under_way[i] { 0.9 } else { p.2 }
                        && p.3.has_room(d.id)
                })
                .min_by(|a, b| a.1.distance(c).total_cmp(&b.1.distance(c)));
            let pull = to.is_some();
            if let Some((who, p, ..)) = to {
                let to = *p - c;
                d.body.vel += to.normalize_or_zero() * 160.0 * DT;
                d.body.vel = d.body.vel.clamp_length_max(16.0);
                if to.length() < 0.75 {
                    got.push((i, *who));
                }
            } else {
                d.body.vel.y += super::body::GRAVITY * DT * if d.body.wet { 0.2 } else { 1.0 };
                d.body.vel.y = d.body.vel.y.min(if d.body.wet { 2.0 } else { 24.0 });
                d.body.vel.x *= if d.body.ground { 0.85 } else { 0.99 };
            }
            d.body.step(&self.world, super::body::Move { no_clip: pull, ..Default::default() });
            if d.body.lava {
                d.age = 1e9;
            }
        }
        // Highest index first, so the ones still to come keep their places.
        got.sort_by_key(|g| std::cmp::Reverse(g.0));
        for (i, who) in got {
            let d = self.drops.swap_remove(i);
            self.as_person(who, |g| {
                let p = g.player.body.center();
                let left = g.player.bag.add(d.id, d.n);
                g.fx.push(Fx::Got { id: d.id, n: d.n - left });
                g.fx_at(Sfx::Pickup, p);
                g.drop_item(d.body.pos, d.id, left);
            });
        }
        self.drops.retain(|d| d.age < 600.0);
    }

    fn random_tick(&mut self, k: Rk) {
        let (x, y) = (k.0 * R + self.rng.int(0, R), k.1 * H + self.rng.int(1, H - 1));
        self.tile_tick(x, y);
    }
    /// What time does to a tile. Each one has its turn about every 35 seconds.
    pub(super) fn tile_tick(&mut self, x: i32, y: i32) {
        match self.world.get(x, y) {
            // Where the air stands still a flame dies after a few minutes.
            tile::TORCH if self.world.feel(y).gutter => {
                if self.rng.chance(0.15) {
                    self.world.set(x, y, tile::AIR);
                    self.drop_item(tile_center(x, y), item::TORCH, 1);
                }
            }
            tile::BARLEY => {
                let m = self.world.meta(x, y);
                let odds = if self.boons.of(Boon::Crops) > 0.0 { 1.0 } else { 0.75 };
                if m < 3 && self.rng.chance(odds * self.crop_pace(x, y)) {
                    self.world.set_meta(x, y, m + 1);
                }
            }
            tile::BERRYBUSH if self.world.meta(x, y) > 0 => {
                if self.rng.chance(0.12 * self.berry_pace(x, y)) {
                    self.world.set_meta(x, y, 0);
                }
            }
            tile::SAPLING => self.sapling_grows(x, y),
            tile::DIRT => {
                let open = !self.world.solid(x, y - 1);
                let grassy =
                    [-1, 1].iter().any(|dx| (-1..=1).any(|dy| self.world.get(x + dx, y + dy) == tile::GRASS));
                if open && grassy && y < self.world.surface_at(x) + 8 {
                    self.world.set(x, y, tile::GRASS);
                }
            }
            tile::GRASS => {
                if self.world.opaque(x, y - 1) {
                    self.world.put(x, y, tile::DIRT);
                } else if self.world.get(x, y - 1) == tile::AIR && y < self.world.surface_at(x) + 4 {
                    self.wild_growth(x, y);
                }
            }
            tile::MUSHROOM | tile::FLOWER => self.wild_frost(x, y),
            tile::TRUNK if self.world.meta(x, y) == super::growth::YOUNG => self.tree_grows(x, y),
            tile::TRUNK => self.dead_wood(x, y),
            _ => {}
        }
    }

    pub(super) fn discover(&mut self) {
        let p = self.player.body.center();
        let depth = self.world.depth_m(p.y);
        let old = self.stats.max_depth;
        if depth > old {
            self.stats.max_depth = depth;
            // A record is worth telling every fifty fathoms.
            if depth / 50 > old / 50 && self.player.dead <= 0.0 {
                let who = self.companion_or_me();
                self.tell(Tale::Depth, &who, "", "", depth / 50 * 50);
            }
        }
        for i in 0..self.world.places.len() {
            let pl = &self.world.places[i];
            if !pl.found && vec2(pl.x as f32, pl.y as f32).distance(p) <= pl.r as f32 * 0.55 + 2.0 {
                let who = self.companion_or_me();
                self.come_upon(i, p, &who);
            }
        }
    }

    /// Someone comes upon place `i` for the first time.
    pub(super) fn come_upon(&mut self, i: usize, p: Vec2, who: &str) {
        self.world.places[i].found = true;
        let (name, kind) = (self.world.places[i].name.clone(), self.world.places[i].kind);
        self.fx.push(Fx::Ring { at: p, r: 16.0, color: [0.6, 0.95, 0.9], ping: true });
        if kind == PlaceKind::Hold {
            self.meet_hold(i);
        } else if kind == PlaceKind::Warren {
            let (x, y) = (self.world.places[i].x, self.world.places[i].y);
            self.wake_camp(x, y);
            self.toast(name, "Discovered", [255, 150, 110]);
        } else if kind == PlaceKind::Hut {
            self.toast(name, "Nobody has lived here for a long time.", [210, 190, 150]);
        } else if kind == PlaceKind::Vault || kind == PlaceKind::Camp {
            self.chronicle.push((self.day, format!("{who} came upon {name}."), Tone::Wonder));
            self.toast(name, "Discovered", [150, 230, 220]);
        } else {
            self.tell(Tale::Place, who, "", &name, 0);
        }
    }

    /// Credits a companion half the time, so Kin who come along become part of the story.
    pub fn companion_or_me(&mut self) -> String {
        let names: Vec<String> =
            self.kin.iter().filter(|k| k.follow && k.downed <= 0.0).map(|k| k.name.clone()).collect();
        if !names.is_empty() && self.rng.chance(0.6) {
            self.rng.pick(&names).clone()
        } else {
            self.player.name.clone()
        }
    }
}
