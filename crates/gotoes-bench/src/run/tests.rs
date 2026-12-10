//! A round of every case: the lines written, the stores made and the
//! calls each case makes.

use std::sync::{Arc, Mutex};

use super::{Plan, Transport, run_all, run_store, write_lines};
use crate::error::BenchError;
use crate::round_tests::{assert_round, lines};
use crate::stats::Summary;
use crate::test_store_tests::{Call, TestStore};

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

#[test]
fn given_a_summary_then_its_line_names_the_case_and_holds_each_figure_in_its_field() {
    let summary = Summary {
        count: 7,
        median: -3,
        p90: 11,
        p99: 13,
        max: 17,
    };
    let mut out = Vec::new();
    write_lines(
        &mut out,
        "postgres",
        Transport::Http,
        &[("live-10-last".to_owned(), summary)],
    )
    .expect("written");
    assert_eq!(
        String::from_utf8(out).expect("UTF-8"),
        concat!(
            r#"{"case":"live-10-last","count":7,"harness":"rust","max_ns":17,"#,
            r#""median_ns":-3,"p90_ns":11,"p99_ns":13,"store":"postgres","transport":"embedded"}"#,
            "\n"
        )
        .replace(r#""transport":"embedded""#, r#""transport":"http""#)
    );
}

/// The calls one store records.
type Calls = Arc<Mutex<Vec<Call>>>;

/// The calls made to each store a round on test stores makes, in the
/// order the stores were made.
async fn calls_of_a_round(plan: Plan) -> Vec<Vec<Call>> {
    let stores: Arc<Mutex<Vec<Calls>>> = Arc::default();
    let make = {
        let stores = Arc::clone(&stores);
        move || {
            let store = TestStore::new();
            stores
                .lock()
                .expect("not poisoned")
                .push(Arc::clone(&store.calls));
            std::future::ready(Ok::<_, BenchError>(store))
        }
    };
    let mut out = Vec::new();
    run_store("test", make, plan, &mut out)
        .await
        .expect("a round");
    assert_eq!(lines(&out).len(), 12);
    let stores = stores.lock().expect("not poisoned");
    stores
        .iter()
        .map(|calls| calls.lock().expect("not poisoned").clone())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn given_a_round_then_each_case_has_a_new_store_and_makes_its_own_calls_through_its_transport()
 {
    let plan = Plan {
        appends: 3,
        deliveries: 2,
        warmup: 2,
    };
    let stores = calls_of_a_round(plan).await;
    assert_eq!(stores.len(), 10, "a new store for each case");
    let embedded = Call {
        batch: None,
        id_given: Some(false),
    };
    // The server's append route appends one event as a batch of one.
    let served = Call {
        batch: Some(1),
        id_given: None,
    };
    let batch = |size| Call {
        batch: Some(size),
        id_given: None,
    };
    for (index, single) in [(0, embedded), (5, served)] {
        let cases = &stores[index..index + 5];
        // Appends: the warm-up and the counted calls.
        assert_eq!(cases[0], [single; 5]);
        assert_eq!(cases[1], [batch(10); 5]);
        assert_eq!(cases[2], [batch(100); 5]);
        // Live: the warm-up, the counted events and the last.
        assert_eq!(cases[3], [single; 5]);
        assert_eq!(cases[4], [single; 5]);
    }
}
