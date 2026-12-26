//! The attribute macros of the `hellforge` crate, which re-exports them. Mods use them from there.
#![warn(missing_docs)]

use proc_macro::TokenStream;

mod entry;
mod on;

/// Makes the function the mod's entry point, `hellforge_mod_init`.
///
/// ```
/// use hellforge::{Init, Mod, Result};
///
/// #[hellforge::mod_entry]
/// fn init(hf: &Mod<Init>) -> Result {
///     hf.log("Hello from Rust!");
///     Ok(())
/// }
/// # fn main() {}
/// ```
///
/// It is a `fn(&Mod<Init>) -> Result<(), E>` for any `E` that implements `Display`. HellForge calls it once, while the
/// game starts, and then `hellforge` registers the mod's [`on`](macro@on) listeners. When it returns an error or panics,
/// the mod's log says why and HellForge marks the mod as not loaded.
///
/// Use it once, in the mod's own crate. Catching a panic needs the default `panic = "unwind"`: with `"abort"`, a panic
/// ends the game.
#[proc_macro_attribute]
pub fn mod_entry(arguments: TokenStream, item: TokenStream) -> TokenStream {
    entry::expand(arguments.into(), item.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Makes the function a listener of an event. It can be in any module of the mod, and nothing else has to name it.
///
/// ```
/// use std::sync::atomic::{AtomicU32, Ordering};
///
/// use hellforge::event::{DamagePre, Kill};
/// use hellforge::{Game, Mod, Result, on};
///
/// static KILLS: AtomicU32 = AtomicU32::new(0);
///
/// #[on(kill)]
/// fn count(hf: &Mod<Game>, kill: &Kill) {
///     let count = KILLS.fetch_add(1, Ordering::Relaxed) + 1;
///     hf.log(format_args!("kill {count}: {}", kill.victim));
/// }
///
/// #[on(damage_pre, priority = 10)]
/// fn soften(hf: &Mod<Game>, damage: &mut DamagePre) -> Result {
///     if hf.is_authority(damage.target)? == Some(true) {
///         let half = damage.amount / 2;
///         damage.set_amount(half);
///     }
///     Ok(())
/// }
/// # fn main() {}
/// ```
///
/// **Events** are named as the `on_...` methods of `Mod<Init>`, without the `on_`: `#[on(kill)]` is `Mod::on_kill`. The
/// function takes what that method's closure takes, and the method's docs say when it is called and on which thread.
/// `priority = ...` is for the methods that take one, such as `Mod::on_damage_pre`, and those need it.
///
/// ```compile_fail,E0308
/// use hellforge::{Game, Mod, on};
///
/// #[on(entities_ready)] // calls its listeners with a `&Mod<Loader>`
/// fn ready(_: &Mod<Game>) {}
/// # fn main() {}
/// ```
///
/// **Errors.** The function returns nothing or a `Result<(), E>`, for any `E` that implements `Display`. An error is
/// written to the mod's log, and the listener is called again for the next event. After a panic it is not.
///
/// **Registering.** The listeners are registered when the [`mod_entry`](macro@mod_entry) function has returned `Ok`, in
/// the order of their modules' paths, and by line within a module. If one cannot be, because this HellForge is too old
/// for the event or refuses it, the mod's log says which and the mod is not loaded. A mod that can do without the event
/// calls the method in its init function instead, and handles the error.
///
/// **State.** What several listeners share is in a `static`: an atomic, a lock, or an
/// `InitCell` for what only the init function can make, such as a `GameQueue`.
///
/// **Libraries.** A library crate can have listeners for the mods that use it. The mod must refer to the crate, at least
/// with `use the_library as _;`. Without that, Rust leaves the crate out of the DLL, and nothing says so.
#[proc_macro_attribute]
pub fn on(arguments: TokenStream, item: TokenStream) -> TokenStream {
    on::expand(arguments.into(), item.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}
