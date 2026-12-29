//! What an attachment changes on its weapon, and the numbers of the game's status effects, in the running game.
//!
//! [`fields`](crate::fields) are the numbers that an entity or a table has one of. These are lists of changes instead, so
//! each of them is found with some numbers of the game's build:
//!
//! ```
//! use hellforge::fields::{Applies, WeaponMagazine};
//! use hellforge::id::ResourceId;
//! use hellforge::stats::{Attachment, Stat};
//! use hellforge::{Error, Game, Mod};
//!
//! /// The attachment `Karbin Rifle Standard`.
//! const MAGAZINE: Attachment = Attachment::new(ResourceId::new(0x16AB_263B_C03B_4F96), 153);
//! const CAPACITY: Stat<u32> = MAGAZINE.stat(WeaponMagazine::CAPACITY, 170592);
//!
//! fn double(hf: &Mod<Game>) -> Result<Applies, Error> {
//!     let rounds = hf.get_stat(CAPACITY)?.base;
//!     hf.set_stat(CAPACITY, 2 * rounds)
//! }
//! ```
//!
//! HellForge's `mappings/attachments.json` has the numbers of each attachment, for one game build: its `resource` and
//! `record`, and for each of its `fields` a `component`, such as `5:136`, and an `offset`. HellForge refuses numbers that do
//! not go together.

use std::ffi::{CStr, CString};
use std::fmt;
use std::marker::PhantomData;
use std::ptr;

use hellforge_sys::{self as sys, HfLiveValue, HfStat, HfValue};

use crate::fields::{Applies, Component, Field, Live, LiveValue, mod_id};
use crate::id::{ResourceId, StatusId};
use crate::module::api_fn;
use crate::{Error, Game, Mod};

mod sealed {
    pub trait Sealed {}
}

/// The value of a [`Stat`]: `u32`, `i32` or `f32`.
pub trait StatValue: LiveValue + sealed::Sealed {}
impl sealed::Sealed for u32 {}
impl sealed::Sealed for i32 {}
impl sealed::Sealed for f32 {}
impl StatValue for u32 {}
impl StatValue for i32 {}
impl StatValue for f32 {}

/// An attachment of a weapon, or the magazine that it has without one, as the list of what it changes on the weapon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Attachment {
    resource: ResourceId,
    record: u32,
}

impl Attachment {
    /// The one with this resource and record.
    pub const fn new(resource: ResourceId, record: u32) -> Self {
        Self { resource, record }
    }

    /// What it sets a field of the weapon to: `offset` is where the game has that number.
    ///
    /// The field says what type it has. Only those of [components](Component) are on a weapon:
    ///
    /// ```compile_fail,E0277
    /// # use hellforge::{fields::DamageInfo, stats::Attachment};
    /// # fn example(magazine: Attachment) {
    /// magazine.stat(DamageInfo::STANDARD_DAMAGE, 170592);
    /// # }
    /// ```
    pub const fn stat<R: Component, T: StatValue>(self, field: Field<R, T>, offset: u32) -> Stat<T> {
        self.numbered(R::NUMBER, field.offset(), offset)
    }

    /// The same for a field that has no name in [`fields`](crate::fields): `numbered(236, 960, offset)` for a `component` of
    /// `236:960`. Its type is the field's `storage` in the file.
    pub const fn numbered<T: StatValue>(self, component: u16, member: u16, offset: u32) -> Stat<T> {
        let Self { resource, record } = self;
        Stat { place: Place::Attachment { resource, record, component, member, offset }, of: PhantomData }
    }
}

/// A number that [`Mod::set_stat`] changes, from [`Attachment::stat`] or [`Stat::status_multiplier`].
pub struct Stat<T> {
    place: Place,
    of: PhantomData<fn() -> T>,
}

#[derive(Debug, Clone, Copy)]
enum Place {
    Attachment { resource: ResourceId, record: u32, component: u16, member: u16, offset: u32 },
    Status { status: StatusId, stat: u32, index: u16 },
}

impl Stat<f32> {
    /// What a status effect multiplies a number of the Helldiver by.
    ///
    /// `stat` is the game's number for what is multiplied, and `index` its place in the effect's list, from 0. HellForge's
    /// `mappings/boosters.json` has the ones of boosters, as a `StatusMultiplier`: the status is its `record`, `stat` its
    /// `component`, and its `offset` is 4 for the first of the list, 12 for the second and so on. The Experimental
    /// Infusion's is `Stat::status_multiplier(StatusId(29), 2, 0)`, for the damage that the Helldiver takes.
    pub const fn status_multiplier(status: StatusId, stat: u32, index: u16) -> Self {
        Self { place: Place::Status { status, stat, index }, of: PhantomData }
    }
}

impl<T: StatValue> Stat<T> {
    /// Runs this with the stat as HellForge takes it.
    fn with_raw<O>(self, run: impl FnOnce(&HfStat) -> O) -> O {
        let (kind, component, resource, record, offset): (&CStr, _, _, _, _) = match self.place {
            Place::Attachment { resource, record, component, member, offset } => {
                (c"EntityDelta", format!("{component}:{member}"), resource.get(), record, offset)
            }
            Place::Status { status, stat, index } => {
                (c"StatusMultiplier", stat.to_string(), 0, status.0, 4 + 8 * u32::from(index))
            }
        };
        let component = CString::new(component).expect("numbers have no NUL");
        run(&HfStat {
            kind: kind.as_ptr(),
            component: component.as_ptr(),
            resource,
            record: record.into(),
            offset,
            type_: T::TYPE,
        })
    }
}

