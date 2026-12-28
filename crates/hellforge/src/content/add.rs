//! Gives content to HellForge, and checks first what it would refuse or change without a word.

use std::ffi::{CStr, CString, c_char};
use std::ptr;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use hellforge_sys as sys;

#[cfg(feature = "nightly")]
pub(super) use super::boosters::booster;
pub(super) use super::customization::{attachment, attachment_id, paint, skin};
pub(super) use super::difficulty::difficulty;
pub(super) use super::enemies::{enemy, enemy_squad, enemy_swap};
use super::reason::InvalidReason;
use super::resource::{UNIT_NAME, check_name};
use super::values::{Burst, Component, Direction, EditorEntity, Mount, Orbit, Package, Part, Payload, Traits, Uses};
use super::{
    Ability, Arc, Beam, Countdown, Damage, Entity, EntityView, Explosion, Heading, Pelican, PelicanTurret, Projectile,
    Resource, Sentry, Stratagem, StratagemView, Use, Weapon, WeaponId, WeaponView,
};
use crate::fields::{
    self, DamageInfo, Field, Health, ProjectileWeapon, Record, Settings, Value, WeaponData, WeaponMagazine, settings,
};
use crate::id::*;
use crate::module::api_fn;
use crate::{Context, Error, Init, Mod, vanilla};

/// HellForge's buffer for the name of a projectile, damage type, explosion, beam or arc. Others have the longer
/// [`UNIT_NAME`].
pub(super) const NAME: usize = 128;

/// Writes settings to a new row.
pub(super) type SetFields<C> = Box<dyn Fn(&Mod<C>) -> Result<(), Error> + Send + Sync>;

/// The settings that `add_...` does not take, which are written to the new row.
pub(super) trait Fields<Id> {
    fn has_fields(&self) -> bool;
    fn fields<C: Context>(&self, id: Id) -> SetFields<C>;
}

/// A setting as its field has it.
pub(super) trait InField {
    type Value: Value;
    fn in_field(self) -> Self::Value;
}

impl<T: Value> InField for T {
    type Value = T;

    fn in_field(self) -> T {
        self
    }
}

/// The game's times are in seconds.
impl InField for Duration {
    type Value = f32;

    fn in_field(self) -> f32 {
        self.as_secs_f32()
    }
}

/// HellForge keeps what the init function sets for a projectile or a damage type until it has the new row. For an
/// explosion or an arc it does not wait, and refuses the change when the entities load before the row is there. It has
/// all of them when the projectiles are ready.
fn set_when_ready<Id>(hf: &Mod<Init>, content: &(impl Fields<Id> + ?Sized), id: Id) -> Result<(), Error> {
    if !content.has_fields() {
        return Ok(());
    }
    let set = content.fields(id);
    hf.on_projectiles_ready(move |hf| {
        if let Err(error) = set(hf) {
            hf.log(error);
        }
    })
}

/// Calls one of HellForge's `add_...` functions with a struct, whose `size` this fills in.
macro_rules! call {
    ($hf:ident, $function:ident, $needs:expr, $type:ident { $($field:ident: $value:expr),* $(,)? }) => {{
        let function = $hf.require(stringify!($function), $needs, api_fn!($hf, $function))?;
        let definition = sys::$type { size: size_of::<sys::$type>() as u32, $($field: $value,)* };
        // SAFETY: the loader's function, with this mod, in init. The struct and the text it points to last for the call,
        // which copies what it keeps.
        match unsafe { function($hf.raw().as_ptr(), &definition) } {
            0 => Err(Error::refused($hf, stringify!($function))),
            id => Ok(id),
        }
    }};
}
pub(super) use call;

/// The name of content other than a weapon: its own, or the last part of its type's path.
pub(super) fn name_or<'a>(name: Option<&'a str>, type_name: &'a str) -> &'a str {
    name.unwrap_or_else(|| {
        let path = type_name.split_once('<').map_or(type_name, |(path, _)| path);
        path.rsplit("::").next().unwrap_or(path)
    })
}

/// The name as HellForge takes it. It puts the mod's id before a short one, and cuts the whole to its buffer.
pub(super) fn c_name(hf: &Mod<Init>, name: &str, buffer: usize) -> Result<CString, Error> {
    let prefix = if name.contains(['/', ':']) { 0 } else { hf.id().len() + 1 };
    valid(name, check_name(name, buffer.saturating_sub(prefix)))?;
    Ok(c_text(name))
}

/// The name after the mod's id, for what HellForge does not put it before.
pub(super) fn own_name(hf: &Mod<Init>, name: &str, buffer: usize) -> Result<CString, Error> {
    if name.contains(['/', ':']) {
        valid(name, check_name(name, buffer))?;
        return Ok(c_text(name));
    }
    valid(name, check_name(name, buffer.saturating_sub(hf.id().len() + 1)))?;
    Ok(c_text(&format!("{}:{name}", hf.id())))
}

/// C text ends at the first NUL.
pub(super) fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "\u{FFFD}")).expect("the NULs are replaced")
}

/// Text that HellForge copies during the call, or null.
pub(super) fn pointer(text: &Option<CString>) -> *const c_char {
    text.as_deref().map_or(ptr::null(), CStr::as_ptr)
}

pub(super) fn valid(content: &str, check: Result<(), InvalidReason>) -> Result<(), Error> {
    check.map_err(|reason| Error::Invalid { content: content.to_owned(), reason })
}

pub(super) const fn check_name_of(name: Option<&str>, buffer: usize) -> Result<(), InvalidReason> {
    match name {
        Some(name) => check_name(name, buffer),
        None => Ok(()),
    }
}

/// A weapon's text.
pub(super) const fn check_text(
    name: Option<&str>,
    designation: Option<&str>,
    description: Option<&str>,
) -> Result<(), InvalidReason> {
    if name.is_none() && (designation.is_some() || description.is_some()) {
        return Err(InvalidReason::TextWithoutName);
    }
    check_name_of(name, UNIT_NAME)
}

/// A size in metres: HellForge takes 0 for the base's.
pub(super) const fn check_size(size: Option<f32>) -> Result<(), InvalidReason> {
    match size {
        Some(size) if !(size > 0.0 && size.is_finite()) => Err(InvalidReason::Size),
        _ => Ok(()),
    }
}

/// Where a damage type's numbers come from.
pub(super) const fn check_scale(base: bool, scale: Option<f32>, damage: bool) -> Result<(), InvalidReason> {
    match scale {
        _ if !base && !damage => Err(InvalidReason::DamageWithoutBase),
        Some(_) if !base => Err(InvalidReason::ScaleWithoutBase),
        Some(scale) if !(scale > 0.0 && scale <= 1000.0) => Err(InvalidReason::Scale),
        _ => Ok(()),
    }
}

/// Whether the game sees every status effect. A base can have some in the slots that are not set.
pub(super) const fn check_status(base: bool, [first, second, third, fourth]: [bool; 4]) -> Result<(), InvalidReason> {
    if !base && (second && !first || third && !second || fourth && !third) {
        return Err(InvalidReason::StatusGap);
    }
    Ok(())
}

