//! What players put on a weapon, a vehicle, the hellpod or the Pelican: attachments, paints and skins.

use std::any::{TypeId, type_name};
use std::borrow::Cow;
use std::ffi::CStr;
use std::fmt;
use std::mem::MaybeUninit;
use std::ptr;

use hellforge_sys as sys;

use super::add::{c_text, call, check_name_of, check_title, name_or, needs, own_name, valid};
use super::kinds::content;
use super::reason::InvalidReason;
use super::{Resource, Texture, Unit, Use, WeaponId};
use crate::fields::{ProjectileWeapon, Settings};
use crate::id::{AttachmentId, ItemId, PaintId, ProjectileId, ResourceId, SkinId, thin_hash};
use crate::module::api_fn;
use crate::vanilla::paint;
use crate::{Color, Error, Init, Mod};

/// HellForge's buffer for the name of an attachment or a pattern.
const NAME: usize = 96;
/// How many weapons one can list.
const WEAPONS: usize = 16;

/// The weapons that something is for: `Weapons::new([own(&Rifle)])`, up to 16.
///
/// `Id` says which can be in it. An [`AttachmentDef`] has [`WeaponId`]s, which only a mod's weapons have. A [`PaintDef`] has
/// [`ItemId`]s, so the game's own can be there too.
#[derive(Clone, Copy)]
pub struct Weapons<Id: 'static>([Option<Use<Id>>; WEAPONS]);

impl<Id: Copy> Weapons<Id> {
    /// These weapons. None or more than 16 do not compile:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{content::{Weapons, vanilla}, id::ItemId, vanilla::item};
    /// let _ = Weapons::<ItemId>::new([]);
    /// ```
    pub const fn new<const N: usize>(weapons: [Use<Id>; N]) -> Self {
        const { assert!(1 <= N && N <= WEAPONS, "it lists 1 to 16 weapons") };
        let mut all = [None; WEAPONS];
        let mut i = 0;
        while i < N {
            all[i] = Some(weapons[i]);
            i += 1;
        }
        Self(all)
    }

    /// The items that HellForge has for them. The mod's are added first.
    fn items(self, hf: &Mod<Init>, item: impl Fn(Id) -> ItemId) -> Result<Vec<u32>, Error> {
        self.0.into_iter().flatten().map(|weapon| Ok(item(weapon.id(hf)?).0)).collect()
    }
}

impl<Id: fmt::Debug> fmt::Debug for Weapons<Id> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.0.iter().flatten()).finish()
    }
}

/// A texture of the game's that a paint or a skin sets, and the mod's that takes its place.
///
/// The mod's log lists the textures of the base when the game has loaded it.
#[derive(Debug, Clone, Copy)]
pub struct TextureSwap {
    /// The game's, by its number.
    pub from: u64,
    /// The mod's.
    pub to: Resource<Texture>,
}

impl TextureSwap {
    /// The mod's `to` in place of the game's `from`.
    pub const fn new(from: u64, to: Resource<Texture>) -> Self {
        Self { from, to }
    }

    fn to_raw(self) -> sys::HfTextureSwap {
        sys::HfTextureSwap { from: self.from, to: self.to.hash() }
    }
}

