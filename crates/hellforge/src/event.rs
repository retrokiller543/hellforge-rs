//! What the listeners of [game events](crate::Mod#game-events) get.
//!
//! Every event is a copy, so a listener may keep it. Ids of entities are valid only while the entity exists.

use std::mem::MaybeUninit;
use std::ops::Deref;

use hellforge_sys::{self as sys, HfEventInfo};

use self::stat::StatType;
#[cfg(feature = "nightly")]
use crate::id::AnimationId;
use crate::id::{EntityId, ExplosionId, NetworkId, PeerId, ResourceId, StratagemId};

/// A kind of game event.
pub(crate) trait GameEvent: Sized {
    type Raw: RawEvent;
    const KIND: u32;
    /// The first mod SDK version with the event.
    const NEEDS: u32;
    /// The `Mod<Init>` method that listens to it.
    const LISTENER: &'static str;

    fn from_raw(raw: &Self::Raw) -> Self;

    /// Tells the loader what the listener changed.
    ///
    /// # Safety
    ///
    /// `info` starts an event of this kind that only this thread uses.
    unsafe fn write_back(&self, _info: *mut HfEventInfo) {}
}

/// An event of the SDK.
///
/// # Safety
///
/// The type is `repr(C)`, starts with an `HfEventInfo`, and any bytes are a valid value of it.
pub(crate) unsafe trait RawEvent: Copy {}

macro_rules! raw_events {
    ($($raw:ident)*) => {$(
        // SAFETY: generated from the SDK's header, whose events start with their info and hold only numbers.
        unsafe impl RawEvent for sys::$raw {}
    )*};
}
raw_events! {
    HfStateEvent HfPlayerEvent HfDamageEvent HfDamagePreEvent HfStratagemEvent HfKillEvent HfSpawnEvent HfHealEvent
    HfStatEvent HfWeaponEvent HfExplosionEvent HfBugholeEvent HfMessageEvent HfShareEvent HfAnimationEvent
}

/// Copies an event. What an older loader's shorter event lacks is zero.
///
/// # Safety
///
/// `info` starts an event of the kind of `R`, which is as long as it says and which no other thread writes to.
pub(crate) unsafe fn read<R: RawEvent>(info: *const HfEventInfo) -> R {
    let mut raw = MaybeUninit::<R>::zeroed();
    // SAFETY: the event has `size` bytes, of which no more than fit are copied. Any bytes are a valid `R`.
    unsafe {
        let size = ((*info).size as usize).min(size_of::<R>());
        info.cast::<u8>().copy_to_nonoverlapping(raw.as_mut_ptr().cast(), size);
        raw.assume_init()
    }
}

/// A state of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum GameState {
    /// Before the game's first state.
    None,
    /// The splash screens.
    Splash,
    /// The title screen.
    Title,
    /// On the ship.
    Ship,
    /// In a mission.
    Mission,
    /// Loading the ship.
    PrepareShip,
    /// Loading a mission.
    PrepareMission,
    /// A state this crate does not know.
    Other(u32),
}

impl From<u32> for GameState {
    fn from(state: u32) -> Self {
        match state {
            sys::HF_STATE_NONE => Self::None,
            sys::HF_STATE_SPLASH => Self::Splash,
            sys::HF_STATE_TITLE => Self::Title,
            sys::HF_STATE_SHIP => Self::Ship,
            sys::HF_STATE_MISSION => Self::Mission,
            sys::HF_STATE_PREPARE_SHIP => Self::PrepareShip,
            sys::HF_STATE_PREPARE_MISSION => Self::PrepareMission,
            other => Self::Other(other),
        }
    }
}

/// How damage was dealt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DamageKind {
    /// A projectile's hit.
    Projectile,
    /// A ricochet's hit.
    Ricochet,
    /// Damage over time.
    OverTime,
    /// A single-shot beam.
    Beam,
    /// An explosion.
    Explosion,
    /// An impact.
    Impact,
    /// An ability.
    Ability,
    /// Flat damage.
    Flat,
    /// Drowning.
    Drowning,
    /// Bleeding out.
    BleedingOut,
    /// A kind this crate does not know.
    Other(u32),
}

