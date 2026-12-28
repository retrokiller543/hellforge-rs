//! Screens in the game's own UI, made as the game makes its own: from XAML, with the game's styles and controls.
//!
//! The XAML is a file of the mod's crate, and [`xaml!`](crate::xaml) makes a constant of it and of each element that has a
//! name:
//!
//! ```xml
//! <Grid xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"
//!       xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" Background="#B0000000">
//!   <StackPanel HorizontalAlignment="Center" VerticalAlignment="Center">
//!     <TextBlock x:Name="Title" Style="{StaticResource Headerstyle}" Text="REQUISITION"/>
//!     <TextBlock x:Name="Body" Style="{StaticResource Body_Medium}" Text="Nothing bought yet."/>
//!     <Button x:Name="Buy" Content="BUY"/>
//!   </StackPanel>
//! </Grid>
//! ```
//!
//! ```ignore
//! mod shop {
//!     hellforge::xaml!("ui/shop.xaml");
//! }
//!
//! fn open(hf: &Mod<Game>) -> Result {
//!     let screen = hf.open_menu(shop::XAML)?;
//!     screen.on_click(hf, shop::BUY, move |hf| {
//!         let _ = screen.set_property(hf, shop::BODY, property::TEXT, "Bought one.");
//!     })?;
//!     screen.on_close(hf, |hf| hf.log("the shop closed"))?;
//!     Ok(())
//! }
//! ```
//!
//! A [menu](Mod::open_menu) has the cursor and takes clicks. An [overlay](Mod::open_overlay) is over the game, for a counter
//! or a timer. Only this machine's player sees them.
//!
//! With the `nightly` feature, [`Mod::add_menu_tab`] puts a tab on one of the game's own menus, for a mod to show a screen while it is picked.
//!
//! Every call here can come from any thread, and the game does it in a later update. So what the game does not know, such as
//! a style, is not an error here: the mod's log says it.
//!
//! In all mods together there can be 64 screens in a session, also closed ones, and 256 listeners for clicks. Open a screen
//! once and hide it with [`VISIBILITY`](property::VISIBILITY) if it comes and goes.

use std::ffi::{CStr, CString, c_char, c_int};
use std::fmt;
use std::marker::PhantomData;
use std::num::NonZeroI32;

use hellforge_sys as sys;

use crate::content::InvalidReason;
use crate::listen::on_screen;
use crate::module::api_fn;
use crate::{Context, Error, Game, Mod};

pub mod property;
#[cfg(feature = "nightly")]
mod tab;

use property::{Property, Value};
#[cfg(feature = "nightly")]
pub use tab::TabBar;

/// The first mod SDK with screens.
const NEEDS: u32 = 19;
/// HellForge cuts a longer name of an element or a property.
const LONGEST: usize = 63;

/// A screen's XAML. [`xaml!`](crate::xaml) makes a constant of a file's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Xaml<'a> {
    /// The XAML itself.
    Text(&'a str),
    /// A file in the mod's folder, such as `ui/shop.xaml`, of at most 4 MB. HellForge reads it each time a screen opens, so
    /// it can be edited while the game runs.
    File(&'a str),
}

/// An element of a screen, by its `x:Name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Element<'a>(&'a str);

/// An element that can be clicked, by its `x:Name`: a `Button`, a `CheckBox`, a `MenuItem` or another with a `Command`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Button<'a>(&'a str);

/// Whether an element or a property can have this name.
const fn check_name(name: &str) {
    assert!(!name.is_empty() && name.len() <= LONGEST, "a name has 1 to 63 bytes");
    let mut i = 0;
    while i < name.len() {
        assert!(name.as_bytes()[i] != 0, "a name has no NUL");
        i += 1;
    }
}

impl<'a> Element<'a> {
    /// The outermost element of the screen, which needs no name.
    pub const ROOT: Element<'static> = Element("");

    /// The one with this name.
    ///
    /// # Panics
    ///
    /// For a name that is empty, over 63 bytes or has a NUL. In a `const`, that is a compile error.
    pub const fn new(name: &'a str) -> Self {
        check_name(name);
        Self(name)
    }

    /// Its name.
    pub const fn name(self) -> &'a str {
        self.0
    }
}

