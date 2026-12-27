//! Co-op messages and rows, against a stand-in for the loader's table that plays the lobby.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::{self, MaybeUninit};
use std::{ptr, slice};

use hellforge::coop::{MESSAGE_MAX, Message, ROW_MAX, Row, RowKey, To, UnsendableReason};
use hellforge::id::{NetworkId, PeerId};
use hellforge::sys::{self, HfApi, HfEvent, HfEventInfo, HfMod};
use hellforge::{__private::run, Error, Game, Init, Mod, Result, on};
use serde::{Deserialize, Serialize};

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LISTENERS: RefCell<Vec<(u32, sys::HfListener, *mut c_void)>> = const { RefCell::new(Vec::new()) };
    static SENT: RefCell<Vec<(u64, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
    static TABLE: RefCell<Vec<(u64, Vec<u8>)>> = const { RefCell::new(Vec::new()) };
    static ROLE: Cell<u32> = const { Cell::new(sys::HF_SESSION_HOST) };
    static REFUSES: Cell<bool> = const { Cell::new(false) };
}

unsafe extern "C" fn log(_: *mut HfMod, _: *const c_char, mut arguments: ...) {
    // SAFETY: the crate passes one C string.
    let line = unsafe { CStr::from_ptr(arguments.next_arg::<*const c_char>()) };
    LOG.with_borrow_mut(|log| log.push(line.to_str().unwrap().to_owned()));
}
unsafe extern "C" fn text(_: *mut HfMod) -> *const c_char {
    c"test".as_ptr()
}
unsafe extern "C" fn last_log(_: *mut HfMod) -> *const c_char {
    c"send refused: more than 64 messages a second".as_ptr()
}
unsafe extern "C" fn build_id() -> *const c_char {
    c"1".as_ptr()
}
unsafe extern "C" fn on_load(_: *mut HfMod, _: HfEvent, _: sys::HfEventCallback, _: *mut c_void) -> c_int {
    0
}
unsafe extern "C" fn on_game_thread(_: *mut HfMod, _: sys::HfTickCallback, _: *mut c_void) -> c_int {
    1
}
unsafe extern "C" fn subscribe(
    _: *mut HfMod,
    kind: u32,
    listener: sys::HfListener,
    user: *mut c_void,
    _: i32,
) -> c_int {
    LISTENERS.with_borrow_mut(|listeners| listeners.push((kind, listener, user)));
    1
}
unsafe extern "C" fn session(_: *mut HfMod, out: *mut sys::HfSession) {
    // SAFETY: the crate passes one.
    unsafe { (*out).role = ROLE.get() };
}
unsafe extern "C" fn send(_: *mut HfMod, to: u64, data: *const c_void, bytes: u32) -> c_int {
    // SAFETY: the crate passes this many bytes.
    let data = unsafe { slice::from_raw_parts(data.cast::<u8>(), bytes as usize) };
    if !REFUSES.get() {
        SENT.with_borrow_mut(|sent| sent.push((to, data.to_vec())));
    }
    REFUSES.get().into()
}

unsafe extern "C" fn share_set(_: *mut HfMod, key: u64, value: *const c_void, bytes: u32) -> c_int {
    if REFUSES.get() {
        return 1;
    }
    assert_eq!(value.is_null(), bytes == 0);
    // SAFETY: the crate passes this many bytes.
    let row = if bytes == 0 { &[] } else { unsafe { slice::from_raw_parts(value.cast::<u8>(), bytes as usize) } };
    TABLE.with_borrow_mut(|table| {
        table.retain(|(of, _)| *of != key);
        if !row.is_empty() {
            table.push((key, row.to_vec()));
        }
    });
    share(key, row);
    0
}
unsafe extern "C" fn share_get(_: *mut HfMod, key: u64, value: *mut c_void, capacity: u32) -> u32 {
    TABLE.with_borrow(|table| {
        let Some((_, row)) = table.iter().find(|(of, _)| *of == key) else { return 0 };
        // SAFETY: the crate passes room for this many bytes.
        unsafe { ptr::copy_nonoverlapping(row.as_ptr(), value.cast(), row.len().min(capacity as usize)) };
        row.len() as u32
    })
}
unsafe extern "C" fn share_row(
    raw: *mut HfMod,
    index: u32,
    key: *mut u64,
    value: *mut c_void,
    capacity: u32,
    bytes: *mut u32,
) -> c_int {
    let Some(of) = TABLE.with_borrow(|table| table.get(index as usize).map(|(key, _)| *key)) else { return 0 };
    // SAFETY: the crate passes room for all three.
    unsafe {
        *key = of;
        *bytes = share_get(raw, of, value, capacity);
    }
    1
}

