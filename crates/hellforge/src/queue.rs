use std::fmt;
use std::mem;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crate::panics::catch;
use crate::{Error, Game, Init, Mod};

type Task = Box<dyn FnOnce(&Mod<Game>) + Send>;

/// Runs code on the game thread, from any thread. Clones share one queue.
///
/// ```
/// use hellforge::{GameQueue, Init, InitCell, Loader, Mod, Result, on};
///
/// static QUEUE: InitCell<GameQueue> = InitCell::new();
///
/// #[hellforge::mod_entry]
/// fn init(hf: &Mod<Init>) -> Result {
///     QUEUE.set(hf, hf.game_queue()?);
///     Ok(())
/// }
///
/// #[on(entities_ready)]
/// fn ready(_: &Mod<Loader>) {
///     // This is HellForge's thread.
///     QUEUE.run(|game| game.log(format_args!("{:?}", game.game_state())));
/// }
/// # fn main() {}
/// ```
#[derive(Clone, Default)]
pub struct GameQueue(Arc<Mutex<Vec<Task>>>);

impl GameQueue {
    /// Runs the task in the next game update, after those queued before it. It does not wait for the task.
    ///
    /// On the game thread this also puts the task off to the next update, such as to change something once the event
    /// that is being handled is over. A task that panics is written to the mod's log, and the queue goes on. What is
    /// still queued when the session ends does not run.
    pub fn run(&self, task: impl FnOnce(&Mod<Game>) + Send + 'static) {
        let task = Box::new(task);
        self.lock().push(task);
    }

    fn run_queued(&self, game: &Mod<Game>) {
        // The lock is not held while they run, so they can queue more, for the next update.
        let tasks = mem::take(&mut *self.lock());
        for task in tasks {
            if let Err(panic) = catch(|| task(game)) {
                game.log(format_args!("a game_queue task panicked: {panic}"));
            }
        }
    }

    /// Nothing panics while it is held.
    fn lock(&self) -> MutexGuard<'_, Vec<Task>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for GameQueue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GameQueue").finish_non_exhaustive()
    }
}

/// # The game thread
impl Mod<Init> {
    /// Makes a queue whose tasks run on the game thread. One is enough for a mod: clone it to where it is needed.
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn game_queue(&self) -> Result<GameQueue, Error> {
        let queue = GameQueue::default();
        let running = queue.clone();
        self.listen_to_updates("game_queue", move |game, _| running.run_queued(game))?;
        Ok(queue)
    }
}