impl<'a> Button<'a> {
    /// The one with this name.
    ///
    /// # Panics
    ///
    /// For a name that is empty, over 63 bytes or has a NUL. In a `const`, that is a compile error.
    pub const fn new(name: &'a str) -> Self {
        check_name(name);
        Self(name)
    }

    /// Its name.
    pub const fn name(self) -> &'a str {
        self.0
    }
}

impl<'a> From<Button<'a>> for Element<'a> {
    fn from(button: Button<'a>) -> Self {
        Self(button.0)
    }
}

/// A [`Screen`] that is a menu, from [`Mod::open_menu`].
#[derive(Debug)]
pub enum Menu {}

/// A [`Screen`] over the game, from [`Mod::open_overlay`].
#[derive(Debug)]
pub enum Overlay {}

/// A screen that a mod opened: a [`Menu`] or an [`Overlay`].
///
/// It is only an id, so it can be copied and kept in a listener. A screen that has closed stays closed, and what is asked of
/// it then does nothing.
pub struct Screen<K> {
    id: NonZeroI32,
    kind: PhantomData<fn() -> K>,
}

impl<K> Clone for Screen<K> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<K> Copy for Screen<K> {}

impl<K> PartialEq for Screen<K> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<K> Eq for Screen<K> {}

impl<K> fmt::Debug for Screen<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Screen").field(&self.id).finish()
    }
}

/// # Screens
impl<C: Context> Mod<C> {
    /// Opens a menu, as the game's own are: the cursor shows, the player does not move, and Back (Esc) closes it.
    ///
    /// It shows once no menu of the game is open, on the ship or in a mission. Only one menu of a mod can be open at a time.
    /// Needs mod SDK 19.
    pub fn open_menu(&self, xaml: Xaml<'_>) -> Result<Screen<Menu>, Error> {
        self.open(xaml, sys::HF_UI_MENU)
    }

    /// Opens a screen over the game, on the ship and in missions, until the mod closes it. It cannot be clicked:
    ///
    /// ```compile_fail,E0599
    /// # use hellforge::{Error, Game, Mod, ui::{Button, Xaml}};
    /// # fn example(hf: &Mod<Game>, xaml: Xaml) -> Result<(), Error> {
    /// hf.open_overlay(xaml)?.on_click(hf, Button::new("Buy"), |_| {})
    /// # }
    /// ```
    ///
    /// Needs mod SDK 19.
    pub fn open_overlay(&self, xaml: Xaml<'_>) -> Result<Screen<Overlay>, Error> {
        self.open(xaml, sys::HF_UI_OVERLAY)
    }

    fn open<K>(&self, xaml: Xaml<'_>, kind: u32) -> Result<Screen<K>, Error> {
        let ui_open = self.require("ui_open", NEEDS, api_fn!(self, ui_open))?;
        let source = match xaml {
            // HellForge takes what does not start with it for a file.
            Xaml::Text(text) => {
                let text = text.trim_start_matches('\u{FEFF}').trim_start();
                if !text.starts_with('<') {
                    return Err(Error::Invalid { content: "a screen".to_owned(), reason: InvalidReason::ScreenXaml });
                }
                text
            }
            Xaml::File(file) => file,
        };
        let source = c_text(source);
        // SAFETY: the loader's function, with this mod and a C string, which it copies. It has a lock of its own, so any
        // thread may call it.
        let id = unsafe { ui_open(self.raw().as_ptr(), source.as_ptr(), kind) };
        let id = NonZeroI32::new(id).ok_or_else(|| Error::refused(self, "ui_open"))?;
        Ok(Screen { id, kind: PhantomData })
    }
}

