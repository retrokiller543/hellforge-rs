//! What the game's spawn director sends at the players.

use std::any::{TypeId, type_name};
use std::borrow::Cow;
use std::ffi::CString;
use std::ops::RangeInclusive;
use std::ptr;

use hellforge_sys as sys;

use super::Use;
use super::add::{c_name, c_text, check_name_of, name_or, own_name, valid};
use super::kinds::content;
use super::reason::InvalidReason;
use super::resource::{UNIT_NAME, check_name};
use super::values::Package;
use crate::id::*;
use crate::module::api_fn;
use crate::provided::OtherMod;
use crate::{Error, Init, Mod};

/// The factions whose enemies something is among: `Factions::TERMINIDS`, or several with [`and`](Self::and).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Factions(u32);

impl Factions {
    /// The bugs.
    pub const TERMINIDS: Self = Self(sys::HF_ENEMY_TERMINIDS);
    /// The bots.
    pub const AUTOMATONS: Self = Self(sys::HF_ENEMY_AUTOMATONS);
    /// The squids.
    pub const ILLUMINATE: Self = Self(sys::HF_ENEMY_ILLUMINATE);

    /// These and the others.
    pub const fn and(self, others: Self) -> Self {
        Self(self.0 | others.0)
    }
}

/// HellForge's buffer for the name of a group.
const GROUP_NAME: usize = 96;

/// The enemies that the game draws from when a squad asks for one of them, by weight.
///
/// The game's own are constants here, with what is in them. A mod's own is [`Group::own`], and one that several mods share
/// [`Group::of`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Group {
    name: &'static str,
    by: GroupBy,
}

/// Whose group it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum GroupBy {
    Game,
    /// The mod that uses it.
    Own,
    /// The mod with this id.
    Mod(&'static str),
}

impl Group {
    /// A group of the mod's own, which only the mod's squads ask for. Every enemy with this group is in it.
    ///
    /// # Panics
    ///
    /// When the name is empty, 96 bytes or longer, or has a NUL. In a `const`, that is a compile error.
    pub const fn own(name: &'static str) -> Self {
        Self::new(name, GroupBy::Own)
    }

    /// One of the game's that has no constant here, by the game's own name for it.
    ///
    /// Nothing checks that there is one. Panics as [`own`](Self::own) does.
    pub const fn vanilla(name: &'static str) -> Self {
        Self::new(name, GroupBy::Game)
    }

    /// A group that several mods share, named after one of them. Each has it from the same constant, that mod too:
    ///
    /// ```
    /// use hellforge::content::Group;
    /// use hellforge::provided::OtherMod;
    ///
    /// const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
    /// const BRUTES: Group = Group::of(CORE, "brutes");
    /// ```
    ///
    /// The game sends no squad whose group has no enemies, and HellForge says so only in the log. A mod that has none of its own
    /// in it [needs](Mod::needs) the one that does. The order of the two does not matter for the group.
    ///
    /// Panics as [`own`](Self::own) does, for the mod's id and the name together.
    pub const fn of(other: OtherMod, name: &'static str) -> Self {
        if name.len() + other.id().len() + 1 >= GROUP_NAME {
            panic!("{}", InvalidReason::NameTooLong.text());
        }
        Self::new(name, GroupBy::Mod(other.id()))
    }

    const fn new(name: &'static str, by: GroupBy) -> Self {
        if let Err(reason) = check_name(name, GROUP_NAME) {
            panic!("{}", reason.text());
        }
        Self { name, by }
    }

    /// HellForge does not put the mod's id before a group's name, as it does for other names.
    fn to_raw(self, hf: &Mod<Init>) -> Result<CString, Error> {
        match self.by {
            GroupBy::Game => Ok(c_text(self.name)),
            GroupBy::Own => own_name(hf, self.name, GROUP_NAME),
            GroupBy::Mod(id) => Ok(c_text(&format!("{id}:{}", self.name))),
        }
    }
}

