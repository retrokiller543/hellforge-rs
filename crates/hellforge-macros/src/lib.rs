//! The macros of the `hellforge` crate, which re-exports them. Mods use them from there.
#![warn(missing_docs)]

extern crate proc_macro;

use proc_macro::TokenStream;

mod define;
mod entry;
mod file;
mod on;
mod register;
mod resources;
mod settings;
mod since;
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
/// use hellforge::event::Kill;
/// use hellforge::{Loader, Mod, on};
///
/// #[on(kill)] // calls its listeners with a `&Mod<Game>`
/// fn killed(_: &Mod<Loader>, _: &Kill) {}
/// # fn main() {}
/// ```
///
/// **On the game's thread.** The events of the game's start come on a thread of HellForge's, with a `&Mod<Loader>`. A
/// listener that takes a `&Mod<Game>` instead is called in the game's next update, where it can read and change the running
/// game. That needs mod SDK 6.
///
/// ```
/// use hellforge::{Game, Mod, on};
///
/// #[on(entities_ready)]
/// fn ready(hf: &Mod<Game>) {
///     hf.log(format_args!("{:?}", hf.game_state()));
/// }
/// # fn main() {}
/// ```
///
/// **About the mod's own content.** With `of = ...`, only the events about one of the mod's definitions call it: a `spawn`
/// of an entity, a `stratagem` that is called in, or a `weapon` that the player takes in hand.
///
/// ```
/// use hellforge::event::Spawn;
/// use hellforge::vanilla::sentry;
/// use hellforge::{Game, Mod, define, on};
///
/// define! {
///     HeavySentry: Sentry(sentry::AMG43_MACHINE_GUN) { magazine: 300 }
/// }
///
/// #[on(spawn, of = HeavySentry)]
/// fn landed(hf: &Mod<Game>, spawn: &Spawn) {
///     hf.log(format_args!("a heavy sentry is down: {}", spawn.entity));
/// }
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
/// can. If it cannot be added, the mod's log says why and the mod is not loaded. With `#[register(optional)]` the mod's log
/// says why too, and the mod goes on without it. For content that the mod adds only sometimes, call `Mod::add` in the init
/// function instead.
///
/// The content of a library crate is found as its listeners are: the mod must refer to the crate.
#[proc_macro_attribute]
pub fn register(arguments: TokenStream, item: TokenStream) -> TokenStream {
    register::expand(arguments.into(), item.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}

/// Makes a typed constant for each name in the mod's `hellforge-data.json` and each of its icons, so that a misspelt one
/// does not compile.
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
/// **Icons.** With `icons = "images"` in the `[package.metadata.hellforge]` of the `Cargo.toml`, each PNG of that folder is an
/// icon, without a line in `hellforge-data.json`: `images/eat_gas.png` is `icons::EAT_GAS`. A mod with only icons needs no
/// `hellforge-data.json`. `cargo hellforge` writes them into the one that it builds.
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

/// Makes definitions of new content from their settings alone, without the types of the constants.
///
/// ```
/// use hellforge::define;
/// use hellforge::vanilla::{entity, item, projectile, sentry, stratagem};
///
/// define! {
///     Round: Projectile(projectile::MG206_HEAVY_MACHINE_GUN) {}
///
///     /// It has the sound of the gun whose rounds it fires.
///     pub HeavySentry: Sentry(sentry::AMG43_MACHINE_GUN) {
///         title: "Heavy Sentry",
///         projectile: own(Round),
///         fire_rate: 400.0,
///         magazine: 300,
///         copy: [entity::MG206_HEAVY_MACHINE_GUN => ProjectileWeapon::FIRING_SOUNDS],
///     }
///
///     #[register]
///     CallHeavySentry: SentryStratagem(stratagem::AMG43_MACHINE_GUN_SENTRY) {
///         name: "heavy_sentry",
///         code: [Down, Up, Right, Right, Right, Left],
///         cooldown: Duration::from_secs(150),
///         traits: [HELLPOD, SENTRY, ARMOR_PIERCING],
///         loads_item: item::MG206_HEAVY_MACHINE_GUN,
///         sentry: own(HeavySentry),
///     }
/// }
/// # fn main() {}
/// ```
///
/// Each is a unit struct with the traits of `hellforge::content`, as if it were written by hand: `Sentry(...)` implements
/// `EntityDef`, of `kind::Sentry`, and `SentryDef`. So the same mistakes do not build, `hf.id_of(&HeavySentry)` finds it,
/// and it can be used together with definitions that are written out.
///
/// **Kinds** are the traits' names without `Def`. In parentheses is the base. `Entity`, `Weapon` and `Stratagem` are of
/// `kind::Any`, and `Parts` is an entity without a base.
///
/// **Settings** are the traits' constants in lowercase, whose docs say what they do. In a value,
///
/// - `own(Round)` is a definition of the mod's, `provided(ROUND)` is what another mod adds, and an id is one of the game's.
/// - the setting's own type needs no import, as `Duration` above, nor do the variants of an enum such as `Direction`.
/// - `traits` and `factions` are lists of flags, which can stand alone.
/// - `editor_entities` has `own(Sentry) => entity::OTHER`, `mounts` has `0 => own(Turret)`, `parts` has
///   `Locomotion => entity::CHARGER`, and `swaps` has `0x6C93_BF50_B44E_FBEE => data::TEXTURE`.
/// - a group of fields has only those that change: `handling: WeaponData { sway: Some(0.5) }`.
///
/// An entity and a weapon also have these, which run in this order, after the other settings:
///
/// - `copy: [entity::OTHER => WeaponMagazine::CAPACITY]` gives it a field, or a group of them, of another one.
/// - `set: [WeaponMagazine::CAPACITY => 60]` sets any other field. A field that has an id can be `own(Round)` or
///   `provided(ROUND)`.
/// - `tune: |hf, entity| ...` is the trait's function of that name.
///
/// # Variants
///
/// Content that differs in a few values is written once, for a table of them:
///
/// ```
/// use hellforge::define;
/// use hellforge::vanilla::{explosion, projectile, sentry};
///
/// define! {
///     variants {
///         Slow { fire_rate: 200.0, impact: explosion::G4_GAS_DETONATION }
///         Fast { fire_rate: 900.0 }
///     }
///
///     Round: Projectile(projectile::MG206_HEAVY_MACHINE_GUN) {
///         impact: $impact,
///     }
///
///     Gun: Sentry(sentry::AMG43_MACHINE_GUN) {
///         projectile: own(Round),
///         fire_rate: $fire_rate,
///     }
/// }
/// # fn example(hf: &hellforge::Mod<hellforge::Init>) -> Result<(), hellforge::Error> {
/// let slow: hellforge::id::SentryId = hf.add_entity(&SlowGun)?;
/// let fast = hf.add_entity(&FastGun)?;
/// # Ok(())
/// # }
/// ```
///
/// Each variant has types of its own: `SlowRound`, `SlowGun`, `FastRound` and `FastGun`. In the block they have their short
/// names. A setting whose `$value` a variant leaves out is not set for it, and in a list only that item is left out. A value
/// that no variant has, or that nothing uses, does not build. Text is put together with
/// `concat!($name, "_round")`.
///
/// `Gun: Sentry(...) for Slow { ... }` is only for the variants that it names, with commas between them.
///
/// # What does not build
///
/// A setting that the kind does not have, for which the error has the nearest name:
///
/// ```compile_fail
/// hellforge::define! {
///     Gun: Sentry(hellforge::vanilla::sentry::AMG43_MACHINE_GUN) { fire_rat: 400.0 }
/// }
/// ```
///
/// A value of another type, and what the traits refuse:
///
/// ```compile_fail,E0308
/// hellforge::define! {
///     Gun: Sentry(hellforge::vanilla::sentry::AMG43_MACHINE_GUN) { fire_rate: "fast" }
/// }
/// ```
#[proc_macro]
pub fn define(input: TokenStream) -> TokenStream {
    define::expand(input.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}

/// For the `hellforge` crate itself: the function needs this version of HellForge's mod SDK, so it is only public with the
/// feature of that version, such as `sdk-6` for `#[since(6)]`. The crate can use it without.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn since(arguments: TokenStream, item: TokenStream) -> TokenStream {
    since::expand(arguments.into(), item.into()).unwrap_or_else(syn::Error::into_compile_error).into()
}
