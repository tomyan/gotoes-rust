//! Plain HTTP/1.1 to a server given by its base URL: one connection per
//! request, the request written as given and the response read as bytes.
//! Nothing here knows `gotoes-client` or `gotoes-protocol`.

use std::time::Duration;

use bytes::Bytes;
use http::{HeaderMap, Method, Request, StatusCode, Uri};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper_util::rt::TokioIo;
use serde_json::Value;

/// How long a response, or the next piece of a stream, may take. The server
/// is on the same machine and a memory store answers in milliseconds; 5 s
/// is the time at which nextest reports a test as slow.
pub(crate) const DEADLINE: Duration = Duration::from_secs(5);

/// A response read whole.
#[derive(Debug)]
pub(crate) struct Response {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    pub(crate) body: Bytes,
}

impl Response {
    /// The body as JSON, which it must be.
    pub(crate) fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|error| {
            panic!(
                "the body is not JSON ({error}): {}",
                String::from_utf8_lossy(&self.body)
            )
        })
    }

    /// The media type of `Content-Type`, without its parameters, in lower
    /// case.
    pub(crate) fn media_type(&self) -> String {
        media_type(self.header("content-type"))
    }

    /// The value of header `name`, which must be present once.
    pub(crate) fn header(&self, name: &str) -> &str {
        let mut values = self.headers.get_all(name).iter();
        let value = values
            .next()
            .unwrap_or_else(|| panic!("no {name} header: {:?}", self.headers));
        assert!(values.next().is_none(), "{name} sent twice");
        value.to_str().expect("a header of visible ASCII")
    }
}

/// A response whose body is read piece by piece: a stream.
pub(crate) struct Open {
    pub(crate) status: StatusCode,
    pub(crate) headers: HeaderMap,
    body: Incoming,
}

impl Open {
    /// The next piece of the body, `None` when it has ended; within
    /// `within`.
    pub(crate) async fn piece(&mut self, within: Duration) -> Option<Bytes> {
        loop {
            let frame = tokio::time::timeout(within, self.body.frame())
                .await
                .expect("a piece of the body within the deadline")?;
            let frame = frame.expect("the body is read");
            if let Ok(data) = frame.into_data() {
                return Some(data);
            }
        }
    }

    /// The rest of the body, read whole.
    pub(crate) async fn rest(self) -> Response {
        let body = tokio::time::timeout(DEADLINE, self.body.collect())
            .await
            .expect("the body within the deadline")
            .expect("the body is read")
            .to_bytes();
        Response {
            status: self.status,
            headers: self.headers,
            body,
        }
    }
}

/// The media type of the `Content-Type` value `value`, without its
/// parameters, in lower case.
pub(crate) fn media_type(value: &str) -> String {
    let essence = value.split(';').next().unwrap_or_default();
    essence.trim().to_ascii_lowercase()
}

/// The scheme-less address and the path prefix of `base_url`.
fn split(base_url: &str) -> (String, String) {
    let uri: Uri = base_url.parse().expect("a base URL");
    assert_eq!(
        uri.scheme_str(),
        Some("http"),
        "the suite speaks plain HTTP"
    );
    let authority = uri.authority().expect("a host").to_string();
    let prefix = uri.path().trim_end_matches('/').to_owned();
    (authority, prefix)
}

/// Sends `method` to `path` (beginning `/v1`) under `base_url`, with
/// `headers` and `body`, and returns the response once its headers are
/// read.
pub(crate) async fn open(
    base_url: &str,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: impl Into<Bytes>,
) -> Open {
    let (authority, prefix) = split(base_url);
    let stream = tokio::time::timeout(DEADLINE, tokio::net::TcpStream::connect(&authority))
        .await
        .expect("a connection within the deadline")
        .expect("the server accepts a connection");
    let (mut sender, connection) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
        .await
        .expect("an HTTP/1.1 connection");
    tokio::spawn(connection);
    let mut request = Request::builder()
        .method(method)
        .uri(format!("{prefix}{path}"))
        .header("host", &authority);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let request = request.body(Full::new(body.into())).expect("a request");
    let response = tokio::time::timeout(DEADLINE, sender.send_request(request))
        .await
        .expect("a response within the deadline")
        .expect("the server answers");
    let (parts, body) = response.into_parts();
    Open {
        status: parts.status,
        headers: parts.headers,
        body,
    }
}

/// Sends a request as [`open`] does and reads the response whole.
pub(crate) async fn send(
    base_url: &str,
    method: Method,
    path: &str,
    headers: &[(&str, &str)],
    body: impl Into<Bytes>,
) -> Response {
    open(base_url, method, path, headers, body)
        .await
        .rest()
        .await
}

/// `GET path`.
pub(crate) async fn get(base_url: &str, path: &str) -> Response {
    send(base_url, Method::GET, path, &[], Bytes::new()).await
}

/// `POST path` with the JSON text `body`.
pub(crate) async fn post(base_url: &str, path: &str, body: &str) -> Response {
    let headers = [("content-type", "application/json")];
    send(base_url, Method::POST, path, &headers, body.to_owned()).await
}
