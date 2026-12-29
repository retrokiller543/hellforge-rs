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

pub fn build(project: &Project, package: &Package, profile: &str, features: &[String]) -> Result<Built> {
    let metadata = package.read_metadata()?;
    let source = package.folder();
    ensure!(
        !source.join(MANIFEST_FILE).exists(),
        "{} has a {MANIFEST_FILE}, which is made of its Cargo.toml: move what it says there, and delete it",
        source.display()
    );
    let spec = source.join(DATA_FILE);
    let spec = if spec.exists() { Some(read_json(&spec)?) } else { None };
    let data = metadata.data(source, spec).map_err(anyhow::Error::msg).with_context(|| package.name.clone())?;

    let (dll, sdk) = build_dll(package, profile, features)?;
    let dll_name = dll.file_name().and_then(OsStr::to_str).context("the DLL has no name")?;
    let manifest = metadata
        .manifest(Described {
            name: &package.name,
            version: &package.version,
            description: package.description.as_deref(),
            dll: dll_name,
            sdk: sdk.map_or_else(|| project.sdk(), Ok)?,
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

/// Builds the package's `cdylib`, and returns where Cargo put it, and the SDK version that `hellforge` was built for.
fn build_dll(package: &Package, profile: &str, features: &[String]) -> Result<(PathBuf, Option<u32>)> {
    let is_dll = |types: &[String]| types.iter().any(|kind| kind == "cdylib");
    ensure!(
        package.targets.iter().any(|target| is_dll(&target.crate_types)),
        "{} makes no DLL: its Cargo.toml needs [lib] crate-type = [\"cdylib\"]",
        package.name
    );
    let output = cargo()
        .args(["build", "--lib", "--message-format", "json-render-diagnostics", "--target", TARGET])
        .args(["--profile", profile, "--package", &package.id])
        .args(features.iter().flat_map(|feature| ["--features", feature]))
        .stderr(Stdio::inherit())
        .output()?;
    ensure!(output.status.success(), "{} did not build", package.name);
    let messages = String::from_utf8(output.stdout)?;
    let artifacts: Vec<Value> = messages
        .lines()
        .filter_map(|line| serde_json::from_str(line).ok())
        .filter(|message: &Value| message["reason"] == "compiler-artifact")
        .collect();
    let dll = artifacts
        .iter()
        .filter(|artifact| artifact["package_id"] == *package.id)
        .flat_map(|artifact| artifact["filenames"].as_array().cloned().unwrap_or_default())
        .filter_map(|file| file.as_str().map(PathBuf::from))
        .find(|file| file.extension().is_some_and(|extension| extension == "dll"));
    let dll = dll.with_context(|| format!("the build of {} made no DLL", package.name))?;
    Ok((dll, sdk_of(&artifacts)))
}

/// The latest `sdk-N` feature of `hellforge` in the build. Those of the mod and of the libraries it uses are together there.
/// None for a `hellforge` from before it had them.
fn sdk_of(artifacts: &[Value]) -> Option<u32> {
    artifacts
        .iter()
        .filter(|artifact| artifact["target"]["name"] == "hellforge")
        .flat_map(|artifact| artifact["features"].as_array().into_iter().flatten())
        .filter_map(|feature| feature.as_str()?.strip_prefix("sdk-")?.parse().ok())
        .max()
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
    use serde_json::json;

    use super::*;

    #[test]
    fn the_sdk_is_that_of_the_features_of_hellforge() {
        let artifact = |name: &str, features: &[&str]| json!({ "target": { "name": name }, "features": features });
        let hellforge = artifact("hellforge", &["default", "log", "sdk-1", "sdk-10", "sdk-9", "tracing"]);
        assert_eq!(sdk_of(&[artifact("other", &["sdk-30"]), hellforge]), Some(10));
        assert_eq!(sdk_of(&[artifact("hellforge", &["log"])]), None);
    }

    #[test]
    fn only_files_in_the_folder_are_the_mods() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(is_file_in(folder, "src/main.rs"));
        assert!(!is_file_in(folder, "src"));
        assert!(!is_file_in(folder, "../hellforge/Cargo.toml"));
        assert!(!is_file_in(folder, folder.join("Cargo.toml").to_str().unwrap()));
    }
}
