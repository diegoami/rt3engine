//! The native Railroad Tycoon 3 simulation kernel.
//!
//! One authoritative engine backs every surface: the future clients, the
//! observer, headless campaigns and the MCP interface. It is a fixed-tick
//! simulation of the original's real-time game (decision 0001): determinism
//! comes from seeded RNG and a declared tick rate, and the fidelity baseline
//! is *comparable outcomes* against oracle evidence — bit-exact original
//! reproduction is a separate program, not this crate's bar.
//!
//! Planned modules (milestones 5–10): `economy` (cargo supply/demand and
//! prices), `world` (loaded `.gmp` maps), `track`, `trains`, `companies`
//! (player and AI competitors), `market` (stocks and bonds), `campaign`
//! (objectives), `player` (observation/order interfaces), `campaign_runner`
//! (headless autoplay), `checkpoint` (versioned native persistence).
//!
//! Status: milestone 6 — `world` (map-grounded structural world: terrain,
//! city and building records, cargo catalogue), `economy` (declared fixed-tick
//! cargo supply, demand and prices), `movement` (declared consist motion on
//! the decoded track graph), `schedule` (consists, station references and
//! scheduled stops), `orders` (declared headless player commands and their
//! canonical state), `company` (scripted company finance and the declared
//! competitor v0) and `session` (the joined live run for the observer).
//! `freight` is the original's own model of production, prices and freight that
//! moves without a railway, and `carriage` what a session's train takes from it
//! and brings to it.

pub mod bridge;
mod builders;
pub mod carriage;
pub mod company;
pub mod curve;
mod dealing;
pub mod economy;
pub mod effects;
pub mod exact;
pub mod freight;
pub mod industry;
pub mod laying;
pub mod level;
pub mod market;
pub mod money;
pub mod movement;
pub mod orders;
pub mod pieces;
pub mod prices;
pub mod pull;
pub mod rivals;
mod rng;
pub use rng::with_other_dice;
pub mod route;
pub mod rules;
pub mod schedule;
pub mod services;
pub mod session;
pub mod site;
pub mod standing;
pub mod straight;
pub mod territory;
pub mod track;
pub mod weather;
pub mod world;
