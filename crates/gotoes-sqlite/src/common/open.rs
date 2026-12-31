//! The open's work on a database: its tables, schema version and counter
//! made or checked, in one transaction, so that a refusal changes nothing.

use gotoes::Seq;

use super::database::Database;
use super::sql::{self, SCHEMA_VERSION};
use crate::{Error, OpenError};

/// Creates the tables, the schema version and the counter where they are
/// missing, or checks the version and the counter's seed against `seed`,
/// in one transaction: a refusal changes nothing.
pub(crate) fn prepare<D: Database>(database: &mut D, seed: Option<Seq>) -> Result<(), OpenError> {
    let mut refusal = None;
    let prepared = database.transaction(|database| {
        refusal = check(database, seed)?.err();
        match refusal {
            // A refusal returns an error so that the transaction rolls back.
            Some(_) => Err(sql::storage("refused")),
            None => Ok(()),
        }
    });
    match (refusal, prepared) {
        (Some(refusal), _) => Err(refusal),
        (None, prepared) => prepared.map_err(failed),
    }
}

/// The tables made where missing, the version made or checked, the tables'
/// columns checked and their indexes made, then the counter made or
/// checked: `Ok(Err(refusal))` when the database is refused. The version
/// comes before the columns, so that a database of a later version is
/// refused for its version, whatever its tables hold.
fn check<D: Database>(database: &D, seed: Option<Seq>) -> Result<Result<(), OpenError>, Error> {
    sql::create_tables(database)?;
    match sql::version(database)? {
        Some(version) if version > SCHEMA_VERSION => {
            return Ok(Err(OpenError::Storage {
                detail: format!(
                    "the database's schema is version {version}; this store reads version {SCHEMA_VERSION}"
                ),
            }));
        }
        Some(version) if version < 1 => {
            return Ok(Err(OpenError::Storage {
                detail: format!("the database's schema version is {version}, below 1"),
            }));
        }
        Some(_) => {}
        None => sql::insert_version(database)?,
    }
    sql::check_tables(database)?;
    match sql::counter(database)? {
        Some(counter) => Ok(check_seed(seed, counter.seed)),
        None if sql::holds_events(database)? => Ok(Err(OpenError::Storage {
            detail: "the database holds events and no sequence counter".to_owned(),
        })),
        None => sql::insert_counter(database, seed).map(Ok),
    }
}

/// [`OpenError::SeedMismatch`] when `seed` is asked for and the database
/// was created with `stored`, another seed or none.
fn check_seed(seed: Option<Seq>, stored: Option<i64>) -> Result<(), OpenError> {
    let Some(seed) = seed else {
        return Ok(());
    };
    let stored = stored.and_then(|stored| Seq::try_from(stored).ok());
    if stored == Some(seed) {
        Ok(())
    } else {
        Err(OpenError::SeedMismatch { seed, stored })
    }
}

/// A statement's failure while opening: the store's errors there are all
/// [`Error::Storage`].
pub(crate) fn failed(error: Error) -> OpenError {
    let detail = match error {
        Error::Storage { detail } => detail,
        other => other.to_string(),
    };
    OpenError::Storage { detail }
}
