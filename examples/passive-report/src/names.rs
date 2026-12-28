//! What the game calls its passives.

use std::fmt;

use hellforge::id::PassiveId;
use hellforge::vanilla::passive;

const NAMES: &[(PassiveId, &str)] = &[
    (passive::STANDARD_ISSUE, "Standard Issue"),
    (passive::EXTRA_PADDING, "Extra Padding"),
    (passive::SCOUT, "Scout"),
    (passive::FORTIFIED, "Fortified"),
    (passive::ELECTRICAL_CONDUIT, "Electrical Conduit"),
    (passive::ENGINEERING_KIT, "Engineering Kit"),
    (passive::MED_KIT, "Med-Kit"),
    (passive::SERVO_ASSISTED, "Servo-Assisted"),
    (passive::DEMOCRACY_PROTECTS, "Democracy Protects"),
    (passive::REINFORCED_EPAULETTES, "Reinforced Epaulettes"),
    (passive::INFLAMMABLE, "Inflammable"),
    (passive::PEAK_PHYSIQUE, "Peak Physique"),
    (passive::ADVANCED_FILTRATION, "Advanced Filtration"),
    (passive::UNFLINCHING, "Unflinching"),
    (passive::ACCLIMATED, "Acclimated"),
    (passive::SIEGE_READY, "Siege-Ready"),
    (passive::INTEGRATED_EXPLOSIVES, "Integrated Explosives"),
    (passive::GUNSLINGER, "Gunslinger"),
    (passive::ADRENO_DEFIBRILLATOR, "Adreno-Defibrillator"),
    (passive::BALLISTIC_PADDING, "Ballistic Padding"),
    (passive::DESERT_STORMER, "Desert Stormer"),
    (passive::FEET_FIRST, "Feet First"),
    (passive::REDUCED_SIGNATURE, "Reduced Signature"),
    (passive::ROCK_SOLID, "Rock-Solid"),
    (passive::SUPPLEMENTAL_ADRENALINE, "Supplemental Adrenaline"),
    (passive::CONCUSSIVE_PADDING_REINFORCED, "Concussive Padding, Reinforced"),
    (passive::CONCUSSIVE_PADDING_GRENADIER, "Concussive Padding, Grenadier"),
    (passive::CONCUSSIVE_PADDING_HAZMAT, "Concussive Padding, Hazmat"),
    (passive::OXYGENATOR, "Oxygenator"),
    (passive::KINETIC_DISPLACEMENT_MITIGATION, "Kinetic Displacement Mitigation"),
    (passive::BLUNT_FORCE_MITIGATION, "Blunt-Force Mitigation"),
    (passive::TRUE_GRIT, "True Grit"),
];

/// A passive as text: its name and number, or only its number if it is not one of the game's.
pub struct Name(pub PassiveId);

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match NAMES.iter().find(|(id, _)| *id == self.0) {
            Some((id, name)) => write!(f, "{name} ({id})"),
            None => write!(f, "passive {}", self.0),
        }
    }
}
