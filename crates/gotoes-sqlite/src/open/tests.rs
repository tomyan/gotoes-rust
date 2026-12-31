//! Opening a store: a new database, a file opened again, the seed of its
//! sequences (founder decision 97), and the databases an open refuses. Not
//! in Go, which has no `SQLite` store.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use gotoes::{
    Clock, Delivery, EraserStore, EventStore, Filter, QueryOptions, QueryStart, Seq, Start,
};
use gotoes_testkit::ManualClock;
use rusqlite::Connection;

use crate::fixture_tests::{Blocking, Now, quote, scope, seq, stored_ids};
use crate::{Error, OpenError, OpenOptions, SqliteStore};

mod lock_tests;

/// A path for a database file in the system's temporary directory, unique
/// to the test, deleted with its journal when dropped.
struct TempPath(PathBuf);

impl TempPath {
    fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let file = format!("gotoes-sqlite-{name}-{}-{unique}.db", std::process::id());
        Self(std::env::temp_dir().join(file))
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        for suffix in ["", "-journal"] {
            let mut path = self.0.clone().into_os_string();
            path.push(suffix);
            let _ignored = std::fs::remove_file(path);
        }
    }
}

/// A store seeded after `seed`, in memory.
fn seeded(seed: i64) -> SqliteStore {
    OpenOptions::new()
        .seeded_after(seq(seed))
        .open_in_memory()
        .expect("a seeded store")
}

/// Where a historical read with `start` reports it starts.
fn reported_start(store: &SqliteStore, start: Start) -> Option<Seq> {
    let options = QueryOptions::default().with_start(start);
    let mut stream = store.query_events(Vec::new(), options).now();
    stream.start_after().now().expect("a start")
}

#[test]
fn given_a_new_store_then_its_first_event_is_sequence_1() {
    let store = SqliteStore::open_in_memory().expect("a store");

    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
    assert_eq!(
        store
            .event_by_seq_now(seq(1))
            .map(|event| event.metadata.id),
        Ok("quote-1".to_owned())
    );
}

#[test]
fn given_a_store_seeded_after_s_then_its_first_event_is_s_plus_1() {
    let store = seeded(120);

    assert_eq!(
        store.add_batch_now([quote("quote-1", "acme"), quote("quote-2", "swift")]),
        Ok(vec![seq(121), seq(122)])
    );
}

#[test]
fn given_a_seeded_store_then_sequences_up_to_the_seed_read_as_erased() {
    let store = seeded(120);

    for below in [1, 119, 120] {
        assert!(matches!(
            store.event_by_seq_now(seq(below)),
            Err(Error::EventNotFound(_))
        ));
    }
    assert_eq!(store.wait_for_sequence(seq(120)).now(), Ok(()));
    assert_eq!(
        store.wait_for_sequence(seq(121)).now(),
        Err(Error::SequenceNotAvailable { seq: seq(121) })
    );
}

#[test]
fn given_a_seeded_store_then_a_read_at_least_the_seed_is_committed_and_above_it_is_not() {
    let store = seeded(120);
    let at_least = |wanted: i64| {
        QueryOptions::default().with_delivery(Delivery::Historical(
            gotoes::HistoricalRead::default().with_at_least(seq(wanted)),
        ))
    };
    assert!(
        store
            .read_events(&[], &at_least(120))
            .is_ok_and(|events| events.is_empty())
    );
    assert!(matches!(
        store.read_events(&[], &at_least(121)),
        Err(Error::SequenceNotCommitted(_))
    ));
}

#[test]
fn given_a_seeded_store_then_now_and_an_empty_latest_n_start_after_the_highest_given() {
    let store = seeded(120);
    let latest = Start::LatestN(std::num::NonZeroU32::MIN);

    assert_eq!(reported_start(&store, Start::Now), Some(seq(120)));
    assert_eq!(reported_start(&store, latest.clone()), Some(seq(120)));
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    store
        .erase_aggregate_events(&scope("default", "quotes", "delivery", "delivery-1"))
        .now()
        .expect("erased");
    assert_eq!(reported_start(&store, Start::Now), Some(seq(121)));
    assert_eq!(reported_start(&store, latest), Some(seq(121)));
}

#[test]
fn given_a_seeded_store_when_read_after_a_sequence_below_the_seed_then_its_own_events_are_read() {
    let store = seeded(120);
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    let options = QueryOptions::default().with_start(Start::AfterSeq(seq(5)));

    let events = store
        .read_events(&[Filter::default()], &options)
        .expect("a read");

    assert_eq!(
        events
            .iter()
            .map(|event| event.metadata.seq)
            .collect::<Vec<_>>(),
        [seq(121)]
    );
    assert_eq!(
        reported_start(&store, Start::AfterSeq(seq(5))),
        Some(seq(5))
    );
}