macro_rules! names {
    ($type:ident: $($(#[$doc:meta])* $constant:ident = $name:literal;)*) => {
        impl $type {
            $($(#[$doc])* pub const $constant: Self = Self::vanilla($name);)*
        }
    };
}
names! { Group:
    /// Terminids: Scavengers.
    SCAVENGER = "Scavenger";
    /// Terminids: Bile Spitters.
    BILE_SPITTER = "Scav Spitter";
    /// Terminids: Pouncers.
    POUNCER = "Scav Predator";
    /// Terminids: Warriors and Hive Guards.
    WARRIOR = "Warrior";
    /// Terminids: Bile Warriors.
    BILE_WARRIOR = "Warrior Acid";
    /// Terminids: Hunters.
    HUNTER = "Hunter";
    /// Terminids: Brood Commanders and Alpha Commanders.
    BROOD_COMMANDER = "Brood Commander";
    /// Terminids: Chargers, Charger Behemoths and Spore Chargers.
    CHARGER = "Charger";
    /// Terminids: Bile Spewers.
    BILE_SPEWER = "Boomer";
    /// Terminids: Bile Titans.
    BILE_TITAN = "Strider";
    /// Terminids: Stalkers.
    STALKER = "Stalker";
    /// Terminids: Shriekers.
    SHRIEKER = "Shrieker";
    /// Terminids: Impalers.
    IMPALER = "Impaler";
    /// Terminids: Predator Stalkers.
    PREDATOR_STALKER = "Prowler";
    /// Terminids: Dragonroaches.
    DRAGONROACH = "Dragon";
    /// Terminids: Hive Lords.
    HIVE_LORD = "Hive Lord";
    /// Automatons: Troopers, and Raiders and Marauders of every sort.
    TROOPER = "Conscript";
    /// Automatons: Commissars.
    COMMISSAR = "Conscript Commander";
    /// Automatons: MG Raiders.
    MG_RAIDER = "Conscript MG";
    /// Automatons: Assault Raiders, with jump packs.
    ASSAULT_RAIDER = "Conscript Jump";
    /// Automatons: Rocket Raiders.
    ROCKET_RAIDER = "Conscript RPG";
    /// Automatons: Berserkers.
    BERSERKER = "Berserker";
    /// Automatons: Devastators of every sort.
    DEVASTATOR = "Soldier";
    /// Automatons: Heavy Devastators.
    HEAVY_DEVASTATOR = "Soldier MG";
    /// Automatons: Rocket Devastators.
    ROCKET_DEVASTATOR = "Soldier RPG";
    /// Automatons: Scout Striders of every sort.
    SCOUT_STRIDER = "Scout Walker";
    /// Automatons: Hulk Scorchers and Hulk Bruisers.
    HULK = "Lieutenant";
    /// Automatons: Annihilator, Shredder and Barrager Tanks.
    TANK = "Tank";
    /// Automatons: Gunships.
    GUNSHIP = "Gunship";
    /// Automatons: Factory Striders and Vox Engines.
    FACTORY_STRIDER = "Spawner";
    /// Automatons: War Striders.
    WAR_STRIDER = "Assault Walker";
    /// Illuminate: Voteless.
    VOTELESS = "corrupted";
    /// Illuminate: Overseers of every sort.
    ANY_OVERSEER = "champion";
    /// Illuminate: Overseers.
    OVERSEER = "champion_staff";
    /// Illuminate: Elevated Overseers.
    ELEVATED_OVERSEER = "champion_jet";
    /// Illuminate: Crescent Overseers.
    CRESCENT_OVERSEER = "champion_beamer";
    /// Illuminate: Watchers.
    WATCHER = "observer";
    /// Illuminate: Harvesters.
    HARVESTER = "tripod";
    /// Illuminate: Veracitors and Gatekeepers.
    EXOMECH = "exomech";
    /// Illuminate: Stingrays.
    STINGRAY = "attack_ship";
    /// Illuminate: Leviathans.
    LEVIATHAN = "warmachine";
}

/// What a planet or a mission turns on for the spawn director, such as a constellation of enemies.
///
/// HellForge's docs list these. What each one does is the game's, and mostly its name is all that is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DirectorTag(&'static str);

impl DirectorTag {
    /// One that has no constant here, by the game's own name for it. Nothing checks that there is one.
    ///
    /// # Panics
    ///
    /// When the name is empty or has a NUL. In a `const`, that is a compile error.
    pub const fn vanilla(name: &'static str) -> Self {
        if let Err(reason) = check_name(name, usize::MAX) {
            panic!("{}", reason.text());
        }
        Self(name)
    }
}

names! { DirectorTag:
    /// Terminids: `BugAcid`.
    BUG_ACID = "BugAcid";
    /// Terminids: `BugArmored`.
    BUG_ARMORED = "BugArmored";
    /// Terminids: `BugPredators`.
    BUG_PREDATORS = "BugPredators";
    /// Terminids: `BugFodder`.
    BUG_FODDER = "BugFodder";
    /// Terminids: `BugCrawlers`.
    BUG_CRAWLERS = "BugCrawlers";
    /// Terminids: `BugBalanced`.
    BUG_BALANCED = "BugBalanced";
    /// Terminids: `GM_BugSuperPredators`.
    BUG_SUPER_PREDATORS = "GM_BugSuperPredators";
    /// Terminids: `GM_BugGloom`.
    BUG_GLOOM = "GM_BugGloom";
    /// Terminids: `GM_BugBurrowers`.
    BUG_BURROWERS = "GM_BugBurrowers";
    /// Terminids: `GM_BugDragon_Traveler`.
    BUG_DRAGON_TRAVELER = "GM_BugDragon_Traveler";
    /// Terminids: `GM_BugShrieker_Traveler`.
    BUG_SHRIEKER_TRAVELER = "GM_BugShrieker_Traveler";
    /// Automatons: `BotAssault`.
    BOT_ASSAULT = "BotAssault";
    /// Automatons: `BotPhalanx`.
    BOT_PHALANX = "BotPhalanx";
    /// Automatons: `BotArtillery`.
    BOT_ARTILLERY = "BotArtillery";
    /// Automatons: `BotAir`.
    BOT_AIR = "BotAir";
    /// Automatons: `BotPanzer`.
    BOT_PANZER = "BotPanzer";
    /// Automatons: `BotBalanced`.
    BOT_BALANCED = "BotBalanced";
    /// Automatons: `GM_BotAssault`, a planet's modifier and not `BotAssault`.
    BOT_ASSAULT_MODIFIER = "GM_BotAssault";
    /// Automatons: `GM_BotCyborgs`.
    BOT_CYBORGS = "GM_BotCyborgs";
    /// Automatons: `GM_IvoryLegion`.
    IVORY_LEGION = "GM_IvoryLegion";
    /// Illuminate: `GM_IlluminateWarmachine_Traveler`.
    ILLUMINATE_WARMACHINE_TRAVELER = "GM_IlluminateWarmachine_Traveler";
    /// Illuminate: `GM_IlluminateEngineers`.
    ILLUMINATE_ENGINEERS = "GM_IlluminateEngineers";
    /// Illuminate: `GM_IlluminateInvasion`.
    ILLUMINATE_INVASION = "GM_IlluminateInvasion";
    /// Illuminate: `GM_IlluminateHarvest`.
    ILLUMINATE_HARVEST = "GM_IlluminateHarvest";
    /// Illuminate: `GM_IlluminateBodyHorror`.
    ILLUMINATE_BODY_HORROR = "GM_IlluminateBodyHorror";
    /// Any faction: `HordeOnly`.
    HORDE_ONLY = "HordeOnly";
    /// Any faction: `GM_SEAF`.
    SEAF = "GM_SEAF";
}

/// A range of difficulty levels: `Levels::new(4..=10)`.
///
/// Level 10 stands for the level 11 of mods too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Levels {
    lowest: u32,
    highest: u32,
}

impl Levels {
    /// From the first to the last.
    ///
    /// # Panics
    ///
    /// When there is none in it, or one that is not from 1 to 10. In a `const`, that is a compile error.
    pub const fn new(levels: RangeInclusive<u32>) -> Self {
        let (lowest, highest) = (*levels.start(), *levels.end());
        assert!(1 <= lowest && lowest <= highest && highest <= 10, "the difficulty levels are 1 to 10");
        Self { lowest, highest }
    }
}

/// How big an enemy is, as the game marks its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Size {
    /// Such as a Scavenger.
    Small = 0,
    /// The one after small.
    Medium = 1,
    /// The one after medium.
    Heavy = 2,
    /// The biggest.
    Largest = 3,
}

content! {
    /// An enemy that the game sends, as HellForge gets it.
    ///
    /// A type with an [`EnemyDef`] has it, and so does [`EnemyBuilder`]. Implement it yourself for a type whose values are
    /// only known in the init function. A type has one of the two traits, not both.
    trait Enemy;
    /// An enemy that the game sends, with settings that are known when the mod is built.
    ///
    /// The enemy itself is an entity, its [`UNIT`](Self::UNIT). This says when the game spawns it. There are two ways, and it
    /// must have one of them. The short one is [`LIKE`](Self::LIKE): the game spawns it wherever it spawns another enemy.
    ///
    /// ```
    /// use hellforge::content::*;
    /// use hellforge::id::ResourceId;
    /// use hellforge::register;
    /// use hellforge::vanilla::entity;
    ///
    /// struct Tough;
    /// impl EntityDef for Tough {
    ///     type Kind = kind::Any;
    ///     const BASE: ResourceId = entity::BILE_WARRIOR;
    /// }
    ///
    /// struct SpawnTough;
    /// #[register]
    /// impl EnemyDef for SpawnTough {
    ///     const UNIT: Use<ResourceId> = own(&Tough);
    ///     const LIKE: Option<ResourceId> = Some(entity::BILE_WARRIOR);
    ///     const WEIGHT: Option<f32> = Some(0.2); // one for every five of those
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The other is a [`GROUP`](Self::GROUP), with a [`COST`](Self::COST) and settings of its own:
    ///
    /// ```
    /// # use hellforge::{content::*, id::ResourceId, register, vanilla::entity};
    /// # struct Tough;
    /// # impl EntityDef for Tough { type Kind = kind::Any; const BASE: ResourceId = entity::BILE_WARRIOR; }
    /// struct SpawnTough;
    /// #[register]
    /// impl EnemyDef for SpawnTough {
    ///     const UNIT: Use<ResourceId> = own(&Tough);
    ///     const GROUP: Option<Group> = Some(Group::WARRIOR);
    ///     const FACTIONS: Option<Factions> = Some(Factions::TERMINIDS);
    ///     const LEVELS: Option<Levels> = Some(Levels::new(4..=10));
    ///     const COST: Option<f32> = Some(30.0);
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// With both, it does not build:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::*, id::ResourceId, vanilla::entity};
    /// # struct Both;
    /// impl EnemyDef for Both {
    ///     const UNIT: Use<ResourceId> = vanilla(entity::CHARGER);
    ///     const LIKE: Option<ResourceId> = Some(entity::BILE_WARRIOR);
    ///     const GROUP: Option<Group> = Some(Group::WARRIOR);
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Both); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// The host's game decides what spawns. In co-op, every player needs the same mod for the entity.
    ///
    /// Needs mod SDK 17.
    def EnemyDef;
    /// An [`Enemy`] whose settings are worked out in the init function: `EnemyBuilder::new(name, unit)`.
    builder EnemyBuilder(unit: Use<ResourceId>);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The entity that spawns.
        UNIT unit: Use<ResourceId>;
    }
    text {}
    uses {}
    lists {
        /// It spawns only while one of these is on: at most 4. For one with a [`GROUP`](EnemyDef::GROUP).
        WITH_TAGS with_tags: DirectorTag;
        /// It does not spawn while one of these is on: at most 4. For one with a [`GROUP`](EnemyDef::GROUP).
        WITHOUT_TAGS without_tags: DirectorTag;
        /// The game's packages of resources that its entity needs, at most 2. They are loaded for the whole session.
        ///
        /// The game crashes when an entity spawns whose resources are not loaded. One that copies an enemy of the game has that
        /// one's packages without this, and any other needs it.
        PACKAGES packages: Package;
    }
    settings {
        /// One of the game's enemies: this one spawns where that one does, at the same cost.
        LIKE like: ResourceId;
        /// The group it is in. Every squad that asks for one of the group can get this one.
        GROUP group: Group;
        /// The factions it is with. It needs these with a [`GROUP`](EnemyDef::GROUP). Without them, one that has
        /// [`LIKE`](EnemyDef::LIKE) is with every faction that the other enemy is.
        FACTIONS factions: Factions;
        /// The difficulty levels where it spawns. Without these it is all of them.
        LEVELS levels: Levels;
        /// How often it is drawn, against the others in its group. With [`LIKE`](EnemyDef::LIKE), it is against the other
        /// enemy. Without this it is 1. Above 0, at most 1000.
        WEIGHT weight: f32;
        /// The same for each difficulty level from 1 to 10, times the [`WEIGHT`](EnemyDef::WEIGHT). 0 is for not at that level.
        /// For one with a [`GROUP`](EnemyDef::GROUP).
        WEIGHTS weights: [f32; 10];
        /// What one takes from the points that a squad can spend: 6 for a Scavenger, 15 for a Warrior and 100 for a Charger. It
        /// needs this with a [`GROUP`](EnemyDef::GROUP).
        COST cost: f32;
        /// How much one counts toward the most enemies that can be alive. Without this it is 1, and a Bile Titan has 8. Above
        /// 0, at most 1000. For one with a [`GROUP`](EnemyDef::GROUP).
        BUDGET budget: f32;
        /// How many can be alive at once. In a squad, the first enemy of the group decides. For one with a
        /// [`GROUP`](EnemyDef::GROUP).
        ALIVE_CAP alive_cap: u32;
        /// Its size. Without this it is small. For one with a [`GROUP`](EnemyDef::GROUP).
        SIZE size: Size;
        /// Whether missions load it also when no squad asks for its group, because it spawns in another way. For one with a
        /// [`GROUP`](EnemyDef::GROUP).
        ALWAYS_LOADED always_loaded: bool;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, UNIT_NAME);
        check_place(
            T::LIKE.is_some(),
            T::GROUP.is_some(),
            T::FACTIONS.is_some() && T::COST.is_some(),
            T::WEIGHTS.is_some()
                || T::COST.is_some()
                || T::BUDGET.is_some()
                || T::ALIVE_CAP.is_some()
                || T::SIZE.is_some()
                || T::ALWAYS_LOADED.is_some()
                || T::WITH_TAGS.is_some()
                || T::WITHOUT_TAGS.is_some()
        );
        check_enemy_numbers(T::WEIGHT, T::WEIGHTS, T::COST, T::BUDGET, T::ALIVE_CAP);
        check_count(T::WITH_TAGS, 4, InvalidReason::EnemyTagCount);
        check_count(T::WITHOUT_TAGS, 4, InvalidReason::EnemyTagCount);
        check_packages(T::PACKAGES);
    }
}

