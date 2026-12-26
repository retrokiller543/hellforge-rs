//! Changes the game's data: a bigger magazine from the start, and a faster rate of fire in each mission.

use hellforge::fields::{Field, ProjectileWeapon, WeaponMagazine};
use hellforge::id::ResourceId;
use hellforge::{Game, Init, Result, sys, tracing};

const LIBERATOR: ResourceId = ResourceId(sys::HF_ENTITY_AR23_LIBERATOR);

/// The middle one of its three rates, which is the default.
const RATE: Field<ProjectileWeapon, f32> = ProjectileWeapon::FIRE_RATE.at(1);

fn init(hf: &Init) -> Result {
    hf.set_field(LIBERATOR, WeaponMagazine::CAPACITY, 60)?;

    hf.on_mission_start(|game, _| {
        if let Err(error) = fire_faster(game) {
            tracing::warn!("{error}");
        }
    })?;
    Ok(())
}

fn fire_faster(game: &Game) -> Result {
    let before = game.get_live(LIBERATOR, RATE)?.now;
    let applies = game.set_live(LIBERATOR, RATE, 900.0)?;
    tracing::info!("900 instead of {before} rounds per minute, from: {applies:?}");
    Ok(())
}

hellforge::entry!(init);
