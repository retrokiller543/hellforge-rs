//! The session: its mods and what they added, content by name, and what HellForge tells the player.
//!
//! The calls are [methods of `Mod`](crate::Mod#the-session). Any thread can make them.

use std::ffi::{CString, c_char};
use std::mem::MaybeUninit;
use std::path::PathBuf;

use hellforge_sys::{self as sys, HfContent, HfModInfo};

use crate::content::Category;
use crate::context::array_text;
use crate::id::*;
use crate::module::{api_fn, text};
use crate::{Color, Context, Error, Mod};

/// A mod of the session, from [`Mod::mods`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ModInfo {
    /// Its id, such as `yourname.my-mod`. A Lua mod's is made from its name.
    pub id: String,
    /// What makes it a mod.
    pub kind: ModKind,
    /// Its folder. A Lua mod has none here.
    pub folder: Option<PathBuf>,
    /// The name that a Lua mod's runtime gave it. Other mods have none here.
    pub name: Option<String>,
    /// Whether it loaded. It has not when its init function failed, or its DLL did not load.
    pub loaded: bool,
}

/// What makes a [mod](ModInfo) one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ModKind {
    /// It has a DLL, as this one does.
    Code,
    /// It has only files that change the game's data.
    Stats,
    /// It is written in Lua, for HD2Runtime.
    Lua,
    /// It holds what the player changed in HellForge's own editors.
    Editor,
    /// A kind that this crate does not know.
    Other(u32),
}

impl ModKind {
    fn new(kind: u32) -> Self {
        match kind {
            sys::HF_MOD_CODE => Self::Code,
            sys::HF_MOD_STATS => Self::Stats,
            sys::HF_MOD_LUA => Self::Lua,
            sys::HF_MOD_EDITOR => Self::Editor,
            other => Self::Other(other),
        }
    }
}

/// Something that a mod added to the game, from [`Mod::added_content`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct AddedContent {
    /// The name it was added under, which [`Mod::find`] takes too.
    pub name: String,
    /// The id of the mod that added it.
    pub mod_id: String,
    /// That mod's folder.
    pub mod_folder: PathBuf,
    /// What it is.
    pub what: Added,
}

/// What a piece of [`AddedContent`] is. What is `None` is as its base has it, unless it says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[expect(missing_docs, reason = "the ids are named after what they are of")]
pub enum Added {
    /// A weapon for the armory. It is here from [`on_entities_ready`](Mod::on_entities_ready).
    Weapon {
        id: ItemId,
        base: ItemId,
        /// The weapon as an entity in the world.
        entity: Option<ResourceId>,
        base_entity: Option<ResourceId>,
        /// The beam that it fires, when a mod added that.
        beam: Option<BeamId>,
        /// The arc that it fires, when a mod added that.
        arc: Option<ArcId>,
        /// What its spray deals, when a mod added that.
        spray_damage: Option<DamageId>,
        /// Its name for players.
        title: Option<String>,
        /// Its designation, such as `AR-23`.
        designation: Option<String>,
    },
    Stratagem {
        id: StratagemId,
        base: StratagemId,
        /// Its name for players.
        title: Option<String>,
        /// The name of its icon's resource.
        icon: Option<String>,
        category: Option<Category>,
        /// The entities that its page in HellForge's editor shows, each with the one of the game's that it is a copy of.
        editor_entities: Vec<(ResourceId, ResourceId)>,
    },
    Entity {
        id: ResourceId,
        /// `None` when it has no base, but is put together from parts.
        base: Option<ResourceId>,
        /// Its name for players.
        title: Option<String>,
        /// Its designation, such as `A/MG-43`.
        designation: Option<String>,
    },
    Projectile {
        id: ProjectileId,
        base: ProjectileId,
        damage: Option<DamageId>,
        /// Its [title](crate::content::ProjectileDef::TITLE), which players do not see.
        title: Option<String>,
    },
    Damage {
        id: DamageId,
        /// `None` when it was made without one.
        base: Option<DamageId>,
    },
    Explosion {
        id: ExplosionId,
        base: ExplosionId,
        damage: Option<DamageId>,
    },
    Beam {
        id: BeamId,
        base: BeamId,
        damage: Option<DamageId>,
    },
    Arc {
        id: ArcId,
        base: ArcId,
        damage: Option<DamageId>,
    },
    /// A paint for weapons. It is here from [`on_game_loaded`](Mod::on_game_loaded).
    Paint {
        id: PaintId,
        base: PaintId,
        /// Its name for players.
        title: Option<String>,
        /// The colours on its card.
        swatch: Vec<Color>,
    },
    Booster {
        id: BoosterId,
        base: BoosterId,
        /// Its name for players.
        title: Option<String>,
    },
    /// A kind that this crate does not know, by its number in the SDK.
    Other {
        kind: u32,
        id: u64,
    },
}