/// HellForge ignores the settings of a group when there is `like`.
const fn check_place(like: bool, group: bool, has_needed: bool, has_groups: bool) -> Result<(), InvalidReason> {
    match (like, group) {
        (true, true) => Err(InvalidReason::EnemyLikeAndGroup),
        (false, false) => Err(InvalidReason::EnemyWithoutPlace),
        (true, false) if has_groups => Err(InvalidReason::EnemyLikeWithGroupSettings),
        (false, true) if !has_needed => Err(InvalidReason::EnemyGroupSettings),
        _ => Ok(()),
    }
}

/// HellForge takes 0 for some of these as if they were left out.
const fn check_enemy_numbers(
    weight: Option<f32>,
    weights: Option<[f32; 10]>,
    cost: Option<f32>,
    budget: Option<f32>,
    alive_cap: Option<u32>,
) -> Result<(), InvalidReason> {
    if !above_zero(weight, 1000.0) {
        return Err(InvalidReason::EnemyWeight);
    }
    if let Some(weights) = weights {
        let (mut level, mut spawns) = (0, false);
        while level < weights.len() {
            if !(weights[level] >= 0.0 && weights[level] <= 1000.0) {
                return Err(InvalidReason::EnemyLevelWeight);
            }
            spawns |= weights[level] > 0.0;
            level += 1;
        }
        if !spawns {
            return Err(InvalidReason::EnemyWithoutWeight);
        }
    }
    match cost {
        Some(cost) if !(cost >= 0.0 && cost <= 100_000.0) => return Err(InvalidReason::EnemyCost),
        _ => {}
    }
    if !above_zero(budget, 1000.0) {
        return Err(InvalidReason::EnemyBudget);
    }
    match alive_cap {
        Some(1..=100_000) | None => Ok(()),
        Some(_) => Err(InvalidReason::EnemyAliveCap),
    }
}