/// What players see. HellForge has a buffer for it in capitals.
pub(super) const fn check_title(title: Option<&str>) -> Result<(), InvalidReason> {
    match title {
        Some(title) if title.is_empty() => Err(InvalidReason::TitleEmpty),
        Some(title) if title.len() >= UNIT_NAME => Err(InvalidReason::TitleTooLong),
        _ => Ok(()),
    }
}

/// HellForge refuses a longer one.
pub(super) const fn check_projectile_title(title: Option<&str>) -> Result<(), InvalidReason> {
    match title {
        Some(title) if title.is_empty() => Err(InvalidReason::TitleEmpty),
        Some(title) if title.len() >= 128 => Err(InvalidReason::TitleTooLong),
        _ => Ok(()),
    }
}

pub(super) const fn check_model(unit: bool, model_from: bool) -> Result<(), InvalidReason> {
    if unit && model_from { Err(InvalidReason::TwoModels) } else { Ok(()) }
}

pub(super) const fn check_mounts(mounts: Option<&[Mount]>) -> Result<(), InvalidReason> {
    let Some(mounts) = mounts else { return Ok(()) };
    let mut i = 0;
    while i < mounts.len() {
        if mounts[i].slot > 4 {
            return Err(InvalidReason::MountSlot);
        }
        i += 1;
    }
    Ok(())
}

pub(super) const fn check_parts(parts: Option<&[Part]>, base: bool) -> Result<(), InvalidReason> {
    let Some(parts) = parts else {
        return if base { Ok(()) } else { Err(InvalidReason::NoBaseOrParts) };
    };
    if parts.is_empty() || parts.len() > 128 {
        return Err(InvalidReason::PartCount);
    }
    let mut i = 0;
    while i < parts.len() {
        let mut j = 0;
        while j < i {
            if same_component(parts[i].component, parts[j].component) {
                return Err(InvalidReason::PartTwice);
            }
            j += 1;
        }
        i += 1;
    }
    Ok(())
}

const fn same_component(one: Component, other: Component) -> bool {
    match (one, other) {
        (Component::Numbered(one), Component::Numbered(other)) => one == other,
        (Component::Named(one), Component::Named(other)) => {
            let (one, other) = (one.to_bytes(), other.to_bytes());
            let mut i = 0;
            while i < one.len() && i < other.len() && one[i] == other[i] {
                i += 1;
            }
            i == one.len() && i == other.len()
        }
        _ => false,
    }
}

pub(super) const fn check_gun(
    projectile: bool,
    fire_rate: bool,
    gun: Option<settings::ProjectileWeapon>,
) -> Result<(), InvalidReason> {
    match gun {
        Some(gun) if projectile && gun.projectile.is_some() => Err(InvalidReason::ProjectileTwice),
        Some(gun) if fire_rate && gun.fire_rate[DEFAULT_RATE].is_some() => Err(InvalidReason::FireRateTwice),
        _ => Ok(()),
    }
}

/// What a kind of weapon fires.
#[derive(Clone, Copy)]
pub(super) enum Fires {
    Projectile,
    Beam,
    Arc,
    Spray,
    Nothing,
}

/// A weapon's kind says which of these it can have: a projectile, a beam, an arc and a spray's damage.
pub(super) const fn check_weapon(fires: Fires, [projectile, beam, arc, spray]: [bool; 4]) -> Result<(), InvalidReason> {
    if projectile && !matches!(fires, Fires::Projectile) {
        Err(InvalidReason::ProjectileOfOtherKind)
    } else if beam && !matches!(fires, Fires::Beam) {
        Err(InvalidReason::BeamOfOtherKind)
    } else if arc && !matches!(fires, Fires::Arc) {
        Err(InvalidReason::ArcOfOtherKind)
    } else if spray && !matches!(fires, Fires::Spray) {
        Err(InvalidReason::SprayOfOtherKind)
    } else {
        Ok(())
    }
}

pub(super) const fn check_capacity(
    rounds: bool,
    magazine: Option<settings::WeaponMagazine>,
) -> Result<(), InvalidReason> {
    match magazine {
        Some(magazine) if rounds && magazine.capacity.is_some() => Err(InvalidReason::MagazineTwice),
        _ => Ok(()),
    }
}

pub(super) const fn check_recoil(recoil: bool, handling: Option<settings::WeaponData>) -> Result<(), InvalidReason> {
    match handling {
        Some(handling)
            if recoil
                && (handling.recoil_drift_horizontal.is_some()
                    || handling.recoil_drift_vertical.is_some()
                    || handling.recoil_climb_horizontal.is_some()
                    || handling.recoil_climb_vertical.is_some()) =>
        {
            Err(InvalidReason::RecoilTwice)
        }
        _ => Ok(()),
    }
}

pub(super) const fn check_spray(damage: bool, spray: Option<settings::SprayWeapon>) -> Result<(), InvalidReason> {
    match spray {
        Some(spray) if damage && spray.damage.is_some() => Err(InvalidReason::SprayDamageTwice),
        _ => Ok(()),
    }
}

pub(super) const fn check_count(
    starting: bool,
    capacity: bool,
    throwing: Option<settings::Throwable>,
) -> Result<(), InvalidReason> {
    match throwing {
        Some(throwing) if starting && throwing.starting_count.is_some() || capacity && throwing.max_count.is_some() => {
            Err(InvalidReason::CountTwice)
        }
        _ => Ok(()),
    }
}

/// The game sends a turret's rounds as 11 bits.
pub(super) const fn check_magazine(
    projectile: bool,
    rounds: Option<u32>,
    magazine: Option<settings::WeaponMagazine>,
) -> Result<(), InvalidReason> {
    if let Err(reason) = check_capacity(rounds.is_some(), magazine) {
        return Err(reason);
    }
    if let Some(magazine) = magazine {
        let mut i = 0;
        while projectile && i < magazine.pattern.len() {
            if magazine.first_projectile.is_some() || magazine.pattern[i].is_some() {
                return Err(InvalidReason::ProjectileTwice);
            }
            i += 1;
        }
    }
    match rounds {
        Some(1..=2047) | None => Ok(()),
        Some(_) => Err(InvalidReason::TurretMagazine),
    }
}

pub(super) const fn check_spread(spread: bool, handling: Option<settings::WeaponData>) -> Result<(), InvalidReason> {
    match handling {
        Some(handling) if spread && (handling.horizontal_spread.is_some() || handling.vertical_spread.is_some()) => {
            Err(InvalidReason::SpreadTwice)
        }
        _ => Ok(()),
    }
}

pub(super) const fn check_health(health: bool, fields: Option<settings::Health>) -> Result<(), InvalidReason> {
    match fields {
        Some(fields) if health && fields.health.is_some() => Err(InvalidReason::HealthTwice),
        _ => Ok(()),
    }
}

pub(super) const fn positive_up_to(time: Duration, seconds: u64) -> bool {
    !time.is_zero() && time.as_nanos() <= Duration::from_secs(seconds).as_nanos()
}

