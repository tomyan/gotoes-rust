//! The named checks, and the answer each gives: `200` with what it saw, or
//! `500` with the first thing that was not as expected. Each check is run
//! on an object of its own, which the runner names, unless its name says
//! it reads what an earlier check stored.

use std::future::Future;
use std::pin::Pin;

use gotoes_durableobject::{DurableObjectStore, OpenError};
use worker::{Request, Response, Result, State, Url};

pub(crate) mod alarm;
mod alarm_limit;
mod append;
mod clock;
mod columns;
mod faults;
mod limits;
mod live;
mod queries;
mod reopen;
mod seed;
mod support;

use support::Outcome;

/// What a check is given: the object's state and store, and the request's
/// URL.
pub(crate) struct Call<'a> {
    /// The object's state, for its storage.
    pub(crate) state: &'a State,
    /// The store the object's constructor opened.
    pub(crate) store: &'a DurableObjectStore,
    /// The request's URL, for its query.
    pub(crate) url: &'a Url,
}

/// A check's run.
type Check = for<'a> fn(&'a Call<'a>) -> Pin<Box<dyn Future<Output = Outcome> + 'a>>;

/// When, in a run of the workers stage, the runner calls a check: the
/// stages in the order the runner takes them.
#[derive(Debug, Clone, Copy)]
enum Stage {
    /// First: the alarm checks' objects are armed.
    Arm,
    /// Then each check once, on an object of its own.
    Check,
    /// Then the armed objects' records, read until their handlers have run.
    Record,
    /// Then what the reopen check stores, before workerd is stopped.
    Write,
    /// After workerd is started again on the same storage.
    Reopen,
}

impl Stage {
    /// The stage's name in the list the runner reads.
    fn name(self) -> &'static str {
        match self {
            Self::Arm => "arm",
            Self::Check => "check",
            Self::Record => "record",
            Self::Write => "write",
            Self::Reopen => "reopen",
        }
    }
}

/// One call of a check: at `stage`, on the object `object` of the class
/// bound as `binding`, with `query` after the path.
#[derive(Debug, Clone, Copy)]
struct Run {
    stage: Stage,
    binding: &'static str,
    object: &'static str,
    query: &'static str,
}

