Commit: e86eae17c4efa19553eabb7a827ebec39b303eeb
Verdict: fail

Rows review of slice T25 (founder decision 24): the section "A future polled
once (slice T25)", `MAPPING.md` lines 1457-1465, against base `3563ea94`. Go
has no counterpart, so items 1 and 2 reduce to whether the rows state what the
item does truly; item 3 to whether the row is complete; item 4 to idiom.
Read-only: nothing was built or run.

## Findings

1. `MAPPING.md:1460` and `:1464` contradict each other about
   `gotoes-durableobject/src/stream/tests.rs`. Line 1460 declines
   `quote_event(seq)` because its copy is in
   "`gotoes-durableobject/src/stream/tests.rs`, which this slice may not
   change". Line 1464 lists that file's `fn now`
   (`crates/gotoes-durableobject/src/stream/tests.rs:49-58`) among the copies
   `ready_now` replaces. One of the two statements is false: either the slice
   changes the file, and the reason given for leaving out `quote_event` does
   not hold for that copy, or it does not, and the row replaces three copies,
   not four, and must say so.

2. `MAPPING.md:1464`, "panics at the caller's line", is not true for most
   callers under the plan the same row states. The row keeps the memory
   store's and the SQLite store's `Now` trait (about sixty calls of `now()`;
   63 `.now()` calls counted in the two crates' sources) "with its body
   replaced by a call of this function". `#[track_caller]` on `ready_now`
   reports the location of its own caller, which would then be the body of
   `Now::now` in `crates/gotoes-memorystore/src/fixture_tests.rs` and
   `crates/gotoes-sqlite/src/fixture_tests.rs`, not the test's line, unless
   `Now::now` also carries `#[track_caller]`. The row does not say it does.
   Either state that the kept `now` is `#[track_caller]` too, or narrow the
   claim.

3. `MAPPING.md:1464` argues against the shape it then keeps. It rejects an
   extension trait implemented for every `Future` because "such a trait would
   put its method on every future in a test that imports it", and in the same
   row keeps two such traits (`pub(crate) trait Now: Future + Sized` with
   `impl<F: Future> Now for F {}`, `crates/gotoes-memorystore/src/fixture_tests.rs:190-203`,
   `crates/gotoes-sqlite/src/fixture_tests.rs:228-241`), which put `now()` on
   every future in the sixty-odd test files that import them. Finding 185
   (`reviews/factoring/2027-01-01-d8a0376.md`) proposed that "the four copies
   of each then go". If the reason against the trait holds, the two traits are
   the copies it is against and go too (the calls become `ready_now(...)`); if
   keeping them is preferred for the size of the edit, the row should say
   that is the reason and not give a reason that condemns them. As written the
   row does not finish the factoring it claims to finish.

4. `MAPPING.md:1464`, "Takes the future by value, as `.await` does": `.await`
   takes any `IntoFuture`, not only a `Future`. Rust idiom for a function that
   consumes an awaitable is `F: IntoFuture` (as `tokio::time::timeout` takes
   it), returning `F::Output`, with `into_future()` called before the poll.
   Either take `impl IntoFuture` / `F: IntoFuture`, or drop the comparison
   with `.await`. Low; it changes the public signature, so it is reported.

5. `MAPPING.md:1464` does not state whether the function is `#[must_use]`.
   Every other row of the kit that returns a value either states it
   (`NextWithin`, line 1419) or the code carries it (`seq`,
   `crates/gotoes-testkit/src/helpers.rs:18`), and the workspace enables
   `clippy::pedantic` (`Cargo.toml:44`), whose `must_use_candidate` applies to
   a public function like this one. The output is generic and is often `()`
   or an already `#[must_use]` `Result`, so the choice is not obvious; the row
   should state it, with the reason, so that the built item can be checked
   against it.

## Checked and found sound

- No Go counterpart, and the item settles no store behaviour: it polls once
  and panics on `Pending`, as all four copies do
  (`crates/gotoes-memorystore/src/fixture_tests.rs:190-203`,
  `crates/gotoes-sqlite/src/fixture_tests.rs:228-241`,
  `crates/gotoes-localstore/src/stream/tests.rs:23-32`,
  `crates/gotoes-durableobject/src/stream/tests.rs:49-58`). The copies' panic
  messages differ; no `should_panic(expected = ...)` in the four crates reads
  them, so one message changes no test.
- A free function beside `seq`, panicking as the TK1 shape (line 1375) says,
  not `async`, taking the future by value: idiomatic for a test helper.
- `std::task::Waker::noop` is stable since Rust 1.85; the toolchain is 1.97.0
  (`rust-toolchain.toml`). All four crates already take `gotoes-testkit` as a
  development dependency, so "new dependencies: none" (line 1465) is true.
