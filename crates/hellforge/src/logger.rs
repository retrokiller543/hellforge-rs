//! What the `log` and `tracing` macros write goes to the mod's log.

use std::fmt::Display;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};

use hellforge_sys::HfMod;
use log::LevelFilter;

use crate::Mod;
use crate::module::{LogFn, write_log};

/// The mod's log. Its entry is null until installed.
static LOG: OnceLock<LogFn> = OnceLock::new();
static MOD: AtomicPtr<HfMod> = AtomicPtr::new(std::ptr::null_mut());

/// Sends what the macros write to this mod's log.
///
/// The loader can set the same DLL up again while the game runs, maybe as another entry: the macros then write to that
/// one, from the default level again.
pub(crate) fn install(hf: &Mod) {
    let (log, raw) = hf.log_target();
    // The loader has one log function for the whole session.
    LOG.get_or_init(|| log);
    MOD.store(raw, Ordering::Release);
    backend::install();
    log::set_max_level(LevelFilter::Info);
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
                super::write(format_args!("{:>5} {}: {}", record.level(), record.target(), record.args()));
            }
        }

        /// Each line is written when it is logged.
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
            super::write(String::from_utf8_lossy(event));
            Ok(event.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
}
