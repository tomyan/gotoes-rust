//! The open's refusals as text. Not in Go, which has no Durable Object
//! store; the texts are the `SQLite` store's, with this store's name.

use std::error::Error as _;

use gotoes_testkit::seq;

use crate::{OpenError, UnusableDatabase};

/// Each refusal, with its text.
fn cases() -> [(OpenError, &'static str); 6] {
    [
        (
            OpenError::Storage {
                detail: "Error: no such table: gotoes_events".to_owned(),
            },
            "durable object: open: Error: no such table: gotoes_events",
        ),
        (
            OpenError::Unusable(UnusableDatabase::UnknownSchemaVersion { found: 2 }),
            "durable object: open: the database's schema is version 2; this store reads version 1",
        ),
        (
            OpenError::Unusable(UnusableDatabase::MissingColumn {
                table: "gotoes_events",
                column: "created_seconds",
            }),
            "durable object: open: the table gotoes_events has no column created_seconds",
        ),
        (
            OpenError::SeedMismatch {
                seed: seq(120),
                stored: Some(seq(80)),
            },
            "durable object: the database's sequences start after 80, not after 120",
        ),
        (
            OpenError::SeedMismatch {
                seed: seq(120),
                stored: None,
            },
            "durable object: the database was created without a seed, not seeded after 120",
        ),
        (
            OpenError::SeedOutOfRange {
                seed: seq(i64::MAX),
            },
            "durable object: a seed of 9223372036854775807 is above 9007199254740991, the \
             largest sequence a JavaScript number holds exactly",
        ),
    ]
}

#[test]
fn given_open_errors_then_their_texts_say_what_was_refused() {
    for (error, text) in cases() {
        assert_eq!(error.to_string(), text);
        assert!(error.source().is_none(), "{text}");
    }
}
