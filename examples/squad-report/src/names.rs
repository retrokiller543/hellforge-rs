//! What the game calls its backpacks.

use std::fmt;

use hellforge::id::ResourceId;
use hellforge::vanilla::entity;

const NAMES: &[(ResourceId, &str)] = &[
    (entity::B1_SUPPLY_PACK, "B-1 Supply Pack"),
    (entity::LIFT850_JUMP_PACK, "LIFT-850 Jump Pack"),
    (entity::LIFT860, "LIFT-860"),
    (entity::LIFT860_HOVER_PACK, "LIFT-860 Hover Pack"),
    (entity::LIFT182_WARP_PACK, "LIFT-182 Warp Pack"),
    (entity::SH20_BALLISTIC_SHIELD_BACKPACK, "SH-20 Ballistic Shield Backpack"),
    (entity::SH20_MEDIC_BACKPACK, "SH-20 Medic Backpack"),
    (entity::SH32_SHIELD_GENERATOR_PACK, "SH-32 Shield Generator Pack"),
    (entity::SH51_DIRECTIONAL_SHIELD, "SH-51 Directional Shield"),
    (entity::AXAR23_GUARD_DOG, "AX/AR-23 Guard Dog"),
    (entity::AXLAS5_ROVER, "AX/LAS-5 Rover"),
    (entity::AXTX13_DOG_BREATH, "AX/TX-13 Dog Breath"),
    (entity::AXARC3_K9, "AX/ARC-3 K-9"),
    (entity::AXFLAM75_HOT_DOG, "AX/FLAM-75 Hot Dog"),
    (entity::B100_PORTABLE_HELLBOMB, "B-100 Portable Hellbomb"),
    (entity::BMD_C4_PACK, "B/MD C4 Pack"),
    (entity::AIRBURST_ROCKET_BACKPACK, "Airburst Rocket Backpack"),
    (entity::AUTOCANNON_BACKPACK, "Autocannon Backpack"),
    (entity::BELTFED_GRENADE_LAUNCHER_BACKPACK, "Belt-Fed Grenade Launcher Backpack"),
    (entity::CHEMICAL_BACKPACK, "Chemical Backpack"),
    (entity::CREMATOR_BACKPACK, "Cremator Backpack"),
    (entity::MAXIGUN_BACKPACK, "Maxigun Backpack"),
    (entity::RECOILLESS_RIFLE_BACKPACK, "Recoilless Rifle Backpack"),
    (entity::SPEAR_BACKPACK, "Spear Backpack"),
    (entity::W_A_S_P_LAUNCHER_BACKPACK, "W.A.S.P. Launcher Backpack"),
];

/// A backpack as text: its name and number, or only its number if it is not one of these, such as a mod's.
pub struct Name(pub ResourceId);

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match NAMES.iter().find(|(id, _)| *id == self.0) {
            Some((id, name)) => write!(f, "{name} ({id})"),
            None => write!(f, "{}", self.0),
        }
    }
}
