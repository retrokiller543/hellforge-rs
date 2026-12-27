//! A new stratagem: a Pelican that circles the beacon for 90 seconds, with a Gatling gun on its chin.
//!
//! Its numbers are those of the Pelican Gatling Support in HellForge's own `stratagem-compendium` example (MIT No
//! Attribution).

use std::time::Duration;

use hellforge::content::{
    Beacon, Burst, Category,
    Direction::{self, *},
    EntityDef, Orbit, PelicanDef, PelicanStratagemDef, PelicanTurretDef, ProjectileDef, StratagemDef, Traits, Use,
    Uses, kind, own,
};
use hellforge::id::{ItemId, PelicanId, PelicanTurretId, ProjectileId, ResourceId, StratagemId, TagId};
use hellforge::vanilla::{entity, item, pelican, projectile, stratagem, tag};
use hellforge::{Init, Mod, Result, register};

struct Round;

impl ProjectileDef for Round {
    const BASE: ProjectileId = projectile::MG206_HEAVY_MACHINE_GUN;
}

struct Gatling;

impl EntityDef for Gatling {
    type Kind = kind::PelicanTurret;
    const BASE: PelicanTurretId = pelican::TURRET;
    /// With the tag, its kills count for nobody.
    const REMOVE_TAGS: Option<&'static [TagId]> = Some(&[tag::NO_KILL_CREDIT]);
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl PelicanTurretDef for Gatling {
    const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Round));
    const FIRE_RATE: Option<f32> = Some(1600.0);
    const MAGAZINE: Option<u32> = Some(2000);
    const RESERVE_ROUNDS: Option<u32> = Some(2000);
    const BURST: Option<Burst> = Some(Burst::WhileTargeting);
    const AIM_HEIGHT: Option<f32> = Some(0.15);
    const SPREAD: Option<f32> = Some(15.0);
    const RECOIL: Option<f32> = Some(0.0);
}

struct Support;

impl EntityDef for Support {
    type Kind = kind::Pelican;
    const BASE: PelicanId = pelican::TRANSPORT;
    const MODEL_FROM: Option<ResourceId> = Some(entity::PELICAN_GUNSHIP);
}

impl PelicanDef for Support {
    const TURRET: Option<Use<PelicanTurretId>> = Some(own(&Gatling));
    const HOLD: Option<Duration> = Some(Duration::from_secs(90));
    const ORBIT: Option<Orbit> = Some(Orbit { radius: 40.0, height: 60.0 });
    const FACE_TARGET: Option<bool> = Some(true);
}

struct CallSupport;

#[register]
impl StratagemDef for CallSupport {
    type Kind = kind::Pelican;
    const NAME: &'static str = "pelican_gatling_support";
    const BASE: StratagemId = stratagem::EXO45_PATRIOT;
    const TITLE: Option<&'static str> = Some("Pelican Gatling Support");
    const DESCRIPTION: Option<&'static str> = Some("A Pelican that circles the beacon and fires at nearby enemies.");
    const CODE: Option<&'static [Direction]> = Some(&[Left, Down, Left, Left, Up, Up]);
    const COOLDOWN: Option<Duration> = Some(Duration::from_secs(300));
    const USES: Option<Uses> = Some(Uses::times(4));
    /// The base is a vehicle, and these are its own.
    const CATEGORY: Option<Category> = Some(Category::Offensive);
    const BEACON: Option<Beacon> = Some(Beacon::Red);
    const TRAITS: Option<Traits> = Some(Traits::CROWD_CONTROL.and(Traits::ARMOR_PIERCING));
    /// The mission loads that weapon for it, and with it the round's effects and sounds.
    const LOADS_ITEM: Option<ItemId> = Some(item::MG206_HEAVY_MACHINE_GUN);
}

impl PelicanStratagemDef for CallSupport {
    const PELICAN: Use<PelicanId> = own(&Support);
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
