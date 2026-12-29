//! New weapons, projectiles and what they do, new stratagems and the entities they call in, new enemies, new looks,
//! boosters, and a new difficulty level.
//!
//! Each is a type that implements a trait: [`WeaponDef`], [`ProjectileDef`], [`DamageDef`], [`ExplosionDef`], [`BeamDef`],
//! [`ArcDef`], [`EntityDef`], [`StratagemDef`], [`HeadingDef`], [`CountdownDef`], [`AbilityDef`], [`EnemyDef`],
//! [`EnemySquadDef`], [`EnemySwapDef`], [`AttachmentDef`], [`PaintDef`], [`SkinDef`], [`BoosterDef`] or [`DifficultyDef`]. Most are a copy of something of the game's, and the trait's constants say what is
//! different. One that is left out is `None`, which keeps the base's.
//!
//! ```
//! use hellforge::content::{DamageDef, GunDef, ProjectileDef, Resource, Unit, Use, WeaponDef, kind, own};
//! use hellforge::id::{DamageId, ItemId, ProjectileId};
//! use hellforge::vanilla::{damage, item, projectile};
//! use hellforge::register;
//!
//! struct HeavyBolt;
//! impl DamageDef for HeavyBolt {
//!     const BASE: Option<DamageId> = Some(damage::LAS58_TALON);
//!     const SCALE: Option<f32> = Some(5.0);
//! }
//!
//! struct Bolt;
//! impl ProjectileDef for Bolt {
//!     const BASE: ProjectileId = projectile::LAS58_TALON;
//!     const DAMAGE: Option<Use<DamageId>> = Some(own(&HeavyBolt));
//! }
//!
//! struct Rifle;
//! #[register]
//! impl WeaponDef for Rifle {
//!     type Kind = kind::Gun;
//!     const BASE: ItemId = item::AR23_LIBERATOR;
//!     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
//!     const NAME: Option<&'static str> = Some("Liberator Talon");
//!     const DESIGNATION: Option<&'static str> = Some("AR-23T");
//!     const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));
//! }
//! impl GunDef for Rifle {
//!     const MAGAZINE: Option<u32> = Some(60);
//! }
//! # fn main() {}
//! ```
//!
//! [`#[register]`](macro@crate::register) adds the weapon, and with it the projectile and the damage it uses. For what is
//! only sometimes added, call [`Mod::add`] in the init function instead. A [damage type](DamageDef) can also be made without
//! a base.
//!
//! The model is one that the mod's `hellforge-data.json` makes. [`resources!`](macro@crate::resources) turns the names in that
//! file into constants, so that a misspelt one does not compile.
//!
//! The kinds do not mix:
//!
//! ```compile_fail,E0308
//! # use hellforge::{content::*, id::*, vanilla::*};
//! # struct Blast;
//! # impl ExplosionDef for Blast { const BASE: ExplosionId = explosion::R36_ERUPTOR_IMPACT; }
//! struct Bolt;
//! impl ProjectileDef for Bolt {
//!     const BASE: ProjectileId = projectile::LAS58_TALON;
//!     const DAMAGE: Option<Use<DamageId>> = Some(own(&Blast)); // an explosion
//! }
//! ```
//!
//! # Kinds of weapons
//!
//! [`WeaponDef`] has the settings that every weapon has. Its [`Kind`](WeaponDef::Kind) says what the weapon is more
//! precisely, and that [`kind`] has a trait with more, which the type implements too:
//!
//! | Kind | Trait | For |
//! | --- | --- | --- |
//! | [`kind::Gun`] | [`GunDef`] | projectiles |
//! | [`kind::Beam`] | [`BeamWeaponDef`] | beams |
//! | [`kind::Arc`] | [`ArcWeaponDef`] | arcs |
//! | [`kind::Spray`] | [`SprayWeaponDef`] | flamethrowers and other sprays |
//! | [`kind::Throwable`] | [`ThrowableDef`] | grenades and what else is thrown |
//! | [`kind::Melee`] | [`MeleeWeaponDef`] | what strikes |
//! | [`kind::Any`] | none | any weapon |
//!
//! The crate cannot tell what a [`BASE`](WeaponDef::BASE) is. When it lacks what a setting changes, the mod's log says so.
//!
//! # Stratagems and entities
//!
//! A stratagem calls in an entity, which is anything the game can spawn. Both say what they are with a [`kind`]. There is a
//! trait with the settings of each kind, which builds on the one with the settings that all have. So a sentry has an
//! [`EntityDef`] and a [`SentryDef`]:
//!
//! ```
//! use hellforge::content::*;
//! use hellforge::id::{ItemId, ProjectileId, SentryId, StratagemId};
//! use hellforge::vanilla::{item, projectile, sentry, stratagem};
//! use hellforge::{code, register};
//!
//! struct Round;
//! impl ProjectileDef for Round {
//!     const BASE: ProjectileId = projectile::MG206_HEAVY_MACHINE_GUN;
//! }
//!
//! struct HeavySentry;
//! impl EntityDef for HeavySentry {
//!     type Kind = kind::Sentry;
//!     const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
//!     const DESIGNATION: Option<&'static str> = Some("A/MG-101");
//! }
//! impl SentryDef for HeavySentry {
//!     const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Round));
//!     const FIRE_RATE: Option<f32> = Some(400.0);
//! }
//!
//! struct CallHeavySentry;
//! #[register]
//! impl StratagemDef for CallHeavySentry {
//!     type Kind = kind::Sentry;
//!     const NAME: &'static str = "heavy_sentry";
//!     const BASE: StratagemId = stratagem::AMG43_MACHINE_GUN_SENTRY;
//!     const TITLE: Option<&'static str> = Some("Heavy Sentry");
//!     code! { Down, Up, Right, Right, Right, Left }
//!     const LOADS_ITEM: Option<ItemId> = Some(item::MG206_HEAVY_MACHINE_GUN); // it has the round
//! }
//! impl SentryStratagemDef for CallHeavySentry {
//!     const SENTRY: Use<SentryId> = own(&HeavySentry);
//! }
//! # fn main() {}
//! ```
//!
//! A Pelican has a [`PelicanDef`], and its turret a [`PelicanTurretDef`]. A [`PelicanStratagemDef`] calls it in.
//!
//! A silo has a [`SiloDef`], its missile a [`SiloMissileDef`], and its targeting remote a [`SiloRemoteDef`]. A
//! [`SiloStratagemDef`] calls it in. The remote can have a [`CountdownDef`], which holds the launch for some seconds.
//!
//! What has no kind of its own yet is of [`kind::Any`]. Such an entity sets the fields of its components in
//! [`EntityDef::FIELDS`] or [`EntityDef::tune`], and such a stratagem has a [`PAYLOAD`](StratagemDef::PAYLOAD).
//!
//! An entity can also be put together from [parts](EntityDef::PARTS): components, each as another entity has it. They go in
//! the place of its base's, or make up all of it when it is of [`kind::Parts`].
//!
//! The constants that are lists have macros that write them: [`parts!`](crate::parts), [`mounts!`](crate::mounts),
//! [`set_fields!`](crate::set_fields), [`code!`](crate::code), [`editor_entities!`](crate::editor_entities),
//! [`add_tags!`](crate::add_tags) and [`remove_tags!`](crate::remove_tags). An enemy's are [`with_tags!`](crate::with_tags),
//! [`without_tags!`](crate::without_tags) and [`packages!`](crate::packages), and a look's are [`swaps!`](crate::swaps) and
//! [`swatch!`](crate::swatch). A difficulty level's are [`mission_rules!`](crate::mission_rules).
//!
//! # Enemies
//!
//! An [`EnemyDef`] has the game send an entity as an enemy: beside one of its own enemies, or in a [`Group`] with its own
//! weights, cost and difficulty levels. An [`EnemySquadDef`] is a mix of groups that the game sends, which is how the enemies
//! of a mod's own group get to the map. An [`EnemySwapDef`] has one enemy spawn in place of another, such as on planets with
//! a modifier.
//!
//! A [`DifficultyDef`] is a level after Super Helldive, with more enemies, objectives or time.
//!
//! # Attachments and looks
//!
//! An [`AttachmentDef`] is a magazine, a muzzle or another part that players put on the mod's weapons in the armory. A
//! [`PaintDef`] is a look for weapons, and a [`SkinDef`] one for vehicles, the hellpod and the Pelican.
//!
//! An attachment can also be [ammunition](WeaponDef::AMMUNITION), which has the weapon fire a projectile of the mod's. The
//! armory has no place to choose it, so a screen of the mod's does, with [`Mod::set_item_pick`]. All of that needs
//! mod SDK 23.
//!
//! # Boosters
//!
//! A [`BoosterDef`] is a booster for the loadout. It does what its base does, or what the mod does while
//! [`Mod::booster_active`] says that the mission has it. Boosters need mod SDK 21.
//!
//! # Where stratagems are listed
//!
//! A mod's own stratagem has a [`HEADING`](StratagemDef::HEADING). [`Mod::place_stratagem`] puts the game's own and those of
//! other mods under one too, and [`Mod::set_stratagem_icon`] gives the game's own another icon. Both need
//! mod SDK 23.
//!
//! # Values from the init function
//!
//! What HellForge gets is a [`Weapon`], [`Projectile`], [`Entity`], [`Stratagem`] and so on: the trait's name without `Def`.
//! These have a method for each of the constants, and every definition has them by itself. So does a builder, for values
//! that are worked out in the init function, such as from a settings file. HellForge takes new content in init only.
//!
//! ```
//! use hellforge::content::{DamageBuilder, GunBuilder, ProjectileBuilder, Resource};
//! use hellforge::vanilla::{damage, item, projectile};
//! use hellforge::{Init, Mod, Result};
//!
//! # fn read_settings() -> Result<Vec<(String, f32)>> { Ok(vec![]) }
//! #[hellforge::mod_entry]
//! fn init(hf: &Mod<Init>) -> Result {
//!     for (name, scale) in read_settings()? {
//!         let damage = DamageBuilder::new(format!("{name}_damage")).base(damage::LAS58_TALON).scale(scale);
//!         let damage = hf.add(&damage)?;
//!         let bolt = ProjectileBuilder::new(format!("{name}_bolt"), projectile::LAS58_TALON).damage(damage);
//!         let bolt = hf.add(&bolt)?;
//!         let model = Resource::from_string(format!("yourname/your_mod/{name}"))?;
//!         let weapon = hf.add(&GunBuilder::new(item::AR23_LIBERATOR, model).name(name).projectile(bolt).magazine(60))?;
//!         hf.log(format_args!("added weapon {}", weapon.item));
//!     }
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! A type of the mod's can implement them too, and [`Mod::add`] takes a `&dyn Weapon`.
//!
//! # Changing it further
//!
//! A weapon or an entity has more than its settings: its magazine, its rates of fire and the rest are
//! [fields](crate::fields) of its components. Those without a setting of their own go in [`WeaponDef::FIELDS`] or
//! [`EntityDef::FIELDS`]. For values that are worked out, there is [`WeaponDef::tune`] or [`EntityDef::tune`], or
//! [`Mod::set`] after [`Mod::add`]. The settings of the other kinds are all that HellForge has names for.
//!
//! # Content of other mods
//!
//! A mod can use what another one added, with [`provided`] in place of [`own`]. [The module of that name](crate::provided) says how.
//!
//! # What HellForge says later
//!
//! That content was added means HellForge took it in. What it can only see when the game loads its data is in the mod's log:
//! that the base does not exist or has no beam to replace, that one of the game's tables is full. It does not take
//! content back either. When a mod fails to load, what it had added by then stays in the game.
//!
//! In co-op, every player needs the same mod.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use crate::id::*;
use crate::provided::{Provided, ProvidedId};
use crate::{Context, Error, Init, Mod};

