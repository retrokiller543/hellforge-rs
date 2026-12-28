//! Listeners against a stand-in for the loader's table, which keeps the C callbacks and calls them as the loader does.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{self, MaybeUninit, offset_of};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use hellforge::event::{DamageKind, GameState, Selection, Stat, StatGrowth, stat};
#[cfg(feature = "nightly")]
use hellforge::id::AnimationId;
use hellforge::id::{EntityId, NetworkId, PeerId, ResourceId};
use hellforge::sys::{self, HfApi, HfEvent, HfEventInfo, HfMod};
use hellforge::{__private::run, Error, Init, Mod, Result};

#[derive(Clone, Copy)]
enum Callback {
    Load(HfEvent, sys::HfEventCallback),
    Game(u32, i32, sys::HfListener),
    Update(sys::HfTickCallback),
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static CALLBACKS: RefCell<Vec<(Callback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static REFUSES: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    LOG.with_borrow_mut(|log| log.push(line.to_str().unwrap().to_owned()));
}
unsafe extern "C" fn text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn last_log(_: *mut HfMod) -> *const c_char {
    c"not today".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
fn keep(callback: Callback, user: *mut c_void) -> bool {
    if !REFUSES.get() {
        CALLBACKS.with_borrow_mut(|callbacks| callbacks.push((callback, user)));
    }
    !REFUSES.get()
}
unsafe extern "C" fn on(_: *mut HfMod, event: HfEvent, callback: sys::HfEventCallback, user: *mut c_void) -> c_int {
    if user.is_null() {
        // The crate's own, for its log queue (tests/log_queue.rs). A listener always has a `user`.
        return 0;
    }
    (!keep(Callback::Load(event, callback), user)).into()
}
unsafe extern "C" fn subscribe(
    _: *mut HfMod,
    kind: u32,
    listener: sys::HfListener,
    user: *mut c_void,
    priority: i32,
) -> c_int {
    keep(Callback::Game(kind, priority, listener), user).into()
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    keep(Callback::Update(callback), user).into()
}

/// Loads a mod with a table of this version and size. The table lasts, as the loader's does.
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
        (*table).on = Some(on);
        (*table).subscribe = Some(subscribe);
        (*table).on_game_thread = Some(on_game_thread);
        run(table, module, init)
    };
    assert_eq!(code, 0, "{:?}", LOG.take());
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init);
}

fn callbacks() -> Vec<(Callback, *mut c_void)> {
    CALLBACKS.with_borrow(Clone::clone)
}

/// Raises an event of the kind, whose struct is `R`, as the loader does.
fn raise<R>(kind: u32, event: &mut R) {
    raise_sized(kind, size_of::<R>(), event);
}

fn raise_sized<R>(kind: u32, size: usize, event: &mut R) {
    let info = (&raw mut *event).cast::<HfEventInfo>();
    // SAFETY: every event starts with its info, and the callbacks are the crate's.
    unsafe {
        (*info).size = size as u32;
        (*info).kind = kind;
        for (callback, user) in callbacks() {
            if let Callback::Game(of, _, Some(listener)) = callback
                && of == kind
            {
                listener(std::ptr::null_mut(), info, user);
            }
        }
    }
}

fn zeroed<R: Copy>() -> R {
    // SAFETY: only used for the SDK's events, which hold only numbers.
    unsafe { mem::zeroed() }
}

#[test]
fn load_events_and_updates_reach_their_listeners() {
    load(|hf| {
        hf.on_game_loaded(|hf| hf.log("game"))?;
        hf.on_network_ready(|hf| hf.log("network"))?;
        hf.on_entities_ready(|hf| hf.log("entities"))?;
        hf.on_projectiles_ready(|hf| hf.log("projectiles"))?;
        hf.on_session_end(|hf| hf.log("end"))?;
        hf.on_update(|hf, dt| hf.log(dt))?;
        Ok(())
    });
    let mut events = Vec::new();
    for (callback, user) in callbacks() {
        // SAFETY: the crate's callbacks, each with its own `user`.
        unsafe {
            match callback {
                Callback::Load(event, callback) => {
                    events.push(event);
                    callback.unwrap()(std::ptr::null_mut(), event, user);
                }
                Callback::Update(callback) => callback.unwrap()(std::ptr::null_mut(), 0.5, user),
                Callback::Game(..) => unreachable!(),
            }
        }
    }
    let expected = [
        sys::HF_EVENT_GAME_LOADED,
        sys::HF_EVENT_NETWORK_READY,
        sys::HF_EVENT_ENTITIES_READY,
        sys::HF_EVENT_PROJECTILES_READY,
        sys::HF_EVENT_SESSION_END,
    ];
    assert_eq!(events, expected);
    assert_eq!(LOG.take(), ["game", "network", "entities", "projectiles", "end", "0.5"]);
}

