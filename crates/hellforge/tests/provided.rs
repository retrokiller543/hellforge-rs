//! What a mod uses of another, against a stand-in for the loader's table with the names that other mods added.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};
use std::ptr::null;

use hellforge::content::*;
use hellforge::id::*;
use hellforge::provided::{NeedsReason, OtherMod, Provided};
use hellforge::sys::{self, HfApi, HfField, HfMod, HfModInfo, HfValue};
use hellforge::{__private::run, Error, Game, Init, Mod, Result, define};

const CORE: OtherMod = OtherMod::new("me.arsenal", "Arsenal");
const ROUND: Provided<ProjectileId> = CORE.provides("round");
const TURRET: Provided<SentryId> = CORE.provides("Turret");
const RIFLE: Provided<ItemId> = CORE.provides("me/arsenal/rifle");
const LOST: Provided<DamageId> = CORE.provides("lost");

/// A mod of the session: its id, what makes it one, and whether it loaded.
type Other = (&'static CStr, u32, bool);
const LOADED: &[Other] = &[(c"me.sentry", sys::HF_MOD_CODE, true), (c"me.arsenal", sys::HF_MOD_CODE, true)];

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static STATUS: RefCell<String> = const { RefCell::new(String::new()) };
    static MODS: Cell<&'static [Other]> = const { Cell::new(LOADED) };
}

