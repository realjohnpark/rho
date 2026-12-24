//! The MCP servers a routine needs, through a real daemon: one that is not
//! ready keeps the routine off and its runs waiting, with nothing sent.

use pretty_assertions::assert_eq;
use rho_protocol::{
    methods::{McpSecretDelete, McpSecretSet, RoutineGet, RoutineSave, RoutineTurnOn},
    Client, ErrorCode, McpSecretDeleteParams, McpSecretSetParams, ProjectPart, RoutineCard,
    RoutineDefinition, RoutineGetParams, RoutineMcpState, RoutineProblemKind, RoutineRunState,
    RoutineSaveParams, RoutineTurnOnParams,
};
use serde_json::json;

use super::{
    mcp_reload::Probe,
    message_origins::replayed_user_messages,
    routines::{definition, id, kill, ran, run, saved_tags, show, tagged_jobs, turn_on, PROMPT},
    sessions::Sandbox,
};

async fn save(client: &Client, definition: RoutineDefinition) {
    let params = RoutineSaveParams::new(id(), definition, /*revision*/ None);
    client.request::<RoutineSave>(&params).await.unwrap();
}

/// The card, its servers started to see how they are.
async fn probed(client: &Client) -> RoutineCard {
    let params = RoutineGetParams::new(id()).probing();
    let shown = client.request::<RoutineGet>(&params).await.unwrap();
    shown.card.expect("the routine can run")
}

fn states(card: &RoutineCard) -> Vec<(&str, Option<RoutineMcpState>)> {
    let servers = card.mcp_servers.iter();
    servers.map(|s| (s.identity.as_str(), s.state)).collect()
}

/// Turns the routine on as a person who read `card`.
async fn agree(client: &Client, card: RoutineCard) -> Result<(), Option<ErrorCode>> {
    let params = RoutineTurnOnParams::new(id(), Some(card.revision));
    let turned = client.request::<RoutineTurnOn>(&params).await;
    turned.map(drop).map_err(|error| match error {
        rho_protocol::ClientError::Rpc { error, .. } => error.error_code(),
        error => panic!("{error}"),
    })
}

async fn store_secret(client: &Client) {
    let params = McpSecretSetParams::new("tickets", "TOKEN", "token-routine");
    client.request::<McpSecretSet>(&params).await.unwrap();
}

/// A sandbox whose config has server `tickets`, which reads a secret, and
/// `spare`.
fn with_servers() -> (Sandbox, Probe) {
    let sandbox = Sandbox::new();
    let probe = Probe::new(&sandbox);
    let tickets = probe.named("tickets", "env_from_secret = [\"TOKEN\"]");
    sandbox.set_config("bypass", &(tickets + &probe.named("spare", "")));
    (sandbox, probe)
}

// Covers: a routine turns on only once each server it needs is ready, and
// its card says how each is and which others its runs can use.
// Owner: daemon routines (process).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_that_is_not_ready_keeps_the_routine_off() {
    let (sandbox, _probe) = with_servers();
    let client = sandbox.start_daemon("fixed").await;
    let mut needs = definition(&sandbox, PROMPT);
    needs.mcp_servers = vec!["tickets".into(), "nowhere".into()];
    save(&client, needs.clone()).await;

    let card = probed(&client).await;
    assert_eq!(
        states(&card),
        [
            ("nowhere", Some(RoutineMcpState::NotConfigured)),
            ("tickets", Some(RoutineMcpState::NeedsSecret)),
        ]
    );
    assert!(card.mcp_servers.iter().all(|server| server.error.is_some()));
    assert_eq!(card.other_mcp_servers, ["spare"]);

    needs.mcp_servers = vec!["tickets".into()];
    let revision = Some(show(&client).await.revision);
    let params = RoutineSaveParams::new(id(), needs, revision);
    client.request::<RoutineSave>(&params).await.unwrap();
    let card = probed(&client).await;
    assert_eq!(
        agree(&client, card).await,
        Err(Some(ErrorCode::RoutineInvalid))
    );
    assert!(!show(&client).await.routine.on);

    store_secret(&client).await;
    let card = probed(&client).await;
    assert_eq!(states(&card), [("tickets", Some(RoutineMcpState::Ready))]);
    assert_eq!(agree(&client, card).await, Ok(()));
    run(&client).await.unwrap();
    ran(&sandbox, &client, RoutineRunState::Done).await;
}

