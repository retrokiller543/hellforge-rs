//! Live stats, the Urchin's pulse and packages, against a stand-in for the loader's table that writes down what it gets.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};

use hellforge::fields::{Applies, WeaponMagazine};
use hellforge::id::{PackageId, ResourceId, StatusId};
use hellforge::stats::{Attachment, Stat, UrchinPulse};
use hellforge::sys::{self, HfApi, HfLiveValue, HfMod, HfStat, HfValue};
use hellforge::vanilla::package;
use hellforge::{__private::run, Error, Game, Init, Mod, PackageState, Result};

const MAGAZINE: Attachment = Attachment::new(ResourceId::new(0xABC), 153);
const CAPACITY: Stat<u32> = MAGAZINE.stat(WeaponMagazine::CAPACITY, 170592);
const ERGONOMICS: Stat<f32> = MAGAZINE.numbered(236, 960, 170612);
const DAMAGE_TAKEN: Stat<f32> = Stat::status_multiplier(StatusId(29), 2, 1);

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static UPDATES: RefCell<Vec<(sys::HfTickCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static ANSWER: Cell<u32> = const { Cell::new(0) };
}

fn call(text: String) -> c_int {
    CALLS.with_borrow_mut(|calls| calls.push(text));
    ANSWER.get() as c_int
}

/// # Safety
///
/// `stat` is one, whose texts are C strings.
unsafe fn named(stat: *const HfStat) -> String {
    // SAFETY: the caller's promise.
    let (it, kind, component) = unsafe { (*stat, CStr::from_ptr((*stat).kind), CStr::from_ptr((*stat).component)) };
    let (kind, component) = (kind.to_str().unwrap(), component.to_str().unwrap());
    format!("{kind} {component} {:x} {} +{} type {}", it.resource, it.record, it.offset, it.type_)
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    LOG.with_borrow_mut(|log| log.push(line.to_str().unwrap().to_owned()));
}
unsafe extern "C" fn text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn last_log(_: *mut HfMod) -> *const c_char {
    c"because".as_ptr()
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    UPDATES.with_borrow_mut(|updates| updates.push((callback, user)));
    1
}
unsafe extern "C" fn get_stat(_: *mut HfMod, stat: *const HfStat, out: *mut HfLiveValue) -> c_int {
    let value = |number| HfValue { type_: sys::HF_TYPE_U32, number, u64_: 0 };
    // SAFETY: the crate passes a stat, and room for its value.
    unsafe {
        *out = HfLiveValue { now: value(80.0), base: value(40.0), mod_: std::ptr::null() };
        call(format!("get {}", named(stat)))
    }
}
unsafe extern "C" fn set_stat(_: *mut HfMod, stat: *const HfStat, value: *const HfValue, flags: u32) -> c_int {
    // SAFETY: the crate passes a stat, and a value or null.
    let (stat, value) = unsafe { (named(stat), value.as_ref()) };
    call(format!("set {stat} to {:?} flags {flags}", value.map(|it| (it.type_, it.number))))
}
unsafe extern "C" fn copy_row(
    _: *mut HfMod,
    table: *const c_char,
    row: u64,
    from: u64,
    offset: u32,
    size: u32,
) -> c_int {
    // SAFETY: the crate passes a C string.
    let table = unsafe { CStr::from_ptr(table) }.to_str().unwrap();
    call(format!("copy {table} {row} from {from} +{offset} size {size}"))
}
unsafe extern "C" fn load_package(_: *mut HfMod, package: u64) -> c_int {
    call(format!("load {package:x}"))
}

fn load_with(version: u32, size: usize, init: impl FnOnce(&Mod<Init>) -> Result) {
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    let code = unsafe {
        (*table).version = version;
        (*table).size = size as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(text);
        (*table).mod_folder = Some(text);
        (*table).last_log = Some(last_log);
        (*table).on_game_thread = Some(on_game_thread);
        (*table).get_stat = Some(get_stat);
        (*table).set_stat = Some(set_stat);
        (*table).copy_row = Some(copy_row);
        (*table).load_package = Some(load_package);
        run(table, module, init)
    };
    assert_eq!((code, LOG.take()), (0, vec![]));
}

