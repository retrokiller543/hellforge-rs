//! The players of the session, and which Helldiver is whose.
//!
//! ```
//! use hellforge::{Error, Game, Mod, entity::Life};
//!
//! /// How many Helldivers are on their feet.
//! fn standing(hf: &Mod<Game>) -> Result<usize, Error> {
//!     let mut standing = 0;
//!     for player in hf.players()? {
//!         let Some(helldiver) = player.helldiver else { continue };
//!         let health = hf.entity(helldiver).health()?;
//!         standing += usize::from(health.is_some_and(|health| health.life == Life::Alive));
//!     }
//!     Ok(standing)
//! }
//! ```
//!
//! HellForge has no call for these, so they are read from the game's [memory](crate::memory), and only on the build of the game that this
//! crate knows. On another they give an [error](Error::GameBuild).

use std::ffi::CStr;
use std::mem::offset_of;

use hellforge_sys as sys;

use crate::helldiver::Helldiver;
use crate::id::{EntityId, NetworkId, PeerId};
use crate::memory::{Memory, Plain};
use crate::module::api_fn;
use crate::{Error, Game, Mod};

/// A player of the session, from [`Mod::players`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Player {
    /// Who it is.
    pub peer: PeerId,
    /// Whether it is the player of this machine.
    pub is_local: bool,
    /// Their Helldiver, unless they have none, as while they wait to be reinforced.
    pub helldiver: Option<EntityId>,
    /// Their Helldiver's id in the co-op session.
    pub network: Option<NetworkId>,
}

/// An instruction of the game's that has a number of its list of players in it.
///
/// A mod that makes room for more players moves the list, and writes the new places into these. HellForge's
/// docs/modding/hooks.md, "Fields a mod moved", says to look here for them.
struct Instruction {
    /// Where it is in `game.dll`.
    place: usize,
    /// Its bytes up to the number.
    code: &'static CStr,
    /// How many those are.
    length: usize,
}

const COUNT: Instruction = Instruction { place: 0x62_C721, code: c"41 8B C0 44 8B 91", length: 6 };
const PEERS: Instruction = Instruction { place: 0x62_C72B, code: c"45 85 D2 74 17 4C 8D 89", length: 8 };
const NETWORK_IDS: Instruction =
    Instruction { place: 0xAC_C665, code: c"48 C1 E0 05 4D 03 E6 42 8B 94 30", length: 11 };
const CAPACITY: Instruction = Instruction { place: 0x54_086A, code: c"41 8D 40 01 83 F8", length: 6 };

/// From one player's peer id to the next, and from one network id to the next.
const PEER_STEP: usize = 0x38;
const NETWORK_ID_STEP: usize = 0x20;
/// More than HellForge itself has room for.
const MOST_PLAYERS: u8 = 16;
/// No object of the game is as large.
const LARGEST: u32 = 0x400_0000;

impl Instruction {
    /// Its number, if it is the instruction that this crate knows.
    fn number<T: Plain>(&self, memory: &Memory, hf: &Mod<Game>) -> Result<T, Error> {
        let module_base = hf.require("module_base", 1, api_fn!(hf, module_base))?;
        let code_matches = hf.require("code_matches", 13, api_fn!(hf, code_matches))?;
        // SAFETY: the loader's function, with a name that ends in a NUL. It leaves out the size for the null.
        let game = unsafe { module_base(c"game.dll".as_ptr(), std::ptr::null_mut()) };
        // SAFETY: the loader's function, with a pattern that ends in a NUL. It checks the address.
        if game == 0 || unsafe { code_matches(game + self.place, self.code.as_ptr()) } == 0 {
            return Err(moved());
        }
        memory.read(game + self.place + self.length)
    }

    /// Its number, as a distance from the start of an object to where it has a `T`.
    fn offset<T>(&self, memory: &Memory, hf: &Mod<Game>) -> Result<usize, Error> {
        let offset: u32 = self.number(memory, hf)?;
        if offset < LARGEST && (offset as usize).is_multiple_of(align_of::<T>()) {
            Ok(offset as usize)
        } else {
            Err(moved())
        }
    }
}

fn moved() -> Error {
    Error::Unmapped { name: "list of players".to_owned() }
}

/// # Players
impl Mod<Game> {
    /// The players of the session, with this machine's too. There are none before the game has a session.
    ///
    /// Their order can change when one leaves, so tell them apart by [`peer`](Player::peer). Needs mod SDK 16.
    #[crate::since(16)]
    pub fn players(&self) -> Result<Vec<Player>, Error> {
        let memory = self.memory()?;
        let Some(manager) = memory.global(c"PlayerManager")? else { return Ok(Vec::new()) };
        let capacity: u8 = CAPACITY.number(&memory, self)?;
        let count: u32 = memory.read(manager + COUNT.offset::<u32>(&memory, self)?)?;
        if capacity > MOST_PLAYERS || count > capacity.into() {
            return Err(moved());
        }
        let peers = manager + PEERS.offset::<u64>(&memory, self)?;
        let network_ids = manager + NETWORK_IDS.offset::<u32>(&memory, self)?;
        let local = self.local_player()?;
        let mut players = Vec::new();
        for slot in 0..count as usize {
            let Some(peer) = PeerId::new(memory.read(peers + slot * PEER_STEP)?) else { continue };
            let network = NetworkId::new(memory.read(network_ids + slot * NETWORK_ID_STEP)?);
            let helldiver = match network {
                Some(network) => self.entity_of_network(network)?,
                None => None,
            };
            players.push(Player { peer, is_local: Some(peer) == local, helldiver, network });
        }
        Ok(players)
    }

    /// Who plays on this machine. `None` before the game knows.
    ///
    /// Needs mod SDK 16.
    #[crate::since(16)]
    pub fn local_player(&self) -> Result<Option<PeerId>, Error> {
        let memory = self.memory()?;
        let Some(user) = memory.global(c"LocalUser")? else { return Ok(None) };
        memory.read(user + offset_of!(sys::HfLocalUser, peer)).map(PeerId::new)
    }
}

impl Helldiver<'_> {
    /// Which entity it is, or `None` while the player has none.
    ///
    /// Needs mod SDK 16. It is read from the game's memory, as all [players](crate::player) are.
    ///
    /// ```
    /// # use hellforge::{Error, Game, Mod};
    /// # fn example(hf: &Mod<Game>) -> Result<(), Error> {
    /// if let Some(helldiver) = hf.helldiver().entity()? {
    ///     let position = hf.entity(helldiver).position()?;
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[crate::since(16)]
    pub fn entity(self) -> Result<Option<EntityId>, Error> {
        let players = self.hf().players()?;
        Ok(players.into_iter().find(|player| player.is_local).and_then(|player| player.helldiver))
    }
}
