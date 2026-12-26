//! The two traits and the builder of every kind of content, which [`content!`] makes from one list of its settings.

use std::any::{TypeId, type_name};
use std::borrow::Cow;

use super::add::{Fields, NAME, SetFields, check_name_of, check_scale, check_size, check_status, check_text};
use super::{Particles, Resource, Unit, Use};
use crate::fields::{ArcSettings, ExplosionSettings, ProjectileSettings};
use crate::id::*;
use crate::{Context, Error, Init, Mod};

/// Writes a kind's traits and builder.
///
/// A setting is `CONSTANT method: Type`. `required` has no default, and the others are an `Option` in both traits. `text`
/// is borrowed by the traits and owned by the builder. `uses` is other content, by its id. `fields` are written to the new
/// row, which has this type of id, and the rest goes to HellForge's own `add_...` function.
macro_rules! content {
    (
        $(#[$trait_doc:meta])* trait $trait:ident;
        $(#[$def_doc:meta])* def $def:ident;
        $(#[$builder_doc:meta])* builder $builder:ident($($new:ident: $New:ty),*);
        $(name { $(#[$name_doc:meta])* $NAME:ident $name:ident })?
        required { $($(#[$required_doc:meta])* $REQUIRED:ident $required:ident: $Required:ty;)* }
        text { $($(#[$text_doc:meta])* $TEXT:ident $text:ident;)* }
        uses { $($(#[$uses_doc:meta])* $USES:ident $uses:ident: $Uses:ty;)* }
        settings { $($(#[$setting_doc:meta])* $SETTING:ident $setting:ident: $Setting:ty;)* }
        fields $(($Row:ty))? { $($(#[$field_doc:meta])* $FIELD:ident $field:ident: $Field:ty = $record:expr;)* }
        $($(#[$tune_doc:meta])* tune($id:ident: $Id:ty);)?
        check($T:ident) { $($check:expr;)* }
    ) => {
        $(#[$trait_doc])*
        pub trait $trait {
            $($(#[$required_doc])* fn $required(&self) -> $Required;)*
            $($(#[$name_doc])* fn $name(&self) -> Option<&str> { None })?
            $($(#[$text_doc])* fn $text(&self) -> Option<&str> { None })*
            $($(#[$uses_doc])* fn $uses(&self) -> Option<Use<$Uses>> { None })*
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
        pub trait $def: Sync + 'static {
            $($(#[$required_doc])* const $REQUIRED: $Required;)*
            $($(#[$name_doc])* const $NAME: Option<&'static str> = None;)?
            $($(#[$text_doc])* const $TEXT: Option<&'static str> = None;)*
            $($(#[$uses_doc])* const $USES: Option<Use<$Uses>> = None;)*
            $($(#[$setting_doc])* const $SETTING: Option<$Setting> = None;)*
            $($(#[$field_doc])* const $FIELD: Option<$Field> = None;)*

            $($(#[$tune_doc])*
            fn tune(hf: &Mod<Init>, $id: $Id) -> Result<(), Error> {
                let _ = (hf, $id);
                Ok(())
            })?
        }

        impl<$T: $def> $trait for $T {
            $(#[inline(always)] fn $required(&self) -> $Required { $T::$REQUIRED })*
            $(#[inline(always)] fn $name(&self) -> Option<&str> { $T::$NAME })?
            $(#[inline(always)] fn $text(&self) -> Option<&str> { $T::$TEXT })*
            $(#[inline(always)] fn $uses(&self) -> Option<Use<$Uses>> { $T::$USES })*
            $(#[inline(always)] fn $setting(&self) -> Option<$Setting> { $T::$SETTING })*
            $(#[inline(always)] fn $field(&self) -> Option<$Field> { $T::$FIELD })*

            $(#[inline(always)]
            fn tune(&self, hf: &Mod<Init>, $id: $Id) -> Result<(), Error> {
                <$T as $def>::tune(hf, $id)
            })?

            fn definition(&self) -> Option<TypeId> {
                // What HellForge would refuse fails the build.
                const { $(if let Err(reason) = $check { panic!("{}", reason) })* }
                Some(TypeId::of::<$T>())
            }
        }

        $(#[$builder_doc])*
        #[derive(Debug, Clone)]
        #[must_use = "it does nothing until `Mod::add` gets it"]
        pub struct $builder {
            $($required: $Required,)*
            $($name: Cow<'static, str>,)?
            $($text: Option<Cow<'static, str>>,)*
            $($uses: Option<Use<$Uses>>,)*
            $($setting: Option<$Setting>,)*
            $($field: Option<$Field>,)*
        }

        impl $builder {
            /// With all it must have. The rest is the base's until it is set.
            pub fn new($($name: impl Into<Cow<'static, str>>,)? $($new: $New),*) -> Self {
                Self {
                    $($name: $name.into(),)?
                    $($required,)*
                    $($text: None,)*
                    $($uses: None,)*
                    $($setting: None,)*
                    $($field: None,)*
                }
            }

            $($(#[$text_doc])* pub fn $text(mut self, $text: impl Into<Cow<'static, str>>) -> Self {
                self.$text = Some($text.into());
                self
            })*
            $($(#[$uses_doc])* pub fn $uses(mut self, $uses: impl Into<Use<$Uses>>) -> Self {
                self.$uses = Some($uses.into());
                self
            })*
            $($(#[$setting_doc])* pub fn $setting(mut self, $setting: $Setting) -> Self {
                self.$setting = Some($setting);
                self
            })*
            $($(#[$field_doc])* pub fn $field(mut self, $field: $Field) -> Self {
                self.$field = Some($field);
                self
            })*
        }

        impl $trait for $builder {
            $(fn $required(&self) -> $Required { self.$required })*
            $(fn $name(&self) -> Option<&str> { Some(&self.$name) })?
            $(fn $text(&self) -> Option<&str> { self.$text.as_deref() })*
            $(fn $uses(&self) -> Option<Use<$Uses>> { self.$uses })*
            $(fn $setting(&self) -> Option<$Setting> { self.$setting })*
            $(fn $field(&self) -> Option<$Field> { self.$field })*
        }

        content!(@fields $trait $(($Row))? { $($field = $record;)* });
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
                        hf.set_field(id, $record, value)?;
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
    /// [`WeaponIds`](super::WeaponIds) has its ids, which are known then too.
    ///
    /// Needs mod SDK 2, or what its settings need.
    def WeaponDef;
    /// A [`Weapon`] whose settings are worked out in the init function: `WeaponBuilder::new(base, unit)`.
    builder WeaponBuilder(base: ItemId, unit: Resource<Unit>);
    required {
        /// The weapon it copies, such as [`item::AR23_LIBERATOR`](crate::vanilla::item::AR23_LIBERATOR).
        BASE base: ItemId;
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
        PROJECTILE projectile: ProjectileId;
        /// The beam it fires, for a base that fires one. Needs mod SDK 17.
        BEAM beam: BeamId;
        /// The arc it fires, for a base that fires one. Needs mod SDK 17.
        ARC arc: ArcId;
        /// What its spray deals, for a base that sprays, such as a flamethrower. Needs mod SDK 20.
        SPRAY_DAMAGE spray_damage: DamageId;
    }
    settings {
        /// Another of the game's weapons whose firing sounds it makes. The mod's data must load them. Needs mod SDK 3.
        SOUNDS sounds: ItemId;
        /// Whether it shares no records with its base. Otherwise a change to the base, such as by a stats mod, also changes
        /// this weapon where it has no record of its own. Setting a field in the init function gives it one. The running
        /// game cannot, so a weapon that a `Mod<Game>` changes needs this. Needs mod SDK 16.
        OWN_RECORDS own_records: bool;
    }
    fields {}
    /// Changes more of it, with [`Mod::set`] and the [fields](crate::fields) of an entity's components: at most 8
    /// components, unless it has records of its own.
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
    text {}
    uses {
        /// What a hit deals.
        DAMAGE damage: DamageId;
        /// The explosion where it hits. Needs mod SDK 17.
        IMPACT impact: ExplosionId;
        /// The explosion at the end of its flight. Needs mod SDK 17.
        EXPIRY expiry: ExplosionId;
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
        /// The seconds before it expires.
        LIFETIME lifetime: f32 = ProjectileSettings::LIFETIME;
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
    check(T) { check_name_of(T::NAME, NAME); }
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
        STANDARD_DAMAGE standard_damage: i32;
        /// The damage to durable parts, in place of the base's.
        DURABLE_DAMAGE durable_damage: i32;
        /// Which armour it goes through when it hits straight on, and at a slight, a large and an extreme angle.
        ARMOR_PENETRATION armor_penetration: [u32; 4];
        /// The force against structures.
        DEMOLITION demolition: u32;
        /// The force that staggers what it hits.
        STAGGER stagger: u32;
        /// The force that pushes what it hits.
        PUSH_FORCE push_force: u32;
        /// A status effect, and how strongly a hit applies it. The game stops at the first one that is empty.
        STATUS_1 status_1: (StatusId, f32);
        /// A second status effect.
        STATUS_2 status_2: (StatusId, f32);
        /// A third status effect.
        STATUS_3 status_3: (StatusId, f32);
        /// A fourth status effect.
        STATUS_4 status_4: (StatusId, f32);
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
