//! Eleven new stratagems under a heading of their own: a port of the Stratagem Compendium, one of HellForge's own example
//! mods, which is in C (by SkyeShade, MIT No Attribution). The numbers, texts and images are the original's.
//!
//! It shows both ways to describe new content:
//!
//! - [`heavy_sentry`] and [`shredder_silo`] are one of a kind. Each part is a type with constants, which the compiler
//!   checks.
//! - [`pelicans`], [`barrages`] and [`expendables`] are families, whose members differ in a few values. Each is a table and
//!   a function that gives the values to builders.
//!
//! Each stratagem has weapons, rounds and damage of its own, so a change to one of the game's does not change it, nor the
//! other way around.

mod barrages;
mod expendables;
mod gun;
mod heavy_sentry;
mod pelicans;
mod shredder_silo;

use hellforge::content::HeadingDef;
use hellforge::id::{PackageId, StratagemId};
use hellforge::{Error, Init, Loader, Mod, Result, on, tracing};

mod data {
    hellforge::resources!(); // the names in hellforge-data.json
}
use data::icons;

struct Compendium;

impl HeadingDef for Compendium {
    const NAME: &'static str = "compendium";
    const TITLE: &'static str = "Stratagem Compendium";
}

/// The places under the heading, by colour: red, blue, green.
mod order {
    pub const OFFENSIVE: i32 = 0;
    pub const SUPPLY: i32 = 1;
    pub const DEFENSIVE: i32 = 2;
}

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    for pelican in &pelicans::ALL {
        report(pelican.title, pelicans::add(hf, pelican));
    }
    report("Heavy MG Sentry", hf.add(&heavy_sentry::CallHeavySentry));
    for barrage in &barrages::ALL {
        report(barrage.title, barrages::add(hf, barrage));
    }
    for launcher in &expendables::ALL {
        report(launcher.title, expendables::add(hf, launcher));
    }
    report("Shredder Silo", hf.add(&shredder_silo::CallShredder));
    heavy_sentry::init(hf)
}

/// The others still work when one is refused. With `#[register]`, the mod would not load. HellForge logs what it adds.
fn report(title: &str, added: Result<StratagemId, Error>) {
    if let Err(error) = added {
        tracing::error!("{title} was not added: {error}");
    }
}

/// The game loads what a stratagem calls in. These have what else some of them use: a round or a shell of another one.
const PACKAGES: [PackageId; 3] = [expendables::RL77_PACKAGE, barrages::GAS_PACKAGE, barrages::EMS_PACKAGE];

#[on(entities_ready)]
fn hold_packages(hf: &Mod<Loader>) {
    for package in PACKAGES {
        if let Err(error) = hf.load_package(package) {
            tracing::error!("package {package}: {error}");
        }
    }
}
