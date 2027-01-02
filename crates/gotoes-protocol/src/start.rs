//! Where a read starts, as `PROTOCOL.md` section 6's start line and section
//! 7's start frame carry it: the start line `{"start":{"after":A,...}}`,
//! the start frame's `id`, and the `window` and `from_time` of both
//! (founder decisions 77, 78, 90 and 92; `MAPPING.md` Area B, slice SQ4).
//! The server writes these types and the client reads them, every time in
//! them through [`time_text`](crate::time_text).

use std::num::NonZeroU32;

use gotoes::{Seq, StartWindow, WindowEnd};
use serde::Serialize;
use serde::ser::{SerializeMap, Serializer};
use time::OffsetDateTime;

use crate::time_text;

mod read;
#[cfg(test)]
mod tests;

pub use read::StartDecodeError;

/// Where a read starts: the start line's `after` and the start frame's
/// `id`.
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
/// use gotoes_protocol::StartAt;
///
/// let after = StartAt::from(Some(Seq::try_from(12)?));
/// assert_eq!(after, StartAt::After(Seq::try_from(12)?));
/// assert_eq!(StartAt::from(None), StartAt::Beginning);
/// assert_eq!(StartAt::NoSequence.after(), None);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Exhaustive: the protocol gives a start exactly these three forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartAt {
    /// Before the first sequence: `"after":0`, `id: 0`.
    Beginning,
    /// After the sequence: `"after":s`, `id: s`.
    After(Seq),
    /// Not at a sequence, as a start at a time or an interval is
    /// (founder decision 78): `"after":null`, an empty `id:`.
    NoSequence,
}

impl StartAt {
    /// The sequence of [`After`](Self::After); `None` for the other two.
    #[must_use]
    pub const fn after(self) -> Option<Seq> {
        match self {
            Self::After(seq) => Some(seq),
            Self::Beginning | Self::NoSequence => None,
        }
    }

    /// The number the start line's `after` and the start frame's `id`
    /// carry: 0 for the beginning, `None` for no sequence.
    pub(crate) const fn wire(self) -> Option<i64> {
        match self {
            Self::Beginning => Some(0),
            Self::After(seq) => Some(seq.get()),
            Self::NoSequence => None,
        }
    }
}

impl From<Option<Seq>> for StartAt {
    /// A start at a sequence as `gotoes::QueryStart::start_after` gives it:
    /// `None` is the beginning.
    fn from(after: Option<Seq>) -> Self {
        after.map_or(Self::Beginning, Self::After)
    }
}

/// What a start carries besides where it starts: the window of a
/// `latest_n` query, and the time a start at a time or an interval starts
/// from. Written, it is a start frame's data, `{"window":W,"from_time":T}`,
/// each field left out when `None`.
///
/// # Examples
///
/// ```
/// use gotoes::StartWindow;
/// use gotoes_protocol::StartData;
///
/// let data = StartData::default().with_window(StartWindow::Empty);
/// assert_eq!(serde_json::to_string(&data)?, r#"{"window":{"count":0}}"#);
/// # Ok::<(), serde_json::Error>(())
/// ```
///
/// `#[non_exhaustive]`: a start may carry more. Made with `Default` and the
/// two methods. Writing fails for a time whose date in UTC is before
/// 0000-01-01 or after 9999-12-31.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct StartData {
    /// The window of a `latest_n` query.
    pub window: Option<StartWindow>,
    /// The time a start at a time or an interval starts from.
    pub from_time: Option<OffsetDateTime>,
}

impl StartData {
    /// With `window`.
    #[must_use]
    pub const fn with_window(mut self, window: StartWindow) -> Self {
        self.window = Some(window);
        self
    }

    /// With `time` as the time the start starts from.
    #[must_use]
    pub const fn with_from_time(mut self, time: OffsetDateTime) -> Self {
        self.from_time = Some(time);
        self
    }

    /// Writes the fields that are present into `map`, in the protocol's
    /// order.
    fn entries<M: SerializeMap>(&self, map: &mut M) -> Result<(), M::Error> {
        if let Some(window) = self.window {
            map.serialize_entry("window", &Window(window))?;
        }
        if let Some(time) = self.from_time {
            map.serialize_entry("from_time", &time_string::<M::Error>(time)?)?;
        }
        Ok(())
    }
}

impl Serialize for StartData {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.entries(&mut map)?;
        map.end()
    }
}

/// The start line of a historical query's response:
/// `{"start":{"after":A,"window":W,"from_time":T}}`, the data's fields left
/// out when `None`.
///
/// # Examples
///
/// ```
/// use gotoes::Seq;
/// use gotoes_protocol::{StartAt, StartData, StartExpected, StartLine};
///
/// let line = StartLine::new(StartAt::After(Seq::try_from(41)?), StartData::default());
/// let written = serde_json::to_vec(&line)?;
/// assert_eq!(written, br#"{"start":{"after":41}}"#);
/// assert_eq!(StartLine::decode(&written, StartExpected::default())?, line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// `#[non_exhaustive]`, as [`StartData`] is; made with [`StartLine::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct StartLine {
    /// Where the read starts.
    pub after: StartAt,
    /// Its window and the time it starts from.
    pub data: StartData,
}

impl StartLine {
    /// The start line of a read that starts at `after`, carrying `data`.
    #[must_use]
    pub const fn new(after: StartAt, data: StartData) -> Self {
        Self { after, data }
    }
}

impl Serialize for StartLine {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        map.serialize_entry("start", &StartObject(self))?;
        map.end()
    }
}

/// The start line's `start` object.
struct StartObject<'a>(&'a StartLine);

impl Serialize for StartObject<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("after", &self.0.after.wire())?;
        self.0.data.entries(&mut map)?;
        map.end()
    }
}

/// What a request asked for, which says what its start must carry, and so
/// what [`StartLine::decode`] and [`StartData::decode_frame`] read.
///
/// `#[non_exhaustive]`: a settings type. `Default` asks for neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct StartExpected {
    /// A window, of at most this many events.
    pub window: Option<NonZeroU32>,
    /// A `from_time`.
    pub from_time: bool,
}

impl StartExpected {
    /// Asks for a window of at most `at_most` events.
    #[must_use]
    pub const fn with_window(mut self, at_most: NonZeroU32) -> Self {
        self.window = Some(at_most);
        self
    }

    /// Asks for a `from_time`.
    #[must_use]
    pub const fn with_from_time(mut self) -> Self {
        self.from_time = true;
        self
    }
}

/// A window as section 6 writes it: `{"count":c}` when it is empty, and
/// `{"count":c,"first":E,"last":E}` otherwise.
struct Window(StartWindow);

impl Serialize for Window {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        map.serialize_entry("count", &self.0.count())?;
        if let (Some(first), Some(last)) = (self.0.first(), self.0.last()) {
            map.serialize_entry("first", &End(first))?;
            map.serialize_entry("last", &End(last))?;
        }
        map.end()
    }
}

/// One end of a window: `{"seq":s,"created":t}`.
struct End(WindowEnd);

impl Serialize for End {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry("seq", &self.0.seq.get())?;
        map.serialize_entry("created", &time_string::<S::Error>(self.0.created)?)?;
        map.end()
    }
}

/// `time` as [`time_text::format`] writes it, or the refusal of a time it
/// cannot write.
fn time_string<E: serde::ser::Error>(time: OffsetDateTime) -> Result<String, E> {
    time_text::format(time).ok_or_else(|| E::custom(time_text::NOT_IN_UTC))
}
