use super::*;
use std::collections::HashMap;

const PLAYERS: u64 = 0x1_0000;
const CUSTOMIZATION: u64 = 0x2_0000;
const USER: u64 = 0x3_0000;
const LIST: u64 = 0x5_0000;
const SLOTS: u64 = 0x6_0000;
const KITS: u64 = 0x7_0000;
const DESCRIPTORS: u64 = 0x8_0000;

const LOCAL: u64 = 0x1100_0010_0000_0002;
const ALLY: u64 = 0x1100_0010_0000_0001;

/// The words that a game has. All others cannot be read.
struct Fake(HashMap<u64, u8>);

impl Memory for Fake {
    fn object(&self, name: &CStr) -> Result<u64, Layout> {
        match name.to_bytes() {
            b"PlayerManager" => Ok(PLAYERS),
            b"CustomizationManager" => Ok(CUSTOMIZATION),
            b"LocalUser" => Ok(USER),
            _ => Err(UNREADABLE),
        }
    }

    fn read(&self, address: u64, into: &mut [u8]) -> Result<(), Layout> {
        for (address, byte) in (address..).zip(into) {
            *byte = *self.0.get(&address).ok_or(UNREADABLE)?;
        }
        Ok(())
    }
}

impl Fake {
    /// Two players. The ally is first, and both have the same first slot in the map, so the second is one further.
    fn new() -> Self {
        let mut game = Self(HashMap::new());
        game.put_u64(CUSTOMIZATION, LIST);
        game.put(CUSTOMIZATION + 0x8, 3);
        game.put(CUSTOMIZATION + 0x28, 3);
        for number in 0..42 {
            game.put(CUSTOMIZATION + 0x30 + 4 * number, if number < 3 { number as u32 } else { u32::MAX });
        }
        for (i, (id, passive, kind)) in [(0xA1, 1, ARMOR), (0xA2, 2, ARMOR), (0xB1, 0, HELMET)].into_iter().enumerate()
        {
            let kit = KITS + 0x40 * i as u64;
            game.put_u64(LIST + 8 * i as u64, kit);
            game.put(kit, id);
            game.put(kit + 0x1C, passive);
            game.put(kit + 0x28, kind);
        }

        game.put_u64(USER + 0xB398, LOCAL);
        game.put(PLAYERS + 0x84, 2);
        game.put(CUSTOMIZATION + 0x8E8, 2);
        game.put_u64(CUSTOMIZATION + 0x930, SLOTS);
        for (at, value) in [(8, 8), (12, u32::MAX), (16, 3)] {
            game.put(CUSTOMIZATION + 0x930 + at, value);
        }
        for slot in 0..8 {
            game.put(SLOTS + 8 * slot, u32::MAX);
        }
        for (i, (peer, entity, index, slot, armor)) in
            [(ALLY, 9, 1, 3, 0xA2), (LOCAL, 17, 0, 4, 0xA1)].into_iter().enumerate()
        {
            let (i, descriptor) = (i as u64, DESCRIPTORS + 0x20 * i as u64);
            game.put_u64(PLAYERS + 0x2C8 + 0x38 * i, peer);
            game.put_u64(PLAYERS + 0xE8 + 8 * i, descriptor);
            game.put(descriptor + 8, entity);
            game.put(SLOTS + 8 * slot, entity);
            game.put(SLOTS + 8 * slot + 4, index as u32);
            game.put_u64(CUSTOMIZATION + 0x948 + 8 * index, descriptor);
            let outfit = CUSTOMIZATION + 0x96C + 0x44 * index;
            game.put(outfit + 0x4, 0xB1);
            game.put(outfit + 0xC, armor);
            game.put(outfit + 0x38, 0);
            game.put(outfit + 0x3C, armor - 0xA0);
        }
        game
    }

    fn put(&mut self, address: u64, value: u32) {
        self.0.extend((address..).zip(value.to_le_bytes()));
    }

    fn put_u64(&mut self, address: u64, value: u64) {
        self.0.extend((address..).zip(value.to_le_bytes()));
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
    game.put_u64(CUSTOMIZATION + 0x948, DESCRIPTORS);
    assert_eq!(read(&game), Err(Layout("an outfit is not of the player that it should be of")));

    let mut game = Fake::new();
    game.put(PLAYERS + 0x84, 7);
    assert!(read(&game).is_err());
}
