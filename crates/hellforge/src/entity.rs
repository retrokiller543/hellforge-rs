//! What a mod knows of an entity in the running game, and does to it.
//!
//! The [events](crate::event) name entities by their [`EntityId`], which a mod can keep. [`Mod::entity`] makes an
//! [`Entity`] of one, for as long as the listener runs:
//!
//! ```
//! use hellforge::{Game, Mod, Result, event::Damage, on, vanilla::status};
//!
//! #[on(damage)]
//! fn burn(hf: &Mod<Game>, damage: &Damage) -> Result {
//!     let target = hf.entity(damage.target);
//!     if target.is_authority()? == Some(true) {
//!         target.apply_status(status::FIRE, 100.0)?;
//!     }
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! The Helldiver of this machine's player is [`Mod::helldiver`], which can do more. [`Mod::players`] has everybody's.
//!
//! What an entity is, its position, its health and its backpack are read from the game's [memory](crate::memory). That works only on the
//! build of the game that this crate knows, and is an [error](Error::GameBuild) on another.

use std::mem::{MaybeUninit, offset_of};

use hellforge_sys as sys;

use crate::act::{NEEDS, act};
#[cfg(feature = "sdk-16")]
use crate::game_fn;
use crate::helldiver::{Limb, LimbState};
use crate::id::{EntityId, ResourceId, StatusId};
#[cfg(not(feature = "sdk-16"))]
use crate::memory::game_fn;
use crate::module::api_fn;
use crate::{Error, Game, Mod};

/// An entity in the running game, from [`Mod::entity`].
///
/// It may be gone by now. What it is asked is then `None`, and what it is told to do is refused.
#[derive(Debug, Clone, Copy)]
#[must_use = "it does nothing by itself"]
pub struct Entity<'a> {
    hf: &'a Mod<Game>,
    id: EntityId,
}

/// The health of an [`Entity`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct HealthState {
    /// Its health.
    pub health: i32,
    /// Its health when it is whole.
    pub max_health: i32,
    /// Whether it lives.
    pub life: Life,
}

/// Whether an [`Entity`] lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Life {
    /// It does.
    Alive,
    /// It is down, and can still get up.
    Downed,
    /// It is dead, and can be there for a while yet.
    Dead,
}

/// Where the health manager has its map of entities to indexes, how long a record of an entity is, and where that has the health
/// and the life.
const HEALTH_MAP: usize = 0x1030;
const HEALTH_RECORD: usize = 0x1B8;
const HEALTH_NOW: usize = 0x14;
const HEALTH_LIFE: usize = 0x19C;
/// The same of the records with the most health it can have.
const MAX_HEALTH_RECORD: usize = 0x1C;
const MAX_HEALTH: usize = 0x14;
/// Where the inventory manager has its map of entities to records, how long a record is, and where that has the backpack.
const INVENTORY_MAP: usize = 0x28;
const INVENTORY_RECORD: usize = 0x30;
const BACKPACK: usize = 0x0C;
/// Where an entity's descriptor has which one it is.
const DESCRIBED: usize = 8;

/// What the game has on every entity.
struct Descriptor {
    kind: Option<ResourceId>,
    /// Its body in the engine.
    unit: u32,
}

