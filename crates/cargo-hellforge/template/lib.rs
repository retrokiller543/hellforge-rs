use hellforge::event::Kill;
use hellforge::{Game, Init, Mod, Result, on, tracing};

/// Runs once, while the game starts.
#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    tracing::info!("Hello from Rust!");
    Ok(())
}

/// Runs on the game's thread, for each kill of the mission.
#[on(kill)]
fn killed(_: &Mod<Game>, kill: &Kill) {
    tracing::info!("{} was killed", kill.victim);
}
