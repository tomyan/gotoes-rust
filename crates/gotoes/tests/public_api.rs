//! Uses the crate as an application does: only through its public items.
//! Every other test is inside the crate and would still pass if an item
//! here stopped being public.

use std::num::NonZeroU32;
use std::time::Duration;

use gotoes::{
    Delivery, DrawMarkerError, ErasureConfig, Error, Event, EventContent, EventKey, EventMetadata,
    Filter, Health, HealthCondition, HealthReason, HealthState, HistoricalRead,
    IdempotencyConflictReason, Origin, Owners, ParseConflictReasonError, ParseHealthError,
    ParseSeqError, QueryOptions, RandomSourceError, ReservedKeyError, Seq, SeqOutOfRange,
    SeqRefError, SeqRefMarker, SeqRefMarkers, Start, StoreErrorKind, matches_filters,
};
use time::OffsetDateTime;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn metadata() -> Result<EventMetadata, SeqOutOfRange> {
    let key = EventKey {
        owner: "team:demo".to_owned(),
        namespace: "delivery".to_owned(),
        aggregate_type: "quote".to_owned(),
        aggregate_id: "quote-1".to_owned(),
        id: "quote-event-1".to_owned(),
    };
    let origin = Origin {
        actor: "user:42".to_owned(),
        agent: Some("cli/1.2".to_owned()),
    };
    let erasure = ErasureConfig {
        expires_at: Some(OffsetDateTime::UNIX_EPOCH),
    };
    let metadata = EventMetadata::new(
        Seq::try_from(7)?,
        key,
        OffsetDateTime::UNIX_EPOCH,
        "quote_received_v1",
        origin,
    );
    Ok(metadata.with_erasure(erasure))
}

#[test]
fn given_metadata_built_from_its_parts_then_every_field_holds_its_part() -> TestResult {
    let EventMetadata {
        seq,
        id,
        owner,
        created,
        schema_type,
        aggregate_type,
        aggregate_id,
        namespace,
        erasure,
        origin,
        ..
    } = metadata()?;
    let (seq, created): (Seq, OffsetDateTime) = (seq, created);
    let erasure: Option<ErasureConfig> = erasure;
    let Origin { actor, agent } = origin;
    let agent: Option<String> = agent;
    assert_eq!(seq.get(), 7);
    assert_eq!(created, OffsetDateTime::UNIX_EPOCH);
    let texts: [String; 7] = [
        id,
        owner,
        schema_type,
        aggregate_type,
        aggregate_id,
        namespace,
        actor,
    ];
    let wanted = ["quote-event-1", "team:demo", "quote_received_v1", "quote"];
    assert_eq!(texts[..4], wanted);
    assert_eq!(texts[4..], ["quote-1", "delivery", "user:42"]);
    assert_eq!(agent.as_deref(), Some("cli/1.2"));
    assert_eq!(
        erasure.and_then(|erasure| erasure.expires_at),
        Some(OffsetDateTime::UNIX_EPOCH)
    );
    Ok(())
}

#[test]
fn given_metadata_built_without_an_erasure_then_it_has_none() -> TestResult {
    let unerased = EventMetadata::new(
        Seq::try_from(7)?,
        EventKey {
            owner: String::new(),
            namespace: String::new(),
            aggregate_type: String::new(),
            aggregate_id: String::new(),
            id: String::new(),
        },
        OffsetDateTime::UNIX_EPOCH,
        "",
        Origin::new("user:42"),
    );
    assert_eq!(unerased.erasure, None);
    assert_eq!(unerased.origin.agent, None);
    Ok(())
}

#[test]
fn given_only_public_items_then_an_event_is_built_encoded_and_decoded() -> TestResult {
    let event = Event {
        metadata: metadata()?,
        data: 12.5_f64,
    };
    let encoded = serde_json::to_string(&event).expect("an event encodes");
    let decoded: Event<f64> = serde_json::from_str(&encoded).expect("it decodes");
    assert_eq!(decoded.metadata, metadata()?);
    assert!((decoded.data - 12.5).abs() < f64::EPSILON);
    let raw: Event = serde_json::from_str(&encoded).expect("it decodes with a raw payload");
    assert_eq!(raw.data.get(), "12.5");
    Ok(())
}

