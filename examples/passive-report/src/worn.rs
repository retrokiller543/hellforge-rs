//! What every player wears, from the game's memory.
//!
//! HellForge's header has the names of the objects (`CustomizationManager` and `PlayerManager`), and its loader reads the
//! same records for `get_passives`, for the machine's own player. Of game build 25480438 is known:
//!
//! | Record | Fields |
//! |---|---|
//! | `PlayerManager` | +0x84 how many players (u32), +0xE8 pointers to their entities' descriptors, +0x2C8 their peer ids (u64, 0x38 apart) |
//! | `CustomizationManager` | +0x00 pointers to the kits, +0x08 how many (u32), +0x28 how many passives (u32), +0x30 the place of each passive, by its number (42 of i32), +0x8E8 how many outfits (u32), +0x930 a map from entities to their outfits, +0x948 pointers to the descriptors of those entities, +0x96C the outfits, 0x44 apart |
//! | descriptor | +0x08 entity (u32) |
//! | outfit | +0x04 helmet, +0x0C armor, +0x38 passive of the helmet, +0x3C passive of the armor (u32 each) |
//! | kit | +0x00 id, +0x1C passive, +0x28 type (u32 each) |
//!
//! Another mod may move the players' records, for more than four of them. Every outfit is therefore checked to be of the entity that it
//! was looked up for.

use std::ffi::CStr;
use std::fmt;

use hellforge::id::{EntityId, PassiveId, PeerId};
use hellforge::{Error, Game, Mod};

const MOST_PLAYERS: u32 = 4;
// More than the game has, so a count above these is something else.
const MOST_KITS: u32 = 4096;
/// The passive numbers that the game has places for, with the unused ones.
const PASSIVES: u32 = 42;

const ARMOR: u32 = 0;
const HELMET: u32 = 1;

/// Why nothing can be read.
#[derive(Debug, PartialEq)]
pub enum Failure {
    /// The game's memory is not as this file says.
    Layout(&'static str),
    Memory(Error),
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout(what) => f.write_str(what),
            Self::Memory(error) => error.fmt(f),
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Memory(error)
    }
}

use Failure::Layout;

/// What the game has to wear.
#[derive(Debug, PartialEq, Eq)]
pub struct Armory {
    pub kits: u32,
    pub passives: u32,
    /// Numbers with a place in the game's table, but no passive.
    pub free: Vec<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Player {
    pub peer: PeerId,
    pub is_local: bool,
    /// Or why it is not known. That is so for a moment when a player joins.
    pub outfit: Result<Outfit, &'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outfit {
    pub armor: Piece,
    pub helmet: Piece,
}

/// An armor or a helmet that somebody wears.
#[derive(Debug, PartialEq, Eq)]
pub struct Piece {
    pub kit: u32,
    /// The passive that this player has from it.
    pub passive: PassiveId,
    /// The passive that it has in the game's list, unless it is not there. Another mod can have changed the player's.
    pub own: Option<PassiveId>,
}

/// What this needs of [`hellforge::memory`], which the tests stand in for.
pub trait Memory {
    /// Where a global object of the game is, or `None` when there is none yet.
    fn global(&self, name: &CStr) -> Result<Option<usize>, Error>;
    fn u32(&self, address: usize) -> Result<u32, Error>;
    fn u64(&self, address: usize) -> Result<u64, Error>;
    /// The address at this address, or `None` for null.
    fn pointer(&self, address: usize) -> Result<Option<usize>, Error>;
    /// The index that one of the game's maps has for an entity.
    fn index_of(&self, map: usize, entity: EntityId) -> Result<Option<usize>, Error>;
    /// Who plays on this machine.
    fn local_player(&self) -> Result<Option<PeerId>, Error>;
}

/// What there is to wear, and what everybody wears. `None` while the game has no list of armor.
pub fn read(memory: &impl Memory) -> Result<Option<(Armory, Vec<Player>)>, Failure> {
    let Some(customization) = memory.global(c"CustomizationManager")? else { return Ok(None) };
    if memory.pointer(customization)?.is_none() || memory.u32(customization + 0x8)? == 0 {
        return Ok(None);
    }
    let armory = read_armory(memory, customization)?;
    let Some(players) = memory.global(c"PlayerManager")? else { return Ok(Some((armory, Vec::new()))) };

    let count = memory.u32(players + 0x84)?;
    if count > MOST_PLAYERS {
        return Err(Layout("the list of players is not where it should be, or another mod has made room for more"));
    }
    let local = memory.local_player()?;
    let mut all = Vec::new();
    for i in 0..count as usize {
        let peer = PeerId(memory.u64(players + 0x2C8 + 0x38 * i)?);
        if peer.0 == 0 {
            continue;
        }
        let entity = match memory.pointer(players + 0xE8 + 8 * i)? {
            Some(descriptor) => Some(EntityId(memory.u32(descriptor + 8)?)).filter(|entity| entity.0 != 0),
            None => None,
        };
        let outfit = match entity {
            Some(entity) => read_outfit(memory, customization, armory.kits, entity)?,
            None => Err("the game has no entity for this player yet"),
        };
        all.push(Player { peer, is_local: Some(peer) == local, outfit });
    }
    // Players change places when one leaves.
    all.sort_by_key(|player| (!player.is_local, player.peer.0));
    Ok(Some((armory, all)))
}

fn read_armory(memory: &impl Memory, customization: usize) -> Result<Armory, Failure> {
    let (kits, passives) = (memory.u32(customization + 0x8)?, memory.u32(customization + 0x28)?);
    if kits > MOST_KITS || passives == 0 || passives > PASSIVES {
        return Err(Layout("the list of armor is not where it should be"));
    }
    let mut free = Vec::new();
    for number in 0..PASSIVES {
        // Unused ones have -1, which is above every count.
        if memory.u32(customization + 0x30 + 4 * number as usize)? >= passives {
            free.push(number);
        }
    }
    Ok(Armory { kits, passives, free })
}

fn read_outfit(
    memory: &impl Memory,
    customization: usize,
    kits: u32,
    entity: EntityId,
) -> Result<Result<Outfit, &'static str>, Failure> {
    let Some(index) = memory.index_of(customization + 0x930, entity)? else {
        return Ok(Err("the game has no outfit for this player yet"));
    };
    if index >= memory.u32(customization + 0x8E8)?.min(MOST_PLAYERS) as usize {
        return Err(Layout("the players' outfits are not where they should be, or another mod has moved them"));
    }
    let owner = match memory.pointer(customization + 0x948 + 8 * index)? {
        Some(descriptor) => memory.u32(descriptor + 8)?,
        None => 0,
    };
    if owner != entity.0 {
        return Err(Layout("an outfit is not of the player that it should be of"));
    }

