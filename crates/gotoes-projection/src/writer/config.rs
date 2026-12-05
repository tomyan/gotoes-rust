//! What a writer writes. Go: `WriterConfig` and the checks of `NewWriter`.

use std::fmt;
use std::num::NonZeroU32;

use gotoes::Origin;

use crate::ProjectionScope;

/// What a [`Writer`](crate::Writer) writes: the projection's name and
/// version, its scope, and the origin of its rollup events. Only ever a
/// checked configuration.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroU32;
///
/// use gotoes::{Filter, Origin, Owners};
/// use gotoes_projection::{ProjectionScope, WriterConfig, WriterConfigError};
///
/// let quotes = Filter::default()
///     .with_owners(Owners::Only(vec!["team:demo".to_owned()]))
///     .with_namespace("quotes")
///     .with_aggregate_type("delivery")
///     .with_aggregate_ids(["delivery-1"])
///     .with_schema_types(["quote_received_v1"]);
/// let scope = ProjectionScope::try_from(quotes)?;
/// let origin = Origin::new("server:projection-runner");
///
/// let config = WriterConfig::new("lowest_quote", NonZeroU32::MIN, scope.clone(), origin)?;
/// assert_eq!(config.projection(), "lowest_quote");
///
/// let refused = WriterConfig::new("lowest_quote", NonZeroU32::MIN, scope, Origin::default());
/// assert_eq!(refused, Err(WriterConfigError::EmptyOriginActor));
/// # Ok::<(), gotoes_projection::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriterConfig {
    projection: String,
    version: NonZeroU32,
    scope: ProjectionScope,
    origin: Origin,
}

impl WriterConfig {
    /// A configuration. Go: the checks of `NewWriter`.
    ///
    /// # Errors
    ///
    /// [`WriterConfigError::EmptyProjection`] for an empty `projection`,
    /// then [`WriterConfigError::EmptyOriginActor`] for an origin whose
    /// actor is empty.
    pub fn new(
        projection: impl Into<String>,
        version: NonZeroU32,
        scope: ProjectionScope,
        origin: Origin,
    ) -> Result<Self, WriterConfigError> {
        let projection = projection.into();
        if projection.is_empty() {
            return Err(WriterConfigError::EmptyProjection);
        }
        if origin.actor.is_empty() {
            return Err(WriterConfigError::EmptyOriginActor);
        }
        Ok(Self {
            projection,
            version,
            scope,
            origin,
        })
    }

    /// The projection's name.
    #[must_use]
    pub fn projection(&self) -> &str {
        &self.projection
    }

    /// The projection's version.
    #[must_use]
    pub const fn version(&self) -> NonZeroU32 {
        self.version
    }

    /// The scope the projection folds.
    #[must_use]
    pub const fn scope(&self) -> &ProjectionScope {
        &self.scope
    }

    /// The origin of the rollup events.
    #[must_use]
    pub const fn origin(&self) -> &Origin {
        &self.origin
    }
}

/// A writer configuration refused. Go: the errors of `NewWriter`, whose
/// texts `Display` gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WriterConfigError {
    /// The projection's name is empty.
    EmptyProjection,
    /// The origin's actor is empty.
    EmptyOriginActor,
}

impl fmt::Display for WriterConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyProjection => "projection is required",
            Self::EmptyOriginActor => "server projection origin actor is required",
        })
    }
}

impl std::error::Error for WriterConfigError {}