#[test]
fn every_game_event_is_read_from_its_own_struct() {
    load(|hf| {
        hf.on_state(|hf, e| {
            assert_eq!((e.from, e.to), (GameState::Ship, GameState::Mission));
            hf.log("state");
        })?;
        hf.on_mission_start(|hf, e| {
            assert_eq!(e.from, GameState::PrepareMission);
            hf.log("start");
        })?;
        hf.on_mission_end(|hf, e| {
            assert_eq!(e.to, GameState::Other(9));
            hf.log("end");
        })?;
        hf.on_player_spawn(|hf, e| {
            assert_eq!((e.peer, e.player, e.is_local), (PeerId(8), Some(EntityId(3)), true));
            hf.log("spawned");
        })?;
        hf.on_player_down(|hf, e| {
            assert_eq!((e.peer, e.player, e.is_local), (PeerId(8), None, false));
            hf.log("down");
        })?;
        hf.on_damage(|hf, e| {
            assert_eq!((e.target, e.kind, e.element), (EntityId(1), DamageKind::Explosion, 2));
            assert_eq!((e.dealer, e.owner, e.credited_to), (Some(NetworkId(4)), None, None));
            assert_eq!((e.amount, e.position), (50, [1.0, 2.0, 3.0]));
            hf.log("damage");
        })?;
        hf.on_stratagem(|hf, e| {
            assert_eq!((e.id.0, e.thrower, e.position), (6, None, [1.0, 2.0, 3.0]));
            hf.log("stratagem");
        })?;
        hf.on_kill(|hf, e| {
            assert_eq!((e.victim, e.dealer), (EntityId(1), None));
            assert_eq!((e.credited_to, e.kind, e.element), (Some(PeerId(8)), DamageKind::Other(99), 2));
            hf.log("kill");
        })?;
        hf.on_spawn(|hf, e| {
            assert_eq!((e.entity, e.network), (EntityId(1), Some(NetworkId(4))));
            assert_eq!((e.resource, e.has_authority), (Some(ResourceId::new(7)), true));
            hf.log("spawn");
        })?;
        hf.on_heal(|hf, e| {
            assert_eq!((e.helldiver, e.amount, e.health, e.max_health), (EntityId(1), 5, 100, None));
            assert_eq!((e.peer, e.is_local), (Some(PeerId(8)), true));
            hf.log("heal");
        })?;
        hf.on_stat(|hf, e: &StatGrowth<Stat>| {
            assert_eq!((e.stat, e.added, e.total, e.unattributed), (Stat::Kills, 3, 10, 1));
            assert_eq!(e.player, EntityId(1));
            assert_eq!(e.sources.iter().map(|s| (s.resource, s.added)).collect::<Vec<_>>(), [(ResourceId::new(7), 2)]);
            hf.log("stat");
        })?;
        hf.on_stat(|hf, e: &StatGrowth<stat::Kills>| {
            assert_eq!((e.stat, e.added, e.sources.len()), (stat::Kills, 3, 1));
            hf.log("kills");
        })?;
        hf.on_stat(|hf, _: &StatGrowth<stat::Shots>| hf.log("shots"))?; // none in this test
        hf.on_weapon(|hf, e| {
            assert_eq!((e.now.helldiver, e.now.entity), (Some(EntityId(1)), Some(EntityId(2))));
            assert_eq!((e.now.resource, e.now.selection), (Some(ResourceId::new(7)), Some(Selection::Support)));
            assert_eq!((e.before.entity, e.before.resource, e.before.selection), (None, None, None));
            hf.log("weapon");
        })?;
        hf.on_explosion(|hf, e| {
            assert_eq!((e.id.0, e.source, e.owner), (6, Some(EntityId(1)), None));
            assert_eq!((e.credited_to, e.position), (Some(PeerId(8)), [1.0, 2.0, 3.0]));
            hf.log("explosion");
        })?;
        hf.on_bughole(|hf, e| {
            assert_eq!((e.entity, e.resource, e.stage), (EntityId(1), Some(ResourceId::new(7)), 3));
            assert_eq!((e.is_owned, e.position), (true, None));
            hf.log("bughole");
        })?;
        #[cfg(feature = "nightly")]
        hf.on_animation(|hf, e| {
            assert_eq!((e.entity, e.event), (EntityId(1), AnimationId::named("reload")));
            assert_eq!((e.is_shared, e.reaches_behaviour), (true, false));
            hf.log("animation");
        })?;
        Ok(())
    });

    let info = zeroed();
    let position = [1.0, 2.0, 3.0];
    raise(sys::HF_ON_STATE, &mut sys::HfStateEvent { info, from: sys::HF_STATE_SHIP, to: sys::HF_STATE_MISSION });
    raise(
        sys::HF_ON_MISSION_START,
        &mut sys::HfStateEvent { info, from: sys::HF_STATE_PREPARE_MISSION, to: sys::HF_STATE_MISSION },
    );
    raise(sys::HF_ON_MISSION_END, &mut sys::HfStateEvent { info, from: sys::HF_STATE_MISSION, to: 9 });
    raise(sys::HF_ON_PLAYER_SPAWN, &mut sys::HfPlayerEvent { info, peer: 8, entity: 3, local: 1 });
    raise(sys::HF_ON_PLAYER_DOWN, &mut sys::HfPlayerEvent { info, peer: 8, entity: 0, local: 0 });
    raise(sys::HF_ON_DAMAGE, &mut damage());
    raise(sys::HF_ON_STRATAGEM, &mut sys::HfStratagemEvent { info, type_: 6, thrower: u32::MAX, position });
    raise(
        sys::HF_ON_KILL,
        &mut sys::HfKillEvent { info, victim: 1, dealer: u32::MAX, creditor: 8, kind: 99, element: 2 },
    );
    raise(sys::HF_ON_SPAWN, &mut sys::HfSpawnEvent { info, entity: 1, network: 4, resource: 7, authority: 1 });
    raise(
        sys::HF_ON_HEAL,
        &mut sys::HfHealEvent { info, entity: 1, amount: 5, health: 100, max_health: -1, peer: 8, local: 1 },
    );
    let mut stat = sys::HfStatEvent { stat: sys::HF_STAT_KILLS, added: 3, total: 10, ..zeroed() };
    (stat.unattributed, stat.player, stat.count) = (1, 1, 1);
    (stat.sources[0].resource, stat.sources[0].added) = (7, 2);
    raise(sys::HF_ON_STAT, &mut stat);
    raise(sys::HF_ON_WEAPON, &mut sys::HfWeaponEvent { avatar: 1, entity: 2, resource: 7, selection: 3, ..zeroed() });
    raise(sys::HF_ON_EXPLOSION, &mut sys::HfExplosionEvent { type_: 6, source: 1, creditor: 8, position, ..zeroed() });
    raise(
        sys::HF_ON_BUGHOLE,
        &mut sys::HfBugholeEvent { entity: 1, resource: 7, stage: 3, owned: 1, position, ..zeroed() },
    );
    #[cfg(feature = "nightly")]
    raise(
        sys::HF_ON_ANIMATION,
        &mut sys::HfAnimationEvent { entity: 1, event: AnimationId::named("reload").0, mode: 2, ..zeroed() },
    );
    let heard = [
        "state",
        "start",
        "end",
        "spawned",
        "down",
        "damage",
        "stratagem",
        "kill",
        "spawn",
        "heal",
        "stat",
        "kills",
        "weapon",
        "explosion",
        "bughole",
        #[cfg(feature = "nightly")]
        "animation",
    ];
    assert_eq!(LOG.take(), heard);
}