/// How the runner calls a check.
#[derive(Debug, Clone, Copy)]
enum Calls {
    /// Once at [`Stage::Check`], on an object of the class bound as the
    /// binding given, named after the check.
    Own(&'static str),
    /// The calls listed.
    Runs(&'static [Run]),
    /// Only while the runner waits for workerd to answer.
    Probe,
}

/// The objects the alarm checks arm, and the query each is armed with:
/// `keep` stores an event expiring later too.
const ARMED: [Run; 2] = [
    Run {
        stage: Stage::Arm,
        binding: "DELIVERY",
        object: "alarm-fire",
        query: "",
    },
    Run {
        stage: Stage::Arm,
        binding: "DELIVERY",
        object: "alarm-fire-keep",
        query: "?keep",
    },
];

/// The records of the objects in [`ARMED`].
const RECORDS: [Run; 2] = [
    Run {
        stage: Stage::Record,
        ..ARMED[0]
    },
    Run {
        stage: Stage::Record,
        query: "",
        ..ARMED[1]
    },
];

/// Every check, by name, with how the runner calls it. This table is the
/// one list of the checks: the runner reads it from the check `list`.
const CHECKS: [(&str, Calls, Check); 30] = [
    ("append", Calls::Own("DELIVERY"), |call| {
        Box::pin(append::append(call.store))
    }),
    ("duplicates", Calls::Own("DELIVERY"), |call| {
        Box::pin(append::duplicates(call.store))
    }),
    ("erase", Calls::Own("DELIVERY"), |call| {
        Box::pin(append::erase(call.store))
    }),
    ("snapshot", Calls::Own("DELIVERY"), |call| {
        Box::pin(append::snapshot(call.store))
    }),
    ("queries", Calls::Own("DELIVERY"), |call| {
        Box::pin(queries::starts(call.store))
    }),
    ("filters", Calls::Own("DELIVERY"), |call| {
        Box::pin(queries::filters(call.store))
    }),
    ("live", Calls::Own("DELIVERY"), |call| {
        Box::pin(live::live(call.store))
    }),
    (
        "reopen-write",
        Calls::Runs(&[Run {
            stage: Stage::Write,
            binding: "FORK",
            object: "reopen",
            query: "",
        }]),
        |call| Box::pin(reopen::write(call)),
    ),
    (
        "reopen-read",
        Calls::Runs(&[Run {
            stage: Stage::Reopen,
            binding: "FORK",
            object: "reopen",
            query: "?saved=122",
        }]),
        |call| Box::pin(reopen::read_back(call)),
    ),
    ("seed", Calls::Own("FORK"), |call| {
        Box::pin(seed::seeded(call))
    }),
    ("size", Calls::Own("DELIVERY"), |call| {
        Box::pin(limits::size(call))
    }),
    ("cap", Calls::Own("NEAR_CAP"), |call| {
        Box::pin(limits::cap(call.store))
    }),
    ("integers", Calls::Own("NEAR_CAP"), |call| {
        Box::pin(limits::integers(call))
    }),
    ("alarm-set", Calls::Own("DELIVERY"), |call| {
        Box::pin(alarm::set(call))
    }),
    ("alarm-own", Calls::Own("DELIVERY"), |call| {
        Box::pin(alarm::own(call))
    }),
    ("alarm-arm", Calls::Runs(&ARMED), |call| {
        Box::pin(alarm::arm(call))
    }),
    ("alarm-record", Calls::Runs(&RECORDS), |call| {
        Box::pin(alarm::record(call.state))
    }),
    ("columns", Calls::Own("DELIVERY"), |call| {
        Box::pin(columns::wrong_types(call))
    }),
    ("rollback", Calls::Own("DELIVERY"), |call| {
        Box::pin(faults::rollback(call))
    }),
    ("retry", Calls::Own("DELIVERY"), |call| {
        Box::pin(faults::retry(call))
    }),
    ("alarm-refused", Calls::Own("UNALARMED"), |call| {
        Box::pin(faults::alarm_refused(call))
    }),
    ("alarm-limits", Calls::Own("DELIVERY"), |call| {
        Box::pin(alarm_limit::limits(call))
    }),
    ("alarm-late", Calls::Own("DELIVERY"), |call| {
        Box::pin(alarm_limit::late(call))
    }),
    ("alarm-early", Calls::Own("DELIVERY"), |call| {
        Box::pin(alarm_limit::early(call))
    }),
    ("alarm-stepped", Calls::Own("DELIVERY"), |call| {
        Box::pin(alarm_limit::stepped(call))
    }),
    ("unusable", Calls::Own("DELIVERY"), |call| {
        Box::pin(faults::unusable(call))
    }),
    ("rows", Calls::Own("DELIVERY"), |call| {
        Box::pin(columns::not_written(call))
    }),
    ("clock", Calls::Own("DELIVERY"), |_| {
        Box::pin(clock::workers())
    }),
    ("system-clock", Calls::Own("DELIVERY"), |_| {
        Box::pin(async { clock::system() })
    }),
    ("nothing", Calls::Probe, |_| {
        Box::pin(async { Ok("the object answered".to_owned()) })
    }),
];

/// The name of the check that lists the others.
const LIST: &str = "list";

/// The calls the runner makes, one line each: the stage, the binding, the
/// object, the check and the query, separated by tabs, in the order of
/// [`CHECKS`] within each stage.
fn list() -> String {
    let mut lines = Vec::new();
    for (name, calls, _) in &CHECKS {
        let runs = match calls {
            Calls::Own(binding) => vec![Run {
                stage: Stage::Check,
                binding,
                object: name,
                query: "",
            }],
            Calls::Runs(runs) => runs.to_vec(),
            Calls::Probe => Vec::new(),
        };
        for run in runs {
            let stage = run.stage.name();
            let Run {
                binding,
                object,
                query,
                ..
            } = run;
            lines.push(format!("{stage}\t{binding}\t{object}\t{name}\t{query}\n"));
        }
    }
    lines.concat()
}

/// Runs the check the last segment of `request`'s path names, on `store`,
/// the object's store, and `state`, the object's state.
pub(crate) async fn answer(
    state: &State,
    store: &std::result::Result<DurableObjectStore, OpenError>,
    request: &Request,
) -> Result<Response> {
    let url = request.url()?;
    let name = url.path_segments().and_then(Iterator::last).unwrap_or("");
    if name == LIST {
        return Response::ok(list());
    }
    let outcome = match (store, CHECKS.iter().find(|(check, _, _)| *check == name)) {
        (Err(error), _) => Err(format!("the store did not open: {error:?}")),
        (Ok(_), None) => Err(format!("no check is named {name:?}")),
        (Ok(store), Some((_, _, check))) => {
            let call = Call {
                state,
                store,
                url: &url,
            };
            check(&call).await
        }
    };
    match outcome {
        Ok(seen) => Response::ok(seen),
        Err(failure) => Response::error(failure, 500),
    }
}
