//! What a Kin never does on its own. Each rule is one check, so it can be read, tested and shown
//! as the reason on the Kin panel. A player's order (a dig mark, a station order) lifts the rules
//! that guard the player's own things. It never lifts the ones that guard lives.
use super::db::{ItemId, Needs, TileId, db, item, tile, tile_def};
use super::game::Game;
use super::kin::Mark;
use super::path::{self, P};
use glam::Vec2;
use serde::Deserialize;
use std::sync::OnceLock;

/// Fibre in a coat stuffed with grass, the most any warm thing takes.
const ONE_COAT: u32 = 14;

/// Why a Kin left something alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Never {
    /// A player stands on it or right over it.
    UnderPlayer,
    /// A player is striking it.
    Striking,
    /// Something people made: walls, doors, furniture, ladders, platforms, torches.
    Built,
    /// A block a player put there.
    Placed,
    /// The floor under something people made, which would fall.
    Holds,
    /// Planned for building, or holding up a plan.
    Planned,
    Lava,
    Water,
    /// It would open into a dark cave.
    Dark,
    /// A tree a player planted.
    Planted,
    /// The floor over a drop that hurts.
    Drop,
}

impl Never {
    pub fn why(self) -> &'static str {
        match self {
            Never::UnderPlayer => "someone is standing there",
            Never::Striking => "a player is working that block",
            Never::Built => "somebody built that",
            Never::Placed => "a player put that block there",
            Never::Holds => "it holds something up",
            Never::Planned => "that spot is planned for building",
            Never::Lava => "lava behind it",
            Never::Water => "water behind it",
            Never::Dark => "it opens into a dark cave",
            Never::Planted => "a player planted that tree",
            Never::Drop => "it is the floor over a long drop",
        }
    }
}

/// Tuning for the Kin, from assets/data/kin.ron.
#[derive(Deserialize)]
struct RawKinData {
    stock: Vec<(String, u32)>,
    crew: f32,
    plenty: u32,
    larder: super::stock::Larder,
    winter: super::ready::Winter,
    keep: Vec<(String, u32)>,
    margin: f32,
    brave: f32,
    timid: f32,
    boss_group: usize,
    help_range: i32,
    helpers: usize,
}
/// One line of the usual stock.
pub struct Line {
    pub item: ItemId,
    pub n: u32,
    /// The pick it takes to win it, for an ore.
    pub tier: u8,
}
pub struct KinData {
    pub stock: Vec<Line>,
    /// People the stock is meant for, and how many times as much free hands gather.
    pub crew: f32,
    pub plenty: u32,
    pub larder: super::stock::Larder,
    pub winter: super::ready::Winter,
    /// Floor per item, indexed by item id.
    keep: Vec<u32>,
    pub margin: f32,
    pub brave: f32,
    pub timid: f32,
    pub boss_group: usize,
    pub help_range: i32,
    pub helpers: usize,
}
impl KinData {
    /// What Kin never spend of an item on their own work.
    pub fn keep(&self, it: ItemId) -> u32 {
        // What only a server of a later version has is nothing to keep back.
        self.keep.get(it as usize).copied().unwrap_or(0)
    }
}
pub fn kin_data() -> &'static KinData {
    static K: OnceLock<KinData> = OnceLock::new();
    K.get_or_init(|| {
        let raw: RawKinData = ron::from_str(include_str!("../../assets/data/kin.ron"))
            .unwrap_or_else(|e| panic!("kin.ron: {e}"));
        let find = super::db::find_item;
        let line = |item: ItemId, n: u32| {
            let ore = db().tiles.iter().find(|t| t.ore && t.item == Some(item));
            Line { item, n, tier: ore.map_or(0, |t| t.tier) }
        };
        let mut keep = vec![0; item::NAMES.len()];
        for (n, k) in &raw.keep {
            keep[find(n) as usize] = *k;
        }
        KinData {
            stock: raw.stock.iter().map(|(n, k)| line(find(n), *k)).collect(),
            crew: raw.crew,
            plenty: raw.plenty,
            larder: raw.larder,
            winter: raw.winter,
            keep,
            margin: raw.margin,
            brave: raw.brave,
            timid: raw.timid,
            boss_group: raw.boss_group,
            help_range: raw.help_range,
            helpers: raw.helpers,
        }
    })
}

