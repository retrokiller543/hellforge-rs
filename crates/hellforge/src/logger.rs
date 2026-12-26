//! What the `log` and `tracing` macros write goes to the mod's log, through `tracing-appender`'s queue and thread.

use std::ffi::c_void;
use std::fmt::Display;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

use hellforge_sys::{HF_EVENT_SESSION_END, HfEvent, HfMod};
use log::LevelFilter;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};

use crate::module::{LogFn, api_fn, process_is_exiting, write_log};
use crate::panics::catch;
use crate::{Init, Mod};

/// The mod's log. Its entry is null until installed.
static LOG: OnceLock<LogFn> = OnceLock::new();
static MOD: AtomicPtr<HfMod> = AtomicPtr::new(std::ptr::null_mut());

static QUEUE: OnceLock<NonBlocking> = OnceLock::new();
/// Dropping it writes out the queue and ends the thread, which is the only way to flush.
static GUARD: Mutex<Option<WorkerGuard>> = Mutex::new(None);
/// Set once the thread has ended: lines are then written by the call that logs them.
static ENDED: AtomicBool = AtomicBool::new(false);

/// Sends what the macros write to this mod's log.
///
/// The loader can set the same DLL up again while the game runs, maybe as another entry: the macros then write to that
/// one, from the default level again.
pub(crate) fn install(hf: &Mod<Init>) {
    let (log, raw) = hf.log_target();
    // The loader has one log function for the whole session.
    LOG.get_or_init(|| log);
    MOD.store(raw, Ordering::Release);
    // It panics when Windows gives it no thread. Lines are then written directly.
    let _ = catch(|| {
        QUEUE.get_or_init(|| {
            let (queue, guard) = tracing_appender::non_blocking(ModLog);
            *GUARD.lock().unwrap_or_else(PoisonError::into_inner) = Some(guard);
            queue
        });
    });
    // Before the mod can listen, so that lines from its own listener for the session's end are written.
    if hf.sdk_version() >= 16
        && let Some(on) = api_fn!(hf, on)
    {
        // SAFETY: the loader's function, with this mod, and a callback that uses none of its arguments. A refusal only
        // means that the last lines may be lost.
        unsafe { on(raw, HF_EVENT_SESSION_END, Some(session_end), std::ptr::null_mut()) };
    }
    backend::install();
    log::set_max_level(LevelFilter::Info);
}

/// Queues a message.
fn log_message(message: &str) {
    match QUEUE.get() {
        // It drops the message when the queue is full, and never fails.
        Some(queue) if !ENDED.load(Ordering::Acquire) => _ = queue.clone().write_all(message.as_bytes()),
        _ => write(message),
    }
}

/// Writes out the queue. From here on, lines are written by the call that logs them.
unsafe extern "C" fn session_end(_: *mut HfMod, _: HfEvent, _: *mut c_void) {
    ENDED.store(true, Ordering::Release);
    let guard = GUARD.lock().unwrap_or_else(PoisonError::into_inner).take();
    if process_is_exiting() {
        // Windows has ended the thread, so the guard would wait for it in vain.
        std::mem::forget(guard);
    } else {
        // It waits 1.1 seconds at most, of the 2 the session's end has.
        let _ = catch(|| drop(guard));
    }
}

/// What the queue's thread writes to.
struct ModLog;

impl Write for ModLog {
    /// Gets each queued message whole.
    fn write(&mut self, message: &[u8]) -> io::Result<usize> {
        write(String::from_utf8_lossy(message));
        Ok(message.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn write(message: impl Display) {
    let raw = MOD.load(Ordering::Acquire);
    if let Some(&log) = LOG.get()
        && !raw.is_null()
    {
        // SAFETY: the loader's function and its entry for this mod. The loader keeps both, and the entry's log, for the
        // session, even after the mod is taken out of the running game.
        unsafe { write_log(log, raw, message) }
    }
}

#[cfg(not(feature = "tracing"))]
mod backend {
    use log::{Log, Metadata, Record};

    struct Logger;

    pub fn install() {
        // It fails when it is installed already.
        let _ = log::set_logger(&Logger);
    }

    impl Log for Logger {
        fn enabled(&self, metadata: &Metadata<'_>) -> bool {
            metadata.level() <= log::max_level()
        }

        fn log(&self, record: &Record<'_>) {
            if self.enabled(record.metadata()) {
                // As tracing's lines. HellForge writes the time itself.
                super::log_message(&format!("{:>5} {}: {}", record.level(), record.target(), record.args()));
            }
        }

        /// Only the session's end can flush the queue.
        fn flush(&self) {}
    }
}

#[cfg(feature = "tracing")]
mod backend {
    use std::io;

    use tracing_log::{AsLog, LogTracer};
    use tracing_subscriber::filter::dynamic_filter_fn;
    use tracing_subscriber::layer::{Layer, SubscriberExt};
    use tracing_subscriber::{fmt, registry};

    pub fn install() {
        // `log`'s level is the one level: unlike a subscriber's, it can be changed at any time.
        let level = dynamic_filter_fn(|metadata, _| metadata.level().as_log() <= log::max_level());
        // HellForge writes the time itself.
        let lines = fmt::layer().with_writer(|| Lines).with_ansi(false).without_time().with_filter(level);
        // Both fail when they are installed already.
        let _ = tracing::subscriber::set_global_default(registry().with(lines));
        let _ = LogTracer::init();
    }

    /// The subscriber formats an event whole, then writes it at once.
    struct Lines;

    impl io::Write for Lines {
        fn write(&mut self, event: &[u8]) -> io::Result<usize> {
            super::log_message(&String::from_utf8_lossy(event));
            Ok(event.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
