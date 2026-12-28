//! What every player wears, from the game's memory.
//!
//! HellForge's header has the names of the objects (`CustomizationManager`, `PlayerManager` and `LocalUser`), and its loader reads the
//! same records for `get_passives`, for the machine's own player. Of game build 25480438 is known:
//!
//! | Record | Fields |
//! |---|---|
//! | `PlayerManager` | +0x84 how many players (u32), +0xE8 pointers to their entities' descriptors, +0x2C8 their peer ids (u64, 0x38 apart) |
//! | `CustomizationManager` | +0x00 pointers to the kits, +0x08 how many (u32), +0x28 how many passives (u32), +0x30 the place of each passive, by its number (42 of i32), +0x8E8 how many outfits (u32), +0x930 which outfit an entity has, +0x948 pointers to the descriptors of those entities, +0x96C the outfits, 0x44 apart |
//! | descriptor | +0x08 entity (u32) |
//! | map at +0x930 | pointer to its slots, and then capacity, empty key, multiplier (u32 each); a slot is an entity and an index (u32 each) |
//! | outfit | +0x04 helmet, +0x0C armor, +0x38 passive of the helmet, +0x3C passive of the armor (u32 each) |
//! | kit | +0x00 id, +0x1C passive, +0x28 type (u32 each) |
//!
//! Another mod may move the players' records, for more than four of them. Every outfit is therefore checked to be of the entity that it
//! was looked up for.

use std::ffi::{CStr, c_char, c_void};
use std::fmt;

use hellforge::id::{PassiveId, PeerId};
use hellforge::sys::HfMod;
use hellforge::{Game, Mod, api_fn};

/// The game build whose records these are.
pub const BUILD: &str = "25480438";

const MOST_PLAYERS: u32 = 4;
// More than the game has, so a count above these is something else.
const MOST_KITS: u32 = 4096;
const MOST_SLOTS: u32 = 64;
/// The passive numbers that the game has places for, with the unused ones.
const PASSIVES: u32 = 42;

const ARMOR: u32 = 0;
const HELMET: u32 = 1;

