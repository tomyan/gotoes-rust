//! The store's builder steps: each returns the store with one setting
//! changed. Go: the fields of `Config` and the constructors that set them
//! (`config.go`, `store.go`) at commit d9c89c7.

use std::num::NonZeroUsize;

use gotoes::Clock;

use super::{PostgresStore, StoreParts};
use crate::warning::WarningHandler;
use crate::{DefaultOwner, Warning};

impl<S, C> PostgresStore<S, C> {
    /// The store with `clock` in place of its clock: the time of `created`
    /// and of an id the store makes is read from it (founder decision 6).
    /// Go calls `time.Now()`.
    #[must_use]
    pub fn with_clock<D: Clock>(self, clock: D) -> PostgresStore<S, D> {
        let StoreParts {
            source,
            connector,
            table_name,
            default_owner,
            warnings,
            shared,
            watermark,
            buffer_bytes,
            closer,
            clock: _,
        } = self.parts;
        PostgresStore {
            parts: StoreParts {
                source,
                connector,
                table_name,
                clock,
                default_owner,
                warnings,
                shared,
                watermark,
                buffer_bytes,
                closer,
            },
        }
    }

    /// The store with `owner` as the owner of an event appended without
    /// one, in place of `default`. Go: `NewWithOwner` and `Config.Owner`,
    /// whose refusal of an empty owner is [`DefaultOwner`]'s.
    #[must_use]
    pub fn with_default_owner(mut self, owner: DefaultOwner) -> Self {
        self.parts.default_owner = owner;
        self
    }

    /// The store with `handler` given each [`Warning`]: something that
    /// went wrong and did not fail the call that met it. A warning a call
    /// meets is given on the task of that call, before the call returns, as
    /// Go's `slog.Warn` runs in the call; a warning the `LISTEN` connection's
    /// task meets, its loss and a failed reconnect, is given on that task.
    /// Either way the handler should not block. With no
    /// handler, a warning is dropped (founder decision 3).
    #[must_use]
    pub fn with_warning_handler(
        mut self,
        handler: impl Fn(Warning) + Send + Sync + 'static,
    ) -> Self {
        self.parts.warnings = WarningHandler::new(handler);
        self
    }

    /// The store with its buffer of recent events bounded by `bytes` of
    /// stored payload (the sum of the payloads' lengths), in place of
    /// [`DEFAULT_BUFFER_BYTES`](crate::DEFAULT_BUFFER_BYTES). One payload
    /// larger than the bound is held on its own. The buffer is made by
    /// [`start`](Self::start), which reads this then. Go:
    /// `Config.BufferBytes`.
    #[must_use]
    pub const fn with_buffer_bytes(mut self, bytes: NonZeroUsize) -> Self {
        self.parts.buffer_bytes = bytes;
        self
    }
}
