//! Players landing and dying.

use hellforge::event::{PlayerDown, PlayerSpawn};
use hellforge::{Game, Mod, on, tracing};

#[on(player_spawn)]
fn landed(_: &Mod<Game>, player: &PlayerSpawn) {
    tracing::info!("player {} landed", player.peer);
}

#[on(player_down)]
fn died(_: &Mod<Game>, player: &PlayerDown) {
    tracing::info!("player {} died", player.peer);
}
