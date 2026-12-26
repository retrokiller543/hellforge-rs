//! Gives content to HellForge, and checks first what it would refuse or change without a word.

use std::ffi::{CStr, CString, c_char};
use std::ptr;
use std::sync::{Mutex, PoisonError};

use hellforge_sys as sys;

use super::resource::{UNIT_NAME, check_name};
use super::values::{Direction, EditorEntity, Mount, Package, Payload, Traits, Uses};
use super::{
    Arc, Beam, Damage, Entity, EntityView, Explosion, Heading, Projectile, Resource, Sentry, Stratagem, StratagemView,
    Use, Weapon, WeaponId,
};
use crate::fields::{DamageInfo, Field, Health, ProjectileWeapon, WeaponData, WeaponMagazine, settings};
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
fn c_name(hf: &Mod<Init>, name: &str, buffer: usize) -> Result<CString, Error> {
    let prefix = if name.contains(['/', ':']) { 0 } else { hf.id().len() + 1 };
    valid(name, check_name(name, buffer.saturating_sub(prefix)))?;
    Ok(c_text(name))
}

/// C text ends at the first NUL.
fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "\u{FFFD}")).expect("the NULs are replaced")
}

/// Text that HellForge copies during the call, or null.
fn pointer(text: &Option<CString>) -> *const c_char {
    text.as_deref().map_or(ptr::null(), CStr::as_ptr)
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

/// What players see. HellForge has a buffer for it in capitals.
pub(super) const fn check_title(title: Option<&str>) -> Result<(), &'static str> {
    match title {
        Some(title) if title.is_empty() => Err("the title is empty"),
        Some(title) if title.len() >= UNIT_NAME => Err("the title is too long for HellForge"),
        _ => Ok(()),
    }
}

pub(super) const fn check_model(unit: bool, model_from: bool) -> Result<(), &'static str> {
    if unit && model_from { Err("a model is the mod's own or another entity's, not both") } else { Ok(()) }
}

pub(super) const fn check_mounts(mounts: Option<&[Mount]>) -> Result<(), &'static str> {
    let Some(mounts) = mounts else { return Ok(()) };
    let mut i = 0;
    while i < mounts.len() {
        if mounts[i].slot > 4 {
            return Err("an entity has the mount slots 0 to 4");
        }
        i += 1;
    }
    Ok(())
}

const PROJECTILE_TWICE: &str = "the projectile is set twice: by itself and in the fields";

pub(super) const fn check_gun(
    projectile: bool,
    fire_rate: bool,
    gun: Option<settings::ProjectileWeapon>,
) -> Result<(), &'static str> {
    match gun {
        Some(gun) if projectile && gun.projectile.is_some() => Err(PROJECTILE_TWICE),
        Some(gun) if fire_rate && gun.fire_rate[DEFAULT_RATE].is_some() => {
            Err("the fire rate is set twice: by itself and in the gun's fields")
        }
        _ => Ok(()),
    }
}

/// The game sends a turret's rounds as 11 bits.
pub(super) const fn check_magazine(
    projectile: bool,
    rounds: Option<u32>,
    magazine: Option<settings::WeaponMagazine>,
) -> Result<(), &'static str> {
    if let Some(magazine) = magazine {
        if rounds.is_some() && magazine.capacity.is_some() {
            return Err("the magazine's rounds are set twice: by themselves and in its fields");
        }
        let mut i = 0;
        while projectile && i < magazine.pattern.len() {
            if magazine.first_projectile.is_some() || magazine.pattern[i].is_some() {
                return Err(PROJECTILE_TWICE);
            }
            i += 1;
        }
    }
    match rounds {
        Some(1..=2047) | None => Ok(()),
        Some(_) => Err("a sentry's magazine has 1 to 2047 rounds"),
    }
}

pub(super) const fn check_spread(spread: bool, handling: Option<settings::WeaponData>) -> Result<(), &'static str> {
    match handling {
        Some(handling) if spread && (handling.horizontal_spread.is_some() || handling.vertical_spread.is_some()) => {
            Err("the spread is set twice: by itself and in the handling's fields")
        }
        _ => Ok(()),
    }
}

