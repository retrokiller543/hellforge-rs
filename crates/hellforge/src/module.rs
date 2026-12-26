use std::borrow::Cow;
use std::ffi::{CStr, CString, c_char};
use std::fmt::{self, Display};
use std::mem::offset_of;
use std::path::PathBuf;
use std::ptr::NonNull;

use hellforge_sys::{HfApi, HfMod};

pub(crate) type LogFn = unsafe extern "C" fn(*mut HfMod, *const c_char, ...);
type BuildIdFn = unsafe extern "C" fn() -> *const c_char;
type ModTextFn = unsafe extern "C" fn(*mut HfMod) -> *const c_char;

/// This mod, as HellForge knows it.
///
/// It is lent to the mod's code for the length of a call and stays on its thread.
pub struct Mod {
    raw: NonNull<HfMod>,
    sdk_version: u32,
    log: LogFn,
    build_id: BuildIdFn,
    mod_id: ModTextFn,
    mod_folder: ModTextFn,
}

impl Mod {
    /// Takes the loader's pointers, or `None` when they are null or the table lacks what every SDK version has.
    ///
    /// # Safety
    ///
    /// `api` is null, or points to a table of at least its own `size` bytes whose functions are the SDK's. `raw` is
    /// null, or the mod the loader is calling. Both stay valid for as long as the `Mod` is used, on the thread the
    /// loader called.
    pub(crate) unsafe fn from_raw(api: *const HfApi, raw: *mut HfMod) -> Option<Self> {
        let raw = NonNull::new(raw)?;
        if api.is_null() {
            return None;
        }
        // An older loader's table is shorter than `HfApi`, so no reference to the whole of it is ever made.
        // SAFETY: every table starts with its version and size.
        let (sdk_version, size) = unsafe { ((*api).version, (*api).size) };
        if (size as usize) < offset_of!(HfApi, on) {
            return None;
        }
        // SAFETY: these fields all come before `on`, so they are within the table's size.
        let (log, build_id, mod_id, mod_folder) =
            unsafe { ((*api).log, (*api).build_id, (*api).mod_id, (*api).mod_folder) };
        Some(Self { raw, sdk_version, log: log?, build_id: build_id?, mod_id: mod_id?, mod_folder: mod_folder? })
    }

    /// Writes to the mod's own log, `mod-<id>.log` in the session's log folder.
    ///
    /// The `log` macros write there too, with a level and from any thread ([Logging](crate#logging)).
    ///
    /// Each line of the message is a line of the log, which HellForge cuts at about 1,000 bytes.
    ///
    /// ```
    /// # fn example(hf: &hellforge::Mod) {
    /// hf.log("loaded");
    /// hf.log(format_args!("game build {}", hf.game_build()));
    /// # }
    /// ```
    pub fn log(&self, message: impl Display) {
        // SAFETY: the loader's own function and this mod.
        unsafe { write_log(self.log, self.raw.as_ptr(), message) }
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

impl fmt::Debug for Mod {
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
    for line in message.to_string().lines() {
        // C text ends at the first NUL.
        let line = CString::new(line.replace('\0', "\u{FFFD}")).expect("the NULs are replaced");
        // SAFETY: a printf-style function, called with its mod and the one string its format asks for. The message is
        // never the format, so a `%` in it is only text.
        unsafe { log(raw, c"%s".as_ptr(), line.as_ptr()) }
    }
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
