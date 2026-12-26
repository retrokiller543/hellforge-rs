//! Writes the game's events to the mod's log, and counts the kills of each mission.

use std::sync::atomic::{AtomicU32, Ordering};

use hellforge::{Mod, Result, log};

/// The kills this machine heard of in the current mission.
static KILLS: AtomicU32 = AtomicU32::new(0);

fn init(hf: &Mod) -> Result {
    hf.on_game_loaded(|_| log::info!("the game's code is loaded"))?;
    hf.on_entities_ready(|_| log::info!("the game's entities are ready"))?;
    hf.on_session_end(|_| log::info!("the session is over"))?;

    hf.on_state(|_, state| log::info!("state: {:?} -> {:?}", state.from, state.to))?;
    hf.on_mission_start(|_, _| {
        KILLS.store(0, Ordering::Relaxed);
        log::info!("the mission starts");
    })?;
    hf.on_mission_end(|_, _| log::info!("the mission is over: {} kills", KILLS.load(Ordering::Relaxed)))?;

    hf.on_player_spawn(|_, player| log::info!("player {} landed", player.peer))?;
    hf.on_player_down(|_, player| log::info!("player {} died", player.peer))?;
    hf.on_kill(|_, kill| {
        let count = KILLS.fetch_add(1, Ordering::Relaxed) + 1;
        match kill.dealer {
            Some(dealer) => log::info!("kill {count}: {} by {dealer} ({:?})", kill.victim, kill.kind),
            None => log::info!("kill {count}: {} ({:?})", kill.victim, kill.kind),
        }
    })?;
    Ok(())
}

hellforge::entry!(init);