mod add;
#[cfg(feature = "sdk-21")]
mod boosters;
mod customization;
mod difficulty;
mod enemies;
mod family;
mod kinds;
#[cfg(feature = "sdk-23")]
mod placing;
mod reason;
pub(crate) mod resource;
mod values;

#[cfg(feature = "sdk-21")]
pub use boosters::{Booster, BoosterBuilder, BoosterDef};
#[cfg(feature = "sdk-17")]
pub use customization::{Attachment, AttachmentBuilder, AttachmentDef, Weapons};
#[cfg(feature = "sdk-18")]
pub use customization::{Paint, PaintBuilder, PaintDef, Skin, SkinBuilder, SkinDef, TextureSwap};
#[cfg(feature = "sdk-5")]
pub use difficulty::{Difficulty, DifficultyBuilder, DifficultyDef, MissionRule};
#[cfg(feature = "sdk-17")]
pub use enemies::{
    DirectorTag, Enemy, EnemyBuilder, EnemyDef, EnemySquad, EnemySquadBuilder, EnemySquadDef, EnemySquadId, EnemySwap,
    EnemySwapBuilder, EnemySwapDef, EnemySwapId, Factions, Group, Levels, Members, Players, Size, SquadKind,
};
pub use family::{
    EntityKind, EntityKindId, EntityKindOf, EntityView, StratagemKind, StratagemKindOf, StratagemView, WeaponKind,
    WeaponKindOf, WeaponView,
};
#[cfg(feature = "sdk-7")]
pub use kinds::{Ability, AbilityBuilder, AbilityDef, Countdown, CountdownBuilder, CountdownDef};
#[cfg(feature = "sdk-17")]
pub use kinds::{
    Arc, ArcBuilder, ArcDef, Beam, BeamBuilder, BeamDef, Explosion, ExplosionBuilder, ExplosionDef, PartsBuilder,
};
#[cfg(feature = "sdk-6")]
pub use kinds::{
    ArcWeapon, ArcWeaponBuilder, ArcWeaponDef, BeamWeapon, BeamWeaponBuilder, BeamWeaponDef, Gun, GunBuilder, GunDef,
    MeleeWeapon, MeleeWeaponBuilder, MeleeWeaponDef, Pelican, PelicanBuilder, PelicanDef, PelicanStratagem,
    PelicanStratagemBuilder, PelicanStratagemDef, PelicanTurret, PelicanTurretBuilder, PelicanTurretDef, Sentry,
    SentryBuilder, SentryDef, SentryStratagem, SentryStratagemBuilder, SentryStratagemDef, Silo, SiloBuilder, SiloDef,
    SiloMissile, SiloMissileBuilder, SiloMissileDef, SiloRemote, SiloRemoteBuilder, SiloRemoteDef, SiloStratagem,
    SiloStratagemBuilder, SiloStratagemDef, SprayWeapon, SprayWeaponBuilder, SprayWeaponDef, Throwable,
    ThrowableBuilder, ThrowableDef,
};
#[cfg(feature = "sdk-3")]
pub use kinds::{Damage, DamageBuilder, DamageDef, Projectile, ProjectileBuilder, ProjectileDef};
#[cfg(feature = "sdk-4")]
pub use kinds::{
    Entity, EntityBuilder, EntityBuilderOf, EntityDef, Stratagem, StratagemBuilder, StratagemBuilderOf, StratagemDef,
};
#[cfg(feature = "sdk-8")]
pub use kinds::{Heading, HeadingBuilder, HeadingDef};
#[cfg(feature = "sdk-2")]
pub use kinds::{Weapon, WeaponBuilder, WeaponBuilderOf, WeaponDef};
pub use reason::InvalidReason;
pub use resource::{Icon, Material, Other, Particles, Resource, SoundBank, Texture, Unit};
pub use values::{
    Beacon, Burst, Category, Direction, EditorEntity, Mount, NoBase, Orbit, Package, Part, Payload, Traits, Uses,
};

