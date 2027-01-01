//! The test Worker of the workers stage: three Durable Object classes on
//! `SQLite` storage, each opening a
//! [`DurableObjectStore`](gotoes_durableobject::DurableObjectStore) in its
//! constructor and keeping it, as `skills/gotoes/SKILL.md` ("Cloudflare
//! Durable Objects") tells an application to. Their fetch handlers run the
//! named checks of the module `checks` against that store, and answer each
//! with `200` and what it saw, or `500` and the failure.
//!
//! A request's path is `/<binding>/<object>/<check>`: the Worker's fetch
//! handler sends it to the object named `<object>` of the class bound as
//! `<binding>` (`wrangler.toml`). `scripts/workers-check.mjs` builds this
//! Worker with worker-build, runs it under `wrangler dev` in local mode
//! (workerd, through Miniflare), and calls each check.

use gotoes_durableobject::SEQ_LIMIT;
use worker::{Context, Env, Request, Response, Result, event};

mod checks;
mod objects;

/// The seed of every `Fork` object: a fork of a delivery's quotes taken at
/// sequence 120, the skill's example.
pub(crate) const FORK_SEED: i64 = 120;

/// The seed of every `NearCap` object: three sequences below
/// [`SEQ_LIMIT`].
pub(crate) const NEAR_CAP_SEED: i64 = SEQ_LIMIT - 3;

/// Sends a request to the object its path names.
#[event(fetch)]
async fn fetch(request: Request, env: Env, _context: Context) -> Result<Response> {
    let url = request.url()?;
    let segments: Vec<&str> = url
        .path_segments()
        .map(Iterator::collect)
        .unwrap_or_default();
    let [binding, object, _check] = segments.as_slice() else {
        return Response::error("the path is /<binding>/<object>/<check>", 404);
    };
    let stub = env
        .durable_object(binding)?
        .id_from_name(object)?
        .get_stub()?;
    stub.fetch_with_request(request).await
}