/// HellForge takes 0 for the base's time, and only flies its orbit and turns while it holds.
pub(super) const fn check_flight(
    hold: Option<Duration>,
    orbit: Option<Orbit>,
    face_target: Option<bool>,
) -> Result<(), InvalidReason> {
    if let Some(orbit) = orbit
        && !(orbit.radius > 0.0 && orbit.radius <= 200.0 && orbit.height > 0.0 && orbit.height <= 200.0)
    {
        return Err(InvalidReason::PelicanOrbit);
    }
    match hold {
        Some(hold) if !positive_up_to(hold, 600) => Err(InvalidReason::PelicanHold),
        None if orbit.is_some() || matches!(face_target, Some(true)) => Err(InvalidReason::PelicanWithoutHold),
        _ => Ok(()),
    }
}

/// The turret is the entity in the first mount slot.
pub(super) const fn check_turret(turret: bool, mounts: Option<&[Mount]>) -> Result<(), InvalidReason> {
    let Some(mounts) = mounts else { return Ok(()) };
    let mut i = 0;
    while i < mounts.len() {
        if turret && mounts[i].slot == PELICAN_TURRET {
            return Err(InvalidReason::PelicanTurretTwice);
        }
        i += 1;
    }
    Ok(())
}

pub(super) const fn check_burst(
    burst: Option<Burst>,
    reserve_rounds: Option<u32>,
    aim_height: Option<f32>,
) -> Result<(), InvalidReason> {
    if let Some(Burst::For(time)) = burst
        && !positive_up_to(time, 60)
    {
        return Err(InvalidReason::TurretBurst);
    }
    if let Some(height) = aim_height
        && !(height > 0.0 && height <= 5.0)
    {
        return Err(InvalidReason::TurretAimHeight);
    }
    match reserve_rounds {
        Some(100_001..) => Err(InvalidReason::TurretReserve),
        _ => Ok(()),
    }
}

pub(super) const fn check_hold(hold: Duration) -> Result<(), InvalidReason> {
    if hold.as_nanos() <= Duration::from_secs(600).as_nanos() { Ok(()) } else { Err(InvalidReason::Hold) }
}

/// HellForge takes 0 for none.
pub(super) const fn check_ability(base: AbilityId) -> Result<(), InvalidReason> {
    match base {
        AbilityId(1..=2867) => Ok(()),
        _ => Err(InvalidReason::NotAnAbility),
    }
}

pub(super) const fn check_blast(
    explosion: bool,
    impact: bool,
    explosive: Option<settings::Explosive>,
) -> Result<(), InvalidReason> {
    match explosive {
        Some(explosive)
            if explosion && explosive.explosion.is_some() || impact && explosive.impact_explosion.is_some() =>
        {
            Err(InvalidReason::ExplosionTwice)
        }
        _ => Ok(()),
    }
}

pub(super) const fn check_slots(
    missile: bool,
    remote: bool,
    rack: Option<settings::HellpodRack>,
) -> Result<(), InvalidReason> {
    match rack {
        Some(rack) if missile && rack.slot0_item.is_some() || remote && rack.slot1_item.is_some() => {
            Err(InvalidReason::SiloSlotTwice)
        }
        _ => Ok(()),
    }
}

pub(super) const fn check_code(code: Option<&[Direction]>) -> Result<(), InvalidReason> {
    match code {
        Some(code) if code.is_empty() || code.len() > 9 => Err(InvalidReason::CodeLength),
        _ => Ok(()),
    }
}

/// HellForge takes 0 for the base's.
pub(super) const fn check_cooldown(cooldown: Option<Duration>) -> Result<(), InvalidReason> {
    match cooldown {
        Some(cooldown) if !positive_up_to(cooldown, 3600) => Err(InvalidReason::Cooldown),
        _ => Ok(()),
    }
}

/// HellForge leaves out what is more, without a word.
pub(super) const fn check_editor(entities: Option<&[EditorEntity]>) -> Result<(), InvalidReason> {
    match entities {
        Some(entities) if entities.len() > 8 => Err(InvalidReason::EditorEntityCount),
        _ => Ok(()),
    }
}

pub(super) const fn check_payload(payload: bool) -> Result<(), InvalidReason> {
    if payload { Err(InvalidReason::PayloadOfOtherKind) } else { Ok(()) }
}

/// The id of what a setting uses, which is added first if it is the mod's own.
fn part<Id: Copy + Into<u64>>(hf: &Mod<Init>, content: Option<Use<Id>>) -> Result<Option<u64>, Error> {
    content.map(|content| content.id(hf).map(Into::into)).transpose()
}

/// The id of content other than an entity.
fn row(id: u64) -> u32 {
    u32::try_from(id).expect("the ids of content are 32 bits")
}

/// The same as [`part`], for content other than an entity. 0 is the base's.
pub(super) fn used<Id: Copy + Into<u64>>(hf: &Mod<Init>, content: Option<Use<Id>>) -> Result<u32, Error> {
    Ok(part(hf, content)?.map_or(0, row))
}

/// The first SDK that has all the settings in use. An older HellForge ignores what it does not know, without a word.
pub(super) fn needs(first: u32, settings: &[(bool, u32)]) -> u32 {
    settings.iter().filter(|(used, _)| *used).fold(first, |needs, (_, sdk)| needs.max(*sdk))
}

pub(super) fn damage(hf: &Mod<Init>, damage: &(impl Damage + ?Sized)) -> Result<DamageId, Error> {
    let name = name_or(damage.name(), damage.type_name());
    let c_name = c_name(hf, name, NAME)?;
    let (base, scale) = (damage.base(), damage.scale());
    let status = [damage.status_1(), damage.status_2(), damage.status_3(), damage.status_4()];
    valid(name, check_scale(base.is_some(), scale, damage.standard_damage().is_some()))?;
    valid(name, check_status(base.is_some(), status.map(|status| status.is_some())))?;

    let fields = damage.standard_damage().is_some()
        || damage.durable_damage().is_some()
        || damage.armor_penetration().is_some()
        || damage.demolition().is_some()
        || damage.stagger().is_some()
        || damage.push_force().is_some()
        || status.iter().any(Option::is_some);
    let needs = needs(3, &[(fields, 6)]);
    if fields {
        hf.require("set_field", needs, api_fn!(hf, set_field))?;
    }
    // HellForge can only copy a row. This one is a plain bullet's, and all of it that has a name is set after.
    let row = base.unwrap_or(vanilla::damage::AR23_LIBERATOR_AND_3_OTHERS);
    let id = DamageId(call!(
        hf,
        add_damage,
        needs,
        HfDamage { base: row.0, name: c_name.as_ptr(), scale: scale.unwrap_or(1.0) }
    )?);

    // What is left out is the base's, or 0 without one.
    fn or_zero<T: Default>(value: Option<T>, base: Option<DamageId>) -> Option<T> {
        value.or_else(|| base.is_none().then(T::default))
    }
    if let Some(amount) = or_zero(damage.standard_damage(), base) {
        hf.set(id, DamageInfo::STANDARD_DAMAGE, amount)?;
    }
    if let Some(amount) = or_zero(damage.durable_damage(), base) {
        hf.set(id, DamageInfo::DURABLE_DAMAGE, amount)?;
    }
    for (angle, penetration) in or_zero(damage.armor_penetration(), base).into_iter().flatten().enumerate() {
        hf.set(id, DamageInfo::ARMOR_PENETRATION.at(angle), penetration)?;
    }
    if let Some(force) = or_zero(damage.demolition(), base) {
        hf.set(id, DamageInfo::DEMOLITION, force)?;
    }
    if let Some(force) = or_zero(damage.stagger(), base) {
        hf.set(id, DamageInfo::STAGGER, force)?;
    }
    if let Some(force) = or_zero(damage.push_force(), base) {
        hf.set(id, DamageInfo::PUSH_FORCE, force)?;
    }

    const STATUS: [(Field<DamageInfo, u32>, Field<DamageInfo, f32>); 4] = [
        (DamageInfo::STATUS_1_TYPE, DamageInfo::STATUS_1_STRENGTH),
        (DamageInfo::STATUS_2_TYPE, DamageInfo::STATUS_2_STRENGTH),
        (DamageInfo::STATUS_3_TYPE, DamageInfo::STATUS_3_STRENGTH),
        (DamageInfo::STATUS_4_TYPE, DamageInfo::STATUS_4_STRENGTH),
    ];
    // HellForge warns of an empty slot before a used one. So the empty ones are cleared from the last, and then the used
    // ones are set from the first.
    let slots = || STATUS.into_iter().zip(status);
    if base.is_none() {
        for ((status, strength), _) in slots().rev().filter(|(_, effect)| effect.is_none()) {
            hf.set(id, status, 0)?;
            hf.set(id, strength, 0.0)?;
        }
    }
    for ((status, strength), effect) in slots() {
        if let Some((effect, by)) = effect {
            hf.set(id, status, effect.0)?;
            hf.set(id, strength, by)?;
        }
    }
    Ok(id)
}