/// A nonzero id as its type, which these are 32 bits of.
fn some<T>(id: u64, new: fn(u32) -> T) -> Option<T> {
    (id != 0).then(|| new(id as u32))
}

impl AddedContent {
    /// # Safety
    ///
    /// HellForge filled it in, so each pointer is null, or to a C string or a list that last for the session.
    unsafe fn read(raw: &HfContent) -> Self {
        // SAFETY: the caller's promise.
        let string = |at: *const c_char| unsafe { text(at) }.into_owned();
        let optional = |at: *const c_char| (!at.is_null()).then(|| string(at));
        let (title, designation) = (optional(raw.title), optional(raw.designation));
        let (id, base, damage) = (raw.id as u32, raw.base as u32, some(raw.link, DamageId));
        let what = match raw.kind {
            sys::HF_KIND_ITEM => Added::Weapon {
                id: ItemId(id),
                base: ItemId(base),
                entity: ResourceId::try_new(raw.entity),
                base_entity: ResourceId::try_new(raw.base_entity),
                beam: some(raw.beam.into(), BeamId),
                arc: some(raw.arc.into(), ArcId),
                spray_damage: some(raw.spray_damage.into(), DamageId),
                title,
                designation,
            },
            sys::HF_KIND_STRATAGEM => Added::Stratagem {
                id: StratagemId(id),
                base: StratagemId(base),
                title,
                icon: optional(raw.icon),
                category: Category::from_raw(raw.category),
                // SAFETY: the caller's promise.
                editor_entities: unsafe { editor_entities(raw.editor_entities) },
            },
            sys::HF_KIND_DAMAGE => Added::Damage { id: DamageId(id), base: some(raw.base, DamageId) },
            sys::HF_KIND_PROJECTILE => {
                Added::Projectile { id: ProjectileId(id), base: ProjectileId(base), damage, title }
            }
            sys::HF_KIND_EXPLOSION => Added::Explosion { id: ExplosionId(id), base: ExplosionId(base), damage },
            sys::HF_KIND_WEAPON_BEAM => Added::Beam { id: BeamId(id), base: BeamId(base), damage },
            sys::HF_KIND_ARC => Added::Arc { id: ArcId(id), base: ArcId(base), damage },
            sys::HF_KIND_BOOSTER => Added::Booster { id: BoosterId(id), base: BoosterId(base), title },
            sys::HF_KIND_WEAPON_PATTERN => Added::Paint {
                id: PaintId(id),
                base: PaintId(base),
                title,
                // SAFETY: the caller's promise.
                swatch: unsafe { swatch(raw.colours.cast(), raw.colour_count as usize) },
            },
            kind => match ResourceId::try_new(raw.id) {
                Some(id) if kind == sys::HF_KIND_ENTITY => {
                    Added::Entity { id, base: ResourceId::try_new(raw.base), title, designation }
                }
                _ => Added::Other { kind, id: raw.id },
            },
        };
        Self { name: string(raw.name), mod_id: string(raw.mod_), mod_folder: string(raw.folder).into(), what }
    }
}

