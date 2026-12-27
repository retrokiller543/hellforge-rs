//! What the actions of mod SDK 11 share.

use std::ffi::c_int;

use crate::{Error, Game, Mod};

/// The first mod SDK with actions.
pub(crate) const NEEDS: u32 = 11;

/// Calls an action of the loader's: `act!(hf, heal(50.0))`. What it points to must last for the call.
macro_rules! act {
    ($hf:expr, $call:ident($($argument:expr),*)) => {{
        let hf: &$crate::Mod<$crate::Game> = $hf;
        let call = stringify!($call);
        let action = hf.require(call, $crate::act::NEEDS, $crate::module::api_fn!(hf, $call))?;
        // SAFETY: the loader's function, with this mod, on the game thread. It checks each number, and what the caller
        // points to lasts for the call.
        let answer = unsafe { action(hf.raw().as_ptr() $(, $argument)*) };
        $crate::act::check(hf, call, answer)
    }};
}
pub(crate) use act;

/// An error when HellForge refused the action, which it has then logged the reason of.
///
/// The other answers say whether the game has done it yet or does it in the next update, which is the same to a mod. On the
/// game thread there is no `HF_ACT_QUEUED`.
pub(crate) fn check(hf: &Mod<Game>, call: &'static str, answer: c_int) -> Result<(), Error> {
    if answer > 0 { Ok(()) } else { Err(Error::refused(hf, call)) }
}