/// Made by people: some recipe puts out what it drops.
pub fn made(t: TileId) -> bool {
    tile_def(t).item.is_some_and(|it| db().recipes.iter().any(|r| r.out == it))
}
/// Ground as the mountain made it: earth, stone and ore. Nothing else is dug unasked.
pub fn wild(t: TileId) -> bool {
    let d = tile_def(t);
    d.item.is_some() && d.hard >= 0.0 && !made(t) && (d.ore || d.solid && d.needs == Needs::Nothing)
}

impl Game {
    /// Where every player stands: the Lantern bearer and anyone who joined.
    pub fn players(&self) -> Vec<Vec2> {
        let mut v = Vec::with_capacity(1 + self.ext.guests.len());
        if self.player.dead <= 0.0 {
            v.push(self.player.body.center());
        }
        v.extend(
            self.ext
                .guests
                .iter()
                .filter(|g| g.me.is_some() && g.player.dead <= 0.0)
                .map(|g| g.player.body.center()),
        );
        v
    }

    /// May a Kin dig this block, standing at `from`? `ordered` when a player marked it.
    pub fn may_dig(&self, p: P, from: Option<P>, ordered: bool) -> Result<(), Never> {
        let w = &self.world;
        let t = w.get(p.0, p.1);
        // Lives first: these hold even for a marked block.
        for at in self.players() {
            let (x, y) = (at.x.floor() as i32, at.y.floor() as i32);
            if x == p.0 && (1..=3).contains(&(p.1 - y)) || (x, y) == p {
                return Err(Never::UnderPlayer);
            }
        }
        if self.ext.brain.striking(p, self.tick) {
            return Err(Never::Striking);
        }
        let side = [(1, 0), (-1, 0), (0, 1), (0, -1)];
        if side.iter().any(|(a, b)| path::lava(w, p.0 + a, p.1 + b)) {
            return Err(Never::Lava);
        }
        if from.is_some_and(|f| f == (p.0, p.1 - 1))
            && !w.solid(p.0, p.1 + 1)
            && w.liquid(p.0, p.1 + 1).0 < 50
        {
            return Err(Never::Drop);
        }
        let plan = |q: P| matches!(self.marks.get(&q).map(|m| m.mark), Some(Mark::Build(_)));
        if plan(p) || plan((p.0, p.1 - 1)) {
            return Err(Never::Planned);
        }
        if ordered {
            return Ok(());
        }
        // Branches only where the Kin are clearing ground for a room.
        let trim = t == tile::LEAVES && self.own_plan(p);
        if !wild(t) && !trim && !matches!(t, tile::TALLGRASS | tile::ROOTS | tile::STUMP) {
            return Err(Never::Built);
        }
        if self.ext.placed.contains(&p) {
            return Err(Never::Placed);
        }
        // A workbench, bed, door or torch on top falls when its floor goes.
        let up = w.get(p.0, p.1 - 1);
        let hung = up == tile::TORCH && w.wall(p.0, p.1 - 1) != 0;
        if up != tile::AIR && made(up) && !hung && !trim {
            return Err(Never::Holds);
        }
        // A forge or a bench stands on three tiles, not on one.
        if [-1, 1].iter().any(|s| tile_def(w.get(p.0 + s, p.1 - 1)).wide) {
            return Err(Never::Holds);
        }
        // Nor the rock a room is cut from: its floor, walls and roof.
        let mind = &self.ext.mind;
        let shell = tile_def(t).solid && !self.own_plan(p);
        if shell
            && (self.ext.rooms.list.iter().any(|r| r.shell(p))
                || mind.site.as_ref().is_some_and(|s| s.covers(p)))
        {
            return Err(Never::Holds);
        }
        if side.iter().any(|(a, b)| w.liquid(p.0 + a, p.1 + b).0 > 0) {
            return Err(Never::Water);
        }
        let dark = |q: P| {
            Some(q) != from && path::open(w, q.0, q.1) && q.1 > w.surface_at(q.0) + 2 && !self.lit(q.0, q.1)
        };
        if side.iter().any(|(a, b)| dark((p.0 + a, p.1 + b))) {
            return Err(Never::Dark);
        }
        Ok(())
    }

