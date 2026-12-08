//! The erasure statements and rules against `golden/postgres_erasure.json`:
//! every case the Go generator recorded, compared byte for byte.

use gotoes::{EraseScope, Seq};
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::aggregate::erase_aggregate_statement;
use super::expired::{ERASURE_BATCH_SIZE, erase_expired_statement, erasure_overdue_statement};
use super::expiry::{EXPIRED_ERASURE_INTERVAL, EXPIRED_ERASURE_MARGIN, erasable_before};
use crate::bound_statement::tests::{GOLDEN, Sent, accepted_table, sent};
use crate::fixture_tests::seq;

#[derive(Deserialize)]
struct Golden {
    constants: Constants,
    erase_expired: Vec<EraseExpired>,
    erasure_overdue: Vec<Overdue>,
    erasable_before: Vec<ErasableBefore>,
    expiry: Vec<Expiry>,
    erase_aggregate: Vec<EraseAggregate>,
}

#[derive(Deserialize)]
struct Constants {
    expired_erasure_interval_nanos: i128,
    expired_erasure_margin_nanos: i128,
    erasure_batch_size: i64,
}

#[derive(Deserialize)]
struct EraseExpired {
    table: String,
    watermark: i64,
    batch_size: i64,
    sent: Option<Sent>,
    error: String,
}

#[derive(Deserialize)]
struct Overdue {
    table: String,
    now: String,
    bound: i64,
    sent: Sent,
}

#[derive(Deserialize)]
struct ErasableBefore {
    now: String,
    #[serde(rename = "erasable_before")]
    result: String,
    unix_nanos: String,
}

#[derive(Deserialize)]
struct Expiry {
    name: String,
    expires: String,
    now: String,
    erasable: bool,
}

#[derive(Deserialize)]
struct EraseAggregate {
    table: String,
    owner: String,
    namespace: String,
    aggregate_type: String,
    aggregate_id: String,
    sent: Option<Sent>,
    error: String,
    scope_error: String,
}

fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("golden/postgres_erasure.json decodes")
}

fn time(text: &str) -> OffsetDateTime {
    OffsetDateTime::parse(text, &Rfc3339).expect("a time the generator wrote")
}

fn error_text<T, E: ToString>(result: &Result<T, E>) -> String {
    result
        .as_ref()
        .err()
        .map(ToString::to_string)
        .unwrap_or_default()
}

#[test]
fn given_gos_constants_then_the_interval_margin_and_batch_size_are_the_same() {
    let constants = golden().constants;

    assert_eq!(
        EXPIRED_ERASURE_INTERVAL.whole_nanoseconds(),
        constants.expired_erasure_interval_nanos
    );
    assert_eq!(
        EXPIRED_ERASURE_MARGIN.whole_nanoseconds(),
        constants.expired_erasure_margin_nanos
    );
    assert_eq!(ERASURE_BATCH_SIZE, constants.erasure_batch_size);
}

#[test]
fn given_each_clock_reading_go_was_given_then_erasable_before_is_the_instant_go_computes_in_utc() {
    let cases = golden().erasable_before;
    assert_eq!(cases.len(), 13, "the number of cases the generator writes");
    for case in cases {
        let result = erasable_before(time(&case.now));

        assert_eq!(
            result.format(&Rfc3339).expect("the time formats"),
            case.result,
            "now {}",
            case.now
        );
        if !case.unix_nanos.is_empty() {
            assert_eq!(result.unix_timestamp_nanos().to_string(), case.unix_nanos);
        }
    }
}

#[test]
fn given_each_expiry_and_run_time_go_was_given_then_the_event_is_erasable_exactly_when_go_says() {
    let cases = golden().expiry;
    assert_eq!(cases.len(), 44, "the number of cases the generator writes");
    for case in cases {
        let erasable = time(&case.expires) < erasable_before(time(&case.now));

        assert_eq!(
            erasable, case.erasable,
            "{}: expires {}, now {}",
            case.name, case.expires, case.now
        );
    }
}

