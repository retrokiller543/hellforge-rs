//! What the copies of a mod on the machines of a co-op lobby tell each other.
//!
//! There are two ways. A [message](#messages) tells the others that something happened. A [row](#the-hosts-table) of the
//! host's table says how something is, also to a player who joins later.
//!
//! # Messages
//!
//! A message is a type of the mod's own that has [`Message`]. [`Mod::send`] sends one, and
//! [`#[on(message)]`](macro@crate::on) listens for those of the type that the function takes:
//!
//! ```
//! use hellforge::coop::{Message, To};
//! use hellforge::event::Spawn;
//! use hellforge::id::{NetworkId, PeerId};
//! use hellforge::{Game, Mod, Result, on};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Serialize, Deserialize)]
//! struct Crowned {
//!     champion: NetworkId,
//!     lives: u8,
//! }
//!
//! impl Message for Crowned {}
//!
//! #[on(spawn)]
//! fn crown(hf: &Mod<Game>, spawn: &Spawn) -> Result {
//!     if spawn.has_authority && let Some(champion) = spawn.network {
//!         hf.send(To::Everyone, &Crowned { champion, lives: 3 })?;
//!     }
//!     Ok(())
//! }
//!
//! #[on(message)]
//! fn crowned(hf: &Mod<Game>, crowned: &Crowned, from: PeerId) -> Result {
//!     if let Some(entity) = hf.entity_of_network(crowned.champion)? {
//!         hf.log(format_args!("{from} crowned {entity}"));
//!     }
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! The mod needs the `serde` crate with its `derive` feature for that.
//!
//! # The host's table
//!
//! Each mod has a table that the host writes and every machine has a copy of. A row is a type of the mod's own that has
//! [`Row`], under a key of the type that it says. The host sets one with [`Mod::set_row`], every machine reads it with
//! [`Mod::row`], and [`#[on(row)]`](macro@crate::on) listens for changes:
//!
//! ```
//! use hellforge::coop::Row;
//! use hellforge::event::Kill;
//! use hellforge::id::NetworkId;
//! use hellforge::{Game, Mod, Result, Session, on};
//! use serde::{Deserialize, Serialize};
//!
//! #[derive(Serialize, Deserialize)]
//! struct Champion {
//!     lives: u8,
//! }
//!
//! impl Row for Champion {
//!     type Key = NetworkId;
//! }
//!
//! fn crown(hf: &Mod<Game>, enemy: NetworkId) -> Result {
//!     if !matches!(hf.session()?, Session::Joined { .. }) {
//!         hf.set_row(enemy, &Champion { lives: 3 })?;
//!     }
//!     Ok(())
//! }
//!
//! #[on(row)]
//! fn changed(hf: &Mod<Game>, enemy: NetworkId, champion: Option<&Champion>) {
//!     match champion {
//!         Some(champion) => hf.log(format_args!("{enemy} has {} lives", champion.lives)),
//!         None => hf.log(format_args!("{enemy} is no champion any more")),
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! A table has at most [`ROWS_MAX`] rows of all types together, of [`ROW_MAX`] bytes each. A row stays until the host
//! removes it or the lobby ends. In solo the table works as it does for a host.
//!
//! # What to know for both
//!
//! **Entities.** Each machine has its own [`EntityId`] for an entity, so a message with one in it does
//! not compile. Send its [`NetworkId`].
//!
//! ```compile_fail,E0277
//! use hellforge::id::EntityId;
//!
//! #[derive(serde::Serialize, serde::Deserialize)]
//! struct Crowned {
//!     champion: EntityId,
//! }
//! ```
//!
//! **Versions.** A type is told from the mod's others by its path, and its fields are sent without their names, so every
//! player needs the same build of the mod. HellForge makes sure of that for a mod with `"gameplay": true` in its manifest,
//! unless that also says `"coop": "per-player"`.
//!
//! **Trust.** A message comes from another player's machine. Check what it says before acting on it, as with a file
//! that someone sent.

use std::any::type_name;
use std::collections::BTreeMap;
use std::ptr;

use hellforge_sys as sys;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::content::resource::hash;
use crate::event::GameEvent;
use crate::id::*;
use crate::module::api_fn;
use crate::{Error, Game, Init, Mod, Session};

/// The name of a message's type starts it, as a hash.
const TAG: usize = size_of::<u64>();

/// How many bytes a [`Message`] can be.
pub const MESSAGE_MAX: usize = sys::HF_MESSAGE_MAX as usize - TAG;

