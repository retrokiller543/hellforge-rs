//! A mod folder HellForge loads: the manifest, the prebuilt DLL it names, the data spec if there is one, and the images and
//! other files that they name.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use serde_json::Value;

/// A Windows host builds with its own toolchain, any other cross-compiles with MinGW.
const TARGET: &str =
    if cfg!(all(windows, target_env = "msvc")) { "x86_64-pc-windows-msvc" } else { "x86_64-pc-windows-gnu" };

pub fn dist(example: &str) -> Result<()> {
    let root = crate::root();
    let source = root.join("examples").join(example);
    let manifest_path = source.join("hellforge-mod.json");
    let manifest = fs::read(&manifest_path).with_context(|| format!("no {}", manifest_path.display()))?;
    let manifest: Value = serde_json::from_slice(&manifest)?;
    let dll = manifest["code"]["dll"].as_str().context("the manifest names no code.dll")?.to_owned();

    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["build", "--release", "--target", TARGET, "--package", example])
        .status()?;
    ensure!(status.success(), "{example} did not build");

    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |dir| root.join(dir));
    let built = target.join(TARGET).join("release").join(&dll);
    let folder = root.join("dist").join(example);
    if folder.exists() {
        fs::remove_dir_all(&folder)?;
    }
    fs::create_dir_all(&folder)?;
    fs::copy(&manifest_path, folder.join("hellforge-mod.json"))?;
    copy_named(&source, &folder, &manifest)?;
    // HellForge builds the mod's models, effects and icons from it.
    let data = source.join("hellforge-data.json");
    if data.exists() {
        fs::copy(&data, folder.join("hellforge-data.json"))?;
        copy_named(&source, &folder, &serde_json::from_slice(&fs::read(&data)?)?)?;
    }
    fs::copy(&built, folder.join(&dll)).with_context(|| format!("the build made no {}", built.display()))?;
    println!("{}", folder.display());
    Ok(())
}

/// Copies the files that the JSON names, such as icons, to the same place in the mod's folder.
fn copy_named(source: &Path, folder: &Path, json: &Value) -> Result<()> {
    match json {
        Value::String(name) if source.join(name).is_file() => {
            let to = folder.join(name);
            fs::create_dir_all(to.parent().context("a file is in a folder")?)?;
            fs::copy(source.join(name), to)?;
        }
        Value::Array(values) => values.iter().try_for_each(|value| copy_named(source, folder, value))?,
        Value::Object(values) => values.values().try_for_each(|value| copy_named(source, folder, value))?,
        _ => {}
    }
    Ok(())
}
