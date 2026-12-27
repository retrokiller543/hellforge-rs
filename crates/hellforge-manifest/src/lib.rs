//! What a mod says of itself in the `[package.metadata.hellforge]` of its `Cargo.toml`, and the two files of HellForge's
//! that are made of it: `hellforge-mod.json`, the manifest, and the icons in `hellforge-data.json`.
//!
//! `cargo-hellforge` writes the files, and `hellforge-macros` makes constants of the icons' names, so both read it here.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The mod's data spec, beside its `Cargo.toml`.
pub const DATA_FILE: &str = "hellforge-data.json";
/// The manifest that HellForge reads.
pub const MANIFEST_FILE: &str = "hellforge-mod.json";

/// The archive that the game always has loaded for its UI, which HellForge's docs name for icons.
const UI_ARCHIVE: &str = "007e093ca718ca1a";

/// `[package.metadata.hellforge]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
pub struct Metadata {
    /// `owner.mod-name`.
    pub id: String,
    /// What players see. Otherwise the package's name, as a title.
    pub name: Option<String>,
    /// Whether friends must have the mod too.
    #[serde(default = "yes")]
    pub gameplay: bool,
    /// The SDK version that the mod needs.
    pub sdk: Option<u32>,
    /// The mod's own picture.
    pub icon: Option<String>,
    /// A folder of PNGs, each of which becomes an icon in the game.
    pub icons: Option<String>,
    /// Where players get the mod.
    pub url: Option<String>,
    pub coop: Option<Coop>,
    pub coop_level: Option<u32>,
    /// Whether the mod can come and go while the game runs.
    #[serde(default)]
    pub live: bool,
    /// The only build of the game that the mod is for.
    pub game: Option<String>,
    #[serde(default)]
    pub premium: Vec<String>,
    /// HellForge's own table of engine edits, as it is.
    pub native: Option<Value>,
}

/// Who needs a gameplay mod.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Coop {
    Shared,
    PerPlayer,
}

fn yes() -> bool {
    true
}

/// What the manifest takes from the package.
#[derive(Debug, Clone, Copy)]
pub struct Package<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub description: Option<&'a str>,
    /// The DLL's file name.
    pub dll: &'a str,
    /// The SDK version of the bindings, for a mod that names none.
    pub sdk: u32,
}

impl Metadata {
    /// Reads the table, and checks what HellForge would refuse.
    pub fn read(table: Value) -> Result<Self, String> {
        let metadata: Self = serde_json::from_value(table).map_err(|error| error.to_string())?;
        metadata.check()?;
        Ok(metadata)
    }

    fn check(&self) -> Result<(), String> {
        check_id(&self.id)?;
        if self.name.as_ref().is_some_and(|name| name.is_empty() || name.chars().count() > 80) {
            return Err("name must have 1 to 80 characters".to_owned());
        }
        if let Some(url) = self.url.as_ref().filter(|url| !url.starts_with("https://") || url.len() > 200) {
            return Err(format!("url must start with https:// and have at most 200 characters, not {url:?}"));
        }
        if self.live && self.sdk.is_some_and(|sdk| sdk < 16) {
            return Err("live needs sdk = 16 or higher".to_owned());
        }
        Ok(())
    }

    /// `hellforge-mod.json`.
    pub fn manifest(&self, package: Package<'_>) -> Result<String, String> {
        if package.version.len() > 32 {
            return Err(format!(
                "the version {} has more than the 32 characters that HellForge takes",
                package.version
            ));
        }
        let manifest = Manifest {
            format: 1,
            id: &self.id,
            name: self.name.clone().unwrap_or_else(|| title(package.name)),
            version: package.version,
            description: package.description.unwrap_or_default(),
            icon: self.icon.as_deref(),
            url: self.url.as_deref(),
            gameplay: self.gameplay,
            coop: self.coop,
            coop_level: self.coop_level,
            code: Code {
                dll: package.dll,
                sdk: self.sdk.unwrap_or(package.sdk),
                prebuilt: true,
                live: self.live,
                game: self.game.as_deref(),
            },
            premium: &self.premium,
            native: self.native.as_ref(),
        };
        serde_json::to_string_pretty(&manifest).map(|json| json + "\n").map_err(|error| error.to_string())
    }

    /// The PNGs in the `icons` folder, as paths in `root`, the folder of the `Cargo.toml`.
    pub fn pictures(&self, root: &Path) -> Result<Vec<String>, String> {
        let Some(folder) = &self.icons else { return Ok(Vec::new()) };
        Ok(names(root, folder)?.into_iter().map(|name| format!("{folder}/{name}.png")).collect())
    }

    /// Adds the mod's icons to its data spec, if there is one: a patch with one for each PNG in the `icons` folder.
    /// `None` when the mod has neither. The folder is in `root`, that of the `Cargo.toml`.
    ///
    /// `images/eat_gas.png` of `me.my-mod` becomes `me/my_mod/icons/eat_gas`.
    pub fn data(&self, root: &Path, spec: Option<Value>) -> Result<Option<Value>, String> {
        let Some(folder) = &self.icons else { return Ok(spec) };
        let (owner, name) = self.id.split_once('.').expect("the id was checked");
        let own = format!("{owner}/{}", name.replace('-', "_"));
        let icons: Vec<Value> = names(root, folder)?
            .into_iter()
            .map(|icon| json!({ "icon": format!("{folder}/{icon}.png"), "name": format!("{own}/icons/{icon}") }))
            .collect();
        let mut spec = spec.unwrap_or_else(|| json!({ "format": 1, "patches": [] }));
        let patches =
            spec.get_mut("patches").and_then(Value::as_array_mut).ok_or(format!("{DATA_FILE}: no list of patches"))?;
        patches.push(json!({ "archives": [UI_ARCHIVE], "resources": icons }));
        Ok(Some(spec))
    }
}