#[test]
fn given_only_public_items_then_a_filter_is_built_and_matched() -> TestResult {
    let filter = Filter::default()
        .with_owners(Owners::Only(vec![Owners::WILDCARD.to_owned()]))
        .with_namespace("delivery")
        .with_schema_types(["quote_received_v1"])
        .with_aggregate_type("quote")
        .with_aggregate_ids(vec!["quote-1".to_owned()]);
    let wildcard: &str = Owners::WILDCARD;
    assert_eq!(wildcard, "*");
    assert!(filter.matches(&metadata()?));
    assert!(matches_filters(&metadata()?, std::slice::from_ref(&filter)));
    let mut other = filter.clone().with_namespace("billing");
    assert!(!matches_filters(&metadata()?, &[other.clone()]));
    other.namespace = None;
    assert!(matches_filters(&metadata()?, &[other]));
    Ok(())
}

#[test]
fn given_a_filter_built_with_every_setter_then_every_field_holds_its_value() {
    let filter = Filter::default()
        .with_owners(Owners::Only(vec![Owners::WILDCARD.to_owned()]))
        .with_namespace("delivery")
        .with_schema_types(["quote_received_v1"])
        .with_aggregate_type("quote")
        .with_aggregate_ids(vec!["quote-1".to_owned()]);
    let Filter {
        owners,
        namespace,
        schema_types,
        aggregate_type,
        aggregate_ids,
        ..
    } = filter;
    let namespace: Option<String> = namespace;
    let lists: [Vec<String>; 2] = [schema_types, aggregate_ids];
    assert_eq!(namespace.as_deref(), Some("delivery"));
    assert_eq!(aggregate_type.as_deref(), Some("quote"));
    assert_eq!(lists, [vec!["quote_received_v1"], vec!["quote-1"]]);
    assert_eq!(describe_owners(&owners), "only [\"*\"]");
    assert_eq!(owners.listed(), None);
}

/// The owners, reached by naming every variant.
fn describe_owners(owners: &Owners) -> String {
    match owners {
        Owners::Any => "any".to_owned(),
        Owners::Only(listed) => {
            let listed: &Vec<String> = listed;
            format!("only {listed:?}")
        }
    }
}

#[test]
fn given_only_public_items_then_owners_are_matched() {
    let carrier = Owners::Only(vec!["carrier:acme".to_owned()]);
    assert!(carrier.matches("carrier:acme"));
    assert!(!carrier.matches("carrier:other"));
    let listed: Option<&[String]> = carrier.listed();
    assert_eq!(listed, Some(&["carrier:acme".to_owned()][..]));
    assert!(Owners::Any.matches("carrier:other"));
    assert_eq!(Owners::Any.listed(), None);
    assert!(!Owners::Only(Vec::new()).matches("carrier:acme"));
    assert_eq!(describe_owners(&Owners::default()), "any");
}

#[test]
fn given_only_public_items_then_query_options_are_built_and_resolved() {
    let to_seq: Seq = Seq::try_from(9).expect("9 is a sequence");
    let at_least: Seq = Seq::try_from(12).expect("12 is a sequence");
    let read = HistoricalRead::default().with_at_least(at_least);
    let options = QueryOptions::default()
        .with_start(Start::Interval(Duration::from_mins(1)))
        .with_delivery(Delivery::Historical(read))
        .with_to_seq(to_seq);
    assert_eq!(options.at_least_target(), Some(to_seq));
    let resolved = options.resolve_time_start(OffsetDateTime::UNIX_EPOCH);
    assert_eq!(
        resolved.start,
        Start::Time(OffsetDateTime::UNIX_EPOCH - Duration::from_mins(1))
    );
    let mut assigned = QueryOptions::default();
    assigned.start = Start::Now;
    assigned.delivery = Delivery::Live;
    assigned.to_seq = None;
    assert_eq!(assigned.at_least_target(), None);
}

