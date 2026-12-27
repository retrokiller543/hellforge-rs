//! The difficulty level after the game's last.

use std::any::{TypeId, type_name};
use std::borrow::Cow;
use std::ffi::{CStr, CString};
use std::num::NonZeroU32;
use std::ptr;
use std::time::Duration;

use hellforge_sys as sys;

use super::add::{c_name, c_text, call, check_name_of, check_title, name_or, positive_up_to, valid};
use super::enemies::above_zero;
use super::kinds::content;
use super::reason::InvalidReason;
use super::resource::UNIT_NAME;
use super::{Icon, Resource, Use};
use crate::id::{DifficultyLevel, StratagemId};
use crate::module::api_fn;
use crate::{Error, Init, Mod};

/// What is special about the missions of a [`DifficultyDef`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum MissionRule {
    /// Every mission is two in one: it also has the main objectives of another that the game offers beside it.
    TwoInOne = sys::HF_DIFFICULTY_SECOND_PRIMARY,
    /// There are no Eradicate missions. Their objective can still be the second of [two](Self::TwoInOne).
    NoEradicate = sys::HF_DIFFICULTY_NO_ERADICATE,
    /// There are no Rapid Acquisition missions.
    NoRapidAcquisition = sys::HF_DIFFICULTY_NO_RAPID_ACQUISITION,
    /// There are no Blitz missions.
    NoBlitz = sys::HF_DIFFICULTY_NO_BLITZ,
    /// Every mission has the radar station that reveals the map, marked from the start.
    Radar = sys::HF_DIFFICULTY_RADAR,
    /// Mega cities have fortresses and mega nests too.
    CityStrongholds = sys::HF_DIFFICULTY_CITY_STRONGHOLDS,
    /// Every operation in a city starts with a Launch ICBM mission of three silos.
    CityIcbm = sys::HF_DIFFICULTY_CITY_ICBM,
    /// The shells of the SEAF Artillery are Explosive, High-Yield Explosive and Mini Nuke only.
    HeavyArtillery = sys::HF_DIFFICULTY_HEAVY_ARTILLERY,
}

content! {
    /// The difficulty level after Super Helldive, as HellForge gets it.
    ///
    /// A type with a [`DifficultyDef`] has it, and so does [`DifficultyBuilder`]. Implement it yourself for a type whose
    /// values are only known in the init function. A type has one of the two traits, not both.
    trait Difficulty;
    /// The difficulty level after Super Helldive, with settings that are known when the mod is built.
    ///
    /// It is a copy of level 10 with what is different here. The game has room for one, so only one mod in a session can add
    /// it.
    ///
    /// ```
    /// use std::num::NonZeroU32;
    /// use std::time::Duration;
    ///
    /// use hellforge::content::DifficultyDef;
    /// use hellforge::{mission_rules, register};
    ///
    /// struct HellForge;
    /// #[register]
    /// impl DifficultyDef for HellForge {
    ///     const TITLE: &'static str = "Hell Forge";
    ///     const ENCOUNTER_POINTS: Option<f32> = Some(1500.0);
    ///     const OPTIONAL_OBJECTIVES: Option<NonZeroU32> = NonZeroU32::new(8);
    ///     const MISSION_TIME: Option<Duration> = Some(Duration::from_mins(72));
    ///     mission_rules! { TwoInOne, NoBlitz, Radar }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// What HellForge does not take does not build:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::DifficultyDef};
    /// # struct Endless;
    /// impl DifficultyDef for Endless {
    ///     const TITLE: &'static str = "Endless";
    ///     const MAP_SCALE: Option<f32> = Some(3.0); // at most 2
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Endless); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// Players who have level 10 have this one too. They choose it on the war table, and friends need the same mod to join.
    ///
    /// Needs mod SDK 5.
    def DifficultyDef;
    /// A [`Difficulty`] whose settings are worked out in the init function: `DifficultyBuilder::new(name, title)`.
    builder DifficultyBuilder();
    name {
        /// Its name, after the mod's id, from which the item that unlocks it comes. Without one it is the name of the type.
        NAME name
    }
    identity {
        /// The name players see, which the game has in capitals.
        TITLE title
    }
    required {}
    text {}
    uses {
        /// A stratagem that every player has in every mission, beside Reinforce and Resupply. The game's own are not given when
        /// they have to be paid for, and the mod's log then says so.
        STRATAGEM stratagem: StratagemId;
    }
    lists {
        /// What is special about its missions: `mission_rules! { TwoInOne, Radar }`, with
        /// [`mission_rules!`](crate::mission_rules).
        MISSION_RULES mission_rules: MissionRule;
    }
    settings {
        /// Its icon in the difficulty bar, which the mod's data provides. Without it, it is Super Helldive's.
        ICON icon: Resource<Icon>;
        /// What patrols, drops and breaches can spend on enemies. Level 10 has 600. Above 0, at most 100000.
        ENCOUNTER_POINTS encounter_points: f32;
        /// What the guards of the map can spend. Level 10 has 600. Above 0, at most 100000.
        GUARD_POINTS guard_points: f32;
        /// The time between waves. Level 10 has 1.5 seconds. Above 0, at most a minute.
        SPAWNER_COOLDOWN spawner_cooldown: Duration;
        /// How often patrols come, times that of level 10. Above 0, at most 4.
        PATROL_FREQUENCY patrol_frequency: f32;
        /// How many enemies of patrols can be alive, times that of level 10. Above 0, at most 4.
        PATROL_CAP patrol_cap: f32;
        /// How many enemy outposts of each size there are, times that of level 10. Above 0, at most 8.
        OUTPOST_SCALE outpost_scale: f32;
        /// The radius of the map, times that of level 10. Above 0, at most 2.
        MAP_SCALE map_scale: f32;
        /// How many optional objectives a mission has. Level 10 has 4. With the major ones, at most 18.
        OPTIONAL_OBJECTIVES optional_objectives: NonZeroU32;
        /// How many secondary objectives a mission has. Level 10 has 1. At most 8.
        MAJOR_OBJECTIVES major_objectives: NonZeroU32;
        /// How long a mission lasts, from 1 to 75 minutes. Without it, each has its own time, which is mostly 40.
        MISSION_TIME mission_time: Duration;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, UNIT_NAME);
        check_title(Some(T::TITLE));
        check_enemies(T::ENCOUNTER_POINTS, T::GUARD_POINTS, T::SPAWNER_COOLDOWN);
        check_scales([T::PATROL_FREQUENCY, T::PATROL_CAP], T::OUTPOST_SCALE, T::MAP_SCALE);
        check_mission(T::OPTIONAL_OBJECTIVES, T::MAJOR_OBJECTIVES, T::MISSION_TIME);
    }
}

