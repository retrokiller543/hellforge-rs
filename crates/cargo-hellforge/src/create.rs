//! A new mod: what `cargo new` makes, with what a mod needs.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use hellforge_manifest::{check_id, title};
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, value};

use crate::project::cargo;

const LIB: &str = include_str!("../template/lib.rs");
/// How to link a DLL for players, and one from another system than Windows.
const CONFIG: &str = include_str!("../template/config.toml");

pub fn create(id: &str, name: Option<&str>, hellforge: Option<&Path>) -> Result<()> {
    check_id(id).map_err(anyhow::Error::msg)?;
    let package = id.split_once('.').expect("the id was checked").1.replace('.', "-");
    let folder = Path::new(&package);
    let dependency = dependency(hellforge)?;

    let status = cargo().args(["new", "--lib", "--name", &package, &package]).status()?;
    ensure!(status.success(), "Cargo could not make {package}");
    let cargo_toml = folder.join("Cargo.toml");
    let name = name.map_or_else(|| title(&package), str::to_owned);
    fs::write(&cargo_toml, manifest(&fs::read_to_string(&cargo_toml)?, id, &name, dependency)?)?;
    fs::write(folder.join("src/lib.rs"), LIB)?;
    fs::create_dir_all(folder.join(".cargo"))?;
    fs::write(folder.join(".cargo/config.toml"), CONFIG)?;
    println!("Next: cd {package}, then cargo hellforge install");
    Ok(())
}

fn dependency(hellforge: Option<&Path>) -> Result<InlineTable> {
    let mut dependency = InlineTable::new();
    if let Some(copy) = hellforge {
        let path = copy.join("crates/hellforge");
        ensure!(path.join("Cargo.toml").is_file(), "{} is not a copy of hellforge-rs", copy.display());
        let path = std::path::absolute(path)?;
        dependency.insert("path", path.to_str().context("the path is not Unicode")?.replace('\\', "/").into());
    } else {
        dependency.insert("git", env!("CARGO_PKG_REPOSITORY").into());
    }
    Ok(dependency)
}

/// Adds to the `Cargo.toml` of `cargo new`.
fn manifest(text: &str, id: &str, name: &str, dependency: InlineTable) -> Result<String> {
    let mut document: DocumentMut = text.parse()?;
    let package = document["package"].as_table_mut().context("the new Cargo.toml has no package")?;
    package["description"] = value("What it changes, in a sentence or two.");

    let mut hellforge = Table::new();
    hellforge["id"] = value(id);
    hellforge["name"] = value(name);
    let mut metadata = Table::new();
    metadata.set_implicit(true);
    metadata["hellforge"] = Item::Table(hellforge);
    package["metadata"] = Item::Table(metadata);

    let mut lib = Table::new();
    lib["crate-type"] = value(Array::from_iter(["cdylib"]));
    document["lib"] = Item::Table(lib);
    document["dependencies"]["hellforge"] = value(dependency);
    Ok(document.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_describes_a_mod() {
        let new = "[package]\nname = \"my-mod\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n";
        let text = manifest(new, "me.my-mod", "My Mod", dependency(None).unwrap()).unwrap();
        assert_eq!(
            text,
            r#"[package]
name = "my-mod"
version = "0.1.0"
edition = "2024"
description = "What it changes, in a sentence or two."

[package.metadata.hellforge]
id = "me.my-mod"
name = "My Mod"

[dependencies]
hellforge = { git = "https://github.com/retrokiller543/hellforge-rs" }

[lib]
crate-type = ["cdylib"]
"#
        );
    }

    /// The examples are built as new mods are.
    #[test]
    fn this_repository_links_as_the_template_does() {
        let settings = |text: &str| text.parse::<DocumentMut>().unwrap()["target"].to_string();
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.cargo/config.toml");
        assert_eq!(settings(&fs::read_to_string(own).unwrap()), settings(CONFIG));
    }
}
