use std::ffi::c_int;
use std::fmt::Display;

use hellforge_sys::{HfApi, HfMod};

use crate::Mod;
use crate::panics::catch;

const LOADED: c_int = 0;
const NOT_LOADED: c_int = 1;

/// Exports the function as the mod's entry point, `hellforge_mod_init`.
///
/// It is a `fn(&Mod) -> Result<(), E>` for any `E` that implements [`Display`]. HellForge calls it once, while the game
/// starts. When it returns an error or panics, the mod's log says why and HellForge marks the mod as not loaded.
///
/// Use it once, in the mod's own crate. Catching a panic needs the default `panic = "unwind"`: with `"abort"`, a panic
/// ends the game.
#[macro_export]
macro_rules! entry {
    ($init:expr) => {
        /// Called by HellForge.
        ///
        /// # Safety
        ///
        /// The pointers are the ones HellForge's mod loader passes.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn hellforge_mod_init(
            api: *const $crate::sys::HfApi,
            raw: *mut $crate::sys::HfMod,
        ) -> ::core::ffi::c_int {
            // SAFETY: the loader's own pointers, passed on.
            unsafe { $crate::__private::run(api, raw, $init) }
        }
    };
}

/// Runs a mod's init function for the loader: 0 when the mod is loaded.
///
/// # Safety
///
/// The pointers are the ones HellForge's mod loader passes to `hellforge_mod_init`, on the thread it calls.
pub unsafe fn run<E: Display>(api: *const HfApi, raw: *mut HfMod, init: impl FnOnce(&Mod) -> Result<(), E>) -> c_int {
    // SAFETY: the caller's promise.
    let Some(hf) = (unsafe { Mod::from_raw(api, raw) }) else {
        return NOT_LOADED;
    };
    #[cfg(feature = "log")]
    crate::logger::install(&hf);
    // Formatting the error runs the mod's code too, so it is inside.
    let result = catch(|| match init(&hf) {
        Ok(()) => LOADED,
        Err(error) => {
            hf.log(format_args!("not loaded: {error}"));
            NOT_LOADED
        }
    });
    let code = result.unwrap_or_else(|panic| {
        hf.log(format_args!("not loaded: panicked: {panic}"));
        NOT_LOADED
    });
    // The game's start is where it is likeliest to crash.
    #[cfg(feature = "log")]
    crate::logger::flush();
    code
}