pub(super) fn projectile(hf: &Mod<Init>, projectile: &(impl Projectile + ?Sized)) -> Result<ProjectileId, Error> {
    let name = name_or(projectile.name(), projectile.type_name());
    valid(name, check_projectile_title(projectile.title()))?;
    let name = c_name(hf, name, NAME)?;
    let title = projectile.title().map(c_text);
    let explodes = projectile.impact().is_some() || projectile.expiry().is_some();
    let needs = needs(3, &[(projectile.has_fields(), 6), (explodes, 17)]);
    // Before anything that it uses is added, here and below.
    hf.require("add_projectile", needs, api_fn!(hf, add_projectile))?;
    let id = ProjectileId(call!(
        hf,
        add_projectile,
        needs,
        HfProjectile {
            base: projectile.base().0,
            name: name.as_ptr(),
            damage: used(hf, projectile.damage())?,
            visual_from: projectile.looks_like().map_or(0, |id| id.0),
            spawn_effect: projectile.spawn_effect().map_or(0, Resource::hash),
            flight_effect: projectile.flight_effect().map_or(0, Resource::hash),
            impact_explosion: used(hf, projectile.impact())?,
            expiry_explosion: used(hf, projectile.expiry())?,
            title: pointer(&title),
        }
    )?);
    projectile.fields(id)(hf)?;
    Ok(id)
}

pub(super) fn explosion(hf: &Mod<Init>, explosion: &(impl Explosion + ?Sized)) -> Result<ExplosionId, Error> {
    let name = name_or(explosion.name(), explosion.type_name());
    let c_name = c_name(hf, name, NAME)?;
    for radius in [explosion.inner_radius(), explosion.outer_radius(), explosion.shockwave_radius()] {
        valid(name, check_size(radius))?;
    }
    hf.require("add_explosion", 17, api_fn!(hf, add_explosion))?;
    let id = ExplosionId(call!(
        hf,
        add_explosion,
        17,
        HfExplosion {
            base: explosion.base().0,
            name: c_name.as_ptr(),
            damage: used(hf, explosion.damage())?,
            inner_radius: explosion.inner_radius().unwrap_or(0.0),
            outer_radius: explosion.outer_radius().unwrap_or(0.0),
            shockwave_radius: explosion.shockwave_radius().unwrap_or(0.0),
            arc: used(hf, explosion.arc())?,
        }
    )?);
    set_when_ready(hf, explosion, id)?;
    Ok(id)
}

pub(super) fn beam(hf: &Mod<Init>, beam: &(impl Beam + ?Sized)) -> Result<BeamId, Error> {
    let name = name_or(beam.name(), beam.type_name());
    let c_name = c_name(hf, name, NAME)?;
    for size in [beam.radius(), beam.length()] {
        valid(name, check_size(size))?;
    }
    hf.require("add_beam", 17, api_fn!(hf, add_beam))?;
    let id = call!(
        hf,
        add_beam,
        17,
        HfBeam {
            base: beam.base().0,
            name: c_name.as_ptr(),
            damage: used(hf, beam.damage())?,
            radius: beam.radius().unwrap_or(0.0),
            length: beam.length().unwrap_or(0.0),
        }
    )?;
    Ok(BeamId(id))
}

pub(super) fn arc(hf: &Mod<Init>, arc: &(impl Arc + ?Sized)) -> Result<ArcId, Error> {
    let name = c_name(hf, name_or(arc.name(), arc.type_name()), NAME)?;
    hf.require("add_arc", 17, api_fn!(hf, add_arc))?;
    let id = ArcId(call!(
        hf,
        add_arc,
        17,
        HfArc { base: arc.base().0, name: name.as_ptr(), damage: used(hf, arc.damage())? }
    )?);
    set_when_ready(hf, arc, id)?;
    Ok(id)
}

pub(super) fn weapon(hf: &Mod<Init>, weapon: &(impl Weapon + ?Sized)) -> Result<WeaponId, Error> {
    let unit = weapon.unit();
    let text = [weapon.name(), weapon.designation(), weapon.description()];
    valid(unit.name(), check_text(text[0], text[1], text[2]))?;
    check_kind(weapon).or_else(|reason| valid(unit.name(), Err(reason)))?;
    let edits = !matches!(weapon.kind(), WeaponView::Any)
        || weapon.handling().is_some()
        || weapon.equipment().is_some()
        || weapon.wielding().is_some()
        || weapon.attaching().is_some()
        || weapon.customization().is_some()
        || Weapon::fields(weapon).is_some();
    let own_records = weapon.own_records().unwrap_or(false);
    #[cfg(feature = "nightly")]
    let ammunition = weapon.ammunition();
    #[cfg(not(feature = "nightly"))]
    let ammunition = None::<Use<AttachmentId>>;
    let needs = needs(
        2,
        &[
            (weapon.projectile().is_some() || weapon.sounds().is_some(), 3),
            (edits, 6),
            (own_records, 16),
            (weapon.beam().is_some() || weapon.arc().is_some(), 17),
            (weapon.spray_damage().is_some(), 20),
            (ammunition.is_some(), 23),
        ],
    );
    hf.require("add_weapon", needs, api_fn!(hf, add_weapon))?;

    let c_unit = c_text(unit.name());
    let [name, designation, description] = text.map(|text| text.map(c_text));
    let item = call!(
        hf,
        add_weapon,
        needs,
        HfWeapon {
            base: weapon.base().0,
            unit: c_unit.as_ptr(),
            designation: pointer(&designation),
            name: pointer(&name),
            description: pointer(&description),
            // `Mod::set` in init gives it a record of its own in the field's component.
            own_components: ptr::null(),
            projectile: used(hf, weapon.projectile())?,
            sound_from: weapon.sounds().map_or(0, |id| id.0),
            own_all: own_records.into(),
            beam: used(hf, weapon.beam())?,
            arc: used(hf, weapon.arc())?,
            spray_damage: used(hf, weapon.spray_damage())?,
            // It is for this weapon, so it can only be added after.
            ammunition: ammunition.map_or(Ok(0), |ammunition| ammunition.id_ahead(hf).map(|id| id.0))?,
        }
    )?;
    let id = WeaponId { item: ItemId(item), entity: ResourceId::new(unit.hash()) };
    set_weapon(hf, id.entity, weapon)?;
    weapon.tune(hf, id.entity)?;
    if let Some(ammunition) = ammunition {
        // The ammunition is for the weapon, and asks for it.
        let kept = weapon.definition().map(|definition| {
            super::keep(hf, definition, id);
            super::key(hf, definition, std::any::TypeId::of::<WeaponId>())
        });
        // Adding the weapon again must not pass for one that has its ammunition, when that was refused.
        match (ammunition.add_after(hf), kept) {
            (Ok(Some(awaited)), Some(kept)) => super::wait(awaited, kept),
            (Ok(_), _) => {}
            (Err(error), kept) => {
                kept.into_iter().for_each(super::forget);
                return Err(error);
            }
        }
    }
    Ok(id)
}

