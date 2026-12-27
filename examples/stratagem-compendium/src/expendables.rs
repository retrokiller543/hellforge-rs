//! The EAT-77 Cluster, EAT-40 Gas and EAT-23 EMS: launchers with one shot, which come down in pairs as the EAT-17 does.

use std::time::Duration;

use hellforge::content::{
    DamageBuilder, Direction, EditorEntity, EntityBuilder, Icon, Payload, ProjectileBuilder, Resource,
    StratagemBuilder, Traits, own,
};
use hellforge::fields::{HellpodRack, ProjectileWeapon};
use hellforge::id::{DamageId, ExplosionId, PackageId, ProjectileId, ResourceId, StratagemId};
use hellforge::vanilla::{damage, entity, explosion, projectile, stratagem};
use hellforge::{Error, Init, Mod};

use crate::{Compendium, icons, order};

/// What a hellpod brings of the EAT-17: a rack with two. HellForge has no name for it.
const EAT17_RACK: ResourceId = ResourceId::new(0x0DC7_A183_42B6_2BEC);
/// It has the round of the RL-77, which the Cluster fires.
pub const RL77_PACKAGE: PackageId = PackageId(0xF764_6E79_610C_124D);

const EAT17_TRAITS: Traits = Traits::SUPPORT_WEAPON.and(Traits::HELLPOD).and(Traits::ANTI_TANK).and(Traits::EXPENDABLE);

pub struct Launcher {
    name: &'static str,
    pub title: &'static str,
    designation: &'static str,
    description: &'static str,
    code: [Direction; 5],
    icon: Resource<Icon>,
    traits: Traits,
    round: ProjectileId,
    damage: DamageId,
    /// Times the damage.
    scale: f32,
    /// Where it hits, if not the round's own.
    impact: Option<ExplosionId>,
}

use Direction::{Down, Left, Right};

pub const ALL: [Launcher; 3] = [
    // The round of the RL-77 bursts into 25 bomblets near its target.
    Launcher {
        name: "eat_cluster",
        title: "Expendable Cluster",
        designation: "EAT-77",
        description: "A single-use weapon that comes down in pairs. Explodes into a cluster of lesser explosions upon \
                      impact.",
        code: [Down, Down, Left, Down, Left],
        icon: icons::EAT_CLUSTER,
        traits: EAT17_TRAITS,
        round: projectile::RL77_AIRBURST_ROCKET_LAUNCHER,
        damage: damage::RL77_AIRBURST_ROCKET_LAUNCHER_AND_1_OTHER,
        scale: 1.0,
        impact: None,
    },
    Launcher {
        name: "eat_gas",
        title: "Expendable Gas",
        designation: "EAT-40",
        description: "A single-use weapon that comes down in pairs. Outfitted with a caustic warhead that causes \
                      confusion and blindness in those affected.",
        code: [Down, Down, Left, Down, Right],
        icon: icons::EAT_GAS,
        traits: EAT17_TRAITS.and(Traits::GAS),
        round: projectile::EAT17_EXPENDABLE_ANTITANK,
        damage: damage::EAT17_EXPENDABLE_ANTITANK,
        scale: 0.25,
        impact: Some(explosion::ORBITAL_GAS_STRIKE_SHELL_IMPACT),
    },
    Launcher {
        name: "eat_ems",
        title: "Expendable EMS",
        designation: "EAT-23",
        description: "A single-use \"compliance weapon\" that comes down in pairs and modifies enemy behaviour. The EMS \
                      warhead stuns targets within the impact radius.",
        code: [Down, Down, Left, Right, Right],
        icon: icons::EAT_EMS,
        traits: EAT17_TRAITS.and(Traits::STUN),
        round: projectile::EAT17_EXPENDABLE_ANTITANK,
        damage: damage::EAT17_EXPENDABLE_ANTITANK,
        scale: 0.25,
        impact: Some(explosion::ORBITAL_EMS_STRIKE_SHELL_IMPACT),
    },
];

pub fn add(hf: &Mod<Init>, launcher: &Launcher) -> Result<StratagemId, Error> {
    let &Launcher { name, title, designation, description, .. } = launcher;

    let damage = hf.add(&DamageBuilder::new(format!("{name}_damage")).base(launcher.damage).scale(launcher.scale))?;
    let mut round = ProjectileBuilder::new(format!("{name}_round"), launcher.round).damage(damage);
    if let Some(impact) = launcher.impact {
        round = round.impact(impact);
    }
    let round = hf.add(&round)?;

    let entity = |part: &str, base| {
        EntityBuilder::new(format!("{name}_{part}"), base)
            .own_records(true)
            .title(title)
            .designation(designation)
            .description(description)
    };
    let weapon = hf.add(&entity("weapon", entity::EAT17_EXPENDABLE_ANTITANK))?;
    hf.set(weapon, ProjectileWeapon::PROJECTILE, round.0)?;
    let rack = hf.add(&entity("rack", EAT17_RACK))?;
    hf.set(rack, HellpodRack::SLOT0_ITEM, weapon.get())?;
    hf.set(rack, HellpodRack::SLOT1_ITEM, weapon.get())?;

    let call = StratagemBuilder::new(name, stratagem::EAT17_EXPENDABLE_ANTITANK)
        // The game does not put the designation of a rack before the title.
        .title(format!("{designation} {title}"))
        .description(description)
        .heading(own(&Compendium))
        .order(order::SUPPLY)
        .icon(launcher.icon)
        .code(launcher.code)
        .cooldown(Duration::from_secs(70))
        .traits(launcher.traits)
        .payload(Payload::hellpod(rack.into()))
        .editor_entities([
            EditorEntity::new(weapon.into(), entity::EAT17_EXPENDABLE_ANTITANK),
            EditorEntity::new(rack.into(), EAT17_RACK),
        ]);
    hf.add(&call)
}
