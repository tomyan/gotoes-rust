//! Tests that need PostgreSQL, and what they share. The run's cluster is
//! started by `scripts/test-postgres` (`FACTORY.md`, "Tests that need
//! PostgreSQL"), which nextest runs only for tests in a module named
//! `database_tests`, and passes its address in `GOTOES_TEST_PGHOST`,
//! `GOTOES_TEST_PGPORT` and `GOTOES_TEST_PGUSER`. A test without them fails.
//!
//! Every test makes tables under a name no other test uses
//! ([`fresh_table_name`]) and touches no other table. Tables are not
//! dropped: the cluster and its directory are deleted after the run.

mod append_tests;
mod apply_schema_failure_tests;
mod apply_schema_tests;
mod check_table_failure_tests;
mod kit_tests;
mod listener_tests;
mod live_tests;
mod public_store_tests;
pub(super) mod read_tests;
mod reader_error_tests;
mod reader_step_tests;
mod schema_check_tests;
mod schema_sql_tests;
mod table_name_tests;
mod watermark_tests;

use std::time::Duration;

use tokio_postgres::types::Type;
use tokio_postgres::{Client, Config, NoTls};

use crate::TableName;
use crate::table_name::{MAX_IDENTIFIER_BYTES, longest_derived_identifier};

/// The deadline of a connection. The E0 driver check measured a local
/// cluster answering in milliseconds (`PLAN.md`, section 4); 5 s is far
/// above that, and below the 10 s after which nextest kills a test.
const CONNECT_DEADLINE: Duration = Duration::from_secs(5);

fn required_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is not set: run the tests with cargo nextest, whose setup script starts PostgreSQL")
    })
}

/// The run's cluster, as the setup script wrote it.
fn cluster_config() -> Config {
    let port = required_env("GOTOES_TEST_PGPORT");
    let mut config = Config::new();
    config
        .host(required_env("GOTOES_TEST_PGHOST"))
        .port(port.parse().expect("GOTOES_TEST_PGPORT is a port number"))
        .user(required_env("GOTOES_TEST_PGUSER"))
        .dbname("postgres")
        .connect_timeout(CONNECT_DEADLINE);
    config
}

/// A client of the run's cluster, its connection driven by a spawned task.
async fn connect() -> Client {
    let (client, connection) = cluster_config()
        .connect(NoTls)
        .await
        .expect("connect to the run's cluster");
    tokio::spawn(connection);
    client
}

/// A client whose connection has been dropped: every call it makes fails
/// with "connection closed". Go's tests use a database handle that cannot
/// connect (`unconnectedDB`) to show that a call touched no database.
async fn closed_client() -> Client {
    let (client, connection) = cluster_config()
        .connect(NoTls)
        .await
        .expect("connect to the run's cluster");
    drop(connection);
    client
}

/// A client whose unqualified names resolve in a new schema of its own, as
/// Go's `testutil.PostgresSchemaFromEnv` gives.
async fn connect_in_new_schema() -> Client {
    let client = connect().await;
    let schema = fresh_table_name("schema_");
    client
        .batch_execute(&format!(
            "CREATE SCHEMA {schema}; SET search_path TO {schema}"
        ))
        .await
        .expect("create the schema and use it");
    client
}

/// `prefix` followed by 16 random hexadecimal digits, which no other test
/// of the run uses. Go: `internalTestTableName`, which takes the tail of a
/// ULID; the tail is cut so that the name passes the check, which makes
/// the `TableName`.
/// A loopback port held by a socket that is bound and does not listen, so
/// that every connection to it is refused, and no other test can take the
/// port while the socket is kept. `TcpSocket::listen` serves it later.
fn refusing_port() -> (tokio::net::TcpSocket, u16) {
    let socket = tokio::net::TcpSocket::new_v4().expect("a socket");
    socket
        .bind(std::net::SocketAddr::from(([127, 0, 0, 1], 0)))
        .expect("bind a loopback port");
    let port = socket.local_addr().expect("its address").port();
    (socket, port)
}

fn fresh_table_name(prefix: &str) -> TableName {
    let random = getrandom::u64().expect("random bits for a table name");
    let tail = format!("{random:016x}");
    let room = MAX_IDENTIFIER_BYTES - longest_derived_identifier("").len() - prefix.len();
    let name = format!("{prefix}{}", &tail[tail.len() - room.min(tail.len())..]);
    TableName::try_from(name).expect("a fresh table name is valid")
}