impl From<u32> for DamageKind {
    /// The numbers are those of `HfDamageEvent.kind`, which the SDK has no constants for.
    fn from(kind: u32) -> Self {
        match kind {
            0 => Self::Projectile,
            1 => Self::Ricochet,
            2 => Self::OverTime,
            3 => Self::Beam,
            4 => Self::Explosion,
            5 => Self::Impact,
            6 => Self::Ability,
            7 => Self::Flat,
            8 => Self::Drowning,
            9 => Self::BleedingOut,
            other => Self::Other(other),
        }
    }
}

/// One of the local player's mission stats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Stat {
    /// Projectiles fired. A shotgun counts each pellet.
    Shots,
    /// Projectiles that hit.
    Hits,
    /// Kills credited.
    Kills,
    /// Damage dealt, after armour and without team damage.
    Damage,
    /// A stat this crate does not know.
    Other(u32),
}

impl From<u32> for Stat {
    fn from(stat: u32) -> Self {
        match stat {
            sys::HF_STAT_SHOTS => Self::Shots,
            sys::HF_STAT_HITS => Self::Hits,
            sys::HF_STAT_KILLS => Self::Kills,
            sys::HF_STAT_DAMAGE => Self::Damage,
            other => Self::Other(other),
        }
    }
}

/// Which part of the inventory a Helldiver has selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Selection {
    /// The primary weapon.
    Primary,
    /// The secondary weapon.
    Secondary,
    /// The support weapon.
    Support,
    /// A held item.
    Item,
    /// A selection this crate does not know.
    Other(u32),
}

impl Selection {
    fn new(selection: u32) -> Option<Self> {
        match selection {
            0 => None,
            1 => Some(Self::Primary),
            2 => Some(Self::Secondary),
            3 => Some(Self::Support),
            4 | 5 => Some(Self::Item),
            other => Some(Self::Other(other)),
        }
    }
}

/// The game went from one state to another.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StateChange {
    /// The state it left.
    pub from: GameState,
    /// The state it is in.
    pub to: GameState,
}

impl GameEvent for StateChange {
    type Raw = sys::HfStateEvent;
    const KIND: u32 = sys::HF_ON_STATE;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_state";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { from: raw.from.into(), to: raw.to.into() }
    }
}

/// A mission started.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct MissionStart {
    /// The state the game was in before.
    pub from: GameState,
}

impl GameEvent for MissionStart {
    type Raw = sys::HfStateEvent;
    const KIND: u32 = sys::HF_ON_MISSION_START;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_mission_start";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { from: raw.from.into() }
    }
}

/// A mission ended.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct MissionEnd {
    /// The state the game went to.
    pub to: GameState,
}

impl GameEvent for MissionEnd {
    type Raw = sys::HfStateEvent;
    const KIND: u32 = sys::HF_ON_MISSION_END;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_mission_end";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { to: raw.to.into() }
    }
}

/// A player is on the ground, dropped in or reinforced.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PlayerSpawn {
    /// Who it is.
    pub peer: PeerId,
    /// The player's own entity, which is not their Helldiver, when known.
    pub player: Option<EntityId>,
    /// Whether it is a player of this machine.
    pub is_local: bool,
}

impl GameEvent for PlayerSpawn {
    type Raw = sys::HfPlayerEvent;
    const KIND: u32 = sys::HF_ON_PLAYER_SPAWN;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_player_spawn";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { peer: PeerId(raw.peer), player: EntityId::unless_zero(raw.entity), is_local: raw.local != 0 }
    }
}

/// A player died and waits to be reinforced.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct PlayerDown {
    /// Who it is.
    pub peer: PeerId,
    /// The player's own entity, which is not their Helldiver, when known.
    pub player: Option<EntityId>,
    /// Whether it is a player of this machine.
    pub is_local: bool,
}

impl GameEvent for PlayerDown {
    type Raw = sys::HfPlayerEvent;
    const KIND: u32 = sys::HF_ON_PLAYER_DOWN;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_player_down";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { peer: PeerId(raw.peer), player: EntityId::unless_zero(raw.entity), is_local: raw.local != 0 }
    }
}

/// Damage that applies to an entity.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Damage {
    /// The entity hit.
    pub target: EntityId,
    /// How it was dealt.
    pub kind: DamageKind,
    /// The game's number for its element.
    pub element: u32,
    /// What dealt it, if anything.
    pub dealer: Option<NetworkId>,
    /// The owner of what dealt it, if any.
    pub owner: Option<NetworkId>,
    /// The damage, before the target's armour and multipliers. -1 kills.
    pub amount: i32,
    /// The player credited with it, if any.
    pub credited_to: Option<PeerId>,
    /// Where it hit.
    pub position: [f32; 3],
}