content! {
    /// Something that players put on a weapon in the armory, as HellForge gets it.
    ///
    /// A type with an [`AttachmentDef`] has it, and so does [`AttachmentBuilder`]. Implement it yourself for a type whose
    /// values are only known in the init function. A type has one of the two traits, not both.
    trait Attachment;
    /// Something that players put on a weapon in the armory, such as a magazine or a muzzle, with settings that are known when
    /// the mod is built.
    ///
    /// It is for weapons that a mod added:
    ///
    /// ```
    /// use hellforge::content::*;
    /// use hellforge::id::{AttachmentId, ItemId};
    /// use hellforge::{register, vanilla::item};
    ///
    /// struct Rifle;
    /// impl WeaponDef for Rifle {
    ///     type Kind = kind::Any;
    ///     const BASE: ItemId = item::AR23_LIBERATOR;
    ///     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
    /// }
    ///
    /// struct Drum;
    /// #[register]
    /// impl AttachmentDef for Drum {
    ///     const BASE: AttachmentId = AttachmentId(0x73CA1B5E); // a magazine that the Liberator takes
    ///     const WEAPONS: Weapons<WeaponId> = Weapons::new([own(&Rifle)]);
    ///     const UNIT: Option<Resource<Unit>> = Some(Resource::new("yourname/your_mod/drum"));
    ///     const TITLE: Option<&'static str> = Some("Drum");
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The game's own weapons cannot have it, and do not compile here:
    ///
    /// ```compile_fail,E0308
    /// # use hellforge::{content::*, vanilla::item};
    /// const WEAPONS: Weapons<WeaponId> = Weapons::new([vanilla(item::AR23_LIBERATOR)]);
    /// ```
    ///
    /// The player has it from the start on each of its weapons. It changes the weapon as its base does, such as by the same
    /// magazine size, but for its [projectile](Self::PROJECTILE) and its [`FIELDS`](Self::FIELDS).
    ///
    /// Needs mod SDK 17, or what its settings need.
    def AttachmentDef;
    /// An [`Attachment`] whose settings are worked out in the init function: `AttachmentBuilder::new(name, base, weapons)`.
    builder AttachmentBuilder(base: AttachmentId, weapons: Weapons<WeaponId>);
    name {
        /// Its name, after the mod's id, from which its own id comes: when it changes, players have to choose it again. Without
        /// one it is the name of the type.
        NAME name
    }
    required {
        /// The one of the game's that it copies. The bases of the weapons must take one in its slot. HellForge has no names for
        /// these, so it is a number.
        BASE base: AttachmentId;
        /// The weapons that can have it, which are added first.
        WEAPONS weapons: Weapons<WeaponId>;
    }
    text {
        /// The name players see.
        TITLE title;
        /// The text in the armory.
        DESCRIPTION description;
    }
    uses {
        /// What the weapon fires with it, for a copy of one of the game's ammunitions, such as the Liberator's
        /// `AttachmentId(0x5F6938E0)`. Needs mod SDK 23 and the `nightly` feature.
        #[cfg(feature = "nightly")]
        PROJECTILE projectile: ProjectileId;
    }
    lists {
        /// The fields of the weapon that it sets, by component, in place of what its base sets or as well:
        /// `set_fields! { WeaponMagazine { capacity: Some(20) } }`, with [`set_fields!`](crate::set_fields). They are at most 16
        /// values, with the projectile. Needs mod SDK 23 and the `nightly` feature.
        #[cfg(feature = "nightly")]
        FIELDS fields: &'static dyn Settings<ResourceId>;
    }
    settings {
        /// The model of a magazine, a muzzle or an optic. The mod's data provides it, in the package of the weapon or one that
        /// is loaded for the session. The weapon's own model needs the joint for it, such as `attach_mag`. The others cannot
        /// have one.
        UNIT unit: Resource<Unit>;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, NAME);
        check_title(T::TITLE);
    }
}

/// HellForge makes it of the name.
pub(super) fn attachment_id(hf: &Mod<Init>, it: &(impl Attachment + ?Sized)) -> Result<AttachmentId, Error> {
    let name = own_name(hf, name_or(it.name(), it.type_name()), NAME)?;
    // `own_name` makes it of a `str`.
    Ok(AttachmentId(thin_hash(name.to_str().unwrap_or_default())))
}

/// What an attachment changes on its weapons, but for what its base does.
struct Changes<'a> {
    projectile: Option<Use<ProjectileId>>,
    fields: Option<&'a [&'static dyn Settings<ResourceId>]>,
}

impl<'a> Changes<'a> {
    #[cfg(feature = "nightly")]
    fn of(it: &'a (impl Attachment + ?Sized)) -> Self {
        Self { projectile: it.projectile(), fields: it.fields() }
    }