pub(super) const fn above_zero(number: Option<f32>, most: f32) -> bool {
    match number {
        Some(number) => number > 0.0 && number <= most,
        None => true,
    }
}

const fn check_count<T>(list: Option<&[T]>, most: usize, reason: InvalidReason) -> Result<(), InvalidReason> {
    match list {
        Some(list) if list.len() > most => Err(reason),
        _ => Ok(()),
    }
}

const fn check_packages(packages: Option<&[Package]>) -> Result<(), InvalidReason> {
    let Some(packages) = packages else { return Ok(()) };
    let mut i = 0;
    while i < packages.len() {
        if i == 2 {
            return Err(InvalidReason::EnemyPackageCount);
        }
        if matches!(packages[i], Package::None) {
            return Err(InvalidReason::EnemyNoPackage);
        }
        i += 1;
    }
    Ok(())
}

/// Text for one of HellForge's arrays of pointers, where null is none. The checks have seen that there are no more.
fn tags(tags: Option<&[DirectorTag]>) -> Vec<CString> {
    tags.unwrap_or_default().iter().map(|DirectorTag(name)| c_text(name)).collect()
}

fn pointers<const N: usize>(texts: &[CString]) -> [*const std::ffi::c_char; N] {
    std::array::from_fn(|index| texts.get(index).map_or(ptr::null(), |text| text.as_ptr()))
}

