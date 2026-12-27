//! Puts a built mod in the `mods` folder of a HellForge installation.

use std::path::{Path, PathBuf};
use std::{env, fs, process};

use anyhow::{Context, Result, bail, ensure};
use hellforge_manifest::MANIFEST_FILE;

use crate::build::{Built, read_json};

/// The environment variable that names the installation.
pub const FOLDER: &str = "HELLFORGE_DIR";

/// The file that HellForge marks its installation with.
const MARKER: &str = "hellforge-install.json";

/// The `mods` folder of the installation that is named, or in one of the places where HellForge's setup puts it.
pub fn mods_folder(named: Option<PathBuf>) -> Result<PathBuf> {
    let installed = |folder: &Path| folder.join(MARKER).is_file();
    let folder = if let Some(folder) = named {
        ensure!(installed(&folder), "HellForge is not installed in {}: it has no {MARKER}", folder.display());
        folder
    } else {
        let user = env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
        let usual = [user.join("Documents").join("HellForge"), user.join("HellForge")];
        usual.into_iter().find(|folder| installed(folder)).with_context(|| {
            format!("HellForge is not in its usual place: name its folder with --to, or in {FOLDER}")
        })?
    };
    Ok(folder.join("mods"))
}

/// Copies the mod to `mods/<package>`, and removes the version that was there, as HellForge does when a player updates a mod.
pub fn install(built: &Built, mods: &Path) -> Result<PathBuf> {
    fs::create_dir_all(mods)?;
    let target = mods.join(&built.package);
    for entry in fs::read_dir(mods)? {
        let folder = entry?.path();
        let hidden = folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden || folder == target || !folder.join(MANIFEST_FILE).is_file() {
            continue;
        }
        // A mod whose manifest is broken is HellForge's to report.
        if read_json(&folder.join(MANIFEST_FILE)).is_ok_and(|manifest| manifest["id"] == *built.id) {
            bail!("{} is {} too, and HellForge loads neither of two: remove it first", folder.display(), built.id);
        }
    }
    if target.exists() {
        let manifest = read_json(&target.join(MANIFEST_FILE)).ok();
        ensure!(
            manifest.is_some_and(|manifest| manifest["id"] == *built.id && manifest["code"]["prebuilt"] == true),
            "{} is not a build of {}, so it stays as it is: move it away first",
            target.display(),
            built.id
        );
    }

    // HellForge does not look in folders whose names start with a dot, so it never sees half a mod. The old one goes in one
    // step too: Windows refuses to move a folder with a DLL that a running game has loaded.
    let staged = mods.join(format!(".adding-{}-{}", built.package, process::id()));
    let old = mods.join(format!(".removing-{}-{}", built.package, process::id()));
    copy_folder(&built.folder, &staged)?;
    let replaced = target.exists();
    let moved = if replaced { fs::rename(&target, &old) } else { Ok(()) }.and_then(|()| {
        // Back to how it was, if the new one cannot take the place.
        fs::rename(&staged, &target).inspect_err(|_| {
            if replaced {
                let _ = fs::rename(&old, &target);
            }
        })
    });
    if let Err(error) = moved {
        let _ = fs::remove_dir_all(&staged);
        return Err(error).with_context(|| format!("{} is in use: is the game running?", target.display()));
    }
    if replaced {
        fs::remove_dir_all(&old).with_context(|| old.display().to_string())?;
    }
    Ok(target)
}

fn copy_folder(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder that is removed after the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("cargo-hellforge-{name}-{}", process::id()));
            fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write_mod(folder: &Path, id: &str, file: &str) {
        fs::create_dir_all(folder.join("images")).unwrap();
        let manifest = format!(r#"{{ "id": "{id}", "code": {{ "prebuilt": true }} }}"#);
        fs::write(folder.join(MANIFEST_FILE), manifest).unwrap();
        fs::write(folder.join("images").join(file), "").unwrap();
    }

    fn built(root: &Path) -> Built {
        let folder = root.join("built");
        write_mod(&folder, "me.mine", "new.png");
        Built { id: "me.mine".into(), package: "mine".into(), version: "0.1.0".into(), folder }
    }

    #[test]
    fn a_new_build_takes_the_place_of_the_old_one() {
        let root = Folder::new("replace");
        let mods = root.0.join("mods");
        write_mod(&mods.join("mine"), "me.mine", "old.png");
        write_mod(&mods.join("other"), "me.other", "other.png");
        for _ in 0..2 {
            let target = install(&built(&root.0), &mods).unwrap();
            assert_eq!(target, mods.join("mine"));
            assert!(target.join("images/new.png").exists());
            assert!(!target.join("images/old.png").exists());
        }
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 2);
    }

    #[test]
    fn what_is_not_a_build_of_the_mod_stays() {
        let root = Folder::new("keep");
        let mods = root.0.join("mods");
        write_mod(&mods.join("mine"), "me.different", "kept.png");
        assert!(install(&built(&root.0), &mods).unwrap_err().to_string().contains("is not a build of me.mine"));
        assert!(mods.join("mine/images/kept.png").exists());

        fs::remove_dir_all(mods.join("mine")).unwrap();
        write_mod(&mods.join("copy"), "me.mine", "kept.png");
        assert!(install(&built(&root.0), &mods).unwrap_err().to_string().contains("remove it first"));
        assert!(mods.join("copy/images/kept.png").exists() && !mods.join("mine").exists());
    }

    #[test]
    fn an_installation_has_hellforges_marker() {
        let root = Folder::new("marker");
        assert!(mods_folder(Some(root.0.clone())).unwrap_err().to_string().contains("not installed"));
        fs::write(root.0.join(MARKER), "{}").unwrap();
        assert_eq!(mods_folder(Some(root.0.clone())).unwrap(), root.0.join("mods"));
    }
}