/// What a definition is: `type Kind = kind::Sentry;`.
///
/// Each kind but [`Any`](kind::Any) and [`Parts`](kind::Parts) has a trait with the settings that only it has, which the type
/// must implement too.
pub mod kind {
    pub use super::family::kind::Any;
    #[cfg(feature = "sdk-17")]
    pub use super::family::kind::Parts;
    #[cfg(feature = "sdk-6")]
    pub use super::family::kind::{
        Arc, Beam, Gun, Melee, Pelican, PelicanTurret, Sentry, Silo, SiloMissile, SiloRemote, Spray, Throwable,
    };
}

/// Which damage type, projectile, entity or other content something uses.
///
/// [`vanilla`] makes it from one of the game's, [`own`] from one of the mod's, [`provided`] from one of another mod's, and
/// `into()` from any id.
#[derive(Clone, Copy)]
pub struct Use<Id: 'static>(Used<Id>);

#[derive(Clone, Copy)]
enum Used<Id: 'static> {
    Id(Id),
    Own(&'static dyn Definition<Id>),
    /// With what finds it, because not every `Id` can be provided.
    Provided(Provided<Id>, fn(&Mod<Init>, Provided<Id>) -> Result<Id, Error>),
}

/// Uses one of the game's.
pub const fn vanilla<Id: Copy>(id: Id) -> Use<Id> {
    Use(Used::Id(id))
}

