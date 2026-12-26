//! The queue between the macros and the loader's log. One test, since the queue is global.
#![cfg(feature = "log")]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::MaybeUninit;
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use hellforge::sys::{HF_EVENT_SESSION_END, HfApi, HfEvent, HfEventCallback, HfMod};
use hellforge::{__private::run, Mod, Result, log};

/// Writing waits for it, as for a slow disk.
static DISK: Mutex<()> = Mutex::new(());
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static SESSION_END: OnceLock<HfEventCallback> = OnceLock::new();
static WAITING: AtomicUsize = AtomicUsize::new(0);

/// The thread that writes this never returns.
const DIES: &str = "dies";

unsafe extern "C" fn write(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    WAITING.fetch_add(1, Ordering::SeqCst);
    if line.to_bytes().ends_with(DIES.as_bytes()) {
        loop {
            std::thread::park();
        }
    }
    let _disk = DISK.lock().unwrap();
    WAITING.fetch_sub(1, Ordering::SeqCst);
    LOG.lock().unwrap().push(line.to_str().unwrap().to_owned());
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

fn load(init: fn(&Mod) -> Result) -> c_int {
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

fn wait_until(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn lines_are_queued_and_written_in_time() {
    // What init logged is in the file when it returns.
    let init = |hf: &Mod| -> Result {
        log::info!(target: "a", "queued");
        hf.log("direct, but after it");
        log::info!(target: "a", "last");
        Ok(())
    };
    assert_eq!(load(init), 0);
    assert_eq!(lines(), [" INFO a: queued", "direct, but after it", " INFO a: last"]);

    // A stuck disk holds up no macro. The first line is with the writer, and the queue takes 8,192 more.
    let disk = DISK.lock().unwrap();
    log::info!(target: "a", "0");
    wait_until(|| WAITING.load(Ordering::SeqCst) == 1);
    for i in 1..=8192 + 5 {
        log::info!(target: "a", "{i}");
    }
    // An error finds room even then.
    let error = std::thread::spawn(|| log::error!(target: "a", "bad"));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(lines(), [""; 0]);
    drop(disk);
    error.join().unwrap();
    wait_until(|| LOG.lock().unwrap().len() == 8192 + 3);
    let mut expected: Vec<_> = (0..=8192).map(|i| format!(" INFO a: {i}")).collect();
    expected.push(" WARN hellforge: 5 messages were dropped: too many at once".to_owned());
    expected.push("ERROR a: bad".to_owned());
    assert_eq!(lines(), expected);

    // An error is written when its macro returns, with what came before it, whichever thread writes that.
    for _ in 0..200 {
        log::info!(target: "a", "before");
        log::error!(target: "a", "bad");
        assert_eq!(lines(), [" INFO a: before", "ERROR a: bad"]);
    }

    // The game quits while a thread writes a line: Windows ends the thread, and its lock is never released. The session's
    // end still writes the rest, soon.
    log::info!(target: "a", "{DIES}");
    wait_until(|| WAITING.load(Ordering::SeqCst) == 1);
    log::info!(target: "a", "queued");
    let start = Instant::now();
    // SAFETY: the callback the crate registered, as the loader calls it.
    unsafe { SESSION_END.get().unwrap().unwrap()(ptr::null_mut(), HF_EVENT_SESSION_END, ptr::null_mut()) };
    assert!(start.elapsed() < Duration::from_secs(1), "{:?}", start.elapsed());
    assert_eq!(lines(), [" INFO a: queued"]);
    log::info!(target: "a", "at once");
    assert_eq!(lines(), [" INFO a: at once"]);
}
