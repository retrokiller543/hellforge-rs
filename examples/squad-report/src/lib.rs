//! Writes how every player's Helldiver is, where it is and what it wears on its back to the mod's log, and again when its health or
//! its backpack changes. It changes nothing.

use std::collections::HashMap;
use std::sync::Mutex;

use hellforge::entity::HealthState;
use hellforge::id::{PeerId, ResourceId};
use hellforge::{Error, Game, Init, Mod, Result, on, tracing};

/// Seconds between two looks.
const EVERY: f32 = 0.5;

/// What the log has of a player.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    health: Option<HealthState>,
    backpack: Option<ResourceId>,
}

struct Report {
    /// Seconds until the next look.
    wait: f32,
    seen: HashMap<PeerId, Seen>,
    failed: Option<Error>,
}

static REPORT: Mutex<Option<Report>> = Mutex::new(None);

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}

#[on(update)]
fn update(hf: &Mod<Game>, seconds: f32) {
    let mut report = REPORT.lock().unwrap();
    let report = report.get_or_insert_with(|| Report { wait: 0.0, seen: HashMap::new(), failed: None });
    report.wait -= seconds;
    if report.wait > 0.0 {
        return;
    }
    report.wait = EVERY;
    let failed = look(hf, &mut report.seen).err();
    // Twice a second is too often for the log.
    if let Some(error) = &failed
        && report.failed != failed
    {
        tracing::warn!("the players are not known: {error}");
    }
    report.failed = failed;
}

fn look(hf: &Mod<Game>, seen: &mut HashMap<PeerId, Seen>) -> Result<(), Error> {
    let players = hf.players()?;
    seen.retain(|&peer, _| players.iter().any(|player| player.peer == peer));
    for player in players {
        // The end of the peer id tells players apart, and all of it does not belong in a log that is shared.
        let who = if player.is_local { "you".to_owned() } else { format!("player {:04x}", player.peer.0 & 0xFFFF) };
        let (mut now, mut position) = (Seen { health: None, backpack: None }, None);
        if let Some(helldiver) = player.helldiver.map(|helldiver| hf.entity(helldiver)) {
            now.health = helldiver.health()?;
            position = helldiver.position()?;
            if let Some(backpack) = helldiver.backpack()? {
                now.backpack = hf.entity(backpack).kind()?;
            }
        }
        if seen.insert(player.peer, now) == Some(now) {
            continue;
        }
        let Some(HealthState { health, max_health, life, .. }) = now.health else {
            tracing::info!("{who}: no Helldiver");
            continue;
        };
        let backpack = now.backpack.map_or("no backpack".to_owned(), |kind| format!("backpack {kind}"));
        tracing::info!("{who}: {life:?}, {health} of {max_health} health, at {position:.1?}, {backpack}");
    }
    Ok(())
}
