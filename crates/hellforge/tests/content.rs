//! New content, against a stand-in for the loader's table that writes down what it gets.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::fmt::Display;
use std::mem::MaybeUninit;
use std::num::NonZeroU32;
use std::time::Duration;

use hellforge::content::*;
use hellforge::fields::{self, Health, WeaponMagazine, settings};
use hellforge::id::*;
use hellforge::provided::OtherMod;
use hellforge::sys::{self, HfApi, HfEvent, HfField, HfMod, HfValue};
use hellforge::vanilla::{
    beam, damage, entity, explosion, item, paint, projectile, sentry, skin, status, stratagem, tag,
};
use hellforge::{
    __private::run, Color, Error, Init, Mod, Result, code, mission_rules, mounts, parts, register, remove_tags,
    set_fields, swaps, swatch, with_tags,
};

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static READY: RefCell<Vec<(*mut HfMod, sys::HfEventCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static REFUSED: Cell<&'static str> = const { Cell::new("") };
}

fn text(at: *const c_char) -> String {
    if at.is_null() {
        return "-".to_owned();
    }
    // SAFETY: the crate passes C strings.
    unsafe { CStr::from_ptr(at) }.to_str().unwrap().to_owned()
}

/// # Safety
///
/// `at` is null or has this many.
unsafe fn list(at: *const u64, count: u32) -> Vec<u64> {
    // SAFETY: the caller's promise.
    if at.is_null() { Vec::new() } else { unsafe { std::slice::from_raw_parts(at, count as usize) }.to_vec() }
}

/// Writes the call down: the id of what it added, or 0 when the test refuses it. Ids count up from 1001.
fn add(function: &'static str, arguments: impl Display) -> u32 {
    if REFUSED.get() == function {
        return 0;
    }
    CALLS.with_borrow_mut(|calls| {
        calls.push(format!("{function}: {arguments}"));
        1000 + calls.iter().filter(|call| call.starts_with("add_")).count() as u32
    })
}

macro_rules! adds {
    ($($function:ident($type:ident) |$it:ident| $what:expr;)*) => {$(
        unsafe extern "C" fn $function(_: *mut HfMod, definition: *const sys::$type) -> u32 {
            // SAFETY: the crate passes one.
            let $it = unsafe { &*definition };
            assert_eq!($it.size as usize, size_of::<sys::$type>());
            add(stringify!($function), $what)
        }
    )*};
}
adds! {
    add_damage(HfDamage) |it| format!("{} of {} x{}", text(it.name), it.base, it.scale);
    add_projectile(HfProjectile) |it| format!(
        "{} of {} damage {} look {} effects {:x} {:x} explosions {} {}{}",
        text(it.name), it.base, it.damage, it.visual_from, it.spawn_effect, it.flight_effect, it.impact_explosion,
        it.expiry_explosion, if it.title.is_null() { String::new() } else { format!(" title {}", text(it.title)) }
    );
    add_explosion(HfExplosion) |it| format!(
        "{} of {} damage {} radii {} {} {} arc {}",
        text(it.name), it.base, it.damage, it.inner_radius, it.outer_radius, it.shockwave_radius, it.arc
    );
    add_beam(HfBeam) |it| format!("{} of {} damage {} size {} {}", text(it.name), it.base, it.damage, it.radius, it.length);
    add_arc(HfArc) |it| format!("{} of {} damage {}", text(it.name), it.base, it.damage);
    add_weapon(HfWeapon) |it| format!(
        "{} of {:x} text {}|{}|{} projectile {} sounds {:x} own {} beam {} arc {} spray {}{}",
        text(it.unit), it.base, text(it.designation), text(it.name), text(it.description), it.projectile, it.sound_from,
        it.own_all, it.beam, it.arc, it.spray_damage,
        if it.ammunition == 0 { String::new() } else { format!(" ammunition {:x}", it.ammunition) }
    );
    add_booster(HfBooster) |it| format!(
        "{} of {} text {}|{} icon {:x} flags {}",
        text(it.name), it.base, text(it.title), text(it.description), it.icon, it.flags
    );
    add_difficulty(HfDifficulty) |it| format!(
        "{} {} points {} {} every {} icon {} map {} objectives {} {} outposts {} minutes {} flags {:x} patrols {} {} \
         stratagem {}",
        text(it.name), text(it.title), it.encounter_points, it.guardforce_points, it.spawner_cooldown, text(it.icon),
        it.map_scale, it.optional_objectives, it.major_objectives, it.outpost_scale, it.mission_minutes, it.flags,
        it.patrol_frequency, it.patrol_cap, it.mission_stratagem
    );
    add_stratagem_category(HfStratagemCategory) |it| format!("{} {} at {}", text(it.name), text(it.title), it.sort_order);
    add_stratagem(HfStratagem) |it| format!(
        "{} of {} text {}|{} code {} icon {} cooldown {} uses {} payload {:x?} package {:x} item {:x} category {} beam {} \
         flags {:x} editor {} heading {} at {}",
        text(it.name), it.base, text(it.title), text(it.description), text(it.code), text(it.icon), it.cooldown, it.uses,
        // SAFETY: the crate passes as many as it says.
        unsafe { list(it.payload, it.payload_count) },
        it.package, it.loads_item, it.category, it.beam, it.flags, it.editor_like, it.selection_category,
        it.selection_order
    );
}

unsafe extern "C" fn add_ability(_: *mut HfMod, definition: *const sys::HfAbility) -> u32 {
    // SAFETY: the crate passes one.
    let it = unsafe { &*definition };
    assert_eq!(it.size as usize, size_of::<sys::HfAbility>());
    let sounds = [it.start_event, it.second_event, it.final_event];
    let (base, hold, package, flags) = (it.base, it.hold_seconds, it.package, it.flags);
    add("add_ability", format!("of {base} hold {hold} sounds {sounds:?} package {package:x} flags {flags}"))
}

unsafe extern "C" fn add_entity(_: *mut HfMod, definition: *const sys::HfEntity) -> u64 {
    // SAFETY: the crate passes one.
    let it = unsafe { &*definition };
    assert_eq!(it.size as usize, size_of::<sys::HfEntity>());
    let text = |at| text(at);
    let [title, designation, description] = [it.title, it.designation, it.description].map(text);
    let mut parts = String::new();
    let mut at = it.parts;
    // SAFETY: the crate passes null, or a list that ends with a part without a component.
    while let Some(part) = unsafe { at.as_ref() }.filter(|part| !part.component.is_null()) {
        parts += &format!(" {}<{:x}", text(part.component), part.from);
        at = at.wrapping_add(1);
    }
    let what = format!(
        "{} of {:x} unit {} model {:x} own {} text {designation}|{title}|{description}{}{parts}",
        text(it.name),
        it.base,
        text(it.unit),
        it.model_from,
        it.own_all,
        if it.behaviour == 0 { String::new() } else { format!(" behaviour {}", it.behaviour) }
    );
    add("add_entity", what).into()
}
/// The texts of an array where null is none.
fn texts(all: &[*const c_char]) -> String {
    all.iter().copied().filter(|at| !at.is_null()).map(text).collect::<Vec<_>>().join(",")
}
unsafe extern "C" fn add_enemy(_: *mut HfMod, definition: *const sys::HfEnemy) -> c_int {
    // SAFETY: the crate passes one.
    let it = unsafe { &*definition };
    assert_eq!(it.size as usize, size_of::<sys::HfEnemy>());
    let what = format!(
        "{} is {:x} like {:x} x{} factions {} levels {}-{} group {} {:?} cost {} budget {} cap {} size {} flags {} with \
         {} without {} packages {:x?}",
        text(it.name),
        it.unit,
        it.like,
        it.weight,
        it.factions,
        it.lowest_level,
        it.highest_level,
        text(it.group),
        it.weights,
        it.cost,
        it.budget,
        it.alive_cap,
        it.size_class,
        it.flags,
        texts(&it.with_tags),
        texts(&it.without_tags),
        it.packages
    );
    c_int::from(add("add_enemy", what) == 0)
}
unsafe extern "C" fn add_enemy_squad(_: *mut HfMod, definition: *const sys::HfEnemySquad) -> c_int {
    // SAFETY: the crate passes one.
    let it = unsafe { &*definition };
    assert_eq!(it.size as usize, size_of::<sys::HfEnemySquad>());
    let members = it.members.iter().filter(|member| !member.group.is_null());
    let members: Vec<_> = members.map(|member| format!("{} {}", member.count, text(member.group))).collect();
    let what = format!(
        "{} factions {} kind {} levels {}-{} players {}-{} x{} cost {} of {} with {}",
        text(it.name),
        it.factions,
        it.kind,
        it.lowest_level,
        it.highest_level,
        it.lowest_players,
        it.highest_players,
        it.weight,
        it.cost,
        members.join(","),
        texts(&it.with_tags)
    );
    c_int::from(add("add_enemy_squad", what) == 0)
}
unsafe extern "C" fn add_enemy_swap(_: *mut HfMod, definition: *const sys::HfEnemySwap) -> c_int {
    // SAFETY: the crate passes one.
    let it = unsafe { &*definition };
    assert_eq!(it.size as usize, size_of::<sys::HfEnemySwap>());
    let what = format!(
        "{} is {:x} for {:x} factions {} tag {} levels {}-{} priority {} budget {} cost {}",
        text(it.name),
        it.replacement,
        it.unit,
        it.factions,
        text(it.tag),
        it.lowest_level,
        it.highest_level,
        it.priority,
        it.budget,
        it.cost
    );
    c_int::from(add("add_enemy_swap", what) == 0)
}
unsafe extern "C" fn add_attachment(_: *mut HfMod, definition: *const sys::HfAttachment) -> u32 {
    // SAFETY: the crate passes one, with as many weapons as it says.
    let (it, weapons) = unsafe { (&*definition, items((*definition).weapons, (*definition).weapon_count)) };
    assert_eq!(it.size as usize, size_of::<sys::HfAttachment>());
    let (name, title, description) = (text(it.name), text(it.name_text), text(it.description));
    let mut what = format!("{name} of {:x} unit {:x} text {title}|{description} on {weapons:?}", it.base, it.unit);
    let mut set = it.set;
    // SAFETY: null, or a list that ends with no component.
    while let Some(value) = unsafe { set.as_ref() }.filter(|value| !value.field.component.is_null()) {
        let number = value.value.number;
        what += &format!(" sets {} +{} = {number}", text(value.field.component), value.field.offset);
        // SAFETY: that was not the last.
        set = unsafe { set.add(1) };
    }
    add("add_attachment", what)
}
unsafe extern "C" fn place_stratagem(
    _: *mut HfMod,
    stratagem: u32,
    name: *const c_char,
    heading: u32,
    order: i32,
) -> c_int {
    c_int::from(add("place_stratagem", format!("{stratagem} {} under {heading} at {order}", text(name))) == 0)
}
unsafe extern "C" fn set_stratagem_icon(_: *mut HfMod, stratagem: u32, icon: *const c_char) -> c_int {
    c_int::from(add("set_stratagem_icon", format!("{stratagem} {}", text(icon))) == 0)
}
unsafe extern "C" fn add_pattern(_: *mut HfMod, definition: *const sys::HfPattern) -> u32 {
    // SAFETY: the crate passes one, with as many of each as it says.
    let (it, weapons, swaps, colours) = unsafe {
        let it = &*definition;
        let swaps: Vec<_> = (0..it.swap_count as usize).map(|i| *it.swaps.add(i)).collect();
        let colours: Vec<_> = (0..it.colour_count as usize).map(|i| *it.colours.add(i)).collect();
        (it, items(it.weapons, it.weapon_count), swaps, colours)
    };
    assert_eq!(it.size as usize, size_of::<sys::HfPattern>());
    assert_eq!(it.colours.is_null(), colours.is_empty());
    let swaps: Vec<_> = swaps.iter().map(|swap| format!("{:x}>{:x}", swap.from, swap.to)).collect();
    let what = format!(
        "{} of {:x} text {}|{} lut {:x} swaps {} colours {colours:.2?} on {weapons:x?}",
        text(it.name),
        it.base,
        text(it.name_text),
        text(it.description),
        it.pattern_lut,
        swaps.join(",")
    );
    add("add_pattern", what)
}
/// # Safety
///
/// `at` has this many.
unsafe fn items(at: *const u32, count: u32) -> Vec<u32> {
    // SAFETY: the caller's promise.
    (0..count as usize).map(|i| unsafe { *at.add(i) }).collect()
}
unsafe extern "C" fn add_behaviour(_: *mut HfMod, definition: *const sys::HfBehaviour) -> u32 {
    // SAFETY: the crate passes one.
    let it = unsafe { &*definition };
    assert_eq!(it.size as usize, size_of::<sys::HfBehaviour>());
    if REFUSED.get() == "add_behaviour" {
        return 0;
    }
    CALLS.with_borrow_mut(|calls| {
        calls.push(format!(
            "behaviour of {} hold {} orbit {} {} face {} burst {} reserve {} aim {}",
            it.base,
            it.hold_seconds,
            it.orbit_radius,
            it.orbit_height,
            it.face_target,
            it.burst_seconds,
            it.reserve_rounds,
            it.aim_height
        ));
        694 + calls.iter().filter(|call| call.starts_with("behaviour ")).count() as u32
    })
}
unsafe extern "C" fn set_tag(_: *mut HfMod, entity: u64, tag: u64, present: c_int) -> c_int {
    CALLS.with_borrow_mut(|calls| calls.push(format!("tag {entity} {tag:x} {present}")));
    0
}
unsafe extern "C" fn mount(_: *mut HfMod, entity: u64, slot: u32, carried: u64) -> c_int {
    CALLS.with_borrow_mut(|calls| calls.push(format!("mount {entity} {slot} {carried}")));
    c_int::from(REFUSED.get() == "mount")
}

