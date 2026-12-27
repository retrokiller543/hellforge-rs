//! The Orbital Gas and EMS Barrages: the 120mm HE Barrage with the shells of the Orbital Gas and EMS Strikes.

use hellforge::define;
use hellforge::id::ResourceId;
use hellforge::vanilla::{damage, stratagem};

use crate::{Compendium, icons, order};

/// What the 120mm HE Barrage calls in. HellForge has no name for it, nor for the shells and packages here.
const BARRAGE_120MM: ResourceId = ResourceId::new(0x2D3B_D00B_1ED4_11B1);

define! {
    variants {
        Gas {
            id: "orbital_gas_barrage",
            title: "Orbital Gas Barrage",
            description: "A prolonged caustic barrage, spreading corrosive gas over a large area. Causes confusion and \
                          blindness on those affected. Breathing it in is not advised.",
            code: [Right, Right, Down, Left, Down, Left],
            icon: icons::ORBITAL_GAS_BARRAGE,
            effect: GAS,
            shell: ProjectileId(197),
            package: PackageId(0x6369_8167_37A3_6A40), // the shell's cloud
        }
        Ems {
            id: "orbital_ems_barrage",
            title: "Orbital EMS Barrage",
            description: "A prolonged \"compliance barrage\" to modify enemy behavior in a wide area. Stuns enemies in a \
                          large area.",
            code: [Right, Down, Up, Right, Left, Down],
            icon: icons::ORBITAL_EMS_BARRAGE,
            effect: STUN,
            shell: ProjectileId(74),
            package: PackageId(0x1E6C_958B_9556_8DD7), // the shell's field
        }
    }

    ShellDamage: Damage(damage::ORBITAL_AIRBURST_STRIKE_AND_3_OTHERS) {
        name: concat!($id, "_shell_damage"),
    }

    Shell: Projectile($shell) {
        name: concat!($id, "_shell"),
        damage: own(ShellDamage),
    }

    Bombardment: Entity(BARRAGE_120MM) {
        name: concat!($id, "_bombardment"),
        own_records: true,
        // It fires these in turn, and the 120mm HE Barrage has three as well.
        set: [
            Bombardment::SHELLS.at(0) => own(Shell),
            Bombardment::SHELLS.at(1) => own(Shell),
            Bombardment::SHELLS.at(2) => own(Shell),
        ],
    }

    #[register(optional)]
    Call: Stratagem(stratagem::ORBITAL_120MM_BARRAGE) {
        name: $id,
        title: $title,
        description: $description,
        heading: own(Compendium),
        order: order::OFFENSIVE,
        icon: $icon,
        code: $code,
        cooldown: Duration::from_secs(60),
        traits: [ORBITAL, ANTI_TANK, $effect],
        payload: Payload::direct(own(Bombardment)),
        loads_packages: [$package],
    }
}
