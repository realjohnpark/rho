//! What a person agrees to by turning a routine on ([`RoutineTerms`]), read
//! from the routine's record and the files it names as they are now.

use std::path::{Path, PathBuf};

use rho_protocol::{ProjectPart, RoutineDefinition, RoutineTask, RoutineTerms};

use crate::{
    agent::{AgentCatalog, AgentCatalogEntry, AgentOrigin, AgentRuntime, DEFAULT_AGENT_ID},
    app::workflow_cli::discover::{discover_workflow_sources, DiscoveredWorkflow},
    config::Config,
    workspace::{ProjectTrust, ProjectTrusts},
};

/// The terms of `definition` now, or what it names that is missing. Reads
/// files, so not for a runtime thread.
pub(crate) fn of(definition: &RoutineDefinition, config: &Config) -> Result<RoutineTerms, String> {
    let folder = &definition.folder;
    if !folder.is_dir() {
        return Err(format!("there is no folder {}", folder.display()));
    }
    let agent = definition.agent.as_deref().unwrap_or(DEFAULT_AGENT_ID);
    let catalog =
        AgentCatalog::discover(folder, trusts(&definition.trust)).map_err(|e| e.to_string())?;
    let agent_definition = own_text(catalog.find(agent).map_err(|error| error.to_string())?)?;
    let workflow_definition = match &definition.task {
        RoutineTask::Workflow { name, .. } => Some(workflow_source(folder, name)?),
        _ => None,
    };
    let mode = definition
        .permission_mode
        .unwrap_or_else(|| config.permission_mode.into());
    let mut terms = RoutineTerms::new(
        folder.clone(),
        definition.task.clone(),
        agent.to_owned(),
        mode,
    );
    terms.worktree = definition.worktree;
    terms.workflow_definition = workflow_definition;
    terms.agent_definition = agent_definition;
    terms.trust.clone_from(&definition.trust);
    terms.trust.sort_unstable();
    terms.trust.dedup();
    terms.mcp_servers.clone_from(&definition.mcp_servers);
    terms.mcp_servers.sort_unstable();
    terms.mcp_servers.dedup();
    Ok(terms)
}

/// The runtime of the agent `definition`'s runs are.
pub(crate) fn runtime(definition: &RoutineDefinition) -> Result<AgentRuntime, String> {
    let agent = definition.agent.as_deref().unwrap_or(DEFAULT_AGENT_ID);
    let catalog = AgentCatalog::discover(&definition.folder, trusts(&definition.trust))
        .map_err(|error| error.to_string())?;
    let agent = catalog.find(agent).map_err(|error| error.to_string())?;
    Ok(agent.definition.runtime.runtime())
}

/// The project trust `parts` grant.
pub(crate) fn trusts(parts: &[ProjectPart]) -> ProjectTrusts {
    let trust = |part| match parts.contains(&part) {
        true => ProjectTrust::Trusted,
        false => ProjectTrust::Untrusted,
    };
    ProjectTrusts {
        hooks: trust(ProjectPart::Hooks),
        agents: trust(ProjectPart::Agents),
        plugins: trust(ProjectPart::Plugins),
        openapi: trust(ProjectPart::Openapi),
    }
}

/// The text of `agent`'s file, when it is one the person agrees to by its
/// text (see [`RoutineTerms::agent_definition`]).
fn own_text(agent: &AgentCatalogEntry) -> Result<Option<String>, String> {
    match agent.metadata.origin {
        AgentOrigin::Internal
        | AgentOrigin::BuiltIn
        | AgentOrigin::Project
        | AgentOrigin::ProjectPlugin => Ok(None),
        AgentOrigin::UserPlugin
        | AgentOrigin::AgentsHome
        | AgentOrigin::RhoHome
        | AgentOrigin::Workflow => {
            let path = agent
                .metadata
                .path
                .as_deref()
                .ok_or_else(|| format!("agent {} has no file", agent.definition.id))?;
            read(path).map(Some)
        }
    }
}

/// The source of the workflow of `folder` called `name`. One in a folder of
/// its own comes with the files beside it, which it may load.
fn workflow_source(folder: &Path, name: &str) -> Result<String, String> {
    let named: Vec<DiscoveredWorkflow> = discover_workflow_sources(folder)
        .into_iter()
        .filter(|workflow| workflow.label.eq_ignore_ascii_case(name))
        .collect();
    let workflow = match named.as_slice() {
        [workflow] => workflow,
        [] => return Err(format!("{} has no workflow {name}", folder.display())),
        _ => {
            return Err(format!(
                "{} has more than one workflow {name}",
                folder.display()
            ))
        }
    };
    let entry = folder.join(&workflow.relative_path);
    let own_folder = entry
        .file_name()
        .is_some_and(|file| file == "workflow.star")
        .then(|| entry.parent())
        .flatten();
    let Some(own_folder) = own_folder else {
        return read(&entry);
    };
    let mut files = Vec::new();
    files_in(own_folder, &mut files)
        .map_err(|error| format!("could not read {}: {error}", own_folder.display()))?;
    files.sort_unstable();
    let mut source = String::new();
    for file in files {
        let shown = file.strip_prefix(own_folder).unwrap_or(&file).display();
        source += &format!("# {shown}\n{}\n", read(&file)?);
    }
    Ok(source)
}

/// Adds every file under `folder` to `files`, but no link, which a workflow
/// cannot load.
fn files_in(folder: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            files_in(&entry.path(), files)?;
        } else if kind.is_file() {
            files.push(entry.path());
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read(path)
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|error| format!("could not read {}: {error}", path.display()))
}

#[cfg(test)]
#[path = "terms_tests.rs"]
mod tests;
