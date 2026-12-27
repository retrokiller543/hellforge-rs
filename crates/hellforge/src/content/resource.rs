use std::fmt;
use std::marker::PhantomData;

use super::reason::InvalidReason;
use crate::Error;

/// A model, in a [`Resource`].
#[derive(Debug)]
pub enum Unit {}

/// A particle effect, in a [`Resource`].
#[derive(Debug)]
pub enum Particles {}

/// A material, in a [`Resource`].
#[derive(Debug)]
pub enum Material {}

/// A texture, in a [`Resource`].
#[derive(Debug)]
pub enum Texture {}

/// An icon, in a [`Resource`]: a texture, and the material of the same name that draws it.
#[derive(Debug)]
pub enum Icon {}

/// A bank of sounds, in a [`Resource`].
#[derive(Debug)]
pub enum SoundBank {}

/// Something that has no type here, in a [`Resource`].
#[derive(Debug)]
pub enum Other {}

/// The name of something in the mod's own data, such as a model that its `hellforge-data.json` builds.
///
/// `T` is what it is, such as a [`Unit`] or [`Particles`]. [`resources!`](macro@crate::resources) makes these from that file.
/// Nothing checks that the data has a name from [`new`](Self::new). Start the name with your own name and the mod's, as in
/// `yourname/your_mod/rifle`: it is shared with the game and every other mod.
pub struct Resource<T> {
    name: &'static str,
    of: PhantomData<fn() -> T>,
}

impl<T> Resource<T> {
    /// A name known when the mod is built.
    ///
    /// # Panics
    ///
    /// When the name is empty, 192 bytes or longer, or has a NUL. In a `const`, that is a compile error.
    pub const fn new(name: &'static str) -> Self {
        if let Err(reason) = check_name(name, UNIT_NAME) {
            panic!("{}", reason.text());
        }
        Self { name, of: PhantomData }
    }

    /// A name made in init. It is kept in memory for the session.
    pub fn from_string(name: String) -> Result<Self, Error> {
        match check_name(&name, UNIT_NAME) {
            Ok(()) => Ok(Self { name: name.leak(), of: PhantomData }),
            Err(reason) => Err(Error::Invalid { content: name, reason }),
        }
    }

    /// The name.
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// The game's id of it, which [fields](crate::fields) that name a resource hold.
    pub const fn hash(self) -> u64 {
        hash(self.name)
    }
}

impl<T> Clone for Resource<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Resource<T> {}

impl<T> fmt::Debug for Resource<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Resource").field(&self.name).finish()
    }
}

/// HellForge's buffer for a weapon's unit, and for its name.
pub(super) const UNIT_NAME: usize = 192;

/// Whether HellForge can hold the name in a buffer of this size, whose last byte is a NUL.
pub(super) const fn check_name(name: &str, buffer: usize) -> Result<(), InvalidReason> {
    let bytes = name.as_bytes();
    if bytes.is_empty() {
        return Err(InvalidReason::NameEmpty);
    }
    if bytes.len() >= buffer {
        return Err(InvalidReason::NameTooLong);
    }
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0 {
            return Err(InvalidReason::NameHasNul);
        }
        i += 1;
    }
    Ok(())
}

/// The game's hash of a resource's name: 64-bit MurmurHash2 (64A) with seed 0. HellForge's `resource_hash` is the same.
pub(crate) const fn hash(name: &str) -> u64 {
    const M: u64 = 0xc6a4_a793_5bd1_e995;
    let b = name.as_bytes();
    let mut h = (b.len() as u64).wrapping_mul(M);
    let mut i = 0;
    while i + 8 <= b.len() {
        let mut k = 0u64;
        let mut j = 0;
        while j < 8 {
            k |= (b[i + j] as u64) << (8 * j);
            j += 1;
        }
        k = k.wrapping_mul(M);
        k ^= k >> 47;
        k = k.wrapping_mul(M);
        h = (h ^ k).wrapping_mul(M);
        i += 8;
    }
    if i < b.len() {
        let mut j = 0;
        while i + j < b.len() {
            h ^= (b[i + j] as u64) << (8 * j);
            j += 1;
        }
        h = h.wrapping_mul(M);
    }
    h ^= h >> 47;
    h = h.wrapping_mul(M);
    h ^ (h >> 47)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_games() {
        // From HellForge's log of what it registered, for names whose lengths differ in the last block.
        assert_eq!(hash("emil/talon/flamer"), 0xf3ad66a8c05fbe80);
        assert_eq!(hash("emil/talon/long_scythe"), 0x537434fa70245cad);
        assert_eq!(hash("skyeshade/talon_liberator/assault_rifle_talon"), 0x9f126551b2e5748c);
    }

    #[test]
    fn a_name_fits_hellforges_buffer() {
        assert!(Resource::<Unit>::from_string("a".repeat(191)).is_ok());
        for name in [String::new(), "a".repeat(192), "a\0b".to_owned()] {
            assert!(matches!(Resource::<Unit>::from_string(name), Err(Error::Invalid { .. })));
        }
    }
}
