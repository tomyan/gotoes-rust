//! The shutdown in order, through `axum::serve(...).with_graceful_shutdown`
//! on a loopback socket and `gotoes_client::Client` (`MAPPING.md`
//! "Shutdown (slice H4)"): the signal ends the streams and waits, the
//! requests in progress finish, and the store is closed once no route holds
//! it. No Go test: Go has no shutdown at `d9c89c7` (`TIDY.md` "2026-12-14,
//! slice H4").

#[cfg(test)]
mod cases;