const fn check_enemies(
    encounter: Option<f32>,
    guard: Option<f32>,
    cooldown: Option<Duration>,
) -> Result<(), InvalidReason> {
    if !above_zero(encounter, 100_000.0) || !above_zero(guard, 100_000.0) {
        return Err(InvalidReason::DifficultyPoints);
    }
    match cooldown {
        Some(cooldown) if !positive_up_to(cooldown, 60) => Err(InvalidReason::DifficultyCooldown),
        _ => Ok(()),
    }
}

const fn check_scales(
    [frequency, cap]: [Option<f32>; 2],
    outposts: Option<f32>,
    map: Option<f32>,
) -> Result<(), InvalidReason> {
    if !above_zero(frequency, 4.0) || !above_zero(cap, 4.0) {
        return Err(InvalidReason::DifficultyPatrols);
    }
    if !above_zero(outposts, 8.0) {
        return Err(InvalidReason::DifficultyOutposts);
    }
    if !above_zero(map, 2.0) {
        return Err(InvalidReason::DifficultyMap);
    }
    Ok(())
}

const fn number(count: Option<NonZeroU32>) -> u32 {
    match count {
        Some(count) => count.get(),
        None => 0,
    }
}

const fn check_mission(
    optional: Option<NonZeroU32>,
    major: Option<NonZeroU32>,
    time: Option<Duration>,
) -> Result<(), InvalidReason> {
    let (optional, major) = (number(optional), number(major));
    if major > 8 || optional > 18 - major {
        return Err(InvalidReason::DifficultyObjectives);
    }
    match time {
        Some(time) if time.as_secs() < 60 || !positive_up_to(time, 75 * 60) => Err(InvalidReason::DifficultyTime),
        _ => Ok(()),
    }
}

pub(super) fn difficulty(hf: &Mod<Init>, it: &(impl Difficulty + ?Sized)) -> Result<DifficultyLevel, Error> {
    let name = name_or(it.name(), it.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    valid(name, check_title(Some(it.title())))?;
    valid(name, check_enemies(it.encounter_points(), it.guard_points(), it.spawner_cooldown()))?;
    valid(name, check_scales([it.patrol_frequency(), it.patrol_cap()], it.outpost_scale(), it.map_scale()))?;
    valid(name, check_mission(it.optional_objectives(), it.major_objectives(), it.mission_time()))?;
    let _ = hf.require("add_difficulty", 5, api_fn!(hf, add_difficulty))?;
    let stratagem = it.stratagem().map(|stratagem| stratagem.id(hf)).transpose()?;
    let title = c_text(it.title());
    let icon: Option<CString> = it.icon().map(|icon| c_text(icon.name()));
    let rules = it.mission_rules().unwrap_or_default();
    // What is left out is 0, which is level 10's.
    call!(
        hf,
        add_difficulty,
        5,
        HfDifficulty {
            name: c_name.as_ptr(),
            title: title.as_ptr(),
            description: ptr::null(),
            encounter_points: it.encounter_points().unwrap_or(0.0),
            guardforce_points: it.guard_points().unwrap_or(0.0),
            spawner_cooldown: it.spawner_cooldown().map_or(0.0, |cooldown| cooldown.as_secs_f32()),
            icon: icon.as_deref().map_or(ptr::null(), CStr::as_ptr),
            map_scale: it.map_scale().unwrap_or(0.0),
            optional_objectives: number(it.optional_objectives()),
            major_objectives: number(it.major_objectives()),
            outpost_scale: it.outpost_scale().unwrap_or(0.0),
            mission_minutes: it.mission_time().map_or(0.0, |time| time.as_secs_f32() / 60.0),
            flags: rules.iter().fold(0, |flags, &rule| flags | rule as u32),
            patrol_frequency: it.patrol_frequency().unwrap_or(0.0),
            patrol_cap: it.patrol_cap().unwrap_or(0.0),
            mission_stratagem: stratagem.map_or(0, |StratagemId(id)| id),
        }
    )
    .map(DifficultyLevel)
}
