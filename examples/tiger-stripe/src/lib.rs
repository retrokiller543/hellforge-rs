//! An orange camouflage: a paint for weapons, and a skin for the Pelican.
//!
//! Both have the shapes of the game's Forest Camo. HellForge makes the orange textures from the game's own, as
//! `hellforge-data.json` says. Forest Camo has more textures for weapons than the two that are swapped here: the mod's log
//! lists them all when the game has loaded it, and the rest stay green.

use hellforge::content::{PaintDef, Resource, SkinDef, Texture};
use hellforge::id::{PaintId, SkinId};
use hellforge::vanilla::{paint, skin};
use hellforge::{Init, Mod, Result, register, swaps, swatch};

mod data {
    hellforge::resources!();
}

struct Tiger;

#[register]
impl PaintDef for Tiger {
    const BASE: PaintId = paint::FOREST_CAMO;
    const TITLE: Option<&'static str> = Some("Tiger Stripe");
    const DESCRIPTION: Option<&'static str> = Some("Orange, for those who do not hide.");
    swaps! {
        0x6C93_BF50_B44E_FBEE => data::WEAPON_A,
        0x72BA_1E79_1ED0_A166 => data::WEAPON_B,
    }
    swatch! { 0xFF9A00, 0x1A1A1A }
}

struct TigerPelican;

#[register]
impl SkinDef for TigerPelican {
    const BASE: SkinId = skin::PELICAN_FOREST_CAMO;
    const TITLE: Option<&'static str> = Some("Tiger Stripe");
    const PATTERN_LUT: Option<Resource<Texture>> = Some(data::PELICAN);
    swatch! { 0xFF9A00, 0x1A1A1A }
}

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}
