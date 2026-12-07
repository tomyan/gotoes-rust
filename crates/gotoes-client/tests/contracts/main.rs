//! Go's contract suites (`internal/testutil`), from `gotoes-testkit`, run
//! on this client, and the tests Go runs on every store
//! (`RunWithAllStores`), run on the memory store and the client. Each
//! case's client talks over a loopback socket to a `gotoes_server::Server`
//! over a new memory store (`remote`), as Go's `MemoryClientServerFactory`
//! (`internal/testutil/harness.go`) makes a client of an `eventserver`
//! over a started memory store. `PLAN.md` phase B step 5. Each module is
//! marked `#[cfg(test)]` so that clippy reads its helpers as test code.

#[cfg(test)]
mod all_stores;
#[cfg(test)]
mod lifecycle;
#[cfg(test)]
mod remote;
#[cfg(test)]
mod suites;
