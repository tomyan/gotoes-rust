//! The address the development server listens on: loopback only
//! (`PLAN.md` section 1, decision 9: "a development binary with no
//! authorisation that binds to loopback only").

use std::ffi::OsString;
use std::fmt;
use std::net::SocketAddr;

#[cfg(test)]
mod tests;

/// The address used when none is given.
pub(crate) const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

/// Why the arguments name no address the server may listen on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AddressError {
    /// More than one argument.
    TooManyArguments(usize),
    /// The argument is not a socket address; the text is the argument with
    /// any bytes that are not UTF-8 replaced.
    NotAnAddress(String),
    /// The address is not a loopback address.
    NotLoopback(SocketAddr),
}

impl fmt::Display for AddressError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyArguments(count) => write!(
                formatter,
                "expected at most one argument, the address to listen on; got {count}"
            ),
            Self::NotAnAddress(text) => write!(
                formatter,
                "{text:?} is not a socket address such as {DEFAULT_ADDRESS}"
            ),
            Self::NotLoopback(address) => write!(
                formatter,
                "{address} is not a loopback address: the development server has no authorisation and listens on 127.0.0.0/8 or ::1 only"
            ),
        }
    }
}

impl std::error::Error for AddressError {}

/// The address the arguments after the program's name give, which need not
/// be UTF-8: the one argument, or [`DEFAULT_ADDRESS`] when there is none. Refused when there
/// is more than one, when it is not a socket address, and when it is not a
/// loopback address.
pub(crate) fn listen_address<I>(arguments: I) -> Result<SocketAddr, AddressError>
where
    I: IntoIterator<Item = OsString>,
{
    let arguments: Vec<OsString> = arguments.into_iter().collect();
    let text = match arguments.as_slice() {
        [] => DEFAULT_ADDRESS.into(),
        [one] => one.to_string_lossy(),
        more => return Err(AddressError::TooManyArguments(more.len())),
    };
    let address: SocketAddr = text
        .parse()
        .map_err(|_| AddressError::NotAnAddress(text.clone().into_owned()))?;
    if address.ip().is_loopback() {
        Ok(address)
    } else {
        Err(AddressError::NotLoopback(address))
    }
}
