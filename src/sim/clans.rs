//! Other clans living on the surface: trade, favours, hired hands and allies.
//!
//! Every Hold belongs to one of five clans, picked by a hash of where it stands. Its Folk walk
//! about, work and sleep while their land is in memory. Trust is kept per clan, so helping one
//! Hold of the Larks makes every Lark friendlier.
use super::body::{DT, GRAVITY, Move};
use super::db::{ItemId, ItemKind, Station, Trick, creature, db, item, item_def, tile};
use super::game::{Fx, Game, Panel, Sfx};
use super::kin::{Kin, Role};
use super::names;
use super::rng::hash2;
use super::tales::{Tale, Tone};
use super::world::{PlaceKind, R};
use glam::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

// ---- the clans ---------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Temper {
    Proud,
    Gentle,
    Merry,
    Bold,
    Wary,
}
impl Temper {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Temper::Proud => ("Proud", "Slow to warm, and pay well for what they admire."),
            Temper::Gentle => ("Gentle", "Quick to trust, slow to fight: they send few to war."),
            Temper::Merry => ("Merry", "Haggle badly on purpose. Everything costs a little less."),
            Temper::Bold => ("Bold", "Send more fighters when the Dimmers come for you."),
            Temper::Wary => ("Wary", "Strangers pay dearly. They never forget who stood by them."),
        }
    }
    fn trust_rate(self) -> f32 {
        match self {
            Temper::Proud => 0.8,
            Temper::Gentle => 1.3,
            _ => 1.0,
        }
    }
}

/// Something a clan makes: how many they keep, and how well they must know you to sell it.
pub struct Ware {
    pub id: ItemId,
    pub n: u32,
    pub tier: u8,
}
const fn w(id: ItemId, n: u32, tier: u8) -> Ware {
    Ware { id, n, tier }
}

pub struct ClanDef {
    pub name: &'static str,
    /// One of them.
    pub one: &'static str,
    pub craft: &'static str,
    pub temper: Temper,
    pub color: [u8; 3],
    pub wares: &'static [Ware],
    pub likes: &'static [ItemId],
    pub dislikes: &'static [ItemId],
    /// What they ask to be brought, and how many.
    pub wants: &'static [(ItemId, u32)],
    /// Given once, for a great favour.
    pub treasure: ItemId,
    /// What their fighters carry.
    pub arms: ItemId,
    /// What they do best when they come to live with the Kin.
    pub role: Role,
    pub sayings: &'static [&'static str],
}

pub const CLANS: [ClanDef; 5] = [
    ClanDef {
        name: "Brasswrights",
        one: "Brasswright",
        craft: "Smiths who hammer copper into anything that will hold still.",
        temper: Temper::Proud,
        color: [214, 150, 70],
        wares: &[
            w(item::COPPERPLATE, 40, 0),
            w(item::COPPER_BAR, 12, 0),
            w(item::GARB_COPPER, 1, 1),
            w(item::HAMMER_COPPER, 1, 1),
            w(item::SILVER_BAR, 6, 2),
            w(item::FALCHION_BRASS, 1, 2),
            w(item::TONIC_MIGHT, 3, 2),
        ],
        likes: &[item::COAL, item::COPPER_ORE, item::SILVER_ORE, item::EMBERGLASS, item::TUSK],
        dislikes: &[item::CLUB, item::DAGGER_FLINT, item::RAG],
        wants: &[(item::COAL, 20), (item::COPPER_ORE, 15), (item::SILVER_ORE, 8), (item::WOOD, 30)],
        treasure: item::FALCHION_BRASS,
        arms: item::FALCHION_BRASS,
        role: Role::Digger,
        sayings: &[
            "Hear that? Good copper rings.",
            "Every rivet is a promise.",
            "We stamp a boast on every blade. Small print.",
            "Mind the anvil. It bites back.",
        ],
    },
    ClanDef {
        name: "Lanternfolk",
        one: "Lanternfolk",
        craft: "Light-makers who fold paper, blow glass and keep the night polite.",
        temper: Temper::Gentle,
        color: [250, 214, 120],
        wares: &[
            w(item::TORCH, 30, 0),
            w(item::PAPERLAMP, 6, 0),
            w(item::LANTERN, 4, 1),
            w(item::GLOWPOT, 5, 1),
            w(item::TEA, 6, 1),
            w(item::LAMPPOST, 2, 2),
            w(item::TONIC_SIGHT, 3, 2),
        ],
        likes: &[item::GLOWCAP, item::GLOWDUST, item::QUARTZ, item::SILK, item::EMBERBLOOM],
        dislikes: &[item::SNUFF_CAP, item::HUSHSILK, item::THUNDERPOT],
        wants: &[(item::GLOWCAP, 10), (item::GLOWDUST, 6), (item::QUARTZ, 5), (item::FIBER, 30)],
        treasure: item::CHARM_LAMP,
        arms: item::SPEAR_COPPER,
        role: Role::Grower,
        sayings: &[
            "Dark is only light that has not arrived yet.",
            "Fold, crease, glue, glow.",
            "We never put a lamp out. We let it rest.",
            "Is that a Dimmer? No. Just a shadow. Probably.",
        ],
    },
    ClanDef {
        name: "Reedwalkers",
        one: "Reedwalker",
        craft: "Anglers of every water that will have them, and some that will not.",
        temper: Temper::Merry,
        color: [110, 196, 176],
        wares: &[
            w(item::TROUT, 12, 0),
            w(item::ROD_WOOD, 2, 0),
            w(item::MUDCAT, 8, 1),
            w(item::FISH_SKEWER, 5, 1),
            w(item::CHOWDER, 4, 2),
            w(item::ROD_SILVER, 1, 2),
            w(item::CHARM_REED, 1, 3),
        ],
        likes: &[item::BREAD, item::BARLEY, item::ROPE, item::OLD_BOOT, item::GLOWFIN],
        dislikes: &[item::THUNDERPOT, item::FIREPOT, item::CHATTERPOT],
        wants: &[(item::ROPE, 20), (item::BARLEY, 15), (item::PLANKS, 30), (item::BREAD, 5)],
        treasure: item::CHARM_REED,
        arms: item::SPEAR_FLINT,
        role: Role::Grower,
        sayings: &[
            "The big one got away. The big one always gets away.",
            "Patience is a fish that has not bitten yet.",
            "We found a boot. Then we found the other boot.",
            "Never whistle near water. They hear it.",
        ],
    },
    ClanDef {
        name: "Larks",
        one: "Lark",
        craft: "Hunters who rise before dawn and shoot before you finish blinking.",
        temper: Temper::Bold,
        color: [214, 96, 84],
        wares: &[
            w(item::ARROW, 40, 0),
            w(item::HIDE, 10, 0),
            w(item::RAW_MEAT, 10, 0),
            w(item::GARB_HIDE, 1, 1),
            w(item::ROAST, 6, 1),
            w(item::BOW_LARK, 1, 2),
            w(item::CHARM_LARK, 1, 3),
        ],
        likes: &[item::BONE, item::BERRY, item::JAM, item::TUSK, item::RIME_FANG],
        dislikes: &[item::CHATTERPOT, item::DECOY, item::RAG],
        wants: &[(item::BERRY, 20), (item::BONE, 8), (item::WOOD, 25), (item::SILK, 6)],
        treasure: item::CHARM_LARK,
        arms: item::BOW_LARK,
        role: Role::Guard,
        sayings: &[
            "Up before the sun, and the sun is jealous.",
            "Aim small, miss small.",
            "We thank the hunt. The hunt does not thank us back.",
            "A Dimmer? Point me at it.",
        ],
    },
    ClanDef {
        name: "Masons",
        one: "Mason",
        craft: "Builders who square every stone and every argument.",
        temper: Temper::Wary,
        color: [150, 166, 196],
        wares: &[
            w(item::POLISHED, 30, 0),
            w(item::SANDBRICK, 30, 0),
            w(item::BRICK, 40, 0),
            w(item::LADDER, 12, 1),
            w(item::GLASS, 20, 1),
            w(item::STATUE, 1, 2),
            w(item::CHARM_PLAIT, 1, 3),
        ],
        likes: &[item::STONE, item::GRANITE, item::SANDSTONE, item::CLAY, item::PLANKS],
        dislikes: &[item::THORNS, item::DECOY, item::THUNDERPOT],
        wants: &[(item::STONE, 60), (item::CLAY, 20), (item::PLANKS, 40), (item::GRANITE, 20)],
        treasure: item::CHARM_PLAIT,
        arms: item::HAMMER_COPPER,
        role: Role::Builder,
        sayings: &[
            "Measure twice. Then measure the measurer.",
            "A wall is a promise made of stone.",
            "Level. Plumb. Square. Lunch.",
            "Who built your camp? We have notes.",
        ],
    },
];

