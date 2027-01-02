//! Which store the variable names. New in slice SQ4: Go has no server
//! binary at `8fb72a1`.

use std::ffi::OsString;
use std::path::PathBuf;

use super::{Backend, EmptyFile, backend};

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
