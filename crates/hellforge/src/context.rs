use std::ffi::{CStr, c_char};
use std::fmt;
use std::mem::MaybeUninit;

use hellforge_sys as sys;

use crate::event::GameState;
use crate::id::{EntityId, NetworkId};
use crate::module::api_fn;
use crate::{Error, Mod};

/// Where a [`Mod`]'s code runs: [`Init`], [`Loader`] or [`Game`].
///
/// It decides what the `Mod` can do. A function that needs only what every `Mod` can do takes any of them:
///
/// ```
/// use hellforge::{Context, Mod};
///
/// fn log_build<C: Context>(hf: &Mod<C>) {
///     hf.log(format_args!("game build {}", hf.game_build()));
/// }
/// ```
///
/// Only this crate implements it.
pub trait Context: sealed::Sealed + 'static {}

mod sealed {
    pub trait Sealed {}
}

/// `Mod<Init>` is the mod while its init function runs, which is when it registers what it does.
///
/// Only the init function gets one, so what must be registered at the start cannot be called later:
/// [listeners](Mod#listeners), [changes to the game's data](Mod#game-data) and the [`game_queue`](Mod::game_queue).
///
/// ```compile_fail,E0599
/// # fn example(game: &hellforge::Mod<hellforge::Game>) {
/// game.on_kill(|_, _| {});
/// # }
/// ```
#[derive(Debug)]
pub enum Init {}

/// `Mod<Loader>` is the mod in a listener of a [load event](Mod#load-events).
///
/// These do not run on the game's thread, so this one has only what every `Mod` can do. A
/// [`GameQueue`](crate::GameQueue) reaches the game from there.
#[derive(Debug)]
pub enum Loader {}

/// `Mod<Game>` is the mod on the game's own thread, during one of its updates.
///
/// Listeners of game events and updates get one, and so does what runs through a [`GameQueue`](crate::GameQueue). It
/// cannot leave that thread, so what is only safe there cannot be called elsewhere:
///
/// ```compile_fail,E0277
/// # fn example(game: &hellforge::Mod<hellforge::Game>) {
/// std::thread::scope(|scope| {
///     scope.spawn(|| game.is_authority(hellforge::id::EntityId(1)));
/// });
/// # }
/// ```
#[derive(Debug)]
pub enum Game {}

impl sealed::Sealed for Init {}
impl sealed::Sealed for Loader {}
impl sealed::Sealed for Game {}
impl Context for Init {}
impl Context for Loader {}
impl Context for Game {}

/// # The running game
impl Mod<Game> {
    /// Whether this machine simulates the entity. `None` when there is no such entity, or HellForge cannot tell on this
    /// game build.
    ///
    /// Needs mod SDK 16.
    pub fn is_authority(&self, entity: EntityId) -> Result<Option<bool>, Error> {
        let is_authority = self.require("is_authority", 16, api_fn!(self, is_authority))?;
        // SAFETY: the loader's function, with this mod, on the game thread. It takes any number for the entity.
        Ok(match unsafe { is_authority(self.raw().as_ptr(), entity.0) } {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        })
    }

    /// The entity that a network id names on this machine now, if any.
    ///
    /// Needs mod SDK 16.
    pub fn entity_of_network(&self, network: NetworkId) -> Result<Option<EntityId>, Error> {
        let entity_of_network = self.require("entity_of_network", 16, api_fn!(self, entity_of_network))?;
        // SAFETY: as in `is_authority`.
        Ok(EntityId::unless_max(unsafe { entity_of_network(self.raw().as_ptr(), network.0) }))
    }
}

/// This machine's part in the co-op session.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Session {
    /// Playing alone.
    Solo,
    /// Hosting.
    Host,
    /// Joined to someone else's lobby.
    Joined {
        /// The host's name.
        host: String,
    },
    /// A role this crate does not know.
    Other(u32),
}

impl<C: Context> Mod<C> {
    /// The function, when this HellForge has it and is new enough.
    pub(crate) fn require<T>(&self, call: &'static str, needs: u32, function: Option<T>) -> Result<T, Error> {
        let has = self.sdk_version();
        function.filter(|_| has >= needs).ok_or(Error::Unsupported { call, needs, has })
    }

    /// The game's state now, [`None`](GameState::None) before it has one.
    ///
    /// Needs mod SDK 7.
    pub fn game_state(&self) -> Result<GameState, Error> {
        let game_state = self.require("game_state", 7, api_fn!(self, game_state))?;
        // SAFETY: the loader's function, with this mod. It checks each read, so any thread may call it.
        Ok(unsafe { game_state(self.raw().as_ptr()) }.into())
    }

    /// This machine's part in the co-op session now.
    ///
    /// Needs mod SDK 6.
    pub fn session(&self) -> Result<Session, Error> {
        let session = self.require("session", 6, api_fn!(self, session))?;
        let mut out = MaybeUninit::<sys::HfSession>::zeroed();
        // SAFETY: the loader's function, with this mod, fills the struct in under its own lock. Any bytes are a valid
        // `HfSession`.
        let out = unsafe {
            session(self.raw().as_ptr(), out.as_mut_ptr());
            out.assume_init()
        };
        Ok(match out.role {
            sys::HF_SESSION_SOLO => Session::Solo,
            sys::HF_SESSION_HOST => Session::Host,
            sys::HF_SESSION_JOINER => Session::Joined { host: array_text(&out.host) },
            other => Session::Other(other),
        })
    }
}

/// The text in one of the SDK's fixed arrays, up to its NUL.
pub(crate) fn array_text(array: &[c_char]) -> String {
    let bytes: Vec<u8> = array.iter().map(|&c| c as u8).collect();
    let text = CStr::from_bytes_until_nul(&bytes).map_or(&bytes[..], CStr::to_bytes);
    String::from_utf8_lossy(text).into_owned()
}

impl fmt::Display for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Solo => f.write_str("solo"),
            Self::Host => f.write_str("hosting"),
            Self::Joined { host } => write!(f, "joined {host}"),
            Self::Other(role) => write!(f, "role {role}"),
        }
    }
}
