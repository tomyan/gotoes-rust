//! Tests for the classes of errors. `golden/postgres_query.json` holds
//! what Go's `classifyReaderError`, `isWriteRefusal`, `isUnreachable` and
//! `serverNotAcceptingConnections` return for each error and code;
//! `golden/gen/postgres_query_gen_test.go.txt` writes it.

use serde::Deserialize;

use super::ErrorKind::{
    self, BadConnection, ConnectionRefused, ConnectionReset, DeadlineExceeded, EndOfFile,
    MalformedCheckpoint, Network, NoReply, ReferenceDown, UnexpectedEndOfFile,
};
use super::ReaderFailure::{self, Recoverable, Unrecoverable};
use super::{
    ErrorFacts, classify_reader_error, is_unreachable, is_write_refusal,
    server_not_accepting_connections,
};

const GOLDEN: &str = include_str!("../../../../golden/postgres_query.json");

#[derive(Deserialize)]
struct Golden {
    errors: Vec<ErrorCase>,
    codes: Vec<CodeCase>,
}

#[derive(Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "one field for each value of a row of the golden file"
)]
struct ErrorCase {
    name: String,
    sqlstate: Option<String>,
    kinds: Vec<String>,
    check_ended: bool,
    caller_ended: bool,
    reader_failure: String,
    write_refusal: bool,
    unreachable: bool,
}

#[derive(Deserialize)]
struct CodeCase {
    code: String,
    not_accepting: bool,
    panics: bool,
}

const ALL_KINDS: [(&str, ErrorKind); 10] = [
    ("malformed_checkpoint", MalformedCheckpoint),
    ("reference_down", ReferenceDown),
    ("no_reply", NoReply),
    ("bad_connection", BadConnection),
    ("deadline_exceeded", DeadlineExceeded),
    ("end_of_file", EndOfFile),
    ("unexpected_end_of_file", UnexpectedEndOfFile),
    ("connection_refused", ConnectionRefused),
    ("connection_reset", ConnectionReset),
    ("network", Network),
];

fn golden() -> Golden {
    serde_json::from_str(GOLDEN).expect("the golden file decodes")
}

fn kind_named(name: &str) -> ErrorKind {
    ALL_KINDS
        .iter()
        .find(|(listed, _)| *listed == name)
        .map_or_else(
            || panic!("the golden file names an unknown kind {name:?}"),
            |(_, kind)| *kind,
        )
}

fn failure_named(name: &str) -> ReaderFailure {
    match name {
        "recoverable" => Recoverable,
        "unrecoverable" => Unrecoverable,
        other => panic!("the golden file names an unknown reader failure {other:?}"),
    }
}

// Go: reader_error_class.go and endpoint_reachability.go, as recorded by
// the generator: every SQLSTATE Go names, samples of each class of the
// PostgreSQL error code table, texts one character from a named code, each
// error without a code that Go tells apart, alone and joined with a
// PostgreSQL error, under each state of the two contexts.
#[test]
fn given_each_error_when_classed_then_the_three_answers_are_gos() {
    let cases = golden().errors;
    assert_eq!(cases.len(), 879, "the cases the generator writes");
    for case in cases {
        let label = format!(
            "{:?}, check ended {}, caller ended {}",
            case.name, case.check_ended, case.caller_ended
        );
        let kinds: Vec<ErrorKind> = case.kinds.iter().map(|name| kind_named(name)).collect();
        let facts = ErrorFacts {
            sqlstate: case.sqlstate.as_deref(),
            kinds: &kinds,
        };

        assert_eq!(
            classify_reader_error(&facts),
            failure_named(&case.reader_failure),
            "{label}"
        );
        assert_eq!(is_write_refusal(&facts), case.write_refusal, "{label}");
        assert_eq!(
            is_unreachable(&facts, case.check_ended, case.caller_ended),
            case.unreachable,
            "{label}"
        );
    }
}

// The table above proves nothing about a kind or an answer it never holds.
#[test]
fn given_the_golden_errors_then_every_kind_occurs() {
    let cases = golden().errors;
    for (name, _) in ALL_KINDS {
        assert!(
            cases
                .iter()
                .any(|case| case.kinds.iter().any(|kind| kind == name)),
            "no error of kind {name}"
        );
    }
}