unsafe extern "C" fn set_field(_: *mut HfMod, id: u64, field: *const HfField, value: *const HfValue) -> c_int {
    // SAFETY: the crate passes both.
    let (field, value) = unsafe { (&*field, &*value) };
    let (component, offset) = (text(field.component), field.offset);
    let line = match value.type_ {
        sys::HF_TYPE_U64 => format!("set {id} {component} +{offset} = {}", value.u64_),
        _ => format!("set {id} {component} +{offset} = {}", value.number),
    };
    CALLS.with_borrow_mut(|calls| calls.push(line));
    0
}
unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    LOG.with_borrow_mut(|log| log.push(text(unsafe { arguments.next_arg::<*const c_char>() })));
}
unsafe extern "C" fn last_log(_: *mut HfMod) -> *const c_char {
    c"add_damage: the name is taken".as_ptr()
}
unsafe extern "C" fn name(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn on(raw: *mut HfMod, event: HfEvent, callback: sys::HfEventCallback, user: *mut c_void) -> c_int {
    if event == sys::HF_EVENT_PROJECTILES_READY {
        READY.with_borrow_mut(|ready| ready.push((raw, callback, user)));
    }
    0
}

/// Loads the mod: what its init returned to the loader. The table and the mod last, as the loader's do.
fn load_with(version: u32, init: impl FnOnce(&Mod<Init>) -> Result) -> c_int {
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    unsafe {
        (*table).version = version;
        (*table).size = size_of::<HfApi>() as u32;
        (*table).log = Some(log);
        (*table).last_log = Some(last_log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(name);
        (*table).mod_folder = Some(name);
        (*table).on = Some(on);
        (*table).set_field = Some(set_field);
        (*table).add_damage = Some(add_damage);
        (*table).add_projectile = Some(add_projectile);
        (*table).add_explosion = Some(add_explosion);
        (*table).add_beam = Some(add_beam);
        (*table).add_arc = Some(add_arc);
        (*table).add_weapon = Some(add_weapon);
        (*table).add_ability = Some(add_ability);
        (*table).add_entity = Some(add_entity);
        (*table).add_enemy = Some(add_enemy);
        (*table).add_enemy_squad = Some(add_enemy_squad);
        (*table).add_enemy_swap = Some(add_enemy_swap);
        (*table).add_attachment = Some(add_attachment);
        (*table).add_difficulty = Some(add_difficulty);
        (*table).add_booster = Some(add_booster);
        (*table).place_stratagem = Some(place_stratagem);
        (*table).set_stratagem_icon = Some(set_stratagem_icon);
        (*table).add_pattern = Some(add_pattern);
        (*table).add_behaviour = Some(add_behaviour);
        (*table).set_tag = Some(set_tag);
        (*table).mount = Some(mount);
        (*table).add_stratagem = Some(add_stratagem);
        (*table).add_stratagem_category = Some(add_stratagem_category);
        run(table, module, init)
    }
}

/// Runs this in a mod's init function: the calls it made, without those of the `#[register]` content.
fn in_init(code: impl FnOnce(&Mod<Init>)) -> Vec<String> {
    let mut calls = Vec::new();
    let code = load_with(sys::HF_MOD_SDK_VERSION, |hf| {
        CALLS.take(); // of an earlier mod in the same test
        code(hf);
        calls = CALLS.take();
        Ok(())
    });
    assert_eq!(code, 0, "{:?}", LOG.take());
    calls
}

struct HeavyBolt;
impl DamageDef for HeavyBolt {
    const BASE: Option<DamageId> = Some(DamageId(5));
    const SCALE: Option<f32> = Some(5.0);
    const STAGGER: Option<u32> = Some(20);
}

struct Bolt;
impl ProjectileDef for Bolt {
    const BASE: ProjectileId = ProjectileId(7);
    const DAMAGE: Option<Use<DamageId>> = Some(own(&HeavyBolt));
    const VELOCITY: Option<f32> = Some(900.0);
}

/// In neither alphabetical order nor that of what they use.
mod registered {
    use super::*;

    pub struct Second;
    #[register]
    impl DamageDef for Second {
        const BASE: Option<DamageId> = Some(DamageId(2));
    }

    pub struct First;
    #[register]
    impl WeaponDef for First {
        type Kind = kind::Any;
        const BASE: ItemId = ItemId(0xa);
        const UNIT: Resource<Unit> = Resource::new("emil/talon/flamer");
        const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));

        fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
            hf.set(entity, WeaponMagazine::CAPACITY, 60)
        }
    }
}

#[test]
fn registered_content_is_added_with_what_it_uses_after_init() {
    let code = load_with(sys::HF_MOD_SDK_VERSION, |hf| {
        assert_eq!(hf.id_of(&registered::First), None);
        hf.log("init");
        assert_eq!(CALLS.take(), [""; 0]);
        Ok(())
    });
    assert_eq!(code, 0);
    let entity = registered::First::ENTITY.get();
    assert_eq!(entity, 0xf3ad66a8c05fbe80);
    assert_eq!(registered::First::ITEM, ItemId(0xf3ad66a8));
    assert_eq!(
        CALLS.take(),
        [
            "add_damage: Second of 2 x1".to_owned(),
            "add_damage: HeavyBolt of 5 x5".to_owned(),
            "set 1002 DamageInfo +32 = 20".to_owned(),
            "add_projectile: Bolt of 7 damage 1002 look 0 effects 0 0 explosions 0 0".to_owned(),
            "set 1003 ProjectileSettings +32 = 900".to_owned(),
            "add_weapon: emil/talon/flamer of a text -|-|- projectile 1003 sounds 0 own 0 beam 0 arc 0 spray 0"
                .to_owned(),
            format!("set {entity} WeaponMagazineComponentData +136 = 60"),
        ]
    );
}

#[test]
fn registered_content_that_is_refused_keeps_the_mod_from_loading() {
    REFUSED.set("add_damage");
    assert_eq!(load_with(sys::HF_MOD_SDK_VERSION, |_| Ok(())), 1);
    let log = LOG.take();
    assert!(log[0].starts_with("not loaded: content::registered::Second (line "), "{log:?}");
    assert!(log[0].ends_with("HellForge refused add_damage: the name is taken"), "{log:?}");
}

#[test]
fn a_definition_is_added_once() {
    let calls = in_init(|hf| {
        assert_eq!(hf.id_of(&Bolt), None);
        let bolt = hf.add(&Bolt).unwrap();
        assert_eq!(hf.add(&Bolt), Ok(bolt));
        assert_eq!(hf.id_of(&Bolt), Some(bolt));
        assert_eq!(hf.id_of(&HeavyBolt), Some(DamageId(1001)));
    });
    assert_eq!(calls.iter().filter(|call| call.starts_with("add_")).count(), 2);
}

#[test]
fn a_type_can_be_content_of_two_kinds() {
    struct Both;
    impl DamageDef for Both {
        const BASE: Option<DamageId> = Some(DamageId(1));
    }
    impl BeamDef for Both {
        const BASE: BeamId = beam::LAS5_SCYTHE;
        const DAMAGE: Option<Use<DamageId>> = Some(own(&Both));
        const LENGTH: Option<f32> = Some(80.0);
    }
    in_init(|hf| {
        let beam: BeamId = hf.add(&Both).unwrap();
        let damage: Option<DamageId> = hf.id_of(&Both);
        assert_eq!((beam, damage), (BeamId(1002), Some(DamageId(1001))));
    });
}

/// Implemented by hand, as this crate is not the one with the trait.
struct Scaled {
    name: String,
    unit: Resource<Unit>,
    damage: DamageId,
}

impl Weapon for Scaled {
    fn base(&self) -> ItemId {
        item::FLAM40_FLAMETHROWER
    }
    fn unit(&self) -> Resource<Unit> {
        self.unit
    }
    fn name(&self) -> Option<&str> {
        Some(&self.name)
    }
    fn spray_damage(&self) -> Option<Use<DamageId>> {
        Some(self.damage.into())
    }
    fn tune(&self, hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
        hf.set(entity, WeaponMagazine::CAPACITY, self.name.len() as _)
    }
}

#[test]
fn the_traits_are_for_the_mods_own_types_and_for_objects() {
    let calls = in_init(|hf| {
        let weapons: [Box<dyn Weapon>; 3] = [
            Box::new(Scaled { name: "Hot".into(), unit: Resource::new("a/hot"), damage: DamageId(3) }),
            Box::new(
                WeaponBuilder::new(ItemId(1), Resource::from_string("a/built".into()).unwrap())
                    .name(format!("Gun {}", 2))
                    .designation("G-2")
                    .projectile(own(&Bolt))
                    .sounds(ItemId(2))
                    .own_records(true),
            ),
            Box::new(registered::First),
        ];
        for weapon in &weapons {
            hf.add(&**weapon).unwrap();
        }
        assert!(hf.id_of(&registered::First).is_some());
    });
    let hot = Resource::<Unit>::new("a/hot").hash();
    let base = item::FLAM40_FLAMETHROWER;
    assert_eq!(
        calls[..2],
        [
            format!("add_weapon: a/hot of {:x} text -|Hot|- projectile 0 sounds 0 own 0 beam 0 arc 0 spray 3", base.0),
            format!("set {hot} WeaponMagazineComponentData +136 = 3"),
        ]
    );
    assert_eq!(
        calls[6],
        "add_weapon: a/built of 1 text G-2|Gun 2|- projectile 1003 sounds 2 own 1 beam 0 arc 0 spray 0"
    );
}

/// A gun with a setting of each sort, and `tune`.
struct Rifle;
impl WeaponDef for Rifle {
    type Kind = kind::Gun;
    const BASE: ItemId = ItemId(0xa);
    const UNIT: Resource<Unit> = Resource::new("a/rifle");
    const PROJECTILE: Option<Use<ProjectileId>> = Some(vanilla(projectile::LAS58_TALON));
    const HANDLING: Option<settings::WeaponData> =
        Some(settings::WeaponData { ergonomics: Some(70.0), ..settings::WeaponData::BASE });
    set_fields! { Health { health: Some(9) } }

    fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
        hf.set(entity, WeaponMagazine::CAPACITY, 61)
    }
}
impl GunDef for Rifle {
    const FIRE_RATE: Option<f32> = Some(900.0);
    const MAGAZINE: Option<u32> = Some(60);
    const SPREAD: Option<f32> = Some(2.0);
    const RECOIL: Option<f32> = Some(0.0);
    const WIND_UP: Option<settings::WeaponWindUp> =
        Some(settings::WeaponWindUp { wind_up_seconds: Some(0.5), ..settings::WeaponWindUp::BASE });
}

#[test]
fn a_gun_sets_what_every_weapon_has_and_what_guns_have() {
    let calls = in_init(|hf| {
        let id = hf.add(&Rifle).unwrap();
        assert_eq!((id.entity, hf.id_of(&Rifle)), (Rifle::ENTITY, Some(id)));
    });
    let set = |what: &str| format!("set {} {what}", Rifle::ENTITY.get());
    assert_eq!(
        calls,
        [
            format!(
                "add_weapon: a/rifle of a text -|-|- projectile {} sounds 0 own 0 beam 0 arc 0 spray 0",
                projectile::LAS58_TALON.0
            ),
            set("WeaponDataComponentData +356 = 70"),
            set("ProjectileWeaponComponentData +8 = 900"),
            set("WeaponMagazineComponentData +136 = 60"),
            set("WeaponDataComponentData +84 = 2"),
            set("WeaponDataComponentData +88 = 2"),
            set("WeaponDataComponentData +0 = 0"),
            set("WeaponDataComponentData +4 = 0"),
            set("WeaponDataComponentData +28 = 0"),
            set("WeaponDataComponentData +32 = 0"),
            set("WeaponWindUpComponentData +0 = 0.5"),
            set("HealthComponentData +0 = 9"),
            set("WeaponMagazineComponentData +136 = 61"),
        ]
    );
}

