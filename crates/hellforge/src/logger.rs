//! What the `log` and `tracing` macros write goes to the mod's log, through a queue.
//!
//! HellForge writes each line to the file in the call that logs it. Here the call only queues the line, and Windows'
//! thread pool writes it. A thread of the mod's own would keep HellForge from taking the mod out of a running game.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError, TryLockError};
use std::time::{Duration, Instant};

use hellforge_sys::{HF_EVENT_SESSION_END, HfEvent, HfMod};
use log::LevelFilter;

use crate::Mod;
use crate::module::{LogFn, api_fn, write_log};

/// The mod's log. Its entry is null until installed.
static LOG: OnceLock<LogFn> = OnceLock::new();
static MOD: AtomicPtr<HfMod> = AtomicPtr::new(std::ptr::null_mut());

/// Whether lines skip the queue: before it is set up, where nothing would say that the session ends, and after its end.
static DIRECT: AtomicBool = AtomicBool::new(true);
static QUEUE: Mutex<Queue> = Mutex::new(Queue { messages: VecDeque::new(), dropped: 0, scheduled: false });
/// Held to take a message and write it, so that they are written in order. Taken before `QUEUE`.
static WRITING: Mutex<()> = Mutex::new(());

const CAPACITY: usize = 8192;

/// How long the session's end waits for each lock.
const PATIENCE: Duration = Duration::from_millis(250);

struct Queue {
    messages: VecDeque<String>,
    /// Messages that found the queue full since the log last said so.
    dropped: u64,
    /// Whether the thread pool was asked to write, and has not emptied the queue since.
    scheduled: bool,
}

impl Queue {
    /// Queues the message, an urgent one also when the queue is full. Returns whether the thread pool must be asked to
    /// write.
    fn push(&mut self, message: String, urgent: bool) -> bool {
        if self.messages.len() >= CAPACITY && !urgent {
            self.dropped += 1;
        } else {
            if let Some(notice) = self.dropped_notice() {
                self.messages.push_back(notice);
            }
            self.messages.push_back(message);
        }
        !std::mem::replace(&mut self.scheduled, true)
    }

    fn pop(&mut self) -> Option<String> {
        let message = self.messages.pop_front().or_else(|| self.dropped_notice());
        self.scheduled &= message.is_some();
        message
    }

    fn dropped_notice(&mut self) -> Option<String> {
        let dropped = std::mem::take(&mut self.dropped);
        (dropped > 0).then(|| format!(" WARN hellforge: {dropped} messages were dropped: too many at once"))
    }
}

/// Sends what the macros write to this mod's log.
///
/// The loader can set the same DLL up again while the game runs, maybe as another entry: the macros then write to that
/// one, from the default level again.
pub(crate) fn install(hf: &Mod) {
    let (log, raw) = hf.log_target();
    // The loader has one log function for the whole session.
    LOG.get_or_init(|| log);
    MOD.store(raw, Ordering::Release);
    // Before the mod can listen, so that this hears of the session's end first and the mod's own listener can log.
    DIRECT.store(false, Ordering::Release);
    let hears_the_end = hf.sdk_version() >= 16
        && api_fn!(hf, on).is_some_and(|on| {
            // SAFETY: the loader's function, with this mod, and a callback that uses none of its arguments.
            unsafe { on(raw, HF_EVENT_SESSION_END, Some(session_end), std::ptr::null_mut()) == 0 }
        });
    if !hears_the_end {
        DIRECT.store(true, Ordering::Release);
    }
    backend::install();
    log::set_max_level(LevelFilter::Info);
}

/// Logs a message. One that must not be lost is written before this returns.
fn log_message(message: impl Display, urgent: bool) {
    if DIRECT.load(Ordering::Acquire) {
        return write(message);
    }
    // Formatted before the lock: it runs the mod's code.
    let message = message.to_string();
    let schedule = lock(&QUEUE).push(message, urgent);
    if urgent || (schedule && !pool::submit(write_queue)) {
        flush();
    }
}

/// Writes what is queued now.
pub(crate) fn flush() {
    // At the session's end, a lock may be one that a dead thread held.
    if DIRECT.load(Ordering::Acquire) {
        return;
    }
    let queued = lock(&QUEUE).messages.len();
    // Also when nothing is queued: another thread may still be writing the last message.
    for _ in 0..=queued {
        if !write_next() {
            break;
        }
    }
}

