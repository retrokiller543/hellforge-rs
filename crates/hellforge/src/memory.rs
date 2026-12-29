//! The game's memory, for what neither HellForge nor this crate has a call for.
//!
//! [`Mod::memory`] reads it, and an address where nothing is gives an error and not a crash. The game's objects are found by
//! their names in HellForge's SDK, whose types in [`sys`] say what is where in them:
//!
//! ```
//! use std::mem::offset_of;
//! use hellforge::{Error, Game, Mod, sys::HfClock};
//!
//! /// The game's clock, in microseconds. `None` while the game has none.
//! fn now(hf: &Mod<Game>) -> Result<Option<u64>, Error> {
//!     let memory = hf.memory()?;
//!     let Some(clock) = memory.global(c"Clock")? else { return Ok(None) };
//!     memory.read(clock + offset_of!(HfClock, now)).map(Some)
//! }
//! ```
//!
//! [`game_fn!`](crate::game_fn) has the game's functions.
//!
//! All of this is the inside of one build of the game. A mod knows that of the SDK that this crate was built with, so on another build
//! [`global`](Memory::global) and [`function`](Memory::function) give an [error](Error::GameBuild), until the mod is built again
//! with a newer version of this crate.
//!
//! For [players](crate::player) and [entities](crate::entity) there are calls, which look here by themselves.

use std::ffi::{CStr, c_int, c_void};
use std::mem::MaybeUninit;

use hellforge_sys as sys;

use crate::id::EntityId;
use crate::module::api_fn;
use crate::{Error, Game, Mod};

/// More places than any of the game's maps has. One that says it has more is not a map.
const MOST_PLACES: u32 = 1 << 20;
/// HellForge gives up on an entity after as many.
const MOST_STEPS: u32 = 4096;

mod sealed {
    pub trait Sealed {}
}

/// What [`Memory`] reads and writes: a number, or an array of them, for which any bits will do. An address is a `usize`.
///
/// Only this crate implements it.
pub trait Plain: Copy + sealed::Sealed + 'static {}

macro_rules! plain {
    ($($type:ty)*) => {$(
        impl sealed::Sealed for $type {}
        impl Plain for $type {}
    )*};
}
plain!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize f32 f64);

impl<T: Plain, const N: usize> sealed::Sealed for [T; N] {}
impl<T: Plain, const N: usize> Plain for [T; N] {}

type Read = unsafe extern "C" fn(usize, *mut c_void, usize) -> c_int;

/// The game's memory, from [`Mod::memory`].
#[derive(Debug, Clone, Copy)]
pub struct Memory<'a> {
    hf: &'a Mod<Game>,
    read: Read,
}

impl Memory<'_> {
    /// What is at this address. It is [`Unreadable`](Error::Unreadable) when nothing is there.
    pub fn read<T: Plain>(&self, address: usize) -> Result<T, Error> {
        let mut value = MaybeUninit::<T>::uninit();
        // SAFETY: the loader's function checks the address, and `value` has room for what it writes.
        let result = unsafe { (self.read)(address, value.as_mut_ptr().cast(), size_of::<T>()) };
        if result != 0 {
            return Err(Error::Unreadable { address });
        }
        // SAFETY: 0 says that it has written all of it, and any bits are a `T`.
        Ok(unsafe { value.assume_init() })
    }

    /// Fills `into` with what is from this address on, in one call: a list of the game's whose length is known only as the mod runs.
    ///
    /// ```
    /// # use hellforge::{Error, memory::Memory};
    /// # fn example(memory: &Memory, list: usize, count: usize) -> Result<(), Error> {
    /// let mut positions = vec![[0.0_f32; 3]; count];
    /// memory.read_into(list, &mut positions)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// It is [`Unreadable`](Error::Unreadable) when part of it is not there, and what `into` then has is of no use.
    pub fn read_into<T: Plain>(&self, address: usize, into: &mut [T]) -> Result<(), Error> {
        if into.is_empty() {
            return Ok(());
        }
        // SAFETY: the loader's function checks the address, and `into` has this size. Any bits that it writes are a `T`.
        match unsafe { (self.read)(address, into.as_mut_ptr().cast(), size_of_val(into)) } {
            0 => Ok(()),
            _ => Err(Error::Unreadable { address }),
        }
    }

    /// The address at this address, or `None` for null.
    pub fn pointer(&self, address: usize) -> Result<Option<usize>, Error> {
        self.read(address).map(|pointer| (pointer != 0).then_some(pointer))
    }

    /// Writes over what is at this address.
    ///
    /// # Safety
    ///
    /// The game has a value of this type there, can take this one in its place, and does not use it on another thread
    /// meanwhile.
    pub unsafe fn write<T: Plain>(&self, address: usize, value: T) -> Result<(), Error> {
        let write = self.hf.require("write", 1, api_fn!(self.hf, write))?;
        // SAFETY: the loader's function checks the address, and `value` has this size. The rest is the caller's promise.
        match unsafe { write(address, (&raw const value).cast(), size_of::<T>()) } {
            0 => Ok(()),
            _ => Err(Error::Unreadable { address }),
        }
    }

    /// The address of one of the game's objects, by its name in HellForge's `hellforge_globals.h`: `c"HealthManager"` is a
    /// [`HfHealthManager`](sys::HfHealthManager). `None` while the game has not made it, as it does some only in a mission.
    ///
    /// The game can make it again, so ask each time. Needs mod SDK 16.
    #[crate::since(16)]
    pub fn global(&self, name: &CStr) -> Result<Option<usize>, Error> {
        let global = self.hf.require("global", 16, api_fn!(self.hf, global))?;
        self.check_build()?;
        // SAFETY: the loader's function, with this mod and a name that ends in a NUL.
        let place = unsafe { global(self.hf.raw().as_ptr(), name.as_ptr()) };
        self.pointer(found(place, name)?)
    }

    /// The address of one of the game's functions, by its name in HellForge's `hellforge_functions.h`.
    ///
    /// To call one, use [`game_fn!`](crate::game_fn), which has its type too. Needs mod SDK 16.
    #[crate::since(16)]
    pub fn function(&self, name: &CStr) -> Result<usize, Error> {
        let function = self.hf.require("function", 16, api_fn!(self.hf, function))?;
        self.check_build()?;
        // SAFETY: the loader's function, with this mod and a name that ends in a NUL.
        found(unsafe { function(self.hf.raw().as_ptr(), name.as_ptr()) }, name)
    }

    /// Looks an entity up in one of the game's maps from entities to indexes, as most of its managers have one. The comments
    /// of the managers in [`sys`] say where: "At +0x1030 a hash map of entity ids to indexes (8-byte keys, 4-byte values)".
    pub fn index_of(&self, map: usize, entity: EntityId) -> Result<Option<usize>, Error> {
        let [capacity, empty, multiplier]: [u32; 3] = self.read(map + 8)?;
        let Some(places) = self.pointer(map)?.filter(|_| (1..=MOST_PLACES).contains(&capacity)) else {
            return Ok(None);
        };
        let start = entity.0.wrapping_mul(multiplier);
        for step in 0..capacity.min(MOST_STEPS) {
            let place = start.wrapping_add(step) % capacity;
            let [key, index]: [u32; 2] = self.read(places + place as usize * 8)?;
            // What marks a free place can be asked for too.
            if key == empty {
                break;
            }
            if key == entity.0 {
                return Ok((index != u32::MAX).then_some(index as usize));
            }
        }
        Ok(None)
    }

    /// Whether the game is the one that this crate knows.
    pub(crate) fn check_build(&self) -> Result<(), Error> {
        let known = CStr::from_bytes_with_nul(sys::HF_MAPPINGS_BUILD).expect("the header's text ends in a NUL");
        let known = known.to_str().expect("a build is a number");
        let has = self.hf.game_build();
        if has == known { Ok(()) } else { Err(Error::GameBuild { needs: known, has: has.into_owned() }) }
    }
}

