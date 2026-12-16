//! The whole game without graphics or sound. Deterministic at a fixed 60 Hz.
#[cfg(test)]
mod balance;
pub mod body;
pub mod db;
pub mod director;
pub mod game;
pub mod inv;
pub mod kin;
pub mod mobs;
pub mod names;
pub mod path;
pub mod player;
pub mod rng;
pub mod save;
pub mod siege;
pub mod songs;
#[cfg(test)]
mod tests;
pub mod world;
pub mod worldgen;
