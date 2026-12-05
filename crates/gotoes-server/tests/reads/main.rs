//! The reads of `PROTOCOL.md` section 9 end to end (slice B4, `PLAN.md`
//! phase B step 4): `gotoes_client::Client` over the routes on a loopback
//! socket, over a memory store, and over a wrapper of one whose wait never
//! ends or whose health is given; and the client's snapshot append, a
//! historical query and an append, over the same routes.

#[cfg(test)]
mod health;
#[cfg(test)]
mod read;
#[cfg(test)]
mod snapshot;
#[cfg(test)]
mod support;
