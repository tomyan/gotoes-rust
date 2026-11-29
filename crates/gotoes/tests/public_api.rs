//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::borrow::Cow;
use std::time::Duration;

use gotoes::{
    ErasureConfig, Event, EventMetadata, Filter, MAX_SEQ_REF_MARKER, MIN_SEQ_REF_MARKER,
    OWNER_WILDCARD, Origin, QueryOptions, QueryOptionsError, SeqRefError, SeqRefMarker,
    SeqRefMarkers, find_seq_ref_markers, matches_filters, patch_seq_ref_markers,
    random_seq_ref_marker,
};
use gotoes::{
    Health, HealthCondition, HealthReason, HealthReporter, HealthState, ReservedKeyError,
    UnknownHealthCondition, UnknownHealthState, refuse_reserved_key,
};
use time::OffsetDateTime;

fn metadata() -> EventMetadata {
    EventMetadata {
        seq: 7,
        id: "quote-event-1".to_owned(),
        owner: "team:demo".to_owned(),
        created: OffsetDateTime::UNIX_EPOCH,
        schema_type: "quote_received_v1".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        namespace: "delivery".to_owned(),
        erasure: Some(ErasureConfig {
            expires_at: Some(OffsetDateTime::UNIX_EPOCH),
        }),
        origin: Origin {
            actor: "user:42".to_owned(),
            agent: "cli/1.2".to_owned(),
        },
    }
}

#[test]
fn given_only_public_items_then_an_event_is_built_encoded_and_decoded() {
    let event = Event {
        metadata: metadata(),
        data: 12.5_f64,
    };
    let encoded = serde_json::to_string(&event).expect("an event encodes");
    let decoded: Event<f64> = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.metadata, metadata());
    assert!((decoded.data - 12.5).abs() < f64::EPSILON);
    let raw: Event = serde_json::from_str(&encoded).expect("it decodes with a raw payload");
    assert_eq!(raw.data.get(), "12.5");
}

#[test]
fn given_only_public_items_then_a_filter_is_built_and_matched() {
    let filter = Filter {
        owners: vec![OWNER_WILDCARD.to_owned()],
        namespace: "delivery".to_owned(),
        schema_types: vec!["quote_received_v1".to_owned()],
        aggregate_type: Some("quote".to_owned()),
        aggregate_ids: vec!["quote-1".to_owned()],
    };
    assert_eq!(OWNER_WILDCARD, "*");
    assert!(filter.matches(&metadata()));
    assert!(matches_filters(&metadata(), std::slice::from_ref(&filter)));
    let other = Filter {
        namespace: "billing".to_owned(),
        ..filter
    };
    assert!(!matches_filters(&metadata(), &[other]));
}

#[test]
fn given_only_public_items_then_query_options_are_built_validated_and_resolved() {
    let options = QueryOptions {
        since_sequence: None,
        from_interval: Some(Duration::from_mins(1)),
        from_time: None,
        from_now: false,
        from_latest_schema_type: None,
        stream: false,
        latest_n: None,
        to_sequence: Some(9),
        from_primary: false,
        at_least_sequence: Some(12),
    };
    assert_eq!(options.validate(), Ok(()));
    assert_eq!(options.at_least_target(), Some(9));
    let resolved = options.resolve_time_start(OffsetDateTime::UNIX_EPOCH);
    assert_eq!(
        resolved.from_time,
        Some(OffsetDateTime::UNIX_EPOCH - Duration::from_mins(1))
    );
}

/// The text of each refusal, reached by naming every variant.
fn describe(error: &QueryOptionsError) -> &'static str {
    match error {
        QueryOptionsError::StartSelectorConflict => "conflict",
        QueryOptionsError::FromPrimaryOnLiveQuery => "from primary",
        QueryOptionsError::AtLeastSequenceOnLiveQuery => "at least, live",
        QueryOptionsError::NegativeAtLeastSequence(_) => "at least, negative",
    }
}

#[test]
fn given_a_refusal_then_it_is_a_standard_error_and_each_variant_can_be_matched() {
    let options = QueryOptions {
        at_least_sequence: Some(-3),
        ..QueryOptions::default()
    };
    let error = options.validate().expect_err("a negative value is refused");
    assert_eq!(describe(&error), "at least, negative");
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        "QueryOptions.AtLeastSequence must not be negative; it is -3"
    );
    assert!(as_standard.source().is_none());
}

