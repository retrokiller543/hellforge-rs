//! What the arsenal mods share: the names of what `arsenal-core` adds for the others, with the types of their ids.
//!
//! It is a library and no mod. If the others used `arsenal-core` itself, each would have its content in its own DLL too.

use hellforge::id::ProjectileId;
use hellforge::provided::{OtherMod, Provided};

/// HellForge sets mods up in the order of their ids, and `arsenal-core` is before `arsenal-sentry`.
pub const CORE: OtherMod = OtherMod::new("retrokiller543.arsenal-core", "Arsenal: Core (Rust)");

/// A slow round that hits hard.
pub const SLUG: Provided<ProjectileId> = CORE.provides("slug");
