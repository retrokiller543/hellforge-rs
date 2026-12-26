//! Writes the game's events to the mod's log, and counts the kills of each mission.

use std::sync::atomic::{AtomicU32, Ordering};

use hellforge::{Mod, Result};

/// The kills this machine heard of in the current mission.
static KILLS: AtomicU32 = AtomicU32::new(0);

fn init(hf: &Mod) -> Result {
    hf.on_game_loaded(|hf| hf.log("the game's code is loaded"))?;
    hf.on_entities_ready(|hf| hf.log("the game's entities are ready"))?;
    hf.on_session_end(|hf| hf.log("the session is over"))?;

    hf.on_state(|hf, state| hf.log(format_args!("state: {:?} -> {:?}", state.from, state.to)))?;
    hf.on_mission_start(|hf, _| {
        KILLS.store(0, Ordering::Relaxed);
        hf.log("the mission starts");
    })?;
    hf.on_mission_end(|hf, _| hf.log(format_args!("the mission is over: {} kills", KILLS.load(Ordering::Relaxed))))?;

    hf.on_player_spawn(|hf, player| hf.log(format_args!("player {} landed", player.peer)))?;
    hf.on_player_down(|hf, player| hf.log(format_args!("player {} died", player.peer)))?;
    hf.on_kill(|hf, kill| {
        let count = KILLS.fetch_add(1, Ordering::Relaxed) + 1;
        match kill.dealer {
            Some(dealer) => hf.log(format_args!("kill {count}: {} by {dealer} ({:?})", kill.victim, kill.kind)),
            None => hf.log(format_args!("kill {count}: {} ({:?})", kill.victim, kill.kind)),
        }
    })?;
    Ok(())
}

hellforge::entry!(init);
