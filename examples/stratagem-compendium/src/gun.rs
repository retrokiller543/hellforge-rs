//! What a gun takes from another one. HellForge's SDK has these groups of fields as macros for C.

use hellforge::fields::ProjectileWeapon as Gun;
use hellforge::id::ResourceId;
use hellforge::{Error, Init, Mod};

/// Copies each of these fields, whose types differ.
macro_rules! copy {
    ($hf:ident, $to:ident, $from:ident: $($field:ident)+) => {{
        $($hf.copy($to, $from, Gun::$field)?;)+
        Ok(())
    }};
}

/// How its casings look and sound.
pub fn copy_casings(hf: &Mod<Init>, to: ResourceId, from: ResourceId) -> Result<(), Error> {
    copy!(hf, to, from: CASING_EFFECT CASING_IMPACT_TYPE CASING_AUDIO_EVENT CASING_PLAYBACKS)
}

/// How its shots sound.
pub fn copy_sounds(hf: &Mod<Init>, to: ResourceId, from: ResourceId) -> Result<(), Error> {
    copy! { hf, to, from:
        USE_MIDI_EVENT_SYSTEM MIDI_TIMING_RANDOMIZATION MIDI_STOP_DELAY
        FIRE_LOOP_START_AUDIO_EVENT FIRE_LOOP_STOP_AUDIO_EVENT FIRE_SINGLE_AUDIO_EVENT
        AUDIO_EVENT_108 FIRE_SINGLE_AUDIO_EVENT_MODE4 FIRE_SINGLE_AUDIO_EVENT_MODE7
        HAPTICS_LOOP_STOP_EVENT HAPTICS_SINGLE_EVENT
        SILENCED_FIRE_LOOP_START_AUDIO_EVENT SILENCED_FIRE_LOOP_STOP_AUDIO_EVENT SILENCED_FIRE_SINGLE_AUDIO_EVENT SILENCED
    }
}
