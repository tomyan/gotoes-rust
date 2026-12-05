//! The query request: the body of `POST /v1/events/query`
//! (`PROTOCOL.md` section 6), `{"filters": [...], "options": {...}}`, and
//! its conversion to the `gotoes` crate's filters and options.

use gotoes::Filter;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use std::time::Duration;

use time::OffsetDateTime;

use crate::fields::Fields;
use crate::time_text;

mod options;

#[cfg(test)]
mod decode_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod options_tests;
#[cfg(test)]
mod table_tests;

pub use options::QueryOptionsError;

/// The body of `POST /v1/events/query`: the filters, any of which an event
/// must match, and the options.
///
/// Decoding refuses a body that is not one JSON object, a field the
/// protocol does not define (`stream` among them), a field written twice, a
/// value of the wrong JSON type (`null` inside a list included), an integer
/// written `7.0`, `1e0` or `-0`, a negative `from_interval_ms`, and a
/// `from_time` that is not an RFC 3339
/// time; each refusal names the field with its path
/// (`filters[1].owners`). `filters` and `options` may be absent, and a
/// `null` field is read as absent. Encoding leaves out an empty list, a
/// `None` and a `false`, and refuses a `from_interval` that is not a whole
/// number of milliseconds.
///
/// # Examples
///
/// The quotes of one delivery after sequence 100:
///
/// ```
/// use gotoes::{Filter, QueryOptions, Seq, Start};
/// use gotoes_protocol::QueryRequest;
///
/// let request: QueryRequest = serde_json::from_str(r#"{
///     "filters": [{"aggregate_type": "delivery", "aggregate_ids": ["delivery-1"]}],
///     "options": {"since_sequence": 100}
/// }"#)?;
/// let filters: Vec<Filter> = request.filters.into_iter().map(Filter::from).collect();
/// assert_eq!(filters[0].aggregate_type.as_deref(), Some("delivery"));
/// let options = QueryOptions::try_from(request.options)?;
/// assert_eq!(options.start, Start::AfterSeq(Seq::try_from(100)?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct QueryRequest {
    /// The filters. Empty matches every event.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub filters: Vec<QueryFilter>,
    /// The options.
    pub options: QueryRequestOptions,
}

/// One filter of a query, as Go's `Filter` is written in JSON.
/// [`gotoes::Filter`]'s `From` applies Go's reading of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct QueryFilter {
    /// The owners to include.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owners: Vec<String>,
    /// The namespace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub namespace: Option<String>,
    /// The schema types to include.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub schema_types: Vec<String>,
    /// The aggregate type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aggregate_type: Option<String>,
    /// The aggregate IDs to include.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aggregate_ids: Vec<String>,
}

/// The options of a query, as Go's `QueryOptions` holds them, field for
/// field, less `Stream`: the flat form that [`gotoes::QueryOptions`]'s
/// `TryFrom` (a historical query) and [`into_live`](Self::into_live) (a
/// live one) check with Go's rules. The route says whether a query is
/// live, so no field does.
///
/// The sequences are `i64`, as Go's are: Go gives 0 and negative values a
/// reading, which the conversion applies or refuses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct QueryRequestOptions {
    /// Go's `SinceSequence`: start after this sequence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since_sequence: Option<i64>,
    /// Go's `FromTime`: start at this time. Encoded in UTC.
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "time_in_utc"
    )]
    pub from_time: Option<OffsetDateTime>,
    /// Go's `FromInterval`: start this long before the query. The JSON
    /// field is `from_interval_ms`, in whole milliseconds; encoding refuses
    /// an interval with a fraction of a millisecond, or of more than
    /// `u64::MAX` milliseconds, rather than send another interval.
    #[serde(
        rename = "from_interval_ms",
        skip_serializing_if = "Option::is_none",
        serialize_with = "whole_milliseconds"
    )]
    pub from_interval: Option<Duration>,
    /// Go's `FromNow`: start after the newest event.
    #[serde(skip_serializing_if = "is_false")]
    pub from_now: bool,
    /// Go's `FromLatestSchemaType`: start at the newest event of this
    /// schema type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_latest_schema_type: Option<String>,
    /// Go's `LatestN`: the newest this many events. 0 or below is unset,
    /// as Go's stores read it (`PROTOCOL.md` section 6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_n: Option<i64>,
    /// Go's `ToSequence`: no event after this sequence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to_sequence: Option<i64>,
    /// Go's `FromPrimary`: read from the primary.
    #[serde(skip_serializing_if = "is_false")]
    pub from_primary: bool,
    /// Go's `AtLeastSequence`: the read must see at least this sequence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at_least_sequence: Option<i64>,
}

