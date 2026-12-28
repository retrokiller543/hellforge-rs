use crate::content::InvalidReason;
use crate::coop::UnsendableReason;
use crate::module::api_fn;
use crate::provided::{NeedsReason, OtherMod};
use crate::{Context, Mod};

/// Why a call into HellForge failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The running HellForge is older than the call.
    #[error("{call} needs mod SDK {needs}, and this HellForge has {has}")]
    Unsupported {
        /// The method that failed, by HellForge's own name for it where the two differ, such as `set_live`.
        call: &'static str,
        /// The first mod SDK version with it.
        needs: u32,
        /// The mod SDK version of the running HellForge.
        has: u32,
    },
    /// HellForge refused the call.
    #[error("HellForge refused {call}{}", .reason.as_ref().map(|reason| format!(": {reason}")).unwrap_or_default())]
    Refused {
        /// The method that failed, by HellForge's own name for it where the two differ, such as `set_live`.
        call: &'static str,
        /// Why, when that is known: mostly what HellForge wrote to the mod's log about it. If another thread logs at the
        /// same moment, its line can end up here instead. The log has both.
        reason: Option<String>,
    },
    /// New content, a rule for [`shots`](crate::shots) or a [screen](crate::ui) has a setting that HellForge would refuse, or change without a word.
    #[error("{content:?} cannot be added: {reason}")]
    Invalid {
        /// The content's name, or what else it is.
        content: String,
        /// What is wrong.
        reason: InvalidReason,
    },
    /// A value cannot go to the other machines of a co-op lobby.
    #[error("a {value} cannot be sent: {reason}")]
    Unsendable {
        /// The value's type.
        value: &'static str,
        /// What is wrong.
        reason: UnsendableReason,
    },
    /// Another mod, whose content this one [uses](crate::provided), is not there.
    #[error("this mod needs {} ({}), which {reason}", .other.title(), .other.id())]
    Needs {
        /// The other mod.
        other: OtherMod,
        /// What is wrong with it.
        reason: NeedsReason,
    },
    /// The game is another build than the one that this crate knows the [memory](crate::memory) of.
    #[error("this mod knows game build {needs}, and this is {has}")]
    GameBuild {
        /// The build that it knows.
        needs: &'static str,
        /// The one that runs.
        has: String,
    },
    /// HellForge does not know where the game has something, or its code there is not what it should be. HellForge says more in the
    /// mod's log, the first time.
    #[error("HellForge does not know where the game has its {name}")]
    Unmapped {
        /// What it is, mostly by HellForge's name for it.
        name: String,
    },
    /// There is no [memory](crate::memory) at an address.
    #[error("the game's memory has nothing at {address:#x}")]
    Unreadable {
        /// The address.
        address: usize,
    },
    /// Another mod is there, but it has not added what this one [uses](crate::provided).
    #[error("{} ({}) has no {what} named {name:?}: do the versions of the two mods fit together?", .other.title(), .other.id())]
    NotProvided {
        /// The other mod.
        other: OtherMod,
        /// What it should be, such as `projectile`.
        what: &'static str,
        /// Its name.
        name: &'static str,
    },
}

impl Error {
    /// The error of a call that HellForge has just refused and logged the reason of.
    pub(crate) fn refused(hf: &Mod<impl Context>, call: &'static str) -> Self {
        let reason = last_log(hf);
        // HellForge starts most lines with its own name for the call, which the error says already.
        let reason = reason.map(|line| match line.strip_prefix(call).and_then(|rest| rest.strip_prefix(": ")) {
            Some(reason) => reason.to_owned(),
            None => line,
        });
        Self::Refused { call, reason }
    }
}

/// The mod's last log line, if there is one.
fn last_log(hf: &Mod<impl Context>) -> Option<String> {
    let last_log = api_fn!(hf, last_log)?;
    // SAFETY: the loader's function, with this mod.
    let mut at = unsafe { last_log(hf.raw().as_ptr()) };
    if at.is_null() {
        return None;
    }
    let mut line = Vec::new();
    loop {
        // SAFETY: the loader keeps the line in a buffer of the mod's, whose last byte is always 0. Another thread may be
        // logging into it, so it is read byte by byte and never borrowed.
        let byte = unsafe { at.read_volatile() } as u8;
        if byte == 0 {
            break;
        }
        line.push(byte);
        // SAFETY: the byte was not the last.
        at = unsafe { at.add(1) };
    }
    (!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned())
}
