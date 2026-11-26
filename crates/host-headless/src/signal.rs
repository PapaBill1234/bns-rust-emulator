//! The stop signal: Ctrl-C, SIGTERM, SIGHUP (Linux) and the console close
//! events (Windows).
//!
//! PDB: `TextConsole` stops the daemon on a console control event;
//! `WinServiceConsole` stops it on `SERVICE_CONTROL_STOP`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::error::Error;

/// A flag that says "stop the daemon". Clones share the flag.
///
/// The launcher reads it in its main loop and sends `Event::Stop` to each shard.
#[derive(Clone, Debug, Default)]
pub struct Shutdown {
    flag: Arc<AtomicBool>,
}

impl Shutdown {
    /// Makes a flag that is not set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the flag.
    pub fn request(&self) {
        self.flag.store(true, Ordering::Release);
    }

    /// True after [`Shutdown::request`].
    #[must_use]
    pub fn is_requested(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }
}

// LIFT: the exit code after a second stop signal (128 + SIGINT), as a shell gives it.
const FORCED_EXIT_CODE: i32 = 130;

/// Sets the process signal handler. The first signal sets `shutdown`. A second
/// signal ends the process at once (for a daemon that does not stop).
///
/// A process can call this only once.
pub fn install(shutdown: &Shutdown) -> Result<(), Error> {
    let shutdown = shutdown.clone();
    let count = AtomicU32::new(0);
    ctrlc::set_handler(move || {
        if count.fetch_add(1, Ordering::AcqRel) == 0 {
            shutdown.request();
        } else {
            std::process::exit(FORCED_EXIT_CODE);
        }
    })
    .map_err(|e| Error::Signal(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_the_flag() {
        let a = Shutdown::new();
        let b = a.clone();
        assert!(!b.is_requested());
        a.request();
        assert!(b.is_requested());
    }
}
