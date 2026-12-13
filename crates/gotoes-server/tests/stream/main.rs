//! The stream route end to end: `gotoes_client::Client` (slice K2) over
//! the route on a socket, over a memory store, through public items only.

#[cfg(test)]
mod live;
#[cfg(test)]
mod support;
#[cfg(test)]
mod unsequenced_start;
