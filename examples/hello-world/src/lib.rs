//! The smallest HellForge mod in Rust: it writes to its log when it loads.

use hellforge::{Mod, Result};

fn init(hf: &Mod) -> Result {
    hf.log("Hello from Rust!");
    hf.log(format_args!("{} on mod SDK {}, game build {}", hf.id(), hf.sdk_version(), hf.game_build()));
    Ok(())
}

hellforge::entry!(init);
