//! Cavaria: a 2D mining and colony game.
//!
//! The `client` feature (on by default) adds the window, renderer, sound and interface. Without it
//! the crate is the headless simulation, saves and the network protocol, which is all a dedicated
//! server needs.
#[cfg(feature = "client")]
pub mod app;
#[cfg(feature = "client")]
pub mod audio;
#[cfg(feature = "client")]
pub mod client;
#[cfg(all(test, feature = "client"))]
mod client_tests;
#[cfg(feature = "client")]
pub mod gfx;
pub mod net;
#[cfg(feature = "client")]
pub mod shot;
pub mod sim;
#[cfg(feature = "client")]
pub mod ui;
#[cfg(feature = "client")]
pub mod wiki;
