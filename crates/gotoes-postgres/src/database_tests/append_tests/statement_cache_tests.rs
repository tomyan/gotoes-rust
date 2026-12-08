//! The append statement cache on a database (slice E2b, founder decision
//! 2): the shapes kept, the statements a connection holds, and what an
//! eviction deallocates. Ported from Go's `append_statement_cache_test.go`
//! and `append_statement_shapes_test.go`; the order of last use is tested
//! without a database in `statement_cache::tests`.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use deadpool_postgres::{Object, Pool, PoolError};
use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;
use tokio_postgres::{Client, Statement};

use super::store_tests::store_of;
use super::{AppendTable, fixed_now, test_event};
use crate::ConnectionSource;
use crate::database_tests::{cluster_config, core_store, pool};
use crate::statement_cache::{AppendStatementCache, MAX_PREPARED_APPEND_SHAPES};

const TEXT: [Type; 1] = [Type::TEXT];

/// A statement of one parameter, its own shape for each `number`.
fn shape(number: usize) -> String {
    format!("SELECT $1::text || '-{number}'")
}

/// The prepared statements `client`'s connection holds whose text holds
/// `holding`, as (text, number of parameters), in text order.
async fn prepared_on(client: &Client, holding: &str) -> Vec<(String, i64)> {
    client
        .query(
            "SELECT statement, cardinality(parameter_types)::bigint FROM pg_prepared_statements
             WHERE strpos(statement, $1) > 0 ORDER BY statement",
            &[&holding],
        )
        .await
        .expect("read the prepared statements")
        .iter()
        .map(|row| (row.get(0), row.get(1)))
        .collect()
}

/// The names of `client`'s prepared statements whose text holds `holding`.
async fn names_on(client: &Client, holding: &str) -> Vec<String> {
    client
        .query(
            "SELECT name FROM pg_prepared_statements WHERE strpos(statement, $1) > 0",
            &[&holding],
        )
        .await
        .expect("read the prepared statements")
        .iter()
        .map(|row| row.get(0))
        .collect()
}

/// A pool that records the shapes it is told to stop keeping. With
/// `fill`, the first time it prepares, it first prepares the bound's worth
/// of other shapes through that cache, as concurrent appenders of new
/// shapes would (Go's `fillingPreparer`). It prepares `refuse` as a text
/// the server refuses (Go's `failingPreparer`).
struct RecordingPool<'a> {
    pool: Pool,
    fill: Option<&'a AppendStatementCache>,
    filled: AtomicBool,
    refuse: Option<String>,
    removed: Mutex<Vec<String>>,
}

impl RecordingPool<'_> {
    fn new(pool: Pool) -> Self {
        Self {
            pool,
            fill: None,
            filled: AtomicBool::new(false),
            refuse: None,
            removed: Mutex::new(Vec::new()),
        }
    }

    fn removed(&self) -> Vec<String> {
        self.removed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ConnectionSource for RecordingPool<'_> {
    type Connection = Object;
    type Error = PoolError;

    fn connection(&self) -> impl Future<Output = Result<Object, PoolError>> + Send {
        self.pool.connection()
    }

    fn client(connection: &Object) -> &Client {
        Pool::client(connection)
    }

    async fn prepare_cached(
        &self,
        connection: &Object,
        text: &str,
        types: &[Type],
    ) -> Result<Statement, tokio_postgres::Error> {
        if let Some(cache) = self.fill
            && !self.filled.swap(true, Ordering::SeqCst)
        {
            for number in 0..MAX_PREPARED_APPEND_SHAPES {
                cache
                    .statement(&self.pool, connection, &meanwhile(number), &TEXT)
                    .await?;
            }
        }
        let text = if self.refuse.as_deref() == Some(text) {
            "SELEC 1"
        } else {
            text
        };
        self.pool.prepare_cached(connection, text, types).await
    }

    fn remove_cached(&self, text: &str, types: &[Type]) {
        self.removed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(text.to_owned());
        self.pool.remove_cached(text, types);
    }

    fn discard(connection: Object) {
        Pool::discard(connection);
    }
}

/// A shape another appender prepares meanwhile.
fn meanwhile(number: usize) -> String {
    format!("SELECT $1::text || '~{number}'")
}

/// Prepares shapes 0 to 31 through `cache` on `connection`, in that order.
async fn fill(cache: &AppendStatementCache, source: &RecordingPool<'_>, connection: &Object) {
    for number in 0..MAX_PREPARED_APPEND_SHAPES {
        cache
            .statement(source, connection, &shape(number), &TEXT)
            .await
            .expect("prepare a shape");
    }
}