#[test]
fn given_the_golden_errors_then_every_reader_failure_occurs_with_and_without_a_write_refusal() {
    let cases = golden().errors;
    for (failure, refusal) in [
        ("recoverable", true),
        ("recoverable", false),
        ("unrecoverable", true),
        ("unrecoverable", false),
    ] {
        assert!(
            cases
                .iter()
                .any(|case| case.reader_failure == failure && case.write_refusal == refusal),
            "no error that is {failure} with write refusal {refusal}"
        );
    }
}

#[test]
fn given_the_golden_errors_then_both_answers_on_reachability_occur_under_each_state_of_the_contexts()
 {
    let cases = golden().errors;
    for wanted in [
        (false, false, false),
        (false, false, true),
        (true, false, false),
        (true, false, true),
        (false, true, false),
        (false, true, true),
        (true, true, false),
        (true, true, true),
    ] {
        assert!(
            cases
                .iter()
                .any(|case| (case.check_ended, case.caller_ended, case.unreachable) == wanted),
            "no error with (check ended, caller ended, unreachable) {wanted:?}"
        );
    }
}

// Go: endpoint_reachability.go, serverNotAcceptingConnections, as recorded
// by the generator. Go panics for a code shorter than two bytes
// (pq.ErrorCode.Class slices the first two); library code here does not
// panic, and such a code is not in class 08, so the answer is false.
#[test]
fn given_each_code_then_whether_the_server_is_not_accepting_connections_is_gos() {
    let cases = golden().codes;
    assert_eq!(cases.len(), 140, "the cases the generator writes");
    for case in &cases {
        let wanted = case.not_accepting && !case.panics;
        assert_eq!(
            server_not_accepting_connections(&case.code),
            wanted,
            "code {:?}",
            case.code
        );
    }
    let panicking: Vec<&str> = cases
        .iter()
        .filter(|case| case.panics)
        .map(|case| case.code.as_str())
        .collect();
    assert_eq!(
        panicking,
        ["8", "0", "5", ""],
        "the codes for which Go panics"
    );
}

