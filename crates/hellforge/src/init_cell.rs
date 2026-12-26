use std::any::type_name;
use std::fmt;
use std::ops::Deref;
use std::panic::Location;
use std::sync::OnceLock;

use crate::{Init, Mod};

/// A `static` that the init function sets, for what cannot be made before: a [`GameQueue`](crate::GameQueue), settings
/// read from a file, an id HellForge gave out.
///
/// Listeners read it as if it were the value.
///
/// ```
/// use hellforge::event::Kill;
/// use hellforge::{Game, GameQueue, Init, InitCell, Mod, Result, on};
///
/// static QUEUE: InitCell<GameQueue> = InitCell::new();
///
/// #[hellforge::mod_entry]
/// fn init(hf: &Mod<Init>) -> Result {
///     QUEUE.set(hf, hf.game_queue()?);
///     Ok(())
/// }
///
/// #[on(kill)]
/// fn killed(_: &Mod<Game>, _: &Kill) {
///     QUEUE.run(|hf| hf.log("one update later"));
/// }
/// # fn main() {}
/// ```
///
/// Only the init function can set it, and [`#[on(...)]`](macro@crate::on) listeners are registered after that, so they
/// always find it set if init does so on every path. Reading it before is a panic that says which cell it was;
/// [`get`](Self::get) does not panic.
///
/// The value does not change after that. For what does, use an atomic, or a lock, which can also be the value here. What
/// a `const` can start with, such as a counter, needs no `InitCell`.
///
/// Inside is a [`OnceLock`]: a read is the load of a flag, a branch that is never taken, and the value itself.
pub struct InitCell<T> {
    value: OnceLock<T>,
    /// Where the `static` is, which a cell can know and its name it cannot.
    declared: &'static Location<'static>,
}

impl<T> InitCell<T> {
    /// A cell that is not set yet.
    #[track_caller]
    #[expect(clippy::new_without_default, reason = "a `static` cannot call `default`")]
    pub const fn new() -> Self {
        Self { value: OnceLock::new(), declared: Location::caller() }
    }

    /// Sets the value, once.
    ///
    /// # Panics
    ///
    /// When it is set already. In the init function that keeps the mod from loading, and the log says why.
    #[track_caller]
    pub fn set(&self, _: &Mod<Init>, value: T) {
        if self.value.set(value).is_err() {
            panic!("{} is set twice", self.name());
        }
    }

    /// The value, or `None` when it is not set.
    pub fn get(&self) -> Option<&T> {
        self.value.get()
    }
}

impl<T> Deref for InitCell<T> {
    type Target = T;

    /// # Panics
    ///
    /// When it is not set.
    #[track_caller]
    fn deref(&self) -> &T {
        match self.value.get() {
            Some(value) => value,
            None => self.not_set(),
        }
    }
}

impl<T> InitCell<T> {
    /// Apart, so that a read compiles to little.
    #[cold]
    #[inline(never)]
    #[track_caller]
    fn not_set(&self) -> ! {
        panic!("{} is read before the init function set it", self.name())
    }

    fn name(&self) -> String {
        format!("the InitCell<{}> at {}:{}", type_name::<T>(), self.declared.file(), self.declared.line())
    }
}

impl<T: fmt::Debug> fmt::Debug for InitCell<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("InitCell").field(&self.get()).finish()
    }
}
