//! `#[on(...)]` listeners, those of this file and of a library, against a stand-in for the loader's table.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{self, MaybeUninit};
use std::ptr;

use hellforge::sys::{self, HfApi, HfEvent, HfEventInfo, HfMod};
use hellforge::{__private::run, Init, InitCell, Mod, Result};
use listener_library as _;

/// In neither alphabetical order nor that of their events.
mod second {
    use hellforge::event::{DamagePre, Kill, MissionStart};
    use hellforge::{Game, Mod, Result, on};

    #[on(mission_start)]
    fn fails(_: &Mod<Game>, _: &MissionStart) -> Result {
        Err("no such weapon".into())
    }

    #[on(kill)]
    fn panics(_: &Mod<Game>, _: &Kill) {
        panic!("oh no");
    }

    #[on(damage_pre, priority = 2 + 3)]
    fn doubles(_: &Mod<Game>, damage: &mut DamagePre) {
        damage.set_amount(damage.amount * 2);
    }

    #[on(damage_pre, priority = 0)]
    fn runs_after(_: &Mod<Game>, _: &mut DamagePre) {}

    #[on(kill)]
    #[cfg(any())]
    fn compiled_out(_: &Mod<Game>, _: &Kill) {}
}

mod first {
    use hellforge::{Game, Loader, Mod, on};

    #[on(update)]
    fn update(hf: &Mod<Game>, dt: f32) {
        hf.log(dt);
    }

    #[on(entities_ready)]
    fn ready(hf: &Mod<Loader>) {
        hf.log("ready");
    }

    #[on(entities_ready)]
    fn ready_in_the_game(hf: &Mod<Game>) {
        hf.log("ready in the game");
    }
}

/// Content that the stand-in refuses.
mod refused {
    use hellforge::define;
    use hellforge::vanilla::projectile;

    define! {
        #[register(optional)]
        Round: Projectile(projectile::LAS58_TALON) {}
    }
}

