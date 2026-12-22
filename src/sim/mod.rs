//! The whole game without graphics or sound. Deterministic at a fixed 60 Hz.
pub mod anew;
pub mod arrive;
#[cfg(test)]
mod balance;
pub mod body;
pub mod brain;
pub mod build;
#[cfg(test)]
mod census;
pub mod clans;
pub mod clime;
pub mod colony;
pub mod db;
pub mod deep;
pub mod denizens;
#[cfg(test)]
mod depth_tests;
pub mod director;
pub mod game;
pub mod goals;
pub mod guests;
pub mod help;
pub mod homes;
pub mod inv;
pub mod kin;
pub mod landforms;
pub mod manners;
pub mod mind;
pub mod mobs;
pub mod names;
pub mod nature;
pub mod path;
pub mod player;
pub mod reach;
pub mod renown;
pub mod rng;
pub mod rooms;
pub mod save;
pub mod siege;
pub mod strata;
pub mod tales;
#[cfg(test)]
mod tests;
pub mod threat;
pub mod trees;
pub mod trek;
pub mod watch;
#[cfg(test)]
mod wits;
pub mod world;
pub mod worldgen;
