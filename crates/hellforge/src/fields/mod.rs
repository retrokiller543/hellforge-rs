//! The named fields of the game's data, each with the type of its value and of the id that finds its record.
//!
//! There is a type for each kind of record, whose constants are its fields: [`WeaponMagazine::CAPACITY`] is the
//! `capacity` of an entity's `WeaponMagazine`. A misspelt field, a value of another type, or the wrong kind of id does
//! not compile. A `Mod<Init>` [sets](crate::Mod#game-data) them in what the game loads, and a `Mod<Game>` in
//! [the running game](crate::Mod#live-game-data).
//!
//! [`settings`] has the same fields as structs, to set many of one record at once.
//!
//! They are generated from HellForge's own mappings, for one game build. HellForge refuses a field when its layout is of
//! another build.

use std::ffi::{CStr, c_char};
use std::fmt;
use std::marker::PhantomData;
use std::panic::Location;
use std::ptr;

use hellforge_sys::{self as sys, HfField, HfLiveValue, HfSet, HfValue};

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

/// A [`Record`] that entities have, not a table.
pub trait Component: Record<Id = ResourceId> {
    /// The game's number for it.
    #[doc(hidden)]
    const NUMBER: u16;
}

/// The type of a field: a [`Value`], or an array of them.
pub trait FieldType: Sealed + Copy + 'static {
    #[doc(hidden)]
    const TYPE: u32;
    /// What [`settings`] have for the field: an `Option`, or an array of them.
    type Setting: Copy + fmt::Debug + Send + Sync + 'static;
    #[doc(hidden)]
    const UNSET: Self::Setting;
    #[doc(hidden)]
    fn set<R: Record>(hf: &Mod<Init>, id: R::Id, field: Field<R, Self>, setting: Self::Setting) -> Result<(), Error>;
    /// Adds what the setting has to a list of HellForge's.
    #[doc(hidden)]
    fn list<R: Record>(field: Field<R, Self>, setting: Self::Setting, list: &mut Vec<HfSet>);
}

/// A single value, which a field can be set to.
pub trait Value: FieldType + fmt::Debug + Send + Sync {
    #[doc(hidden)]
    fn to_raw(self) -> HfValue;
}

/// A value that HellForge can also read from the running game: every one but `u64`.
pub trait LiveValue: Value {
    #[doc(hidden)]
    fn from_raw(raw: &HfValue) -> Self;
}

macro_rules! field_type {
    ($type:ty: $constant:ident) => {
        impl Sealed for $type {}
        impl FieldType for $type {
            const TYPE: u32 = sys::$constant;
            type Setting = Option<Self>;
            const UNSET: Option<Self> = None;

            fn set<R: Record>(
                hf: &Mod<Init>,
                id: R::Id,
                field: Field<R, Self>,
                setting: Option<Self>,
            ) -> Result<(), Error> {
                setting.map_or(Ok(()), |value| hf.set(id, field, value))
            }

            fn list<R: Record>(field: Field<R, Self>, setting: Option<Self>, list: &mut Vec<HfSet>) {
                list.extend(setting.map(|value| field.with(value)));
            }
        }
    };
}

