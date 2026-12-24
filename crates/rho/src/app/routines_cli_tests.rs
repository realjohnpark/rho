//! Covers: the card shows all a person agrees to, and nothing in it can hide
//! the rest.
//! Owner: `routines_cli`.

use super::*;

#[test]
fn the_card_shows_every_term_and_no_control_character() {
    let mut terms = RoutineTerms::new(
        "/work/\u{1b}[2J".into(),
        RoutineTask::prompt("first\r\nsecond \u{202e}\u{1b}[1A"),
        "triager".into(),
        rho_protocol::PermissionMode::Bypass,
    );
    terms.worktree = true;
    terms.agent_definition = Some("its own words".into());
    terms.workflow_definition = Some("a source".into());
    terms.trust = vec![ProjectPart::Hooks];
    let text = terms_text(&terms);
    for shown in [
        "/work/",
        "worktree",
        "triager",
        "without asking",
        "hooks",
        "first",
        "second",
        "its own words",
        "a source",
    ] {
        assert!(text.contains(shown), "{shown} is not in:\n{text}");
    }
    let steers = |c: char| (c.is_control() && c != '\n') || c == '\u{202e}';
    assert!(!text.contains(steers), "{text:?}");
}
