//! A new stratagem: a machine gun sentry that fires the rounds of the MG-206 Heavy Machine Gun.
//!
//! Its numbers are those of the A/MG-101 in HellForge's own `stratagem-compendium` example (MIT No Attribution).

use std::time::Duration;

use hellforge::content::{
    Direction::{self, *},
    EntityDef, ProjectileDef, SentryDef, SentryStratagemDef, StratagemDef, Traits, Use, kind, own,
};
use hellforge::event::Spawn;
use hellforge::id::{ItemId, ProjectileId, SentryId, StratagemId};
use hellforge::vanilla::{item, projectile, sentry, stratagem};
use hellforge::{Game, Init, Mod, Result, on, register, tracing};

struct Round;

impl ProjectileDef for Round {
    const BASE: ProjectileId = projectile::MG206_HEAVY_MACHINE_GUN;
}

struct HeavySentry;

impl EntityDef for HeavySentry {
    type Kind = kind::Sentry;
    const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
    const TITLE: Option<&'static str> = Some("Heavy Sentry");
    const DESIGNATION: Option<&'static str> = Some("A/MG-101");
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl SentryDef for HeavySentry {
    const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Round));
    const FIRE_RATE: Option<f32> = Some(400.0);
    const MAGAZINE: Option<u32> = Some(300);
    const SPREAD: Option<f32> = Some(5.0);
}

struct CallHeavySentry;

#[register]
impl StratagemDef for CallHeavySentry {
    type Kind = kind::Sentry;
    const NAME: &'static str = "heavy_sentry";
    const BASE: StratagemId = stratagem::AMG43_MACHINE_GUN_SENTRY;
    const TITLE: Option<&'static str> = Some("Heavy Sentry");
    const DESCRIPTION: Option<&'static str> = Some("An automated turret that fires heavy machine gun rounds.");
    const CODE: Option<&'static [Direction]> = Some(&[Down, Up, Right, Right, Right, Left]);
    const COOLDOWN: Option<Duration> = Some(Duration::from_secs(150));
    const TRAITS: Option<Traits> = Some(Traits::HELLPOD.and(Traits::SENTRY).and(Traits::ARMOR_PIERCING));
    /// The mission loads that weapon for it, and with it the round's effects and sounds.
    const LOADS_ITEM: Option<ItemId> = Some(item::MG206_HEAVY_MACHINE_GUN);
}

impl SentryStratagemDef for CallHeavySentry {
    const SENTRY: Use<SentryId> = own(&HeavySentry);
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}

#[on(spawn)]
fn deployed(hf: &Mod<Game>, spawn: &Spawn) {
    if hf.id_of(&HeavySentry) == Some(spawn.resource) {
        tracing::info!("a heavy sentry is down: entity {}", spawn.entity);
    }
}
