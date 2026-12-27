//! Sets off an explosion in every bug hole that closes.
//!
//! The game may have to load the explosion first, so what is not there yet is tried again in every update.

use std::sync::Mutex;

use hellforge::event::BugholeClosed;
use hellforge::vanilla::explosion;
use hellforge::world::SpawnState;
use hellforge::{Game, Init, Mod, Result, on, tracing};

/// Where an explosion is still to come.
static WAITING: Mutex<Vec<[f32; 3]>> = Mutex::new(Vec::new());

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}

#[on(bughole)]
fn closed(_: &Mod<Game>, hole: &BugholeClosed) {
    // Every machine hears of it, and only the host can make an explosion.
    if let (true, Some(position)) = (hole.is_owned, hole.position) {
        WAITING.lock().unwrap().push(position);
    }
}

#[on(update)]
fn explode(hf: &Mod<Game>, _: f32) {
    WAITING.lock().unwrap().retain(|&position| {
        match hf.spawn_explosion(explosion::G7_PINEAPPLE_DETONATION, position) {
            Ok(SpawnState::Loading) => true,
            Ok(SpawnState::Spawned) => {
                tracing::info!("the hole at {position:?} goes up");
                false
            }
            Err(error) => {
                tracing::warn!("no explosion at {position:?}: {error}");
                false
            }
        }
    });
}
