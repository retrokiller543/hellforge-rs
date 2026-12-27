//! What the init function and the game thread can call, against a stand-in for the loader's table.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};
use std::panic::catch_unwind;
use std::thread;

use hellforge::event::GameState;
use hellforge::fields::{Applies, DamageInfo, Field, ProjectileWeapon, WeaponMagazine};
use hellforge::id::{DamageId, EntityId, NetworkId, ResourceId};
use hellforge::sys::{self, HfApi, HfField, HfLiveValue, HfMod, HfSession, HfValue};
use hellforge::{__private::run, Error, Game, GameQueue, Init, Mod, Result, Session, api_fn};

/// A call the crate made: the function, the ids, the field's (component, layout, offset, size, type), the value's
/// (type, number, u64) and the flags.
#[derive(Debug, Clone, PartialEq)]
struct Call {
    function: &'static str,
    ids: Vec<u64>,
    field: (String, u32, u16, u16, u32),
    line: u32,
    value: Option<(u32, f64, u64)>,
    flags: u32,
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CALLS: RefCell<Vec<Call>> = const { RefCell::new(Vec::new()) };
    static UPDATES: RefCell<Vec<(sys::HfTickCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static REFUSES: Cell<bool> = const { Cell::new(false) };
    static ROLE: Cell<u32> = const { Cell::new(0) };
}

/// Keeps the call, and returns whether it is refused.
fn call(function: &'static str, ids: &[u64], field: *const HfField, value: *const HfValue, flags: u32) -> bool {
    // SAFETY: the crate passes a field, whose component is a C string, and a value or null.
    let (field, component, value) =
        unsafe { (*field, CStr::from_ptr((*field).component).to_str().unwrap().to_owned(), value.as_ref()) };
    let call = Call {
        function,
        ids: ids.to_vec(),
        field: (component, field.layout, field.offset, field.size, field.type_),
        line: field.line,
        value: value.map(|v| (v.type_, v.number, v.u64_)),
        flags,
    };
    CALLS.with_borrow_mut(|calls| calls.push(call));
    REFUSES.get()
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
    c"set_field: because \xFF".as_ptr()
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    UPDATES.with_borrow_mut(|updates| updates.push((callback, user)));
    1
}
unsafe extern "C" fn set_field(_: *mut HfMod, id: u64, field: *const HfField, value: *const HfValue) -> c_int {
    call("set_field", &[id], field, value, 0).into()
}
unsafe extern "C" fn copy_field(_: *mut HfMod, to: u64, from: u64, field: *const HfField) -> c_int {
    call("copy_field", &[to, from], field, std::ptr::null(), 0).into()
}
unsafe extern "C" fn set_live(
    _: *mut HfMod,
    id: u64,
    field: *const HfField,
    value: *const HfValue,
    flags: u32,
) -> c_int {
    if call("set_live", &[id], field, value, flags) { 0 } else { sys::HF_APPLIES_RESPAWN as c_int }
}
unsafe extern "C" fn get_live(_: *mut HfMod, id: u64, field: *const HfField, out: *mut HfLiveValue) -> c_int {
    if call("get_live", &[id], field, std::ptr::null(), 0) {
        return 0;
    }
    // SAFETY: the crate passes both.
    unsafe {
        let value = |number| HfValue { type_: (*field).type_, number, u64_: 0 };
        *out = HfLiveValue { now: value(-60.0), base: value(45.0), mod_: c"other.mod".as_ptr() };
    }
    sys::HF_APPLIES_NOW as c_int
}
unsafe extern "C" fn game_state(_: *mut HfMod) -> u32 {
    sys::HF_STATE_SHIP
}
unsafe extern "C" fn session(_: *mut HfMod, out: *mut HfSession) {
    let mut host = [0; 64];
    host[..2].copy_from_slice(&[b'J' as c_char, b'o' as c_char]);
    // SAFETY: the crate passes room for one.
    unsafe { *out = HfSession { role: ROLE.get(), version: 1, host } };
}
unsafe extern "C" fn is_authority(_: *mut HfMod, entity: u32) -> c_int {
    entity as c_int - 1
}
unsafe extern "C" fn entity_of_network(_: *mut HfMod, network: u32) -> u32 {
    if network == 4 { 40 } else { u32::MAX }
}

fn load_with(version: u32, size: usize, init: impl FnOnce(&Mod<Init>) -> Result) -> c_int {
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    unsafe {
        (*table).version = version;
        (*table).size = size as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(text);
        (*table).mod_folder = Some(text);
        (*table).last_log = Some(last_log);
        (*table).on_game_thread = Some(on_game_thread);
        (*table).set_field = Some(set_field);
        (*table).copy_field = Some(copy_field);
        (*table).set_live = Some(set_live);
        (*table).get_live = Some(get_live);
        (*table).game_state = Some(game_state);
        (*table).session = Some(session);
        (*table).is_authority = Some(is_authority);
        (*table).entity_of_network = Some(entity_of_network);
        run(table, module, init)
    }
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    assert_eq!(load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init), 0, "{:?}", LOG.take());
}

