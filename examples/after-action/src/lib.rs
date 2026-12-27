//! Counts the player's kills on the screen, and shows them in a menu after the mission.

use std::sync::atomic::{AtomicI32, Ordering};

use hellforge::event::{MissionEnd, MissionStart, Stat, StatGrowth};
use hellforge::ui::property::{self, Visibility};
use hellforge::ui::{Element, Overlay, Screen};
use hellforge::{Game, Init, InitCell, Mod, Result, on, tracing};

/// Over the game, for as long as a mission lasts.
mod counter {
    hellforge::xaml!("ui/counter.xaml");
}

/// The menu after it.
mod report {
    hellforge::xaml!("ui/report.xaml");
}

/// It is opened once and hidden between missions, because a session has room for 64 screens.
static COUNTER: InitCell<Screen<Overlay>> = InitCell::new();
static KILLS: AtomicI32 = AtomicI32::new(0);

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    COUNTER.set(hf, hf.open_overlay(counter::XAML)?);
    Ok(())
}

#[on(mission_start)]
fn started(hf: &Mod<Game>, _: &MissionStart) -> Result {
    KILLS.store(0, Ordering::Relaxed);
    COUNTER.set_property(hf, counter::KILLS, property::TEXT, "0 KILLS")?;
    COUNTER.set_property(hf, Element::ROOT, property::VISIBILITY, Visibility::Visible)?;
    Ok(())
}

#[on(stat)]
fn killed(hf: &Mod<Game>, growth: &StatGrowth) -> Result {
    if growth.stat == Stat::Kills {
        let kills = KILLS.fetch_add(growth.added, Ordering::Relaxed) + growth.added;
        COUNTER.set_property(hf, counter::KILLS, property::TEXT, &format!("{kills} KILLS"))?;
        hf.set_status(format_args!("{kills} kills in this mission"))?;
    }
    Ok(())
}

#[on(mission_end)]
fn over(hf: &Mod<Game>, _: &MissionEnd) -> Result {
    COUNTER.set_property(hf, Element::ROOT, property::VISIBILITY, Visibility::Collapsed)?;
    let kills = KILLS.load(Ordering::Relaxed);
    let menu = hf.open_menu(report::XAML)?;
    menu.set_property(hf, report::KILLS, property::TEXT, &format!("You killed {kills}."))?;
    menu.on_click(hf, report::DISMISS, move |hf| {
        if let Err(error) = menu.close(hf) {
            tracing::warn!("{error}");
        }
    })?;
    menu.on_close(hf, |_| tracing::info!("the report was read"))?;
    tracing::info!("reported {kills} kills");
    Ok(())
}
