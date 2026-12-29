use crate::id::PackageId;
use crate::module::api_fn;
use crate::{Context, Error, Mod};
use hellforge_sys as sys;

/// Whether a package of resources is there, from [`Mod::load_package`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use = "it may not be there yet"]
pub enum PackageState {
    /// All of it is in memory, and stays for the session.
    Loaded,
    /// The game is loading it. Ask again later.
    Loading,
}

/// # Packages
impl<C: Context> Mod<C> {
    /// Loads a package of the game's resources, such as a weapon's model and sounds, and holds it for the session. Call it
    /// again to see how far it is.
    ///
    /// What a stratagem calls in, an explosion that [`spawn_explosion`](Mod::spawn_explosion) makes and the like bring their
    /// own packages. This is for what else a mod uses, such as an effect of another weapon.
    ///
    /// ```
    /// use hellforge::{Error, Game, Mod, PackageState, vanilla::package};
    ///
    /// /// Whether the Pelican's model can be shown.
    /// fn has_pelican(hf: &Mod<Game>) -> Result<bool, Error> {
    ///     Ok(hf.load_package(package::PELICAN_GUNSHIP)? == PackageState::Loaded)
    /// }
    /// ```
    ///
    /// Each machine of a co-op session loads its own. HellForge refuses one that it does not know, which are all but those in
    /// its `mappings/references.json` and the ones that a mod of the session makes. It also refuses a package that is not
    /// there after 90 seconds, and a 65th one, counting all mods.
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn load_package(&self, package: PackageId) -> Result<PackageState, Error> {
        let load_package = self.require("load_package", 6, api_fn!(self, load_package))?;
        // SAFETY: the loader's function, with this mod. It has a lock of its own, so any thread may call it.
        match unsafe { load_package(self.raw().as_ptr(), package.0) } as u32 {
            sys::HF_PACKAGE_RESIDENT => Ok(PackageState::Loaded),
            sys::HF_PACKAGE_LOADING => Ok(PackageState::Loading),
            _ => Err(Error::refused(self, "load_package")),
        }
    }
}
