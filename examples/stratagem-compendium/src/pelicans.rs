//! Pelican Gatling, Cannon, EMS and Gas Support: a Pelican that circles the beacon for 90 seconds and fires at enemies.

use std::time::Duration;

use hellforge::content::{
    Beacon, Burst, Category, DamageBuilder, Direction, EditorEntity, Icon, Orbit, PelicanBuilder,
    PelicanStratagemBuilder, PelicanTurretBuilder, ProjectileBuilder, Resource, Traits, Uses, own,
};
use hellforge::fields::ProjectileWeapon;
use hellforge::id::{ExplosionId, PelicanTurretId, ResourceId, StratagemId};
use hellforge::vanilla::{damage, entity, explosion, item, pelican, projectile, stratagem, tag};
use hellforge::{Error, Init, Mod};

use crate::{Compendium, icons, order};

pub struct Pelican {
    name: &'static str,
    pub title: &'static str,
    description: &'static str,
    code: [Direction; 6],
    icon: Resource<Icon>,
    uses: u16,
    traits: Traits,
    /// Without one it keeps the autocannon that the game's Pelican has.
    gun: Option<Gun>,
    /// The stratagem and the entity whose page it has in HellForge's editor.
    editor: (StratagemId, ResourceId),
}

/// All of them fire copies of the MG-206's round.
#[derive(Clone, Copy)]
enum Gun {
    Gatling,
    /// Its rounds explode, as slowly as a mortar fires and with its sound.
    Mortar {
        impact: ExplosionId,
        fire_rate: f32,
        sounds: ResourceId,
    },
}

const LIKE_GATLING: (StratagemId, ResourceId) = (stratagem::AG16_GATLING_SENTRY, entity::GATLING_SENTRY);
const LIKE_AUTOCANNON: (StratagemId, ResourceId) = (stratagem::AAC8_AUTOCANNON_SENTRY, entity::AAC8_AUTOCANNON_SENTRY);

use Direction::{Down, Left, Right, Up};

pub const ALL: [Pelican; 4] = [
    Pelican {
        name: "pelican_gatling",
        title: "Pelican Gatling Support",
        description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds and bombards \
                      nearby enemies with its high fire rate machine gun.",
        code: [Left, Down, Left, Left, Up, Up],
        icon: icons::PELICAN_GATLING_SUPPORT,
        uses: 4,
        traits: Traits::CROWD_CONTROL.and(Traits::ARMOR_PIERCING),
        gun: Some(Gun::Gatling),
        editor: LIKE_GATLING,
    },
    Pelican {
        name: "pelican_cannon",
        title: "Pelican Cannon Support",
        description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds, firing its \
                      autocannon bursts and turning to face its target.",
        code: [Left, Down, Left, Up, Left, Up],
        icon: icons::PELICAN_CANNON_SUPPORT,
        uses: 3,
        traits: Traits::ANTI_TANK.and(Traits::EXPLOSIVE),
        gun: None,
        editor: LIKE_AUTOCANNON,
    },
    Pelican {
        name: "pelican_ems",
        title: "Pelican EMS Support",
        description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds and assists \
                      Helldivers with EMS shells to modify enemy behaviour. Stunning enemies around the impact of each \
                      shell.",
        code: [Left, Down, Left, Right, Left, Down],
        icon: icons::PELICAN_EMS_SUPPORT,
        uses: 4,
        traits: Traits::STUN,
        gun: Some(Gun::Mortar {
            impact: explosion::AM23_EMS_MORTAR_SENTRY_EXPIRY,
            fire_rate: 30.0,
            sounds: entity::AM23_EMS_MORTAR_SENTRY,
        }),
        editor: LIKE_GATLING,
    },
    Pelican {
        name: "pelican_gas",
        title: "Pelican Gas Support",
        description: "Calls down a Pelican for close air support. Hovers around the beacon for 90 seconds and assists \
                      Helldivers with a gas bombardment, causing confusion and blindness in hit enemies.",
        code: [Left, Down, Left, Right, Down, Right],
        icon: icons::PELICAN_GAS_SUPPORT,
        uses: 4,
        traits: Traits::GAS,
        gun: Some(Gun::Mortar {
            impact: explosion::G4_GAS_DETONATION,
            fire_rate: 60.0,
            sounds: entity::AGM17_GAS_MORTAR_SENTRY,
        }),
        editor: LIKE_GATLING,
    },
];

