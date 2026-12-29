//! `cargo hellforge`: makes, builds, installs and packs HellForge mods that are written in Rust.
//!
//! A mod is a package with a `[package.metadata.hellforge]` in its `Cargo.toml`, of which this makes HellForge's manifest.

mod build;
mod completions;
mod create;
mod install;
mod pack;
mod project;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueHint};
use clap_complete::Shell;

/// Makes, builds, installs and packs HellForge mods in Rust
#[derive(Parser)]
#[command(name = "cargo-hellforge", bin_name = "cargo hellforge", version)]
struct Cli {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    /// Make a new mod, in a folder of its own
    New {
        /// The mod's package, such as my-mod, which is also the folder
        package: String,
        /// Who you are, as in the mod's id: yourname.my-mod
        #[arg(long, value_name = "YOURNAME")]
        author: String,
        /// The name that players see [default: My Mod]
        #[arg(long)]
        name: Option<String>,
        /// A copy of hellforge-rs to build with, instead of the published one
        #[arg(long, value_name = "FOLDER", value_hint = ValueHint::DirPath)]
        hellforge: Option<PathBuf>,
    },
    /// Build the mod as a folder that HellForge loads, in target/hellforge
    Build(Selection),
    /// Build the mod and put it in HellForge's mods folder, in place of the one there
    Install {
        #[command(flatten)]
        selection: Selection,
        /// The folder that HellForge is installed in [default: Documents\HellForge on Windows]
        #[arg(long, value_name = "FOLDER", value_hint = ValueHint::DirPath, env = install::FOLDER)]
        to: Option<PathBuf>,
    },
    /// Build the mod and pack it as a zip to share, in target/hellforge
    Package(Selection),
    /// Print the completions for a shell, which the README says where to put
    Completions { shell: Shell },
}

/// Which mods, and how to build them.
#[derive(Args)]
struct Selection {
    /// The mod's package [default: the one in this folder, or every mod of the workspace]
    #[arg(short, long)]
    package: Vec<String>,
    /// The Cargo profile
    #[arg(long, default_value = "release")]
    profile: String,
    /// The mod's Cargo features to turn on, with commas between them
    #[arg(short = 'F', long, value_delimiter = ',')]
    features: Vec<String>,
    /// The SDK version that this build needs, in place of the one in its Cargo.toml
    #[arg(long, value_name = "VERSION")]
    sdk: Option<u32>,
}

fn main() -> Result<()> {
    // Cargo runs `cargo-hellforge hellforge build` for `cargo hellforge build`.
    let mut arguments: Vec<_> = std::env::args_os().collect();
    if arguments.get(1).is_some_and(|argument| argument == "hellforge") {
        arguments.remove(1);
    }
    match Cli::parse_from(arguments).task {
        Task::New { package, author, name, hellforge } => {
            create::create(&package, &author, name.as_deref(), hellforge.as_deref())
        }
        Task::Build(selection) => selection.build(|built| Ok(built.folder.clone())),
        Task::Install { selection, to } => {
            let mods = install::mods_folder(to)?;
            selection.build(|built| install::install(built, &mods))
        }
        Task::Package(selection) => selection.build(pack::pack),
        Task::Completions { shell } => Ok(completions::write(shell, &mut std::io::stdout())?),
    }
}

impl Selection {
    /// Builds the mods, and prints where each one went.
    fn build(&self, then: impl Fn(&build::Built) -> Result<PathBuf>) -> Result<()> {
        let project = project::Project::read()?;
        let options = build::Options { profile: &self.profile, features: &self.features, sdk: self.sdk };
        for package in project.mods(&self.package)? {
            println!("{}", then(&build::build(&project, package, &options)?)?.display());
        }
        Ok(())
    }
}
