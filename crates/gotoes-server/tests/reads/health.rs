//! `GET /v1/health` through the client's `health`.

use std::sync::Arc;

use gotoes::{Health, HealthCondition, HealthReason, HealthState};
use gotoes_protocol::{HealthEntry, HealthResponse, WireName};
use time::OffsetDateTime;

use crate::support::{Wrapped, serve, within};

// Go: memorystore/health_test.go,
// TestHealth_ThenItIsOKWithNoReasonsBeforeStartWhileStartedAndAfterClose,
// through the client.
#[tokio::test]
async fn given_a_memory_store_then_the_client_reads_ok_with_no_reasons_before_start_while_started_and_after_close()
 {
    let store = Arc::new(Wrapped::new());
    let client = serve(&store).await;
    let ok = |health: HealthResponse| {
        assert_eq!(health.state, WireName::from(HealthState::Ok));
        assert_eq!(health.reasons, Vec::<HealthEntry>::new());
    };

    ok(within(client.health()).await.unwrap());
    store.store.start().expect("the store starts");
    ok(within(client.health()).await.unwrap());
    store.store.close();
    ok(within(client.health()).await.unwrap());
}

#[tokio::test]
async fn given_each_state_then_the_client_reads_it_with_its_reasons() {
    let since = OffsetDateTime::UNIX_EPOCH;
    for state in [HealthState::Ok, HealthState::Degraded, HealthState::Failed] {
        let reason = HealthReason::new(
            HealthCondition::ErasureOverdue,
            since,
            "expired quotes of table quotes are not yet erased".to_owned(),
        );
        let given = Health::new(state, vec![reason], since);
        let store = Arc::new(Wrapped {
            health: Some(given.clone()),
            ..Wrapped::new()
        });
        let client = serve(&store).await;

        let health = within(client.health()).await.unwrap();

        assert_eq!(health, HealthResponse::from(&given), "{state}");
    }
}
