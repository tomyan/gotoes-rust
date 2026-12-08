//! The store's builder steps: each returns the store with one setting
//! changed. Go: the fields of `Config` and the constructors that set them
//! (`config.go`, `store.go`) at commit d9c89c7.

use std::num::NonZeroUsize;

use gotoes::{Clock, Health};

use super::{Store, StoreParts};
use crate::reader_problem::Timestamp;
use crate::warning::WarningHandler;
use crate::{DefaultOwner, ReaderFailure, Warning};

impl<S, C> Store<S, C> {
    /// As [`PostgresStore::with_clock`](crate::PostgresStore::with_clock).
    #[must_use]
    pub(crate) fn with_clock<D: Clock>(self, clock: D) -> Store<S, D> {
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
            read_clock: _,
        } = self.parts;
        // The store's building is read from the clock it now has.
        shared.health.rebuilt_at(Timestamp::read(&clock));
        Store {
            parts: StoreParts {
                source,
                connector,
                table_name,
                clock,
                read_clock: Timestamp::read::<D>,
                default_owner,
                warnings,
                shared,
                watermark,
                buffer_bytes,
                closer,
            },
        }
    }

    /// As [`PostgresStore::with_default_owner`](crate::PostgresStore::with_default_owner).
    #[must_use]
    pub(crate) fn with_default_owner(mut self, owner: DefaultOwner) -> Self {
        self.parts.default_owner = owner;
        self
    }

    /// As [`PostgresStore::with_warning_handler`](crate::PostgresStore::with_warning_handler).
    #[must_use]
    pub(crate) fn with_warning_handler(
        mut self,
        handler: impl Fn(Warning) + Send + Sync + 'static,
    ) -> Self {
        self.parts.warnings = WarningHandler::new(handler);
        self
    }

    /// The store with `handler` given each failed attempt of its shared
    /// reader and its checkpoint (`PostgresStore::with_reader_failure_handler`).
    #[must_use]
    pub(crate) fn with_reader_failure_handler(
        self,
        handler: impl FnMut(ReaderFailure) + Send + 'static,
    ) -> Self {
        self.parts.shared.reader_failure_handler.set(handler);
        self
    }

    /// The store with `handler` given its `Health` each time it changes
    /// (`PostgresStore::with_health_change_handler`).
    #[must_use]
    pub(crate) fn with_health_change_handler(
        self,
        handler: impl FnMut(Health) + Send + 'static,
    ) -> Self {
        self.parts.shared.health_change_handler.set(handler);
        self
    }

    /// As [`PostgresStore::with_buffer_bytes`](crate::PostgresStore::with_buffer_bytes).
    #[must_use]
    pub(crate) const fn with_buffer_bytes(mut self, bytes: NonZeroUsize) -> Self {
        self.parts.buffer_bytes = bytes;
        self
    }
}
