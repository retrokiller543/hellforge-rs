//! Every kill heals the Helldiver.
//!
//! The helmet also has a passive of another armor, which HellForge does while the player is alone in the game.

use hellforge::event::{Stat, StatGrowth};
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
fn killed(hf: &Mod<Game>, growth: &StatGrowth) {
    if growth.stat != Stat::Kills || growth.added <= 0 {
        return;
    }
    // Refused while the Helldiver is down, so it is no reason to stop.
    match hf.helldiver().heal(DRAINED * growth.added as f32) {
        Ok(()) => tracing::info!("drained {} kills", growth.added),
        Err(error) => tracing::warn!("{error}"),
    }
}
