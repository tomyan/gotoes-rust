//! One response of a historical query, read line by line.

use super::{Interrupted, line, start_line, too_long};
use crate::Error;
use crate::stream::Started;
use crate::stream::body::{Body, Chunk};
use crate::stream::lines::{Lines, Next};
use crate::stream::resend::Asked;

/// One response being read.
#[derive(Debug)]
pub(super) struct Response {
    pub(super) body: Body,
    pub(super) lines: Lines,
    /// Whether the body has ended, so that only the bytes received are
    /// left to read; the last of them is a line without a line feed.
    pub(super) ended: bool,
}

/// What reading the next line of a response gave.
pub(super) enum LineRead {
    /// A line, without its line feed.
    Line(Vec<u8>),
    /// A line longer than the client reads.
    TooLong,
    /// The end of the body, after its last line.
    Ended,
    /// The body broke, or sent nothing for the request timeout.
    Broken(Error),
}

impl Response {
    /// The next line of the body.
    pub(super) async fn line(&mut self) -> LineRead {
        loop {
            match self.lines.next_line() {
                Err(_) => return LineRead::TooLong,
                Ok(Next::Line(line)) => return LineRead::Line(line),
                Ok(Next::More) => match self.body.next().await {
                    Ok(Chunk::Data(bytes)) => self.lines.push(&bytes),
                    Ok(Chunk::End) if !self.ended => {
                        self.ended = true;
                        self.lines.end();
                    }
                    Ok(Chunk::End) => return LineRead::Ended,
                    Err(error) => return LineRead::Broken(error.into()),
                },
            }
        }
    }

    /// The start line, the first line that is not blank, of a response to
    /// a request that asked `asked`. A body that breaks first may be tried
    /// again; one that ends first, or whose first line is not a start
    /// line, may not.
    pub(super) async fn start(&mut self, asked: Asked) -> Result<Started, Interrupted> {
        let line = loop {
            match self.line().await {
                LineRead::Line(line) if line.trim_ascii().is_empty() => {}
                LineRead::Line(line) => break line,
                LineRead::TooLong => return Err(Interrupted::Final(too_long())),
                LineRead::Ended => {
                    let problem = "the response ended before its start line";
                    return Err(Interrupted::Final(line::malformed(problem, &[])));
                }
                LineRead::Broken(error) => return Err(Interrupted::Retry(error)),
            }
        };
        start_line::read_start(&line, asked).map_err(Interrupted::Final)
    }
}