/// The game's memory is not as this file says, so nothing can be read from it.
#[derive(Debug, PartialEq, Eq)]
pub struct Layout(pub &'static str);

impl fmt::Display for Layout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

const UNREADABLE: Layout = Layout("the game's memory cannot be read where the armor should be");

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

/// The game's memory. A bad address is an error here, and not a crash.
pub trait Memory {
    /// Where a global object of the game is, or 0 when there is none yet.
    fn object(&self, name: &CStr) -> Result<u64, Layout>;
    fn read(&self, address: u64, into: &mut [u8]) -> Result<(), Layout>;

    fn u32(&self, address: u64) -> Result<u32, Layout> {
        let mut bytes = [0; 4];
        self.read(address, &mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }

    fn u64(&self, address: u64) -> Result<u64, Layout> {
        let mut bytes = [0; 8];
        self.read(address, &mut bytes)?;
        Ok(u64::from_le_bytes(bytes))
    }
}

/// What there is to wear, and what everybody wears. `None` while the game has no list of armor.
pub fn read(memory: &impl Memory) -> Result<Option<(Armory, Vec<Player>)>, Layout> {
    let customization = memory.object(c"CustomizationManager")?;
    let players = memory.object(c"PlayerManager")?;
    let user = memory.object(c"LocalUser")?;
    if customization == 0 || memory.u64(customization)? == 0 || memory.u32(customization + 0x8)? == 0 {
        return Ok(None);
    }
    let armory = read_armory(memory, customization)?;
    if players == 0 || user == 0 {
        return Ok(Some((armory, Vec::new())));
    }

    let count = memory.u32(players + 0x84)?;
    if count > MOST_PLAYERS {
        return Err(Layout("the list of players is not where it should be, or another mod has made room for more"));
    }
    let local = memory.u64(user + 0xB398)?;
    let mut all = Vec::new();
    for i in 0..u64::from(count) {
        let peer = memory.u64(players + 0x2C8 + 0x38 * i)?;
        if peer == 0 {
            continue;
        }
        let descriptor = memory.u64(players + 0xE8 + 8 * i)?;
        let entity = if descriptor == 0 { 0 } else { memory.u32(descriptor + 8)? };
        let outfit = read_outfit(memory, customization, armory.kits, entity)?;
        all.push(Player { peer: PeerId(peer), is_local: peer == local, outfit });
    }
    // Players change places when one leaves.
    all.sort_by_key(|player| (!player.is_local, player.peer.0));
    Ok(Some((armory, all)))
}

fn read_armory(memory: &impl Memory, customization: u64) -> Result<Armory, Layout> {
    let (kits, passives) = (memory.u32(customization + 0x8)?, memory.u32(customization + 0x28)?);
    if kits > MOST_KITS || passives == 0 || passives > PASSIVES {
        return Err(Layout("the list of armor is not where it should be"));
    }
    let mut free = Vec::new();
    for number in 0..PASSIVES {
        // Unused ones have -1, which is above every count.
        if memory.u32(customization + 0x30 + 4 * u64::from(number))? >= passives {
            free.push(number);
        }
    }
    Ok(Armory { kits, passives, free })
}

fn read_outfit(
    memory: &impl Memory,
    customization: u64,
    kits: u32,
    entity: u32,
) -> Result<Result<Outfit, &'static str>, Layout> {
    if entity == 0 {
        return Ok(Err("the game has no entity for this player yet"));
    }
    let Some(index) = find(memory, customization + 0x930, entity)? else {
        return Ok(Err("the game has no outfit for this player yet"));
    };
    if index >= memory.u32(customization + 0x8E8)?.min(MOST_PLAYERS) {
        return Err(Layout("the players' outfits are not where they should be, or another mod has moved them"));
    }
    let descriptor = memory.u64(customization + 0x948 + 8 * u64::from(index))?;
    if descriptor == 0 || memory.u32(descriptor + 8)? != entity {
        return Err(Layout("an outfit is not of the player that it should be of"));
    }

    let outfit = customization + 0x96C + 0x44 * u64::from(index);
    let piece = |kit, passive, kind| -> Result<Piece, Layout> {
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

/// The index that one of the game's hash maps has for an entity.
fn find(memory: &impl Memory, map: u64, entity: u32) -> Result<Option<u32>, Layout> {
    let slots = memory.u64(map)?;
    let (capacity, empty, multiplier) = (memory.u32(map + 8)?, memory.u32(map + 12)?, memory.u32(map + 16)?);
    if slots == 0 || capacity == 0 || capacity > MOST_SLOTS {
        return Err(Layout("the map from players to outfits is not where it should be"));
    }
    let first = entity.wrapping_mul(multiplier);
    for step in 0..capacity {
        let slot = slots + 8 * u64::from(first.wrapping_add(step) % capacity);
        match memory.u32(slot)? {
            key if key == entity => return memory.u32(slot + 4).map(Some),
            key if key == empty => return Ok(None),
            _ => {}
        }
    }
    Ok(None)
}

/// The passive that the game's list has for a kit.
fn own(memory: &impl Memory, customization: u64, kits: u32, id: u32, kind: u32) -> Result<Option<PassiveId>, Layout> {
    let list = memory.u64(customization)?;
    for i in 0..u64::from(kits) {
        let kit = memory.u64(list + 8 * i)?;
        if kit != 0 && memory.u32(kit)? == id && memory.u32(kit + 0x28)? == kind {
            return Ok(Some(PassiveId(memory.u32(kit + 0x1C)?)));
        }
    }
    Ok(None)
}

/// The running game's memory, on its own thread.
pub struct GameMemory<'a> {
    hf: &'a Mod<Game>,
    global: unsafe extern "C" fn(*mut HfMod, *const c_char) -> usize,
    read: unsafe extern "C" fn(usize, *mut c_void, usize) -> i32,
}

impl<'a> GameMemory<'a> {
    pub fn new(hf: &'a Mod<Game>) -> Result<Self, Layout> {
        const OLD: Layout = Layout("this HellForge is too old");
        Ok(Self { hf, global: api_fn!(hf, global).ok_or(OLD)?, read: api_fn!(hf, read).ok_or(OLD)? })
    }
}

impl Memory for GameMemory<'_> {
    fn object(&self, name: &CStr) -> Result<u64, Layout> {
        // SAFETY: HellForge's function, with this mod and a C string. It answers 0 unless the game's code is what it knows.
        match unsafe { (self.global)(self.hf.raw().as_ptr(), name.as_ptr()) } {
            0 => Err(Layout("HellForge does not know where this game has its players and armor")),
            cell => self.u64(cell as u64),
        }
    }

    fn read(&self, address: u64, into: &mut [u8]) -> Result<(), Layout> {
        // SAFETY: HellForge's function, which checks the address, and a buffer of this size.
        match unsafe { (self.read)(address as usize, into.as_mut_ptr().cast(), into.len()) } {
            0 => Ok(()),
            _ => Err(UNREADABLE),
        }
    }
}

#[cfg(test)]
mod tests;