    /// May a Kin fell this tree (any trunk tile of it)?
    pub fn may_chop(&self, p: P, ordered: bool) -> Result<(), Never> {
        if self.ext.brain.striking(p, self.tick) {
            return Err(Never::Striking);
        }
        let base = (0..40).map(|d| p.1 + d).take_while(|y| self.world.get(p.0, *y) == tile::TRUNK).last();
        let base = (p.0, base.unwrap_or(p.1));
        if !ordered && self.ext.planted.contains(&base) {
            return Err(Never::Planted);
        }
        Ok(())
    }

    /// Can the Kin's own work take `times` of these from the Stores, leaving the player's floor?
    pub fn may_spend(&self, needs: &[(ItemId, u32)], times: u32) -> bool {
        let k = kin_data();
        needs.iter().all(|(it, n)| self.stores.get(*it) >= n * times + k.keep(*it) + self.ordered(*it))
    }

    /// What stays in the Stores when the Kin make recipe `r` for themselves. Something warm for a person who has
    /// none goes before the player's floor, and before the next warm thing is sewn nothing else but a tool takes
    /// the fibre for it.
    pub(super) fn floor_for(&self, r: usize, it: ItemId) -> u32 {
        let out = db().recipes[r].out;
        if super::feel::CLOTHES[..2].contains(&out) {
            return self.ordered(it);
        }
        // The first tool of its kind comes before any coat. Another as good as one they have does not.
        let first = || {
            let tool = super::db::item_def(out).kind.tool();
            tool.is_some_and(|t| self.best_owned(t.0).is_none_or(|have| have < t.2))
        };
        let sew = it == item::FIBER && !first();
        let sew = if sew { self.to_sew().min(ONE_COAT) } else { 0 };
        kin_data().keep(it) + self.ordered(it) + sew
    }
    /// Can the Kin make recipe `r` for themselves from what the Stores can spare?
    pub(super) fn may_make(&self, r: usize) -> bool {
        db().recipes[r].needs.iter().all(|(it, n)| self.stores.get(*it) >= n + self.floor_for(r, *it))
    }

    /// How much of an item the player's station orders will take.
    pub fn ordered(&self, it: ItemId) -> u32 {
        self.ext
            .work
            .iter()
            .map(|(r, left)| {
                let r = &db().recipes[*r as usize];
                r.needs.iter().filter(|(i, _)| *i == it).map(|(_, n)| n * left).sum::<u32>()
            })
            .sum()
    }

    /// Remembers a block or sapling a player put down, so no Kin takes it unasked.
    pub(super) fn note_placed(&mut self, id: ItemId, x: i32, y: i32) {
        let Some(t) = super::db::item_def(id).tile else { return };
        if t == tile::SAPLING {
            self.ext.planted.insert((x, y));
        } else if wild(t) {
            self.ext.placed.insert((x, y));
        }
    }

    /// Forgets placed blocks and planted trees that are gone.
    pub(super) fn forget_placed(&mut self) {
        let w = &self.world;
        self.ext.placed.retain(|p| wild(w.get(p.0, p.1)));
        self.ext.planted.retain(|p| matches!(w.get(p.0, p.1), tile::SAPLING | tile::TRUNK));
    }
}
