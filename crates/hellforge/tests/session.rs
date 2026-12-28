//! What a mod learns of the session, against a stand-in for the loader's table.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};
use std::path::PathBuf;
use std::ptr::null;

use hellforge::content::Category;
use hellforge::id::*;
use hellforge::session::{Added, LoadPhase, ModKind, NoticeKind, StatsSource};
use hellforge::sys::{self, HfApi, HfContent, HfMod, HfModInfo};
use hellforge::{__private::run, Color, Error, Init, Mod, Result};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static EVENTS: RefCell<Vec<(sys::HfEvent, sys::HfEventCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    /// What the calls that answer with a number answer.
    static ANSWER: Cell<u32> = const { Cell::new(0) };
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
unsafe extern "C" fn on(
    _: *mut HfMod,
    event: sys::HfEvent,
    callback: sys::HfEventCallback,
    user: *mut c_void,
) -> c_int {
    EVENTS.with_borrow_mut(|events| events.push((event, callback, user)));
    0
}
unsafe extern "C" fn mods(_: *mut HfMod, index: u32, out: *mut HfModInfo) -> c_int {
    let (kind, id, folder, name, loaded) = match index {
        0 => (sys::HF_MOD_CODE, c"a.code", c"C:/mods/\xC3\xA5", c"", 1),
        1 => (sys::HF_MOD_STATS, c"a.stats", c"C:/mods/stats", c"", 0),
        2 => (sys::HF_MOD_EDITOR, c"an.editor", c"C:/mods/editor", c"", 1),
        3 => (sys::HF_MOD_LUA, c"lua.railgun", c"", c"mods/railgun", 1),
        4 => (9, c"new", c"", c"", 1),
        _ => return 0,
    };
    // SAFETY: the crate passes room for one.
    unsafe {
        let size = (*out).size;
        assert_eq!(size as usize, size_of::<HfModInfo>());
        *out = HfModInfo { size, kind, id: id.as_ptr(), folder: folder.as_ptr(), name: name.as_ptr(), loaded };
    }
    1
}

static EDITOR_ENTITIES: [sys::HfEditorEntity; 2] =
    [sys::HfEditorEntity { entity: 0x50, like: 0x51 }, sys::HfEditorEntity { entity: 0, like: 0 }];

/// 0xFF9A00 and 0x010203, as light adds up.
static COLOURS: [[f32; 3]; 2] = [[1.0, 0.323_143, 0.0], [0.000_303_5, 0.000_607, 0.000_910_6]];

unsafe extern "C" fn content(_: *mut HfMod, index: u32, out: *mut HfContent) -> c_int {
    // SAFETY: the crate passes room for one, which is all 0 but for its size.
    let out = unsafe { &mut *out };
    assert_eq!((out.size as usize, out.kind), (size_of::<HfContent>(), 0));
    let kinds = [
        sys::HF_KIND_STRATAGEM,
        sys::HF_KIND_ENTITY,
        sys::HF_KIND_ENTITY,
        sys::HF_KIND_PROJECTILE,
        sys::HF_KIND_DAMAGE,
        sys::HF_KIND_ITEM,
        sys::HF_KIND_EXPLOSION,
        sys::HF_KIND_WEAPON_BEAM,
        sys::HF_KIND_ARC,
        sys::HF_KIND_BOOSTER,
        sys::HF_KIND_WEAPON_PATTERN,
        99,
    ];
    let Some(&kind) = kinds.get(index as usize) else { return 0 };
    out.kind = kind;
    (out.id, out.base) = (0x100 + u64::from(index), 0x10 + u64::from(index));
    (out.mod_, out.folder, out.name) = (c"a.code".as_ptr(), c"C:/mods/a".as_ptr(), c"a.code:thing".as_ptr());
    match index {
        0 => {
            (out.title, out.icon) = (c"Strike".as_ptr(), c"a/icon".as_ptr());
            (out.category, out.editor_entities) = (sys::HF_CATEGORY_SUPPLY, EDITOR_ENTITIES.as_ptr());
        }
        1 => out.designation = c"A/MG".as_ptr(),
        2 | 4 => out.base = 0,
        3 | 6 => out.link = 700,
        10 => (out.colours, out.colour_count) = (COLOURS.as_ptr(), 2),
        5 => (out.entity, out.base_entity, out.beam, out.spray_damage) = (0x60, 0x61, 30, 701),
        _ => assert_eq!(out.title, null()),
    }
    1
}
unsafe extern "C" fn find(kind: u32, name: *const c_char) -> u64 {
    // SAFETY: the crate passes a C string.
    let name = unsafe { CStr::from_ptr(name) }.to_str().unwrap();
    match (kind, name) {
        (sys::HF_KIND_ENTITY, "Gun") => 0x1_0000_0001,
        (sys::HF_KIND_ITEM, "Gun") => 2,
        (sys::HF_KIND_WEAPON_BEAM, "Beam") => 3,
        (sys::HF_KIND_TAG, "Tag") => u64::MAX,
        _ => 0,
    }
}
unsafe extern "C" fn notice(_: *mut HfMod, out: *mut sys::HfNotice) {
    // SAFETY: the crate passes room for one.
    let out = unsafe { &mut *out };
    if ANSWER.get() == 0 {
        return;
    }
    (out.version, out.kind) = (ANSWER.get(), sys::HF_NOTICE_BRIEF);
    let copy = |to: &mut [c_char], text: &[u8]| to.iter_mut().zip(text).for_each(|(to, &from)| *to = from as c_char);
    copy(&mut out.title, b"Jo could not join");
    copy(&mut out.text, b"other mods\nother game");
}
unsafe extern "C" fn logs_folder(_: *mut HfMod) -> *const c_char {
    if ANSWER.get() == 0 { c"".as_ptr() } else { c"C:/logs/1".as_ptr() }
}
unsafe extern "C" fn answer(_: *mut HfMod) -> u32 {
    ANSWER.get()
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
        (*table).on = Some(on);
        (*table).mods = Some(mods);
        (*table).content = Some(content);
        (*table).find = Some(find);
        (*table).notice = Some(notice);
        (*table).logs_folder = Some(logs_folder);
        (*table).stats_source = Some(answer);
        (*table).load_phase = Some(answer);
        run(table, module, init)
    };
    assert_eq!((code, LOG.take()), (0, vec![]));
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init);
}

