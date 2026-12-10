//! The command line.

use std::time::Duration;

use tokio_postgres::config::Host;

use super::{DEFAULT_PLAN, parse};
use crate::run::Plan;

fn args(text: &str) -> Vec<String> {
    text.split_whitespace().map(String::from).collect()
}

#[test]
fn given_no_options_then_the_default_plan_runs_without_postgres() {
    let options = parse(Vec::new()).expect("options");
    assert_eq!(options.plan, DEFAULT_PLAN);
    assert_eq!(
        DEFAULT_PLAN,
        Plan {
            appends: 2_000,
            deliveries: 1_000,
            warmup: 100
        }
    );
    assert!(options.postgres.is_none());
}

#[test]
fn given_counts_then_the_plan_holds_them() {
    let options = parse(args("--appends 7 --deliveries 9 --warmup 0")).expect("options");
    assert_eq!(
        options.plan,
        Plan {
            appends: 7,
            deliveries: 9,
            warmup: 0
        }
    );
}

#[test]
fn given_a_postgres_host_then_the_cluster_is_reached_there_with_the_defaults() {
    let options = parse(args("--postgres-host /tmp/cluster")).expect("options");
    let config = options.postgres.expect("a cluster");
    assert_eq!(config.get_hosts(), [Host::Unix("/tmp/cluster".into())]);
    assert_eq!(config.get_ports(), [5432]);
    assert_eq!(config.get_user(), Some("postgres"));
    assert_eq!(config.get_dbname(), Some("postgres"));
    assert_eq!(config.get_connect_timeout(), Some(&Duration::from_secs(5)));
}

#[test]
fn given_a_port_and_a_user_then_the_cluster_is_reached_with_them() {
    let options = parse(args(
        "--postgres-port 6543 --postgres-user quotes --postgres-host /run/pg",
    ))
    .expect("options");
    let config = options.postgres.expect("a cluster");
    assert_eq!(config.get_hosts(), [Host::Unix("/run/pg".into())]);
    assert_eq!(config.get_ports(), [6543]);
    assert_eq!(config.get_user(), Some("quotes"));
}

#[test]
fn given_a_port_or_user_without_a_host_then_postgres_is_not_measured() {
    let options = parse(args("--postgres-port 6543 --postgres-user quotes")).expect("options");
    assert!(options.postgres.is_none());
}

#[test]
fn given_a_bad_option_then_the_refusal_names_it() {
    for (text, refusal) in [
        ("--appends 0", "--appends 0: not a count"),
        ("--appends many", "--appends many: not a count"),
        ("--deliveries 0", "--deliveries 0: not a count"),
        ("--warmup -1", "--warmup -1: not a count"),
        ("--postgres-port 70000", "--postgres-port 70000: not a port"),
        ("--appends", "--appends needs a value"),
        ("--rounds 3", "unknown option --rounds"),
    ] {
        assert_eq!(
            parse(args(text)).map(|_| ()),
            Err(refusal.to_owned()),
            "{text}"
        );
    }
}
