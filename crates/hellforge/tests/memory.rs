//! What a mod reads from the game's memory, against a stand-in for the loader's table with a made-up game.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{MaybeUninit, offset_of};

use hellforge::entity::{HealthState, Life};
use hellforge::id::{EntityId, NetworkId, PeerId, ResourceId};
use hellforge::sys::{self, HfApi, HfMod};
use hellforge::{__private::run, Error, Game, Mod, Result, game_fn};

const LOCAL: PeerId = PeerId(0xA11);
const OTHER: PeerId = PeerId(0xB22);
const HELLDIVER: EntityId = EntityId(0x40_0007);
const BACKPACK: EntityId = EntityId(31);
const DEAD: EntityId = EntityId(12);
const GONE: EntityId = EntityId(99);
const NO_NETWORK: u32 = 0x7FFF;

thread_local! {
    static GAME: RefCell<Fake> = RefCell::default();
    static UPDATES: RefCell<Vec<(sys::HfTickCallback, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static BUILD: Cell<&'static CStr> = const { Cell::new(c"25480438") };
}

/// The made-up game's memory: blocks that are there, and all else is not.
#[derive(Default)]
struct Fake {
    blocks: Vec<Box<[u64]>>,
    /// The cells of the globals.
    globals: HashMap<&'static CStr, usize>,
    /// Each entity's descriptor.
    descriptors: HashMap<u32, usize>,
    /// Each unit's place.
    positions: HashMap<u32, Box<[f32; 3]>>,
    networks: HashMap<u32, u32>,
    dll: usize,
}

impl Fake {
    fn block(&mut self, size: usize) -> usize {
        self.blocks.push(vec![0; size.div_ceil(8)].into());
        self.blocks.last().unwrap().as_ptr().expose_provenance()
    }

    fn has(&self, address: usize, size: usize) -> bool {
        self.blocks.iter().any(|block| {
            let start = block.as_ptr().addr();
            address >= start && address + size <= start + size_of_val(&**block)
        }) || self.positions.values().any(|at| at.as_ptr().addr() == address && size <= 12)
    }

    fn put(&mut self, address: usize, bytes: &[u8]) {
        assert!(self.has(address, bytes.len()));
        // SAFETY: it is in a block, whose provenance is exposed.
        unsafe {
            std::ptr::with_exposed_provenance_mut::<u8>(address).copy_from(bytes.as_ptr(), bytes.len());
        }
    }

    fn put_u32(&mut self, address: usize, value: u32) {
        self.put(address, &value.to_ne_bytes());
    }

    fn put_u64(&mut self, address: usize, value: u64) {
        self.put(address, &value.to_ne_bytes());
    }

    fn global(&mut self, name: &'static CStr, size: usize) -> usize {
        let (cell, object) = (self.block(8), self.block(size));
        self.put_u64(cell, object as u64);
        self.globals.insert(name, cell);
        object
    }

    /// A map of these to their indexes, in `capacity` places.
    fn map(&mut self, header: usize, capacity: u32, entries: &[(EntityId, u32)]) {
        const MULTIPLIER: u32 = 0x9E37_79B1;
        let places = self.block(capacity as usize * 8);
        let mut taken = vec![false; capacity as usize];
        for &(entity, index) in entries {
            let mut place = entity.0.wrapping_mul(MULTIPLIER) % capacity;
            while taken[place as usize] {
                place = (place + 1) % capacity;
            }
            taken[place as usize] = true;
            self.put_u32(places + place as usize * 8, entity.0);
            self.put_u32(places + place as usize * 8 + 4, index);
        }
        self.put_u64(header, places as u64);
        self.put_u32(header + 8, capacity);
        self.put_u32(header + 16, MULTIPLIER);
    }

    fn entity(&mut self, entity: EntityId, kind: u64, unit: u32) -> usize {
        let descriptor = self.block(24);
        self.put_u64(descriptor, kind);
        self.put_u32(descriptor + 8, entity.0);
        self.put_u32(descriptor + 12, unit);
        self.descriptors.insert(entity.0, descriptor);
        descriptor
    }

    /// An instruction with the bytes of this pattern and then a number.
    fn instruction(&mut self, place: usize, code: &str, number: &[u8]) {
        let code: Vec<u8> = code.split(' ').map(|byte| u8::from_str_radix(byte, 16).unwrap()).collect();
        self.put(self.dll + place, &code);
        self.put(self.dll + place + code.len(), number);
    }

    /// Two players in a mission, the second without a Helldiver. The list of players is this much further than the game's.
    fn mission(moved: usize) -> Self {
        let mut fake = Self::default();
        fake.dll = fake.block(0xAC_C680);
        let at = |offset: usize| (moved + offset) as u32;
        fake.instruction(0x62_C721, "41 8B C0 44 8B 91", &at(0x84).to_le_bytes());
        fake.instruction(0x62_C72B, "45 85 D2 74 17 4C 8D 89", &at(0x2C8).to_le_bytes());
        fake.instruction(0xAC_C665, "48 C1 E0 05 4D 03 E6 42 8B 94 30", &at(0x3A8).to_le_bytes());
        fake.instruction(0x54_086A, "41 8D 40 01 83 F8", &[4]);

        let players = fake.global(c"PlayerManager", 0x500 + moved) + moved;
        fake.put_u32(players + 0x84, 2);
        for (slot, (peer, network)) in [(OTHER, NO_NETWORK), (LOCAL, 5)].into_iter().enumerate() {
            fake.put_u64(players + 0x2C8 + slot * 0x38, peer.0);
            fake.put_u32(players + 0x3A8 + slot * 0x20, network);
        }
        fake.networks.insert(5, HELLDIVER.0);
        let user = fake.global(c"LocalUser", size_of::<sys::HfLocalUser>());
        fake.put_u64(user + 0xB398, LOCAL.0);

        let descriptors = [fake.entity(HELLDIVER, 0x1111_2222_3333_4444, 70), fake.entity(DEAD, 6, 0)];
        fake.entity(BACKPACK, 0xBAC, 71);
        fake.positions.insert(70, Box::new([1.0, -2.0, 3.5]));
        fake.positions.insert(71, Box::new([f32::NAN, 0.0, 0.0]));

        let health = fake.global(c"HealthManager", size_of::<sys::HfHealthManager>());
        // The second has an index that is not in use any more, and the third is of another entity by now.
        fake.map(health + 0x1030, 8, &[(HELLDIVER, 1), (BACKPACK, 2), (GONE, 0), (DEAD, 0)]);
        fake.put_u32(health + 0x1020, 2);
        let [list, records, most] = [16, 2 * 0x1B8, 2 * 0x1C].map(|size| fake.block(size));
        for (at, block) in [(0x1048, list), (0x1058, records), (0x1060, most)] {
            fake.put_u64(health + at, block as u64);
        }
        fake.put_u64(list, descriptors[1] as u64);
        fake.put_u64(list + 8, descriptors[0] as u64);
        fake.put_u32(records + 0x14, -3_i32 as u32);
        fake.put_u32(records + 0x19C, 2);
        fake.put_u32(records + 0x1B8 + 0x14, 90);
        fake.put_u32(most + 0x14, 50);
        fake.put_u32(most + 0x1C + 0x14, 125);

        let inventory = fake.global(c"InventoryManager", size_of::<sys::HfInventoryManager>());
        fake.map(inventory + 0x28, 4, &[(HELLDIVER, 1), (DEAD, 0), (BACKPACK, 2)]);
        let records = fake.block(3 * 0x30);
        fake.put_u64(inventory + 0x50, records as u64);
        for (index, backpack) in [GONE.0, BACKPACK.0, u32::MAX].into_iter().enumerate() {
            fake.put_u32(records + index * 0x30 + 0x0C, backpack);
        }
        fake
    }
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    panic!("nothing should be logged: {line:?}");
}
unsafe extern "C" fn text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    BUILD.get().as_ptr()
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, callback: sys::HfTickCallback, user: *mut c_void) -> c_int {
    UPDATES.with_borrow_mut(|updates| updates.push((callback, user)));
    1
}
unsafe extern "C" fn read(address: usize, into: *mut c_void, size: usize) -> c_int {
    if !GAME.with_borrow(|game| game.has(address, size)) {
        return 1;
    }
    // SAFETY: it is in a block, and the crate passes room for as much.
    unsafe { into.cast::<u8>().copy_from(std::ptr::with_exposed_provenance(address), size) }
    0
}
unsafe extern "C" fn write(address: usize, from: *const c_void, size: usize) -> c_int {
    GAME.with_borrow_mut(|game| {
        if !game.has(address, size) {
            return 1;
        }
        // SAFETY: the crate passes as much.
        game.put(address, unsafe { std::slice::from_raw_parts(from.cast(), size) });
        0
    })
}
unsafe extern "C" fn module_base(module: *const c_char, size: *mut usize) -> usize {
    assert!(size.is_null());
    // SAFETY: the crate passes a C string.
    assert_eq!(unsafe { CStr::from_ptr(module) }, c"game.dll");
    GAME.with_borrow(|game| game.dll)
}
unsafe extern "C" fn code_matches(address: usize, pattern: *const c_char) -> c_int {
    // SAFETY: the crate passes a C string.
    let pattern = unsafe { CStr::from_ptr(pattern) }.to_str().unwrap();
    let all = pattern.split(' ').enumerate().all(|(i, byte)| {
        let mut code = 0u8;
        // SAFETY: it has room for one byte.
        let failed = unsafe { read(address + i, (&raw mut code).cast(), 1) };
        failed == 0 && u8::from_str_radix(byte, 16) == Ok(code)
    });
    all.into()
}
unsafe extern "C" fn global(_: *mut HfMod, name: *const c_char) -> usize {
    // SAFETY: the crate passes a C string.
    let name = unsafe { CStr::from_ptr(name) };
    GAME.with_borrow(|game| game.globals.get(name).copied().unwrap_or(0))
}
unsafe extern "C" fn entity_descriptor(entity: u32) -> *mut u8 {
    let descriptor = GAME.with_borrow(|game| game.descriptors.get(&entity).copied());
    descriptor.map_or(std::ptr::null_mut(), std::ptr::with_exposed_provenance_mut)
}
unsafe extern "C" fn unit_from_handle(unit: u32) -> *mut c_void {
    GAME.with_borrow(|game| game.positions.get(&unit).map_or(std::ptr::null_mut(), |at| at.as_ptr().cast_mut().cast()))
}
unsafe extern "C" fn node_position(unit: u32, node: i32) -> *const f32 {
    assert_eq!(node, 0);
    GAME.with_borrow(|game| {
        let position = game.positions[&unit].as_ptr();
        position.expose_provenance();
        position
    })
}
unsafe extern "C" fn function(_: *mut HfMod, name: *const c_char) -> usize {
    // SAFETY: the crate passes a C string.
    match unsafe { CStr::from_ptr(name) }.to_str().unwrap() {
        "EntityDescriptor" => entity_descriptor as *const () as usize,
        "UnitFromHandle" => unit_from_handle as *const () as usize,
        "UnitNodeWorldPosition" => node_position as *const () as usize,
        _ => 0,
    }
}
unsafe extern "C" fn entity_of_network(_: *mut HfMod, network: u32) -> u32 {
    GAME.with_borrow(|game| game.networks.get(&network).copied().unwrap_or(u32::MAX))
}