#[test]
fn given_each_erase_expired_call_go_was_given_then_the_statement_or_refusal_is_gos() {
    let golden = golden();
    assert_eq!(
        golden.erase_expired.len(),
        57,
        "the number of cases the generator writes"
    );
    let (mut refused, mut below_zero) = (0, 0);
    for case in &golden.erase_expired {
        let Some(table) = accepted_table(&case.table, &mut refused) else {
            continue;
        };
        let Ok(watermark) = as_seq(case.watermark) else {
            below_zero += 1;
            continue;
        };
        // Go's store reads the clock itself, so the generator recorded its
        // first argument as "now less the margin". Every clock reading of
        // the erasable_before table stands in for it.
        for clock in &golden.erasable_before {
            let result =
                erase_expired_statement(&table, time(&clock.now), watermark, case.batch_size);

            let expected = case.sent.as_ref().map(|sent| Sent {
                sql: sent.sql.clone(),
                args: expected_args(&sent.args, &clock.result),
            });
            assert_eq!(
                result.as_ref().ok().map(sent),
                expected,
                "table {}",
                case.table
            );
            assert_eq!(error_text(&result), case.error);
        }
    }
    assert_eq!((refused, below_zero), (15, 12));
}

/// The watermark or bound Go was given, as this port takes it: 0 is none,
/// and one below 0 has no form (founder decision 36), so the case goes:
/// `Err` of it.
fn as_seq(go: i64) -> Result<Option<Seq>, i64> {
    match go {
        ..0 => Err(go),
        0 => Ok(None),
        _ => Ok(Some(seq(go))),
    }
}

fn expected_args(recorded: &[String], erasable_before: &str) -> Vec<String> {
    assert_eq!(recorded[0], "time:now-margin");
    let mut args = recorded.to_vec();
    args[0] = format!("time:{erasable_before}");
    args
}

#[test]
fn given_each_erasure_overdue_read_go_was_given_then_the_statement_is_gos() {
    let cases = golden().erasure_overdue;
    assert_eq!(cases.len(), 40, "the number of cases the generator writes");
    let (mut refused, mut below_zero) = (0, 0);
    for case in cases {
        let Some(table) = accepted_table(&case.table, &mut refused) else {
            continue;
        };
        let Ok(bound) = as_seq(case.bound) else {
            below_zero += 1;
            continue;
        };
        let statement = erasure_overdue_statement(&table, time(&case.now), bound);

        assert_eq!(
            sent(&statement),
            case.sent,
            "table {}, now {}",
            case.table,
            case.now
        );
    }
    assert_eq!((refused, below_zero), (15, 2));
}

#[test]
fn given_each_erase_aggregate_call_go_was_given_then_the_statement_or_refusal_is_gos() {
    let cases = golden().erase_aggregate;
    assert_eq!(cases.len(), 116, "the number of cases the generator writes");
    let mut refused = 0;
    for case in cases {
        let Some(table) = accepted_table(&case.table, &mut refused) else {
            continue;
        };
        // Go checks the scope inside the call; here it is checked when it
        // is made, and a refused one has no statement.
        let result = EraseScope::new(
            case.owner.clone(),
            case.namespace.clone(),
            case.aggregate_type.clone(),
            case.aggregate_id.clone(),
        )
        .map(|scope| erase_aggregate_statement(&table, &scope));

        assert_eq!(
            result.as_ref().ok().map(sent),
            case.sent,
            "owner {:?}",
            case.owner
        );
        assert_eq!(error_text(&result), case.error);
    }
    assert_eq!(refused, 15);
}

#[test]
fn given_each_erase_scope_go_was_given_then_it_is_accepted_or_refused_with_gos_text() {
    let cases = golden().erase_aggregate;
    let refused = cases
        .iter()
        .filter(|case| !case.scope_error.is_empty())
        .count();
    assert_eq!(refused, 15, "every combination with a parameter empty");
    for case in cases {
        let result = EraseScope::new(
            case.owner.clone(),
            case.namespace.clone(),
            case.aggregate_type.clone(),
            case.aggregate_id.clone(),
        );

        assert_eq!(
            error_text(&result),
            case.scope_error,
            "owner {:?}",
            case.owner
        );
    }
}
