//! What a definition can be more precisely, which its `Kind` says.

use std::fmt::Debug;

use super::kinds::{EntityBuilderOf, StratagemBuilderOf};
use super::{Sentry, SentryStratagem};
use crate::id::*;

/// What a definition is: `type Kind = kind::Sentry;`.
///
/// Each kind has a trait with the settings that only it has, which the type must implement too.
pub mod kind {
    /// Anything. It has no settings but those that all have.
    #[derive(Debug, Clone, Copy)]
    pub enum Any {}

    /// A sentry that fires projectiles from a magazine, or a stratagem that calls one in.
    ///
    /// An entity of this kind implements [`SentryDef`](crate::content::SentryDef), and a stratagem
    /// [`SentryStratagemDef`](crate::content::SentryStratagemDef).
    #[derive(Debug, Clone, Copy)]
    pub enum Sentry {}
}

/// A kind of entity, from [`kind`].
pub trait EntityKind: Sized + 'static {
    /// The type of its base's id.
    type Base: Copy + Into<ResourceId>;
    /// What a builder has for it besides the settings of every entity.
    #[doc(hidden)]
    type More: Clone + Debug;
    #[doc(hidden)]
    fn of_builder(builder: &EntityBuilderOf<Self>) -> EntityView<'_>;
}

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
