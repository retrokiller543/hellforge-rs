//! The attribute macros of the `hellforge` crate, which re-exports them. Mods use them from there.
#![warn(missing_docs)]

use proc_macro::TokenStream;

mod entry;
mod file;
mod on;
mod register;
mod resources;
mod xaml;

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
/// game starts, and then `hellforge` adds the mod's [`register`](macro@register) content and registers its
/// [`on`](macro@on) listeners. When it returns an error or panics,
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
///     if hf.entity(damage.target).is_authority()? == Some(true) {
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

/// Adds a new weapon or stratagem to the game, or other content such as a projectile or an entity: put it on the `impl` of
/// its definition, for a type that is a unit struct.
///
/// ```
/// use hellforge::content::{Resource, Unit, WeaponDef, kind};
/// use hellforge::id::ItemId;
/// use hellforge::register;
/// use hellforge::vanilla::item;
///
/// struct Rifle;
///
/// #[register]
/// impl WeaponDef for Rifle {
///     type Kind = kind::Any;
///     const BASE: ItemId = item::AR23_LIBERATOR;
///     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
/// }
/// # fn main() {}
/// ```
///
/// What the content uses is added with it, and needs no mark of its own.
///
/// It is added when the [`mod_entry`](macro@mod_entry) function has returned `Ok`, before the listeners are registered, in
/// the order of the modules' paths, and by line within a module. So the init function cannot change it: the trait's `tune`
/// can. If it cannot be added, the mod's log says why and the mod is not loaded. For content that the mod adds only
/// sometimes, or can do without, call `Mod::add` in the init function instead.
///
/// The content of a library crate is found as its listeners are: the mod must refer to the crate.
#[proc_macro_attribute]
pub fn register(arguments: TokenStream, item: TokenStream) -> TokenStream {
    register::expand(arguments.into(), item.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Makes a typed constant for each name in the mod's `hellforge-data.json`, so that a misspelt one does not compile.
///
/// ```ignore
/// mod data {
///     hellforge::resources!();
/// }
///
/// impl WeaponDef for Rifle {
///     const UNIT: Resource<Unit> = data::RIFLE; // "yourname/your_mod/rifle"
///     // ...
/// }
/// ```
///
/// The file is the one in the crate's folder, beside its `Cargo.toml`. Another path is relative to that folder:
/// `resources!("mod/hellforge-data.json")`. When the file changes, Cargo builds the crate again.
///
/// **Names.** Folders are modules, and `yourname/your_mod/` is left out when every name starts with it. So
/// `yourname/your_mod/rifle/bolt_blue` is `rifle::BOLT_BLUE`. What Rust does not take in a name is `_`. If one name is for
/// several kinds of resource, each constant ends in its kind, as in `SKIN_MATERIAL`.
///
/// **Types.** Each is a `Resource<T>` of `hellforge::content`, where `T` says what it is: a `Unit` cannot stand where
/// `Particles` must.
///
/// ```compile_fail,E0308
/// mod data {
///     hellforge::resources!("../../examples/talon-liberator/hellforge-data.json");
/// }
/// use hellforge::content::{Particles, Resource};
/// const EFFECT: Resource<Particles> = data::RIFLE;
/// # fn main() {}
/// ```
///
/// What the file takes from the game under the game's own name, with `include` or `edit`, has no constant. This only reads
/// the names. HellForge checks the rest of the file when it builds the data.
#[proc_macro]
pub fn resources(arguments: TokenStream) -> TokenStream {
    resources::expand(arguments.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Makes constants of a screen's XAML and of each element in it that has a name, so that a misspelt one does not compile.
///
/// ```ignore
/// mod shop {
///     hellforge::xaml!("ui/shop.xaml");
/// }
///
/// let screen = hf.open_menu(shop::XAML)?;
/// screen.set_property(hf, shop::TITLE, property::TEXT, "REQUISITION")?; // `<TextBlock x:Name="Title"/>`
/// ```
///
/// The path is relative to the crate's folder, where its `Cargo.toml` is. The XAML is in the DLL, so the mod does not have to
/// ship the file. When the file changes, Cargo builds the crate again.
///
/// **Names.** `XAML` is the whole screen. `x:Name="BuyAll"` is `BUY_ALL`. The names in a template are left out, because each
/// use of the template has its own.
///
/// **Types.** What can be clicked, such as a `Button` or a `CheckBox`, is a `Button` of `hellforge::ui`. Everything else is
/// an `Element`.
///
/// XAML that is not well-formed does not compile. Whether the game has the elements and styles that it names, only the game
/// can tell.
#[proc_macro]
pub fn xaml(arguments: TokenStream) -> TokenStream {
    xaml::expand(arguments.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}
