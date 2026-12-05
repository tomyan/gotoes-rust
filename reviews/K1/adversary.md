Commit: 756a02ac85cb414495894ba810513bfbe61b61a1
Verdict: capped

Test adversary, round 2 of at most two, for slice K1 (`crates/gotoes-client`).

The work was done on `b5feaac7c7abf240f52641f2e62148367d82a5d8`. Three merges of origin/main, one rename, two later commits and one more merge followed:

- `3358f31` (`ea462d8`, slice M1): `git diff b5feaac 3358f31 -- crates/gotoes-client` is empty, and the only other change is a new `gotoes-memorystore` entry in `Cargo.lock`.
- `af9a761` (`7d85a78`, tidy-T6): `git diff 3358f31 af9a761 -- crates/gotoes-client` is also empty. This merge does change `gotoes-protocol`, which the client uses, so I re-checked the result. In a worktree of `af9a761`, the client's tests pass (74 of 74), and C1 and C2 below were applied again: both still pass all 74 tests.
- `199ef83` (`9dfc22e`): `git diff af9a761 199ef83 --stat` lists only `FACTORY.md`, `TIDY.md` and `scripts/check`. Nothing under `crates/`, `Cargo.toml` or `Cargo.lock` changed. The `scripts/check` change adds a clippy stage for `gotoes-postgres` without its default feature. The `TIDY.md` change is to an entry about `gotoes-postgres` and leaves item 10 of "2026-12-05, slice K1" as it was. No code or test the client runs changed, so I did not run the tests again.
- `2522af8` merges main `e162f16` (slice A8, the store traits in `gotoes`, which the client uses). `13d347d` then renames `Client::get_event_by_seq` to `Client::event_by_seq`. `git diff 199ef83 13d347d -- crates/gotoes-client` holds only that rename: in `public-surface.txt`, `src/client.rs`, `src/read.rs` and `tests/client/read.rs`, seven lines each way. Because `gotoes` changed, I re-checked in a worktree of `13d347d`: the client's tests pass (74 of 74), and C1 and C2 below, applied again, both still pass all 74 tests. C2's method is now `event_by_seq`.
- `aba12fe` adds code: `StoreError::existing_seq` on `Refusal` (the `sequence` of `event_already_exists` or `idempotency_conflict`, when 1 or above) and on `Error` (forwarded to the error held), with two new tests and an extended kinds table in `tests/client/errors.rs`. In a worktree of `aba12fe`, the client's tests pass (76 of 76), and C1 and C2, applied again, both still pass all 76 tests. The new code was attacked as well (section "existing_seq, added at aba12fe").
- `543ed34` changes no library code. `git diff aba12fe 543ed34 -- crates` holds a reworded doc example in `src/refusal.rs` and two added `existing_seq` assertions in the ported idempotency tests in `tests/client/append.rs`. The rest of the commit is a wording fix in `TIDY.md`. In a worktree of `543ed34`, the client's tests pass (76 of 76), and C1 and C2, applied again, both still pass all 76 tests.
- `756a02a` merges main `3718020` (slice E4 in `gotoes-postgres`, and a factory commit). `git diff 543ed34 756a02a` is empty for `crates/gotoes-client`, for the two crates it depends on (`crates/gotoes`, `crates/gotoes-protocol`), and for `Cargo.toml`, `Cargo.lock` and `.config`. The code changes are in `gotoes-postgres`, which the client does not use. The rest of the merge is in `FACTORY.md`, `MAPPING.md`, `TIDY.md` and `scripts/check`, and in review files. In `TIDY.md`, item 10 of "2026-12-05, slice K1" is as it was. Nothing the client's tests build or run changed, so I did not run the tests again.

The results below therefore apply to `756a02a`. This check is not a third round. C1 and C2 are recorded in `TIDY.md`, "2026-12-05, slice K1", item 10.

In the round-2 run, each attempt was applied alone to a worktree of `b5feaac` and run with `CARGO_BUILD_JOBS=4 timeout 300 cargo nextest run -p gotoes-client --no-fail-fast`; `b5feaac` unchanged passed all 74 of its tests. The later checks above used the same command.

Result of the round-2 run: every round-1 survivor was refused, and of that run's new attempts two passed, one of class (a) and one of class (b). Both still pass at `543ed34`, the last commit where I re-ran them. No attempt on the `existing_seq` code added at `aba12fe` passed.

## Round-1 survivors, re-run

All ten are now caught.

| Round-1 variant | Caught by |
|---|---|
| A1 `host().is_none()` (empty host accepted) | `settings::given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named` |
| A2 a timed-out batch is sent again | `batch::given_a_batch_whose_attempt_passes_its_deadline_then_it_is_not_sent_again` |
| A3 the attempt deadline covers the response head only | `retry::given_a_response_that_stops_inside_its_body_then_the_attempt_deadline_ends_it` |
| A4 the retry deadline counts from the first failure | `retry::given_a_first_attempt_longer_than_the_retry_deadline_then_no_other_attempt_is_made` |
| B1 health `> 400` | `health::given_a_400_with_an_error_body_then_it_is_a_refusal` |
| B2 scheme deny-list | `settings::given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named` |
| B3 empty query accepted | `settings::given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named` |
| B4 one trailing `/` stripped | `append::given_a_base_url_with_a_path_then_the_route_is_under_it` |
| B5 user information without a password | `settings::given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named` |
| B6 health state checked against status | `health::given_a_state_that_disagrees_with_the_status_then_the_health_is_returned_as_sent` |