/// Uses a definition of the mod's, which is added when it has not been yet.
pub const fn own<Id, T: Definition<Id>>(definition: &'static T) -> Use<Id> {
    Use(Used::Own(definition))
}

/// Uses what [another mod](crate::provided) added, which must be set up before this one.
pub const fn provided<Id: ProvidedId>(content: Provided<Id>) -> Use<Id> {
    Use(Used::Provided(content, Mod::<Init>::provided::<Id>))
}

impl<Id: Copy> Use<Id> {
    fn id(self, hf: &Mod<Init>) -> Result<Id, Error> {
        match self.0 {
            Used::Id(id) => Ok(id),
            Used::Own(definition) => definition.define(hf),
            Used::Provided(content, find) => find(hf, content),
        }
    }

    /// The id of what is only added after the content that uses it, with [`add_after`](Self::add_after).
    fn id_ahead(self, hf: &Mod<Init>) -> Result<Id, Error> {
        match self.0 {
            Used::Own(definition) => definition.id_ahead(hf),
            _ => self.id(hf),
        }
    }

    /// When it is what brought the content that uses it, that is still to be added, and this is its key.
    fn add_after(self, hf: &Mod<Init>) -> Result<Option<Key>, Error> {
        let Used::Own(definition) = self.0 else { return Ok(None) };
        match definition.being_added(hf) {
            None => definition.define(hf).map(|_| None),
            awaited => Ok(awaited),
        }
    }
}

