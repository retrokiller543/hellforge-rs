//! The repository's tasks: `cargo xtask <task>`.

mod dist;
mod fields;
mod generate;
mod settings;
mod vanilla;

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};

const USAGE: &str = "\
cargo xtask generate            regenerate hellforge-sys, hellforge's fields and vanilla ids, and the settings `define!` knows
cargo xtask generate --check    fail if the committed files are not what would be generated
cargo xtask update <revision>   vendor the SDK headers of a HellForge commit, tag or branch, then regenerate
cargo xtask dist <example>      build an example into dist/<example>, a folder HellForge loads as a mod";

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["generate"] => generate::write(),
        ["generate", "--check"] => generate::check(),
        ["update", revision] => generate::update(revision),
        ["dist", example] => dist::dist(example),
        _ => bail!("usage:\n{USAGE}"),
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask is in the workspace").to_path_buf()
}
