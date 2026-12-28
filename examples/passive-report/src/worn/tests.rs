use super::*;
use std::collections::HashMap;

const PLAYERS: usize = 0x1_0000;
const CUSTOMIZATION: usize = 0x2_0000;
const LIST: usize = 0x5_0000;
const KITS: usize = 0x7_0000;
const DESCRIPTORS: usize = 0x8_0000;

const LOCAL: u64 = 0x1100_0010_0000_0002;
const ALLY: u64 = 0x1100_0010_0000_0001;

/// The bytes that a game has, and what its map from entities to outfits says. All other bytes cannot be read.
struct Fake {
    bytes: HashMap<usize, u8>,
    outfits: HashMap<EntityId, usize>,
}

impl Fake {
    fn read<const N: usize>(&self, address: usize) -> Result<[u8; N], Error> {
        let mut bytes = [0; N];
        for (at, byte) in (address..).zip(&mut bytes) {
            *byte = *self.bytes.get(&at).ok_or(Error::Unreadable { address })?;
        }
        Ok(bytes)
    }
}

impl Memory for Fake {
    fn global(&self, name: &CStr) -> Result<Option<usize>, Error> {
        match name.to_bytes() {
            b"PlayerManager" => Ok(Some(PLAYERS)),
            b"CustomizationManager" => Ok(Some(CUSTOMIZATION)),
            _ => Err(Error::Unmapped { name: name.to_string_lossy().into_owned() }),
        }
    }

    fn u32(&self, address: usize) -> Result<u32, Error> {
        self.read(address).map(u32::from_le_bytes)
    }

    fn u64(&self, address: usize) -> Result<u64, Error> {
        self.read(address).map(u64::from_le_bytes)
    }

    fn pointer(&self, address: usize) -> Result<Option<usize>, Error> {
        self.u64(address).map(|pointer| (pointer != 0).then_some(pointer as usize))
    }

    fn index_of(&self, map: usize, entity: EntityId) -> Result<Option<usize>, Error> {
        assert_eq!(map, CUSTOMIZATION + 0x930);
        Ok(self.outfits.get(&entity).copied())
    }

    fn local_player(&self) -> Result<Option<PeerId>, Error> {
        Ok(Some(PeerId(LOCAL)))
    }
}

impl Fake {
    /// Two players, whose outfits are in another order than they are.
    fn new() -> Self {
        let mut game = Self { bytes: HashMap::new(), outfits: HashMap::new() };
        game.put_u64(CUSTOMIZATION, LIST as u64);
        game.put(CUSTOMIZATION + 0x8, 3);
        game.put(CUSTOMIZATION + 0x28, 3);
        for number in 0..42 {
            game.put(CUSTOMIZATION + 0x30 + 4 * number, if number < 3 { number as u32 } else { u32::MAX });
        }
        for (i, (id, passive, kind)) in [(0xA1, 1, ARMOR), (0xA2, 2, ARMOR), (0xB1, 0, HELMET)].into_iter().enumerate()
        {
            let kit = KITS + 0x40 * i;
            game.put_u64(LIST + 8 * i, kit as u64);
            game.put(kit, id);
            game.put(kit + 0x1C, passive);
            game.put(kit + 0x28, kind);
        }

        game.put(PLAYERS + 0x84, 2);
        game.put(CUSTOMIZATION + 0x8E8, 2);
        for (i, (peer, entity, index, armor)) in [(ALLY, 9, 1, 0xA2), (LOCAL, 17, 0, 0xA1)].into_iter().enumerate() {
            let descriptor = DESCRIPTORS + 0x20 * i;
            game.put_u64(PLAYERS + 0x2C8 + 0x38 * i, peer);
            game.put_u64(PLAYERS + 0xE8 + 8 * i, descriptor as u64);
            game.put(descriptor + 8, entity);
            game.outfits.insert(EntityId(entity), index);
            game.put_u64(CUSTOMIZATION + 0x948 + 8 * index, descriptor as u64);
            let outfit = CUSTOMIZATION + 0x96C + 0x44 * index;
            game.put(outfit + 0x4, 0xB1);
            game.put(outfit + 0xC, armor);
            game.put(outfit + 0x38, 0);
            game.put(outfit + 0x3C, armor - 0xA0);
        }
        game
    }

    fn put(&mut self, address: usize, value: u32) {
        self.bytes.extend((address..).zip(value.to_le_bytes()));
    }

    fn put_u64(&mut self, address: usize, value: u64) {
        self.bytes.extend((address..).zip(value.to_le_bytes()));
    }

    fn players(&self) -> Vec<Player> {
        read(self).unwrap().unwrap().1
    }
}

fn outfit(armor: u32, passive: u32) -> Outfit {
    let piece = |kit, passive| Piece { kit, passive: PassiveId(passive), own: Some(PassiveId(passive)) };
    Outfit { armor: piece(armor, passive), helmet: piece(0xB1, 0) }
}

#[test]
fn every_player_has_their_own_outfit() {
    let game = Fake::new();
    assert_eq!(
        game.players(),
        [
            Player { peer: PeerId(LOCAL), is_local: true, outfit: Ok(outfit(0xA1, 1)) },
            Player { peer: PeerId(ALLY), is_local: false, outfit: Ok(outfit(0xA2, 2)) },
        ]
    );
}

#[test]
fn the_armory_says_which_numbers_are_free() {
    let (armory, _) = read(&Fake::new()).unwrap().unwrap();
    assert_eq!(armory, Armory { kits: 3, passives: 3, free: (3..42).collect() });
}

#[test]
fn a_passive_that_is_not_the_armors_own_shows() {
    let mut game = Fake::new();
    game.put(CUSTOMIZATION + 0x96C + 0x3C, 2);
    let players = game.players();
    let armor = &players[0].outfit.as_ref().unwrap().armor;
    assert_eq!((armor.passive, armor.own), (PassiveId(2), Some(PassiveId(1))));
}

#[test]
fn a_player_without_an_outfit_yet_does_not_hide_the_others() {
    let mut game = Fake::new();
    game.put(DESCRIPTORS + 8, 10);
    let players = game.players();
    assert!(players[0].outfit.is_ok());
    assert!(players[1].outfit.is_err());
}

#[test]
fn there_is_nothing_to_read_before_the_game_has_its_armor() {
    let mut game = Fake::new();
    game.put_u64(CUSTOMIZATION, 0);
    assert_eq!(read(&game), Ok(None));
}

#[test]
fn records_that_another_mod_moved_are_refused() {
    let mut game = Fake::new();
    game.put_u64(CUSTOMIZATION + 0x948, DESCRIPTORS as u64);
    assert_eq!(read(&game), Err(Layout("an outfit is not of the player that it should be of")));

    let mut game = Fake::new();
    game.put(PLAYERS + 0x84, 7);
    assert!(read(&game).is_err());
}