impl<Id> From<Id> for Use<Id> {
    fn from(id: Id) -> Self {
        Self(Used::Id(id))
    }
}

impl<Id: ProvidedId> From<Provided<Id>> for Use<Id> {
    fn from(content: Provided<Id>) -> Self {
        provided(content)
    }
}

impl<Id: fmt::Debug> fmt::Debug for Use<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Used::Id(id) => f.debug_tuple("Use").field(id).finish(),
            Used::Own(definition) => f.debug_tuple("Use").field(&format_args!("{}", definition.type_name())).finish(),
            Used::Provided(content, _) => f.debug_tuple("Use").field(content).finish(),
        }
    }
}

/// The ids of a weapon that was added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct WeaponId {
    /// In the armory and in loadouts.
    pub item: ItemId,
    /// What its entities are, and what finds its [fields](crate::fields).
    pub entity: ResourceId,
}

/// The ids of a [`WeaponDef`], which come from the name of its model.
///
/// ```
/// use hellforge::content::{WeaponDef, WeaponIds};
/// use hellforge::event::WeaponChange;
/// # use hellforge::{content::{Resource, Unit, kind}, id::ItemId, vanilla::item};
/// use hellforge::{Game, Mod, on};
///
/// # struct Rifle;
/// # impl WeaponDef for Rifle {
/// #     type Kind = kind::Any;
/// #     const BASE: ItemId = item::AR23_LIBERATOR;
/// #     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
/// # }
/// #[on(weapon)]
/// fn held(hf: &Mod<Game>, change: &WeaponChange) {
///     if change.now.resource == Some(Rifle::ENTITY) {
///         hf.log("the rifle is out");
///     }
/// }
/// # fn main() {}
/// ```
#[cfg(feature = "sdk-2")]
pub trait WeaponIds: WeaponDef {
    /// What its entities are, and what finds its [fields](crate::fields).
    const ENTITY: ResourceId = ResourceId::new(Self::UNIT.hash());
    /// In the armory and in loadouts.
    const ITEM: ItemId = ItemId(match (Self::UNIT.hash() >> 32) as u32 {
        0 => 1,
        item => item,
    });
}

#[cfg(feature = "sdk-2")]
impl<T: WeaponDef> WeaponIds for T {}

/// What [`Mod::add`] takes: anything with one of the traits, such as a [`WeaponDef`], a [`WeaponBuilder`] or a
/// `dyn Weapon`. `Id` is what HellForge calls it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not content that can be added",
    label = "implement a definition for it, such as `WeaponDef`, `EntityDef` or `StratagemDef`"
)]
pub trait Content<Id> {
    #[doc(hidden)]
    fn add_to(&self, hf: &Mod<Init>) -> Result<Id, Error>;
}

