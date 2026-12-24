//! Covers: what an outside agent's grant keeps it from doing with a routine.
//! Owner: `mcp_server::routines`.

use pretty_assertions::assert_eq;
use rho_protocol::PermissionMode as WireMode;
use tempfile::TempDir;

use super::*;
use crate::caller_context::{ModeCap, Workspaces};

#[test]
fn a_grant_reaches_routines_in_its_folders_alone() {
    let (inside, outside) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let root = inside.path().canonicalize().unwrap();
    let scope = Scope::of(Access::Write, Workspaces::Only(vec![root]));
    assert!(reaches(&scope, inside.path()));
    assert!(!reaches(&scope, outside.path()));
    assert!(!reaches(&scope, &inside.path().join("gone")));
}

#[test]
fn a_mode_cap_holds_for_a_routines_run() {
    let mut scope = Scope::of(Access::Write, Workspaces::Any);
    assert_eq!(may_run(&scope, Some(WireMode::Bypass)), Ok(()));
    scope.max_mode = Some(ModeCap(PermissionMode::Supervised));
    assert_eq!(may_run(&scope, Some(WireMode::Plan)), Ok(()));
    assert!(may_run(&scope, Some(WireMode::Bypass)).is_err());
    assert!(may_run(&scope, None).is_err());
}

#[test]
fn a_read_grant_changes_nothing() {
    use RoutineAction::{List, Off, Remove, Run, Show};
    let scope = Scope::of(Access::Read, Workspaces::Any);
    let permitted = [List, Show, Run, Off, Remove].map(|action| permit(&scope, action).is_ok());
    assert_eq!(permitted, [true, true, false, false, false]);
}
