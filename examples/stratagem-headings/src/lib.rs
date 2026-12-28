//! Lists the game's Eagles and orbital strikes under headings of their own in the stratagem selection.

use hellforge::content::own;
use hellforge::id::StratagemId;
use hellforge::vanilla::stratagem;
use hellforge::{Init, Mod, Result, define};

define! {
    Eagles: Heading {
        name: "eagles",
        title: "Eagles",
        order: 10,
    }

    Orbitals: Heading {
        name: "orbitals",
        title: "Orbitals",
        order: 20,
    }
}

const EAGLES: [StratagemId; 3] =
    [stratagem::EAGLE_STRAFING_RUN, stratagem::EAGLE_AIRSTRIKE, stratagem::EAGLE_CLUSTER_BOMB];
const ORBITALS: [StratagemId; 3] =
    [stratagem::ORBITAL_PRECISION_STRIKE, stratagem::ORBITAL_GATLING_BARRAGE, stratagem::ORBITAL_RAILCANNON_STRIKE];

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    for (order, eagle) in (1..).zip(EAGLES) {
        hf.place_stratagem(eagle, own(&Eagles), order)?;
    }
    for (order, orbital) in (1..).zip(ORBITALS) {
        hf.place_stratagem(orbital, own(&Orbitals), order)?;
    }
    Ok(())
}