/// HellForge has 0 for what it does not find.
fn found(address: usize, name: &CStr) -> Result<usize, Error> {
    if address == 0 { Err(Error::Unmapped { name: name.to_string_lossy().into_owned() }) } else { Ok(address) }
}

/// # The game's memory
impl Mod<Game> {
    /// The game's [memory](crate::memory), to read what has no call.
    pub fn memory(&self) -> Result<Memory<'_>, Error> {
        Ok(Memory { hf: self, read: self.require("read", 1, api_fn!(self, read))? })
    }
}

/// One of the game's functions, by its type in [`sys`](crate::sys), whose comment says what it does and takes. It is a
/// `Result` with the function's pointer.
///
/// Finding it is safe, and calling it is not.
///
/// ```
/// use hellforge::{Error, Game, Mod, game_fn, id::EntityId};
///
/// /// Whether the game has this entity.
/// fn is_there(hf: &Mod<Game>, entity: EntityId) -> Result<bool, Error> {
///     let descriptor = game_fn!(hf, HfFn_EntityDescriptor)?;
///     // SAFETY: the game's function, on its thread. It takes any number.
///     Ok(!unsafe { descriptor(entity.0) }.is_null())
/// }
/// ```
///
/// Its type and its name are one, so this does not build:
///
/// ```compile_fail,E0080
/// # fn example(hf: &hellforge::Mod<hellforge::Game>) {
/// let _ = hellforge::game_fn!(hf, HfEventCallback);
/// # }
/// ```
///
/// Needs mod SDK 16. The errors are those of [`Memory::function`](crate::memory::Memory::function).
///
/// HellForge knows a function's name since the version whose SDK has it, and gives [`Unmapped`](crate::Error::Unmapped) before. 0.5.0
/// (mod SDK 20) also leaves out the last names of its own SDK, for which it has no room. Among them are
/// `UnitWorldPose`, `UnitLocalPose`, `UnitHasNode` and `UnitNode`.
#[cfg_attr(feature = "sdk-16", macro_export)]
macro_rules! game_fn {
    ($hf:expr, $function:ident) => {{
        const NAME: &::std::ffi::CStr =
            $crate::memory::function_name(::std::concat!(::std::stringify!($function), "\0"));
        let hf: &$crate::Mod<$crate::Game> = $hf;
        hf.memory().and_then(|memory| memory.function(NAME)).map(|address| {
            let address = ::std::ptr::with_exposed_provenance::<()>(address);
            // SAFETY: HellForge has the function under the name of its type, and has checked its code. The type is an
            // `Option` of a function's pointer.
            let function = unsafe { ::std::mem::transmute::<*const (), $crate::sys::$function>(address) };
            function.expect("the address is not null")
        })
    }};
}

#[cfg(not(feature = "sdk-16"))]
pub(crate) use game_fn;

/// `UnitFromHandle` for `HfFn_UnitFromHandle`, with their NUL.
#[doc(hidden)]
pub const fn function_name(of_type: &'static str) -> &'static CStr {
    let Some((prefix, name)) = of_type.as_bytes().split_at_checked(5) else { panic!("not a function of the game's") };
    assert!(matches!(prefix, b"HfFn_"), "not a function of the game's: their types are sys::HfFn_...");
    match CStr::from_bytes_with_nul(name) {
        Ok(name) => name,
        Err(_) => panic!("the name has no NUL"),
    }
}