#[test]
fn builders_set_the_fields_of_each_kind_of_weapon() {
    let unit = || Resource::new("a/built");
    let sets = |weapon: &dyn Weapon| -> Vec<String> {
        let calls = in_init(|hf| {
            hf.add(weapon).unwrap();
        });
        assert!(calls[0].starts_with("add_weapon: a/built of 1 "));
        let set = format!("set {} ", unit().hash());
        calls[1..].iter().map(|call| call.strip_prefix(&set).unwrap().to_owned()).collect()
    };
    let magazine = settings::WeaponMagazine { chambered: Some(1), ..settings::WeaponMagazine::BASE };
    let reload = settings::WeaponReload { duration: Some(2.0), ..settings::WeaponReload::BASE };
    let heat = settings::WeaponHeat { capacity: Some(3.0), ..settings::WeaponHeat::BASE };
    let charge = settings::WeaponCharge { level_1: Some(4.0), ..settings::WeaponCharge::BASE };
    let rounds = settings::WeaponRounds { spare_rounds: Some(5), ..settings::WeaponRounds::BASE };
    let records = |sets: &[String]| -> Vec<String> {
        sets.iter()
            .map(|set| {
                let (record, value) = (set.split("ComponentData").next().unwrap(), set.rsplit(' ').next().unwrap());
                format!("{record} {value}")
            })
            .collect()
    };

    let gun = GunBuilder::new(ItemId(1), unit())
        .gun(settings::ProjectileWeapon { fire_rate: [None, Some(1.0), None], ..settings::ProjectileWeapon::BASE })
        .magazine_fields(magazine)
        .rounds(rounds)
        .reload(reload)
        .heat(heat)
        .charge(charge)
        .equipment(settings::Equipment::BASE);
    assert_eq!(
        records(&sets(&gun)),
        [
            "ProjectileWeapon 1",
            "WeaponMagazine 1",
            "WeaponRounds 5",
            "WeaponReload 2",
            "WeaponHeat 3",
            "WeaponCharge 4"
        ]
    );
    let firing = settings::BeamWeapon { fire_rate: Some(6), ..settings::BeamWeapon::BASE };
    let laser = BeamWeaponBuilder::new(ItemId(1), unit())
        .beam(BeamId(1))
        .firing(firing)
        .heat(heat)
        .reload(reload)
        .magazine_fields(magazine)
        .charge(charge);
    assert_eq!(
        records(&sets(&laser)),
        ["BeamWeapon 6", "WeaponHeat 3", "WeaponReload 2", "WeaponMagazine 1", "WeaponCharge 4"]
    );
    let arc = ArcWeaponBuilder::new(ItemId(1), unit()).arc(ArcId(1)).fire_rate(7.0).charge(charge);
    assert_eq!(records(&sets(&arc)), ["ArcWeapon 7", "WeaponCharge 4"]);
    let spray = settings::SprayWeapon { link_radius: Some(8.0), ..settings::SprayWeapon::BASE };
    let flamer = SprayWeaponBuilder::new(ItemId(1), unit())
        .spray_damage(DamageId(1))
        .magazine(9)
        .spray(spray)
        .magazine_fields(magazine)
        .reload(reload);
    assert_eq!(records(&sets(&flamer)), ["WeaponMagazine 9", "SprayWeapon 8", "WeaponMagazine 1", "WeaponReload 2"]);
    let throwing = settings::Throwable { count_from_supply: Some(12), ..settings::Throwable::BASE };
    let grenade = ThrowableBuilder::new(ItemId(1), unit()).starting(10).capacity(11).throwing(throwing);
    assert_eq!(records(&sets(&grenade)), ["Throwable 10", "Throwable 11", "Throwable 12"]);
    let hatchet = MeleeWeaponBuilder::new(ItemId(1), unit()).stamina_cost(0.5);
    assert_eq!(records(&sets(&hatchet)), ["MeleeWeapon 0.5"]);
}

#[test]
fn a_weapon_that_does_not_fit_its_kind_is_an_error() {
    let unit = || Resource::new("a/built");
    let calls = in_init(|hf| {
        let refused = |weapon: &dyn Weapon| match hf.add(weapon).unwrap_err() {
            Error::Invalid { reason, .. } => reason.text(),
            error => panic!("{error}"),
        };
        let gun = || GunBuilder::new(ItemId(1), unit());
        assert!(refused(&gun().beam(BeamId(1))).contains("`kind::Beam`"));
        assert!(refused(&gun().arc(ArcId(1))).contains("`kind::Arc`"));
        assert!(refused(&gun().spray_damage(DamageId(1))).contains("`kind::Spray`"));
        let bolt = ProjectileId(1);
        assert!(refused(&BeamWeaponBuilder::new(ItemId(1), unit()).projectile(bolt)).contains("`kind::Gun`"));
        assert!(refused(&ArcWeaponBuilder::new(ItemId(1), unit()).projectile(bolt)).contains("`kind::Gun`"));
        assert!(refused(&ThrowableBuilder::new(ItemId(1), unit()).projectile(bolt)).contains("`kind::Gun`"));
        assert!(refused(&MeleeWeaponBuilder::new(ItemId(1), unit()).projectile(bolt)).contains("`kind::Gun`"));

        let fields = settings::ProjectileWeapon { projectile: Some(1), ..settings::ProjectileWeapon::BASE };
        assert!(refused(&gun().projectile(bolt).gun(fields)).starts_with("the projectile is set twice"));
        let handling = settings::WeaponData { recoil_climb_vertical: Some(1.0), ..settings::WeaponData::BASE };
        assert!(refused(&gun().recoil(0.0).handling(handling)).starts_with("the recoil is set twice"));
        let handling = settings::WeaponData { horizontal_spread: Some(1.0), ..settings::WeaponData::BASE };
        assert!(refused(&gun().spread(0.0).handling(handling)).starts_with("the spread is set twice"));
        let magazine = settings::WeaponMagazine { capacity: Some(1), ..settings::WeaponMagazine::BASE };
        assert!(refused(&gun().magazine(1).magazine_fields(magazine)).starts_with("the magazine's rounds"));
        let spray = SprayWeaponBuilder::new(ItemId(1), unit());
        assert!(refused(&spray.clone().magazine(1).magazine_fields(magazine)).starts_with("the magazine's rounds"));
        let damage = settings::SprayWeapon { damage: Some(1), ..settings::SprayWeapon::BASE };
        assert!(refused(&spray.spray_damage(DamageId(1)).spray(damage)).starts_with("the spray's damage"));
        let throwing = settings::Throwable { max_count: Some(1), ..settings::Throwable::BASE };
        let grenade = ThrowableBuilder::new(ItemId(1), unit());
        assert!(refused(&grenade.clone().capacity(1).throwing(throwing)).starts_with("how many there are"));
        assert!(hf.add(&grenade.starting(1).throwing(throwing)).is_ok());
    });
    assert_eq!(calls.iter().filter(|call| call.starts_with("add_")).count(), 1);
}

#[test]
fn builders_pass_every_setting() {
    let calls = in_init(|hf| {
        let effect = Resource::new("emil/talon/flamer");
        let arc = ArcBuilder::new("arc", ArcId(1)).damage(damage::LAS58_TALON).range(30.0).max_split(2);
        let blast = ExplosionBuilder::new("blast", explosion::R36_ERUPTOR_IMPACT)
            .arc(hf.add(&arc).unwrap())
            .inner_radius(1.0)
            .outer_radius(2.0)
            .shockwave_radius(3.0)
            .shrapnel_count(4);
        let blast = hf.add(&blast).unwrap();
        let shell = ProjectileBuilder::new("other:shell", ProjectileId(9))
            .impact(blast)
            .expiry(ExplosionId(3))
            .looks_like(ProjectileId(8))
            .flight_effect(effect)
            .lifetime(Duration::from_millis(1500));
        hf.add(&shell).unwrap();
        hf.add(&BeamBuilder::new("ray", BeamId(1)).radius(0.5)).unwrap();
    });
    assert_eq!(
        calls,
        [
            format!("add_arc: arc of 1 damage {}", damage::LAS58_TALON.0),
            format!("add_explosion: blast of {} damage 0 radii 1 2 3 arc 1001", explosion::R36_ERUPTOR_IMPACT.0),
            "add_projectile: other:shell of 9 damage 0 look 8 effects 0 f3ad66a8c05fbe80 explosions 1002 3".to_owned(),
            "set 1003 ProjectileSettings +52 = 1.5".to_owned(),
            "add_beam: ray of 1 damage 0 size 0.5 0".to_owned(),
        ]
    );

    // HellForge has the rows of explosions and arcs only now.
    CALLS.take();
    for (raw, callback, user) in READY.take() {
        // SAFETY: the crate's callback with its own `user`.
        unsafe { callback.unwrap()(raw, sys::HF_EVENT_PROJECTILES_READY, user) }
    }
    assert_eq!(
        CALLS.take(),
        ["set 1001 ArcSettings +8 = 30", "set 1001 ArcSettings +32 = 2", "set 1002 ExplosionSettings +80 = 4",]
    );
}

#[test]
fn damage_without_a_base_sets_every_field() {
    let calls = in_init(|hf| {
        let fire = DamageBuilder::new("fire")
            .standard_damage(250)
            .armor_penetration([4, 4, 3, 0])
            .status_1((status::FIRE, 1.5))
            .status_2((status::GAS, 2.0));
        hf.add(&fire).unwrap();
    });
    let bullet = damage::AR23_LIBERATOR_AND_3_OTHERS.0;
    let sets = [
        // Damage to ordinary and durable parts, and armour penetration.
        "+4 = 250",
        "+8 = 0",
        "+12 = 4",
        "+16 = 4",
        "+20 = 3",
        "+24 = 0",
        // Demolition, stagger and push.
        "+28 = 0",
        "+32 = 0",
        "+36 = 0",
        // The empty statuses from the last, then the used ones from the first.
        "+68 = 0",
        "+72 = 0",
        "+60 = 0",
        "+64 = 0",
        "+44 = 5",
        "+48 = 1.5",
        "+52 = 42",
        "+56 = 2",
    ];
    assert_eq!(calls[0], format!("add_damage: fire of {bullet} x1"));
    assert_eq!(calls[1..], sets.map(|set| format!("set 1001 DamageInfo {set}")));
}

#[test]
fn what_hellforge_would_change_without_a_word_is_an_error() {
    let calls = in_init(|hf| {
        let reason = |error| match error {
            Error::Invalid { reason, .. } => reason.text(),
            error => panic!("{error}"),
        };
        let damage = |builder: DamageBuilder| reason(hf.add(&builder).unwrap_err());
        let new = || DamageBuilder::new("it");
        assert_eq!(damage(new()), "a damage type needs a base or its standard damage");
        assert_eq!(
            damage(new().standard_damage(1).scale(2.0)),
            "the scale multiplies a base's damage, and there is no base"
        );
        for scale in [0.0, -1.0, 1001.0, f32::NAN] {
            assert_eq!(damage(new().base(DamageId(1)).scale(scale)), "the scale is above 0 and at most 1000");
        }
        assert!(damage(new().standard_damage(1).status_2((status::GAS, 1.0))).contains("fill them from the first"));

        // The mod's id goes before the name, and both have to fit.
        let named = |length| hf.add(&DamageBuilder::new("a".repeat(length)).base(DamageId(1)));
        assert_eq!(reason(named(123).unwrap_err()), "the name is too long for HellForge");
        assert!(named(122).is_ok());

        let beam = BeamBuilder::new("ray", BeamId(1)).length(0.0);
        assert!(reason(hf.add(&beam).unwrap_err()).starts_with("a size is above 0"));
        let weapon = WeaponBuilder::new(ItemId(1), Resource::new("a/gun")).description("It has no name.");
        assert!(reason(hf.add(&weapon).unwrap_err()).contains("only with a name"));
    });
    assert_eq!(calls.len(), 1);
}

#[test]
fn an_older_hellforge_is_an_error_before_anything_is_added() {
    let unsupported = |has, call, needs| Error::Unsupported { call, needs, has };
    let weapon = || WeaponBuilder::new(ItemId(1), Resource::new("a/gun"));
    for (needs, weapon) in [
        (2, weapon()),
        (3, weapon().projectile(own(&Bolt))),
        (6, weapon().handling(settings::WeaponData::BASE)),
        (16, weapon().own_records(true)),
        (17, weapon().beam(BeamId(1)).projectile(own(&Bolt))),
        (20, weapon().spray_damage(own(&HeavyBolt)).beam(BeamId(1))),
        #[cfg(feature = "nightly")]
        (23, weapon().ammunition(AttachmentId(1)).projectile(own(&Bolt))),
    ] {
        load_with(needs - 1, |hf| {
            assert_eq!(hf.add(&weapon).unwrap_err(), unsupported(needs - 1, "add_weapon", needs));
            Err("done".into())
        });
    }
    load_with(5, |hf| {
        assert_eq!(hf.add(&HeavyBolt).unwrap_err(), unsupported(5, "set_field", 6));
        assert_eq!(hf.add(&Bolt).unwrap_err(), unsupported(5, "add_projectile", 6));
        let shell = ProjectileBuilder::new("shell", projectile::LAS58_TALON);
        hf.add(&shell)?;
        assert_eq!(hf.add(&shell.impact(ExplosionId(1))).unwrap_err(), unsupported(5, "add_projectile", 17));
        Err("done".into())
    });
    assert_eq!(CALLS.take().len(), 1);
}

struct Heavy;

impl EntityDef for Heavy {
    type Kind = kind::Sentry;
    const BASE: SentryId = SentryId::new(0xa);
    const TITLE: Option<&'static str> = Some("Heavy Sentry");
    const DESIGNATION: Option<&'static str> = Some("A/MG-101");
    set_fields! { Health { constitution: Some(3) } }

    fn tune(hf: &Mod<Init>, entity: ResourceId) -> Result<(), Error> {
        hf.set(entity, Health::HEALTH, 900)
    }
}

impl SentryDef for Heavy {
    const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));
    const FIRE_RATE: Option<f32> = Some(400.0);
    const MAGAZINE: Option<u32> = Some(300);
    const SPREAD: Option<f32> = Some(5.0);
    const GUN: Option<settings::ProjectileWeapon> =
        Some(settings::ProjectileWeapon { fire_rate: [Some(200.0), None, None], ..settings::ProjectileWeapon::BASE });
}

struct CallHeavy;

impl StratagemDef for CallHeavy {
    type Kind = kind::Sentry;
    const NAME: &'static str = "heavy";
    const BASE: StratagemId = StratagemId(121);
    code! { Down, Up, Right, Left }
}

impl SentryStratagemDef for CallHeavy {
    const SENTRY: Use<SentryId> = own(&Heavy);
}