impl GameEvent for Damage {
    type Raw = sys::HfDamageEvent;
    const KIND: u32 = sys::HF_ON_DAMAGE;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_damage";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            target: EntityId(raw.target),
            kind: raw.kind.into(),
            element: raw.element,
            dealer: NetworkId::new(raw.dealer),
            owner: NetworkId::new(raw.owner),
            amount: raw.amount,
            credited_to: PeerId::new(raw.creditor),
            position: raw.position,
        }
    }
}

/// Damage that is about to apply, which a listener may change. It reads as a [`Damage`].
#[derive(Debug, Clone, PartialEq)]
pub struct DamagePre {
    damage: Damage,
    cancelled: bool,
}

impl DamagePre {
    /// Changes the damage, which is before the target's armour and multipliers. -1 kills, and HellForge takes anything
    /// lower as 0.
    pub fn set_amount(&mut self, amount: i32) {
        self.damage.amount = amount;
    }

    /// Applies none of the damage. The hit's other effects, such as a status or a push, may still apply.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Whether this or an earlier listener cancelled the damage.
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}

impl Deref for DamagePre {
    type Target = Damage;

    fn deref(&self) -> &Damage {
        &self.damage
    }
}

impl GameEvent for DamagePre {
    type Raw = sys::HfDamagePreEvent;
    const KIND: u32 = sys::HF_ON_DAMAGE_PRE;
    const NEEDS: u32 = 11;
    const LISTENER: &'static str = "on_damage_pre";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { damage: Damage::from_raw(&raw.damage), cancelled: raw.cancel != 0 }
    }

    unsafe fn write_back(&self, info: *mut HfEventInfo) {
        let raw = info.cast::<Self::Raw>();
        // SAFETY: the caller's promise. The kind came with these fields, and the size is checked all the same.
        unsafe {
            if (*info).size as usize >= size_of::<Self::Raw>() {
                (*raw).damage.amount = self.damage.amount;
                (*raw).cancel = self.cancelled.into();
            }
        }
    }
}

/// A stratagem's beacon activated.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Stratagem {
    /// Which stratagem.
    pub id: StratagemId,
    /// The own entity of the player who threw it, if any. It is not their Helldiver.
    pub thrower: Option<EntityId>,
    /// Where the beacon is.
    pub position: [f32; 3],
}

impl GameEvent for Stratagem {
    type Raw = sys::HfStratagemEvent;
    const KIND: u32 = sys::HF_ON_STRATAGEM;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_stratagem";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self { id: StratagemId(raw.type_), thrower: EntityId::unless_max(raw.thrower), position: raw.position }
    }
}

/// Something was killed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Kill {
    /// What was killed.
    pub victim: EntityId,
    /// What killed it. `None` for a death over time.
    pub dealer: Option<EntityId>,
    /// The player credited with it, if any.
    pub credited_to: Option<PeerId>,
    /// How the damage was dealt.
    pub kind: DamageKind,
    /// The game's number for the damage's element.
    pub element: u32,
}

impl GameEvent for Kill {
    type Raw = sys::HfKillEvent;
    const KIND: u32 = sys::HF_ON_KILL;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_kill";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            victim: EntityId(raw.victim),
            dealer: EntityId::unless_max(raw.dealer),
            credited_to: PeerId::new(raw.creditor),
            kind: raw.kind.into(),
            element: raw.element,
        }
    }
}

/// An entity spawned.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Spawn {
    /// The new entity.
    pub entity: EntityId,
    /// Its id in the co-op session, if it has one.
    pub network: Option<NetworkId>,
    /// What it is, when the game says.
    pub resource: Option<ResourceId>,
    /// Whether this machine simulates it.
    pub has_authority: bool,
}

impl GameEvent for Spawn {
    type Raw = sys::HfSpawnEvent;
    const KIND: u32 = sys::HF_ON_SPAWN;
    const NEEDS: u32 = 7;
    const LISTENER: &'static str = "on_spawn";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            entity: EntityId(raw.entity),
            network: NetworkId::new(raw.network),
            resource: ResourceId::try_new(raw.resource),
            has_authority: raw.authority != 0,
        }
    }
}

