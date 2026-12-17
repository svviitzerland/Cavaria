//! The open world: fishing, weather, great beasts called with lures, sunken crates and old maps.
use super::db::Trick;
use super::game::Game;
use super::player::Input;
use glam::Vec2;
use serde::{Deserialize, Serialize};

/// What the sky is doing. Written by the simulation (nature.rs), read by graphics and sound.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Weather {
    /// 0 dry .. 1 downpour. Falls as snow over snow country and sand-haze over dunes.
    pub rain: f32,
    /// -1 hard westward .. 1 hard eastward.
    pub wind: f32,
    /// Thunder and lightning while true.
    pub storm: bool,
    /// 0 clear .. 1 thick.
    pub fog: f32,
    /// Seconds until the next lightning strike, for flashes and thunder.
    pub flash: f32,
}

/// A fishing line in the water.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Line {
    pub bobber: Vec2,
    pub vel: Vec2,
    /// Seconds until something bites; negative while it is biting.
    pub wait: f32,
    pub lava: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Nature {
    pub fished: u32,
    /// Great beasts defeated.
    pub giants: u32,
    pub weather: Weather,
    pub line: Option<Line>,
}

impl Game {
    pub(super) fn fish(&mut self, _input: &Input) {}
    pub(super) fn use_trick(&mut self, _t: &Trick) {}
    pub(super) fn fire_at(&mut self, _at: Vec2) {}
    pub(super) fn nature_tick(&mut self) {}
}