const HELLPOD: &str = "73f8498bffdcf415";

#[test]
fn a_stratagem_brings_its_sentry_with_all_its_settings() {
    let calls = in_init(|hf| {
        let call = hf.add(&CallHeavy).unwrap();
        assert_eq!(hf.id_of(&CallHeavy), Some(call));
        // As any entity, it is the same one.
        assert_eq!(hf.id_of(&Heavy), Some(ResourceId::new(1003)));
        assert_eq!(hf.add(&Heavy), Ok(ResourceId::new(1003)));
        assert_eq!(hf.add_entity(&Heavy), Ok(SentryId::new(1003)));
    });
    let magazine = |offset: usize, value: u32| format!("set 1003 WeaponMagazineComponentData +{offset} = {value}");
    let gun = |offset: usize, value: u32| format!("set 1003 ProjectileWeaponComponentData +{offset} = {value}");
    let mut expected =
        vec!["add_entity: Heavy of a unit - model 0 own 0 text A/MG-101|Heavy Sentry|-".to_owned(), gun(0, 1002)];
    // Every round of the magazine, and the first.
    expected.extend((0..33).map(|round| magazine(4 + 4 * round, 1002)));
    expected.extend([
        gun(8, 400),
        magazine(136, 300),
        "set 1003 WeaponDataComponentData +84 = 5".to_owned(),
        "set 1003 WeaponDataComponentData +88 = 5".to_owned(),
        gun(4, 200),
        // The fields of any component, and `tune` last.
        "set 1003 HealthComponentData +24 = 3".to_owned(),
        "set 1003 HealthComponentData +0 = 900".to_owned(),
        format!(
            "add_stratagem: heavy of 121 text -|- code DURL icon - cooldown 0 uses 0 payload [3eb, {HELLPOD}] package 0 \
             item 0 category 0 beam 0 flags 102 editor 0 heading 0 at 0"
        ),
    ]);
    // After the damage and the projectile.
    assert_eq!(calls[4..], expected);
}

#[test]
fn an_entity_of_any_kind_carries_others() {
    struct Turret;
    impl EntityDef for Turret {
        type Kind = kind::Any;
        const BASE: ResourceId = entity::PELICAN_TURRET;
        remove_tags! { tag::NO_KILL_CREDIT }
    }
    struct Pelican;
    impl EntityDef for Pelican {
        type Kind = kind::Any;
        const BASE: ResourceId = entity::PELICAN_TRANSPORT;
        const NAME: Option<&'static str> = Some("bird");
        const MODEL_FROM: Option<ResourceId> = Some(entity::PELICAN_GUNSHIP);
        mounts! { 0: own(&Turret), 1: own(&Heavy) }
    }
    let calls = in_init(|hf| {
        hf.add(&Pelican).unwrap();
        hf.set_projectile(ResourceId::new(5), own(&Bolt)).unwrap();
    });
    let calls: Vec<_> = calls.iter().filter(|call| !call.starts_with("set ")).collect();
    assert_eq!(calls[1], &format!("tag 1001 {:x} 0", tag::NO_KILL_CREDIT.0));
    let (base, model) = (entity::PELICAN_TRANSPORT.get(), entity::PELICAN_GUNSHIP.get());
    assert_eq!(
        calls[5..],
        [
            &format!("add_entity: bird of {base:x} unit - model {model:x} own 0 text -|-|-"),
            "mount 1005 0 1001",
            "mount 1005 1 1004"
        ]
    );
}

#[test]
fn an_entity_can_have_parts_of_others() {
    /// Implemented for an entity without a base, whose own part is added first.
    struct Whole;
    impl EntityDef for Whole {
        type Kind = kind::Parts;
        const BASE: NoBase = NoBase;
        parts! { Unit: vanilla(ResourceId::new(0xa)), 52, WeaponMagazine: own(&Heavy) }
    }
    let calls = in_init(|hf| {
        hf.add(&Whole).unwrap();
        let part = Part::of::<fields::Behavior>(ResourceId::new(0xb).into());
        hf.add(&EntityBuilder::new("copy", ResourceId::new(1)).parts([part])).unwrap();
    });
    let added: Vec<_> = calls.iter().filter(|call| call.starts_with("add_entity: ")).collect();
    let parts = "UnitComponentData<a #52<0 WeaponMagazineComponentData<3eb"; // 1003: after its damage and its round
    assert_eq!(added[1], &format!("add_entity: Whole of 0 unit - model 0 own 0 text -|-|- {parts}"));
    assert_eq!(added[2], "add_entity: copy of 1 unit - model 0 own 0 text -|-|- BehaviorComponentData<b");
}

#[test]
fn an_entity_that_carries_itself_is_an_error() {
    struct Outer;
    impl EntityDef for Outer {
        type Kind = kind::Any;
        const BASE: ResourceId = ResourceId::new(1);
        mounts! { 0: own(&Inner) }
    }
    struct Inner;
    impl EntityDef for Inner {
        type Kind = kind::Any;
        const BASE: ResourceId = ResourceId::new(1);
        mounts! { 0: own(&Outer) }
    }
    let calls = in_init(|hf| {
        for _ in 0..2 {
            let error = hf.add(&Outer).unwrap_err();
            assert!(matches!(error, Error::Invalid { reason: InvalidReason::UsesItself, .. }), "{error}");
        }
    });
    assert_eq!(calls, [""; 0]);
}

struct Gatling;
impl EntityDef for Gatling {
    type Kind = kind::PelicanTurret;
    const BASE: PelicanTurretId = PelicanTurretId::new(0xb);
}
impl PelicanTurretDef for Gatling {
    const PROJECTILE: Option<Use<ProjectileId>> = Some(vanilla(ProjectileId(5)));
    const FIRE_RATE: Option<f32> = Some(1600.0);
    const MAGAZINE: Option<u32> = Some(2000);
    const RESERVE_ROUNDS: Option<u32> = Some(3000);
    const SPREAD: Option<f32> = Some(15.0);
    const RECOIL: Option<f32> = Some(0.0);
}

struct Support;
impl EntityDef for Support {
    type Kind = kind::Pelican;
    const BASE: PelicanId = PelicanId::new(0xa);
}
impl PelicanDef for Support {
    const TURRET: Option<Use<PelicanTurretId>> = Some(own(&Gatling));
    const HOLD: Option<Duration> = Some(Duration::from_secs(90));
    const ORBIT: Option<Orbit> = Some(Orbit { radius: 40.0, height: 60.0 });
    const FACE_TARGET: Option<bool> = Some(true);
}

struct CallSupport;
impl StratagemDef for CallSupport {
    type Kind = kind::Pelican;
    const NAME: &'static str = "support";
    const BASE: StratagemId = StratagemId(27);
}
impl PelicanStratagemDef for CallSupport {
    const PELICAN: Use<PelicanId> = own(&Support);
}

const TRANSPORT: u32 = sys::HF_BEHAVIOUR_PELICAN_TRANSPORT;
const TURRET: u32 = sys::HF_BEHAVIOUR_PELICAN_TURRET;

#[test]
fn a_stratagem_brings_its_pelican_and_the_turret() {
    let calls = in_init(|hf| {
        hf.add(&CallSupport).unwrap();
    });
    let calls: Vec<_> = calls.iter().filter(|call| !call.contains("WeaponMagazine")).collect();
    assert_eq!(
        calls,
        [
            // The burst is the game's, as 0 would be without a pause.
            &format!("behaviour of {TURRET} hold 0 orbit 0 0 face 0 burst 0.5 reserve 3000 aim 0"),
            "add_entity: Gatling of b unit - model 0 own 0 text -|-|- behaviour 695",
            "set 1001 ProjectileWeaponComponentData +0 = 5",
            "set 1001 ProjectileWeaponComponentData +8 = 1600",
            "set 1001 WeaponDataComponentData +84 = 15",
            "set 1001 WeaponDataComponentData +88 = 15",
            "set 1001 WeaponDataComponentData +0 = 0",
            "set 1001 WeaponDataComponentData +4 = 0",
            "set 1001 WeaponDataComponentData +28 = 0",
            "set 1001 WeaponDataComponentData +32 = 0",
            &format!("behaviour of {TRANSPORT} hold 90 orbit 40 60 face 1 burst 0 reserve 0 aim 0"),
            "add_entity: Support of a unit - model 0 own 0 text -|-|- behaviour 696",
            "mount 1002 0 1001",
            "add_stratagem: support of 27 text -|- code - icon - cooldown 0 uses 0 payload [0, 3ea] package 0 item 0 \
             category 0 beam 0 flags 0 editor 0 heading 0 at 0",
        ]
    );
}

#[test]
fn pelicans_with_the_same_flight_share_a_behaviour() {
    let pelican = |name| PelicanBuilder::new(name, PelicanId::new(1));
    let turret = |name| PelicanTurretBuilder::new(name, PelicanTurretId::new(2));
    let calls = in_init(|hf| {
        hf.add(&pelican("as the game's").face_target(false)).unwrap();
        hf.add(&pelican("one").hold(Duration::from_secs(30))).unwrap();
        let two: PelicanId =
            hf.add_entity(&pelican("two").hold(Duration::from_secs(30)).turret(PelicanTurretId::new(3))).unwrap();
        hf.add(&pelican("three").hold(Duration::from_secs(31))).unwrap();
        hf.add(&turret("bursts").burst(Burst::For(Duration::from_secs(2))).aim_height(0.5)).unwrap();
        hf.add(&turret("always").burst(Burst::WhileTargeting)).unwrap();
        let call = PelicanStratagemBuilder::new("call", StratagemId(27), two).cargo(ResourceId::new(9));
        hf.add(&call).unwrap();
    });
    let entity = |name: &str, base, behaviour| {
        format!("add_entity: {name} of {base} unit - model 0 own 0 text -|-|-{behaviour}")
    };
    assert_eq!(
        calls[..11],
        [
            entity("as the game's", 1, ""),
            format!("behaviour of {TRANSPORT} hold 30 orbit 0 0 face 0 burst 0 reserve 0 aim 0"),
            entity("one", 1, " behaviour 695"),
            entity("two", 1, " behaviour 695"),
            "mount 1003 0 3".to_owned(),
            format!("behaviour of {TRANSPORT} hold 31 orbit 0 0 face 0 burst 0 reserve 0 aim 0"),
            entity("three", 1, " behaviour 696"),
            format!("behaviour of {TURRET} hold 0 orbit 0 0 face 0 burst 2 reserve 0 aim 0.5"),
            entity("bursts", 2, " behaviour 697"),
            format!("behaviour of {TURRET} hold 0 orbit 0 0 face 0 burst 0 reserve 0 aim 0"),
            entity("always", 2, " behaviour 698"),
        ]
    );
    assert!(calls[11].contains(" payload [9, 3eb] "));

    // A behaviour that is refused comes before the entity.
    REFUSED.set("add_behaviour");
    let calls = in_init(|hf| {
        assert!(matches!(
            hf.add(&pelican("one").hold(Duration::from_secs(30))),
            Err(Error::Refused { call: "add_behaviour", .. })
        ));
    });
    REFUSED.set("");
    assert_eq!(calls, [""; 0]);
}

#[test]
fn pelicans_that_hellforge_would_change_are_errors() {
    let calls = in_init(|hf| {
        let reason = |error| match error {
            Error::Invalid { reason, .. } => reason.text(),
            error => panic!("{error}"),
        };
        let pelican = |builder: PelicanBuilder| reason(hf.add(&builder).unwrap_err());
        let new = || PelicanBuilder::new("it", PelicanId::new(1));
        for hold in [Duration::ZERO, Duration::from_millis(600_001)] {
            assert!(pelican(new().hold(hold)).contains("at most 600"));
        }
        let orbit = Orbit { radius: 40.0, height: 60.0 };
        assert!(pelican(new().orbit(orbit)).contains("set how long"));
        assert!(pelican(new().face_target(true)).contains("set how long"));
        for orbit in [Orbit { radius: 0.0, ..orbit }, Orbit { height: 0.0, ..orbit }, Orbit { radius: 201.0, ..orbit }]
        {
            assert!(pelican(new().hold(Duration::from_secs(9)).orbit(orbit)).contains("at most 200"));
        }
        let mounts = [Mount::new(1, ResourceId::new(1).into()), Mount::new(0, ResourceId::new(2).into())];
        assert!(
            pelican(new().turret(PelicanTurretId::new(3)).mounts(mounts))
                .starts_with("the Pelican's turret is set twice")
        );

        let turret = |builder: PelicanTurretBuilder| reason(hf.add(&builder).unwrap_err());
        let new = || PelicanTurretBuilder::new("it", PelicanTurretId::new(1));
        for time in [Duration::ZERO, Duration::from_secs(61)] {
            assert!(turret(new().burst(Burst::For(time))).contains("at most 60 "));
        }
        assert!(turret(new().reserve_rounds(100_001)).contains("at most 100000"));
        assert!(turret(new().aim_height(5.1)).contains("at most 5 "));
        assert!(turret(new().magazine(2048)).contains("1 to 2047"));
        let handling = settings::WeaponData { recoil_drift_vertical: Some(1.0), ..settings::WeaponData::BASE };
        assert!(turret(new().recoil(0.0).handling(handling)).starts_with("the recoil is set twice"));

        let call = PelicanStratagemBuilder::new("it", StratagemId(1), PelicanId::new(1));
        let call = call.payload(Payload::direct(ResourceId::new(1).into()));
        assert!(reason(hf.add(&call).unwrap_err()).contains("only one of `kind::Any`"));
    });
    assert_eq!(calls, [""; 0]);
}