pub fn add(hf: &Mod<Init>, pelican: &Pelican) -> Result<StratagemId, Error> {
    let name = pelican.name;

    let turret = add_turret(hf, pelican)?;
    let support = PelicanBuilder::new(name, pelican::TRANSPORT)
        .model_from(entity::PELICAN_GUNSHIP)
        .turret(turret)
        .hold(Duration::from_secs(90))
        .orbit(Orbit { radius: 40.0, height: 60.0 })
        .face_target(true);
    let support = hf.add_entity(&support)?;

    let (page, like) = pelican.editor;
    // Its base is a vehicle, which has another colour and is one per loadout.
    let mut call = PelicanStratagemBuilder::new(format!("{name}_support"), stratagem::EXO45_PATRIOT, support)
        .title(pelican.title)
        .description(pelican.description)
        .heading(own(&Compendium))
        .order(order::OFFENSIVE)
        .icon(pelican.icon)
        .code(pelican.code)
        .cooldown(Duration::from_mins(5))
        .uses(Uses::times(pelican.uses))
        .category(Category::Offensive)
        .beacon(Beacon::Red)
        .traits(pelican.traits)
        .editor_page(page)
        .editor_entities([EditorEntity::new(turret.into(), like)]);
    if pelican.gun.is_some() {
        call = call.loads_item(item::MG206_HEAVY_MACHINE_GUN); // it has the round
    }
    hf.add(&call)
}

/// The turret on its chin. Without the tag its kills count for the players.
fn add_turret(hf: &Mod<Init>, pelican: &Pelican) -> Result<PelicanTurretId, Error> {
    let name = pelican.name;
    let turret = PelicanTurretBuilder::new(format!("{name}_turret"), pelican::TURRET)
        .own_records(true)
        .remove_tags([tag::NO_KILL_CREDIT]);
    let Some(gun) = pelican.gun else { return hf.add_entity(&turret) };

    let damage = DamageBuilder::new(format!("{name}_round_damage")).base(damage::FRV_AND_5_OTHERS); // and the MG-206
    let round =
        ProjectileBuilder::new(format!("{name}_round"), projectile::MG206_HEAVY_MACHINE_GUN).damage(hf.add(&damage)?);
    let turret = turret
        .burst(Burst::WhileTargeting)
        .magazine(2000)
        .reserve_rounds(2000)
        .spread(15.0)
        .recoil(0.0)
        .aim_height(0.15); // from 60 m up, the game's own aim goes over the target
    match gun {
        Gun::Gatling => {
            let turret = hf.add_entity(&turret.projectile(hf.add(&round)?))?;
            hf.copy(turret.into(), entity::GATLING_SENTRY, ProjectileWeapon::FIRE_RATE)?;
            hf.copy_all(turret.into(), entity::MG206_HEAVY_MACHINE_GUN, ProjectileWeapon::CASINGS)?;
            hf.copy_all(turret.into(), entity::MG206_HEAVY_MACHINE_GUN, ProjectileWeapon::FIRING_SOUNDS)?;
            Ok(turret)
        }
        Gun::Mortar { impact, fire_rate, sounds } => {
            let round = hf.add(&round.impact(impact))?;
            let turret = hf.add_entity(&turret.projectile(round).fire_rate(fire_rate))?;
            hf.copy_all(turret.into(), sounds, ProjectileWeapon::FIRING_SOUNDS)?;
            Ok(turret)
        }
    }
}
