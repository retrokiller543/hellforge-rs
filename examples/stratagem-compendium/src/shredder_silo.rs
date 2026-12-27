//! The MS-N223 Shredder Silo: one missile with the blast of a destroyed Cyborg Production Unit. Its targeting remote counts
//! down for 10 seconds before the launch.

use std::time::Duration;

use hellforge::content::{
    CountdownDef, EntityDef, Icon, Package, Resource, SiloDef, SiloMissileDef, SiloRemoteDef, SiloStratagemDef,
    StratagemDef, Use, Uses, kind, own, vanilla,
};
use hellforge::id::{
    CountdownId, ExplosionId, HeadingId, PackageId, ResourceId, SiloId, SiloMissileId, SiloRemoteId, SoundId,
    StratagemId,
};
use hellforge::vanilla::{explosion, silo, stratagem};
use hellforge::{code, editor_entities};

use crate::{Compendium, icons, order};

const DESCRIPTION: &str = "A silo that fits one single, tactical nuclear missile. Possible side effects include shell \
                           shock, mutation, and/or death. A laser targetting remote is provided.";

struct TenSeconds;

/// It sounds like the countdown of the Launch ICBM objective.
impl CountdownDef for TenSeconds {
    const HOLD: Duration = Duration::from_secs(10);
    const START_SOUND: Option<SoundId> = Some(SoundId(0x88AD_D4DA));
    const SOUND_PACKAGE: Option<Package> = Some(Package::Id(PackageId(0x20BD_EC2A_5106_5E1F)));
}

struct Missile;

impl EntityDef for Missile {
    type Kind = kind::SiloMissile;
    const NAME: Option<&'static str> = Some("shredder_missile");
    const BASE: SiloMissileId = silo::MISSILE;
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl SiloMissileDef for Missile {
    /// 10000 damage, 50 to 100 metres around.
    const EXPLOSION: Option<Use<ExplosionId>> = Some(vanilla(explosion::CYBORG_PRODUCTION_UNIT_ABILITY));
}

struct Remote;

impl EntityDef for Remote {
    type Kind = kind::SiloRemote;
    const NAME: Option<&'static str> = Some("shredder_remote");
    const BASE: SiloRemoteId = silo::REMOTE;
    const TITLE: Option<&'static str> = Some("Shredder Silo Targeting Remote");
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl SiloRemoteDef for Remote {
    const COUNTDOWN: Option<Use<CountdownId>> = Some(own(&TenSeconds));
}

struct Shredder;

impl EntityDef for Shredder {
    type Kind = kind::Silo;
    const NAME: Option<&'static str> = Some("shredder_rack");
    const BASE: SiloId = silo::SOLO_SILO;
    const TITLE: Option<&'static str> = Some("Shredder Silo");
    const DESIGNATION: Option<&'static str> = Some("MS-N223");
    const DESCRIPTION: Option<&'static str> = Some(DESCRIPTION);
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl SiloDef for Shredder {
    const MISSILE: Option<Use<SiloMissileId>> = Some(own(&Missile));
    const REMOTE: Option<Use<SiloRemoteId>> = Some(own(&Remote));
}

pub struct CallShredder;

impl StratagemDef for CallShredder {
    type Kind = kind::Silo;
    const NAME: &'static str = "shredder_silo";
    const BASE: StratagemId = stratagem::MS11_SOLO_SILO;
    /// The game does not put the designation of a silo before it.
    const TITLE: Option<&'static str> = Some("MS-N223 Shredder Silo");
    const DESCRIPTION: Option<&'static str> = Some(DESCRIPTION);
    const HEADING: Option<Use<HeadingId>> = Some(own(&Compendium));
    const ORDER: Option<i32> = Some(order::SUPPLY);
    const ICON: Option<Resource<Icon>> = Some(icons::SHREDDER_SILO);
    code! { Down, Up, Right, Up, Down, Down, Right }
    const COOLDOWN: Option<Duration> = Some(Duration::from_mins(3));
    const USES: Option<Uses> = Some(Uses::times(1));
    editor_entities! {
        own(&Missile) => ResourceId::new(silo::MISSILE.get()),
        own(&Shredder) => ResourceId::new(silo::SOLO_SILO.get()),
    }
}

impl SiloStratagemDef for CallShredder {
    const SILO: Use<SiloId> = own(&Shredder);
}