impl<T> Clone for Stat<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Stat<T> {}

impl<T> fmt::Debug for Stat<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.place.fmt(f)
    }
}

/// What a G-109 Urchin gives off while it sticks to its target, for [`Mod::set_urchin_pulse`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum UrchinPulse {
    /// Its own, which stuns.
    Own = 0,
    /// The [impact](crate::vanilla::explosion::PLAS45_EPOCH_IMPACT) of a PLAS-45 Epoch's shot.
    EpochImpact = sys::HF_EXPLOSION_PLAS45_EPOCH_IMPACT,
    /// The [end](crate::vanilla::explosion::PLAS45_EPOCH_CHARGE_2_EXPIRY) of a charged shot of a PLAS-45 Epoch.
    EpochExpiry = sys::HF_EXPLOSION_PLAS45_EPOCH_CHARGE_2_EXPIRY,
}

/// # Live stats
///
/// Changes that [fields](Mod#live-game-data) cannot make while the game runs. They too last for the session, and are not
/// saved.
impl Mod<Game> {
    /// Reads a [stat](crate::stats).
    ///
    /// It is refused when HellForge has not read the stat for its own editors, such as before the game has loaded its data.
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn get_stat<T: StatValue>(&self, stat: Stat<T>) -> Result<Live<T>, Error> {
        let get_stat = self.require("get_stat", 6, api_fn!(self, get_stat))?;
        let none = HfValue { type_: 0, number: 0.0, u64_: 0 };
        let mut out = HfLiveValue { now: none, base: none, mod_: ptr::null() };
        // SAFETY: the loader's function, with this mod. It keeps neither pointer.
        let found = stat.with_raw(|stat| unsafe { get_stat(self.raw().as_ptr(), stat, &mut out) });
        if found == 0 {
            // HellForge logs nothing about it.
            let reason = Some("HellForge knows no such stat, or has not read it yet".to_owned());
            return Err(Error::Refused { call: "get_stat", reason });
        }
        Ok(Live {
            now: T::from_raw(&out.now),
            base: T::from_raw(&out.base),
            // SAFETY: null, or the id of a mod, which lasts for the session.
            base_from: unsafe { mod_id(out.mod_) },
            applies: Applies::Respawn,
        })
    }

    /// Changes a [stat](crate::stats), and says when the change shows: for an attachment, when the weapon is next made. The
    /// mod's next change of the same stat replaces it.
    ///
    /// Needs mod SDK 9.
    #[crate::since(9)]
    pub fn set_stat<T: StatValue>(&self, stat: Stat<T>, value: T) -> Result<Applies, Error> {
        self.change_stat(stat, Some(value.to_raw()))
    }

    /// Undoes this mod's change of a [stat](crate::stats), if it has made one.
    ///
    /// Needs mod SDK 9.
    #[crate::since(9)]
    pub fn undo_stat<T: StatValue>(&self, stat: Stat<T>) -> Result<Applies, Error> {
        self.change_stat(stat, None)
    }

    fn change_stat<T: StatValue>(&self, stat: Stat<T>, value: Option<HfValue>) -> Result<Applies, Error> {
        let set_stat = self.require("set_stat", 9, api_fn!(self, set_stat))?;
        let value = value.as_ref().map_or(ptr::null(), ptr::from_ref);
        // SAFETY: the loader's function, with this mod. It keeps neither pointer, and null undoes.
        let applies = stat.with_raw(|stat| unsafe { set_stat(self.raw().as_ptr(), stat, value, 0) });
        Applies::new(applies).ok_or_else(|| Error::refused(self, "set_stat"))
    }

    /// Has the G-109 Urchin give off another explosion than its own, or its own again.
    ///
    /// HellForge first loads what the explosion needs, so it can take a moment to show. Of all the rows of the game's
    /// tables, this is the one that HellForge can copy another over (`copy_row` in its SDK).
    ///
    /// Needs mod SDK 9.
    #[crate::since(9)]
    pub fn set_urchin_pulse(&self, pulse: UrchinPulse) -> Result<Applies, Error> {
        // Past the row's id, which stays.
        const FROM: u32 = size_of::<u32>() as u32;
        const SIZE: u32 = size_of::<sys::HfExplosionSettings>() as u32 - FROM;
        let copy_row = self.require("copy_row", 9, api_fn!(self, copy_row))?;
        let row = sys::HF_EXPLOSION_G109_URCHIN_DETONATION.into();
        // SAFETY: the loader's function, with this mod and a C string, which it does not keep. It checks the numbers.
        let applies = unsafe {
            copy_row(self.raw().as_ptr(), c"ExplosionSettings".as_ptr(), row, u64::from(pulse as u32), FROM, SIZE)
        };
        Applies::new(applies).ok_or_else(|| Error::refused(self, "copy_row"))
    }
}
