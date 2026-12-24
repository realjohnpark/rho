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

#[test]
fn the_card_shows_how_each_server_is_and_what_else_its_runs_can_use() {
    let mut terms = RoutineTerms::new(
        "/work".into(),
        RoutineTask::prompt("look"),
        "triager".into(),
        rho_protocol::PermissionMode::Plan,
    );
    terms.mcp_servers = vec!["mail".into(), "tickets".into()];
    let mut card = RoutineCard::new("1".into(), terms);
    let mut mail = RoutineMcpServer::new("mail");
    mail.state = Some(RoutineMcpState::Ready);
    let mut tickets = RoutineMcpServer::new("tickets");
    tickets.state = Some(RoutineMcpState::Failed);
    tickets.error = Some("it exited\u{1b}[2J".into());
    card.mcp_servers = vec![mail, tickets];
    card.other_mcp_servers = vec!["search".into()];
    let text = card_text(&card);
    for shown in ["mail: ready", "tickets: it exited", "search"] {
        assert!(text.contains(shown), "{shown} is not in:\n{text}");
    }
    assert!(!text.contains('\u{1b}'), "{text:?}");
}