/// Writes until the queue is empty, on the thread pool.
fn write_queue() {
    while write_next() {}
}

/// Writes the oldest message, or returns false when there is none.
fn write_next() -> bool {
    let _writing = lock(&WRITING);
    let message = lock(&QUEUE).pop();
    message.map(write).is_some()
}

/// Writes what is left. From here on, lines are written by the call that logs them.
///
/// When the game quits by itself, this runs with every other thread already ended by Windows, and one of them may have
/// held a lock. So no wait is without a limit, and at most the one message that thread was writing is lost.
unsafe extern "C" fn session_end(_: *mut HfMod, _: HfEvent, _: *mut c_void) {
    DIRECT.store(true, Ordering::Release);
    // Without it, the lines may only be out of order.
    let _writing = lock_within(&WRITING, PATIENCE);
    while let Some(message) = lock_within(&QUEUE, PATIENCE).and_then(|mut queue| queue.pop()) {
        write(message);
    }
}

/// The queue holds no broken state if a thread panics, so a poisoned lock is as good.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn lock_within<T>(mutex: &Mutex<T>, limit: Duration) -> Option<MutexGuard<'_, T>> {
    let start = Instant::now();
    loop {
        match mutex.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) if start.elapsed() >= limit => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(1)),
        }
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

/// The process's thread pool. Its threads are Windows' and not the mod's, and end by themselves.
#[cfg(windows)]
mod pool {
    use std::ffi::{c_int, c_void};
    use std::ptr;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn TrySubmitThreadpoolCallback(
            callback: unsafe extern "system" fn(*mut c_void, *mut c_void),
            context: *mut c_void,
            environment: *mut c_void,
        ) -> c_int;
    }

    /// Runs the task on another thread soon, or returns false.
    pub fn submit(task: fn()) -> bool {
        unsafe extern "system" fn run(_: *mut c_void, context: *mut c_void) {
            // SAFETY: the `fn()` that `submit` passed.
            let task: fn() = unsafe { std::mem::transmute(context) };
            let _ = crate::panics::catch(task);
        }
        // SAFETY: the callback gets the context it expects, and HellForge keeps a mod's DLL loaded for the session.
        unsafe { TrySubmitThreadpoolCallback(run, task as *mut c_void, ptr::null_mut()) != 0 }
    }
}

/// For the tests on other systems.
#[cfg(not(windows))]
mod pool {
    pub fn submit(task: fn()) -> bool {
        std::thread::Builder::new().spawn(task).is_ok()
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
                let line = format_args!("{:>5} {}: {}", record.level(), record.target(), record.args());
                super::log_message(line, record.level() == log::Level::Error);
            }
        }

        fn flush(&self) {
            super::flush();
        }
    }
}

#[cfg(feature = "tracing")]
mod backend {
    use std::io;

    use tracing_log::{AsLog, LogTracer};
    use tracing_subscriber::filter::dynamic_filter_fn;
    use tracing_subscriber::fmt::MakeWriter;
    use tracing_subscriber::layer::{Layer, SubscriberExt};
    use tracing_subscriber::{fmt, registry};

    pub fn install() {
        // `log`'s level is the one level: unlike a subscriber's, it can be changed at any time.
        let level = dynamic_filter_fn(|metadata, _| metadata.level().as_log() <= log::max_level());
        // HellForge writes the time itself.
        let lines = fmt::layer().with_writer(Lines).with_ansi(false).without_time().with_filter(level);
        // Both fail when they are installed already.
        let _ = tracing::subscriber::set_global_default(registry().with(lines));
        let _ = LogTracer::init();
    }

    struct Lines;

    impl MakeWriter<'_> for Lines {
        type Writer = Line;

        fn make_writer(&self) -> Line {
            Line { urgent: false }
        }

        fn make_writer_for(&self, metadata: &tracing::Metadata<'_>) -> Line {
            Line { urgent: *metadata.level() == tracing::Level::ERROR }
        }
    }

    /// The subscriber formats an event whole, then writes it at once.
    struct Line {
        urgent: bool,
    }

    impl io::Write for Line {
        fn write(&mut self, event: &[u8]) -> io::Result<usize> {
            super::log_message(String::from_utf8_lossy(event), self.urgent);
            Ok(event.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
