//! The packages that Cargo knows here, and which of them are mods.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::{env, fs};

use anyhow::{Context, Result, bail, ensure};
use hellforge_manifest::{Metadata, RELEASED_SDK};
use serde::Deserialize;
use serde_json::Value;

/// What `cargo metadata` says.
#[derive(Deserialize)]
pub struct Project {
    packages: Vec<Package>,
    workspace_members: Vec<String>,
    pub target_directory: PathBuf,
}

#[derive(Deserialize)]
pub struct Package {
    /// Cargo's own id of it, which `--package` takes.
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    manifest_path: PathBuf,
    metadata: Option<Value>,
    pub targets: Vec<Target>,
}

#[derive(Deserialize)]
pub struct Target {
    pub crate_types: Vec<String>,
}

/// The Cargo that runs this, or the one on the PATH.
pub fn cargo() -> Command {
    Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

impl Project {
    pub fn read() -> Result<Self> {
        let output = cargo()
            .args(["metadata", "--format-version", "1"])
            .stderr(Stdio::inherit())
            .output()
            .context("Cargo did not start")?;
        ensure!(output.status.success(), "Cargo could not read the project");
        serde_json::from_slice(&output.stdout).context("cargo metadata")
    }

    /// The named mods, or the one that the current folder is in, or all of the workspace's.
    pub fn mods(&self, names: &[String]) -> Result<Vec<&Package>> {
        let members = || self.packages.iter().filter(|package| self.workspace_members.contains(&package.id));
        if !names.is_empty() {
            let named = |name: &String| {
                members().find(|package| package.name == *name).with_context(|| format!("no package {name} here"))
            };
            return names.iter().map(named).collect();
        }
        let here = env::current_dir()?.canonicalize()?;
        let around = |package: &&Package| package.folder().canonicalize().is_ok_and(|folder| here.starts_with(folder));
        // Of a package inside another's folder, the inner one.
        if let Some(package) = members().filter(around).max_by_key(|package| package.folder().as_os_str().len())
            && package.table().is_some()
        {
            return Ok(vec![package]);
        }
        let mods: Vec<_> = members().filter(|package| package.table().is_some()).collect();
        ensure!(!mods.is_empty(), "no package here has a [package.metadata.hellforge] in its Cargo.toml");
        Ok(mods)
    }

    /// The SDK version for the manifest of a mod whose build does not say it, with bindings from before the `sdk-N` features:
    /// that of the HellForge that players have, or of the bindings when those are older. Their copy of the SDK's header says
    /// which they are for.
    pub fn sdk(&self) -> Result<u32> {
        let bindings = self.packages.iter().find(|package| package.name == "hellforge-sys");
        let header =
            bindings.context("the mod does not use hellforge")?.folder().join("vendor/hellforge/hellforge_mod.h");
        let text = fs::read_to_string(&header).with_context(|| header.display().to_string())?;
        text.lines()
            .find_map(|line| line.strip_prefix("#define HF_MOD_SDK_VERSION ")?.trim().parse().ok())
            .map(|sdk: u32| sdk.min(RELEASED_SDK))
            .with_context(|| format!("{} has no HF_MOD_SDK_VERSION", header.display()))
    }
}

impl Package {
    pub fn folder(&self) -> &Path {
        self.manifest_path.parent().expect("a Cargo.toml is in a folder")
    }

    fn table(&self) -> Option<&Value> {
        self.metadata.as_ref()?.get("hellforge")
    }

    pub fn read_metadata(&self) -> Result<Metadata> {
        let Some(table) = self.table() else {
            bail!("{} has no [package.metadata.hellforge]", self.manifest_path.display());
        };
        Metadata::read(table.clone(), &self.name)
            .map_err(anyhow::Error::msg)
            .with_context(|| format!("[package.metadata.hellforge] in {}", self.manifest_path.display()))
    }
}