#[test]
fn stratagems_pass_every_setting() {
    struct Experimental;
    impl HeadingDef for Experimental {
        const NAME: &'static str = "experimental";
        const TITLE: &'static str = "Experimental";
        const ORDER: Option<i32> = Some(-2);
    }
    let calls = in_init(|hf| {
        let pelican = EntityBuilder::new("pelican", entity::PELICAN_TRANSPORT).unit(Resource::new("a/pelican"));
        let pelican = hf.add(&pelican).unwrap();
        let mut call = StratagemBuilder::new("call", stratagem::EXO45_PATRIOT)
            .title("Bird")
            .description("It flies.")
            .heading(own(&Experimental))
            .order(4)
            .code([Direction::Left])
            .payload(Payload::pelican(pelican.into()))
            .icon(Resource::new("a/icon"))
            .cooldown(Duration::from_millis(9500))
            .uses(Uses::Unlimited)
            .category(Category::Supply)
            .beacon(Beacon::Blue)
            .traits(Traits::VEHICLE | Traits::CARGO)
            .loads_item(ItemId(0xb))
            .package(Package::None)
            .editor_page(StratagemId(7))
            .editor_entities([EditorEntity::new(pelican.into(), entity::PELICAN_TRANSPORT)]);
        hf.add(&call).unwrap();
        call = StratagemBuilder::new("other", StratagemId(1)).uses(Uses::times(3)).package(Package::Id(PackageId(0xf)));
        for payload in [
            Payload::direct(ResourceId::new(5).into()),
            Payload::hellpod(ResourceId::new(5).into()),
            Payload::pelican_with(ResourceId::new(6).into(), ResourceId::new(5).into()),
        ] {
            call = call.payload(payload);
            hf.add(&call).unwrap();
        }
    });
    assert_eq!(calls[1], "add_stratagem_category: experimental Experimental at -2");
    assert_eq!(
        calls[2],
        format!(
            "add_stratagem: call of {} text Bird|It flies. code L icon a/icon cooldown 9.5 uses -1 payload [0, 3e9] package \
             ffffffffffffffff item b category 3 beam 2 flags 220 editor 7 heading 1002 at 4",
            stratagem::EXO45_PATRIOT.0
        )
    );
    for (call, payload) in calls[3..].iter().zip(["[5]", &format!("[5, {HELLPOD}]"), "[5, 6]"]) {
        assert!(call.contains(&format!("uses 3 payload {payload} package f ")), "{call}");
    }
}

#[test]
fn builders_and_the_mods_own_types_can_be_sentries() {
    /// Implemented by hand, with the kind.
    struct Scaled(f32);
    impl Entity for Scaled {
        fn base(&self) -> Option<ResourceId> {
            sentry::AG16_GATLING.into()
        }
        fn kind(&self) -> EntityView<'_> {
            EntityView::Sentry(self)
        }
    }
    impl Sentry for Scaled {
        fn fire_rate(&self) -> Option<f32> {
            Some(100.0 * self.0)
        }
    }
    let calls = in_init(|hf| {
        let built = SentryBuilder::new("built", sentry::AG16_GATLING).own_records(true).fire_rate(100.0).health(5);
        let entities: [Box<dyn Entity>; 3] = [Box::new(Scaled(3.0)), Box::new(built), Box::new(Heavy)];
        for entity in &entities[..2] {
            hf.add(&**entity).unwrap();
        }
        assert!(matches!(entities[2].kind(), EntityView::Sentry(heavy) if heavy.magazine() == Some(300)));
        let call = SentryStratagemBuilder::new("call", StratagemId(121), SentryId::new(1002)).traits(Traits::GAS);
        hf.add(&call).unwrap();
    });
    assert!(calls[0].starts_with("add_entity: Scaled of "), "{calls:?}");
    assert_eq!(calls[1], "set 1001 ProjectileWeaponComponentData +8 = 300");
    assert!(calls[2].contains(" own 1 "), "{calls:?}");
    assert_eq!(calls[3..5], ["set 1002 ProjectileWeaponComponentData +8 = 100", "set 1002 HealthComponentData +0 = 5"]);
    assert!(calls[5].contains(&format!("payload [3ea, {HELLPOD}]")) && calls[5].contains("flags 400 "), "{calls:?}");
}

#[test]
fn stratagems_and_entities_that_hellforge_would_change_are_errors() {
    let calls = in_init(|hf| {
        let reason = |error| match error {
            Error::Invalid { reason, .. } => reason.text(),
            error => panic!("{error}"),
        };
        let entity = |builder: EntityBuilder| reason(hf.add(&builder).unwrap_err());
        let new = || EntityBuilder::new("it", ResourceId::new(1));
        assert!(entity(new().title("a".repeat(192))).contains("too long"));
        assert!(entity(new().unit(Resource::new("a/b")).model_from(ResourceId::new(2))).contains("not both"));
        assert!(entity(new().mounts([Mount::new(5, ResourceId::new(2).into())])).contains("slots 0 to 4"));

        assert!(reason(hf.add(&PartsBuilder::new("it", [])).unwrap_err()).contains("1 to 128"));
        assert!(entity(new().parts([])).contains("1 to 128"));
        assert!(entity(new().parts([Part::numbered(1); 129])).contains("1 to 128"));
        let part = Part::of::<fields::Unit>(ResourceId::new(1).into());
        assert!(entity(new().parts([part, Part::numbered(1), part])).contains("the same component"));

        let sentry = |builder: SentryBuilder| reason(hf.add(&builder).unwrap_err());
        let new = || SentryBuilder::new("it", SentryId::new(1));
        for rounds in [0, 2048] {
            assert!(sentry(new().magazine(rounds)).contains("1 to 2047"));
        }
        let mut gun = settings::ProjectileWeapon::BASE;
        gun.fire_rate[1] = Some(1.0);
        assert!(sentry(new().fire_rate(1.0).gun(gun)).starts_with("the fire rate is set twice"));
        let mut magazine = settings::WeaponMagazine::BASE;
        magazine.pattern[31] = Some(1);
        let twice = sentry(new().projectile(ProjectileId(1)).magazine_fields(magazine));
        assert!(twice.starts_with("the projectile is set twice"));
        let handling = settings::WeaponData { vertical_spread: Some(1.0), ..settings::WeaponData::BASE };
        assert!(sentry(new().spread(1.0).handling(handling)).starts_with("the spread is set twice"));
        let health = settings::Health { health: Some(1), ..settings::Health::BASE };
        assert!(sentry(new().health(1).health_fields(health)).starts_with("the health is set twice"));

        let call = |builder: StratagemBuilder| reason(hf.add(&builder).unwrap_err());
        let new = || StratagemBuilder::new("it", StratagemId(1));
        assert!(call(new().code([])).contains("1 to 9"));
        assert!(call(new().code([Direction::Up; 10])).contains("1 to 9"));
        for cooldown in [Duration::ZERO, Duration::from_secs(3601)] {
            assert!(call(new().cooldown(cooldown)).contains("at most 3600"));
        }
        let page = EditorEntity::new(ResourceId::new(1).into(), ResourceId::new(2));
        assert!(call(new().editor_entities([page; 9])).contains("at most 8"));
        let payload = Payload::direct(ResourceId::new(1).into());
        let sentry = SentryStratagemBuilder::new("it", StratagemId(1), SentryId::new(1)).payload(payload);
        assert!(reason(hf.add(&sentry).unwrap_err()).contains("only one of `kind::Any`"));
        assert_eq!(reason(hf.add(&HeadingBuilder::new("it", "")).unwrap_err()), "the title is empty");
    });
    assert_eq!(calls, [""; 0]);
}

struct Seconds;
impl CountdownDef for Seconds {
    const HOLD: Duration = Duration::from_secs(10);
    const START_SOUND: Option<SoundId> = Some(SoundId(1));
    const SECOND_SOUND: Option<SoundId> = Some(SoundId(2));
    const END_SOUND: Option<SoundId> = Some(SoundId(3));
    const SOUND_PACKAGE: Option<Package> = Some(Package::Id(PackageId(0xc)));
}

struct Blast;
impl ExplosionDef for Blast {
    const BASE: ExplosionId = ExplosionId(293);
}

struct Missile;
impl EntityDef for Missile {
    type Kind = kind::SiloMissile;
    const BASE: SiloMissileId = SiloMissileId::new(0xa);
}
impl SiloMissileDef for Missile {
    const EXPLOSION: Option<Use<ExplosionId>> = Some(own(&Blast));
    const IMPACT: Option<Use<ExplosionId>> = Some(vanilla(ExplosionId(8)));
    const EXPLOSIVE: Option<settings::Explosive> =
        Some(settings::Explosive { arming_delay: Some(2.0), ..settings::Explosive::BASE });
}

struct Remote;
impl EntityDef for Remote {
    type Kind = kind::SiloRemote;
    const BASE: SiloRemoteId = SiloRemoteId::new(0xb);
}
impl SiloRemoteDef for Remote {
    const COUNTDOWN: Option<Use<CountdownId>> = Some(own(&Seconds));
}

struct Shredder;
impl EntityDef for Shredder {
    type Kind = kind::Silo;
    const BASE: SiloId = SiloId::new(0xc);
}
impl SiloDef for Shredder {
    const MISSILE: Option<Use<SiloMissileId>> = Some(own(&Missile));
    const REMOTE: Option<Use<SiloRemoteId>> = Some(own(&Remote));
    const RACK: Option<settings::HellpodRack> =
        Some(settings::HellpodRack { slot2_item: Some(9), ..settings::HellpodRack::BASE });
}

struct CallShredder;
impl StratagemDef for CallShredder {
    type Kind = kind::Silo;
    const NAME: &'static str = "shredder";
    const BASE: StratagemId = StratagemId(89);
}
impl SiloStratagemDef for CallShredder {
    const SILO: Use<SiloId> = own(&Shredder);
}

#[test]
fn a_stratagem_brings_its_silo_and_all_in_it() {
    let calls = in_init(|hf| {
        hf.add(&CallShredder).unwrap();
    });
    assert_eq!(
        calls,
        [
            "add_explosion: Blast of 293 damage 0 radii 0 0 0 arc 0",
            "add_entity: Missile of a unit - model 0 own 0 text -|-|-",
            "set 1002 ExplosiveComponentData +36 = 1001",
            "set 1002 ExplosiveComponentData +40 = 8",
            "set 1002 ExplosiveComponentData +8 = 2",
            "add_ability: of 0 hold 10 sounds [1, 2, 3] package c flags 1",
            "add_entity: Remote of b unit - model 0 own 0 text -|-|-",
            "set 1004 AbilityWeaponComponentData +0 = 1003",
            "set 1004 AbilityWeaponComponentData +40 = 1003",
            "add_entity: Shredder of c unit - model 0 own 0 text -|-|-",
            "set 1005 HellpodRackComponentData +0 = 1002",
            "set 1005 HellpodRackComponentData +64 = 1004",
            "set 1005 HellpodRackComponentData +128 = 9",
            "add_stratagem: shredder of 89 text -|- code - icon - cooldown 0 uses 0 payload [3ed, fbe75ec44e7c9a50] \
             package 0 item 0 category 0 beam 0 flags 0 editor 0 heading 0 at 0",
        ]
    );
}

#[test]
fn builders_make_silos_and_abilities() {
    let calls = in_init(|hf| {
        let countdown =
            hf.add(&CountdownBuilder::new(Duration::from_millis(500)).sound_package(Package::None)).unwrap();
        let ability =
            hf.add(&AbilityBuilder::new(AbilityId(2088), Duration::from_secs(600)).end_sound(SoundId(4))).unwrap();
        assert_eq!((countdown, ability), (CountdownId(1001), AbilityId(1002)));
        hf.add(&SiloRemoteBuilder::new("remote", SiloRemoteId::new(1)).countdown(countdown)).unwrap();
        hf.add(&SiloMissileBuilder::new("missile", SiloMissileId::new(2)).explosion(ExplosionId(5))).unwrap();
        hf.add(&SiloBuilder::new("silo", SiloId::new(3)).remote(SiloRemoteId::new(1003))).unwrap();
        hf.add(&SiloStratagemBuilder::new("call", StratagemId(89), SiloId::new(1005))).unwrap();
    });
    assert_eq!(calls[0], "add_ability: of 0 hold 0.5 sounds [0, 0, 0] package 0 flags 1");
    assert_eq!(calls[1], "add_ability: of 2088 hold 600 sounds [0, 0, 4] package 0 flags 0");
    assert_eq!(calls[4], "set 1003 AbilityWeaponComponentData +40 = 1001");
    assert_eq!(calls[6], "set 1004 ExplosiveComponentData +36 = 5");
    assert_eq!(calls[8], "set 1005 HellpodRackComponentData +64 = 1003");
    assert!(calls[9].contains(" payload [3ed, fbe75ec44e7c9a50] ") && calls.len() == 10, "{calls:?}");
}

