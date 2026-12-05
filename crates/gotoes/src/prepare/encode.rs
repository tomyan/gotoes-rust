//! A payload as preparing an event reads it: its schema type, and its JSON
//! with a marker where each reference's sequence goes. Every [`Payload`] is
//! one, encoded while it is prepared; so is an [`EncodedPayload`], whose
//! JSON already holds the caller's markers; and so is a payload of either
//! kind held by an [`EventBatch`](crate::EventBatch), which holds payloads
//! of different types side by side.

use std::error::Error as StdError;

use super::{PrepareCause, earlier_position, encode_failure, resolve};
use crate::payload::encoding::{encode_collecting, encode_replacing};
use crate::{DrawMarkerError, EncodedPayload, Payload, SeqRefMarker, SeqRefMarkers};

/// What [`PreparedEvent::prepare`](crate::PreparedEvent::prepare) reads of
/// a payload.
pub(crate) trait EncodePayload {
    /// The schema type stored with the event.
    fn schema_type(&self) -> &str;

    /// The payload's JSON with a marker where each reference's sequence
    /// goes, and the references, in order, each naming a position before
    /// `position`. A typed payload's markers are drawn from `markers`.
    fn encode<S, E>(
        &self,
        position: usize,
        markers: &mut SeqRefMarkers<S>,
    ) -> Result<(String, Vec<SeqRefMarker>), PrepareCause>
    where
        S: FnMut() -> Result<i64, E>,
        E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>;
}

/// A typed payload's two encodings, behind a trait object.
pub(crate) trait TypedEncoding {
    /// The schema type stored with the event.
    fn schema_type(&self) -> &'static str;

    /// The numbers the payload's references hold, in the order its
    /// encoding writes them.
    fn written_references(&self) -> Result<Vec<i64>, serde_json::Error>;

    /// The payload's JSON with its references written as `replacements`.
    fn encode_with(&self, replacements: Vec<i64>) -> Result<String, serde_json::Error>;
}

impl<P: Payload> TypedEncoding for P {
    fn schema_type(&self) -> &'static str {
        P::SCHEMA_TYPE
    }

    fn written_references(&self) -> Result<Vec<i64>, serde_json::Error> {
        encode_collecting(self)
    }

    fn encode_with(&self, replacements: Vec<i64>) -> Result<String, serde_json::Error> {
        encode_replacing(self, replacements)
    }
}

/// A typed payload encoded as Go's stores encode one: the references are
/// read, each is checked and given a marker of its own, and the payload is
/// encoded again with the markers.
fn encode_typed<T, S, E>(
    payload: &T,
    position: usize,
    markers: &mut SeqRefMarkers<S>,
) -> Result<(String, Vec<SeqRefMarker>), PrepareCause>
where
    T: TypedEncoding + ?Sized,
    S: FnMut() -> Result<i64, E>,
    E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>,
{
    let written = payload.written_references().map_err(encode_failure)?;
    let (replacements, references) = resolve(position, &written, markers)?;
    let data = payload.encode_with(replacements).map_err(encode_failure)?;
    Ok((data, references))
}

/// An encoded payload's JSON as given, after each reference, in order, is
/// checked to name an earlier position and not to repeat the marker of an
/// earlier reference.
fn encode_given(
    payload: &EncodedPayload,
    position: usize,
) -> Result<(String, Vec<SeqRefMarker>), PrepareCause> {
    let mut references: Vec<SeqRefMarker> = Vec::with_capacity(payload.seq_refs().len());
    for reference in payload.seq_refs() {
        let batch_index = i64::try_from(reference.batch_index).unwrap_or(i64::MAX);
        let batch_index = earlier_position(batch_index, position)?;
        let marker = reference.marker;
        if references.iter().any(|earlier| earlier.marker == marker) {
            return Err(PrepareCause::MarkerRepeated { marker });
        }
        references.push(SeqRefMarker {
            marker,
            batch_index,
            ..SeqRefMarker::default()
        });
    }
    Ok((payload.data().get().to_owned(), references))
}

impl<P: Payload> EncodePayload for P {
    fn schema_type(&self) -> &str {
        P::SCHEMA_TYPE
    }

    fn encode<S, E>(
        &self,
        position: usize,
        markers: &mut SeqRefMarkers<S>,
    ) -> Result<(String, Vec<SeqRefMarker>), PrepareCause>
    where
        S: FnMut() -> Result<i64, E>,
        E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>,
    {
        encode_typed(self, position, markers)
    }
}

/// A payload of any [`Payload`] type, behind a trait object, or an
/// [`EncodedPayload`].
pub(crate) enum ErasedPayload {
    /// A typed payload.
    Typed(Box<dyn TypedEncoding + Send>),
    /// A payload already encoded.
    Encoded(EncodedPayload),
}

impl ErasedPayload {
    pub(crate) fn new<P: Payload + Send + 'static>(payload: P) -> Self {
        Self::Typed(Box::new(payload))
    }
}

impl EncodePayload for ErasedPayload {
    fn schema_type(&self) -> &str {
        match self {
            Self::Typed(payload) => payload.schema_type(),
            Self::Encoded(payload) => payload.schema_type(),
        }
    }

    fn encode<S, E>(
        &self,
        position: usize,
        markers: &mut SeqRefMarkers<S>,
    ) -> Result<(String, Vec<SeqRefMarker>), PrepareCause>
    where
        S: FnMut() -> Result<i64, E>,
        E: From<DrawMarkerError> + Into<Box<dyn StdError + Send + Sync>>,
    {
        match self {
            Self::Typed(payload) => encode_typed(payload.as_ref(), position, markers),
            Self::Encoded(payload) => encode_given(payload, position),
        }
    }
}
