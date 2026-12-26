//! Changes the game's data: a bigger magazine from the start, and a faster rate of fire in each mission.

use hellforge::event::MissionStart;
use hellforge::fields::{Field, ProjectileWeapon, WeaponMagazine};
use hellforge::id::ResourceId;
use hellforge::vanilla::entity;
use hellforge::{Game, Init, Mod, Result, on, tracing};

const LIBERATOR: ResourceId = entity::AR23_LIBERATOR;

/// The middle one of its three rates, which is the default.
const RATE: Field<ProjectileWeapon, f32> = ProjectileWeapon::FIRE_RATE.at(1);

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    hf.set(LIBERATOR, WeaponMagazine::CAPACITY, 60)?;
    Ok(())
}

#[on(mission_start)]
fn fire_faster(game: &Mod<Game>, _: &MissionStart) -> Result {
    let before = game.get(LIBERATOR, RATE)?.now;
    let applies = game.set(LIBERATOR, RATE, 900.0)?;
    tracing::info!("900 instead of {before} rounds per minute, from: {applies:?}");
    Ok(())
}