/// A type with a definition, such as a [`WeaponDef`], [`EntityDef`] or [`StratagemDef`]. It is added once.
///
/// `Id` is what [`own`] can use it as. A [`SentryDef`] is one of a [`SentryId`], and also of a [`ResourceId`], as every
/// entity is.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a definition of new content that has a `{Id}`",
    label = "implement the definition for it, such as `ProjectileDef` for a `ProjectileId`"
)]
pub trait Definition<Id>: Sync + 'static {
    /// Adds it, when it has not been yet.
    #[doc(hidden)]
    fn define(&self, hf: &Mod<Init>) -> Result<Id, Error>;
    /// The id that it has once it is added, for a kind where that is known before.
    #[doc(hidden)]
    fn id_ahead(&self, hf: &Mod<Init>) -> Result<Id, Error> {
        self.define(hf)
    }
    #[doc(hidden)]
    fn being_added(&self, _: &Mod<Init>) -> Option<Key> {
        None
    }
    #[doc(hidden)]
    fn type_name(&self) -> &'static str {
        std::any::type_name::<Self>()
    }
}

/// Makes what has a kind's trait content.
macro_rules! kinds {
    ($($(#[$cfg:meta])* $trait:ident $def:ident $add:ident($Id:ty) $(ahead $ahead:ident)?;)*) => {$(
        $(#[$cfg])*
        impl<T: $trait + ?Sized> Content<$Id> for T {
            fn add_to(&self, hf: &Mod<Init>) -> Result<$Id, Error> {
                let Some(definition) = self.definition() else { return add::$add(hf, self) };
                if let Some(id) = added(hf, definition) {
                    return Ok(id);
                }
                let key = key(hf, definition, TypeId::of::<$Id>());
                let _adding = Adding::start(key, self.type_name())?;
                let id = add::$add(hf, self).inspect_err(|_| forget_waiting(key))?;
                WAITING.with_borrow_mut(|waiting| waiting.retain(|(awaited, _)| *awaited != key));
                keep(hf, definition, id);
                Ok(id)
            }
        }

        $(#[$cfg])*
        impl<T: $def> Definition<$Id> for T {
            fn define(&self, hf: &Mod<Init>) -> Result<$Id, Error> {
                self.add_to(hf)
            }

            $(fn id_ahead(&self, hf: &Mod<Init>) -> Result<$Id, Error> {
                add::$ahead(hf, self)
            }

            fn being_added(&self, hf: &Mod<Init>) -> Option<Key> {
                Some(key(hf, TypeId::of::<T>(), TypeId::of::<$Id>())).filter(Adding::has)
            })?
        }
    )*};
}
kinds! {
    #[cfg(feature = "sdk-2")]
    Weapon WeaponDef weapon(WeaponId);
    #[cfg(feature = "sdk-3")]
    Projectile ProjectileDef projectile(ProjectileId);
    #[cfg(feature = "sdk-3")]
    Damage DamageDef damage(DamageId);
    #[cfg(feature = "sdk-17")]
    Explosion ExplosionDef explosion(ExplosionId);
    #[cfg(feature = "sdk-17")]
    Beam BeamDef beam(BeamId);
    #[cfg(feature = "sdk-17")]
    Arc ArcDef arc(ArcId);
    #[cfg(feature = "sdk-4")]
    Entity EntityDef entity(ResourceId);
    #[cfg(feature = "sdk-4")]
    Stratagem StratagemDef stratagem(StratagemId);
    #[cfg(feature = "sdk-8")]
    Heading HeadingDef heading(HeadingId);
    #[cfg(feature = "sdk-7")]
    Countdown CountdownDef countdown(CountdownId);
    #[cfg(feature = "sdk-7")]
    Ability AbilityDef ability(AbilityId);
    #[cfg(feature = "sdk-17")]
    Enemy EnemyDef enemy(EnemyId);
    #[cfg(feature = "sdk-17")]
    EnemySquad EnemySquadDef enemy_squad(EnemySquadId);
    #[cfg(feature = "sdk-17")]
    EnemySwap EnemySwapDef enemy_swap(EnemySwapId);
    #[cfg(feature = "sdk-17")]
    Attachment AttachmentDef attachment(AttachmentId) ahead attachment_id;
    #[cfg(feature = "sdk-18")]
    Paint PaintDef paint(PaintId);
    #[cfg(feature = "sdk-18")]
    Skin SkinDef skin(SkinId);
    #[cfg(feature = "sdk-21")]
    Booster BoosterDef booster(BoosterId);
    #[cfg(feature = "sdk-5")]
    Difficulty DifficultyDef difficulty(DifficultyLevel);
}

/// As one of the weapons in the armory, beside the game's.
#[cfg(feature = "sdk-2")]
impl<T: kinds::WeaponDef> Definition<ItemId> for T {
    fn define(&self, hf: &Mod<Init>) -> Result<ItemId, Error> {
        Content::<WeaponId>::add_to(self, hf).map(|id| id.item)
    }
}

/// An [`Entity`] whose type says what kind of entity it is, which [`Mod::add_entity`] takes: any with an [`EntityDef`], and
/// every builder of entities.
#[diagnostic::on_unimplemented(
    message = "the type of `{Self}` does not say what kind of entity it is",
    label = "implement `EntityDef` for it, or use `Mod::add`, which returns a `ResourceId`"
)]
pub trait EntityOfKind: kinds::Entity {
    /// The id of its kind, such as a [`SentryId`]. It is a [`ResourceId`] for one of [`kind::Any`].
    type Id: Copy + Into<ResourceId>;
    #[doc(hidden)]
    fn of_kind(id: ResourceId) -> Self::Id;
}

impl<T: kinds::EntityDef<Kind: EntityKindId>> EntityOfKind for T {
    type Id = <T::Kind as EntityKindId>::Id;

    fn of_kind(id: ResourceId) -> Self::Id {
        T::Kind::of_kind(id)
    }
}

impl<K: EntityKindId> EntityOfKind for kinds::EntityBuilderOf<K> {
    type Id = K::Id;

    fn of_kind(id: ResourceId) -> K::Id {
        K::of_kind(id)
    }
}

/// Makes a kind of entity a definition of its own id too.
macro_rules! kinds_of_entity {
    ($($kind:ident $def:ident($id:ident);)*) => {$(
        impl EntityKindId for family::kind::$kind {
            type Id = $id;

            fn of_kind(id: ResourceId) -> $id {
                $id::new(id.get())
            }
        }

        /// As any entity.
        impl From<$id> for Use<ResourceId> {
            fn from(id: $id) -> Self {
                ResourceId::from(id).into()
            }
        }

        #[cfg(feature = "sdk-6")]
        impl<T: kinds::$def> Definition<$id> for T {
            fn define(&self, hf: &Mod<Init>) -> Result<$id, Error> {
                hf.add_entity(self)
            }
        }
    )*};
}
kinds_of_entity! {
    Sentry SentryDef(SentryId);
    Pelican PelicanDef(PelicanId);
    PelicanTurret PelicanTurretDef(PelicanTurretId);
    Silo SiloDef(SiloId);
    SiloMissile SiloMissileDef(SiloMissileId);
    SiloRemote SiloRemoteDef(SiloRemoteId);
}

/// The mod, the type of a definition, and which of its kinds. A process has one mod for each copy of this crate, but for
/// the tests.
type Key = (usize, TypeId, TypeId);

/// The definitions that were added, with their ids.
static ADDED: Mutex<Option<HashMap<Key, Box<dyn Any + Send>>>> = Mutex::new(None);

fn key(hf: &Mod<impl Context>, definition: TypeId, id: TypeId) -> Key {
    (hf.raw().as_ptr().addr(), definition, id)
}

fn added<Id: Copy + 'static>(hf: &Mod<impl Context>, definition: TypeId) -> Option<Id> {
    let added = ADDED.lock().unwrap_or_else(PoisonError::into_inner);
    added.as_ref()?.get(&key(hf, definition, TypeId::of::<Id>()))?.downcast_ref().copied()
}

