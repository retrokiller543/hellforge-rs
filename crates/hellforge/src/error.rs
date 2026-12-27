use std::fmt;

use crate::module::api_fn;
use crate::{Context, Mod};

/// Why a call into HellForge failed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The running HellForge is older than the call.
    Unsupported {
        /// The method that failed, by HellForge's own name for it where the two differ, such as `set_live`.
        call: &'static str,
        /// The first mod SDK version with it.
        needs: u32,
        /// The mod SDK version of the running HellForge.
        has: u32,
    },
    /// HellForge refused the call.
    Refused {
        /// The method that failed, by HellForge's own name for it where the two differ, such as `set_live`.
        call: &'static str,
        /// Why, when that is known: mostly what HellForge wrote to the mod's log about it. If another thread logs at the
        /// same moment, its line can end up here instead. The log has both.
        reason: Option<String>,
    },
    /// New content has a setting that HellForge would refuse, or change without a word.
    Invalid {
        /// The content's name.
        content: String,
        /// What is wrong.
        reason: &'static str,
    },
    /// A value cannot go to the other machines of a co-op lobby.
    Unsendable {
        /// The value's type.
        value: &'static str,
        /// What is wrong.
        reason: &'static str,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { call, needs, has } => {
                write!(f, "{call} needs mod SDK {needs}, and this HellForge has {has}")
            }
            Self::Refused { call, reason: None } => write!(f, "HellForge refused {call}"),
            Self::Refused { call, reason: Some(reason) } => write!(f, "HellForge refused {call}: {reason}"),
            Self::Invalid { content, reason } => write!(f, "{content:?} cannot be added: {reason}"),
            Self::Unsendable { value, reason } => write!(f, "a {value} cannot be sent: {reason}"),
        }
    }
}

impl std::error::Error for Error {}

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
