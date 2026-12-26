//! New weapons, projectiles and what they do.
//!
//! Each is a type that implements a trait: [`WeaponDef`], [`ProjectileDef`], [`DamageDef`], [`ExplosionDef`], [`BeamDef`]
//! or [`ArcDef`]. It is a copy of something of the game's, and the trait's constants say what is different. One that is left
//! out is `None`, which keeps the base's.
//!
//! ```
//! use hellforge::content::{DamageDef, ProjectileDef, Resource, Unit, Use, WeaponDef, own};
//! use hellforge::fields::WeaponMagazine;
//! use hellforge::id::{DamageId, ItemId, ProjectileId, ResourceId};
//! use hellforge::vanilla::{damage, item, projectile};
//! use hellforge::{Error, Init, Mod, register};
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
//!     const BASE: ItemId = item::AR23_LIBERATOR;
//!     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
//!     const NAME: Option<&'static str> = Some("Liberator Talon");
//!     const DESIGNATION: Option<&'static str> = Some("AR-23T");
//!     const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));
//!
//!     fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
//!         hf.set(entity, WeaponMagazine::CAPACITY, 60)
//!     }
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
//! # Values from the init function
//!
//! What HellForge gets is a [`Weapon`], [`Projectile`], [`Damage`], [`Explosion`], [`Beam`] or [`Arc`]. These have a method
//! for each of the constants, and every definition has them by itself. So does a builder, for values that are worked out in
//! the init function, such as from a settings file. HellForge takes new content in init only.
//!
//! ```
//! use hellforge::content::{DamageBuilder, ProjectileBuilder, Resource, WeaponBuilder};
//! use hellforge::fields::WeaponMagazine;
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
//!         let weapon = hf.add(&WeaponBuilder::new(item::AR23_LIBERATOR, model).name(name).projectile(bolt))?;
//!         hf.set(weapon.entity, WeaponMagazine::CAPACITY, 60)?;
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
//! The settings of the other kinds are all that HellForge has names for. A weapon has more: its magazine, its rates of fire
//! and the rest are [fields](crate::fields) of its entity. Set them in [`WeaponDef::tune`], or after [`Mod::add`].
//!
//! # What HellForge says later
//!
//! That content was added means HellForge took it in. What it can only see when the game loads its data is in the mod's log:
//! that the base does not exist or has no beam to replace, that one of the game's tables is full. It does not take
//! content back either. When a mod fails to load, what it had added by then stays in the game.
//!
//! In co-op, every player needs the same mod.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, PoisonError};

use crate::id::*;
use crate::{Context, Error, Init, Mod};

mod add;
mod kinds;
mod resource;

pub use kinds::{
    Arc, ArcBuilder, ArcDef, Beam, BeamBuilder, BeamDef, Damage, DamageBuilder, DamageDef, Explosion, ExplosionBuilder,
    ExplosionDef, Projectile, ProjectileBuilder, ProjectileDef, Weapon, WeaponBuilder, WeaponDef,
};
pub use resource::{Icon, Material, Other, Particles, Resource, SoundBank, Texture, Unit};

/// Which damage type, projectile, explosion, beam or arc something uses.
///
/// [`vanilla`] makes it from one of the game's, [`own`] from one of the mod's, and `into()` from any id.
#[derive(Clone, Copy)]
pub struct Use<Id: 'static>(Used<Id>);

#[derive(Clone, Copy)]
enum Used<Id: 'static> {
    Id(Id),
    Own(&'static (dyn Content<Id> + Sync)),
}

/// Uses one of the game's.
pub const fn vanilla<Id: Copy>(id: Id) -> Use<Id> {
    Use(Used::Id(id))
}

/// Uses a definition of the mod's, which is added when it has not been yet.
pub const fn own<Id, T: Definition<Id>>(definition: &'static T) -> Use<Id> {
    Use(Used::Own(definition))
}

impl<Id: Copy> Use<Id> {
    fn id(self, hf: &Mod<Init>) -> Result<Id, Error> {
        match self.0 {
            Used::Id(id) => Ok(id),
            Used::Own(content) => content.add_to(hf),
        }
    }
}

