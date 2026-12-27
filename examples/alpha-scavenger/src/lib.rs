//! A new enemy with squads of its own: a tougher Scavenger, and one that is tougher yet on planets with predators.
//!
//! It is HellForge's own `alpha-scavenger` example (MIT No Attribution) in Rust.

use hellforge::content::{
    DirectorTag, EnemyDef, EnemySquadDef, EnemySwapDef, EntityDef, Factions, Group, Levels, Members, SquadKind, Use,
    kind, own,
};
use hellforge::id::ResourceId;
use hellforge::{Init, Mod, Result, register, set_fields};

/// The bigger of the game's two Scavengers, which has no name in `vanilla::entity`.
const SCAVENGER_TIER_2: ResourceId = ResourceId::new(0x9A8A_3AAE_287B_230C);

/// Only this mod's squads ask for one of these.
const ALPHAS: Group = Group::own("alphas");

struct Alpha;

impl EntityDef for Alpha {
    type Kind = kind::Any;
    const BASE: ResourceId = SCAVENGER_TIER_2;
    set_fields! { Health { health: Some(400) } }
}

struct AlphaPredator;

impl EntityDef for AlphaPredator {
    type Kind = kind::Any;
    const BASE: ResourceId = SCAVENGER_TIER_2;
    set_fields! { Health { health: Some(600) } }
}

struct AlphaEnemy;

#[register]
impl EnemyDef for AlphaEnemy {
    const UNIT: Use<ResourceId> = own(&Alpha);
    const GROUP: Option<Group> = Some(ALPHAS);
    const FACTIONS: Option<Factions> = Some(Factions::TERMINIDS);
    const LEVELS: Option<Levels> = Some(Levels::new(4..=10));
    const COST: Option<f32> = Some(12.0); // twice a Scavenger's
}

const SQUAD: Members = Members::new([(ALPHAS, 2), (Group::SCAVENGER, 5)]);

struct Patrol;

#[register]
impl EnemySquadDef for Patrol {
    const FACTIONS: Factions = Factions::TERMINIDS;
    const KIND: SquadKind = SquadKind::Patrol;
    const MEMBERS: Members = SQUAD;
    const LEVELS: Option<Levels> = Some(Levels::new(4..=10));
}

struct Breach;

#[register]
impl EnemySquadDef for Breach {
    const FACTIONS: Factions = Factions::TERMINIDS;
    const KIND: SquadKind = SquadKind::Encounter;
    const MEMBERS: Members = SQUAD;
    const LEVELS: Option<Levels> = Some(Levels::new(4..=10));
}

struct Predators;

#[register]
impl EnemySwapDef for Predators {
    const UNIT: Use<ResourceId> = own(&Alpha);
    const REPLACEMENT: Use<ResourceId> = own(&AlphaPredator);
    const TAG: Option<DirectorTag> = Some(DirectorTag::BUG_PREDATORS);
    const PRIORITY: Option<u32> = Some(5);
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
