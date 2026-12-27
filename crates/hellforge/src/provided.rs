//! Content that one mod adds and others use, such as a projectile that the guns of several mods fire.
//!
//! HellForge numbers projectiles, damage types and the like as mods add them, so another mod has no constant for their ids. It
//! has a [`Provided`] instead: the name, and the type of the id that HellForge gives for it. Those are in a library crate that
//! all the mods use:
//!
//! ```
//! use hellforge::id::ProjectileId;
//! use hellforge::provided::{OtherMod, Provided};
//!
//! /// The mod that adds what the others use: its id, and its name for players.
//! pub const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
//!
//! pub const HEAVY_ROUND: Provided<ProjectileId> = CORE.provides("heavy_round");
//! ```
//!
//! The mod that adds it takes the name from there:
//!
//! ```
//! # use hellforge::{id::ProjectileId, provided::{OtherMod, Provided}};
//! # const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
//! # const HEAVY_ROUND: Provided<ProjectileId> = CORE.provides("heavy_round");
//! use hellforge::content::ProjectileDef;
//! use hellforge::register;
//! use hellforge::vanilla::projectile;
//!
//! struct HeavyRound;
//!
//! #[register]
//! impl ProjectileDef for HeavyRound {
//!     const NAME: Option<&'static str> = Some(HEAVY_ROUND.name());
//!     const BASE: ProjectileId = projectile::MG206_HEAVY_MACHINE_GUN;
//! }
//! # fn main() {}
//! ```
//!
//! The others use it with [`provided`](crate::content::provided), where they would have [`own`](crate::content::own) for a definition
//! of their own. Each says first that it [needs](Mod::needs) the other mod:
//!
//! ```
//! # use hellforge::{id::ProjectileId, provided::{OtherMod, Provided}};
//! # const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
//! # const HEAVY_ROUND: Provided<ProjectileId> = CORE.provides("heavy_round");
//! use hellforge::content::{EntityDef, SentryDef, Use, kind, provided};
//! use hellforge::id::SentryId;
//! use hellforge::vanilla::sentry;
//! use hellforge::{Init, Mod, Result};
//!
//! struct HeavySentry;
//!
//! impl EntityDef for HeavySentry {
//!     type Kind = kind::Sentry;
//!     const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
//! }
//!
//! impl SentryDef for HeavySentry {
//!     const PROJECTILE: Option<Use<ProjectileId>> = Some(provided(HEAVY_ROUND));
//! }
//!
//! #[hellforge::mod_entry]
//! fn init(hf: &Mod<Init>) -> Result {
//!     hf.needs(CORE)?;
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! The kinds do not mix, as they do not for `own`:
//!
//! ```compile_fail,E0308
//! # use hellforge::{content::{Use, provided}, id::{DamageId, ProjectileId}, provided::{OtherMod, Provided}};
//! # const HEAVY_ROUND: Provided<ProjectileId> = OtherMod::new("yourname.arsenal-core", "Arsenal: Core").provides("heavy_round");
//! const DAMAGE: Option<Use<DamageId>> = Some(provided(HEAVY_ROUND));
//! ```
//!
//! # The order of the mods
//!
//! HellForge sets mods up in the order of their ids, on every machine alike, whatever their order on the Mods page. What a mod
//! uses must be there by then, so **the id of the mod that adds it has to come first**: `yourname.arsenal-core` is before
//! `yourname.arsenal-sentry`. An id that others start with is before them all, as `yourname.arsenal` is. The order is that of the
//! characters' codes, in which `-` and `.` are before digits, those before `_`, and that before letters.
//!
//! [`Mod::needs`] fails when the ids are the wrong way round, on every start, so the mod's author sees it at once.
//!
//! # What can be provided
//!
//! What [`Mod::find`] finds by its name: projectiles, damage types, explosions, beams, arcs, stratagems, entities and weapons. The
//! ids that can are [`ProvidedId`]s. A resource, such as a texture, has its full name in every mod, so a
//! [`Resource`](crate::content::Resource) with that name needs none of this.
//!
//! In the repository, `examples/arsenal` is such a library, `examples/arsenal-core` the mod that adds what it names, and
//! `examples/arsenal-sentry` one that uses it.

use std::any::TypeId;
use std::marker::PhantomData;

use crate::id::*;
use crate::session::{ModKind, Named};
use crate::{Context, Error, Init, Mod};