#[expect(
    clippy::ref_option,
    reason = "serde's `serialize_with` calls this with a reference to the field, an &Option"
)]
fn whole_milliseconds<S: serde::Serializer>(
    value: &Option<Duration>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    use serde::ser::Error as _;
    let Some(interval) = value else {
        return serializer.serialize_none();
    };
    let millis = u64::try_from(interval.as_millis())
        .ok()
        .filter(|millis| Duration::from_millis(*millis) == *interval);
    match millis {
        Some(millis) => serializer.serialize_u64(millis),
        None => Err(S::Error::custom(format!(
            "from_interval must be a whole number of milliseconds that 64 bits hold; it is {interval:?}"
        ))),
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` calls this with a reference to the field"
)]
fn is_false(value: &bool) -> bool {
    !*value
}

#[expect(
    clippy::ref_option,
    reason = "serde's `serialize_with` calls this with a reference to the field, an &Option"
)]
fn time_in_utc<S: serde::Serializer>(
    value: &Option<OffsetDateTime>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match value {
        Some(time) => time_text::serialize(time, serializer),
        None => serializer.serialize_none(),
    }
}

impl From<QueryFilter> for Filter {
    /// Go's reading: an empty `owners` matches every owner, and any other
    /// list matches its owners, the wildcard `*` among them; an empty
    /// `namespace` matches every namespace, as Go's `Namespace` string
    /// does; an `aggregate_type` that is present matches that type, the
    /// empty type included, as Go's `AggregateType` pointer does.
    fn from(wire: QueryFilter) -> Self {
        let mut filter = Filter::default()
            .with_schema_types(wire.schema_types)
            .with_aggregate_ids(wire.aggregate_ids);
        if !wire.owners.is_empty() {
            filter = filter.with_owners(gotoes::Owners::Only(wire.owners));
        }
        if let Some(namespace) = wire.namespace {
            filter = filter.with_namespace(namespace);
        }
        if let Some(aggregate_type) = wire.aggregate_type {
            filter = filter.with_aggregate_type(aggregate_type);
        }
        filter
    }
}

/// What an integer option must be, in the words of a refusal.
const INTEGER: &str = "an integer from -9223372036854775808 to 9223372036854775807";
/// What an unsigned option must be, in the words of a refusal.
const UNSIGNED: &str = "an integer from 0 to 18446744073709551615";
/// What a list of text must be, in the words of a refusal.
const TEXTS: &str = "an array of strings";

impl<'de> Deserialize<'de> for QueryRequest {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut fields = Fields::read(deserializer)?;
        let request = query_request(&mut fields).map_err(D::Error::custom)?;
        fields.finish().map_err(D::Error::custom)?;
        Ok(request)
    }
}

fn query_request(fields: &mut Fields) -> Result<QueryRequest, String> {
    let filters = match fields.objects("filters")? {
        Some(objects) => objects
            .map(|object| wire_filter(object?))
            .collect::<Result<_, _>>()?,
        None => Vec::new(),
    };
    let options = match fields.optional_object("options")? {
        Some(object) => wire_options(object)?,
        None => QueryRequestOptions::default(),
    };
    Ok(QueryRequest { filters, options })
}

fn wire_filter(mut fields: Fields) -> Result<QueryFilter, String> {
    let filter = QueryFilter {
        owners: fields.optional("owners", TEXTS)?.unwrap_or_default(),
        namespace: fields.optional("namespace", "a string")?,
        schema_types: fields.optional("schema_types", TEXTS)?.unwrap_or_default(),
        aggregate_type: fields.optional("aggregate_type", "a string")?,
        aggregate_ids: fields.optional("aggregate_ids", TEXTS)?.unwrap_or_default(),
    };
    fields.finish()?;
    Ok(filter)
}

fn wire_options(mut fields: Fields) -> Result<QueryRequestOptions, String> {
    let from_time_path = fields.path("from_time");
    let from_time: Option<String> = fields.optional("from_time", time_text::EXPECTED)?;
    let options = QueryRequestOptions {
        since_sequence: fields.optional("since_sequence", INTEGER)?,
        from_time: None,
        from_interval: fields
            .optional("from_interval_ms", UNSIGNED)?
            .map(Duration::from_millis),
        from_now: fields.optional("from_now", "a boolean")?.unwrap_or(false),
        from_latest_schema_type: fields.optional("from_latest_schema_type", "a string")?,
        latest_n: fields.optional("latest_n", INTEGER)?,
        to_sequence: fields.optional("to_sequence", INTEGER)?,
        from_primary: fields
            .optional("from_primary", "a boolean")?
            .unwrap_or(false),
        at_least_sequence: fields.optional("at_least_sequence", INTEGER)?,
    };
    // The unknown fields are refused before the time is parsed, as
    // `erasure` does in `append.rs`.
    fields.finish()?;
    let from_time = from_time
        .map(|text| time_text::read(&from_time_path, &text))
        .transpose()?;
    Ok(QueryRequestOptions {
        from_time,
        ..options
    })
}
