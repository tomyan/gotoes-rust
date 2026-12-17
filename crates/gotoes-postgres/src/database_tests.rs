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
mod proxy_tests;
mod public_store_tests;
pub(super) mod read_tests;
mod reader_error_tests;
mod reader_step_tests;
mod schema_check_tests;
mod schema_sql_tests;
mod served_kit_tests;
mod served_shutdown_tests;
mod served_start_tests;
mod table_name_tests;
mod watermark_tests;

// What the served suites share with gotoes-server's tests: serving the
// routes for a client, until stopped, and reading a stream's next sequence
// (twelfth factoring review, finding 146).
#[path = "../../gotoes-server/tests/support/graceful.rs"]
mod graceful;
#[path = "../../gotoes-server/tests/support/next_seq.rs"]
mod next_seq;
#[path = "../../gotoes-server/tests/support/serve.rs"]
mod serve;

use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use deadpool_postgres::{Manager, Pool, Runtime};
use futures_core::Stream;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Config, NoTls};

use crate::connector::Connector;
use crate::table_name::{MAX_IDENTIFIER_BYTES, longest_derived_identifier};
use crate::{ConnectionSource, Store, TableName};

/// The deadline of a connection. The E0 driver check measured a local
/// cluster answering in milliseconds (`PLAN.md`, section 4); 5 s is far
/// above that, and below the 10 s after which nextest kills a test.
const CONNECT_DEADLINE: Duration = Duration::from_secs(5);

/// The deadline of a test pool's wait for a free connection: as
/// [`CONNECT_DEADLINE`], far above a local cluster's answer and below the
/// 10 s after which nextest kills a test.
const POOL_WAIT: Duration = CONNECT_DEADLINE;

fn required_env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!("{name} is not set: run the tests with cargo nextest, whose setup script starts PostgreSQL")
    })
}

/// The run's cluster, as the setup script wrote it.
pub(crate) fn cluster_config() -> Config {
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

/// A pool of at most `size` connections made from `config`, whose wait
/// for a free connection has the deadline [`POOL_WAIT`].
pub(crate) fn pool(config: Config, size: usize) -> Pool {
    Pool::builder(Manager::new(config, NoTls))
        .max_size(size)
        .wait_timeout(Some(POOL_WAIT))
        .runtime(Runtime::Tokio1)
        .build()
        .expect("build a pool")
}

/// A store core on `table` that takes its connections from `source`, and
/// makes its `LISTEN` connection and its cancel requests from `config`
/// without TLS.
pub(crate) fn core_store<S: ConnectionSource>(
    source: S,
    config: Config,
    table: TableName,
) -> Store<S> {
    Store::from_connector(source, Connector::new(config, NoTls), table)
}

/// The path of the run's cluster's Unix socket, the only way it listens.
fn cluster_socket() -> PathBuf {
    let config = cluster_config();
    match (config.get_hosts(), config.get_ports()) {
        ([tokio_postgres::config::Host::Unix(directory), ..], [port, ..]) => {
            directory.join(format!(".s.PGSQL.{port}"))
        }
        other => panic!("the run's cluster is on a Unix socket, not {other:?}"),
    }
}

/// Settings that reach the run's cluster through a relay on `port` of the
/// loopback address, with the deadline of a connection
/// ([`CONNECT_DEADLINE`]). A new configuration: `host` adds a host to
/// those a configuration has, and the cluster's is its Unix socket.
fn relayed_config(port: u16) -> Config {
    let cluster = cluster_config();
    let mut relayed = Config::new();
    relayed
        .host("127.0.0.1")
        .port(port)
        .user(cluster.get_user().expect("the cluster's user"))
        .dbname("postgres")
        .connect_timeout(CONNECT_DEADLINE);
    relayed
}

/// A loopback port that relays each connection to the run's cluster, as
/// [`serve_relay`] does, and the count of bytes the server has sent
/// through it.
async fn relay(delay: Duration) -> (u16, Arc<AtomicU64>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    let received = Arc::new(AtomicU64::new(0));
    serve_relay(listener, delay, Arc::clone(&received));
    (port, received)
}

/// Relays each connection `listener` accepts to the run's cluster until
/// the test ends, opening the way to the server only after `delay`: each
/// new connection, a cancel request's among them, takes that long to reach
/// the server, as it can on a network. Adds the length of what the server
/// sends to `received`.
fn serve_relay(listener: tokio::net::TcpListener, delay: Duration, received: Arc<AtomicU64>) {
    let socket = cluster_socket();
    tokio::spawn(async move {
        while let Ok((inbound, _)) = listener.accept().await {
            tokio::spawn(relay_one(
                inbound,
                socket.clone(),
                delay,
                Arc::clone(&received),
            ));
        }
    });
}

/// Relays `inbound` to the Unix socket `socket` after `delay`, until
/// either side closes, adding what the server sends to `received`.
async fn relay_one(
    inbound: tokio::net::TcpStream,
    socket: PathBuf,
    delay: Duration,
    received: Arc<AtomicU64>,
) {
    tokio::time::sleep(delay).await;
    let Ok(outbound) = tokio::net::UnixStream::connect(&socket).await else {
        return;
    };
    let (mut client_read, client_write) = inbound.into_split();
    let (server_read, mut server_write) = outbound.into_split();
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut client_read, &mut server_write).await;
    });
    count_into(server_read, client_write, received).await;
}