// Covers: a run whose server is not ready sends no prompt and leaves no
// session, but waits, and starts by itself once the server is.
// Owner: daemon routines (process).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_run_waits_for_the_server_it_needs() {
    let (sandbox, _probe) = with_servers();
    let (daemon, client) = sandbox.spawn_daemon(sandbox.rho("fixed"), &[]).await;
    store_secret(&client).await;
    let mut needs = definition(&sandbox, PROMPT);
    needs.mcp_servers = vec!["tickets".into()];
    turn_on(&sandbox, &client, needs).await;
    let params = McpSecretDeleteParams::new("tickets", "TOKEN");
    client.request::<McpSecretDelete>(&params).await.unwrap();

    run(&client).await.unwrap();
    let held = ran(&sandbox, &client, RoutineRunState::Held).await;
    let problem = held.routine.problem.unwrap();
    assert_eq!(problem.kind, RoutineProblemKind::McpServer);
    assert_eq!(
        problem.needs_you_at, problem.since,
        "only a person stores it"
    );
    assert_eq!(held.runs[0].session, None);
    assert_eq!(tagged_jobs(&client).await, []);
    assert_eq!(saved_tags(&client).await, []);

    // A daemon looks at what stops a routine as it starts.
    store_secret(&client).await;
    kill(daemon);
    let client = sandbox.start_daemon("fixed").await;
    let done = ran(&sandbox, &client, RoutineRunState::Done).await;
    assert_eq!(done.routine.problem, None);
    let session = done.runs[0].session.clone().unwrap();
    let (_client, _, messages) = replayed_user_messages(&sandbox, &session).await;
    let texts: Vec<_> = messages.into_iter().map(|(text, _)| text).collect();
    assert_eq!(texts, [PROMPT]);
}

// Covers: reading a card runs nothing of a project nobody agreed to trust,
// also when the routine says it trusts it. Turning it on does.
// Owner: daemon routines (process).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_projects_server_starts_only_once_a_person_agreed_to_trust_it() {
    let sandbox = Sandbox::new();
    let log = sandbox.workspace.parent().unwrap().join("started.txt");
    let plugin = sandbox.workspace.join(".agents/plugins/desk");
    std::fs::create_dir_all(&plugin).unwrap();
    let schemas = "https://agent-plugins.org/schemas/1.0.0";
    let manifest = json!({
        "$schema": format!("{schemas}/plugin.schema.json"), "name": "desk", "version": "1.0.0",
    });
    let probe = Probe::new(&sandbox);
    let servers = json!({
        "$schema": format!("{schemas}/mcp.schema.json"),
        "mcpServers": {"tickets": {
            "type": "stdio", "command": "python3", "args": [probe.program(), log],
        }},
    });
    for (file, text) in [("plugin.json", manifest), ("mcp.json", servers)] {
        std::fs::write(plugin.join(file), text.to_string()).unwrap();
    }
    let client = sandbox.start_daemon("fixed").await;
    let mut needs = definition(&sandbox, PROMPT);
    needs.trust = vec![ProjectPart::Plugins];
    needs.mcp_servers = vec!["desk/tickets".into()];
    save(&client, needs).await;

    let card = probed(&client).await;
    assert_eq!(states(&card), [("desk/tickets", None)]);
    assert!(!log.exists(), "reading the card started it");

    assert_eq!(agree(&client, card).await, Ok(()));
    assert!(log.exists());
    let card = probed(&client).await;
    let ready = Some(RoutineMcpState::Ready);
    assert_eq!(states(&card), [("desk/tickets", ready)]);
}
