Commit: 02b0210521f70bd7cec747b0071194f948764a98
Verdict: pass

Rows review of slice T25 (founder decision 24), third pass, at `02b02105`:
the section "A future polled once (slice T25)", `MAPPING.md` lines 1458-1465.
`git diff a1496bda 02b02105 -- MAPPING.md` is empty, so the rows are those of
the second pass (at `a1496bda`, whose findings are kept below); this pass
checks the second pass's one finding against the new `TIDY.md` section. The
code changes in `02b02105` are outside a rows review and were not reviewed
here.
Read-only for the repository: nothing in it was built or run. Two questions of
fact about rustc and clippy were settled by compiling a probe file of a few
lines with the workspace's toolchain (1.97.0) in a scratch directory, since
deleted; they are noted where used.

## First-round findings

1. Answered. Line 1460 now says slice T25 replaces three of the four copies
   (the two `Now` traits and `gotoes-localstore`'s `fn now`) and leaves
   `fn now` in `gotoes-durableobject/src/stream/tests.rs` to a later slice,
   the same file it gives as out of reach for `quote_event(seq)`. The two
   statements agree. Line 1465 now says "all three crates that call it",
   which matches. (The record of what is left over is finding 1 below.)

2. Answered. The traits go and each `.now()` call becomes a call of
   `ready_now` (line 1460), so `#[track_caller]` on `ready_now` reports the
   test's own line. The claim at line 1464, "the location being the line that
   called `ready_now`", is now true of every caller.

3. Answered. Both `Now` traits go (line 1460; line 1464 "which is why the
   fixtures' `Now` traits go with it"). The reason given against an extension
   trait no longer condemns a shape the row keeps. No crate outside
   `gotoes-memorystore` and `gotoes-sqlite` imports either trait
   (`gotoes-durableobject` takes `gotoes-sqlite/src/common/mod.rs` by
   `#[path]`, `crates/gotoes-durableobject/src/lib.rs:77`, which does not use
   `fixture_tests::Now`), so removing them reaches no crate T25 may not change.

4. Answered. The signature is `ready_now<F: IntoFuture>(future: F) ->
   F::Output`, and the notes say it turns `future` into its future before the
   poll. `tokio::time::timeout` does take `F: IntoFuture`, so the comparison
   is true. `IntoFuture` is in the 2024 prelude (`Cargo.toml:6`).

5. Answered. The row states "not `#[must_use]`" with its reason. Checked: the
   reason holds. A `#[must_use]` function whose output is `()` at a call site
   is reported by `unused_must_use` at that call (probe: `ready_now(async {})`
   under `#[must_use]` was an error with `deny(unused_must_use)`, as
   `Cargo.toml:41` sets it), and `Result` is `#[must_use]` of itself. Also
   checked: without the attribute, `clippy::must_use_candidate` does not fire
   on this signature (probe under `-W clippy::pedantic`: only
   `missing_panics_doc`, which the built item's `# Panics` section answers, as
   `seq` has at `crates/gotoes-testkit/src/helpers.rs:9-11`), so no `#[expect]`
   is needed.

## Second-pass finding (answered at `02b02105`)

1. `MAPPING.md:1460`, "It is left to the tidy slice after DO3 (`TIDY.md`)",
   and "the tidy slice after DO3 replaces it", point to a record that does not
   exist at `a1496bda`. `TIDY.md`'s entry for finding 185 (entry 12 of
   "2027-01-01, factoring review d8a0376", `TIDY.md:1999`) says only
   "`gotoes_testkit::ready_now`, and if wanted `quote_event(seq)`"; it does
   not record that the Durable Object copy of `fn now` and `quote_event(seq)`
   are deferred, nor to which slice. No "tidy slice after DO3" is named in
   `PLAN.md` (DO3 appears only at `PLAN.md:334`, decision 114) or elsewhere.
   As written, the row cites `TIDY.md` for a statement `TIDY.md` does not
   make, and the two leftovers have no entry that would bring them back. Fix:
   record both leftovers in `TIDY.md` entry 12 (or a new entry), naming when
   they are done, or reword the row to say that slice T25's commit adds that
   record. Low; it is a statement that is not true at the reviewed commit.

   Answered at `02b02105`: `TIDY.md` now ends with "2027-01-01, slice T25"
   (`TIDY.md:2008-2012`), which records both leftovers for "the tidy slice
   after DO3 lands": item 1, `fn now` in
   `gotoes-durableobject/src/stream/tests.rs` (present at `:49`) becoming
   `gotoes_testkit::ready_now`; item 2, `quote_event(seq)`, naming the two
   copies with the same body (`fn quote` at
   `gotoes-sqlite/src/common/append/tests.rs:15` and
   `gotoes-durableobject/src/stream/tests.rs:20`, both present). The row's
   citation of `TIDY.md` is now true. "The tidy slice after DO3" is still not
   a slice named in `PLAN.md`, but `TIDY.md` is where tidy work is recorded
   and the section now says what it takes, so this is not a finding.

No finding remains.

## Checked afresh and found sound

- Idiom (item 4): a free `#[track_caller]` function beside `seq`, not an
  extension trait; the name says what it does and does not stutter the crate;
  takes its argument by value, which a poll that consumes the future needs;
  returns the output itself, not a `bool` or an `Option`, and fails the test
  by panicking, as the TK1 shape (the Area T rows) says kit items do; not
  `async`. No type is added, so decision 19 does not apply.
- Items 2 and 3: no Go counterpart; the function settles no store behaviour.
  It polls once with `std::task::Waker::noop` and panics on `Pending`, as the
  copies do. The panic message changes; no `should_panic(expected = ...)` in
  the three crates reads the old ones (first round).
- Line 1465: "new dependencies: none" holds; `Waker::noop` is stable since
  1.85 and the toolchain is 1.97.0 (`rust-toolchain.toml`).