/// Loads a mod that runs this in a game update, and runs one.
fn in_game_with(version: u32, size: usize, code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    load_with(version, size, |hf| Ok(hf.on_update(move |game, _| code(game))?));
    for (callback, user) in UPDATES.take() {
        // SAFETY: the crate's callback with its own `user`.
        unsafe { callback.unwrap()(std::ptr::null_mut(), 0.1, user) }
    }
    assert_eq!(LOG.take(), [""; 0]);
}

fn in_game(code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    in_game_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), code);
}

fn refused(call: &'static str) -> Error {
    Error::Refused { call, reason: Some("because".to_owned()) }
}

#[test]
fn a_stat_reaches_hellforge_as_its_files_name_it() {
    ANSWER.set(sys::HF_APPLIES_RESPAWN);
    in_game(|game| {
        assert_eq!(game.set_stat(CAPACITY, 60), Ok(Applies::Respawn));
        assert_eq!(game.set_stat(ERGONOMICS, -10.5), Ok(Applies::Respawn));
        assert_eq!(game.set_stat(DAMAGE_TAKEN, 0.5), Ok(Applies::Respawn));
        assert_eq!(game.undo_stat(CAPACITY), Ok(Applies::Respawn));
        let live = game.get_stat(CAPACITY).unwrap();
        assert_eq!((live.now, live.base, live.base_from, live.applies), (80, 40, None, Applies::Respawn));
    });
    let expected = [
        "set EntityDelta 5:136 abc 153 +170592 type 3 to Some((3, 60.0)) flags 0",
        "set EntityDelta 236:960 abc 153 +170612 type 5 to Some((5, -10.5)) flags 0",
        "set StatusMultiplier 2 0 29 +12 type 5 to Some((5, 0.5)) flags 0",
        "set EntityDelta 5:136 abc 153 +170592 type 3 to None flags 0",
        "get EntityDelta 5:136 abc 153 +170592 type 3",
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn a_refused_stat_is_an_error() {
    in_game(|game| {
        assert_eq!(game.set_stat(CAPACITY, 60), Err(refused("set_stat")));
        let error = game.get_stat(CAPACITY).unwrap_err().to_string();
        assert_eq!(error, "HellForge refused get_stat: HellForge knows no such stat, or has not read it yet");
        assert_eq!(game.set_urchin_pulse(UrchinPulse::Own), Err(refused("copy_row")));
    });
}

#[test]
fn the_urchins_pulse_is_the_whole_row_of_another_explosion() {
    ANSWER.set(sys::HF_APPLIES_NOW);
    in_game(|game| {
        for pulse in [UrchinPulse::EpochImpact, UrchinPulse::EpochExpiry, UrchinPulse::Own] {
            assert_eq!(game.set_urchin_pulse(pulse), Ok(Applies::Now));
        }
    });
    let copy = |from| format!("copy ExplosionSettings 369 from {from} +4 size 148");
    assert_eq!(CALLS.take(), [227, 407, 0].map(copy));
}

#[test]
fn a_package_loads_from_any_context() {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), |hf| {
        assert_eq!(hf.load_package(package::PELICAN_GUNSHIP), Err(refused("load_package")));
        ANSWER.set(sys::HF_PACKAGE_LOADING);
        assert_eq!(hf.load_package(package::PELICAN_GUNSHIP), Ok(PackageState::Loading));
        ANSWER.set(sys::HF_PACKAGE_RESIDENT);
        assert_eq!(hf.load_package(PackageId(0xf)), Ok(PackageState::Loaded));
        Ok(())
    });
    assert_eq!(CALLS.take(), ["load 131fe264b7380717", "load 131fe264b7380717", "load f"]);
}

#[test]
fn a_package_is_known_by_its_name() {
    // From HellForge's list of packages.
    const RIG: PackageId = PackageId::named("packages/generated/loadout/oil_rig");
    assert_eq!(RIG, PackageId(0x0DFF_5200_594E_867F));
}

#[test]
fn an_older_hellforge_has_no_live_stats() {
    in_game_with(8, offset_of!(HfApi, set_stat), |game| {
        let old = |call| Error::Unsupported { call, needs: 9, has: 8 };
        assert_eq!(game.set_stat(CAPACITY, 60), Err(old("set_stat")));
        assert_eq!(game.undo_stat(CAPACITY), Err(old("set_stat")));
        assert_eq!(game.set_urchin_pulse(UrchinPulse::Own), Err(old("copy_row")));
    });
    assert_eq!(CALLS.take(), [""; 0]);
}
