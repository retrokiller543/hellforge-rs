//! Screens in the game's UI, against a stand-in for the loader's table that writes down what it gets.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};
use std::panic::catch_unwind;
use std::sync::Arc;

use hellforge::content::InvalidReason;
#[cfg(feature = "nightly")]
use hellforge::id::TextId;
use hellforge::sys::{self, HfApi, HfMod};
#[cfg(feature = "nightly")]
use hellforge::ui::TabBar;
use hellforge::ui::property::{self, Property, Visibility};
use hellforge::ui::{Button, Element, Xaml};
use hellforge::{__private::run, Color, Error, Init, Mod, Result};

mod shop {
    hellforge::xaml!("tests/shop.xaml");
}

type Listener = (Option<String>, sys::HfUiCallback, *mut c_void);

thread_local! {
    static CALLS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LISTENERS: RefCell<Vec<Listener>> = const { RefCell::new(Vec::new()) };
    static TABS: RefCell<Vec<(sys::HfMenuTabCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static REFUSES: Cell<bool> = const { Cell::new(false) };
}

fn text(at: *const c_char) -> String {
    // SAFETY: the crate passes C strings.
    unsafe { CStr::from_ptr(at) }.to_str().unwrap().to_owned()
}

/// 1 when it is refused.
fn call(text: String) -> c_int {
    CALLS.with_borrow_mut(|calls| calls.push(text));
    REFUSES.get().into()
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = text(unsafe { arguments.next_arg::<*const c_char>() });
    LOG.with_borrow_mut(|log| log.push(line));
}
unsafe extern "C" fn mod_text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn last_log(_: *mut HfMod) -> *const c_char {
    c"ui_open: no".as_ptr()
}
unsafe extern "C" fn set_status(_: *mut HfMod, status: *const c_char) {
    call(format!("status {}", text(status)));
}
unsafe extern "C" fn ui_open(_: *mut HfMod, xaml: *const c_char, kind: u32) -> c_int {
    let xaml = text(xaml);
    let refused = call(format!("open {kind} {}", xaml.lines().next().unwrap()));
    if refused == 0 { 4 } else { 0 }
}
unsafe extern "C" fn ui_set(
    _: *mut HfMod,
    screen: c_int,
    element: *const c_char,
    property: *const c_char,
    value: *const c_char,
) -> c_int {
    call(format!("set {screen} {:?} {} {}", text(element), text(property), text(value)))
}
unsafe extern "C" fn ui_on(
    _: *mut HfMod,
    screen: c_int,
    element: *const c_char,
    callback: sys::HfUiCallback,
    user: *mut c_void,
) -> c_int {
    let element = (!element.is_null()).then(|| text(element));
    let refused = call(format!("on {screen} {element:?}"));
    if refused == 0 {
        LISTENERS.with_borrow_mut(|listeners| listeners.push((element, callback, user)));
    }
    refused
}
unsafe extern "C" fn ui_close(_: *mut HfMod, screen: c_int) -> c_int {
    call(format!("close {screen}"))
}

unsafe extern "C" fn add_menu_tab(
    _: *mut HfMod,
    bar: u32,
    label: *const c_char,
    callback: sys::HfMenuTabCallback,
    user: *mut c_void,
) -> u32 {
    if call(format!("tab {bar} {}", text(label))) != 0 {
        return 0;
    }
    TABS.with_borrow_mut(|tabs| tabs.push((callback, user)));
    1
}
unsafe extern "C" fn add_text(_: *mut HfMod, key: *const c_char, words: *const c_char) -> u32 {
    if call(format!("text {} {}", text(key), text(words))) == 0 { 0xAB } else { 0 }
}
unsafe extern "C" fn set_text(_: *mut HfMod, id: u32, words: *const c_char) -> c_int {
    call(format!("set text {id:x} {}", text(words)))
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
        (*table).mod_id = Some(mod_text);
        (*table).mod_folder = Some(mod_text);
        (*table).last_log = Some(last_log);
        (*table).set_status = Some(set_status);
        (*table).ui_open = Some(ui_open);
        (*table).ui_set = Some(ui_set);
        (*table).ui_on = Some(ui_on);
        (*table).ui_close = Some(ui_close);
        (*table).add_menu_tab = Some(add_menu_tab);
        (*table).add_text = Some(add_text);
        (*table).set_text = Some(set_text);
        run(table, module, init)
    };
    assert_eq!((code, LOG.take()), (0, vec![]));
}

