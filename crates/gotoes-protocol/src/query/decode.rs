//! The decoding of a query request's JSON through [`Fields`], read strictly
//! as `PROTOCOL.md` section 2 reads a request.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use std::time::Duration;

use crate::fields::Fields;
use crate::time_text;

use super::{QueryFilter, QueryRequest, QueryRequestOptions};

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
        limit: fields.optional("limit", INTEGER)?,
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