pub(super) fn enemy(hf: &Mod<Init>, enemy: &(impl Enemy + ?Sized)) -> Result<EnemyId, Error> {
    let name = name_or(enemy.name(), enemy.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    let has_groups = enemy.weights().is_some()
        || enemy.cost().is_some()
        || enemy.budget().is_some()
        || enemy.alive_cap().is_some()
        || enemy.size().is_some()
        || enemy.always_loaded().is_some()
        || enemy.with_tags().is_some()
        || enemy.without_tags().is_some();
    let has_needed = enemy.factions().is_some() && enemy.cost().is_some();
    valid(name, check_place(enemy.like().is_some(), enemy.group().is_some(), has_needed, has_groups))?;
    let (weight, weights) = (enemy.weight(), enemy.weights());
    valid(name, check_enemy_numbers(weight, weights, enemy.cost(), enemy.budget(), enemy.alive_cap()))?;
    for tags in [enemy.with_tags(), enemy.without_tags()] {
        valid(name, check_count(tags, 4, InvalidReason::EnemyTagCount))?;
    }
    valid(name, check_packages(enemy.packages()))?;
    let group = enemy.group().map(|group| group.to_raw(hf)).transpose()?;

    let add_enemy = hf.require("add_enemy", 17, api_fn!(hf, add_enemy))?;
    let unit = enemy.unit().id(hf)?;
    let (with_tags, without_tags) = (tags(enemy.with_tags()), tags(enemy.without_tags()));
    let packages = enemy.packages().unwrap_or_default();
    let definition = sys::HfEnemy {
        size: size_of::<sys::HfEnemy>() as u32,
        factions: enemy.factions().map_or(0, |Factions(factions)| factions),
        name: c_name.as_ptr(),
        unit: unit.get(),
        like: enemy.like().map_or(0, |like| like.get()),
        weight: weight.unwrap_or(1.0),
        lowest_level: enemy.levels().map_or(0, |levels| levels.lowest),
        highest_level: enemy.levels().map_or(0, |levels| levels.highest),
        group: group.as_ref().map_or(ptr::null(), |group| group.as_ptr()),
        weights: weights.unwrap_or([1.0; 10]),
        cost: enemy.cost().unwrap_or(0.0),
        budget: enemy.budget().unwrap_or(0.0),
        alive_cap: enemy.alive_cap().unwrap_or(0),
        size_class: enemy.size().unwrap_or(Size::Small) as u32,
        flags: if enemy.always_loaded() == Some(true) { sys::HF_ENEMY_ALWAYS_LOADED } else { 0 },
        with_tags: pointers(&with_tags),
        without_tags: pointers(&without_tags),
        packages: std::array::from_fn(|index| packages.get(index).map_or(0, |package| package.to_raw())),
    };
    // SAFETY: the loader's function, with this mod, in init. The struct and the text it points to last for the call, which
    // copies what it keeps.
    let refused = unsafe { add_enemy(hf.raw().as_ptr(), &definition) } != 0;
    if refused { Err(Error::refused(hf, "add_enemy")) } else { Ok(EnemyId::new(unit.get())) }
}

/// How many players a mission has: `Players::new(3..=4)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Players {
    fewest: u32,
    most: u32,
}

