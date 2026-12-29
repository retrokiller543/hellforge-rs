//! Registering listeners: the `on_...` methods of `Mod<Init>`, and the C callbacks behind them.

use std::ffi::{c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};

use hellforge_sys::{self as sys, HfEvent, HfEventInfo, HfMod};

use crate::event::{self, GameEvent};
use crate::module::api_fn;
use crate::panics::catch;
use crate::{Context, Error, Game, Init, Loader, Mod};

/// What a C callback's `user` points to. HellForge may be inside a callback at any time and has no call to take one
/// back, so once registered it is never freed.
struct Listener<C: Context, F> {
    hf: Mod<C>,
    name: &'static str,
    stopped: AtomicBool,
    call: F,
}

impl<C: Context, F> Listener<C, F> {
    /// Registers a listener with `register`, which gets its `user` pointer and returns why HellForge refused it.
    ///
    /// # Safety
    ///
    /// The callback it registers calls [`run`](Self::run) only where `C` says.
    unsafe fn register(
        hf: &Mod<impl Context>,
        name: &'static str,
        call: F,
        register: impl FnOnce(*mut c_void) -> Result<(), Error>,
    ) -> Result<(), Error> {
        // SAFETY: the caller's promise. Elsewhere it is only stored.
        let hf = unsafe { hf.assume_context() };
        let listener = Self { hf, name, stopped: AtomicBool::new(false), call };
        let user = Box::into_raw(Box::new(listener));
        register(user.cast()).inspect_err(|_| {
            // SAFETY: made by `into_raw` above, and HellForge keeps nothing of a listener it refuses.
            drop(unsafe { Box::from_raw(user) });
        })
    }

    /// Runs the mod's code. After a panic the listener is not called again: its state may be half changed, and many
    /// events come every frame.
    fn run<T>(&self, code: impl FnOnce(&Mod<C>, &F) -> T) -> Option<T> {
        if self.stopped.load(Ordering::Relaxed) {
            return None;
        }
        catch(|| code(&self.hf, &self.call))
            .inspect_err(|panic| {
                self.stopped.store(true, Ordering::Relaxed);
                self.hf.log(format_args!("{} panicked and is off for the rest of the session: {panic}", self.name));
            })
            .ok()
    }
}

/// # Safety
///
/// `user` is a registered `Listener<Loader, F>`.
unsafe extern "C" fn load_event<F: Fn(&Mod<Loader>) + Send + Sync>(_: *mut HfMod, _: HfEvent, user: *mut c_void) {
    // SAFETY: the caller's promise. A registered listener is never freed, and is only shared.
    let listener = unsafe { &*user.cast::<Listener<Loader, F>>() };
    listener.run(|hf, call| call(hf));
}

/// # Safety
///
/// `user` is a registered `Listener<Game, F>`, and this is the game thread.
unsafe extern "C" fn update<F: Fn(&Mod<Game>, f32) + Send + Sync>(_: *mut HfMod, dt: f32, user: *mut c_void) {
    // SAFETY: as `load_event`.
    let listener = unsafe { &*user.cast::<Listener<Game, F>>() };
    listener.run(|hf, call| call(hf, dt));
}

/// # Safety
///
/// `user` is a registered `Listener<Game, F>`, and `info` starts an event of `E`'s kind, which is only used by this
/// thread during the call. This is the game thread.
unsafe extern "C" fn game_event<E: GameEvent, F: Fn(&Mod<Game>, &mut E) + Send + Sync>(
    _: *mut HfMod,
    info: *const HfEventInfo,
    user: *mut c_void,
) {
    // SAFETY: as `load_event`.
    let listener = unsafe { &*user.cast::<Listener<Game, F>>() };
    // SAFETY: the caller's promise.
    let raw = unsafe { event::read::<E::Raw>(info) };
    let changed = listener.run(|hf, call| {
        let mut event = E::from_raw(&raw);
        call(hf, &mut event);
        event
    });
    if let Some(event) = changed {
        // SAFETY: the caller's promise. No reference to the event is held.
        unsafe { event.write_back(info.cast_mut()) };
    }
}