const fn code(sqlstate: &'static str) -> ErrorFacts<'static> {
    ErrorFacts {
        sqlstate: Some(sqlstate),
        kinds: &[],
    }
}

const fn kinds(kinds: &'static [ErrorKind]) -> ErrorFacts<'static> {
    ErrorFacts {
        sqlstate: None,
        kinds,
    }
}

/// The cases of Go's `TestClassifyReaderError`, each Go error written as
/// what `classifyReaderError` inspects of it.
const CLASSIFY_CASES: [(&str, ErrorFacts<'_>, ReaderFailure); 19] = [
    ("read-only transaction (25006)", code("25006"), Recoverable),
    ("insufficient privilege (42501)", code("42501"), Recoverable),
    ("undefined table (42P01)", code("42P01"), Unrecoverable),
    (
        "a checkpoint row that does not decode",
        kinds(&[MalformedCheckpoint]),
        Unrecoverable,
    ),
    (
        "a checkpoint row whose id and payload disagree",
        kinds(&[MalformedCheckpoint]),
        Unrecoverable,
    ),
    (
        "an unrecoverable code wrapped twice",
        code("42P01"),
        Unrecoverable,
    ),
    (
        "an unrecoverable code inside a join",
        code("42P01"),
        Unrecoverable,
    ),
    ("lock not available (55P03)", code("55P03"), Recoverable),
    ("admin shutdown (57P01)", code("57P01"), Recoverable),
    ("connection failure (08006)", code("08006"), Recoverable),
    ("too many connections (53300)", code("53300"), Recoverable),
    ("serialization failure (40001)", code("40001"), Recoverable),
    ("deadlock (40P01)", code("40P01"), Recoverable),
    ("query canceled (57014)", code("57014"), Recoverable),
    (
        "a bad pooled connection",
        kinds(&[BadConnection]),
        Recoverable,
    ),
    (
        "a connection cut mid-reply",
        kinds(&[UnexpectedEndOfFile]),
        Recoverable,
    ),
    (
        "a reset connection",
        kinds(&[ConnectionReset, Network]),
        Recoverable,
    ),
    (
        "a deadline",
        kinds(&[DeadlineExceeded, Network]),
        Recoverable,
    ),
    ("an error with no code", kinds(&[]), Recoverable),
];

// Go: reader_error_class_test.go,
// TestClassifyReaderError_SortsUnrecoverableFromRecoverableFailures.
#[test]
fn classify_reader_error_sorts_unrecoverable_from_recoverable_failures() {
    for (name, facts, wanted) in CLASSIFY_CASES {
        assert_eq!(classify_reader_error(&facts), wanted, "{name}");
    }
}

// Go: endpoint_reachability_internal_test.go,
// TestServerNotAcceptingConnections_GivenEachSQLState_ThenOnlyTheConnectionRefusalsCount.
#[test]
fn given_each_sqlstate_then_only_the_connection_refusals_count() {
    let cases = [
        ("57P01", true),  // admin_shutdown
        ("57P02", true),  // crash_shutdown
        ("57P03", true),  // cannot_connect_now
        ("53300", true),  // too_many_connections
        ("08000", true),  // connection_exception
        ("08006", true),  // connection_failure
        ("08001", true),  // sqlclient_unable_to_establish_sqlconnection
        ("08004", true),  // sqlserver_rejected_establishment_of_sqlconnection
        ("08P01", false), // protocol_violation: the server answered
        ("28P01", false), // invalid_password
        ("28000", false), // invalid_authorization_specification
        ("3D000", false), // invalid_catalog_name: no such database
        ("42P01", false), // undefined_table
        ("42501", false), // insufficient_privilege
        ("53200", false), // out_of_memory
    ];
    for (sqlstate, wanted) in cases {
        assert_eq!(
            server_not_accepting_connections(sqlstate),
            wanted,
            "{sqlstate}"
        );
    }
}

// Go: reader_error_class.go, writeRefusalCodes and unrecoverableReaderCodes
// hold whole codes; a code that only begins or ends like one is not it.
#[test]
fn given_a_code_one_character_from_a_named_code_then_it_is_not_that_code() {
    for near in [
        "25005", "2500", "250060", "42500", "4250", "425010", "42P0", "42P010", "42p01",
    ] {
        assert!(!is_write_refusal(&code(near)), "{near}");
        assert_eq!(classify_reader_error(&code(near)), Recoverable, "{near}");
    }
    assert!(is_write_refusal(&code("25006")));
    assert!(is_write_refusal(&code("42501")));
    assert!(!is_write_refusal(&code("42P01")));
    assert!(!is_write_refusal(&kinds(&[MalformedCheckpoint, Network])));
}

// Go: endpoint_reachability.go, isUnreachable. A deadline counts only while
// the check's context has ended and the caller's has not; shown with an
// error the server also answered (28P01), so that no later rule decides.
#[test]
fn given_a_deadline_then_it_is_unreachable_only_when_the_check_ended_and_the_caller_did_not() {
    let facts = ErrorFacts {
        sqlstate: Some("28P01"),
        kinds: &[DeadlineExceeded, Network],
    };

    assert!(is_unreachable(&facts, true, false));
    assert!(!is_unreachable(&facts, false, false));
    assert!(!is_unreachable(&facts, true, true));
    assert!(!is_unreachable(&facts, false, true));
}

// Go: endpoint_reachability.go, isUnreachable: a PostgreSQL error in the
// chain decides before the net.Error test is reached.
#[test]
fn given_a_network_error_with_a_sqlstate_then_the_sqlstate_decides() {
    assert!(is_unreachable(&kinds(&[Network]), false, false));
    assert!(!is_unreachable(
        &ErrorFacts {
            sqlstate: Some("28P01"),
            kinds: &[Network]
        },
        false,
        false
    ));
    assert!(is_unreachable(
        &ErrorFacts {
            sqlstate: Some("57P03"),
            kinds: &[]
        },
        false,
        false
    ));
    assert!(!is_unreachable(&kinds(&[]), true, false));
}