#[test]
fn every_mod_is_listed() {
    load(|hf| {
        let mods = hf.mods()?;
        let kinds: Vec<_> = mods.iter().map(|it| (it.id.as_str(), it.kind, it.loaded)).collect();
        let expected = [
            ("a.code", ModKind::Code, true),
            ("a.stats", ModKind::Stats, false),
            ("an.editor", ModKind::Editor, true),
            ("lua.railgun", ModKind::Lua, true),
            ("new", ModKind::Other(9), true),
        ];
        assert_eq!(kinds, expected);
        assert_eq!((mods[0].folder.clone(), mods[0].name.clone()), (Some(PathBuf::from("C:/mods/å")), None));
        assert_eq!((mods[3].folder.clone(), mods[3].name.as_deref()), (None, Some("mods/railgun")));
        Ok(())
    });
}

#[test]
fn what_mods_added_has_the_ids_of_its_kind() {
    load(|hf| {
        let added = hf.added_content()?;
        assert!(added.iter().all(|it| it.mod_id == "a.code" && it.name == "a.code:thing"));
        assert_eq!(added[0].mod_folder, PathBuf::from("C:/mods/a"));
        let id = ResourceId::new;
        let expected = [
            Added::Stratagem {
                id: StratagemId(0x100),
                base: StratagemId(0x10),
                title: Some("Strike".to_owned()),
                icon: Some("a/icon".to_owned()),
                category: Some(Category::Supply),
                editor_entities: vec![(id(0x50), id(0x51))],
            },
            Added::Entity { id: id(0x101), base: Some(id(0x11)), title: None, designation: Some("A/MG".to_owned()) },
            Added::Entity { id: id(0x102), base: None, title: None, designation: None },
            Added::Projectile {
                id: ProjectileId(0x103),
                base: ProjectileId(0x13),
                damage: Some(DamageId(700)),
                title: None,
            },
            Added::Damage { id: DamageId(0x104), base: None },
            Added::Weapon {
                id: ItemId(0x105),
                base: ItemId(0x15),
                entity: Some(id(0x60)),
                base_entity: Some(id(0x61)),
                beam: Some(BeamId(30)),
                arc: None,
                spray_damage: Some(DamageId(701)),
                title: None,
                designation: None,
            },
            Added::Explosion { id: ExplosionId(0x106), base: ExplosionId(0x16), damage: Some(DamageId(700)) },
            Added::Beam { id: BeamId(0x107), base: BeamId(0x17), damage: None },
            Added::Arc { id: ArcId(0x108), base: ArcId(0x18), damage: None },
            Added::Booster { id: BoosterId(0x109), base: BoosterId(0x19), title: None },
            Added::Paint {
                id: PaintId(0x10A),
                base: PaintId(0x1A),
                title: None,
                swatch: vec![Color::rgb(0xFF9A00), Color::rgb(0x010203)],
            },
            Added::Other { kind: 99, id: 0x10B },
        ];
        assert_eq!(added.into_iter().map(|it| it.what).collect::<Vec<_>>(), expected);
        Ok(())
    });
}

