//! Difficulty 11: twice the map, far more enemies and objectives, and two missions in one that last 72 minutes.
//!
//! It is HellForge's own `hell-forge` example in Rust (MIT No Attribution), without its icon.

use std::num::NonZeroU32;
use std::time::Duration;

use hellforge::content::{DifficultyDef, Use, vanilla};
use hellforge::id::StratagemId;
use hellforge::vanilla::stratagem;
use hellforge::{Init, Mod, Result, mission_rules, register};

struct HellForge;

#[register]
impl DifficultyDef for HellForge {
    const TITLE: &'static str = "Hell Forge";
    const ENCOUNTER_POINTS: Option<f32> = Some(1500.0);
    const GUARD_POINTS: Option<f32> = Some(1500.0);
    const SPAWNER_COOLDOWN: Option<Duration> = Some(Duration::from_secs(1));
    const PATROL_FREQUENCY: Option<f32> = Some(2.0);
    const PATROL_CAP: Option<f32> = Some(1.5);
    const OUTPOST_SCALE: Option<f32> = Some(3.0);
    const MAP_SCALE: Option<f32> = Some(2.0);
    const OPTIONAL_OBJECTIVES: Option<NonZeroU32> = NonZeroU32::new(8);
    const MAJOR_OBJECTIVES: Option<NonZeroU32> = NonZeroU32::new(2);
    const MISSION_TIME: Option<Duration> = Some(Duration::from_mins(72));
    const STRATAGEM: Option<Use<StratagemId>> = Some(vanilla(stratagem::M102_GUNNER_FRV));
    mission_rules! {
        TwoInOne,
        NoEradicate,
        NoRapidAcquisition,
        NoBlitz,
        Radar,
        CityStrongholds,
        CityIcbm,
        HeavyArtillery,
    }
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
