//! What depth and distance change for whoever goes there: how hard creatures are, what the ground
//! gives, tempered gear, and the old works and vaults that can be used.
use super::body::DT;
use super::db::{CreatureDef, ItemId, ItemKind, Tool, creature, db, item, item_def, tile, tile_def};
use super::game::{Fx, Game, Sfx, tile_center};
use super::mobs::Mob;
use super::rng::hash2;
use super::strata::{SEALS, bounty, dmg_at, hardness, hp_at};
use super::world::{Place, PlaceKind, World};
use glam::{Vec2, vec2};

/// What each temper adds, as a share of the item's own strength.
pub const TEMPER: f32 = 0.10;
/// The first tier of tool whose maker can temper at all: harkstone needs an emberglass pick.
const DEEP_TIER: u8 = 5;

/// Harkstone for the next temper of something already tempered `t` times.
pub fn temper_cost(t: u32) -> u32 {
    4 + t
}
/// Can this be tempered at all?
pub fn tempers(id: ItemId) -> bool {
    let k = &item_def(id).kind;
    k.tool().is_some()
        || matches!(
            k,
            ItemKind::Blade { .. } | ItemKind::Bow { .. } | ItemKind::Horn { .. } | ItemKind::Garb(_)
        )
}

impl World {
    /// Seconds a tile takes with the right tool of power 1. Rock in the Below is harder with
    /// every stratum, and soft rock down there has been pressed.
    #[inline]
    pub fn hard(&self, x: i32, y: i32, t: u8) -> f32 {
        let d = tile_def(t);
        if y < self.below() || d.hard < 0.0 || !d.solid {
            return d.hard;
        }
        let _ = x;
        let own = if d.tool == Tool::Pick { 5.0 + d.hard * 0.65 } else { d.hard };
        own * hardness(self.level(y))
    }
    /// Full health of a creature met at a spot.
    pub fn hp_of(&self, d: &CreatureDef, at: Vec2) -> f32 {
        let n = self.level(at.y as i32);
        if n > 0 || d.dmg <= 0.0 || d.boss {
            hp_at(d, n)
        } else {
            d.hp * (1.0 + 0.12 * self.far(at.x as i32) as f32)
        }
    }
    /// Harm of a blow that is worth `dmg` in the data, at a spot.
    pub fn dmg_of(&self, d: &CreatureDef, dmg: f32, at: Vec2) -> f32 {
        let n = self.level(at.y as i32);
        if n > 0 { dmg_at(d, dmg, n) } else { dmg * (1.0 + 0.06 * self.far(at.x as i32) as f32) }
    }
    /// How much more the ground and its chests give at a spot than in the layers near home.
    pub fn plenty(&self, x: i32, y: i32) -> f32 {
        let n = self.level(y);
        if n > 0 { bounty(n) } else { 1.0 + 0.06 * self.far(x) as f32 }
    }
    /// Is a hot vent blowing right now? Each keeps its own time.
    pub fn blowing(&self, x: i32, y: i32, tick: u64) -> bool {
        (tick + u64::from(hash2(x, y) % 280)) % 280 < 70
    }
}

impl Game {
    /// Full health of a creature where it is now, counting a gate Warden's traits.
    pub fn mob_max(&self, m: &Mob) -> f32 {
        let own = self.world.hp_of(m.def(), m.body.pos);
        self.gate_warden_of(m).map_or(own, |w| own * w.of(|t| t.hp)).max(1.0)
    }
    /// The traits of the Warden of a gate, if this creature is one.
    pub fn gate_warden_of(&self, m: &Mob) -> Option<super::strata::GateWarden> {
        let s = self.siege.as_ref()?;
        (s.index >= SEALS && s.warden == Some(m.id)).then(|| self.world.gate_warden(s.index))
    }
    /// What to call a creature: a gate's Warden has a name of its own.
    pub fn mob_label(&self, m: &Mob) -> String {
        self.gate_warden_of(m).map_or_else(|| m.def().label.clone(), |w| w.label)
    }

