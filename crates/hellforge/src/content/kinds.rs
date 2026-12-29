//! The two traits and the builder of every kind of content, which [`content!`] makes from one list of its settings.

use std::any::{TypeId, type_name};
use std::borrow::Cow;
use std::time::Duration;

use super::add::{
    Fields, Fires, InField, NAME, SetFields, check_ability, check_blast, check_burst, check_capacity, check_code,
    check_cooldown, check_count, check_editor, check_flight, check_gun, check_health, check_hold, check_magazine,
    check_model, check_mounts, check_name_of, check_parts, check_payload, check_projectile_title, check_recoil,
    check_scale, check_size, check_slots, check_spray, check_spread, check_status, check_text, check_title,
    check_turret, check_weapon,
};
use super::family::*;
use super::resource::{UNIT_NAME, check_name};
use super::values::*;
use super::{Icon, Particles, Resource, Unit, Use};
use crate::fields::{ArcSettings, ExplosionSettings, ProjectileSettings, Settings, settings};
use crate::id::*;
use crate::{Context, Error, Init, Mod};

/// Writes a kind's traits and builder.
///
/// A setting is `CONSTANT method: Type`. `required` has no default, nor does the text of an `identity`, and the others are an `Option` in both traits. `text`
/// is borrowed by the traits and owned by the builder. `uses` is other content, by its id. `lists` have any number of
/// values. `fields` are written to the new row, which has this type of id, and the rest goes to HellForge's own `add_...`
/// function, with SDK 6. A setting that needs a later SDK than its content has `@"sdk-N"` before it, the feature without
/// which neither a definition nor a builder can set it. With `kinds`, a definition says its `Kind`, which has the type of the base and can have settings of its own:
/// [`kind_of!`] makes those.
macro_rules! content {
    (
        $(#[$trait_doc:meta])* trait $trait:ident;
        $(#[$def_doc:meta])* def $def:ident;
        $(#[$builder_doc:meta])* builder $builder:ident $(($($new:ident: $New:ty),*))?;
        $(kinds $K:ident: $Kind:ident, $KindOf:ident, $View:ident {
            $(#[$kind_doc:meta])* kind;
            $(#[$base_doc:meta])* $BASE:ident $base:ident: $Base:ty
        })?
        $(name { $(#[$name_doc:meta])* $NAME:ident $name:ident })?
        $(identity { $(#[$identity_doc:meta])* $IDENTITY:ident $identity:ident })*
        required { $($(#[$required_doc:meta])* $REQUIRED:ident $required:ident: $Required:ty;)* }
        text { $($(#[$text_doc:meta])* $(@$text_sdk:tt)? $TEXT:ident $text:ident;)* }
        uses { $($(#[$uses_doc:meta])* $(@$uses_sdk:tt)? $USES:ident $uses:ident: $Uses:ty;)* }
        $(lists { $($(#[$list_doc:meta])* $(@$list_sdk:tt)? $LIST:ident $list:ident: $List:ty;)* })?
        settings { $($(#[$setting_doc:meta])* $(@$setting_sdk:tt)? $SETTING:ident $setting:ident: $Setting:ty;)* }
        fields $(($Row:ty))? { $($(#[$field_doc:meta])* $FIELD:ident $field:ident: $Field:ty = $record:expr;)* }
        $($(#[$tune_doc:meta])* tune($id:ident: $Id:ty);)?
        check($T:ident) { $($check:expr;)* }
    ) => {
        $(#[$trait_doc])*
        pub trait $trait {
            $(
                $(#[$base_doc])*
                fn $base(&self) -> $Base;

                /// What it is more precisely, with the settings of that kind.
                fn kind(&self) -> $View<'_> { $View::Any }
            )?
            $($(#[$required_doc])* fn $required(&self) -> $Required;)*
            $($(#[$name_doc])* fn $name(&self) -> Option<&str> { None })?
            $($(#[$identity_doc])* fn $identity(&self) -> &str;)*
            $($(#[$text_doc])* fn $text(&self) -> Option<&str> { None })*
            $($(#[$uses_doc])* fn $uses(&self) -> Option<Use<$Uses>> { None })*
            $($($(#[$list_doc])* fn $list(&self) -> Option<&[$List]> { None })*)?
            $($(#[$setting_doc])* fn $setting(&self) -> Option<$Setting> { None })*
            $($(#[$field_doc])* fn $field(&self) -> Option<$Field> { None })*

            $($(#[$tune_doc])*
            fn tune(&self, hf: &Mod<Init>, $id: $Id) -> Result<(), Error> {
                let _ = (hf, $id);
                Ok(())
            })?

            /// The type of a definition, which is added once.
            #[doc(hidden)]
            fn definition(&self) -> Option<TypeId> { None }

            /// For the name, where there is no other.
            #[doc(hidden)]
            fn type_name(&self) -> &'static str { type_name::<Self>() }
        }

        $(#[$def_doc])*
        pub trait $def: Sync + Sized + 'static {
            $(
                $(#[$kind_doc])*
                type Kind: $KindOf<Self>;
                $(#[$base_doc])*
                const $BASE: <Self::Kind as $Kind>::Base;
            )?
            $($(#[$required_doc])* const $REQUIRED: $Required;)*
            $($(#[$name_doc])* const $NAME: Option<&'static str> = None;)?
            $($(#[$identity_doc])* const $IDENTITY: &'static str;)*
            $($(#[$text_doc])* $(#[cfg(feature = $text_sdk)])? const $TEXT: Option<&'static str> = None;)*
            $($(#[$uses_doc])* $(#[cfg(feature = $uses_sdk)])? const $USES: Option<Use<$Uses>> = None;)*
            $($($(#[$list_doc])* $(#[cfg(feature = $list_sdk)])? const $LIST: Option<&'static [$List]> = None;)*)?
            $($(#[$setting_doc])* $(#[cfg(feature = $setting_sdk)])? const $SETTING: Option<$Setting> = None;)*
            $($(#[$field_doc])* #[cfg(feature = "sdk-6")] const $FIELD: Option<$Field> = None;)*

            $($(#[$tune_doc])*
            fn tune(hf: &Mod<Init>, $id: $Id) -> Result<(), Error> {
                let _ = (hf, $id);
                Ok(())
            })?
        }

        const _: () = {
            // A setting that needs a later SDK is not in the trait, and is `None` here. The trait and the constant can have one
            // name.
            $($(content!(@off $def $text_sdk $TEXT: Option<&'static str>);)?)*
            $($(content!(@off $def $uses_sdk $USES: Option<Use<$Uses>>);)?)*
            $($($(content!(@off $def $list_sdk $LIST: Option<&'static [$List]>);)?)*)?
            $($(content!(@off $def $setting_sdk $SETTING: Option<$Setting>);)?)*
            $(content!(@off $def "sdk-6" $FIELD: Option<$Field>);)*

            impl<$T: $def> $trait for $T {
                $(
                    #[inline(always)]
                    fn $base(&self) -> $Base { $T::$BASE.into() }
                    #[inline(always)]
                    fn kind(&self) -> $View<'_> { <$T::Kind as $KindOf<$T>>::of(self) }
                )?
                $(#[inline(always)] fn $required(&self) -> $Required { $T::$REQUIRED })*
                $(#[inline(always)] fn $name(&self) -> Option<&str> { $T::$NAME })?
                $(#[inline(always)] fn $identity(&self) -> &str { $T::$IDENTITY })*
                $(#[inline(always)] fn $text(&self) -> Option<&str> { $T::$TEXT })*
                $(#[inline(always)] fn $uses(&self) -> Option<Use<$Uses>> { $T::$USES })*
                $($(#[inline(always)] fn $list(&self) -> Option<&[$List]> { $T::$LIST })*)?
                $(#[inline(always)] fn $setting(&self) -> Option<$Setting> { $T::$SETTING })*
                $(#[inline(always)] fn $field(&self) -> Option<$Field> { $T::$FIELD })*

                $(#[inline(always)]
                fn tune(&self, hf: &Mod<Init>, $id: $Id) -> Result<(), Error> {
                    <$T as $def>::tune(hf, $id)
                })?

                fn definition(&self) -> Option<TypeId> {
                    // What HellForge would refuse fails the build.
                    const { $(if let Err(reason) = $check { panic!("{}", reason.text()) })* }
                    Some(TypeId::of::<$T>())
                }
            }
        };

        $(#[$builder_doc])*
        #[derive(Debug, Clone)]
        #[must_use = "it does nothing until `Mod::add` gets it"]
        pub struct $builder $(<$K: $Kind>)? {
            $($base: $Base, more: $K::More,)?
            $($required: $Required,)*
            $($name: Cow<'static, str>,)?
            $($identity: Cow<'static, str>,)*
            $($text: Option<Cow<'static, str>>,)*
            $($uses: Option<Use<$Uses>>,)*
            $($($list: Option<Vec<$List>>,)*)?
            $($setting: Option<$Setting>,)*
            $($field: Option<$Field>,)*
        }

        impl $(<$K: $Kind>)? $builder $(<$K>)? {
            /// With all it must have.
            fn start(
                $($name: Cow<'static, str>,)?
                $($identity: Cow<'static, str>,)*
                $($base: $K::Base, more: $K::More,)?
                $($required: $Required,)*
            ) -> Self {
                Self {
                    $($name,)?
                    $($identity,)*
                    $($base: $base.into(), more,)?
                    $($required,)*
                    $($text: None,)*
                    $($uses: None,)*
                    $($($list: None,)*)?
                    $($setting: None,)*
                    $($field: None,)*
                }
            }

            $($(#[$text_doc])* $(#[cfg(feature = $text_sdk)])? pub fn $text(mut self, $text: impl Into<Cow<'static, str>>) -> Self {
                self.$text = Some($text.into());
                self
            })*
            $($(#[$uses_doc])* $(#[cfg(feature = $uses_sdk)])? pub fn $uses(mut self, $uses: impl Into<Use<$Uses>>) -> Self {
                self.$uses = Some($uses.into());
                self
            })*
            $($($(#[$list_doc])* $(#[cfg(feature = $list_sdk)])? pub fn $list(mut self, $list: impl Into<Vec<$List>>) -> Self {
                self.$list = Some($list.into());
                self
            })*)?
            $($(#[$setting_doc])* $(#[cfg(feature = $setting_sdk)])? pub fn $setting(mut self, $setting: $Setting) -> Self {
                self.$setting = Some($setting);
                self
            })*
            $($(#[$field_doc])* #[cfg(feature = "sdk-6")] pub fn $field(mut self, $field: $Field) -> Self {
                self.$field = Some($field);
                self
            })*
        }

        impl $(<$K: $Kind>)? $trait for $builder $(<$K>)? {
            $(
                fn $base(&self) -> $Base { self.$base }
                fn kind(&self) -> $View<'_> { $K::of_builder(self) }
            )?
            $(fn $required(&self) -> $Required { self.$required })*
            $(fn $name(&self) -> Option<&str> { Some(&self.$name) })?
            $(fn $identity(&self) -> &str { &self.$identity })*
            $(fn $text(&self) -> Option<&str> { self.$text.as_deref() })*
            $(fn $uses(&self) -> Option<Use<$Uses>> { self.$uses })*
            $($(fn $list(&self) -> Option<&[$List]> { self.$list.as_deref() })*)?
            $(fn $setting(&self) -> Option<$Setting> { self.$setting })*
            $(fn $field(&self) -> Option<$Field> { self.$field })*
        }

        content!(@new $builder [$($name)? $($identity)*] $(($($new: $New),*))?);
        content!(@fields $trait $(($Row))? { $($field = $record;)* });
    };
    (@off $def:ident $sdk:tt $SETTING:ident: $Setting:ty) => {
        #[cfg(not(feature = $sdk))]
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        trait $SETTING: $def {
            const $SETTING: $Setting = None;
        }
        #[cfg(not(feature = $sdk))]
        impl<T: $def> $SETTING for T {}
    };
    (@new $builder:ident [$($name:ident)*]) => {};
    (@new $builder:ident [$($name:ident)*] ($($new:ident: $New:ty),*)) => {
        impl $builder {
            /// With all it must have. The rest is the base's until it is set.
            pub fn new($($name: impl Into<Cow<'static, str>>,)* $($new: $New),*) -> Self {
                Self::start($($name.into(),)* $($new),*)
            }
        }
    };
    (@fields $trait:ident {}) => {};
    (@fields $trait:ident ($Row:ty) { $($field:ident = $record:expr;)* }) => {
        impl<T: $trait + ?Sized> Fields<$Row> for T {
            fn has_fields(&self) -> bool {
                $(self.$field().is_some())||+
            }

            fn fields<C: Context>(&self, id: $Row) -> SetFields<C> {
                $(let $field = self.$field();)*
                Box::new(move |hf| {
                    $(if let Some(value) = $field {
                        hf.set_field(id, $record, value.in_field())?;
                    })*
                    Ok(())
                })
            }
        }
    };
}

content! {
    /// A weapon in the armory, as HellForge gets it.
    ///
    /// A type with a [`WeaponDef`] has it, and so does [`WeaponBuilder`]. Implement it yourself for a type whose values
    /// are only known in the init function. A type has one of the two traits, not both.
    trait Weapon;
    /// A weapon in the armory whose settings are known when the mod is built.
    ///
    /// These are the settings that every weapon has. [`Kind`](Self::Kind) says what it is more precisely, and that kind's
    /// trait has more, such as [`GunDef`]. The type then implements both. With [`kind::Any`](super::kind::Any) it can copy
    /// any weapon.
    ///
    /// The settings with a type of [`fields::settings`](crate::fields::settings) are all the fields of one component. They
    /// need mod SDK 6. At most 8 components can change, unless the weapon has [records of its own](Self::OWN_RECORDS). The
    /// fields say which of them HellForge has not confirmed.
    ///
    /// [`WeaponIds`](super::WeaponIds) has its ids, which are known then too.
    ///
    /// Needs mod SDK 2, or what its settings need.
    def WeaponDef;
    /// A [`Weapon`] whose settings are worked out in the init function, of the kind `K`: see [`WeaponBuilder`] and
    /// [`GunBuilder`].
    builder WeaponBuilderOf;
    kinds K: WeaponKind, WeaponKindOf, WeaponView {
        /// What it is, such as [`kind::Gun`](super::kind::Gun).
        kind;
        /// The weapon it copies, such as [`item::AR23_LIBERATOR`](crate::vanilla::item::AR23_LIBERATOR).
        BASE base: ItemId
    }
    required {
        /// Its model, which the mod's data provides. The name also tells the weapon from others: when it changes, players
        /// start again with the weapon's level and unlocks.
        UNIT unit: Resource<Unit>;
    }
    text {
        /// The name players see, in every language. The weapon has all of its base's text without one.
        NAME name;
        /// What stands before the name, such as `AR-23`. It needs a name.
        DESIGNATION designation;
        /// The text on its page in the armory. It needs a name.
        DESCRIPTION description;
    }
    uses {
        /// What it fires, for a base that fires projectiles. Needs mod SDK 3.
        @"sdk-3" PROJECTILE projectile: ProjectileId;
        /// The beam it fires, for a base that fires one. Needs mod SDK 17.
        @"sdk-17" BEAM beam: BeamId;
        /// The arc it fires, for a base that fires one. Needs mod SDK 17.
        @"sdk-17" ARC arc: ArcId;
        /// What its spray deals, for a base that sprays, such as a flamethrower. Needs mod SDK 20.
        @"sdk-20" SPRAY_DAMAGE spray_damage: DamageId;
        /// The ammunition that it has at first, which wins over its projectile: an
        /// [attachment](super::AttachmentDef) with a vanilla ammunition as its base. The player can then have another, which
        /// a mod's screen gives with [`Mod::set_item_pick`]. The armory shows none of it. Needs mod SDK 23.
        @"sdk-23" AMMUNITION ammunition: AttachmentId;
    }
    lists {
        /// Any other of its fields, by component: `set_fields! { WeaponWindUp { wind_up_seconds: Some(0.2) } }`, with
        /// [`set_fields!`](crate::set_fields). They are set after the
        /// other settings, so they win over those. Needs mod SDK 6.
        @"sdk-6" FIELDS fields: &'static dyn Settings<ResourceId>;
    }
    settings {
        /// Another of the game's weapons whose firing sounds it makes. The mod's data must load them. Needs mod SDK 3.
        @"sdk-3" SOUNDS sounds: ItemId;
        /// Whether it shares no records with its base. Otherwise a change to the base, such as by a stats mod, also changes
        /// this weapon where it has no record of its own. Setting a field in the init function gives it one. The running
        /// game cannot, so a weapon that a `Mod<Game>` changes needs this. Needs mod SDK 16.
        @"sdk-16" OWN_RECORDS own_records: bool;
        /// How it handles: its ergonomics, sway, recoil, spread and fire modes.
        @"sdk-6" HANDLING handling: settings::WeaponData;
        /// How it is held, holstered and dropped.
        @"sdk-6" EQUIPMENT equipment: settings::Equipment;
        /// Aiming down its sights, and taking it in hand.
        @"sdk-6" WIELDING wielding: settings::Wieldable;
        /// How it attaches to a Helldiver.
        @"sdk-6" ATTACHING attaching: settings::Attachable;
        /// What players can change on it in the armory, and what it has there at first.
        @"sdk-6" CUSTOMIZATION customization: settings::WeaponCustomization;
    }
    fields {}
    /// Changes more of it, with [`Mod::set`] and the [fields](crate::fields) of an entity's components. It runs last, after
    /// all the settings. A weapon can have at most 8 components changed, those of its settings included, unless it has
    /// records of its own.
    tune(entity: ResourceId);
    check(T) { check_text(T::NAME, T::DESIGNATION, T::DESCRIPTION); }
}

content! {
    /// What a weapon fires, as HellForge gets it.
    ///
    /// A type with a [`ProjectileDef`] has it, and so does [`ProjectileBuilder`]. Implement it yourself for a type whose
    /// values are only known in the init function. A type has one of the two traits, not both.
    trait Projectile;
    /// What a weapon fires, with settings that are known when the mod is built.
    ///
    /// Needs mod SDK 3, or what its settings need. Those that set a field of
    /// [`ProjectileSettings`](crate::fields::ProjectileSettings) need 6, and that says which HellForge has not confirmed.
    def ProjectileDef;
    /// A [`Projectile`] whose settings are worked out in the init function: `ProjectileBuilder::new(name, base)`.
    builder ProjectileBuilder(base: ProjectileId);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The one it copies, such as [`projectile::LAS58_TALON`](crate::vanilla::projectile::LAS58_TALON).
        BASE base: ProjectileId;
    }
    text {
        /// Its name in HellForge's editor and for other tools, of less than 128 bytes. Players do not see it. HellForge
        /// before mod SDK 23 leaves it out.
        TITLE title;
    }
    uses {
        /// What a hit deals.
        DAMAGE damage: DamageId;
        /// The explosion where it hits. Needs mod SDK 17.
        @"sdk-17" IMPACT impact: ExplosionId;
        /// The explosion at the end of its flight. Needs mod SDK 17.
        @"sdk-17" EXPIRY expiry: ExplosionId;
    }
    settings {
        /// Another of the game's whose look it takes.
        LOOKS_LIKE looks_like: ProjectileId;
        /// The main effect, which the mod's data must load with the weapon.
        SPAWN_EFFECT spawn_effect: Resource<Particles>;
        /// The second effect, such as a trail, which the mod's data must load with the weapon.
        FLIGHT_EFFECT flight_effect: Resource<Particles>;
    }
    fields(ProjectileId) {
        /// How many a shot fires.
        PELLET_COUNT pellet_count: u32 = ProjectileSettings::PELLET_COUNT;
        /// The speed, in metres a second.
        VELOCITY velocity: f32 = ProjectileSettings::VELOCITY;
        /// The mass, in grams.
        MASS mass: f32 = ProjectileSettings::MASS;
        /// How much the air slows it.
        DRAG drag: f32 = ProjectileSettings::DRAG;
        /// How much of gravity pulls it: 0 for none.
        GRAVITY gravity: f32 = ProjectileSettings::GRAVITY;
        /// How long it flies before it expires.
        LIFETIME lifetime: Duration = ProjectileSettings::LIFETIME;
        /// How much its lifetime varies, as a share of it.
        LIFETIME_VARIANCE lifetime_variance: f32 = ProjectileSettings::LIFETIME_VARIANCE;
        /// How much it slows when it goes through something.
        PENETRATION_SLOWDOWN penetration_slowdown: f32 = ProjectileSettings::PENETRATION_SLOWDOWN;
        /// How many metres it flies before its explosion is armed. One that hits sooner bounces.
        ARMING_DISTANCE arming_distance: f32 = ProjectileSettings::ARMING_DISTANCE;
        /// How often it bounces off what it hits: 0 for never.
        RICOCHETS ricochets: u32 = ProjectileSettings::RICOCHETS;
        /// How flat a hit must be to bounce, in degrees off straight on: 0 for any hit, 360 for none.
        RICOCHET_ANGLE ricochet_angle: f32 = ProjectileSettings::RICOCHET_ANGLE;
        /// The speed it must have to bounce, in metres a second.
        RICOCHET_MIN_SPEED ricochet_min_speed: f32 = ProjectileSettings::RICOCHET_MIN_SPEED;
    }
    check(T) {
        check_name_of(T::NAME, NAME);
        check_projectile_title(T::TITLE);
    }
}

content! {
    /// A damage type, which is what a hit does, as HellForge gets it.
    ///
    /// A type with a [`DamageDef`] has it, and so does [`DamageBuilder`]. Implement it yourself for a type whose values
    /// are only known in the init function. A type has one of the two traits, not both.
    trait Damage;
    /// A damage type, which is what a hit does, with settings that are known when the mod is built.
    ///
    /// It is a copy of a [`BASE`](Self::BASE), or one of its own. Without a base it needs
    /// [`STANDARD_DAMAGE`](Self::STANDARD_DAMAGE), and what else is left out is 0: no armour penetration, no force, no
    /// status effect.
    ///
    /// ```
    /// use hellforge::content::DamageDef;
    /// use hellforge::id::StatusId;
    /// use hellforge::vanilla::status;
    ///
    /// struct Plasma;
    /// impl DamageDef for Plasma {
    ///     const STANDARD_DAMAGE: Option<i32> = Some(250);
    ///     const DURABLE_DAMAGE: Option<i32> = Some(60);
    ///     const ARMOR_PENETRATION: Option<[u32; 4]> = Some([4, 4, 3, 0]);
    ///     const STATUS_1: Option<(StatusId, f32)> = Some((status::FIRE, 1.5));
    /// }
    /// ```
    ///
    /// With neither, it does not build:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::DamageDef};
    /// struct Neither;
    /// impl DamageDef for Neither {}
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Neither); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// Needs mod SDK 3, or 6 for more than a base and a scale. HellForge's names for the rest are its authors' reading of
    /// the game's data: [`DamageInfo`](crate::fields::DamageInfo) says which are not confirmed.
    def DamageDef;
    /// A [`Damage`] whose settings are worked out in the init function: `DamageBuilder::new(name)`.
    builder DamageBuilder();
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {}
    text {}
    uses {}
    settings {
        /// The one it copies, such as [`damage::LAS58_TALON`](crate::vanilla::damage::LAS58_TALON).
        BASE base: DamageId;
        /// Multiplies the base's damage to ordinary and to durable parts: above 0, at most 1000.
        SCALE scale: f32;
        /// The damage to ordinary parts, in place of the base's.
        @"sdk-6" STANDARD_DAMAGE standard_damage: i32;
        /// The damage to durable parts, in place of the base's.
        @"sdk-6" DURABLE_DAMAGE durable_damage: i32;
        /// Which armour it goes through when it hits straight on, and at a slight, a large and an extreme angle.
        @"sdk-6" ARMOR_PENETRATION armor_penetration: [u32; 4];
        /// The force against structures.
        @"sdk-6" DEMOLITION demolition: u32;
        /// The force that staggers what it hits.
        @"sdk-6" STAGGER stagger: u32;
        /// The force that pushes what it hits.
        @"sdk-6" PUSH_FORCE push_force: u32;
        /// A status effect, and how strongly a hit applies it. The game stops at the first one that is empty.
        @"sdk-6" STATUS_1 status_1: (StatusId, f32);
        /// A second status effect.
        @"sdk-6" STATUS_2 status_2: (StatusId, f32);
        /// A third status effect.
        @"sdk-6" STATUS_3 status_3: (StatusId, f32);
        /// A fourth status effect.
        @"sdk-6" STATUS_4 status_4: (StatusId, f32);
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, NAME);
        check_scale(T::BASE.is_some(), T::SCALE, T::STANDARD_DAMAGE.is_some());
        check_status(
            T::BASE.is_some(),
            [T::STATUS_1.is_some(), T::STATUS_2.is_some(), T::STATUS_3.is_some(), T::STATUS_4.is_some()]
        );
    }
}

content! {
    /// An explosion, as HellForge gets it.
    ///
    /// A type with an [`ExplosionDef`] has it, and so does [`ExplosionBuilder`]. Implement it yourself for a type whose
    /// values are only known in the init function. A type has one of the two traits, not both.
    trait Explosion;
    /// An explosion with settings that are known when the mod is built. Its effect and sound are its base's.
    ///
    /// Needs mod SDK 17.
    def ExplosionDef;
    /// An [`Explosion`] whose settings are worked out in the init function: `ExplosionBuilder::new(name, base)`.
    builder ExplosionBuilder(base: ExplosionId);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The one it copies, such as [`explosion::R36_ERUPTOR_IMPACT`](crate::vanilla::explosion::R36_ERUPTOR_IMPACT).
        BASE base: ExplosionId;
    }
    text {}
    uses {
        /// What it deals.
        DAMAGE damage: DamageId;
        /// The arc it sends out.
        ARC arc: ArcId;
    }
    settings {
        /// The inner radius, in metres.
        INNER_RADIUS inner_radius: f32;
        /// The outer radius, in metres.
        OUTER_RADIUS outer_radius: f32;
        /// The radius of its shockwave, in metres.
        SHOCKWAVE_RADIUS shockwave_radius: f32;
    }
    fields(ExplosionId) {
        /// How many pieces of shrapnel it throws.
        SHRAPNEL_COUNT shrapnel_count: u32 = ExplosionSettings::SHRAPNEL_COUNT;
    }
    check(T) {
        check_name_of(T::NAME, NAME);
        check_size(T::INNER_RADIUS);
        check_size(T::OUTER_RADIUS);
        check_size(T::SHOCKWAVE_RADIUS);
    }
}

content! {
    /// A beam that a weapon fires, as HellForge gets it.
    ///
    /// A type with a [`BeamDef`] has it, and so does [`BeamBuilder`]. Implement it yourself for a type whose values are
    /// only known in the init function. A type has one of the two traits, not both.
    trait Beam;
    /// A beam that a weapon fires, with settings that are known when the mod is built.
    ///
    /// Needs mod SDK 17.
    def BeamDef;
    /// A [`Beam`] whose settings are worked out in the init function: `BeamBuilder::new(name, base)`.
    builder BeamBuilder(base: BeamId);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The one it copies, such as [`beam::LAS5_SCYTHE`](crate::vanilla::beam::LAS5_SCYTHE).
        BASE base: BeamId;
    }
    text {}
    uses {
        /// What it deals.
        DAMAGE damage: DamageId;
    }
    settings {
        /// Its radius, in metres.
        RADIUS radius: f32;
        /// Its length, in metres.
        LENGTH length: f32;
    }
    fields {}
    check(T) {
        check_name_of(T::NAME, NAME);
        check_size(T::RADIUS);
        check_size(T::LENGTH);
    }
}

content! {
    /// An arc that a weapon fires or an explosion sends out, as HellForge gets it.
    ///
    /// A type with an [`ArcDef`] has it, and so does [`ArcBuilder`]. Implement it yourself for a type whose values are only
    /// known in the init function. A type has one of the two traits, not both.
    trait Arc;
    /// An arc that a weapon fires or an explosion sends out, with settings that are known when the mod is built.
    ///
    /// Needs mod SDK 17.
    def ArcDef;
    /// An [`Arc`] whose settings are worked out in the init function: `ArcBuilder::new(name, base)`.
    builder ArcBuilder(base: ArcId);
    name {
        /// Its name in HellForge's logs, after the mod's id. Without one it is the name of the type.
        NAME name
    }
    required {
        /// The one it copies, such as [`arc::ARC12_BLITZER`](crate::vanilla::arc::ARC12_BLITZER).
        BASE base: ArcId;
    }
    text {}
    uses {
        /// What it deals.
        DAMAGE damage: DamageId;
    }
    settings {}
    fields(ArcId) {
        /// Its speed.
        VELOCITY velocity: f32 = ArcSettings::VELOCITY;
        /// How far it reaches, in metres.
        RANGE range: f32 = ArcSettings::RANGE;
        /// The distance where it spreads the most, in metres.
        DISTANCE_AT_MAX_SPREAD distance_at_max_spread: f32 = ArcSettings::DISTANCE_AT_MAX_SPREAD;
        /// The same for the first shot.
        DISTANCE_AT_MAX_SPREAD_FIRST_SHOT distance_at_max_spread_first_shot: f32 =
            ArcSettings::DISTANCE_AT_MAX_SPREAD_FIRST_SHOT;
        /// The most it spreads, in degrees.
        MAX_ANGLE_SPREAD max_angle_spread: f32 = ArcSettings::MAX_ANGLE_SPREAD;
        /// The same for the first shot.
        MAX_ANGLE_SPREAD_FIRST_SHOT max_angle_spread_first_shot: f32 = ArcSettings::MAX_ANGLE_SPREAD_FIRST_SHOT;
        /// How many targets it jumps to, one after the other.
        CHAIN_COUNT chain_count: u32 = ArcSettings::CHAIN_COUNT;
        /// How many targets it splits to.
        MAX_SPLIT max_split: u32 = ArcSettings::MAX_SPLIT;
    }
    check(T) { check_name_of(T::NAME, NAME); }
}

pub(super) use content;

/// Whether the weapon has a projectile, a beam, an arc and a spray's damage.
#[cfg_attr(not(feature = "sdk-3"), allow(clippy::extra_unused_type_parameters))]
const fn fires<T: WeaponDef>() -> [bool; 4] {
    [
        #[cfg(feature = "sdk-3")]
        T::PROJECTILE.is_some(),
        #[cfg(not(feature = "sdk-3"))]
        false,
        #[cfg(feature = "sdk-17")]
        T::BEAM.is_some(),
        #[cfg(not(feature = "sdk-17"))]
        false,
        #[cfg(feature = "sdk-17")]
        T::ARC.is_some(),
        #[cfg(not(feature = "sdk-17"))]
        false,
        #[cfg(feature = "sdk-20")]
        T::SPRAY_DAMAGE.is_some(),
        #[cfg(not(feature = "sdk-20"))]
        false,
    ]
}

/// Writes the two traits and the builder of a kind of content that extends those of its family, which [`content!`] made
/// with `kinds`. The settings are written as there.
macro_rules! kind_of {
    (
        $trait:ident $def:ident $builder_of:ident<$Kind:ident, $KindOf:ident, $View:ident>;
        kind $kind:ident[$($name:ident)?]($base:ident: $Base:ty $(, $start:ident: $Start:ty)*);
        $(#[$kind_trait_doc:meta])* trait $kind_trait:ident;
        $(#[$kind_def_doc:meta])* def $kind_def:ident;
        $(#[$builder_doc:meta])* builder $builder:ident;
        more $more:ident;
        required { $($(#[$required_doc:meta])* $REQUIRED:ident $required:ident: $Required:ty;)* }
        uses { $($(#[$uses_doc:meta])* $(@$uses_sdk:tt)? $USES:ident $uses:ident: $Uses:ty;)* }
        settings { $($(#[$setting_doc:meta])* $SETTING:ident $setting:ident: $Setting:ty;)* }
        check($T:ident) { $($check:expr;)* }
    ) => {
        $(#[$kind_trait_doc])*
        pub trait $kind_trait: $trait {
            $($(#[$required_doc])* fn $required(&self) -> $Required;)*
            $($(#[$uses_doc])* fn $uses(&self) -> Option<Use<$Uses>> { None })*
            $($(#[$setting_doc])* fn $setting(&self) -> Option<$Setting> { None })*
        }

        $(#[$kind_def_doc])*
        pub trait $kind_def: $def<Kind = kind::$kind> {
            $($(#[$required_doc])* const $REQUIRED: $Required;)*
            $($(#[$uses_doc])* $(#[cfg(feature = $uses_sdk)])? const $USES: Option<Use<$Uses>> = None;)*
            $($(#[$setting_doc])* const $SETTING: Option<$Setting> = None;)*
        }

        impl<$T: $kind_def> $kind_trait for $T {
            $(#[inline(always)] fn $required(&self) -> $Required { $T::$REQUIRED })*
            $($(#[cfg(feature = $uses_sdk)])? #[inline(always)] fn $uses(&self) -> Option<Use<$Uses>> { $T::$USES })*
            $(#[inline(always)] fn $setting(&self) -> Option<$Setting> { $T::$SETTING })*
        }

        impl<$T: $kind_def> $KindOf<$T> for kind::$kind {
            fn of(content: &$T) -> $View<'_> {
                // What HellForge would refuse, or what is set twice, fails the build. No kind is there before this SDK.
                #[cfg(feature = "sdk-6")]
                const { $(if let Err(reason) = $check { panic!("{}", reason.text()) })* }
                $View::$kind(content)
            }
        }

        #[doc(hidden)]
        #[derive(Debug, Clone)]
        pub struct $more {
            $($required: $Required,)*
            $($uses: Option<Use<$Uses>>,)*
            $($setting: Option<$Setting>,)*
        }

        impl $Kind for kind::$kind {
            type Base = $Base;
            type More = $more;

            fn of_builder(builder: &$builder_of<Self>) -> $View<'_> {
                $View::$kind(builder)
            }
        }

        $(#[$builder_doc])*
        pub type $builder = $builder_of<kind::$kind>;

        impl $builder_of<kind::$kind> {
            /// With all it must have. The rest is the base's until it is set.
            pub fn new(
                $($name: impl Into<Cow<'static, str>>,)?
                $base: $Base,
                $($start: $Start,)*
                $($required: impl Into<$Required>,)*
            ) -> Self {
                let more = $more {
                    $($required: $required.into(),)*
                    $($uses: None,)*
                    $($setting: None,)*
                };
                Self::start($($name.into(),)? $base, more, $($start),*)
            }

            $($(#[$uses_doc])* $(#[cfg(feature = $uses_sdk)])? pub fn $uses(mut self, $uses: impl Into<Use<$Uses>>) -> Self {
                self.more.$uses = Some($uses.into());
                self
            })*
            $($(#[$setting_doc])* pub fn $setting(mut self, $setting: $Setting) -> Self {
                self.more.$setting = Some($setting);
                self
            })*
        }

        impl $kind_trait for $builder_of<kind::$kind> {
            $(fn $required(&self) -> $Required { self.more.$required })*
            $(fn $uses(&self) -> Option<Use<$Uses>> { self.more.$uses })*
            $(fn $setting(&self) -> Option<$Setting> { self.more.$setting })*
        }
    };
}

/// A [`Weapon`] whose settings are worked out in the init function: `WeaponBuilder::new(base, unit)`.
pub type WeaponBuilder = WeaponBuilderOf<kind::Any>;

impl WeaponBuilderOf<kind::Any> {
    /// With all it must have. The rest is the base's until it is set.
    pub fn new(base: ItemId, unit: Resource<Unit>) -> Self {
        Self::start(base, (), unit)
    }
}

kind_of! {
    Weapon WeaponDef WeaponBuilderOf<WeaponKind, WeaponKindOf, WeaponView>;
    kind Gun[](base: ItemId, unit: Resource<Unit>);
    /// A weapon that fires projectiles, as HellForge gets it.
    ///
    /// A type with a [`GunDef`] has it, and so does [`GunBuilder`]. A type that implements it itself also needs [`Weapon`] with
    /// a [`kind`](Weapon::kind) that returns `WeaponView::Gun(self)`: without that, it is added as any weapon, and these
    /// settings are not used.
    trait Gun;
    /// The settings that a weapon that fires projectiles has besides those of every [`WeaponDef`].
    ///
    /// ```
    /// use hellforge::content::{GunDef, Resource, Unit, WeaponDef, kind};
    /// use hellforge::fields::settings;
    /// use hellforge::id::ItemId;
    /// use hellforge::register;
    /// use hellforge::vanilla::item;
    ///
    /// struct Rifle;
    ///
    /// #[register]
    /// impl WeaponDef for Rifle {
    ///     type Kind = kind::Gun;
    ///     const BASE: ItemId = item::AR23_LIBERATOR;
    ///     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
    ///     const HANDLING: Option<settings::WeaponData> =
    ///         Some(settings::WeaponData { ergonomics: Some(70.0), sway: Some(0.5), ..settings::WeaponData::BASE });
    /// }
    ///
    /// impl GunDef for Rifle {
    ///     const FIRE_RATE: Option<f32> = Some(900.0);
    ///     const MAGAZINE: Option<u32> = Some(60);
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// What it fires is its [`PROJECTILE`](WeaponDef::PROJECTILE). One with a beam, or with a setting in two places, does not
    /// build:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::{GunDef, Resource, Unit, WeaponDef, kind}, fields::settings, id::ItemId, vanilla::item};
    /// # struct Rifle;
    /// # impl WeaponDef for Rifle {
    /// #     type Kind = kind::Gun;
    /// #     const BASE: ItemId = item::AR23_LIBERATOR;
    /// #     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/rifle");
    /// # }
    /// impl GunDef for Rifle {
    ///     const MAGAZINE: Option<u32> = Some(60);
    ///     const MAGAZINE_FIELDS: Option<settings::WeaponMagazine> =
    ///         Some(settings::WeaponMagazine { capacity: Some(45), ..settings::WeaponMagazine::BASE });
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Rifle); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// Guns are fed in different ways: from [magazines](Self::MAGAZINE_FIELDS), with [single rounds](Self::ROUNDS) or by
    /// [heat](Self::HEAT). Set what the base has: HellForge says in the mod's log when it has no such component. Needs mod
    /// SDK 6.
    def GunDef;
    /// A [`Gun`] whose settings are worked out in the init function: `GunBuilder::new(base, unit)`.
    builder GunBuilder;
    more GunSettings;
    required {}
    uses {}
    settings {
        /// How many rounds a minute it fires.
        FIRE_RATE fire_rate: f32;
        /// How many rounds a magazine has.
        MAGAZINE magazine: u32;
        /// How far its shots spread, in thousandths of a radian from side to side and from top to bottom.
        SPREAD spread: f32;
        /// All four of its recoil fields: 0 for no recoil. [`HANDLING`](WeaponDef::HANDLING) has each by itself.
        RECOIL recoil: f32;
        /// More about how it fires.
        GUN gun: settings::ProjectileWeapon;
        /// More about its magazines.
        MAGAZINE_FIELDS magazine_fields: settings::WeaponMagazine;
        /// Its rounds, for a base that loads them one by one or as a clip. They name projectiles of their own, which
        /// [`PROJECTILE`](WeaponDef::PROJECTILE) does not change.
        ROUNDS rounds: settings::WeaponRounds;
        /// How it reloads.
        RELOAD reload: settings::WeaponReload;
        /// How it winds up, for a base that does.
        WIND_UP wind_up: settings::WeaponWindUp;
        /// How it heats up and cools, and its heat sinks, for a base such as the LAS-16 Sickle.
        HEAT heat: settings::WeaponHeat;
        /// How it charges, for a base that does. Its levels can name projectiles of their own.
        CHARGE charge: settings::WeaponCharge;
    }
    check(T) {
        check_weapon(Fires::Projectile, fires::<T>());
        check_gun(T::PROJECTILE.is_some(), T::FIRE_RATE.is_some(), T::GUN);
        check_capacity(T::MAGAZINE.is_some(), T::MAGAZINE_FIELDS);
        check_spread(T::SPREAD.is_some(), T::HANDLING);
        check_recoil(T::RECOIL.is_some(), T::HANDLING);
    }
}

kind_of! {
    Weapon WeaponDef WeaponBuilderOf<WeaponKind, WeaponKindOf, WeaponView>;
    kind Beam[](base: ItemId, unit: Resource<Unit>);
    /// A weapon that fires a beam, as HellForge gets it.
    ///
    /// A type with a [`BeamWeaponDef`] has it, and so does [`BeamWeaponBuilder`]. A type that implements it itself also needs [`Weapon`] with
    /// a [`kind`](Weapon::kind) that returns `WeaponView::Beam(self)`: without that, it is added as any weapon, and these
    /// settings are not used.
    trait BeamWeapon;
    /// The settings that a weapon that fires a beam has besides those of every [`WeaponDef`].
    ///
    /// ```
    /// use hellforge::content::{BeamDef, BeamWeaponDef, Resource, Unit, Use, WeaponDef, kind, own};
    /// use hellforge::fields::settings;
    /// use hellforge::id::{BeamId, ItemId};
    /// use hellforge::vanilla::{beam, item};
    ///
    /// struct Ray;
    /// impl BeamDef for Ray {
    ///     const BASE: BeamId = beam::LAS5_SCYTHE;
    ///     const LENGTH: Option<f32> = Some(100.0);
    /// }
    ///
    /// struct Laser;
    /// impl WeaponDef for Laser {
    ///     type Kind = kind::Beam;
    ///     const BASE: ItemId = item::LAS5_SCYTHE;
    ///     const UNIT: Resource<Unit> = Resource::new("yourname/your_mod/laser");
    ///     const BEAM: Option<Use<BeamId>> = Some(own(&Ray));
    /// }
    /// impl BeamWeaponDef for Laser {
    ///     const HEAT: Option<settings::WeaponHeat> =
    ///         Some(settings::WeaponHeat { heat_per_second: Some(5.0), ..settings::WeaponHeat::BASE });
    /// }
    /// ```
    ///
    /// Its beam is its [`BEAM`](WeaponDef::BEAM). With a projectile it does not build. Needs mod SDK 6.
    def BeamWeaponDef;
    /// A [`BeamWeapon`] whose settings are worked out in the init function: `BeamWeaponBuilder::new(base, unit)`.
    builder BeamWeaponBuilder;
    more BeamWeaponSettings;
    required {}
    uses {}
    settings {
        /// How it fires its beam.
        FIRING firing: settings::BeamWeapon;
        /// How it heats up and cools, and its heat sinks.
        HEAT heat: settings::WeaponHeat;
        /// How it reloads.
        RELOAD reload: settings::WeaponReload;
        /// Its magazines, for a base that has them.
        MAGAZINE_FIELDS magazine_fields: settings::WeaponMagazine;
        /// How it charges, for a base that does.
        CHARGE charge: settings::WeaponCharge;
    }
    check(T) {
        check_weapon(Fires::Beam, fires::<T>());
    }
}

kind_of! {
    Weapon WeaponDef WeaponBuilderOf<WeaponKind, WeaponKindOf, WeaponView>;
    kind Arc[](base: ItemId, unit: Resource<Unit>);
    /// A weapon that fires an arc, as HellForge gets it.
    ///
    /// A type with an [`ArcWeaponDef`] has it, and so does [`ArcWeaponBuilder`]. A type that implements it itself also needs [`Weapon`] with
    /// a [`kind`](Weapon::kind) that returns `WeaponView::Arc(self)`: without that, it is added as any weapon, and these
    /// settings are not used.
    trait ArcWeapon;
    /// The settings that a weapon that fires an arc has besides those of every [`WeaponDef`], such as the ARC-3 Arc Thrower.
    ///
    /// Its arc is its [`ARC`](WeaponDef::ARC). With a projectile it does not build. Needs mod SDK 6.
    def ArcWeaponDef;
    /// An [`ArcWeapon`] whose settings are worked out in the init function: `ArcWeaponBuilder::new(base, unit)`.
    builder ArcWeaponBuilder;
    more ArcWeaponSettings;
    required {}
    uses {}
    settings {
        /// How many arcs a minute it fires, in a field that HellForge has not confirmed.
        FIRE_RATE fire_rate: f32;
        /// How it charges, for a base that does.
        CHARGE charge: settings::WeaponCharge;
    }
    check(T) {
        check_weapon(Fires::Arc, fires::<T>());
    }
}

kind_of! {
    Weapon WeaponDef WeaponBuilderOf<WeaponKind, WeaponKindOf, WeaponView>;
    kind Spray[](base: ItemId, unit: Resource<Unit>);
    /// A weapon that sprays, such as a flamethrower, as HellForge gets it.
    ///
    /// A type with a [`SprayWeaponDef`] has it, and so does [`SprayWeaponBuilder`]. A type that implements it itself also needs [`Weapon`] with
    /// a [`kind`](Weapon::kind) that returns `WeaponView::Spray(self)`: without that, it is added as any weapon, and these
    /// settings are not used.
    trait SprayWeapon;
    /// The settings that a weapon that sprays has besides those of every [`WeaponDef`], such as the FLAM-40 Flamethrower.
    ///
    /// What its spray deals is its [`SPRAY_DAMAGE`](WeaponDef::SPRAY_DAMAGE). With a projectile it does not build. Needs mod
    /// SDK 6.
    def SprayWeaponDef;
    /// A [`SprayWeapon`] whose settings are worked out in the init function: `SprayWeaponBuilder::new(base, unit)`.
    builder SprayWeaponBuilder;
    more SprayWeaponSettings;
    required {}
    uses {}
    settings {
        /// How many rounds a magazine has.
        MAGAZINE magazine: u32;
        /// More about its spray.
        SPRAY spray: settings::SprayWeapon;
        /// More about its magazines.
        MAGAZINE_FIELDS magazine_fields: settings::WeaponMagazine;
        /// How it reloads.
        RELOAD reload: settings::WeaponReload;
    }
    check(T) {
        check_weapon(Fires::Spray, fires::<T>());
        check_capacity(T::MAGAZINE.is_some(), T::MAGAZINE_FIELDS);
        check_spray(fires::<T>()[3], T::SPRAY);
    }
}

kind_of! {
    Weapon WeaponDef WeaponBuilderOf<WeaponKind, WeaponKindOf, WeaponView>;
    kind Throwable[](base: ItemId, unit: Resource<Unit>);
    /// A weapon that is thrown, such as a grenade, as HellForge gets it.
    ///
    /// A type with a [`ThrowableDef`] has it, and so does [`ThrowableBuilder`]. A type that implements it itself also needs [`Weapon`] with
    /// a [`kind`](Weapon::kind) that returns `WeaponView::Throwable(self)`: without that, it is added as any weapon, and these
    /// settings are not used.
    trait Throwable;
    /// The settings that a weapon that is thrown has besides those of every [`WeaponDef`], such as the G-16 Impact.
    ///
    /// With a projectile, a beam, an arc or a spray it does not build. Needs mod SDK 6.
    def ThrowableDef;
    /// A [`Throwable`] whose settings are worked out in the init function: `ThrowableBuilder::new(base, unit)`.
    builder ThrowableBuilder;
    more ThrowableSettings;
    required {}
    uses {}
    settings {
        /// How many players start a mission with.
        STARTING starting: u32;
        /// How many players can carry.
        CAPACITY capacity: u32;
        /// How far and how fast it flies, how it spins, and how many there are.
        THROWING throwing: settings::Throwable;
    }
    check(T) {
        check_weapon(Fires::Nothing, fires::<T>());
        check_count(T::STARTING.is_some(), T::CAPACITY.is_some(), T::THROWING);
    }
}

kind_of! {
    Weapon WeaponDef WeaponBuilderOf<WeaponKind, WeaponKindOf, WeaponView>;
    kind Melee[](base: ItemId, unit: Resource<Unit>);
    /// A weapon that strikes, such as a hatchet, as HellForge gets it.
    ///
    /// A type with a [`MeleeWeaponDef`] has it, and so does [`MeleeWeaponBuilder`]. A type that implements it itself also needs [`Weapon`] with
    /// a [`kind`](Weapon::kind) that returns `WeaponView::Melee(self)`: without that, it is added as any weapon, and these
    /// settings are not used.
    trait MeleeWeapon;
    /// The settings that a weapon that strikes has besides those of every [`WeaponDef`], such as the CQC-19 Stun Lance.
    ///
    /// With a projectile, a beam, an arc or a spray it does not build. HellForge has no setting for the damage of a strike.
    /// Needs mod SDK 6.
    def MeleeWeaponDef;
    /// A [`MeleeWeapon`] whose settings are worked out in the init function: `MeleeWeaponBuilder::new(base, unit)`.
    builder MeleeWeaponBuilder;
    more MeleeWeaponSettings;
    required {}
    uses {}
    settings {
        /// The stamina that each strike takes, in a field that HellForge has not confirmed.
        STAMINA_COST stamina_cost: f32;
    }
    check(T) {
        check_weapon(Fires::Nothing, fires::<T>());
    }
}

content! {
    /// Something the game can spawn, as HellForge gets it.
    ///
    /// A type with an [`EntityDef`] has it, and so does [`EntityBuilder`]. Implement it yourself for a type whose values are
    /// only known in the init function. A type has one of the two traits, not both.
    trait Entity;
    /// Something the game can spawn, such as a sentry, a Pelican or a turret, with settings that are known when the mod is
    /// built.
    ///
    /// These are the settings that every entity has. [`Kind`](Self::Kind) says what it is more precisely, and that kind's
    /// trait has more, such as [`SentryDef`]. The type then implements both. For anything else it is
    /// [`kind::Any`](super::kind::Any).
    ///
    /// Without the kind's trait it does not compile:
    ///
    /// ```compile_fail,E0277
    /// # use hellforge::{content::{EntityDef, kind}, id::SentryId, vanilla::sentry};
    /// struct Heavy;
    /// impl EntityDef for Heavy {
    ///     type Kind = kind::Sentry; // and no `impl SentryDef for Heavy`
    ///     const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
    /// }
    /// ```
    ///
    /// Needs mod SDK 4, or what its settings need. [`Mod::set`] in [`tune`](Self::tune) needs 6.
    def EntityDef;
    /// An [`Entity`] whose settings are worked out in the init function, of the kind `K`: see [`EntityBuilder`] and
    /// [`SentryBuilder`].
    builder EntityBuilderOf;
    kinds K: EntityKind, EntityKindOf, EntityView {
        /// What it is, such as [`kind::Sentry`](super::kind::Sentry).
        kind;
        /// The one it copies, such as [`entity::PELICAN_TRANSPORT`](crate::vanilla::entity::PELICAN_TRANSPORT). Its kind can
        /// have a type of its own for it. One of [`kind::Parts`](super::kind::Parts) has [`NoBase`](super::NoBase).
        BASE base: Option<ResourceId>
    }
    name {
        /// Its name for HellForge, after the mod's id, which its id is made from. Without one it is the name of the type.
        NAME name
    }
    required {}
    text {
        /// The name players see. Needs mod SDK 7.
        @"sdk-7" TITLE title;
        /// What stands before the title, such as `A/MG-101`. The game also puts it before the title of a stratagem that calls
        /// this in. Needs mod SDK 7.
        @"sdk-7" DESIGNATION designation;
        /// Its description. Needs mod SDK 7.
        @"sdk-7" DESCRIPTION description;
    }
    uses {}
    lists {
        /// The entities that it carries. Needs mod SDK 6.
        @"sdk-6" MOUNTS mounts: Mount;
        /// Components that it has as other entities have them, at most 128. One that its base has too takes the place of the
        /// base's, and any other is added to it.
        ///
        /// ```
        /// use hellforge::content::{EntityDef, kind, vanilla};
        /// use hellforge::id::ResourceId;
        /// use hellforge::parts;
        /// use hellforge::vanilla::entity;
        ///
        /// struct Brute;
        ///
        /// impl EntityDef for Brute {
        ///     type Kind = kind::Any;
        ///     const BASE: ResourceId = entity::BILE_WARRIOR;
        ///     // It walks as a Charger does.
        ///     parts! { Locomotion: vanilla(entity::CHARGER) }
        /// }
        /// ```
        ///
        /// One of [`kind::Parts`](super::kind::Parts) has its parts and nothing else.
        ///
        /// What HellForge can only check when the game loads its entities is in the mod's log, and the entity is then not
        /// there:
        ///
        /// - The other entity must have the component.
        /// - Some components are sent to other players. Those that it has must be the same as those of some entity of the
        ///   game, so adding or leaving out one of them mostly does not work, and taking the place of one does.
        ///
        /// It does not check that the records fit together. Take all that name the bones or nodes of a model, such as
        /// [`Unit`](crate::fields::Unit) and [`Health`](crate::fields::Health), from one entity.
        ///
        /// Needs mod SDK 17.
        @"sdk-17" PARTS parts: Part;
        /// The tags it has besides its base's. Needs mod SDK 6.
        @"sdk-6" ADD_TAGS add_tags: TagId;
        /// The tags of its base that it does not have. Needs mod SDK 6.
        @"sdk-6" REMOVE_TAGS remove_tags: TagId;
        /// Any of its fields, by component: `set_fields! { Health { health: Some(900) } }`, with
        /// [`set_fields!`](crate::set_fields). They are set
        /// after the other settings, so they win over those. Needs mod SDK 6.
        @"sdk-6" FIELDS fields: &'static dyn Settings<ResourceId>;
    }
    settings {
        /// Its model, which the mod's data provides.
        UNIT unit: Resource<Unit>;
        /// Another of the game's entities whose model it takes, with all that belongs to the model. It cannot have a
        /// [`UNIT`](EntityDef::UNIT) too.
        MODEL_FROM model_from: ResourceId;
        /// Whether it shares no records with its base. Otherwise a change to the base, such as by a stats mod, also changes
        /// this one where it has no record of its own. Setting a field in the init function gives it one, for at most 8
        /// components. The running game cannot, so an entity that a `Mod<Game>` changes needs this. Needs mod SDK 7.
        @"sdk-7" OWN_RECORDS own_records: bool;
    }
    fields {}
    /// Changes more of it, with [`Mod::set`] and the [fields](crate::fields) of its components. It runs last, after all the
    /// settings. An entity can have at most 8 components changed, those of its settings included, unless it has records of
    /// its own.
    tune(entity: ResourceId);
    check(T) {
        check_name_of(T::NAME, UNIT_NAME);
        check_title(T::TITLE);
        check_model(T::UNIT.is_some(), T::MODEL_FROM.is_some());
        check_mounts(T::MOUNTS);
        check_parts(T::PARTS, <T::Kind as EntityKind>::HAS_BASE);
    }
}

/// An [`Entity`] without a base, whose parts are worked out in the init function: `PartsBuilder::new(name, parts)`.
pub type PartsBuilder = EntityBuilderOf<kind::Parts>;

impl EntityBuilderOf<kind::Parts> {
    /// With all it must have. It has nothing else until it is set.
    pub fn new(name: impl Into<Cow<'static, str>>, parts: impl Into<Vec<Part>>) -> Self {
        Self { parts: Some(parts.into()), ..Self::start(name.into(), NoBase, ()) }
    }
}

/// An [`Entity`] whose settings are worked out in the init function: `EntityBuilder::new(name, base)`.
pub type EntityBuilder = EntityBuilderOf<kind::Any>;

impl EntityBuilderOf<kind::Any> {
    /// With all it must have. The rest is the base's until it is set.
    pub fn new(name: impl Into<Cow<'static, str>>, base: ResourceId) -> Self {
        Self::start(name.into(), base, ())
    }
}

kind_of! {
    Entity EntityDef EntityBuilderOf<EntityKind, EntityKindOf, EntityView>;
    kind Sentry[name](base: SentryId);
    /// A sentry that fires projectiles from a magazine, as HellForge gets it.
    ///
    /// A type with a [`SentryDef`] has it, and so does [`SentryBuilder`]. A type that implements it itself also needs
    /// [`Entity`] with a [`kind`](Entity::kind) that returns `EntityView::Sentry(self)`: without that, it is added as any
    /// entity, and these settings are not used.
    trait Sentry;
    /// The settings that a sentry has besides those of every [`EntityDef`].
    ///
    /// ```
    /// use hellforge::content::{EntityDef, SentryDef, kind};
    /// use hellforge::fields::settings;
    /// use hellforge::id::SentryId;
    /// use hellforge::vanilla::sentry;
    ///
    /// struct Heavy;
    ///
    /// impl EntityDef for Heavy {
    ///     type Kind = kind::Sentry;
    ///     const BASE: SentryId = sentry::AMG43_MACHINE_GUN;
    ///     const TITLE: Option<&'static str> = Some("Heavy Sentry");
    /// }
    ///
    /// impl SentryDef for Heavy {
    ///     const FIRE_RATE: Option<f32> = Some(400.0);
    ///     const MAGAZINE: Option<u32> = Some(300);
    ///     const TURRET: Option<settings::Turret> =
    ///         Some(settings::Turret { yaw_speed: Some(60.0), ..settings::Turret::BASE });
    /// }
    /// ```
    ///
    /// The settings with a type of [`fields::settings`](crate::fields::settings) are all the fields of one component. The
    /// others are the usual ones by themselves. One that is set in both does not build:
    ///
    /// ```compile_fail,E0080
    /// # use hellforge::{Init, Mod, content::{EntityDef, SentryDef, kind}, fields::settings, id::SentryId, vanilla::sentry};
    /// # struct Heavy;
    /// # impl EntityDef for Heavy { type Kind = kind::Sentry; const BASE: SentryId = sentry::AMG43_MACHINE_GUN; }
    /// impl SentryDef for Heavy {
    ///     const MAGAZINE: Option<u32> = Some(300);
    ///     const MAGAZINE_FIELDS: Option<settings::WeaponMagazine> =
    ///         Some(settings::WeaponMagazine { capacity: Some(200), ..settings::WeaponMagazine::BASE });
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&Heavy); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// Needs mod SDK 6. The fields say which of them HellForge has not confirmed.
    def SentryDef;
    /// A [`Sentry`] whose settings are worked out in the init function: `SentryBuilder::new(name, base)`.
    builder SentryBuilder;
    more SentrySettings;
    required {}
    uses {
        /// What it fires.
        PROJECTILE projectile: ProjectileId;
    }
    settings {
        /// How many rounds a minute it fires.
        FIRE_RATE fire_rate: f32;
        /// How many rounds it has: 1 to 2047.
        MAGAZINE magazine: u32;
        /// How far its shots spread, in thousandths of a radian from side to side and from top to bottom.
        SPREAD spread: f32;
        /// Its health, in a field that HellForge has not confirmed.
        HEALTH health: i32;
        /// More about its gun.
        GUN gun: settings::ProjectileWeapon;
        /// More about its magazine.
        MAGAZINE_FIELDS magazine_fields: settings::WeaponMagazine;
        /// More about how it handles.
        HANDLING handling: settings::WeaponData;
        /// More about its health and armour.
        HEALTH_FIELDS health_fields: settings::Health;
        /// How it turns.
        TURRET turret: settings::Turret;
    }
    check(T) {
        check_gun(T::PROJECTILE.is_some(), T::FIRE_RATE.is_some(), T::GUN);
        check_magazine(T::PROJECTILE.is_some(), T::MAGAZINE, T::MAGAZINE_FIELDS);
        check_spread(T::SPREAD.is_some(), T::HANDLING);
        check_health(T::HEALTH.is_some(), T::HEALTH_FIELDS);
    }
}

kind_of! {
    Entity EntityDef EntityBuilderOf<EntityKind, EntityKindOf, EntityView>;
    kind Pelican[name](base: PelicanId);
    /// A Pelican that comes to a stratagem's beacon, as HellForge gets it.
    ///
    /// A type with a [`PelicanDef`] has it, and so does [`PelicanBuilder`]. A type that implements it itself also needs
    /// [`Entity`] with a [`kind`](Entity::kind) that returns `EntityView::Pelican(self)`: without that, it is added as any
    /// entity, and these settings are not used.
    trait Pelican;
    /// The settings that a Pelican has besides those of every [`EntityDef`].
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// # use hellforge::content::PelicanTurretDef;
    /// use hellforge::content::{EntityDef, Orbit, PelicanDef, Use, kind, own};
    /// use hellforge::id::{PelicanId, PelicanTurretId};
    /// use hellforge::vanilla::pelican;
    ///
    /// # struct Gatling;
    /// # impl EntityDef for Gatling { type Kind = kind::PelicanTurret; const BASE: PelicanTurretId = pelican::TURRET; }
    /// # impl PelicanTurretDef for Gatling {}
    /// struct Support;
    ///
    /// impl EntityDef for Support {
    ///     type Kind = kind::Pelican;
    ///     const BASE: PelicanId = pelican::TRANSPORT;
    /// }
    ///
    /// impl PelicanDef for Support {
    ///     const TURRET: Option<Use<PelicanTurretId>> = Some(own(&Gatling)); // with an `impl PelicanTurretDef for Gatling`
    ///     const HOLD: Option<Duration> = Some(Duration::from_secs(90));
    ///     const ORBIT: Option<Orbit> = Some(Orbit { radius: 40.0, height: 60.0 });
    ///     const FACE_TARGET: Option<bool> = Some(true);
    /// }
    /// ```
    ///
    /// Without [`HOLD`](Self::HOLD) it flies as the game's does: it hovers for 6 seconds and leaves. With it, it takes one of
    /// the 8 places that all mods have together for behaviours of their own. Definitions of one mod with the same flight share
    /// a place. When HellForge cannot install its behaviours in the game, the Pelican also flies as the game's does.
    ///
    /// Needs mod SDK 6.
    def PelicanDef;
    /// A [`Pelican`] whose settings are worked out in the init function: `PelicanBuilder::new(name, base)`.
    builder PelicanBuilder;
    more PelicanSettings;
    required {}
    uses {
        /// The turret on its chin, which is its mount slot 0. Without one it has its base's.
        TURRET turret: PelicanTurretId;
    }
    settings {
        /// How long it holds at the beacon before it leaves: above 0, at most 600 seconds.
        HOLD hold: Duration;
        /// How it flies around the beacon while it holds. Without this it hovers in place. It needs [`HOLD`](PelicanDef::HOLD).
        ORBIT orbit: Orbit;
        /// Whether it turns toward its turret's target while it holds. It needs [`HOLD`](PelicanDef::HOLD).
        FACE_TARGET face_target: bool;
    }
    check(T) {
        check_flight(T::HOLD, T::ORBIT, T::FACE_TARGET);
        check_turret(T::TURRET.is_some(), T::MOUNTS);
    }
}

kind_of! {
    Entity EntityDef EntityBuilderOf<EntityKind, EntityKindOf, EntityView>;
    kind PelicanTurret[name](base: PelicanTurretId);
    /// The turret on a Pelican's chin, as HellForge gets it.
    ///
    /// A type with a [`PelicanTurretDef`] has it, and so does [`PelicanTurretBuilder`]. A type that implements it itself also
    /// needs [`Entity`] with a [`kind`](Entity::kind) that returns `EntityView::PelicanTurret(self)`: without that, it is
    /// added as any entity, and these settings are not used.
    trait PelicanTurret;
    /// The settings that the turret on a Pelican's chin has besides those of every [`EntityDef`].
    ///
    /// ```
    /// use hellforge::content::{Burst, EntityDef, PelicanTurretDef, kind};
    /// use hellforge::id::PelicanTurretId;
    /// use hellforge::remove_tags;
    /// use hellforge::vanilla::{pelican, tag};
    ///
    /// struct Gatling;
    ///
    /// impl EntityDef for Gatling {
    ///     type Kind = kind::PelicanTurret;
    ///     const BASE: PelicanTurretId = pelican::TURRET;
    ///     remove_tags! { tag::NO_KILL_CREDIT } // its kills count for the players
    /// }
    ///
    /// impl PelicanTurretDef for Gatling {
    ///     const FIRE_RATE: Option<f32> = Some(1600.0);
    ///     const MAGAZINE: Option<u32> = Some(2000);
    ///     const RESERVE_ROUNDS: Option<u32> = Some(2000);
    ///     const BURST: Option<Burst> = Some(Burst::WhileTargeting);
    /// }
    /// ```
    ///
    /// With [`BURST`](Self::BURST), [`RESERVE_ROUNDS`](Self::RESERVE_ROUNDS) or [`AIM_HEIGHT`](Self::AIM_HEIGHT), HellForge
    /// chooses its targets: only what it sees and can hurt. It then takes one of the 8 places that all mods have together for
    /// behaviours of their own, which definitions of one mod with the same three share.
    ///
    /// A setting that is also in one of the groups of fields does not build. Needs mod SDK 6.
    def PelicanTurretDef;
    /// A [`PelicanTurret`] whose settings are worked out in the init function: `PelicanTurretBuilder::new(name, base)`.
    builder PelicanTurretBuilder;
    more PelicanTurretSettings;
    required {}
    uses {
        /// What it fires.
        PROJECTILE projectile: ProjectileId;
    }
    settings {
        /// How many rounds a minute it fires.
        FIRE_RATE fire_rate: f32;
        /// How many rounds its magazine has: 1 to 2047. It never reloads.
        MAGAZINE magazine: u32;
        /// How many rounds it has besides its magazine, which they fill up again: at most 100000.
        RESERVE_ROUNDS reserve_rounds: u32;
        /// How long it fires at a time.
        BURST burst: Burst;
        /// How far above its target's feet it aims, in metres: above 0, at most 5. Without this it aims where the game does.
        /// From high up, that can go over the target.
        AIM_HEIGHT aim_height: f32;
        /// How far its shots spread, in thousandths of a radian from side to side and from top to bottom.
        SPREAD spread: f32;
        /// All four of its recoil fields: 0 for no recoil.
        RECOIL recoil: f32;
        /// More about its gun.
        GUN gun: settings::ProjectileWeapon;
        /// More about its magazine.
        MAGAZINE_FIELDS magazine_fields: settings::WeaponMagazine;
        /// More about how it handles.
        HANDLING handling: settings::WeaponData;
    }
    check(T) {
        check_gun(T::PROJECTILE.is_some(), T::FIRE_RATE.is_some(), T::GUN);
        check_magazine(T::PROJECTILE.is_some(), T::MAGAZINE, T::MAGAZINE_FIELDS);
        check_spread(T::SPREAD.is_some(), T::HANDLING);
        check_recoil(T::RECOIL.is_some(), T::HANDLING);
        check_burst(T::BURST, T::RESERVE_ROUNDS, T::AIM_HEIGHT);
    }
}

kind_of! {
    Entity EntityDef EntityBuilderOf<EntityKind, EntityKindOf, EntityView>;
    kind Silo[name](base: SiloId);
    /// A silo with a missile and its targeting remote, as HellForge gets it.
    ///
    /// A type with a [`SiloDef`] has it, and so does [`SiloBuilder`]. A type that implements it itself also needs [`Entity`]
    /// with a [`kind`](Entity::kind) that returns `EntityView::Silo(self)`: without that, it is added as any entity, and
    /// these settings are not used.
    trait Silo;
    /// The settings that a silo has besides those of every [`EntityDef`].
    ///
    /// ```
    /// # use hellforge::content::{SiloMissileDef, SiloRemoteDef};
    /// use hellforge::content::{EntityDef, SiloDef, Use, kind, own};
    /// use hellforge::id::{SiloId, SiloMissileId, SiloRemoteId};
    /// use hellforge::vanilla::silo;
    ///
    /// # struct Missile;
    /// # impl EntityDef for Missile { type Kind = kind::SiloMissile; const BASE: SiloMissileId = silo::MISSILE; }
    /// # impl SiloMissileDef for Missile {}
    /// # struct Remote;
    /// # impl EntityDef for Remote { type Kind = kind::SiloRemote; const BASE: SiloRemoteId = silo::REMOTE; }
    /// # impl SiloRemoteDef for Remote {}
    /// struct Shredder;
    ///
    /// impl EntityDef for Shredder {
    ///     type Kind = kind::Silo;
    ///     const BASE: SiloId = silo::SOLO_SILO;
    /// }
    ///
    /// impl SiloDef for Shredder {
    ///     const MISSILE: Option<Use<SiloMissileId>> = Some(own(&Missile)); // with an `impl SiloMissileDef for Missile`
    ///     const REMOTE: Option<Use<SiloRemoteId>> = Some(own(&Remote)); // with an `impl SiloRemoteDef for Remote`
    /// }
    /// ```
    ///
    /// Needs mod SDK 6.
    def SiloDef;
    /// A [`Silo`] whose settings are worked out in the init function: `SiloBuilder::new(name, base)`.
    builder SiloBuilder;
    more SiloSettings;
    required {}
    uses {
        /// Its missile, which is in slot 0 of its rack.
        MISSILE missile: SiloMissileId;
        /// The remote that launches the missile, which is in slot 1 of its rack.
        REMOTE remote: SiloRemoteId;
    }
    settings {
        /// More about its rack.
        RACK rack: settings::HellpodRack;
    }
    check(T) { check_slots(T::MISSILE.is_some(), T::REMOTE.is_some(), T::RACK); }
}

kind_of! {
    Entity EntityDef EntityBuilderOf<EntityKind, EntityKindOf, EntityView>;
    kind SiloMissile[name](base: SiloMissileId);
    /// A silo's missile, as HellForge gets it.
    ///
    /// A type with a [`SiloMissileDef`] has it, and so does [`SiloMissileBuilder`]. A type that implements it itself also
    /// needs [`Entity`] with a [`kind`](Entity::kind) that returns `EntityView::SiloMissile(self)`: without that, it is added
    /// as any entity, and these settings are not used.
    trait SiloMissile;
    /// The settings that a silo's missile has besides those of every [`EntityDef`].
    ///
    /// ```
    /// use hellforge::content::{EntityDef, SiloMissileDef, Use, kind, vanilla};
    /// use hellforge::id::{ExplosionId, SiloMissileId};
    /// use hellforge::vanilla::silo;
    ///
    /// struct Missile;
    ///
    /// impl EntityDef for Missile {
    ///     type Kind = kind::SiloMissile;
    ///     const BASE: SiloMissileId = silo::MISSILE;
    /// }
    ///
    /// impl SiloMissileDef for Missile {
    ///     const EXPLOSION: Option<Use<ExplosionId>> = Some(vanilla(ExplosionId(293)));
    /// }
    /// ```
    ///
    /// An explosion that is also in [`EXPLOSIVE`](Self::EXPLOSIVE) does not build. Needs mod SDK 6. HellForge has not confirmed
    /// the fields of the explosions, but its own example sets the first.
    def SiloMissileDef;
    /// A [`SiloMissile`] whose settings are worked out in the init function: `SiloMissileBuilder::new(name, base)`.
    builder SiloMissileBuilder;
    more SiloMissileSettings;
    required {}
    uses {
        /// The explosion when it goes off.
        EXPLOSION explosion: ExplosionId;
        /// The explosion where it hits something.
        IMPACT impact: ExplosionId;
    }
    settings {
        /// More about how it explodes. Its `armed_ability` is its flight: held by an [`AbilityDef`], the missile never comes
        /// down.
        EXPLOSIVE explosive: settings::Explosive;
    }
    check(T) { check_blast(T::EXPLOSION.is_some(), T::IMPACT.is_some(), T::EXPLOSIVE); }
}

kind_of! {
    Entity EntityDef EntityBuilderOf<EntityKind, EntityKindOf, EntityView>;
    kind SiloRemote[name](base: SiloRemoteId);
    /// A silo's targeting remote, as HellForge gets it.
    ///
    /// A type with a [`SiloRemoteDef`] has it, and so does [`SiloRemoteBuilder`]. A type that implements it itself also needs
    /// [`Entity`] with a [`kind`](Entity::kind) that returns `EntityView::SiloRemote(self)`: without that, it is added as any
    /// entity, and these settings are not used.
    trait SiloRemote;
    /// The settings that a silo's targeting remote has besides those of every [`EntityDef`].
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use hellforge::content::{CountdownDef, EntityDef, SiloRemoteDef, Use, kind, own};
    /// use hellforge::id::{CountdownId, SiloRemoteId};
    /// use hellforge::vanilla::silo;
    ///
    /// struct TenSeconds;
    /// impl CountdownDef for TenSeconds {
    ///     const HOLD: Duration = Duration::from_secs(10);
    /// }
    ///
    /// struct Remote;
    ///
    /// impl EntityDef for Remote {
    ///     type Kind = kind::SiloRemote;
    ///     const BASE: SiloRemoteId = silo::REMOTE;
    /// }
    ///
    /// impl SiloRemoteDef for Remote {
    ///     const COUNTDOWN: Option<Use<CountdownId>> = Some(own(&TenSeconds));
    /// }
    /// ```
    ///
    /// Needs mod SDK 6, and 7 with a countdown.
    def SiloRemoteDef;
    /// A [`SiloRemote`] whose settings are worked out in the init function: `SiloRemoteBuilder::new(name, base)`.
    builder SiloRemoteBuilder;
    more SiloRemoteSettings;
    required {}
    uses {
        /// What it does before the missile launches. Without this the missile launches at once.
        @"sdk-7" COUNTDOWN countdown: CountdownId;
    }
    settings {}
    check(T) {}
}

content! {
    /// The countdown of a silo's targeting remote, as HellForge gets it.
    ///
    /// A type with a [`CountdownDef`] has it, and so does [`CountdownBuilder`]. Implement it yourself for a type whose values
    /// are only known in the init function. A type has one of the two traits, not both.
    trait Countdown;
    /// The countdown of a silo's targeting remote, with settings that are known when the mod is built.
    ///
    /// Firing the remote starts it, on the missile: it goes on when the player drops the remote. When it ends, the missile
    /// launches at the last point that the remote's laser marked, and follows the laser while that stays on.
    ///
    /// A [`SiloRemoteDef`] names it. One of more than 600 seconds does not build:
    ///
    /// ```compile_fail,E0080
    /// # use std::time::Duration;
    /// # use hellforge::{Init, Mod, content::CountdownDef};
    /// struct TooLong;
    /// impl CountdownDef for TooLong {
    ///     const HOLD: Duration = Duration::from_secs(601);
    /// }
    /// # fn example(hf: &Mod<Init>) { let _ = hf.add(&TooLong); }
    /// # fn main() { example as fn(&Mod<Init>); }
    /// ```
    ///
    /// All mods together have 8 places for countdowns and [held abilities](AbilityDef). HellForge calls its countdown
    /// experimental. There is none when the laser launches the missile before the shot is handled, or when HellForge does not
    /// know the game's version: then the missile launches at once.
    ///
    /// Needs mod SDK 7.
    def CountdownDef;
    /// A [`Countdown`] whose settings are worked out in the init function: `CountdownBuilder::new(hold)`.
    builder CountdownBuilder(hold: Duration);
    required {
        /// How long it holds the launch: at most 600 seconds.
        HOLD hold: Duration;
    }
    text {}
    uses {}
    settings {
        /// Played when it starts.
        START_SOUND start_sound: SoundId;
        /// Played at every whole second of the hold after the first.
        SECOND_SOUND second_sound: SoundId;
        /// Played when the hold ends.
        END_SOUND end_sound: SoundId;
        /// The game's package that has the sounds. A sound that is not loaded plays nothing.
        SOUND_PACKAGE sound_package: Package;
    }
    fields {}
    check(T) { check_hold(T::HOLD); }
}

content! {
    /// One of the game's abilities after a delay, as HellForge gets it.
    ///
    /// A type with an [`AbilityDef`] has it, and so does [`AbilityBuilder`]. Implement it yourself for a type whose values are
    /// only known in the init function. A type has one of the two traits, not both.
    trait Ability;
    /// One of the game's abilities after a delay, with settings that are known when the mod is built.
    ///
    /// **Experimental:** HellForge has no example of one. The use it did try, which was to hold the flight of a silo's missile,
    /// left the missile in the air. For a silo there is [`CountdownDef`].
    ///
    /// An ability is something that an entity does when its data sets it off. A mod cannot say what one does, only which of the
    /// game's runs and when. It goes in a field that names one, such as an explosive's
    /// [`ARMED_ABILITY`](crate::fields::Explosive::ARMED_ABILITY) or an ability weapon's
    /// [`MODE0_ABILITY`](crate::fields::AbilityWeapon::MODE0_ABILITY):
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use hellforge::content::{AbilityDef, EntityDef, kind};
    /// use hellforge::fields::Explosive;
    /// use hellforge::id::{AbilityId, ResourceId};
    /// use hellforge::vanilla::{ability, silo};
    /// use hellforge::{Error, Init, Mod};
    ///
    /// struct Held;
    /// impl AbilityDef for Held {
    ///     const BASE: AbilityId = ability::SILO_LAUNCH;
    ///     const HOLD: Duration = Duration::from_secs(3);
    /// }
    ///
    /// struct Missile;
    /// impl EntityDef for Missile {
    ///     type Kind = kind::Any;
    ///     const BASE: ResourceId = ResourceId::new(silo::MISSILE.get());
    ///
    ///     fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
    ///         hf.set(entity, Explosive::ARMED_ABILITY, hf.add(&Held)?.0)
    ///     }
    /// }
    /// ```
    ///
    /// All mods together have 8 places for these and [countdowns](CountdownDef). Where HellForge does not know the game's
    /// version, an entity that names one does nothing in its place. Needs mod SDK 7.
    def AbilityDef;
    /// An [`Ability`] whose settings are worked out in the init function: `AbilityBuilder::new(base, hold)`.
    builder AbilityBuilder(base: AbilityId, hold: Duration);
    required {
        /// The game's ability that runs after the hold, such as
        /// [`SILO_LAUNCH`](crate::vanilla::ability::SILO_LAUNCH). It cannot be a mod's.
        BASE base: AbilityId;
        /// How long it waits: at most 600 seconds.
        HOLD hold: Duration;
    }
    text {}
    uses {}
    settings {
        /// Played when it starts.
        START_SOUND start_sound: SoundId;
        /// Played at every whole second of the hold after the first.
        SECOND_SOUND second_sound: SoundId;
        /// Played when the hold ends.
        END_SOUND end_sound: SoundId;
        /// The game's package that has the sounds. A sound that is not loaded plays nothing.
        SOUND_PACKAGE sound_package: Package;
    }
    fields {}
    check(T) { check_ability(T::BASE); check_hold(T::HOLD); }
}

content! {
    /// A stratagem, as HellForge gets it.
    ///
    /// A type with a [`StratagemDef`] has it, and so does [`StratagemBuilder`]. Implement it yourself for a type whose values
    /// are only known in the init function. A type has one of the two traits, not both.
    trait Stratagem;
    /// A stratagem that players pick in the loadout, with settings that are known when the mod is built.
    ///
    /// These are the settings that every stratagem has. [`Kind`](Self::Kind) says what it calls in, and that kind's trait
    /// has more, such as [`SentryStratagemDef`]. The type then implements both. With [`kind::Any`](super::kind::Any) it calls
    /// in its [`PAYLOAD`](Self::PAYLOAD), or what its base does.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use hellforge::content::*;
    /// use hellforge::id::StratagemId;
    /// use hellforge::{code, register};
    /// use hellforge::vanilla::{entity, stratagem};
    ///
    /// struct Gatling;
    ///
    /// #[register]
    /// impl StratagemDef for Gatling {
    ///     type Kind = kind::Any;
    ///     const NAME: &'static str = "gatling";
    ///     const BASE: StratagemId = stratagem::AG16_GATLING_SENTRY;
    ///     const PAYLOAD: Option<Payload> = Some(Payload::hellpod(vanilla(entity::GATLING_SENTRY)));
    ///     code! { Down, Up, Right, Up, Left }
    ///     const COOLDOWN: Option<Duration> = Some(Duration::from_secs(60));
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// Needs mod SDK 4, or what its settings need. In co-op, every player needs the same mod.
    def StratagemDef;
    /// A [`Stratagem`] whose settings are worked out in the init function, of the kind `K`: see [`StratagemBuilder`] and
    /// [`SentryStratagemBuilder`].
    builder StratagemBuilderOf;
    kinds K: StratagemKind, StratagemKindOf, StratagemView {
        /// What it calls in, such as [`kind::Sentry`](super::kind::Sentry).
        kind;
        /// The one it copies, such as
        /// [`stratagem::AMG43_MACHINE_GUN_SENTRY`](crate::vanilla::stratagem::AMG43_MACHINE_GUN_SENTRY).
        BASE base: StratagemId
    }
    identity {
        /// Its name for HellForge, after the mod's id. Saved loadouts find the stratagem by it, so do not change it: players
        /// do not see it.
        NAME name
    }
    required {}
    text {
        /// The name players see. The game puts the designation of what it calls in before it.
        TITLE title;
        /// Its description.
        DESCRIPTION description;
    }
    uses {
        /// The heading it is under in the selection screen. Needs mod SDK 8.
        @"sdk-8" HEADING heading: HeadingId;
    }
    lists {
        /// What players enter to call it: 1 to 9 directions. No other stratagem's code should be the same or start with it, and
        /// it should not start with another's. HellForge does not check that. Of two in one mod, the mod's log says so.
        CODE code: Direction;
        /// The mod's entities that stand in for the game's on its page in the in-game editor, at most 8. Without these it is
        /// each entity of the payload, for the one it copies. Needs mod SDK 7.
        @"sdk-7" EDITOR_ENTITIES editor_entities: EditorEntity;
        /// More of the game's packages that it needs, such as the one with the shell of another stratagem. They are loaded for
        /// the whole session, once the game's entities are. One that cannot be is written to the mod's log, and the
        /// stratagem stays. Needs mod SDK 6.
        @"sdk-6" LOADS_PACKAGES loads_packages: PackageId;
    }
    settings {
        /// What it calls in. A stratagem of a kind such as [`kind::Sentry`](super::kind::Sentry) has it from there, and cannot
        /// set it.
        PAYLOAD payload: Payload;
        /// Its icon, which the mod's data must have: the game crashes without it.
        ICON icon: Resource<Icon>;
        /// The time between two calls: above 0, at most an hour.
        COOLDOWN cooldown: Duration;
        /// How often it can be called in a mission.
        USES uses: Uses;
        /// Its colour, and its section where it has no [`HEADING`](StratagemDef::HEADING).
        CATEGORY category: Category;
        /// The colour of its beacon.
        BEACON beacon: Beacon;
        /// What it is.
        TRAITS traits: Traits;
        /// A weapon or other item of the game's whose resources the mission loads, such as the one whose projectile it fires.
        LOADS_ITEM loads_item: ItemId;
        /// The package that the mission loads for it, in place of its payload's or its base's.
        PACKAGE package: Package;
        /// Its place under its [`HEADING`](StratagemDef::HEADING), the lowest first. Without one it is 0. Needs mod SDK 8.
        @"sdk-8" ORDER order: i32;
        /// Another of the game's stratagems whose page it has in the in-game editor. Needs mod SDK 7.
        @"sdk-7" EDITOR_PAGE editor_page: StratagemId;
    }
    fields {}
    check(T) {
        check_name(T::NAME, UNIT_NAME);
        check_title(T::TITLE);
        check_code(T::CODE);
        check_cooldown(T::COOLDOWN);
        check_editor(T::EDITOR_ENTITIES);
    }
}

/// A [`Stratagem`] whose settings are worked out in the init function: `StratagemBuilder::new(name, base)`.
pub type StratagemBuilder = StratagemBuilderOf<kind::Any>;

impl StratagemBuilderOf<kind::Any> {
    /// With all it must have. The rest is the base's until it is set.
    pub fn new(name: impl Into<Cow<'static, str>>, base: StratagemId) -> Self {
        Self::start(name.into(), base, ())
    }
}

kind_of! {
    Stratagem StratagemDef StratagemBuilderOf<StratagemKind, StratagemKindOf, StratagemView>;
    kind Sentry[name](base: StratagemId);
    /// A stratagem that calls in a sentry, as HellForge gets it.
    ///
    /// A type with a [`SentryStratagemDef`] has it, and so does [`SentryStratagemBuilder`]. A type that implements it itself
    /// also needs [`Stratagem`] with a [`kind`](Stratagem::kind) that returns `StratagemView::Sentry(self)`: without that, it
    /// is added as any stratagem, and calls in what its base does.
    trait SentryStratagem;
    /// The settings that a stratagem for a sentry has besides those of every [`StratagemDef`].
    ///
    /// ```
    /// # use hellforge::content::{EntityDef, SentryDef};
    /// use hellforge::content::{SentryStratagemDef, StratagemDef, Use, kind, own};
    /// use hellforge::id::{SentryId, StratagemId};
    /// use hellforge::register;
    /// use hellforge::vanilla::stratagem;
    ///
    /// # struct Heavy;
    /// # impl EntityDef for Heavy { type Kind = kind::Sentry; const BASE: SentryId = hellforge::vanilla::sentry::AG16_GATLING; }
    /// # impl SentryDef for Heavy {}
    /// struct CallHeavy;
    ///
    /// #[register]
    /// impl StratagemDef for CallHeavy {
    ///     type Kind = kind::Sentry;
    ///     const NAME: &'static str = "heavy_sentry";
    ///     const BASE: StratagemId = stratagem::AMG43_MACHINE_GUN_SENTRY;
    /// }
    ///
    /// impl SentryStratagemDef for CallHeavy {
    ///     const SENTRY: Use<SentryId> = own(&Heavy); // with an `impl SentryDef for Heavy`
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// Its sentry comes in a hellpod. Without [`TRAITS`](StratagemDef::TRAITS), it has those of a sentry in a hellpod.
    def SentryStratagemDef;
    /// A [`SentryStratagem`] whose settings are worked out in the init function:
    /// `SentryStratagemBuilder::new(name, base, sentry)`.
    builder SentryStratagemBuilder;
    more SentryStratagemSettings;
    required {
        /// The sentry it calls in.
        SENTRY sentry: Use<SentryId>;
    }
    uses {}
    settings {}
    check(T) { check_payload(T::PAYLOAD.is_some()); }
}

kind_of! {
    Stratagem StratagemDef StratagemBuilderOf<StratagemKind, StratagemKindOf, StratagemView>;
    kind Pelican[name](base: StratagemId);
    /// A stratagem that calls in a Pelican, as HellForge gets it.
    ///
    /// A type with a [`PelicanStratagemDef`] has it, and so does [`PelicanStratagemBuilder`]. A type that implements it
    /// itself also needs [`Stratagem`] with a [`kind`](Stratagem::kind) that returns `StratagemView::Pelican(self)`: without
    /// that, it is added as any stratagem, and calls in what its base does.
    trait PelicanStratagem;
    /// The settings that a stratagem for a Pelican has besides those of every [`StratagemDef`].
    ///
    /// ```
    /// # use hellforge::content::{EntityDef, PelicanDef};
    /// use hellforge::content::{Beacon, Category, PelicanStratagemDef, StratagemDef, Traits, Use, kind, own};
    /// use hellforge::id::{PelicanId, StratagemId};
    /// use hellforge::register;
    /// use hellforge::vanilla::stratagem;
    ///
    /// # struct Support;
    /// # impl EntityDef for Support { type Kind = kind::Pelican; const BASE: PelicanId = hellforge::vanilla::pelican::TRANSPORT; }
    /// # impl PelicanDef for Support {}
    /// struct CallSupport;
    ///
    /// #[register]
    /// impl StratagemDef for CallSupport {
    ///     type Kind = kind::Pelican;
    ///     const NAME: &'static str = "pelican_support";
    ///     const BASE: StratagemId = stratagem::EXO45_PATRIOT;
    ///     const CATEGORY: Option<Category> = Some(Category::Offensive);
    ///     const BEACON: Option<Beacon> = Some(Beacon::Red);
    ///     const TRAITS: Option<Traits> = Some(Traits::CROWD_CONTROL);
    /// }
    ///
    /// impl PelicanStratagemDef for CallSupport {
    ///     const PELICAN: Use<PelicanId> = own(&Support); // with an `impl PelicanDef for Support`
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// Its base is one that a Pelican delivers, such as
    /// [`EXO45_PATRIOT`](crate::vanilla::stratagem::EXO45_PATRIOT). That is a vehicle, of which a loadout has one, so set
    /// [`TRAITS`](StratagemDef::TRAITS) for one that is not.
    def PelicanStratagemDef;
    /// A [`PelicanStratagem`] whose settings are worked out in the init function:
    /// `PelicanStratagemBuilder::new(name, base, pelican)`.
    builder PelicanStratagemBuilder;
    more PelicanStratagemSettings;
    required {
        /// The Pelican it calls in.
        PELICAN pelican: Use<PelicanId>;
    }
    uses {
        /// What the Pelican delivers. Without this it is nothing.
        CARGO cargo: ResourceId;
    }
    settings {}
    check(T) { check_payload(T::PAYLOAD.is_some()); }
}

kind_of! {
    Stratagem StratagemDef StratagemBuilderOf<StratagemKind, StratagemKindOf, StratagemView>;
    kind Silo[name](base: StratagemId);
    /// A stratagem that calls in a silo, as HellForge gets it.
    ///
    /// A type with a [`SiloStratagemDef`] has it, and so does [`SiloStratagemBuilder`]. A type that implements it itself also
    /// needs [`Stratagem`] with a [`kind`](Stratagem::kind) that returns `StratagemView::Silo(self)`: without that, it is
    /// added as any stratagem, and calls in what its base does.
    trait SiloStratagem;
    /// The settings that a stratagem for a silo has besides those of every [`StratagemDef`].
    ///
    /// ```
    /// # use hellforge::content::{EntityDef, SiloDef};
    /// use hellforge::content::{SiloStratagemDef, StratagemDef, Use, Uses, kind, own};
    /// use hellforge::id::{SiloId, StratagemId};
    /// use hellforge::register;
    /// use hellforge::vanilla::stratagem;
    ///
    /// # struct Shredder;
    /// # impl EntityDef for Shredder { type Kind = kind::Silo; const BASE: SiloId = hellforge::vanilla::silo::SOLO_SILO; }
    /// # impl SiloDef for Shredder {}
    /// struct CallShredder;
    ///
    /// #[register]
    /// impl StratagemDef for CallShredder {
    ///     type Kind = kind::Silo;
    ///     const NAME: &'static str = "shredder_silo";
    ///     const BASE: StratagemId = stratagem::MS11_SOLO_SILO;
    ///     const USES: Option<Uses> = Some(Uses::times(1));
    /// }
    ///
    /// impl SiloStratagemDef for CallShredder {
    ///     const SILO: Use<SiloId> = own(&Shredder); // with an `impl SiloDef for Shredder`
    /// }
    /// # fn main() {}
    /// ```
    ///
    /// Its base is [`MS11_SOLO_SILO`](crate::vanilla::stratagem::MS11_SOLO_SILO), the only one of the game's that calls in a
    /// silo.
    def SiloStratagemDef;
    /// A [`SiloStratagem`] whose settings are worked out in the init function: `SiloStratagemBuilder::new(name, base, silo)`.
    builder SiloStratagemBuilder;
    more SiloStratagemSettings;
    required {
        /// The silo it calls in.
        SILO silo: Use<SiloId>;
    }
    uses {}
    settings {}
    check(T) { check_payload(T::PAYLOAD.is_some()); }
}

content! {
    /// A heading in the stratagem selection screen, as HellForge gets it.
    ///
    /// A type with a [`HeadingDef`] has it, and so does [`HeadingBuilder`]. Implement it yourself for a type whose values are
    /// only known in the init function. A type has one of the two traits, not both.
    trait Heading;
    /// A heading in the stratagem selection screen, which stratagems use as their [`HEADING`](StratagemDef::HEADING).
    ///
    /// It changes where a stratagem is, and not its colour. One that has no stratagems does not show.
    ///
    /// ```
    /// use hellforge::content::HeadingDef;
    ///
    /// struct Experimental;
    /// impl HeadingDef for Experimental {
    ///     const NAME: &'static str = "experimental";
    ///     const TITLE: &'static str = "Experimental";
    /// }
    /// ```
    ///
    /// Needs mod SDK 8.
    def HeadingDef;
    /// A [`Heading`] whose settings are worked out in the init function: `HeadingBuilder::new(name, title)`.
    builder HeadingBuilder();
    identity {
        /// Its name for HellForge, after the mod's id. With the name of another mod's heading, as in `their.mod:heading`, and the
        /// same title and order, stratagems of both mods are under one.
        NAME name
    }
    identity {
        /// The heading players see.
        TITLE title
    }
    required {}
    text {}
    uses {}
    settings {
        /// Its place after the game's own sections, the lowest first. Without one it is 0.
        ORDER order: i32;
    }
    fields {}
    check(T) {
        check_name(T::NAME, UNIT_NAME);
        check_title(Some(T::TITLE));
    }
}
