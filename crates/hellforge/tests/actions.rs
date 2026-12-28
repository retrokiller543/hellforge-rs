//! What a mod has the game do, against a stand-in for the loader's table that writes down what it gets.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};
use std::num::NonZeroU32;
use std::time::Duration;

use hellforge::content::InvalidReason;
#[cfg(feature = "nightly")]
use hellforge::content::{Particles, Resource};
use hellforge::helldiver::{Limb, Passives};
#[cfg(feature = "nightly")]
use hellforge::id::BoosterId;
use hellforge::id::{EntityId, PassiveId, ProjectileId, ResourceId};
use hellforge::shots::{Homing, HomingTarget, ShotRule};
use hellforge::sys::{self, HfApi, HfMod};
use hellforge::vanilla::{entity, explosion, passive, projectile, status};
#[cfg(feature = "nightly")]
use hellforge::world::{Effect, EffectPlace, EntityQuery, Side, Sides};
use hellforge::world::{PelicanCall, SpawnState};
use hellforge::{__private::run, Error, Game, Init, Mod, Result};

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static UPDATES: RefCell<Vec<(sys::HfTickCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static ANSWER: Cell<u32> = const { Cell::new(sys::HF_ACT_DONE) };
}

fn call(text: String) -> c_int {
    CALLS.with_borrow_mut(|calls| calls.push(text));
    ANSWER.get() as c_int
}

