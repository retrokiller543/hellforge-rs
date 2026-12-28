//! The game's ids, a type for each kind, so that one cannot be passed as another.
//!
//! [`vanilla`](crate::vanilla) has the game's own, by name. The constants of [`sys`] are plain numbers: wrap them, as in
//! `StratagemId(sys::HF_STRATAGEM_...)`, or `ResourceId::new(sys::HF_ENTITY_...)` for what an entity is.

use std::fmt;
use std::num::NonZeroU64;

use crate::content::resource::hash;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[cfg(doc)]
use hellforge_sys as sys;

/// An id as a field of the game's data has it, for the `set` of `define!`.
#[doc(hidden)]
pub trait Number {
    type Number;
    fn number(self) -> Self::Number;
}

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident($inner:ty), $format:literal;)*) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(pub $inner);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, $format, self.0)
            }
        }

        impl Number for $name {
            type Number = $inner;

            fn number(self) -> $inner {
                self.0
            }
        }

        impl From<$name> for u64 {
            fn from(id: $name) -> u64 {
                id.0.into()
            }
        }
    )*};
}

ids! {
    /// One entity in the world, for as long as it exists. [`ResourceId`] says what it is.
    ///
    /// Each machine of a co-op session has its own number for it, so it cannot be in a [message](crate::coop). A
    /// [`NetworkId`] can.
    EntityId(u32), "{}";
    /// An entity's id in the co-op session, the same on every machine.
    NetworkId(u32), "{}";
    /// A tag of an entity, such as [`HF_TAG_NO_KILL_CREDIT`](sys::HF_TAG_NO_KILL_CREDIT).
    TagId(u64), "{:016x}";
    /// A player, for as long as they are in the session.
    PeerId(u64), "{:016x}";
    /// A type of stratagem: one of `sys::HF_STRATAGEM_...`, or a mod's.
    StratagemId(u32), "{}";
    /// A heading in the stratagem selection screen, for the session it was added in.
    HeadingId(u32), "{}";
    /// A type of explosion: one of `sys::HF_EXPLOSION_...`, or a mod's.
    ExplosionId(u32), "{}";
    /// A type of projectile: one of `sys::HF_PROJECTILE_...`, or a mod's.
    ProjectileId(u32), "{}";
    /// An item of a loadout, such as a weapon: one of `sys::HF_ITEM_...`, or a mod's.
    ItemId(u32), "{:08x}";
    /// Something that goes on a weapon in the armory, such as a magazine: the item's number in the game, or a mod's.
    AttachmentId(u32), "{:08x}";
    /// A paint for weapons: one of [`vanilla::paint`](crate::vanilla::paint), or a mod's.
    PaintId(u32), "{:08x}";
    /// A look of a vehicle, the hellpod or the Pelican: one of [`vanilla::skin`](crate::vanilla::skin), or a mod's.
    SkinId(u32), "{:08x}";
    /// A type of damage: one of `sys::HF_DAMAGE_...`, or a mod's.
    DamageId(u32), "{}";
    /// A type of arc: `sys::HF_ARC_...`, or a mod's.
    ArcId(u32), "{}";
    /// A type of beam that a weapon fires: `sys::HF_WEAPON_BEAM_...`, or a mod's.
    BeamId(u32), "{}";
    /// An ability, which is something that an entity does when its data sets it off: one of the game's, which are 1 to 2867,
    /// or a mod's.
    AbilityId(u32), "{}";
    /// The countdown of a silo's targeting remote, which a mod adds.
    CountdownId(u32), "{}";
    /// A sound of the game's: the id of its Wwise event.
    SoundId(u32), "{:08x}";
    /// A status effect, such as [`HF_STATUS_FIRE`](sys::HF_STATUS_FIRE).
    StatusId(u32), "{}";
    /// A booster: one of [`vanilla::booster`](crate::vanilla::booster), or a mod's.
    BoosterId(u32), "{}";
    /// A passive of an armor: one of [`vanilla::passive`](crate::vanilla::passive).
    PassiveId(u32), "{}";
    /// A package of resources that the game loads together, such as
    /// [`vanilla::package::PELICAN_GUNSHIP`](crate::vanilla::package::PELICAN_GUNSHIP).
    PackageId(u64), "{:016x}";
    /// A text of the game's, which its widgets take in place of the words. [`Mod::add_text`](crate::Mod::add_text) makes one
    /// of a mod's own.
    TextId(u32), "{:08x}";
    /// The name of an animation's event, as the game has it. [`named`](Self::named) makes one of the name.
    AnimationId(u32), "{:08x}";
    /// A difficulty level, from 1.
    DifficultyLevel(u32), "{}";
    /// A row of a settings table that has no id type of its own. The table's [record](crate::fields) says how its rows
    /// are numbered.
    RowId(u64), "{}";
}