/// A type whose values the mod sends to its copies on other machines, with [`Mod::send`].
///
/// It has nothing to implement: `impl Message for Crowned {}`. Serde says how it is sent, in the compact format of the
/// `postcard` crate, which does not have the fields' names. So `#[serde(flatten)]`, `#[serde(untagged)]` and
/// `#[serde(skip_serializing_if)]` do not work in one.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a message to the mod's copies on other machines",
    label = "add `impl Message for ... {{}}` to a type that derives serde's `Serialize` and `Deserialize`"
)]
pub trait Message: Serialize + DeserializeOwned + 'static {}

/// Which machines of the lobby get a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum To {
    /// Every other machine.
    Everyone,
    /// The host's. The host itself sends nothing with this.
    Host,
    /// One player's, such as the sender of a message that this one answers.
    Peer(PeerId),
}

impl To {
    fn to_raw(self) -> u64 {
        match self {
            Self::Everyone => sys::HF_TO_ALL,
            Self::Host => sys::HF_TO_HOST,
            Self::Peer(PeerId(peer)) => peer,
        }
    }
}

/// A message as HellForge brings it, of any type.
pub(crate) struct Received {
    from: PeerId,
    data: Vec<u8>,
}

impl GameEvent for Received {
    type Raw = sys::HfMessageEvent;
    const KIND: u32 = sys::HF_ON_MESSAGE;
    const NEEDS: u32 = 16;
    const LISTENER: &'static str = "on_message";

    fn from_raw(raw: &Self::Raw) -> Self {
        let data = &raw.data[..raw.data.len().min(raw.bytes as usize)];
        Self { from: PeerId(raw.from), data: data.to_vec() }
    }
}

fn tag<T>() -> [u8; TAG] {
    hash(type_name::<T>()).to_le_bytes()
}

/// What is wrong with a value that is [`Unsendable`](Error::Unsendable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum UnsendableReason {
    /// It has more bytes than HellForge sends.
    #[error("it is longer than {most} bytes")]
    TooLong {
        /// How many it can have: [`MESSAGE_MAX`] for a message, and [`ROW_MAX`] for a row.
        most: usize,
    },
    /// Its `Serialize` does something that the `postcard` format has no way to write.
    #[error("serde cannot write it in the `postcard` format")]
    Unwritable,
}

/// The value's bytes, which must fit in the buffer.
fn encode<'a, T: Serialize>(value: &T, buffer: &'a mut [u8]) -> Result<&'a [u8], Error> {
    let most = buffer.len();
    postcard::to_slice(value, buffer).map(|bytes| &*bytes).map_err(|error| {
        let reason = match error {
            postcard::Error::SerializeBufferFull => UnsendableReason::TooLong { most },
            _ => UnsendableReason::Unwritable,
        };
        Error::Unsendable { value: type_name::<T>(), reason }
    })
}

/// `None` when these are not the bytes of one.
fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Option<T> {
    match postcard::take_from_bytes(bytes) {
        Ok((value, [])) => Some(value),
        _ => None,
    }
}

/// # Co-op messages
///
/// See [`coop`](crate::coop).
impl Mod<Init> {
    /// Calls the listener when this mod on another machine of the lobby has [sent](Mod::send) an `M`, with the player whose
    /// machine it was.
    ///
    /// The mod can listen for each of its types. What it does not listen for is dropped. When the bytes are not those of an
    /// `M`, because the other machine has another build of the mod, the mod's log says so.
    ///
    /// Needs mod SDK 16.
    pub fn on_message<M: Message>(
        &self,
        listener: impl Fn(&Mod<Game>, &M, PeerId) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        let tag = tag::<M>();
        self.on_game::<Received>(0, move |hf, received| {
            let Some(bytes) = received.data.strip_prefix(&tag) else { return };
            match decode(bytes) {
                Some(message) => listener(hf, &message, received.from),
                None => hf.log(format_args!(
                    "a {} from {} cannot be read: does that player have another build of the mod?",
                    type_name::<M>(),
                    received.from
                )),
            }
        })
    }
}

/// # Co-op messages
///
/// See [`coop`](crate::coop).
impl Mod<Game> {
    /// Sends a message to this mod on other machines of the lobby, whose [`on_message`](Mod::on_message) listeners get it.
    ///
    /// Messages from one machine arrive in the order they were sent, for as long as both stay in the lobby. `Ok` means that
    /// HellForge has queued it. In solo there is nobody to send it to, so this does nothing.
    ///
    /// A message can have [`MESSAGE_MAX`] bytes, and a mod can send 64 a second. HellForge refuses more.
    ///
    /// Needs mod SDK 16.
    pub fn send<M: Message>(&self, to: To, message: &M) -> Result<(), Error> {
        let send = self.require("send", 16, api_fn!(self, send))?;
        let mut data = [0; TAG + MESSAGE_MAX];
        data[..TAG].copy_from_slice(&tag::<M>());
        let bytes = TAG + encode(message, &mut data[TAG..])?.len();
        // HellForge would refuse it, with a line in the log each time.
        if self.session()? == Session::Solo {
            return Ok(());
        }
        // SAFETY: the loader's function, with this mod, which copies this many bytes of the data.
        let refused = unsafe { send(self.raw().as_ptr(), to.to_raw(), data.as_ptr().cast(), bytes as u32) } != 0;
        if refused { Err(Error::refused(self, "send")) } else { Ok(()) }
    }
}