/// # Safety
///
/// `at` has three.
unsafe fn three(at: *const f32) -> [f32; 3] {
    // SAFETY: the caller's promise.
    unsafe { at.cast::<[f32; 3]>().read() }
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    LOG.with_borrow_mut(|log| log.push(line.to_str().unwrap().to_owned()));
}
unsafe extern "C" fn text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn last_log(_: *mut HfMod) -> *const c_char {
    c"heal: no Helldiver".as_ptr()
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    UPDATES.with_borrow_mut(|updates| updates.push((callback, user)));
    1
}
unsafe extern "C" fn heal(_: *mut HfMod, amount: f32) -> c_int {
    call(format!("heal {amount}"))
}
unsafe extern "C" fn heal_limb(_: *mut HfMod, limb: u32) -> c_int {
    call(format!("heal_limb {limb}"))
}
unsafe extern "C" fn injure(_: *mut HfMod, limb: u32, damage: i32) -> c_int {
    call(format!("injure {limb} {damage}"))
}
unsafe extern "C" fn limb_state(_: *mut HfMod, entity: u32, limb: u32, out: *mut sys::HfLimbState) -> c_int {
    if entity != 7 {
        return 0;
    }
    // SAFETY: the crate passes room for one.
    unsafe { *out = sys::HfLimbState { health: -3, max_health: 45, injured: limb } };
    1
}
unsafe extern "C" fn apply_status(_: *mut HfMod, entity: u32, status: u32, buildup: f32) -> c_int {
    call(format!("apply_status {entity} {status} {buildup}"))
}
unsafe extern "C" fn add_velocity(_: *mut HfMod, delta: *const f32) -> c_int {
    // SAFETY: the crate passes three.
    call(format!("add_velocity {:?}", unsafe { three(delta) }))
}
unsafe extern "C" fn resupply_from_pack(_: *mut HfMod) -> c_int {
    call("resupply_from_pack".to_owned())
}
unsafe extern "C" fn spawn_explosion(_: *mut HfMod, id: u32, position: *const f32) -> c_int {
    // SAFETY: the crate passes three.
    call(format!("spawn_explosion {id} {:?}", unsafe { three(position) }))
}
unsafe extern "C" fn spawn_projectile(_: *mut HfMod, id: u32, position: *const f32, direction: *const f32) -> c_int {
    // SAFETY: the crate passes three of each.
    let (position, direction) = unsafe { (three(position), three(direction)) };
    call(format!("spawn_projectile {id} {position:?} {direction:?}"))
}
unsafe extern "C" fn credit_to_player(_: *mut HfMod, entity: u32) -> c_int {
    call(format!("credit_to_player {entity}"))
}
unsafe extern "C" fn freeze_mission_timer(_: *mut HfMod, frozen: c_int) -> c_int {
    call(format!("freeze_mission_timer {frozen}"))
}
unsafe extern "C" fn spawn_pelican(_: *mut HfMod, pelican: *const sys::HfPelicanCall, entity: *mut u32) -> c_int {
    // SAFETY: the crate passes a call, and room for the entity.
    let pelican = unsafe {
        *entity = 90;
        *pelican
    };
    assert_eq!(pelican.size as usize, size_of::<sys::HfPelicanCall>());
    call(format!(
        "spawn_pelican {:?} hover {} from {} {} facing {:?}",
        pelican.position, pelican.hover_seconds, pelican.approach_distance, pelican.approach_height, pelican.facing
    ))
}
/// # Safety
///
/// `at` starts a list that ends with a 0.
unsafe fn weapons(at: *const u64) -> Vec<u64> {
    // SAFETY: the caller's promise.
    (0..).map(|i| unsafe { *at.add(i) }).take_while(|&weapon| weapon != 0).collect()
}
unsafe extern "C" fn modify_shots(_: *mut HfMod, rule: *const sys::HfShotRule) -> u32 {
    // SAFETY: the crate passes a rule.
    let (it, weapons) = unsafe { (*rule, weapons((*rule).sources)) };
    assert_eq!(it.size as usize, size_of::<sys::HfShotRule>());
    let numbers = [it.damage, it.armor_penetration, it.speed, it.gravity, it.drag];
    call(format!("modify_shots {} {numbers:?} of {weapons:?} flags {}", it.projectile, it.flags)) as u32
}
unsafe extern "C" fn homing(_: *mut HfMod, rule: *const sys::HfHoming) -> u32 {
    // SAFETY: the crate passes a rule.
    let (it, weapons) = unsafe { (*rule, weapons((*rule).sources)) };
    assert_eq!(it.size as usize, size_of::<sys::HfHoming>());
    let numbers = [it.turn_rate, it.cone, it.range, it.arm_distance, it.aim_height];
    call(format!("homing {} {numbers:?} of {weapons:?} flags {}", it.projectile, it.flags)) as u32
}
unsafe extern "C" fn stop_shots(_: *mut HfMod, id: u32) -> c_int {
    call(format!("stop_shots {id}"));
    (id == 5).into()
}
unsafe extern "C" fn set_passives(_: *mut HfMod, armor: u32, second: u32) -> c_int {
    call(format!("set_passives {armor:x} {second:x}"))
}
unsafe extern "C" fn get_passives(_: *mut HfMod, out: *mut sys::HfPassives) -> c_int {
    let mut status = [0; 160];
    status[..4].copy_from_slice(&[b'h' as c_char, b'e' as c_char, b'l' as c_char, b'd' as c_char]);
    // SAFETY: the crate passes room for one.
    unsafe {
        *out = sys::HfPassives {
            armor: 12,
            second: 0,
            kit_armor: 1,
            kit_second: 0,
            want_armor: 12,
            want_second: sys::HF_PASSIVE_KIT,
            players: 1,
            held: 1,
            status,
        }
    };
    ANSWER.get() as c_int
}

