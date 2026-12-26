//! Write [HellForge](https://github.com/SkyeShade/HellForge) mods in safe Rust.
//!
//! A mod is a `cdylib` crate with one entry point:
//!
//! ```
//! use hellforge::{Mod, Result};
//!
//! fn init(hf: &Mod) -> Result {
//!     hf.log("Hello from Rust!");
//!     Ok(())
//! }
//!
//! hellforge::entry!(init);
//! # fn main() {}
//! ```
//!
//! It reacts to the game with [listeners](Mod#listeners), such as [`Mod::on_kill`].
//!
//! HellForge only compiles C and C++ itself, so a Rust mod ships its DLL and says `"prebuilt": true` in its manifest.
//! `examples/hello-world` in the repository is a whole mod.
#![warn(missing_docs)]

mod entry;
pub mod event;
mod listen;
mod module;
mod panics;

pub use listen::ListenError;
pub use module::Mod;

/// The raw bindings, for what this crate does not cover yet.
pub use hellforge_sys as sys;

/// What a mod's init function returns. An error keeps the mod from loading and is written to its log.
pub type Result<T = (), E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

#[doc(hidden)]
pub mod __private {
    pub use crate::entry::run;
}
