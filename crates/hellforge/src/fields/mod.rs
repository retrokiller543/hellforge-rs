//! The named fields of the game's data, each with the type of its value and of the id that finds its record.
//!
//! There is a type for each kind of record, whose constants are its fields: [`WeaponMagazine::CAPACITY`] is the
//! `capacity` of an entity's `WeaponMagazine`. A misspelt field, a value of another type, or the wrong kind of id does
//! not compile. A `Mod<Init>` [sets](crate::Mod#game-data) them in what the game loads, and a `Mod<Game>` in
//! [the running game](crate::Mod#live-game-data).
//!
//! They are generated from HellForge's own mappings, for one game build. HellForge refuses a field when its layout is of
//! another build.

use std::ffi::{CStr, c_char};
use std::fmt;
use std::marker::PhantomData;
use std::panic::Location;
use std::ptr;

use hellforge_sys::{self as sys, HfField, HfLiveValue, HfValue};

use crate::id::*;
use crate::module::api_fn;
use crate::{Context, Error, Game, Init, Mod};

#[rustfmt::skip]
mod generated;

pub use generated::*;

mod sealed {
    pub trait Sealed {}
}
use sealed::Sealed;

/// A kind of record of the game's data: a component of an entity, or a settings table.
pub trait Record: Sealed + 'static {
    /// What finds the record: [`ResourceId`] for a component, or the id of a table's row.
    type Id: Copy + Into<u64>;
    #[doc(hidden)]
    type Raw;
    #[doc(hidden)]
    const NAME: &'static CStr;
    #[doc(hidden)]
    const LAYOUT: u32;
}

/// The type of a field: a [`Value`], or an array of them.
pub trait FieldType: Sealed + Copy + 'static {
    #[doc(hidden)]
    const TYPE: u32;
}

/// A single value, which a field can be set to.
pub trait Value: FieldType {
    #[doc(hidden)]
    fn to_raw(self) -> HfValue;
}

/// A value that HellForge can also read from the running game: every one but `u64`.
pub trait LiveValue: Value {
    #[doc(hidden)]
    fn from_raw(raw: &HfValue) -> Self;
}

macro_rules! values {
    ($($type:ty: $constant:ident;)*) => {$(
        impl Sealed for $type {}
        impl FieldType for $type {
            const TYPE: u32 = sys::$constant;
        }
        impl Value for $type {
            fn to_raw(self) -> HfValue {
                HfValue { type_: Self::TYPE, number: self.into(), u64_: 0 }
            }
        }
        impl LiveValue for $type {
            fn from_raw(raw: &HfValue) -> Self {
                // The number was one of these when HellForge read it, so nothing is lost.
                raw.number as Self
            }
        }
    )*};
}
values! {
    u8: HF_TYPE_U8;
    u32: HF_TYPE_U32;
    i32: HF_TYPE_I32;
    f32: HF_TYPE_F32;
}

impl Sealed for u64 {}
impl FieldType for u64 {
    const TYPE: u32 = sys::HF_TYPE_U64;
}
impl Value for u64 {
    fn to_raw(self) -> HfValue {
        HfValue { type_: Self::TYPE, number: 0.0, u64_: self }
    }
}

impl<T: Value, const N: usize> Sealed for [T; N] {}
impl<T: Value, const N: usize> FieldType for [T; N] {
    const TYPE: u32 = T::TYPE;
}

/// A named field of a record `R` that holds a `T`.
pub struct Field<R, T> {
    offset: u16,
    of: PhantomData<fn(R) -> T>,
}

impl<R: Record, T: FieldType> Field<R, T> {
    /// `_member` is there to check the type.
    const fn new(offset: usize, _member: fn(*const R::Raw) -> *const T) -> Self {
        assert!(offset + size_of::<T>() <= size_of::<R::Raw>() && offset <= u16::MAX as usize);
        Self { offset: offset as u16, of: PhantomData }
    }

    fn to_raw(self, line: u32) -> HfField {
        HfField {
            component: R::NAME.as_ptr(),
            layout: R::LAYOUT,
            offset: self.offset,
            size: size_of::<T>() as u16,
            type_: T::TYPE,
            line,
        }
    }
}

impl<R: Record, T: Value, const N: usize> Field<R, [T; N]> {
    /// One element of the array, as a field of its own.
    ///
    /// # Panics
    ///
    /// When the array is not that long. In a `const`, that is a compile error.
    pub const fn at(self, index: usize) -> Field<R, T> {
        assert!(index < N, "the field has no such element");
        Field { offset: self.offset + (index * size_of::<T>()) as u16, of: PhantomData }
    }
}

impl<R, T> Clone for Field<R, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R, T> Copy for Field<R, T> {}

