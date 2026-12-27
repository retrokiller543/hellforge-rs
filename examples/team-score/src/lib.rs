//! Counts the kills of the whole team in co-op.
//!
//! Each machine knows only its own player's kills, and only the host can change what all of them see. So the others send
//! theirs to the host in a message, and the host keeps the sum in a row of the mod's table.

use hellforge::coop::{Message, Row, To};
use hellforge::event::{MissionStart, Stat, StatGrowth};
use hellforge::id::PeerId;
use hellforge::{Game, Init, Mod, Result, Session, on, tracing};
use serde::{Deserialize, Serialize};

/// New kills of the player who sends it.
#[derive(Serialize, Deserialize)]
struct Kills(u32);

impl Message for Kills {}

/// The kills of the whole team in this mission.
#[derive(Default, Serialize, Deserialize)]
struct Score(u32);

impl Row for Score {
    type Key = ();
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}

/// Whether this machine keeps the score.
fn keeps_score(hf: &Mod<Game>) -> Result<bool> {
    Ok(matches!(hf.session()?, Session::Solo | Session::Host))
}

fn add(hf: &Mod<Game>, kills: u32) -> Result {
    let Score(score) = hf.row(())?.unwrap_or_default();
    hf.set_row((), &Score(score.saturating_add(kills)))?;
    Ok(())
}

#[on(mission_start)]
fn started(hf: &Mod<Game>, _: &MissionStart) -> Result {
    if keeps_score(hf)? {
        hf.set_row((), &Score(0))?;
    }
    Ok(())
}

#[on(stat)]
fn killed(hf: &Mod<Game>, growth: &StatGrowth) -> Result {
    let (Stat::Kills, Ok(kills)) = (growth.stat, growth.added.try_into()) else { return Ok(()) };
    if keeps_score(hf)? {
        add(hf, kills)?;
    } else {
        hf.send(To::Host, &Kills(kills))?;
    }
    Ok(())
}

#[on(message)]
fn others_killed(hf: &Mod<Game>, Kills(kills): &Kills, from: PeerId) -> Result {
    tracing::info!("{kills} more by {from}");
    if keeps_score(hf)? {
        add(hf, *kills)?;
    }
    Ok(())
}

#[on(row)]
fn scored(_: &Mod<Game>, (): (), score: Option<&Score>) {
    if let Some(Score(score)) = score {
        tracing::info!("the team has {score} kills");
    }
}