unsafe extern "C" fn find_entities(
    _: *mut HfMod,
    query: *const sys::HfEntityQuery,
    out: *mut sys::HfFoundEntity,
    capacity: u32,
) -> u32 {
    // SAFETY: the crate passes one.
    let it = unsafe { &*query };
    assert_eq!(it.size as usize, size_of::<sys::HfEntityQuery>());
    call(format!(
        "find {capacity} within {} of {:?} sides {} resource {:x} faction {} flags {}",
        it.radius, it.centre, it.sides, it.resource, it.faction, it.flags
    ));
    let found = sys::HfFoundEntity {
        entity: 9,
        unit: 4,
        resource: 7,
        position: [1.0, 2.0, 3.0],
        distance: 2.5,
        health: 80,
        max_health: 100,
        faction: 2,
        flags: sys::HF_FOUND_HOSTILE | sys::HF_FOUND_AUTHORITY,
    };
    let downed = sys::HfFoundEntity {
        entity: 10,
        resource: 0,
        max_health: -1,
        faction: 1,
        flags: sys::HF_FOUND_FRIENDLY | sys::HF_FOUND_DOWNED,
        ..found
    };
    let both = [found, downed];
    let count = both.len().min(capacity as usize);
    // SAFETY: the crate passes room for `capacity`.
    unsafe { out.copy_from_nonoverlapping(both.as_ptr(), count) };
    count as u32
}
unsafe extern "C" fn play_effect(_: *mut HfMod, effect: *const sys::HfEffect) -> u32 {
    // SAFETY: the crate passes one, whose node is null or a C string.
    let (it, node) = unsafe { (&*effect, (*effect).node.as_ref().map(|node| CStr::from_ptr(node))) };
    assert_eq!((it.size as usize, it.reserved), (size_of::<sys::HfEffect>(), 0));
    call(format!("play {:x} on {} {node:?} at {:?} flags {}", it.particles, it.entity, it.position, it.flags)) as u32
}
unsafe extern "C" fn stop_effect(_: *mut HfMod, handle: u32, how: u32) -> c_int {
    call(format!("stop {handle} {how}"))
}
unsafe extern "C" fn booster_active(_: *mut HfMod, booster: u32) -> c_int {
    (booster == 22).into()
}

fn load_with(version: u32, size: usize, init: impl FnOnce(&Mod<Init>) -> Result) {
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    let code = unsafe {
        (*table).version = version;
        (*table).size = size as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(text);
        (*table).mod_folder = Some(text);
        (*table).last_log = Some(last_log);
        (*table).on_game_thread = Some(on_game_thread);
        (*table).heal = Some(heal);
        (*table).heal_limb = Some(heal_limb);
        (*table).injure = Some(injure);
        (*table).limb_state = Some(limb_state);
        (*table).apply_status = Some(apply_status);
        (*table).add_velocity = Some(add_velocity);
        (*table).resupply_from_pack = Some(resupply_from_pack);
        (*table).spawn_explosion = Some(spawn_explosion);
        (*table).spawn_projectile = Some(spawn_projectile);
        (*table).credit_to_player = Some(credit_to_player);
        (*table).freeze_mission_timer = Some(freeze_mission_timer);
        (*table).spawn_pelican = Some(spawn_pelican);
        (*table).modify_shots = Some(modify_shots);
        (*table).homing = Some(homing);
        (*table).stop_shots = Some(stop_shots);
        (*table).set_passives = Some(set_passives);
        (*table).get_passives = Some(get_passives);
        (*table).find_entities = Some(find_entities);
        (*table).play_effect = Some(play_effect);
        (*table).stop_effect = Some(stop_effect);
        (*table).booster_active = Some(booster_active);
        run(table, module, init)
    };
    assert_eq!((code, LOG.take()), (0, vec![]));
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init);
}

/// Loads a mod that runs this in a game update, and runs one.
fn in_game_with(version: u32, size: usize, code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    load_with(version, size, |hf| Ok(hf.on_update(move |game, _| code(game))?));
    for (callback, user) in UPDATES.take() {
        // SAFETY: the crate's callback with its own `user`.
        unsafe { callback.unwrap()(std::ptr::null_mut(), 0.1, user) }
    }
    assert_eq!(LOG.take(), [""; 0]);
}

fn in_game(code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    in_game_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), code);
}

fn refused(call: &'static str, reason: &str) -> Error {
    Error::Refused { call, reason: Some(reason.to_owned()) }
}