impl<R: Record, T> fmt::Debug for Field<R, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}+{:#x}", R::NAME.to_string_lossy(), self.offset)
    }
}

macro_rules! records {
    ($($(#[$doc:meta])* $name:ident($raw:ident, $component:literal, $layout:literal, $id:ident) {
        $($(#[$field_doc:meta])* $field:ident: $type:ty = $member:ident;)*
    })*) => {$(
        $(#[$doc])*
        #[derive(Debug)]
        pub enum $name {}

        impl Sealed for $name {}
        impl Record for $name {
            type Id = $id;
            type Raw = sys::$raw;
            const NAME: &'static CStr = $component;
            const LAYOUT: u32 = $layout;
        }

        impl $name {$(
            $(#[$field_doc])*
            pub const $field: Field<Self, $type> = Field::new(
                std::mem::offset_of!(sys::$raw, $member),
                // SAFETY: never called.
                |record: *const sys::$raw| unsafe { &raw const (*record).$member },
            );
        )*}
    )*};
}
use records;

/// When a change to the running game shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Applies {
    /// The next time the game reads the field, such as at the next shot.
    Now,
    /// When the entity is next made: a spawn, a re-equip, the next call-in.
    Respawn,
    /// When the next mission loads.
    Mission,
    /// A time this crate does not know.
    Other(u32),
}

impl Applies {
    /// `None` for HellForge's 0, a refusal.
    fn new(applies: i32) -> Option<Self> {
        match applies as u32 {
            0 => None,
            sys::HF_APPLIES_NOW => Some(Self::Now),
            sys::HF_APPLIES_RESPAWN => Some(Self::Respawn),
            sys::HF_APPLIES_MISSION => Some(Self::Mission),
            other => Some(Self::Other(other)),
        }
    }
}

/// A field of the running game, from [`Mod::get`].
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct Live<T> {
    /// Its value now.
    pub now: T,
    /// Its value without the changes of HellForge's in-game editor. It has those of mods, also this mod's own
    /// from the running game, so do not scale it again and again.
    pub base: T,
    /// The id of the mod that `base` is from, which can be this one, or `None` when it is the game's own.
    pub base_from: Option<String>,
    /// When a change to it would show.
    pub applies: Applies,
}

/// # Game data
///
/// These changes are applied each time the game loads its data, before [`on_entities_ready`](Mod::on_entities_ready).
///
/// ```
/// use hellforge::fields::{ProjectileWeapon, WeaponMagazine};
/// use hellforge::id::ResourceId;
/// use hellforge::{Init, Mod, Result, sys};
///
/// const HMG: ResourceId = ResourceId(sys::HF_ENTITY_MG206_HEAVY_MACHINE_GUN);
///
/// #[hellforge::mod_entry]
/// fn init(hf: &Mod<Init>) -> Result {
///     hf.set(HMG, WeaponMagazine::CAPACITY, 200)?;
///     hf.set(HMG, ProjectileWeapon::FIRE_RATE.at(1), 900.0)?;
///     Ok(())
/// }
/// # fn main() {}
/// ```
///
/// The type of the value and the kind of the id are checked by the compiler:
///
/// ```compile_fail,E0308
/// # use hellforge::{Init, Mod, fields::WeaponMagazine, id::ResourceId};
/// # fn example(hf: &Mod<Init>, gun: ResourceId) {
/// let _ = hf.set(gun, WeaponMagazine::CAPACITY, 60.5);
/// # }
/// ```
///
/// ```compile_fail,E0308
/// # use hellforge::{Init, Mod, fields::WeaponMagazine, id::ProjectileId};
/// # fn example(hf: &Mod<Init>) {
/// let _ = hf.set(ProjectileId(3), WeaponMagazine::CAPACITY, 60);
/// # }
/// ```
///
/// `Ok` means HellForge queued the change. What it can only see once the data loads, it says in the mod's log: entities
/// can share a record, and it does not change one that others share. It checks that a value fits its field, and that
/// some fields name something that exists, but not that every value makes sense to the game.
impl Mod<Init> {
    /// Sets a field.
    ///
    /// Needs mod SDK 6.
    #[track_caller]
    pub fn set<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>, value: T) -> Result<(), Error> {
        self.set_field(id, field, value)
    }

    /// Gives a field, which may be a whole array, the value it has in another record of the same kind.
    ///
    /// Needs mod SDK 6.
    #[track_caller]
    pub fn copy<R: Record, T: FieldType>(&self, to: R::Id, from: R::Id, field: Field<R, T>) -> Result<(), Error> {
        let copy_field = self.require("copy_field", 6, api_fn!(self, copy_field))?;
        let field = field.to_raw(Location::caller().line());
        // SAFETY: as in `set_field`.
        let refused = unsafe { copy_field(self.raw().as_ptr(), to.into(), from.into(), &field) } != 0;
        if refused { Err(Error::refused(self, "copy_field")) } else { Ok(()) }
    }
}

impl<C: Context> Mod<C> {
    /// What [`Mod::set`] does in init. Outside it, a row of a settings table changes at once, if it is loaded.
    #[track_caller]
    pub(crate) fn set_field<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>, value: T) -> Result<(), Error> {
        let set_field = self.require("set_field", 6, api_fn!(self, set_field))?;
        let (field, value) = (field.to_raw(Location::caller().line()), value.to_raw());
        // SAFETY: the loader's function, with this mod. It keeps neither pointer.
        let refused = unsafe { set_field(self.raw().as_ptr(), id.into(), &field, &value) } != 0;
        if refused { Err(Error::refused(self, "set_field")) } else { Ok(()) }
    }
}

/// # Live game data
///
/// Reading and changing [fields](crate::fields) while the game runs. HellForge finds the record by its id each time. A
/// change lasts for the session and is not saved.
impl Mod<Game> {
    /// Reads a field.
    ///
    /// Needs mod SDK 6.
    #[track_caller]
    pub fn get<R: Record, T: LiveValue>(&self, id: R::Id, field: Field<R, T>) -> Result<Live<T>, Error> {
        let get_live = self.require("get_live", 6, api_fn!(self, get_live))?;
        let field = field.to_raw(Location::caller().line());
        let none = HfValue { type_: 0, number: 0.0, u64_: 0 };
        let mut out = HfLiveValue { now: none, base: none, mod_: ptr::null() };
        // SAFETY: the loader's function, with this mod. It keeps neither pointer.
        let applies = unsafe { get_live(self.raw().as_ptr(), id.into(), &field, &mut out) };
        // HellForge logs nothing about a record it does not find, so its last line could be about anything.
        let not_found = || Some("there is no such record, or its data is not loaded".to_owned());
        let applies = Applies::new(applies).ok_or_else(|| Error::Refused { call: "get_live", reason: not_found() })?;
        Ok(Live {
            now: T::from_raw(&out.now),
            base: T::from_raw(&out.base),
            // SAFETY: null, or the id of a mod, which lasts for the session.
            base_from: unsafe { mod_id(out.mod_) },
            applies,
        })
    }

    /// Changes a field, and says when the change shows. The mod's next change of the same field replaces it.
    ///
    /// It is refused when other entities share the record. [`shared`](Self::shared) changes it for all of them.
    ///
    /// Needs mod SDK 6.
    #[track_caller]
    pub fn set<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>, value: T) -> Result<Applies, Error> {
        self.change_live(id, field, Some(value), 0)
    }

    /// Changes fields also when other entities share the record, for all of them: `game.shared().set(id, field, value)`.
    pub fn shared(&self) -> Shared<'_> {
        Shared(self)
    }

    /// Undoes this mod's live change of a field, if it has made one.
    ///
    /// Needs mod SDK 6.
    #[track_caller]
    pub fn undo<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>) -> Result<Applies, Error> {
        self.change_live(id, field, None, 0)
    }

    #[track_caller]
    fn change_live<R: Record, T: Value>(
        &self,
        id: R::Id,
        field: Field<R, T>,
        value: Option<T>,
        flags: u32,
    ) -> Result<Applies, Error> {
        let set_live = self.require("set_live", 6, api_fn!(self, set_live))?;
        let field = field.to_raw(Location::caller().line());
        let value = value.map(Value::to_raw);
        let value = value.as_ref().map_or(ptr::null(), ptr::from_ref);
        // SAFETY: the loader's function, with this mod. It keeps neither pointer, and null undoes.
        let applies = unsafe { set_live(self.raw().as_ptr(), id.into(), &field, value, flags) };
        Applies::new(applies).ok_or_else(|| Error::refused(self, "set_live"))
    }
}

/// Changes records of the running game that entities share, from [`Mod::shared`].
#[derive(Debug, Clone, Copy)]
pub struct Shared<'a>(&'a Mod<Game>);

impl Shared<'_> {
    /// Changes a field for every entity that shares the record, and says when the change shows.
    ///
    /// Needs mod SDK 6.
    #[track_caller]
    pub fn set<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>, value: T) -> Result<Applies, Error> {
        self.0.change_live(id, field, Some(value), sys::HF_LIVE_SHARED)
    }
}

/// # Safety
///
/// `id` is null or a NUL-terminated string.
unsafe fn mod_id(id: *const c_char) -> Option<String> {
    // SAFETY: the caller's promise.
    (!id.is_null()).then(|| unsafe { CStr::from_ptr(id) }.to_string_lossy().into_owned())
}