impl Players {
    /// From the fewest to the most.
    ///
    /// # Panics
    ///
    /// When there is none in it, or one that is not from 1 to 4. In a `const`, that is a compile error.
    pub const fn new(players: RangeInclusive<u32>) -> Self {
        let (fewest, most) = (*players.start(), *players.end());
        assert!(1 <= fewest && fewest <= most && most <= 4, "a mission has 1 to 4 players");
        Self { fewest, most }
    }
}

/// Where the game uses a squad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum SquadKind {
    /// It roams the map.
    Patrol = sys::HF_SQUAD_PATROL,
    /// It stands at the guard positions of a mission that has them. The game has no squad of this kind.
    Guard = sys::HF_SQUAD_GUARD,
    /// The garrison of an outpost or an objective, which is drawn from the squad. The game's have 999 of each member.
    Outpost = sys::HF_SQUAD_OUTPOST,
    /// Reinforcements, by a bug breach or a dropship.
    Encounter = sys::HF_SQUAD_ENCOUNTER,
    /// It crosses the border of the map, as Shriekers and Gunships do.
    Border = sys::HF_SQUAD_BORDER,
    /// A convoy.
    Convoy = sys::HF_SQUAD_CONVOY,
    /// Called in from the air, as the ships of the Illuminate are.
    AirSupport = sys::HF_SQUAD_AIR_SUPPORT,
    /// The small groups that a mission sends now and then. A mission uses one squad of this kind.
    Straggler = sys::HF_SQUAD_STRAGGLER,
}

const MEMBERS: usize = sys::HF_SQUAD_MEMBERS as usize;

/// Who is in a squad: `Members::new([(Group::CHARGER, 1), (Group::WARRIOR, 6)])`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Members([Option<(Group, u32)>; MEMBERS]);

impl Members {
    /// So many of each of these groups.
    ///
    /// # Panics
    ///
    /// When there are no groups or more than 8, or not 1 to 999 of one. In a `const`, that is a compile error.
    pub const fn new<const N: usize>(members: [(Group, u32); N]) -> Self {
        assert!(1 <= N && N <= MEMBERS, "a squad has 1 to 8 groups");
        let mut all = [None; MEMBERS];
        let mut i = 0;
        while i < N {
            assert!(1 <= members[i].1 && members[i].1 <= 999, "a squad has 1 to 999 of a group");
            all[i] = Some(members[i]);
            i += 1;
        }
        Self(all)
    }

    const fn total(self) -> u32 {
        let (mut total, mut i) = (0, 0);
        while i < MEMBERS {
            if let Some((_, count)) = self.0[i] {
                total += count;
            }
            i += 1;
        }
        total
    }
}

/// An [`EnemySquad`] that was added. HellForge has no number for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct EnemySquadId;

/// An [`EnemySwap`] that was added. HellForge has no number for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct EnemySwapId;

