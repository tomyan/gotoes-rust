Commit: 3358f31e7060570e83380053f6850389550f3c55
Verdict: pass

Confirm pass of the cold review of slice K1, the `gotoes-client` crate. The first round reviewed `4099a5f` (verdict fail, four findings). This pass reviews `3358f31`: `a79809e` (the findings fixed), `b5feaac` (origin/main `53fe24a` merged in) and `3358f31` (origin/main `ea462d8`, slice M1, merged in). Reference: `PROTOCOL.md` at gotoes-meta `fa21491`; Go `d9c89c7` (`internal/eventclient`) for the client's behaviour only.

`git diff b5feaac 3358f31 -- crates/gotoes-client crates/gotoes crates/gotoes-protocol` is empty, and no row of the K1 section of `MAPPING.md` changes in that range. The last merge leaves the client as `b5feaac` had it.

Gate: `CARGO_BUILD_JOBS=4 scripts/check full` run on a clean export of `3358f31` (`git archive`): exit 0. 1332 tests passed; doc tests, docs and dependencies passed. I ran it on an export because the shared checkout was in the middle of another merge during this pass: it had staged changes and conflict markers in `Cargo.lock` and `TIDY.md`, and the gate run there failed at `structure` on those markers, which are not in either commit. That run says nothing about the commits. The test stage took 27.7 s of its 30 s limit. That is not a K1 finding, but it is close to the limit.

## Earlier findings

1. **`impl From<serde_json::Error> for EncodeError` was public outside its row.** Fixed. `crates/gotoes-client/src/encode_error.rs` has a `pub(crate) fn new(serde_json::Error)` and no public conversion. `public-surface.txt` lists `impl EncodeError {` only. `append.rs` maps both encoding failures through `EncodeError::new`. The row is unchanged and now matches.

2. **`BaseUrlError` wrote a URL's user information, a password among it.** Fixed. `base_url.rs`'s `without_user_information` writes the part before the last `@` of the authority as `<user information>`. It does so for every reason, so an `https://user:secret@host` refused for its scheme is redacted too, and so is the derived `Debug`, because the field holds the redacted text. The replacement acts on the first occurrence of the authority in the URL's text, which is the authority itself, after `scheme://`. The tests in `tests/client/settings.rs` cover `user:secret@` and a lone `secret-token@` with a port and a path. The row now states the behaviour: "the user information of a URL refused for it is written `<user information>`". The code redacts it whatever the reason, which is more than the row's wording requires and does not contradict it.

3. **`append_batch` took `BatchRequest` by value behind an `#[expect]` whose reason did not hold.** Fixed. The signature is `append_batch(&self, request: &BatchRequest)`. The `#[expect(clippy::needless_pass_by_value)]` is gone. The request is counted and encoded before the future is made, so the future does not borrow it. The `§5 batch append` row of `MAPPING.md` has the new signature and says why.

4. **`Client::new`'s `# Errors` left out the user-information rule.** Fixed. `client.rs:89-93` names all four rules, through `BaseUrlError::reason`.

## Changes since the first round

- `add_event` now prepares with `BatchContext::new("", OffsetDateTime::now_utc(), random_seq_ref_marker)` and `PreparedEvent::prepare(0, params, &mut batch)` (decision 46, merged from main). It is the same default owner, clock and marker source as before (`crates/gotoes/src/prepare/context.rs:54-61`), so the request sent is unchanged.
- The other test changes (retry, batch, health, support) add coverage. They do not change library code.

## New findings

None. No new public item outside the rows, no behaviour that differs from `PROTOCOL.md`, no unrecorded decision, no `#[expect]` added, and no statement in the changed documentation that the code does not do.