/// A name for each start, reached by naming every variant.
fn describe_start(start: &Start) -> String {
    match start {
        Start::Beginning => "beginning".to_owned(),
        Start::AfterSeq(seq) => format!("after {seq}"),
        Start::Time(time) => format!("at {}", time.unix_timestamp()),
        Start::Interval(interval) => format!("{} s before", interval.as_secs()),
        Start::Now => "now".to_owned(),
        Start::LatestOfSchemaType(schema_type) => format!("latest {schema_type}"),
        Start::LatestN(count) => format!("latest {count}"),
        _ => "a start this test does not name".to_owned(),
    }
}

/// A name for each delivery, reached by naming every variant and field.
fn describe_delivery(delivery: Delivery) -> String {
    match delivery {
        Delivery::Historical(HistoricalRead {
            from_primary,
            at_least,
            ..
        }) => {
            let from_primary: bool = from_primary;
            let at_least: Option<Seq> = at_least;
            format!("historical {from_primary} {at_least:?}")
        }
        Delivery::Live => "live".to_owned(),
        _ => "a delivery this test does not name".to_owned(),
    }
}

#[test]
fn given_each_start_and_delivery_then_it_can_be_built_and_matched() {
    let seq = Seq::try_from(3).expect("3 is a sequence");
    let count = NonZeroU32::new(2).expect("2 is not zero");
    let starts = [
        (Start::Beginning, "beginning"),
        (Start::AfterSeq(seq), "after 3"),
        (Start::Time(OffsetDateTime::UNIX_EPOCH), "at 0"),
        (Start::Interval(Duration::from_mins(1)), "60 s before"),
        (Start::Now, "now"),
        (
            Start::LatestOfSchemaType("quote_received".to_owned()),
            "latest quote_received",
        ),
        (Start::LatestN(count), "latest 2"),
    ];
    for (start, name) in starts {
        assert_eq!(describe_start(&start), name);
    }
    assert_eq!(describe_delivery(Delivery::Live), "live");
    let read = HistoricalRead::default()
        .with_from_primary(true)
        .with_at_least(seq);
    assert_eq!(
        describe_delivery(Delivery::Historical(read)),
        "historical true Some(Seq(3))"
    );
    assert_eq!(
        describe_delivery(Delivery::default()),
        "historical false None"
    );
}

#[test]
fn given_each_default_then_it_equals_the_value_with_every_field_empty() {
    assert_eq!(
        Origin::default(),
        Origin {
            actor: String::new(),
            agent: None
        }
    );
    assert_eq!(ErasureConfig::default(), ErasureConfig { expires_at: None });
    let filter = Filter::default();
    assert_eq!(filter.owners, Owners::Any);
    assert_eq!(filter.namespace, None);
    assert_eq!(filter.schema_types, Vec::<String>::new());
    assert_eq!(filter.aggregate_type, None);
    assert_eq!(filter.aggregate_ids, Vec::<String>::new());
}

