//! Splitting a response body into lines as it arrives: at a line feed for
//! the lines of `PROTOCOL.md` section 6, and also at a carriage return
//! for the frames of section 7, which follow the Server-Sent Events
//! format.

#[cfg(test)]
mod tests;

/// A line, or what is buffered of one, is longer than the client reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LineTooLong;

/// What [`Lines::next_line`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Next {
    /// A whole line, without its end.
    Line(Vec<u8>),
    /// No whole line until more bytes are received.
    More,
}

/// The bytes received and not yet returned as a line.
#[derive(Debug)]
pub(crate) struct Lines {
    pending: Vec<u8>,
    limit: usize,
    carriage_return_ends: bool,
}

impl Lines {
    /// Lines ended by a line feed, each at most `limit` bytes.
    pub(crate) const fn at_line_feeds(limit: usize) -> Self {
        Self {
            pending: Vec::new(),
            limit,
            carriage_return_ends: false,
        }
    }

    /// Lines ended by a carriage return and line feed, a line feed or a
    /// carriage return, each at most `limit` bytes.
    pub(crate) const fn at_any_line_end(limit: usize) -> Self {
        Self {
            pending: Vec::new(),
            limit,
            carriage_return_ends: true,
        }
    }

    /// Adds bytes received.
    pub(crate) fn push(&mut self, bytes: &[u8]) {
        self.pending.extend_from_slice(bytes);
    }

    /// Marks the end of the bytes: what is left of a line not yet ended
    /// is a line, and a carriage return that is the last byte received
    /// ends its line, since no line feed can follow it.
    pub(crate) fn end(&mut self) {
        if !self.pending.is_empty() {
            self.pending.push(b'\n');
        }
    }

    /// The next whole line, without its end, or [`Next::More`] until more
    /// bytes are received. A carriage return that is the last byte received is
    /// not yet read as an end, since a line feed may follow it.
    ///
    /// # Errors
    ///
    /// [`LineTooLong`] when the line, or what is buffered of a line not yet
    /// ended, is longer than the limit.
    pub(crate) fn next_line(&mut self) -> Result<Next, LineTooLong> {
        let end = self
            .pending
            .iter()
            .position(|&byte| byte == b'\n' || (self.carriage_return_ends && byte == b'\r'));
        let Some(end) = end else {
            return if self.pending.len() > self.limit {
                Err(LineTooLong)
            } else {
                Ok(Next::More)
            };
        };
        if end > self.limit {
            return Err(LineTooLong);
        }
        if self.pending[end] == b'\r' && self.pending.get(end + 1).is_none() {
            return Ok(Next::More);
        }
        let mut line: Vec<u8> = self.pending.drain(..=end).collect();
        if line.pop() == Some(b'\r') && self.pending.first() == Some(&b'\n') {
            self.pending.remove(0);
        }
        Ok(Next::Line(line))
    }
}
