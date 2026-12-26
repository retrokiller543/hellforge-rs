//! Loads a built mod through HellForge's real mod loader, without the game: `loader-test <loader.dll> <mod folder>`.
//!
//! It stands in for the launcher, which writes a session plan and has the loader read it. It prints the session's logs,
//! and fails unless the loader says the mod loaded. `scripts/loader-test.sh` builds the loader and runs this.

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
    use std::ffi::{OsStr, c_char, c_int, c_void};
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, absolute};
    use std::time::{SystemTime, UNIX_EPOCH};
    use std::{env, fs, io, mem};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryW(path: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
        text.as_ref().encode_wide().chain([0]).collect()
    }

    pub fn main() -> Result<(), Box<dyn std::error::Error>> {
        let arguments: Vec<_> = env::args_os().skip(1).collect();
        let [loader, folder] = &arguments[..] else {
            return Err("usage: loader-test <loader.dll> <mod folder>".into());
        };
        let (loader, folder) = (absolute(loader)?, absolute(folder)?);
        let manifest: serde_json::Value = serde_json::from_slice(&fs::read(folder.join("hellforge-mod.json"))?)?;
        let id = manifest["id"].as_str().ok_or("the manifest has no id")?;
        let dll = folder.join(manifest["code"]["dll"].as_str().ok_or("the manifest names no code.dll")?);

        // A folder of its own: the loader appends to its logs, and an earlier run's would pass for this one's.
        let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        let session = env::temp_dir().join(format!("hellforge-loader-test-{started}"));
        fs::create_dir(&session)?;
        let plan = session.join("modloader-plan.txt");
        fs::write(
            &plan,
            format!(
                "build\tloader-test\nlogs\t{}\nmod\t{id}\t{}\t{}\n",
                session.display(),
                folder.display(),
                dll.display()
            ),
        )?;

        let result = start(&loader, &plan)?;
        let mut loaded = false;
        for name in ["modloader.log".to_owned(), format!("mod-{id}.log")] {
            let log = String::from_utf8_lossy(&fs::read(session.join(&name)).unwrap_or_default()).into_owned();
            println!("--- {name}\n{}", log.trim_end());
            loaded |= name == "modloader.log" && log.lines().any(|line| line.ends_with(&format!("{id}: loaded")));
        }
        if result != 0 || !loaded {
            return Err(format!("{id} did not load (hellforge_loader_start returned {result})").into());
        }
        Ok(())
    }

    fn start(loader: &Path, plan: &Path) -> io::Result<c_int> {
        // SAFETY: a NUL-terminated path, to HellForge's loader, which does nothing until it is started.
        let module = unsafe { LoadLibraryW(wide(loader).as_ptr()) };
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a loaded module and a NUL-terminated name.
        let start = unsafe { GetProcAddress(module, c"hellforge_loader_start".as_ptr()) };
        if start.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `int hellforge_loader_start(const wchar_t* plan)` in HellForge's hellforge_modloader.c.
        let start: unsafe extern "C" fn(*const u16) -> c_int = unsafe { mem::transmute(start) };
        // SAFETY: a NUL-terminated path. The mods it names are the ones this test was asked to run.
        Ok(unsafe { start(wide(plan).as_ptr()) })
    }
}
