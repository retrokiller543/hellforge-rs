//! Gives content to HellForge, and checks first what it would refuse or change without a word.

use std::ffi::{CStr, CString};
use std::ptr;

use hellforge_sys as sys;

use super::resource::{UNIT_NAME, check_name};
use super::{Arc, Beam, Damage, Explosion, Projectile, Resource, Use, Weapon, WeaponId};
use crate::fields::{DamageInfo, Field};
use crate::id::*;
use crate::module::api_fn;
use crate::{Context, Error, Init, Mod, vanilla};

/// HellForge's buffer for the name of content other than weapons.
pub(super) const NAME: usize = 128;

/// Writes settings to a new row.
pub(super) type SetFields<C> = Box<dyn Fn(&Mod<C>) -> Result<(), Error> + Send + Sync>;

/// The settings that `add_...` does not take, which are written to the new row.
pub(super) trait Fields<Id> {
    fn has_fields(&self) -> bool;
    fn fields<C: Context>(&self, id: Id) -> SetFields<C>;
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

/// The name of content other than a weapon: its own, or the last part of its type's path.
fn name_or<'a>(name: Option<&'a str>, type_name: &'a str) -> &'a str {
    name.unwrap_or_else(|| {
        let path = type_name.split_once('<').map_or(type_name, |(path, _)| path);
        path.rsplit("::").next().unwrap_or(path)
    })
}

/// The name as HellForge takes it. It puts the mod's id before a short one, and cuts the whole to its buffer.
fn c_name(hf: &Mod<Init>, name: &str) -> Result<CString, Error> {
    let prefix = if name.contains(['/', ':']) { 0 } else { hf.id().len() + 1 };
    valid(name, check_name(name, NAME.saturating_sub(prefix)))?;
    Ok(c_text(name))
}

/// C text ends at the first NUL.
fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "\u{FFFD}")).expect("the NULs are replaced")
}

fn valid(content: &str, check: Result<(), &'static str>) -> Result<(), Error> {
    check.map_err(|reason| Error::Invalid { content: content.to_owned(), reason })
}

pub(super) const fn check_name_of(name: Option<&str>, buffer: usize) -> Result<(), &'static str> {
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
) -> Result<(), &'static str> {
    if name.is_none() && (designation.is_some() || description.is_some()) {
        return Err("HellForge takes a designation or description only with a name");
    }
    check_name_of(name, UNIT_NAME)
}

/// A size in metres: HellForge takes 0 for the base's.
pub(super) const fn check_size(size: Option<f32>) -> Result<(), &'static str> {
    match size {
        Some(size) if !(size > 0.0 && size.is_finite()) => Err("a size is above 0: leave it out to keep the base's"),
        _ => Ok(()),
    }
}

/// Where a damage type's numbers come from.
pub(super) const fn check_scale(base: bool, scale: Option<f32>, damage: bool) -> Result<(), &'static str> {
    match scale {
        _ if !base && !damage => Err("a damage type needs a base or its standard damage"),
        Some(_) if !base => Err("the scale multiplies a base's damage, and there is no base"),
        Some(scale) if !(scale > 0.0 && scale <= 1000.0) => Err("the scale is above 0 and at most 1000"),
        _ => Ok(()),
    }
}

/// Whether the game sees every status effect. A base can have some in the slots that are not set.
pub(super) const fn check_status(base: bool, [first, second, third, fourth]: [bool; 4]) -> Result<(), &'static str> {
    if !base && (second && !first || third && !second || fourth && !third) {
        return Err("the game stops at the first empty status effect: fill them from the first");
    }
    Ok(())
}

/// The id of what a setting uses, which is added first if it is the mod's own. 0 is the base's.
fn used<Id: Copy + Into<u64>>(hf: &Mod<Init>, content: Option<Use<Id>>) -> Result<u32, Error> {
    let id: u64 = match content {
        Some(content) => content.id(hf)?.into(),
        None => return Ok(0),
    };
    Ok(u32::try_from(id).expect("the ids of content are 32 bits"))
}

/// The first SDK that has all the settings in use. An older HellForge ignores what it does not know, without a word.
fn needs(first: u32, settings: &[(bool, u32)]) -> u32 {
    settings.iter().filter(|(used, _)| *used).fold(first, |needs, (_, sdk)| needs.max(*sdk))
}

pub(super) fn damage(hf: &Mod<Init>, damage: &(impl Damage + ?Sized)) -> Result<DamageId, Error> {
    let name = name_or(damage.name(), damage.type_name());
    let c_name = c_name(hf, name)?;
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
    let name = c_name(hf, name_or(projectile.name(), projectile.type_name()))?;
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
        }
    )?);
    projectile.fields(id)(hf)?;
    Ok(id)
}

pub(super) fn explosion(hf: &Mod<Init>, explosion: &(impl Explosion + ?Sized)) -> Result<ExplosionId, Error> {
    let name = name_or(explosion.name(), explosion.type_name());
    let c_name = c_name(hf, name)?;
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
    let c_name = c_name(hf, name)?;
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
    let name = c_name(hf, name_or(arc.name(), arc.type_name()))?;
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
    let own_records = weapon.own_records().unwrap_or(false);
    let needs = needs(
        2,
        &[
            (weapon.projectile().is_some() || weapon.sounds().is_some(), 3),
            (own_records, 16),
            (weapon.beam().is_some() || weapon.arc().is_some(), 17),
            (weapon.spray_damage().is_some(), 20),
        ],
    );
    hf.require("add_weapon", needs, api_fn!(hf, add_weapon))?;

    let c_unit = c_text(unit.name());
    let [name, designation, description] = text.map(|text| text.map(c_text));
    let pointer = |text: &Option<CString>| text.as_deref().map_or(ptr::null(), CStr::as_ptr);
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
        }
    )?;
    let id = WeaponId { item: ItemId(item), entity: ResourceId(unit.hash()) };
    weapon.tune(hf, id.entity)?;
    Ok(id)
}