#[test]
fn silos_and_abilities_that_hellforge_would_refuse_are_errors() {
    let calls = in_init(|hf| {
        fn reason<Id: std::fmt::Debug>(hf: &Mod<Init>, content: &impl Content<Id>) -> &'static str {
            match hf.add(content).unwrap_err() {
                Error::Invalid { reason, .. } => reason.text(),
                error => panic!("{error}"),
            }
        }
        let hold = Duration::from_millis(600_001);
        assert!(reason(hf, &CountdownBuilder::new(hold)).contains("at most 600"));
        assert!(reason(hf, &AbilityBuilder::new(AbilityId(1), hold)).contains("at most 600"));
        for base in [0, 2868] {
            assert!(reason(hf, &AbilityBuilder::new(AbilityId(base), Duration::ZERO)).contains("1 to 2867"));
        }
        let blast = settings::Explosive { impact_explosion: Some(1), ..settings::Explosive::BASE };
        let missile = SiloMissileBuilder::new("it", SiloMissileId::new(1)).explosive(blast).impact(ExplosionId(2));
        assert!(reason(hf, &missile).contains("set twice"));
        let rack = settings::HellpodRack { slot1_item: Some(1), ..settings::HellpodRack::BASE };
        assert!(
            reason(hf, &SiloBuilder::new("it", SiloId::new(1)).rack(rack).remote(own(&Remote))).contains("set twice")
        );
        let call = SiloStratagemBuilder::new("it", StratagemId(1), own(&Shredder));
        assert!(
            reason(hf, &call.payload(Payload::direct(ResourceId::new(1).into()))).contains("only one of `kind::Any`")
        );
    });
    assert_eq!(calls, [""; 0]);

    // A countdown that is refused comes before the remote.
    REFUSED.set("add_ability");
    let calls = in_init(|hf| {
        assert!(matches!(hf.add(&Remote), Err(Error::Refused { call: "add_ability", .. })));
    });
    REFUSED.set("");
    assert_eq!(calls, [""; 0]);
    CALLS.take();
    load_with(6, |hf| {
        let unsupported = Error::Unsupported { call: "add_ability", needs: 7, has: 6 };
        assert_eq!(hf.add(&Remote).unwrap_err(), unsupported);
        Err("done".into())
    });
    assert_eq!(CALLS.take(), [""; 0]);
}

#[test]
fn codes_that_clash_are_in_the_log() {
    use Direction::*;
    LOG.take();
    in_init(|hf| {
        for (name, code) in [("one", vec![Up, Down]), ("two", vec![Down, Up]), ("three", vec![Up, Down, Left])] {
            hf.add(&StratagemBuilder::new(name, StratagemId(1)).code(code)).unwrap();
        }
    });
    assert_eq!(LOG.take(), ["the stratagems \"one\" and \"three\" have codes that clash: UD and UDL"]);
}

#[test]
fn an_older_hellforge_is_an_error_before_an_entity_or_stratagem_is_added() {
    let unsupported = |has, call, needs| Error::Unsupported { call, needs, has };
    let entity = || EntityBuilder::new("it", ResourceId::new(1));
    for (needs, entity) in [
        (4, entity()),
        (6, entity().mounts([Mount::new(0, own(&Heavy))])),
        (7, entity().mounts([Mount::new(0, own(&Heavy))]).title("It")),
        (7, entity().own_records(true)),
        (17, entity().own_records(true).parts([Part::of::<fields::Unit>(own(&Heavy))])),
    ] {
        load_with(needs - 1, |hf| {
            assert_eq!(hf.add(&entity).unwrap_err(), unsupported(needs - 1, "add_entity", needs));
            Err("done".into())
        });
    }
    load_with(5, |hf| {
        let sentry = SentryBuilder::new("it", SentryId::new(1)).projectile(own(&Bolt));
        assert_eq!(hf.add(&sentry).unwrap_err(), unsupported(5, "add_entity", 6));
        Err("done".into())
    });
    let call = || SentryStratagemBuilder::new("it", StratagemId(1), own(&Heavy));
    for (needs, call) in
        [(4, call()), (7, call().editor_page(StratagemId(2))), (8, call().order(1).editor_page(StratagemId(2)))]
    {
        load_with(needs - 1, |hf| {
            assert_eq!(hf.add(&call).unwrap_err(), unsupported(needs - 1, "add_stratagem", needs));
            Err("done".into())
        });
    }
    assert_eq!(CALLS.take(), [""; 0]);
}

#[test]
fn no_entity_has_the_id_0() {
    assert_eq!(ResourceId::try_new(0), None);
    assert_eq!(PelicanId::try_new(7).map(PelicanId::get), Some(7));
}

#[test]
fn an_enemy_spawns_like_another_or_in_a_group() {
    struct Brute;
    impl EntityDef for Brute {
        type Kind = kind::Any;
        const BASE: ResourceId = entity::BILE_WARRIOR;
    }
    struct Beside;
    impl EnemyDef for Beside {
        const UNIT: Use<ResourceId> = own(&Brute);
        const LIKE: Option<ResourceId> = Some(ResourceId::new(0xa));
        const WEIGHT: Option<f32> = Some(0.5);
    }
    struct Grouped;
    impl EnemyDef for Grouped {
        const UNIT: Use<ResourceId> = own(&Brute);
        const GROUP: Option<Group> = Some(Group::own("brutes"));
        const FACTIONS: Option<Factions> = Some(Factions::TERMINIDS.and(Factions::ILLUMINATE));
        const COST: Option<f32> = Some(40.0);
        const LEVELS: Option<Levels> = Some(Levels::new(4..=10));
        with_tags! { DirectorTag::BUG_ACID, DirectorTag::SEAF }
    }
    let calls = in_init(|hf| {
        let beside = hf.add(&Beside).unwrap();
        assert_eq!((beside, hf.id_of(&Beside)), (EnemyId::new(1001), Some(beside)));
        assert_eq!(ResourceId::from(beside), hf.id_of(&Brute).unwrap());
        hf.add(&Grouped).unwrap();
        let mut weights = [0.0; 10];
        weights[9] = 2.0;
        let all = EnemyBuilder::new("all", ResourceId::new(5).into())
            .group(Group::SCAVENGER)
            .factions(Factions::AUTOMATONS)
            .cost(0.0)
            .weights(weights)
            .budget(8.0)
            .alive_cap(3)
            .size(Size::Largest)
            .always_loaded(true)
            .without_tags([DirectorTag::vanilla("New")])
            .packages([Package::Id(PackageId(0xf))]);
        hf.add(&all).unwrap();
    });
    let ones = [1.0f32; 10];
    assert_eq!(
        calls[1..],
        [
            format!(
                "add_enemy: Beside is 3e9 like a x0.5 factions 0 levels 0-0 group - {ones:?} cost 0 budget 0 cap 0 size 0 \
                 flags 0 with  without  packages [0, 0]"
            ),
            format!(
                "add_enemy: Grouped is 3e9 like 0 x1 factions 5 levels 4-10 group test:brutes {ones:?} cost 40 budget 0 \
                 cap 0 size 0 flags 0 with BugAcid,GM_SEAF without  packages [0, 0]"
            ),
            "add_enemy: all is 5 like 0 x1 factions 2 levels 0-0 group Scavenger [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, \
             0.0, 2.0] cost 0 budget 8 cap 3 size 3 flags 1 with  without New packages [f, 0]"
                .to_owned(),
        ]
    );
}

#[test]
fn enemies_that_hellforge_would_change_are_errors() {
    let calls = in_init(|hf| {
        let refuse = |builder: EnemyBuilder, why: &str| {
            let error = hf.add(&builder).unwrap_err();
            assert!(matches!(error, Error::Invalid { reason, .. } if reason.text().contains(why)), "{error}");
        };
        let new = || EnemyBuilder::new("it", ResourceId::new(1).into());
        let like = || new().like(ResourceId::new(2));
        let group = || new().group(Group::own("a")).factions(Factions::TERMINIDS).cost(1.0);
        refuse(new(), "needs another that it spawns like, or a group");
        refuse(like().group(Group::own("a")), "not both");
        refuse(like().size(Size::Heavy), "has only its factions");
        refuse(new().group(Group::own("a")).cost(1.0), "needs its factions and its cost");
        for weight in [0.0, 1001.0, f32::NAN] {
            refuse(like().weight(weight), "above 0 and at most 1000");
        }
        refuse(group().weights([0.0; 10]), "at some level");
        refuse(group().weights([-1.0; 10]), "0 to 1000");
        refuse(group().cost(f32::INFINITY), "0 to 100000");
        refuse(group().budget(0.0), "budget");
        refuse(group().alive_cap(0), "1 to 100000");
        refuse(group().with_tags([DirectorTag::SEAF; 5]), "at most 4");
        refuse(group().packages([Package::Id(PackageId(1)); 3]), "at most 2");
        refuse(group().packages([Package::None]), "`Package::None`");
        // With the mod's id before it.
        let long = "a".repeat(91).leak();
        refuse(group().group(Group::own(long)), "too long");
    });
    assert_eq!(calls, [""; 0]);
}

#[test]
fn mods_that_share_a_group_have_it_under_one_name() {
    const SHARED: Group = Group::of(OtherMod::new("me.arsenal", "Arsenal"), "brutes");
    let calls = in_init(|hf| {
        let enemy = EnemyBuilder::new("it", ResourceId::new(1).into()).group(SHARED).factions(Factions::TERMINIDS);
        hf.add(&enemy.cost(1.0)).unwrap();
        let members = Members::new([(SHARED, 2)]);
        hf.add(&EnemySquadBuilder::new("all", Factions::TERMINIDS, SquadKind::Patrol, members)).unwrap();
    });
    assert!(calls[0].contains(" group me.arsenal:brutes "), "{calls:?}");
    assert!(calls[1].contains(" of 2 me.arsenal:brutes "), "{calls:?}");
}

#[test]
fn an_enemy_that_is_refused_or_not_known_yet_is_an_error() {
    let enemy = || EnemyBuilder::new("it", own(&Heavy)).like(ResourceId::new(2));
    load_with(16, |hf| {
        let error = Error::Unsupported { call: "add_enemy", needs: 17, has: 16 };
        assert_eq!(hf.add(&enemy()).unwrap_err(), error);
        Err("done".into())
    });
    assert_eq!(CALLS.take(), [""; 0]);
    REFUSED.set("add_enemy");
    in_init(|hf| assert!(matches!(hf.add(&enemy()), Err(Error::Refused { call: "add_enemy", .. }))));
}

#[test]
fn a_squad_has_groups_of_the_game_and_of_the_mod() {
    struct Patrol;
    impl EnemySquadDef for Patrol {
        const FACTIONS: Factions = Factions::TERMINIDS;
        const KIND: SquadKind = SquadKind::Patrol;
        const MEMBERS: Members = Members::new([(Group::own("brutes"), 2), (Group::SCAVENGER, 30)]);
    }
    let calls = in_init(|hf| {
        let id = hf.add(&Patrol).unwrap();
        assert_eq!(hf.id_of(&Patrol), Some(id));
        let members = Members::new([(Group::TROOPER, 999); 8]);
        let all = EnemySquadBuilder::new("all", Factions::AUTOMATONS, SquadKind::Outpost, members)
            .levels(Levels::new(1..=3))
            .players(Players::new(2..=4))
            .weight(0.5)
            .cost(2.0)
            .with_tags([DirectorTag::BOT_AIR; 8]);
        hf.add(&all).unwrap();
        let refuse = |builder: EnemySquadBuilder, why: &str| {
            let error = hf.add(&builder).unwrap_err();
            assert!(matches!(error, Error::Invalid { reason, .. } if reason.text().contains(why)), "{error}");
        };
        let new = |count| {
            let members = Members::new([(Group::HUNTER, count), (Group::STALKER, 1)]);
            EnemySquadBuilder::new("it", Factions::TERMINIDS, SquadKind::Encounter, members)
        };
        refuse(new(32), "at most 32");
        refuse(new(1).weight(0.0), "weight");
        refuse(new(1).cost(101.0), "cost");
        refuse(new(1).with_tags([DirectorTag::SEAF; 9]), "at most 8");
    });
    assert_eq!(
        calls,
        [
            "add_enemy_squad: Patrol factions 1 kind 1 levels 0-0 players 0-0 x1 cost 1 of 2 test:brutes,30 Scavenger with "
                .to_owned(),
            format!(
                "add_enemy_squad: all factions 2 kind 3 levels 1-3 players 2-4 x0.5 cost 2 of {} with {}",
                ["999 Conscript"; 8].join(","),
                ["BotAir"; 8].join(",")
            ),
        ]
    );
}

#[test]
fn an_enemy_spawns_in_place_of_another() {
    struct Brute;
    impl EntityDef for Brute {
        type Kind = kind::Any;
        const BASE: ResourceId = entity::BILE_WARRIOR;
    }
    struct Always;
    impl EnemySwapDef for Always {
        const UNIT: Use<ResourceId> = vanilla(ResourceId::new(0xa));
        const REPLACEMENT: Use<ResourceId> = own(&Brute);
    }
    let calls = in_init(|hf| {
        hf.add(&Always).unwrap();
        let new =
            |name: &'static str| EnemySwapBuilder::new(name, ResourceId::new(1).into(), ResourceId::new(2).into());
        let all = new("all").factions(Factions::ILLUMINATE).tag(DirectorTag::SEAF).priority(9).budget(4.0).cost(0.5);
        hf.add(&all.levels(Levels::new(5..=9))).unwrap();
        hf.add(&new("highest").levels(Levels::new(5..=10))).unwrap();
        let refuse = |builder: EnemySwapBuilder, why: &str| {
            let error = hf.add(&builder).unwrap_err();
            assert!(matches!(error, Error::Invalid { reason, .. } if reason.text().contains(why)), "{error}");
        };
        refuse(EnemySwapBuilder::new("it", ResourceId::new(1).into(), ResourceId::new(1).into()), "two different");
        refuse(new("it").priority(1001), "priority");
        refuse(new("it").budget(0.0), "budget");
        refuse(new("it").cost(f32::NAN), "cost");
    });
    assert_eq!(
        calls[1..],
        [
            "add_enemy_swap: Always is 3e9 for a factions 0 tag - levels 0-0 priority 0 budget 0 cost 1",
            "add_enemy_swap: all is 2 for 1 factions 4 tag GM_SEAF levels 5-9 priority 9 budget 4 cost 0.5",
            // Level 10 is also for level 11.
            "add_enemy_swap: highest is 2 for 1 factions 0 tag - levels 5-100 priority 0 budget 0 cost 1",
        ]
    );
}

