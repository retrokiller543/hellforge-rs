//! Tabs on the game's own menus, and texts for the game's own widgets.

use hellforge_sys as sys;

use super::c_text;
use crate::content::InvalidReason;
use crate::id::TextId;
use crate::listen::on_tab;
use crate::module::api_fn;
use crate::{Context, Error, Game, Mod};

/// A row of tabs in one of the game's menus, for [`Mod::add_menu_tab`]. Each has room for 8, the game's own included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum TabBar {
    /// The first page of the armory. The game has 5.
    ArmoryCategories = sys::HF_MENU_TABS_ARMORY_CATEGORIES,
    /// The armory's weapons: primary, secondary and throwable.
    ArmoryWeapons = sys::HF_MENU_TABS_ARMORY_WEAPONS,
    /// The armory's armor: helmet, armor and cape.
    ArmoryArmor = sys::HF_MENU_TABS_ARMORY_ARMOUR,
    /// The armory's third page. The game has 6.
    ArmoryCosmetics = sys::HF_MENU_TABS_ARMORY_COSMETICS,
    /// The loadout before a mission. The game has 1 or 2.
    Loadout = sys::HF_MENU_TABS_LOADOUT,
    /// The Democracy Space Station. The game has 3.
    SpaceStation = sys::HF_MENU_TABS_SPACE_STATION,
    /// Where one weapon is customized. The game has 2.
    Customize = sys::HF_MENU_TABS_CUSTOMIZE,
    /// The ship's Info Terminal. The game has 1.
    InfoTerminal = sys::HF_MENU_TABS_INFO_TERMINAL,
}

/// # Screens
impl<C: Context> Mod<C> {
    /// Adds a tab after the game's own. The listener gets `true` when the player picks it, and `false` when they pick another
    /// or the menu closes.
    ///
    /// The game's menu keeps showing what it did. What the tab is for is the mod's to show, such as with an
    /// [overlay](Self::open_overlay):
    ///
    /// ```
    /// # use hellforge::{Error, Init, Mod};
    /// use hellforge::ui::TabBar;
    ///
    /// # fn example(hf: &Mod<Init>) -> Result<(), Error> {
    /// hf.add_menu_tab(TabBar::ArmoryWeapons, "SUPPORT", |hf, picked| {
    ///     hf.log(if picked { "the tab is open" } else { "the tab is closed" });
    /// })?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Any thread can call it. A tab stays for the session. HellForge refuses it when the bar is full. Needs mod SDK 23 and the `nightly` feature.
    pub fn add_menu_tab(
        &self,
        bar: TabBar,
        label: &str,
        listener: impl Fn(&Mod<Game>, bool) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        let add_menu_tab = self.require("add_menu_tab", 23, api_fn!(self, add_menu_tab))?;
        let label = c_text(label);
        on_tab(self, "a menu tab's listener", listener, |callback, user| {
            // SAFETY: the loader's function, with this mod, a C string, which it copies, and the callback made for this
            // `user`. It has a lock of its own, so any thread may call it.
            match unsafe { add_menu_tab(self.raw().as_ptr(), bar as u32, label.as_ptr(), callback, user) } {
                0 => Err(Error::refused(self, "add_menu_tab")),
                _ => Ok(()),
            }
        })
    }

    /// Makes a text for what of the game's takes a [`TextId`] and not the words, such as a field of its data.
    ///
    /// The key is the mod's own name for it, and gives the same id in every session. The same key with another text changes
    /// it. A mod can have 128 keys. Any thread can call it. Needs mod SDK 23 and the `nightly` feature.
    pub fn add_text(&self, key: &str, text: &str) -> Result<TextId, Error> {
        let add_text = self.require("add_text", 23, api_fn!(self, add_text))?;
        if key.is_empty() || text.is_empty() {
            return Err(Error::Invalid { content: key.to_owned(), reason: InvalidReason::TextKey });
        }
        let (key, text) = (c_text(key), c_text(text));
        // SAFETY: the loader's function, with this mod and C strings, which it copies, from any thread.
        match unsafe { add_text(self.raw().as_ptr(), key.as_ptr(), text.as_ptr()) } {
            0 => Err(Error::refused(self, "add_text")),
            id => Ok(TextId(id)),
        }
    }

    /// Has the game show this in place of one of its own texts, in every language.
    ///
    /// It takes one of the mod's 128 [keys](Self::add_text). A later mod's text for the same id takes its place. Any thread can
    /// call it. Needs mod SDK 23 and the `nightly` feature.
    pub fn set_text(&self, id: TextId, text: &str) -> Result<(), Error> {
        let set_text = self.require("set_text", 23, api_fn!(self, set_text))?;
        let text = c_text(text);
        // SAFETY: as in `add_text`.
        super::done(self, "set_text", unsafe { set_text(self.raw().as_ptr(), id.0, text.as_ptr()) })
    }
}