// Go: TestAppendStatementCache_GivenAShapeSeenBefore_WhenAsked_ThenItIsNotPreparedAgain.
// Two appends of one shape through the store on a pool of one connection
// use one prepared statement: its name is unchanged.
#[tokio::test]
async fn given_a_shape_seen_before_when_appended_again_then_it_is_not_prepared_again() {
    // Given
    let table = AppendTable::new("test_events_seen_").await;
    let (store, pool) = store_of(&table, 1);
    store
        .append_batch(&[test_event("first", "quote")], &fixed_now)
        .await
        .expect("the first append");
    let connection = pool.get().await.expect("the connection");
    let first = names_on(&connection, table.table.as_str()).await;
    drop(connection);

    // When
    store
        .append_batch(&[test_event("second", "quote")], &fixed_now)
        .await
        .expect("the second append");

    // Then
    let connection = pool.get().await.expect("the connection");
    let second = names_on(&connection, table.table.as_str()).await;
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(second, first);
    let runs: i64 = connection
        .query_one(
            "SELECT (generic_plans + custom_plans)::bigint FROM pg_prepared_statements
             WHERE strpos(statement, $1) > 0",
            &[&table.table.as_str()],
        )
        .await
        .expect("read the statement's plans")
        .get(0);
    assert_eq!(runs, 2, "each append runs the prepared statement");
}

// Go: TestAppendStatementCache_GivenMaxShapesCached_WhenANewShapeIsAsked_ThenItIsNotPreparedAndTheCacheStaysAtTheBound,
// under founder decision 2: the new shape is prepared, the least recently
// used is deallocated on every connection that holds it, and it is
// prepared again when asked.
#[tokio::test]
async fn given_max_shapes_cached_when_a_new_shape_is_asked_then_the_oldest_is_deallocated_on_every_connection()
 {
    // Given: shape 0 on the second connection, then every shape on the first
    let source = RecordingPool::new(pool(cluster_config(), 2));
    let cache = AppendStatementCache::default();
    let first = source.pool.get().await.expect("a connection");
    let second = source.pool.get().await.expect("a second connection");
    cache
        .statement(&source, &second, &shape(0), &TEXT)
        .await
        .expect("prepare shape 0 on the second connection");
    fill(&cache, &source, &first).await;

    // When
    let statement = cache
        .statement(&source, &first, &shape(MAX_PREPARED_APPEND_SHAPES), &TEXT)
        .await
        .expect("prepare one shape too many");

    // Then
    let row = first
        .query_one(&statement, &[&"quote"])
        .await
        .expect("run the new shape");
    assert_eq!(row.get::<_, String>(0), "quote-32");
    assert_eq!(source.removed(), [shape(0)]);
    assert!(prepared_on(&second, "'-0'").await.is_empty());
    assert!(prepared_on(&first, "'-0'").await.is_empty());
    assert_eq!(prepared_on(&first, "SELECT $1::text").await.len(), 32);
    cache
        .statement(&source, &first, &shape(0), &TEXT)
        .await
        .expect("prepare shape 0 again");
    assert_eq!(prepared_on(&first, "'-0'").await.len(), 1);
    assert_eq!(source.removed(), [shape(0), shape(1)]);
}

// Go: TestAppendStatementCache_GivenPreparingFails_WhenAsked_ThenTheErrorIsReturnedAndNothingIsCached.
// With a full cache: the refused shape is not recorded, so it evicts
// nothing, and the next new shape evicts the oldest.
#[tokio::test]
async fn given_preparing_fails_when_asked_then_the_error_is_returned_and_nothing_is_cached() {
    // Given
    let cache = AppendStatementCache::default();
    let mut source = RecordingPool::new(pool(cluster_config(), 1));
    source.refuse = Some(shape(99));
    let connection = source.pool.get().await.expect("a connection");
    fill(&cache, &source, &connection).await;

    // When
    let error = cache
        .statement(&source, &connection, &shape(99), &TEXT)
        .await
        .expect_err("the prepare is refused");

    // Then
    assert_eq!(error.code(), Some(&SqlState::SYNTAX_ERROR));
    assert!(source.removed().is_empty());
    cache
        .statement(&source, &connection, &shape(100), &TEXT)
        .await
        .expect("prepare another shape");
    assert_eq!(source.removed(), [shape(0)]);
}

