//! What a definition can be more precisely, which its `Kind` says.

use std::fmt::Debug;

use super::kinds::{EntityBuilderOf, StratagemBuilderOf, WeaponBuilderOf};
use super::{
    ArcWeapon, BeamWeapon, Gun, MeleeWeapon, NoBase, Pelican, PelicanStratagem, PelicanTurret, Sentry, SentryStratagem,
    Silo, SiloMissile, SiloRemote, SiloStratagem, SprayWeapon, Throwable,
};
use crate::id::*;

/// What a definition is: `type Kind = kind::Sentry;`.
///
/// Each kind has a trait with the settings that only it has, which the type must implement too.
pub mod kind {
    /// Anything. It has no settings but those that all have.
    #[derive(Debug, Clone, Copy)]
    pub enum Any {}

    /// An entity without a base, which is only its [`PARTS`](crate::content::EntityDef::PARTS).
    #[derive(Debug, Clone, Copy)]
    pub enum Parts {}

    /// A sentry that fires projectiles from a magazine, or a stratagem that calls one in.
    ///
    /// An entity of this kind implements [`SentryDef`](crate::content::SentryDef), and a stratagem
    /// [`SentryStratagemDef`](crate::content::SentryStratagemDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Sentry {}

    /// A Pelican, or a stratagem that calls one in.
    ///
    /// An entity of this kind implements [`PelicanDef`](crate::content::PelicanDef), and a stratagem
    /// [`PelicanStratagemDef`](crate::content::PelicanStratagemDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Pelican {}

    /// The turret on a Pelican's chin. It implements [`PelicanTurretDef`](crate::content::PelicanTurretDef).
    #[derive(Debug, Clone, Copy)]
    pub enum PelicanTurret {}

    /// A silo with a missile and its targeting remote, or a stratagem that calls one in.
    ///
    /// An entity of this kind implements [`SiloDef`](crate::content::SiloDef), and a stratagem
    /// [`SiloStratagemDef`](crate::content::SiloStratagemDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Silo {}

    /// A silo's missile. It implements [`SiloMissileDef`](crate::content::SiloMissileDef).
    #[derive(Debug, Clone, Copy)]
    pub enum SiloMissile {}

    /// A silo's targeting remote. It implements [`SiloRemoteDef`](crate::content::SiloRemoteDef).
    #[derive(Debug, Clone, Copy)]
    pub enum SiloRemote {}

    /// A weapon that fires projectiles. It implements [`GunDef`](crate::content::GunDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Gun {}

    /// A weapon that fires a beam. It implements [`BeamWeaponDef`](crate::content::BeamWeaponDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Beam {}

    /// A weapon that fires an arc. It implements [`ArcWeaponDef`](crate::content::ArcWeaponDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Arc {}

    /// A weapon that sprays, such as a flamethrower. It implements [`SprayWeaponDef`](crate::content::SprayWeaponDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Spray {}

    /// A weapon that is thrown, such as a grenade. It implements [`ThrowableDef`](crate::content::ThrowableDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Throwable {}

    /// A weapon that strikes, such as a hatchet. It implements [`MeleeWeaponDef`](crate::content::MeleeWeaponDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Melee {}
}

/// A kind of weapon, from [`kind`].
pub trait WeaponKind: Sized + 'static {
    /// The type of its base's id.
    type Base: Copy + Into<ItemId>;
    /// What a builder has for it besides the settings of every weapon.
    #[doc(hidden)]
    type More: Clone + Debug;
    #[doc(hidden)]
    fn of_builder(builder: &WeaponBuilderOf<Self>) -> WeaponView<'_>;
}

/// A kind that the weapon `T` can say it is, because it has the kind's trait.
pub trait WeaponKindOf<T>: WeaponKind {
    #[doc(hidden)]
    fn of(weapon: &T) -> WeaponView<'_>;
}