/// Tells of a row's change, as the loader does.
fn share(key: u64, row: &[u8]) {
    // SAFETY: it holds only numbers.
    let mut event: sys::HfShareEvent = unsafe { mem::zeroed() };
    (event.key, event.bytes) = (key, row.len() as u32);
    event.value[..row.len()].copy_from_slice(row);
    raise(sys::HF_ON_SHARE, event);
}

/// Loads the mod: what its init returned to the loader. The table and the mod last, as the loader's do.
fn load_with(version: u32, init: impl FnOnce(&Mod<Init>) -> Result) -> c_int {
    let table = Box::into_raw(Box::new(MaybeUninit::<HfApi>::zeroed())).cast::<HfApi>();
    let module = Box::into_raw(Box::new(0u64)).cast::<HfMod>();
    // SAFETY: a whole zeroed table, whose other functions are then `None`. The mod is opaque to the crate.
    unsafe {
        (*table).version = version;
        (*table).size = size_of::<HfApi>() as u32;
        (*table).log = Some(log);
        (*table).last_log = Some(last_log);
        (*table).build_id = Some(build_id);
        (*table).mod_id = Some(text);
        (*table).mod_folder = Some(text);
        (*table).on = Some(on_load);
        (*table).on_game_thread = Some(on_game_thread);
        (*table).subscribe = Some(subscribe);
        (*table).session = Some(session);
        (*table).send = Some(send);
        (*table).share_set = Some(share_set);
        (*table).share_get = Some(share_get);
        (*table).share_row = Some(share_row);
        run(table, module, init)
    }
}

/// Raises an event of the kind, as the loader does.
fn raise<R>(kind: u32, mut event: R) {
    let info = (&raw mut event).cast::<HfEventInfo>();
    let listeners = LISTENERS.with_borrow(Clone::clone);
    // SAFETY: every event starts with its info, and the callbacks are the crate's.
    unsafe {
        (*info).size = size_of::<R>() as u32;
        (*info).kind = kind;
        for (_, listener, user) in listeners.into_iter().filter(|(of, ..)| *of == kind) {
            listener.unwrap()(ptr::null_mut(), info, user);
        }
    }
}

/// Runs this on the game thread, in a mod with this file's listeners.
fn in_game(code: impl Fn(&Mod<Game>) + Send + Sync + 'static) {
    let loaded = load_with(sys::HF_MOD_SDK_VERSION, |hf| {
        hf.on_kill(move |hf, _| code(hf))?;
        Ok(())
    });
    assert_eq!(loaded, 0, "{:?}", LOG.take());
    // SAFETY: it holds only numbers.
    raise(sys::HF_ON_KILL, unsafe { mem::zeroed::<sys::HfKillEvent>() });
}

/// Brings a message, as from another machine.
fn receive(from: u64, data: &[u8]) {
    // SAFETY: it holds only numbers.
    let mut event: sys::HfMessageEvent = unsafe { mem::zeroed() };
    (event.from, event.bytes) = (from, data.len() as u32);
    event.data[..data.len()].copy_from_slice(data);
    raise(sys::HF_ON_MESSAGE, event);
}

#[derive(Serialize, Deserialize)]
struct Crowned {
    champion: NetworkId,
    name: String,
}
impl Message for Crowned {}

#[derive(Serialize, Deserialize)]
struct Fallen(NetworkId);
impl Message for Fallen {}

#[derive(Serialize, Deserialize)]
struct Bytes(Vec<u8>);
impl Message for Bytes {}