#[test]
fn given_a_file_when_opened_again_then_its_events_are_kept_and_sequences_go_on() {
    let path = TempPath::new("reopen");
    {
        let store = SqliteStore::open(&path.0).expect("a new file");
        store
            .add_event_now(quote("quote-1", "acme"))
            .expect("appended");
        store
            .add_event_now(quote("quote-2", "swift"))
            .expect("appended");
        let delivery = scope("default", "quotes", "delivery", "delivery-1");
        assert_eq!(store.erase_aggregate_events(&delivery).now(), Ok(2));
    }
    let store = SqliteStore::open(&path.0).expect("the file again");

    assert_eq!(store.add_event_now(quote("quote-3", "rapid")), Ok(seq(3)));
    assert_eq!(stored_ids(&store), ["quote-3"]);
}

#[test]
fn given_a_seeded_file_when_opened_again_then_the_seed_is_checked_not_applied() {
    let path = TempPath::new("seed");
    let created = OpenOptions::new()
        .seeded_after(seq(120))
        .open(&path.0)
        .expect("a new file");
    created
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    drop(created);

    let same = OpenOptions::new().seeded_after(seq(120)).open(&path.0);
    assert!(same.is_ok(), "{same:?}");
    drop(same);
    let other = OpenOptions::new().seeded_after(seq(7)).open(&path.0);
    assert_eq!(
        other.err(),
        Some(OpenError::SeedMismatch {
            seed: seq(7),
            stored: Some(seq(120))
        })
    );
    let unseeded = SqliteStore::open(&path.0).expect("the file without a seed");
    assert_eq!(
        unseeded.add_event_now(quote("quote-2", "swift")),
        Ok(seq(122))
    );
}

#[test]
fn given_a_file_created_without_a_seed_when_opened_with_one_then_it_is_refused() {
    let path = TempPath::new("unseeded");
    drop(SqliteStore::open(&path.0).expect("a new file"));

    let seeded = OpenOptions::new().seeded_after(seq(3)).open(&path.0);

    assert_eq!(
        seeded.err(),
        Some(OpenError::SeedMismatch {
            seed: seq(3),
            stored: None
        })
    );
    let store = SqliteStore::open(&path.0).expect("the file again");
    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(1)));
}

#[test]
fn given_events_and_no_counter_when_opened_then_it_is_refused_and_nothing_is_changed() {
    let path = TempPath::new("no-counter");
    let store = SqliteStore::open(&path.0).expect("a new file");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    drop(store);
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch("DROP TABLE sequence_counter")
        .expect("dropped");

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Storage {
            detail: "the database holds events and no sequence counter".to_owned()
        })
    );
    let tables: i64 = raw
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'sequence_counter'",
            [],
            |row| row.get(0),
        )
        .expect("a count");
    assert_eq!(tables, 0, "the refused open created the counter");
}

/// The columns of the events table, as the store creates them.
const EVENT_COLUMNS: [(&str, &str); 17] = [
    ("seq", "INTEGER PRIMARY KEY"),
    ("owner", "TEXT"),
    ("namespace", "TEXT"),
    ("aggregate_type", "TEXT"),
    ("aggregate_id", "TEXT"),
    ("id", "TEXT"),
    ("schema_type", "TEXT"),
    ("created_seconds", "INTEGER"),
    ("created_nanos", "INTEGER"),
    ("created_offset", "INTEGER"),
    ("erasure", "INTEGER"),
    ("expires_seconds", "INTEGER"),
    ("expires_nanos", "INTEGER"),
    ("expires_offset", "INTEGER"),
    ("actor", "TEXT"),
    ("agent", "TEXT"),
    ("data", "TEXT"),
];

/// The columns of the counter table, as the store creates them.
const COUNTER_COLUMNS: [(&str, &str); 3] = [
    ("only", "INTEGER PRIMARY KEY"),
    ("last_seq", "INTEGER"),
    ("seed", "INTEGER"),
];

/// A file holding `table` with every column of `columns` but `missing`.
fn without_column(table: &str, columns: &[(&str, &str)], missing: &str) -> TempPath {
    let path = TempPath::new(&format!("{table}-{missing}"));
    let kept = columns
        .iter()
        .filter(|(name, _)| *name != missing)
        .map(|(name, kind)| format!("{name} {kind}"))
        .collect::<Vec<_>>()
        .join(", ");
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch(&format!("CREATE TABLE {table} ({kept})"))
        .expect("created");
    path
}

#[test]
fn given_a_table_without_a_column_the_store_uses_when_opened_then_it_is_refused() {
    let tables = [
        ("events", EVENT_COLUMNS.as_slice()),
        ("sequence_counter", COUNTER_COLUMNS.as_slice()),
    ];
    for (table, columns) in tables {
        for (missing, _) in columns {
            let path = without_column(table, columns, missing);

            let refused = SqliteStore::open(&path.0);

            // SQLite's message, with the statement rusqlite adds after it.
            let column = format!("no such column: {missing} ");
            assert!(
                matches!(&refused, Err(OpenError::Storage { detail }) if detail.starts_with(&column)),
                "{table} without {missing}: {refused:?}"
            );
        }
    }
}