/// # Safety
///
/// `at` is null, or starts a list that ends with an entity of 0.
unsafe fn editor_entities(mut at: *const sys::HfEditorEntity) -> Vec<(ResourceId, ResourceId)> {
    let mut entities = Vec::new();
    while !at.is_null() {
        // SAFETY: the caller's promise. The last one was not the end.
        let entity = unsafe { *at };
        let Some(id) = ResourceId::try_new(entity.entity) else { break };
        entities.extend(ResourceId::try_new(entity.like).map(|like| (id, like)));
        // SAFETY: as above.
        at = unsafe { at.add(1) };
    }
    entities
}

/// # Safety
///
/// `at` is null, or starts this many colours.
unsafe fn swatch(at: *const [f32; 3], count: usize) -> Vec<Color> {
    if at.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller's promise.
    unsafe { std::slice::from_raw_parts(at, count) }.iter().copied().map(Color::from_linear).collect()
}

/// HellForge's latest message for the player, from [`Mod::notice`]: mostly why a co-op lobby could not be joined.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Notice {
    /// Goes up with every new one, so a number that has changed means there is something to read.
    pub number: u32,
    /// How much it matters.
    pub kind: NoticeKind,
    /// Its first line.
    pub title: String,
    /// The rest, of up to 8 lines.
    pub text: String,
}

/// How much a [`Notice`] matters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NoticeKind {
    /// Something to know.
    Info,
    /// Something that went wrong.
    Error,
    /// Something that HellForge shows as only a small note, such as that a friend could not join.
    Brief,
    /// A kind that this crate does not know.
    Other(u32),
}

/// Whose changes to the game's data this machine plays with, from [`Mod::stats_source`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StatsSource {
    /// Its own. So it is when playing alone, and in a lobby where every player keeps their own.
    Own,
    /// The host's, who shares them with the lobby. On the host's machine, those are its own.
    Host,
    /// A source that this crate does not know.
    Other(u32),
}

/// When this mod was loaded, from [`Mod::load_phase`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LoadPhase {
    /// As the game started.
    Boot,
    /// Into the running game, which only happens to a mod with `"live": true` in its manifest.
    Live,
    /// A time that this crate does not know.
    Other(u32),
}

mod sealed {
    pub trait Sealed {}
}

/// An id that [`Mod::find`] can find by a name.
pub trait Named: sealed::Sealed + Sized {
    #[doc(hidden)]
    const KIND: u32;
    #[doc(hidden)]
    fn from_found(id: u64) -> Option<Self>;
}

macro_rules! named {
    ($($id:ident: $kind:ident, $new:expr;)*) => {$(
        impl sealed::Sealed for $id {}
        impl Named for $id {
            const KIND: u32 = sys::$kind;

            fn from_found(id: u64) -> Option<Self> {
                $new(id)
            }
        }
    )*};
}
named! {
    ItemId: HF_KIND_ITEM, |id| some(id, ItemId);
    ResourceId: HF_KIND_ENTITY, ResourceId::try_new;
    ProjectileId: HF_KIND_PROJECTILE, |id| some(id, ProjectileId);
    DamageId: HF_KIND_DAMAGE, |id| some(id, DamageId);
    ExplosionId: HF_KIND_EXPLOSION, |id| some(id, ExplosionId);
    BeamId: HF_KIND_WEAPON_BEAM, |id| some(id, BeamId);
    ArcId: HF_KIND_ARC, |id| some(id, ArcId);
    StratagemId: HF_KIND_STRATAGEM, |id| some(id, StratagemId);
    PackageId: HF_KIND_PACKAGE, |id: u64| (id != 0).then_some(PackageId(id));
    BoosterId: HF_KIND_BOOSTER, |id| some(id, BoosterId);
    TagId: HF_KIND_TAG, |id: u64| (id != 0).then_some(TagId(id));
}

