//! The MS-N223 Shredder Silo: one missile with the blast of a destroyed Cyborg Production Unit. Its targeting remote counts
//! down for 10 seconds before the launch.

use hellforge::define;
use hellforge::id::{PackageId, ResourceId};
use hellforge::vanilla::{explosion, silo, stratagem};

use crate::{Compendium, icons, order};

const DESCRIPTION: &str = "A silo that fits one single, tactical nuclear missile. Possible side effects include shell \
                           shock, mutation, and/or death. A laser targetting remote is provided.";

define! {
    /// It sounds like the countdown of the Launch ICBM objective.
    TenSeconds: Countdown {
        hold: Duration::from_secs(10),
        start_sound: SoundId(0x88AD_D4DA),
        sound_package: Package::Id(PackageId(0x20BD_EC2A_5106_5E1F)),
    }

    Missile: SiloMissile(silo::MISSILE) {
        name: "shredder_missile",
        own_records: true,
        // 10000 damage, 50 to 100 metres around.
        explosion: explosion::CYBORG_PRODUCTION_UNIT_ABILITY,
    }

    Remote: SiloRemote(silo::REMOTE) {
        name: "shredder_remote",
        title: "Shredder Silo Targeting Remote",
        own_records: true,
        countdown: own(TenSeconds),
    }

    Shredder: Silo(silo::SOLO_SILO) {
        name: "shredder_rack",
        title: "Shredder Silo",
        designation: "MS-N223",
        description: DESCRIPTION,
        own_records: true,
        missile: own(Missile),
        remote: own(Remote),
    }

    #[register(optional)]
    CallShredder: SiloStratagem(stratagem::MS11_SOLO_SILO) {
        name: "shredder_silo",
        title: "MS-N223 Shredder Silo", // the game does not put the designation of a silo before it
        description: DESCRIPTION,
        heading: own(Compendium),
        order: order::SUPPLY,
        icon: icons::SHREDDER_SILO,
        code: [Down, Up, Right, Up, Down, Down, Right],
        cooldown: Duration::from_mins(3),
        uses: Uses::times(1),
        editor_entities: [
            own(Missile) => ResourceId::new(silo::MISSILE.get()),
            own(Shredder) => ResourceId::new(silo::SOLO_SILO.get()),
        ],
        silo: own(Shredder),
    }
}
