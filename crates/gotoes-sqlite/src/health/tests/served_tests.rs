//! The store's health through the server's health route (founder decisions
//! 105 and 115 (b)): `GET /v1/health` serves the store's `erasure_overdue`
//! as `degraded`, with 200, and `ok` again once a run succeeds. Go has no
//! `SQLite` store and no server of the protocol; the condition's rule is
//! the PostgreSQL store's (module `super`), and the route is slice B4's,
//! which writes the store's `HealthReporter::health`.

use std::sync::Arc;
use std::time::Duration;

use gotoes::{HealthCondition, HealthReporter, HealthState};
use gotoes_protocol::{HealthEntry, HealthResponse, WireName};
use gotoes_server::Server;
use gotoes_testkit::ManualClock;

use super::{held_file_store, run, set_overdue};
use crate::open::tests::temp_path::TempPath;

#[path = "../../../../gotoes-server/tests/support/serve.rs"]
mod serve;

/// How long the health route may take to answer on a loopback port: far
/// above a local answer, and well within nextest's 10 s.
const ANSWER: Duration = Duration::from_secs(2);

// Go: `TestHealth_GivenErasureRefusedForWantOfDelete_ThenWritesRefusedAtTheFirstRunAndErasureOverdueAtTheSecond_UntilARunSucceeds`
// (`health_erasure_test.go`), as module `super` ports it, read through the
// server: the condition at the second failed run, with its detail, and
// `ok` once a run succeeds.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn given_erasure_overdue_on_a_file_then_the_health_route_serves_it_until_a_run_succeeds() {
    let clock = ManualClock::default();
    let path = TempPath::new("served-health");
    let store = Arc::new(held_file_store(&clock, &path));
    let client = serve::serve_router(Server::new(Arc::clone(&store)).into_router()).await;
    set_overdue(&store, &clock);

    let served = tokio::time::timeout(ANSWER, client.health())
        .await
        .expect("an answer within its deadline")
        .expect("a health body");

    let health = store.health();
    assert_eq!(served, HealthResponse::from(&health));
    assert_eq!(served.state, WireName::from(HealthState::Degraded));
    assert_eq!(served.reasons, [HealthEntry::from(&health.reasons[0])]);
    assert_eq!(
        served.reasons[0].condition,
        WireName::from(HealthCondition::ErasureOverdue)
    );
    assert!(
        served.reasons[0]
            .detail
            .starts_with("the oldest row due for erasure was overdue by "),
        "{}",
        served.reasons[0].detail
    );
    store
        .database()
        .execute_batch("DROP TRIGGER held")
        .expect("dropped");
    clock.advance(Duration::from_mins(1));
    run(&store, &clock);
    let cleared = tokio::time::timeout(ANSWER, client.health())
        .await
        .expect("an answer within its deadline")
        .expect("a health body");
    assert_eq!(cleared.state, WireName::from(HealthState::Ok));
    assert!(cleared.reasons.is_empty());
}