/// HellForge's own rule for an id, which must also name the mod's owner.
pub fn check_id(id: &str) -> Result<(), String> {
    let known = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-');
    let part = |part: &str| part.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit());
    let named = id.split_once('.').is_some_and(|(owner, name)| part(owner) && part(name));
    if named && id.len() <= 64 && id.chars().all(known) {
        return Ok(());
    }
    Err(format!(
        "id must be like \"yourname.my-mod\", of at most 64 lowercase letters, digits, '.', '_' and '-', not {id:?}"
    ))
}

/// `Team Score` for `team-score`.
pub fn title(package: &str) -> String {
    let word = |word: &str| {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>())
    };
    package.split(['-', '_']).filter_map(word).collect::<Vec<_>>().join(" ")
}

/// The names of the PNGs in a folder, without `.png`.
fn names(root: &Path, folder: &str) -> Result<Vec<String>, String> {
    let entries = fs::read_dir(root.join(folder)).map_err(|error| format!("icons: {folder}: {error}"))?;
    let mut names = Vec::new();
    for entry in entries {
        let file = entry.map_err(|error| format!("icons: {folder}: {error}"))?.file_name();
        let file = file.to_string_lossy();
        let Some(name) = file.strip_suffix(".png") else { continue };
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')) {
            return Err(format!("icons: {folder}/{file}: a name can have only letters, digits, '_', '.' and '-'"));
        }
        names.push(name.to_owned());
    }
    if names.is_empty() {
        return Err(format!("icons: {folder} has no .png files"));
    }
    names.sort();
    Ok(names)
}

#[derive(Serialize)]
struct Manifest<'a> {
    format: u32,
    id: &'a str,
    name: String,
    version: &'a str,
    description: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<&'a str>,
    gameplay: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    coop: Option<Coop>,
    #[serde(rename = "coopLevel", skip_serializing_if = "Option::is_none")]
    coop_level: Option<u32>,
    code: Code<'a>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    premium: &'a [String],
    #[serde(skip_serializing_if = "Option::is_none")]
    native: Option<&'a Value>,
}

#[derive(Serialize)]
struct Code<'a> {
    dll: &'a str,
    sdk: u32,
    prebuilt: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    live: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    game: Option<&'a str>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKAGE: Package<'_> =
        Package { name: "my-mod", version: "1.2.0", description: Some("It does."), dll: "my_mod.dll", sdk: 20 };

    fn manifest(table: Value) -> Value {
        serde_json::from_str(&Metadata::read(table).unwrap().manifest(PACKAGE).unwrap()).unwrap()
    }

    #[test]
    fn an_id_is_enough() {
        assert_eq!(
            manifest(json!({ "id": "me.my-mod" })),
            json!({
                "format": 1, "id": "me.my-mod", "name": "My Mod", "version": "1.2.0", "description": "It does.",
                "gameplay": true, "code": { "dll": "my_mod.dll", "sdk": 20, "prebuilt": true },
            })
        );
    }

    #[test]
    fn the_manifest_has_every_setting() {
        let native = json!({ "networkFieldTypes": [] });
        assert_eq!(
            manifest(json!({
                "id": "me.my-mod", "name": "Mine", "gameplay": false, "sdk": 16, "icon": "icon.png", "live": true,
                "url": "https://example.com/mine", "coop": "per-player", "coop-level": 2, "game": "25480438",
                "premium": ["dlc:super-citizen-edition"], "native": native,
            })),
            json!({
                "format": 1, "id": "me.my-mod", "name": "Mine", "version": "1.2.0", "description": "It does.",
                "icon": "icon.png", "url": "https://example.com/mine", "gameplay": false, "coop": "per-player",
                "coopLevel": 2, "premium": ["dlc:super-citizen-edition"], "native": native,
                "code": { "dll": "my_mod.dll", "sdk": 16, "prebuilt": true, "live": true, "game": "25480438" },
            })
        );
    }

    #[test]
    fn mistakes_are_refused() {
        let error = |table| Metadata::read(table).unwrap_err();
        assert!(error(json!({ "id": "me.my-mod", "gamplay": true })).contains("unknown field `gamplay`"));
        assert!(error(json!({ "name": "Mine" })).contains("missing field `id`"));
        for id in ["my-mod", "Me.my-mod", "me.", ".my-mod", "me/mine.x", &format!("me.{}", "x".repeat(62))] {
            assert!(error(json!({ "id": id })).starts_with("id must be like"), "{id}");
        }
        assert!(error(json!({ "id": "me.my-mod", "url": "http://example.com" })).starts_with("url must"));
        assert!(error(json!({ "id": "me.my-mod", "live": true, "sdk": 15 })).starts_with("live needs"));
    }

    #[test]
    fn each_picture_is_an_icon_after_what_the_data_has() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stratagem-compendium");
        let mine = Metadata::read(json!({ "id": "me.my-mod", "icons": "images" })).unwrap();
        let spec = json!({ "format": 1, "patches": [{ "archives": [], "resources": [] }] });
        let data = mine.data(&root, Some(spec.clone())).unwrap().unwrap();
        assert_eq!(data["patches"][0], spec["patches"][0]);
        assert_eq!(data["patches"][1]["resources"].as_array().unwrap().len(), 11);
        assert_eq!(
            data["patches"][1]["resources"][0],
            json!({ "icon": "images/eat_cluster.png", "name": "me/my_mod/icons/eat_cluster" })
        );

        assert!(mine.data(&root.join("src"), None).unwrap_err().starts_with("icons: images: "));
        let none = Metadata::read(json!({ "id": "me.my-mod" })).unwrap();
        assert_eq!(none.data(&root, None).unwrap(), None);
    }
}
