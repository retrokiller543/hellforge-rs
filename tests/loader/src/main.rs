//! Loads a built mod through HellForge's real mod loader, without the game, and plays a short mission to it:
//! `loader-test <loader.dll> <mod folder> <session folder> [<content file>]`.
//!
//! It stands in for the launcher, which writes a session plan and has the loader read it. It fails unless the loader
//! says the mod loaded. The session's logs are in the session folder, complete once this has exited: the loader tells
//! mods of the session's end as the process ends. `scripts/loader-test.sh` builds the loader, runs this and checks the
//! mod's log. The mod folder can be a list, separated by semicolons: the others are then loaded with the first one, whose log is
//! checked. With a content file, it also calls in the mod's own stratagems, and writes what the loader has of the mod to
//! that file: `scripts/ab-test.sh` compares two mods by it.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    windows::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("the loader is a Windows DLL: build this for Windows (scripts/loader-test.sh)");
    std::process::exit(1);
}

#[cfg(windows)]
mod windows {
    use std::ffi::{CStr, OsStr, c_char, c_int, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, absolute};
    use std::{env, fs, io, mem};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(path: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    /// The entity components the examples change: name, offset, header, index, indices, records, record offset and size.
    /// Without the game, HellForge only looks up the name, and never the data, so most of it is made up.
    const COMPONENTS: &str = "\
component\tTagComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t3\t1\t1\t0\t544\n\
component\tMountComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t283\t1\t1\t0\t120\n\
component\tExplosiveComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t255\t1\t1\t0\t360\n\
component\tAbilityWeaponComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t267\t1\t1\t0\t88\n\
component\tHellpodRackComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t155\t1\t1\t0\t568\n\
component\tWeaponDataComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t12\t1\t1\t0\t1232\n\
component\tWeaponMagazineComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t5\t1\t1\t0\t160\n\
component\tProjectileWeaponComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t321\t1\t1\t0\t616\n\
component\tBombardmentComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t193\t1\t1\t0\t192\n\
component\tHealthComponentData\t4\t00000000000000000000000000000000000000000000000000000000\t224\t1\t1\t0\t22096\n";

    pub fn main() -> Result<(), Box<dyn std::error::Error>> {
        let arguments: Vec<_> = env::args_os().skip(1).collect();
        let ([loader, folder, session], content) = (match &arguments[..] {
            [required @ .., content] if required.len() == 3 => (required, Some(content)),
            required => (required, None),
        }) else {
            return Err("usage: loader-test <loader.dll> <mod folder> <session folder> [<content file>]".into());
        };
        let content = content.map(absolute).transpose()?;
        let (loader, session) = (absolute(loader)?, absolute(session)?);
        let (mut ids, mut mods) = (Vec::new(), String::new());
        for folder in env::split_paths(folder) {
            let folder = absolute(folder)?;
            let manifest: serde_json::Value = serde_json::from_slice(&fs::read(folder.join("hellforge-mod.json"))?)?;
            let id = manifest["id"].as_str().ok_or("the manifest has no id")?;
            let dll = folder.join(manifest["code"]["dll"].as_str().ok_or("the manifest names no code.dll")?);
            mods += &format!("mod\t{id}\t{}\t{}\n", folder.display(), dll.display());
            ids.push(id.to_owned());
        }
        let id = ids.first().ok_or("no mod folder")?;

        let plan = session.join("modloader-plan.txt");
        fs::write(&plan, format!("build\tloader-test\nlogs\t{}\n{COMPONENTS}{mods}", session.display()))?;

        let result = start(&loader, &plan, content.as_deref())?;
        let log = String::from_utf8_lossy(&fs::read(session.join("modloader.log"))?).into_owned();
        let loaded = log.lines().any(|line| line.ends_with(&format!("{id}: loaded")));
        if result != 0 || !loaded {
            return Err(format!("{id} did not load (hellforge_loader_start returned {result})").into());
        }
        Ok(())
    }

    /// Starts the loader with the plan, then plays the mission, and writes the mod's content if there is a file for it.
    fn start(loader: &Path, plan: &Path, content: Option<&Path>) -> io::Result<c_int> {
        // SAFETY: a NUL-terminated path, to HellForge's loader, which does nothing until it is started.
        let module = unsafe { LoadLibraryW(wide(loader).as_ptr()) };
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        let function = |name: &CStr| {
            // SAFETY: a loaded module and a NUL-terminated name.
            let function = unsafe { GetProcAddress(module, name.as_ptr()) };
            if function.is_null() { Err(io::Error::last_os_error()) } else { Ok(function) }
        };
        // SAFETY: `int hellforge_loader_start(const wchar_t* plan)` in HellForge's hellforge_modloader.c.
        let start: unsafe extern "C" fn(*const u16) -> c_int =
            unsafe { mem::transmute(function(c"hellforge_loader_start")?) };
        // SAFETY: `void loader_test_events(void)` in events.c.
        let events: unsafe extern "C" fn() = unsafe { mem::transmute(function(c"loader_test_events")?) };
        // SAFETY: `int loader_test_content(const wchar_t* path)` in content.c.
        let write_content: unsafe extern "C" fn(*const u16) -> c_int =
            unsafe { mem::transmute(function(c"loader_test_content")?) };
        // SAFETY: a NUL-terminated path. The mods it names are the ones this test was asked to run.
        let result = unsafe { start(wide(plan).as_ptr()) };
        if result == 0 {
            if let Some(content) = content {
                // SAFETY: the loader has started, and this is a NUL-terminated path.
                if unsafe { write_content(wide(content).as_ptr()) } != 0 {
                    return Err(io::Error::other(format!("could not write {}", content.display())));
                }
            } else {
                // SAFETY: the loader has started.
                unsafe { events() };
            }
            // A game does not quit in the instant of its last event, and a mod writes its log in the background.
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Ok(result)
    }
}
