//! The stream route on an authorised server: the caller's events only,
//! the filter/map's data, the refusals before the 200, and a start frame
//! found under the read scope. Ported from Go's
//! `sse/handler_authorisation_test.go` at `d9c89c7`; the start frame is
//! the protocol's (`TIDY.md`, "2026-12-05, slice B3", item 1, and
//! "2026-12-07, slice C3", item 5).

use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use gotoes::{EventMetadata, Filter, Owners};
use gotoes_authorise::EventFilterMap;
use http::StatusCode;
use serde_json::value::RawValue;

use super::super::authorised_support_tests::{
    Denied, FeedOrigin, Granting, OwnMapped, OwnScope, REDACTED, Redacting, authorised_router,
    own_router,
};
use super::support_tests::{Spy, stream_as};
use crate::authorisation::UNAUTHENTICATED;

/// The router over `store` with the carrier's own events through
/// `filter_map`.
fn mapped<M: EventFilterMap<String> + Clone + 'static>(
    store: &Arc<Spy>,
    filter_map: M,
) -> axum::Router {
    let resolved = Arc::new(AtomicUsize::new(0));
    authorised_router(
        store,
        OwnMapped {
            filter_map,
            resolved,
        },
        OwnScope,
        FeedOrigin,
    )
}

/// A filter/map that keeps only the events from its first sequence to its
/// second.
#[derive(Clone, Copy)]
struct KeepBetween(i64, i64);

impl EventFilterMap<String> for KeepBetween {
    type Error = Denied;

    async fn filter_map(
        &self,
        _: &String,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> Result<Option<Box<RawValue>>, Denied> {
        Ok((self.0..=self.1)
            .contains(&metadata.seq.get())
            .then_some(data))
    }
}

/// A filter/map that keeps only the event at its sequence.
#[derive(Clone, Copy)]
struct KeepOnly(i64);

impl EventFilterMap<String> for KeepOnly {
    type Error = Denied;

