//! Building an `EventMetadata` (decisions 27 and 50): the required fields
//! up front, a setter for each optional one.

use time::OffsetDateTime;

use super::{ErasureConfig, EventMetadata, Origin};
use crate::{EventKey, Seq};

impl EventMetadata {
    /// The metadata of the event stored at `seq` under `key`, created at
    /// `created`, whose payload's schema name is `schema_type`, with the
    /// default origin (no actor, no agent) and no erasure.
    #[must_use]
    pub fn new(
        seq: Seq,
        key: EventKey,
        created: OffsetDateTime,
        schema_type: impl Into<String>,
    ) -> Self {
        let EventKey {
            owner,
            namespace,
            aggregate_type,
            aggregate_id,
            id,
        } = key;
        Self {
            seq,
            id,
            owner,
            created,
            schema_type: schema_type.into(),
            aggregate_type,
            aggregate_id,
            namespace,
            erasure: None,
            origin: Origin::default(),
        }
    }

    /// This metadata with `origin`.
    #[must_use]
    pub fn with_origin(mut self, origin: Origin) -> Self {
        self.origin = origin;
        self
    }

    /// This metadata with `erasure`.
    #[must_use]
    pub fn with_erasure(mut self, erasure: ErasureConfig) -> Self {
        self.erasure = Some(erasure);
        self
    }
}
