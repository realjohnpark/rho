//! Where a test holds a run's start, to end the daemon there. Release builds
//! compile none of it.

use std::{path::PathBuf, time::Duration};

/// Names the folder in which a file called as a point holds it.
const VARIABLE: &str = "RHO_TEST_ROUTINE_HOLD";

/// Waits at `point` while the test holds it, once it says it got there.
pub(super) async fn at(point: &str) {
    let Some(folder) = std::env::var_os(VARIABLE).map(PathBuf::from) else {
        return;
    };
    let hold = folder.join(point);
    if !hold.exists() {
        return;
    }
    let reached = std::fs::write(folder.join(format!("{point}.reached")), "");
    if let Err(error) = reached {
        tracing::warn!(%error, "could not tell the test a run got to {point}");
    }
    while hold.exists() {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
