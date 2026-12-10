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