pub(super) const fn check_health(health: bool, fields: Option<settings::Health>) -> Result<(), &'static str> {
    match fields {
        Some(fields) if health && fields.health.is_some() => {
            Err("the health is set twice: by itself and in the health's fields")
        }
        _ => Ok(()),
    }
}

pub(super) const fn check_code(code: Option<&[Direction]>) -> Result<(), &'static str> {
    match code {
        Some(code) if code.is_empty() || code.len() > 9 => Err("a code has 1 to 9 directions"),
        _ => Ok(()),
    }
}

/// HellForge takes 0 for the base's.
pub(super) const fn check_cooldown(cooldown: Option<f32>) -> Result<(), &'static str> {
    match cooldown {
        Some(cooldown) if !(cooldown > 0.0 && cooldown <= 3600.0) => {
            Err("a cooldown is above 0 and at most 3600 seconds: leave it out to keep the base's")
        }
        _ => Ok(()),
    }
}

/// HellForge leaves out what is more, without a word.
pub(super) const fn check_editor(entities: Option<&[EditorEntity]>) -> Result<(), &'static str> {
    match entities {
        Some(entities) if entities.len() > 8 => Err("the editor's page takes at most 8 entities"),
        _ => Ok(()),
    }
}

pub(super) const fn check_payload(payload: bool) -> Result<(), &'static str> {
    if payload { Err("the stratagem's kind has the payload: only one of `kind::Any` sets it") } else { Ok(()) }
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
    let name = c_name(hf, name_or(projectile.name(), projectile.type_name()), NAME)?;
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

/// The rate of fire that a gun spawns with, of the three it has.
const DEFAULT_RATE: usize = 1;

pub(super) fn entity(hf: &Mod<Init>, entity: &(impl Entity + ?Sized)) -> Result<ResourceId, Error> {
    let name = name_or(entity.name(), entity.type_name());
    let c_name = c_name(hf, name, UNIT_NAME)?;
    let text = [entity.title(), entity.designation(), entity.description()];
    valid(name, check_title(text[0]))?;
    valid(name, check_model(entity.unit().is_some(), entity.model_from().is_some()))?;
    valid(name, check_mounts(entity.mounts()))?;
    let sentry = match entity.kind() {
        EntityView::Sentry(sentry) => Some(sentry),
        EntityView::Any => None,
    };
    if let Some(sentry) = sentry {
        let projectile = sentry.projectile().is_some();
        valid(name, check_gun(projectile, sentry.fire_rate().is_some(), sentry.gun()))?;
        valid(name, check_magazine(projectile, sentry.magazine(), sentry.magazine_fields()))?;
        valid(name, check_spread(sentry.spread().is_some(), sentry.handling()))?;
        valid(name, check_health(sentry.health().is_some(), sentry.health_fields()))?;
    }

    let edits = sentry.is_some()
        || entity.mounts().is_some()
        || entity.add_tags().is_some()
        || entity.remove_tags().is_some()
        || Entity::fields(entity).is_some();
    let own_records = entity.own_records().unwrap_or(false);
    let needs = needs(4, &[(edits, 6), (own_records || text.iter().any(Option::is_some), 7)]);
    hf.require("add_entity", needs, api_fn!(hf, add_entity))?;

    // Before the entity itself, which HellForge would keep if one of these is refused.
    let mut mounts = Vec::new();
    for mount in entity.mounts().unwrap_or_default() {
        mounts.push((mount.slot, mount.entity.id(hf)?));
    }
    let projectile = match sentry.and_then(|sentry| sentry.projectile()) {
        Some(projectile) => Some(projectile.id(hf)?),
        None => None,
    };

    let [title, designation, description] = text.map(|text| text.map(c_text));
    let unit = entity.unit().map(|unit| c_text(unit.name()));
    let id = ResourceId(call!(
        hf,
        add_entity,
        needs,
        HfEntity {
            base: entity.base().0,
            name: c_name.as_ptr(),
            unit: pointer(&unit),
            // `Mod::set` in init gives it a record of its own in the field's component.
            own_components: ptr::null(),
            behaviour: 0,
            model_from: entity.model_from().map_or(0, |id| id.0),
            own_all: own_records.into(),
            title: pointer(&title),
            designation: pointer(&designation),
            description: pointer(&description),
            parts: ptr::null(),
        }
    )?);

    for (slot, carried) in mounts {
        let mount = hf.require("mount", 6, api_fn!(hf, mount))?;
        // SAFETY: the loader's function, with this mod.
        if unsafe { mount(hf.raw().as_ptr(), id.0, slot, carried.0) } != 0 {
            return Err(Error::refused(hf, "mount"));
        }
    }
    for (tags, present) in [(entity.remove_tags(), false), (entity.add_tags(), true)] {
        for tag in tags.unwrap_or_default() {
            let set_tag = hf.require("set_tag", 6, api_fn!(hf, set_tag))?;
            // SAFETY: as above.
            if unsafe { set_tag(hf.raw().as_ptr(), id.0, tag.0, present.into()) } != 0 {
                return Err(Error::refused(hf, "set_tag"));
            }
        }
    }
    if let Some(projectile) = projectile {
        set_projectile(hf, id, projectile)?;
    }
    if let Some(sentry) = sentry {
        set_sentry(hf, id, sentry)?;
    }
    for fields in Entity::fields(entity).unwrap_or_default() {
        hf.set_all(id, *fields)?;
    }
    entity.tune(hf, id)?;
    Ok(id)
}