#[test]
fn given_each_default_then_it_equals_the_value_with_every_field_empty() {
    assert_eq!(
        Origin::default(),
        Origin {
            actor: String::new(),
            agent: String::new()
        }
    );
    assert_eq!(ErasureConfig::default(), ErasureConfig { expires_at: None });
    let filter = Filter {
        owners: Vec::new(),
        namespace: String::new(),
        schema_types: Vec::new(),
        aggregate_type: None,
        aggregate_ids: Vec::new(),
    };
    assert_eq!(Filter::default(), filter);
    let options = QueryOptions {
        since_sequence: None,
        from_interval: None,
        from_time: None,
        from_now: false,
        from_latest_schema_type: None,
        stream: false,
        latest_n: None,
        to_sequence: None,
        from_primary: false,
        at_least_sequence: None,
    };
    assert_eq!(QueryOptions::default(), options);
}

fn assert_value_type<T: Clone + std::fmt::Debug + PartialEq + Eq + Send + Sync>() {}

fn assert_copy_type<T: Copy>() {}

fn assert_event_type<T: Clone + std::fmt::Debug + Send + Sync>() {}

fn assert_copied_default<T: Copy + Default>() {}

fn assert_shared_debug<T: std::fmt::Debug + Send + Sync>() {}

#[test]
fn given_each_public_type_then_it_has_the_traits_an_application_relies_on() {
    assert_value_type::<EventMetadata>();
    assert_value_type::<Origin>();
    assert_value_type::<ErasureConfig>();
    assert_value_type::<Filter>();
    assert_value_type::<QueryOptions>();
    assert_value_type::<QueryOptionsError>();
    assert_value_type::<SeqRefError>();
    assert_value_type::<SeqRefMarker>();
    assert_copied_default::<SeqRefMarker>();
    assert_shared_debug::<SeqRefMarkers<fn() -> Result<i64, SeqRefError>>>();
    assert_value_type::<Health>();
    assert_value_type::<HealthReason>();
    assert_value_type::<HealthState>();
    assert_value_type::<HealthCondition>();
    assert_value_type::<UnknownHealthState>();
    assert_value_type::<UnknownHealthCondition>();
    assert_value_type::<ReservedKeyError>();
    assert_copy_type::<HealthState>();
    assert_copy_type::<HealthCondition>();
    assert_event_type::<Event>();
    assert_event_type::<Event<String>>();
    let event = Event {
        metadata: metadata(),
        data: "payload".to_owned(),
    };
    let copy = event.clone();
    assert_eq!(copy.metadata, event.metadata);
    assert_eq!(copy.data, event.data);
}

#[test]
fn given_values_of_the_documented_types_then_each_field_takes_them() {
    let sequence: i64 = i64::MAX;
    let latest: u32 = u32::MAX;
    let interval: Duration = Duration::MAX;
    let options = QueryOptions {
        since_sequence: Some(sequence),
        to_sequence: Some(sequence),
        at_least_sequence: Some(sequence),
        latest_n: Some(latest),
        from_interval: Some(interval),
        ..QueryOptions::default()
    };
    assert_eq!(options.since_sequence, Some(i64::MAX));
    assert_eq!(options.latest_n, Some(u32::MAX));
    let target: Option<i64> = options.at_least_target();
    assert_eq!(target, Some(i64::MAX));
    let stored = EventMetadata {
        seq: sequence,
        ..metadata()
    };
    assert_eq!(stored.seq, i64::MAX);
    let refused: QueryOptionsError = QueryOptionsError::NegativeAtLeastSequence(i64::MIN);
    assert_eq!(
        refused,
        QueryOptionsError::NegativeAtLeastSequence(i64::MIN)
    );
}

