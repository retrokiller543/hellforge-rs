use std::borrow::Cow;
use std::ffi::{CStr, CString, c_char};
use std::fmt::{self, Display};
use std::marker::PhantomData;
use std::mem::offset_of;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Mutex, PoisonError};

use hellforge_sys::{HfApi, HfMod};

use crate::{Context, Error, Init};

pub(crate) type LogFn = unsafe extern "C" fn(*mut HfMod, *const c_char, ...);
type BuildIdFn = unsafe extern "C" fn() -> *const c_char;
type ModTextFn = unsafe extern "C" fn(*mut HfMod) -> *const c_char;

/// A function of the loader's table, or `None` when this loader's table ends before it.
macro_rules! api_fn {
    ($hf:expr, $field:ident) => {{
        let hf: &$crate::Mod<_> = $hf;
        if hf.has_field(::std::mem::offset_of!(::hellforge_sys::HfApi, $field)) {
            // SAFETY: the field is within the table, which lasts for the session.
            unsafe { (*hf.api().as_ptr()).$field }
        } else {
            None
        }
    }};
}
pub(crate) use api_fn;

/// This mod, as HellForge knows it.
///
/// It is lent to the mod's code for the length of a call, and stays on that call's thread. `C` says where that code runs,
/// and so what it can do: [`Init`] for the init function, [`Game`](crate::Game) for code on the game's thread, and
/// [`Loader`](crate::Loader) for listeners of load events. A function that takes any of them is generic over [`Context`].
pub struct Mod<C: Context> {
    raw: NonNull<HfMod>,
    api: NonNull<HfApi>,
    api_size: usize,
    sdk_version: u32,
    log: LogFn,
    build_id: BuildIdFn,
    mod_id: ModTextFn,
    mod_folder: ModTextFn,
    context: PhantomData<C>,
}

impl Mod<Init> {
    /// Takes the loader's pointers, or `None` when they are null or the table lacks what every SDK version has.
    ///
    /// # Safety
    ///
    /// `api` is null, or points to a table of at least its own `size` bytes whose functions are the SDK's. `raw` is
    /// null, or the mod whose init function the loader is calling. Both stay valid for as long as the `Mod` is used, on the thread the
    /// loader called.
    pub(crate) unsafe fn from_raw(api: *const HfApi, raw: *mut HfMod) -> Option<Self> {
        let raw = NonNull::new(raw)?;
        let api = NonNull::new(api.cast_mut())?;
        let table = api.as_ptr();
        // An older loader's table is shorter than `HfApi`, so no reference to the whole of it is ever made.
        // SAFETY: every table starts with its version and size.
        let (sdk_version, size) = unsafe { ((*table).version, (*table).size as usize) };
        if size < offset_of!(HfApi, on) {
            return None;
        }
        // SAFETY: these fields all come before `on`, so they are within the table's size.
        let (log, build_id, mod_id, mod_folder) =
            unsafe { ((*table).log, (*table).build_id, (*table).mod_id, (*table).mod_folder) };
        Some(Self {
            raw,
            api,
            api_size: size,
            sdk_version,
            log: log?,
            build_id: build_id?,
            mod_id: mod_id?,
            mod_folder: mod_folder?,
            context: PhantomData,
        })
    }
}

impl<C: Context> Mod<C> {
    /// The same mod, for a listener to keep. HellForge's pointers last for the session.
    ///
    /// # Safety
    ///
    /// What only a `Mod<D>` can do is used only where `D` says, on the thread that calls the listener.
    pub(crate) unsafe fn for_listener<D: Context>(&self) -> Mod<D> {
        let Self { raw, api, api_size, sdk_version, log, build_id, mod_id, mod_folder, context: _ } = *self;
        Mod { raw, api, api_size, sdk_version, log, build_id, mod_id, mod_folder, context: PhantomData }
    }

    pub(crate) fn raw(&self) -> NonNull<HfMod> {
        self.raw
    }

    pub(crate) fn api(&self) -> NonNull<HfApi> {
        self.api
    }

    /// Whether the loader's table is long enough to hold the function at this offset.
    pub(crate) fn has_field(&self, offset: usize) -> bool {
        self.api_size >= offset + size_of::<Option<LogFn>>()
    }

    /// Writes to the mod's own log, `mod-<id>.log` in the session's log folder.
    ///
    /// The line is written before this returns, so it may come before one a logging macro queued just earlier. In code that
    /// runs often, use those macros: they do not wait for the disk ([Logging](crate#logging)).
    ///
    /// Each line of the message is a line of the log, which HellForge cuts at about 1,000 bytes.
    ///
    /// ```
    /// # fn example(hf: &hellforge::Mod<hellforge::Init>) {
    /// hf.log("loaded");
    /// hf.log(format_args!("game build {}", hf.game_build()));
    /// # }
    /// ```
    pub fn log(&self, message: impl Display) {
        // SAFETY: the loader's own function and this mod.
        unsafe { write_log(self.log, self.raw.as_ptr(), message) }
    }

