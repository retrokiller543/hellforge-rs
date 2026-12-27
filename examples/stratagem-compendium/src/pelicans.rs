//! Pelican Gatling, Cannon, EMS and Gas Support: a Pelican that circles the beacon for 90 seconds and fires at enemies.

use hellforge::define;
use hellforge::vanilla::{damage, entity, explosion, item, pelican, projectile, stratagem, tag};

use crate::{Compendium, icons, order};

define! {
    variants {
        Gatling {
            id: "pelican_gatling",
            title: "Pelican Gatling Support",
            description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds and bombards \
                          nearby enemies with its high fire rate machine gun.",
            code: [Left, Down, Left, Left, Up, Up],
            icon: icons::PELICAN_GATLING_SUPPORT,
            uses: 4,
            traits: [CROWD_CONTROL, ARMOR_PIERCING],
            copy: [
                entity::GATLING_SENTRY => ProjectileWeapon::FIRE_RATE,
                entity::MG206_HEAVY_MACHINE_GUN => ProjectileWeapon::CASINGS,
                entity::MG206_HEAVY_MACHINE_GUN => ProjectileWeapon::FIRING_SOUNDS,
            ],
            loads_item: item::MG206_HEAVY_MACHINE_GUN, // it has the round
            editor_page: stratagem::AG16_GATLING_SENTRY,
            editor_entity: entity::GATLING_SENTRY,
        }
        Cannon {
            id: "pelican_cannon",
            title: "Pelican Cannon Support",
            description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds, firing its \
                          autocannon bursts and turning to face its target.",
            code: [Left, Down, Left, Up, Left, Up],
            icon: icons::PELICAN_CANNON_SUPPORT,
            uses: 3,
            traits: [ANTI_TANK, EXPLOSIVE],
            editor_page: stratagem::AAC8_AUTOCANNON_SENTRY,
            editor_entity: entity::AAC8_AUTOCANNON_SENTRY,
        }
        // The rounds of these two explode, as slowly as a mortar fires and with its sound.
        Ems {
            id: "pelican_ems",
            title: "Pelican EMS Support",
            description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds and assists \
                          Helldivers with EMS shells to modify enemy behaviour. Stunning enemies around the impact of \
                          each shell.",
            code: [Left, Down, Left, Right, Left, Down],
            icon: icons::PELICAN_EMS_SUPPORT,
            uses: 4,
            traits: [STUN],
            impact: explosion::AM23_EMS_MORTAR_SENTRY_EXPIRY,
            fire_rate: 30.0,
            copy: [entity::AM23_EMS_MORTAR_SENTRY => ProjectileWeapon::FIRING_SOUNDS],
            loads_item: item::MG206_HEAVY_MACHINE_GUN,
            editor_page: stratagem::AG16_GATLING_SENTRY,
            editor_entity: entity::GATLING_SENTRY,
        }
        Gas {
            id: "pelican_gas",
            title: "Pelican Gas Support",
            description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds and assists \
                          Helldivers with a gas bombardment, causing confusion and blindness in hit enemies.",
            code: [Left, Down, Left, Right, Down, Right],
            icon: icons::PELICAN_GAS_SUPPORT,
            uses: 4,
            traits: [GAS],
            impact: explosion::G4_GAS_DETONATION,
            fire_rate: 60.0,
            copy: [entity::AGM17_GAS_MORTAR_SENTRY => ProjectileWeapon::FIRING_SOUNDS],
            loads_item: item::MG206_HEAVY_MACHINE_GUN,
            editor_page: stratagem::AG16_GATLING_SENTRY,
            editor_entity: entity::GATLING_SENTRY,
        }
    }

    RoundDamage: Damage(damage::FRV_AND_5_OTHERS) for Gatling, Ems, Gas { // the MG-206 is one of the others
        name: concat!($id, "_round_damage"),
    }

    Round: Projectile(projectile::MG206_HEAVY_MACHINE_GUN) for Gatling, Ems, Gas {
        name: concat!($id, "_round"),
        damage: own(RoundDamage),
        impact: $impact,
    }

    Turret: PelicanTurret(pelican::TURRET) for Gatling, Ems, Gas {
        name: concat!($id, "_turret"),
        own_records: true,
        remove_tags: [tag::NO_KILL_CREDIT], // its kills count for the players
        projectile: own(Round),
        fire_rate: $fire_rate,
        burst: WhileTargeting,
        magazine: 2000,
        reserve_rounds: 2000,
        spread: 15.0,
        recoil: 0.0,
        aim_height: 0.15, // from 60 m up, the game's own aim goes over the target
        copy: $copy,
    }

    /// It keeps the autocannon that the game's Pelican has.
    Turret: PelicanTurret(pelican::TURRET) for Cannon {
        name: concat!($id, "_turret"),
        own_records: true,
        remove_tags: [tag::NO_KILL_CREDIT],
    }

    Support: Pelican(pelican::TRANSPORT) {
        name: $id,
        model_from: entity::PELICAN_GUNSHIP,
        turret: own(Turret),
        hold: Duration::from_secs(90),
        orbit: Orbit { radius: 40.0, height: 60.0 },
        face_target: true,
    }

    // Its base is a vehicle, which has another colour and is one per loadout.
    #[register(optional)]
    Call: PelicanStratagem(stratagem::EXO45_PATRIOT) {
        name: concat!($id, "_support"),
        title: $title,
        description: $description,
        heading: own(Compendium),
        order: order::OFFENSIVE,
        icon: $icon,
        code: $code,
        cooldown: Duration::from_mins(5),
        uses: Uses::times($uses),
        category: Offensive,
        beacon: Red,
        traits: $traits,
        loads_item: $loads_item,
        editor_page: $editor_page,
        editor_entities: [own(Turret) => $editor_entity],
        pelican: own(Support),
    }
}
