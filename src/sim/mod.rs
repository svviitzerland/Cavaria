//! The whole game without graphics or sound. Deterministic at a fixed 60 Hz.
pub mod ails;
pub mod aims;
pub mod anew;
pub mod arrive;
pub mod asks;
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
#[cfg(test)]
mod digging_tests;
pub mod director;
#[cfg(test)]
mod endless_tests;
pub mod feel;
pub mod fishing;
pub mod game;
pub mod goals;
pub mod growth;
pub mod guests;
pub mod hear;
pub mod help;
pub mod homes;
pub mod ice;
pub mod icefish;
pub mod inv;
pub mod kin;
mod kit;
pub mod landforms;
pub mod landing;
pub mod life;
pub mod manners;
pub mod mind;
pub mod mobs;
pub mod names;
pub mod nature;
pub mod orders;
pub mod pack;
pub mod passing;
pub mod path;
pub mod player;
pub mod reach;
pub mod ready;
pub mod renown;
pub mod residents;
pub mod rng;
pub mod rooms;
pub mod save;
#[cfg(test)]
mod save_tests;
pub mod season;
pub mod siege;
pub mod social;
pub mod stage;
pub mod stock;
pub mod strata;
pub mod tales;
pub mod talk;
#[cfg(test)]
mod tests;
pub mod threat;
pub mod trees;
pub mod trek;
pub mod watch;
pub mod waters;
pub mod ways;
#[cfg(test)]
mod wits;
pub mod words;
pub mod works;
pub mod world;
pub mod worldgen;
