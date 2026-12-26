//! The smallest HellForge mod in Rust: it writes to its log when it loads.

use hellforge::{Mod, Result, tracing};

fn init(hf: &Mod) -> Result {
    tracing::info!("Hello from Rust!");
    tracing::info!("{} on mod SDK {}, game build {}", hf.id(), hf.sdk_version(), hf.game_build());
    Ok(())
}

hellforge::entry!(init);