## New attempts that passed

### C1, class (a): user information masked up to the first `@`, not the last

```diff
--- a/crates/gotoes-client/src/base_url.rs
+++ b/crates/gotoes-client/src/base_url.rs
@@ -74,7 +74,7 @@ fn without_user_information(url: &Uri) -> String {
-    match authority.rsplit_once('@') {
+    match authority.split_once('@') {
```

No test caught it. `http::Uri` accepts an unencoded `@` in the user information: `http://user:p@ss@quotes.internal/` parses with authority `user:p@ss@quotes.internal`. The test URLs hold one `@` each. With the variant, the error text is `base URL http://<user information>@ss@quotes.internal/: ...`, which shows the end of the password. Any application that logs the error writes that part of the secret. A password with a raw `@` in a configured URL is an input applications do send, and `split_once` for `rsplit_once` is an easy slip to make.
Test needed: add `http://user:p@ss@quotes.internal` to `REFUSED_URLS`, written as `http://<user information>@quotes.internal/`. The existing `!contains("secret")` check would also catch it if the password in that URL contained `secret` after an `@`, for example `http://user:top@secret@quotes.internal`.

### C2, class (b): an event of another sequence is refused only when it is higher than the one asked for

```diff
--- a/crates/gotoes-client/src/read.rs
+++ b/crates/gotoes-client/src/read.rs
@@ -30,7 +30,7 @@ impl Client {
-            if event.metadata.seq != seq {
+            if event.metadata.seq > seq {
```

No test caught it. `read::given_an_event_of_another_sequence_then_it_is_a_response_error` asks for 12345 and receives 12346 (higher). No test receives a lower sequence than the one asked for. With the variant, `event_by_seq` returns the wrong event as success. Only a faulty server or proxy sends such an answer, which is outside realistic use. The edit is still one an author could make without meaning to: the check is weaker than it should be, it does not single out an input, and it does not use the test's values.
Test needed: ask for sequence 12347 and answer with the event at 12346. Expect `Error::Response` with text ending `the event's sequence is 12346`.

## existing_seq, added at aba12fe

Each variant was applied alone to `aba12fe` and run against the 76 tests. All five were caught:

| Variant | Caught by |
|---|---|
| `Error` does not forward: its `existing_seq` removed, so the trait's default `None` applies | `errors::given_each_kind_then_the_error_is_a_refusal_with_the_body_and_the_kind_it_stands_for` |
| 0 or below read as a sequence: `Seq::try_from(sequence.max(1)).ok()` | `errors::given_a_stored_sequence_below_1_then_there_is_no_existing_sequence` |
| Only `EventAlreadyExists` matched | `errors::given_each_kind_...` (the `idempotency_conflict` row) |
| Only `IdempotencyConflict` matched | `errors::given_each_kind_...` (the `event_already_exists` row) |
| `EventNotFound { sequence }` also matched | `errors::given_each_kind_...` (the `event_not_found` row expects `None`) |

One variant was not run, because it gives the same results. `Error` forwarding only `Refused`, with `None` for every other arm, matches the code as written: the other errors use the trait's default, which is `None`.

No new survivor.

## New attempts that were caught

- Masking the user information with `url.host()` in place of the authority after `@`, which drops the port. Caught by `settings::given_a_url_a_client_cannot_use_then_the_rule_it_breaks_is_named` (`secret-token@quotes.internal:8080`).

## Passed, class (c) or no change in result

Carried from round 1, unchanged in this commit:
- `Failure::Build(_) => true`. I found no base URL that reaches `Failure::Build`, so the variant changes no result I could produce.
- `checked_add(...).unwrap_or(extra_time)` in place of `saturating_add`. It is equivalent in effect.
- Dropping `set_sensitive(true)`, and sending `Content-Type` on `GET`s. No public API can observe either.

## Entries for TIDY.md

- `reviews/K1/adversary.md`, C1, class (a): `without_user_information` written with `split_once('@')` passes the tests, and puts the part of a password after its first `@` into the error text. Test that would refuse it: `Client::new("http://user:p@ss@quotes.internal")` is refused with `UserInformation`, its text is `base URL http://<user information>@quotes.internal/: ...`, and the text does not contain `ss@`.
- `reviews/K1/adversary.md`, C2, class (b): `event_by_seq` checking `event.metadata.seq > seq` in place of `!=` passes the tests, and returns a lower-numbered event as success. Test that would refuse it: `event_by_seq(12347)` answered with the event at 12346 is `Error::Response`, with text ending `the event's sequence is 12346`.
