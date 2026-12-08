//! The refusal a server's role shows a store declared writable.

use super::ServerRole;

// Go: `serverRole.mismatch` for a store declared writable (server_role.go):
// a server in recovery is named first, since on a hot standby the
// connection is also read-only; a read-only connection next; and a
// writable connection on a primary refuses nothing.
#[test]
fn given_each_role_then_the_refusal_names_recovery_first_then_a_read_only_connection() {
    let refusal = |in_recovery, read_only| {
        ServerRole {
            in_recovery,
            read_only,
        }
        .refusal()
    };
    let recovery = Some("primary: server is in recovery at Start".to_owned());
    let read_only = Some("primary: connection is read-only at Start".to_owned());
    assert_eq!(refusal(true, true), recovery);
    assert_eq!(refusal(true, false), recovery);
    assert_eq!(refusal(false, true), read_only);
    assert_eq!(refusal(false, false), None);
}
