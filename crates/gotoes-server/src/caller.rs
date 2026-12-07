//! Who makes a request: the first of the four resolvers an authorised
//! server takes (`PLAN.md` decision 9). Go: `sse.SubscriberResolver`.

use std::fmt;
use std::future::Future;

use http::request::Parts;

/// Resolves the caller of a request from its head: Go's
/// `sse.SubscriberResolver`. A failure is answered 401 `unauthenticated`
/// (`PROTOCOL.md` section 3), and its error is not written in the answer.
///
/// The protocol carries the caller's credentials in the `Authorization`
/// header and does not interpret them: the resolver does. It is given the
/// request's head (method, URI, headers and the extensions a layer of the
/// application may have set), not its body.
///
/// The caller is held for the life of a connection, by a stream's
/// filter/map and response, so it is `Send + Sync + 'static`.
///
/// # Examples
///
/// A quote service whose carriers send their name as a bearer token:
///
/// ```
/// use std::fmt;
///
/// use gotoes_server::CallerResolver;
/// use http::request::Parts;
///
/// #[derive(Debug)]
/// struct NoCarrier;
///
/// impl fmt::Display for NoCarrier {
///     fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
///         out.write_str("no carrier named")
///     }
/// }
///
/// impl std::error::Error for NoCarrier {}
///
/// struct BearerCarrier;
///
/// impl CallerResolver for BearerCarrier {
///     type Caller = String;
///     type Error = NoCarrier;
///
///     async fn resolve_caller(&self, request: &Parts) -> Result<String, NoCarrier> {
///         let header = request.headers.get(http::header::AUTHORIZATION);
///         let token = header.and_then(|value| value.to_str().ok());
///         match token.and_then(|token| token.strip_prefix("Bearer ")) {
///             Some(carrier) if !carrier.is_empty() => Ok(format!("carrier:{carrier}")),
///             _ => Err(NoCarrier),
///         }
///     }
/// }
/// ```
pub trait CallerResolver: Send + Sync {
    /// Who the caller is: the context the other three resolvers are
    /// given.
    type Caller: Send + Sync + 'static;

    /// Why the caller could not be identified.
    type Error: std::error::Error + Send + Sync + 'static;

    /// The caller of the request whose head is `request`.
    fn resolve_caller(
        &self,
        request: &Parts,
    ) -> impl Future<Output = Result<Self::Caller, Self::Error>> + Send;
}

/// A closure as a [`CallerResolver`]; made by [`caller_fn`].
#[derive(Clone, Copy)]
pub struct CallerFn<F>(F);

/// The closure `f` as a [`CallerResolver`]. The closure's future cannot
/// borrow the request: it reads what it needs before making the future.
///
/// # Examples
///
/// ```
/// use std::convert::Infallible;
///
/// use gotoes_server::{CallerResolver, caller_fn};
///
/// fn takes(resolver: impl CallerResolver) {}
///
/// // Every caller is the quote service itself.
/// takes(caller_fn(|_request| std::future::ready(Ok::<_, Infallible>("quote-service"))));
/// ```
pub fn caller_fn<F, Fut, C, E>(f: F) -> CallerFn<F>
where
    F: Fn(&Parts) -> Fut + Send + Sync,
    Fut: Future<Output = Result<C, E>> + Send,
    C: Send + Sync + 'static,
    E: std::error::Error + Send + Sync + 'static,
{
    CallerFn(f)
}

impl<F, Fut, C, E> CallerResolver for CallerFn<F>
where
    F: Fn(&Parts) -> Fut + Send + Sync,
    Fut: Future<Output = Result<C, E>> + Send,
    C: Send + Sync + 'static,
    E: std::error::Error + Send + Sync + 'static,
{
    type Caller = C;
    type Error = E;

    fn resolve_caller(&self, request: &Parts) -> impl Future<Output = Result<C, E>> + Send {
        (self.0)(request)
    }
}

impl<F> fmt::Debug for CallerFn<F> {
    /// Writes the type's name only: the closure has no `Debug`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CallerFn")
    }
}
