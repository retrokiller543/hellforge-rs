//! The session's start and end.

use hellforge::{Loader, Mod, on, tracing};

#[on(game_loaded)]
fn game_loaded(_: &Mod<Loader>) {
    tracing::info!("the game's code is loaded");
}

#[on(entities_ready)]
fn entities_ready(_: &Mod<Loader>) {
    tracing::info!("the game's entities are ready");
}

#[on(session_end)]
fn session_end(_: &Mod<Loader>) {
    tracing::info!("the session is over");
}