fn update() {
    for (callback, user) in UPDATES.with_borrow(Clone::clone) {
        // SAFETY: the crate's callback with its own `user`.
        unsafe { callback.unwrap()(std::ptr::null_mut(), 0.1, user) }
    }
}

/// Loads a mod that runs this in a game update, and runs one.
fn in_game(code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    load(|hf| Ok(hf.on_update(move |game, _| code(game))?));
    update();
    UPDATES.take();
    assert_eq!(LOG.take(), [""; 0]);
}

const GUN: ResourceId = ResourceId::new(sys::HF_ENTITY_AR23_LIBERATOR);

#[test]
fn a_field_reaches_hellforge_as_its_mapping_has_it() {
    let mut lines = 0;
    load(|hf| {
        lines = line!();
        hf.set(GUN, WeaponMagazine::CAPACITY, 60)?;
        hf.set(GUN, ProjectileWeapon::FIRE_RATE.at(1), 700.5)?;
        hf.set(GUN, ProjectileWeapon::MUZZLE_FLASH, u64::MAX)?;
        hf.set(DamageId(7), DamageInfo::STANDARD_DAMAGE, -1)?;
        hf.copy(GUN, ResourceId::new(5), ProjectileWeapon::FIRE_RATE)?;
        Ok(())
    });
    let expect = |function, ids: &[u64], component: &str, (offset, size, type_), line, value| Call {
        function,
        ids: ids.to_vec(),
        field: (component.to_owned(), 25480438, offset as u16, size, type_),
        line: lines + line,
        value,
        flags: 0,
    };
    let (gun, weapon) = (&[GUN.get()][..], "ProjectileWeaponComponentData");
    let capacity = offset_of!(sys::HfWeaponMagazine, capacity);
    let flash = offset_of!(sys::HfProjectileWeapon, muzzle_flash);
    let expected = [
        expect("set_field", gun, "WeaponMagazineComponentData", (capacity, 4, 3), 1, Some((3, 60.0, 0))),
        expect("set_field", gun, weapon, (4 + 4, 4, 5), 2, Some((5, 700.5, 0))),
        expect("set_field", gun, weapon, (flash, 8, 6), 3, Some((6, 0.0, u64::MAX))),
        expect("set_field", &[7], "DamageInfo", (4, 4, 4), 4, Some((4, -1.0, 0))),
        expect("copy_field", &[GUN.get(), 5], weapon, (4, 12, 5), 5, None),
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn a_group_is_copied_field_by_field() {
    let mut line = 0;
    load(|hf| {
        line = line!() + 1;
        hf.copy_all(GUN, ResourceId::new(5), ProjectileWeapon::CASINGS)?;
        Ok(())
    });
    let calls = CALLS.take();
    assert!(calls.iter().all(|call| call.function == "copy_field" && call.ids == [GUN.get(), 5] && call.line == line));
    let fields: Vec<_> = calls.iter().map(|call| (usize::from(call.field.2), call.field.3, call.field.4)).collect();
    let expected = [
        (offset_of!(sys::HfProjectileWeapon, casing_effect), 8, sys::HF_TYPE_U64),
        (offset_of!(sys::HfProjectileWeapon, casing_impact_type), 4, sys::HF_TYPE_U32),
        (offset_of!(sys::HfProjectileWeapon, casing_audio_event), 4, sys::HF_TYPE_U32),
        (offset_of!(sys::HfProjectileWeapon, casing_playbacks), 4, sys::HF_TYPE_U32),
    ];
    assert_eq!(fields, expected);
}

#[test]
fn a_refusal_is_an_error_with_hellforges_reason() {
    REFUSES.set(true);
    let code = load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), |hf| {
        let refused = Error::Refused { call: "copy_field", reason: Some("set_field: because \u{FFFD}".to_owned()) };
        assert_eq!(hf.copy(GUN, GUN, WeaponMagazine::CAPACITY), Err(refused));
        let _ = hf.copy_all(GUN, GUN, ProjectileWeapon::CASINGS);
        assert_eq!(CALLS.take().len(), 2, "a group stops at the first refusal");
        hf.set(GUN, WeaponMagazine::CAPACITY, 60)?;
        Ok(())
    });
    assert_eq!(code, 1);
    assert_eq!(LOG.take(), ["not loaded: HellForge refused set_field: because \u{FFFD}"]);
}

