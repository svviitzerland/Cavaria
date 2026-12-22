//! Nothing ends a world. When the last of the colony falls there is a quiet moment, and then a
//! wanderer finds the fire and takes up the Lantern. What was lost is the people, with all they
//! had learned, and the loose things they carried, which lie where they fell. The land, homes,
//! Stores, seals, the depth record and renown wait for whoever comes.
use super::colony::stow;
use super::db::{item, tile};
use super::game::{Fx, Game, Sfx};
use super::player::Player;
use super::tales::Tone;
use glam::vec2;

/// Seconds between the last fall and the next pair of feet at the fire. At least 12, so that the
/// farewell can play out first.
pub const LULL: f32 = 14.0;
/// Days without a raid, a tide or a great beast after a wanderer comes to an empty colony.
const CALM_DAYS: u32 = 2;

impl Game {
    /// Is nobody at all on their feet: no Kin, and nobody a player steers?
    pub fn nobody_stands(&self) -> bool {
        self.persons().is_empty() && self.kin.iter().all(|k| k.downed > 0.0)
    }

    /// The last of them has fallen. Everyone is laid to rest, and the world holds its breath for
    /// `LULL` seconds. `wanderer_comes` follows for each player once that has passed.
    pub(super) fn everyone_gone(&mut self) {
        self.fail_siege("Nobody is left to hold it.");
        let mut gone = vec![];
        // Whoever is steered goes back among the Kin first, so all are parted with alike. Gear and
        // whatever else they had on them goes to the Stores.
        let guests = 0..self.ext.guests.len();
        for who in std::iter::once(None).chain(guests.map(Some)) {
            if let Some(i) = who {
                self.swap_guest(i);
            }
            if let Some(mut k) = self.ext.me.take() {
                stow(&mut self.player, &mut k, &mut self.ext.packs, &mut self.stores);
                gone.push(k);
            }
            self.player.dead = LULL;
            if let Some(i) = who {
                self.swap_guest(i);
            }
        }
        gone.append(&mut self.kin);
        for k in &gone {
            for s in &k.carry {
                self.stores.add(s.id, s.n);
            }
            for id in [k.gear.tool, k.gear.weapon, k.gear.garb].into_iter().flatten() {
                self.stores.add(id, 1);
            }
            self.grave();
        }
        self.tidy_packs();
        // Nobody is left to raid, to follow, or to be cross with.
        self.ext.raid = None;
        self.ext.rally = false;
        self.ext.leads.clear();
        self.tide = None;
        self.stir = 0.0;
        self.mobs.clear();
        self.ext.loot.clear();
        self.ext.wipes += 1;
        self.chronicle.push((
            self.day,
            "The last of them fell, and the fire burned on alone.".into(),
            Tone::Loss,
        ));
        self.fx.push(Fx::Alone);
        self.fx_at(Sfx::Whisper, self.player.body.center());
    }
    /// One more stone in the row by the fire.
    fn grave(&mut self) {
        let (hx, _) = self.world.hearth;
        let spot = (0..40)
            .map(|d| hx + if d % 2 == 0 { 14 + d } else { -14 - d })
            .map(|x| (x, self.world.surface_at(x) - 1))
            .find(|(x, y)| {
                matches!(self.world.get(*x, *y), tile::AIR | tile::TALLGRASS | tile::FLOWER)
                    && self.world.solid(*x, *y + 1)
            });
        if let Some((x, y)) = spot {
            self.world.set(x, y, tile::GRAVE);
        }
    }

    /// Someone new walks up to the fire and takes the Lantern of whoever's turn it is.
    pub(super) fn wanderer_comes(&mut self) {
        let (x, y) = self.home_spot();
        let at = vec2(x as f32 + 0.5, y as f32 + 1.0);
        let i = self.spawn_kin(at);
        let me = self.kin.remove(i);
        self.player = Player::new(at);
        self.player.name.clone_from(&me.name);
        let (w, h) = super::kin::BODY;
        (self.player.body.w, self.player.body.h) = (w, h);
        let name = me.name.clone();
        let id = me.id;
        self.ext.me = Some(me);
        // What anybody on the road has with them. The Stores hold the rest.
        self.player.garb = Some(item::GARB_HIDE);
        for (i, n) in [
            (item::PICK_FLINT, 1),
            (item::AXE_FLINT, 1),
            (item::SPEAR_FLINT, 1),
            (item::TORCH, 12),
            (item::BREAD, 4),
            (item::TONIC_RED, 1),
        ] {
            self.player.bag.add(i, n);
        }
        self.best_tier = self.best_tier.max(1);
        self.player.hp = self.max_hp();
        self.player.invuln = 8.0;
        self.stir = 0.0;
        self.ext.calm_day = self.day + CALM_DAYS;
        self.ext.next_raid = self.ext.next_raid.max(self.ext.calm_day + 1);
        self.next_tide = self.next_tide.max(self.ext.calm_day + 2);
        // Others are on the road behind them.
        self.new_wanderers();
        self.keep_world();
        self.chronicle.push((self.day, format!("{name} found the fire still burning."), Tone::Home));
        self.toast(
            format!("{name} takes up the Lantern"),
            "They found the fire still burning. All that was built is still here.",
            [255, 214, 130],
        );
        self.arrive(id, super::arrive::Style::Hero);
    }
    /// Is the colony being left in peace for a while?
    pub fn calm(&self) -> bool {
        self.ext.wipes > 0 && self.day <= self.ext.calm_day
    }
}