/// The gun has the projectile, and so has each round of the magazine.
pub(super) fn set_projectile(hf: &Mod<Init>, entity: ResourceId, projectile: ProjectileId) -> Result<(), Error> {
    let ProjectileId(projectile) = projectile;
    hf.set(entity, ProjectileWeapon::PROJECTILE, projectile)?;
    let rounds = settings::WeaponMagazine::BASE;
    let pattern = rounds.pattern.map(|_| Some(projectile));
    hf.set_all(entity, &settings::WeaponMagazine { first_projectile: Some(projectile), pattern, ..rounds })
}

fn set_sentry(hf: &Mod<Init>, id: ResourceId, sentry: &dyn Sentry) -> Result<(), Error> {
    if let Some(rate) = sentry.fire_rate() {
        hf.set(id, ProjectileWeapon::FIRE_RATE.at(DEFAULT_RATE), rate)?;
    }
    if let Some(rounds) = sentry.magazine() {
        hf.set(id, WeaponMagazine::CAPACITY, rounds)?;
    }
    if let Some(spread) = sentry.spread() {
        hf.set(id, WeaponData::HORIZONTAL_SPREAD, spread)?;
        hf.set(id, WeaponData::VERTICAL_SPREAD, spread)?;
    }
    if let Some(health) = sentry.health() {
        hf.set(id, Health::HEALTH, health)?;
    }
    if let Some(gun) = sentry.gun() {
        hf.set_all(id, &gun)?;
    }
    if let Some(magazine) = sentry.magazine_fields() {
        hf.set_all(id, &magazine)?;
    }
    if let Some(handling) = sentry.handling() {
        hf.set_all(id, &handling)?;
    }
    if let Some(health) = sentry.health_fields() {
        hf.set_all(id, &health)?;
    }
    if let Some(turret) = sentry.turret() {
        hf.set_all(id, &turret)?;
    }
    Ok(())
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
    };
    let payload = match payload {
        Some(payload) => payload.ids(hf)?,
        None => Vec::new(),
    };
    let mut editor_entities = Vec::new();
    for EditorEntity { entity, like } in stratagem.editor_entities().unwrap_or_default() {
        editor_entities.push(sys::HfEditorEntity { entity: entity.id(hf)?.0, like: like.0 });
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
            cooldown: stratagem.cooldown().unwrap_or(0.0),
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
