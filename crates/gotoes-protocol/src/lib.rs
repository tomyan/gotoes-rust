//! GoToES wire protocol, version 1: the types a server and a client
//! exchange. `PROTOCOL.md` in the gotoes-meta repository is the
//! specification; `MAPPING.md` at the repository root lists each item here.

mod line;
mod parameter;
mod query;
mod stream;
mod strict_value;
mod utc_time;

pub use line::{LineErrorBody, QueryLine};
pub use parameter::{decode_query_parameter, encode_query_parameter};
pub use query::{QueryDecodeError, QueryEncodeError, decode_query, encode_query};
pub use stream::{
    HEARTBEAT_INTERVALS_UNTIL_CLOSED, HEARTBEAT_MS_HEADER, RECONNECT_WAIT_FACTOR,
    RECONNECT_WAIT_INITIAL, RECONNECT_WAIT_MAX,
};