/// A Helldiver gained health.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Heal {
    /// The Helldiver.
    pub helldiver: EntityId,
    /// The health gained. A heal and a hit in the same update show as their sum.
    pub amount: i32,
    /// The health now.
    pub health: i32,
    /// The most health it can have, when known.
    pub max_health: Option<i32>,
    /// The player it belongs to, when known.
    pub peer: Option<PeerId>,
    /// Whether it is this machine's player.
    pub is_local: bool,
}

impl GameEvent for Heal {
    type Raw = sys::HfHealEvent;
    const KIND: u32 = sys::HF_ON_HEAL;
    const NEEDS: u32 = 11;
    const LISTENER: &'static str = "on_heal";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            helldiver: EntityId(raw.entity),
            amount: raw.amount,
            health: raw.health,
            max_health: (raw.max_health != -1).then_some(raw.max_health),
            peer: PeerId::new(raw.peer),
            is_local: raw.local != 0,
        }
    }
}

/// Types for the stats, for a listener that wants one of them: `StatGrowth<stat::Kills>`.
pub mod stat {
    use super::Stat;

    /// One of the [stats](self), or [`Stat`] for all of them.
    pub trait StatType: sealed::Sealed + Copy + 'static {
        #[doc(hidden)]
        fn from_stat(stat: Stat) -> Option<Self>;
    }

    mod sealed {
        pub trait Sealed {}
    }

    impl sealed::Sealed for Stat {}
    impl StatType for Stat {
        fn from_stat(stat: Stat) -> Option<Self> {
            Some(stat)
        }
    }

    macro_rules! stats {
        ($($(#[$doc:meta])* $name:ident)*) => {$(
            $(#[$doc])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
            pub struct $name;

            impl sealed::Sealed for $name {}
            impl StatType for $name {
                fn from_stat(stat: Stat) -> Option<Self> {
                    (stat == Stat::$name).then_some(Self)
                }
            }
        )*};
    }
    stats! {
        /// Projectiles fired. A shotgun counts each pellet.
        Shots
        /// Projectiles that hit.
        Hits
        /// Kills credited.
        Kills
        /// Damage dealt, after armour and without team damage.
        Damage
    }
}

/// One of the local player's mission stats grew.
///
/// `S` is the stat, one of the types in [`stat`], and a listener hears of no other. With [`Stat`] it hears of all.
///
/// ```
/// use hellforge::event::{Stat, StatGrowth, stat::Kills};
/// use hellforge::{Game, Mod, on};
///
/// #[on(stat)]
/// fn killed(hf: &Mod<Game>, kills: &StatGrowth<Kills>) {
///     hf.log(format_args!("{} more kills", kills.added));
/// }
///
/// #[on(stat)]
/// fn any(hf: &Mod<Game>, growth: &StatGrowth<Stat>) {
///     hf.log(format_args!("{:?} is {} now", growth.stat, growth.total));
/// }
/// # fn main() {}
/// ```
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StatGrowth<S: StatType> {
    /// Which stat.
    pub stat: S,
    /// How much it grew since the last check.
    pub added: i32,
    /// The stat now.
    pub total: i32,
    /// How much of the growth has no source.
    pub unattributed: i32,
    /// The local player's own entity, which is not their Helldiver.
    pub player: EntityId,
    /// Where the growth came from, the largest first. HellForge tells at most five.
    pub sources: Vec<StatSource>,
}

/// A weapon, throwable or stratagem payload that a stat grew by.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct StatSource {
    /// What it is.
    pub resource: ResourceId,
    /// Its part of the growth.
    pub added: i32,
}

impl StatGrowth<Stat> {
    /// The event for a listener to `S`, or `None` when it is of another stat.
    pub(crate) fn of<S: StatType>(&self) -> Option<StatGrowth<S>> {
        let Self { stat, added, total, unattributed, player, ref sources } = *self;
        let stat = S::from_stat(stat)?;
        Some(StatGrowth { stat, added, total, unattributed, player, sources: sources.clone() })
    }
}

impl GameEvent for StatGrowth<Stat> {
    type Raw = sys::HfStatEvent;
    const KIND: u32 = sys::HF_ON_STAT;
    const NEEDS: u32 = 11;
    const LISTENER: &'static str = "on_stat";

    fn from_raw(raw: &Self::Raw) -> Self {
        let source = |source: &sys::HfStatSource| {
            Some(StatSource { resource: ResourceId::try_new(source.resource)?, added: source.added })
        };
        Self {
            stat: raw.stat.into(),
            added: raw.added,
            total: raw.total,
            unattributed: raw.unattributed,
            player: EntityId(raw.player),
            sources: raw.sources.iter().take(raw.count as usize).filter_map(source).collect(),
        }
    }
}