/// How many bytes a [`Row`] can be, without its key.
pub const ROW_MAX: usize = sys::HF_SHARE_VALUE_MAX as usize;

/// How many rows a mod's table can have, of all types together.
pub const ROWS_MAX: usize = sys::HF_SHARE_ROWS as usize;

/// A type whose values are rows of the mod's table, which the host sets for every machine: see [`Mod::set_row`].
///
/// ```
/// use hellforge::coop::Row;
///
/// #[derive(serde::Serialize, serde::Deserialize)]
/// struct Score(u32);
///
/// impl Row for Score {
///     type Key = (); // there is only one
/// }
/// ```
///
/// It is written as a [`Message`] is.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a row of the mod's co-op table",
    label = "add `impl Row for ...` with a `Key` to a type that derives serde's `Serialize` and `Deserialize`"
)]
pub trait Row: Serialize + DeserializeOwned + 'static {
    /// What tells one row of this type from another. Each type has its own keys.
    type Key: RowKey;
}

/// The key of a [`Row`]: a number, `()` for a type with only one row, or an id that is the same on every machine.
///
/// A mod's own type can be one too, such as an `enum`. HellForge's keys have room for 32 bits of it beside the row's type,
/// so a [`PeerId`] is not one: put it in the row.
pub trait RowKey: Copy {
    /// The key as a number.
    fn to_bits(self) -> u32;
    /// The key with this number, or `None` when it is not one.
    fn from_bits(bits: u32) -> Option<Self>;
}

impl RowKey for () {
    fn to_bits(self) -> u32 {
        0
    }

    fn from_bits(bits: u32) -> Option<Self> {
        (bits == 0).then_some(())
    }
}

macro_rules! number_keys {
    ($($number:ident)*) => {$(
        impl RowKey for $number {
            fn to_bits(self) -> u32 {
                self.into()
            }

            fn from_bits(bits: u32) -> Option<Self> {
                bits.try_into().ok()
            }
        }
    )*};
}
number_keys!(u8 u16 u32);

macro_rules! id_keys {
    ($($id:ident)*) => {$(
        impl RowKey for $id {
            fn to_bits(self) -> u32 {
                self.0
            }

            fn from_bits(bits: u32) -> Option<Self> {
                Some(Self(bits))
            }
        }
    )*};
}
id_keys! {
    NetworkId StratagemId ExplosionId ProjectileId ItemId DamageId ArcId BeamId StatusId BoosterId DifficultyLevel
}

/// The upper half of the keys of a type's rows.
fn row_type<T>() -> u32 {
    (hash(type_name::<T>()) >> 32) as u32
}

fn raw_key<R: Row>(key: R::Key) -> u64 {
    u64::from(row_type::<R>()) << 32 | u64::from(key.to_bits())
}

/// `None` when it is of another type.
fn key_of<R: Row>(raw: u64) -> Option<R::Key> {
    ((raw >> 32) as u32 == row_type::<R>()).then(|| R::Key::from_bits(raw as u32)).flatten()
}

/// A row without bytes would be none to HellForge, so a value that takes no bytes has this one.
const EMPTY: &[u8] = &[0];

fn decode_row<R: Row>(bytes: &[u8]) -> Option<R> {
    decode(bytes).or_else(|| if bytes == EMPTY { decode(&[]) } else { None })
}

/// A row as HellForge tells of its change, of any type. Without bytes it is removed.
pub(crate) struct Changed {
    key: u64,
    value: Vec<u8>,
}

impl GameEvent for Changed {
    type Raw = sys::HfShareEvent;
    const KIND: u32 = sys::HF_ON_SHARE;
    const NEEDS: u32 = 16;
    const LISTENER: &'static str = "on_row";

    fn from_raw(raw: &Self::Raw) -> Self {
        let value = &raw.value[..raw.value.len().min(raw.bytes as usize)];
        Self { key: raw.key, value: value.to_vec() }
    }
}