    let outfit = customization + 0x96C + 0x44 * index;
    let piece = |kit, passive, kind| -> Result<Piece, Failure> {
        let kit = memory.u32(outfit + kit)?;
        Ok(Piece {
            kit,
            passive: PassiveId(memory.u32(outfit + passive)?),
            own: own(memory, customization, kits, kit, kind)?,
        })
    };
    let (armor, helmet) = (piece(0xC, 0x3C, ARMOR)?, piece(0x4, 0x38, HELMET)?);
    if armor.kit == 0 {
        return Ok(Err("the game has not dressed this player yet"));
    }
    Ok(Ok(Outfit { armor, helmet }))
}

/// The passive that the game's list has for a kit.
fn own(
    memory: &impl Memory,
    customization: usize,
    kits: u32,
    id: u32,
    kind: u32,
) -> Result<Option<PassiveId>, Failure> {
    let Some(list) = memory.pointer(customization)? else { return Ok(None) };
    for i in 0..kits as usize {
        let Some(kit) = memory.pointer(list + 8 * i)? else { continue };
        if memory.u32(kit)? == id && memory.u32(kit + 0x28)? == kind {
            return Ok(Some(PassiveId(memory.u32(kit + 0x1C)?)));
        }
    }
    Ok(None)
}

/// The running game's memory.
pub struct GameMemory<'a> {
    hf: &'a Mod<Game>,
    memory: hellforge::memory::Memory<'a>,
}

impl<'a> GameMemory<'a> {
    pub fn new(hf: &'a Mod<Game>) -> Result<Self, Failure> {
        Ok(Self { hf, memory: hf.memory()? })
    }
}

impl Memory for GameMemory<'_> {
    fn global(&self, name: &CStr) -> Result<Option<usize>, Error> {
        self.memory.global(name)
    }

    fn u32(&self, address: usize) -> Result<u32, Error> {
        self.memory.read(address)
    }

    fn u64(&self, address: usize) -> Result<u64, Error> {
        self.memory.read(address)
    }

    fn pointer(&self, address: usize) -> Result<Option<usize>, Error> {
        self.memory.pointer(address)
    }

    fn index_of(&self, map: usize, entity: EntityId) -> Result<Option<usize>, Error> {
        self.memory.index_of(map, entity)
    }

    fn local_player(&self) -> Result<Option<PeerId>, Error> {
        self.hf.local_player()
    }
}

#[cfg(test)]
mod tests;
