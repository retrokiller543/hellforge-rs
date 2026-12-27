//! The A/MG-101 Heavy MG Sentry: a machine gun sentry with the rounds, casings and sound of the MG-206.
//!
//! It also counts how many come down in a mission.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use hellforge::content::{
    DamageDef, EntityDef, Icon, ProjectileDef, Resource, SentryDef, SentryStratagemDef, StratagemDef, Traits, Use,
    kind, own,
};
use hellforge::event::{MissionEnd, MissionStart, Spawn, Stratagem};
use hellforge::fields::{ProjectileWeapon, WeaponMagazine};
use hellforge::id::{DamageId, HeadingId, ItemId, ProjectileId, ResourceId, SentryId, StratagemId};
use hellforge::vanilla::{damage, entity, item, projectile, sentry, stratagem};
use hellforge::{Error, Game, GameQueue, Init, InitCell, Loader, Mod, Result, code, on, tracing};

use crate::{Compendium, icons, order};

const TITLE: &str = "Heavy MG Sentry";
const DESCRIPTION: &str = "An automated sentry turret firing with the prowess of an heavy machine gun. More sluggish than \
                           lighter variants. Hazardous to Helldivers in the crossfire.";

struct RoundDamage;

impl DamageDef for RoundDamage {
    const NAME: Option<&'static str> = Some("hmg_round_damage");
    const BASE: Option<DamageId> = Some(damage::FRV_AND_5_OTHERS); // the MG-206 is one of the others
}

struct Round;

impl ProjectileDef for Round {
    const NAME: Option<&'static str> = Some("hmg_round");
    const BASE: ProjectileId = projectile::MG206_HEAVY_MACHINE_GUN;
    const DAMAGE: Option<Use<DamageId>> = Some(own(&RoundDamage));
}

struct HeavySentry;

impl EntityDef for HeavySentry {
    type Kind = kind::Sentry;
    const NAME: Option<&'static str> = Some("hmg_sentry");
    const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
    const TITLE: Option<&'static str> = Some(TITLE);
    const DESIGNATION: Option<&'static str> = Some("A/MG-101");
    const DESCRIPTION: Option<&'static str> = Some(DESCRIPTION);
    const OWN_RECORDS: Option<bool> = Some(true);

    fn tune(hf: &Mod<Init>, sentry: ResourceId) -> Result<(), Error> {
        hf.copy_all(sentry, entity::MG206_HEAVY_MACHINE_GUN, ProjectileWeapon::CASINGS)?;
        hf.copy_all(sentry, entity::MG206_HEAVY_MACHINE_GUN, ProjectileWeapon::FIRING_SOUNDS)
    }
}

impl SentryDef for HeavySentry {
    const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Round));
    const FIRE_RATE: Option<f32> = Some(400.0);
    const MAGAZINE: Option<u32> = Some(300);
    const SPREAD: Option<f32> = Some(5.0);
}

pub struct CallHeavySentry;

impl StratagemDef for CallHeavySentry {
    type Kind = kind::Sentry;
    const NAME: &'static str = "hmg_sentry";
    const BASE: StratagemId = stratagem::AMG43_MACHINE_GUN_SENTRY;
    const TITLE: Option<&'static str> = Some(TITLE); // the game puts the sentry's designation before it
    const DESCRIPTION: Option<&'static str> = Some(DESCRIPTION);
    const HEADING: Option<Use<HeadingId>> = Some(own(&Compendium));
    const ORDER: Option<i32> = Some(order::DEFENSIVE);
    const ICON: Option<Resource<Icon>> = Some(icons::HMG_SENTRY);
    code! { Down, Up, Right, Right, Right, Left }
    const COOLDOWN: Option<Duration> = Some(Duration::from_secs(150));
    const TRAITS: Option<Traits> = Some(Traits::HELLPOD.and(Traits::SENTRY).and(Traits::ARMOR_PIERCING));
    /// The mission loads that weapon for it, and with it the round, the casings and the sound.
    const LOADS_ITEM: Option<ItemId> = Some(item::MG206_HEAVY_MACHINE_GUN);
}

impl SentryStratagemDef for CallHeavySentry {
    const SENTRY: Use<SentryId> = own(&HeavySentry);
}

static QUEUE: InitCell<GameQueue> = InitCell::new();
static DEPLOYED: AtomicU32 = AtomicU32::new(0);

pub fn init(hf: &Mod<Init>) -> Result {
    QUEUE.set(hf, hf.game_queue()?);
    Ok(())
}

/// Fields can only be read on the game's thread, and this is HellForge's.
#[on(entities_ready)]
fn ready(_: &Mod<Loader>) {
    QUEUE.run(|hf| {
        let Some(sentry): Option<ResourceId> = hf.id_of(&HeavySentry) else { return };
        if let (Ok(round), Ok(rate), Ok(rounds)) = (
            hf.get(sentry, ProjectileWeapon::PROJECTILE),
            hf.get(sentry, ProjectileWeapon::FIRE_RATE.at(1)),
            hf.get(sentry, WeaponMagazine::CAPACITY),
        ) {
            tracing::info!("HMG sentry armed: projectile {} at {:.0} RPM, {} rounds", round.now, rate.now, rounds.now);
        }
    });
}

#[on(stratagem)]
fn called(hf: &Mod<Game>, call: &Stratagem) {
    if hf.id_of(&CallHeavySentry) == Some(call.id) {
        let [x, y, z] = call.position;
        tracing::info!("HMG sentry called in at ({x:.1}, {y:.1}, {z:.1})");
    }
}

#[on(spawn)]
fn landed(hf: &Mod<Game>, spawn: &Spawn) {
    if spawn.resource.is_some() && spawn.resource == hf.id_of(&HeavySentry) {
        let deployed = DEPLOYED.fetch_add(1, Ordering::Relaxed) + 1;
        tracing::info!("HMG sentry {} is down ({deployed} this mission)", spawn.entity);
    }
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
