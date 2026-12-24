//! Covers: which routines are kept, and that a refusal names the field.
//! Owner: `routines::record`.

use std::path::PathBuf;

use pretty_assertions::assert_eq;

use super::*;

fn definition() -> RoutineDefinition {
    let folder = std::env::temp_dir();
    RoutineDefinition::new("Nightly".into(), folder, RoutineTask::prompt("look"))
}

#[test]
fn an_id_is_a_plain_folder_name() {
    for id in ["a", "nightly-2", &"x".repeat(64)] {
        assert_eq!(check_id(&RoutineId::new(id)), Ok(()), "{id}");
    }
    for id in ["", "..", "a/b", "Nightly", "a b", "é", &"x".repeat(65)] {
        assert!(check_id(&RoutineId::new(id)).is_err(), "{id}");
    }
}

#[test]
fn a_refused_routine_names_the_field() {
    let refused_by = |change: fn(&mut RoutineDefinition)| {
        let mut changed = definition();
        change(&mut changed);
        check(&changed).err().map(|refused| refused.field)
    };
    let cases: [(fn(&mut RoutineDefinition), _); 10] = [
        (|_| {}, None),
        (|d| d.title = " ".into(), Some("title")),
        (|d| d.title = "a\nb".into(), Some("title")),
        (|d| d.folder = PathBuf::from("here"), Some("folder")),
        (|d| d.task = RoutineTask::prompt("\n"), Some("prompt")),
        (
            |d| d.task = RoutineTask::workflow("", Default::default()),
            Some("workflow"),
        ),
        (|d| d.task = RoutineTask::Unknown, Some("task")),
        (|d| d.agent = Some(String::new()), Some("agent")),
        (|d| d.trust = vec![ProjectPart::Unknown], Some("trust")),
        (|d| d.mcp_servers = vec![" ".into()], Some("mcp_servers")),
    ];
    for (index, (change, field)) in cases.into_iter().enumerate() {
        assert_eq!(refused_by(change), field, "case {index}");
    }
}