content! {
    /// A squad of enemies that the game sends, as HellForge gets it.
    ///
    /// A type with an [`EnemySquadDef`] has it, and so does [`EnemySquadBuilder`]. Implement it yourself for a type whose
    /// values are only known in the init function. A type has one of the two traits, not both.
    trait EnemySquad;
    /// A squad of enemies that the game sends, with settings that are known when the mod is built.
    ///
    /// The game draws one of the squads of a [`KIND`](Self::KIND) that fit the mission. This is what sends the enemies of a
    /// [`Group`] of the mod's own:
    ///
    /// ```
    /// use hellforge::content::*;
    /// use hellforge::register;
    ///
    /// const BRUTES: Group = Group::own("brutes"); // and an `EnemyDef` has it as its `GROUP`
    ///
    /// struct Patrol;
    /// #[register]
    /// impl EnemySquadDef for Patrol {
    ///     const FACTIONS: Factions = Factions::TERMINIDS;
    ///     const KIND: SquadKind = SquadKind::Patrol;
    ///     const MEMBERS: Members = Members::new([(BRUTES, 2), (Group::SCAVENGER, 5)]);
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// More than 32 enemies do not build, but in an outpost:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::*};
    /// # struct Horde;
    /// impl EnemySquadDef for Horde {
    ///     const FACTIONS: Factions = Factions::TERMINIDS;
    ///     const KIND: SquadKind = SquadKind::Patrol;
    ///     const MEMBERS: Members = Members::new([(Group::SCAVENGER, 33)]);
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Horde); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// A mission leaves the squad out when one of its groups has no enemy for the level. The host's game decides what spawns.
    ///
    /// Needs mod SDK 17.
    def EnemySquadDef;
    /// An [`EnemySquad`] whose settings are worked out in the init function:
    /// `EnemySquadBuilder::new(name, factions, kind, members)`.
    builder EnemySquadBuilder(factions: Factions, kind: SquadKind, members: Members);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The factions that send it. HellForge leaves out a faction that has no enemy in one of the groups.
        FACTIONS factions: Factions;
        /// Where the game uses it.
        KIND kind: SquadKind;
        /// Who is in it: at most 32 in all, or any number for an [outpost](SquadKind::Outpost).
        MEMBERS members: Members;
    }
    text {}
    uses {}
    lists {
        /// The game sends it only while one of these is on: at most 8.
        WITH_TAGS with_tags: DirectorTag;
    }
    settings {
        /// The difficulty levels where the game sends it. Without these it is all of them.
        LEVELS levels: Levels;
        /// The numbers of players for which the game sends it. Without these it is all of them.
        PLAYERS players: Players;
        /// How often it is drawn, against the other squads of its kind. Without this it is 1, and the game's have 0.01 to 3.
        /// Above 0, at most 1000.
        WEIGHT weight: f32;
        /// What it costs, as a multiple of what its enemies cost. Without this it is 1. Above 0, at most 100.
        COST cost: f32;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, UNIT_NAME);
        check_squad(T::KIND, T::MEMBERS, T::WEIGHT, T::COST);
        check_count(T::WITH_TAGS, 8, InvalidReason::SquadTagCount);
    }
}

const fn check_squad(
    kind: SquadKind,
    members: Members,
    weight: Option<f32>,
    cost: Option<f32>,
) -> Result<(), InvalidReason> {
    if members.total() > 32 && !matches!(kind, SquadKind::Outpost) {
        return Err(InvalidReason::SquadSize);
    }
    if !above_zero(weight, 1000.0) {
        return Err(InvalidReason::SquadWeight);
    }
    if !above_zero(cost, 100.0) {
        return Err(InvalidReason::SquadCost);
    }
    Ok(())
}

