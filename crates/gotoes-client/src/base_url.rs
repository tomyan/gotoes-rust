//! The server's address: the scheme, host and optional path prefix each
//! route's path is appended to.

use std::fmt;

use gotoes::{StoreError, StoreErrorKind};
use http::Uri;
use http::uri::Scheme;

/// Which rule a base URL breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BaseUrlReason {
    /// The scheme is not `http`; the client has no TLS.
    SchemeNotHttp,
    /// There is no host.
    NoHost,
    /// The URL holds user information, which belongs in
    /// [`Client::with_authorization`](crate::Client::with_authorization).
    UserInformation,
    /// The URL has a query.
    Query,
}

impl BaseUrlReason {
    /// The rule, as a sentence.
    const fn rule(self) -> &'static str {
        match self {
            Self::SchemeNotHttp => "the scheme must be http",
            Self::NoHost => "a host is required",
            Self::UserInformation => {
                "user information is not allowed; send it with Client::with_authorization"
            }
            Self::Query => "a query is not allowed",
        }
    }
}

/// A base URL a [`Client`](crate::Client) cannot send requests to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseUrlError {
    url: String,
    reason: BaseUrlReason,
}

impl BaseUrlError {
    /// The rule the URL breaks.
    #[must_use]
    pub const fn reason(&self) -> BaseUrlReason {
        self.reason
    }
}

impl fmt::Display for BaseUrlError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "base URL {}: {}", self.url, self.reason.rule())
    }
}

impl std::error::Error for BaseUrlError {}

impl StoreError for BaseUrlError {
    /// [`StoreErrorKind::Other`]: an unusable address stands for none of
    /// Go's error values.
    fn kind(&self) -> StoreErrorKind {
        StoreErrorKind::Other
    }
}

/// Checks `url`, in the order of [`BaseUrlReason`], and returns the path
/// prefix the routes are appended to: its path without trailing `/`.
pub(crate) fn path_prefix(url: &Uri) -> Result<String, BaseUrlError> {
    let refuse = |reason| BaseUrlError {
        url: url.to_string(),
        reason,
    };
    if url.scheme() != Some(&Scheme::HTTP) {
        return Err(refuse(BaseUrlReason::SchemeNotHttp));
    }
    if url.host().is_none_or(str::is_empty) {
        return Err(refuse(BaseUrlReason::NoHost));
    }
    if url
        .authority()
        .is_some_and(|authority| authority.as_str().contains('@'))
    {
        return Err(refuse(BaseUrlReason::UserInformation));
    }
    if url.query().is_some() {
        return Err(refuse(BaseUrlReason::Query));
    }
    Ok(url.path().trim_end_matches('/').to_owned())
}
