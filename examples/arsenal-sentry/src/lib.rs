//! A sentry that fires the slugs of another mod, `arsenal-core`.

use hellforge::vanilla::{item, sentry, stratagem};
use hellforge::{Init, Mod, Result, define};

define! {
    SlugSentry: Sentry(sentry::AMG43_MACHINE_GUN) {
        title: "Slug Sentry",
        projectile: provided(arsenal::SLUG),
        fire_rate: 200.0,
    }

    #[register]
    CallSlugSentry: SentryStratagem(stratagem::AMG43_MACHINE_GUN_SENTRY) {
        name: "slug_sentry",
        title: "Slug Sentry",
        code: [Down, Up, Right, Right, Left, Left],
        loads_item: item::MG206_HEAVY_MACHINE_GUN, // it has the slug's effects and sounds
        heading: own(arsenal::Support),
        sentry: own(SlugSentry),
    }
}

/// Without `arsenal-core`, this adds nothing, and its row on the Mods page says to switch that on.
#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    hf.needs(arsenal::CORE)?;
    hf.log(format_args!("the slug is projectile {}", hf.provided(arsenal::SLUG)?));
    Ok(())
}