/// What a definition has checked when it was built.
fn check_kind(weapon: &(impl Weapon + ?Sized)) -> Result<(), InvalidReason> {
    let set = [
        weapon.projectile().is_some(),
        weapon.beam().is_some(),
        weapon.arc().is_some(),
        weapon.spray_damage().is_some(),
    ];
    match weapon.kind() {
        WeaponView::Any => Ok(()),
        WeaponView::Gun(gun) => check_weapon(Fires::Projectile, set)
            .and_then(|()| check_gun(set[0], gun.fire_rate().is_some(), gun.gun()))
            .and_then(|()| check_capacity(gun.magazine().is_some(), gun.magazine_fields()))
            .and_then(|()| check_spread(gun.spread().is_some(), weapon.handling()))
            .and_then(|()| check_recoil(gun.recoil().is_some(), weapon.handling())),
        WeaponView::Beam(_) => check_weapon(Fires::Beam, set),
        WeaponView::Arc(_) => check_weapon(Fires::Arc, set),
        WeaponView::Spray(spray) => check_weapon(Fires::Spray, set)
            .and_then(|()| check_capacity(spray.magazine().is_some(), spray.magazine_fields()))
            .and_then(|()| check_spray(set[3], spray.spray())),
        WeaponView::Throwable(throwable) => check_weapon(Fires::Nothing, set).and_then(|()| {
            check_count(throwable.starting().is_some(), throwable.capacity().is_some(), throwable.throwing())
        }),
        WeaponView::Melee(_) => check_weapon(Fires::Nothing, set),
    }
}

/// Sets one field, if there is a value for it.
fn set<R: Record<Id = ResourceId>, T: Value>(
    hf: &Mod<Init>,
    id: ResourceId,
    field: Field<R, T>,
    value: Option<T>,
) -> Result<(), Error> {
    value.map_or(Ok(()), |value| hf.set(id, field, value))
}

/// Sets the fields of a component, if there are any.
fn set_group(hf: &Mod<Init>, id: ResourceId, group: Option<impl Settings<ResourceId>>) -> Result<(), Error> {
    group.map_or(Ok(()), |group| hf.set_all(id, &group))
}

/// Everything about a weapon that `add_weapon` does not take.
fn set_weapon(hf: &Mod<Init>, id: ResourceId, weapon: &(impl Weapon + ?Sized)) -> Result<(), Error> {
    set_group(hf, id, weapon.handling())?;
    set_group(hf, id, weapon.equipment())?;
    set_group(hf, id, weapon.wielding())?;
    set_group(hf, id, weapon.attaching())?;
    set_group(hf, id, weapon.customization())?;
    match weapon.kind() {
        WeaponView::Any => {}
        WeaponView::Gun(gun) => {
            set(hf, id, ProjectileWeapon::FIRE_RATE.at(DEFAULT_RATE), gun.fire_rate())?;
            set(hf, id, WeaponMagazine::CAPACITY, gun.magazine())?;
            set(hf, id, WeaponData::HORIZONTAL_SPREAD, gun.spread())?;
            set(hf, id, WeaponData::VERTICAL_SPREAD, gun.spread())?;
            set_recoil(hf, id, gun.recoil())?;
            set_group(hf, id, gun.gun())?;
            set_group(hf, id, gun.magazine_fields())?;
            set_group(hf, id, gun.rounds())?;
            set_group(hf, id, gun.reload())?;
            set_group(hf, id, gun.wind_up())?;
            set_group(hf, id, gun.heat())?;
            set_group(hf, id, gun.charge())?;
        }
        WeaponView::Beam(beam) => {
            set_group(hf, id, beam.firing())?;
            set_group(hf, id, beam.heat())?;
            set_group(hf, id, beam.reload())?;
            set_group(hf, id, beam.magazine_fields())?;
            set_group(hf, id, beam.charge())?;
        }
        WeaponView::Arc(arc) => {
            set(hf, id, fields::ArcWeapon::FIRE_RATE, arc.fire_rate())?;
            set_group(hf, id, arc.charge())?;
        }
        WeaponView::Spray(spray) => {
            set(hf, id, WeaponMagazine::CAPACITY, spray.magazine())?;
            set_group(hf, id, spray.spray())?;
            set_group(hf, id, spray.magazine_fields())?;
            set_group(hf, id, spray.reload())?;
        }
        WeaponView::Throwable(throwable) => {
            set(hf, id, fields::Throwable::STARTING_COUNT, throwable.starting())?;
            set(hf, id, fields::Throwable::MAX_COUNT, throwable.capacity())?;
            set_group(hf, id, throwable.throwing())?;
        }
        WeaponView::Melee(melee) => set(hf, id, fields::MeleeWeapon::STAMINA_COST, melee.stamina_cost())?,
    }
    for fields in Weapon::fields(weapon).unwrap_or_default() {
        hf.set_all(id, *fields)?;
    }
    Ok(())
}

/// The mount slot of a Pelican's chin.
const PELICAN_TURRET: u32 = 0;

/// How many seconds the turret of a Pelican fires at a time in the game.
const VANILLA_BURST: f32 = 0.5;

/// The behaviour of HellForge's that flies the Pelican, if it does not fly as the game's.
fn flight(pelican: &dyn Pelican) -> Option<sys::HfBehaviour> {
    let hold_seconds = pelican.hold()?.as_secs_f32();
    let Orbit { radius, height } = pelican.orbit().unwrap_or(Orbit { radius: 0.0, height: 0.0 });
    Some(sys::HfBehaviour {
        size: size_of::<sys::HfBehaviour>() as u32,
        base: sys::HF_BEHAVIOUR_PELICAN_TRANSPORT,
        hold_seconds,
        orbit_radius: radius,
        orbit_height: height,
        face_target: pelican.face_target().unwrap_or(false).into(),
        burst_seconds: 0.0,
        reserve_rounds: 0,
        aim_height: 0.0,
    })
}

