//! The CPU priority of the commands agents run.
//!
//! Internal cross-crate support for Rho, not a supported downstream API.

use std::sync::atomic::{AtomicU8, Ordering};

static TOOL_NICENESS: AtomicU8 = AtomicU8::new(0);

/// Sets how much higher than this process's the niceness of the commands
/// agents start from now on is.
pub fn set_tool_niceness(by: u8) {
    TOOL_NICENESS.store(by, Ordering::Relaxed);
}

/// Has `child`, just spawned as the leader of its process group, give way to
/// this process as [`set_tool_niceness`] says. If that fails, it runs as it
/// is. A `pre_exec` hook instead would make std fork this process.
pub fn give_way(child: &tokio::process::Child) {
    #[cfg(unix)]
    if let Some(group) = child.id() {
        // SAFETY: plain integers, and `child` is not reaped yet, so `group`
        // is no other's.
        unsafe {
            let own = libc::getpriority(libc::PRIO_PROCESS as _, 0);
            let niceness = own + i32::from(TOOL_NICENESS.load(Ordering::Relaxed));
            libc::setpriority(libc::PRIO_PGRP as _, group, niceness);
        }
    }
    #[cfg(not(unix))]
    let _ = child;
}
