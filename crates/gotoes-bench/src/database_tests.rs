//! A round of every case on PostgreSQL, embedded and served, on the run's
//! cluster, which `scripts/test-postgres` starts for tests in a module
//! named `database_tests` (`FACTORY.md`, "Tests that need PostgreSQL").

use crate::options::parse;
use crate::round_tests::{assert_round, lines};
use crate::run::{Plan, run_all};

fn required_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is not set: run the tests with cargo nextest, whose setup script starts PostgreSQL")
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_postgres_then_a_round_measures_every_case_on_it_after_the_memory_store() {
    let options = parse([
        "--postgres-host".to_owned(),
        required_env("GOTOES_TEST_PGHOST"),
        "--postgres-port".to_owned(),
        required_env("GOTOES_TEST_PGPORT"),
        "--postgres-user".to_owned(),
        required_env("GOTOES_TEST_PGUSER"),
    ])
    .expect("options");
    let plan = Plan {
        appends: 3,
        deliveries: 2,
        warmup: 1,
    };
    let mut out = Vec::new();
    run_all(plan, options.postgres.as_ref(), &mut out)
        .await
        .expect("a round");
    assert_round(
        &lines(&out),
        &[
            ("memory", "embedded"),
            ("memory", "http"),
            ("postgres", "embedded"),
            ("postgres", "http"),
        ],
        3,
        2,
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_postgres_store_shut_then_its_live_queries_are_refused() {
    use std::future::poll_fn;
    use std::pin::pin;
    use std::time::Duration;

    use futures_core::Stream;
    use gotoes::{Delivery, EventStore, QueryOptions, Start};

    use crate::targets::{Shut, postgres_store};

    let options = parse([
        "--postgres-host".to_owned(),
        required_env("GOTOES_TEST_PGHOST"),
        "--postgres-port".to_owned(),
        required_env("GOTOES_TEST_PGPORT"),
        "--postgres-user".to_owned(),
        required_env("GOTOES_TEST_PGUSER"),
    ])
    .expect("options");
    let config = options.postgres.expect("a cluster");
    let store = postgres_store(&config).await.expect("a started store");
    store.shut().await.expect("shut");
    let live = QueryOptions::default()
        .with_start(Start::Now)
        .with_delivery(Delivery::Live);
    let mut events = pin!(store.query_events(Vec::new(), live).await);
    // A closed store answers at once; 2 s is far above that and below the
    // 10 s at which nextest stops a test.
    let first = tokio::time::timeout(
        Duration::from_secs(2),
        poll_fn(|context| events.as_mut().poll_next(context)),
    )
    .await
    .expect("an answer within 2 s");
    assert!(matches!(first, Some(Err(_))), "{first:?}");
}
