//! Missions, and the kills in each.

use std::sync::atomic::{AtomicU32, Ordering};

use hellforge::event::{Kill, MissionEnd, MissionStart, StateChange};
use hellforge::{Game, Mod, on, tracing};

/// The kills this machine heard of in the current mission.
static KILLS: AtomicU32 = AtomicU32::new(0);

#[on(state)]
fn state(_: &Mod<Game>, state: &StateChange) {
    tracing::info!("state: {:?} -> {:?}", state.from, state.to);
}

#[on(mission_start)]
fn start(_: &Mod<Game>, _: &MissionStart) {
    KILLS.store(0, Ordering::Relaxed);
    tracing::info!("the mission starts");
}

#[on(mission_end)]
fn end(_: &Mod<Game>, _: &MissionEnd) {
    tracing::info!("the mission is over: {} kills", KILLS.load(Ordering::Relaxed));
}

#[on(kill)]
fn kill(_: &Mod<Game>, kill: &Kill) {
    let count = KILLS.fetch_add(1, Ordering::Relaxed) + 1;
    match kill.dealer {
        Some(dealer) => tracing::info!("kill {count}: {} by {dealer} ({:?})", kill.victim, kill.kind),
        None => tracing::info!("kill {count}: {} ({:?})", kill.victim, kill.kind),
    }
}