    async fn filter_map(
        &self,
        _: &String,
        metadata: &EventMetadata,
        data: Box<RawValue>,
    ) -> Result<Option<Box<RawValue>>, Denied> {
        Ok((metadata.seq.get() == self.0).then_some(data))
    }
}

// Go: TestHandler_GivenOwnerScopedGrant_WhenSharedStoreStreams_ThenOnlyGrantedOwnerIsDelivered.
#[tokio::test]
async fn given_an_owner_scoped_grant_when_a_shared_store_streams_then_only_its_events_are_delivered()
 {
    let store = Spy::started();
    let north_one = store.quote("north", "a-one").await;
    store.quote("south", "b-one").await;
    let north_two = store.quote("north", "a-two").await;
    let (router, _) = own_router(&store);
    let mut opened = stream_as(&router, "{}", None, Some("north")).await;
    assert_eq!(opened.status, StatusCode::OK);
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let first = opened.frame_past_heartbeats().await.expect("a frame");
    let second = opened.frame_past_heartbeats().await.expect("a frame");
    assert!(first.starts_with(&format!("id: {north_one}\n")), "{first}");
    assert!(first.contains(r#""carrier":"a-one""#), "{first}");
    assert!(
        second.starts_with(&format!("id: {north_two}\n")),
        "{second}"
    );
    assert!(!format!("{first}{second}").contains("b-one"));
    assert_eq!(
        store.filters()[0],
        [Filter::default().with_owners(Owners::Only(vec!["north".to_owned()]))]
    );
}

// Go: TestHandler_GivenGrantFilterMap_WhenEventIsDelivered_ThenUsesMappedData.
#[tokio::test]
async fn given_a_filter_map_when_an_event_is_delivered_then_the_frame_holds_its_data() {
    let store = Spy::started();
    store.quote("north", "private").await;
    let router = mapped(&store, Redacting::default());
    let mut opened = stream_as(&router, "{}", None, Some("north")).await;
    opened.frame().await;
    let frame = opened.frame_past_heartbeats().await.expect("a frame");
    assert!(frame.contains(&format!(r#""data":{REDACTED}"#)), "{frame}");
    assert!(!frame.contains("private"), "{frame}");
}

// Go: TestHandler_GivenUnauthenticatedRequest_WhenSubscriberConnects_ThenRejectsBeforeResolvingScopeOrQuerying.
#[tokio::test]
async fn given_no_caller_when_connecting_then_it_is_refused_before_the_scope_the_header_or_a_query()
{
    let store = Spy::started();
    let (router, read) = own_router(&store);
    for last_event_id in [None, Some("not-a-sequence")] {
        let opened = stream_as(&router, "{}", last_event_id, None).await;
        assert_eq!(opened.status, StatusCode::UNAUTHORIZED);
        let body = opened.error_body().await;
        assert_eq!(body["error"]["kind"], "unauthenticated");
        assert_eq!(body["error"]["message"], UNAUTHENTICATED);
    }
    assert_eq!(read.resolutions(), 0);
    assert!(store.queries().is_empty());
}

// Go: TestHandler_GivenInvalidLastEventID_WhenSubscriberConnects_ThenRejectsBeforeQuery,
// with its grant.
#[tokio::test]
async fn given_an_invalid_last_event_id_when_a_caller_connects_then_it_is_refused_before_a_query() {
    let store = Spy::started();
    let (router, read) = own_router(&store);
    for last_event_id in ["not-a-sequence", "-1"] {
        let opened = stream_as(&router, "{}", Some(last_event_id), Some("north")).await;
        assert_eq!(opened.status, StatusCode::BAD_REQUEST, "{last_event_id}");
        assert_eq!(
            opened.error_body().await["error"]["kind"],
            "invalid_request"
        );
    }
    assert_eq!(
        read.resolutions(),
        0,
        "the header is read before the scope, as in Go"
    );
    assert!(store.queries().is_empty());
}

// Go: TestHandler_GivenInvalidReadGrant_WhenSubscriberConnects_ThenRejectsBeforeQuery.
#[tokio::test]
async fn given_a_grant_go_refuses_when_connecting_then_it_is_refused_before_a_query() {
    let store = Spy::started();
    let router = authorised_router(&store, Granting(Vec::new()), OwnScope, FeedOrigin);
    let opened = stream_as(&router, "{}", None, Some("north")).await;
    assert_eq!(opened.status, StatusCode::FORBIDDEN);
    let content_type = opened.headers.get("content-type").expect("a type").clone();
    assert_eq!(content_type, "application/json");
    let body = opened.error_body().await;
    assert_eq!(
        body["error"]["message"],
        "read authorisation failed: read grant must contain at least one filter"
    );
    assert!(store.queries().is_empty());
}

#[tokio::test]
async fn given_a_start_from_now_when_the_newest_event_is_anothers_then_the_start_frame_is_the_callers_newest()
 {
    let store = Spy::started();
    let north = store.quote("north", "visible").await;
    store.quote("south", "private").await;
    let (router, _) = own_router(&store);
    let mut opened = stream_as(
        &router,
        r#"{"options": {"from_now": true}}"#,
        None,
        Some("north"),
    )
    .await;
    assert_eq!(opened.frame().await, Some(format!("id: {north}\n\n")));
}

#[tokio::test]
async fn given_a_filter_map_when_starting_from_now_then_the_start_frame_is_the_newest_event_it_keeps()
 {
    let store = Spy::started();
    for carrier in ["one", "two", "three", "four", "five", "six"] {
        store.quote("north", carrier).await;
    }
    let router = mapped(&store, KeepOnly(2));
    let mut opened = stream_as(
        &router,
        r#"{"options": {"from_now": true}}"#,
        None,
        Some("north"),
    )
    .await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 2\n\n"));
    let latest_reads: Vec<_> = store
        .queries()
        .iter()
        .map(|options| options.start.clone())
        .collect();
    let latest =
        |count: u32| gotoes::Start::LatestN(std::num::NonZeroU32::new(count).expect("not zero"));
    assert_eq!(
        latest_reads[..4],
        [latest(1), latest(2), latest(4), latest(8)]
    );
}

#[tokio::test]
async fn given_a_filter_map_that_keeps_nothing_when_starting_from_now_then_the_reads_stop_once_all_is_read()
 {
    let store = Spy::started();
    for carrier in ["one", "two", "three"] {
        store.quote("north", carrier).await;
    }
    let router = mapped(&store, KeepOnly(99));
    let query = r#"{"options": {"from_now": true}}"#;
    let mut opened = stream_as(&router, query, None, Some("north")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let starts: Vec<_> = store
        .queries()
        .iter()
        .map(|options| options.start.clone())
        .collect();
    let latest =
        |count: u32| gotoes::Start::LatestN(std::num::NonZeroU32::new(count).expect("not zero"));
    let want = [latest(1), latest(2), latest(4), gotoes::Start::Now];
    assert_eq!(starts, want, "three reads, then the live query");
}

#[tokio::test]
async fn given_a_filter_map_that_keeps_two_events_when_starting_from_now_then_the_start_frame_is_the_newer()
 {
    let store = Spy::started();
    for carrier in ["one", "two", "three", "four", "five", "six"] {
        store.quote("north", carrier).await;
    }
    let router = mapped(&store, KeepBetween(3, 4));
    let query = r#"{"options": {"from_now": true}}"#;
    let mut opened = stream_as(&router, query, None, Some("north")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 4\n\n"));
}

#[tokio::test]
async fn given_a_selector_start_when_the_first_selected_event_is_left_out_then_the_start_frame_is_below_the_first_kept()
 {
    let store = Spy::started();
    store.quote("south", "private").await;
    for carrier in ["one", "two", "three"] {
        store.quote("north", carrier).await;
    }
    let router = mapped(
        &store,
        Redacting {
            drop: Some(3),
            fail: None,
        },
    );
    let query = r#"{"options": {"latest_n": 2}}"#;
    let mut opened = stream_as(&router, query, None, Some("north")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 3\n\n"));
    let frame = opened.frame_past_heartbeats().await.expect("a frame");
    assert!(frame.starts_with("id: 4\n"), "{frame}");
}

#[tokio::test]
async fn given_a_filter_map_that_fails_in_the_start_reads_then_the_answer_is_internal_before_the_stream()
 {
    let store = Spy::started();
    store.quote("north", "one").await;
    let router = mapped(
        &store,
        Redacting {
            drop: None,
            fail: Some(1),
        },
    );
    let opened = stream_as(
        &router,
        r#"{"options": {"from_now": true}}"#,
        None,
        Some("north"),
    )
    .await;
    assert_eq!(opened.status, StatusCode::INTERNAL_SERVER_ERROR);
    let body = opened.error_body().await;
    assert_eq!(body["error"]["kind"], "internal");
    assert_eq!(
        body["error"]["message"],
        "event filter/map failed: the quote cannot be shown"
    );
}

#[tokio::test]
async fn given_a_filter_map_that_fails_on_a_live_event_then_the_stream_ends_with_its_error() {
    let store = Spy::started();
    store.quote("north", "one").await;
    let router = mapped(
        &store,
        Redacting {
            drop: None,
            fail: Some(1),
        },
    );
    let mut opened = stream_as(&router, "{}", None, Some("north")).await;
    assert_eq!(opened.frame().await.as_deref(), Some("id: 0\n\n"));
    let frame = opened.frame_past_heartbeats().await.expect("a frame");
    assert!(frame.starts_with("event: gotoes.error\n"), "{frame}");
    assert!(
        frame.contains("event filter/map failed: the quote cannot be shown"),
        "{frame}"
    );
    assert_eq!(opened.frame().await, None);
}