    #[cfg(not(feature = "nightly"))]
    fn of(_: &'a (impl Attachment + ?Sized)) -> Self {
        Self { projectile: None, fields: None }
    }
}

/// What it sets on its weapons, with HellForge's end of the list. Empty when it is all as its base has it.
fn values(hf: &Mod<Init>, name: &str, changes: &Changes<'_>) -> Result<Vec<sys::HfSet>, Error> {
    let mut values = Vec::new();
    changes.fields.unwrap_or_default().iter().for_each(|settings| settings.list(&mut values));
    if let Some(projectile) = changes.projectile {
        let projectile = ProjectileWeapon::PROJECTILE.with(projectile.id(hf)?.0);
        // Each record has one name in the crate, but it can have several addresses.
        // SAFETY: both are the names of records, which are C strings that last.
        let component = |set: &sys::HfSet| unsafe { CStr::from_ptr(set.field.component) };
        let same =
            |set: &sys::HfSet| set.field.offset == projectile.field.offset && component(set) == component(&projectile);
        valid(name, if values.iter().any(same) { Err(InvalidReason::ProjectileTwice) } else { Ok(()) })?;
        values.push(projectile);
    }
    let too_many = values.len() > sys::HF_ATTACHMENT_SETS as usize;
    valid(name, if too_many { Err(InvalidReason::AttachmentValues) } else { Ok(()) })?;
    if !values.is_empty() {
        // SAFETY: every part of it may be 0, and no component ends the list.
        values.push(unsafe { MaybeUninit::zeroed().assume_init() });
    }
    Ok(values)
}

pub(super) fn attachment(hf: &Mod<Init>, it: &(impl Attachment + ?Sized)) -> Result<AttachmentId, Error> {
    let name = name_or(it.name(), it.type_name());
    let c_name = own_name(hf, name, NAME)?;
    valid(name, check_title(it.title()))?;
    let changes = Changes::of(it);
    let needs = needs(17, &[(changes.projectile.is_some() || changes.fields.is_some(), 23)]);
    let _ = hf.require("add_attachment", needs, api_fn!(hf, add_attachment))?;
    let set = values(hf, name, &changes)?;
    let weapons = it.weapons().items(hf, |weapon| weapon.item)?;
    let [title, description] = [it.title(), it.description()].map(|text| text.map(c_text));
    call!(
        hf,
        add_attachment,
        needs,
        HfAttachment {
            base: it.base().0,
            name: c_name.as_ptr(),
            unit: it.unit().map_or(0, Resource::hash),
            name_text: title.as_deref().map_or(ptr::null(), CStr::as_ptr),
            description: description.as_deref().map_or(ptr::null(), CStr::as_ptr),
            weapons: weapons.as_ptr(),
            weapon_count: weapons.len() as u32,
            set: if set.is_empty() { ptr::null() } else { set.as_ptr() },
        }
    )
    .map(AttachmentId)
}