/// The same for a Pelican's turret.
fn fire(turret: &dyn PelicanTurret) -> Option<sys::HfBehaviour> {
    let (burst, reserve_rounds, aim_height) = (turret.burst(), turret.reserve_rounds(), turret.aim_height());
    if burst.is_none() && reserve_rounds.is_none() && aim_height.is_none() {
        return None;
    }
    Some(sys::HfBehaviour {
        size: size_of::<sys::HfBehaviour>() as u32,
        base: sys::HF_BEHAVIOUR_PELICAN_TURRET,
        hold_seconds: 0.0,
        orbit_radius: 0.0,
        orbit_height: 0.0,
        face_target: 0,
        // 0 is without a pause here, and not the base's.
        burst_seconds: match burst {
            None => VANILLA_BURST,
            Some(Burst::For(time)) => time.as_secs_f32(),
            Some(Burst::WhileTargeting) => 0.0,
        },
        reserve_rounds: reserve_rounds.unwrap_or(0),
        aim_height: aim_height.unwrap_or(0.0),
    })
}

/// A mod's behaviours, by their values. HellForge has places for 8 across all mods.
static BEHAVIOURS: Mutex<Vec<(usize, [u32; 8], u32)>> = Mutex::new(Vec::new());

/// Adds a behaviour, or finds the mod's own that is the same.
fn behaviour(hf: &Mod<Init>, behaviour: &sys::HfBehaviour) -> Result<u32, Error> {
    let mut behaviours = BEHAVIOURS.lock().unwrap_or_else(PoisonError::into_inner);
    let this = hf.raw().as_ptr().addr();
    let values = [
        behaviour.base,
        behaviour.hold_seconds.to_bits(),
        behaviour.orbit_radius.to_bits(),
        behaviour.orbit_height.to_bits(),
        behaviour.face_target,
        behaviour.burst_seconds.to_bits(),
        behaviour.reserve_rounds,
        behaviour.aim_height.to_bits(),
    ];
    if let Some((_, _, id)) = behaviours.iter().find(|(of, has, _)| (*of, has) == (this, &values)) {
        return Ok(*id);
    }
    let add = hf.require("add_behaviour", 4, api_fn!(hf, add_behaviour))?;
    // SAFETY: the loader's function, with this mod, in init. It copies the struct.
    let id = unsafe { add(hf.raw().as_ptr(), behaviour) };
    if id == 0 {
        return Err(Error::refused(hf, "add_behaviour"));
    }
    behaviours.push((this, values, id));
    Ok(id)
}

/// The rate of fire that a gun spawns with, of the three it has.
const DEFAULT_RATE: usize = 1;

