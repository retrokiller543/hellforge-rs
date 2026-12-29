//! A booster: every stratagem beacon burns the enemies around it.
//!
//! Only the machine of the player who threw a beacon hears of it, and only the host of a mission can set enemies on fire. So
//! the others send the host where their beacons are.

use hellforge::coop::{Message, To};
use hellforge::event::Stratagem;
use hellforge::id::PeerId;
use hellforge::vanilla::{booster, status};
use hellforge::world::EntityQuery;
use hellforge::{Game, Init, Mod, Result, Session, define, on, tracing};
use serde::{Deserialize, Serialize};

define! {
    #[register]
    ScorchedBeacons: Booster(booster::FIREBOMB_HELLPODS) {
        title: "Scorched Beacons",
        description: "Stratagem beacons set enemies near them on fire.",
    }
}

/// Where a beacon of the player who sends it is.
#[derive(Serialize, Deserialize)]
struct Beacon([f32; 3]);

impl Message for Beacon {}

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    tracing::info!("the booster is {}", hf.add(&ScorchedBeacons)?);
    Ok(())
}

/// In metres.
const REACH: f32 = 15.0;
/// More would only cost time: the nearest come first.
const MOST: usize = 32;

/// Whether this machine can set enemies on fire.
fn can_burn(hf: &Mod<Game>) -> Result<bool> {
    Ok(matches!(hf.session()?, Session::Solo | Session::Host))
}

#[on(stratagem)]
fn thrown(hf: &Mod<Game>, beacon: &Stratagem) -> Result {
    if can_burn(hf)? {
        return burn(hf, beacon.position);
    }
    hf.send(To::Host, &Beacon(beacon.position))?;
    Ok(())
}

#[on(message)]
fn others_threw(hf: &Mod<Game>, Beacon(position): &Beacon, _: PeerId) -> Result {
    if can_burn(hf)? { burn(hf, *position) } else { Ok(()) }
}

fn burn(hf: &Mod<Game>, beacon: [f32; 3]) -> Result {
    let Some(booster) = hf.id_of(&ScorchedBeacons) else { return Ok(()) };
    if !hf.booster_active(booster)? {
        return Ok(());
    }
    let near = EntityQuery { with_downed: false, ..EntityQuery::enemies(beacon, REACH) };
    let enemies = hf.find_entities(near, MOST)?;
    // One can be gone by now, which is no reason to spare the others.
    let burning = enemies.iter().filter(|enemy| hf.entity(enemy.entity).apply_status(status::FIRE, 100.0).is_ok());
    tracing::info!("{} of {} enemies burn", burning.count(), enemies.len());
    Ok(())
}