content! {
    /// A paint for weapons, as HellForge gets it.
    ///
    /// A type with a [`PaintDef`] has it, and so does [`PaintBuilder`]. Implement it yourself for a type whose values are only
    /// known in the init function. A type has one of the two traits, not both.
    trait Paint;
    /// A paint for weapons, which players choose in the armory, with settings that are known when the mod is built.
    ///
    /// It looks like its base until its textures are [swapped](Self::SWAPS). A paint sets the `material_lut` of each material
    /// of the weapons, which has the colours of its zones.
    ///
    /// ```
    /// use hellforge::content::{PaintDef, Resource, Texture};
    /// use hellforge::id::PaintId;
    /// use hellforge::vanilla::paint;
    /// use hellforge::{register, swaps, swatch};
    ///
    /// # mod data {
    /// #     use hellforge::content::{Resource, Texture};
    /// #     pub const TIGER: Resource<Texture> = Resource::new("yourname/your_mod/tiger");
    /// # }
    /// struct Tiger;
    /// #[register]
    /// impl PaintDef for Tiger {
    ///     const BASE: PaintId = paint::FOREST_CAMO;
    ///     const TITLE: Option<&'static str> = Some("Tiger Stripe");
    ///     swaps! { 0x6C93_BF50_B44E_FBEE => data::TIGER }
    ///     swatch! { 0xFF9A00, 0x1A1A1A }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The player has it from the start. HellForge refuses what is no paint for a base, and so does the build:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::*, id::*};
    /// # struct Tiger;
    /// impl PaintDef for Tiger {
    ///     const BASE: PaintId = PaintId(1);
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Tiger); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// Needs mod SDK 18.
    def PaintDef;
    /// A [`Paint`] whose settings are worked out in the init function: `PaintBuilder::new(name, base)`.
    builder PaintBuilder(base: PaintId);
    name {
        /// Its name, after the mod's id, from which its own id comes: when it changes, players have to choose it again. Without
        /// one it is the name of the type.
        NAME name
    }
    required {
        /// The one that it copies: one of [`vanilla::paint`](crate::vanilla::paint).
        BASE base: PaintId;
    }
    text {
        /// The name players see.
        TITLE title;
        /// The text in the armory.
        DESCRIPTION description;
    }
    uses {}
    lists {
        /// The textures of the base that the mod's take the place of, at most 16:
        /// `swaps! { 0x6C93_BF50_B44E_FBEE => data::TIGER }`, with [`swaps!`](crate::swaps).
        SWAPS swaps: TextureSwap;
        /// The colours on its card, 1 to 8: `swatch! { 0xFF9A00, 0x1A1A1A }`, with [`swatch!`](crate::swatch).
        SWATCH swatch: Color;
    }
    settings {
        /// The weapons that can have it, the mod's or the game's. Without these it is every weapon that can have the base.
        WEAPONS weapons: Weapons<ItemId>;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, NAME);
        check_title(T::TITLE);
        check_paint(T::BASE);
        check_look(T::SWAPS, T::SWATCH);
    }
}

content! {
    /// A look for a vehicle, the hellpod or the Pelican, as HellForge gets it.
    ///
    /// A type with a [`SkinDef`] has it, and so does [`SkinBuilder`]. Implement it yourself for a type whose values are only
    /// known in the init function. A type has one of the two traits, not both.
    trait Skin;
    /// A look for a vehicle, the hellpod or the Pelican, which players choose in the hangar, with settings that are known when
    /// the mod is built.
    ///
    /// It looks like its base until its textures are changed. Every model that has the base gets it too, such as all exosuits.
    ///
    /// ```
    /// use hellforge::content::{Resource, SkinDef, Texture};
    /// use hellforge::id::SkinId;
    /// use hellforge::vanilla::skin;
    /// use hellforge::{register, swatch};
    ///
    /// struct Tiger;
    /// #[register]
    /// impl SkinDef for Tiger {
    ///     const BASE: SkinId = skin::PELICAN_FOREST_CAMO;
    ///     const TITLE: Option<&'static str> = Some("Tiger Stripe");
    ///     const PATTERN_LUT: Option<Resource<Texture>> = Some(Resource::new("yourname/your_mod/stripe"));
    ///     swatch! { 0xFF9A00 }
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// The player has it from the start. Needs mod SDK 18.
    def SkinDef;
    /// A [`Skin`] whose settings are worked out in the init function: `SkinBuilder::new(name, base)`.
    builder SkinBuilder(base: SkinId);
    name {
        /// Its name, after the mod's id, from which its own id comes: when it changes, players have to choose it again. Without
        /// one it is the name of the type.
        NAME name
    }
    required {
        /// The one of the game's that it copies, such as those in [`vanilla::skin`](crate::vanilla::skin). It cannot be the
        /// default skin of a model: the mod's log says so when the game has loaded it.
        BASE base: SkinId;
    }
    text {
        /// The name players see, which the game has in capitals.
        TITLE title;
    }
    uses {}
    lists {
        /// The textures of the base that the mod's take the place of, at most 16, with [`swaps!`](crate::swaps).
        SWAPS swaps: TextureSwap;
        /// The colours on its card, 1 to 8, with [`swatch!`](crate::swatch).
        SWATCH swatch: Color;
    }
    settings {
        /// The colour of its stripes and trims: a texture of 3 by 1 whose first pixel has it, in place of every `pattern_lut` of
        /// the base.
        PATTERN_LUT pattern_lut: Resource<Texture>;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, NAME);
        check_title(T::TITLE);
        check_look(T::SWAPS, T::SWATCH);
    }
}