pub const TIERS: [&str; 4] = ["Stranger", "Known", "Friend", "Ally"];
/// Trust needed for each tier.
pub const STEPS: [i32; 4] = [0, 15, 40, 75];
pub fn tier(trust: i32) -> u8 {
    STEPS.iter().rposition(|s| trust >= *s).unwrap_or(0) as u8
}
/// Trade alone takes you this far, and no further.
const TRADE_CAP: i32 = 50;
/// Value traded for one point of trust.
const TRADE_STEP: u32 = 40;
const HIRE_DAYS: u32 = 3;
const MAX_TAKEN: usize = 3;

// ---- value -------------------------------------------------------------------------------------

/// What something is worth to anyone with sense, in marks.
pub fn value(id: ItemId) -> u32 {
    static V: OnceLock<Vec<u32>> = OnceLock::new();
    V.get_or_init(values).get(id as usize).copied().unwrap_or(1)
}
fn raw(id: ItemId) -> Option<u32> {
    use item::{
        AMBER, AMBERROCK, BARLEY, BERRY, BONE, CACTUS_FRUIT, CHIMESTONE, CHITIN, CLAY, COAL, COPPER_ORE,
        DEEPFISH, DEEPSTEEL_ORE, DIRT, DROWNSTONE, EMBERBLOOM, EMBERGLASS, EMBERLING, EMBERROCK, FIBER,
        FROSTSTONE, GARNET, GLOWCAP, GLOWDUST, GLOWFIN, GRANITE, HEARTSTONE, HIDE, HUSHSILK, HUSHSTONE, ICE,
        MAW_TOOTH, MOSSLOAM, MUDCAT, MUSHROOM, OBSIDIAN, OLD_BOOT, PAPERLAMP, QUARTZ, RAG, RAW_MEAT,
        REGENT_SCALE, RIME_FANG, SAND, SANDSTONE, SAPLING, SAPPHIRE, SILK, SILVER_ORE, SNOW, SNUFF_CAP,
        STONE, TROUT, TUSK, WOOD,
    };
    Some(match id {
        DIRT | SAND | SNOW | STONE | OLD_BOOT => 1,
        CLAY | ICE | MOSSLOAM | SANDSTONE | FIBER | BERRY | BARLEY | RAG | CACTUS_FRUIT | SAPLING => 2,
        CHIMESTONE | DROWNSTONE | FROSTSTONE | GRANITE | WOOD | MUSHROOM => 3,
        EMBERROCK | AMBERROCK => 4,
        HUSHSTONE | COAL | BONE | GLOWCAP | RAW_MEAT | TROUT => 6,
        MUDCAT => 7,
        COPPER_ORE | DEEPFISH => 8,
        OBSIDIAN | HIDE | GLOWDUST => 10,
        CHITIN | SILK | GLOWFIN => 12,
        SILVER_ORE | EMBERBLOOM | EMBERLING => 16,
        AMBER => 18,
        QUARTZ => 20,
        DEEPSTEEL_ORE | SNUFF_CAP => 30,
        HUSHSILK => 35,
        EMBERGLASS => 45,
        GARNET => 50,
        HEARTSTONE | SAPPHIRE => 70,
        PAPERLAMP => 24,
        TUSK | RIME_FANG | MAW_TOOTH => 110,
        REGENT_SCALE => 140,
        _ => return None,
    })
}
fn fallback(id: ItemId) -> u32 {
    let v = match &item_def(id).kind {
        ItemKind::Block(_) => 2.0,
        ItemKind::Place(_) => 20.0,
        ItemKind::Material => 6.0,
        ItemKind::Food { heal, nourish, .. } => (heal * 0.4 + nourish * 3.0).max(2.0),
        ItemKind::Pick { power, tier, .. } => 20.0 + power * 20.0 + f32::from(*tier) * 25.0,
        ItemKind::Axe { power, tier } | ItemKind::Shovel { power, tier } => {
            15.0 + power * 15.0 + f32::from(*tier) * 20.0
        }
        ItemKind::Blade { dmg, rate, .. } => dmg * rate * 2.5,
        ItemKind::Bow { dmg, rate, .. } => dmg * rate * 3.0,
        ItemKind::Horn { dmg, .. } => dmg * 3.0,
        ItemKind::Ammo => 1.0,
        ItemKind::Garb(a) => a * 22.0,
        ItemKind::Charm(_) => 160.0,
        ItemKind::Throw(_) => 14.0,
        ItemKind::Rod(p) => p * 50.0,
        ItemKind::Auger => 24.0,
        ItemKind::Clothes { .. } => 30.0,
        ItemKind::Use(Trick::Lure(..)) => 140.0,
        ItemKind::Use(_) => 40.0,
    };
    (v as u32).max(1)
}
fn values() -> Vec<u32> {
    fn get(i: usize, v: &mut [Option<u32>], busy: &mut [bool]) -> u32 {
        if let Some(x) = v[i] {
            return x;
        }
        let id = i as ItemId;
        if let Some(r) = raw(id) {
            v[i] = Some(r);
            return r;
        }
        if busy[i] {
            return fallback(id);
        }
        busy[i] = true;
        let made = db()
            .recipes
            .iter()
            .filter(|r| r.out == id)
            .map(|r| {
                let sum: u32 = r.needs.iter().map(|(j, n)| get(*j as usize, v, busy) * n).sum();
                let work = if r.at == Station::Hand { 1.1 } else { 1.25 };
                ((sum as f32 * work / r.n as f32).ceil() as u32).max(1)
            })
            .min();
        let x = made.unwrap_or_else(|| fallback(id));
        v[i] = Some(x);
        x
    }
    let n = db().items.len();
    let (mut v, mut busy) = (vec![None; n], vec![false; n]);
    (0..n).map(|i| get(i, &mut v, &mut busy)).collect()
}

// ---- state -------------------------------------------------------------------------------------

/// Someone who lives in a Hold.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Folk {
    pub kin: Kin,
    /// Where their bed is.
    pub home: i32,
    pub goal: f32,
    pub t: f32,
    /// Walking with the Lantern bearer.
    pub away: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HoldRaid {
    pub mobs: Vec<u32>,
    pub left: f32,
}

/// A village of one clan.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hold {
    /// Index in `World::places`.
    pub place: u32,
    pub clan: u8,
    pub x: i32,
    /// The row the Folk stand on.
    pub floor: i32,
    pub folk: Vec<Folk>,
    pub stock: Vec<(ItemId, u32)>,
    /// Marks they can still spend today.
    pub budget: u32,
    pub next_raid: u32,
    pub raid: Option<HoldRaid>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Ask {
    Bring(ItemId, u32),
    /// Empty a Dimmer camp: its place index.
    Warren(u32),
    /// Bring down a great beast; how many had fallen when asked.
    Beast(u32),
    /// Walk one of the Folk (by id, 0 until taken) to the Hearth.
    Escort(u32),
}

/// A favour asked by a Hold.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Request {
    pub id: u32,
    pub place: u32,
    pub ask: Ask,
    pub reward: Vec<(ItemId, u32)>,
    pub trust: i32,
    pub taken: bool,
}

/// A Folk working with the Kin.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hired {
    pub kin: u32,
    pub place: u32,
    pub clan: u8,
    /// Last day of work; `None` for good.
    pub until: Option<u32>,
}

