//! The development server's address rule. No Go test: Go has no such
//! binary (`PLAN.md` section 1, decision 9).

use std::ffi::OsString;
use std::net::SocketAddr;

use super::{AddressError, DEFAULT_ADDRESS, listen_address};

fn given(arguments: &[&str]) -> Result<SocketAddr, AddressError> {
    listen_address(arguments.iter().map(OsString::from))
}

fn address(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

#[test]
fn given_no_argument_then_it_is_the_default_loopback_address() {
    assert_eq!(given(&[]), Ok(address("127.0.0.1:8080")));
    assert_eq!(DEFAULT_ADDRESS, "127.0.0.1:8080");
}

#[test]
fn given_a_loopback_address_then_it_is_used() {
    for text in [
        "127.0.0.1:9000",
        "127.255.255.254:1",
        "127.0.0.1:0",
        "[::1]:8080",
    ] {
        assert_eq!(given(&[text]), Ok(address(text)), "{text}");
    }
}

#[test]
fn given_an_address_that_is_not_loopback_then_it_is_refused() {
    for text in [
        "0.0.0.0:8080",
        "128.0.0.1:8080",
        "126.255.255.255:8080",
        "192.168.1.10:8080",
        "[::]:8080",
        "[::2]:8080",
        "[::ffff:127.0.0.1]:8080",
    ] {
        let refusal = given(&[text]).unwrap_err();
        assert_eq!(refusal, AddressError::NotLoopback(address(text)), "{text}");
        assert_eq!(
            refusal.to_string(),
            format!(
                "{} is not a loopback address: the development server has no authorisation and listens on 127.0.0.0/8 or ::1 only",
                address(text)
            )
        );
    }
}

#[test]
fn given_an_argument_that_is_not_a_socket_address_then_it_is_refused() {
    for text in ["localhost:8080", "127.0.0.1", "8080", "", "127.0.0.1:99999"] {
        let refusal = given(&[text]).unwrap_err();
        assert_eq!(
            refusal,
            AddressError::NotAnAddress(text.to_owned()),
            "{text}"
        );
        assert_eq!(
            refusal.to_string(),
            format!("{text:?} is not a socket address such as 127.0.0.1:8080")
        );
    }
}

#[test]
fn given_more_than_one_argument_then_it_is_refused() {
    let refusal = given(&["127.0.0.1:1", "127.0.0.1:2"]).unwrap_err();
    assert_eq!(refusal, AddressError::TooManyArguments(2));
    assert_eq!(
        refusal.to_string(),
        "expected at most one argument, the address to listen on; got 2"
    );
}

#[cfg(unix)]
#[test]
fn given_an_argument_that_is_not_utf8_then_it_is_refused_with_its_bytes_replaced() {
    use std::os::unix::ffi::OsStringExt;
    let argument = OsString::from_vec(b"127.0.0.1:\xff".to_vec());
    let refusal = listen_address([argument]).unwrap_err();
    assert_eq!(
        refusal,
        AddressError::NotAnAddress("127.0.0.1:\u{fffd}".to_owned())
    );
}