macro_rules! entity_ids {
    ($($(#[$doc:meta])* $name:ident;)*) => {$(
        $(#[$doc])*
        ///
        /// It is never 0, which HellForge has for no entity.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(NonZeroU64);

        impl $name {
            /// The one with this number.
            ///
            /// # Panics
            ///
            /// For 0. In a `const`, that is a compile error.
            pub const fn new(id: u64) -> Self {
                Self::try_new(id).expect("0 is not the id of an entity")
            }

            /// The one with this number, or `None` for 0.
            pub const fn try_new(id: u64) -> Option<Self> {
                match NonZeroU64::new(id) {
                    Some(id) => Some(Self(id)),
                    None => None,
                }
            }

            /// Its number.
            pub const fn get(self) -> u64 {
                self.0.get()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{:016x}", self.0)
            }
        }

        impl Number for $name {
            type Number = u64;

            fn number(self) -> u64 {
                self.get()
            }
        }

        impl From<$name> for u64 {
            fn from(id: $name) -> u64 {
                id.get()
            }
        }
    )*};
}

entity_ids! {
    /// What an entity is, such as [`HF_ENTITY_PELICAN_GUNSHIP`](sys::HF_ENTITY_PELICAN_GUNSHIP).
    ResourceId;
    /// A sentry that fires projectiles from a magazine: one of [`vanilla::sentry`](crate::vanilla::sentry), or a mod's.
    ///
    /// It is the [`ResourceId`] of what is known to be one. HellForge has no list of them, so another of the game's can be
    /// tried with `SentryId::new(entity::....get())`.
    SentryId;
    /// A Pelican that comes to a stratagem's beacon: one of [`vanilla::pelican`](crate::vanilla::pelican), or a mod's.
    PelicanId;
    /// The turret on a Pelican's chin: one of [`vanilla::pelican`](crate::vanilla::pelican), or a mod's.
    PelicanTurretId;
    /// A silo with a missile and its targeting remote: one of [`vanilla::silo`](crate::vanilla::silo), or a mod's.
    SiloId;
    /// A silo's missile: one of [`vanilla::silo`](crate::vanilla::silo), or a mod's.
    SiloMissileId;
    /// A silo's targeting remote: one of [`vanilla::silo`](crate::vanilla::silo), or a mod's.
    SiloRemoteId;
    /// An enemy that a mod added. It is the [`ResourceId`] of the entity that spawns.
    EnemyId;
}

/// The ids that mean the same on every machine of a co-op lobby, which a [message](crate::coop) can have in it. An
/// [`EntityId`] does not, and a [`HeadingId`] is only for this machine's screens.
macro_rules! shared_ids {
    ($($id:ident)*) => {$(
        impl Serialize for $id {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                self.0.serialize(serializer)
            }
        }

        impl<'de> Deserialize<'de> for $id {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Deserialize::deserialize(deserializer).map(Self)
            }
        }
    )*};
}
shared_ids! {
    NetworkId ResourceId SentryId PelicanId PelicanTurretId EnemyId TagId PeerId StratagemId ExplosionId ProjectileId ItemId
    DamageId ArcId BeamId StatusId BoosterId PassiveId AttachmentId PaintId SkinId DifficultyLevel RowId
    SiloId SiloMissileId SiloRemoteId AbilityId CountdownId SoundId PackageId AnimationId
}

impl EntityId {
    /// `None` for the 0 that some calls have for no entity.
    pub(crate) fn unless_zero(id: u32) -> Option<Self> {
        (id != 0).then_some(Self(id))
    }

    /// `None` for the all-ones that others have for no entity.
    pub(crate) fn unless_max(id: u32) -> Option<Self> {
        (id != u32::MAX).then_some(Self(id))
    }
}

impl NetworkId {
    pub(crate) fn new(id: u32) -> Option<Self> {
        (id != 0x7FFF).then_some(Self(id))
    }
}

/// The ids of a kind of entity, each of which is also the [`ResourceId`] of the entity.
macro_rules! kinds_of_entity {
    ($($id:ident)*) => {$(
        impl From<$id> for ResourceId {
            fn from(id: $id) -> Self {
                Self(id.0)
            }
        }

        /// As the [base](crate::content::Entity::base) of an entity.
        impl From<$id> for Option<ResourceId> {
            fn from(id: $id) -> Self {
                Some(id.into())
            }
        }
    )*};
}
kinds_of_entity!(SentryId PelicanId PelicanTurretId SiloId SiloMissileId SiloRemoteId EnemyId);

impl PackageId {
    /// The one with this name, such as `packages/generated/loadout/oil_rig`, or the `package` of a mod's
    /// `hellforge-data.json`.
    pub const fn named(name: &str) -> Self {
        Self(hash(name))
    }
}

/// The upper half of a name's hash, which is what the game has for many names.
pub(crate) const fn thin_hash(name: &str) -> u32 {
    (hash(name) >> 32) as u32
}

impl AnimationId {
    /// The one with this name, such as `reload`.
    pub const fn named(name: &str) -> Self {
        Self(thin_hash(name))
    }
}

impl AttachmentId {
    /// The mod's own [attachment](crate::content::AttachmentDef) with this name, before it is added. The name is the whole one:
    /// a short one has the mod's id before it, as in `yourname.my-mod:drum`.
    pub const fn named(name: &str) -> Self {
        Self(thin_hash(name))
    }
}

impl PeerId {
    pub(crate) fn new(id: u64) -> Option<Self> {
        (id != 0).then_some(Self(id))
    }
}
