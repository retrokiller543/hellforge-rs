//! Adds what the other arsenal mods use, under the names that the `arsenal` library has for it.

use hellforge::vanilla::{damage, projectile};
use hellforge::{Init, Mod, Result, define};

define! {
    SlugDamage: Damage(damage::LAS58_TALON) {
        scale: 3.0,
    }

    #[register]
    Slug: Projectile(projectile::MG206_HEAVY_MACHINE_GUN) {
        name: arsenal::SLUG.name(),
        damage: own(SlugDamage),
        velocity: 400.0,
    }
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
