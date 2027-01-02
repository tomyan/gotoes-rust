//! A path for a database file in the system's temporary directory, for the
//! tests that open a file: `src/open/tests.rs`, `tests/sequences.rs`,
//! `tests/served/main.rs` and `gotoes-dev-server`'s `tests/sqlite_file.rs`
//! include this file with `#[path]`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// A path for a database file in the system's temporary directory, unique
/// to the test, deleted with its journal when dropped.
pub(crate) struct TempPath(pub(crate) PathBuf);

impl TempPath {
    /// A path named for `name`, this process and a counter, so that two
    /// tests of one name, or two runs at once, do not share a file.
    pub(crate) fn new(name: &str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let unique = NEXT.fetch_add(1, Ordering::Relaxed);
        let file = format!("gotoes-sqlite-{name}-{}-{unique}.db", std::process::id());
        Self(std::env::temp_dir().join(file))
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        for suffix in ["", "-journal", "-wal", "-shm"] {
            let mut path = self.0.clone().into_os_string();
            path.push(suffix);
            let _ignored = std::fs::remove_file(path);
        }
    }
}