#[test]
fn an_older_hellforge_is_an_error_that_names_the_call() {
    load_with(5, offset_of!(HfApi, register_entity), |hf| {
        let old = |call, needs| Error::Unsupported { call, needs, has: 5 };
        assert_eq!(hf.set(GUN, WeaponMagazine::CAPACITY, 60), Err(old("set_field", 6)));
        assert_eq!(hf.game_state(), Err(old("game_state", 7)));
        assert_eq!(hf.session(), Err(old("session", 6)));
        assert_eq!(hf.game_queue().unwrap_err(), old("game_queue", 6));
        Ok(())
    });
    assert_eq!(CALLS.take(), []);
}

#[test]
fn live_fields_are_read_changed_and_undone() {
    in_game(|game| {
        let live = game.get(DamageId(7), DamageInfo::STANDARD_DAMAGE).unwrap();
        assert_eq!((live.now, live.base, live.applies), (-60, 45, Applies::Now));
        assert_eq!(live.base_from.as_deref(), Some("other.mod"));

        assert_eq!(game.set(GUN, WeaponMagazine::CAPACITY, 60), Ok(Applies::Respawn));
        assert_eq!(game.shared().set(GUN, WeaponMagazine::CAPACITY, 60), Ok(Applies::Respawn));
        assert_eq!(game.undo(GUN, WeaponMagazine::CAPACITY), Ok(Applies::Respawn));
    });
    let calls: Vec<_> = CALLS.take().into_iter().map(|c| (c.function, c.value.is_some(), c.flags)).collect();
    let expected = [("get_live", false, 0), ("set_live", true, 0), ("set_live", true, 1), ("set_live", false, 0)];
    assert_eq!(calls, expected);

    REFUSES.set(true);
    in_game(|game| {
        let refused = |call, reason: Option<&str>| Error::Refused { call, reason: reason.map(str::to_owned) };
        let not_found = Some("there is no such record, or its data is not loaded");
        let reason = Some("set_field: because \u{FFFD}");
        assert_eq!(game.get(GUN, WeaponMagazine::CAPACITY), Err(refused("get_live", not_found)));
        assert_eq!(game.shared().set(GUN, WeaponMagazine::CAPACITY, 1), Err(refused("set_live", reason)));
    });
}

