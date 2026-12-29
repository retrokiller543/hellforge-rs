//! A mod's folder as HellForge loads it: the manifest, the DLL, and the data and pictures that they name.

use std::ffi::OsStr;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;

use anyhow::{Context, Result, ensure};
use hellforge_manifest::{DATA_FILE, MANIFEST_FILE, Package as Described};
use serde_json::Value;

use crate::project::{Package, Project, cargo};

/// A Windows host builds with its own toolchain, any other cross-compiles with MinGW.
const TARGET: &str =
    if cfg!(all(windows, target_env = "msvc")) { "x86_64-pc-windows-msvc" } else { "x86_64-pc-windows-gnu" };

pub struct Built {
    pub id: String,
    pub package: String,
    pub version: String,
    pub folder: PathBuf,
}

/// How to build a mod.
pub struct Options<'a> {
    pub profile: &'a str,
    pub features: &'a [String],
    /// The SDK version that the build needs, when it is not the one that the mod's settings say.
    pub sdk: Option<u32>,
}

pub fn build(project: &Project, package: &Package, options: &Options) -> Result<Built> {
    let mut metadata = package.read_metadata()?;
    metadata.sdk = options.sdk.or(metadata.sdk);
    let source = package.folder();
    ensure!(
        !source.join(MANIFEST_FILE).exists(),
        "{} has a {MANIFEST_FILE}, which is made of its Cargo.toml: move what it says there, and delete it",
        source.display()
    );
    let spec = source.join(DATA_FILE);
    let spec = if spec.exists() { Some(read_json(&spec)?) } else { None };
    let data = metadata.data(source, spec).map_err(anyhow::Error::msg).with_context(|| package.name.clone())?;

    let dll = build_dll(package, options)?;
    let dll_name = dll.file_name().and_then(OsStr::to_str).context("the DLL has no name")?;
    let manifest = metadata
        .manifest(Described {
            name: &package.name,
            version: &package.version,
            description: package.description.as_deref(),
            dll: dll_name,
            sdk: metadata.sdk.map_or_else(|| project.sdk(), Ok)?,
        })
        .map_err(anyhow::Error::msg)?;

    let folder = project.target_directory.join("hellforge").join(&package.name);
    if folder.exists() {
        fs::remove_dir_all(&folder).with_context(|| folder.display().to_string())?;
    }
    fs::create_dir_all(&folder)?;
    fs::write(folder.join(MANIFEST_FILE), manifest)?;
    fs::copy(&dll, folder.join(dll_name))?;
    if let Some(icon) = &metadata.icon {
        ensure!(is_file_in(source, icon), "{}: there is no icon {icon}", package.name);
        copy(source, &folder, icon)?;
    }
    if let Some(data) = &data {
        fs::write(folder.join(DATA_FILE), serde_json::to_string_pretty(data)? + "\n")?;
        copy_named(source, &folder, data)?;
    }
    copy_others(source, &folder)?;
    Ok(Built { id: metadata.id().to_owned(), package: package.name.clone(), version: package.version.clone(), folder })
}

/// Builds the package's `cdylib`, and returns where Cargo put it.
fn build_dll(package: &Package, options: &Options) -> Result<PathBuf> {
    let is_dll = |types: &[String]| types.iter().any(|kind| kind == "cdylib");
    ensure!(
        package.targets.iter().any(|target| is_dll(&target.crate_types)),
        "{} makes no DLL: its Cargo.toml needs [lib] crate-type = [\"cdylib\"]",
        package.name
    );
    let output = cargo()
        .args(["build", "--lib", "--message-format", "json-render-diagnostics", "--target", TARGET])
        .args(["--profile", options.profile, "--package", &package.id])
        .args(options.features.iter().flat_map(|feature| ["--features", feature]))
        .stderr(Stdio::inherit())
        .output()?;
    ensure!(output.status.success(), "{} did not build", package.name);
    let messages = String::from_utf8(output.stdout)?;
    let dll = messages
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| message["reason"] == "compiler-artifact" && message["package_id"] == *package.id)
        .flat_map(|message| message["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|file| file.as_str().map(PathBuf::from))
        .find(|file| file.extension().is_some_and(|extension| extension == "dll"));
    dll.with_context(|| format!("the build of {} made no DLL", package.name))
}

/// What else HellForge reads in a mod's folder: its other `hellforge-*.json` files, such as stats, and the patches in `data`.
fn copy_others(source: &Path, folder: &Path) -> Result<()> {
    for entry in fs::read_dir(source)? {
        let name = entry?.file_name();
        let Some(name) = name.to_str() else { continue };
        if name.starts_with("hellforge-") && name.ends_with(".json") && name != DATA_FILE {
            copy(source, folder, name)?;
            copy_named(source, folder, &read_json(&source.join(name))?)?;
        }
    }
    let data = source.join("data");
    if data.is_dir() {
        for entry in fs::read_dir(&data)? {
            let name = entry?.file_name();
            copy(source, folder, Path::new("data").join(name))?;
        }
    }
    Ok(())
}

/// Copies the files that the JSON names, such as icons, to the same place in the mod's folder.
fn copy_named(source: &Path, folder: &Path, json: &Value) -> Result<()> {
    match json {
        Value::String(name) if is_file_in(source, name) => copy(source, folder, name)?,
        Value::Array(values) => values.iter().try_for_each(|value| copy_named(source, folder, value))?,
        Value::Object(values) => values.values().try_for_each(|value| copy_named(source, folder, value))?,
        _ => {}
    }
    Ok(())
}

/// Whether the path is of a file in the folder, and not one that leaves it.
fn is_file_in(folder: &Path, name: &str) -> bool {
    let inside = Path::new(name).components().all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    inside && folder.join(name).is_file()
}

fn copy(source: &Path, folder: &Path, name: impl AsRef<Path>) -> Result<()> {
    let (from, to) = (source.join(&name), folder.join(&name));
    fs::create_dir_all(to.parent().context("a file is in a folder")?)?;
    fs::copy(&from, to).with_context(|| from.display().to_string())?;
    Ok(())
}

pub fn read_json(path: &Path) -> Result<Value> {
    let text = fs::read_to_string(path).with_context(|| path.display().to_string())?;
    serde_json::from_str(text.strip_prefix('\u{FEFF}').unwrap_or(&text)).with_context(|| path.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_in_the_folder_are_the_mods() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(is_file_in(folder, "src/main.rs"));
        assert!(!is_file_in(folder, "src"));
        assert!(!is_file_in(folder, "../hellforge/Cargo.toml"));
        assert!(!is_file_in(folder, folder.join("Cargo.toml").to_str().unwrap()));
    }
}