    /// Shows the player one line about the mod, such as `waiting for a mission`: on its row of the launcher's Mods page, during
    /// the session and after it. It stays until the next one, and an empty one clears it.
    ///
    /// HellForge cuts it at 191 bytes, and writes each new one to the mod's log. Needs mod SDK 16.
    ///
    /// ```
    /// # fn example(hf: &hellforge::Mod<hellforge::Game>, kills: u32) -> Result<(), hellforge::Error> {
    /// hf.set_status(format_args!("{kills} kills in this mission"))
    /// # }
    /// ```
    pub fn set_status(&self, status: impl Display) -> Result<(), Error> {
        let set_status = self.require("set_status", 16, api_fn!(self, set_status))?;
        let status = CString::new(status.to_string().replace('\0', "\u{FFFD}")).expect("the NULs are replaced");
        // SAFETY: the loader's function, with this mod and a C string, which it copies under a lock of its own. Any thread
        // may call it.
        unsafe { set_status(self.raw.as_ptr(), status.as_ptr()) };
        Ok(())
    }

    /// What [`write_log`] takes.
    #[cfg(feature = "log")]
    pub(crate) fn log_target(&self) -> (LogFn, *mut HfMod) {
        (self.log, self.raw.as_ptr())
    }

    /// The mod SDK version of the running HellForge.
    pub fn sdk_version(&self) -> u32 {
        self.sdk_version
    }

    /// The game build this HellForge supports, such as `25480438`.
    pub fn game_build(&self) -> Cow<'_, str> {
        // SAFETY: the function takes nothing, and its text lasts for the session.
        unsafe { text((self.build_id)()) }
    }

    /// The mod's id from its manifest, such as `yourname.my-mod`.
    pub fn id(&self) -> Cow<'_, str> {
        // SAFETY: `raw` is this mod, and its id lasts as long as it does.
        unsafe { text((self.mod_id)(self.raw.as_ptr())) }
    }

    /// The mod's folder, where its manifest is.
    pub fn folder(&self) -> PathBuf {
        // SAFETY: `raw` is this mod, and its folder's text lasts as long as it does.
        PathBuf::from(unsafe { text((self.mod_folder)(self.raw.as_ptr())) }.into_owned())
    }
}

impl<C: Context> fmt::Debug for Mod<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Mod").field("id", &self.id()).field("sdk_version", &self.sdk_version).finish_non_exhaustive()
    }
}

/// Writes each line of the message to a mod's log.
///
/// # Safety
///
/// `log` is the loader's log function and `raw` one of its mods. Any thread may call it (HellForge's
/// docs/modding/hooks.md, "Threads").
pub(crate) unsafe fn write_log(log: LogFn, raw: *mut HfMod, message: impl Display) {
    /// The loader counts on Windows to append each line whole. Wine does not: of two lines written at the same moment,
    /// one can overwrite the other.
    static WRITING: Mutex<()> = Mutex::new(());

    // Formatted before the lock: it runs the mod's code.
    let message = message.to_string();
    // While the process exits, this is the only thread, and an ended one may have held the lock.
    let _writing = (!process_is_exiting()).then(|| WRITING.lock().unwrap_or_else(PoisonError::into_inner));
    for line in message.lines() {
        // C text ends at the first NUL.
        let line = CString::new(line.replace('\0', "\u{FFFD}")).expect("the NULs are replaced");
        // SAFETY: a printf-style function, called with its mod and the one string its format asks for. The message is
        // never the format, so a `%` in it is only text.
        unsafe { log(raw, c"%s".as_ptr(), line.as_ptr()) }
    }
}

/// Whether the game is quitting by itself, with every other thread already ended.
#[cfg(windows)]
pub(crate) fn process_is_exiting() -> bool {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlDllShutdownInProgress() -> u8;
    }
    // SAFETY: it only reads a flag.
    unsafe { RtlDllShutdownInProgress() != 0 }
}

/// For the tests on other systems.
#[cfg(not(windows))]
pub(crate) fn process_is_exiting() -> bool {
    false
}

/// The loader's UTF-8 text; empty for null.
///
/// # Safety
///
/// `text` is null or a NUL-terminated string that lasts for `'a`.
unsafe fn text<'a>(text: *const c_char) -> Cow<'a, str> {
    if text.is_null() {
        return Cow::Borrowed("");
    }
    // SAFETY: the caller's promise.
    unsafe { CStr::from_ptr(text) }.to_string_lossy()
}
