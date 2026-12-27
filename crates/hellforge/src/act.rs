//! What the actions of mod SDK 11 share.

use std::ffi::c_int;

use crate::{Error, Game, Mod};

/// The first mod SDK with actions.
pub(crate) const NEEDS: u32 = 11;

/// Calls an action of the loader's, `answer!(hf, heal(50.0))`, for its `HF_ACT_...`. What it points to must last for the
/// call.
macro_rules! answer {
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
pub(crate) use answer;

/// Calls one whose answers but a refusal are all the same to a mod: whether the game has done it or does it in the next
/// update.
macro_rules! act {
    ($hf:expr, $call:ident($($argument:expr),*)) => {
        $crate::act::answer!($hf, $call($($argument),*)).map(drop::<u32>)
    };
}
pub(crate) use act;

/// An error when HellForge refused the action, which it has then logged the reason of.
pub(crate) fn check(hf: &Mod<Game>, call: &'static str, answer: c_int) -> Result<u32, Error> {
    u32::try_from(answer).ok().filter(|&answer| answer != 0).ok_or_else(|| Error::refused(hf, call))
}
