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
//! The Helldiver of this machine's player is [`Mod::helldiver`], which can do more.

use std::mem::MaybeUninit;

use hellforge_sys as sys;

use crate::act::{NEEDS, act};
use crate::helldiver::{Limb, LimbState};
use crate::id::{EntityId, StatusId};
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

impl Entity<'_> {
    /// Its id, which a mod can keep for later.
    pub fn id(self) -> EntityId {
        self.id
    }

    /// Whether this machine simulates it. `None` when there is no such entity, or HellForge cannot tell on this game build.
    ///
    /// Needs mod SDK 16.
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

    /// Gives it a status effect. It can be a Helldiver, an enemy or anything else that can have one.
    ///
    /// `buildup` is above 0 and at most 1000, and 100 is a full hit. HellForge takes the effects in
    /// [`vanilla::status`](crate::vanilla::status) and refuses others. Only the host of a mission can do it. Needs mod SDK
    /// 11.
    pub fn apply_status(self, status: StatusId, buildup: f32) -> Result<(), Error> {
        act!(self.hf, apply_status(self.id.0, status.0, buildup))
    }

    /// Credits its kills to its owner, when that is this machine's player. It can be a turret, for example.
    ///
    /// It works only while the player is alone in the game. Needs mod SDK 11.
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
