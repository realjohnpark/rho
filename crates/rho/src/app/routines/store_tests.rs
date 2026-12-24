//! Covers: what survives in `routines.sqlite3`: a request's key and its run
//! together, which run starts next, and what a change leaves agreed to.
//! Owner: `routines::store`.

use pretty_assertions::assert_eq;
use rho_protocol::{PermissionMode, RoutineProblemKind, RoutineTask};
use tempfile::TempDir;

use super::*;

const NOW: u64 = 1_000;

struct Kept {
    dir: TempDir,
    store: RoutineStore,
    id: RoutineId,
}

fn definition(prompt: &str) -> RoutineDefinition {
    RoutineDefinition::new(
        "Nightly".into(),
        "/work".into(),
        RoutineTask::prompt(prompt),
    )
}

fn terms(prompt: &str) -> RoutineTerms {
    RoutineTerms::new(
        "/work".into(),
        RoutineTask::prompt(prompt),
        "default".into(),
        PermissionMode::Plan,
    )
}

/// A routine that is on.
fn kept() -> Kept {
    let dir = TempDir::new().unwrap();
    let store = RoutineStore::new(dir.path());
    let id = RoutineId::new("nightly");
    store.save(&id, &definition("look"), None).unwrap();
    store.agree(&id, &terms("look"), true).unwrap();
    Kept { dir, store, id }
}

impl Kept {
    fn request(&self, key: &str) -> StartRequest {
        StartRequest {
            routine: self.id.clone(),
            key: key.to_owned(),
            item: None,
            content: String::new(),
            urgency: Urgency::Normal,
        }
    }

    fn about(&self, item: &str, urgency: Urgency) -> StartRequest {
        StartRequest {
            item: Some(ItemRef(item.to_owned())),
            urgency,
            ..self.request(item)
        }
    }

    fn ask(&self, request: &StartRequest) -> Started {
        self.store.accept(request, Asker::Trigger, NOW).unwrap()
    }

    fn next(&self) -> Option<StoredRun> {
        self.store.claim_next(NOW).unwrap()
    }

    fn problem(&self) -> RoutineProblem {
        RoutineProblem::new(RoutineProblemKind::NotAgreed, "it changed", NOW)
    }
}

#[test]
fn a_key_starts_one_run_however_often_it_is_asked_with() {
    let kept = kept();
    assert_eq!(kept.ask(&kept.request("mon")), Started::Accepted);
    assert_eq!(kept.ask(&kept.request("mon")), Started::AlreadyStarted);
    let run = kept.next().unwrap();
    kept.store
        .set_state(&run.id, StoredState::Done, None, NOW)
        .unwrap();

    // Another daemon, over the same file.
    let again = RoutineStore::new(kept.dir.path());
    let asked = again
        .accept(&kept.request("mon"), Asker::Trigger, NOW)
        .unwrap();
    assert_eq!(asked, Started::AlreadyStarted);
    assert_eq!(again.claim_next(NOW).unwrap(), None);
}

#[test]
fn one_run_works_and_one_waits_with_what_every_request_brought() {
    let kept = kept();
    let ask = |key: &str, content: &str| {
        kept.ask(&StartRequest {
            content: content.to_owned(),
            ..kept.request(key)
        });
    };
    ask("1", "one");
    let working = kept.next().unwrap();
    ask("2", "two");
    ask("3", "three");
    assert_eq!(kept.next(), None);
    kept.store
        .set_state(&working.id, StoredState::Failed, Some("gone"), NOW)
        .unwrap();
    assert_eq!(kept.next().unwrap().content, "two\n\nthree");
    assert_eq!(kept.next(), None);
}

#[test]
fn runs_about_something_work_side_by_side_the_urgent_first() {
    let kept = kept();
    kept.ask(&kept.about("a", Urgency::Normal));
    kept.ask(&kept.about("b", Urgency::High));
    kept.ask(&kept.about("c", Urgency::Normal));
    let order: Vec<_> = std::iter::from_fn(|| kept.next())
        .map(|run| run.item.unwrap().0)
        .collect();
    assert_eq!(order, ["b", "a", "c"]);
}

#[test]
fn a_routine_that_is_off_or_stopped_starts_nothing() {
    let kept = kept();
    kept.store
        .set_problem(&kept.id, Some(kept.problem()))
        .unwrap();
    assert_eq!(
        kept.ask(&kept.request("1")),
        Started::Held(HeldReason::Problem(kept.problem()))
    );
    assert_eq!(kept.next(), None);
    let held = kept.store.runs(&kept.id, 1).unwrap().remove(0);
    assert_eq!(held.to_wire(true).state, RoutineRunState::Held);

    // Agreeing again starts what waited for it.
    kept.store.agree(&kept.id, &terms("look"), true).unwrap();
    let run = kept.next().unwrap();
    kept.store
        .set_state(&run.id, StoredState::Done, None, NOW)
        .unwrap();

    kept.ask(&kept.request("2"));
    kept.store.pause(&kept.id).unwrap();
    assert_eq!(kept.ask(&kept.request("3")), Started::Held(HeldReason::Off));
    assert_eq!(kept.next(), None);
    // Off, it kept neither the run that waited nor the key it refused.
    kept.store.agree(&kept.id, &terms("look"), true).unwrap();
    assert_eq!(kept.ask(&kept.request("3")), Started::Accepted);
}

