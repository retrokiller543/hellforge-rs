//! A booster: every stratagem beacon that the player throws burns the enemies around it.
//!
//! Only the host of a mission can set enemies on fire, or a player who is alone.

use hellforge::event::Stratagem;
use hellforge::vanilla::{booster, status};
use hellforge::world::EntityQuery;
use hellforge::{Game, Init, Mod, Result, define, on, tracing};

define! {
    #[register]
    ScorchedBeacons: Booster(booster::FIREBOMB_HELLPODS) {
        title: "Scorched Beacons",
        description: "Stratagem beacons set enemies near them on fire.",
    }
}

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    tracing::info!("the booster is {}", hf.add(&ScorchedBeacons)?);
    Ok(())
}

/// In metres.
const REACH: f32 = 15.0;
/// More would only cost time: the nearest come first.
const MOST: usize = 32;

#[on(stratagem)]
fn burn(hf: &Mod<Game>, beacon: &Stratagem) -> Result {
    let Some(booster) = hf.id_of(&ScorchedBeacons) else { return Ok(()) };
    if !hf.booster_active(booster)? {
        return Ok(());
    }
    let near = EntityQuery { with_downed: false, ..EntityQuery::enemies(beacon.position, REACH) };
    let enemies = hf.find_entities(near, MOST)?;
    // One can be gone by now, which is no reason to spare the others.
    let burning = enemies.iter().filter(|enemy| hf.entity(enemy.entity).apply_status(status::FIRE, 100.0).is_ok());
    tracing::info!("{} of {} enemies burn", burning.count(), enemies.len());
    Ok(())
}