/// What the local Helldiver holds changed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WeaponChange {
    /// What it holds now.
    pub now: Held,
    /// What it held at the last check.
    pub before: Held,
}

/// What a Helldiver holds. All `None` when there is no Helldiver.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Held {
    /// The Helldiver.
    pub helldiver: Option<EntityId>,
    /// The weapon or item in its hand.
    pub entity: Option<EntityId>,
    /// What that is.
    pub resource: Option<ResourceId>,
    /// The part of the inventory it is from.
    pub selection: Option<Selection>,
}

impl GameEvent for WeaponChange {
    type Raw = sys::HfWeaponEvent;
    const KIND: u32 = sys::HF_ON_WEAPON;
    const NEEDS: u32 = 11;
    const LISTENER: &'static str = "on_weapon";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            now: Held {
                helldiver: EntityId::unless_zero(raw.avatar),
                entity: EntityId::unless_zero(raw.entity),
                resource: ResourceId::try_new(raw.resource),
                selection: Selection::new(raw.selection),
            },
            before: Held {
                helldiver: EntityId::unless_zero(raw.previous_avatar),
                entity: EntityId::unless_zero(raw.previous),
                resource: ResourceId::try_new(raw.previous_resource),
                selection: Selection::new(raw.previous_selection),
            },
        }
    }
}

/// An explosion was requested.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Explosion {
    /// Which explosion.
    pub id: ExplosionId,
    /// The entity it comes from, if any: an explosive, or a projectile's weapon.
    pub source: Option<EntityId>,
    /// That entity's owner, if any.
    pub owner: Option<EntityId>,
    /// The player credited with it, if any.
    pub credited_to: Option<PeerId>,
    /// Where it is.
    pub position: [f32; 3],
}

impl GameEvent for Explosion {
    type Raw = sys::HfExplosionEvent;
    const KIND: u32 = sys::HF_ON_EXPLOSION;
    const NEEDS: u32 = 11;
    const LISTENER: &'static str = "on_explosion";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            id: ExplosionId(raw.type_),
            source: EntityId::unless_zero(raw.source),
            owner: EntityId::unless_zero(raw.owner),
            credited_to: PeerId::new(raw.creditor),
            position: raw.position,
        }
    }
}

/// A bug hole was closed.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct BugholeClosed {
    /// The hole, which stays after closing.
    pub entity: EntityId,
    /// Which kind of hole it is, when the game says.
    pub resource: Option<ResourceId>,
    /// The stage of destruction it reached, 1 to 3.
    pub stage: u32,
    /// Whether this machine owns it, as the host does.
    pub is_owned: bool,
    /// Where it is, when known.
    pub position: Option<[f32; 3]>,
}

impl GameEvent for BugholeClosed {
    type Raw = sys::HfBugholeEvent;
    const KIND: u32 = sys::HF_ON_BUGHOLE;
    const NEEDS: u32 = 11;
    const LISTENER: &'static str = "on_bughole";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            entity: EntityId(raw.entity),
            resource: ResourceId::try_new(raw.resource),
            stage: raw.stage,
            is_owned: raw.owned != 0,
            position: (raw.has_position != 0).then_some(raw.position),
        }
    }
}

#[cfg(feature = "nightly")]
/// The game sent an entity's animations an event, such as to start one.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Animation {
    /// The entity.
    pub entity: EntityId,
    /// The event's name, to compare with [`AnimationId::named`].
    pub event: AnimationId,
    /// Whether this machine also sent it to the others of the lobby.
    pub is_shared: bool,
    /// Whether the entity's behaviour got it too.
    pub reaches_behaviour: bool,
}

#[cfg(feature = "nightly")]
impl GameEvent for Animation {
    type Raw = sys::HfAnimationEvent;
    const KIND: u32 = sys::HF_ON_ANIMATION;
    // HellForge gives the event no version of its own. This is that of the first release with it.
    const NEEDS: u32 = 23;
    const LISTENER: &'static str = "on_animation";

    fn from_raw(raw: &Self::Raw) -> Self {
        Self {
            entity: EntityId(raw.entity),
            event: AnimationId(raw.event),
            is_shared: raw.mode != 0,
            reaches_behaviour: raw.behaviour != 0,
        }
    }
}