/// # Safety
///
/// `user` is a registered `Listener<Game, F>`, and this is the game thread.
unsafe extern "C" fn screen_event<F: Fn(&Mod<Game>) + Send + Sync>(
    _: *mut HfMod,
    _: c_int,
    _: *const c_char,
    user: *mut c_void,
) {
    // SAFETY: as `load_event`.
    let listener = unsafe { &*user.cast::<Listener<Game, F>>() };
    listener.run(|hf, call| call(hf));
}

/// # Safety
///
/// As `screen_event`.
unsafe extern "C" fn tab_event<F: Fn(&Mod<Game>, bool) + Send + Sync>(
    _: *mut HfMod,
    _: u32,
    selected: c_int,
    user: *mut c_void,
) {
    // SAFETY: as `load_event`.
    let listener = unsafe { &*user.cast::<Listener<Game, F>>() };
    listener.run(|hf, call| call(hf, selected != 0));
}

/// Has HellForge call the listener when the player picks a menu tab or leaves it. `register` is as for [`on_screen`].
pub(crate) fn on_tab<F: Fn(&Mod<Game>, bool) + Send + Sync + 'static>(
    hf: &Mod<impl Context>,
    name: &'static str,
    listener: F,
    register: impl FnOnce(sys::HfMenuTabCallback, *mut c_void) -> Result<(), Error>,
) -> Result<(), Error> {
    // SAFETY: HellForge calls these on the game thread.
    unsafe { Listener::<Game, _>::register(hf, name, listener, |user| register(Some(tab_event::<F>), user)) }
}

/// Has HellForge call the listener for a click in a screen, or when it closes. `register` gets the callback and its `user`.
pub(crate) fn on_screen<F: Fn(&Mod<Game>) + Send + Sync + 'static>(
    hf: &Mod<impl Context>,
    name: &'static str,
    listener: F,
    register: impl FnOnce(sys::HfUiCallback, *mut c_void) -> Result<(), Error>,
) -> Result<(), Error> {
    // SAFETY: HellForge calls these on the game thread.
    unsafe { Listener::<Game, _>::register(hf, name, listener, |user| register(Some(screen_event::<F>), user)) }
}

/// # Listeners
///
/// Mark a function with [`#[on(...)]`](macro@crate::on) to make it a listener. It calls one of these methods, the one of
/// the event it names, once the init function is done.
///
/// Call the method in the init function yourself when that cannot do: for a listener the mod does not always want, or can
/// do without on an older HellForge.
///
/// ```
/// use hellforge::{Init, Mod, Result};
///
/// #[hellforge::mod_entry]
/// fn init(hf: &Mod<Init>) -> Result {
///     if let Err(error) = hf.on_bughole(|hf, _| hf.log("a bug hole is closed")) {
///         hf.log(format_args!("bug holes are not counted: {error}"));
///     }
///     Ok(())
/// }
/// # fn main() {}
/// ```
///
/// HellForge keeps listeners for the session, and they get the mod each time: those of game events and updates as a
/// `Mod<Game>`, for what only the game's thread may do, and those of load events as a `Mod<Loader>`.
///
/// **Threads.** Load events come on HellForge's own thread, and game events and updates on the game's. Both can run at
/// the same time, and a listener that makes the game do something can be called again before it returns. So listeners
/// are `Fn + Send + Sync`, and keep state in atomics or a lock. Do not hold a lock while calling into the game. A
/// [`game_queue`](Mod::game_queue) runs code on the game's thread from any other.
///
/// **Panics.** A listener that panics is written to the mod's log and not called again in the session.
///
/// **Silence.** `Ok` means HellForge took the listener. When the running game's code is not what HellForge expects, an
/// event never comes, and `modloader.log` says so.
impl Mod<Init> {
    fn on_load(
        &self,
        name: &'static str,
        needs: u32,
        event: HfEvent,
        listener: impl Fn(&Mod<Loader>) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        fn callback<F: Fn(&Mod<Loader>) + Send + Sync>(_: &F) -> sys::HfEventCallback {
            Some(load_event::<F>)
        }
        let on = self.require(name, needs, api_fn!(self, on))?;
        let callback = callback(&listener);
        let register = |user| {
            // SAFETY: the loader's function, with this mod, and the callback made for this `user`.
            let result = unsafe { on(self.raw().as_ptr(), event, callback, user) };
            match result {
                0 => Ok(()),
                // HellForge does not log this one.
                _ => Err(Error::Refused { call: name, reason: None }),
            }
        };
        // SAFETY: a `Mod<Loader>` can do nothing that a `Mod<Init>` cannot, on whatever thread it is called.
        unsafe { Listener::<Loader, _>::register(self, name, listener, register) }
    }

