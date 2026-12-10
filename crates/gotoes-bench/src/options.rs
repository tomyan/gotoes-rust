//! The harness's command line.
//!
//! ```text
//! gotoes-bench [--appends N] [--deliveries N] [--warmup N]
//!              [--postgres-host DIR] [--postgres-port PORT] [--postgres-user NAME]
//! ```

use std::time::Duration;

use tokio_postgres::Config;

use crate::run::Plan;

#[cfg(test)]
mod tests;

/// The plan when no count is given: 2000 appends a case, whose p99 is the
/// sample at rank 1980, the 21st largest, and 1000 deliveries a case.
pub(crate) const DEFAULT_PLAN: Plan = Plan {
    appends: 2_000,
    deliveries: 1_000,
    warmup: 100,
};

/// How long a connection to PostgreSQL may take. A local cluster answers
/// in milliseconds (`PLAN.md`, section 4); five seconds means it will not.
const CONNECT_DEADLINE: Duration = Duration::from_secs(5);

/// What the command line asks for.
#[derive(Debug, Clone)]
pub(crate) struct Options {
    /// How many calls each case makes.
    pub(crate) plan: Plan,
    /// The PostgreSQL cluster to measure on, if one was named.
    pub(crate) postgres: Option<Config>,
}

/// The options `args` give, or a sentence saying what is wrong with them.
pub(crate) fn parse(args: impl IntoIterator<Item = String>) -> Result<Options, String> {
    let mut plan = DEFAULT_PLAN;
    let mut host = None;
    let mut port = 5432;
    let mut user = "postgres".to_owned();
    let mut args = args.into_iter();
    while let Some(flag) = args.next() {
        let value = args.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--appends" => plan.appends = count(&flag, &value)?,
            "--deliveries" => plan.deliveries = count(&flag, &value)?,
            "--warmup" => plan.warmup = value.parse().map_err(|_| not_a_count(&flag, &value))?,
            "--postgres-host" => host = Some(value),
            "--postgres-port" => {
                port = value
                    .parse()
                    .map_err(|_| format!("{flag} {value}: not a port"))?;
            }
            "--postgres-user" => user = value,
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    let postgres = host.map(|host| {
        let mut config = Config::new();
        config
            .host(host)
            .port(port)
            .user(user)
            .dbname("postgres")
            .connect_timeout(CONNECT_DEADLINE);
        config
    });
    Ok(Options { plan, postgres })
}

/// `value` as a count above zero.
fn count(flag: &str, value: &str) -> Result<usize, String> {
    match value.parse() {
        Ok(0) | Err(_) => Err(not_a_count(flag, value)),
        Ok(count) => Ok(count),
    }
}

fn not_a_count(flag: &str, value: &str) -> String {
    format!("{flag} {value}: not a count")
}
