//! A new stratagem: a silo whose missile has the blast of a destroyed Cyborg Production Unit. Its targeting remote counts
//! down for 10 seconds before the launch.
//!
//! Its numbers are those of the MS-N223 Shredder Silo in HellForge's own `stratagem-compendium` example (MIT No
//! Attribution).

use std::time::Duration;

use hellforge::content::{
    CountdownDef,
    Direction::{self, *},
    EntityDef, Package, SiloDef, SiloMissileDef, SiloRemoteDef, SiloStratagemDef, StratagemDef, Use, Uses, kind, own,
    vanilla,
};
use hellforge::id::{CountdownId, ExplosionId, SiloId, SiloMissileId, SiloRemoteId, SoundId, StratagemId};
use hellforge::vanilla::{silo, stratagem};
use hellforge::{Init, Mod, Result, register};

struct TenSeconds;

/// It sounds like the countdown of the Launch ICBM objective.
impl CountdownDef for TenSeconds {
    const HOLD: Duration = Duration::from_secs(10);
    const START_SOUND: Option<SoundId> = Some(SoundId(0x88AD_D4DA));
    const SOUND_PACKAGE: Option<Package> = Some(Package::Id(0x20BD_EC2A_5106_5E1F));
}

struct Missile;

impl EntityDef for Missile {
    type Kind = kind::SiloMissile;
    const BASE: SiloMissileId = silo::MISSILE;
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl SiloMissileDef for Missile {
    /// 10000 damage, 50 to 100 metres around. HellForge has no name for it.
    const EXPLOSION: Option<Use<ExplosionId>> = Some(vanilla(ExplosionId(293)));
}

struct Remote;

impl EntityDef for Remote {
    type Kind = kind::SiloRemote;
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
    const BASE: SiloId = silo::SOLO_SILO;
    const OWN_RECORDS: Option<bool> = Some(true);
}

impl SiloDef for Shredder {
    const MISSILE: Option<Use<SiloMissileId>> = Some(own(&Missile));
    const REMOTE: Option<Use<SiloRemoteId>> = Some(own(&Remote));
}

struct CallShredder;

#[register]
impl StratagemDef for CallShredder {
    type Kind = kind::Silo;
    const NAME: &'static str = "shredder_silo";
    const BASE: StratagemId = stratagem::MS11_SOLO_SILO;
    const TITLE: Option<&'static str> = Some("MS-N223 Shredder Silo");
    const DESCRIPTION: Option<&'static str> =
        Some("A silo with one tactical nuclear missile. Its remote counts down before the launch.");
    const CODE: Option<&'static [Direction]> = Some(&[Down, Up, Right, Up, Down, Down, Right]);
    const COOLDOWN: Option<Duration> = Some(Duration::from_secs(180));
    const USES: Option<Uses> = Some(Uses::times(1));
}

impl SiloStratagemDef for CallShredder {
    const SILO: Use<SiloId> = own(&Shredder);
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