    pub(crate) fn on_game<E: GameEvent>(
        &self,
        priority: i32,
        listener: impl Fn(&Mod<Game>, &mut E) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        fn callback<E: GameEvent, F: Fn(&Mod<Game>, &mut E) + Send + Sync>(_: &F) -> sys::HfListener {
            Some(game_event::<E, F>)
        }
        let subscribe = self.require(E::LISTENER, E::NEEDS, api_fn!(self, subscribe))?;
        let callback = callback(&listener);
        let register = |user| {
            // SAFETY: the loader's function, with this mod, and the callback made for this kind and `user`.
            let result = unsafe { subscribe(self.raw().as_ptr(), E::KIND, callback, user, priority) };
            match result {
                0 => Err(Error::refused(self, E::LISTENER)),
                _ => Ok(()),
            }
        };
        // SAFETY: HellForge raises the game's events on the game thread.
        unsafe { Listener::<Game, _>::register(self, E::LISTENER, listener, register) }
    }

    /// Calls the listener every game update, on the game thread, with the seconds since the last one. Keep it short: it
    /// runs every frame.
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn on_update(&self, listener: impl Fn(&Mod<Game>, f32) + Send + Sync + 'static) -> Result<(), Error> {
        self.listen_to_updates("on_update", listener)
    }

    /// `on_update`, for the method of this name.
    pub(crate) fn listen_to_updates(
        &self,
        name: &'static str,
        listener: impl Fn(&Mod<Game>, f32) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        fn callback<F: Fn(&Mod<Game>, f32) + Send + Sync>(_: &F) -> sys::HfTickCallback {
            Some(update::<F>)
        }
        let on_game_thread = self.require(name, 6, api_fn!(self, on_game_thread))?;
        let callback = callback(&listener);
        let register = |user| {
            // SAFETY: the loader's function, with this mod, and the callback made for this `user`.
            let result = unsafe { on_game_thread(self.raw().as_ptr(), callback, user) };
            match result {
                0 => Err(Error::refused(self, name)),
                _ => Ok(()),
            }
        };
        // SAFETY: HellForge calls `on_game_thread`'s callbacks on the game thread.
        unsafe { Listener::<Game, _>::register(self, name, listener, register) }
    }

    /// Calls the listener when damage is about to apply, on the machine that applies it. It may change the amount or
    /// cancel the damage.
    ///
    /// Listeners of all mods run highest `priority` first, and each sees what the earlier ones left. Use 0 when the
    /// order does not matter.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    pub fn on_damage_pre(
        &self,
        priority: i32,
        listener: impl Fn(&Mod<Game>, &mut event::DamagePre) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.on_game(priority, listener)
    }

    /// Calls the listener when a mission stat of the local player grows. HellForge checks 10 times a second.
    ///
    /// `S` is the [stat](event::stat) that it wants, or [`Stat`](event::Stat) for all:
    /// `hf.on_stat(|hf, kills: &StatGrowth<Kills>| ...)`.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    pub fn on_stat<S: event::stat::StatType>(
        &self,
        listener: impl Fn(&Mod<Game>, &event::StatGrowth<S>) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.on_game::<event::StatGrowth<event::Stat>>(0, move |hf, event| {
            if let Some(event) = event.of() {
                listener(hf, &event);
            }
        })
    }
}

