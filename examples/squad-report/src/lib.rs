//! Writes how every player's Helldiver is, where it is and what it wears on its back to the mod's log, and again when its health or
//! its backpack changes. It changes nothing.

mod names;

use std::collections::HashMap;
use std::sync::Mutex;

use hellforge::entity::{Entity, HealthState};
use hellforge::id::{EntityId, PeerId, ResourceId};
use hellforge::{Error, Game, Init, Mod, Result, on, tracing};
use names::Name;

/// Seconds between two looks.
const EVERY: f32 = 0.5;

/// What the log has of a player. Something that cannot be read is an `Err`, and why does not matter here: a message that differs
/// each time would fill the log.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    helldiver: Option<EntityId>,
    health: Result<Option<HealthState>, ()>,
    backpack: Result<Option<ResourceId>, ()>,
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
        let Some(id) = player.helldiver else {
            let none = Seen { helldiver: None, health: Ok(None), backpack: Ok(None) };
            if seen.insert(player.peer, none) != Some(none) {
                tracing::info!("{who}: no Helldiver");
            }
            continue;
        };
        // What cannot be read of one player does not keep the others out of the log.
        let helldiver = hf.entity(id);
        let (health, backpack) = (helldiver.health(), backpack(hf, helldiver));
        let now = Seen {
            helldiver: Some(id),
            health: health.clone().map_err(drop),
            backpack: backpack.clone().map_err(drop),
        };
        if seen.insert(player.peer, now) == Some(now) {
            continue;
        }
        let health = match health {
            Ok(Some(HealthState { health, max_health, life, .. })) => {
                format!("{life:?}, {health} of {max_health} health")
            }
            Ok(None) => "no health known".to_owned(),
            Err(error) => format!("health not read ({error})"),
        };
        let position = match helldiver.position() {
            Ok(Some(position)) => format!("at {position:.1?}"),
            Ok(None) => "no position known".to_owned(),
            Err(error) => format!("position not read ({error})"),
        };
        let backpack = match backpack {
            Ok(Some(kind)) => format!("backpack {}", Name(kind)),
            Ok(None) => "no backpack".to_owned(),
            Err(error) => format!("backpack not read ({error})"),
        };
        tracing::info!("{who}: {health}, {position}, {backpack}");
    }
    Ok(())
}

/// What the backpack is that this Helldiver wears.
fn backpack(hf: &Mod<Game>, helldiver: Entity) -> Result<Option<ResourceId>, Error> {
    match helldiver.backpack()? {
        Some(backpack) => hf.entity(backpack).kind(),
        None => Ok(None),
    }
}
