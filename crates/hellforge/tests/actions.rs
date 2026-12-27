//! What a mod has the game do, against a stand-in for the loader's table that writes down what it gets.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};
use std::num::NonZeroU32;

use hellforge::helldiver::{Limb, Passives};
use hellforge::id::{EntityId, PassiveId};
use hellforge::sys::{self, HfApi, HfMod};
use hellforge::vanilla::{passive, status};
use hellforge::{__private::run, Error, Game, Init, Mod, Result};

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static UPDATES: RefCell<Vec<(sys::HfTickCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static ANSWER: Cell<u32> = const { Cell::new(sys::HF_ACT_DONE) };
}

fn call(text: String) -> c_int {
    CALLS.with_borrow_mut(|calls| calls.push(text));
    ANSWER.get() as c_int
}

/// # Safety
///
/// `at` has three.
unsafe fn three(at: *const f32) -> [f32; 3] {
    // SAFETY: the caller's promise.
    unsafe { at.cast::<[f32; 3]>().read() }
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
    c"heal: no Helldiver".as_ptr()
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    UPDATES.with_borrow_mut(|updates| updates.push((callback, user)));
    1
}
unsafe extern "C" fn heal(_: *mut HfMod, amount: f32) -> c_int {
    call(format!("heal {amount}"))
}
unsafe extern "C" fn heal_limb(_: *mut HfMod, limb: u32) -> c_int {
    call(format!("heal_limb {limb}"))
}
unsafe extern "C" fn injure(_: *mut HfMod, limb: u32, damage: i32) -> c_int {
    call(format!("injure {limb} {damage}"))
}
unsafe extern "C" fn limb_state(_: *mut HfMod, entity: u32, limb: u32, out: *mut sys::HfLimbState) -> c_int {
    if entity != 7 {
        return 0;
    }
    // SAFETY: the crate passes room for one.
    unsafe { *out = sys::HfLimbState { health: -3, max_health: 45, injured: limb } };
    1
}
unsafe extern "C" fn apply_status(_: *mut HfMod, entity: u32, status: u32, buildup: f32) -> c_int {
    call(format!("apply_status {entity} {status} {buildup}"))
}
unsafe extern "C" fn add_velocity(_: *mut HfMod, delta: *const f32) -> c_int {
    // SAFETY: the crate passes three.
    call(format!("add_velocity {:?}", unsafe { three(delta) }))
}
unsafe extern "C" fn resupply_from_pack(_: *mut HfMod) -> c_int {
    call("resupply_from_pack".to_owned())
}
unsafe extern "C" fn set_passives(_: *mut HfMod, armor: u32, second: u32) -> c_int {
    call(format!("set_passives {armor:x} {second:x}"))
}
unsafe extern "C" fn get_passives(_: *mut HfMod, out: *mut sys::HfPassives) -> c_int {
    let mut status = [0; 160];
    status[..4].copy_from_slice(&[b'h' as c_char, b'e' as c_char, b'l' as c_char, b'd' as c_char]);
    // SAFETY: the crate passes room for one.
    unsafe {
        *out = sys::HfPassives {
            armor: 12,
            second: 0,
            kit_armor: 1,
            kit_second: 0,
            want_armor: 12,
            want_second: sys::HF_PASSIVE_KIT,
            players: 1,
            held: 1,
            status,
        }
    };
    ANSWER.get() as c_int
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
        (*table).heal = Some(heal);
        (*table).heal_limb = Some(heal_limb);
        (*table).injure = Some(injure);
        (*table).limb_state = Some(limb_state);
        (*table).apply_status = Some(apply_status);
        (*table).add_velocity = Some(add_velocity);
        (*table).resupply_from_pack = Some(resupply_from_pack);
        (*table).set_passives = Some(set_passives);
        (*table).get_passives = Some(get_passives);
        run(table, module, init)
    };
    assert_eq!((code, LOG.take()), (0, vec![]));
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init);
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

fn refused(call: &'static str, reason: &str) -> Error {
    Error::Refused { call, reason: Some(reason.to_owned()) }
}

#[test]
fn a_mod_acts_on_the_helldiver() {
    in_game(|game| {
        let helldiver = game.helldiver();
        assert_eq!(helldiver.heal(12.5), Ok(()));
        assert_eq!(helldiver.limb(Limb::RightLeg).heal(), Ok(()));
        assert_eq!(helldiver.limb(Limb::Head).injure(NonZeroU32::MIN), Ok(()));
        assert_eq!(helldiver.limb(Limb::Chest).injure(NonZeroU32::MAX), Ok(()));
        ANSWER.set(sys::HF_ACT_REQUESTED);
        assert_eq!(helldiver.push([1.0, 2.0, 3.0]), Ok(()));
        assert_eq!(helldiver.resupply_from_pack(), Ok(()));
        assert_eq!(game.entity(EntityId(9)).apply_status(status::FIRE, 100.0), Ok(()));
    });
    let expected = [
        "heal 12.5",
        "heal_limb 5",
        "injure 0 1",
        "injure 1 2147483647",
        "add_velocity [1.0, 2.0, 3.0]",
        "resupply_from_pack",
        "apply_status 9 5 100",
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn a_refused_action_says_why() {
    ANSWER.set(0);
    in_game(|game| {
        assert_eq!(game.helldiver().heal(1.0), Err(refused("heal", "no Helldiver")));
    });
}

#[test]
fn an_older_hellforge_has_no_actions() {
    in_game_with(10, offset_of!(HfApi, heal), |game| {
        let old = Err(Error::Unsupported { call: "heal", needs: 11, has: 10 });
        assert_eq!(game.helldiver().heal(1.0), old);
    });
    assert_eq!(CALLS.take(), [""; 0]);
}

#[test]
fn a_limb_is_known_of_a_helldiver_only() {
    in_game(|game| {
        let limb = game.entity(EntityId(7)).limb_state(Limb::Chest).unwrap().unwrap();
        assert_eq!((limb.health, limb.max_health, limb.injured), (-3, 45, true));
        assert!(!game.entity(EntityId(7)).limb_state(Limb::Head).unwrap().unwrap().injured);
        assert_eq!(game.entity(EntityId(8)).limb_state(Limb::Head), Ok(None));
    });
}

#[test]
fn passives_are_the_armors_own_where_none_is_set() {
    load(|hf| {
        hf.set_passives(Passives { armor: Some(passive::PEAK_PHYSIQUE), ..Passives::WORN })?;
        hf.set_passives(Passives::WORN)?;
        let state = hf.passives()?;
        assert_eq!(state.set, Passives { armor: Some(passive::PEAK_PHYSIQUE), second: None });
        assert_eq!(state.status, "held");
        let now = state.now.unwrap();
        let ids = [now.armor, now.second, now.worn_armor, now.worn_second];
        assert_eq!(ids, [12, 0, 1, 0].map(PassiveId));
        assert_eq!(now.players, 1);

        ANSWER.set(0);
        assert_eq!(hf.passives()?.now, None);
        let refused = refused("set_passives", "heal: no Helldiver");
        assert_eq!(hf.set_passives(Passives::WORN), Err(refused));
        Ok(())
    });
    assert_eq!(
        CALLS.take(),
        ["set_passives c ffffffff", "set_passives ffffffff ffffffff", "set_passives ffffffff ffffffff"]
    );
}
