# workers-rs for the Durable Object adapter (slice DO1, step 5)

Research only; no code. Question from the slice brief: does workers-rs (the `worker` crate) expose a Durable Object's `transactionSync` and `SqlStorage::exec` with bound parameters returning a cursor of rows, and does it provide its own `SendWrapper` (founder decision 107 lets the adapter use it or the `send_wrapper` crate)?

## Versions read

- `worker` 0.10.0, the latest release on crates.io (published 2026-12-25; 0.9.0 was 2026-11-11), with `worker-sys` 0.10.0 and `worker-macros` 0.10.0. All three crate archives record git commit `9ccf53969bf3a1724705e8a6f0a879a18440f9a9`. `worker/src/durable.rs`, `worker/src/sql.rs` and `worker-sys/src/types/durable_object/storage.rs` at the GitHub tag `v0.10.0` are byte for byte the published source. Links below are to the tag.
- Cloudflare's documentation was read from its source, `github.com/cloudflare/cloudflare-docs`, branch `production` (`developers.cloudflare.com` is not reachable from the session that did the research).
- Nothing was compiled or run: the findings are from reading source.

## Answers

| Question | Answer |
|---|---|
| `transactionSync` | Yes: `worker::Storage::transaction_sync` |
| `SqlStorage::exec` with bound parameters, returning a cursor | Yes: `worker::SqlStorage::exec`, returning `worker::SqlCursor` |
| Its own `SendWrapper` | Yes: `worker::send::SendWrapper`, with `SendFuture` and `#[worker::send]` |
| A `js-sys` / `wasm-bindgen` binding needed in the adapter | No. A sketch is below for the one case where the adapter may want its own (`SqlCursor::one`). |

### `transactionSync`

```rust
impl Storage {
    pub fn transaction_sync<F, T>(&self, closure: F) -> worker::Result<T>
    where
        F: FnOnce() -> worker::Result<T>;
}
```

