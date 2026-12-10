//! A round of every case on the memory store, embedded and served.

use super::{Plan, run_all};
use crate::round_tests::{assert_round, lines};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_no_postgres_then_a_round_measures_every_case_on_the_memory_store_embedded_then_served()
 {
    let plan = Plan {
        appends: 4,
        deliveries: 3,
        warmup: 1,
    };
    let mut out = Vec::new();
    run_all(plan, None, &mut out).await.expect("a round");
    assert_round(
        &lines(&out),
        &[("memory", "embedded"), ("memory", "http")],
        4,
        3,
    );
}
