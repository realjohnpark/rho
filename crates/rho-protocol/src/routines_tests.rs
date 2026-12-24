//! Following `rho/routine/list`.

use pretty_assertions::assert_eq;

use super::*;
use crate::{RoutineService, RoutineWatch};

/// Serves the routines the test publishes.
struct RoutinesHost(tokio::sync::watch::Sender<Arc<RoutineListResponse>>);

impl Service for RoutinesHost {
    async fn status(&self) -> DaemonStatus {
        test_status()
    }

    async fn stop(&self) {}

    hosts_no_sessions!();

    nobody_uses_it!();

    fn host(&self) -> &impl HostService {
        self
    }
}

impl SettingsService for RoutinesHost {}

impl HostService for RoutinesHost {
    fn routines(&self) -> &impl RoutineService {
        self
    }
}

impl RoutineService for RoutinesHost {
    async fn watch(&self) -> Result<RoutineWatch, RpcError> {
        Ok(RoutineWatch::new(self.0.subscribe()))
    }
}

fn listing(ids: &[&str]) -> RoutineListResponse {
    let summary =
        |id: &&str| RoutineSummary::new(RoutineId::new(*id), (*id).into(), "/work".into());
    RoutineListResponse::new(ids.iter().map(summary).collect())
}

// Covers: a client that follows the routines is sent the whole list each
// time one changes, and one that read them once is sent nothing.
// Owner: protocol server routine forwarding.
#[tokio::test]
async fn a_followed_routine_list_sends_each_change_and_one_read_once_none() {
    let service = Arc::new(RoutinesHost(tokio::sync::watch::Sender::new(Arc::new(
        listing(&["a"]),
    ))));
    let connect = async || {
        let (client, server) = duplex(64 * 1024);
        let service = Arc::clone(&service);
        tokio::spawn(async move {
            serve_connection(server, &test_info(), service, std::future::pending()).await
        });
        let hello = crate::ClientHello::frontend(ClientInfo {
            name: "test".into(),
            version: "0".into(),
        });
        let (client, notifications, _) = Client::handshake(client, hello).await.unwrap();
        (client, notifications)
    };
    let list = async |client: &Client, params: RoutineListParams| {
        tokio::time::timeout(RESPONSE_DEADLINE, client.request::<RoutineList>(&params))
            .await
            .expect("the list answers within RESPONSE_DEADLINE")
            .unwrap()
    };
    let (once, mut told_once) = connect().await;
    let (following, mut told) = connect().await;
    assert_eq!(
        list(&once, RoutineListParams::default()).await,
        listing(&["a"])
    );
    assert_eq!(
        list(&following, RoutineListParams::following()).await,
        listing(&["a"])
    );

    service.0.send_replace(Arc::new(listing(&["a", "b"])));
    let changed = tokio::time::timeout(RESPONSE_DEADLINE, told.recv())
        .await
        .expect("the change arrives within RESPONSE_DEADLINE");
    assert_eq!(
        changed,
        Some(DaemonNotification::RoutinesChanged(listing(&["a", "b"])))
    );
    // Its answer comes after anything the change would have sent.
    assert_eq!(
        list(&once, RoutineListParams::default()).await,
        listing(&["a", "b"])
    );
    drop(once);
    assert_eq!(told_once.recv().await, None);
}
