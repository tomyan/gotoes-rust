//! Typed errors across the wire (slice B2, `PLAN.md` phase B step 2):
//! `gotoes_client::Client` over the routes on a socket, over a memory
//! store, and over a stand-in for the kinds a memory store does not
//! return. Each error comes back as the same `gotoes` type with the same
//! fields. No Go test: Go has no server of this protocol.

#[cfg(test)]
mod memory;
#[cfg(test)]
mod stand_in;
#[cfg(test)]
mod support;