fn keep<Id: Send + 'static>(hf: &Mod<impl Context>, definition: TypeId, id: Id) {
    let key = key(hf, definition, TypeId::of::<Id>());
    ADDED.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default().insert(key, Box::new(id));
}

fn forget(key: Key) {
    if let Some(added) = ADDED.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
        added.remove(&key);
    }
}

/// Has a definition that was kept wait for one that is still being added.
fn wait(awaited: Key, kept: Key) {
    WAITING.with_borrow_mut(|waiting| waiting.push((awaited, kept)));
}

/// Forgets what is only whole with a definition that could not be added.
fn forget_waiting(key: Key) {
    WAITING.with_borrow_mut(|waiting| {
        waiting.extract_if(.., |(awaited, _)| *awaited == key).for_each(|(_, it)| forget(it))
    });
}

/// A definition that is being added, until this is dropped.
struct Adding;

thread_local! {
    /// The definitions that are being added, each for the one before it.
    static ADDING: RefCell<Vec<Key>> = const { RefCell::new(Vec::new()) };
    /// What is being added, each with a definition that was kept but needs it.
    static WAITING: RefCell<Vec<(Key, Key)>> = const { RefCell::new(Vec::new()) };
}

impl Adding {
    /// An entity can carry one that carries it. Adding those would not end.
    fn start(key: Key, name: &str) -> Result<Self, Error> {
        ADDING.with_borrow_mut(|adding| {
            if adding.contains(&key) {
                return Err(Error::Invalid { content: name.to_owned(), reason: InvalidReason::UsesItself });
            }
            adding.push(key);
            Ok(Self)
        })
    }

