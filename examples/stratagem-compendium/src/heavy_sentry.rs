//! The A/MG-101 Heavy MG Sentry: a machine gun sentry with the rounds, casings and sound of the MG-206.
//!
//! It also counts how many come down in a mission.

use std::sync::atomic::{AtomicU32, Ordering};

use hellforge::event::{MissionEnd, MissionStart, Spawn, Stratagem};
use hellforge::fields::{ProjectileWeapon, WeaponMagazine};
use hellforge::id::ResourceId;
use hellforge::vanilla::{damage, entity, item, projectile, sentry, stratagem};
use hellforge::{Error, Game, Mod, define, on, tracing};

use crate::{Compendium, icons, order};

const TITLE: &str = "Heavy MG Sentry";
const DESCRIPTION: &str = "An automated sentry turret firing with the prowess of an heavy machine gun. More sluggish than \
                           lighter variants. Hazardous to Helldivers in the crossfire.";

define! {
    RoundDamage: Damage(damage::FRV_AND_5_OTHERS) { // the MG-206 is one of the others
        name: "hmg_round_damage",
    }

    Round: Projectile(projectile::MG206_HEAVY_MACHINE_GUN) {
        name: "hmg_round",
        damage: own(RoundDamage),
    }

    HeavySentry: Sentry(sentry::AMG43_MACHINE_GUN) {
        name: "hmg_sentry",
        title: TITLE,
        designation: "A/MG-101",
        description: DESCRIPTION,
        own_records: true,
        projectile: own(Round),
        fire_rate: 400.0,
        magazine: 300,
        spread: 5.0,
        copy: [
            entity::MG206_HEAVY_MACHINE_GUN => ProjectileWeapon::CASINGS,
            entity::MG206_HEAVY_MACHINE_GUN => ProjectileWeapon::FIRING_SOUNDS,
        ],
    }

    #[register(optional)]
    CallHeavySentry: SentryStratagem(stratagem::AMG43_MACHINE_GUN_SENTRY) {
        name: "hmg_sentry",
        title: TITLE, // the game puts the sentry's designation before it
        description: DESCRIPTION,
        heading: own(Compendium),
        order: order::DEFENSIVE,
        icon: icons::HMG_SENTRY,
        code: [Down, Up, Right, Right, Right, Left],
        cooldown: Duration::from_secs(150),
        traits: [HELLPOD, SENTRY, ARMOR_PIERCING],
        // The mission loads that weapon for it, and with it the round, the casings and the sound.
        loads_item: item::MG206_HEAVY_MACHINE_GUN,
        sentry: own(HeavySentry),
    }
}

static DEPLOYED: AtomicU32 = AtomicU32::new(0);

#[on(entities_ready)]
fn ready(hf: &Mod<Game>) -> Result<(), Error> {
    let Some(sentry): Option<ResourceId> = hf.id_of(&HeavySentry) else { return Ok(()) };
    let round = hf.get(sentry, ProjectileWeapon::PROJECTILE)?.now;
    let rate = hf.get(sentry, ProjectileWeapon::FIRE_RATE.at(1))?.now;
    let rounds = hf.get(sentry, WeaponMagazine::CAPACITY)?.now;
    tracing::info!("HMG sentry armed: projectile {round} at {rate:.0} RPM, {rounds} rounds");
    Ok(())
}

#[on(stratagem, of = CallHeavySentry)]
fn called(_: &Mod<Game>, call: &Stratagem) {
    let [x, y, z] = call.position;
    tracing::info!("HMG sentry called in at ({x:.1}, {y:.1}, {z:.1})");
}

#[on(spawn, of = HeavySentry)]
fn landed(_: &Mod<Game>, spawn: &Spawn) {
    let deployed = DEPLOYED.fetch_add(1, Ordering::Relaxed) + 1;
    tracing::info!("HMG sentry {} is down ({deployed} this mission)", spawn.entity);
}

#[on(mission_start)]
fn mission_started(_: &Mod<Game>, _: &MissionStart) {
    DEPLOYED.store(0, Ordering::Relaxed);
}

#[on(mission_end)]
fn mission_ended(_: &Mod<Game>, _: &MissionEnd) {
    let deployed = DEPLOYED.swap(0, Ordering::Relaxed);
    tracing::info!("mission over: {deployed} HMG {} deployed", if deployed == 1 { "sentry" } else { "sentries" });
}
