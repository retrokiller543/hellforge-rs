use std::ffi::c_int;
use std::fmt::Display;

use hellforge_sys::{HfApi, HfMod};

use crate::panics::catch;
use crate::{Init, Mod};

const LOADED: c_int = 0;
const NOT_LOADED: c_int = 1;

/// Runs a mod's init function for the loader, then adds its `#[register]` content and registers its
/// `#[on(...)]` listeners: 0 when the mod is loaded.
///
/// # Safety
///
/// The pointers are the ones HellForge's mod loader passes to `hellforge_mod_init`, on the thread it calls.
pub unsafe fn run<E: Display>(
    api: *const HfApi,
    raw: *mut HfMod,
    init: impl FnOnce(&Mod<Init>) -> Result<(), E>,
) -> c_int {
    // SAFETY: the caller's promise.
    let Some(hf) = (unsafe { Mod::from_raw(api, raw) }) else {
        return NOT_LOADED;
    };
    #[cfg(feature = "log")]
    crate::logger::install(&hf);
    // Formatting the error runs the mod's code too, so it is inside.
    let result = catch(|| {
        let result = init(&hf).map_err(|error| error.to_string()).and_then(|()| crate::discover::register(&hf));
        match result {
            Ok(()) => LOADED,
            Err(error) => {
                hf.log(format_args!("not loaded: {error}"));
                NOT_LOADED
            }
        }
    });
    result.unwrap_or_else(|panic| {
        hf.log(format_args!("not loaded: panicked: {panic}"));
        NOT_LOADED
    })
}