#[on(message)]
fn crowned(hf: &Mod<Game>, crowned: &Crowned, from: PeerId) {
    hf.log(format_args!("{} is {}, says {from}", crowned.champion, crowned.name));
}

#[on(message)]
fn fallen(_: &Mod<Game>, fallen: &Fallen, _: PeerId) -> Result {
    Err(format!("{} fell", fallen.0).into())
}

#[test]
fn a_message_reaches_the_listeners_of_its_type() {
    in_game(|hf| {
        hf.send(To::Everyone, &Crowned { champion: NetworkId(300), name: "Bob".into() }).unwrap();
        hf.send(To::Host, &Fallen(NetworkId(300))).unwrap();
        hf.send(To::Peer(PeerId(7)), &Bytes(vec![1])).unwrap(); // which nothing listens for
    });
    let sent = SENT.take();
    assert_eq!(sent.iter().map(|(to, _)| *to).collect::<Vec<_>>(), [sys::HF_TO_ALL, sys::HF_TO_HOST, 7]);
    for (_, data) in &sent {
        receive(9, data);
    }
    let log = LOG.take();
    assert_eq!(log[0], "300 is Bob, says 0000000000000009");
    // The listener's error goes to the logger where there is one.
    #[cfg(not(feature = "log"))]
    assert_eq!(log[1..], ["coop::fallen: 300 fell"]);
}

#[test]
fn what_is_not_a_message_of_the_mods_is_not_read_as_one() {
    in_game(|hf| hf.send(To::Everyone, &Crowned { champion: NetworkId(1), name: "Bob".into() }).unwrap());
    let (_, data) = SENT.take().remove(0);
    LOG.take();
    receive(9, &[]);
    receive(9, &data[..7]);
    assert_eq!(LOG.take(), [""; 0]);
    let unread =
        "a coop::Crowned from 0000000000000009 cannot be read: does that player have another build of the mod?";
    receive(9, &data[..data.len() - 1]);
    receive(9, &[&data[..], &[0]].concat());
    assert_eq!(LOG.take(), [unread; 2]);
}

#[test]
fn a_message_that_postcard_cannot_write_is_an_error() {
    #[derive(Serialize, Deserialize)]
    struct Flat {
        #[serde(flatten)]
        more: BTreeMap<String, u8>,
    }
    impl Message for Flat {}
    in_game(|hf| {
        let error = hf.send(To::Everyone, &Flat { more: BTreeMap::new() }).unwrap_err();
        assert!(matches!(error, Error::Unsendable { reason: UnsendableReason::Unwritable, .. }), "{error}");
    });
    assert_eq!(SENT.take().len(), 0);
}

#[test]
fn a_message_that_is_too_long_is_an_error() {
    in_game(|hf| {
        // Its length takes two bytes.
        hf.send(To::Everyone, &Bytes(vec![0; MESSAGE_MAX - 2])).unwrap();
        let error = hf.send(To::Everyone, &Bytes(vec![0; MESSAGE_MAX - 1])).unwrap_err();
        assert_eq!(error.to_string(), "a coop::Bytes cannot be sent: it is longer than 1016 bytes");
        let reason = UnsendableReason::TooLong { most: MESSAGE_MAX };
        assert!(matches!(error, Error::Unsendable { reason: is, .. } if is == reason));
    });
    let sent = SENT.take();
    assert_eq!(sent.iter().map(|(_, data)| data.len()).collect::<Vec<_>>(), [sys::HF_MESSAGE_MAX as usize]);
}

#[test]
fn a_message_goes_nowhere_in_solo() {
    ROLE.set(sys::HF_SESSION_SOLO);
    in_game(|hf| assert_eq!(hf.send(To::Everyone, &Fallen(NetworkId(1))), Ok(())));
    assert_eq!(SENT.take(), []);
}

#[test]
fn a_refused_message_is_an_error() {
    REFUSES.set(true);
    in_game(|hf| {
        let reason = Some("send refused: more than 64 messages a second".to_owned());
        assert_eq!(hf.send(To::Everyone, &Fallen(NetworkId(1))), Err(Error::Refused { call: "send", reason }));
    });
}

