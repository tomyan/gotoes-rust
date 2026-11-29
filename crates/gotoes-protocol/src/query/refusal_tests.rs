//! What `decode_query` refuses and what it reads as absent: one row per
//! field per kind of wrong input (`PROTOCOL.md`, section 2: a body "that is
//! not one JSON value of the stated shape, or that has a field this
//! document does not define" is refused, "naming the field"; "a server
//! must treat `null` as absent").

use gotoes::{Filter, QueryOptions};

use super::{QueryDecodeError, decode_query};

/// Where in the query object a field is.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Place {
    Top,
    Filter,
    Options,
}

/// A field, a value it accepts, and values of the wrong type or outside
/// what the field holds. Values are JSON text.
pub(super) struct Field {
    pub(super) place: Place,
    pub(super) name: &'static str,
    pub(super) valid: &'static str,
    wrong: &'static [&'static str],
}

const NOT_A_LIST_OF_STRINGS: &[&str] = &[
    r#""team:demo""#,
    "1",
    "true",
    "false",
    "{}",
    "[1]",
    "[null]",
    "[true]",
    "[{}]",
    r#"[["team:demo"]]"#,
    r#"["team:demo", 1]"#,
    r#"["team:demo", null]"#,
    r#"{"0":"team:demo"}"#,
];
const NOT_A_STRING: &[&str] = &["1", "0", "true", "false", "[]", "{}", r#"["delivery"]"#];
const NOT_AN_INTEGER: &[&str] = &[
    r#""100""#,
    r#""""#,
    "true",
    "false",
    "[]",
    "{}",
    "[100]",
    "1.5",
    "100.0",
    "-0.5",
    "-0",
    "1e2",
    "1E2",
    "100e0",
    "1.0e2",
    "9223372036854775808",
    "-9223372036854775809",
    "1e400",
];
const NOT_A_BOOLEAN: &[&str] = &[r#""true""#, r#""""#, "1", "0", "[]", "{}", "[true]"];
const NOT_AN_INTERVAL: &[&str] = &[
    r#""1500""#,
    "true",
    "false",
    "[]",
    "{}",
    "[1500]",
    "1.5",
    "1500.0",
    "1e3",
    "-1",
    "-1500",
    "-0",
    "-0.5",
    "18446744073709551616",
];
const NOT_A_LATEST_N: &[&str] = &[
    r#""5""#,
    "true",
    "false",
    "[]",
    "{}",
    "[5]",
    "1.5",
    "5.0",
    "1e1",
    "0",
    "101",
    "102",
    "1000",
    "-1",
    "-5",
    "-0",
    "4294967296",
    "4294967297",
];
const NOT_A_TIME: &[&str] = &[
    "1795947330",
    "true",
    "[]",
    "{}",
    r#""""#,
    r#""2026-11-29""#,
    r#""now""#,
    r#""2026-11-29T11:15:30+01:00""#,
    r#""2026-11-29T10:15:30+00:00""#,
    r#""2026-11-29T10:15:30z""#,
    r#""2026-11-29t10:15:30Z""#,
    r#""2026-11-29 10:15:30Z""#,
    r#""2026-11-29T10:15:30.1234567890Z""#,
    r#""2026-11-29T10:15:30.12345678901Z""#,
    r#""2026-11-29T10:15:30.12345678901234567890Z""#,
    r#""2026-11-29T10:15:30.Z""#,
    r#""2026-11-29T10:15:60Z""#,
    r#""2026-11-29T24:00:00Z""#,
    r#""2026-02-30T00:00:00Z""#,
    r#""2026-11-29T10:15:30Z ""#,
    r#"["2026-11-29T10:15:30Z"]"#,
];
const NOT_FILTERS: &[&str] = &[
    r#""a""#,
    "1",
    "true",
    "{}",
    "[1]",
    "[null]",
    "[[]]",
    r#"["a"]"#,
    "[true]",
    r#"[["team:demo"]]"#,
    r#"[[null,"delivery"]]"#,
    r#"[[["team:demo"],"delivery",["quote_received_v1"],"quote",["quote-1"]]]"#,
    r#"[[["team:demo"],"delivery","quote",["quote-1"],["quote_received_v1"]]]"#,
    "[[null,null,null,null,null]]",
    r#"[[[],"",[],"",[]]]"#,
    "[{},[]]",
    r#"{"owners":["team:demo"]}"#,
];
const NOT_OPTIONS: &[&str] = &[
    r#""a""#,
    "1",
    "true",
    "[]",
    "[{}]",
    "[100]",
    "[null,null]",
    "[null,null,null,null,null,null,null,null,null]",
    r#"[100,"2026-11-29T10:15:30Z",1500,true,"quote_received_v1",5,500,true,450]"#,
    "[100,null,null,null,null,null,500,null,null]",
];

pub(super) const FIELDS: &[Field] = &[
    Field {
        place: Place::Top,
        name: "filters",
        valid: "[{}]",
        wrong: NOT_FILTERS,
    },
    Field {
        place: Place::Top,
        name: "options",
        valid: r#"{"from_now":true}"#,
        wrong: NOT_OPTIONS,
    },
    Field {
        place: Place::Filter,
        name: "owners",
        valid: r#"["team:demo"]"#,
        wrong: NOT_A_LIST_OF_STRINGS,
    },
    Field {
        place: Place::Filter,
        name: "namespace",
        valid: r#""delivery""#,
        wrong: NOT_A_STRING,
    },
    Field {
        place: Place::Filter,
        name: "aggregate_type",
        valid: r#""quote""#,
        wrong: NOT_A_STRING,
    },
    Field {
        place: Place::Filter,
        name: "aggregate_ids",
        valid: r#"["quote-1"]"#,
        wrong: NOT_A_LIST_OF_STRINGS,
    },
    Field {
        place: Place::Filter,
        name: "schema_types",
        valid: r#"["quote_received_v1"]"#,
        wrong: NOT_A_LIST_OF_STRINGS,
    },
    Field {
        place: Place::Options,
        name: "since_sequence",
        valid: "100",
        wrong: NOT_AN_INTEGER,
    },
    Field {
        place: Place::Options,
        name: "from_time",
        valid: r#""2026-11-29T10:15:30Z""#,
        wrong: NOT_A_TIME,
    },
    Field {
        place: Place::Options,
        name: "from_interval_ms",
        valid: "1500",
        wrong: NOT_AN_INTERVAL,
    },
    Field {
        place: Place::Options,
        name: "from_now",
        valid: "true",
        wrong: NOT_A_BOOLEAN,
    },
    Field {
        place: Place::Options,
        name: "from_latest_schema_type",
        valid: r#""quote_received_v1""#,
        wrong: NOT_A_STRING,
    },
    Field {
        place: Place::Options,
        name: "latest_n",
        valid: "5",
        wrong: NOT_A_LATEST_N,
    },
    Field {
        place: Place::Options,
        name: "to_sequence",
        valid: "500",
        wrong: NOT_AN_INTEGER,
    },
    Field {
        place: Place::Options,
        name: "from_primary",
        valid: "true",
        wrong: NOT_A_BOOLEAN,
    },
    Field {
        place: Place::Options,
        name: "at_least_sequence",
        valid: "450",
        wrong: NOT_AN_INTEGER,
    },
];

/// A query object whose only content is `members` (JSON object members as
/// text) at `place`.
pub(super) fn query_with(place: Place, members: &str) -> String {
    match place {
        Place::Top => format!("{{{members}}}"),
        Place::Filter => format!(r#"{{"filters":[{{{members}}}]}}"#),
        Place::Options => format!(r#"{{"options":{{{members}}}}}"#),
    }
}

pub(super) fn member(name: &str, value: &str) -> String {
    format!(r#""{name}":{value}"#)
}

/// How a refusal of the value of `field` begins: the names of the fields
/// from the query object down to it, each followed by a colon.
fn field_path(field: &Field) -> String {
    match field.place {
        Place::Top => format!("{}: ", field.name),
        Place::Filter => format!("filters: {}: ", field.name),
        Place::Options => format!("options: {}: ", field.name),
    }
}

/// The message of the refusal, which must be an invalid request whether
/// the route is historical or live.
pub(super) fn refused(text: &str) -> String {
    let historical = decode_query(text.as_bytes(), false);
    let Err(QueryDecodeError::InvalidRequest(message)) = &historical else {
        panic!("must be refused as an invalid request: {text}; got {historical:?}");
    };
    assert_eq!(
        decode_query(text.as_bytes(), true),
        historical,
        "live: {text}"
    );
    assert_eq!(
        historical.as_ref().err().map(QueryDecodeError::kind),
        Some("invalid_request")
    );
    message.clone()
}

#[test]
fn given_each_field_with_a_value_it_accepts_then_the_query_decodes() {
    for field in FIELDS {
        let text = query_with(field.place, &member(field.name, field.valid));
        let absent = decode_query(query_with(field.place, "").as_bytes(), false);
        let decoded = decode_query(text.as_bytes(), false);
        assert!(decoded.is_ok(), "{text}: {decoded:?}");
        assert_ne!(
            decoded, absent,
            "the value of the row sets the field: {text}"
        );
    }
}

#[test]
fn given_each_field_as_null_then_it_is_read_as_absent() {
    for field in FIELDS {
        let text = query_with(field.place, &member(field.name, "null"));
        let absent = query_with(field.place, "");
        for stream in [false, true] {
            let decoded = decode_query(text.as_bytes(), stream);
            assert!(decoded.is_ok(), "{text}: {decoded:?}");
            assert_eq!(decoded, decode_query(absent.as_bytes(), stream), "{text}");
        }
    }
    let every_null = br#"{"filters":[{"owners":null,"namespace":null,"aggregate_type":null,"aggregate_ids":null,"schema_types":null}],"options":{"since_sequence":null,"from_time":null,"from_interval_ms":null,"from_now":null,"from_latest_schema_type":null,"latest_n":null,"to_sequence":null,"from_primary":null,"at_least_sequence":null}}"#;
    assert_eq!(
        decode_query(every_null, true),
        Ok((
            vec![Filter::default()],
            QueryOptions {
                stream: true,
                ..QueryOptions::default()
            }
        ))
    );
}

#[test]
fn given_each_field_with_a_value_of_the_wrong_type_or_range_then_it_is_refused() {
    let mut rows = 0;
    for field in FIELDS {
        for wrong in field.wrong {
            let text = query_with(field.place, &member(field.name, wrong));
            let message = refused(&text);
            let named = field_path(field);
            assert!(
                message.starts_with(&named),
                "{text} must name {named}: {message}"
            );
            rows += 1;
        }
    }
    assert_eq!(rows, 208, "every row of every field was checked");
}

#[test]
fn given_a_wrong_value_beside_valid_fields_then_it_is_still_refused() {
    for field in FIELDS.iter().filter(|field| field.place != Place::Top) {
        let other = FIELDS
            .iter()
            .find(|other| other.place == field.place && other.name != field.name)
            .expect("each place has two fields");
        for wrong in field.wrong {
            let first = format!(
                "{},{}",
                member(field.name, wrong),
                member(other.name, other.valid)
            );
            let last = format!(
                "{},{}",
                member(other.name, other.valid),
                member(field.name, wrong)
            );
            for members in [first, last] {
                let message = refused(&query_with(field.place, &members));
                let named = field_path(field);
                assert!(
                    message.starts_with(&named),
                    "{members} must name {named}: {message}"
                );
            }
        }
    }
}
