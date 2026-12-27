//! The listeners that `#[on(...)]` marks and the content that `#[register]` marks. Each is an entry of [`LISTENERS`] or
//! [`CONTENT`], which the linker puts together from all the crates in the mod's DLL.

use std::fmt::Display;
use std::panic::resume_unwind;
use std::sync::Arc;

use crate::content::{Content, Definition};
use crate::event::{Spawn, Stratagem, WeaponChange};
use crate::id::{ResourceId, StratagemId};
use crate::panics::catch;
use crate::{Context, Error, Game, Init, Loader, Mod};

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
    /// Its place among those of the line.
    pub index: u32,
    /// Whether the mod loads without it when it is refused.
    pub optional: bool,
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

/// The mod that a listener takes, `Self`, where the event has a `C`.
#[diagnostic::on_unimplemented(
    message = "this event has a `&Mod<{C}>` for its listeners, not a `&Mod<{Self}>`",
    label = "a listener of another event, or on another thread"
)]
pub trait ListensIn<C: Context>: Context {
    /// What calls the function when the event does.
    fn listener(hf: &Mod<Init>, call: impl Fn(&Mod<Self>) + Send + Sync + 'static) -> Result<Call<C>, Error>
    where
        Self: Sized;
}

type Call<C> = Box<dyn Fn(&Mod<C>) + Send + Sync>;

impl<C: Context> ListensIn<C> for C {
    fn listener(_: &Mod<Init>, call: impl Fn(&Mod<C>) + Send + Sync + 'static) -> Result<Call<C>, Error> {
        Ok(Box::new(call))
    }
}

/// On the game's thread, in its next update.
impl ListensIn<Loader> for Game {
    fn listener(hf: &Mod<Init>, call: impl Fn(&Mod<Game>) + Send + Sync + 'static) -> Result<Call<Loader>, Error> {
        let queue = hf.game_queue()?;
        let call = Arc::new(call);
        Ok(Box::new(move |_| {
            let call = call.clone();
            queue.run(move |hf| call(hf));
        }))
    }
}

/// An event about something that can be the mod's own content, for `#[on(..., of = ...)]`.
#[diagnostic::on_unimplemented(
    message = "`{Self}` does not say which `{Id}` it is about",
    label = "`of = ...` is for events such as `spawn`, `stratagem` and `weapon`"
)]
pub trait About<Id> {
    /// What it is about.
    fn about(&self) -> Option<Id>;
}

impl About<ResourceId> for Spawn {
    fn about(&self) -> Option<ResourceId> {
        self.resource
    }
}

impl About<StratagemId> for Stratagem {
    fn about(&self) -> Option<StratagemId> {
        Some(self.id)
    }
}

/// What the player now holds.
impl About<ResourceId> for WeaponChange {
    fn about(&self) -> Option<ResourceId> {
        self.now.resource
    }
}

/// Whether the event is about this content of the mod's.
pub fn is_of<Id: Copy + PartialEq + 'static, T: Content<Id> + Definition<Id>>(
    hf: &Mod<impl Context>,
    event: &impl About<Id>,
    content: &T,
) -> bool {
    event.about().is_some_and(|id| hf.id_of(content) == Some(id))
}

impl Listener {
    /// The function of a listener that takes nothing but the mod.
    pub fn alone<C: Context, D: ListensIn<C>, T: Outcome + 'static>(
        &'static self,
        hf: &Mod<Init>,
        function: fn(&Mod<D>) -> T,
    ) -> Result<Call<C>, Error> {
        D::listener(hf, move |hf| self.call(hf, || function(hf)))
    }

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
    content.sort_unstable_by_key(|content| (content.module, content.line, content.index, content.name));
    for Registered { module, name, line, index: _, optional, add } in content {
        match add(hf) {
            Err(error) if *optional => hf.log(format_args!("{module}::{name} (line {line}) was not added: {error}")),
            added => added.map_err(|error| format!("{module}::{name} (line {line}): {error}"))?,
        }
    }
    let mut listeners: Vec<_> = LISTENERS.iter().collect();
    listeners.sort_unstable_by_key(|listener| (listener.module, listener.line, listener.function));
    for Listener { module, function, line, register } in listeners {
        register(hf).map_err(|error| format!("{module}::{function} (line {line}): {error}"))?;
    }
    Ok(())
}
