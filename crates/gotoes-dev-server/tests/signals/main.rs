//! The built binary shuts down in order on SIGTERM and on SIGINT: a live
//! stream open at the signal is closed with no `gotoes.error`, and the
//! binary exits with status 0 (`MAPPING.md` "Shutdown (slice H4)"). No Go
//! test: Go has no server binary at `d9c89c7`.

#[cfg(test)]
mod cases;