/// # The session
///
/// What there is in the session besides this mod. [`session`](Self::session) says who is in it.
impl<C: Context> Mod<C> {
    /// The mods of the session, this one too: those with a DLL or files in the order they load, then those in Lua.
    ///
    /// Lua mods come in once they run, and with `"live": true` in its manifest a mod can come and go while the game runs.
    /// [`on_mods_changed`](Self::on_mods_changed) tells of that.
    ///
    /// Needs mod SDK 10.
    ///
    /// ```
    /// # use hellforge::{Error, Loader, Mod};
    /// fn has_vanilla_plus(hf: &Mod<Loader>) -> Result<bool, Error> {
    ///     Ok(hf.mods()?.iter().any(|other| other.id == "skyeshade.vanilla-plus" && other.loaded))
    /// }
    /// ```
    #[crate::since(10)]
    pub fn mods(&self) -> Result<Vec<ModInfo>, Error> {
        let mods = self.require("mods", 10, api_fn!(self, mods))?;
        let read = |index| {
            // SAFETY: every part of it may be 0.
            let mut out: HfModInfo = unsafe { MaybeUninit::zeroed().assume_init() };
            out.size = size_of::<HfModInfo>() as u32;
            // SAFETY: the loader's function, with this mod and room for as much as `size` says.
            let found = unsafe { mods(self.raw().as_ptr(), index, &mut out) } != 0;
            // SAFETY: each is null or a C string that lasts for the session.
            let string = |at| unsafe { text(at) }.into_owned();
            let unless_empty = |at| Some(string(at)).filter(|text| !text.is_empty());
            found.then(|| ModInfo {
                id: string(out.id),
                kind: ModKind::new(out.kind),
                folder: unless_empty(out.folder).map(PathBuf::from),
                name: unless_empty(out.name),
                loaded: out.loaded != 0,
            })
        };
        Ok((0..).map_while(read).collect())
    }

    /// Everything that the session's mods added to the game, this one too.
    ///
    /// It is complete from [`on_game_loaded`](Self::on_game_loaded) on, but for the weapons, explosions, beams and arcs.
    /// Those are in from [`on_entities_ready`](Self::on_entities_ready) and
    /// [`on_projectiles_ready`](Self::on_projectiles_ready), once the game has them.
    ///
    /// Needs mod SDK 7.
    ///
    /// ```
    /// # use hellforge::session::Added;
    /// # use hellforge::{Loader, Mod, Result};
    /// #[hellforge::on(entities_ready)]
    /// fn list_weapons(hf: &Mod<Loader>) -> Result {
    ///     for added in hf.added_content()? {
    ///         if let Added::Weapon { id, .. } = added.what {
    ///             hf.log(format_args!("{} is {id}, from {}", added.name, added.mod_id));
    ///         }
    ///     }
    ///     Ok(())
    /// }
    /// # fn main() {}
    /// ```
    #[crate::since(7)]
    pub fn added_content(&self) -> Result<Vec<AddedContent>, Error> {
        let content = self.require("content", 7, api_fn!(self, content))?;
        let read = |index| {
            // SAFETY: every part of it may be 0.
            let mut out: HfContent = unsafe { MaybeUninit::zeroed().assume_init() };
            out.size = size_of::<HfContent>() as u32;
            // SAFETY: the loader's function, with this mod and room for as much as `size` says.
            let found = unsafe { content(self.raw().as_ptr(), index, &mut out) } != 0;
            // SAFETY: HellForge filled it in. An older one leaves the end as it is, which is 0.
            found.then(|| unsafe { AddedContent::read(&out) })
        };
        Ok((0..).map_while(read).collect())
    }