    /// How much more a Kin can take for every gate of the Below that stands open, in step with
    /// what each does for whoever carries the Lantern.
    pub fn grit(&self) -> f32 {
        1.0 + self.opened.iter().skip(SEALS).filter(|o| **o).count() as f32 / 15.0
    }
    /// Harm a creature does with one blow, where it is.
    pub fn mob_bite(&self, m: &Mob) -> f32 {
        self.world.dmg_of(m.def(), m.def().dmg, m.body.pos)
    }

    // ---- tempering ----------------------------------------------------------------------------

    /// How often the colony has tempered this kind of item. It holds for every one of its kind,
    /// whoever has it and wherever it lies: the Forge keeps the recipe.
    pub fn temper(&self, id: ItemId) -> u32 {
        self.ext.temper.get(&item_def(id).name).copied().unwrap_or(0)
    }
    /// How much stronger than new an item is.
    pub fn keen(&self, id: ItemId) -> f32 {
        1.0 + TEMPER * self.temper(id) as f32
    }
    /// Defence of a garb with its tempering.
    pub fn garb_of(&self, id: Option<ItemId>) -> f32 {
        id.map_or(0.0, |i| if let ItemKind::Garb(d) = item_def(i).kind { d * self.keen(i) } else { 0.0 })
    }
    /// A tool's type, power and tier with its tempering.
    pub fn keen_tool(&self, id: ItemId) -> Option<(Tool, f32, u8)> {
        item_def(id).kind.tool().map(|(t, p, tier)| (t, p * self.keen(id), tier))
    }
    /// An item's name with its tempering, like "Heartstone Pick +3".
    pub fn item_label(&self, id: ItemId) -> String {
        match self.temper(id) {
            0 => item_def(id).label.clone(),
            n => format!("{} +{n}", item_def(id).label),
        }
    }
    /// Everything tempered so far, and how far.
    pub fn tempered(&self) -> Vec<(ItemId, u32)> {
        let id = |n: &String| db().items.iter().position(|d| d.name == *n);
        self.ext.temper.iter().filter_map(|(n, t)| Some((id(n)? as ItemId, *t))).collect()
    }
    /// Does tempering mean anything to this colony yet?
    pub fn can_temper(&self) -> bool {
        self.best_tier >= DEEP_TIER || self.have(item::HARKSTONE) > 0 || !self.ext.temper.is_empty()
    }
    /// Things the person at the Forge has with them that can be tempered.
    pub fn temper_list(&self) -> Vec<ItemId> {
        let p = &self.player;
        let mut v: Vec<ItemId> =
            p.bag.0.iter().flatten().map(|s| s.id).chain(p.garb).filter(|i| tempers(*i)).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
    pub fn do_temper(&mut self, id: ItemId) {
        let at = self.player.body.center();
        let cost = temper_cost(self.temper(id));
        let ready = self.temper_list().contains(&id)
            && self.station_ok(super::db::Station::Forge)
            && self.have(item::HARKSTONE) >= cost;
        if !ready {
            self.fx_at(Sfx::Deny, at);
            return;
        }
        let left = cost - self.player.bag.take(item::HARKSTONE, cost);
        self.stores.take(item::HARKSTONE, left);
        *self.ext.temper.entry(item_def(id).name.clone()).or_default() += 1;
        self.fx_at(Sfx::Craft, at);
        self.fx.push(Fx::Ring { at, r: 5.0, color: [0.5, 0.95, 0.85], ping: false });
        let label = self.item_label(id);
        self.toast(label, "Every one the colony owns is now as good.", [150, 236, 216]);
    }

    // ---- old works and vaults -------------------------------------------------------------------

    /// Uses something others built. False if there was nothing to do.
    pub(super) fn use_works(&mut self, x: i32, y: i32) -> bool {
        let at = tile_center(x, y);
        match self.world.get(x, y) {
            tile::CART if self.world.meta(x, y) == 0 => {
                self.world.set_meta(x, y, 1);
                self.world.touch(x, y);
                let ore = self.layer_ore(y);
                let n = (self.rng.int(7, 13) as f32 * self.world.plenty(x, y)) as u32;
                self.drop_item(at, ore, n);
                self.drop_item(at, item::COAL, 4);
                self.fx_at(Sfx::Chest, at);
            }
            tile::LIFT => return self.ride(x, y),
            tile::SPYGLASS if self.world.meta(x, y) == 0 => {
                self.world.set_meta(x, y, 1);
                self.world.touch(x, y);
                let n = self.look_out(x);
                self.fx.push(Fx::Ring { at, r: 40.0, color: [0.8, 0.95, 1.0], ping: true });
                let body = match n {
                    0 => "Hills and more hills. They are on your map now.".to_string(),
                    1 => "One place stands out. It is on your map now.".into(),
                    n => format!("{n} places stand out. They are on your map now."),
                };
                self.toast("You can see far", body, [190, 224, 255]);
            }
            tile::CALLSTONE => {
                self.say(at - vec2(0.0, 1.2), "It is waiting to hear something.", [170, 190, 255]);
            }
            tile::LIGHTSTONE => {
                self.say(at - vec2(0.0, 1.2), "It is cold and dark. It wants a light.", [255, 220, 150]);
            }
            _ => return false,
        }
        true
    }
    /// The ore a place at this depth would have been dug for.
    fn layer_ore(&self, y: i32) -> ItemId {
        if self.world.level(y) > 0 {
            return item::HARKSTONE;
        }
        [item::COPPER_ORE, item::SILVER_ORE, item::DEEPSTEEL_ORE, item::EMBERGLASS, item::HEARTSTONE]
            [self.world.layer_index(y).min(4)]
    }
    /// A lift that stands still wants a rope and some planks. After that it goes up and down.
    fn ride(&mut self, x: i32, y: i32) -> bool {
        let at = tile_center(x, y);
        let other = (4..90).flat_map(|d| [y - d, y + d]).find(|yy| self.world.get(x, *yy) == tile::LIFT);
        let Some(to) = other else { return false };
        if self.world.meta(x, y) == 0 {
            let parts = [(item::ROPE, 6), (item::PLANKS, 10), (item::COPPER_BAR, 2)];
            if parts.iter().any(|(i, n)| self.player.bag.count(*i) < *n) {
                let say = "It needs 6 rope, 10 planks and 2 copper bars.";
                self.say(at - vec2(0.0, 1.2), say, [230, 200, 160]);
                self.fx_at(Sfx::Deny, at);
                return true;
            }
            for (i, n) in parts {
                self.player.bag.take(i, n);
            }
            for yy in [y, to] {
                self.world.set_meta(x, yy, 1);
                self.world.touch(x, yy);
            }
            self.fx_at(Sfx::Craft, at);
            self.toast("The lift runs again", "Use it to ride up and down.", [240, 210, 150]);
            return true;
        }
        self.player.teleport(vec2(x as f32 + 0.5, to as f32 + 1.0));
        self.bring_followers();
        self.arrive_fx();
        true
    }
    /// From a tower the land for three regions either way goes on the map. Returns how many places.
    fn look_out(&mut self, x: i32) -> usize {
        for xx in x - 420..=x + 420 {
            let Some(top) = self.world.surface_known(xx) else { continue };
            (top - 5..=top + 2).for_each(|yy| self.world.see(xx, yy));
        }
        let mut n = 0;
        for p in &mut self.world.places {
            let site =
                matches!(p.kind, PlaceKind::Hut | PlaceKind::Hold | PlaceKind::Warren | PlaceKind::Tower);
            if site && !p.found && (p.x - x).abs() < 700 {
                p.found = true;
                n += 1;
            }
        }
        n
    }
    /// Stones that listen hear a Call; the bars open when all three around a vault have.
    pub(super) fn stones_hear(&mut self, at: Vec2, r: f32) {
        self.stones(at, r, tile::CALLSTONE);
    }
    /// Blind stones wake for a light set beside them.
    pub(super) fn stones_see(&mut self, x: i32, y: i32, t: u8) {
        if tile_def(t).light[0] > 0.7 {
            self.stones(tile_center(x, y), 2.9, tile::LIGHTSTONE);
        }
    }
    fn stones(&mut self, at: Vec2, r: f32, kind: u8) {
        let n = r.ceil() as i32;
        let (cx, cy) = (at.x as i32, at.y.floor() as i32);
        let mut woke = vec![];
        for y in cy - n..=cy + n {
            for x in cx - n..=cx + n {
                let c = tile_center(x, y);
                if self.world.get(x, y) == kind && self.world.meta(x, y) == 0 && c.distance(at) <= r {
                    self.world.set_meta(x, y, 1);
                    self.world.touch(x, y);
                    woke.push((x, y));
                }
            }
        }
        let Some(&(x, y)) = woke.first() else { return };
        for &(x, y) in &woke {
            self.fx.push(Fx::Ring { at: tile_center(x, y), r: 4.0, color: [0.7, 0.8, 1.0], ping: false });
        }
        self.fx_at(Sfx::Gong, at);
        // Any of its kind around this vault still asleep?
        let near = |g: &Game, t: u8| {
            let mut v = vec![];
            for yy in y - 12..=y + 12 {
                v.extend((x - 34..=x + 34).filter(|xx| g.world.get(*xx, yy) == t).map(|xx| (xx, yy)));
            }
            v
        };
        let left = near(self, kind).iter().filter(|p| self.world.meta(p.0, p.1) == 0).count();
        if left > 0 {
            let s = if left == 1 {
                "One more stone is asleep.".into()
            } else {
                format!("{left} more stones are asleep.")
            };
            self.say(at - vec2(0.0, 1.8), s, [180, 210, 255]);
            return;
        }
        for (bx, by) in near(self, tile::GATEBAR) {
            self.world.set(bx, by, tile::AIR);
            self.fx.push(Fx::Burst { at: tile_center(bx, by), color: [150, 160, 200], n: 8, up: 2.0 });
        }
        self.fx_at(Sfx::Crumble, at);
        self.toast("The bars slide open", "The vault is yours.", [190, 224, 255]);
    }

    /// Someone sleeps in the hollow you are near, unless they were beaten before.
    pub(super) fn sleepers_tick(&mut self) {
        if !self.tick.is_multiple_of(60) {
            return;
        }
        let kind = creature("old_sleeper");
        let people = self.players();
        let near = |p: &Place| {
            p.kind == PlaceKind::Sleeper
                && people.iter().any(|q| vec2(p.x as f32, p.y as f32).distance(*q) < 46.0)
        };
        let spots: Vec<(i32, i32)> =
            self.world.places.iter().filter(|p| near(p)).map(|p| (p.x, p.y)).collect();
        for (x, y) in spots {
            let here = vec2(x as f32 + 0.5, y as f32 + 1.0);
            let gone = self.ext.giants_down.contains(&(x, y));
            let there = self.mobs.iter().any(|m| m.kind == kind && m.body.pos.distance(here) < 60.0);
            if !gone && !there {
                self.spawn_mob(kind, here, false);
            }
        }
    }
    /// A sleeper that has fallen stays down.
    pub(super) fn sleeper_falls(&mut self, at: Vec2) {
        let near = |p: &&Place| p.kind == PlaceKind::Sleeper;
        let nearest = self.world.places.iter().filter(near).min_by_key(|p| p.off(at.x as i32, at.y as i32));
        if let Some(p) = nearest {
            self.ext.giants_down.insert((p.x, p.y));
        }
    }

    /// Steam, where a hot vent stands under whoever is steered. It throws them high and burns.
    pub(super) fn vent_under(&self) -> bool {
        let (x, y) = self.player.body.tile();
        (y..y + 5)
            .take_while(|yy| *yy == y || !self.world.solid(x, *yy))
            .any(|yy| self.world.get(x, yy) == tile::VENT && self.world.blowing(x, yy, self.tick))
    }
    /// Vents hurt once per blow, not every tick of it.
    pub(super) fn vents_burn(&mut self) {
        let (x, y) = self.player.body.tile();
        if self.world.get(x, y) == tile::VENT && self.world.blowing(x, y, self.tick) {
            let at = self.player.body.center() + vec2(0.0, 1.0);
            let v = self.player.body.vel;
            self.hurt_player(9.0 * super::strata::harm(self.world.level(y)), at, "Stood on a hot vent.");
            self.player.body.vel = vec2(v.x, v.y - 60.0 * DT);
        }
    }
}
