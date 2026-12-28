//! Boosters of a mod's own.

use std::any::{TypeId, type_name};
use std::borrow::Cow;

use hellforge_sys as sys;

use super::add::{c_name, c_text, call, check_name_of, check_title, name_or, pointer, valid};
use super::kinds::content;
use super::reason::InvalidReason;
use super::resource::UNIT_NAME;
use crate::id::BoosterId;
use crate::module::api_fn;
use crate::{Error, Game, Init, Mod};

content! {
    /// A booster for the loadout, as HellForge gets it.
    ///
    /// A type with a [`BoosterDef`] has it, and so does [`BoosterBuilder`]. Implement it yourself for a type whose values are
    /// only known in the init function. A type has one of the two traits, not both.
    trait Booster;
    /// A booster for the loadout, with settings that are known when the mod is built.
    ///
    /// Players have it from the start, and one of them brings it for the whole squad. By itself it does nothing: the mod asks
    /// [`Mod::booster_active`], on every machine for its own Helldiver.
    ///
    /// ```
    /// use hellforge::content::BoosterDef;
    /// use hellforge::event::Kill;
    /// use hellforge::id::BoosterId;
    /// use hellforge::vanilla::booster;
    /// use hellforge::{Game, Mod, Result, on, register};
    ///
    /// struct FieldSurgeon;
    ///
    /// #[register]
    /// impl BoosterDef for FieldSurgeon {
    ///     const BASE: BoosterId = booster::VITALITY_ENHANCEMENT;
    ///     const TITLE: Option<&'static str> = Some("Field Surgeon");
    ///     const DESCRIPTION: Option<&'static str> = Some("Every kill heals.");
    /// }
    ///
    /// #[on(kill)]
    /// fn heal(hf: &Mod<Game>, _: &Kill) -> Result {
    ///     if let Some(surgeon) = hf.id_of(&FieldSurgeon) && hf.booster_active(surgeon)? {
    ///         hf.helldiver().heal(5.0)?;
    ///     }
    ///     Ok(())
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// All mods together can add 10. Needs mod SDK 21 and the `nightly` feature.
    def BoosterDef;
    /// A [`Booster`] whose settings are worked out in the init function: `BoosterBuilder::new(name, base)`.
    builder BoosterBuilder(base: BoosterId);
    name {
        /// Its name, after the mod's id. Saved loadouts have the booster by it. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The one it copies: one of [`vanilla::booster`](crate::vanilla::booster).
        BASE base: BoosterId;
    }
    text {
        /// The name players see.
        TITLE title;
        /// The text in the loadout.
        DESCRIPTION description;
    }
    uses {}
    settings {
        /// Its icon: the number of a sprite of the game's, which HellForge's `mappings/hud-icons.json` lists. It cannot be a
        /// picture of the mod's.
        ICON icon: u64;
        /// Whether it does what its base does, with the same numbers, stratagem and package.
        BASE_EFFECT base_effect: bool;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, UNIT_NAME);
        check_title(T::TITLE);
        check_base(T::BASE);
    }
}

const fn check_base(base: BoosterId) -> Result<(), InvalidReason> {
    match base {
        BoosterId(1..=20) => Ok(()),
        _ => Err(InvalidReason::NotABooster),
    }
}

pub(super) fn booster(hf: &Mod<Init>, booster: &(impl Booster + ?Sized)) -> Result<BoosterId, Error> {
    let name = name_or(booster.name(), booster.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    valid(name, check_title(booster.title()))?;
    valid(name, check_base(booster.base()))?;
    let [title, description] = [booster.title(), booster.description()].map(|text| text.map(c_text));
    let id = call!(
        hf,
        add_booster,
        21,
        HfBooster {
            base: booster.base().0,
            name: c_name.as_ptr(),
            title: pointer(&title),
            description: pointer(&description),
            icon: booster.icon().unwrap_or(0),
            flags: if booster.base_effect().unwrap_or(false) { sys::HF_BOOSTER_BASE_EFFECT } else { 0 },
        }
    )?;
    Ok(BoosterId(id))
}

/// # Content
impl Mod<Game> {
    /// Whether the mission has this booster, one of [`vanilla::booster`](crate::vanilla::booster) or a
    /// [mod's](crate::content::BoosterDef): a player brought it, or the war grants it. Every machine has the same answer.
    ///
    /// Needs mod SDK 21 and the `nightly` feature.
    pub fn booster_active(&self, booster: BoosterId) -> Result<bool, Error> {
        let booster_active = self.require("booster_active", 21, api_fn!(self, booster_active))?;
        // SAFETY: the loader's function, with this mod, on the game thread. It takes any number for the booster.
        Ok(unsafe { booster_active(self.raw().as_ptr(), booster.0) } != 0)
    }
}