impl Mod<Init> {
    /// Calls the listener when a row of the type `R` is set, changes or is removed, with its key. The row is `None` when it
    /// is removed.
    ///
    /// It is called on every machine, the host's too: there inside [`set_row`](Mod::set_row) and
    /// [`remove_row`](Mod::remove_row), before they return. A player who joins gets a call for each row there is. When the
    /// lobby ends, every row is removed.
    ///
    /// When a row's bytes are not those of an `R`, because the host has another build of the mod, the mod's log says so.
    ///
    /// Needs mod SDK 16.
    pub fn on_row<R: Row>(
        &self,
        listener: impl Fn(&Mod<Game>, R::Key, Option<&R>) + Send + Sync + 'static,
    ) -> Result<(), Error> {
        self.on_game::<Changed>(0, move |hf, changed| {
            let Some(key) = key_of::<R>(changed.key) else { return };
            if changed.value.is_empty() {
                return listener(hf, key, None);
            }
            match decode_row(&changed.value) {
                Some(row) => listener(hf, key, Some(&row)),
                None => hf.log(format_args!(
                    "a row of {} cannot be read: does the host have another build of the mod?",
                    type_name::<R>()
                )),
            }
        })
    }
}

/// # The co-op table
///
/// See [`coop`](crate::coop#the-hosts-table).
impl Mod<Game> {
    /// Sets a row of the mod's table on every machine of the lobby, in place of the one that this key had.
    ///
    /// Only the host can, or a player in solo. HellForge refuses it on a machine that joined, and when the table has
    /// [`ROWS_MAX`] rows. A row can have [`ROW_MAX`] bytes. One that does not change anything is not sent.
    ///
    /// Needs mod SDK 16.
    pub fn set_row<R: Row>(&self, key: R::Key, row: &R) -> Result<(), Error> {
        let mut data = [0; ROW_MAX];
        let bytes = encode(row, &mut data)?;
        self.share_set(raw_key::<R>(key), if bytes.is_empty() { EMPTY } else { bytes })
    }

    /// Removes a row on every machine of the lobby, if there is one: `hf.remove_row::<Champion>(enemy)`. Who can is as for
    /// [`set_row`](Self::set_row).
    ///
    /// Needs mod SDK 16.
    pub fn remove_row<R: Row>(&self, key: R::Key) -> Result<(), Error> {
        self.share_set(raw_key::<R>(key), &[])
    }

    fn share_set(&self, key: u64, value: &[u8]) -> Result<(), Error> {
        let share_set = self.require("share_set", 16, api_fn!(self, share_set))?;
        let start = if value.is_empty() { ptr::null() } else { value.as_ptr().cast() };
        // SAFETY: the loader's function, with this mod, on the game thread. It copies this many bytes of the value.
        let refused = unsafe { share_set(self.raw().as_ptr(), key, start, value.len() as u32) } != 0;
        if refused { Err(Error::refused(self, "share_set")) } else { Ok(()) }
    }

    /// The row with this key on this machine now, if there is one: `hf.row::<Champion>(enemy)`.
    ///
    /// Needs mod SDK 16.
    pub fn row<R: Row>(&self, key: R::Key) -> Result<Option<R>, Error> {
        let share_get = self.require("share_get", 16, api_fn!(self, share_get))?;
        let mut value = [0; ROW_MAX];
        let (raw, start) = (self.raw().as_ptr(), value.as_mut_ptr().cast());
        // SAFETY: the loader's function, with this mod. It writes at most this many bytes to the value.
        let bytes = unsafe { share_get(raw, raw_key::<R>(key), start, ROW_MAX as u32) } as usize;
        Ok(if bytes == 0 { None } else { value.get(..bytes).and_then(decode_row) })
    }

    /// All rows of the type `R` on this machine now, by the numbers of their keys: `hf.rows::<Champion>()`.
    ///
    /// Needs mod SDK 16.
    pub fn rows<R: Row>(&self) -> Result<Vec<(R::Key, R)>, Error> {
        let share_row = self.require("share_row", 16, api_fn!(self, share_row))?;
        let read = |index: usize| {
            let (mut key, mut bytes, mut value) = (0, 0, [0; ROW_MAX]);
            let (raw, start) = (self.raw().as_ptr(), value.as_mut_ptr().cast());
            // SAFETY: the loader's function, with this mod. It writes a key, a size and at most this many bytes.
            let found = unsafe { share_row(raw, index as u32, &mut key, start, ROW_MAX as u32, &mut bytes) };
            (found != 0).then_some((key, value, bytes as usize))
        };
        // The host's changes can arrive in between, on another thread. A row that is removed gets the last one in its place,
        // so from the last to the first none is missed, but one can come twice.
        let count = (0..ROWS_MAX).take_while(|&index| read(index).is_some()).count();
        let mut rows = BTreeMap::new();
        for (raw, value, bytes) in (0..count).rev().filter_map(read) {
            if let Some(key) = key_of::<R>(raw)
                && let Some(row) = value.get(..bytes).and_then(decode_row)
            {
                rows.entry(raw).or_insert((key, row));
            }
        }
        Ok(rows.into_values().collect())
    }
}
