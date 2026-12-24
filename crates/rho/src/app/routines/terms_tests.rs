//! Covers: a change of anything a person agreed to changes the terms.
//! Owner: `routines::terms`.

use std::fs;

use pretty_assertions::assert_eq;
use tempfile::TempDir;

use super::*;

const WORKFLOW: &str = "WORKFLOW = 1\n";

struct Folder(TempDir);

impl Folder {
    fn new() -> Self {
        Self(TempDir::new().unwrap())
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn prompts(&self) -> RoutineDefinition {
        self.does(RoutineTask::prompt("look"))
    }

    fn does(&self, task: RoutineTask) -> RoutineDefinition {
        RoutineDefinition::new("Nightly".into(), self.0.path().into(), task)
    }
}

fn terms(definition: &RoutineDefinition) -> Result<RoutineTerms, String> {
    of(definition, &Config::default())
}

#[test]
fn every_change_but_the_title_changes_the_terms() {
    let folder = Folder::new();
    let other = Folder::new();
    let before = folder.prompts();
    let agreed = terms(&before).unwrap();
    let mut titled = before.clone();
    titled.title = "Daily".into();
    assert_eq!(terms(&titled).unwrap(), agreed);

    let changes: [&dyn Fn(&mut RoutineDefinition); 7] = [
        &|d| d.folder = other.0.path().into(),
        &|d| d.task = RoutineTask::prompt("delete"),
        &|d| d.agent = Some("explorer".into()),
        &|d| d.permission_mode = Some(rho_protocol::PermissionMode::Plan),
        &|d| d.worktree = true,
        &|d| d.trust = vec![ProjectPart::Hooks],
        &|d| d.mcp_servers = vec!["tickets".into()],
    ];
    for (index, change) in changes.iter().enumerate() {
        let mut changed = before.clone();
        change(&mut changed);
        assert_ne!(terms(&changed).unwrap(), agreed, "change {index}");
    }
}

#[test]
fn a_workflow_is_agreed_to_with_every_file_it_may_load() {
    let folder = Folder::new();
    folder.write(".rho/workflows/one.star", WORKFLOW);
    folder.write(".rho/workflows/two/workflow.star", WORKFLOW);
    folder.write(".rho/workflows/two/lib/common.star", "X = 1\n");
    for (name, file) in [
        ("one", ".rho/workflows/one.star"),
        ("two", ".rho/workflows/two/workflow.star"),
        ("two", ".rho/workflows/two/lib/common.star"),
    ] {
        let definition = folder.does(RoutineTask::workflow(name, Default::default()));
        let agreed = terms(&definition).unwrap();
        assert!(agreed.workflow_definition.is_some());
        folder.write(file, "X = 2\n");
        assert_ne!(terms(&definition).unwrap(), agreed, "{file}");
    }
}

#[test]
fn what_is_missing_is_named() {
    let folder = Folder::new();
    let gone = {
        let folder = Folder::new();
        folder.prompts()
    };
    let mut nobody = folder.prompts();
    nobody.agent = Some("nobody".into());
    let nothing = folder.does(RoutineTask::workflow("nothing", Default::default()));
    for (definition, named) in [
        (gone.clone(), gone.folder.to_str().unwrap()),
        (nobody, "nobody"),
        (nothing, "nothing"),
    ] {
        let missing = terms(&definition).unwrap_err();
        assert!(missing.contains(named), "{missing}");
    }
}

#[test]
fn an_agent_is_agreed_to_by_its_text_only_when_a_person_or_plugin_wrote_it() {
    let folder = Folder::new();
    folder.write("mine.md", "do it");
    let entry = |origin, path: Option<&str>| {
        let catalog = AgentCatalog::discover(folder.0.path(), ProjectTrusts::UNTRUSTED).unwrap();
        let mut entry = catalog.find(DEFAULT_AGENT_ID).unwrap().clone();
        entry.metadata.origin = origin;
        entry.metadata.path = path.map(|path| folder.0.path().join(path));
        own_text(&entry)
    };
    for origin in [
        AgentOrigin::RhoHome,
        AgentOrigin::AgentsHome,
        AgentOrigin::UserPlugin,
    ] {
        assert_eq!(entry(origin, Some("mine.md")), Ok(Some("do it".to_owned())));
    }
    assert_eq!(entry(AgentOrigin::BuiltIn, None), Ok(None));
    assert_eq!(entry(AgentOrigin::Project, Some("mine.md")), Ok(None));
}