fn damage() -> sys::HfDamageEvent {
    sys::HfDamageEvent {
        target: 1,
        kind: 4,
        element: 2,
        dealer: 4,
        owner: 0x7FFF,
        amount: 50,
        position: [1.0, 2.0, 3.0],
        ..zeroed()
    }
}

#[test]
fn damage_can_be_changed_and_cancelled_before_it_applies() {
    load(|hf| {
        hf.on_damage_pre(5, |_, damage| {
            assert!(!damage.is_cancelled());
            damage.set_amount(damage.amount * 2);
        })?;
        hf.on_damage_pre(-5, |hf, damage| {
            hf.log(damage.amount);
            damage.cancel();
        })?;
        Ok(())
    });
    let priorities: Vec<_> = callbacks()
        .iter()
        .map(|(callback, _)| match callback {
            Callback::Game(_, priority, _) => *priority,
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(priorities, [5, -5]);

    let mut event = sys::HfDamagePreEvent { damage: damage(), cancel: 0 };
    raise(sys::HF_ON_DAMAGE_PRE, &mut event);
    assert_eq!((event.damage.amount, event.cancel, event.damage.target), (100, 1, 1));
    assert_eq!(LOG.take(), ["100"]);
}

#[test]
fn a_panicking_listener_changes_nothing_and_is_not_called_again() {
    load(|hf| {
        hf.on_damage_pre(0, |hf, damage| {
            hf.log("called");
            damage.set_amount(0);
            panic!("oh no");
        })?;
        Ok(())
    });
    let mut event = sys::HfDamagePreEvent { damage: damage(), cancel: 0 };
    raise(sys::HF_ON_DAMAGE_PRE, &mut event);
    raise(sys::HF_ON_DAMAGE_PRE, &mut event);
    assert_eq!(event.damage.amount, 50);
    assert_eq!(LOG.take(), ["called", "on_damage_pre panicked and is off for the rest of the session: oh no"]);
}

#[test]
fn a_listener_can_be_called_inside_its_own_call() {
    load(|hf| {
        let depth = AtomicU32::new(0);
        hf.on_kill(move |hf, kill| {
            hf.log(format_args!("{} at {}", kill.victim, depth.load(Ordering::Relaxed)));
            if depth.fetch_add(1, Ordering::Relaxed) == 0 {
                raise(sys::HF_ON_KILL, &mut sys::HfKillEvent { victim: 2, ..zeroed() });
            }
        })?;
        Ok(())
    });
    raise(sys::HF_ON_KILL, &mut sys::HfKillEvent { victim: 1, ..zeroed() });
    assert_eq!(LOG.take(), ["1 at 0", "2 at 1"]);
}

#[test]
fn what_an_older_loaders_event_lacks_is_zero() {
    load(|hf| {
        hf.on_kill(|hf, kill| hf.log(format_args!("{} {:?} {}", kill.victim, kill.kind, kill.element)))?;
        Ok(())
    });
    let mut event = sys::HfKillEvent { victim: 1, kind: 4, element: 2, ..zeroed() };
    raise_sized(sys::HF_ON_KILL, offset_of!(sys::HfKillEvent, element), &mut event);
    assert_eq!(LOG.take(), ["1 Explosion 0"]);
}

#[test]
fn an_older_hellforge_is_an_error_that_names_the_event() {
    let unsupported = |call, needs, has| Err(Error::Unsupported { call, needs, has });
    // A table that ends before `subscribe`.
    load_with(6, offset_of!(HfApi, subscribe), |hf| {
        assert_eq!(hf.on_kill(|_, _| ()), unsupported("on_kill", 7, 6));
        assert_eq!(hf.on_update(|_, _| ()), Ok(()));
        Ok(())
    });
    // One that has `subscribe`, but not every kind.
    load_with(10, size_of::<HfApi>(), |hf| {
        assert_eq!(hf.on_kill(|_, _| ()), Ok(()));
        assert_eq!(hf.on_heal(|_, _| ()), unsupported("on_heal", 11, 10));
        assert_eq!(hf.on_session_end(|_| ()), unsupported("on_session_end", 16, 10));
        let error = hf.on_heal(|_, _| ()).unwrap_err();
        assert_eq!(error.to_string(), "on_heal needs mod SDK 11, and this HellForge has 10");
        Ok(())
    });
}

#[test]
fn a_refused_listener_is_an_error_and_is_freed() {
    REFUSES.set(true);
    load(|hf| {
        let held = Arc::new(());
        let (a, b, c) = (held.clone(), held.clone(), held.clone());
        let refused = |call, reason: Option<&str>| Err(Error::Refused { call, reason: reason.map(str::to_owned) });
        assert_eq!(hf.on_entities_ready(move |_| drop(a.clone())), refused("on_entities_ready", None));
        assert_eq!(hf.on_kill(move |_, _| drop(b.clone())), refused("on_kill", Some("not today")));
        assert_eq!(hf.on_update(move |_, _| drop(c.clone())), refused("on_update", Some("not today")));
        assert_eq!(Arc::strong_count(&held), 1);
        Ok(())
    });
}