pub(super) fn entity(hf: &Mod<Init>, entity: &(impl Entity + ?Sized)) -> Result<ResourceId, Error> {
    let name = name_or(entity.name(), entity.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    let text = [entity.title(), entity.designation(), entity.description()];
    valid(name, check_title(text[0]))?;
    valid(name, check_model(entity.unit().is_some(), entity.model_from().is_some()))?;
    valid(name, check_mounts(entity.mounts()))?;
    valid(name, check_parts(entity.parts(), entity.base().is_some()))?;
    let kind = entity.kind();
    check_entity(entity, kind).or_else(|reason| valid(name, Err(reason)))?;
    let (projectile, turret, behaves) = match kind {
        EntityView::Any | EntityView::Silo(_) | EntityView::SiloMissile(_) | EntityView::SiloRemote(_) => {
            (None, None, None)
        }
        EntityView::Sentry(sentry) => (sentry.projectile(), None, None),
        EntityView::Pelican(pelican) => (None, pelican.turret(), flight(pelican)),
        EntityView::PelicanTurret(turret) => (turret.projectile(), None, fire(turret)),
    };

    let edits = !matches!(kind, EntityView::Any)
        || entity.mounts().is_some()
        || entity.add_tags().is_some()
        || entity.remove_tags().is_some()
        || Entity::fields(entity).is_some();
    let own_records = entity.own_records().unwrap_or(false);
    let needs =
        needs(4, &[(edits, 6), (own_records || text.iter().any(Option::is_some), 7), (entity.parts().is_some(), 17)]);
    hf.require("add_entity", needs, api_fn!(hf, add_entity))?;

    // Before the entity itself, which HellForge would keep if one of these is refused.
    let mut mounts = Vec::new();
    for mount in entity.mounts().unwrap_or_default() {
        mounts.push((mount.slot, mount.entity.id(hf)?));
    }
    if let Some(turret) = turret {
        mounts.push((PELICAN_TURRET, turret.id(hf)?.into()));
    }
    let mut parts = Vec::new();
    for part in entity.parts().unwrap_or_default() {
        let component = match part.component {
            Component::Named(name) => name.to_owned(),
            Component::Numbered(number) => c_text(&format!("#{number}")),
        };
        parts.push((component, part.from.map_or(Ok(0), |from| from.id(hf).map(u64::from))?));
    }
    let mut c_parts: Vec<_> = parts
        .iter()
        .map(|(component, from)| sys::HfEntityPart { component: component.as_ptr(), from: *from })
        .collect();
    c_parts.push(sys::HfEntityPart { component: ptr::null(), from: 0 });
    let projectile = projectile.map(|projectile| projectile.id(hf)).transpose()?;
    let behaviour = behaves.map_or(Ok(0), |behaves| behaviour(hf, &behaves))?;

    // At most two others that its fields name.
    let parts = match kind {
        EntityView::Silo(silo) => [part(hf, silo.missile())?, part(hf, silo.remote())?],
        EntityView::SiloMissile(missile) => [part(hf, missile.explosion())?, part(hf, missile.impact())?],
        EntityView::SiloRemote(remote) => [part(hf, remote.countdown())?, None],
        _ => [None, None],
    };

    let [title, designation, description] = text.map(|text| text.map(c_text));
    let unit = entity.unit().map(|unit| c_text(unit.name()));
    let id = ResourceId::new(call!(
        hf,
        add_entity,
        needs,
        HfEntity {
            base: entity.base().map_or(0, ResourceId::get),
            name: c_name.as_ptr(),
            unit: pointer(&unit),
            // `Mod::set` in init gives it a record of its own in the field's component.
            own_components: ptr::null(),
            behaviour: behaviour,
            model_from: entity.model_from().map_or(0, ResourceId::get),
            own_all: own_records.into(),
            title: pointer(&title),
            designation: pointer(&designation),
            description: pointer(&description),
            parts: if parts.is_empty() { ptr::null() } else { c_parts.as_ptr() },
        }
    )?);

    for (slot, carried) in mounts {
        let mount = hf.require("mount", 6, api_fn!(hf, mount))?;
        // SAFETY: the loader's function, with this mod.
        if unsafe { mount(hf.raw().as_ptr(), id.get(), slot, carried.get()) } != 0 {
            return Err(Error::refused(hf, "mount"));
        }
    }
    for (tags, present) in [(entity.remove_tags(), false), (entity.add_tags(), true)] {
        for tag in tags.unwrap_or_default() {
            let set_tag = hf.require("set_tag", 6, api_fn!(hf, set_tag))?;
            // SAFETY: as above.
            if unsafe { set_tag(hf.raw().as_ptr(), id.get(), tag.0, present.into()) } != 0 {
                return Err(Error::refused(hf, "set_tag"));
            }
        }
    }
    if let Some(projectile) = projectile {
        set_projectile(hf, id, projectile)?;
    }
    match kind {
        EntityView::Any | EntityView::Pelican(_) => {}
        EntityView::Sentry(sentry) => set_sentry(hf, id, sentry)?,
        EntityView::PelicanTurret(turret) => set_turret(hf, id, turret)?,
        EntityView::Silo(silo) => {
            set(hf, id, fields::HellpodRack::SLOT0_ITEM, parts[0])?;
            set(hf, id, fields::HellpodRack::SLOT1_ITEM, parts[1])?;
            set_group(hf, id, silo.rack())?;
        }
        EntityView::SiloMissile(missile) => {
            let [explosion, impact] = parts.map(|part| part.map(row));
            set(hf, id, fields::Explosive::EXPLOSION, explosion)?;
            set(hf, id, fields::Explosive::IMPACT_EXPLOSION, impact)?;
            set_group(hf, id, missile.explosive())?;
        }
        EntityView::SiloRemote(_) => {
            // The remote starts it in both of its fire modes, as in HellForge's own example.
            let countdown = parts[0].map(row);
            set(hf, id, fields::AbilityWeapon::MODE0_ABILITY, countdown)?;
            set(hf, id, fields::AbilityWeapon::MODE1_ABILITY, countdown)?;
        }
    }
    for fields in Entity::fields(entity).unwrap_or_default() {
        hf.set_all(id, *fields)?;
    }
    entity.tune(hf, id)?;
    Ok(id)
}

/// What a definition has checked when it was built.
fn check_entity(entity: &(impl Entity + ?Sized), kind: EntityView) -> Result<(), InvalidReason> {
    match kind {
        EntityView::Any | EntityView::SiloRemote(_) => Ok(()),
        EntityView::Silo(silo) => check_slots(silo.missile().is_some(), silo.remote().is_some(), silo.rack()),
        EntityView::SiloMissile(missile) => {
            check_blast(missile.explosion().is_some(), missile.impact().is_some(), missile.explosive())
        }
        EntityView::Sentry(sentry) => {
            let projectile = sentry.projectile().is_some();
            check_gun(projectile, sentry.fire_rate().is_some(), sentry.gun())?;
            check_magazine(projectile, sentry.magazine(), sentry.magazine_fields())?;
            check_spread(sentry.spread().is_some(), sentry.handling())?;
            check_health(sentry.health().is_some(), sentry.health_fields())
        }
        EntityView::Pelican(pelican) => {
            check_flight(pelican.hold(), pelican.orbit(), pelican.face_target())?;
            check_turret(pelican.turret().is_some(), entity.mounts())
        }
        EntityView::PelicanTurret(turret) => {
            let projectile = turret.projectile().is_some();
            check_gun(projectile, turret.fire_rate().is_some(), turret.gun())?;
            check_magazine(projectile, turret.magazine(), turret.magazine_fields())?;
            check_spread(turret.spread().is_some(), turret.handling())?;
            check_recoil(turret.recoil().is_some(), turret.handling())?;
            check_burst(turret.burst(), turret.reserve_rounds(), turret.aim_height())
        }
    }
}

/// The gun has the projectile, and so has each round of the magazine.
pub(super) fn set_projectile(hf: &Mod<Init>, entity: ResourceId, projectile: ProjectileId) -> Result<(), Error> {
    let ProjectileId(projectile) = projectile;
    hf.set(entity, ProjectileWeapon::PROJECTILE, projectile)?;
    let rounds = settings::WeaponMagazine::BASE;
    let pattern = rounds.pattern.map(|_| Some(projectile));
    hf.set_all(entity, &settings::WeaponMagazine { first_projectile: Some(projectile), pattern, ..rounds })
}

fn set_turret(hf: &Mod<Init>, id: ResourceId, turret: &dyn PelicanTurret) -> Result<(), Error> {
    set(hf, id, ProjectileWeapon::FIRE_RATE.at(DEFAULT_RATE), turret.fire_rate())?;
    set(hf, id, WeaponMagazine::CAPACITY, turret.magazine())?;
    set(hf, id, WeaponData::HORIZONTAL_SPREAD, turret.spread())?;
    set(hf, id, WeaponData::VERTICAL_SPREAD, turret.spread())?;
    set_recoil(hf, id, turret.recoil())?;
    set_group(hf, id, turret.gun())?;
    set_group(hf, id, turret.magazine_fields())?;
    set_group(hf, id, turret.handling())
}

/// The four fields that HellForge's own `HF_SET_GROUP(WeaponData, recoil, ...)` sets.
fn set_recoil(hf: &Mod<Init>, id: ResourceId, recoil: Option<f32>) -> Result<(), Error> {
    set(hf, id, WeaponData::RECOIL_DRIFT_HORIZONTAL, recoil)?;
    set(hf, id, WeaponData::RECOIL_DRIFT_VERTICAL, recoil)?;
    set(hf, id, WeaponData::RECOIL_CLIMB_HORIZONTAL, recoil)?;
    set(hf, id, WeaponData::RECOIL_CLIMB_VERTICAL, recoil)
}

fn set_sentry(hf: &Mod<Init>, id: ResourceId, sentry: &dyn Sentry) -> Result<(), Error> {
    set(hf, id, ProjectileWeapon::FIRE_RATE.at(DEFAULT_RATE), sentry.fire_rate())?;
    set(hf, id, WeaponMagazine::CAPACITY, sentry.magazine())?;
    set(hf, id, WeaponData::HORIZONTAL_SPREAD, sentry.spread())?;
    set(hf, id, WeaponData::VERTICAL_SPREAD, sentry.spread())?;
    set(hf, id, Health::HEALTH, sentry.health())?;
    set_group(hf, id, sentry.gun())?;
    set_group(hf, id, sentry.magazine_fields())?;
    set_group(hf, id, sentry.handling())?;
    set_group(hf, id, sentry.health_fields())?;
    set_group(hf, id, sentry.turret())
}

pub(super) fn countdown(hf: &Mod<Init>, countdown: &(impl Countdown + ?Sized)) -> Result<CountdownId, Error> {
    valid(name_or(None, countdown.type_name()), check_hold(countdown.hold()))?;
    let sounds = [countdown.start_sound(), countdown.second_sound(), countdown.end_sound()];
    let flags = sys::HF_ABILITY_HOLDS_LINKED_LAUNCH;
    held(hf, 0, countdown.hold(), sounds, countdown.sound_package(), flags).map(CountdownId)
}

pub(super) fn ability(hf: &Mod<Init>, ability: &(impl Ability + ?Sized)) -> Result<AbilityId, Error> {
    let name = name_or(None, ability.type_name());
    valid(name, check_ability(ability.base()))?;
    valid(name, check_hold(ability.hold()))?;
    let sounds = [ability.start_sound(), ability.second_sound(), ability.end_sound()];
    held(hf, ability.base().0, ability.hold(), sounds, ability.sound_package(), 0).map(AbilityId)
}

/// HellForge adds both in the same way. The first HellForge for players already had the flag, which came after SDK 7.
fn held(
    hf: &Mod<Init>,
    base: u32,
    hold: Duration,
    sounds: [Option<SoundId>; 3],
    package: Option<Package>,
    flags: u32,
) -> Result<u32, Error> {
    let [start, second, end] = sounds.map(|sound| sound.map_or(0, |sound| sound.0));
    call!(
        hf,
        add_ability,
        7,
        HfAbility {
            base: base,
            hold_seconds: hold.as_secs_f32(),
            start_event: start,
            second_event: second,
            final_event: end,
            // Here 0 is none, and not the base's.
            package: match package {
                Some(Package::Id(id)) => id.0,
                Some(Package::None) | None => 0,
            },
            flags: flags,
        }
    )
}

pub(super) fn heading(hf: &Mod<Init>, heading: &(impl Heading + ?Sized)) -> Result<HeadingId, Error> {
    let name = c_name(hf, heading.name(), UNIT_NAME)?;
    valid(heading.name(), check_title(Some(heading.title())))?;
    let title = c_text(heading.title());
    let id = call!(
        hf,
        add_stratagem_category,
        8,
        HfStratagemCategory { name: name.as_ptr(), title: title.as_ptr(), sort_order: heading.order().unwrap_or(0) }
    )?;
    Ok(HeadingId(id))
}

pub(super) fn stratagem(hf: &Mod<Init>, stratagem: &(impl Stratagem + ?Sized)) -> Result<StratagemId, Error> {
    let name = stratagem.name();
    let c_name = c_name(hf, name, UNIT_NAME)?;
    valid(name, check_title(stratagem.title()))?;
    valid(name, check_code(stratagem.code()))?;
    valid(name, check_cooldown(stratagem.cooldown()))?;
    valid(name, check_editor(stratagem.editor_entities()))?;
    if !matches!(stratagem.kind(), StratagemView::Any) {
        valid(name, check_payload(stratagem.payload().is_some()))?;
    }
    let needs = needs(
        4,
        &[
            (stratagem.editor_page().is_some() || stratagem.editor_entities().is_some(), 7),
            (stratagem.heading().is_some() || stratagem.order().is_some(), 8),
            (stratagem.loads_packages().is_some(), 6),
        ],
    );
    hf.require("add_stratagem", needs, api_fn!(hf, add_stratagem))?;

    let (payload, traits) = match stratagem.kind() {
        StratagemView::Any => (stratagem.payload(), stratagem.traits()),
        StratagemView::Sentry(sentry) => {
            let traits = stratagem.traits().unwrap_or(Traits::HELLPOD.and(Traits::SENTRY));
            let sentry: ResourceId = sentry.sentry().id(hf)?.into();
            (Some(Payload::hellpod(sentry.into())), Some(traits))
        }
        StratagemView::Silo(call) => {
            let silo: ResourceId = call.silo().id(hf)?.into();
            (Some(Payload::silo(silo.into())), stratagem.traits())
        }
        StratagemView::Pelican(call) => {
            let pelican: ResourceId = call.pelican().id(hf)?.into();
            let payload = match call.cargo() {
                Some(cargo) => Payload::pelican_with(pelican.into(), cargo),
                None => Payload::pelican(pelican.into()),
            };
            (Some(payload), stratagem.traits())
        }
    };
    let payload = match payload {
        Some(payload) => payload.ids(hf)?,
        None => Vec::new(),
    };
    let mut editor_entities = Vec::new();
    for EditorEntity { entity, like } in stratagem.editor_entities().unwrap_or_default() {
        editor_entities.push(sys::HfEditorEntity { entity: entity.id(hf)?.get(), like: like.get() });
    }
    if !editor_entities.is_empty() {
        editor_entities.push(sys::HfEditorEntity { entity: 0, like: 0 });
    }
    let start = |ids: &[u64]| if ids.is_empty() { ptr::null() } else { ids.as_ptr() };
    let code = stratagem.code().map(|code| code.iter().copied().map(Direction::letter).collect::<String>());
    let c_code = code.as_deref().map(c_text);
    let [title, description, icon] =
        [stratagem.title(), stratagem.description(), stratagem.icon().map(Resource::name)].map(|text| text.map(c_text));
    let id = StratagemId(call!(
        hf,
        add_stratagem,
        needs,
        HfStratagem {
            base: stratagem.base().0,
            name: c_name.as_ptr(),
            title: pointer(&title),
            description: pointer(&description),
            code: pointer(&c_code),
            icon: pointer(&icon),
            cooldown: stratagem.cooldown().unwrap_or_default().as_secs_f32(),
            uses: stratagem.uses().map_or(0, Uses::to_raw),
            payload: start(&payload),
            payload_count: payload.len() as u32,
            package: stratagem.package().map_or(0, Package::to_raw),
            loads_item: stratagem.loads_item().map_or(0, |item| item.0),
            category: stratagem.category().map_or(0, |category| category as u32),
            beam: stratagem.beacon().map_or(0, |beacon| beacon as u32),
            flags: traits.map_or(0, Traits::to_raw),
            editor_like: stratagem.editor_page().map_or(0, |page| page.0),
            editor_entities: if editor_entities.is_empty() { ptr::null() } else { editor_entities.as_ptr() },
            selection_category: used(hf, stratagem.heading())?,
            selection_order: stratagem.order().unwrap_or(0),
        }
    )?);
    if let Some(code) = code {
        warn_of_clash(hf, name, code);
    }
    if let Some(packages) = stratagem.loads_packages() {
        let (name, packages) = (name.to_owned(), packages.to_vec());
        hf.on_entities_ready(move |hf| {
            for &package in &packages {
                if let Err(error) = hf.load_package(package) {
                    hf.log(format_args!("the stratagem {name:?} may miss package {package}: {error}"));
                }
            }
        })?;
    }
    Ok(id)
}

/// Players enter a code one direction at a time, so one that starts with another is never reached. HellForge does not check.
fn warn_of_clash(hf: &Mod<Init>, name: &str, code: String) {
    /// The mod, and a stratagem's name and code.
    static CODES: Mutex<Vec<(usize, String, String)>> = Mutex::new(Vec::new());
    let mut codes = CODES.lock().unwrap_or_else(PoisonError::into_inner);
    let this = hf.raw().as_ptr().addr();
    for (_, other, theirs) in codes.iter().filter(|(of, ..)| *of == this) {
        if code.starts_with(theirs.as_str()) || theirs.starts_with(&code) {
            hf.log(format_args!("the stratagems {other:?} and {name:?} have codes that clash: {theirs} and {code}"));
        }
    }
    codes.push((this, name.to_owned(), code));
}
