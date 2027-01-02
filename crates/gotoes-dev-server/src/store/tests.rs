//! Which store the variable names. New in slice SQ4: Go has no server
//! binary at `8fb72a1`.

use std::ffi::OsString;
use std::path::PathBuf;

use gotoes_memorystore::MemoryStore;
use gotoes_sqlite::SqliteStore;

use super::{Backend, EmptyFile, Served, backend};

#[test]
fn given_the_variable_unset_then_the_memory_store_is_served() {
    assert_eq!(backend(None), Ok(Backend::Memory));
}

#[test]
fn given_a_path_then_the_sqlite_store_on_it_is_served() {
    let path = OsString::from("/data/quotes.db");
    assert_eq!(
        backend(Some(path)),
        Ok(Backend::SqliteFile(PathBuf::from("/data/quotes.db")))
    );
    assert_eq!(
        backend(Some(OsString::from(" "))),
        Ok(Backend::SqliteFile(PathBuf::from(" ")))
    );
}

#[cfg(unix)]
#[test]
fn given_a_path_that_is_not_utf8_then_it_is_served_as_the_system_gives_it() {
    use std::os::unix::ffi::OsStringExt;
    let path = OsString::from_vec(b"/data/quotes-\xff.db".to_vec());
    assert_eq!(
        backend(Some(path.clone())),
        Ok(Backend::SqliteFile(PathBuf::from(path)))
    );
}

#[test]
fn given_an_empty_value_then_it_is_refused_with_the_rows_text() {
    assert_eq!(backend(Some(OsString::new())), Err(EmptyFile));
    assert_eq!(
        EmptyFile.to_string(),
        "GOTOES_DEV_SERVER_SQLITE_FILE is empty: set it to the path of a SQLite database file, or unset it to serve a memory store"
    );
}

// New (slice SQ4): the binary starts each store once and closes it, and
// each call reaches the store: a second start is refused as already
// started, and a start after the close as closed.
#[tokio::test]
async fn given_each_store_then_start_and_close_serving_start_and_close_it() {
    let memory = MemoryStore::new();
    assert_lifecycle(
        &memory,
        "memorystore: store already started",
        "memorystore: store closed; a closed store cannot be started",
    );
    let sqlite = SqliteStore::open_in_memory().expect("a store");
    assert_lifecycle(
        &sqlite,
        "sqlite: store already started",
        "sqlite: store closed; a closed store cannot be started",
    );
}

/// Starts `store`, starts it again, closes it and starts it once more,
/// checking each result against the store's texts.
fn assert_lifecycle(store: &impl Served, already_started: &str, closed: &str) {
    assert_eq!(store.start_serving(), Ok(()));
    assert_eq!(store.start_serving(), Err(already_started.to_owned()));
    store.close_serving();
    assert_eq!(store.start_serving(), Err(closed.to_owned()));
}
