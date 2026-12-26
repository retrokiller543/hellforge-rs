//! Write [HellForge](https://github.com/SkyeShade/HellForge) mods in safe Rust.
//!
//! A mod is a `cdylib` crate with one entry point:
//!
#![cfg_attr(feature = "log", doc = "```")]
#![cfg_attr(not(feature = "log"), doc = "```ignore")]
//! use hellforge::{Mod, Result, log};
//!
//! fn init(hf: &Mod) -> Result {
//!     log::info!("Hello from Rust, on game build {}!", hf.game_build());
//!     Ok(())
//! }
//!
//! hellforge::entry!(init);
//! # fn main() {}
//! ```
//!
//! It reacts to the game with [listeners](Mod#listeners), such as [`Mod::on_kill`].
//!
//! # Logging
//!
//! The [`log`] macros write to the mod's own log, `mod-<id>.log` in the session's log folder, from any thread. They work
//! from the start of the init function, at [`Info`](log::LevelFilter::Info) and above. Call [`log::set_max_level`] in
//! init for another level.
//!
//! A macro only queues its line, and a background thread writes it, so the game does not wait for the disk. The queue is
//! written out before an error's macro returns, when init ends, and when the session ends. If the game crashes, the lines
//! still queued are lost, but never an error. The queue holds 8,192 lines. While it is full new ones are dropped, and the
//! log says how many.
//!
//! With the `tracing` feature, `tracing`'s macros do the same, with their fields and the spans they are in. `log`'s macros
//! still work, so a dependency that uses them is heard too, and [`log::set_max_level`] sets the level of both.
//!
//! A mod that installs a logger or subscriber of its own turns these features off (`default-features = false`), since a
//! program has one of each. That is one for each mod: every DLL has its own.
//!
//! # Building
//!
//! HellForge only compiles C and C++ itself, so a Rust mod ships its DLL and says `"prebuilt": true` in its manifest.
//! `examples/hello-world` in the repository is a whole mod.
#![warn(missing_docs)]

mod entry;
pub mod event;
mod listen;
#[cfg(feature = "log")]
mod logger;
mod module;
mod panics;

pub use listen::ListenError;
pub use module::Mod;

#[cfg(feature = "log")]
pub use log;
#[cfg(feature = "tracing")]
pub use tracing;

/// The raw bindings, for what this crate does not cover yet.
pub use hellforge_sys as sys;

/// What a mod's init function returns. An error keeps the mod from loading and is written to its log.
pub type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

#[doc(hidden)]
pub mod __private {
    pub use crate::entry::run;
}