    /// The id of something by its name, or `None` when there is no such thing.
    ///
    /// This is for a name that is known only while the mod runs, such as from a file that the player writes.
    /// [`vanilla`](crate::vanilla) has the game's own content as constants. The type says what to look for:
    ///
    /// ```
    /// # use hellforge::{Error, Loader, Mod};
    /// use hellforge::id::{DamageId, ResourceId};
    ///
    /// # fn example(hf: &Mod<Loader>) -> Result<(), Error> {
    /// let pelican: Option<ResourceId> = hf.find("Pelican Transport")?;
    /// let bolt = hf.find::<DamageId>("skyeshade.talon-liberator:bolt_damage")?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// The game's own have the names of HellForge's catalogue, which the docs of `vanilla`'s constants have before any ` - `. What a
    /// mod added has the [name](AddedContent::name) it was added under. Packages and tags are only the game's own.
    ///
    /// An id of something else is not found:
    ///
    /// ```compile_fail,E0277
    /// # fn example(hf: &hellforge::Mod<hellforge::Loader>) {
    /// let _ = hf.find::<hellforge::id::EntityId>("Pelican Transport");
    /// # }
    /// ```
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn find<T: Named>(&self, name: &str) -> Result<Option<T>, Error> {
        let find = self.require("find", 6, api_fn!(self, find))?;
        // No name has a NUL.
        let Ok(name) = CString::new(name) else { return Ok(None) };
        // SAFETY: the loader's function, with a C string, which it does not keep.
        Ok(T::from_found(unsafe { find(T::KIND, name.as_ptr()) }))
    }

    /// HellForge's latest message for the player, or `None` before the first.
    ///
    /// Needs mod SDK 12.
    #[crate::since(12)]
    pub fn notice(&self) -> Result<Option<Notice>, Error> {
        let notice = self.require("notice", 12, api_fn!(self, notice))?;
        // SAFETY: the loader's function, with this mod, copies the message in under a lock of its own. Every part of it
        // may be 0.
        let out = unsafe {
            let mut out = MaybeUninit::<sys::HfNotice>::zeroed();
            notice(self.raw().as_ptr(), out.as_mut_ptr());
            out.assume_init()
        };
        Ok((out.version != 0).then(|| Notice {
            number: out.version,
            kind: match out.kind {
                sys::HF_NOTICE_INFO => NoticeKind::Info,
                sys::HF_NOTICE_ERROR => NoticeKind::Error,
                sys::HF_NOTICE_BRIEF => NoticeKind::Brief,
                other => NoticeKind::Other(other),
            },
            title: array_text(&out.title),
            text: array_text(&out.text),
        }))
    }

    /// The folder of the session's logs, where `modloader.log` and each mod's `mod-<id>.log` are. `None` when the session
    /// has none.
    ///
    /// Needs mod SDK 6.
    #[crate::since(6)]
    pub fn logs_folder(&self) -> Result<Option<PathBuf>, Error> {
        let logs_folder = self.require("logs_folder", 6, api_fn!(self, logs_folder))?;
        // SAFETY: the loader's function, with this mod. Its text lasts for the session.
        let folder = unsafe { text(logs_folder(self.raw().as_ptr())) };
        Ok((!folder.is_empty()).then(|| folder.into_owned().into()))
    }

    /// Whose changes to the game's data this machine plays with now.
    ///
    /// Needs mod SDK 15.
    #[crate::since(15)]
    pub fn stats_source(&self) -> Result<StatsSource, Error> {
        let stats_source = self.require("stats_source", 15, api_fn!(self, stats_source))?;
        // SAFETY: the loader's function, with this mod.
        Ok(match unsafe { stats_source(self.raw().as_ptr()) } {
            sys::HF_STATS_OWN => StatsSource::Own,
            sys::HF_STATS_HOST => StatsSource::Host,
            other => StatsSource::Other(other),
        })
    }

    /// Whether this mod was loaded as the game started, or into the running game.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    pub fn load_phase(&self) -> Result<LoadPhase, Error> {
        let load_phase = self.require("load_phase", 16, api_fn!(self, load_phase))?;
        // SAFETY: the loader's function, with this mod.
        Ok(match unsafe { load_phase(self.raw().as_ptr()) } {
            sys::HF_LOAD_BOOT => LoadPhase::Boot,
            sys::HF_LOAD_LIVE => LoadPhase::Live,
            other => LoadPhase::Other(other),
        })
    }
}