/// Another mod, whose content this one uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OtherMod {
    id: &'static str,
    title: &'static str,
}

impl OtherMod {
    /// The mod with this id, such as `yourname.arsenal-core`, and the name that players see on the Mods page.
    pub const fn new(id: &'static str, title: &'static str) -> Self {
        Self { id, title }
    }

    /// Its id.
    pub const fn id(self) -> &'static str {
        self.id
    }

    /// Its name for players.
    pub const fn title(self) -> &'static str {
        self.title
    }

    /// What this mod adds under a name. The type says what that is.
    ///
    /// It is the name that the definition has there: its `NAME`, or its type's. A weapon's is that of its model, as in
    /// `provides("yourname/arsenal/rifle")`.
    pub const fn provides<Id: ProvidedId>(self, name: &'static str) -> Provided<Id> {
        Provided { by: self, name, id: PhantomData }
    }
}

/// Something that [another mod](OtherMod) adds, by its name, from [`OtherMod::provides`]. See [the module](self).
///
/// [`provided`](crate::content::provided) uses it in a definition, a builder takes it as it is, and [`Mod::provided`] has its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Provided<Id> {
    by: OtherMod,
    name: &'static str,
    id: PhantomData<fn() -> Id>,
}

impl<Id> Provided<Id> {
    /// The name, for the definition in the mod that adds it.
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// The mod that adds it.
    pub const fn by(self) -> OtherMod {
        self.by
    }

    /// The name that HellForge has it under. It puts the mod's id before a short one.
    fn full_name(self) -> String {
        if self.name.contains(['/', ':']) { self.name.to_owned() } else { format!("{}:{}", self.by.id, self.name) }
    }
}

impl<Id: ProvidedId<Found = ResourceId>> Provided<Id> {
    /// The same as any entity, for what takes no [`SentryId`] or the like.
    pub const fn entity(self) -> Provided<ResourceId> {
        Provided { by: self.by, name: self.name, id: PhantomData }
    }
}

mod sealed {
    pub trait Sealed {}
}

/// An id of something that a mod can [provide](self) for others.
#[diagnostic::on_unimplemented(
    message = "HellForge cannot find a `{Self}` by its name, so no mod can provide it",
    label = "not an id such as `ProjectileId` or `SentryId`"
)]
pub trait ProvidedId: sealed::Sealed + Copy + 'static {
    /// What HellForge finds.
    #[doc(hidden)]
    type Found: Named;
    /// What it is, in words.
    #[doc(hidden)]
    const WHAT: &'static str;
    #[doc(hidden)]
    fn from_named(found: Self::Found) -> Self;
}

macro_rules! provided_ids {
    ($($id:ident: $found:ident, $what:literal, $new:expr;)*) => {$(
        impl sealed::Sealed for $id {}
        impl ProvidedId for $id {
            type Found = $found;
            const WHAT: &'static str = $what;

            fn from_named(found: $found) -> Self {
                $new(found)
            }
        }
    )*};
}
provided_ids! {
    ItemId: ItemId, "weapon", |id| id;
    ProjectileId: ProjectileId, "projectile", |id| id;
    DamageId: DamageId, "damage type", |id| id;
    ExplosionId: ExplosionId, "explosion", |id| id;
    BeamId: BeamId, "beam", |id| id;
    ArcId: ArcId, "arc", |id| id;
    StratagemId: StratagemId, "stratagem", |id| id;
    ResourceId: ResourceId, "entity", |id| id;
    SentryId: ResourceId, "entity", |id: ResourceId| SentryId::new(id.get());
    PelicanId: ResourceId, "entity", |id: ResourceId| PelicanId::new(id.get());
    PelicanTurretId: ResourceId, "entity", |id: ResourceId| PelicanTurretId::new(id.get());
    SiloId: ResourceId, "entity", |id: ResourceId| SiloId::new(id.get());
    SiloMissileId: ResourceId, "entity", |id: ResourceId| SiloMissileId::new(id.get());
    SiloRemoteId: ResourceId, "entity", |id: ResourceId| SiloRemoteId::new(id.get());
}

/// Why a mod cannot use [another](OtherMod), in [`Error::Needs`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, thiserror::Error)]
#[non_exhaustive]
pub enum NeedsReason {
    /// It is not in the session: the player does not have it, or it is switched off.
    #[error("is not switched on")]
    NotThere,
    /// It is in the session, but its init function failed or its DLL did not load. Its own log says why.
    #[error("did not load")]
    NotLoaded,
    /// The mods' ids are in [the wrong order](self#the-order-of-the-mods).
    #[error("HellForge sets up later, because its id comes after this mod's")]
    SetUpLater,
}

