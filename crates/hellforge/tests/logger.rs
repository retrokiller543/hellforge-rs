//! The `log` and `tracing` macros against a stand-in for the loader's table. One test, since the logger is global.
#![cfg(feature = "log")]

use std::ffi::{CStr, c_char};
use std::mem::MaybeUninit;
use std::ptr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use hellforge::sys::{HfApi, HfMod};
use hellforge::{__private::run, Init, Mod, Result, log};

/// The mod each line was logged for, and the line.
static LOG: Mutex<Vec<(usize, String)>> = Mutex::new(Vec::new());

unsafe extern "C" fn write(raw: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    LOG.lock().unwrap().push((raw.addr(), line.to_str().unwrap().to_owned()));
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"25480438".as_ptr()
}
unsafe extern "C" fn mod_text(_: *mut HfMod) -> *const c_char {
    c"test.mod".as_ptr()
}

fn load(raw: usize, init: fn(&Mod<Init>) -> Result) -> i32 {
    let mut api = MaybeUninit::<HfApi>::zeroed();
    let table = api.as_mut_ptr();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. Nothing reads through the mod's address.
    unsafe {
        (*table).size = size_of::<HfApi>() as u32;
        (*table).log = Some(write);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(mod_text);
        (*table).mod_folder = Some(mod_text);
        run(table, ptr::without_provenance_mut(raw), init)
    }
}

/// The next lines, which another thread writes.
fn lines(count: usize) -> Vec<(usize, String)> {
    let start = Instant::now();
    while LOG.lock().unwrap().len() < count {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out");
        std::thread::sleep(Duration::from_millis(1));
    }
    std::mem::take(&mut *LOG.lock().unwrap())
}

#[test]
fn the_macros_write_to_the_mods_log() {
    log::error!("before the mod is set up: dropped");
    assert_eq!(lines(0), []);

    let init = |_: &Mod<Init>| -> Result {
        log::info!(target: "a", "100%s");
        log::debug!("below the default level");
        log::set_max_level(log::LevelFilter::Debug);
        log::debug!(target: "a", "two\nlines");
        Ok(())
    };
    assert_eq!(load(8, init), 0);
    assert_eq!(lines(3), [(8, " INFO a: 100%s".into()), (8, "DEBUG a: two".into()), (8, "lines".into())]);

    // After init, from other threads.
    std::thread::scope(|scope| {
        for thread in 0..4 {
            scope.spawn(move || (0..50).for_each(|i| log::warn!(target: "t", "{thread} {i}")));
        }
    });
    let mut logged = lines(200);
    logged.sort();
    let mut expected: Vec<_> =
        (0..4).flat_map(|thread| (0..50).map(move |i| (8, format!(" WARN t: {thread} {i}")))).collect();
    expected.sort();
    assert_eq!(logged, expected);

    // The same DLL set up again, as another entry of the loader's.
    assert_eq!(load(16, |_| Ok(())), 0);
    log::info!(target: "a", "again");
    log::debug!("the level is the default again");
    assert_eq!(lines(1), [(16, " INFO a: again".into())]);

    #[cfg(feature = "tracing")]
    {
        use hellforge::tracing::{debug, info, info_span};
        let _mission = info_span!("mission", level = 9).entered();
        info!(target: "a", rounds = 3, "fired");
        log::warn!(target: "a", "from log");
        debug!(target: "a", "below the default level");
        log::set_max_level(log::LevelFilter::Debug);
        debug!(target: "a", "now heard");
        assert_eq!(
            lines(3),
            [
                (16, " INFO mission{level=9}: a: fired rounds=3".into()),
                (16, " WARN mission{level=9}: a: from log".into()),
                (16, "DEBUG mission{level=9}: a: now heard".into()),
            ]
        );
    }
}
