//! The endpoint's state, the refusal it gives while down, and which
//! failures of its checks mean it could not be reached.

use std::time::{Duration, Instant};

use time::macros::datetime;

use super::{Endpoint, is_unreachable_start};
use crate::error::primary::Purpose;
use crate::error::read::ReadFailure;
use crate::reader_problem::Timestamp;
use crate::{ReadError, StartError, TableName};

fn table() -> TableName {
    TableName::try_from("missed_events".to_owned()).expect("a table name")
}

/// 2026-10-16 12:00 UTC, as Go's tests, `seconds` later.
fn at(seconds: u64) -> Timestamp {
    Timestamp {
        wall: datetime!(2026-10-16 12:00 UTC) + Duration::from_secs(seconds),
        monotonic: Instant::now(),
    }
}

/// A check that could not get a connection: `message` as an I/O error of
/// `kind`.
fn unreachable(kind: std::io::ErrorKind, message: &str) -> StartError {
    StartError::Check {
        table_name: table(),
        source: ReadError::connection(
            "checking whether table missed_events exists",
            std::io::Error::new(kind, message.to_owned()),
        ),
    }
}

fn missing() -> StartError {
    StartError::TableMissing {
        table_name: table(),
    }
}

/// The endpoint's refusal of a read only the primary serves.
fn refusal_text(endpoint: &Endpoint) -> String {
    endpoint
        .refusal(Purpose::PrimaryRead, &table())
        .expect_err("refused")
        .to_string()
}

const UNAVAILABLE: &str =
    "the read must be served by the primary, and the store has none it can use";

// Go: TestPrimaryDownError_GivenAPrimaryThatCannotBeReached_ThenItSaysSo.
#[test]
fn given_a_primary_that_cannot_be_reached_then_its_refusal_says_so() {
    let endpoint = Endpoint::default();
    endpoint.mark_down(
        unreachable(std::io::ErrorKind::ConnectionRefused, "connection refused"),
        at(0),
    );
    assert_eq!(
        refusal_text(&endpoint),
        format!(
            "postgresstore: on the store on missed_events, endpoint primary cannot be reached (down since 2026-10-16T12:00:00Z: postgresstore: on endpoint primary: checking whether table missed_events exists: connection refused): {UNAVAILABLE}"
        )
    );
}

// Go: TestPrimaryDownError_GivenAPrimaryThatAnsweredAndFailedACheck_ThenItSaysSo.
#[test]
fn given_a_primary_that_answered_and_failed_a_check_then_its_refusal_says_so() {
    let endpoint = Endpoint::default();
    endpoint.mark_check_failed(missing(), at(0));
    assert_eq!(
        refusal_text(&endpoint),
        format!(
            "postgresstore: on the store on missed_events, endpoint primary answered and failed a check (down since 2026-10-16T12:00:00Z: postgresstore: on endpoint primary: table missed_events does not exist; run ApplySchema): {UNAVAILABLE}"
        )
    );
}

// Go: TestMarkDown_GivenAnEndpointThatFailedACheck_WhenItThenCannotBeReached_ThenItIsUnreachableAgain.
#[test]
fn given_an_endpoint_that_failed_a_check_when_it_then_cannot_be_reached_then_it_is_unreachable_again_since_the_first()
 {
    let endpoint = Endpoint::default();
    endpoint.mark_check_failed(missing(), at(0));
    endpoint.mark_down(
        unreachable(std::io::ErrorKind::ConnectionRefused, "connection refused"),
        at(1),
    );
    let text = refusal_text(&endpoint);
    assert!(
        text.contains("endpoint primary cannot be reached (down since 2026-10-16T12:00:00Z: postgresstore: on endpoint primary: checking whether table missed_events exists: connection refused)"),
        "{text}"
    );
}

// Go has none: the purposes' texts, and the refusal's kind and source.
#[test]
fn given_each_purpose_then_the_refusal_begins_with_go_s_text_and_its_kind_is_primary_unavailable() {
    use gotoes::{StoreError, StoreErrorKind};
    let endpoint = Endpoint::default();
    endpoint.mark_down(missing(), at(0));
    let seq = gotoes::Seq::try_from(7).expect("a sequence");
    let cases = [
        (
            Purpose::Write("AddEvent"),
            "postgresstore: AddEvent: postgresstore: on the store",
        ),
        (
            Purpose::Query,
            "postgresstore: no endpoint is up to serve the query: postgresstore: on the store",
        ),
        (
            Purpose::Wait(seq),
            "postgresstore: no endpoint is up to wait for sequence 7 on: postgresstore: on the store",
        ),
        (Purpose::PrimaryRead, "postgresstore: on the store"),
    ];
    for (purpose, begins) in cases {
        let refused = endpoint.refusal(purpose, &table()).expect_err("refused");
        assert!(refused.to_string().starts_with(begins), "{refused}");
        assert_eq!(refused.kind(), StoreErrorKind::PrimaryUnavailable);
        let source = std::error::Error::source(&refused).expect("the cause");
        assert_eq!(source.to_string(), missing().to_string());
    }
}