#[test]
fn an_older_hellforge_does_not_load_a_mod_that_listens() {
    assert_eq!(load_with(15, |_| Ok(())), 1);
    let log = LOG.take();
    assert!(log[0].starts_with("not loaded: coop::crowned (line "), "{log:?}");
    assert!(log[0].ends_with("on_message needs mod SDK 16, and this HellForge has 15"), "{log:?}");
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Champion {
    lives: u8,
    name: String,
}
impl Row for Champion {
    type Key = NetworkId;
}

/// Takes no bytes.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Marked;
impl Row for Marked {
    type Key = Side;
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Side {
    Left,
    Right,
}
impl RowKey for Side {
    fn to_bits(self) -> u32 {
        self as u32
    }
    fn from_bits(bits: u32) -> Option<Self> {
        [Self::Left, Self::Right].into_iter().find(|side| side.to_bits() == bits)
    }
}

#[on(row)]
fn champion(hf: &Mod<Game>, enemy: NetworkId, champion: Option<&Champion>) {
    hf.log(format_args!("{enemy}: {:?}", champion.map(|champion| champion.lives)));
}

#[on(row)]
fn marked(hf: &Mod<Game>, side: Side, marked: Option<&Marked>) {
    hf.log(format_args!("{side:?}: {marked:?}"));
}

fn bob(lives: u8) -> Champion {
    Champion { lives, name: "Bob".into() }
}

#[test]
fn rows_are_set_read_and_removed_by_type_and_key() {
    in_game(|hf| {
        assert_eq!(hf.row::<Champion>(NetworkId(1)), Ok(None));
        hf.set_row(NetworkId(1), &bob(3)).unwrap();
        hf.set_row(NetworkId(0), &bob(2)).unwrap();
        hf.set_row(Side::Right, &Marked).unwrap(); // the same number as a champion's
        hf.set_row(NetworkId(1), &bob(1)).unwrap();

        assert_eq!(hf.row::<Champion>(NetworkId(1)), Ok(Some(bob(1))));
        assert_eq!(hf.row::<Marked>(Side::Right), Ok(Some(Marked)));
        assert_eq!(hf.row::<Marked>(Side::Left), Ok(None));
        assert_eq!(hf.rows::<Champion>(), Ok(vec![(NetworkId(0), bob(2)), (NetworkId(1), bob(1))]));
        assert_eq!(hf.rows::<Marked>(), Ok(vec![(Side::Right, Marked)]));

        hf.remove_row::<Champion>(NetworkId(1)).unwrap();
        hf.remove_row::<Marked>(Side::Right).unwrap();
        assert_eq!(hf.rows::<Champion>(), Ok(vec![(NetworkId(0), bob(2))]));
    });
    let changes = ["1: Some(3)", "0: Some(2)", "Right: Some(Marked)", "1: Some(1)", "1: None", "Right: None"];
    assert_eq!(LOG.take(), changes);
}

#[test]
fn a_row_that_is_not_one_is_not_read_as_one() {
    in_game(|hf| hf.set_row(NetworkId(1), &bob(3)).unwrap());
    LOG.take();
    let (key, row) = TABLE.take().remove(0);
    share(key, &row[1..]);
    assert_eq!(LOG.take(), ["a row of coop::Champion cannot be read: does the host have another build of the mod?"]);
    share(key ^ 1 << 40, &row); // of another type
    assert_eq!(LOG.take(), [""; 0]);
}

#[test]
fn a_row_that_is_too_long_or_refused_is_an_error() {
    in_game(|hf| {
        let long = |length| Champion { lives: 0, name: "a".repeat(length) };
        hf.set_row(NetworkId(1), &long(ROW_MAX - 2)).unwrap();
        assert_eq!(hf.row(NetworkId(1)), Ok(Some(long(ROW_MAX - 2))));
        let error = hf.set_row(NetworkId(1), &long(ROW_MAX - 1)).unwrap_err();
        assert_eq!(error.to_string(), "a coop::Champion cannot be sent: it is longer than 64 bytes");
        REFUSES.set(true);
        assert!(matches!(hf.set_row(NetworkId(1), &bob(1)), Err(Error::Refused { call: "share_set", .. })));
    });
}
