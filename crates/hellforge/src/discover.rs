//! The listeners that `#[on(...)]` marks and the content that `#[register]` marks. Each is an entry of [`LISTENERS`] or
//! [`CONTENT`], which the linker puts together from all the crates in the mod's DLL.

use std::fmt::Display;
use std::panic::resume_unwind;

use crate::panics::catch;
use crate::{Context, Error, Init, Mod};

/// A function with `#[on(...)]`.
pub struct Listener {
    /// The path of the module it is in.
    pub module: &'static str,
    /// Its name.
    pub function: &'static str,
    /// Where in its file the macro is.
    pub line: u32,
    /// Calls the event's method with it.
    pub register: fn(&Mod<Init>) -> Result<(), Error>,
}

/// In no order: it differs between builds.
#[linkme::distributed_slice]
pub static LISTENERS: [Listener];

/// A type with `#[register]`.
pub struct Registered {
    /// The path of the module it is in.
    pub module: &'static str,
    /// The type, as the source has it.
    pub name: &'static str,
    /// Where in its file the macro is.
    pub line: u32,
    /// Adds it.
    pub add: fn(&Mod<Init>) -> Result<(), Error>,
}

/// In no order, as `LISTENERS`.
#[linkme::distributed_slice]
pub static CONTENT: [Registered];

/// What a listener returns: nothing or a `Result<(), E>`.
#[diagnostic::on_unimplemented(
    message = "a listener returns nothing or a `Result<(), E>` whose error implements `Display`, not `{Self}`",
    label = "this listener's return type"
)]
pub trait Outcome {
    /// Why it failed, if it did.
    fn failure(self) -> Option<String>;
}

impl Outcome for () {
    fn failure(self) -> Option<String> {
        None
    }
}

impl<E: Display> Outcome for Result<(), E> {
    fn failure(self) -> Option<String> {
        self.err().map(|error| error.to_string())
    }
}

impl Listener {
    /// Runs the function for an event. Its error is logged, and a panic goes on with the function's name in it, for
    /// what called the listener to log.
    pub fn call<C: Context, T: Outcome>(&self, hf: &Mod<C>, function: impl FnOnce() -> T) {
        match catch(|| function().failure()) {
            Ok(None) => {}
            Ok(Some(error)) => self.log(hf, &error),
            // Not a new panic, which would be reported twice.
            Err(panic) => resume_unwind(Box::new(format!("{}::{}: {panic}", self.module, self.function))),
        }
    }

    /// Through the logger where there is one: events can come every frame, and it does not wait for the disk.
    #[cfg(feature = "log")]
    fn log(&self, _: &Mod<impl Context>, error: &str) {
        log::error!(target: self.module, "{}: {error}", self.function);
    }

    #[cfg(not(feature = "log"))]
    fn log(&self, hf: &Mod<impl Context>, error: &str) {
        hf.log(format_args!("{}::{}: {error}", self.module, self.function));
    }
}

/// Adds the content and then the listeners, each in an order that is the same in every build: HellForge numbers content as
/// it comes, and the numbers must agree in co-op. The error says which one failed.
pub(crate) fn register(hf: &Mod<Init>) -> Result<(), String> {
    let mut content: Vec<_> = CONTENT.iter().collect();
    content.sort_unstable_by_key(|content| (content.module, content.line, content.name));
    for Registered { module, name, line, add } in content {
        add(hf).map_err(|error| format!("{module}::{name} (line {line}): {error}"))?;
    }
    let mut listeners: Vec<_> = LISTENERS.iter().collect();
    listeners.sort_unstable_by_key(|listener| (listener.module, listener.line, listener.function));
    for Listener { module, function, line, register } in listeners {
        register(hf).map_err(|error| format!("{module}::{function} (line {line}): {error}"))?;
    }
    Ok(())
}