#[test]
fn given_events_and_a_counter_table_without_its_row_when_opened_then_it_is_refused() {
    let path = TempPath::new("no-counter-row");
    let store = SqliteStore::open(&path.0).expect("a new file");
    store
        .add_event_now(quote("quote-1", "acme"))
        .expect("appended");
    drop(store);
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch("DELETE FROM sequence_counter")
        .expect("deleted");

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Storage {
            detail: "the database holds events and no sequence counter".to_owned()
        })
    );
    let rows: i64 = raw
        .query_row("SELECT COUNT(*) FROM sequence_counter", [], |row| {
            row.get(0)
        })
        .expect("a count");
    assert_eq!(rows, 0, "the refused open wrote a counter");
}

#[test]
fn given_a_path_in_a_missing_directory_when_opened_then_it_is_refused() {
    let path = std::env::temp_dir()
        .join("gotoes-sqlite-no-such-directory")
        .join("quotes.db");

    let refused = SqliteStore::open(path);

    assert!(
        matches!(refused, Err(OpenError::Storage { .. })),
        "{refused:?}"
    );
}

#[test]
fn given_open_errors_then_their_texts_say_what_was_refused() {
    let storage = OpenError::Storage {
        detail: "unable to open database file".to_owned(),
    };
    assert_eq!(
        storage.to_string(),
        "sqlite: open: unable to open database file"
    );
    let other = OpenError::SeedMismatch {
        seed: seq(7),
        stored: Some(seq(120)),
    };
    assert_eq!(
        other.to_string(),
        "sqlite: the database's sequences start after 120, not after 7"
    );
    let none = OpenError::SeedMismatch {
        seed: seq(7),
        stored: None,
    };
    assert_eq!(
        none.to_string(),
        "sqlite: the database was created without a seed, not seeded after 7"
    );
    assert!(std::error::Error::source(&storage).is_none());
}

#[test]
fn given_options_then_new_and_default_are_the_same_and_the_clock_is_the_stores() {
    assert_eq!(
        format!("{:?}", OpenOptions::new()),
        format!("{:?}", OpenOptions::default())
    );
    assert_eq!(
        format!("{:?}", OpenOptions::new().seeded_after(seq(9)).clone()),
        "OpenOptions { clock: SystemClock, seed: Some(Seq(9)) }"
    );
    let clock = ManualClock::default();
    let store = OpenOptions::new()
        .seeded_after(seq(9))
        .clock(clock.clone())
        .open_in_memory()
        .expect("a store");

    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(10)));
    let event = store.event_by_seq_now(seq(10)).expect("the event");
    assert_eq!(event.metadata.created, clock.now());
}

#[test]
fn given_a_counter_the_store_did_not_write_when_opened_then_it_is_refused() {
    let cases = [
        (
            "UPDATE sequence_counter SET last_seq = -1",
            "the sequence counter holds -1, below 0",
        ),
        (
            "UPDATE sequence_counter SET seed = 0",
            "the sequence counter's seed is 0, below 1",
        ),
        (
            "UPDATE sequence_counter SET last_seq = 4",
            "the sequence counter holds 4, below its seed 5",
        ),
    ];
    for (change, detail) in cases {
        for asked in [None, Some(seq(5))] {
            let path = TempPath::new("counter");
            let created = OpenOptions::new().seeded_after(seq(5)).open(&path.0);
            drop(created.expect("a new file"));
            let raw = Connection::open(&path.0).expect("the file");
            raw.execute_batch(change).expect("changed");
            let options = OpenOptions::new();
            let options = match asked {
                Some(seed) => options.seeded_after(seed),
                None => options,
            };

            let refused = options.open(&path.0);

            assert_eq!(
                refused.err(),
                Some(OpenError::Storage {
                    detail: detail.to_owned()
                }),
                "{change}, seed asked {asked:?}"
            );
        }
    }
}

// TIDY.md, "2026-12-30, slice SQ1", item 15 (`reviews/SQ1/adversary.md`,
// R3-1): the check of a counter below 0 does not depend on a seed.
#[test]
fn given_a_file_created_without_a_seed_and_its_counter_below_0_when_opened_then_it_is_refused() {
    let path = TempPath::new("unseeded-below-0");
    drop(SqliteStore::open(&path.0).expect("a new file"));
    let raw = Connection::open(&path.0).expect("the file");
    raw.execute_batch("UPDATE sequence_counter SET last_seq = -1")
        .expect("changed");

    let refused = SqliteStore::open(&path.0);

    assert_eq!(
        refused.err(),
        Some(OpenError::Storage {
            detail: "the sequence counter holds -1, below 0".to_owned()
        })
    );
}

#[test]
fn given_a_file_seeded_after_1_when_opened_again_with_that_seed_then_it_is_taken() {
    let path = TempPath::new("seed-1");
    drop(
        OpenOptions::new()
            .seeded_after(seq(1))
            .open(&path.0)
            .expect("a new file"),
    );

    let store = OpenOptions::new()
        .seeded_after(seq(1))
        .open(&path.0)
        .expect("the file again");

    assert_eq!(store.add_event_now(quote("quote-1", "acme")), Ok(seq(2)));
}
