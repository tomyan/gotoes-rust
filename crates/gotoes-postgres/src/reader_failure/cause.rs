//! The error of one failed attempt of the shared reader, its checkpoint
//! or its erasure: Go's `ReaderError.Err`.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use tokio_postgres::error::{DbError, SqlState};

/// The error of one failed attempt: Go's `ReaderError.Err`. It holds the
/// error's text as Go writes it, the error values, and the SQLSTATE of the
/// first PostgreSQL error among them.
///
/// There is one error value for every step but one: a failed erasure run
/// whose measurement of the overdue rows also failed holds the run's error
/// and the measurement's, in that order, as Go joins them with
/// `errors.Join`.
///
/// The text holds the first value's own text, so a report that writes each
/// error of a chain writes that text twice.
#[derive(Debug, Clone)]
pub struct ReaderFailureCause {
    text: String,
    errors: Vec<Arc<dyn Error + Send + Sync>>,
    sqlstate: Option<SqlState>,
}

#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the store makes causes, which later slices add; until then only its tests do"
    )
)]
impl ReaderFailureCause {
    /// The cause with the text Go's error has and the error value it was
    /// made from. The text is passed in, and not written from the value,
    /// because the driver writes a server error as `db error` where Go's
    /// driver writes `pq: ` and the server's message.
    pub(crate) fn new(text: String, error: impl Error + Send + Sync + 'static) -> Self {
        let error: Arc<dyn Error + Send + Sync> = Arc::new(error);
        let sqlstate = first_sqlstate(&*error);
        Self {
            text,
            errors: vec![error],
            sqlstate,
        }
    }

    /// Go's `errors.Join(runErr, measureErr)` for a failed erasure run whose
    /// measurement also failed: the run's text and error, then the
    /// measurement's, the texts separated by a line feed as Go writes a
    /// joined error. Its SQLSTATE is the first found in the run's error,
    /// then in the measurement's, as Go's `errors.As` searches a join. It
    /// makes a cause of two errors from nothing, so no cause holds more.
    pub(crate) fn joined(
        run_text: &str,
        run_error: impl Error + Send + Sync + 'static,
        measure_text: &str,
        measure_error: impl Error + Send + Sync + 'static,
    ) -> Self {
        let run = Self::new(format!("{run_text}\n{measure_text}"), run_error);
        let measure_error: Arc<dyn Error + Send + Sync> = Arc::new(measure_error);
        let sqlstate = run.sqlstate.or_else(|| first_sqlstate(&*measure_error));
        let mut errors = run.errors;
        errors.push(measure_error);
        Self {
            text: run.text,
            errors,
            sqlstate,
        }
    }

    /// The SQLSTATE of the first PostgreSQL error in the cause, such as
    /// `42P01`, or `None` when it holds no PostgreSQL error.
    #[must_use]
    pub fn sqlstate(&self) -> Option<&SqlState> {
        self.sqlstate.as_ref()
    }

    /// Every error value of the cause, in order: one, or the erasure run's
    /// and its measurement's.
    pub fn errors(&self) -> impl Iterator<Item = &(dyn Error + Send + Sync + 'static)> {
        self.errors.iter().map(|error| &**error)
    }
}

/// The code of the first PostgreSQL error in the chain that starts at
/// `error`, the error itself first.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the store makes causes, which later slices add; until then only its tests do"
    )
)]
fn first_sqlstate(error: &(dyn Error + 'static)) -> Option<SqlState> {
    let mut next = Some(error);
    while let Some(current) = next {
        let code = current
            .downcast_ref::<tokio_postgres::Error>()
            .and_then(tokio_postgres::Error::code)
            .or_else(|| current.downcast_ref::<DbError>().map(DbError::code));
        if let Some(code) = code {
            return Some(code.clone());
        }
        next = current.source();
    }
    None
}

impl fmt::Display for ReaderFailureCause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl Error for ReaderFailureCause {
    /// The first error value.
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.errors.first().map(|error| &**error as _)
    }
}