#[test]
fn a_field_has_no_element_past_its_end() {
    const LAST: Field<ProjectileWeapon, f32> = ProjectileWeapon::FIRE_RATE.at(2);
    assert_eq!(format!("{LAST:?}"), "ProjectileWeaponComponentData+0xc");
    assert!(catch_unwind(|| ProjectileWeapon::FIRE_RATE.at(3)).is_err());
}

#[test]
fn the_session_and_the_entities_are_known() {
    in_game(|game| {
        assert_eq!(game.game_state(), Ok(GameState::Ship));
        let roles = [Session::Solo, Session::Host, Session::Joined { host: "Jo".to_owned() }, Session::Other(3)];
        for (role, expected) in roles.into_iter().enumerate() {
            ROLE.set(role as u32);
            assert_eq!(game.session(), Ok(expected));
        }
        let authority = [0, 1, 2].map(|entity| game.entity(EntityId(entity)).is_authority().unwrap());
        assert_eq!(authority, [None, Some(false), Some(true)]);
        assert_eq!(game.entity_of_network(NetworkId(4)), Ok(Some(EntityId(40))));
        assert_eq!(game.entity_of_network(NetworkId(5)), Ok(None));
    });
}

#[test]
fn queued_tasks_run_in_order_in_the_next_update() {
    let mut queue = None::<GameQueue>;
    load(|hf| {
        queue = Some(hf.game_queue()?);
        Ok(())
    });
    let queue = queue.unwrap();
    let other = queue.clone();
    thread::spawn(move || {
        let again = other.clone();
        other.run(|game| game.log("first"));
        other.run(|_| panic!("oh no"));
        other.run(move |game| {
            game.log("third");
            again.run(|game| game.log("next update"));
        });
    })
    .join()
    .unwrap();
    assert_eq!(LOG.take(), [""; 0]);
    update();
    assert_eq!(LOG.take(), ["first", "a game_queue task panicked: oh no", "third"]);
    update();
    assert_eq!(LOG.take(), ["next update"]);
    update();
    assert_eq!(LOG.take(), [""; 0]);
}

#[test]
fn a_function_without_a_safe_api_can_be_called() {
    load(|hf| {
        let is_authority = api_fn!(hf, is_authority).unwrap();
        // SAFETY: the stand-in takes anything.
        assert_eq!(unsafe { is_authority(hf.raw().as_ptr(), 3) }, 2);
        assert!(api_fn!(hf, hook_ex).is_none(), "the stand-in's table has none");
        // SAFETY: every table starts with its version.
        assert_eq!(unsafe { (*hf.api().as_ptr()).version }, sys::HF_MOD_SDK_VERSION);
        Ok(())
    });
    load_with(5, offset_of!(HfApi, is_authority), |hf| {
        assert!(api_fn!(hf, is_authority).is_none());
        Ok(())
    });
}

#[test]
fn a_raw_callback_gets_the_mod_as_it_runs() {
    /// # Safety
    ///
    /// `user` points to a `Mod<Game>`.
    unsafe extern "C" fn callback(raw: *mut HfMod, _: f32, user: *mut c_void) {
        // SAFETY: the caller's promise.
        let game = unsafe { &*user.cast::<Mod<Game>>() };
        assert_eq!(game.raw().as_ptr(), raw);
        assert_eq!(game.entity(EntityId(2)).is_authority(), Ok(Some(true)));
    }
    load(|hf| {
        // SAFETY: only the callback uses it, on what stands in for the game's thread.
        let game: Mod<Game> = unsafe { hf.assume_context() };
        let user = Box::into_raw(Box::new(game)).cast();
        // SAFETY: the stand-in keeps the callback with its `user`, which is never freed.
        let taken = unsafe { api_fn!(hf, on_game_thread).unwrap()(hf.raw().as_ptr(), Some(callback), user) };
        assert_eq!(taken, 1);
        for (callback, user) in UPDATES.take() {
            // SAFETY: the callback with its own `user`.
            unsafe { callback.unwrap()(hf.raw().as_ptr(), 0.1, user) }
        }
        Ok(())
    });
}