/// Runs this in an update of the made-up game, with a HellForge of this version.
fn in_game_with(version: u32, game: Fake, code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    GAME.set(game);
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    let result = unsafe {
        (*table).version = version;
        (*table).size = size_of::<HfApi>() as u32;
        (*table).log = Some(log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(text);
        (*table).mod_folder = Some(text);
        (*table).on_game_thread = Some(on_game_thread);
        (*table).read = Some(read);
        (*table).write = Some(write);
        (*table).module_base = Some(module_base);
        (*table).code_matches = Some(code_matches);
        (*table).global = Some(global);
        (*table).function = Some(function);
        (*table).entity_of_network = Some(entity_of_network);
        run(table, module, |hf| -> Result { Ok(hf.on_update(move |game, _| code(game))?) })
    };
    assert_eq!(result, 0);
    let updates = UPDATES.take();
    assert_eq!(updates.len(), 1);
    for (callback, user) in updates {
        // SAFETY: the crate's callback with its own `user`.
        unsafe { callback.unwrap()(std::ptr::null_mut(), 0.1, user) }
    }
}

fn in_game(game: Fake, code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    in_game_with(sys::HF_MOD_SDK_VERSION, game, code);
}

fn unmapped(name: &str) -> Error {
    Error::Unmapped { name: name.to_owned() }
}

#[test]
fn memory_is_read_and_written_where_it_is() {
    let mut fake = Fake::default();
    let clock = fake.global(c"Clock", size_of::<sys::HfClock>());
    fake.put_u64(clock + 0x18, 1_500_000);
    let cell = fake.block(8);
    fake.globals.insert(c"Game", cell);
    in_game(fake, move |hf| {
        let memory = hf.memory().unwrap();
        let clock = memory.global(c"Clock").unwrap().unwrap();
        let now = clock + offset_of!(sys::HfClock, now);
        assert_eq!(memory.read::<u64>(now), Ok(1_500_000));
        assert_eq!(memory.read::<[u16; 2]>(now), Ok([58_208, 22]));
        // SAFETY: the test's own memory, on its own thread.
        assert_eq!(unsafe { memory.write(now, 7_u64) }, Ok(()));
        assert_eq!(memory.pointer(now), Ok(Some(7)));
        let mut halves = [0_u32; 2];
        assert_eq!(memory.read_into(now, &mut halves), Ok(()));
        assert_eq!(halves, [7, 0]);
        assert_eq!(memory.read_into::<u32>(8, &mut []), Ok(()));
        // The first is there, and the rest is not.
        assert_eq!(memory.read_into(now, &mut [0_u64; 2]), Err(Error::Unreadable { address: now }));
        assert_eq!(memory.read::<u8>(8), Err(Error::Unreadable { address: 8 }));
        // SAFETY: nothing is there.
        assert_eq!(unsafe { memory.write(8, 1_u8) }, Err(Error::Unreadable { address: 8 }));
        // The game has not made it yet, and there is none.
        assert_eq!(memory.global(c"Game"), Ok(None));
        assert_eq!(memory.global(c"Gmae"), Err(unmapped("Gmae")));
    });
}

#[test]
fn a_function_comes_with_its_type() {
    in_game(Fake::mission(0), |hf| {
        let descriptor = game_fn!(hf, HfFn_EntityDescriptor).unwrap();
        // SAFETY: the test's own function.
        assert!(!unsafe { descriptor(HELLDIVER.0) }.is_null());
        assert_eq!(game_fn!(hf, HfFn_MainWorld).err(), Some(unmapped("MainWorld")));
    });
}

#[test]
fn a_map_finds_what_is_in_it() {
    let mut fake = Fake::default();
    let map = fake.global(c"Clock", 3 * 24);
    let entities: Vec<_> = (1..=8).map(|entity| (EntityId(entity * 1000), entity)).collect();
    // One is full, and the last has not been made.
    fake.map(map, 8, &entities);
    fake.map(map + 24, 64, &entities);
    in_game(fake, move |hf| {
        let memory = hf.memory().unwrap();
        let map = memory.global(c"Clock").unwrap().unwrap();
        for &(entity, index) in &entities {
            assert_eq!(memory.index_of(map, entity), Ok(Some(index as usize)));
            assert_eq!(memory.index_of(map + 24, entity), Ok(Some(index as usize)));
        }
        for map in [map, map + 24, map + 48] {
            assert_eq!(memory.index_of(map, EntityId(1)), Ok(None));
            assert_eq!(memory.index_of(map, EntityId(0)), Ok(None));
        }
    });
}

#[test]
fn players_have_their_helldivers() {
    // Another mod may have moved the list.
    for moved in [0, 0x1000] {
        in_game(Fake::mission(moved), |hf| {
            let players = hf.players().unwrap();
            let all: Vec<_> = players.iter().map(|it| (it.peer, it.is_local, it.helldiver, it.network)).collect();
            assert_eq!(all, [(OTHER, false, None, None), (LOCAL, true, Some(HELLDIVER), Some(NetworkId(5)))]);
            assert_eq!(hf.local_player(), Ok(Some(LOCAL)));
            assert_eq!(hf.helldiver().entity(), Ok(Some(HELLDIVER)));
        });
    }
}

#[test]
fn there_are_no_players_before_a_session() {
    let mut fake = Fake::mission(0);
    for name in [c"PlayerManager", c"LocalUser"] {
        let cell = fake.globals[name];
        fake.put_u64(cell, 0);
    }
    in_game(fake, |hf| {
        assert_eq!(hf.players(), Ok(vec![]));
        assert_eq!(hf.local_player(), Ok(None));
        assert_eq!(hf.helldiver().entity(), Ok(None));
    });
}

#[test]
fn a_list_of_players_that_is_not_known_is_an_error() {
    let mut other_code = Fake::mission(0);
    other_code.put(other_code.dll + 0x62_C72B, &[0x90]);
    let mut too_many = Fake::mission(0);
    too_many.put(too_many.dll + 0x54_0870, &[1]);
    let mut not_aligned = Fake::mission(0);
    not_aligned.put(not_aligned.dll + 0x62_C733, &[0xC9]);
    for fake in [other_code, too_many, not_aligned] {
        in_game(fake, |hf| assert_eq!(hf.players(), Err(unmapped("list of players"))));
    }
}

#[test]
fn an_entity_is_known_while_it_is_there() {
    in_game(Fake::mission(0), |hf| {
        let helldiver = hf.entity(HELLDIVER);
        assert_eq!(helldiver.kind(), Ok(Some(ResourceId::new(0x1111_2222_3333_4444))));
        assert_eq!(helldiver.position(), Ok(Some([1.0, -2.0, 3.5])));
        assert_eq!(helldiver.backpack(), Ok(Some(BACKPACK)));
        // One without a unit, and one whose place is no number.
        assert_eq!(hf.entity(DEAD).position(), Ok(None));
        assert_eq!(hf.entity(BACKPACK).position(), Ok(None));
        // It is not there any more, though the inventory still has it.
        assert_eq!(hf.entity(GONE).kind(), Ok(None));
        assert_eq!(hf.entity(GONE).position(), Ok(None));
        assert_eq!(hf.entity(DEAD).backpack(), Ok(None));
        // It has the number for none, and the other is no Helldiver.
        assert_eq!(hf.entity(BACKPACK).backpack(), Ok(None));
        assert_eq!(hf.entity(GONE).backpack(), Ok(None));
    });
}

#[test]
fn health_is_that_of_the_entity() {
    in_game(Fake::mission(0), |hf| {
        let health = |entity| {
            let state: Option<HealthState> = hf.entity(entity).health().unwrap();
            state.map(|state| (state.health, state.max_health, state.life))
        };
        assert_eq!(health(HELLDIVER), Some((90, 125, Life::Alive)));
        assert_eq!(health(DEAD), Some((-3, 50, Life::Dead)));
        assert_eq!(health(BACKPACK), None);
        assert_eq!(health(GONE), None);
        assert_eq!(health(EntityId(1)), None);
    });
}

#[test]
fn another_build_of_the_game_is_an_error() {
    BUILD.set(c"30000000");
    in_game(Fake::mission(0), |hf| {
        let other = Error::GameBuild { needs: "25480438", has: "30000000".to_owned() };
        assert_eq!(hf.players(), Err(other.clone()));
        assert_eq!(hf.entity(HELLDIVER).kind(), Err(other.clone()));
        assert_eq!(hf.entity(HELLDIVER).health(), Err(other.clone()));
        assert_eq!(hf.entity(HELLDIVER).backpack(), Err(other));
    });
}

#[test]
fn an_older_hellforge_has_no_names() {
    in_game_with(15, Fake::mission(0), |hf| {
        let old = |call| Error::Unsupported { call, needs: 16, has: 15 };
        assert_eq!(hf.players(), Err(old("global")));
        assert_eq!(hf.entity(HELLDIVER).position(), Err(old("function")));
    });
}
