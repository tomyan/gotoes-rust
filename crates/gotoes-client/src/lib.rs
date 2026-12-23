//! GoToES HTTP client: an application's side of `PROTOCOL.md` version 1.
//! The specification is `PROTOCOL.md` in the gotoes-meta repository;
//! `MAPPING.md` at the repository root lists each item here.
//!
//! [`Client`] implements [`gotoes::EventStore`] and
//! [`gotoes::ConsistentSnapshotStore`] over the protocol: it appends
//! events one at a time and in batches, queries them as a historical read
//! or a live stream ([`QueryStream`]), reads one event by its sequence and
//! waits for a sequence; it also reads the server's health. Every error
//! is an [`Error`], which implements [`gotoes::StoreError`]: a refusal
//! from the server
//! keeps the kind it was sent with, so a caller tells an identical retry
//! from a conflict as it would with an embedded store.
//!
//! # Examples
//!
//! A quote service records a carrier's quote and treats an identical
//! retry as done:
//!
//! ```no_run
//! use gotoes::{EventParams, EventStore, Payload, Seq, StoreError};
//! use gotoes_client::{Client, Error};
//! use gotoes_protocol::ErrorKind;
//! use http::Uri;
//! use serde::Serialize;
//!
//! #[derive(Serialize)]
//! struct QuoteReceived {
//!     carrier: String,
//!     price: String,
//! }
//!
//! impl Payload for QuoteReceived {
//!     const SCHEMA_TYPE: &'static str = "quote_received_v1";
//! }
//!
//! async fn record(client: &Client, quote: QuoteReceived) -> Result<Seq, Error> {
//!     let params = EventParams::new("delivery", "delivery-1", quote)
//!         .with_namespace("quotes")
//!         .with_id("quote-acme-1");
//!     match client.add_event(params).await {
//!         Err(Error::Refused(refusal)) if refusal.is_event_already_exists() => {
//!             match refusal.body().kind {
//!                 ErrorKind::EventAlreadyExists { sequence, .. } => {
//!                     Ok(Seq::try_from(sequence).expect("a stored sequence is 1 or above"))
//!                 }
//!                 _ => Err(Error::Refused(refusal)),
//!             }
//!         }
//!         other => other,
//!     }
//! }
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//! let client = Client::new(Uri::from_static("http://127.0.0.1:8080"))?;
//! let quote = QuoteReceived { carrier: "acme".to_owned(), price: "12.50".to_owned() };
//! let seq = record(&client, quote).await?;
//! println!("quote stored at {seq}");
//! # Ok(())
//! # }
//! ```

mod append;
mod base_url;
mod client;
mod encode_error;
mod error;
mod event_object;
mod exchange;
mod query;
mod read;
mod reconnect_waits;
mod refusal;
mod refusal_detail;
mod response;
mod response_error;
mod retry_strategy;
mod settings;
mod store;
mod stream;
mod transport_error;
mod unsupported_query;

pub use base_url::{BaseUrlError, BaseUrlReason};
pub use client::Client;
pub use encode_error::EncodeError;
pub use error::Error;
pub use refusal::Refusal;
pub use response_error::ResponseError;
pub use retry_strategy::RetryStrategy;
pub use settings::Settings;
pub use stream::QueryStream;
pub use transport_error::TransportError;
pub use unsupported_query::{UnsupportedQuery, UnsupportedReason};
