//! The protocol suite: `PROTOCOL.md` version 1's wire rules, checked with
//! plain HTTP against a server given by its base URL, apart from
//! `gotoes-client` and the contract suites (`PLAN.md` phase B step 5).
//! Each check is an `async fn` taking the base URL. The tests run each
//! against the base URL in `GOTOES_PROTOCOL_BASE_URL` when it is set, and
//! otherwise against this crate's server over a memory store, served on a
//! loopback port, which is what the gate runs. A check makes its own
//! events, under names unique to the run, and reads back only those, so a
//! server that already holds events can be checked. Each module is marked
//! `#[cfg(test)]` so that clippy reads its helpers as test code.

#[cfg(test)]
mod appends;
#[cfg(test)]
mod batches;
#[cfg(test)]
mod conventions;
#[cfg(test)]
mod events;
#[cfg(test)]
mod queries;
#[cfg(test)]
mod reads;
#[cfg(test)]
mod refusals;
#[cfg(test)]
mod streams;
#[cfg(test)]
mod target;
#[cfg(test)]
mod wire;
