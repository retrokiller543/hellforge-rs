//! Every kill heals the Helldiver.
//!
//! The helmet also has a passive of another armor, which HellForge does while the player is alone in the game.

use hellforge::event::StatGrowth;
use hellforge::event::stat::Kills;
use hellforge::helldiver::Passives;
use hellforge::vanilla::passive;
use hellforge::{Game, Init, Mod, Result, on, tracing};

/// Health for each kill.
const DRAINED: f32 = 5.0;

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    hf.set_passives(Passives { second: Some(passive::PEAK_PHYSIQUE), ..Passives::WORN })?;
    Ok(())
}

#[on(stat)]
fn killed(hf: &Mod<Game>, kills: &StatGrowth<Kills>) {
    // Refused while the Helldiver is down, so it is no reason to stop.
    match hf.helldiver().heal(DRAINED * kills.added as f32) {
        Ok(()) => tracing::info!("drained {} kills", kills.added),
        Err(error) => tracing::warn!("{error}"),
    }
}