impl<C: Context> Mod<C> {
    /// Why this mod cannot use the other one, if so.
    fn problem_with(&self, other: OtherMod) -> Result<Option<NeedsReason>, Error> {
        let mods = self.mods()?;
        let mut found = mods.iter().filter(|found| found.id == other.id).peekable();
        let Some(first) = found.peek() else { return Ok(Some(NeedsReason::NotThere)) };
        // One that is set up later has not loaded yet either, and that is not its fault. A live one can say that it has.
        let is_init = TypeId::of::<C>() == TypeId::of::<Init>();
        if is_init && first.kind == ModKind::Code && *other.id > *self.id() {
            return Ok(Some(NeedsReason::SetUpLater));
        }
        Ok((!found.any(|found| found.loaded)).then_some(NeedsReason::NotLoaded))
    }
}

/// # Other mods
///
/// See [`provided`](crate::provided).
impl<C: Context> Mod<C> {
    /// The id of something that another mod added.
    ///
    /// Definitions do not need it: they have [`provided(...)`](crate::content::provided). This is for the rest, such as a listener:
    ///
    /// ```
    /// use hellforge::event::Spawn;
    /// use hellforge::id::SentryId;
    /// use hellforge::provided::{OtherMod, Provided};
    /// use hellforge::{Game, Mod, Result, on};
    ///
    /// const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
    /// const HEAVY_SENTRY: Provided<SentryId> = CORE.provides("HeavySentry");
    ///
    /// #[on(spawn)]
    /// fn landed(hf: &Mod<Game>, spawn: &Spawn) -> Result {
    ///     if spawn.resource == Some(hf.provided(HEAVY_SENTRY.entity())?) {
    ///         hf.log("a heavy sentry is down");
    ///     }
    ///     Ok(())
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The error is [`Error::Needs`] when the other mod is not there, and [`Error::NotProvided`] when it is but has nothing of
    /// that kind and name. A mod that can do without the other handles it in its init function. One that cannot calls
    /// [`needs`](Self::needs) first.
    ///
    /// Needs mod SDK 6.
    pub fn provided<Id: ProvidedId>(&self, content: Provided<Id>) -> Result<Id, Error> {
        if let Some(found) = self.find(&content.full_name())? {
            return Ok(Id::from_named(found));
        }
        let Provided { by: other, name, id: _ } = content;
        // An older HellForge does not list the mods.
        Err(match self.problem_with(other) {
            Ok(Some(reason)) => Error::Needs { other, reason },
            Ok(None) | Err(_) => Error::NotProvided { other, what: Id::WHAT, name },
        })
    }
}

/// # Other mods
impl Mod<Init> {
    /// Fails when another mod is not there to be [used](crate::provided), and tells the player so on this mod's row of the
    /// launcher's Mods page.
    ///
    /// Call it first in the init function, and return its error. HellForge does not take content back, so a mod that finds out
    /// only when it uses the other's leaves in the game what it had added by then.
    ///
    /// ```
    /// use hellforge::provided::OtherMod;
    /// use hellforge::{Init, Mod, Result};
    ///
    /// const CORE: OtherMod = OtherMod::new("yourname.arsenal-core", "Arsenal: Core");
    ///
    /// #[hellforge::mod_entry]
    /// fn init(hf: &Mod<Init>) -> Result {
    ///     hf.needs(CORE)?;
    ///     Ok(())
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// HellForge itself knows nothing of this: it does not switch the other mod on, or load it first. The other mod's id
    /// [must come before](crate::provided#the-order-of-the-mods) this mod's.
    ///
    /// Needs mod SDK 10, and 16 for the line on the Mods page.
    pub fn needs(&self, other: OtherMod) -> Result<(), Error> {
        let Some(reason) = self.problem_with(other)? else { return Ok(()) };
        let error = Error::Needs { other, reason };
        // An older HellForge has no such line. The error is in the mod's log all the same.
        let _ = match reason {
            NeedsReason::NotThere => self.set_status(format_args!("Switch on {}, which this mod needs", other.title)),
            _ => self.set_status(&error),
        };
        Err(error)
    }
}
