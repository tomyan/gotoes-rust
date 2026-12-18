//! The address the development server listens on: loopback only
//! (`PLAN.md` section 1, decision 9: "a development binary with no
//! authorisation that binds to loopback only"), unless the environment
//! variable [`TRUST_VARIABLE`] is [`TRUST_EVERY_CALLER`], which lets it
//! listen on any address with no caller checked (`PLAN.md` decision 89).

use std::ffi::OsString;
use std::fmt;
use std::net::SocketAddr;

#[cfg(test)]
mod tests;

/// The address used when none is given.
pub(crate) const DEFAULT_ADDRESS: &str = "127.0.0.1:8080";

/// The environment variable that lets the server listen on an address that
/// is not loopback.
pub(crate) const TRUST_VARIABLE: &str = "GOTOES_DEV_SERVER_TRUST";

/// The one value of [`TRUST_VARIABLE`]: every caller is trusted, since the
/// server checks none.
pub(crate) const TRUST_EVERY_CALLER: &str = "every-caller";

/// Why the arguments name no address the server may listen on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AddressError {
    /// More than one argument.
    TooManyArguments(usize),
    /// The argument is not a socket address; the text is the argument with
    /// any bytes that are not UTF-8 replaced.
    NotAnAddress(String),
    /// The address is not a loopback address, and [`TRUST_VARIABLE`] is
    /// not set.
    NotLoopback(SocketAddr),
    /// [`TRUST_VARIABLE`] is set to a value other than
    /// [`TRUST_EVERY_CALLER`]; the text is the value with any bytes that are
    /// not UTF-8 replaced.
    UnknownTrust(String),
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
                "{address} is not a loopback address: the development server has no authorisation and listens on 127.0.0.0/8 or ::1 only. Set {TRUST_VARIABLE}={TRUST_EVERY_CALLER} to listen on it with no caller checked."
            ),
            Self::UnknownTrust(text) => write!(
                formatter,
                "{TRUST_VARIABLE} is {text:?}; its one value is {TRUST_EVERY_CALLER}, which listens on any address with no caller checked"
            ),
        }
    }
}

impl std::error::Error for AddressError {}

/// The address the arguments after the program's name give, which need not
/// be UTF-8: the one argument, or [`DEFAULT_ADDRESS`] when there is none.
/// `trust` is the value of [`TRUST_VARIABLE`], if it is set. Refused when
/// there is more than one argument, when it is not a socket address, when
/// `trust` is set to anything but [`TRUST_EVERY_CALLER`], and when the
/// address is not a loopback address and `trust` is not set.
pub(crate) fn listen_address<I>(
    arguments: I,
    trust: Option<OsString>,
) -> Result<SocketAddr, AddressError>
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
    let trusted = match trust {
        None => false,
        Some(value) if value == TRUST_EVERY_CALLER => true,
        Some(value) => {
            return Err(AddressError::UnknownTrust(
                value.to_string_lossy().into_owned(),
            ));
        }
    };
    if trusted || address.ip().is_loopback() {
        Ok(address)
    } else {
        Err(AddressError::NotLoopback(address))
    }
}

/// The warning the server writes once it has bound `bound`, when that is
/// not a loopback address, which [`listen_address`] accepts only with
/// [`TRUST_VARIABLE`] set; none for a loopback address.
pub(crate) fn trust_warning(bound: SocketAddr) -> Option<String> {
    (!bound.ip().is_loopback()).then(|| {
        format!(
            "warning: no caller is checked: {bound} is not a loopback address, and {TRUST_VARIABLE}={TRUST_EVERY_CALLER} is set"
        )
    })
}
