//! The built binary refuses an address that is not loopback before it
//! listens, with exit status 2 and a sentence on standard error.

use std::process::Command;

#[test]
fn given_an_address_that_is_not_loopback_then_the_binary_exits_with_status_2() {
    let output = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"))
        .arg("0.0.0.0:8080")
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        stderr,
        "gotoes-dev-server: 0.0.0.0:8080 is not a loopback address: the development server has no authorisation and listens on 127.0.0.0/8 or ::1 only\n"
    );
    assert!(output.stdout.is_empty());
}

#[test]
fn given_two_arguments_then_the_binary_exits_with_status_2() {
    let output = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"))
        .args(["127.0.0.1:1", "127.0.0.1:2"])
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2));
}

#[cfg(unix)]
#[test]
fn given_an_argument_that_is_not_utf8_then_the_binary_exits_with_status_2() {
    use std::os::unix::ffi::OsStringExt;
    let output = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"))
        .arg(std::ffi::OsString::from_vec(b"127.0.0.1:\xff".to_vec()))
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("is not a socket address"), "{stderr}");
}

// New (slice H4): a failure is exit status 1, not 0 (`MAPPING.md`
// "Shutdown (slice H4)"): the address is already listened on.
#[test]
fn given_an_address_already_in_use_then_the_binary_exits_with_status_1() {
    let taken = std::net::TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let address = taken.local_addr().expect("an address");
    let output = Command::new(env!("CARGO_BIN_EXE_gotoes-dev-server"))
        .arg(address.to_string())
        .output()
        .expect("the binary runs");
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.starts_with(&format!("gotoes-dev-server: cannot listen on {address}: ")),
        "{stderr}"
    );
}
