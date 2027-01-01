//! The four Durable Object classes of `wrangler.toml`. The module is
//! private: workerd reaches the classes through the exports
//! `#[durable_object]` makes, not through Rust paths. Each class but
//! `Unalarmed` has the `alarm()` handler the skill gives every object
//! (`skills/gotoes/SKILL.md`), which runs `run_alarm`; without one, the
//! export `#[durable_object]` makes would call workers-rs's default, which
//! panics (factoring finding 198).

use gotoes::Seq;
use gotoes_durableobject::{DurableObjectStore, OpenError, OpenOptions};
use worker::{DurableObject, Env, Request, Response, Result, State, durable_object};

use crate::checks;
use crate::{FORK_SEED, NEAR_CAP_SEED};

/// One delivery's quotes: one object, one store, opened with the default
/// options.
#[durable_object]
pub struct Delivery {
    state: State,
    store: std::result::Result<DurableObjectStore, OpenError>,
}

impl DurableObject for Delivery {
    fn new(state: State, _env: Env) -> Self {
        let store = DurableObjectStore::open(state.storage());
        Self { state, store }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        checks::answer(&self.state, &self.store, &request).await
    }

    async fn alarm(&self) -> Result<Response> {
        checks::alarm::fired(&self.state, &self.store).await
    }
}

/// A fork of a delivery taken at [`FORK_SEED`]: its store is seeded after
/// it, as the skill's "Forks" says.
#[durable_object]
pub struct Fork {
    state: State,
    store: std::result::Result<DurableObjectStore, OpenError>,
}

impl DurableObject for Fork {
    fn new(state: State, _env: Env) -> Self {
        let store = seeded(&state, FORK_SEED);
        Self { state, store }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        checks::answer(&self.state, &self.store, &request).await
    }

    async fn alarm(&self) -> Result<Response> {
        checks::alarm::fired(&self.state, &self.store).await
    }
}

/// A store seeded three sequences below `SEQ_LIMIT`.
#[durable_object]
pub struct NearCap {
    state: State,
    store: std::result::Result<DurableObjectStore, OpenError>,
}

impl DurableObject for NearCap {
    fn new(state: State, _env: Env) -> Self {
        let store = seeded(&state, NEAR_CAP_SEED);
        Self { state, store }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        checks::answer(&self.state, &self.store, &request).await
    }

    async fn alarm(&self) -> Result<Response> {
        checks::alarm::fired(&self.state, &self.store).await
    }
}

/// A delivery whose class has no `alarm()` handler (`#[durable_object(fetch)]`
/// binds only the fetch handler), so that workerd refuses every `setAlarm`
/// on its storage: the only way found to make the storage refuse the
/// store's alarm once the store keeps every alarm time within workerd's
/// limits (founder decision 116).
#[durable_object(fetch)]
pub struct Unalarmed {
    state: State,
    store: std::result::Result<DurableObjectStore, OpenError>,
}

impl DurableObject for Unalarmed {
    fn new(state: State, _env: Env) -> Self {
        let store = DurableObjectStore::open(state.storage());
        Self { state, store }
    }

    async fn fetch(&self, request: Request) -> Result<Response> {
        checks::answer(&self.state, &self.store, &request).await
    }
}

/// The store of `state`'s storage, seeded after `seed`.
fn seeded(state: &State, seed: i64) -> std::result::Result<DurableObjectStore, OpenError> {
    let seed = Seq::try_from(seed).map_err(|error| OpenError::Storage {
        detail: format!("the seed {seed} is not a sequence: {error}"),
    })?;
    OpenOptions::new().seeded_after(seed).open(state.storage())
}
