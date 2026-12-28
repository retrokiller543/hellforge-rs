//! A Liberator with two kinds of ammunition. The armory has no place to choose one, so the mod adds a tab to the screen where
//! the rifle is customized: picking it changes the ammunition.
//!
//! The choice is saved with the rifle, and a friend who has the mod sees the same rounds.

use hellforge::armory::slot;
use hellforge::content::WeaponIds;
use hellforge::id::AttachmentId;
use hellforge::ui::TabBar;
use hellforge::vanilla::{damage, item, projectile};
use hellforge::{Game, Init, InitCell, Mod, Result, define, tracing};

/// The names in `hellforge-data.json`.
mod data {
    hellforge::resources!();
}

/// The game's full metal jacket rounds, 5.5x50mm. HellForge has no name for it.
const FULL_METAL_JACKET: AttachmentId = AttachmentId(0x5F69_38E0);

define! {
    #[register]
    Rifle: Weapon(item::AR23_LIBERATOR) {
        unit: data::RIFLE,
        designation: "AR-23H",
        name: "Liberator Heavy",
        ammunition: own(&Standard),
    }

    Standard: Attachment(FULL_METAL_JACKET) {
        weapons: Weapons::new([own(&Rifle)]),
        title: "Standard Rounds",
    }

    #[register]
    Heavy: Attachment(FULL_METAL_JACKET) {
        weapons: Weapons::new([own(&Rifle)]),
        title: "Heavy Rounds",
        projectile: own(&HeavyRound),
        fields: [WeaponMagazine { capacity: Some(20) }],
    }

    HeavyRound: Projectile(projectile::AR23_LIBERATOR) {
        title: "Liberator Heavy Round",
        damage: own(&HeavyHit),
        velocity: 700.0,
    }

    HeavyHit: Damage(damage::AR23_LIBERATOR_AND_3_OTHERS) {
        scale: 2.0,
    }
}

/// The two, in the order that the tab goes through them.
static LOADS: InitCell<[AttachmentId; 2]> = InitCell::new();

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    LOADS.set(hf, [hf.add(&Standard)?, hf.add(&Heavy)?]);
    let tab = hf.add_menu_tab(TabBar::Customize, "ROUNDS", |hf, picked| {
        if picked && let Err(error) = change_load(hf) {
            tracing::warn!("the rounds stay as they are: {error}");
        }
    });
    // HellForge only knows the menus of some builds of the game. In another the rifle still has its standard rounds.
    if let Err(error) = tab {
        tracing::warn!("there is no tab to change the rounds: {error}");
    }
    Ok(())
}

fn change_load(hf: &Mod<Game>) -> Result {
    // The tab is there for every weapon.
    if hf.armory()?.and_then(|view| view.item) != Some(Rifle::ITEM) {
        return Ok(());
    }
    let [standard, heavy] = *LOADS;
    let next = if hf.item_pick(Rifle::ITEM, slot::AMMUNITION)? == Some(heavy) { standard } else { heavy };
    hf.set_item_pick(Rifle::ITEM, slot::AMMUNITION, next)?;
    tracing::info!("the rifle takes ammunition {next}");
    Ok(())
}
