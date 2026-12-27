//! What a mod does to the player's own Helldiver, and what it knows of others.
//!
//! [`Mod::helldiver`] is the Helldiver of this machine's player:
//!
//! ```
//! use hellforge::{Game, Mod, Result, event::{Stat, StatGrowth}, on};
//!
//! #[on(stat)]
//! fn drain(hf: &Mod<Game>, growth: &StatGrowth) -> Result {
//!     if growth.stat == Stat::Kills {
//!         hf.helldiver().heal(10.0)?;
//!     }
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! HellForge does these through the game's own functions, which it knows on one build of the game. On another it refuses
//! them, as it does when there is no Helldiver, or it is down. Each is then a [`Refused`](Error::Refused) with the reason.
//!
//! [`Mod::set_passives`] has the player's armor give other passives than its own.

use std::mem::MaybeUninit;
use std::num::NonZeroU32;

use hellforge_sys as sys;

use crate::act::{NEEDS, act};
use crate::context::array_text;
use crate::id::{EntityId, PassiveId, StatusId};
use crate::module::api_fn;
use crate::{Context, Error, Game, Mod};

/// The Helldiver of this machine's player, from [`Mod::helldiver`].
///
/// The game does what these ask in this update or the next.
#[derive(Debug, Clone, Copy)]
#[must_use = "it does nothing by itself"]
pub struct Helldiver<'a>(&'a Mod<Game>);

/// A limb of a Helldiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Limb {
    /// The head, with 85 health.
    Head = sys::HF_LIMB_HEAD,
    /// The chest, with 60 health.
    Chest = sys::HF_LIMB_CHEST,
    /// The left arm, with 35 health.
    LeftArm = sys::HF_LIMB_LEFT_ARM,
    /// The right arm, with 35 health.
    RightArm = sys::HF_LIMB_RIGHT_ARM,
    /// The left leg, with 45 health.
    LeftLeg = sys::HF_LIMB_LEFT_LEG,
    /// The right leg, with 45 health.
    RightLeg = sys::HF_LIMB_RIGHT_LEG,
}

impl Limb {
    /// Every limb, from the head down.
    pub const ALL: [Self; 6] = [Self::Head, Self::Chest, Self::LeftArm, Self::RightArm, Self::LeftLeg, Self::RightLeg];
}

/// How a [`Limb`] is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LimbState {
    /// Its health.
    pub health: i32,
    /// Its health when it is whole.
    pub max_health: i32,
    /// Whether it is injured.
    pub injured: bool,
}

impl Helldiver<'_> {
    /// Heals this much health, above 0, up to the most it can have. Each limb gets the same share.
    ///
    /// Needs mod SDK 11.
    pub fn heal(self, health: f32) -> Result<(), Error> {
        act!(self.0, heal(health))
    }

    /// Heals a limb in full, and its injury.
    ///
    /// Needs mod SDK 11.
    pub fn heal_limb(self, limb: Limb) -> Result<(), Error> {
        act!(self.0, heal_limb(limb as u32))
    }

    /// Damages a limb, by at most its health when it is whole. As with any hit, the Helldiver may die of it.
    ///
    /// It needs a mission. Needs mod SDK 11.
    ///
    /// ```
    /// # use hellforge::{Error, Game, Mod, helldiver::Limb};
    /// # use std::num::NonZeroU32;
    /// # fn example(hf: &Mod<Game>) -> Result<(), Error> {
    /// hf.helldiver().injure(Limb::LeftLeg, const { NonZeroU32::new(20).unwrap() })
    /// # }
    /// ```
    pub fn injure(self, limb: Limb, damage: NonZeroU32) -> Result<(), Error> {
        // HellForge refuses what is above a limb's health, so also this.
        let damage = i32::try_from(damage.get()).unwrap_or(i32::MAX);
        act!(self.0, injure(limb as u32, damage))
    }

    /// Adds to its velocity: metres a second along x, y and up, each at most 25. The sum is at most 50 metres a second.
    ///
    /// Walking sets the sideways speed again in every update, so only a push up is sure to be felt. Needs mod SDK 11.
    ///
    /// ```
    /// # fn example(hf: &hellforge::Mod<hellforge::Game>) -> Result<(), hellforge::Error> {
    /// hf.helldiver().push([0.0, 0.0, 12.0])
    /// # }
    /// ```
    pub fn push(self, velocity: [f32; 3]) -> Result<(), Error> {
        act!(self.0, add_velocity(velocity.as_ptr()))
    }

    /// Uses a supply of the B-1 Supply Pack that it wears on itself, as the player can.
    ///
    /// It needs a mission. Needs mod SDK 11.
    pub fn resupply_from_pack(self) -> Result<(), Error> {
        act!(self.0, resupply_from_pack())
    }
}

