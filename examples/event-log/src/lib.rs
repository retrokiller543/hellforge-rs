//! Writes the game's events to the mod's log, and counts the kills of each mission.

use hellforge::{Init, Mod, Result};

mod loading;
mod missions;
mod players;

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    // The listeners are in the modules, and need nothing prepared.
    Ok(())
}