#[test]
fn a_name_is_found_as_what_it_is_asked_for() {
    load(|hf| {
        assert_eq!(hf.find("Gun")?, Some(ResourceId::new(0x1_0000_0001)));
        assert_eq!(hf.find("Gun")?, Some(ItemId(2)));
        assert_eq!(hf.find("Beam")?, Some(BeamId(3)));
        assert_eq!(hf.find("Tag")?, Some(TagId(u64::MAX)));
        assert_eq!(hf.find::<ProjectileId>("Gun")?, None);
        assert_eq!(hf.find::<ItemId>("Gun\0")?, None);
        Ok(())
    });
}

#[test]
fn hellforge_tells_of_itself() {
    load(|hf| {
        assert_eq!((hf.notice()?, hf.logs_folder()?), (None, None));
        assert_eq!((hf.stats_source()?, hf.load_phase()?), (StatsSource::Own, LoadPhase::Boot));
        ANSWER.set(1);
        assert_eq!((hf.stats_source()?, hf.load_phase()?), (StatsSource::Host, LoadPhase::Live));
        assert_eq!(hf.logs_folder()?, Some(PathBuf::from("C:/logs/1")));
        let notice = hf.notice()?.unwrap();
        assert_eq!((notice.number, notice.kind), (1, NoticeKind::Brief));
        assert_eq!((notice.title.as_str(), notice.text.as_str()), ("Jo could not join", "other mods\nother game"));
        ANSWER.set(7);
        assert_eq!((hf.stats_source()?, hf.load_phase()?), (StatsSource::Other(7), LoadPhase::Other(7)));
        Ok(())
    });
}

#[test]
fn a_change_of_the_mods_is_an_event() {
    load(|hf| Ok(hf.on_mods_changed(|hf| hf.log("changed"))?));
    for (event, callback, user) in EVENTS.take() {
        if event == sys::HF_EVENT_MODS_CHANGED {
            // SAFETY: the crate's callback with its own `user`.
            unsafe { callback.unwrap()(std::ptr::null_mut(), event, user) }
        }
    }
    assert_eq!(LOG.take(), ["changed"]);
}

#[test]
fn an_older_hellforge_knows_less_of_the_session() {
    load_with(6, offset_of!(HfApi, content), |hf| {
        let old = |call, needs| Error::Unsupported { call, needs, has: 6 };
        assert_eq!(hf.added_content(), Err(old("content", 7)));
        assert_eq!(hf.mods(), Err(old("mods", 10)));
        assert_eq!(hf.notice(), Err(old("notice", 12)));
        assert_eq!(hf.stats_source(), Err(old("stats_source", 15)));
        assert_eq!(hf.load_phase(), Err(old("load_phase", 16)));
        assert_eq!(hf.on_mods_changed(|_| {}), Err(old("on_mods_changed", 16)));
        assert_eq!(hf.find("Gun"), Ok(Some(ItemId(2))));
        Ok(())
    });
}
