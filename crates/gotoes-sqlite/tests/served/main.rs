//! The server's tests on this store (founder decision 105): Go's contract
//! suites on a `gotoes_client::Client` of a `gotoes_server::Server` over a
//! `SQLite` store on a database file, served on a loopback socket, as
//! `gotoes-postgres`'s `database_tests/served_kit_tests.rs` runs them on
//! the PostgreSQL store and `gotoes-client`'s `tests/contracts/` on the
//! memory store; the server's start frame and shutdown on this store; and
//! an append behind another connection's write lock on the file.
//! Each module is marked `#[cfg(test)]` so that clippy reads its helpers
//! as test code, as in `gotoes-client`'s `tests/contracts/`.

#[cfg(test)]
mod factory;
#[cfg(test)]
mod locked;
#[cfg(test)]
mod shutdown;
#[cfg(test)]
mod start;
#[cfg(test)]
mod suites;

#[cfg(test)]
#[path = "../../../gotoes-server/tests/support/graceful.rs"]
mod graceful;
#[cfg(test)]
#[path = "../../../gotoes-server/tests/support/next_seq.rs"]
mod next_seq;
#[cfg(test)]
#[path = "../../../gotoes-server/tests/support/serve.rs"]
mod serve;
#[cfg(test)]
#[path = "../support/temp_path.rs"]
mod temp_path;
