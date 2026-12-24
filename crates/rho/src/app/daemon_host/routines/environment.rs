//! What a routine's sessions run with: the environment of the user's login
//! shell, since no client is there to send its own.

use rho_protocol::{ClientEnvironment, ProjectPart};

use super::Routines;
use crate::{
    app::{routines::terms, user_login::Origin},
    workspace::ProjectTrusts,
};

impl Routines {
    /// The login shell's environment, granting the trust `parts` names and
    /// no other. Fails when the shell gave none: what it would have started
    /// from lacks the person's `PATH` and keys.
    pub(super) async fn environment(
        &self,
        parts: &[ProjectPart],
    ) -> Result<ClientEnvironment, String> {
        let (environment, origin) = match self.login.environment_and_origin().await {
            // Asked again: the answer is kept from then on otherwise.
            (_, Origin::Hung) => self.login.environment_finding(|_| false).await,
            answer => answer,
        };
        match (origin, self.login.account()) {
            // With no login, as on Windows, it is the daemon's own.
            (Origin::LoginShell, _) | (Origin::Fallback, None) => {}
            (Origin::Fallback | Origin::Hung, _) => {
                return Err("your login shell printed no environment".to_owned())
            }
        }
        Ok(granting(environment, terms::trusts(parts)))
    }
}

/// `environment`, granting `trusts` whatever it granted, and naming this
/// daemon's rho home if it has one of its own.
fn granting(environment: ClientEnvironment, trusts: ProjectTrusts) -> ClientEnvironment {
    let everything = terms::trusts(&[
        ProjectPart::Hooks,
        ProjectPart::Agents,
        ProjectPart::Plugins,
        ProjectPart::Openapi,
    ])
    .variables_beyond(ProjectTrusts::UNTRUSTED);
    let granted = trusts.variables_beyond(ProjectTrusts::UNTRUSTED);
    let own_home = std::env::var("RHO_HOME").ok();
    environment
        .into_iter()
        .filter(|(name, _)| !everything.contains(&name.as_str()))
        .chain(
            granted
                .into_iter()
                .map(|name| (name.to_owned(), "1".to_owned())),
        )
        .chain(own_home.map(|home| ("RHO_HOME".to_owned(), home)))
        .collect()
}

#[cfg(test)]
#[path = "environment_tests.rs"]
mod tests;
