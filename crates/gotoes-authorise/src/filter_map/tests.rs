//! The filter/map applied to each event a read grant selects.

use std::convert::Infallible;
use std::io;
use std::sync::Mutex;

use gotoes::{Event, EventMetadata};
use serde_json::value::RawValue;

use super::{EventFilterMap, FilterMapError, filter_map_event, filter_map_fn};
use crate::support_tests::{quote, ready};

fn json(text: &str) -> Box<RawValue> {
    RawValue::from_string(text.to_owned()).expect("the test's JSON is valid")
}

fn apply<M: EventFilterMap<str>>(
    filter_map: &M,
    event: Event,
) -> Result<Option<Event>, FilterMapError<M::Error>> {
    ready(filter_map_event(filter_map, "subscriber-a", event))
}

fn delivered(event: &Event) -> (EventMetadata, String) {
    (event.metadata.clone(), event.data.get().to_owned())
}

// Go: TestClient_GivenFilterMap_WhenEventIncludedUnchanged_ThenDeliversOriginalEvent
// (authorise/filter_map_test.go).
#[test]
fn given_a_filter_map_that_keeps_the_event_unchanged_then_the_original_is_delivered() {
    let want = quote(1, "carrier:north", r#"{"price":"12.50"}"#, None);
    let keep = filter_map_fn(|subscriber: &str, _, data| {
        assert_eq!(subscriber, "subscriber-a");
        std::future::ready(Ok::<_, Infallible>(Some(data)))
    });
    let got = apply(&keep, want.clone()).expect("the callback does not fail");
    assert_eq!(got.as_ref().map(delivered), Some(delivered(&want)));
}

// Go: TestClient_GivenFilterMapDrop_WhenReading_ThenSkipsDroppedEvent
// (authorise/filter_map_test.go).
#[test]
fn given_a_filter_map_that_leaves_an_event_out_then_none_is_delivered_for_it() {
    let drop_first = filter_map_fn(|_: &str, metadata: &EventMetadata, data| {
        let first = metadata.seq.get() == 1;
        std::future::ready(Ok::<_, Infallible>((!first).then_some(data)))
    });
    let dropped = apply(&drop_first, quote(1, "carrier:north", r#""drop""#, None));
    assert!(matches!(dropped, Ok(None)), "{dropped:?}");
    let kept = quote(2, "carrier:north", r#""keep""#, None);
    let got = apply(&drop_first, kept.clone()).expect("the callback does not fail");
    assert_eq!(got.as_ref().map(delivered), Some(delivered(&kept)));
}

// Go: TestClient_GivenFilterMapTransformation_WhenReading_ThenDeliversChangedDataWithOriginalMetadata
// (authorise/filter_map_test.go).
#[test]
fn given_a_filter_map_that_replaces_the_data_then_it_is_delivered_with_the_original_metadata() {
    let private = quote(1, "carrier:north", r#""private""#, None);
    let redact = filter_map_fn(|_: &str, _, _| {
        std::future::ready(Ok::<_, Infallible>(Some(json(r#""redacted""#))))
    });
    let got = apply(&redact, private.clone()).expect("the callback does not fail");
    let got = got.expect("the event is kept");
    assert_eq!(got.metadata, private.metadata);
    assert_eq!(got.data.get(), r#""redacted""#);
}

// Go: TestClient_GivenFilterMapReadsNestedMetadataWithoutChangingIt_WhenReading_ThenDeliversTheEvent
// (authorise/filter_map_isolation_test.go). The callback is given the
// metadata the event was read with, its erasure time included; Go's
// refusals of a callback that changes it are compile_fail examples on
// `EventFilterMap`, since no such callback can be written.
#[test]
fn given_a_filter_map_that_reads_the_erasure_time_then_it_sees_the_stored_one() {
    let stored = quote(7, "carrier:north", r#""one""#, Some("2026-12-01T12:00:00Z"));
    let seen = Mutex::new(None);
    let read = filter_map_fn(|_: &str, metadata: &EventMetadata, _| {
        *seen.lock().expect("no test thread panicked") = Some(metadata.clone());
        let expires = metadata
            .erasure
            .as_ref()
            .and_then(|erasure| erasure.expires_at);
        let keep = expires == Some(time::macros::datetime!(2026-12-01 12:00 UTC));
        std::future::ready(Ok::<_, Infallible>(keep.then(|| json(r#""redacted""#))))
    });
    let got = apply(&read, stored.clone()).expect("the callback does not fail");
    let got = got.expect("the stored erasure time is the one seen");
    assert_eq!(got.metadata, stored.metadata);
    assert_eq!(got.data.get(), r#""redacted""#);
    let seen = seen.into_inner().expect("no test thread panicked");
    assert_eq!(seen, Some(stored.metadata));
}

// Go: TestClient_GivenFilterMapError_WhenReading_ThenTerminatesWithCallbackError
// (authorise/filter_map_test.go), the per-event part: the read fails
// with the callback's error, wrapped as Go wraps it. Ending the stream
// after it is the client's stream adapter.
#[test]
fn given_a_filter_map_that_fails_then_the_read_fails_with_its_error_as_source() {
    let unavailable = filter_map_fn(|_: &str, _, _| {
        std::future::ready(Err::<Option<Box<RawValue>>, _>(io::Error::other(
            "redaction service unavailable",
        )))
    });
    let failure = apply(&unavailable, quote(1, "carrier:north", "1", None));
    let failure = failure.expect_err("the callback fails");
    assert_eq!(
        failure.to_string(),
        "event filter/map failed: redaction service unavailable"
    );
    let source = std::error::Error::source(&failure).expect("the callback's error");
    assert_eq!(source.to_string(), "redaction service unavailable");
    assert_eq!(failure.0.kind(), io::ErrorKind::Other);
}

/// A filter/map written as a type, whose `async fn` borrows its arguments.
struct OwnQuotesOnly;

impl EventFilterMap<str> for OwnQuotesOnly {
    type Error = Infallible;

    async fn filter_map(
        &self,
        carrier: &str,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> Result<Option<Box<RawValue>>, Infallible> {
        Ok((metadata.owner == carrier).then_some(data))
    }
}

#[test]
fn given_a_filter_map_type_then_it_is_given_the_subscriber_and_the_metadata() {
    let own = ready(filter_map_event(
        &OwnQuotesOnly,
        "carrier:north",
        quote(1, "carrier:north", "1", None),
    ));
    assert!(matches!(own, Ok(Some(_))), "{own:?}");
    let other = ready(filter_map_event(
        &OwnQuotesOnly,
        "carrier:south",
        quote(1, "carrier:north", "1", None),
    ));
    assert!(matches!(other, Ok(None)), "{other:?}");
}

#[test]
fn given_an_adapted_closure_then_its_debug_names_the_adapter() {
    let keep =
        filter_map_fn(|_: &str, _, data| std::future::ready(Ok::<_, Infallible>(Some(data))));
    assert_eq!(format!("{keep:?}"), "FilterMapFn { .. }");
}
