//! The text of each reason a database is refused for, on the
//! `UnusableDatabase` of the crate that compiles this file: the `SQLite`
//! store's and the Durable Object store's, whose texts are the same but
//! for the name of the events table (`table!`). The texts are the
//! `Storage` details slices SQ2 and DO2 gave for the same cases, but for a
//! missing column (`MAPPING.md`, Areas Q and O, the `UnusableDatabase`
//! rows). Each crate's `unusable/tests.rs` declares this file (factoring
//! finding 195).

use crate::UnusableDatabase;

/// The reasons of the counter, with the text the row gives each.
fn counter_cases() -> [(UnusableDatabase, &'static str); 5] {
    [
        (
            UnusableDatabase::EventsWithoutCounter,
            "the database holds events and no sequence counter",
        ),
        (
            UnusableDatabase::NoCounter,
            "the sequence counter is missing",
        ),
        (
            UnusableDatabase::CounterBelowZero { last: -1 },
            "the sequence counter holds -1, below 0",
        ),
        (
            UnusableDatabase::SeedBelowOne { seed: 0 },
            "the sequence counter's seed is 0, below 1",
        ),
        (
            UnusableDatabase::CounterBelowSeed { last: 4, seed: 5 },
            "the sequence counter holds 4, below its seed 5",
        ),
    ]
}

/// The reasons of the schema, with the text the row gives each.
fn schema_cases() -> [(UnusableDatabase, &'static str); 5] {
    [
        (
            UnusableDatabase::UnknownSchemaVersion { found: 2 },
            "the database's schema is version 2; this store reads version 1",
        ),
        (
            UnusableDatabase::UnknownSchemaVersion { found: 1 },
            "the database's schema is version 1; this store reads version 1",
        ),
        (
            UnusableDatabase::UnknownSchemaVersion { found: 0 },
            "the database's schema version is 0, below 1",
        ),
        (
            UnusableDatabase::UnknownSchemaVersion { found: -3 },
            "the database's schema version is -3, below 1",
        ),
        (
            UnusableDatabase::MissingColumn {
                table: table!(events),
                column: "created_seconds",
            },
            concat!(
                "the table ",
                table!(events),
                " has no column created_seconds"
            ),
        ),
    ]
}

#[test]
fn given_each_reason_when_it_is_written_then_it_gives_the_row_s_text() {
    for (reason, text) in counter_cases().into_iter().chain(schema_cases()) {
        assert_eq!(reason.to_string(), text, "{reason:?}");
    }
}

#[test]
fn given_a_reason_when_it_is_an_error_then_it_has_no_source() {
    let reason = UnusableDatabase::NoCounter;

    assert!(std::error::Error::source(&reason).is_none());
}