// Go: the text TestAppendStatementCache_GivenPreparingFails_... asserts,
// "prepare append statement: ...", here through the store, where Go's
// statementFailure wraps it as a failed statement (append_statement.go:57,
// :190): "append statement: prepare append statement: ...". Nothing is
// stored.
#[tokio::test]
async fn given_preparing_fails_when_appended_then_the_error_is_gos_and_nothing_is_stored() {
    // Given
    let table = AppendTable::new("test_events_refused_").await;
    let store = core_store(
        RefusingPool(pool(cluster_config(), 1)),
        cluster_config(),
        table.table.clone(),
    );

    // When
    let error = store
        .append_batch(&[test_event("refused", "quote")], &fixed_now)
        .await
        .expect_err("the prepare is refused");

    // Then
    assert_eq!(
        error.to_string(),
        r#"append statement: prepare append statement: syntax error at or near "SELEC""#
    );
    let source = std::error::Error::source(&error)
        .and_then(|source| source.downcast_ref::<tokio_postgres::Error>())
        .expect("the driver's error");
    assert_eq!(source.code(), Some(&SqlState::SYNTAX_ERROR));
    assert!(table.rows().await.is_empty());
}

/// A pool whose every prepare the server refuses.
struct RefusingPool(Pool);

impl ConnectionSource for RefusingPool {
    type Connection = Object;
    type Error = PoolError;

    fn connection(&self) -> impl Future<Output = Result<Object, PoolError>> + Send {
        self.0.connection()
    }

    fn client(connection: &Object) -> &Client {
        Pool::client(connection)
    }

    fn prepare_cached(
        &self,
        connection: &Object,
        _text: &str,
        types: &[Type],
    ) -> impl Future<Output = Result<Statement, tokio_postgres::Error>> + Send {
        self.0.prepare_cached(connection, "SELEC 1", types)
    }

    fn remove_cached(&self, text: &str, types: &[Type]) {
        self.0.remove_cached(text, types);
    }

    fn discard(connection: Object) {
        Pool::discard(connection);
    }
}

// Go: TestAppendStatementCache_GivenTheCacheFillsWhileAShapeIsBeingPrepared_WhenPrepared_ThenTheShapeIsNotKeptAndRunsUnprepared,
// under founder decision 2: the shape is kept as the most recently used,
// and the least recently used of the others is deallocated.
#[tokio::test]
async fn given_the_cache_fills_while_a_shape_is_prepared_when_prepared_then_it_is_kept_and_the_oldest_deallocated()
 {
    // Given
    let cache = AppendStatementCache::default();
    let mut source = RecordingPool::new(pool(cluster_config(), 1));
    source.fill = Some(&cache);
    let connection = source.pool.get().await.expect("a connection");

    // When
    let statement = cache
        .statement(&source, &connection, &shape(99), &TEXT)
        .await
        .expect("prepare the late shape");

    // Then
    let row = connection
        .query_one(&statement, &[&"quote"])
        .await
        .expect("run the late shape");
    assert_eq!(row.get::<_, String>(0), "quote-99");
    assert_eq!(source.removed(), [meanwhile(0)]);
    assert!(prepared_on(&connection, "'~0'").await.is_empty());
    assert_eq!(prepared_on(&connection, "SELECT $1::text").await.len(), 32);
    assert_eq!(prepared_on(&connection, "'-99'").await.len(), 1);
    let next = cache
        .statement(&source, &connection, &shape(100), &TEXT)
        .await;
    next.expect("prepare another shape");
    assert_eq!(
        source.removed(),
        [meanwhile(0), meanwhile(1)],
        "the late shape is kept"
    );
}

// Go: TestAppendStatement_GivenMoreBatchShapesThanTheCacheHolds_WhenAppended_ThenEveryBatchAppendsAndTheCacheStaysAtTheBound
// (append_statement_shapes_test.go). One more batch size than the cache
// holds, through the store on a pool of one connection; the connection
// holds the 32 shapes used last, and the batch of one is deallocated.
#[tokio::test]
async fn given_more_batch_shapes_than_the_cache_holds_when_appended_then_every_batch_appends_and_the_cache_stays_at_the_bound()
 {
    // Given
    let table = AppendTable::new("test_events_shapes_").await;
    let (store, pool) = store_of(&table, 1);
    let mut appended = 0;

    // When
    for size in 1..=MAX_PREPARED_APPEND_SHAPES + 1 {
        let batch: Vec<_> = (0..size)
            .map(|position| test_event(&format!("shape-{size}-{position}"), "shape"))
            .collect();
        let seqs = store
            .append_batch(&batch, &fixed_now)
            .await
            .unwrap_or_else(|error| panic!("batch of {size}: {error}"))
            .seqs;
        assert_eq!(seqs.len(), size);
        appended += size;
    }

    // Then
    assert_eq!(table.rows().await.len(), appended);
    let connection = pool.get().await.expect("the connection");
    let mut parameters: Vec<i64> = prepared_on(&connection, table.table.as_str())
        .await
        .into_iter()
        .map(|(_, parameters)| parameters)
        .collect();
    parameters.sort_unstable();
    let expected: Vec<i64> = (2..=33).map(|size| 1 + 10 * size).collect();
    assert_eq!(parameters, expected);
}