    fn has(key: &Key) -> bool {
        ADDING.with_borrow(|adding| adding.contains(key))
    }
}

impl Drop for Adding {
    fn drop(&mut self) {
        ADDING.with_borrow_mut(Vec::pop);
    }
}

/// For `#[register]`.
#[doc(hidden)]
pub fn register<Id>(hf: &Mod<Init>, content: &impl Content<Id>) -> Result<(), Error> {
    content.add_to(hf).map(drop)
}

/// # Content
///
/// See [`content`](crate::content).
impl Mod<Init> {
    /// Adds a weapon, an entity, a stratagem or other content, and returns its id.
    ///
    /// It takes a type with a definition, such as `hf.add(&Rifle)`, a builder, or anything else that is a
    /// [`Weapon`](crate::content::Weapon) or one of the other kinds. A definition is added once, with what it uses: after
    /// that, this returns the same id. Anything else is added each time, and needs a name of its own.
    ///
    /// ```compile_fail,E0277
    /// # use hellforge::{Init, Mod};
    /// struct Rifle; // without `impl WeaponDef for Rifle`
    /// # fn example(hf: &Mod<Init>) {
    /// let _ = hf.add(&Rifle);
    /// # }
    /// ```
    pub fn add<Id>(&self, content: &(impl Content<Id> + ?Sized)) -> Result<Id, Error> {
        content.add_to(self)
    }

    /// Adds an entity as [`add`](Self::add) does, and returns the id of its kind, which others of the mod's content take.
    ///
    /// ```
    /// # use hellforge::{content::*, vanilla::*, Error, Init, Mod};
    /// # fn example(hf: &Mod<Init>) -> Result<(), Error> {
    /// let turret = hf.add_entity(&PelicanTurretBuilder::new("turret", pelican::TURRET).magazine(2000))?;
    /// let support = hf.add_entity(&PelicanBuilder::new("support", pelican::TRANSPORT).turret(turret))?;
    /// hf.add(&PelicanStratagemBuilder::new("call", stratagem::EXO45_PATRIOT, support).title("Pelican Support"))?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Its [fields](crate::fields) are found by the [`ResourceId`], which is `turret.into()`. Needs mod SDK 4.
    #[cfg(feature = "sdk-4")]
    pub fn add_entity<T: EntityOfKind>(&self, entity: &T) -> Result<T::Id, Error> {
        Content::<ResourceId>::add_to(entity, self).map(T::of_kind)
    }

    /// Makes an entity fire this projectile: its gun, and every round of its magazine.
    ///
    /// It is for the [`tune`](EntityDef::tune) of an entity of [`kind::Any`]. A [sentry](SentryDef), a
    /// [Pelican's turret](PelicanTurretDef) and a [weapon](WeaponDef) have a setting for it. Needs mod SDK 6.
    ///
    /// ```
    /// # use hellforge::{content::*, id::*, vanilla::*, Error, Init, Mod};
    /// struct Turret;
    /// impl EntityDef for Turret {
    ///     type Kind = kind::Any;
    ///     const BASE: ResourceId = entity::GATLING_SENTRY;
    ///
    ///     fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
    ///         hf.set_projectile(entity, projectile::LAS58_TALON)
    ///     }
    /// }
    /// ```
    #[crate::since(6)]
    pub fn set_projectile(&self, entity: ResourceId, projectile: impl Into<Use<ProjectileId>>) -> Result<(), Error> {
        let projectile = projectile.into().id(self)?;
        add::set_projectile(self, entity, projectile)
    }
}

/// # Content
impl<C: Context> Mod<C> {
    /// The id of a definition that was [added](Mod::add), or `None` when it was not: `hf.id_of(&Bolt)`.
    pub fn id_of<Id: Copy + 'static, T: Content<Id> + Definition<Id>>(&self, _: &T) -> Option<Id> {
        added(self, TypeId::of::<T>())
    }
}
