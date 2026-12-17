//! Other clans living on the surface: trade, favours, hired hands and allies.
use super::game::Game;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Clans {
    /// Places (by index in `World::places`) whose people we have met.
    pub met: Vec<u32>,
}
impl Clans {
    pub fn allies(&self) -> usize {
        0
    }
}

impl Game {
    pub(super) fn meet_hold(&mut self, place: usize) {
        let name = self.world.places[place].name.clone();
        if !self.ext.clans.met.contains(&(place as u32)) {
            self.ext.clans.met.push(place as u32);
        }
        self.toast(name, "Another clan lives here.", [230, 200, 150]);
    }
    pub(super) fn clans_tick(&mut self) {}
}

impl Game {
    pub(super) fn clan_command(&mut self, _place: u32, _what: u8) {}
}
