//! The event of an event frame of a live stream (`PROTOCOL.md` section 7).

use gotoes::Seq;

use super::super::{Item, stream_event};
use super::Live;
use crate::event_object::decode_event;
use crate::stream::frame::parse_id;

impl Live {
    /// The event of an event frame: its `id` a sequence above the last
    /// `id` received, its `event` the event's schema type, and its `data`
    /// an event object whose sequence is its `id`.
    pub(super) fn event(&mut self, id: &str, schema_type: &str, data: &str) -> Item {
        let seq = parse_id(id)
            .and_then(|seq| Seq::try_from(seq).ok())
            .ok_or_else(|| {
                self.malformed(
                    format!("an event frame whose id {id:?} is not a sequence"),
                    data,
                )
            })?;
        if self.last_id.is_some_and(|last| seq.get() <= last) {
            let problem =
                format!("an event frame whose id {seq} is not above the last id received");
            return Err(self.malformed(problem, data));
        }
        let event =
            decode_event(data.as_bytes()).map_err(|problem| self.malformed(problem, data))?;
        if event.metadata.seq != seq || event.metadata.schema_type != schema_type {
            let problem = format!(
                "an event frame whose id {seq} and event {schema_type:?} are not its event's sequence {} and schema type {:?}",
                event.metadata.seq, event.metadata.schema_type
            );
            return Err(self.malformed(problem, data));
        }
        self.last_id = Some(seq.get());
        self.resend.yielded(seq);
        Ok(stream_event(event))
    }
}
