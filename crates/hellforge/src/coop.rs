//! What the copies of a mod on the machines of a co-op lobby tell each other.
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
//! **Entities.** Each machine has its own [`EntityId`](crate::id::EntityId) for an entity, so a message with one in it does
//! not compile. Send its [`NetworkId`](crate::id::NetworkId).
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

use hellforge_sys as sys;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::content::resource::hash;
use crate::event::GameEvent;
use crate::id::PeerId;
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
        /// How many it can have: [`MESSAGE_MAX`] for a message.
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
