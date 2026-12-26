//! A new weapon in the armory: a blue Liberator that fires the Talon's bolts, with a damage type of its own.
//!
//! It is HellForge's own `talon-liberator` example in Rust, whose `hellforge-data.json` this one's is adapted from
//! (MIT No Attribution). HellForge builds the model and the effects that the file describes from the player's game.

use hellforge::content::{DamageDef, Particles, ProjectileDef, Resource, Unit, Use, WeaponDef, WeaponIds, own};
use hellforge::fields::WeaponMagazine;
use hellforge::id::{DamageId, ItemId, ProjectileId, ResourceId};
use hellforge::vanilla::{item, projectile};
use hellforge::{Error, Init, Mod, Result, register};

struct LiberatorTalon;

#[register]
impl WeaponDef for LiberatorTalon {
    const BASE: ItemId = item::AR23_LIBERATOR;
    const UNIT: Resource<Unit> = Resource::new("retrokiller543/talon_liberator/rifle");
    const DESIGNATION: Option<&'static str> = Some("AR-23T");
    const NAME: Option<&'static str> = Some("Liberator Talon");
    const DESCRIPTION: Option<&'static str> = Some("A Liberator rebuilt around the LAS-58 Talon's bolt.");
    const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));
    const SOUNDS: Option<ItemId> = Some(item::LAS16_SICKLE);

    fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
        hf.set(entity, WeaponMagazine::CAPACITY, 60)
    }
}

struct Bolt;

impl ProjectileDef for Bolt {
    const BASE: ProjectileId = projectile::LAS58_TALON;
    const DAMAGE: Option<Use<DamageId>> = Some(own(&BoltDamage));
    const SPAWN_EFFECT: Option<Resource<Particles>> =
        Some(Resource::new("retrokiller543/talon_liberator/rifle/bolt_blue"));
    const FLIGHT_EFFECT: Option<Resource<Particles>> =
        Some(Resource::new("retrokiller543/talon_liberator/rifle/bolt_flight_blue"));
    const VELOCITY: Option<f32> = Some(900.0);
}

/// Without a base, so what is not here is 0.
struct BoltDamage;

impl DamageDef for BoltDamage {
    const STANDARD_DAMAGE: Option<i32> = Some(400);
    const DURABLE_DAMAGE: Option<i32> = Some(80);
    const ARMOR_PENETRATION: Option<[u32; 4]> = Some([3, 3, 3, 0]);
    const STAGGER: Option<u32> = Some(15);
}

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    hf.log(format_args!("the Liberator Talon is item {}", LiberatorTalon::ITEM));
    Ok(())
}
