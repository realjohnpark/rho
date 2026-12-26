use pretty_assertions::assert_eq;
use rho_sdk::UserInput;
use tempfile::TempDir;

use std::{path::Path, sync::Arc, time::Duration};

use super::*;
use crate::app::{
    bot::{test_support::Fake, AskedTurn, Asker},
    daemon_host::{
        jobs::{JobRegistry, JobStore},
        sessions::{
            marks,
            reopen::parse_session,
            start::{Entered, StartedTurn},
            suggestion::PersonTurn,
            test_sessions::{insert, isolated_delete_home, load, opened_waking, Load},
            turn::TurnInput,
            LoadedSession, OpenWith,
        },
    },
    prompt_content::Prompt,
    pull_requests::ScriptedForge,
};
use crate::{
    caller_context::CallerContext,
    daemon::Ending,
    session::{session_root_in, Session as StoredSession},
};

// Covers: a request paid for a next message suggested in the bot's chat,
// which shows none
// Owner: daemon suggestion
#[tokio::test]
async fn no_next_message_is_suggested_in_the_chat() {
    let mut suggested = Vec::new();
    for is_chat in [false, true] {
        let (root, home) = (TempDir::new().unwrap(), TempDir::new().unwrap());
        let fake = Fake::start().await;
        let bots = fake.in_channel().await;
        let jobs = Arc::new(JobRegistry::open(JobStore::open(home.path()).unwrap()));
        let sessions = Sessions::with_bot(jobs, home.path(), ScriptedForge::new(), bots.clone());
        let session = opened_waking(&sessions, &root).await;
        bots.set_chat(&session.id).unwrap();
        let bot = bots.session_in(BotPlace::Chat, &session.id);
        let session = insert(
            &sessions,
            LoadedSession {
                bot: is_chat.then_some(bot),
                ..session
            },
        );
        let with = OpenWith::of_open(&session, CallerContext::ROOT);
        let by = Some(wire::PromptedBy::Person);
        let started = sessions.start_turn(&session, &mut session.turn(), &with, None, None, by);
        let Ok(Entered::Started(StartedTurn { id, .. })) = started else {
            panic!("the idle session starts a turn")
        };
        let input = TurnInput::Prompt {
            input: Prompt {
                person: UserInput::text("hi"),
                context: Default::default(),
            },
            author: wire::PromptAuthor::Person,
            sender: marks::Sender::Person,
            admitted: rho_sdk::provider::PersistentReasoningTurn::start(),
            written_by: None,
            user_key: None,
            asker: Asker::Owner,
        };
        suggested.push(PersonTurn::started(&session, &id, &input).is_some());
    }
    assert_eq!(suggested, [true, false]);
}

/// Saves a session elsewhere that the index has yet to find, so that a look
/// through all sessions writes there.
fn save_unindexed(home: &Path, id: &str) {
    let root = session_root_in(home);
    let elsewhere = home.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let saved = StoredSession::create_in_root_with_agent(&root, &elsewhere, "any", "any").unwrap();
    let folder = saved.path().parent().unwrap();
    let name = folder.file_name().unwrap().to_str().unwrap();
    let copy = folder.with_file_name(name.replace(saved.id(), id));
    std::fs::create_dir(&copy).unwrap();
    let said = std::fs::read_to_string(saved.path()).unwrap();
    let transcript = copy.join(saved.path().file_name().unwrap());
    std::fs::write(transcript, said.replace(saved.id(), id)).unwrap();
}

// Covers: each opening of the chat that looks through every saved session, or
// saves its title once more; and one that skips so much that a new name, or
// that of a chat that was opened before it had a file, is never saved
// Owner: daemon bot chat
#[test]
fn a_chat_that_is_loaded_and_named_opens_without_the_index() {
    let Some(home) = isolated_delete_home() else {
        return;
    };
    let config = r#"
        [model]
        provider = "fake"
        model = "m"
        auth = "none"
        [behavior]
        provider_max_retries = 0
        [providers.custom.fake]
        base_url = "http://127.0.0.1:9/v1"
    "#;
    std::fs::write(home.join("config.toml"), config).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let fake = Fake::start_in(home.clone()).await;
        let bots = fake.bots();
        bots.add("Pip", Default::default()).unwrap();
        let jobs = Arc::new(JobRegistry::open(JobStore::open(&home).unwrap()));
        let sessions = Sessions::with_bot(jobs, &home, ScriptedForge::new(), bots.clone());
        save_unindexed(&home, "first");
        let index = session_root_in(&home).join("index.sqlite3");
        let index = rusqlite::Connection::open(index).unwrap();
        // Another once anyone else wrote there.
        let version = || -> i64 {
            let version = index.pragma_query_value(None, "data_version", |row| row.get(0));
            version.unwrap()
        };
        let open = async || {
            let id = parse_session(&sessions.open_bot_chat(&bots).await.unwrap()).unwrap();
            sessions.loaded().get(&id).cloned().unwrap()
        };

        let before = version();
        let chat = open().await;
        assert!(Arc::ptr_eq(&chat, &open().await));
        assert_eq!(version(), before, "a new chat, opened twice");
        assert_eq!(chat.feed.title().as_deref(), Some("Pip"));
        bots.set(Some("Pop"), None).unwrap();
        sessions.name_bot_chat(&bots).await;
        assert_eq!(chat.feed.title().as_deref(), Some("Pop"));

        // Nothing was said in it, so it goes, and its place is free.
        const GRACE: Duration = Duration::from_secs(60);
        sessions.sweep(GRACE).await;
        tokio::time::pause();
        tokio::time::advance(GRACE).await;
        tokio::time::resume();
        sessions.sweep(GRACE).await;
        assert_eq!(bots.chat(), Ok(None));
        let chat = open().await;
        assert_eq!(version(), before, "after a discard");

        let asked = AskedTurn {
            prompt: "hi".to_owned(),
            origin: wire::MessageOrigin::session(
                wire::SessionId::new("someone"),
                /*title*/ None,
            ),
        };
        let turn =
            sessions.start_bot_turn(&chat, Asker::Other, /*key*/ None, || Ok(Some(asked)));
        let (turn, _) = turn.unwrap().unwrap();
        turn.await.unwrap();
        for name in ["Pop", "Pup"] {
            bots.set(Some(name), None).unwrap();
            open().await;
            let saved = StoredSession::title(&chat.workspace, chat.id.as_str()).unwrap();
            assert_eq!(saved.as_deref(), Some(name));
        }
        save_unindexed(&home, "second");
        let before = version();
        open().await;
        assert_eq!(version(), before, "a saved chat");
    });
}

// Covers: the next daemon told of a chat that nobody can attach to
// Owner: daemon session teardown
#[tokio::test]
async fn a_chat_that_saved_nothing_is_none_after_a_stop() {
    let root = TempDir::new().unwrap();
    let fake = Fake::start().await;
    let home = fake.home();
    let bots = fake.bots();
    bots.add("Pip", Default::default()).unwrap();
    let jobs = Arc::new(JobRegistry::open(JobStore::open(home).unwrap()));
    let sessions = Sessions::with_bot(jobs, home, ScriptedForge::new(), bots.clone());
    let chat = load(&sessions, &root, Load::Unsaved).await;
    bots.set_chat(&chat.id).unwrap();
    sessions
        .stop(Ending::Restart, tokio::time::Instant::now())
        .await;
    assert_eq!(fake.bots().chat(), Ok(None));
}
