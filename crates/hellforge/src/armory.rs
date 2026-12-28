//! What the armory shows, and what the player has put on an item.
//!
//! A mod's own screen can offer what the armory does not, such as the [ammunition](crate::content::WeaponDef::AMMUNITION) of
//! a weapon:
//!
//! ```
//! use hellforge::armory::slot;
//! use hellforge::id::{AttachmentId, ItemId};
//! use hellforge::{Error, Game, Mod};
//!
//! fn load(hf: &Mod<Game>, rifle: ItemId, heavy: AttachmentId) -> Result<(), Error> {
//!     if hf.item_pick(rifle, slot::AMMUNITION)? != Some(heavy) {
//!         hf.set_item_pick(rifle, slot::AMMUNITION, heavy)?;
//!     }
//!     Ok(())
//! }
//! ```

use std::fmt;
use std::marker::PhantomData;

use hellforge_sys as sys;

use crate::id::{AttachmentId, ItemId, PaintId};
use crate::module::api_fn;
use crate::{Context, Error, Mod};

/// What the armory shows, from [`Mod::armory`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct ArmoryView {
    /// Which of its screens it is.
    pub screen: ArmoryScreen,
    /// The weapon that the player customizes or has selected. On the armour's pages it is a piece of armour.
    pub item: Option<ItemId>,
}

/// A screen of the armory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ArmoryScreen {
    /// The lists of what the player has.
    Items,
    /// Where one weapon is customized.
    Customize,
}

/// A slot of an item, which takes an `Id`: one of [`slot`].
pub struct Slot<Id> {
    number: u32,
    takes: PhantomData<fn(Id)>,
}

impl<Id> Slot<Id> {
    const fn new(number: u32) -> Self {
        Self { number, takes: PhantomData }
    }
}

impl<Id> Clone for Slot<Id> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Id> Copy for Slot<Id> {}

impl<Id> fmt::Debug for Slot<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Slot").field(&self.number).finish()
    }
}

/// The slots of a weapon. HellForge has no names for the others.
pub mod slot {
    use super::Slot;
    use crate::id::{AttachmentId, PaintId};

    /// The optic.
    pub const OPTIC: Slot<AttachmentId> = Slot::new(2);
    /// The paint. An item that is not a weapon, such as a backpack's card, has only this one.
    pub const PAINT: Slot<PaintId> = Slot::new(3);
    /// The muzzle.
    pub const MUZZLE: Slot<AttachmentId> = Slot::new(4);
    /// The magazine.
    pub const MAGAZINE: Slot<AttachmentId> = Slot::new(5);
    /// The ammunition, which the armory does not show.
    pub const AMMUNITION: Slot<AttachmentId> = Slot::new(6);
}

mod sealed {
    pub trait Sealed {}
}

/// What goes in a [`Slot`]: an [`AttachmentId`] or a [`PaintId`].
pub trait Pick: sealed::Sealed + Copy {
    #[doc(hidden)]
    fn from_raw(id: u32) -> Self;
    #[doc(hidden)]
    fn to_raw(self) -> u32;
}

macro_rules! picks {
    ($($id:ident)*) => {$(
        impl sealed::Sealed for $id {}
        impl Pick for $id {
            fn from_raw(id: u32) -> Self {
                Self(id)
            }

            fn to_raw(self) -> u32 {
                self.0
            }
        }
    )*};
}
picks!(AttachmentId PaintId);

/// # The armory
///
/// See [`armory`](crate::armory).
impl<C: Context> Mod<C> {
    /// What the armory shows now, or `None` when the player is not in it.
    ///
    /// Needs mod SDK 22 and the `nightly` feature.
    pub fn armory(&self) -> Result<Option<ArmoryView>, Error> {
        let armory_weapon = self.require("armory_weapon", 22, api_fn!(self, armory_weapon))?;
        let mut menu = 0;
        // SAFETY: the loader's function, with this mod and room for the menu, from any thread.
        let item = unsafe { armory_weapon(self.raw().as_ptr(), &mut menu) };
        let screen = match menu {
            sys::HF_MENU_ARMORY => ArmoryScreen::Items,
            sys::HF_MENU_CUSTOMIZE => ArmoryScreen::Customize,
            _ => return Ok(None),
        };
        Ok(Some(ArmoryView { screen, item: (item != 0).then_some(ItemId(item)) }))
    }

    /// What the player has in a [`slot`] of an item. `None` when that is nothing, or before the game has the player's
    /// customizations.
    ///
    /// Needs mod SDK 23 and the `nightly` feature.
    pub fn item_pick<Id: Pick>(&self, item: ItemId, slot: Slot<Id>) -> Result<Option<Id>, Error> {
        let item_pick = self.require("item_pick", 23, api_fn!(self, item_pick))?;
        // SAFETY: the loader's function, with this mod. It takes any numbers.
        let pick = unsafe { item_pick(self.raw().as_ptr(), item.0, slot.number) };
        Ok((pick != 0).then(|| Id::from_raw(pick)))
    }

    /// Puts something in a [`slot`] of an item, as the player does in the armory. It is saved with the player's
    /// customizations. That of a primary or secondary weapon goes to the other players with the loadout.
    ///
    /// The game does it in a later update. A weapon that is already in the mission stays as it is until the game makes it
    /// anew. HellForge refuses what is not for the slot, an attachment that the weapon does not have, and any pick for a
    /// support weapon of the game's that it has none for.
    ///
    /// The slot says which kind of id it takes:
    ///
    /// ```compile_fail,E0308
    /// # use hellforge::{Error, Game, Mod, armory::slot, id::{AttachmentId, ItemId}};
    /// # fn example(hf: &Mod<Game>, rifle: ItemId, drum: AttachmentId) {
    /// let _ = hf.set_item_pick(rifle, slot::PAINT, drum);
    /// # }
    /// ```
    ///
    /// Needs mod SDK 23 and the `nightly` feature.
    pub fn set_item_pick<Id: Pick>(&self, item: ItemId, slot: Slot<Id>, pick: Id) -> Result<(), Error> {
        let set_item_pick = self.require("set_item_pick", 23, api_fn!(self, set_item_pick))?;
        // SAFETY: the loader's function, with this mod. It checks each number.
        match unsafe { set_item_pick(self.raw().as_ptr(), item.0, slot.number, pick.to_raw()) } {
            0 => Ok(()),
            _ => Err(Error::refused(self, "set_item_pick")),
        }
    }
}
