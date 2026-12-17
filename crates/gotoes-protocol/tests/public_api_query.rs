//! Uses the query request of slice B1 only through the crate's public
//! items, naming every field and every variant.

use std::time::Duration;

use gotoes::{Filter, QueryOptions, StoreError, StoreErrorKind};
use gotoes_protocol::{Error, QueryFilter, QueryOptionsError, QueryRequest, QueryRequestOptions};
use time::OffsetDateTime;

fn every_field() -> QueryRequest {
    QueryRequest {
        filters: vec![QueryFilter {
            owners: vec!["carrier:acme".to_owned()],
            namespace: Some("quotes".to_owned()),
            schema_types: vec!["quote_received_v1".to_owned()],
            aggregate_type: Some("delivery".to_owned()),
            aggregate_ids: vec!["delivery-1".to_owned()],
        }],
        options: QueryRequestOptions {
            since_sequence: None,
            from_time: Some(OffsetDateTime::UNIX_EPOCH),
            from_interval: None,
            from_now: false,
            from_latest_schema_type: None,
            latest_n: None,
            to_sequence: Some(9),
            from_primary: true,
            at_least_sequence: Some(3),
            limit: Some(4),
        },
    }
}

#[test]
fn given_only_public_items_then_a_query_is_built_encoded_decoded_and_converted() {
    let request = every_field();
    let text = serde_json::to_string(&request).expect("encoded");
    let back: QueryRequest = serde_json::from_str(&text).expect("decoded");
    assert_eq!(back, request);
    let filters: Vec<Filter> = back.filters.into_iter().map(Filter::from).collect();
    assert_eq!(filters[0].namespace.as_deref(), Some("quotes"));
    let options = QueryOptions::try_from(back.options.clone()).expect("historical");
    assert_eq!(options.to_seq.map(gotoes::Seq::get), Some(9));
    assert_eq!(
        back.options.into_live(),
        Err(QueryOptionsError::FromPrimaryOnLiveQuery)
    );
    let interval = QueryRequestOptions {
        from_interval: Some(Duration::from_millis(5)),
        ..QueryRequestOptions::default()
    };
    assert!(QueryOptions::try_from(interval).is_ok());
}

fn every_refusal() -> [QueryOptionsError; 9] {
    [
        QueryOptionsError::StartSelectorConflict,
        QueryOptionsError::FromPrimaryOnLiveQuery,
        QueryOptionsError::AtLeastSequenceOnLiveQuery,
        QueryOptionsError::AtLeastSequenceNegative(-1),
        QueryOptionsError::AtLeastSequenceZero,
        QueryOptionsError::ToSequenceBelowOne(0),
        QueryOptionsError::LatestNTooLarge(4_294_967_296),
        QueryOptionsError::LimitBelowOne(0),
        QueryOptionsError::LimitTooLarge(4_294_967_296),
    ]
}

#[test]
fn given_only_public_items_then_every_refusal_is_read_through_the_crate_error() {
    for refusal in every_refusal() {
        let error = Error::from(refusal);
        assert_eq!(error, Error::QueryOptions(refusal));
        assert_eq!(error.to_string(), refusal.to_string());
        assert_eq!(error.kind(), StoreErrorKind::Other);
    }
}

#[test]
fn given_only_public_items_then_a_wire_kind_gives_the_store_kind_it_stands_for() {
    use gotoes_protocol::ErrorKind;
    assert_eq!(
        ErrorKind::StoreClosed.store_error_kind(),
        StoreErrorKind::StoreClosed
    );
    assert_eq!(
        ErrorKind::InvalidQueryOptions.store_error_kind(),
        StoreErrorKind::Other
    );
}
