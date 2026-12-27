//! The Orbital Gas and EMS Barrages: the 120mm HE Barrage with the shells of the Orbital Gas and EMS Strikes.

use std::time::Duration;

use hellforge::content::{
    DamageBuilder, Direction, EntityBuilder, Icon, Payload, ProjectileBuilder, Resource, StratagemBuilder, Traits, own,
};
use hellforge::fields::Bombardment;
use hellforge::id::{PackageId, ProjectileId, ResourceId, StratagemId};
use hellforge::vanilla::{damage, stratagem};
use hellforge::{Error, Init, Mod};

use crate::{Compendium, icons, order};

/// What the 120mm HE Barrage calls in. HellForge has no name for it, nor for the shells and packages here.
const BARRAGE_120MM: ResourceId = ResourceId::new(0x2D3B_D00B_1ED4_11B1);
const GAS_SHELL: ProjectileId = ProjectileId(197);
const EMS_SHELL: ProjectileId = ProjectileId(74);
/// They have the shells of the two strikes, with their clouds and fields.
pub const GAS_PACKAGE: PackageId = PackageId(0x6369_8167_37A3_6A40);
pub const EMS_PACKAGE: PackageId = PackageId(0x1E6C_958B_9556_8DD7);

pub struct Barrage {
    name: &'static str,
    pub title: &'static str,
    description: &'static str,
    code: [Direction; 6],
    icon: Resource<Icon>,
    /// Besides those of every barrage.
    effect: Traits,
    shell: ProjectileId,
}

use Direction::{Down, Left, Right, Up};

pub const ALL: [Barrage; 2] = [
    Barrage {
        name: "orbital_gas_barrage",
        title: "Orbital Gas Barrage",
        description: "A prolonged caustic barrage, spreading corrosive gas over a large area. Causes confusion and \
                      blindness on those affected. Breathing it in is not advised.",
        code: [Right, Right, Down, Left, Down, Left],
        icon: icons::ORBITAL_GAS_BARRAGE,
        effect: Traits::GAS,
        shell: GAS_SHELL,
    },
    Barrage {
        name: "orbital_ems_barrage",
        title: "Orbital EMS Barrage",
        description: "A prolonged \"compliance barrage\" to modify enemy behavior in a wide area. Stuns enemies in a \
                      large area.",
        code: [Right, Down, Up, Right, Left, Down],
        icon: icons::ORBITAL_EMS_BARRAGE,
        effect: Traits::STUN,
        shell: EMS_SHELL,
    },
];

pub fn add(hf: &Mod<Init>, barrage: &Barrage) -> Result<StratagemId, Error> {
    let name = barrage.name;

    let damage = DamageBuilder::new(format!("{name}_shell_damage")).base(damage::ORBITAL_AIRBURST_STRIKE_AND_3_OTHERS);
    let damage = hf.add(&damage)?;
    let shell = hf.add(&ProjectileBuilder::new(format!("{name}_shell"), barrage.shell).damage(damage))?;

    let bombardment = hf.add(&EntityBuilder::new(format!("{name}_bombardment"), BARRAGE_120MM).own_records(true))?;
    // It fires these in turn, and the 120mm HE Barrage has three as well.
    for turn in 0..3 {
        hf.set(bombardment, Bombardment::SHELLS.at(turn), shell.0)?;
    }

    let call = StratagemBuilder::new(name, stratagem::ORBITAL_120MM_BARRAGE)
        .title(barrage.title)
        .description(barrage.description)
        .heading(own(&Compendium))
        .order(order::OFFENSIVE)
        .icon(barrage.icon)
        .code(barrage.code)
        .cooldown(Duration::from_secs(60))
        .traits(Traits::ORBITAL | Traits::ANTI_TANK | barrage.effect)
        .payload(Payload::direct(bombardment.into()));
    hf.add(&call)
}