[`worker/src/durable.rs` L709-L758](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/durable.rs#L709-L758). The closure need be neither `'static` nor `Send`: it is passed to JavaScript as a `&mut dyn FnMut` for the length of the synchronous call. When it returns `Ok(v)`, `v` is returned. When it returns `Err(e)`, the wrapper throws `e.to_string()` into JavaScript, so the runtime rolls the transaction back, and returns the original `worker::Error`. The doc comment says a nested call is a savepoint; that was not checked against workerd. The binding underneath, [`worker-sys/src/types/durable_object/storage.rs` L73-L77](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker-sys/src/types/durable_object/storage.rs#L73-L77), is declared with `catch`, so a JavaScript exception comes back as `Err`.

Cloudflare's semantics: `transactionSync(callback)` exists only on SQLite-backed Durable Objects; the callback must be synchronous; its result is returned; if it throws, the transaction is rolled back. This fits the store's append, whose statements must not be split by an `await` (spike SQ0 report, "Transactions").

### `SqlStorage::exec` and its cursor

`Storage::sql(&self) -> SqlStorage` ([durable.rs L704-L707](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/durable.rs#L704-L707)). In [`worker/src/sql.rs`](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs), all re-exported at the crate root:

```rust
pub enum SqlStorageValue { Null, Boolean(bool), Integer(i64), Float(f64), String(String), Blob(Vec<u8>) }

impl SqlStorage {
    pub fn exec(&self, query: &str, bindings: impl Into<Option<Vec<SqlStorageValue>>>) -> Result<SqlCursor>;
    pub fn exec_raw(&self, query: &str, bindings: impl Into<Option<Vec<JsValue>>>) -> Result<SqlCursor>;
    pub fn database_size(&self) -> usize;
}

impl SqlCursor {
    pub fn to_array<T: DeserializeOwned>(&self) -> Result<Vec<T>>;
    pub fn one<T: DeserializeOwned>(&self) -> Result<T>;
    pub fn next<T: DeserializeOwned>(&self) -> SqlCursorIterator<T>;   // Item = Result<T>
    pub fn raw(&self) -> SqlCursorRawIterator;                         // Item = Result<Vec<SqlStorageValue>>
    pub fn column_names(&self) -> Vec<String>;
    pub fn rows_read(&self) -> usize;
    pub fn rows_written(&self) -> usize;
}
```

Value type at [sql.rs L12-L31](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs#L12-L31), `exec` at [L197-L233](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs#L197-L233), the cursor at [L242-L415](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs#L242-L415). Bindings are `?` placeholders, spread through a `variadic`, `catch` import ([`worker-sys/src/types/durable_object/sql_storage.rs` L14-L25](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker-sys/src/types/durable_object/sql_storage.rs#L14-L25)), so a SQL error is returned as `Err`. Rows come back as a serde type keyed by column name (`to_array`, `one`, `next`, through `serde_wasm_bindgen`), or positionally as `Vec<SqlStorageValue>` (`raw`).

What the adapter must know:

1. **Integers pass through JavaScript numbers.** `SqlStorageValue::Integer(i)` is sent as `i as f64` ([sql.rs L106-L134](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs#L106-L134)): above 2^53 − 1 the value is silently rounded (a `console_debug!` line only). A number read back is `Integer` when `Number.isSafeInteger` holds, else `Float` ([L136-L173](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs#L136-L173)), so a `REAL` column holding 3.0 reads as `Integer(3)`. `SqlStorageValue::try_from_i64` refuses values outside ±(2^53 − 1). Cloudflare's documentation says to select a large integer as text (`CAST(column AS TEXT)`) to read it exactly. This is why the HANDOVER caps sequences at 2^53 − 1 in the adapter.
2. **`SqlCursor::one`, `next` and `to_array` do not catch.** Their `worker-sys` imports ([sql_storage.rs L37-L51](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker-sys/src/types/durable_object/sql_storage.rs#L37-L51)) have no `catch`. JavaScript's `one()` throws unless exactly one unconsumed row remains, and that exception passes out through the Rust frames instead of returning `Err`. The `raw()` iterator steps through `js_sys::Iterator::next`, which catches. The adapter should read rows with `raw()` (or its own binding, below), not `one()`.
3. **Bindings of booleans and blobs are not confirmed.** workerd's binding type is bytes, string or number (`kj::Maybe<kj::OneOf<kj::Array<const byte>, kj::String, double>>`, `src/workerd/api/sql.h` L35 on workerd `main`, not pinned to a release). Whether it accepts `SqlStorageValue::Boolean` (sent as a JavaScript boolean) or a `Uint8Array` for `Blob` was not confirmed. The adapter should bind integers and text only, or test these under Miniflare first.
4. **Consume a cursor before the next `await`.** Cloudflare's documentation: there is no snapshot isolation across an `await`. `exec` cannot run `BEGIN` or `SAVEPOINT`; transactions go through `transactionSync`.
5. **The clocks stand still during synchronous code.** Deployed, `Date.now()` and `performance.now()` advance only across I/O ("does not advance during code execution"); under `wrangler dev` they advance regardless. Inside one `transactionSync` callback every read of the clock is the same time in production. This affects a Workers `Clock` (`gotoes::Instant` reads `performance.now()` on wasm32, slice DO1), not correctness of the append.

### `SendWrapper`

[`worker/src/send.rs`](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/send.rs), module `worker::send`:

- `pub struct SendWrapper<T>(pub T)`, `Send + Sync` for any `T` by `unsafe impl`, with `Deref`, `DerefMut`, and `Clone`, `Debug`, `Display`, `Default` when `T` has them ([L74-L130](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/send.rs#L74-L130)). Unlike the `send_wrapper` crate it does not check the thread on access; its module documentation rests on Workers being single-threaded.
- `SendFuture<F>` and the trait `IntoSendFuture::into_send()` do the same for futures ([L14-L72](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/send.rs#L14-L72)); the attribute macro `#[worker::send]` makes an async function's future `Send`.
- `SqlStorage` and `SqlCursor` are already `Send + Sync` by their own `unsafe impl` ([sql.rs L184-L185](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/sql.rs#L184-L185)); `State` and `Storage` are not.

Since the adapter depends on `worker` anyway, `worker::send` avoids a second dependency; the `send_wrapper` crate's thread check panics where `worker`'s wrapper would not, which on single-threaded wasm never happens. Decision 107 says only one of the two is added; the adapter slice chooses.

## A binding, if the adapter wants its own

Not needed for either question. If the adapter wants a cursor whose `one()` and `toArray()` return `Err` rather than throw, the raw objects are reachable: `State::as_raw()` ([durable.rs L284-L289](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/durable.rs#L284-L289)), `Storage::as_raw() -> &worker_sys::types::DurableObjectStorage` ([L765-L769](https://github.com/cloudflare/workers-rs/blob/v0.10.0/worker/src/durable.rs#L765-L769)), and `SqlStorage: AsRef<JsValue>`. A sketch:

```rust
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(extends = js_sys::Object)]
    type Cursor;

    #[wasm_bindgen(method, catch)]
    fn one(this: &Cursor) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch, js_name = toArray)]
    fn to_array(this: &Cursor) -> Result<js_sys::Array, JsValue>;
}

// let cursor: &Cursor = sql_cursor_js_value.unchecked_ref();
```

## Not confirmed

- workerd's handling of boolean and `Uint8Array` bindings (point 3).
- Nested `transaction_sync` as a savepoint (the workers-rs doc comment only).
- What a Rust panic inside the `transaction_sync` closure does to the transaction (depends on the panic strategy; not tested).
