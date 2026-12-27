//! The rounds of the AR-23 Liberator home in on enemies, and get stronger with every kill of the mission.
//!
//! Homing is a rule that starts with the mod. The damage is one that each kill starts anew.

use std::sync::Mutex;

use hellforge::event::{MissionEnd, Stat, StatGrowth};
use hellforge::shots::{Homing, ShotRule, ShotRuleId};
use hellforge::vanilla::{entity, projectile};
use hellforge::{Game, Init, Mod, Result, on, tracing};

/// More damage for each kill, up to `MOST` of the game's.
const FOR_EACH: f32 = 0.05;
const MOST: f32 = 3.0;

static SPREE: Mutex<Spree> = Mutex::new(Spree { kills: 0, rule: None });

struct Spree {
    kills: i32,
    rule: Option<ShotRuleId>,
}

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    // Others may fire the same rounds.
    let weapons = &[entity::AR23_LIBERATOR];
    hf.home_shots(projectile::AR23_LIBERATOR, Homing { cone: 10.0, turn_rate: 90.0, weapons, ..Homing::ENEMIES })?;
    Ok(())
}

#[on(stat)]
fn killed(hf: &Mod<Game>, growth: &StatGrowth) -> Result {
    if growth.stat != Stat::Kills {
        return Ok(());
    }
    let mut spree = SPREE.lock().unwrap();
    spree.kills += growth.added;
    // A type of projectile has one rule of each kind, so the last one goes first.
    if let Some(rule) = spree.rule.take() {
        hf.stop_shots(rule)?;
    }
    let damage = (1.0 + FOR_EACH * spree.kills as f32).min(MOST);
    let weapons = &[entity::AR23_LIBERATOR];
    let rule = ShotRule { damage, weapons, ..ShotRule::UNCHANGED };
    spree.rule = Some(hf.modify_shots(projectile::AR23_LIBERATOR, rule)?);
    tracing::info!("{} kills: {damage} times the damage", spree.kills);
    Ok(())
}

#[on(mission_end)]
fn over(hf: &Mod<Game>, _: &MissionEnd) -> Result {
    let mut spree = SPREE.lock().unwrap();
    spree.kills = 0;
    if let Some(rule) = spree.rule.take() {
        hf.stop_shots(rule)?;
        tracing::info!("the spree is over");
    }
    Ok(())
}