/// A [`Weapon`](super::Weapon) as what it is more precisely, with the settings of that kind.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum WeaponView<'a> {
    /// Any weapon.
    Any,
    /// One that fires projectiles.
    Gun(&'a dyn Gun),
    /// One that fires a beam.
    Beam(&'a dyn BeamWeapon),
    /// One that fires an arc.
    Arc(&'a dyn ArcWeapon),
    /// One that sprays.
    Spray(&'a dyn SprayWeapon),
    /// One that is thrown.
    Throwable(&'a dyn Throwable),
    /// One that strikes.
    Melee(&'a dyn MeleeWeapon),
}

/// A kind of entity, from [`kind`].
pub trait EntityKind: Sized + 'static {
    /// The type of its base's id, or [`NoBase`].
    type Base: Copy + Into<Option<ResourceId>>;
    /// Whether it has a base.
    #[doc(hidden)]
    const HAS_BASE: bool = true;
    /// What a builder has for it besides the settings of every entity.
    #[doc(hidden)]
    type More: Clone + Debug;
    #[doc(hidden)]
    fn of_builder(builder: &EntityBuilderOf<Self>) -> EntityView<'_>;
}

/// The id that entities of a kind have.
pub trait EntityKindId: EntityKind {
    /// Such as a [`SentryId`].
    type Id: Copy + Into<ResourceId>;
    #[doc(hidden)]
    fn of_kind(id: ResourceId) -> Self::Id;
}

/// Those that have no id of their own.
macro_rules! any_id {
    ($($kind:ident)*) => {$(
        impl EntityKindId for kind::$kind {
            type Id = ResourceId;

            fn of_kind(id: ResourceId) -> ResourceId {
                id
            }
        }
    )*};
}
any_id!(Any Parts);

/// A kind that the entity `T` can say it is, because it has the kind's trait.
pub trait EntityKindOf<T>: EntityKind {
    #[doc(hidden)]
    fn of(entity: &T) -> EntityView<'_>;
}

/// An [`Entity`](super::Entity) as what it is more precisely, with the settings of that kind.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum EntityView<'a> {
    /// Any entity.
    Any,
    /// A sentry.
    Sentry(&'a dyn Sentry),
    /// A Pelican.
    Pelican(&'a dyn Pelican),
    /// The turret on a Pelican's chin.
    PelicanTurret(&'a dyn PelicanTurret),
    /// A silo.
    Silo(&'a dyn Silo),
    /// A silo's missile.
    SiloMissile(&'a dyn SiloMissile),
    /// A silo's targeting remote.
    SiloRemote(&'a dyn SiloRemote),
}

/// A kind of stratagem, from [`kind`].
pub trait StratagemKind: Sized + 'static {
    /// The type of its base's id.
    type Base: Copy + Into<StratagemId>;
    /// What a builder has for it besides the settings of every stratagem.
    #[doc(hidden)]
    type More: Clone + Debug;
    #[doc(hidden)]
    fn of_builder(builder: &StratagemBuilderOf<Self>) -> StratagemView<'_>;
}

/// A kind that the stratagem `T` can say it is, because it has the kind's trait.
pub trait StratagemKindOf<T>: StratagemKind {
    #[doc(hidden)]
    fn of(stratagem: &T) -> StratagemView<'_>;
}

/// A [`Stratagem`](super::Stratagem) as what it is more precisely, with the settings of that kind.
#[derive(Clone, Copy)]
#[non_exhaustive]
pub enum StratagemView<'a> {
    /// Any stratagem.
    Any,
    /// One that calls in a sentry.
    Sentry(&'a dyn SentryStratagem),
    /// One that calls in a Pelican.
    Pelican(&'a dyn PelicanStratagem),
    /// One that calls in a silo.
    Silo(&'a dyn SiloStratagem),
}

impl WeaponKind for kind::Any {
    type Base = ItemId;
    type More = ();

    fn of_builder(_: &WeaponBuilderOf<Self>) -> WeaponView<'_> {
        WeaponView::Any
    }
}

impl<T> WeaponKindOf<T> for kind::Any {
    fn of(_: &T) -> WeaponView<'_> {
        WeaponView::Any
    }
}

impl EntityKind for kind::Any {
    type Base = ResourceId;
    type More = ();

    fn of_builder(_: &EntityBuilderOf<Self>) -> EntityView<'_> {
        EntityView::Any
    }
}

impl<T> EntityKindOf<T> for kind::Any {
    fn of(_: &T) -> EntityView<'_> {
        EntityView::Any
    }
}

impl EntityKind for kind::Parts {
    type Base = NoBase;
    type More = ();
    const HAS_BASE: bool = false;

    fn of_builder(_: &EntityBuilderOf<Self>) -> EntityView<'_> {
        EntityView::Any
    }
}

impl<T> EntityKindOf<T> for kind::Parts {
    fn of(_: &T) -> EntityView<'_> {
        EntityView::Any
    }
}

impl StratagemKind for kind::Any {
    type Base = StratagemId;
    type More = ();

    fn of_builder(_: &StratagemBuilderOf<Self>) -> StratagemView<'_> {
        StratagemView::Any
    }
}

impl<T> StratagemKindOf<T> for kind::Any {
    fn of(_: &T) -> StratagemView<'_> {
        StratagemView::Any
    }
}