#[test]
fn a_mod_acts_on_the_helldiver() {
    in_game(|game| {
        let helldiver = game.helldiver();
        assert_eq!(helldiver.heal(12.5), Ok(()));
        assert_eq!(helldiver.limb(Limb::RightLeg).heal(), Ok(()));
        assert_eq!(helldiver.limb(Limb::Head).injure(NonZeroU32::MIN), Ok(()));
        assert_eq!(helldiver.limb(Limb::Chest).injure(NonZeroU32::MAX), Ok(()));
        ANSWER.set(sys::HF_ACT_REQUESTED);
        assert_eq!(helldiver.push([1.0, 2.0, 3.0]), Ok(()));
        assert_eq!(helldiver.resupply_from_pack(), Ok(()));
        assert_eq!(game.entity(EntityId(9)).apply_status(status::FIRE, 100.0), Ok(()));
    });
    let expected = [
        "heal 12.5",
        "heal_limb 5",
        "injure 0 1",
        "injure 1 2147483647",
        "add_velocity [1.0, 2.0, 3.0]",
        "resupply_from_pack",
        "apply_status 9 5 100",
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn a_refused_action_says_why() {
    ANSWER.set(0);
    in_game(|game| {
        assert_eq!(game.helldiver().heal(1.0), Err(refused("heal", "no Helldiver")));
    });
}

#[test]
fn an_older_hellforge_has_no_actions() {
    in_game_with(10, offset_of!(HfApi, heal), |game| {
        let old = Err(Error::Unsupported { call: "heal", needs: 11, has: 10 });
        assert_eq!(game.helldiver().heal(1.0), old);
    });
    assert_eq!(CALLS.take(), [""; 0]);
}

#[test]
fn a_limb_is_known_of_a_helldiver_only() {
    in_game(|game| {
        let limb = game.entity(EntityId(7)).limb_state(Limb::Chest).unwrap().unwrap();
        assert_eq!((limb.health, limb.max_health, limb.injured), (-3, 45, true));
        assert!(!game.entity(EntityId(7)).limb_state(Limb::Head).unwrap().unwrap().injured);
        assert_eq!(game.entity(EntityId(8)).limb_state(Limb::Head), Ok(None));
    });
}

#[test]
fn passives_are_the_armors_own_where_none_is_set() {
    load(|hf| {
        hf.set_passives(Passives { armor: Some(passive::PEAK_PHYSIQUE), ..Passives::WORN })?;
        hf.set_passives(Passives::WORN)?;
        let state = hf.passives()?;
        assert_eq!(state.set, Passives { armor: Some(passive::PEAK_PHYSIQUE), second: None });
        assert_eq!(state.status, "held");
        let now = state.now.unwrap();
        let ids = [now.armor, now.second, now.worn_armor, now.worn_second];
        assert_eq!(ids, [12, 0, 1, 0].map(PassiveId));
        assert_eq!(now.players, 1);

        ANSWER.set(0);
        assert_eq!(hf.passives()?.now, None);
        let refused = refused("set_passives", "heal: no Helldiver");
        assert_eq!(hf.set_passives(Passives::WORN), Err(refused));
        Ok(())
    });
    assert_eq!(
        CALLS.take(),
        ["set_passives c ffffffff", "set_passives ffffffff ffffffff", "set_passives ffffffff ffffffff"]
    );
}

#[test]
fn an_explosion_or_a_projectile_can_have_to_load_first() {
    in_game(|game| {
        let blast = || game.spawn_explosion(explosion::G7_PINEAPPLE_DETONATION, [1.0, 2.0, 3.0]);
        let bolt = || game.spawn_projectile(projectile::LAS58_TALON, [1.0, 2.0, 3.0], [0.0, 0.0, -1.0]);
        ANSWER.set(sys::HF_ACT_WAITING);
        assert_eq!((blast(), bolt()), (Ok(SpawnState::Loading), Ok(SpawnState::Loading)));
        ANSWER.set(sys::HF_ACT_REQUESTED);
        assert_eq!((blast(), bolt()), (Ok(SpawnState::Spawned), Ok(SpawnState::Spawned)));
        ANSWER.set(0);
        assert_eq!(blast(), Err(refused("spawn_explosion", "heal: no Helldiver")));
    });
    let blast = format!("spawn_explosion {} [1.0, 2.0, 3.0]", explosion::G7_PINEAPPLE_DETONATION);
    let bolt = format!("spawn_projectile {} [1.0, 2.0, 3.0] [0.0, 0.0, -1.0]", projectile::LAS58_TALON);
    assert_eq!(CALLS.take(), [&*blast, &bolt, &blast, &bolt, &blast]);
}

#[test]
fn a_pelican_comes_as_it_is_called() {
    in_game(|game| {
        let simple = PelicanCall::to([1.0, 2.0, 3.0]);
        assert_eq!(game.call_pelican(simple), Ok(EntityId(90)));
        let whole = PelicanCall {
            hover: Duration::from_millis(1500),
            distance: Some(100.0),
            height: Some(50.0),
            heading: Some([3.0, -4.0]),
            ..simple
        };
        assert_eq!(game.call_pelican(whole), Ok(EntityId(90)));
        for heading in [[f32::NAN, 1.0], [f32::INFINITY, 0.0], [0.0, 0.0]] {
            assert_eq!(game.call_pelican(PelicanCall { heading: Some(heading), ..simple }), Ok(EntityId(90)));
        }
        ANSWER.set(0);
        assert_eq!(game.call_pelican(simple), Err(refused("spawn_pelican", "heal: no Helldiver")));
    });
    let simple = "spawn_pelican [1.0, 2.0, 3.0] hover 0 from 0 0 facing [0.0, 0.0]";
    let whole = "spawn_pelican [1.0, 2.0, 3.0] hover 1.5 from 100 50 facing [0.6, -0.8]";
    assert_eq!(CALLS.take(), [simple, whole, simple, simple, simple, simple]);
}

#[test]
fn a_mission_can_be_changed() {
    in_game(|game| {
        assert_eq!(game.entity(EntityId(9)).credit_to_player(), Ok(()));
        assert_eq!(game.pause_mission_timer(), Ok(()));
        assert_eq!(game.resume_mission_timer(), Ok(()));
    });
    assert_eq!(CALLS.take(), ["credit_to_player 9", "freeze_mission_timer 1", "freeze_mission_timer 0"]);
}

#[test]
fn rules_for_shots_start_and_stop_at_any_time() {
    const TALON: ProjectileId = projectile::LAS58_TALON;
    load(|hf| {
        ANSWER.set(5);
        let weapons = &[entity::AR23_LIBERATOR];
        let rule = hf.modify_shots(TALON, ShotRule { damage: 2.0, weapons, ..ShotRule::UNCHANGED })?;
        assert!(hf.stop_shots(rule)?);
        ANSWER.set(6);
        let rule = hf.modify_shots(TALON, ShotRule { drag: 0.0, in_multiplayer: true, ..ShotRule::UNCHANGED })?;
        assert!(!hf.stop_shots(rule)?);

        hf.home_shots(TALON, Homing::ENEMIES)?;
        let target = HomingTarget::Helldivers;
        hf.home_shots(TALON, Homing { target, retarget: false, in_multiplayer: true, weapons, ..Homing::ENEMIES })?;
        ANSWER.set(0);
        assert_eq!(hf.home_shots(TALON, Homing::ENEMIES), Err(refused("homing", "heal: no Helldiver")));
        Ok(())
    });
    let liberator = entity::AR23_LIBERATOR.get();
    let expected = [
        format!("modify_shots {TALON} [2.0, 1.0, 1.0, 1.0, 1.0] of [{liberator}] flags 0"),
        "stop_shots 5".to_owned(),
        format!("modify_shots {TALON} [1.0, 1.0, 1.0, 1.0, 0.0] of [] flags 1"),
        "stop_shots 6".to_owned(),
        format!("homing {TALON} [180.0, 30.0, 100.0, 5.0, 1.0] of [] flags 0"),
        format!("homing {TALON} [180.0, 30.0, 100.0, 5.0, 1.0] of [{liberator}] flags 7"),
        format!("homing {TALON} [180.0, 30.0, 100.0, 5.0, 1.0] of [] flags 0"),
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn a_rule_that_hellforge_would_refuse_says_what_is_wrong() {
    load(|hf| {
        let invalid = |reason| Err(Error::Invalid { content: "a rule for projectile 7".to_owned(), reason });
        let nine = &[ResourceId::new(1); 9];
        let same = ShotRule::UNCHANGED;
        for (rule, reason) in [
            (ShotRule { damage: 0.0, ..same }, InvalidReason::ShotDamage),
            (ShotRule { armor_penetration: 11.0, ..same }, InvalidReason::ShotArmorPenetration),
            (ShotRule { speed: f32::NAN, ..same }, InvalidReason::ShotSpeed),
            (ShotRule { gravity: -1.0, ..same }, InvalidReason::ShotGravity),
            (ShotRule { drag: 21.0, ..same }, InvalidReason::ShotDrag),
            (ShotRule { weapons: nine, ..same }, InvalidReason::ShotWeaponCount),
        ] {
            assert_eq!(hf.modify_shots(ProjectileId(7), rule), invalid(reason));
        }
        let same = Homing::ENEMIES;
        for (homing, reason) in [
            (Homing { turn_rate: 0.5, ..same }, InvalidReason::HomingTurnRate),
            (Homing { cone: 181.0, ..same }, InvalidReason::HomingCone),
            (Homing { range: 501.0, ..same }, InvalidReason::HomingRange),
            (Homing { arm_distance: -1.0, ..same }, InvalidReason::HomingArmDistance),
            (Homing { aim_height: 11.0, ..same }, InvalidReason::HomingAimHeight),
            (Homing { weapons: nine, ..same }, InvalidReason::ShotWeaponCount),
        ] {
            assert_eq!(hf.home_shots(ProjectileId(7), homing), invalid(reason));
        }
        Ok(())
    });
    assert_eq!(CALLS.take(), [""; 0]);
}

#[cfg(feature = "nightly")]
#[test]
fn entities_are_found_near_a_point() {
    load(|hf| {
        let near = EntityQuery::enemies([1.0, 2.0, 3.0], 30.0);
        let found = hf.find_entities(near, 10)?;
        assert_eq!(found.len(), 2);
        let [enemy, friend] = [found[0], found[1]];
        assert_eq!((enemy.entity, enemy.resource), (EntityId(9), Some(ResourceId::new(7))));
        assert_eq!((enemy.position, enemy.distance), ([1.0, 2.0, 3.0], 2.5));
        assert_eq!((enemy.health, enemy.max_health, enemy.factions), (80, Some(100), 2));
        assert_eq!((enemy.side, enemy.is_downed, enemy.is_authority, enemy.unit), (Side::Enemy, false, true, 4));
        assert_eq!((friend.resource, friend.max_health, friend.side), (None, None, Side::Friend));
        assert_eq!((friend.is_downed, friend.is_authority), (true, false));

        let narrow = EntityQuery {
            sides: Sides::FRIENDS.and(Sides::NEITHER),
            resource: Some(ResourceId::new(0xA)),
            factions: NonZeroU32::new(1),
            with_downed: false,
            ..near
        };
        assert_eq!(hf.find_entities(narrow, 1)?.len(), 1);
        hf.find_entities(near, usize::MAX)?;
        assert_eq!(hf.find_entities(near, 0)?, []);
        for radius in [0.0, -1.0, f32::NAN] {
            let error = hf.find_entities(EntityQuery { radius, ..near }, 1).unwrap_err();
            assert!(matches!(error, Error::Invalid { reason: InvalidReason::FindRadius, .. }), "{error}");
        }
        Ok(())
    });
    let expected = [
        "find 10 within 30 of [1.0, 2.0, 3.0] sides 1 resource 0 faction 0 flags 0",
        "find 1 within 30 of [1.0, 2.0, 3.0] sides 6 resource a faction 1 flags 1",
        "find 2048 within 30 of [1.0, 2.0, 3.0] sides 1 resource 0 faction 0 flags 0",
    ];
    assert_eq!(CALLS.take(), expected);
}

#[cfg(feature = "nightly")]
#[test]
fn an_effect_plays_until_it_is_stopped() {
    in_game(|game| {
        const SPARKS: Resource<Particles> = Resource::new("me/mod/sparks");
        ANSWER.set(6);
        let sparks = game.play_effect(Effect::at(SPARKS, [1.0, 2.0, 3.0])).unwrap();
        sparks.stop(game).unwrap();
        sparks.remove(game).unwrap();
        game.play_effect(Effect::on_node(SPARKS, EntityId(9), "muzzle").shared()).unwrap();
        let place = EffectPlace::Entity { entity: EntityId(9), node: None, offset: [0.0, 0.0, 1.0] };
        game.play_effect(Effect { at: place, ..Effect::on(SPARKS, EntityId(9)) }).unwrap();
        for wrong in [Effect::on(SPARKS, EntityId(0)), Effect::on_node(SPARKS, EntityId(9), "a\0b")] {
            assert!(matches!(game.play_effect(wrong), Err(Error::Refused { call: "play_effect", .. })));
        }
        ANSWER.set(0);
        assert!(matches!(sparks.stop(game), Err(Error::Refused { call: "stop_effect", .. })));
        assert!(game.play_effect(Effect::on(SPARKS, EntityId(9))).is_err());
    });
    let particles = Resource::<Particles>::new("me/mod/sparks").hash();
    let expected = [
        format!("play {particles:x} on 0 None at [1.0, 2.0, 3.0] flags 0"),
        "stop 6 0".to_owned(),
        "stop 6 1".to_owned(),
        format!("play {particles:x} on 9 Some(\"muzzle\") at [0.0, 0.0, 0.0] flags 1"),
        format!("play {particles:x} on 9 None at [0.0, 0.0, 1.0] flags 0"),
        "stop 6 0".to_owned(),
        format!("play {particles:x} on 9 None at [0.0, 0.0, 0.0] flags 0"),
    ];
    assert_eq!(CALLS.take(), expected);
}

#[cfg(feature = "nightly")]
#[test]
fn a_booster_is_active_or_not() {
    in_game(|game| {
        assert_eq!(game.booster_active(BoosterId(22)), Ok(true));
        assert_eq!(game.booster_active(BoosterId(1)), Ok(false));
    });
}

#[cfg(feature = "nightly")]
/// That of HellForge 0.5.0, which has nothing after its last function.
#[test]
fn the_released_hellforge_has_neither_boosters_nor_queries() {
    in_game_with(20, offset_of!(HfApi, add_booster), |game| {
        let old = |call, needs| Error::Unsupported { call, needs, has: 20 };
        assert_eq!(game.booster_active(BoosterId(1)), Err(old("booster_active", 21)));
        let near = EntityQuery::enemies([0.0; 3], 1.0);
        assert_eq!(game.find_entities(near, 1), Err(old("find_entities", 22)));
        let effect = Effect::at(Resource::new("me/mod/sparks"), [0.0; 3]);
        assert_eq!(game.play_effect(effect), Err(old("play_effect", 22)));
        assert_eq!(game.helldiver().heal(1.0), Ok(()));
    });
}