/// Copies what the server sends to the client, adding its length to
/// `counted`.
async fn count_into(
    mut server_read: tokio::net::unix::OwnedReadHalf,
    mut client_write: tokio::net::tcp::OwnedWriteHalf,
    counted: Arc<AtomicU64>,
) {
    let mut buffer = vec![0_u8; 64 * 1024];
    while let Ok(read) = server_read.read(&mut buffer).await {
        if read == 0 || client_write.write_all(&buffer[..read]).await.is_err() {
            return;
        }
        counted.fetch_add(read as u64, Ordering::SeqCst);
    }
}

/// The next item of `stream`, or `None` when it has ended. The store core's
/// stream and the public one are both read through it.
async fn poll_next<T: Stream + Unpin>(stream: &mut T) -> Option<T::Item> {
    std::future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}

/// The next item of `stream` if it comes within `wait`: `None` if none
/// came, `Some(None)` if the stream ended. For a read that must not fail
/// when nothing comes; a read that must deliver uses
/// `gotoes_testkit::next_within`, which fails.
async fn next_if_within<T: Stream + Unpin>(
    stream: &mut T,
    wait: Duration,
) -> Option<Option<T::Item>> {
    tokio::time::timeout(wait, poll_next(stream)).await.ok()
}

/// How long a test waits to show that a read yields nothing: three of the
/// reader's 100 ms polls (Go's `livePollInterval`), and three of a
/// historical read's 100 ms waits at a held sequence or a refused fill.
/// Go's contract: `orderingWindow`.
const WINDOW: Duration = Duration::from_millis(300);

/// Whether `stream` yields nothing within `window`: no item, no error and
/// not its end. For a read that must wait; one that must deliver uses
/// `gotoes_testkit::next_within`.
async fn nothing_within<T: Stream + Unpin>(stream: &mut T, window: Duration) -> bool {
    tokio::time::timeout(window, poll_next(stream))
        .await
        .is_err()
}

/// The ids of every event `events` gives until it ends, each of which
/// must come within `wait`.
async fn stream_ids<T>(mut events: T, wait: Duration) -> Vec<String>
where
    T: Stream<Item = Result<gotoes::StreamEvent, crate::Error>> + Unpin,
{
    let mut ids = Vec::new();
    while let Some(item) = gotoes_testkit::next_within(&mut events, wait).await {
        ids.push(item.expect("an event").event.metadata.id);
    }
    ids
}

/// The name of the identity sequence behind `table`'s `seq` column.
async fn sequence_of(client: &Client, table: &TableName) -> String {
    client
        .query_one(
            "SELECT pg_get_serial_sequence($1, 'seq')",
            &[&table.as_str()],
        )
        .await
        .expect("read the sequence name")
        .get(0)
}

/// The next value of `table`'s identity sequence, without taking it, read
/// on `client`. Go: `postgresSequenceControl.NextIdentityValue`.
async fn next_identity_value(client: &Client, table: &TableName) -> i64 {
    let sequence = sequence_of(client, table).await;
    client
        .query_one(
            &format!(
                "SELECT CASE WHEN is_called THEN last_value + 1 ELSE last_value END FROM {sequence}"
            ),
            &[],
        )
        .await
        .expect("read the identity sequence")
        .get(0)
}

/// A gap marker row at `seq` in `table`, as a reader's gap fill writes
/// one. A row already at `seq` is left as it is, and must be a gap marker.
/// Go: `postgresSequenceControl.InsertGapMarker`.
async fn insert_gap_marker(client: &Client, table: &TableName, seq: i64) {
    client
        .execute(
            &format!(
                "INSERT INTO {table} (seq, id, owner, created, schema_type, aggregate_type, aggregate_id, namespace, data)
                 OVERRIDING SYSTEM VALUE
                 VALUES ($1, $2, 'system', NOW(), 'gap_marker_v1', 'system', $2, 'system', $3::text::jsonb)
                 ON CONFLICT (seq) DO NOTHING"
            ),
            &[&seq, &format!("gap-{seq}"), &format!(r#"{{"missing_sequence": {seq}}}"#)],
        )
        .await
        .expect("insert a gap marker");
    let schema_type: String = client
        .query_one(
            &format!("SELECT schema_type FROM {table} WHERE seq = $1"),
            &[&seq],
        )
        .await
        .expect("read the row at the sequence")
        .get(0);
    assert_eq!(
        schema_type, "gap_marker_v1",
        "the row at {seq} is not a gap marker"
    );
}

/// The number of `table`'s rows that meet `condition`, an SQL condition.
async fn count_where(client: &Client, table: &TableName, condition: &str) -> i64 {
    client
        .query_one(
            &format!("SELECT COUNT(*) FROM {table} WHERE {condition}"),
            &[],
        )
        .await
        .expect("count rows")
        .get(0)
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

/// `prefix` followed by 16 random hexadecimal digits, which no other test
/// of the run uses. Go: `internalTestTableName`, which takes the tail of a
/// ULID; the tail is cut so that the name passes the check, which makes
/// the `TableName`.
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