impl Entity<'_> {
    /// Its id, which a mod can keep for later.
    pub fn id(self) -> EntityId {
        self.id
    }

    /// Whether this machine simulates it. `None` when there is no such entity, or HellForge cannot tell on this game build.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    pub fn is_authority(self) -> Result<Option<bool>, Error> {
        let is_authority = self.hf.require("is_authority", 16, api_fn!(self.hf, is_authority))?;
        // SAFETY: the loader's function, with this mod, on the game thread. It takes any number for the entity.
        Ok(match unsafe { is_authority(self.hf.raw().as_ptr(), self.id.0) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    /// How a limb of it is now, or `None` when it is not a Helldiver on this machine, or HellForge cannot tell on this build
    /// of the game.
    ///
    /// It can be any player's Helldiver. Needs mod SDK 11.
    ///
    /// ```
    /// # use hellforge::{Error, Game, Mod, event::Heal, helldiver::Limb};
    /// # fn example(hf: &Mod<Game>, heal: &Heal) -> Result<(), Error> {
    /// if let Some(leg) = hf.entity(heal.helldiver).limb_state(Limb::LeftLeg)? {
    ///     hf.log(format_args!("{} of {}", leg.health, leg.max_health));
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[crate::since(11)]
    pub fn limb_state(self, limb: Limb) -> Result<Option<LimbState>, Error> {
        let limb_state = self.hf.require("limb_state", NEEDS, api_fn!(self.hf, limb_state))?;
        let mut out = MaybeUninit::<sys::HfLimbState>::zeroed();
        // SAFETY: the loader's function, with this mod, on the game thread, fills the struct in. It takes any number for
        // the entity, and any bytes are a valid `HfLimbState`.
        let (found, out) = unsafe {
            (limb_state(self.hf.raw().as_ptr(), self.id.0, limb as u32, out.as_mut_ptr()) != 0, out.assume_init())
        };
        let state = LimbState { health: out.health, max_health: out.max_health, injured: out.injured != 0 };
        Ok(found.then_some(state))
    }

    /// What it is, or `None` when it is gone.
    ///
    /// Needs mod SDK 16.
    ///
    /// ```
    /// # use hellforge::{Error, Game, Mod, event::Kill, vanilla::entity};
    /// # fn example(hf: &Mod<Game>, kill: &Kill) -> Result<(), Error> {
    /// if hf.entity(kill.victim).kind()? == Some(entity::CHARGER) {
    ///     hf.log("a Charger is down");
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[crate::since(16)]
    pub fn kind(self) -> Result<Option<ResourceId>, Error> {
        Ok(self.descriptor()?.and_then(|descriptor| descriptor.kind))
    }

    /// Where it is, in metres with z up, or `None` when it is gone or has no body.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    pub fn position(self) -> Result<Option<[f32; 3]>, Error> {
        let Some(Descriptor { unit, .. }) = self.descriptor()? else { return Ok(None) };
        let unit_from_handle = game_fn!(self.hf, HfFn_UnitFromHandle)?;
        let world_position = game_fn!(self.hf, HfFn_UnitNodeWorldPosition)?;
        // SAFETY: the engine's functions, on the game thread. The first takes any number and has null for a unit that is gone, so
        // the second gets only one that is there. Every unit has a node 0.
        let position = unsafe {
            if unit_from_handle(unit).is_null() {
                return Ok(None);
            }
            world_position(unit, 0)
        };
        let position: [f32; 3] = self.hf.memory()?.read(position.addr())?;
        Ok(position.iter().all(|part| part.is_finite()).then_some(position))
    }

    /// Its health, or `None` when it is gone or has none.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    pub fn health(self) -> Result<Option<HealthState>, Error> {
        let memory = self.hf.memory()?;
        let Some(manager) = memory.global(c"HealthManager")? else { return Ok(None) };
        let count: u32 = memory.read(manager + offset_of!(sys::HfHealthManager, count))?;
        let index = memory.index_of(manager + HEALTH_MAP, self.id)?.filter(|&index| index < count as usize);
        let (Some(index), Some(descriptors), Some(records), Some(most)) = (
            index,
            memory.pointer(manager + offset_of!(sys::HfHealthManager, descriptors))?,
            memory.pointer(manager + offset_of!(sys::HfHealthManager, records))?,
            memory.pointer(manager + offset_of!(sys::HfHealthManager, ext))?,
        ) else {
            return Ok(None);
        };
        let Some(descriptor) = memory.pointer(descriptors + index * size_of::<usize>())? else { return Ok(None) };
        if memory.read::<u32>(descriptor + DESCRIBED)? != self.id.0 {
            return Ok(None);
        }
        let record = records + index * HEALTH_RECORD;
        Ok(Some(HealthState {
            health: memory.read(record + HEALTH_NOW)?,
            max_health: memory.read(most + index * MAX_HEALTH_RECORD + MAX_HEALTH)?,
            life: match memory.read::<u32>(record + HEALTH_LIFE)? {
                0 => Life::Alive,
                1 => Life::Downed,
                _ => Life::Dead,
            },
        }))
    }

    /// The backpack that it wears, or `None` when it has none, or is no Helldiver.
    ///
    /// Needs mod SDK 16.
    ///
    /// ```
    /// use hellforge::{Error, Game, Mod, id::ResourceId};
    ///
    /// /// Whether this machine's player wears a backpack of this kind.
    /// fn wears(hf: &Mod<Game>, kind: ResourceId) -> Result<bool, Error> {
    ///     let Some(helldiver) = hf.helldiver().entity()? else { return Ok(false) };
    ///     let Some(backpack) = hf.entity(helldiver).backpack()? else { return Ok(false) };
    ///     Ok(hf.entity(backpack).kind()? == Some(kind))
    /// }
    /// ```
    #[crate::since(16)]
    pub fn backpack(self) -> Result<Option<EntityId>, Error> {
        let memory = self.hf.memory()?;
        let Some(manager) = memory.global(c"InventoryManager")? else { return Ok(None) };
        let (Some(index), Some(records)) = (
            memory.index_of(manager + INVENTORY_MAP, self.id)?,
            memory.pointer(manager + offset_of!(sys::HfInventoryManager, records))?,
        ) else {
            return Ok(None);
        };
        let backpack: u32 = memory.read(records + index * INVENTORY_RECORD + BACKPACK)?;
        let Some(backpack) = EntityId::unless_zero(backpack).filter(|&id| id.0 != u32::MAX) else { return Ok(None) };
        // The game can still have the number of one that is gone.
        Ok(self.hf.entity(backpack).descriptor()?.map(|_| backpack))
    }

    /// `None` when it is gone.
    fn descriptor(self) -> Result<Option<Descriptor>, Error> {
        let descriptor = game_fn!(self.hf, HfFn_EntityDescriptor)?;
        // SAFETY: the game's function, on its thread. It takes any number, and has null for an entity that is gone.
        let descriptor = unsafe { descriptor(self.id.0) };
        if descriptor.is_null() {
            return Ok(None);
        }
        // What it is, in two halves, and then its number and its unit's.
        let [low, high, entity, unit]: [u32; 4] = self.hf.memory()?.read(descriptor.addr())?;
        let kind = ResourceId::try_new(u64::from(low) | u64::from(high) << 32);
        Ok((entity == self.id.0).then_some(Descriptor { kind, unit }))
    }

    /// Gives it a status effect. It can be a Helldiver, an enemy or anything else that can have one.
    ///
    /// `buildup` is above 0 and at most 1000, and 100 is a full hit. HellForge takes the effects in
    /// [`vanilla::status`](crate::vanilla::status) and refuses others. Only the host of a mission can do it. Needs mod SDK
    /// 11.
    #[crate::since(11)]
    pub fn apply_status(self, status: StatusId, buildup: f32) -> Result<(), Error> {
        act!(self.hf, apply_status(self.id.0, status.0, buildup))
    }

    /// Credits its kills to its owner, when that is this machine's player. It can be a turret, for example.
    ///
    /// It works only while the player is alone in the game. Needs mod SDK 11.
    #[crate::since(11)]
    pub fn credit_to_player(self) -> Result<(), Error> {
        act!(self.hf, credit_to_player(self.id.0))
    }
}

/// # Entities
impl Mod<Game> {
    /// The entity with this id, to ask it something or do something to it.
    pub fn entity(&self, id: EntityId) -> Entity<'_> {
        Entity { hf: self, id }
    }
}