// Go has none: the state's moves.
#[tokio::test]
async fn given_an_endpoint_down_when_it_is_marked_up_then_it_is_up_and_a_wait_for_it_returns() {
    let endpoint = Endpoint::default();
    assert!(endpoint.is_up());
    assert!(endpoint.refusal(Purpose::Query, &table()).is_ok());
    endpoint.mark_down(missing(), at(0));
    endpoint.mark_check_failed(missing(), at(5));
    let down = endpoint.down().expect("down");
    assert_eq!(down.since.wall, at(0).wall);
    assert!(down.check_failed);
    let waiting = endpoint.await_up();
    tokio::pin!(waiting);
    assert!(
        tokio::time::timeout(Duration::from_millis(20), &mut waiting)
            .await
            .is_err(),
        "the wait returned while the endpoint is down"
    );
    endpoint.mark_up();
    assert!(endpoint.is_up());
    assert!(endpoint.down().is_none());
    tokio::time::timeout(Duration::from_secs(1), waiting)
        .await
        .expect("the wait returns once the endpoint is up");
}

// Go: claimCheck and releaseCheck.
#[tokio::test]
async fn given_a_check_in_flight_then_another_is_not_claimed_until_it_ends() {
    let endpoint = Endpoint::default();
    let (release, released) = tokio::sync::oneshot::channel::<()>();
    let running = tokio::spawn(async move {
        let _ = released.await;
    });
    assert!(endpoint.claim_check(|| running.abort_handle()));
    assert!(!endpoint.claim_check(|| unreachable!("a second check is not started")));
    release.send(()).expect("release the check");
    running.await.expect("the check ends");
    assert!(endpoint.claim_check(|| tokio::spawn(async {}).abort_handle()));
}

// Go has none: `close` stops the check in flight and every later one, so
// that a reconnect still running when the store closes sends none.
#[tokio::test]
async fn given_a_check_in_flight_when_checks_are_closed_then_it_is_aborted_and_no_other_is_claimed()
{
    let endpoint = Endpoint::default();
    let running = tokio::spawn(std::future::pending::<()>());
    assert!(endpoint.claim_check(|| running.abort_handle()));
    endpoint.close_checks();
    let ended = running.await.expect_err("the check is aborted");
    assert!(ended.is_cancelled());
    assert!(!endpoint.claim_check(|| unreachable!("no check after close")));
}

// Go: isUnreachable on the errors of a check.
#[test]
fn given_each_failure_of_a_check_then_only_those_that_did_not_reach_the_endpoint_are_unreachable() {
    let no_reply = StartError::Check {
        table_name: table(),
        source: ReadError::new(ReadFailure::NoReply {
            deadline: Duration::from_secs(10),
        }),
    };
    assert!(is_unreachable_start(&no_reply));
    for kind in [
        std::io::ErrorKind::ConnectionRefused,
        std::io::ErrorKind::ConnectionReset,
        std::io::ErrorKind::TimedOut,
        std::io::ErrorKind::Other,
    ] {
        assert!(
            is_unreachable_start(&unreachable(kind, "failed")),
            "{kind:?}"
        );
    }
    let role = StartError::ServerRole {
        table_name: table(),
        source: ReadError::connection("", std::io::Error::other("reset")),
    };
    assert!(is_unreachable_start(&role));
    assert!(!is_unreachable_start(&missing()));
    let differs = StartError::TableDiffers {
        table_name: table(),
        differences: vec!["column seq differs".to_owned()],
    };
    assert!(!is_unreachable_start(&differs));
    let scan = StartError::Check {
        table_name: table(),
        source: ReadError::scan("", Box::new(std::fmt::Error)),
    };
    assert!(!is_unreachable_start(&scan));
}

// Go: isUnreachable takes the check's deadline passing while it waits for
// a connection as unreachable; here that is the pool's own time-out.
#[test]
fn given_the_pools_time_out_then_the_endpoint_is_unreachable() {
    use deadpool_postgres::{PoolError, TimeoutType};
    for timeout in [TimeoutType::Create, TimeoutType::Wait] {
        let error = StartError::Check {
            table_name: table(),
            source: ReadError::connection(
                "checking whether table missed_events exists",
                PoolError::Timeout(timeout),
            ),
        };
        assert!(is_unreachable_start(&error), "{timeout:?}");
    }
}
