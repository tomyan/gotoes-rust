//! The start line of a historical query's response (`PROTOCOL.md` section
//! 6): where the query starts, and the window of a `latest_n` query
//! (`MAPPING.md`, slices Q2 and SQ4).

use gotoes_protocol::StartLine;

use super::line::malformed;
use crate::Error;
use crate::stream::Started;
use crate::stream::resend::Asked;
use crate::stream::window::expected;

/// The start that the line `line` gives a response to a request that
/// asked `asked`, read by [`StartLine::decode`]: `{"start":{"after":A}}`,
/// with `"window":W` when the request has `latest_n`, and `"from_time":T`
/// when it starts at a time. Any other line, and a start line not of that
/// form, is a malformed response.
pub(super) fn read_start(line: &[u8], asked: Asked) -> Result<Started, Error> {
    let start = StartLine::decode(line, expected(asked))
        .map_err(|problem| malformed(problem.to_string(), line))?;
    Ok(Started::of(start))
}
