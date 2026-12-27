//! The types of the settings of stratagems and entities that are plain numbers or text in HellForge.

use std::ffi::CStr;
use std::num::NonZeroU16;
use std::ops::BitOr;
use std::time::Duration;

use hellforge_sys as sys;

use super::{Use, vanilla};
use crate::fields::Record;
use crate::id::*;
use crate::{Error, Init, Mod};

/// One step of a stratagem's code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// ⬆
    Up,
    /// ➡
    Right,
    /// ⬇
    Down,
    /// ⬅
    Left,
}

impl Direction {
    pub(super) const fn letter(self) -> char {
        match self {
            Self::Up => 'U',
            Self::Right => 'R',
            Self::Down => 'D',
            Self::Left => 'L',
        }
    }
}

/// How often a player can call a stratagem in a mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Uses {
    /// As often as they like.
    Unlimited,
    /// This often: `Uses::times(3)`.
    Times(NonZeroU16),
}

impl Uses {
    /// This often.
    ///
    /// # Panics
    ///
    /// For 0. In a `const`, that is a compile error.
    pub const fn times(times: u16) -> Self {
        Self::Times(NonZeroU16::new(times).expect("a stratagem has at least one use"))
    }

    pub(super) fn to_raw(self) -> i32 {
        match self {
            Self::Unlimited => -1,
            Self::Times(times) => times.get().into(),
        }
    }
}

/// A package of the game's own resources, such as the one that a stratagem loads for the mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Package {
    /// None at all.
    None,
    /// This one, such as [`package::PELICAN_GUNSHIP`](crate::vanilla::package::PELICAN_GUNSHIP).
    Id(PackageId),
}

impl Package {
    pub(super) fn to_raw(self) -> u64 {
        match self {
            Self::None => u64::MAX,
            Self::Id(id) => id.0,
        }
    }
}

/// The kind of stratagem, which gives its colour and its section in the loadout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Category {
    /// Red: orbital and Eagle strikes.
    Offensive = sys::HF_CATEGORY_OFFENSIVE,
    /// Those of missions.
    Mission = sys::HF_CATEGORY_MISSION,
    /// Blue: support weapons, backpacks and vehicles.
    Supply = sys::HF_CATEGORY_SUPPLY,
    /// Green: sentries, emplacements and mines.
    Defensive = sys::HF_CATEGORY_DEFENSIVE,
    /// Special ones.
    Special = sys::HF_CATEGORY_SPECIAL,
}

impl Category {
    /// `None` for 0, which HellForge has for the base's, and for one this crate does not know.
    pub(crate) fn from_raw(category: u32) -> Option<Self> {
        [Self::Offensive, Self::Mission, Self::Supply, Self::Defensive, Self::Special]
            .into_iter()
            .find(|&known| known as u32 == category)
    }
}

/// The colour of the beam over a stratagem's beacon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum Beacon {
    /// Red.
    Red = sys::HF_BEAM_RED,
    /// Blue.
    Blue = sys::HF_BEAM_BLUE,
    /// Yellow.
    Yellow = sys::HF_BEAM_YELLOW,
}

/// What a stratagem is, as the game marks it: `Traits::HELLPOD.and(Traits::SENTRY)`, or with `|` outside a `const`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Traits(u32);

