//! The entry point against a stand-in for the loader's table.

use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_int};
use std::mem::{MaybeUninit, offset_of};
use std::path::Path;
use std::ptr;

use hellforge::sys::{HfApi, HfMod};
use hellforge::{__private::run, Init, Mod, Result};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn log(_: *mut HfMod, format: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes C strings, and one string argument for "%s", which is checked first.
    let line = unsafe {
        assert_eq!(CStr::from_ptr(format), c"%s", "a message must never be the format");
        CStr::from_ptr(arguments.next_arg::<*const c_char>())
    };
    LOG.with_borrow_mut(|log| log.push(line.to_str().unwrap().to_owned()));
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"25480438".as_ptr()
}
unsafe extern "C" fn mod_id(_: *mut HfMod) -> *const c_char {
    c"test.mod".as_ptr()
}
unsafe extern "C" fn mod_folder(_: *mut HfMod) -> *const c_char {
    c"mods/test".as_ptr()
}

/// Runs `init` as the loader would, with a table of `size` bytes: its result and what it logged.
fn load_sized<E: std::fmt::Display>(size: usize, init: fn(&Mod<Init>) -> Result<(), E>) -> (c_int, Vec<String>) {
    let mut api = MaybeUninit::<HfApi>::zeroed();
    let mut module = 0u64;
    let table = api.as_mut_ptr();
    // SAFETY: `table` is a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    let code = unsafe {
        (*table).version = 1;
        (*table).size = size as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(mod_id);
        (*table).mod_folder = Some(mod_folder);
        run(table, (&raw mut module).cast(), init)
    };
    (code, LOG.take())
}

fn load<E: std::fmt::Display>(init: fn(&Mod<Init>) -> Result<(), E>) -> (c_int, Vec<String>) {
    load_sized(size_of::<HfApi>(), init)
}

#[test]
fn a_mod_reads_about_itself_and_loads() {
    let (code, log) = load(|hf| -> Result {
        assert_eq!(hf.sdk_version(), 1);
        assert_eq!(hf.folder(), Path::new("mods/test"));
        hf.log(format_args!("{} {}", hf.id(), hf.game_build()));
        Ok(())
    });
    assert_eq!((code, log), (0, vec!["test.mod 25480438".to_owned()]));
}

#[test]
fn log_text_is_never_a_format_and_keeps_its_lines() {
    let (_, log) = load(|hf| -> Result {
        hf.log("100%s %n\nnul \0 ünï");
        Ok(())
    });
    assert_eq!(log, ["100%s %n", "nul \u{FFFD} ünï"]);
}

#[test]
fn an_error_is_logged_and_declines() {
    let (code, log) = load(|_| -> Result { Err("no weapons".into()) });
    assert_eq!((code, log), (1, vec!["not loaded: no weapons".to_owned()]));
}

#[test]
fn a_panic_is_logged_and_declines() {
    let (code, log) = load(|hf| -> Result { panic!("in {}", hf.id()) });
    assert_eq!((code, log), (1, vec!["not loaded: panicked: in test.mod".to_owned()]));
}

#[test]
fn a_loader_of_the_first_sdk_is_enough_and_less_is_refused() {
    let init = |_: &Mod<Init>| -> Result { Ok(()) };
    let needed = offset_of!(HfApi, on);
    assert_eq!(load_sized(needed, init).0, 0);
    assert_eq!(load_sized(needed - 1, init).0, 1);
}

#[test]
fn null_pointers_are_refused() {
    // SAFETY: null is allowed.
    let code = unsafe { run(ptr::null(), ptr::null_mut(), |_| -> Result { Ok(()) }) };
    assert_eq!(code, 1);
}
