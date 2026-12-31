//! The open's refusals as text. Not in Go, which has no Durable Object
//! store; the texts are the `SQLite` store's, with this store's name.

use std::error::Error as _;

use gotoes_testkit::seq;

use crate::OpenError;

#[test]
fn given_open_errors_then_their_texts_say_what_was_refused() {
    let cases = [
        (
            OpenError::Storage {
                detail: "the database's schema is version 2; this store reads version 1".to_owned(),
            },
            "durable object: open: the database's schema is version 2; this store reads version 1",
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
    ];

    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
        assert!(error.source().is_none(), "{text}");
    }
}
