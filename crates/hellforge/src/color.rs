/// A colour as screens have it, in sRGB, with its opacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red, green and blue.
    pub rgb: [u8; 3],
    /// 255 is opaque.
    pub alpha: u8,
}

impl Color {
    /// An opaque colour as on the web: `0xFFE900` is `#FFE900`. What is above its 24 bits is left out.
    pub const fn rgb(rgb: u32) -> Self {
        let [_, red, green, blue] = rgb.to_be_bytes();
        Self { rgb: [red, green, blue], alpha: 255 }
    }

    /// The same colour with another opacity, of which 255 is opaque.
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self { alpha, ..self }
    }

    /// Red, green and blue from 0 to 1 as light adds up, which is how the game mixes them. The opacity is left out.
    pub(crate) fn to_linear(self) -> [f32; 3] {
        self.rgb.map(|part| {
            let part = f32::from(part) / 255.0;
            if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
        })
    }

    /// The opaque colour that is nearest to one from [`to_linear`](Self::to_linear).
    pub(crate) fn from_linear(rgb: [f32; 3]) -> Self {
        let part = |part: f32| {
            let part = if part <= 0.003_130_8 { part * 12.92 } else { 1.055 * part.powf(1.0 / 2.4) - 0.055 };
            // A cast keeps to the range.
            (part * 255.0).round() as u8
        };
        Self { rgb: rgb.map(part), alpha: 255 }
    }
}