/// # Helldivers
impl Mod<Game> {
    /// The Helldiver of this machine's player. What it is asked to do is refused while there is none.
    pub fn helldiver(&self) -> Helldiver<'_> {
        Helldiver(self)
    }

    /// How a limb of a Helldiver is now, or `None` when the entity is not a Helldiver on this machine, or HellForge cannot
    /// tell on this build of the game.
    ///
    /// It can be any player's. Needs mod SDK 11.
    pub fn limb(&self, helldiver: EntityId, limb: Limb) -> Result<Option<LimbState>, Error> {
        let limb_state = self.require("limb_state", NEEDS, api_fn!(self, limb_state))?;
        let mut out = MaybeUninit::<sys::HfLimbState>::zeroed();
        // SAFETY: the loader's function, with this mod, on the game thread, fills the struct in. It takes any number for
        // the entity, and any bytes are a valid `HfLimbState`.
        let (found, out) = unsafe {
            (limb_state(self.raw().as_ptr(), helldiver.0, limb as u32, out.as_mut_ptr()) != 0, out.assume_init())
        };
        let state = LimbState { health: out.health, max_health: out.max_health, injured: out.injured != 0 };
        Ok(found.then_some(state))
    }

    /// Gives a status effect to an entity: a Helldiver, an enemy or anything else that can have it.
    ///
    /// `buildup` is above 0 and at most 1000, and 100 is a full hit. HellForge takes the effects in
    /// [`vanilla::status`](crate::vanilla::status) and refuses others. Only the host of a mission can do it. Needs mod SDK
    /// 11.
    ///
    /// ```
    /// # use hellforge::{Error, Game, Mod, id::EntityId, vanilla::status};
    /// # fn example(hf: &Mod<Game>, enemy: EntityId) -> Result<(), Error> {
    /// hf.apply_status(enemy, status::FIRE, 100.0)
    /// # }
    /// ```
    pub fn apply_status(&self, entity: EntityId, status: StatusId, buildup: f32) -> Result<(), Error> {
        act!(self, apply_status(entity.0, status.0, buildup))
    }
}

/// The passives that the player's armor gives, for [`Mod::set_passives`]. `None` is what the player wears.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Passives {
    /// The armor's.
    pub armor: Option<PassiveId>,
    /// A second one, in the slot of the helmet's. It adds the bonuses that the first does not have.
    pub second: Option<PassiveId>,
}

impl Passives {
    /// What the player wears.
    pub const WORN: Self = Self { armor: None, second: None };

    fn from_raw(armor: u32, second: u32) -> Self {
        let passive = |id| (id != sys::HF_PASSIVE_KIT).then_some(PassiveId(id));
        Self { armor: passive(armor), second: passive(second) }
    }
}

/// What [`Mod::passives`] knows.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct PassivesState {
    /// What was last [set](Mod::set_passives), by any mod.
    pub set: Passives,
    /// What the player has now, or `None` when there is no player, or HellForge cannot tell on this build of the game.
    pub now: Option<PassivesNow>,
    /// How it goes, in HellForge's words, such as `held`, or why it waits.
    pub status: String,
}

/// The passives of the player now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PassivesNow {
    /// The armor's.
    pub armor: PassiveId,
    /// The second one.
    pub second: PassiveId,
    /// What the armor that the player wears gives by itself.
    pub worn_armor: PassiveId,
    /// What the helmet that the player wears gives by itself.
    pub worn_second: PassiveId,
    /// How many players are in the game. With more than one, what was set waits.
    pub players: u32,
}

/// # Armor passives
impl<C: Context> Mod<C> {
    /// Has the player's armor give these passives in place of its own, until [`Passives::WORN`] is set.
    ///
    /// It holds only while the player is alone in the game, and also after a change of armor. All mods share it: the last
    /// one to set it has it. [`passives`](Self::passives) says how it goes.
    ///
    /// Integrated Explosives and the Adreno-Defibrillator work only on an armor that has them. Needs mod SDK 6.
    ///
    /// ```
    /// use hellforge::{Init, Mod, Result, helldiver::Passives, vanilla::passive};
    ///
    /// #[hellforge::mod_entry]
    /// fn init(hf: &Mod<Init>) -> Result {
    ///     hf.set_passives(Passives { second: Some(passive::PEAK_PHYSIQUE), ..Passives::WORN })?;
    ///     Ok(())
    /// }
    /// # fn main() {}
    /// ```
    pub fn set_passives(&self, passives: Passives) -> Result<(), Error> {
        let set_passives = self.require("set_passives", 6, api_fn!(self, set_passives))?;
        let [armor, second] = [passives.armor, passives.second].map(|id| id.map_or(sys::HF_PASSIVE_KIT, |id| id.0));
        // SAFETY: the loader's function, with this mod. It has a lock of its own, so any thread may call it.
        match unsafe { set_passives(self.raw().as_ptr(), armor, second) } {
            0 => Err(Error::refused(self, "set_passives")),
            _ => Ok(()),
        }
    }

    /// The player's passives now, and how it goes with those that were [set](Self::set_passives).
    ///
    /// Needs mod SDK 6.
    pub fn passives(&self) -> Result<PassivesState, Error> {
        let get_passives = self.require("get_passives", 6, api_fn!(self, get_passives))?;
        let mut out = MaybeUninit::<sys::HfPassives>::zeroed();
        // SAFETY: as in `set_passives`. It fills the struct in, and any bytes are a valid `HfPassives`.
        let (known, out) = unsafe { (get_passives(self.raw().as_ptr(), out.as_mut_ptr()) != 0, out.assume_init()) };
        let now = PassivesNow {
            armor: PassiveId(out.armor),
            second: PassiveId(out.second),
            worn_armor: PassiveId(out.kit_armor),
            worn_second: PassiveId(out.kit_second),
            players: out.players,
        };
        Ok(PassivesState {
            set: Passives::from_raw(out.want_armor, out.want_second),
            now: known.then_some(now),
            status: array_text(&out.status),
        })
    }
}