/// A trader visiting the Hearth for the day.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Market {
    pub place: u32,
    pub trader: Kin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClanCmd {
    Buy(ItemId, u32),
    Sell(ItemId, u32),
    /// Accept a request.
    Take(u32),
    /// Hand over what a request asks for.
    Hand(u32),
    /// Hire one of the Folk, by id.
    Hire(u32),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Clans {
    /// Places (by index in `World::places`) whose people we have met.
    pub met: Vec<u32>,
    pub holds: Vec<Hold>,
    pub trust: [i32; 5],
    /// Barter balance with each clan, in marks.
    pub tally: [i32; 5],
    /// Value traded towards the next point of trust.
    pub traded: [u32; 5],
    /// Treasure already given.
    pub gifted: [bool; 5],
    pub requests: Vec<Request>,
    pub hired: Vec<Hired>,
    /// Fighters lent for the current raid: Kin id and clan.
    pub helpers: Vec<(u32, u8)>,
    /// Dimmer camps emptied.
    pub cleared: Vec<u32>,
    pub market: Option<Market>,
    pub next_market: u32,
    /// Favours done.
    pub done: u32,
    /// Holds saved from the Dimmers.
    pub rescues: u32,
    /// Last day the morning chores ran.
    pub day: u32,
    /// The Hold whose panel is open.
    #[serde(skip)]
    pub talk: Option<u32>,
}

impl Clans {
    /// Clans that call us Ally.
    pub fn allies(&self) -> usize {
        self.trust.iter().filter(|t| tier(**t) == 3).count()
    }
    pub fn tier(&self, clan: usize) -> u8 {
        tier(self.trust[clan])
    }
    pub fn hold(&self, place: u32) -> Option<&Hold> {
        self.holds.iter().find(|h| h.place == place)
    }
    fn hold_ix(&self, place: u32) -> Option<usize> {
        self.holds.iter().position(|h| h.place == place)
    }
    /// The clan a hired Kin came from.
    pub fn clan_of_kin(&self, id: u32) -> Option<u8> {
        let h = self.hired.iter().find(|h| h.kin == id).map(|h| h.clan);
        h.or_else(|| self.helpers.iter().find(|h| h.0 == id).map(|h| h.1))
    }
    /// Everyone of the clans to draw: the Folk of every Hold and a visiting trader.
    pub fn people(&self) -> impl Iterator<Item = (&Kin, [u8; 3])> {
        let folk = self
            .holds
            .iter()
            .flat_map(|h| h.folk.iter().map(move |f| (&f.kin, CLANS[h.clan as usize].color)));
        let trader = self.market.iter().filter_map(move |m| {
            let h = self.hold(m.place)?;
            Some((&m.trader, CLANS[h.clan as usize].color))
        });
        folk.chain(trader)
    }
}

/// The clan living at a spot, from a hash of where it is.
pub fn clan_at(seed: u64, x: i32, y: i32) -> u8 {
    (hash2(x, y ^ seed as i32) % CLANS.len() as u32) as u8
}

impl Request {
    pub fn text(&self, g: &Game) -> String {
        match self.ask {
            Ask::Bring(i, n) => format!("Bring {n} {}.", item_def(i).label),
            Ask::Warren(p) => {
                let pl = &g.world.places[p as usize];
                let way = if pl.x < g.player.body.pos.x as i32 { "west" } else { "east" };
                format!("Empty the chests of {}, the Dimmer camp to the {way}.", pl.name)
            }
            Ask::Beast(_) => {
                "Bring down a great beast: the Thunderhog, the Rime Mother, the Dune Maw or the Moth Regent."
                    .into()
            }
            Ask::Escort(0) => "One of us wants to see your camp. Walk them there safely.".into(),
            Ask::Escort(id) => {
                let name = g.ext.clans.holds.iter().flat_map(|h| &h.folk).find(|f| f.kin.id == id);
                let name = name.map_or("them".to_string(), |f| f.kin.name.clone());
                format!("Walk {name} safely to your camp.")
            }
        }
    }
}

// ---- the simulation ----------------------------------------------------------------------------

impl Game {
    pub fn hold_clan(&self, place: u32) -> Option<&'static ClanDef> {
        self.ext.clans.hold(place).map(|h| &CLANS[h.clan as usize])
    }

    pub(super) fn meet_hold(&mut self, place: usize) {
        self.ensure_hold(place);
        let name = self.world.places[place].name.clone();
        let Some(h) = self.ext.clans.hold(place as u32) else { return };
        let c = h.clan as usize;
        let first = !self.ext.clans.met.contains(&(place as u32));
        if first {
            self.ext.clans.met.push(place as u32);
            let met_clan =
                self.ext.clans.met.iter().any(|p| {
                    *p != place as u32 && self.ext.clans.hold(*p).is_some_and(|h| h.clan as usize == c)
                });
            let d = &CLANS[c];
            self.toast(
                name.clone(),
                format!("A Hold of the {}. {} Press E by the fire or by anyone here.", d.name, d.craft),
                d.color,
            );
            if !met_clan {
                self.chronicle.push((
                    self.day,
                    format!("The Kin met the {} at {name}.", d.name),
                    Tone::Wonder,
                ));
                self.gain_trust(c, 3);
            }
        }
    }

    /// Makes the record of a Hold, with its people, the first time its land is in memory.
    fn ensure_hold(&mut self, place: usize) {
        if self.ext.clans.hold_ix(place as u32).is_some() {
            return;
        }
        let p = &self.world.places[place];
        let (x, floor) = (p.x, p.y + 2);
        let clan = clan_at(self.world.seed, p.x, p.y);
        let n = 3 + hash2(p.x, p.y).wrapping_shr(7) % 4;
        let mut hold = Hold {
            place: place as u32,
            clan,
            x,
            floor,
            folk: vec![],
            stock: vec![],
            budget: 0,
            next_raid: self.day + 2 + hash2(p.y, p.x) % 3,
            raid: None,
        };
        for j in 0..n as i32 {
            let f = self.new_folk(clan, x, floor, j);
            hold.folk.push(f);
        }
        restock(&mut hold, self.ext.clans.tier(clan as usize));
        self.ext.clans.holds.push(hold);
        let h = self.ext.clans.holds.len() - 1;
        for _ in 0..2 {
            self.offer(h);
        }
    }

    fn new_folk(&mut self, clan: u8, x: i32, floor: i32, j: i32) -> Folk {
        let mut k = self.make_person(clan, vec2(x as f32 + (j * 5 - 12) as f32 + 0.5, floor as f32));
        k.think(*self.rng.pick(CLANS[clan as usize].sayings));
        let home = x + if j % 2 == 0 { -15 } else { 15 } + [-2, 0, 2][(j / 2 % 3) as usize];
        Folk { kin: k, home, goal: x as f32, t: 0.0, away: false }
    }

    /// Somebody of a clan, standing at `at`, not yet anywhere in particular.
    fn make_person(&mut self, clan: u8, at: Vec2) -> Kin {
        let i = self.spawn_kin(at);
        let mut k = self.kin.remove(i);
        k.name = names::folk(clan as usize, &mut self.rng);
        k.role = CLANS[clan as usize].role;
        k.gear.jobs = k.role.jobs();
        k
    }

    pub(super) fn clans_tick(&mut self) {
        if self.tick.is_multiple_of(30) {
            for i in 0..self.world.places.len() {
                let p = &self.world.places[i];
                if p.kind == PlaceKind::Hold && self.world.is_hot_at(p.x, p.y) {
                    self.ensure_hold(i);
                }
            }
        }
        if self.ext.clans.day != self.day {
            self.ext.clans.day = self.day;
            self.clans_morning();
        }
        self.folk_tick();
        if self.tick.is_multiple_of(60) {
            self.requests_check();
            self.hold_raids();
            self.market_tick();
            if !self.ext.clans.helpers.is_empty() && self.ext.raid.is_none() {
                self.helpers_leave();
            }
        }
    }

    fn clans_morning(&mut self) {
        for h in 0..self.ext.clans.holds.len() {
            let t = self.ext.clans.tier(self.ext.clans.holds[h].clan as usize);
            restock(&mut self.ext.clans.holds[h], t);
            let place = self.ext.clans.holds[h].place;
            while self.ext.clans.requests.iter().filter(|r| r.place == place && !r.taken).count() < 2 {
                if !self.offer(h) {
                    break;
                }
            }
            // A Hold that lost people to the Kin finds new ones.
            let hold = &self.ext.clans.holds[h];
            if hold.folk.len() < 3 {
                let (c, x, fl, j) = (hold.clan, hold.x, hold.floor, hold.folk.len() as i32);
                let f = self.new_folk(c, x, fl, j);
                self.ext.clans.holds[h].folk.push(f);
            }
        }
        // Hired hands go home when their days are done.
        let day = self.day;
        let due: Vec<Hired> =
            self.ext.clans.hired.iter().filter(|h| h.until.is_some_and(|u| day > u)).cloned().collect();
        self.ext.clans.hired.retain(|h| h.until.is_none_or(|u| day <= u));
        for h in due {
            let Some(i) = self.kin.iter().position(|k| k.id == h.kin) else { continue };
            let mut k = self.kin.remove(i);
            let d = &CLANS[h.clan as usize];
            self.toast(
                format!("{} goes home", k.name),
                format!("Back to the {}, with stories.", d.name),
                d.color,
            );
            self.gain_trust(h.clan as usize, 2);
            if let Some(hx) = self.ext.clans.hold_ix(h.place) {
                let hold = &mut self.ext.clans.holds[hx];
                k.reset_task();
                k.follow = false;
                k.body.pos = vec2(hold.x as f32 + 0.5, hold.floor as f32);
                k.body.vel = Vec2::ZERO;
                k.remember(day, "Worked for the Kin of the hill. Fed well.");
                let home = hold.x + 15;
                hold.folk.push(Folk { kin: k, home, goal: hold.x as f32, t: 0.0, away: false });
            }
        }
        if self.ext.clans.next_market == 0 {
            self.ext.clans.next_market = self.day + 1;
        }
    }

    /// Adds a new favour to a Hold's list. False when nothing fits.
    fn offer(&mut self, h: usize) -> bool {
        let (place, clan, x) = {
            let hold = &self.ext.clans.holds[h];
            (hold.place, hold.clan as usize, hold.x)
        };
        let d = &CLANS[clan];
        let t = u32::from(self.ext.clans.tier(clan));
        let roll = self.rng.int(0, 100);
        let taken = |g: &Game, f: &dyn Fn(&Ask) -> bool| g.ext.clans.requests.iter().any(|r| f(&r.ask));
        let warren = self
            .world
            .places
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                p.kind == PlaceKind::Warren
                    && (p.x - x).abs() < R * 3
                    && !self.ext.clans.cleared.contains(&(*i as u32))
            })
            .min_by_key(|(_, p)| (p.x - x).abs())
            .map(|(i, _)| i as u32);
        let ask = match (roll, warren) {
            (0..20, Some(p)) if !taken(self, &|a| *a == Ask::Warren(p)) => Ask::Warren(p),
            (20..34, _) if self.day >= 3 && !taken(self, &|a| matches!(a, Ask::Beast(_))) => Ask::Beast(0),
            (34..50, _) if !taken(self, &|a| matches!(a, Ask::Escort(_))) => Ask::Escort(0),
            _ => {
                let (it, n) = *self.rng.pick(d.wants);
                if taken(self, &|a| matches!(a, Ask::Bring(i, _) if *i == it)) {
                    return false;
                }
                Ask::Bring(it, n + n * t / 2)
            }
        };
        let (worth, trust) = match ask {
            Ask::Bring(i, n) => (value(i) * n * 13 / 10 + 20, 10),
            Ask::Escort(_) => (90, 14),
            Ask::Warren(_) => (170, 22),
            Ask::Beast(_) => (260, 28),
        };
        // Paid in what they make: something they would sell you now, or soon.
        let can: Vec<&Ware> = d.wares.iter().filter(|w| u32::from(w.tier) <= t + 1 && w.n > 1).collect();
        let ware = *self.rng.pick(&can);
        let n = (worth / value(ware.id).max(1)).clamp(1, ware.n * 2);
        let id = self.id();
        self.ext.clans.requests.push(Request {
            id,
            place,
            ask,
            reward: vec![(ware.id, n)],
            trust,
            taken: false,
        });
        true
    }

    /// Walks, works and sleeps everyone in the Holds whose land is in memory.
    fn folk_tick(&mut self) {
        let night = self.is_night();
        let me = self.player.body.pos;
        let facing = f32::from(self.player.facing);
        let (hx, _) = self.world.hearth;
        let say = self.tick.is_multiple_of(480);
        let mut lines = vec![];
        let (world, rng, clans) = (&self.world, &mut self.rng, &mut self.ext.clans);
        for hold in &mut clans.holds {
            let raided = hold.raid.is_some();
            let d = &CLANS[hold.clan as usize];
            for f in &mut hold.folk {
                let k = &mut f.kin;
                if !world.is_hot_at(k.body.pos.x.floor() as i32, k.body.pos.y as i32) {
                    continue;
                }
                k.body.was = k.body.pos;
                f.t -= DT;
                let mut speed = 3.0;
                if f.away {
                    // Keeps up with the Lantern bearer; the land carries the lost.
                    if k.body.pos.distance(me) > 30.0 {
                        k.body.pos = me - vec2(facing * 1.5, 0.2);
                        k.body.was = k.body.pos;
                    }
                    f.goal = me.x - facing * 1.6;
                    speed = 5.6;
                    k.asleep = false;
                } else if night || raided {
                    f.goal = f.home as f32 + 0.5;
                    speed = if raided { 5.0 } else { 3.0 };
                    if night && (k.body.pos.x - f.goal).abs() < 0.4 && k.body.ground {
                        k.asleep = true;
                    }
                } else {
                    k.asleep = false;
                    if f.t <= 0.0 {
                        f.t = rng.range(3.0, 10.0);
                        f.goal = hold.x as f32 + rng.range(-20.0, 20.0);
                        if rng.chance(0.3) {
                            k.think(*rng.pick(d.sayings));
                        }
                    }
                }
                if k.asleep {
                    k.route.clear();
                    k.body.vel = Vec2::ZERO;
                    continue;
                }
                walk(world, k, f.goal, speed);
                if say && !f.away && k.body.pos.distance(me) < 14.0 && rng.chance(0.25) {
                    lines.push((k.body.center() - vec2(0.0, 1.4), k.thought.clone(), d.color));
                }
            }
        }
        if let Some(m) = &mut clans.market {
            let k = &mut m.trader;
            k.body.was = k.body.pos;
            if world.is_hot_at(k.body.pos.x.floor() as i32, k.body.pos.y as i32) {
                walk(world, k, hx as f32 + 7.5, 2.0);
            }
        }
        for (at, t, c) in lines {
            self.say(at, t, c);
        }
    }

    /// Checks favours that finish by themselves.
    fn requests_check(&mut self) {
        // Camps whose chests are gone.
        for i in 0..self.world.places.len() {
            let p = &self.world.places[i];
            if p.kind != PlaceKind::Warren
                || self.ext.clans.cleared.contains(&(i as u32))
                || !self.world.is_hot_at(p.x, p.y)
            {
                continue;
            }
            let (cx, cy) = (p.x, p.y);
            let left =
                (cx - 13..=cx + 13).any(|x| (cy - 4..cy + 4).any(|y| self.world.get(x, y) == tile::CHEST));
            if !left {
                self.ext.clans.cleared.push(i as u32);
            }
        }
        let cleared = self.ext.clans.cleared.clone();
        self.ext
            .clans
            .requests
            .retain(|r| r.taken || !matches!(r.ask, Ask::Warren(p) if cleared.contains(&p)));
        let (hx, hy) = self.world.hearth;
        let home = vec2(hx as f32, hy as f32);
        let giants = self.ext.nature.giants;
        let done: Vec<u32> = self
            .ext
            .clans
            .requests
            .iter()
            .filter(|r| r.taken)
            .filter(|r| match r.ask {
                Ask::Warren(p) => cleared.contains(&p),
                Ask::Beast(n) => giants > n,
                Ask::Escort(id) => self
                    .ext
                    .clans
                    .holds
                    .iter()
                    .flat_map(|h| &h.folk)
                    .any(|f| f.kin.id == id && f.kin.body.pos.distance(home) < 14.0),
                Ask::Bring(..) => false,
            })
            .map(|r| r.id)
            .collect();
        for id in done {
            self.complete(id);
        }
    }

    /// Pays for a finished favour.
    fn complete(&mut self, id: u32) {
        let Some(i) = self.ext.clans.requests.iter().position(|r| r.id == id) else { return };
        let r = self.ext.clans.requests.remove(i);
        let Some(h) = self.ext.clans.hold_ix(r.place) else { return };
        let c = self.ext.clans.holds[h].clan as usize;
        let d = &CLANS[c];
        let name = self.world.places[r.place as usize].name.clone();
        if let Ask::Escort(fid) = r.ask {
            let hold = &mut self.ext.clans.holds[h];
            let (x, fl) = (hold.x, hold.floor);
            if let Some(f) = hold.folk.iter_mut().find(|f| f.kin.id == fid) {
                let at = f.kin.body.center();
                f.away = false;
                f.kin.think("I saw their camp! Wait until I tell them.");
                let line = format!("Thank you! Tell the {} I said so.", d.name);
                f.kin.body.pos = vec2(x as f32 + 0.5, fl as f32);
                f.kin.body.was = f.kin.body.pos;
                self.say(at, line, d.color);
            }
        }
        let mut got = r.reward.clone();
        let big = matches!(r.ask, Ask::Warren(_) | Ask::Beast(_));
        self.ext.clans.done += 1;
        self.gain_trust(c, r.trust);
        if !self.ext.clans.gifted[c] && (big || self.ext.clans.tier(c) >= 2) {
            self.ext.clans.gifted[c] = true;
            got.push((d.treasure, 1));
            self.toast(
                format!("A gift from the {}", d.name),
                format!("{}: {}", item_def(d.treasure).label, item_def(d.treasure).desc),
                [255, 214, 120],
            );
        }
        for (it, n) in &got {
            self.give_player(*it, *n);
        }
        let what =
            got.iter().map(|(i, n)| format!("{n} {}", item_def(*i).label)).collect::<Vec<_>>().join(", ");
        self.toast(format!("{name} is grateful"), format!("The {} give you {what}.", d.name), d.color);
        self.chronicle.push((
            self.day,
            format!("The Kin did a favour for the {} of {name}.", d.name),
            Tone::Home,
        ));
        self.fx_at(Sfx::Welcome, self.player.body.center());
    }

    fn give_player(&mut self, id: ItemId, n: u32) {
        let left = self.player.bag.add(id, n);
        self.fx.push(Fx::Got { id, n: n - left });
        if left > 0 {
            if self.at_stores() {
                self.stores.add(id, left);
            } else {
                let at = self.player.body.center();
                self.drop_item(at, id, left);
            }
        }
    }

    pub(super) fn gain_trust(&mut self, c: usize, amount: i32) {
        let rate = CLANS[c].temper.trust_rate();
        let before = self.ext.clans.tier(c);
        let add = (amount as f32 * rate).round() as i32;
        self.ext.clans.trust[c] = (self.ext.clans.trust[c] + add).clamp(0, 100);
        let after = self.ext.clans.tier(c);
        if after > before {
            let d = &CLANS[c];
            let why = match after {
                1 => "They know your face now, and your prices improve.",
                2 => "Friends: better prices, more wares, and some will work for you.",
                _ => "Allies: their fighters come when the Dimmers do, and some will join the Kin.",
            };
            self.toast(format!("The {} call you {}", d.name, TIERS[after as usize]), why, d.color);
            self.chronicle.push((
                self.day,
                format!("The {} began to call the Kin {}.", d.name, TIERS[after as usize]),
                Tone::Home,
            ));
        }
    }

    // ---- the Dimmers at the Holds --------------------------------------------------------------

    fn hold_raids(&mut self) {
        let me = self.player.body.center();
        for h in 0..self.ext.clans.holds.len() {
            let hold = &self.ext.clans.holds[h];
            let at = vec2(hold.x as f32, hold.floor as f32);
            let (place, c) = (hold.place, hold.clan as usize);
            let near = at.distance(me) < 50.0;
            if let Some(r) = &hold.raid {
                let alive =
                    r.mobs.iter().filter(|id| self.mobs.iter().any(|m| m.id == **id && m.hp > 0.0)).count();
                let left = r.left - 1.0;
                if alive > 0 && left > 0.0 {
                    self.ext.clans.holds[h].raid.as_mut().expect("raid").left = left;
                    continue;
                }
                let ids = r.mobs.clone();
                self.mobs.retain(|m| !ids.contains(&m.id));
                let next = self.day + self.rng.int(4, 8) as u32;
                let hold = &mut self.ext.clans.holds[h];
                hold.raid = None;
                hold.next_raid = next;
                let name = self.world.places[place as usize].name.clone();
                let d = &CLANS[c];
                if alive == 0 && near && self.player.dead <= 0.0 {
                    self.ext.clans.rescues += 1;
                    let wary = if d.temper == Temper::Wary { 2 } else { 1 };
                    self.gain_trust(c, 15 * wary);
                    let who = self.companion_or_me();
                    self.tell(Tale::Rescue, &who, &name, "", 0);
                    let ware = d.wares.iter().find(|w| w.n > 1).map_or(item::ARROW, |w| w.id);
                    let n = (120 / value(ware).max(1)).max(1);
                    self.give_player(ware, n);
                    self.toast(
                        format!("{name} is saved"),
                        format!("The {} will not forget it.", d.name),
                        d.color,
                    );
                } else {
                    for s in &mut hold.stock {
                        s.1 /= 2;
                    }
                }
                continue;
            }
            let met = self.ext.clans.met.contains(&place);
            let time = self.time > 0.2 && self.time < 0.55;
            if !met
                || !near
                || self.day < hold.next_raid
                || !time
                || self.ext.raid.is_some()
                || self.siege.is_some()
            {
                continue;
            }
            let (x, fl) = (hold.x, hold.floor);
            let n = 3 + self.rng.int(0, 2 + self.day.min(12) as i32 / 4);
            let mut mobs = vec![];
            for i in 0..n {
                let kind = if i == 0 && self.day >= 6 {
                    "dimmer_brute"
                } else {
                    ["dimmer", "dimmer_slinger"][i as usize % 2]
                };
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let at = vec2(x as f32 + side * (6.0 + i as f32 * 2.0) + 0.5, fl as f32 - 0.1);
                let m = self.spawn_mob(creature(kind), at, false);
                self.mobs[m].anger = 6.0;
                mobs.push(self.mobs[m].id);
            }
            self.ext.clans.holds[h].raid = Some(HoldRaid { mobs, left: 240.0 });
            let name = self.world.places[place as usize].name.clone();
            self.toast(
                "Dimmers at the Hold!",
                format!("They are robbing {name}. Drive them off."),
                [255, 130, 100],
            );
            self.fx_at(Sfx::Horn, me);
        }
    }

    /// The allied clans answer when the Dimmers march on the Hearth.
    pub(super) fn allies_answer(&mut self) {
        let (hx, hy) = self.world.hearth;
        for c in 0..CLANS.len() {
            if self.ext.clans.tier(c) < 3 {
                continue;
            }
            let d = &CLANS[c];
            let toward = self
                .ext
                .clans
                .holds
                .iter()
                .filter(|h| h.clan as usize == c)
                .map(|h| h.x)
                .min_by_key(|x| (x - hx).abs());
            let side = match toward {
                Some(x) if x < hx => -1,
                Some(_) => 1,
                None => {
                    if self.rng.chance(0.5) {
                        -1
                    } else {
                        1
                    }
                }
            };
            let n = match d.temper {
                Temper::Gentle => 1,
                Temper::Bold => 2 + self.rng.int(0, 2),
                _ => 1 + self.rng.int(0, 2),
            }
            .min(3);
            for i in 0..n {
                let x = hx + side * (36 + i * 2);
                let y = self.world.surface_at(x).min(hy + 1);
                let mut k = self.make_person(c as u8, vec2(x as f32 + 0.5, y as f32));
                k.role = Role::Guard;
                k.gear.jobs = Role::Guard.jobs();
                k.gear.weapon = Some(d.arms);
                k.skills[4] += 3.0;
                k.think(format!("The {} keep their word.", d.name));
                // Straight to the Hearth.
                let from = k.tile();
                let goal = (hx - side * 6, hy);
                let route = super::path::find(&self.world, from, goal, 6000, |p| {
                    (p.0 - goal.0).abs() <= 2
                        && (p.1 - goal.1).abs() <= 3
                        && super::path::stands(&self.world, p.0, p.1, true)
                });
                if let Some(r) = route {
                    k.route = r;
                    k.step = 0;
                    k.task = super::kin::Task::Walk;
                }
                self.ext.clans.helpers.push((k.id, c as u8));
                self.kin.push(k);
            }
            let way = if side < 0 { "west" } else { "east" };
            self.toast(
                format!("The {} answer", d.name),
                format!("{n} of them come running from the {way}."),
                d.color,
            );
        }
    }

    fn helpers_leave(&mut self) {
        let helpers = std::mem::take(&mut self.ext.clans.helpers);
        let mut gone = [false; 5];
        for (id, c) in helpers {
            if let Some(i) = self.kin.iter().position(|k| k.id == id) {
                self.kin.remove(i);
                gone[c as usize] = true;
            }
        }
        for (c, g) in gone.into_iter().enumerate() {
            if g {
                let d = &CLANS[c];
                self.toast(
                    format!("The {} head home", d.name),
                    "Waving, and arguing about who did best.",
                    d.color,
                );
            }
        }
    }

    // ---- market days ---------------------------------------------------------------------------

    fn market_tick(&mut self) {
        if self.ext.clans.market.is_some() {
            if self.time > self.night_start() - 0.04 {
                let m = self.ext.clans.market.take().expect("market");
                if self.ext.clans.talk == Some(m.place) && self.near_market().is_some() {
                    self.ext.clans.talk = None;
                }
                self.toast(
                    "The trader packs up",
                    format!("{} heads home before dark.", m.trader.name),
                    [220, 200, 160],
                );
            }
            return;
        }
        let day = self.ext.clans.next_market;
        if day == 0 || self.day < day || self.time < 0.05 || self.time > 0.4 || self.ext.raid.is_some() {
            return;
        }
        // The friendliest clan comes, if anyone knows us well enough.
        let best = (0..CLANS.len())
            .filter(|c| self.ext.clans.tier(*c) >= 1)
            .filter_map(|c| {
                let h = self
                    .ext
                    .clans
                    .holds
                    .iter()
                    .filter(|h| h.clan as usize == c && self.ext.clans.met.contains(&h.place))
                    .max_by_key(|h| h.stock.len())?;
                Some((self.ext.clans.trust[c], h.place, c))
            })
            .max();
        self.ext.clans.next_market = self.day + 3;
        let Some((_, place, c)) = best else { return };
        let (hx, hy) = self.world.hearth;
        let x = hx + 7;
        let y = self.world.surface_at(x).min(hy + 1);
        let mut trader = self.make_person(c as u8, vec2(x as f32 + 0.5, y as f32));
        trader.think("Fair prices! Fairly fair!");
        let d = &CLANS[c];
        self.toast(
            "Market day",
            format!("{}, a {} trader, has set up by the first campfire.", trader.name, d.one),
            d.color,
        );
        self.ext.clans.market = Some(Market { place, trader });
    }
    fn near_market(&self) -> Option<u32> {
        let m = self.ext.clans.market.as_ref()?;
        (m.trader.body.center().distance(self.player.body.center()) < 10.0).then_some(m.place)
    }

    // ---- talking -------------------------------------------------------------------------------

    /// Who or what of the clans is under the pointer or beside the player: name and Hold.
    /// `near` also counts whoever stands right beside the player, and the Hold's fire.
    fn clan_here(&self, aim: Vec2, near: bool) -> Option<(String, u32)> {
        let me = self.player.body.center();
        let close = |k: &Kin| {
            let c = k.body.center();
            c.distance(aim) < 1.0 && c.distance(me) < 8.0 || near && c.distance(me) < 1.4
        };
        for h in &self.ext.clans.holds {
            if let Some(f) = h.folk.iter().find(|f| close(&f.kin)) {
                return Some((format!("Talk to {}", f.kin.name), h.place));
            }
        }
        if let Some(m) = &self.ext.clans.market
            && close(&m.trader)
        {
            return Some((format!("Trade with {}", m.trader.name), m.place));
        }
        let (px, py) = self.player.body.tile();
        for h in self.ext.clans.holds.iter().filter(|_| near) {
            if (px - h.x).abs() <= 3
                && (py - h.floor).abs() <= 3
                && self.world.get(h.x, h.floor - 1) == tile::CAMPFIRE
            {
                return Some((format!("Sit with the {}", CLANS[h.clan as usize].name), h.place));
            }
        }
        None
    }
    /// What pressing E would do here, for the HUD.
    pub fn clan_hint(&self, aim: Vec2) -> Option<String> {
        self.clan_here(aim, true).map(|c| c.0)
    }
    /// Opens a Hold's panel if somebody of the clans is here. Called by `interact`.
    pub(super) fn clan_talk(&mut self, aim: Vec2, by_key: bool) -> bool {
        let Some((_, place)) = self.clan_here(aim, by_key) else { return false };
        if !self.ext.clans.met.contains(&place) {
            self.world.places[place as usize].found = true;
            self.meet_hold(place as usize);
        }
        self.ext.clans.talk = Some(place);
        self.fx.push(Fx::Open(Panel::Clan));
        true
    }
    /// Close enough to trade, hire and hand things over.
    pub fn clan_reach(&self, place: u32) -> bool {
        let Some(h) = self.ext.clans.hold(place) else { return false };
        let at = vec2(h.x as f32, h.floor as f32);
        at.distance(self.player.body.pos) < 34.0 || self.near_market() == Some(place)
    }

    /// What a clan asks for one of something.
    pub fn ask_price(&self, c: usize, id: ItemId) -> u32 {
        let d = &CLANS[c];
        let t = f32::from(self.ext.clans.tier(c));
        let mut k = 1.6 - 0.15 * t;
        if d.temper == Temper::Merry {
            k -= 0.12;
        }
        if d.temper == Temper::Wary && t == 0.0 {
            k += 0.3;
        }
        ((value(id) as f32 * k).ceil() as u32).max(1)
    }
    /// What a clan pays for one of something; 0 when they will not take it.
    pub fn bid_price(&self, c: usize, id: ItemId) -> u32 {
        let d = &CLANS[c];
        if d.dislikes.contains(&id) {
            return 0;
        }
        let t = f32::from(self.ext.clans.tier(c));
        let mut k = 0.5 + 0.05 * t;
        if d.wares.iter().any(|w| w.id == id) {
            k = 0.3;
        } else if d.likes.contains(&id) {
            k *= if d.temper == Temper::Proud { 1.65 } else { 1.5 };
        }
        let bid = (value(id) as f32 * k).floor() as u32;
        bid.min(self.ask_price(c, id).saturating_sub(1))
    }
    /// How many of something the player can hand over here.
    pub fn clan_have(&self, id: ItemId) -> u32 {
        let stores = if self.at_stores() { self.stores.get(id) } else { 0 };
        self.player.bag.count(id) + stores
    }
    fn clan_take(&mut self, id: ItemId, n: u32) -> u32 {
        let got = self.player.bag.take(id, n);
        if got < n && self.at_stores() { got + self.stores.take(id, n - got) } else { got }
    }

    pub(super) fn clan_command(&mut self, place: u32, what: ClanCmd) {
        let at = self.player.body.center();
        let Some(h) = self.ext.clans.hold_ix(place) else { return };
        let c = self.ext.clans.holds[h].clan as usize;
        if !self.clan_reach(place) {
            self.fx_at(Sfx::Deny, at);
            return;
        }
        let t = self.ext.clans.tier(c);
        match what {
            ClanCmd::Buy(id, n) => {
                let Some(ware) = CLANS[c].wares.iter().find(|w| w.id == id) else { return };
                let price = self.ask_price(c, id);
                let stock = self.ext.clans.holds[h].stock.iter().find(|s| s.0 == id).map_or(0, |s| s.1);
                let n = n.min(stock).min(self.ext.clans.tally[c].max(0) as u32 / price);
                if ware.tier > t || n == 0 {
                    self.fx_at(Sfx::Deny, at);
                    return;
                }
                self.ext.clans.tally[c] -= (price * n) as i32;
                if let Some(s) = self.ext.clans.holds[h].stock.iter_mut().find(|s| s.0 == id) {
                    s.1 -= n;
                }
                self.give_player(id, n);
                self.traded(c, price * n);
                self.fx_at(Sfx::Chest, at);
            }
            ClanCmd::Sell(id, n) => {
                let price = self.bid_price(c, id);
                let budget = self.ext.clans.holds[h].budget;
                let n = n.min(self.clan_have(id)).min(budget / price.max(1));
                if price == 0 || n == 0 {
                    self.fx_at(Sfx::Deny, at);
                    return;
                }
                let n = self.clan_take(id, n);
                self.ext.clans.holds[h].budget -= price * n;
                self.ext.clans.tally[c] += (price * n) as i32;
                let liked = if CLANS[c].likes.contains(&id) { 2 } else { 1 };
                self.traded(c, price * n * liked);
                self.fx_at(Sfx::Pickup, at);
            }
            ClanCmd::Take(id) => {
                let busy = self.ext.clans.requests.iter().filter(|r| r.taken).count() >= MAX_TAKEN;
                let Some(i) = self.ext.clans.requests.iter().position(|r| r.id == id && r.place == place)
                else {
                    return;
                };
                let ask = match self.ext.clans.requests[i].ask {
                    Ask::Beast(_) => Ask::Beast(self.ext.nature.giants),
                    Ask::Escort(_) => {
                        let hold = &mut self.ext.clans.holds[h];
                        let Some(f) = hold.folk.iter_mut().find(|f| !f.away && !f.kin.asleep) else {
                            self.fx_at(Sfx::Deny, at);
                            return;
                        };
                        f.away = true;
                        f.kin.think("Lead on! I have packed a sandwich.");
                        Ask::Escort(f.kin.id)
                    }
                    a => a,
                };
                if busy || self.ext.clans.requests[i].taken {
                    self.fx_at(Sfx::Deny, at);
                    return;
                }
                let r = &mut self.ext.clans.requests[i];
                r.ask = ask;
                r.taken = true;
                self.fx_at(Sfx::Craft, at);
            }
            ClanCmd::Hand(id) => {
                let Some(r) = self.ext.clans.requests.iter().find(|r| r.id == id && r.place == place) else {
                    return;
                };
                let Ask::Bring(it, n) = r.ask else { return };
                if self.clan_have(it) < n {
                    self.fx_at(Sfx::Deny, at);
                    return;
                }
                self.clan_take(it, n);
                self.complete(id);
            }
            ClanCmd::Hire(fid) => self.hire(h, fid),
        }
    }

    fn traded(&mut self, c: usize, v: u32) {
        let cl = &mut self.ext.clans;
        cl.traded[c] += v;
        let mut gain = 0;
        while cl.traded[c] >= TRADE_STEP {
            cl.traded[c] -= TRADE_STEP;
            if cl.trust[c] + gain < TRADE_CAP {
                gain += 1;
            }
        }
        if gain > 0 {
            self.gain_trust(c, gain);
        }
    }

    /// What it takes to hire from a clan now, or why not.
    pub fn hire_terms(&self, c: usize) -> Result<(u32, Option<u32>), &'static str> {
        match self.ext.clans.tier(c) {
            0 | 1 => Err("They only work for friends."),
            2 => Ok((if CLANS[c].temper == Temper::Merry { 30 } else { 45 }, Some(HIRE_DAYS))),
            _ if self.kin.len() >= super::renown::data().kin_most => {
                Err("The colony is as big as it can be.")
            }
            _ if self.kin.len() >= self.kin_cap() => Err("No room in the colony: earn more renown first."),
            _ => Ok((0, None)),
        }
    }

    fn hire(&mut self, h: usize, fid: u32) {
        let at = self.player.body.center();
        let (c, place) = (self.ext.clans.holds[h].clan as usize, self.ext.clans.holds[h].place);
        let Ok((cost, days)) = self.hire_terms(c) else {
            self.fx_at(Sfx::Deny, at);
            return;
        };
        let pos = self.ext.clans.holds[h].folk.iter().position(|f| f.kin.id == fid && !f.away);
        let Some(i) = pos.filter(|_| self.ext.clans.tally[c] >= cost as i32) else {
            self.fx_at(Sfx::Deny, at);
            return;
        };
        self.ext.clans.tally[c] -= cost as i32;
        let mut k = self.ext.clans.holds[h].folk.remove(i).kin;
        let d = &CLANS[c];
        let hold = self.world.places[place as usize].name.clone();
        let followers = self.kin.iter().filter(|k| k.follow).count();
        k.reset_task();
        k.route.clear();
        k.bed = None;
        k.joined = self.day;
        k.role = d.role;
        k.gear.jobs = d.role.jobs();
        if d.role == Role::Guard {
            k.gear.weapon = Some(d.arms);
        }
        k.follow = followers < 3;
        if !k.follow {
            let (hx, hy) = self.world.hearth;
            k.body.pos = vec2(hx as f32 + 2.5, hy as f32 + 1.0);
        }
        k.body.was = k.body.pos;
        let why = format!("Left {hold} to live with the Kin.");
        k.remember(self.day, why);
        k.think(if days.is_some() {
            "A few days' work. Where do I dig?"
        } else {
            "Home is where the good rooms are."
        });
        let until = days.map(|n| self.day + n - 1);
        self.ext.clans.hired.push(Hired { kin: k.id, place, clan: c as u8, until });
        let name = k.name.clone();
        self.kin.push(k);
        let (title, body) = match days {
            Some(n) => {
                (format!("{name} will work for you"), format!("For {n} days, as a {}.", d.role.label()))
            }
            None => (format!("{name} joins the Kin"), format!("For good. The {} wave them off.", d.name)),
        };
        self.toast(title, body, d.color);
        if days.is_none() {
            self.tell(Tale::Newcomer, &name, "", "", 0);
        }
        self.fx_at(Sfx::Welcome, at);
    }
}