#[test]
fn given_the_default_query_options_then_they_read_from_the_beginning_with_no_bound() {
    let options = QueryOptions::default();
    assert_eq!(options.start, Start::Beginning);
    assert_eq!(
        options.delivery,
        Delivery::Historical(HistoricalRead::default())
    );
    assert_eq!(options.to_seq, None);
    assert_eq!(Start::default(), Start::Beginning);
    assert_eq!(Delivery::default(), options.delivery);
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
    assert_value_type::<Start>();
    assert_value_type::<Delivery>();
    assert_value_type::<HistoricalRead>();
    assert_copied_default::<HistoricalRead>();
    assert_copy_type::<Delivery>();
    assert_value_type::<Seq>();
    assert_copy_type::<Seq>();
    assert_value_type::<SeqOutOfRange>();
    assert_copy_type::<SeqOutOfRange>();
    assert_value_type::<ParseSeqError>();
    assert_value_type::<Error>();
    assert_value_type::<StoreErrorKind>();
    assert_copy_type::<StoreErrorKind>();
    assert_value_type::<IdempotencyConflictReason>();
    assert_value_type::<SeqRefError>();
    assert_value_type::<SeqRefMarker>();
    assert_copied_default::<SeqRefMarker>();
    assert_shared_debug::<SeqRefMarkers<fn() -> Result<i64, DrawMarkerError>>>();
    assert_value_type::<DrawMarkerError>();
    assert_value_type::<RandomSourceError>();
    assert_copy_type::<RandomSourceError>();
    assert_value_type::<Owners>();
    assert_value_type::<ParseConflictReasonError>();
    assert_copy_type::<EventContent<'static>>();
    assert_value_type::<Health>();
    assert_value_type::<HealthReason>();
    assert_value_type::<HealthState>();
    assert_value_type::<HealthCondition>();
    assert_value_type::<ParseHealthError>();
    assert_value_type::<ReservedKeyError>();
    assert_copy_type::<HealthState>();
    assert_copy_type::<HealthCondition>();
    assert_copy_type::<IdempotencyConflictReason>();
    assert_event_type::<Event>();
    assert_event_type::<Event<String>>();
}

#[test]
fn given_an_event_then_its_clone_holds_the_same_values() -> TestResult {
    let event = Event {
        metadata: metadata()?,
        data: "payload".to_owned(),
    };
    let copy = event.clone();
    assert_eq!(copy.metadata, event.metadata);
    assert_eq!(copy.data, event.data);
    Ok(())
}

#[test]
fn given_values_of_the_documented_types_then_each_field_takes_them() -> TestResult {
    let sequence: Seq = Seq::try_from(i64::MAX).expect("i64::MAX is a sequence");
    let latest: NonZeroU32 = NonZeroU32::MAX;
    let interval: Duration = Duration::MAX;
    let options = QueryOptions::default()
        .with_start(Start::AfterSeq(sequence))
        .with_to_seq(sequence);
    assert_eq!(options.start, Start::AfterSeq(sequence));
    let target: Option<Seq> = options
        .with_delivery(Delivery::Historical(
            HistoricalRead::default().with_at_least(sequence),
        ))
        .at_least_target();
    assert_eq!(target.map(Seq::get), Some(i64::MAX));
    assert_eq!(Start::LatestN(latest), Start::LatestN(NonZeroU32::MAX));
    assert_eq!(Start::Interval(interval), Start::Interval(Duration::MAX));
    let mut stored = metadata()?;
    stored.seq = sequence;
    let raw: i64 = stored.seq.into();
    assert_eq!(raw, i64::MAX);
    Ok(())
}

#[test]
fn given_text_that_outlives_the_event_then_a_payload_can_borrow_from_it() {
    let text = r#"{"metadata":{"seq":1,"id":"e","owner":"o","created":"2026-11-29T10:15:30Z","schema_type":"s","aggregate_type":"a","aggregate_id":"i","namespace":"n","origin":{"actor":""}},"data":"north"}"#;
    let raw: Event<&serde_json::value::RawValue> = serde_json::from_str(text).expect("it decodes");
    assert_eq!(raw.data.get(), r#""north""#);
    let borrowed: Event<&str> = serde_json::from_str(text).expect("it decodes");
    assert_eq!(borrowed.data, "north");
    assert_eq!(borrowed.metadata.seq.get(), 1);
}

/// A payload that can be encoded and not decoded.
#[derive(serde::Serialize)]
struct EncodeOnly {
    carrier: &'static str,
}

#[test]
fn given_a_payload_that_can_only_be_encoded_or_is_borrowed_then_the_event_encodes() -> TestResult {
    let event = Event {
        metadata: metadata()?,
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
    Ok(())
}