#[test]
fn given_text_that_outlives_the_event_then_a_payload_can_borrow_from_it() {
    let text = r#"{"metadata":{"seq":1,"id":"e","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"i","namespace":"n","origin":{"actor":""}},"data":"north"}"#;
    let raw: Event<&serde_json::value::RawValue> = serde_json::from_str(text).expect("it decodes");
    assert_eq!(raw.data.get(), r#""north""#);
    let borrowed: Event<&str> = serde_json::from_str(text).expect("it decodes");
    assert_eq!(borrowed.data, "north");
    assert_eq!(borrowed.metadata.seq, 1);
}

/// A payload that can be encoded and not decoded.
#[derive(serde::Serialize)]
struct EncodeOnly {
    carrier: &'static str,
}

#[test]
fn given_a_payload_that_can_only_be_encoded_or_is_borrowed_then_the_event_encodes() {
    let event = Event {
        metadata: metadata(),
        data: EncodeOnly { carrier: "north" },
    };
    let encoded = serde_json::to_string(&event).expect("an encode-only payload encodes");
    assert!(
        encoded.ends_with(r#""data":{"carrier":"north"}}"#),
        "got: {encoded}"
    );
    let borrowed: Event<&serde_json::value::RawValue> =
        serde_json::from_str(&encoded).expect("it decodes with a borrowed payload");
    let again = serde_json::to_string(&borrowed).expect("a borrowed payload encodes");
    assert_eq!(again, encoded);
}

#[test]
fn given_only_public_items_then_markers_are_handed_out_found_and_patched() {
    let floor: i64 = MIN_SEQ_REF_MARKER;
    let ceiling: i64 = MAX_SEQ_REF_MARKER;
    assert_eq!(
        (floor, ceiling),
        (1_000_000_000_000_000, 9_007_199_254_740_991)
    );
    let source: fn() -> Result<i64, SeqRefError> = random_seq_ref_marker;
    let mut markers = SeqRefMarkers::new(source);
    let first: i64 = markers.next().expect("a marker is handed out");
    let second: i64 = markers.next().expect("another is handed out");
    assert_ne!(first, second);
    assert!((floor..=ceiling).contains(&first) && (floor..=ceiling).contains(&second));

    let data = format!(r#"{{"quote":{{"batch_index":{first}}},"earlier":[{second}]}}"#);
    let references = [
        SeqRefMarker {
            marker: second,
            batch_index: 0,
            start: 0,
            end: 0,
        },
        SeqRefMarker {
            marker: first,
            batch_index: 1,
            ..SeqRefMarker::default()
        },
    ];
    let located: Vec<SeqRefMarker> =
        find_seq_ref_markers(data.as_bytes(), &references).expect("both are located");
    assert_eq!((located[1].start, located[1].end), (24, 40));
    assert_eq!((located[0].marker, located[0].batch_index), (second, 0));
    let patched: Cow<'_, [u8]> =
        patch_seq_ref_markers(data.as_bytes(), &located, &[41, 42]).expect("both are patched");
    assert_eq!(&*patched, br#"{"quote":{"batch_index":42},"earlier":[41]}"#);
}

/// An application's own error, which a marker source can return.
#[derive(Debug, PartialEq)]
enum AppendError {
    NoEntropy,
    Marker(SeqRefError),
}

impl From<SeqRefError> for AppendError {
    fn from(error: SeqRefError) -> Self {
        Self::Marker(error)
    }
}

#[test]
fn given_a_source_with_the_applications_error_then_markers_are_handed_out_in_that_type() {
    let mut answers = vec![Err(AppendError::NoEntropy), Ok(12), Ok(MIN_SEQ_REF_MARKER)];
    let mut markers = SeqRefMarkers::new(move || answers.pop().unwrap_or(Ok(MAX_SEQ_REF_MARKER)));
    assert_eq!(markers.next(), Ok(MIN_SEQ_REF_MARKER));
    assert_eq!(
        markers.next(),
        Err(AppendError::Marker(SeqRefError::MarkerOutOfRange(12)))
    );
    assert_eq!(markers.next(), Err(AppendError::NoEntropy));
    assert_eq!(markers.next(), Ok(MAX_SEQ_REF_MARKER));
    assert_eq!(
        markers.next(),
        Err(AppendError::Marker(SeqRefError::MarkerSourceRepeats))
    );
}

/// A refusal's name and fields as text. The parameter types hold the type
/// of every field: a field of another type does not compile here.
fn fields(name: &str, positions: &[&usize], markers: &[&i64]) -> String {
    format!("{name} {positions:?} {markers:?}")
}

/// The fields of a refusal from a marker source or a search, reached by
/// naming every variant. Empty for a refusal from a patch.
fn search_fields(error: &SeqRefError) -> String {
    match error {
        SeqRefError::Draw(cause) => {
            let cause: &String = cause;
            format!("draw {cause}")
        }
        SeqRefError::MarkerOutOfRange(marker) => fields("out of range", &[], &[marker]),
        SeqRefError::MarkerSourceRepeats => "repeats".to_owned(),
        SeqRefError::MarkerMissing {
            batch_index,
            marker,
        } => fields("missing", &[batch_index], &[marker]),
        SeqRefError::MarkerRepeated {
            batch_index,
            marker,
            count,
        } => fields("repeated", &[batch_index, count], &[marker]),
        SeqRefError::MarkerInsideLongerToken {
            batch_index,
            marker,
        } => fields("longer token", &[batch_index], &[marker]),
        SeqRefError::NoSequence { .. }
        | SeqRefError::SpanOutsideData { .. }
        | SeqRefError::SpanHoldsOtherBytes { .. } => String::new(),
    }
}

/// The fields of a refusal from a patch, reached by naming every variant.
/// Empty for the others.
fn patch_fields(error: &SeqRefError) -> String {
    match error {
        SeqRefError::NoSequence {
            batch_index,
            assigned,
        } => fields("no sequence", &[batch_index, assigned], &[]),
        SeqRefError::SpanOutsideData {
            batch_index,
            start,
            end,
        } => fields("span", &[batch_index, start, end], &[]),
        SeqRefError::SpanHoldsOtherBytes {
            batch_index,
            found,
            start,
            end,
            marker,
        } => {
            let found: &Vec<u8> = found;
            fields("other bytes", &[batch_index, start, end], &[marker]) + &format!(" {found:?}")
        }
        SeqRefError::Draw(_)
        | SeqRefError::MarkerOutOfRange(_)
        | SeqRefError::MarkerSourceRepeats
        | SeqRefError::MarkerMissing { .. }
        | SeqRefError::MarkerRepeated { .. }
        | SeqRefError::MarkerInsideLongerToken { .. } => String::new(),
    }
}

/// Checks a refusal's fields and, as a standard error, its text.
fn assert_refusal(error: &SeqRefError, fields: &str, text: &str) {
    assert_eq!(search_fields(error) + &patch_fields(error), fields);
    let as_standard: &dyn std::error::Error = error;
    assert_eq!(as_standard.to_string(), text);
    assert!(as_standard.source().is_none());
}

fn reference_to_position_three(marker: i64, start: usize, end: usize) -> SeqRefMarker {
    SeqRefMarker {
        marker,
        batch_index: 3,
        start,
        end,
    }
}

#[test]
fn given_each_refusal_of_a_marker_source_then_it_is_a_standard_error_and_can_be_matched() {
    assert_refusal(
        &SeqRefError::Draw("none".to_owned()),
        "draw none",
        "draw a sequence reference marker: none",
    );
    let out_of_range = SeqRefMarkers::new(|| Ok::<i64, SeqRefError>(5)).next();
    assert_refusal(
        &out_of_range.expect_err("5 is out of range"),
        "out of range [] [5]",
        "sequence reference marker 5 is outside [1000000000000000, 9007199254740991]",
    );
    let mut stuck = SeqRefMarkers::new(|| Ok::<i64, SeqRefError>(MIN_SEQ_REF_MARKER));
    assert_eq!(stuck.next(), Ok(MIN_SEQ_REF_MARKER));
    assert_refusal(
        &stuck.next().expect_err("the source repeats"),
        "repeats",
        "the sequence reference marker source returned a marker already in use 8 times in a row",
    );
}

#[test]
fn given_each_refusal_of_a_search_then_it_is_a_standard_error_and_can_be_matched() {
    let find = |data: &str| {
        find_seq_ref_markers(data.as_bytes(), &[reference_to_position_three(77, 0, 0)])
    };
    assert_refusal(
        &find("[]").expect_err("missing"),
        "missing [3] [77]",
        "reference to batch position 3: its marker 77 is missing from the encoded data",
    );
    assert_refusal(
        &find("[77,77]").expect_err("repeated"),
        "repeated [3, 2] [77]",
        "reference to batch position 3: its marker 77 occurs 2 times in the encoded data",
    );
    assert_refusal(
        &find("[77.5]").expect_err("a longer token"),
        "longer token [3] [77]",
        "reference to batch position 3: its marker 77 occurs inside a longer token in the encoded data",
    );
}

#[test]
fn given_each_refusal_of_a_patch_then_it_is_a_standard_error_and_can_be_matched() {
    let patch = |start, end, seqs: &[i64]| {
        let marker = reference_to_position_three(77, start, end);
        patch_seq_ref_markers(b"[77,8]", &[marker], seqs).map(Cow::into_owned)
    };
    assert_refusal(
        &patch(1, 3, &[1, 2, 3]).expect_err("no fourth sequence"),
        "no sequence [3, 3] []",
        "reference to batch position 3: 3 sequences are assigned",
    );
    assert_refusal(
        &patch(5, 9, &[]).expect_err("the span is past the data"),
        "span [3, 5, 9] []",
        "reference to batch position 3: its marker's span 5:9 is not in the encoded data",
    );
    assert_refusal(
        &patch(4, 5, &[]).expect_err("the span holds 8"),
        "other bytes [3, 4, 5] [77] [56]",
        "reference to batch position 3: the encoded data holds \"8\" at 4:5, not its marker 77",
    );
}

/// Patches with markers and sequences that live only inside this function:
/// the result borrows from the data alone.
fn patched_with_local_markers(data: &[u8]) -> Result<Cow<'_, [u8]>, SeqRefError> {
    let located: Vec<SeqRefMarker> =
        find_seq_ref_markers(data, &[SeqRefMarker::default()]).unwrap_or_default();
    let seqs: Vec<i64> = vec![17];
    patch_seq_ref_markers(data, &located, &seqs)
}

#[test]
fn given_markers_and_sequences_that_do_not_outlive_the_call_then_the_patched_data_is_returned() {
    let patched = patched_with_local_markers(br#"{"earlier":0}"#).expect("it is patched");
    assert_eq!(&*patched, br#"{"earlier":17}"#);
    assert!(matches!(patched, Cow::Owned(_)));
    let no_markers = patched_with_local_markers(br#"{"earlier":null}"#).expect("no markers");
    assert_eq!(&*no_markers, br#"{"earlier":null}"#);
    assert!(matches!(no_markers, Cow::Borrowed(_)));
}

/// Go's string for each state, reached by naming every variant.
fn state_name(state: HealthState) -> &'static str {
    match state {
        HealthState::Ok => "ok",
        HealthState::Degraded => "degraded",
        HealthState::Failed => "failed",
    }
}

/// Go's string for each condition, reached by naming every variant.
fn condition_name(condition: HealthCondition) -> &'static str {
    match condition {
        HealthCondition::ErasureOverdue => "erasure_overdue",
        HealthCondition::ReaderFailing => "reader_failing",
        HealthCondition::ReaderStopped => "reader_stopped",
        HealthCondition::ReplicaOnWritableConnection => "replica_on_writable_connection",
        HealthCondition::WritesRefused => "writes_refused",
        HealthCondition::PrimaryUnreachable => "primary_unreachable",
        HealthCondition::ReplicaUnreachable => "replica_unreachable",
        HealthCondition::EndpointCheckFailed => "endpoint_check_failed",
        HealthCondition::ReplicaMissedReadDeadline => "replica_missed_read_deadline",
        HealthCondition::HoleOpen => "hole_open",
        HealthCondition::CheckpointsNotAdvancing => "checkpoints_not_advancing",
        HealthCondition::NotStreamingFromPrimary => "not_streaming_from_primary",
        HealthCondition::NotStarted => "not_started",
        HealthCondition::Closed => "closed",
    }
}

#[test]
fn given_each_health_state_then_its_string_is_gos_and_parses_back() {
    let states = [HealthState::Ok, HealthState::Degraded, HealthState::Failed];
    for state in states {
        let name: &'static str = state.as_str();
        assert_eq!(name, state_name(state));
        assert_eq!(state.to_string(), state_name(state));
        let parsed: Result<HealthState, UnknownHealthState> = name.parse();
        assert_eq!(parsed, Ok(state));
    }
}

#[test]
fn given_each_health_condition_then_its_string_is_gos_and_parses_back() {
    let conditions = [
        HealthCondition::ErasureOverdue,
        HealthCondition::ReaderFailing,
        HealthCondition::ReaderStopped,
        HealthCondition::ReplicaOnWritableConnection,
        HealthCondition::WritesRefused,
        HealthCondition::PrimaryUnreachable,
        HealthCondition::ReplicaUnreachable,
        HealthCondition::EndpointCheckFailed,
        HealthCondition::ReplicaMissedReadDeadline,
        HealthCondition::HoleOpen,
        HealthCondition::CheckpointsNotAdvancing,
        HealthCondition::NotStreamingFromPrimary,
        HealthCondition::NotStarted,
        HealthCondition::Closed,
    ];
    for condition in conditions {
        let name: &'static str = condition.as_str();
        assert_eq!(name, condition_name(condition));
        assert_eq!(condition.to_string(), condition_name(condition));
        let parsed: Result<HealthCondition, UnknownHealthCondition> = name.parse();
        assert_eq!(parsed, Ok(condition));
    }
}

#[test]
fn given_an_unknown_health_name_then_the_refusal_is_a_standard_error_naming_it() {
    let name: String = "Degraded".to_owned();
    let state = UnknownHealthState { name: name.clone() };
    assert_eq!("Degraded".parse::<HealthState>(), Err(state.clone()));
    let as_standard: &dyn std::error::Error = &state;
    assert_eq!(
        as_standard.to_string(),
        r#"unknown health state "Degraded""#
    );
    assert!(as_standard.source().is_none());
    let condition = UnknownHealthCondition { name };
    assert_eq!(
        "Degraded".parse::<HealthCondition>(),
        Err(condition.clone())
    );
    let as_standard: &dyn std::error::Error = &condition;
    assert_eq!(
        as_standard.to_string(),
        r#"unknown health condition "Degraded""#
    );
    assert!(as_standard.source().is_none());
}

/// A store whose shared reader has found a hole.
struct StoreWithHole;

impl HealthReporter for StoreWithHole {
    fn health(&self) -> Health {
        let state: HealthState = HealthState::Degraded;
        let condition: HealthCondition = HealthCondition::HoleOpen;
        let since: OffsetDateTime = OffsetDateTime::UNIX_EPOCH;
        let detail: String = "sequence 41 is missing below 42".to_owned();
        let reasons: Vec<HealthReason> = vec![HealthReason {
            condition,
            since,
            detail,
        }];
        Health {
            state,
            reasons,
            since,
        }
    }
}

/// Reads a store's health knowing only that it reports one.
fn health_of(store: &impl HealthReporter) -> Health {
    store.health()
}

#[test]
fn given_a_local_health_reporter_then_its_health_is_read_field_by_field() {
    let health: Health = health_of(&StoreWithHole);
    let dynamic: &dyn HealthReporter = &StoreWithHole;
    assert_eq!(dynamic.health(), health);
    assert_eq!(health.state, HealthState::Degraded);
    assert_eq!(health.since, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(health.reasons.len(), 1);
    let reason: &HealthReason = &health.reasons[0];
    assert_eq!(reason.condition, HealthCondition::HoleOpen);
    assert_eq!(reason.since, OffsetDateTime::UNIX_EPOCH);
    assert_eq!(reason.detail, "sequence 41 is missing below 42");
}

#[test]
fn given_a_reserved_key_then_it_is_refused_with_a_standard_error_naming_the_key() {
    let accepted: Result<(), ReservedKeyError> = refuse_reserved_key("delivery", "quote");
    assert_eq!(accepted, Ok(()));
    let error: ReservedKeyError =
        refuse_reserved_key("system", "watermark").expect_err("the key is reserved");
    let namespace: &str = error.namespace();
    let aggregate_type: &str = error.aggregate_type();
    assert_eq!((namespace, aggregate_type), ("system", "watermark"));
    let as_standard: &dyn std::error::Error = &error;
    assert_eq!(
        as_standard.to_string(),
        r#"event key namespace "system", aggregate type "watermark" is reserved for the store's gap markers and watermark checkpoints"#
    );
    assert!(as_standard.source().is_none());
    let gap_markers = refuse_reserved_key("system", "system").expect_err("the key is reserved");
    assert_eq!(
        gap_markers.to_string(),
        r#"event key namespace "system", aggregate type "system" is reserved for the store's gap markers and watermark checkpoints"#
    );
    assert_ne!(gap_markers, error);
}