#[test]
fn squads_and_swaps_that_are_refused_are_errors() {
    let squad = || {
        let members = Members::new([(Group::HUNTER, 1)]);
        EnemySquadBuilder::new("it", Factions::TERMINIDS, SquadKind::Patrol, members)
    };
    let swap = || EnemySwapBuilder::new("it", ResourceId::new(1).into(), ResourceId::new(2).into());
    load_with(16, |hf| {
        assert!(matches!(hf.add(&squad()), Err(Error::Unsupported { call: "add_enemy_squad", needs: 17, has: 16 })));
        assert!(matches!(hf.add(&swap()), Err(Error::Unsupported { call: "add_enemy_swap", needs: 17, has: 16 })));
        Err("done".into())
    });
    REFUSED.set("add_enemy_squad");
    in_init(|hf| assert!(matches!(hf.add(&squad()), Err(Error::Refused { call: "add_enemy_squad", .. }))));
    REFUSED.set("add_enemy_swap");
    in_init(|hf| assert!(matches!(hf.add(&swap()), Err(Error::Refused { call: "add_enemy_swap", .. }))));
}

const LOOK: Resource<Texture> = Resource::new("me/mod/look");

#[test]
fn an_attachment_brings_the_weapons_it_is_for() {
    struct Drum;
    impl AttachmentDef for Drum {
        const BASE: AttachmentId = AttachmentId(0xBA);
        const WEAPONS: Weapons<WeaponId> = Weapons::new([own(&Rifle)]);
        const UNIT: Option<Resource<Unit>> = Some(Resource::new("me/mod/drum"));
        const TITLE: Option<&'static str> = Some("Drum");
        const DESCRIPTION: Option<&'static str> = Some("Round.");
    }
    let calls = in_init(|hf| {
        let drum = hf.add(&Drum).unwrap();
        assert_eq!(hf.add(&Drum), Ok(drum));
        let rifle = hf.add(&Rifle).unwrap();
        let weapons = Weapons::new([rifle.into(), rifle.into()]);
        hf.add(&AttachmentBuilder::new("me/mod/plain", AttachmentId(1), weapons)).unwrap();
        let untitled = AttachmentBuilder::new("it", AttachmentId(1), weapons).title("");
        let error = hf.add(&untitled).unwrap_err();
        assert!(matches!(error, Error::Invalid { reason: InvalidReason::TitleEmpty, .. }), "{error}");
    });
    let rifle = 1001; // the first that was added
    let unit = Resource::<Unit>::new("me/mod/drum").hash();
    let calls: Vec<_> = calls.iter().filter(|call| call.starts_with("add_attachment")).collect();
    assert_eq!(
        calls,
        [
            &format!("add_attachment: test:Drum of ba unit {unit:x} text Drum|Round. on [{rifle}]"),
            &format!("add_attachment: me/mod/plain of 1 unit 0 text -|- on [{rifle}, {rifle}]"),
        ]
    );
}

#[cfg(feature = "nightly")]
/// A rifle and the ammunition that it has at first, each of which is for the other.
mod loaded {
    use super::*;

    pub struct Loaded;
    impl WeaponDef for Loaded {
        type Kind = kind::Any;
        const BASE: ItemId = ItemId(0xa);
        const UNIT: Resource<Unit> = Resource::new("me/mod/loaded");
        const AMMUNITION: Option<Use<AttachmentId>> = Some(own(&Heavy));
    }

    pub struct Heavy;
    impl AttachmentDef for Heavy {
        const BASE: AttachmentId = AttachmentId(0xBA);
        const WEAPONS: Weapons<WeaponId> = Weapons::new([own(&Loaded)]);
        const PROJECTILE: Option<Use<ProjectileId>> = Some(own(&Bolt));
        set_fields! { WeaponMagazine { capacity: Some(20) } }
    }
}

#[cfg(feature = "nightly")]
#[test]
fn a_weapon_and_its_ammunition_bring_each_other() {
    use std::mem;

    use loaded::{Heavy, Loaded};

    let id = AttachmentId::named("test:Heavy");
    // The weapon is first either way, because HellForge wants to know those of an attachment.
    let expected = |weapon: u32, bolt: u32| {
        [
            format!(
                "add_weapon: me/mod/loaded of a text -|-|- projectile 0 sounds 0 own 0 beam 0 arc 0 spray 0 ammunition {id}"
            ),
            format!(
                "add_attachment: test:Heavy of ba unit 0 text -|- on [{weapon}] sets WeaponMagazineComponentData +{} = 20 \
                 sets ProjectileWeaponComponentData +{} = {bolt}",
                mem::offset_of!(sys::HfWeaponMagazine, capacity),
                mem::offset_of!(sys::HfProjectileWeapon, projectile),
            ),
        ]
    };
    let own = |calls: Vec<String>| -> Vec<_> {
        calls.into_iter().filter(|call| call.contains("Heavy of") || call.contains("loaded")).collect()
    };
    let weapon_first = in_init(|hf| {
        hf.add(&Loaded).unwrap();
        assert!(hf.id_of(&Heavy).is_some());
    });
    assert_eq!(own(weapon_first), expected(1001, 1003));
    let attachment_first = in_init(|hf| {
        hf.add(&Heavy).unwrap();
        assert!(hf.id_of::<WeaponId, _>(&Loaded).is_some());
    });
    assert_eq!(
        own(attachment_first).iter().map(|call| call.split(' ').next()).collect::<Vec<_>>(),
        [Some("add_weapon:"), Some("add_attachment:")]
    );
}

#[cfg(feature = "nightly")]
#[test]
fn a_weapon_without_its_ammunition_is_not_added() {
    use loaded::Loaded;

    in_init(|hf| {
        REFUSED.set("add_attachment");
        for _ in 0..2 {
            let error = hf.add(&Loaded).unwrap_err();
            assert!(matches!(error, Error::Refused { call: "add_attachment", .. }), "{error}");
            assert_eq!(hf.id_of::<WeaponId, _>(&Loaded), None);
        }
        REFUSED.set("");
        hf.add(&Loaded).unwrap();
        assert!(hf.id_of(&loaded::Heavy).is_some());
    });
    // The same when the ammunition is what brings the weapon.
    in_init(|hf| {
        REFUSED.set("add_attachment");
        assert!(matches!(hf.add(&loaded::Heavy), Err(Error::Refused { call: "add_attachment", .. })));
        assert_eq!(hf.id_of::<WeaponId, _>(&Loaded), None);
        assert!(hf.add(&Loaded).is_err());
        REFUSED.set("");
        hf.add(&loaded::Heavy).unwrap();
        assert!(hf.id_of::<WeaponId, _>(&Loaded).is_some());
    });
}

