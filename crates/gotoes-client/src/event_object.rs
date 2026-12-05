//! Reading the event object of `PROTOCOL.md` section 8 from a response,
//! with section 2's rules for a response that [`gotoes::Event`]'s decoder
//! does not apply.

use std::collections::HashMap;

use gotoes::Event;
use gotoes_protocol::MAX_SEQUENCE;
use serde_json::Value;
use serde_json::value::RawValue;

/// Decodes an event object as a response holds it.
///
/// A field written twice, at the top level or at any depth of `metadata`,
/// is read as its last value (W18); the event is then decoded by
/// [`gotoes::Event`], which ignores a field it does not define, keeps
/// `data` as the bytes sent, and refuses a `seq` that is not a JSON
/// integer of 1 or above (W19). A `seq` above
/// [`MAX_SEQUENCE`] is refused (S5, W14).
///
/// # Errors
///
/// The refusal's text.
pub(crate) fn decode_event(body: &[u8]) -> Result<Event, String> {
    let fields: HashMap<String, Box<RawValue>> =
        serde_json::from_slice(body).map_err(|error| error.to_string())?;
    let mut object = serde_json::Map::new();
    if let Some(metadata) = fields.get("metadata") {
        let metadata: Value =
            serde_json::from_str(metadata.get()).map_err(|error| error.to_string())?;
        object.insert("metadata".to_owned(), metadata);
    }
    let mut text = serde_json::to_string(&object).map_err(|error| error.to_string())?;
    if let Some(data) = fields.get("data") {
        // `data` is put back as the bytes sent, after `metadata`.
        text.pop();
        let separator = if object.is_empty() { "" } else { "," };
        text = format!("{text}{separator}\"data\":{}}}", data.get());
    }
    let event: Event = serde_json::from_str(&text).map_err(|error| error.to_string())?;
    if event.metadata.seq.get() > MAX_SEQUENCE {
        return Err(format!(
            "sequence {} is above {MAX_SEQUENCE}",
            event.metadata.seq
        ));
    }
    Ok(event)
}
