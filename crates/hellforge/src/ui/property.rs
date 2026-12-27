//! What can be [set](super::Screen::set_property) of an element, each with the type of its values.
//!
//! These are the usual ones. Any other property of the element has a [`Property::new`].

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;

use crate::Color;

/// A property of an element, whose value is a `T`.
///
/// ```
/// use hellforge::ui::property::Property;
///
/// const MAX_LINES: Property<i32> = Property::new("MaxLines");
/// ```
pub struct Property<T: ?Sized> {
    name: &'static str,
    value: PhantomData<fn(&T)>,
}

impl<T: Value + ?Sized> Property<T> {
    /// The one with this name. When the element does not have it, or it does not take the value, the mod's log says so.
    ///
    /// # Panics
    ///
    /// For a name that is empty, over 63 bytes or has a NUL. In a `const`, that is a compile error.
    pub const fn new(name: &'static str) -> Self {
        super::check_name(name);
        Self { name, value: PhantomData }
    }

    /// Its name.
    pub const fn name(self) -> &'static str {
        self.name
    }
}

impl<T: ?Sized> Clone for Property<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: ?Sized> Copy for Property<T> {}

impl<T: ?Sized> fmt::Debug for Property<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Property").field(&self.name).finish()
    }
}

/// The text of a `TextBlock` or a `TextBox`.
pub const TEXT: Property<str> = Property::new("Text");
/// Whether the element shows.
pub const VISIBILITY: Property<Visibility> = Property::new("Visibility");
/// Whether the element can be used, such as clicked.
pub const IS_ENABLED: Property<bool> = Property::new("IsEnabled");
/// Whether a `CheckBox` or a `RadioButton` is checked.
pub const IS_CHECKED: Property<bool> = Property::new("IsChecked");
/// The colour of text.
pub const FOREGROUND: Property<Color> = Property::new("Foreground");
/// The colour behind the element.
pub const BACKGROUND: Property<Color> = Property::new("Background");
/// The colour of the element's border.
pub const BORDER_BRUSH: Property<Color> = Property::new("BorderBrush");
/// The colour of a shape, such as a `Rectangle`.
pub const FILL: Property<Color> = Property::new("Fill");
/// How opaque the element is, 0 to 1.
pub const OPACITY: Property<f32> = Property::new("Opacity");
/// How wide the element is.
pub const WIDTH: Property<f32> = Property::new("Width");
/// How high the element is.
pub const HEIGHT: Property<f32> = Property::new("Height");
/// How large text is.
pub const FONT_SIZE: Property<f32> = Property::new("FontSize");
/// How far a `ProgressBar` or a `Slider` is.
pub const VALUE: Property<f32> = Property::new("Value");
/// Where a `ProgressBar` or a `Slider` ends.
pub const MAXIMUM: Property<f32> = Property::new("Maximum");

/// Whether an element shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Visibility {
    /// It shows.
    Visible,
    /// It does not show, and leaves its place empty.
    Hidden,
    /// It does not show, and has no place.
    Collapsed,
}

mod sealed {
    pub trait Sealed {}
}

/// A type of the values of a [`Property`].
///
/// Only this crate implements it. What has no type here is a `Property<str>`, whose values are as XAML has them.
pub trait Value: sealed::Sealed {
    /// What [`set_property`](super::Screen::set_property) takes.
    type Set<'a>;

    /// The value as XAML has it.
    #[doc(hidden)]
    fn text<'a>(value: Self::Set<'a>) -> Cow<'a, str>;
}

impl sealed::Sealed for str {}
impl Value for str {
    type Set<'a> = &'a str;

    fn text<'a>(value: Self::Set<'a>) -> Cow<'a, str> {
        value.into()
    }
}

macro_rules! values {
    ($($type:ident($value:ident) => $text:expr;)*) => {$(
        impl sealed::Sealed for $type {}
        impl Value for $type {
            type Set<'a> = $type;

            fn text<'a>($value: $type) -> Cow<'a, str> {
                $text.into()
            }
        }
    )*};
}
values! {
    bool(value) => if value { "True" } else { "False" };
    i32(value) => value.to_string();
    u32(value) => value.to_string();
    f32(value) => value.to_string();
    f64(value) => value.to_string();
    Visibility(value) => match value {
        Visibility::Visible => "Visible",
        Visibility::Hidden => "Hidden",
        Visibility::Collapsed => "Collapsed",
    };
    Color(value) => {
        let Color { rgb: [red, green, blue], alpha } = value;
        format!("#{alpha:02X}{red:02X}{green:02X}{blue:02X}")
    };
}
