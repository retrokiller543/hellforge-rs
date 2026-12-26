//! A mod folder HellForge loads: the manifest, the prebuilt DLL it names, and the data spec if there is one.

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// A Windows host builds with its own toolchain, any other cross-compiles with MinGW.
const TARGET: &str =
    if cfg!(all(windows, target_env = "msvc")) { "x86_64-pc-windows-msvc" } else { "x86_64-pc-windows-gnu" };

pub fn dist(example: &str) -> Result<()> {
    let root = crate::root();
    let manifest_path = root.join("examples").join(example).join("hellforge-mod.json");
    let manifest = fs::read_to_string(&manifest_path).with_context(|| format!("no {}", manifest_path.display()))?;
    let dll = serde_json::from_str::<serde_json::Value>(&manifest)?["code"]["dll"]
        .as_str()
        .context("the manifest names no code.dll")?
        .to_owned();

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
    fs::write(folder.join("hellforge-mod.json"), manifest)?;
    // HellForge builds the mod's models and effects from it.
    let data = root.join("examples").join(example).join("hellforge-data.json");
    if data.exists() {
        fs::copy(data, folder.join("hellforge-data.json"))?;
    }
    fs::copy(&built, folder.join(&dll)).with_context(|| format!("the build made no {}", built.display()))?;
    println!("{}", folder.display());
    Ok(())
}