macro_rules! traits {
    ($($(#[$doc:meta])* $name:ident = $constant:ident;)*) => {
        impl Traits {
            $($(#[$doc])* pub const $name: Self = Self(sys::$constant);)*

            /// These and the others.
            pub const fn and(self, others: Self) -> Self {
                Self(self.0 | others.0)
            }

            pub(super) const fn to_raw(self) -> u32 {
                self.0
            }
        }
    };
}
traits! {
    /// A support weapon.
    SUPPORT_WEAPON = HF_TRAIT_SUPPORT_WEAPON;
    /// A hellpod delivers it.
    HELLPOD = HF_TRAIT_HELLPOD;
    /// Bombs, barrages, mines and grenade launchers.
    EXPLOSIVE = HF_TRAIT_EXPLOSIVE;
    /// A backpack, a drone or a weapon with a pack.
    BACKPACK = HF_TRAIT_BACKPACK;
    /// An orbital strike.
    ORBITAL = HF_TRAIT_ORBITAL;
    /// A vehicle, of which a loadout has one.
    VEHICLE = HF_TRAIT_VEHICLE;
    /// An incendiary.
    FIRE = HF_TRAIT_FIRE;
    /// An Eagle. HellForge has not confirmed the name.
    EAGLE = HF_TRAIT_EAGLE;
    /// An automated sentry.
    SENTRY = HF_TRAIT_SENTRY;
    /// Cargo containers and drills. The name is HellForge's guess.
    CARGO = HF_TRAIT_CARGO;
    /// Gas.
    GAS = HF_TRAIT_GAS;
    /// Goes through armour.
    ARMOR_PIERCING = HF_TRAIT_ARMOR_PIERCING;
    /// Against tanks.
    ANTI_TANK = HF_TRAIT_ANTI_TANK;
    /// Controls crowds: machine guns, mortars, mines and cluster bombs.
    CROWD_CONTROL = HF_TRAIT_CROWD_CONTROL;
    /// Thrown away after use.
    EXPENDABLE = HF_TRAIT_EXPENDABLE;
    /// Overheats.
    HEAT = HF_TRAIT_HEAT;
    /// Fires a beam.
    BEAM = HF_TRAIT_BEAM;
    /// Has to be charged.
    CHARGE = HF_TRAIT_CHARGE;
    /// An exosuit. A new one takes the place of the loadout's.
    EXOSUIT = HF_TRAIT_EXOSUIT;
    /// A fast recon vehicle.
    FRV = HF_TRAIT_FRV;
    /// A tank.
    TANK = HF_TRAIT_TANK;
    /// A melee weapon.
    MELEE = HF_TRAIT_MELEE;
    /// Held in one hand.
    ONE_HANDED = HF_TRAIT_ONE_HANDED;
    /// Guided.
    GUIDED = HF_TRAIT_GUIDED;
    /// Sticks to things.
    STICKY = HF_TRAIT_STICKY;
    /// Fires an arc.
    ARC = HF_TRAIT_ARC;
    /// Stuns.
    STUN = HF_TRAIT_STUN;
}

impl BitOr for Traits {
    type Output = Self;

    fn bitor(self, others: Self) -> Self {
        self.and(others)
    }
}

/// The hellpod that support weapons and sentries come in. HellForge's own mods use this id, but its headers have no name for
/// it.
const HELLPOD: ResourceId = ResourceId::new(0x73F8_498B_FFDC_F415);

/// The silo that the game's rack comes in, from HellForge's own mods as well.
const SILO_HELLPOD: ResourceId = ResourceId::new(0xFBE7_5EC4_4E7C_9A50);

/// What a stratagem calls in, and what delivers it. The base must be a stratagem that is delivered in the same way.
#[derive(Debug, Clone, Copy)]
pub struct Payload {
    entity: Option<Use<ResourceId>>,
    carrier: Option<Use<ResourceId>>,
}

impl Payload {
    /// An entity that comes in a hellpod, such as a sentry.
    pub const fn hellpod(entity: Use<ResourceId>) -> Self {
        Self { entity: Some(entity), carrier: Some(vanilla(HELLPOD)) }
    }

    /// A silo's rack. The base is a silo's, such as [`MS11_SOLO_SILO`](crate::vanilla::stratagem::MS11_SOLO_SILO).
    pub const fn silo(rack: Use<ResourceId>) -> Self {
        Self { entity: Some(rack), carrier: Some(vanilla(SILO_HELLPOD)) }
    }

    /// A Pelican with nothing to deliver. The base is a Pelican's, such as
    /// [`EXO45_PATRIOT`](crate::vanilla::stratagem::EXO45_PATRIOT).
    pub const fn pelican(pelican: Use<ResourceId>) -> Self {
        Self { entity: None, carrier: Some(pelican) }
    }

    /// A Pelican that delivers something. The base is a Pelican's, such as
    /// [`EXO45_PATRIOT`](crate::vanilla::stratagem::EXO45_PATRIOT).
    pub const fn pelican_with(pelican: Use<ResourceId>, cargo: Use<ResourceId>) -> Self {
        Self { entity: Some(cargo), carrier: Some(pelican) }
    }

    /// An entity that nothing delivers, as for an orbital barrage.
    pub const fn direct(entity: Use<ResourceId>) -> Self {
        Self { entity: Some(entity), carrier: None }
    }

    /// As HellForge takes it: the entity, or 0, and then its carrier.
    pub(super) fn ids(self, hf: &Mod<Init>) -> Result<Vec<u64>, Error> {
        let mut ids = vec![self.entity.map_or(Ok(0), |entity| entity.id(hf).map(u64::from))?];
        if let Some(carrier) = self.carrier {
            ids.push(carrier.id(hf)?.into());
        }
        Ok(ids)
    }
}

/// An entity that another one carries, such as a Pelican's turret.
#[derive(Debug, Clone, Copy)]
pub struct Mount {
    pub(super) slot: u32,
    pub(super) entity: Use<ResourceId>,
}

impl Mount {
    /// In this slot, from 0 to 4. A Pelican's chin is slot 0.
    pub const fn new(slot: u32, entity: Use<ResourceId>) -> Self {
        Self { slot, entity }
    }
}

/// The [`BASE`](super::EntityDef::BASE) of an entity of [`kind::Parts`](super::kind::Parts), which has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoBase;

impl From<NoBase> for Option<ResourceId> {
    fn from(_: NoBase) -> Self {
        None
    }
}

/// A component of an entity, with the record that it has in another one: see [`EntityDef::PARTS`](super::EntityDef::PARTS).
#[derive(Debug, Clone, Copy)]
pub struct Part {
    pub(super) component: Component,
    pub(super) from: Option<Use<ResourceId>>,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Component {
    Named(&'static CStr),
    Numbered(u16),
}

impl Part {
    /// The component `R` as this entity has it: `Part::of::<fields::Behavior>(vanilla(entity::CHARGER))`.
    ///
    /// It can be from one of the mod's own entities, with [`own`](super::own).
    ///
    /// Only the [records](crate::fields) of entities are components:
    ///
    /// ```compile_fail,E0271
    /// use hellforge::content::{Part, vanilla};
    /// use hellforge::{fields, vanilla::entity};
    ///
    /// const PART: Part = Part::of::<fields::DamageInfo>(vanilla(entity::CHARGER));
    /// ```
    pub const fn of<R: Record<Id = ResourceId>>(from: Use<ResourceId>) -> Self {
        Self { component: Component::Named(R::NAME), from: Some(from) }
    }

    /// A component that has no records, by its number in the game. HellForge has no names for them.
    ///
    /// # Panics
    ///
    /// For 324 and above, which no component has. In a `const`, that is a compile error.
    pub const fn numbered(component: u16) -> Self {
        assert!(component < 324, "the game has the components 0 to 323");
        Self { component: Component::Numbered(component), from: None }
    }
}

/// How a Pelican flies around the beacon while it holds there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Orbit {
    /// How far from the beacon it is, in metres: above 0, at most 200.
    pub radius: f32,
    /// How far above the beacon it is, in metres: above 0, at most 200.
    pub height: f32,
}

/// How long a Pelican's turret fires at a time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Burst {
    /// This long: above 0, at most 60 seconds. The game's own turret fires for half a second.
    For(Duration),
    /// For as long as it has a target.
    WhileTargeting,
}

/// An entity whose fields the page of a stratagem in HellForge's in-game editor shows.
#[derive(Debug, Clone, Copy)]
pub struct EditorEntity {
    pub(super) entity: Use<ResourceId>,
    pub(super) like: ResourceId,
}

impl EditorEntity {
    /// An entity of the mod's, in the place of one of the game's that the page has.
    pub const fn new(entity: Use<ResourceId>, like: ResourceId) -> Self {
        Self { entity, like }
    }
}