/// A new table made by `apply_schema`. Go: the table of
/// `testutil.PostgresUnstartedStoreFromEnv`.
async fn applied_table(client: &mut Client, prefix: &str) -> TableName {
    let table = fresh_table_name(prefix);
    crate::apply_schema(client, &table)
        .await
        .expect("apply the schema to a fresh table");
    table
}

/// A table's shape as the system catalogues report it: its columns in
/// order, the indexes that back no constraint and its constraints, each by
/// name. Go: `readCatalogue` (`start_schema_check_test.go`). The columns
/// Go reads as `name` and `"char"` are cast to text, which the driver reads
/// as a string.
#[derive(Debug, PartialEq, Eq)]
struct Catalogue {
    /// Name, type, not null, identity, default.
    columns: Vec<(String, String, bool, String, String)>,
    /// Name, definition from `USING` on, unique, valid.
    indexes: Vec<(String, String, bool, bool)>,
    /// Name, definition.
    constraints: Vec<(String, String)>,
}

const CATALOGUE_COLUMNS: &str = "
    SELECT a.attname::text, format_type(a.atttypid, a.atttypmod), a.attnotnull, a.attidentity::text,
           COALESCE(pg_get_expr(d.adbin, d.adrelid), '')
    FROM pg_attribute a
    LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
    WHERE a.attrelid = $1::regclass AND a.attnum > 0 AND NOT a.attisdropped
    ORDER BY a.attnum";

const CATALOGUE_INDEXES: &str = "
    SELECT c.relname::text, substring(pg_get_indexdef(i.indexrelid) from ' USING (.*)$'), i.indisunique, i.indisvalid
    FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
    WHERE i.indrelid = $1::regclass
    AND NOT EXISTS (SELECT 1 FROM pg_constraint k WHERE k.conindid = i.indexrelid)
    ORDER BY c.relname";

const CATALOGUE_CONSTRAINTS: &str = "
    SELECT conname::text, pg_get_constraintdef(oid) FROM pg_constraint
    WHERE conrelid = $1::regclass ORDER BY conname";

async fn read_catalogue(client: &Client, table: &TableName) -> Catalogue {
    let columns = catalogue_rows(client, CATALOGUE_COLUMNS, table).await;
    let indexes = catalogue_rows(client, CATALOGUE_INDEXES, table).await;
    let constraints = catalogue_rows(client, CATALOGUE_CONSTRAINTS, table).await;
    Catalogue {
        columns: columns
            .iter()
            .map(|row| (row.get(0), row.get(1), row.get(2), row.get(3), row.get(4)))
            .collect(),
        indexes: indexes
            .iter()
            .map(|row| (row.get(0), row.get(1), row.get(2), row.get(3)))
            .collect(),
        constraints: constraints
            .iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect(),
    }
}

/// Runs a catalogue query with the table name as its one `text` parameter.
async fn catalogue_rows(
    client: &Client,
    query: &str,
    table: &TableName,
) -> Vec<tokio_postgres::Row> {
    let statement = client
        .prepare_typed(query, &[Type::TEXT])
        .await
        .expect("prepare a catalogue query");
    client
        .query(&statement, &[&table.as_str()])
        .await
        .expect("read the catalogue")
}

/// Whether the table has the column. Go: `columnExists`
/// (`erase_on_newer_migration_test.go`).
async fn column_exists(client: &Client, table: &TableName, column: &str) -> bool {
    client
        .query_one(
            "SELECT EXISTS (
                SELECT 1 FROM information_schema.columns
                WHERE table_schema = current_schema() AND table_name = $1 AND column_name = $2
            )",
            &[&table.as_str(), &column],
        )
        .await
        .expect("ask whether the column exists")
        .get(0)
}

/// Whether the index exists. Go: `indexExists`
/// (`erase_on_newer_migration_test.go`).
async fn index_exists(client: &Client, index: &str) -> bool {
    client
        .query_one(
            "SELECT EXISTS (
                SELECT 1 FROM pg_indexes WHERE schemaname = current_schema() AND indexname = $1
            )",
            &[&index],
        )
        .await
        .expect("ask whether the index exists")
        .get(0)
}