pub(super) fn enemy_squad(hf: &Mod<Init>, squad: &(impl EnemySquad + ?Sized)) -> Result<EnemySquadId, Error> {
    let name = name_or(squad.name(), squad.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    let Members(members) = squad.members();
    valid(name, check_squad(squad.kind(), squad.members(), squad.weight(), squad.cost()))?;
    valid(name, check_count(squad.with_tags(), 8, InvalidReason::SquadTagCount))?;
    let groups = members.iter().flatten().map(|(group, _)| group.to_raw(hf)).collect::<Result<Vec<_>, _>>()?;

    let add_enemy_squad = hf.require("add_enemy_squad", 17, api_fn!(hf, add_enemy_squad))?;
    let with_tags = tags(squad.with_tags());
    let definition = sys::HfEnemySquad {
        size: size_of::<sys::HfEnemySquad>() as u32,
        factions: squad.factions().0,
        name: c_name.as_ptr(),
        kind: squad.kind() as u32,
        lowest_level: squad.levels().map_or(0, |levels| levels.lowest),
        highest_level: squad.levels().map_or(0, |levels| levels.highest),
        lowest_players: squad.players().map_or(0, |players| players.fewest),
        highest_players: squad.players().map_or(0, |players| players.most),
        weight: squad.weight().unwrap_or(1.0),
        cost: squad.cost().unwrap_or(1.0),
        members: std::array::from_fn(|index| sys::HfEnemySquad__bindgen_ty_1 {
            group: groups.get(index).map_or(ptr::null(), |group| group.as_ptr()),
            count: members[index].map_or(0, |(_, count)| count),
        }),
        with_tags: pointers(&with_tags),
    };
    // SAFETY: the loader's function, with this mod, in init. The struct and the text it points to last for the call, which
    // copies what it keeps.
    let refused = unsafe { add_enemy_squad(hf.raw().as_ptr(), &definition) } != 0;
    if refused { Err(Error::refused(hf, "add_enemy_squad")) } else { Ok(EnemySquadId) }
}

content! {
    /// A rule that one enemy spawns in place of another, as HellForge gets it.
    ///
    /// A type with an [`EnemySwapDef`] has it, and so does [`EnemySwapBuilder`]. Implement it yourself for a type whose
    /// values are only known in the init function. A type has one of the two traits, not both.
    trait EnemySwap;
    /// A rule that one enemy spawns in place of another, with settings that are known when the mod is built.
    ///
    /// The game has such rules for its planets' modifiers. This one is for planets with predators:
    ///
    /// ```
    /// use hellforge::content::*;
    /// use hellforge::id::ResourceId;
    /// use hellforge::register;
    /// use hellforge::vanilla::entity;
    ///
    /// struct Chargers;
    /// #[register]
    /// impl EnemySwapDef for Chargers {
    ///     const UNIT: Use<ResourceId> = vanilla(entity::BILE_WARRIOR);
    ///     const REPLACEMENT: Use<ResourceId> = vanilla(entity::CHARGER);
    ///     const TAG: Option<DirectorTag> = Some(DirectorTag::BUG_PREDATORS);
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// Another rule can swap the replacement too, up to 3 in a row. HellForge leaves out a rule that makes more, or a loop,
    /// and says so in the mod's log. The host's game decides what spawns.
    ///
    /// Needs mod SDK 17.
    def EnemySwapDef;
    /// An [`EnemySwap`] whose settings are worked out in the init function:
    /// `EnemySwapBuilder::new(name, unit, replacement)`.
    builder EnemySwapBuilder(unit: Use<ResourceId>, replacement: Use<ResourceId>);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The enemy that does not spawn: the entity of one of the game's, or of an [`EnemyDef`].
        UNIT unit: Use<ResourceId>;
        /// The entity that spawns instead.
        REPLACEMENT replacement: Use<ResourceId>;
    }
    text {}
    uses {}
    settings {
        /// The factions where it applies. Without these it is every one that has the enemy.
        FACTIONS factions: Factions;
        /// It applies only while this is on. Without it, it always does.
        TAG tag: DirectorTag;
        /// The difficulty levels where it applies. Without these it is all of them.
        LEVELS levels: Levels;
        /// Of the rules for the same enemy, the one with the highest applies. Without this it is 0. The game's have 0 to 9,
        /// and 1000 is the most.
        PRIORITY priority: u32;
        /// How much the replacement counts toward the most enemies that can be alive, where it is no enemy on its own.
        /// Without this it is as much as the other. Above 0, at most 1000.
        BUDGET budget: f32;
        /// What the replacement costs a squad, as a multiple of what the other does. Without this it is 1, and the game's
        /// rules have 0.5 to 1.2. Above 0, at most 100.
        COST cost: f32;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, UNIT_NAME);
        check_swap(T::PRIORITY, T::BUDGET, T::COST);
    }
}

/// HellForge ignores a cost that it does not take.
const fn check_swap(priority: Option<u32>, budget: Option<f32>, cost: Option<f32>) -> Result<(), InvalidReason> {
    if matches!(priority, Some(1001..)) {
        return Err(InvalidReason::SwapPriority);
    }
    if !above_zero(budget, 1000.0) {
        return Err(InvalidReason::SwapBudget);
    }
    if !above_zero(cost, 100.0) {
        return Err(InvalidReason::SwapCost);
    }
    Ok(())
}

pub(super) fn enemy_swap(hf: &Mod<Init>, swap: &(impl EnemySwap + ?Sized)) -> Result<EnemySwapId, Error> {
    let name = name_or(swap.name(), swap.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    valid(name, check_swap(swap.priority(), swap.budget(), swap.cost()))?;

    let add_enemy_swap = hf.require("add_enemy_swap", 17, api_fn!(hf, add_enemy_swap))?;
    let (unit, replacement) = (swap.unit().id(hf)?, swap.replacement().id(hf)?);
    let differ = if unit == replacement { Err(InvalidReason::SwapOfSame) } else { Ok(()) };
    valid(name, differ)?;
    let tag = swap.tag().map(|DirectorTag(tag)| c_text(tag));
    let definition = sys::HfEnemySwap {
        size: size_of::<sys::HfEnemySwap>() as u32,
        factions: swap.factions().map_or(0, |Factions(factions)| factions),
        name: c_name.as_ptr(),
        unit: unit.get(),
        replacement: replacement.get(),
        tag: tag.as_ref().map_or(ptr::null(), |tag| tag.as_ptr()),
        lowest_level: swap.levels().map_or(0, |levels| levels.lowest),
        // Unlike for enemies and squads, 10 does not cover level 11 here. The game's own rules end at 100.
        highest_level: swap.levels().map_or(0, |levels| if levels.highest == 10 { 100 } else { levels.highest }),
        priority: swap.priority().unwrap_or(0),
        budget: swap.budget().unwrap_or(0.0),
        cost: swap.cost().unwrap_or(1.0),
    };
    // SAFETY: the loader's function, with this mod, in init. The struct and the text it points to last for the call, which
    // copies what it keeps.
    let refused = unsafe { add_enemy_swap(hf.raw().as_ptr(), &definition) } != 0;
    if refused { Err(Error::refused(hf, "add_enemy_swap")) } else { Ok(EnemySwapId) }
}