/// HellForge takes any other for a skin.
const fn check_paint(base: PaintId) -> Result<(), InvalidReason> {
    let paints = &paint::ALL;
    let mut i = 0;
    while i < paints.len() {
        if paints[i].0 == base.0 {
            return Ok(());
        }
        i += 1;
    }
    Err(InvalidReason::NotAPaint)
}

const fn check_look(swaps: Option<&[TextureSwap]>, swatch: Option<&[Color]>) -> Result<(), InvalidReason> {
    match (swaps, swatch) {
        (Some(swaps), _) if swaps.len() > sys::HF_PATTERN_SWAPS as usize => Err(InvalidReason::SwapCount),
        (_, Some(swatch)) if swatch.is_empty() || swatch.len() > sys::HF_PATTERN_COLOURS as usize => {
            Err(InvalidReason::SwatchCount)
        }
        _ => Ok(()),
    }
}

pub(super) fn paint(hf: &Mod<Init>, it: &(impl Paint + ?Sized)) -> Result<PaintId, Error> {
    let name = name_or(it.name(), it.type_name());
    valid(name, check_paint(it.base()))?;
    let _ = hf.require("add_pattern", 18, api_fn!(hf, add_pattern))?;
    let weapons = it.weapons().map_or(Ok(Vec::new()), |weapons| weapons.items(hf, |item| item))?;
    let look = Look { swaps: it.swaps(), swatch: it.swatch(), pattern_lut: None };
    pattern(hf, name, it.base().0, [it.title(), it.description()], look, &weapons).map(PaintId)
}

pub(super) fn skin(hf: &Mod<Init>, it: &(impl Skin + ?Sized)) -> Result<SkinId, Error> {
    let name = name_or(it.name(), it.type_name());
    let look = Look { swaps: it.swaps(), swatch: it.swatch(), pattern_lut: it.pattern_lut() };
    pattern(hf, name, it.base().0, [it.title(), None], look, &[]).map(SkinId)
}

struct Look<'a> {
    swaps: Option<&'a [TextureSwap]>,
    swatch: Option<&'a [Color]>,
    pattern_lut: Option<Resource<Texture>>,
}

/// HellForge has one call for paints and skins, and the base says which it is.
fn pattern(
    hf: &Mod<Init>,
    name: &str,
    base: u32,
    [title, description]: [Option<&str>; 2],
    look: Look,
    weapons: &[u32],
) -> Result<u32, Error> {
    let c_name = own_name(hf, name, NAME)?;
    valid(name, check_title(title))?;
    valid(name, check_look(look.swaps, look.swatch))?;
    let [title, description] = [title, description].map(|text| text.map(c_text));
    let swaps: Vec<_> = look.swaps.unwrap_or_default().iter().map(|swap| swap.to_raw()).collect();
    let colours: Vec<_> = look.swatch.unwrap_or_default().iter().map(|color| color.to_linear()).collect();
    call!(
        hf,
        add_pattern,
        18,
        HfPattern {
            base: base,
            name: c_name.as_ptr(),
            name_text: title.as_deref().map_or(ptr::null(), CStr::as_ptr),
            description: description.as_deref().map_or(ptr::null(), CStr::as_ptr),
            pattern_lut: look.pattern_lut.map_or(0, Resource::hash),
            swaps: swaps.as_ptr(),
            swap_count: swaps.len() as u32,
            colours: if colours.is_empty() { ptr::null() } else { colours.as_ptr() },
            colour_count: colours.len() as u32,
            weapons: weapons.as_ptr(),
            weapon_count: weapons.len() as u32,
        }
    )
}