#[cfg(feature = "nightly")]
#[test]
fn an_attachment_sets_a_field_once_and_not_too_many() {
    const GUN: settings::ProjectileWeapon =
        settings::ProjectileWeapon { projectile: Some(3), ..settings::ProjectileWeapon::BASE };
    const PENETRATION: settings::WeaponData =
        settings::WeaponData { ergonomics: Some(1.0), sway: Some(1.0), ..settings::WeaponData::BASE };
    in_init(|hf| {
        let rifle = hf.add(&Rifle).unwrap();
        let it = || AttachmentBuilder::new("it", AttachmentId(1), Weapons::new([rifle.into()]));
        let reason = |it: AttachmentBuilder| match hf.add(&it) {
            Err(Error::Invalid { reason, .. }) => Some(reason),
            Err(error) => panic!("{error}"),
            Ok(_) => None,
        };
        let gun: [&'static dyn fields::Settings<ResourceId>; 1] = [&GUN];
        assert_eq!(reason(it().projectile(ProjectileId(7)).fields(gun)), Some(InvalidReason::ProjectileTwice));
        let many: [&'static dyn fields::Settings<ResourceId>; 9] = [&PENETRATION; 9];
        assert_eq!(reason(it().fields(many)), Some(InvalidReason::AttachmentValues));
        assert_eq!(reason(it().fields(&many[..8])), None);
    });
    load_with(20, |hf| {
        let weapons = Weapons::new([own(&Rifle)]);
        let it = AttachmentBuilder::new("it", AttachmentId(1), weapons).projectile(ProjectileId(7));
        assert_eq!(hf.add(&it), Err(Error::Unsupported { call: "add_attachment", needs: 23, has: 20 }));
        assert_eq!(CALLS.take(), [""; 0]);
        Err("done".into())
    });
}

#[cfg(feature = "nightly")]
#[test]
fn a_booster_is_a_copy_with_or_without_the_effect() {
    use hellforge::vanilla::booster;

    struct Surgeon;
    impl BoosterDef for Surgeon {
        const BASE: BoosterId = booster::VITALITY_ENHANCEMENT;
        const TITLE: Option<&'static str> = Some("Field Surgeon");
        const DESCRIPTION: Option<&'static str> = Some("Mends.");
        const ICON: Option<u64> = Some(0xE9);
    }
    let calls = in_init(|hf| {
        assert_eq!(hf.add(&Surgeon), Ok(BoosterId(1001)));
        hf.add(&BoosterBuilder::new("me/mod/more", BoosterId(20)).base_effect(true)).unwrap();
        let error = hf.add(&BoosterBuilder::new("it", BoosterId(21))).unwrap_err();
        assert!(matches!(error, Error::Invalid { reason: InvalidReason::NotABooster, .. }), "{error}");
    });
    let expected = [
        "add_booster: Surgeon of 1 text Field Surgeon|Mends. icon e9 flags 0",
        "add_booster: me/mod/more of 20 text -|- icon 0 flags 1",
    ];
    assert_eq!(calls, expected);
    load_with(20, |hf| {
        assert_eq!(hf.add(&Surgeon), Err(Error::Unsupported { call: "add_booster", needs: 21, has: 20 }));
        Err("done".into())
    });
}

#[cfg(feature = "nightly")]
#[test]
fn stratagems_of_others_go_under_a_heading() {
    struct Eagles;
    impl HeadingDef for Eagles {
        const NAME: &'static str = "eagles";
        const TITLE: &'static str = "Eagles";
    }
    const THEIRS: hellforge::provided::Provided<StratagemId> = OtherMod::new("their.mod", "Theirs").provides("apex");
    let calls = in_init(|hf| {
        hf.place_stratagem(StratagemId(5), own(&Eagles), 2).unwrap();
        hf.place_stratagem(THEIRS, HeadingId(9), -1).unwrap();
        hf.set_stratagem_icon(StratagemId(5), Resource::new("me/mod/icon")).unwrap();
        REFUSED.set("place_stratagem");
        let error = hf.place_stratagem(StratagemId(5), own(&Eagles), 3).unwrap_err();
        assert!(matches!(error, Error::Refused { call: "place_stratagem", .. }), "{error}");
        let error = hf.place_stratagem(own(&CallAny), own(&Eagles), 3).unwrap_err();
        assert!(matches!(error, Error::Invalid { reason: InvalidReason::PlacedOwnStratagem, .. }), "{error}");
    });
    let expected = [
        "add_stratagem_category: eagles Eagles at 0",
        "place_stratagem: 5 - under 1001 at 2",
        "place_stratagem: 0 their.mod:apex under 9 at -1",
        "set_stratagem_icon: 5 me/mod/icon",
    ];
    assert_eq!(calls, expected);
}

#[cfg(feature = "nightly")]
struct CallAny;
#[cfg(feature = "nightly")]
impl StratagemDef for CallAny {
    type Kind = kind::Any;
    const NAME: &'static str = "call_any";
    const BASE: StratagemId = StratagemId(5);
}

#[test]
fn a_projectile_has_a_title_for_tools() {
    let calls = in_init(|hf| {
        hf.add(&ProjectileBuilder::new("it", ProjectileId(7)).title("Heavy Round")).unwrap();
        let error = hf.add(&ProjectileBuilder::new("it", ProjectileId(7)).title("x".repeat(128))).unwrap_err();
        assert!(matches!(error, Error::Invalid { reason: InvalidReason::TitleTooLong, .. }), "{error}");
    });
    assert_eq!(calls, ["add_projectile: it of 7 damage 0 look 0 effects 0 0 explosions 0 0 title Heavy Round"]);
}

#[test]
fn paints_and_skins_have_textures_and_colours_of_their_own() {
    struct Tiger;
    impl PaintDef for Tiger {
        const BASE: PaintId = paint::FOREST_CAMO;
        const TITLE: Option<&'static str> = Some("Tiger");
        swaps! { 0xA => LOOK, 0xB => LOOK }
        swatch! { 0xFFFFFF, 0xBC0000 }
    }
    struct Pelican;
    impl SkinDef for Pelican {
        const BASE: SkinId = skin::PELICAN_FOREST_CAMO;
        const PATTERN_LUT: Option<Resource<Texture>> = Some(LOOK);
    }
    let calls = in_init(|hf| {
        hf.add(&Tiger).unwrap();
        hf.add(&Pelican).unwrap();
        let weapons = Weapons::new([vanilla(item::AR23_LIBERATOR)]);
        hf.add(&PaintBuilder::new("one", paint::NIGHT_SOLID).description("Dark.").weapons(weapons)).unwrap();
    });
    let look = LOOK.hash();
    let liberator = item::AR23_LIBERATOR;
    assert_eq!(
        calls,
        [
            format!(
                "add_pattern: test:Tiger of 8f739a74 text Tiger|- lut 0 swaps a>{look:x},b>{look:x} colours \
                 [[1.00, 1.00, 1.00], [0.50, 0.00, 0.00]] on []"
            ),
            format!("add_pattern: test:Pelican of d1d0318d text -|- lut {look:x} swaps  colours [] on []"),
            format!("add_pattern: test:one of b89373ed text -|Dark. lut 0 swaps  colours [] on [{liberator}]"),
        ]
    );
}

#[test]
fn a_paint_can_be_for_a_weapon_of_the_mod() {
    struct Coat;
    impl PaintDef for Coat {
        const BASE: PaintId = paint::URBAN_SOLID;
        const WEAPONS: Option<Weapons<ItemId>> = Some(Weapons::new([own(&Rifle), vanilla(ItemId(0xAA))]));
    }
    let calls = in_init(|hf| {
        hf.add(&Coat).unwrap();
        assert!(hf.id_of(&Rifle).is_some());
    });
    let rifle = 1001; // the first that was added
    assert!(calls.last().unwrap().ends_with(&format!("on [{rifle:x}, aa]")), "{calls:?}");
}

#[test]
fn looks_that_hellforge_would_refuse_are_errors() {
    in_init(|hf| {
        let refuse = |error: Error, expected| {
            assert!(matches!(error, Error::Invalid { reason, .. } if reason == expected), "{error}");
        };
        let new = || PaintBuilder::new("it", paint::FOREST_CAMO);
        refuse(hf.add(&PaintBuilder::new("it", PaintId(0x80FBE63D))).unwrap_err(), InvalidReason::NotAPaint);
        refuse(hf.add(&new().swaps([TextureSwap::new(1, LOOK); 17])).unwrap_err(), InvalidReason::SwapCount);
        refuse(hf.add(&new().swatch([])).unwrap_err(), InvalidReason::SwatchCount);
        refuse(hf.add(&new().swatch([Color::rgb(0); 9])).unwrap_err(), InvalidReason::SwatchCount);
        refuse(hf.add(&new().title("")).unwrap_err(), InvalidReason::TitleEmpty);
        // `test:` and the name have 95 bytes.
        hf.add(&PaintBuilder::new("a".repeat(90), paint::FOREST_CAMO)).unwrap();
        let long = SkinBuilder::new("a".repeat(91), skin::PELICAN_FOREST_CAMO);
        refuse(hf.add(&long).unwrap_err(), InvalidReason::NameTooLong);
        REFUSED.set("add_pattern");
        assert!(matches!(hf.add(&new()), Err(Error::Refused { call: "add_pattern", .. })));
    });
    load_with(16, |hf| {
        let weapons = Weapons::new([own(&Rifle)]);
        let drum = AttachmentBuilder::new("it", AttachmentId(1), weapons);
        CALLS.take();
        assert!(matches!(hf.add(&drum), Err(Error::Unsupported { call: "add_attachment", needs: 17, has: 16 })));
        assert_eq!(CALLS.take(), [""; 0]);
        Err("done".into())
    });
}

#[test]
fn a_difficulty_level_keeps_what_it_does_not_set() {
    struct Harder;
    impl DifficultyDef for Harder {
        const TITLE: &'static str = "Harder";
    }
    struct Hardest;
    impl DifficultyDef for Hardest {
        const NAME: Option<&'static str> = Some("me/mod/hardest");
        const TITLE: &'static str = "Hardest";
        const ICON: Option<Resource<Icon>> = Some(Resource::new("me/mod/icon"));
        const ENCOUNTER_POINTS: Option<f32> = Some(1500.0);
        const GUARD_POINTS: Option<f32> = Some(1000.0);
        const SPAWNER_COOLDOWN: Option<Duration> = Some(Duration::from_millis(500));
        const MAP_SCALE: Option<f32> = Some(2.0);
        const OPTIONAL_OBJECTIVES: Option<NonZeroU32> = NonZeroU32::new(10);
        const MAJOR_OBJECTIVES: Option<NonZeroU32> = NonZeroU32::new(8);
        const OUTPOST_SCALE: Option<f32> = Some(3.0);
        const MISSION_TIME: Option<Duration> = Some(Duration::from_secs(90));
        const PATROL_FREQUENCY: Option<f32> = Some(0.5);
        const PATROL_CAP: Option<f32> = Some(1.5);
        const STRATAGEM: Option<Use<StratagemId>> = Some(vanilla(StratagemId(105)));
        mission_rules! { TwoInOne, Radar, HeavyArtillery }
    }
    let calls = in_init(|hf| {
        assert_eq!(hf.add(&Harder), Ok(DifficultyLevel(1001))); // the stand-in counts
        hf.add(&Hardest).unwrap();
    });
    assert_eq!(
        calls,
        [
            "add_difficulty: Harder Harder points 0 0 every 0 icon - map 0 objectives 0 0 outposts 0 minutes 0 flags 0 \
             patrols 0 0 stratagem 0",
            "add_difficulty: me/mod/hardest Hardest points 1500 1000 every 0.5 icon me/mod/icon map 2 objectives 10 8 \
             outposts 3 minutes 1.5 flags 89 patrols 0.5 1.5 stratagem 105",
        ]
    );
}

#[test]
fn a_difficulty_level_that_hellforge_would_refuse_is_an_error() {
    in_init(|hf| {
        let new = || DifficultyBuilder::new("it", "It");
        let count = |count| NonZeroU32::new(count).unwrap();
        for (builder, expected) in [
            (DifficultyBuilder::new("it", ""), InvalidReason::TitleEmpty),
            (new().encounter_points(0.0), InvalidReason::DifficultyPoints),
            (new().guard_points(100_001.0), InvalidReason::DifficultyPoints),
            (new().spawner_cooldown(Duration::from_secs(61)), InvalidReason::DifficultyCooldown),
            (new().patrol_cap(4.5), InvalidReason::DifficultyPatrols),
            (new().outpost_scale(f32::NAN), InvalidReason::DifficultyOutposts),
            (new().map_scale(2.5), InvalidReason::DifficultyMap),
            (new().major_objectives(count(9)), InvalidReason::DifficultyObjectives),
            (new().optional_objectives(count(u32::MAX)), InvalidReason::DifficultyObjectives),
            (new().optional_objectives(count(15)).major_objectives(count(4)), InvalidReason::DifficultyObjectives),
            (new().mission_time(Duration::from_secs(59)), InvalidReason::DifficultyTime),
            (new().mission_time(Duration::from_millis(75 * 60_000 + 1)), InvalidReason::DifficultyTime),
        ] {
            let error = hf.add(&builder).unwrap_err();
            assert!(matches!(error, Error::Invalid { reason, .. } if reason == expected), "{error}");
        }
    });
}

/// What is written out above or below, by `define!`.
mod defined {
    use hellforge::content::{Resource, Texture};
    use hellforge::define;
    use hellforge::id::*;
    use hellforge::vanilla::{entity, paint, tag};

    const TIGER: Resource<Texture> = Resource::new("emil/tiger");

    define! {
        HeavyBolt: Damage(DamageId(5)) { scale: 5.0, stagger: 20 }

        Bolt: Projectile(ProjectileId(7)) { damage: own(HeavyBolt), velocity: 900.0 }

        pub Heavy: Sentry(SentryId::new(0xa)) {
            title: "Heavy Sentry",
            designation: "A/MG-101",
            projectile: own(Bolt),
            fire_rate: 400.0,
            magazine: 300,
            spread: 5.0,
            gun: ProjectileWeapon { fire_rate: [Some(200.0), None, None] },
            fields: [Health { constitution: Some(3) }],
            set: [Health::HEALTH => 900],
        }

        pub CallHeavy: SentryStratagem(StratagemId(121)) {
            name: "heavy",
            code: [Down, Up, Right, Left],
            sentry: own(Heavy),
        }

        pub Whole: Parts {
            parts: [Unit => ResourceId::new(0xa), 52, WeaponMagazine => own(Heavy)],
        }

        Turret: Entity(entity::PELICAN_TURRET) { remove_tags: [tag::NO_KILL_CREDIT] }

        pub Pelican: Entity(entity::PELICAN_TRANSPORT) {
            name: "bird",
            model_from: entity::PELICAN_GUNSHIP,
            mounts: [0 => own(Turret), 1 => own(Heavy)],
            tune: |hf, pelican| hf.set_projectile(pelican, ProjectileId(9)),
        }

        pub Tiger: Paint(paint::FOREST_CAMO) {
            swaps: [0x10 => TIGER],
            swatch: [0xFF9A00, 0x1A1A1A],
        }

        pub Brute: Enemy {
            unit: entity::BILE_WARRIOR,
            group: Group::own("brutes"),
            factions: [TERMINIDS],
            cost: 40.0,
            with_tags: [DirectorTag::BUG_ACID],
            size: Largest,
        }

        pub Rifle: Gun(ItemId(0xa)) {
            unit: Resource::new("emil/rifle"),
            magazine: 60,
        }
    }

    define! {
        variants {
            Slow { rounds: 50, traits: [SENTRY], like: entity::GATLING_SENTRY }
            Fast { rate: 900.0 }
        }

        Gun: Sentry(SentryId::new(0xa)) { fire_rate: $rate, set: [WeaponMagazine::CAPACITY => $rounds] }

        pub Call: SentryStratagem(StratagemId(121)) {
            name: concat!("call", "_one"),
            traits: [HELLPOD, $traits],
            editor_entities: [own(Gun) => $like],
            sentry: own(Gun),
        }
    }
}

#[test]
fn define_makes_what_is_written_out() {
    struct Whole;
    impl EntityDef for Whole {
        type Kind = kind::Parts;
        const BASE: NoBase = NoBase;
        parts! { Unit: vanilla(ResourceId::new(0xa)), 52, WeaponMagazine: own(&Heavy) }
    }
    struct Turret;
    impl EntityDef for Turret {
        type Kind = kind::Any;
        const BASE: ResourceId = entity::PELICAN_TURRET;
        remove_tags! { tag::NO_KILL_CREDIT }
    }
    struct Pelican;
    impl EntityDef for Pelican {
        type Kind = kind::Any;
        const BASE: ResourceId = entity::PELICAN_TRANSPORT;
        const NAME: Option<&'static str> = Some("bird");
        const MODEL_FROM: Option<ResourceId> = Some(entity::PELICAN_GUNSHIP);
        mounts! { 0: own(&Turret), 1: own(&Heavy) }
        fn tune(hf: &Mod<Init>, pelican: ResourceId) -> Result<(), Error> {
            hf.set_projectile(pelican, ProjectileId(9))
        }
    }
    struct Tiger;
    impl PaintDef for Tiger {
        const BASE: PaintId = paint::FOREST_CAMO;
        swaps! { 0x10 => Resource::new("emil/tiger") }
        swatch! { 0xFF9A00, 0x1A1A1A }
    }
    struct Brute;
    impl EnemyDef for Brute {
        const UNIT: Use<ResourceId> = vanilla(entity::BILE_WARRIOR);
        const GROUP: Option<Group> = Some(Group::own("brutes"));
        const FACTIONS: Option<Factions> = Some(Factions::TERMINIDS);
        const COST: Option<f32> = Some(40.0);
        const SIZE: Option<Size> = Some(Size::Largest);
        with_tags! { DirectorTag::BUG_ACID }
    }
    struct Rifle;
    impl WeaponDef for Rifle {
        type Kind = kind::Gun;
        const BASE: ItemId = ItemId(0xa);
        const UNIT: Resource<Unit> = Resource::new("emil/rifle");
    }
    impl GunDef for Rifle {
        const MAGAZINE: Option<u32> = Some(60);
    }

    macro_rules! same {
        ($($name:ident),*) => {$(
            let written = in_init(|hf| assert!(hf.add(&$name).is_ok()));
            assert_eq!(in_init(|hf| assert!(hf.add(&defined::$name).is_ok())), written);
            assert!(!written.is_empty());
        )*};
    }
    same!(CallHeavy, Whole, Pelican, Tiger, Brute, Rifle);
}

#[test]
fn a_variant_leaves_out_what_it_does_not_have() {
    let calls = in_init(|hf| {
        hf.add(&defined::SlowCall).unwrap();
        hf.add(&defined::FastCall).unwrap();
    });
    let calls: Vec<_> = calls.iter().map(String::as_str).collect();
    let call = |payload: &str, flags: &str| {
        format!(
            "add_stratagem: call_one of 121 text -|- code - icon - cooldown 0 uses 0 payload [{payload}, {HELLPOD}] package 0 \
             item 0 category 0 beam 0 flags {flags} editor 0 heading 0 at 0"
        )
    };
    assert_eq!(
        calls,
        [
            "add_entity: SlowGun of a unit - model 0 own 0 text -|-|-",
            "set 1001 WeaponMagazineComponentData +136 = 50",
            &call("3e9", "102"),
            "add_entity: FastGun of a unit - model 0 own 0 text -|-|-",
            "set 1003 ProjectileWeaponComponentData +8 = 900",
            &call("3eb", "2"),
        ]
    );
}
