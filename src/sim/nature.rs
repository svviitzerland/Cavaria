//! The open world: fishing, weather, great beasts called with lures, sunken crates and old maps.
use super::db::Trick;
use super::game::Game;
use super::player::Input;
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Nature {
    pub fished: u32,
    /// Great beasts defeated.
    pub giants: u32,
}

impl Game {
    pub(super) fn fish(&mut self, _input: &Input) {}
    pub(super) fn use_trick(&mut self, _t: &Trick) {}
    pub(super) fn fire_at(&mut self, _at: Vec2) {}
    pub(super) fn nature_tick(&mut self) {}
}
