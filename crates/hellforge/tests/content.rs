//! New content, against a stand-in for the loader's table that writes down what it gets.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::fmt::Display;
use std::mem::MaybeUninit;

use hellforge::content::*;
use hellforge::fields::WeaponMagazine;
use hellforge::id::*;
use hellforge::sys::{self, HfApi, HfEvent, HfField, HfMod, HfValue};
use hellforge::vanilla::{beam, damage, explosion, item, projectile, status};
use hellforge::{__private::run, Error, Init, Mod, Result, register};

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
        "{} of {} damage {} look {} effects {:x} {:x} explosions {} {}",
        text(it.name), it.base, it.damage, it.visual_from, it.spawn_effect, it.flight_effect, it.impact_explosion,
        it.expiry_explosion
    );
    add_explosion(HfExplosion) |it| format!(
        "{} of {} damage {} radii {} {} {} arc {}",
        text(it.name), it.base, it.damage, it.inner_radius, it.outer_radius, it.shockwave_radius, it.arc
    );
    add_beam(HfBeam) |it| format!("{} of {} damage {} size {} {}", text(it.name), it.base, it.damage, it.radius, it.length);
    add_arc(HfArc) |it| format!("{} of {} damage {}", text(it.name), it.base, it.damage);
    add_weapon(HfWeapon) |it| format!(
        "{} of {:x} text {}|{}|{} projectile {} sounds {:x} own {} beam {} arc {} spray {}",
        text(it.unit), it.base, text(it.designation), text(it.name), text(it.description), it.projectile, it.sound_from,
        it.own_all, it.beam, it.arc, it.spray_damage
    );
}

unsafe extern "C" fn set_field(_: *mut HfMod, id: u64, field: *const HfField, value: *const HfValue) -> c_int {
    // SAFETY: the crate passes both.
    let (field, value) = unsafe { (&*field, &*value) };
    let line = format!("set {id} {} +{} = {}", text(field.component), field.offset, value.number);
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
        run(table, module, init)
    }
}

/// Runs this in a mod's init function: the calls it made, without those of the `#[register]` content.
fn in_init(code: impl FnOnce(&Mod<Init>)) -> Vec<String> {
    let mut calls = Vec::new();
    let code = load_with(sys::HF_MOD_SDK_VERSION, |hf| {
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
    let entity = registered::First::ENTITY.0;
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
            .flight_effect(effect);
        hf.add(&shell).unwrap();
        hf.add(&BeamBuilder::new("ray", BeamId(1)).radius(0.5)).unwrap();
    });
    assert_eq!(
        calls,
        [
            format!("add_arc: arc of 1 damage {}", damage::LAS58_TALON.0),
            format!("add_explosion: blast of {} damage 0 radii 1 2 3 arc 1001", explosion::R36_ERUPTOR_IMPACT.0),
            "add_projectile: other:shell of 9 damage 0 look 8 effects 0 f3ad66a8c05fbe80 explosions 1002 3".to_owned(),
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
            Error::Invalid { reason, .. } => reason,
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
        (16, weapon().own_records(true)),
        (17, weapon().beam(BeamId(1)).projectile(own(&Bolt))),
        (20, weapon().spray_damage(own(&HeavyBolt)).beam(BeamId(1))),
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