impl<Id> From<Id> for Use<Id> {
    fn from(id: Id) -> Self {
        Self(Used::Id(id))
    }
}

impl<Id: fmt::Debug> fmt::Debug for Use<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Used::Id(id) => f.debug_tuple("Use").field(id).finish(),
            Used::Own(content) => f.debug_tuple("Use").field(&format_args!("{}", content.content_type())).finish(),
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
/// # use hellforge::{content::{Resource, Unit}, id::ItemId, vanilla::item};
/// use hellforge::{Game, Mod, on};
///
/// # struct Rifle;
/// # impl WeaponDef for Rifle {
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
pub trait WeaponIds: WeaponDef {
    /// What its entities are, and what finds its [fields](crate::fields).
    const ENTITY: ResourceId = ResourceId(Self::UNIT.hash());
    /// In the armory and in loadouts.
    const ITEM: ItemId = ItemId(match (Self::UNIT.hash() >> 32) as u32 {
        0 => 1,
        item => item,
    });
}

impl<T: WeaponDef> WeaponIds for T {}

/// What [`Mod::add`] takes: anything with one of the traits, such as a [`WeaponDef`], a [`WeaponBuilder`] or a
/// `dyn Weapon`. `Id` is what HellForge calls it.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not content that can be added",
    label = "implement `WeaponDef`, `ProjectileDef`, `DamageDef`, `ExplosionDef`, `BeamDef` or `ArcDef` for it"
)]
pub trait Content<Id> {
    #[doc(hidden)]
    fn add_to(&self, hf: &Mod<Init>) -> Result<Id, Error>;
    #[doc(hidden)]
    fn content_type(&self) -> &'static str;
}

/// A type with a [`WeaponDef`], [`ProjectileDef`], [`DamageDef`], [`ExplosionDef`], [`BeamDef`] or [`ArcDef`]. It is added
/// once.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a definition of new content",
    label = "implement `WeaponDef`, `ProjectileDef`, `DamageDef`, `ExplosionDef`, `BeamDef` or `ArcDef` for it"
)]
pub trait Definition<Id>: Content<Id> + Sync + 'static {}

/// Makes what has a kind's trait content.
macro_rules! kinds {
    ($($trait:ident $def:ident $add:ident($Id:ty);)*) => {$(
        impl<T: $trait + ?Sized> Content<$Id> for T {
            fn add_to(&self, hf: &Mod<Init>) -> Result<$Id, Error> {
                let definition = self.definition();
                if let Some(id) = definition.and_then(|definition| added(hf, definition)) {
                    return Ok(id);
                }
                let id = add::$add(hf, self)?;
                if let Some(definition) = definition {
                    let mut added = ADDED.lock().unwrap_or_else(PoisonError::into_inner);
                    added.get_or_insert_default().insert(key(hf, definition, TypeId::of::<$Id>()), Box::new(id));
                }
                Ok(id)
            }

            fn content_type(&self) -> &'static str {
                self.type_name()
            }
        }

        impl<T: $def> Definition<$Id> for T {}
    )*};
}
kinds! {
    Weapon WeaponDef weapon(WeaponId);
    Projectile ProjectileDef projectile(ProjectileId);
    Damage DamageDef damage(DamageId);
    Explosion ExplosionDef explosion(ExplosionId);
    Beam BeamDef beam(BeamId);
    Arc ArcDef arc(ArcId);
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

/// For `#[register]`.
#[doc(hidden)]
pub fn register<Id>(hf: &Mod<Init>, content: &impl Content<Id>) -> Result<(), Error> {
    content.add_to(hf).map(drop)
}

/// # Content
///
/// See [`content`](crate::content).
impl Mod<Init> {
    /// Adds a weapon, projectile, damage type, explosion, beam or arc, and returns its id.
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
}

/// # Content
impl<C: Context> Mod<C> {
    /// The id of a definition that was [added](Mod::add), or `None` when it was not: `hf.id_of(&Bolt)`.
    pub fn id_of<Id: Copy + 'static, T: Definition<Id>>(&self, _: &T) -> Option<Id> {
        added(self, TypeId::of::<T>())
    }
}
