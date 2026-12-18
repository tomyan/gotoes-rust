//! The development server's address rule, and the opt-in that lifts it.
//! No Go test: Go has no such binary (`PLAN.md` section 1, decision 9,
//! amended by decision 89).

use std::ffi::OsString;
use std::net::SocketAddr;

use super::{
    AddressError, DEFAULT_ADDRESS, TRUST_EVERY_CALLER, TRUST_VARIABLE, listen_address,
    trust_warning,
};

fn given(arguments: &[&str]) -> Result<SocketAddr, AddressError> {
    listen_address(arguments.iter().map(OsString::from), None)
}

fn trusting(arguments: &[&str], trust: &str) -> Result<SocketAddr, AddressError> {
    listen_address(
        arguments.iter().map(OsString::from),
        Some(OsString::from(trust)),
    )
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
                "{} is not a loopback address: the development server has no authorisation and listens on 127.0.0.0/8 or ::1 only. Set GOTOES_DEV_SERVER_TRUST=every-caller to listen on it with no caller checked.",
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
    let refusal = listen_address([argument], None).unwrap_err();
    assert_eq!(
        refusal,
        AddressError::NotAnAddress("127.0.0.1:\u{fffd}".to_owned())
    );
}

// New (slice H5, decision 89): the variable's name and its one value.
#[test]
fn given_the_opt_in_then_it_is_gotoes_dev_server_trust_set_to_every_caller() {
    assert_eq!(TRUST_VARIABLE, "GOTOES_DEV_SERVER_TRUST");
    assert_eq!(TRUST_EVERY_CALLER, "every-caller");
}

// New (slice H5): with the opt-in, any address is accepted, loopback or
// not, and the default stays the default.
#[test]
fn given_every_caller_then_any_address_is_accepted() {
    for text in [
        "0.0.0.0:8080",
        "0.0.0.0:0",
        "192.168.1.10:8080",
        "[::]:8080",
        "[::ffff:127.0.0.1]:8080",
        "127.0.0.1:9000",
        "[::1]:8080",
    ] {
        assert_eq!(
            trusting(&[text], "every-caller"),
            Ok(address(text)),
            "{text}"
        );
    }
    assert_eq!(trusting(&[], "every-caller"), Ok(address("127.0.0.1:8080")));
}

// New (slice H5): any other value is refused, whatever the address, with
// the value in its Debug form.
#[test]
fn given_another_value_then_it_is_refused_whatever_the_address() {
    for value in [
        "",
        "trust",
        "true",
        "1",
        "Every-Caller",
        "EVERY-CALLER",
        "every-caller ",
        " every-caller",
        "every-callers",
        "every_caller",
        "every-caller\n",
    ] {
        for text in ["0.0.0.0:8080", "127.0.0.1:8080"] {
            let refusal = trusting(&[text], value).unwrap_err();
            assert_eq!(
                refusal,
                AddressError::UnknownTrust(value.to_owned()),
                "{value:?} {text}"
            );
            assert_eq!(
                refusal.to_string(),
                format!(
                    "GOTOES_DEV_SERVER_TRUST is {value:?}; its one value is every-caller, which listens on any address with no caller checked"
                )
            );
        }
    }
}

// New (slice H5): the arguments are checked before the variable.
#[test]
fn given_a_wrong_argument_and_a_wrong_value_then_the_argument_is_refused() {
    assert_eq!(
        trusting(&["localhost:8080"], "yes"),
        Err(AddressError::NotAnAddress("localhost:8080".to_owned()))
    );
    assert_eq!(
        trusting(&["127.0.0.1:1", "127.0.0.1:2"], "yes"),
        Err(AddressError::TooManyArguments(2))
    );
    assert_eq!(
        trusting(&["127.0.0.1:1", "127.0.0.1:2"], "every-caller"),
        Err(AddressError::TooManyArguments(2))
    );
}

#[cfg(unix)]
#[test]
fn given_a_value_that_is_not_utf8_then_it_is_refused_with_its_bytes_replaced() {
    use std::os::unix::ffi::OsStringExt;
    let value = OsString::from_vec(b"every-caller\xff".to_vec());
    let refusal = listen_address([OsString::from("0.0.0.0:8080")], Some(value)).unwrap_err();
    assert_eq!(
        refusal,
        AddressError::UnknownTrust("every-caller\u{fffd}".to_owned())
    );
}

// New (slice H5): the warning names the address bound and is written only
// for an address that is not loopback.
#[test]
fn given_a_bound_address_then_a_warning_is_given_only_when_it_is_not_loopback() {
    for text in [
        "0.0.0.0:41234",
        "192.168.1.10:8080",
        "[::]:8080",
        "[::ffff:127.0.0.1]:1",
    ] {
        assert_eq!(
            trust_warning(address(text)),
            Some(format!(
                "warning: no caller is checked: {} is not a loopback address, and GOTOES_DEV_SERVER_TRUST=every-caller is set",
                address(text)
            )),
            "{text}"
        );
    }
    for text in ["127.0.0.1:8080", "127.255.255.254:1", "[::1]:8080"] {
        assert_eq!(trust_warning(address(text)), None, "{text}");
    }
}
