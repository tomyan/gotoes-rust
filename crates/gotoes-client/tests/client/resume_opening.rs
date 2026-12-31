//! A resume after an opening that needed retries (founder decision 87):
//! the opening's waits do not carry over to the resume. Go's client does
//! not resume, so no Go test is ported here.

use std::time::Duration;

use gotoes::{EventStore, QueryOptions};
use gotoes_client::Settings;
use http::StatusCode;

use crate::historical_support::{read, response};
use crate::support::{Server, Step, Within};

/// A bound the wait before the first resume after the opening stays
/// under: the first wait is 100 ms, and the opening's three retries left
/// the next at 800 ms.
const FIRST_RESUME_WAIT: Duration = Duration::from_millis(150);

// New: the waits start again at 100 ms once the response has opened
// (adversary, slice Q1, N2).
#[tokio::test(start_paused = true)]
async fn given_an_opening_that_needed_retries_then_the_first_resume_waits_the_first_wait() {
    let unavailable = || Step::Reply(StatusCode::SERVICE_UNAVAILABLE, "{}");
    let server = Server::start(vec![
        unavailable(),
        unavailable(),
        unavailable(),
        response(&[], false),
        response(&[1], true),
    ])
    .await;
    // The opening waits 100, 200 and 400 ms: more than the test client's
    // deadline.
    let settings = Settings::default().with_retry_deadline(Duration::from_secs(2));
    let mut stream = server
        .client()
        .with_settings(settings)
        .query_events(Vec::new(), QueryOptions::default())
        .within()
        .await;
    assert_eq!(read(&mut stream).await.expect("read"), [1]);
    let received = server.received();
    assert_eq!(received.len(), 5);
    let waited = received[4].at - received[3].at;
    assert!(waited >= Duration::from_millis(100), "{waited:?}");
    assert!(waited < FIRST_RESUME_WAIT, "{waited:?}");
}
