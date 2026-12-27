//! The Expendable Cluster, Gas and EMS: launchers with one shot, which come down in pairs as the EAT-17 does.

use hellforge::define;
use hellforge::id::ResourceId;
use hellforge::vanilla::{damage, entity, explosion, projectile, stratagem};

use crate::{Compendium, icons, order};

/// What a hellpod brings of the EAT-17: a rack with two. HellForge has no name for it.
const EAT17_RACK: ResourceId = ResourceId::new(0x0DC7_A183_42B6_2BEC);

define! {
    variants {
        // The round of the RL-77 bursts into 25 bomblets near its target.
        Cluster {
            id: "eat_cluster",
            title: "Expendable Cluster",
            designation: "EAT-77",
            description: "A single-use weapon that comes down in pairs. Explodes into a cluster of lesser explosions upon \
                          impact.",
            code: [Down, Down, Left, Down, Left],
            icon: icons::EAT_CLUSTER,
            round: projectile::RL77_AIRBURST_ROCKET_LAUNCHER,
            damage: damage::RL77_AIRBURST_ROCKET_LAUNCHER_AND_1_OTHER,
            package: PackageId(0xF764_6E79_610C_124D), // the round's
        }
        Gas {
            id: "eat_gas",
            title: "Expendable Gas",
            designation: "EAT-40",
            description: "A single-use weapon that comes down in pairs. Outfitted with a caustic warhead that causes \
                          confusion and blindness in those affected.",
            code: [Down, Down, Left, Down, Right],
            icon: icons::EAT_GAS,
            effect: GAS,
            round: projectile::EAT17_EXPENDABLE_ANTITANK,
            damage: damage::EAT17_EXPENDABLE_ANTITANK,
            scale: 0.25,
            impact: explosion::ORBITAL_GAS_STRIKE_SHELL_IMPACT,
        }
        Ems {
            id: "eat_ems",
            title: "Expendable EMS",
            designation: "EAT-23",
            description: "A single-use \"compliance weapon\" that comes down in pairs and modifies enemy behaviour. The \
                          EMS warhead stuns targets within the impact radius.",
            code: [Down, Down, Left, Right, Right],
            icon: icons::EAT_EMS,
            effect: STUN,
            round: projectile::EAT17_EXPENDABLE_ANTITANK,
            damage: damage::EAT17_EXPENDABLE_ANTITANK,
            scale: 0.25,
            impact: explosion::ORBITAL_EMS_STRIKE_SHELL_IMPACT,
        }
    }

    RoundDamage: Damage($damage) {
        name: concat!($id, "_damage"),
        scale: $scale,
    }

    Round: Projectile($round) {
        name: concat!($id, "_round"),
        damage: own(RoundDamage),
        impact: $impact,
    }

    Weapon: Entity(entity::EAT17_EXPENDABLE_ANTITANK) {
        name: concat!($id, "_weapon"),
        own_records: true,
        title: $title,
        designation: $designation,
        description: $description,
        set: [ProjectileWeapon::PROJECTILE => own(Round)],
    }

    Rack: Entity(EAT17_RACK) {
        name: concat!($id, "_rack"),
        own_records: true,
        title: $title,
        designation: $designation,
        description: $description,
        set: [HellpodRack::SLOT0_ITEM => own(Weapon), HellpodRack::SLOT1_ITEM => own(Weapon)],
    }

    #[register(optional)]
    Call: Stratagem(stratagem::EAT17_EXPENDABLE_ANTITANK) {
        name: $id,
        // The game does not put the designation of a rack before the title.
        title: concat!($designation, " ", $title),
        description: $description,
        heading: own(Compendium),
        order: order::SUPPLY,
        icon: $icon,
        code: $code,
        cooldown: Duration::from_secs(70),
        traits: [SUPPORT_WEAPON, HELLPOD, ANTI_TANK, EXPENDABLE, $effect],
        payload: Payload::hellpod(own(Rack)),
        editor_entities: [own(Weapon) => entity::EAT17_EXPENDABLE_ANTITANK, own(Rack) => EAT17_RACK],
        loads_packages: [$package],
    }
}