macro_rules! values {
    ($($type:ty: $constant:ident;)*) => {$(
        field_type!($type: $constant);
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

field_type!(u64: HF_TYPE_U64);
impl Value for u64 {
    fn to_raw(self) -> HfValue {
        HfValue { type_: Self::TYPE, number: 0.0, u64_: self }
    }
}

impl<T: Value, const N: usize> Sealed for [T; N] {}
impl<T: Value, const N: usize> FieldType for [T; N] {
    const TYPE: u32 = T::TYPE;
    type Setting = [Option<T>; N];
    const UNSET: [Option<T>; N] = [None; N];

    fn set<R: Record>(hf: &Mod<Init>, id: R::Id, field: Field<R, Self>, setting: [Option<T>; N]) -> Result<(), Error> {
        for (index, value) in setting.into_iter().enumerate() {
            if let Some(value) = value {
                hf.set(id, field.at(index), value)?;
            }
        }
        Ok(())
    }

    fn list<R: Record>(field: Field<R, Self>, setting: [Option<T>; N], list: &mut Vec<HfSet>) {
        let values = setting.into_iter().enumerate();
        list.extend(values.filter_map(|(index, value)| Some(field.at(index).with(value?))));
    }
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

    /// Where it is in its record, in bytes.
    pub(crate) const fn offset(self) -> u16 {
        self.offset
    }

    const fn untyped(self) -> Untyped {
        Untyped { offset: self.offset, size: size_of::<T>() as u16, type_: T::TYPE }
    }

    fn to_raw(self, line: u32) -> HfField {
        self.untyped().to_raw::<R>(line)
    }
}

impl<R: Record, T: Value> Field<R, T> {
    /// The field with a value, as an entry of a list of HellForge's.
    pub(crate) fn with(self, value: T) -> HfSet {
        HfSet { field: self.to_raw(0), value: value.to_raw() }
    }
}

/// A [`Field`] whose type is a value.
#[derive(Debug, Clone, Copy)]
struct Untyped {
    offset: u16,
    size: u16,
    type_: u32,
}

impl Untyped {
    fn to_raw<R: Record>(self, line: u32) -> HfField {
        let Self { offset, size, type_ } = self;
        HfField { component: R::NAME.as_ptr(), layout: R::LAYOUT, offset, size, type_, line }
    }
}

/// Fields of a record `R` that belong together, such as [`ProjectileWeapon::FIRING_SOUNDS`], for [`Mod::copy_all`].
pub struct FieldGroup<R> {
    fields: &'static [Untyped],
    of: PhantomData<fn(R)>,
}

impl<R> FieldGroup<R> {
    const fn new(fields: &'static [Untyped]) -> Self {
        Self { fields, of: PhantomData }
    }
}

/// A field or a group of them, for the `copy` of `define!`.
#[doc(hidden)]
pub trait Copied<Id> {
    #[track_caller]
    fn copy(self, hf: &Mod<Init>, to: Id, from: Id) -> Result<(), Error>;
}

impl<R: Record, T: FieldType> Copied<R::Id> for Field<R, T> {
    #[track_caller]
    fn copy(self, hf: &Mod<Init>, to: R::Id, from: R::Id) -> Result<(), Error> {
        hf.copy(to, from, self)
    }
}

impl<R: Record> Copied<R::Id> for FieldGroup<R> {
    #[track_caller]
    fn copy(self, hf: &Mod<Init>, to: R::Id, from: R::Id) -> Result<(), Error> {
        hf.copy_all(to, from, self)
    }
}

impl<R> Clone for FieldGroup<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for FieldGroup<R> {}

impl<R: Record> fmt::Debug for FieldGroup<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", R::NAME.to_string_lossy())?;
        f.debug_list().entries(self.fields.iter().map(|field| field.offset)).finish()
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
    ($($(#[$doc:meta])* $name:ident($raw:ident, $component:literal, $layout:literal, $id:ident $(, $number:literal)?) {
        $($(#[$field_doc:meta])* $field:ident: $type:ty = $member:ident;)*
        $([$($(#[$group_doc:meta])* $group:ident = $($grouped:ident)+;)*])?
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
        $(impl Component for $name {
            const NUMBER: u16 = $number;
        })?

        impl $name {$(
            $(#[$field_doc])*
            pub const $field: Field<Self, $type> = Field::new(
                std::mem::offset_of!(sys::$raw, $member),
                // SAFETY: never called.
                |record: *const sys::$raw| unsafe { &raw const (*record).$member },
            );
        )*
        $($(
            $(#[$group_doc])*
            pub const $group: FieldGroup<Self> = FieldGroup::new(&[$(Self::$grouped.untyped()),+]);
        )*)?}
    )*

        /// The fields of a whole record, to set together.
        ///
        /// There is a struct for each kind of [`Record`], with an `Option` for each field. What is `None` stays as it is, so
        /// name the ones to change, and take the rest from the struct's `BASE`:
        ///
        /// ```
        /// use hellforge::fields::settings::WeaponData;
        ///
        /// const HANDLING: WeaponData = WeaponData { ergonomics: Some(70.0), sway: Some(0.5), ..WeaponData::BASE };
        /// ```
        ///
        /// A field that is an array has an array of `Option`s: `fire_rate: [None, Some(900.0), None]`.
        /// [`Mod::set_all`] sets them, and so do the definitions of [new content](crate::content) that have them.
        pub mod settings {
            use super::*;

            $(
                $(#[$doc])*
                #[derive(Debug, Clone, Copy)]
                pub struct $name {$(
                    $(#[$field_doc])*
                    pub $member: <$type as FieldType>::Setting,
                )*}

                impl $name {
                    /// Changes nothing.
                    pub const BASE: Self = Self { $($member: <$type as FieldType>::UNSET,)* };
                }

                impl Sealed for $name {}
                impl Settings<$id> for $name {
                    fn set(&self, hf: &Mod<Init>, id: $id) -> Result<(), Error> {
                        $(<$type as FieldType>::set(hf, id, super::$name::$field, self.$member)?;)*
                        Ok(())
                    }

                    fn list(&self, list: &mut Vec<HfSet>) {
                        $(<$type as FieldType>::list(super::$name::$field, self.$member, list);)*
                    }
                }
            )*
        }
    };
}
use records;

/// The [settings] of a kind of record, which an `Id` finds.
pub trait Settings<Id>: Sealed + fmt::Debug + Send + Sync {
    #[doc(hidden)]
    fn set(&self, hf: &Mod<Init>, id: Id) -> Result<(), Error>;
    /// Adds the fields that have a value to a list of HellForge's.
    #[doc(hidden)]
    fn list(&self, list: &mut Vec<HfSet>);
}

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
    pub(crate) fn new(applies: i32) -> Option<Self> {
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
/// const HMG: ResourceId = ResourceId::new(sys::HF_ENTITY_MG206_HEAVY_MACHINE_GUN);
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
    #[crate::since(6)]
    #[track_caller]
    pub fn set<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>, value: T) -> Result<(), Error> {
        self.set_field(id, field, value)
    }

    /// Sets several fields of a record: those that the [`settings`] have a value for.
    ///
    /// ```
    /// # use hellforge::{Error, Init, Mod, fields::settings::WeaponMagazine, id::ResourceId};
    /// # fn example(hf: &Mod<Init>, gun: ResourceId) -> Result<(), Error> {
    /// hf.set_all(gun, &WeaponMagazine { capacity: Some(60), max_magazines: Some(8), ..WeaponMagazine::BASE })?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn set_all<Id>(&self, id: Id, settings: &(impl Settings<Id> + ?Sized)) -> Result<(), Error> {
        settings.set(self, id)
    }

    /// Gives a field, which may be a whole array, the value it has in another record of the same kind.
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    #[track_caller]
    pub fn copy<R: Record, T: FieldType>(&self, to: R::Id, from: R::Id, field: Field<R, T>) -> Result<(), Error> {
        self.copy_field(to, from, &field.to_raw(Location::caller().line()))
    }

    /// Gives a group of fields the values they have in another record of the same kind.
    ///
    /// ```
    /// # use hellforge::{Error, Init, Mod, fields::ProjectileWeapon, id::ResourceId, vanilla::entity};
    /// # fn example(hf: &Mod<Init>, gun: ResourceId) -> Result<(), Error> {
    /// hf.copy_all(gun, entity::MG206_HEAVY_MACHINE_GUN, ProjectileWeapon::FIRING_SOUNDS)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// It stops at the first field that is refused. Needs mod SDK 6.
    #[crate::since(6)]
    #[track_caller]
    pub fn copy_all<R: Record>(&self, to: R::Id, from: R::Id, group: FieldGroup<R>) -> Result<(), Error> {
        let line = Location::caller().line();
        group.fields.iter().try_for_each(|field| self.copy_field(to, from, &field.to_raw::<R>(line)))
    }

    fn copy_field<Id: Into<u64>>(&self, to: Id, from: Id, field: &HfField) -> Result<(), Error> {
        let copy_field = self.require("copy_field", 6, api_fn!(self, copy_field))?;
        // SAFETY: as in `set_field`.
        let refused = unsafe { copy_field(self.raw().as_ptr(), to.into(), from.into(), field) } != 0;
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
    #[crate::since(6)]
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
    #[crate::since(6)]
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
    #[crate::since(6)]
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
    #[crate::since(6)]
    #[track_caller]
    pub fn set<R: Record, T: Value>(&self, id: R::Id, field: Field<R, T>, value: T) -> Result<Applies, Error> {
        self.0.change_live(id, field, Some(value), sys::HF_LIVE_SHARED)
    }
}

/// # Safety
///
/// `id` is null or a NUL-terminated string.
pub(crate) unsafe fn mod_id(id: *const c_char) -> Option<String> {
    // SAFETY: the caller's promise.
    (!id.is_null()).then(|| unsafe { CStr::from_ptr(id) }.to_string_lossy().into_owned())
}
