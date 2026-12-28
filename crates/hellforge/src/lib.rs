//! Write [HellForge](https://github.com/SkyeShade/HellForge) mods in safe Rust.
//!
//! A mod is a `cdylib` crate with one entry point:
//!
#![cfg_attr(feature = "tracing", doc = "```")]
#![cfg_attr(not(feature = "tracing"), doc = "```ignore")]
//! use hellforge::{Init, Mod, Result, tracing};
//!
//! #[hellforge::mod_entry]
//! fn init(hf: &Mod<Init>) -> Result {
//!     tracing::info!("Hello from Rust, on game build {}!", hf.game_build());
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! It reacts to the game with listeners, functions anywhere in the mod that [`#[on(...)]`](macro@on) marks:
//!
//! ```
//! use hellforge::{Game, Mod, event::Kill, on};
//!
//! #[on(kill)]
//! fn count(hf: &Mod<Game>, kill: &Kill) {
//!     hf.log(format_args!("{} was killed", kill.victim));
//! }
//! # fn main() {}
//! ```
//!
//! [`Mod`](Mod#listeners) lists the events. What listeners share is in a `static`, and an [`InitCell`] is one that the init
//! function sets. The mod changes the game's data through its [named fields](fields), with the
//! same `set` on a `Mod<Init>`, for [what the game loads](Mod#game-data), and on a `Mod<Game>`, for
//! [what is running](Mod#live-game-data).
//!
//! New weapons, stratagems, entities and projectiles are types with a trait, such as [`WeaponDef`](content::WeaponDef) or
//! [`StratagemDef`](content::StratagemDef), which [`#[register]`](macro@register) adds: see [`content`].
//!
//! On the game's thread, a mod can also act on the player's [Helldiver](helldiver), such as heal it, on any [`entity`],
//! find what is near a point, and put explosions, projectiles, effects and Pelicans into [the mission](world). Its rules for
//! [`shots`] change how the player's fly.
//!
//! It can see who [plays](player), where their Helldivers are and what they wear on their back.
//!
//! A mod can also open [screens](ui) in the game's own UI, and with `nightly` change what the player has on a weapon in
//! the [`armory`].
//!
//! Several mods can use what one of them adds: see [`provided`].
//!
//! In co-op, the copies of the mod on the players' machines send each other [messages](coop).
//!
//! What can be called depends on when and where the code runs, and the compiler checks it: the init function gets a
//! `Mod<`[`Init`]`>`, code on the game's own thread a `Mod<`[`Game`]`>`, and listeners of load events a
//! `Mod<`[`Loader`]`>`. A function that takes any of them is generic over [`Context`]. Code elsewhere reaches the game's
//! thread through a [`GameQueue`].
//!
//! # Logging
//!
//! `tracing`'s macros write to the mod's own log, `mod-<id>.log` in the session's log folder, from any thread, with their
//! fields and the spans they are in. The [`log`] crate's macros do too, so a dependency that uses them is heard. Both work
//! from the start of the init function, at [`Info`](log::LevelFilter::Info) and above. Call [`log::set_max_level`] in
//! init for another level, which holds for both.
//!
//! A macro only queues its line, and a background thread (`tracing-appender`'s) writes it, so the game does not wait for
//! the disk. When the launcher stops the session, the queue is written out first. Lines still queued when the game
//! crashes or quits by itself are lost. That is the last few at most, unless the mod logs faster than the disk writes.
//! [`Mod::log`] writes at once.
//!
//! For a smaller DLL with only the `log` macros, use `default-features = false, features = ["log"]`. A mod that installs a
//! logger or subscriber of its own uses neither feature, since a program has one of each. That is one for each mod: every
//! DLL has its own.
//!
//! # The nightly builds of HellForge
//!
//! The feature `nightly` has what only the nightly builds of HellForge 0.6.0 have, such as boosters, entities near a point and
//! the [`armory`]. HellForge can still change it. A mod with it can still load in HellForge 0.5.0, where each of those calls is an
//! [`Error::Unsupported`]: use `#[register(optional)]` for such content, and no `#[on(animation)]`.
//!
//! # What is not covered
//!
//! The game's [`memory`] is safe to read, but not to write. Hooks on the game's functions, its own network messages and drawing
//! over the game have no safe API here.
//! [The raw SDK](Mod#the-raw-sdk) has them, as [`sys`] and [`api_fn!`]: a mod can call all that a C mod can.
//!
//! # Building
//!
//! HellForge only compiles C and C++ itself, so a Rust mod ships its DLL and says `"prebuilt": true` in its manifest.
//! `examples/hello-world` in the repository is a whole mod.
#![warn(missing_docs)]
#![cfg_attr(not(feature = "nightly"), allow(rustdoc::broken_intra_doc_links))]

mod act;
#[cfg(feature = "nightly")]
pub mod armory;
mod color;
pub mod content;
mod context;
pub mod coop;
mod discover;
pub mod entity;
mod entry;
mod error;
pub mod event;
pub mod fields;
pub mod helldiver;
pub mod id;
mod init_cell;
mod listen;
#[cfg(feature = "log")]
mod logger;
mod macros;
pub mod memory;
mod module;
mod package;
mod panics;
pub mod player;
pub mod provided;
mod queue;
pub mod session;
pub mod shots;
pub mod stats;
pub mod ui;
#[rustfmt::skip]
pub mod vanilla;
pub mod world;

pub use color::Color;
pub use context::{Context, Game, Init, Loader, Session};
pub use error::Error;
pub use hellforge_macros::{define, mod_entry, on, register, resources, xaml};
pub use init_cell::InitCell;
pub use module::Mod;
pub use package::PackageState;
pub use queue::GameQueue;

#[cfg(feature = "log")]
pub use log;
#[cfg(feature = "tracing")]
pub use tracing;

/// The raw bindings, for [what this crate does not cover](crate::Mod#the-raw-sdk).
pub use hellforge_sys as sys;

/// What a mod's init function returns. An error keeps the mod from loading and is written to its log.
pub type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

#[doc(hidden)]
pub mod __private {
    pub use linkme;

    pub use crate::content::register;
    pub use crate::discover::{CONTENT, LISTENERS, Listener, Registered, is_of};
    pub use crate::entry::run;
    pub use crate::fields::Copied;
    pub use crate::id::Number;

    /// The types of the settings, for `define!`.
    pub mod ty {
        pub use std::num::NonZeroU32;
        pub use std::time::Duration;

        pub use crate::Color;
        pub use crate::content::*;
        pub use crate::fields::{Settings, settings};
        pub use crate::id::*;
    }
}