#[test]
fn a_person_runs_a_routine_that_is_off() {
    let kept = kept();
    kept.store.pause(&kept.id).unwrap();
    let asked = kept
        .store
        .accept(&kept.request("1"), Asker::Person, NOW)
        .unwrap();
    assert_eq!(asked, Started::Accepted);
    let run = kept.next().unwrap();
    // Nothing of it ran, so it waits again, off or not.
    kept.store.release(&run.id).unwrap();
    assert_eq!(kept.next().map(|run| run.id), Some(run.id));
}

#[test]
fn a_released_run_of_a_routine_turned_off_meanwhile_is_dropped() {
    let kept = kept();
    kept.ask(&kept.request("1"));
    let run = kept.next().unwrap();
    kept.store.pause(&kept.id).unwrap();
    kept.store.release(&run.id).unwrap();
    assert_eq!(kept.store.runs(&kept.id, 10).unwrap(), []);
}

#[test]
fn a_change_needs_the_revision_it_was_made_to_and_agrees_to_nothing() {
    let kept = kept();
    let old = kept.store.get(&kept.id).unwrap().revision();
    let save = |revision: Option<&str>| kept.store.save(&kept.id, &definition("delete"), revision);
    assert!(matches!(save(None), Err(StoreError::Conflict(_))));
    save(Some(&old)).unwrap();
    assert!(matches!(save(Some(&old)), Err(StoreError::Conflict(_))));

    let changed = kept.store.get(&kept.id).unwrap();
    assert!(changed.on);
    assert!(changed.agreed_to(&terms("look")));
    assert!(!changed.agreed_to(&terms("delete")));
}

#[test]
fn removing_a_routine_forgets_its_runs_and_keys() {
    let kept = kept();
    kept.ask(&kept.request("1"));
    kept.store.remove(&kept.id).unwrap();
    assert!(matches!(
        kept.store.get(&kept.id),
        Err(StoreError::NoRoutine(_))
    ));
    kept.store
        .save(&kept.id, &definition("look"), None)
        .unwrap();
    kept.store.agree(&kept.id, &terms("look"), true).unwrap();
    assert_eq!(kept.ask(&kept.request("1")), Started::Accepted);
}

#[test]
fn a_summary_counts_the_runs_and_shows_the_last_that_started() {
    let kept = kept();
    for item in ["a", "b", "c"] {
        kept.ask(&kept.about(item, Urgency::Normal));
    }
    let asks = kept.next().unwrap();
    kept.store
        .set_state(&asks.id, StoredState::NeedsYou, None, NOW)
        .unwrap();
    let failed = kept.next().unwrap();
    kept.store
        .set_state(&failed.id, StoredState::Failed, Some("gone"), NOW + 5)
        .unwrap();

    let mut expected = RoutineSummary::new(kept.id.clone(), "Nightly".into(), "/work".into());
    expected.on = true;
    expected.counts = RoutineCounts::new(1, 0, 1, 3);
    expected.last_run = Some(RoutineLastRun::new(RoutineRunState::Failed, NOW + 5));
    assert_eq!(kept.store.summaries().unwrap(), [expected]);
}

#[test]
fn a_home_without_routines_gets_no_file() {
    let dir = TempDir::new().unwrap();
    let store = RoutineStore::new(dir.path());
    assert_eq!(store.summaries().unwrap(), []);
    assert_eq!(store.claim_next(NOW).unwrap(), None);
    assert_eq!(store.at_work().unwrap(), []);
    assert_eq!(dir.path().read_dir().unwrap().count(), 0);
}

#[test]
fn a_file_of_a_newer_rho_is_left_alone() {
    let kept = kept();
    let path = kept.dir.path().join(FILE);
    Connection::open(&path)
        .unwrap()
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    let store = RoutineStore::new(kept.dir.path());
    assert!(matches!(store.summaries(), Err(StoreError::Newer(_))));
}

#[test]
fn a_problem_of_the_same_kind_began_when_the_first_did() {
    let kept = kept();
    let of = |kind, text: &str, since| RoutineProblem::new(kind, text, since);
    let server = RoutineProblemKind::McpServer;
    let environment = RoutineProblemKind::Environment;
    for (problem, expected) in [
        (
            of(server, "slow", 100).after(600),
            of(server, "slow", 100).after(600),
        ),
        (
            of(server, "down", 300).after(600),
            of(server, "down", 100).after(600),
        ),
        (of(server, "signed out", 400), of(server, "signed out", 100)),
        (of(environment, "none", 500), of(environment, "none", 500)),
    ] {
        kept.store.set_problem(&kept.id, Some(problem)).unwrap();
        assert_eq!(kept.store.get(&kept.id).unwrap().problem, Some(expected));
    }
}