macro_rules! load_events {
    ($($(#[$doc:meta])* $name:ident: $event:ident, $needs:literal;)*) => {
        /// # Load events
        ///
        /// The points of the game's start, in no promised order but for [`on_game_loaded`](Mod::on_game_loaded), which
        /// is first. A listener registered after its event is called at once, inside the registering call. What comes later, while
        /// the game runs, is [`on_mods_changed`](Mod::on_mods_changed) and [`on_session_end`](Mod::on_session_end).
        impl Mod<Init> {$(
            $(#[$doc])*
            pub fn $name(&self, listener: impl Fn(&Mod<Loader>) + Send + Sync + 'static) -> Result<(), Error> {
                self.on_load(stringify!($name), $needs, sys::$event, listener)
            }
        )*}
    };
}

load_events! {
    /// Calls the listener when the game's code is loaded.
    on_game_loaded: HF_EVENT_GAME_LOADED, 1;
    /// Calls the listener when the engine's network configuration is loaded.
    on_network_ready: HF_EVENT_NETWORK_READY, 1;
    /// Calls the listener when the game's entity data is loaded, with what mods added. It is called again if the game
    /// reloads that data.
    on_entities_ready: HF_EVENT_ENTITIES_READY, 1;
    /// Calls the listener when the game's projectile and damage lists are loaded, with what mods added.
    ///
    /// Needs mod SDK 3.
    #[crate::since(3)]
    on_projectiles_ready: HF_EVENT_PROJECTILES_READY, 3;
    /// Calls the listener when mods came or went while the game runs, so that [`mods`](Mod::mods) and
    /// [`added_content`](Mod::added_content) answer anew. HellForge has one such change at a time, on a thread of its own.
    ///
    /// It is not called as the game starts, nor for a change from before it was registered.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    on_mods_changed: HF_EVENT_MODS_CHANGED, 16;
    /// Calls the listener once when the session ends, to save files.
    ///
    /// It has 2 seconds. When the game itself quits, its other threads are already gone, and Windows is unloading the
    /// process: write and close files, but wait for no thread and no lock one could have held. This thread's
    /// `thread_local!` values that need dropping are gone too, and [`with`](std::thread::LocalKey::with) panics for them.
    /// It is not called after a crash, so do not leave work that matters for it.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    on_session_end: HF_EVENT_SESSION_END, 16;
}

macro_rules! game_events {
    ($($(#[$doc:meta])* $name:ident: $event:ident;)*) => {
        /// # Game events
        ///
        /// What happens in the game, on the game thread. Each machine of a co-op session raises its own, so each event
        /// says whose machine hears it. These listeners only observe; [`on_damage_pre`](Mod::on_damage_pre) can change
        /// what happens.
        impl Mod<Init> {$(
            $(#[$doc])*
            pub fn $name(
                &self,
                listener: impl Fn(&Mod<Game>, &event::$event) + Send + Sync + 'static,
            ) -> Result<(), Error> {
                self.on_game::<event::$event>(0, move |hf, event| listener(hf, event))
            }
        )*}
    };
}

game_events! {
    /// Calls the listener when the game goes from one state to another, such as from the ship to a mission.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_state: StateChange;
    /// Calls the listener when a mission starts.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_mission_start: MissionStart;
    /// Calls the listener when a mission ends.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_mission_end: MissionEnd;
    /// Calls the listener when a player is on the ground, dropped in or reinforced.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_player_spawn: PlayerSpawn;
    /// Calls the listener when a player died and waits to be reinforced.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_player_down: PlayerDown;
    /// Calls the listener when damage applies, on the machine that applies it: the target's owner.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_damage: Damage;
    /// Calls the listener when a stratagem's beacon activates, on the thrower's machine.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_stratagem: Stratagem;
    /// Calls the listener when something is killed.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_kill: Kill;
    /// Calls the listener when an entity spawns in this machine's world, also one another machine spawned.
    ///
    /// Needs mod SDK 7.
    #[crate::since(7)]
    on_spawn: Spawn;
    /// Calls the listener when any player's Helldiver gains health.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    on_heal: Heal;
    /// Calls the listener when what the local Helldiver holds changes. HellForge checks 10 times a second.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    on_weapon: WeaponChange;
    /// Calls the listener when an explosion is requested in this machine's world.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    on_explosion: Explosion;
    /// Calls the listener when a bug hole is closed, on every machine.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    on_bughole: BugholeClosed;
    /// Calls the listener after the game has sent an entity's animations an event, on each machine that does.
    ///
    /// It comes also for an event that the entity has no animation for. Some do not come, among them the Helldiver's reloads
    /// and draws. Needs mod SDK 23.
    #[crate::since(23)]
    on_animation: Animation;
}
