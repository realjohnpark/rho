//! Covers: a routine's sessions get the trust it was given, whatever the
//! login shell exports.
//! Owner: `daemon_host::routines::environment`.

use pretty_assertions::assert_eq;
use rho_protocol::ProjectPart;

use super::*;

#[test]
fn only_the_routines_own_trust_is_granted() {
    let login: ClientEnvironment = [
        ("PATH", "/bin"),
        ("RHO_TRUST_PROJECT_HOOKS", "1"),
        ("RHO_TRUST_PROJECT_PLUGINS", "1"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value.to_owned()))
    .collect();
    let granted = granting(login, terms::trusts(&[ProjectPart::Plugins]));
    let find = |name: &str| {
        let mut found = granted.iter().filter(|(variable, _)| *variable == name);
        found.next().map(|(_, value)| value.to_owned())
    };
    assert_eq!(find("PATH").as_deref(), Some("/bin"));
    assert_eq!(find("RHO_TRUST_PROJECT_PLUGINS").as_deref(), Some("1"));
    assert_eq!(find("RHO_TRUST_PROJECT_HOOKS"), None);
}
