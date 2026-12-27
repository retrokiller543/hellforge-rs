//! Eleven new stratagems under a heading of their own: a port of the Stratagem Compendium, one of HellForge's own example
//! mods, which is in C (by SkyeShade, MIT No Attribution). The numbers, texts and images are the original's.
//!
//! [`heavy_sentry`] and [`shredder_silo`] are one of a kind. [`pelicans`], [`barrages`] and [`expendables`] are families,
//! whose members differ in a few values: the `variants` of their `define!`.
//!
//! Each stratagem has weapons, rounds and damage of its own, so a change to one of the game's does not change it, nor the
//! other way around. One that HellForge refuses is left out, and the others still work.

mod barrages;
mod expendables;
mod heavy_sentry;
mod pelicans;
mod shredder_silo;

use hellforge::{Init, Mod, Result, define};

mod data {
    hellforge::resources!(); // an icon for each picture in images
}
use data::icons;

define! {
    Compendium: Heading {
        name: "compendium",
        title: "Stratagem Compendium",
    }
}

/// The places under the heading, by colour: red, blue, green.
mod order {
    pub const OFFENSIVE: i32 = 0;
    pub const SUPPLY: i32 = 1;
    pub const DEFENSIVE: i32 = 2;
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