impl<K> Screen<K> {
    /// Sets a property of an element, one of those in [`property`] or another by its name.
    ///
    /// ```
    /// # use hellforge::{Color, Error, Game, Mod, ui::{Element, Overlay, Screen, property::{self, Visibility}}};
    /// const COUNT: Element = Element::new("Count"); // as `xaml!` makes it
    ///
    /// # fn example(hf: &Mod<Game>, screen: Screen<Overlay>, kills: u32) -> Result<(), Error> {
    /// screen.set_property(hf, COUNT, property::TEXT, &kills.to_string())?;
    /// screen.set_property(hf, COUNT, property::FOREGROUND, Color::rgb(0xFFE900))?;
    /// screen.set_property(hf, Element::ROOT, property::VISIBILITY, Visibility::Visible)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// Needs mod SDK 19.
    pub fn set_property<'e, T: Value + ?Sized>(
        self,
        hf: &Mod<impl Context>,
        element: impl Into<Element<'e>>,
        property: Property<T>,
        value: T::Set<'_>,
    ) -> Result<(), Error> {
        let ui_set = hf.require("ui_set", NEEDS, api_fn!(hf, ui_set))?;
        let element = c_text(element.into().0);
        let (property, value) = (c_text(property.name()), c_text(&T::text(value)));
        let (element, property, value) = (element.as_ptr(), property.as_ptr(), value.as_ptr());
        // SAFETY: as in `open`.
        done(hf, "ui_set", unsafe { ui_set(hf.raw().as_ptr(), self.id.get(), element, property, value) })
    }

    /// Calls the listener on the game thread when the screen closes, because the mod or the player closes it.
    ///
    /// A screen has one: a second takes the place of the first. If the screen never opened, such as for XAML that the game
    /// does not take, it is not called. Needs mod SDK 19.
    pub fn on_close(
        self,
        hf: &Mod<impl Context>,
        listener: impl Fn(&Mod<Game>) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.listen(hf, "a screen's on_close", None, listener)
    }

    fn listen(
        self,
        hf: &Mod<impl Context>,
        name: &'static str,
        element: Option<&str>,
        listener: impl Fn(&Mod<Game>) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        let ui_on = hf.require("ui_on", NEEDS, api_fn!(hf, ui_on))?;
        let element = element.map(c_text);
        let element = element.as_deref().map_or(std::ptr::null::<c_char>(), CStr::as_ptr);
        on_screen(hf, name, listener, |callback, user| {
            // SAFETY: as in `open`, and the callback is the one made for this `user`.
            done(hf, "ui_on", unsafe { ui_on(hf.raw().as_ptr(), self.id.get(), element, callback, user) })
        })
    }

    /// Closes the screen.
    ///
    /// Needs mod SDK 19.
    pub fn close(self, hf: &Mod<impl Context>) -> Result<(), Error> {
        let ui_close = hf.require("ui_close", NEEDS, api_fn!(hf, ui_close))?;
        // SAFETY: as in `open`.
        done(hf, "ui_close", unsafe { ui_close(hf.raw().as_ptr(), self.id.get()) })
    }
}

impl Screen<Menu> {
    /// Calls the listener on the game thread when the button is clicked. A button has one: a second takes the place of the
    /// first.
    ///
    /// Needs mod SDK 19.
    pub fn on_click(
        self,
        hf: &Mod<impl Context>,
        button: Button<'_>,
        listener: impl Fn(&Mod<Game>) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.listen(hf, "a screen's on_click", Some(button.0), listener)
    }
}

/// C text ends at the first NUL, so one inside is replaced.
fn c_text(text: &str) -> CString {
    CString::new(text.replace('\0', "\u{FFFD}")).expect("the NULs are replaced")
}

/// These answer 0 when all is well.
fn done(hf: &Mod<impl Context>, call: &'static str, answer: c_int) -> Result<(), Error> {
    if answer == 0 { Ok(()) } else { Err(Error::refused(hf, call)) }
}