/// Fills a Hold's shelves and purse for the day.
fn restock(h: &mut Hold, t: u8) {
    for w in CLANS[h.clan as usize].wares {
        match h.stock.iter_mut().find(|s| s.0 == w.id) {
            Some(s) => s.1 = s.1.max(w.n),
            None => h.stock.push((w.id, w.n)),
        }
    }
    h.budget = 300 + 150 * u32::from(t);
}

/// A short stroll towards `goal` along the ground, hopping small steps.
fn walk(world: &super::world::World, k: &mut Kin, goal: f32, speed: f32) {
    let dx = goal - k.body.pos.x;
    let want = if dx.abs() > 0.35 { dx.signum() } else { 0.0 };
    k.body.vel.x += (want * speed - k.body.vel.x) * 0.2;
    if want != 0.0 {
        k.facing = want as i8;
        if k.route.is_empty() {
            k.route.push(k.tile());
        }
        k.step = 0;
    } else if k.body.vel.x.abs() < 0.3 {
        k.route.clear();
    }
    if k.body.ground && k.body.wall != 0 && want != 0.0 {
        k.body.vel.y = -13.0;
    }
    k.body.vel.y = (k.body.vel.y + GRAVITY * DT).min(24.0);
    k.body.step(world, Move { step_up: true, ..Default::default() });
    k.walk += k.body.vel.x.abs() * DT * 0.8;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::player::Input;

    fn run(g: &mut Game, secs: f32) {
        for _ in 0..(secs / DT) as usize {
            g.step(&Input::default());
            g.fx.clear();
        }
    }
    /// A world with the player standing in a Hold, met. Returns its place index.
    fn at_hold(seed: u64) -> (Game, u32) {
        let mut g = Game::new(seed);
        g.time = 0.25;
        let hx = g.world.hearth.0;
        for d in [400, -400, 800, -800] {
            if g.world.places.iter().any(|p| p.kind == PlaceKind::Hold) {
                break;
            }
            g.command(crate::sim::game::Cmd::Travel(hx + d, 20));
        }
        let i =
            g.world.places.iter().position(|p| p.kind == PlaceKind::Hold).expect("a Hold within two regions");
        let (x, y) = (g.world.places[i].x, g.world.places[i].y);
        g.command(crate::sim::game::Cmd::Travel(x + 3, y));
        run(&mut g, 2.0);
        (g, i as u32)
    }
    fn clan(g: &Game, place: u32) -> usize {
        g.ext.clans.hold(place).unwrap().clan as usize
    }
    fn worth(g: &Game, c: usize) -> i64 {
        let bag: u32 = g.player.bag.0.iter().flatten().map(|s| value(s.id) * s.n).sum();
        i64::from(bag) + i64::from(g.ext.clans.tally[c])
    }

    #[test]
    fn meeting_a_hold_and_its_folk_live_there() {
        let (mut g, place) = at_hold(5);
        assert!(g.ext.clans.met.contains(&place), "met on arrival");
        let h = g.ext.clans.hold(place).unwrap();
        assert!((3..=6).contains(&h.folk.len()), "{} folk", h.folk.len());
        assert_eq!(
            h.clan,
            clan_at(g.world.seed, g.world.places[place as usize].x, g.world.places[place as usize].y)
        );
        let before: Vec<Vec2> = h.folk.iter().map(|f| f.kin.body.pos).collect();
        run(&mut g, 12.0);
        let h = g.ext.clans.hold(place).unwrap();
        let moved = h.folk.iter().zip(&before).filter(|(f, b)| f.kin.body.pos.distance(**b) > 1.0).count();
        assert!(moved >= 1, "the Folk walk about");
        assert!(h.folk.iter().all(|f| (f.kin.body.pos.x - h.x as f32).abs() < 30.0), "and stay home");
        // At night they go to bed.
        g.time = 0.8;
        run(&mut g, 25.0);
        let h = g.ext.clans.hold(place).unwrap();
        assert!(h.folk.iter().filter(|f| f.kin.asleep).count() >= h.folk.len() - 1, "asleep at night");
        // E by the fire opens their panel.
        g.fx.clear();
        let fire = vec2(h.x as f32 + 0.5, h.floor as f32);
        g.player.teleport(fire + vec2(1.0, 0.0));
        assert!(g.clan_talk(fire, true));
        assert_eq!(g.ext.clans.talk, Some(place));
        assert!(g.fx.iter().any(|f| matches!(f, Fx::Open(Panel::Clan))));
    }

    #[test]
    fn trade_round_trip_conserves_value() {
        // Nobody ever pays more for something than they would sell it for.
        for c in 0..CLANS.len() {
            let mut g = Game::new(1);
            for trust in [0, 20, 50, 90] {
                g.ext.clans.trust[c] = trust;
                for id in 0..db().items.len() as ItemId {
                    let (bid, ask) = (g.bid_price(c, id), g.ask_price(c, id));
                    assert!(bid < ask, "{} {}: bid {bid} ask {ask}", CLANS[c].name, item_def(id).name);
                    assert!(bid <= value(id) * 2, "{}", item_def(id).name);
                }
            }
        }
        let (mut g, place) = at_hold(5);
        let c = clan(&g, place);
        let d = &CLANS[c];
        let goods = d.likes[0];
        g.player.bag.add(goods, 40);
        let start = worth(&g, c);
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Sell(goods, 40)));
        let tally = g.ext.clans.tally[c];
        assert!(tally > 0, "sold for something");
        assert!(worth(&g, c) <= start);
        // Spend it all on their cheapest ware, then sell that back.
        let ware = d.wares.iter().filter(|w| w.tier == 0).min_by_key(|w| g.ask_price(c, w.id)).unwrap();
        let (had, price) = (g.player.bag.count(ware.id), g.ask_price(c, ware.id));
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Buy(ware.id, 999)));
        let bought = g.player.bag.count(ware.id) - had;
        assert!(bought > 0, "bought {}", item_def(ware.id).name);
        assert_eq!(g.ext.clans.tally[c], tally - (bought * price) as i32);
        assert!(worth(&g, c) <= start);
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Sell(ware.id, bought)));
        assert!(worth(&g, c) <= start, "no value from nothing");
        assert!(g.ext.clans.tally[c] < tally, "selling it back loses on the deal");
        // Disliked things are refused outright.
        let bad = d.dislikes[0];
        g.player.bag.add(bad, 1);
        let held = g.player.bag.count(bad);
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Sell(bad, 1)));
        assert_eq!(g.player.bag.count(bad), held);
    }

    #[test]
    fn trust_rises_after_a_request() {
        let (mut g, place) = at_hold(5);
        let c = clan(&g, place);
        let before = g.ext.clans.trust[c];
        let id = g.id();
        let (it, n) = CLANS[c].wants[0];
        let reward = CLANS[c].wares[0].id;
        g.ext.clans.requests.push(Request {
            id,
            place,
            ask: Ask::Bring(it, n),
            reward: vec![(reward, 3)],
            trust: 10,
            taken: false,
        });
        // Not enough yet: nothing happens.
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Hand(id)));
        assert_eq!(g.ext.clans.trust[c], before);
        let had = g.player.bag.count(reward);
        let own = g.player.bag.count(it);
        g.player.bag.add(it, n - own.min(n));
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Hand(id)));
        assert!(g.ext.clans.trust[c] > before, "trust {} -> {}", before, g.ext.clans.trust[c]);
        assert_eq!(g.player.bag.count(it), own.saturating_sub(n), "handed over");
        assert!(g.player.bag.count(reward) >= had + 3, "rewarded");
        assert!(g.ext.clans.requests.iter().all(|r| r.id != id));
        assert_eq!(g.ext.clans.done, 1);
        // Every Hold always has favours to ask.
        assert!(g.ext.clans.requests.iter().any(|r| r.place == place));
        // A beast request finishes when any great beast falls.
        let id = g.id();
        g.ext.clans.requests.push(Request {
            id,
            place,
            ask: Ask::Beast(0),
            reward: vec![],
            trust: 28,
            taken: false,
        });
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Take(id)));
        let mid = g.ext.clans.trust[c];
        g.ext.nature.giants += 1;
        run(&mut g, 1.1);
        assert!(g.ext.clans.trust[c] > mid);
        assert!(g.ext.clans.gifted[c], "a great favour earns the clan's treasure");
    }

    #[test]
    fn allies_arrive_in_a_raid_and_go_home_after() {
        let mut g = Game::new(3);
        let n = g.kin.len();
        g.begin_raid();
        assert_eq!(g.kin.len(), n, "nobody comes for strangers");
        g.ext.raid = None;
        g.mobs.clear();
        g.ext.clans.trust[3] = 80;
        assert_eq!(g.ext.clans.allies(), 1);
        g.begin_raid();
        let helpers = g.kin.len() - n;
        assert!((1..=3).contains(&helpers), "{helpers} Larks");
        let lark = g.kin.last().unwrap();
        assert_eq!(lark.role, Role::Guard);
        assert_eq!(lark.gear.weapon, Some(item::BOW_LARK));
        assert_eq!(g.ext.clans.clan_of_kin(lark.id), Some(3));
        // They walk in towards the Hearth.
        let (hx, _) = g.world.hearth;
        let d0 = (lark.body.pos.x - hx as f32).abs();
        let id = lark.id;
        for _ in 0..8 {
            // Keep the raiders standing far off, so the raid lasts.
            for m in g.mobs.iter_mut().filter(|m| m.raider) {
                m.hp = 1000.0;
                m.body.pos.x = hx as f32 + 150.0;
            }
            run(&mut g, 1.0);
        }
        let lark = g.kin.iter().find(|k| k.id == id).expect("still here");
        assert!((lark.body.pos.x - hx as f32).abs() < d0 - 5.0, "walking in");
        // When the raid is over they leave.
        for m in &mut g.mobs {
            m.hp = 0.0;
        }
        run(&mut g, 2.0);
        assert!(g.ext.raid.is_none());
        assert_eq!(g.kin.len(), n, "gone home");
    }

    #[test]
    fn hiring_for_days_and_for_good() {
        let (mut g, place) = at_hold(5);
        let c = clan(&g, place);
        let n = g.kin.len();
        let fid = g.ext.clans.hold(place).unwrap().folk[0].kin.id;
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Hire(fid)));
        assert_eq!(g.kin.len(), n, "strangers do not work for you");
        g.ext.clans.trust[c] = 45;
        g.ext.clans.tally[c] = 100;
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Hire(fid)));
        assert_eq!(g.kin.len(), n + 1);
        assert!(g.ext.clans.tally[c] < 100, "paid");
        assert_eq!(g.ext.clans.clan_of_kin(fid), Some(c as u8));
        assert!(g.ext.clans.hold(place).unwrap().folk.iter().all(|f| f.kin.id != fid));
        // After their days they go home.
        g.time = 0.99;
        for _ in 1..HIRE_DAYS {
            g.day += 1;
            run(&mut g, 0.1);
        }
        assert_eq!(g.kin.len(), n + 1, "still working on the last day");
        g.day += 1;
        run(&mut g, 0.1);
        assert_eq!(g.kin.len(), n, "home again");
        assert!(g.ext.clans.hold(place).unwrap().folk.iter().any(|f| f.kin.id == fid));
        // Allies come for good.
        g.ext.clans.trust[c] = 90;
        let fid = g.ext.clans.hold(place).unwrap().folk[1].kin.id;
        let player = g.player.body.pos;
        g.player.teleport(vec2(g.ext.clans.hold(place).unwrap().x as f32, player.y));
        g.command(crate::sim::game::Cmd::Clan(place, ClanCmd::Hire(fid)));
        assert_eq!(g.kin.len(), n + 1);
        assert_eq!(g.ext.clans.hired.last().unwrap().until, None);
        g.day += 10;
        run(&mut g, 0.1);
        assert!(g.kin.iter().any(|k| k.id == fid), "stays");
    }

    #[test]
    fn clans_are_deterministic_and_saved() {
        let play = || {
            let (mut g, place) = at_hold(9);
            g.ext.clans.trust[clan(&g, place)] = 50;
            run(&mut g, 20.0);
            g
        };
        let (a, b) = (play(), play());
        let ea = postcard::to_stdvec(&a.ext.clans).unwrap();
        assert_eq!(ea, postcard::to_stdvec(&b.ext.clans).unwrap());
        assert!(!a.ext.clans.holds.is_empty());
        let again = crate::sim::save::decode(&crate::sim::save::encode(&a)).unwrap();
        assert_eq!(ea, postcard::to_stdvec(&again.ext.clans).unwrap());
    }

    #[test]
    fn a_hold_raided_and_saved() {
        let (mut g, place) = at_hold(5);
        let c = clan(&g, place);
        let h = g.ext.clans.holds.iter().position(|h| h.place == place).unwrap();
        g.ext.clans.holds[h].next_raid = g.day;
        g.time = 0.3;
        run(&mut g, 1.1);
        let ids = g.ext.clans.holds[h].raid.as_ref().expect("raided").mobs.clone();
        assert!(ids.len() >= 3);
        let before = g.ext.clans.trust[c];
        for m in g.mobs.iter_mut().filter(|m| ids.contains(&m.id)) {
            m.hp = 0.0;
        }
        run(&mut g, 1.1);
        assert!(g.ext.clans.holds[h].raid.is_none());
        assert!(g.ext.clans.trust[c] > before);
        assert_eq!(g.ext.clans.rescues, 1);
    }
}
