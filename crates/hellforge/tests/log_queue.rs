//! The queue between the macros and the loader's log, up to the session's end. One test, since the queue is global.
#![cfg(feature = "log")]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::MaybeUninit;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use hellforge::sys::{HF_EVENT_SESSION_END, HfApi, HfEvent, HfEventCallback, HfMod};
use hellforge::{__private::run, Init, Mod, Result, log};

/// Writing waits for it, as for a slow disk.
static DISK: Mutex<()> = Mutex::new(());
/// Whether a thread is writing. On Wine, two that write at once can overwrite each other's lines.
static BUSY: AtomicBool = AtomicBool::new(false);
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static SESSION_END: OnceLock<HfEventCallback> = OnceLock::new();

unsafe extern "C" fn write(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    assert!(!BUSY.swap(true, Ordering::SeqCst), "two threads write at once");
    let _disk = DISK.lock().unwrap();
    LOG.lock().unwrap().push(line.to_str().unwrap().to_owned());
    BUSY.store(false, Ordering::SeqCst);
}
unsafe extern "C" fn on(_: *mut HfMod, event: HfEvent, callback: HfEventCallback, _: *mut c_void) -> c_int {
    assert_eq!(event, HF_EVENT_SESSION_END);
    SESSION_END.set(callback).unwrap();
    0
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"25480438".as_ptr()
}
unsafe extern "C" fn mod_text(_: *mut HfMod) -> *const c_char {
    c"test.mod".as_ptr()
}

fn load(init: fn(&Mod<Init>) -> Result) -> c_int {
    // The table lasts for the session.
    let table = Box::leak(Box::new(MaybeUninit::<HfApi>::zeroed())).as_mut_ptr();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. Nothing reads through the mod's address.
    unsafe {
        (*table).version = 16;
        (*table).size = size_of::<HfApi>() as u32;
        (*table).log = Some(write);
        (*table).on = Some(on);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(mod_text);
        (*table).mod_folder = Some(mod_text);
        run(table, ptr::without_provenance_mut(8), init)
    }
}

fn lines() -> Vec<String> {
    std::mem::take(&mut *LOG.lock().unwrap())
}

#[test]
fn lines_are_written_in_the_background_until_the_session_ends() {
    let start = Instant::now();
    // `Mod::log` writes at once, but never while the queue's thread writes.
    let init = |hf: &Mod<Init>| -> Result {
        for i in 0..1000 {
            log::info!(target: "a", "{i}");
            hf.log(i);
        }
        Ok(())
    };
    assert_eq!(load(init), 0);
    while LOG.lock().unwrap().len() < 2000 {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(1));
    }
    lines();

    // A stuck disk holds up no macro.
    let disk = DISK.lock().unwrap();
    for i in 0..1000 {
        log::info!(target: "a", "{i}");
    }
    assert_eq!(lines(), [""; 0]);
    drop(disk);

    // The session's end writes what is queued, in order, before it returns.
    // SAFETY: the callback the crate registered, as the loader calls it.
    unsafe { SESSION_END.get().unwrap().unwrap()(ptr::null_mut(), HF_EVENT_SESSION_END, ptr::null_mut()) };
    assert_eq!(lines(), (0..1000).map(|i| format!(" INFO a: {i}")).collect::<Vec<_>>());

    // After it, as in the mod's own listener for it, lines are written at once.
    log::info!(target: "a", "at once");
    assert_eq!(lines(), [" INFO a: at once"]);
}