/// # Safety
///
/// `at` is a C string.
unsafe fn text(at: *const c_char) -> String {
    // SAFETY: the caller's promise.
    unsafe { CStr::from_ptr(at) }.to_str().unwrap().to_owned()
}
unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    LOG.with_borrow_mut(|log| log.push(unsafe { text(arguments.next_arg::<*const c_char>()) }));
}
unsafe extern "C" fn mod_id(_: *mut HfMod) -> *const c_char {
    c"me.sentry".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn on(_: *mut HfMod, _: sys::HfEvent, _: sys::HfEventCallback, _: *mut c_void) -> c_int {
    0
}
unsafe extern "C" fn mods(_: *mut HfMod, index: u32, out: *mut HfModInfo) -> c_int {
    let Some(&(id, kind, loaded)) = MODS.get().get(index as usize) else { return 0 };
    // SAFETY: the crate passes room for one.
    unsafe {
        let size = (*out).size;
        *out = HfModInfo { size, kind, id: id.as_ptr(), folder: null(), name: null(), loaded: loaded.into() };
    }
    1
}
unsafe extern "C" fn find(kind: u32, name: *const c_char) -> u64 {
    // SAFETY: the crate passes a C string.
    match (kind, unsafe { text(name) }.as_str()) {
        (sys::HF_KIND_PROJECTILE, "me.arsenal:round") => 351,
        (sys::HF_KIND_ENTITY, "me.arsenal:Turret") => 77,
        (sys::HF_KIND_ITEM, "me/arsenal/rifle") => 0xabc,
        _ => 0,
    }
}
unsafe extern "C" fn set_status(_: *mut HfMod, status: *const c_char) {
    // SAFETY: the crate passes a C string.
    STATUS.set(unsafe { text(status) });
}
unsafe extern "C" fn add_weapon(_: *mut HfMod, weapon: *const sys::HfWeapon) -> u32 {
    // SAFETY: the crate passes one.
    let weapon = unsafe { &*weapon };
    CALLS.with_borrow_mut(|calls| calls.push(format!("weapon of {:x} fires {}", weapon.base, weapon.projectile)));
    1
}
unsafe extern "C" fn set_field(_: *mut HfMod, _: u64, _: *const HfField, value: *const HfValue) -> c_int {
    // SAFETY: the crate passes one.
    let value = unsafe { (*value).number };
    CALLS.with_borrow_mut(|calls| calls.push(format!("set {value}")));
    0
}

/// Loads the mod in a session with these others: what its init returned to the loader.
fn load_with(version: u32, size: usize, others: &'static [Other], init: impl FnOnce(&Mod<Init>) -> Result) -> c_int {
    MODS.set(others);
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    unsafe {
        (*table).version = version;
        (*table).size = size as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(mod_id);
        (*table).mod_folder = Some(mod_id);
        (*table).on = Some(on);
        (*table).mods = Some(mods);
        (*table).find = Some(find);
        (*table).set_status = Some(set_status);
        (*table).add_weapon = Some(add_weapon);
        (*table).set_field = Some(set_field);
        run(table, module, init)
    }
}

fn load(others: &'static [Other], init: impl FnOnce(&Mod<Init>) -> Result) -> c_int {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), others, init)
}

struct Rifle;
impl WeaponDef for Rifle {
    type Kind = kind::Any;
    const BASE: ItemId = ItemId(0xa);
    const UNIT: Resource<Unit> = Resource::new("me/sentry/rifle");
    const PROJECTILE: Option<Use<ProjectileId>> = Some(provided(ROUND));
}

define! {
    Defined: Weapon(ItemId(0xb)) {
        unit: Resource::new("me/sentry/defined"),
        projectile: provided(ROUND),
        set: [ProjectileWeapon::PROJECTILE => provided(ROUND)],
    }
}

#[test]
fn definitions_and_builders_use_what_another_mod_added() {
    let code = load(LOADED, |hf| {
        hf.needs(CORE)?;
        hf.add(&Rifle)?;
        hf.add(&Defined)?;
        hf.add(&WeaponBuilder::new(ItemId(0xc), Resource::new("me/sentry/built")).projectile(ROUND))?;
        Ok(())
    });
    assert_eq!((code, LOG.take(), STATUS.take()), (0, vec![], String::new()));
    let expected = ["weapon of a fires 351", "weapon of b fires 351", "set 351", "weapon of c fires 351"];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn an_id_has_the_type_it_is_provided_with() {
    load(LOADED, |hf| {
        assert_eq!(hf.provided(ROUND)?, ProjectileId(351));
        assert_eq!(hf.provided(TURRET)?, SentryId::new(77));
        assert_eq!(hf.provided(TURRET.entity())?, ResourceId::new(77));
        assert_eq!(hf.provided(RIFLE)?, ItemId(0xabc));
        Ok(())
    });
    assert_eq!(LOG.take(), [""; 0]);
}

#[test]
fn ids_made_of_names_are_those_that_hellforge_logs() {
    // As in tests/loader/expected/tiger-stripe.log.
    const TIGER: OtherMod = OtherMod::new("retrokiller543.tiger-stripe", "Tiger Stripe");
    load(&[(c"retrokiller543.tiger-stripe", sys::HF_MOD_CODE, true)], |hf| {
        // SAFETY: the stand-in has no threads or updates. After init, the order of the ids does not matter.
        let game: Mod<Game> = unsafe { hf.assume_context() };
        assert_eq!(game.provided(TIGER.provides("Tiger")), Ok(PaintId(0xcfdb_f94b)));
        assert_eq!(game.provided(TIGER.provides("TigerPelican")), Ok(SkinId(0xd79c_25af)));
        assert_eq!(game.provided(TIGER.provides("retrokiller543.tiger-stripe:Tiger")), Ok(AttachmentId(0xcfdb_f94b)));
        Ok(())
    });
    load(&[], |hf| {
        let missing = Error::Needs { other: TIGER, reason: NeedsReason::NotThere };
        assert_eq!(hf.provided(TIGER.provides::<PaintId>("Tiger")), Err(missing));
        Ok(())
    });
}

#[test]
fn what_the_other_mod_lacks_is_named() {
    let code = load(LOADED, |hf| {
        assert_eq!(hf.provided(LOST), Err(Error::NotProvided { other: CORE, what: "damage type", name: "lost" }));
        hf.provided(LOST)?;
        Ok(())
    });
    assert_eq!(code, 1);
    let line = "not loaded: Arsenal (me.arsenal) has no damage type named \"lost\": do the versions of the two mods fit \
                together?";
    assert_eq!(LOG.take(), [line]);
}

/// The reason, the error in the log and the line for the player.
fn refused(other: OtherMod, others: &'static [Other]) -> (NeedsReason, String, String) {
    let mut why = None;
    let code = load(others, |hf| {
        let Err(Error::Needs { other: named, reason }) = hf.needs(other) else { panic!("it is there") };
        assert_eq!(named, other);
        why = Some(reason);
        // What is used without `needs` says the same.
        assert_eq!(hf.provided(other.provides::<DamageId>("lost")), Err(Error::Needs { other, reason }));
        Ok(hf.needs(other)?)
    });
    assert_eq!(code, 1);
    (why.unwrap(), LOG.take().pop().unwrap(), STATUS.take())
}

#[test]
fn a_mod_that_is_not_there_is_named_to_the_player() {
    let (reason, line, status) = refused(CORE, &[(c"me.sentry", sys::HF_MOD_CODE, true)]);
    assert_eq!(reason, NeedsReason::NotThere);
    assert_eq!(line, "not loaded: this mod needs Arsenal (me.arsenal), which is not switched on");
    assert_eq!(status, "Switch on Arsenal, which this mod needs");
}

#[test]
fn a_mod_that_failed_is_not_there() {
    let (reason, line, status) = refused(CORE, &[(c"me.arsenal", sys::HF_MOD_CODE, false)]);
    assert_eq!(reason, NeedsReason::NotLoaded);
    assert_eq!(line, format!("not loaded: {status}"));
    assert_eq!(status, "this mod needs Arsenal (me.arsenal), which did not load");
}

#[test]
fn the_other_mods_id_comes_first() {
    const LATER: OtherMod = OtherMod::new("me.zoo", "Zoo");
    // HellForge says of a live mod that it has loaded before it is set up.
    for others in [&[(c"me.zoo", sys::HF_MOD_CODE, false)], &[(c"me.zoo", sys::HF_MOD_CODE, true)]] {
        let (reason, line, status) = refused(LATER, others);
        assert_eq!(reason, NeedsReason::SetUpLater);
        assert_eq!(line, format!("not loaded: {status}"));
        assert!(status.ends_with("which HellForge sets up later, because its id comes after this mod's"), "{status}");
    }
}

#[test]
fn the_order_does_not_matter_once_the_mods_are_set_up() {
    const LATER: OtherMod = OtherMod::new("me.zoo", "Zoo");
    load(&[(c"me.zoo", sys::HF_MOD_CODE, true)], |hf| {
        // SAFETY: the stand-in has no threads or updates.
        let game: Mod<Game> = unsafe { hf.assume_context() };
        let missing = Error::NotProvided { other: LATER, what: "arc", name: "bolt" };
        assert_eq!(game.provided(LATER.provides::<ArcId>("bolt")), Err(missing));
        Ok(())
    });
}

#[test]
fn an_older_hellforge_finds_content_but_does_not_list_mods() {
    load_with(6, offset_of!(HfApi, mods), LOADED, |hf| {
        assert_eq!(hf.needs(CORE), Err(Error::Unsupported { call: "mods", needs: 10, has: 6 }));
        assert_eq!(hf.provided(ROUND), Ok(ProjectileId(351)));
        assert_eq!(hf.provided(LOST), Err(Error::NotProvided { other: CORE, what: "damage type", name: "lost" }));
        Ok(())
    });
}
