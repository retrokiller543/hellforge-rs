use std::panic::{AssertUnwindSafe, catch_unwind};

/// Runs the mod's code, which must not unwind into the loader's C. The error is the panic's message.
pub(crate) fn catch<T>(code: impl FnOnce() -> T) -> Result<T, String> {
    catch_unwind(AssertUnwindSafe(code)).map_err(|panic| {
        let message = if let Some(message) = panic.downcast_ref::<&str>() {
            (*message).to_owned()
        } else if let Some(message) = panic.downcast_ref::<String>() {
            message.clone()
        } else {
            "(no message)".to_owned()
        };
        // A payload can panic when dropped, and nothing would catch that.
        std::mem::forget(panic);
        message
    })
}
