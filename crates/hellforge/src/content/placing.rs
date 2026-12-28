//! Where the stratagem selection screen lists stratagems that are not this mod's, and their icons.

use std::ptr;

use super::add::{c_text, valid};
use super::reason::InvalidReason;
use super::{Icon, Resource, Use, Used};
use crate::id::{HeadingId, StratagemId};
use crate::module::api_fn;
use crate::{Error, Init, Mod};

/// # Content
impl Mod<Init> {
    /// Lists a stratagem of the game's or of another mod's under a [heading](crate::content::HeadingDef), the lowest `order`
    /// first. Its colour stays. One of the mod's own has a [`HEADING`](crate::content::StratagemDef::HEADING) instead.
    ///
    /// ```
    /// use hellforge::content::own;
    /// use hellforge::vanilla::stratagem;
    /// use hellforge::{Init, Mod, Result, define};
    ///
    /// define! {
    ///     Eagles: Heading { name: "eagles", title: "Eagles" }
    /// }
    ///
    /// #[hellforge::mod_entry]
    /// fn init(hf: &Mod<Init>) -> Result {
    ///     hf.place_stratagem(stratagem::EAGLE_STRAFING_RUN, own(&Eagles), 1)?;
    ///     hf.place_stratagem(stratagem::EAGLE_AIRSTRIKE, own(&Eagles), 2)?;
    ///     Ok(())
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// One of another mod's is a [`Provided`](crate::provided::Provided). Its mod's own heading for it wins, and nothing
    /// happens when that mod is not there. So it needs no [`needs`](Self::needs), and no order of the mods.
    ///
    /// A section of the game's with nothing left in it is hidden. HellForge refuses a stratagem that another mod has placed
    /// elsewhere, and calls this experimental. Needs mod SDK 23 and the `nightly` feature.
    pub fn place_stratagem(
        &self,
        stratagem: impl Into<Use<StratagemId>>,
        heading: impl Into<Use<HeadingId>>,
        order: i32,
    ) -> Result<(), Error> {
        let place_stratagem = self.require("place_stratagem", 23, api_fn!(self, place_stratagem))?;
        let (id, name) = match stratagem.into().0 {
            Used::Id(id) => (id.0, None),
            Used::Provided(content, _) => (0, Some(c_text(&content.full_name()))),
            Used::Own(own) => return valid(own.type_name(), Err(InvalidReason::PlacedOwnStratagem)),
        };
        let heading = heading.into().id(self)?;
        let name = name.as_deref().map_or(ptr::null(), |name| name.as_ptr());
        // SAFETY: the loader's function, with this mod, in init. It copies the name, which is null or a C string.
        match unsafe { place_stratagem(self.raw().as_ptr(), id, name, heading.0, order) } {
            0 => Ok(()),
            _ => Err(Error::refused(self, "place_stratagem")),
        }
    }

    /// Gives a stratagem of the game's another icon, one that the mod's data has. The selection screen and the HUD show it.
    ///
    /// The game crashes when there is no such icon, so take it from [`resources!`](macro@crate::resources). HellForge refuses
    /// it when another mod has given the stratagem one, and calls this experimental. Needs mod SDK 23 and the `nightly` feature.
    pub fn set_stratagem_icon(&self, stratagem: StratagemId, icon: Resource<Icon>) -> Result<(), Error> {
        let set_stratagem_icon = self.require("set_stratagem_icon", 23, api_fn!(self, set_stratagem_icon))?;
        let icon = c_text(icon.name());
        // SAFETY: the loader's function, with this mod, in init, and a C string, which it copies.
        match unsafe { set_stratagem_icon(self.raw().as_ptr(), stratagem.0, icon.as_ptr()) } {
            0 => Ok(()),
            _ => Err(Error::refused(self, "set_stratagem_icon")),
        }
    }
}
