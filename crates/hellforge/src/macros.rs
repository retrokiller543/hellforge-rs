//! Macros for the constants of a definition that are lists, whose types are longer than what they say.

/// Sets the [`PARTS`](crate::content::EntityDef::PARTS) of an entity: each component, by its [record](crate::fields), and
/// the entity it is from.
///
/// ```
/// use hellforge::content::{EntityDef, kind, vanilla};
/// use hellforge::id::ResourceId;
/// use hellforge::vanilla::entity;
///
/// struct Brute;
///
/// impl EntityDef for Brute {
///     type Kind = kind::Any;
///     const BASE: ResourceId = entity::BILE_WARRIOR;
///     // It walks as a Charger does.
///     hellforge::parts! { Locomotion: vanilla(entity::CHARGER) }
/// }
/// ```
///
/// A component that has no record is its [number](crate::content::Part::numbered) alone: `parts! { 52 }`.
#[macro_export]
macro_rules! parts {
    ($($component:tt $(: $from:expr)?),+ $(,)?) => {
        const PARTS: ::core::option::Option<&'static [$crate::content::Part]> =
            ::core::option::Option::Some(&[$($crate::__part!($component $(, $from)?)),+]);
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __part {
    ($component:ident, $from:expr) => {
        $crate::content::Part::of::<$crate::fields::$component>($from)
    };
    ($number:literal) => {
        $crate::content::Part::numbered($number)
    };
}

/// Sets the [`MOUNTS`](crate::content::EntityDef::MOUNTS) of an entity: the slot, and what is in it.
///
/// ```
/// # use hellforge::content::{EntityDef, kind, vanilla};
/// # use hellforge::id::ResourceId;
/// # use hellforge::vanilla::entity;
/// # struct Bird;
/// impl EntityDef for Bird {
///     type Kind = kind::Any;
///     const BASE: ResourceId = entity::PELICAN_TRANSPORT;
///     hellforge::mounts! { 0: vanilla(entity::PELICAN_TURRET) }
/// }
/// ```
#[macro_export]
macro_rules! mounts {
    ($($slot:literal: $entity:expr),+ $(,)?) => {
        const MOUNTS: ::core::option::Option<&'static [$crate::content::Mount]> =
            ::core::option::Option::Some(&[$($crate::content::Mount::new($slot, $entity)),+]);
    };
}

/// Sets the `FIELDS` of an [entity](crate::content::EntityDef::FIELDS) or a [weapon](crate::content::WeaponDef::FIELDS), by
/// the names of [`fields::settings`](crate::fields::settings). What is left out is the base's.
///
/// ```
/// # use hellforge::content::{EntityDef, kind};
/// # use hellforge::id::ResourceId;
/// # use hellforge::vanilla::entity;
/// # struct Tough;
/// impl EntityDef for Tough {
///     type Kind = kind::Any;
///     const BASE: ResourceId = entity::BILE_WARRIOR;
///     hellforge::set_fields! {
///         Health { health: Some(400), constitution: Some(3) }
///     }
/// }
/// ```
#[macro_export]
macro_rules! set_fields {
    ($($component:ident { $($field:ident: $value:expr),+ $(,)? })+) => {
        const FIELDS: ::core::option::Option<
            &'static [&'static dyn $crate::fields::Settings<$crate::id::ResourceId>],
        > = ::core::option::Option::Some(&[$(
            &$crate::fields::settings::$component {
                $($field: $value,)+
                ..$crate::fields::settings::$component::BASE
            }
        ),+]);
    };
}

/// Sets the [`CODE`](crate::content::StratagemDef::CODE) of a stratagem.
///
/// ```
/// # use hellforge::content::{Payload, StratagemDef, Use, kind, vanilla};
/// # use hellforge::id::StratagemId;
/// # use hellforge::vanilla::stratagem;
/// # struct Call;
/// impl StratagemDef for Call {
///     type Kind = kind::Any;
///     const NAME: &'static str = "call";
///     const BASE: StratagemId = stratagem::AMG43_MACHINE_GUN_SENTRY;
///     hellforge::code! { Down, Up, Right, Right, Left }
/// }
/// ```
#[macro_export]
macro_rules! code {
    ($($direction:ident),+ $(,)?) => {
        const CODE: ::core::option::Option<&'static [$crate::content::Direction]> =
            ::core::option::Option::Some(&[$($crate::content::Direction::$direction),+]);
    };
}

/// Sets the [`ADD_TAGS`](crate::content::EntityDef::ADD_TAGS) of an entity: `add_tags! { tag::NO_KILL_CREDIT }`.
#[macro_export]
macro_rules! add_tags {
    ($($tag:expr),+ $(,)?) => {
        const ADD_TAGS: ::core::option::Option<&'static [$crate::id::TagId]> =
            ::core::option::Option::Some(&[$($tag),+]);
    };
}

/// Sets the [`REMOVE_TAGS`](crate::content::EntityDef::REMOVE_TAGS) of an entity: `remove_tags! { tag::NO_KILL_CREDIT }`.
#[macro_export]
macro_rules! remove_tags {
    ($($tag:expr),+ $(,)?) => {
        const REMOVE_TAGS: ::core::option::Option<&'static [$crate::id::TagId]> =
            ::core::option::Option::Some(&[$($tag),+]);
    };
}

/// Sets the [`EDITOR_ENTITIES`](crate::content::StratagemDef::EDITOR_ENTITIES) of a stratagem: an entity of the mod's, and
/// the one of the game's whose place it takes.
///
/// ```
/// # use hellforge::content::{EntityDef, StratagemDef, kind, own};
/// # use hellforge::id::{ResourceId, StratagemId};
/// # use hellforge::vanilla::{entity, stratagem};
/// # struct Gatling;
/// # impl EntityDef for Gatling { type Kind = kind::Any; const BASE: ResourceId = entity::GATLING_SENTRY; }
/// # struct Call;
/// impl StratagemDef for Call {
///     type Kind = kind::Any;
///     const NAME: &'static str = "call";
///     const BASE: StratagemId = stratagem::AG16_GATLING_SENTRY;
///     hellforge::editor_entities! { own(&Gatling) => entity::GATLING_SENTRY }
/// }
/// ```
#[macro_export]
macro_rules! editor_entities {
    ($($entity:expr => $like:expr),+ $(,)?) => {
        const EDITOR_ENTITIES: ::core::option::Option<&'static [$crate::content::EditorEntity]> =
            ::core::option::Option::Some(&[$($crate::content::EditorEntity::new($entity, $like)),+]);
    };
}

/// Sets the [`WITH_TAGS`](crate::content::EnemyDef::WITH_TAGS) of an enemy: `with_tags! { DirectorTag::BUG_ACID }`.
#[macro_export]
macro_rules! with_tags {
    ($($tag:expr),+ $(,)?) => {
        const WITH_TAGS: ::core::option::Option<&'static [$crate::content::DirectorTag]> =
            ::core::option::Option::Some(&[$($tag),+]);
    };
}

/// Sets the [`WITHOUT_TAGS`](crate::content::EnemyDef::WITHOUT_TAGS) of an enemy: `without_tags! { DirectorTag::BUG_ACID }`.
#[macro_export]
macro_rules! without_tags {
    ($($tag:expr),+ $(,)?) => {
        const WITHOUT_TAGS: ::core::option::Option<&'static [$crate::content::DirectorTag]> =
            ::core::option::Option::Some(&[$($tag),+]);
    };
}

/// Sets the [`PACKAGES`](crate::content::EnemyDef::PACKAGES) of an enemy: `packages! { Package::Id(sys::HF_PACKAGE_...) }`.
///
/// ```
/// use hellforge::content::{DirectorTag, EnemyDef, Factions, Group, Package, Use, vanilla};
/// use hellforge::id::ResourceId;
/// use hellforge::vanilla::entity;
/// use hellforge::{packages, sys, with_tags, without_tags};
///
/// struct Charger;
///
/// impl EnemyDef for Charger {
///     const UNIT: Use<ResourceId> = vanilla(entity::CHARGER);
///     const GROUP: Option<Group> = Some(Group::own("chargers"));
///     const FACTIONS: Option<Factions> = Some(Factions::TERMINIDS);
///     const COST: Option<f32> = Some(40.0);
///     with_tags! { DirectorTag::BUG_ACID }
///     without_tags! { DirectorTag::BUG_PREDATORS }
///     packages! { Package::Id(sys::HF_PACKAGE_PELICAN_GUNSHIP) }
/// }
/// ```
#[macro_export]
macro_rules! packages {
    ($($package:expr),+ $(,)?) => {
        const PACKAGES: ::core::option::Option<&'static [$crate::content::Package]> =
            ::core::option::Option::Some(&[$($package),+]);
    };
}

/// Sets the textures that a [`PaintDef`](crate::content::PaintDef) or a [`SkinDef`](crate::content::SkinDef) changes: the
/// game's, by its number, and the mod's that takes its place. `swaps! { 0x6C93_BF50_B44E_FBEE => data::TIGER }`.
#[macro_export]
macro_rules! swaps {
    ($($from:expr => $to:expr),+ $(,)?) => {
        const SWAPS: ::core::option::Option<&'static [$crate::content::TextureSwap]> =
            ::core::option::Option::Some(&[$($crate::content::TextureSwap::new($from, $to)),+]);
    };
}

/// Sets the colours on the card of a [`PaintDef`](crate::content::PaintDef) or a [`SkinDef`](crate::content::SkinDef), as on
/// the web: `swatch! { 0xFF9A00, 0x1A1A1A }`.
#[macro_export]
macro_rules! swatch {
    ($($rgb:expr),+ $(,)?) => {
        const SWATCH: ::core::option::Option<&'static [$crate::Color]> =
            ::core::option::Option::Some(&[$($crate::Color::rgb($rgb)),+]);
    };
}

/// Sets the [`MISSION_RULES`](crate::content::DifficultyDef::MISSION_RULES) of a difficulty level, each a
/// [`MissionRule`](crate::content::MissionRule): `mission_rules! { TwoInOne, Radar }`.
#[macro_export]
macro_rules! mission_rules {
    ($($rule:ident),+ $(,)?) => {
        const MISSION_RULES: ::core::option::Option<&'static [$crate::content::MissionRule]> =
            ::core::option::Option::Some(&[$($crate::content::MissionRule::$rule),+]);
    };
}
