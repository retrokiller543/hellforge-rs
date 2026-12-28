//! The armory, against a stand-in for the loader's table.

#![cfg(feature = "nightly")]

use std::cell::{Cell, RefCell};
use std::ffi::{c_char, c_int};
use std::mem::{MaybeUninit, offset_of};

use hellforge::armory::{ArmoryScreen, slot};
use hellforge::id::{AttachmentId, ItemId, PaintId};
use hellforge::sys::{self, HfApi, HfMod};
use hellforge::{__private::run, Error, Init, Mod, Result};

thread_local! {
    static PICKS: RefCell<Vec<(u32, u32, u32)>> = const { RefCell::new(Vec::new()) };
    /// The menu and the item in it.
    static SHOWN: Cell<(u32, u32)> = const { Cell::new((0, 0)) };
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, _: ...) {}
unsafe extern "C" fn text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn armory_weapon(_: *mut HfMod, menu: *mut u32) -> u32 {
    // SAFETY: the crate passes room for it.
    unsafe { *menu = SHOWN.get().0 };
    SHOWN.get().1
}
unsafe extern "C" fn item_pick(_: *mut HfMod, item: u32, slot: u32) -> u32 {
    PICKS.with_borrow(|picks| picks.iter().rev().find(|pick| (pick.0, pick.1) == (item, slot)).map_or(0, |pick| pick.2))
}
unsafe extern "C" fn set_item_pick(_: *mut HfMod, item: u32, slot: u32, pick: u32) -> c_int {
    if pick == 0 {
        return 1;
    }
    PICKS.with_borrow_mut(|picks| picks.push((item, slot, pick)));
    0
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
        (*table).armory_weapon = Some(armory_weapon);
        (*table).item_pick = Some(item_pick);
        (*table).set_item_pick = Some(set_item_pick);
        run(table, module, init)
    };
    assert_eq!(code, 0);
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init);
}

#[test]
fn the_armory_shows_an_item_or_none() {
    load(|hf| {
        assert_eq!(hf.armory()?, None);
        SHOWN.set((sys::HF_MENU_ARMORY, 0));
        let view = hf.armory()?.unwrap();
        assert_eq!((view.screen, view.item), (ArmoryScreen::Items, None));
        SHOWN.set((sys::HF_MENU_CUSTOMIZE, 5));
        let view = hf.armory()?.unwrap();
        assert_eq!((view.screen, view.item), (ArmoryScreen::Customize, Some(ItemId(5))));
        SHOWN.set((7, 0));
        assert_eq!(hf.armory()?, None);
        Ok(())
    });
}

#[test]
fn a_slot_has_what_was_put_in_it() {
    load(|hf| {
        let rifle = ItemId(5);
        assert_eq!(hf.item_pick(rifle, slot::AMMUNITION)?, None);
        hf.set_item_pick(rifle, slot::AMMUNITION, AttachmentId(8))?;
        hf.set_item_pick(rifle, slot::PAINT, PaintId(9))?;
        assert_eq!(hf.item_pick(rifle, slot::AMMUNITION)?, Some(AttachmentId(8)));
        assert_eq!(hf.item_pick(rifle, slot::PAINT)?, Some(PaintId(9)));
        assert_eq!(hf.item_pick(rifle, slot::OPTIC)?, None);
        let refused = hf.set_item_pick(rifle, slot::MUZZLE, AttachmentId(0));
        assert!(matches!(refused, Err(Error::Refused { call: "set_item_pick", .. })));
        Ok(())
    });
    assert_eq!(PICKS.take(), [(5, 6, 8), (5, 3, 9)]);
}

#[test]
fn the_released_hellforge_says_nothing_of_the_armory() {
    load_with(20, offset_of!(HfApi, add_booster), |hf| {
        let old = |call, needs| Error::Unsupported { call, needs, has: 20 };
        assert_eq!(hf.armory(), Err(old("armory_weapon", 22)));
        assert_eq!(hf.item_pick(ItemId(5), slot::OPTIC), Err(old("item_pick", 23)));
        Ok(())
    });
}
