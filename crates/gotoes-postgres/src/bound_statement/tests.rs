//! What the tests of this crate's statements share: the reference file
//! `golden/postgres_erasure.json`, which
//! `golden/gen/postgres_erasure_gen_test.go.txt` writes from the Go code, and
//! a statement written the way that file records one.

use serde::Deserialize;
use time::format_description::well_known::Rfc3339;

use super::{BoundStatement, Parameter};

pub(crate) const GOLDEN: &str = include_str!("../../../../golden/postgres_erasure.json");

/// A statement as the Go generator recorded it: the SQL text, and each
/// argument as the Go type the driver received, a colon, and its value.
#[derive(Debug, Deserialize, PartialEq, Eq)]
pub(crate) struct Sent {
    pub(crate) sql: String,
    pub(crate) args: Vec<String>,
}

/// `statement` in the generator's form. A time is written as Go's
/// `time.RFC3339Nano` writes it, offset included.
pub(crate) fn sent(statement: &BoundStatement) -> Sent {
    let args = statement
        .parameters
        .iter()
        .map(|parameter| match parameter {
            Parameter::Timestamp(time) => {
                format!("time:{}", time.format(&Rfc3339).expect("the time formats"))
            }
            Parameter::BigInt(number) => format!("int64:{number}"),
            Parameter::Text(text) => format!("string:{text}"),
        })
        .collect();
    Sent {
        sql: statement.sql.clone(),
        args,
    }
}

#[test]
fn given_a_statement_when_written_in_the_generators_form_then_each_parameter_has_its_go_type_and_value()
 {
    let statement = BoundStatement {
        sql: "SELECT $1, $2, $3".to_owned(),
        parameters: vec![
            Parameter::Timestamp(
                time::OffsetDateTime::from_unix_timestamp_nanos(1_795_927_230_500_000_000)
                    .expect("in range")
                    .to_offset(time::UtcOffset::from_hms(5, 30, 0).expect("an offset")),
            ),
            Parameter::BigInt(-41),
            Parameter::Text("team:demo".to_owned()),
        ],
    };

    assert_eq!(
        sent(&statement),
        Sent {
            sql: "SELECT $1, $2, $3".to_owned(),
            args: vec![
                "time:2026-11-29T10:10:30.5+05:30".to_owned(),
                "int64:-41".to_owned(),
                "string:team:demo".to_owned(),
            ],
        }
    );
}

/// The [`TableName`] for a table name the erasure generator gave Go, or
/// `None` for one the check refuses, which is counted in `refused`. The
/// generator sets on a built store fifteen names Go's constructor refuses
/// (`MAPPING.md`, "Erasure SQL and notifications"), to record that Go
/// writes them as given; a `TableName` cannot hold them, so no statement
/// can be built for them.
pub(crate) fn accepted_table(table: &str, refused: &mut usize) -> Option<crate::TableName> {
    let accepted = crate::TableName::try_from(table).ok();
    *refused += usize::from(accepted.is_none());
    accepted
}