fn load(init: impl FnOnce(&Mod<Init>) -> Result) {
    load_with(sys::HF_MOD_SDK_VERSION, size_of::<HfApi>(), init);
}

/// The player clicks the element, or closes the screen.
fn click(element: Option<&str>) {
    let listeners = LISTENERS.with_borrow(Clone::clone);
    let (_, callback, user) = listeners.iter().find(|(of, ..)| of.as_deref() == element).unwrap();
    // SAFETY: the crate's callback with its own `user`.
    unsafe { callback.unwrap()(std::ptr::null_mut(), 4, c"".as_ptr(), *user) }
}

#[test]
fn a_menu_is_opened_changed_and_closed() {
    load(|hf| {
        let screen = hf.open_menu(shop::XAML)?;
        screen.on_click(hf, shop::BUY_ONE, move |hf| {
            hf.log("bought");
            screen.set_property(hf, shop::BODY, property::TEXT, &format!("{} left", 3)).unwrap();
        })?;
        screen.on_close(hf, |_| panic!("oh no"))?;
        screen.set_property(hf, shop::BUY_ONE, property::IS_ENABLED, false)?;
        screen.set_property(hf, Element::ROOT, property::VISIBILITY, Visibility::Collapsed)?;
        screen.close(hf)?;
        Ok(())
    });
    click(Some("BuyOne"));
    click(None);
    click(None);
    assert_eq!(LOG.take(), ["bought", "a screen's on_close panicked and is off for the rest of the session: oh no"]);
    let expected = [
        r#"open 1 <Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation""#,
        r#"on 4 Some("BuyOne")"#,
        "on 4 None",
        r#"set 4 "BuyOne" IsEnabled False"#,
        r#"set 4 "" Visibility Collapsed"#,
        "close 4",
        r#"set 4 "Body" Text 3 left"#,
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn values_are_as_xaml_has_them() {
    const COLUMN: Property<i32> = Property::new("Grid.Column");
    load(|hf| {
        let screen = hf.open_overlay(Xaml::File("ui/a.xaml"))?;
        let yellow = Color::rgb(0xFFE900);
        screen.set_property(hf, Element::ROOT, property::FOREGROUND, yellow)?;
        screen.set_property(hf, Element::ROOT, property::BACKGROUND, yellow.with_alpha(0x0A))?;
        screen.set_property(hf, Element::ROOT, property::OPACITY, 0.25)?;
        screen.set_property(hf, Element::ROOT, COLUMN, -1)?;
        screen.set_property(hf, Element::ROOT, property::TEXT, "a\0b")?;
        Ok(())
    });
    let expected = [
        "open 0 ui/a.xaml",
        r##"set 4 "" Foreground #FFFFE900"##,
        r##"set 4 "" Background #0AFFE900"##,
        r#"set 4 "" Opacity 0.25"#,
        r#"set 4 "" Grid.Column -1"#,
        "set 4 \"\" Text a\u{FFFD}b",
    ];
    assert_eq!(CALLS.take(), expected);
}

#[test]
fn text_that_is_not_xaml_is_not_taken_for_a_file() {
    load(|hf| {
        hf.open_overlay(Xaml::Text("\u{FEFF}\n <Grid/>"))?;
        let invalid = Error::Invalid { content: "a screen".to_owned(), reason: InvalidReason::ScreenXaml };
        assert_eq!(hf.open_overlay(Xaml::Text("ui/a.xaml")), Err(invalid));
        Ok(())
    });
    assert_eq!(CALLS.take(), ["open 0 <Grid/>"]);
}

#[test]
fn a_refusal_is_an_error_and_drops_the_listener() {
    load(|hf| {
        let screen = hf.open_menu(shop::XAML)?;
        REFUSES.set(true);
        let refused = |call, reason: &str| Err(Error::Refused { call, reason: Some(reason.to_owned()) });
        assert_eq!(hf.open_menu(shop::XAML).map(drop), refused("ui_open", "no"));
        let alive = Arc::new(());
        let held = alive.clone();
        assert_eq!(screen.on_close(hf, move |_| drop(held.clone())), refused("ui_on", "ui_open: no"));
        assert_eq!(Arc::strong_count(&alive), 1);
        assert_eq!(screen.close(hf), refused("ui_close", "ui_open: no"));
        Ok(())
    });
}

#[test]
fn an_older_hellforge_has_no_screens() {
    load_with(18, offset_of!(HfApi, ui_open), |hf| {
        let old = Error::Unsupported { call: "ui_open", needs: 19, has: 18 };
        assert_eq!(hf.open_overlay(shop::XAML), Err(old));
        Ok(())
    });
}

#[test]
fn a_name_that_hellforge_would_cut_is_no_name() {
    for name in ["", "a\0", &"a".repeat(64)] {
        assert!(catch_unwind(|| Element::new(name)).is_err());
        assert!(catch_unwind(|| Button::new(name)).is_err());
    }
    assert_eq!(Element::new(&"a".repeat(63)).name().len(), 63);
}

#[test]
fn a_mod_has_a_status() {
    load(|hf| Ok(hf.set_status(format_args!("{} kills", 3))?));
    assert_eq!(CALLS.take(), ["status 3 kills"]);
}

#[cfg(feature = "nightly")]
#[test]
fn a_tab_tells_when_it_is_picked_and_left() {
    let kept = Arc::new(());
    let in_listener = kept.clone();
    load(move |hf| {
        hf.add_menu_tab(TabBar::ArmoryWeapons, "SUPPORT", |hf, picked| hf.log(picked))?;
        REFUSES.set(true);
        let refused = hf.add_menu_tab(TabBar::Loadout, "FULL", move |_, _| {
            let _ = &in_listener;
        });
        REFUSES.set(false);
        assert!(matches!(refused, Err(Error::Refused { call: "add_menu_tab", .. })));
        Ok(())
    });
    assert_eq!(Arc::strong_count(&kept), 1, "a listener that is refused is dropped");
    for (callback, user) in TABS.take() {
        for selected in [1, 0] {
            // SAFETY: the crate's callback with its own `user`.
            unsafe { callback.unwrap()(std::ptr::null_mut(), 1, selected, user) }
        }
    }
    assert_eq!(LOG.take(), ["true", "false"]);
    assert_eq!(CALLS.take(), ["tab 1 SUPPORT", "tab 4 FULL"]);
}

#[cfg(feature = "nightly")]
#[test]
fn texts_have_ids() {
    load(|hf| {
        assert_eq!(hf.add_text("label", "Support"), Ok(TextId(0xAB)));
        assert_eq!(hf.set_text(TextId(0x12), "Weapons"), Ok(()));
        let empty = hf.add_text("label", "").unwrap_err();
        assert!(matches!(empty, Error::Invalid { reason: InvalidReason::TextKey, .. }), "{empty}");
        REFUSES.set(true);
        assert!(matches!(hf.add_text("label", "Support"), Err(Error::Refused { call: "add_text", .. })));
        assert!(matches!(hf.set_text(TextId(0x12), "Weapons"), Err(Error::Refused { call: "set_text", .. })));
        REFUSES.set(false);
        Ok(())
    });
}