#[derive(Clone, Copy)]
enum Callback {
    Load(sys::HfEventCallback),
    Game(u32, i32, sys::HfListener),
    Update(sys::HfTickCallback),
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CALLBACKS: RefCell<Vec<(Callback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static REFUSED_KIND: Cell<u32> = const { Cell::new(0) };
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
fn keep(callback: Callback, user: *mut c_void) {
    CALLBACKS.with_borrow_mut(|callbacks| callbacks.push((callback, user)));
}
unsafe extern "C" fn on(_: *mut HfMod, _: HfEvent, callback: sys::HfEventCallback, user: *mut c_void) -> c_int {
    // Without a `user` it is the crate's own, for its log queue.
    if !user.is_null() {
        keep(Callback::Load(callback), user);
    }
    0
}
unsafe extern "C" fn subscribe(
    _: *mut HfMod,
    kind: u32,
    listener: sys::HfListener,
    user: *mut c_void,
    priority: i32,
) -> c_int {
    if kind == REFUSED_KIND.get() {
        return 0;
    }
    keep(Callback::Game(kind, priority, listener), user);
    1
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    keep(Callback::Update(callback), user);
    1
}

/// Loads the mod: what its init returned to the loader. The table lasts, as the loader's does.
fn load(init: impl FnOnce(&Mod<Init>) -> Result) -> c_int {
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    unsafe {
        (*table).version = sys::HF_MOD_SDK_VERSION;
        (*table).size = size_of::<HfApi>() as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(text);
        (*table).mod_folder = Some(text);
        (*table).on = Some(on);
        (*table).subscribe = Some(subscribe);
        (*table).on_game_thread = Some(on_game_thread);
        run(table, module, init)
    }
}

/// The log, without the content that is refused at every load.
fn events() -> Vec<String> {
    let mut log = LOG.take();
    log.retain(|line| !line.contains(") was not added: "));
    log
}

fn callbacks() -> Vec<(Callback, *mut c_void)> {
    CALLBACKS.with_borrow(Clone::clone)
}

/// Raises an event of the kind, whose struct is `R`, as the loader does.
fn raise<R>(kind: u32, event: &mut R) {
    let info = (&raw mut *event).cast::<HfEventInfo>();
    for (callback, user) in callbacks() {
        if let Callback::Game(of, _, Some(listener)) = callback
            && of == kind
        {
            // SAFETY: every event starts with its info, and the callbacks are the crate's.
            unsafe {
                (*info).size = size_of::<R>() as u32;
                (*info).kind = kind;
                listener(ptr::null_mut(), info, user);
            }
        }
    }
}

fn zeroed<R: Copy>() -> R {
    // SAFETY: only used for the SDK's events, which hold only numbers.
    unsafe { mem::zeroed() }
}

#[test]
fn they_are_registered_after_init_by_module_and_line() {
    let code = load(|hf| {
        hf.on_bughole(|_, _| {})?;
        Ok(())
    });
    let log = LOG.take();
    assert_eq!((code, log.len()), (0, 1));
    assert!(log[0].starts_with("discover::refused::Round (line ") && log[0].contains(") was not added: "), "{log:?}");
    let registered: Vec<_> = callbacks()
        .iter()
        .map(|(callback, _)| match callback {
            Callback::Load(_) => "load".to_owned(),
            Callback::Update(_) => "update".to_owned(),
            Callback::Game(kind, priority, _) => format!("{kind} at {priority}"),
        })
        .collect();
    let game = |kind: u32, priority: i32| format!("{kind} at {priority}");
    let expected = [
        game(sys::HF_ON_BUGHOLE, 0),
        "update".to_owned(),
        "load".to_owned(),
        "update".to_owned(), // the queue of the next one
        "load".to_owned(),
        game(sys::HF_ON_MISSION_START, 0),
        game(sys::HF_ON_KILL, 0),
        game(sys::HF_ON_DAMAGE_PRE, 5),
        game(sys::HF_ON_DAMAGE_PRE, 0),
        game(sys::HF_ON_HEAL, 0),
    ];
    assert_eq!(registered, expected);
}

#[test]
fn they_get_the_event_and_can_change_it() {
    load(|_| Ok(()));
    for (callback, user) in callbacks() {
        // SAFETY: the crate's callbacks, each with its own `user`.
        unsafe {
            match callback {
                Callback::Load(callback) => callback.unwrap()(ptr::null_mut(), sys::HF_EVENT_ENTITIES_READY, user),
                Callback::Update(callback) => callback.unwrap()(ptr::null_mut(), 0.5, user),
                Callback::Game(..) => {}
            }
        }
    }
    raise::<sys::HfHealEvent>(sys::HF_ON_HEAL, &mut zeroed());
    assert_eq!(events(), ["0.5", "ready", "the library's"]);

    // The listener that takes a `Mod<Game>` waited for the game's next update.
    for (callback, user) in callbacks() {
        if let Callback::Update(Some(callback)) = callback {
            // SAFETY: as above.
            unsafe { callback(ptr::null_mut(), 0.25, user) };
        }
    }
    assert_eq!(events(), ["0.25", "ready in the game"]);

    let mut event: sys::HfDamagePreEvent = zeroed();
    event.damage.amount = 50;
    raise(sys::HF_ON_DAMAGE_PRE, &mut event);
    assert_eq!(event.damage.amount, 100);
}

#[test]
fn a_panic_names_the_function_and_turns_it_off() {
    load(|_| Ok(()));
    raise::<sys::HfKillEvent>(sys::HF_ON_KILL, &mut zeroed());
    raise::<sys::HfKillEvent>(sys::HF_ON_KILL, &mut zeroed());
    assert_eq!(events(), ["on_kill panicked and is off for the rest of the session: discover::second::panics: oh no"]);
}

/// With the `log` feature, errors go through the logger, which the example game-data shows in the loader test.
#[cfg(not(feature = "log"))]
#[test]
fn an_error_is_logged_and_the_listener_stays_on() {
    load(|_| Ok(()));
    raise::<sys::HfStateEvent>(sys::HF_ON_MISSION_START, &mut zeroed());
    raise::<sys::HfStateEvent>(sys::HF_ON_MISSION_START, &mut zeroed());
    assert_eq!(events(), ["discover::second::fails: no such weapon"; 2]);
}

#[test]
fn a_refused_listener_is_named_and_the_mod_is_not_loaded() {
    REFUSED_KIND.set(sys::HF_ON_KILL);
    assert_eq!(load(|_| Ok(())), 1);
    let log = events();
    assert!(log[0].starts_with("not loaded: discover::second::panics (line "), "{log:?}");
    assert!(log[0].ends_with("): HellForge refused on_kill"), "{log:?}");
}

#[test]
fn none_is_registered_when_init_fails() {
    assert_eq!(load(|_| Err("no weapons".into())), 1);
    assert_eq!(events(), ["not loaded: no weapons"]);
    assert!(callbacks().is_empty());
}

#[test]
fn an_init_cell_reads_as_what_init_set() {
    static NAMES: InitCell<Vec<&str>> = InitCell::new();
    assert_eq!(NAMES.get(), None);
    let code = load(|hf| {
        NAMES.set(hf, vec!["one", "two"]);
        Ok(())
    });
    assert_eq!((code, NAMES.len(), NAMES.get()), (0, 2, Some(&vec!["one", "two"])));
}

#[test]
fn an_init_cell_that_is_not_set_or_set_twice_says_which_it_is() {
    static EARLY: InitCell<u32> = InitCell::new();
    let line = line!() - 1;
    let code = load(|_| {
        let _ = *EARLY;
        Ok(())
    });
    assert_eq!(code, 1);
    let log = events();
    assert!(log[0].starts_with("not loaded: panicked: the InitCell<u32> at "), "{log:?}");
    assert!(log[0].ends_with(&format!("discover.rs:{line} is read before the init function set it")), "{log:?}");

    let code = load(|hf| {
        EARLY.set(hf, 1);
        EARLY.set(hf, 2);
        Ok(())
    });
    assert_eq!((code, *EARLY), (1, 1));
    assert!(events()[0].ends_with(&format!("discover.rs:{line} is set twice")));
}
