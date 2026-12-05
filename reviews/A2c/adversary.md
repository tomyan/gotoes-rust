Commit: 920e7c65fcf82794e15a0f1ecf9c504d3d3b60e8
Verdict: capped

# Adversary review, slice A2c (payload typing): confirm of round 2 on the merged head

Round 2 (of 2) was run on `fb3c261` and ended `capped` with two survivors,
R1 and R2. Its findings were confirmed on `231ec81`. This pass confirms them
again on `920e7c6`, which merges `origin/main` at `4dc0204` (slice I2,
decisions 31 and 32) into `231ec81`. It is not a new round of searching.

## What changed since 231ec81

`git diff 231ec81 920e7c6 -- . ':!reviews'` contains nothing under
`crates/gotoes`. The merge changed `gotoes-protocol`, `MAPPING.md`,
`PLAN.md` and `TIDY.md`, and its `Cargo.lock` change only adds `http` 1.6.0
for `gotoes-protocol`. No dependency of `gotoes` changes version. `TIDY.md`,
"2026-12-05, slice A2c", item 8 is unchanged.

At `920e7c6`, `timeout 300 cargo nextest run -p gotoes` runs 333 tests, all
passing. I re-applied the R1 and R2 variants:

- Both forms of R2 are refused.
- Both forms of R1 pass.

The result is the same as at `231ec81`.

### Earlier: what changed from fb3c261 to 231ec81

`git diff fb3c261 231ec81 -- crates/gotoes` contains one change: a test
added at the end of `crates/gotoes/src/prepare/tests.rs`. The merge of
`origin/main` at `458d056` (slice I5b) changed nothing in `crates/gotoes`.
At `231ec81`, all 49 variants from rounds 1 and 2 that still apply, plus one
new form of R2, were re-applied. Every one was refused except R1's two
forms.

## R2 (class (b)): refused

Two forms were tried:

- the round-2 variant: the ULID made before both aggregate checks;
- a new form: the ULID made between the aggregate-type check and the
  aggregate-id check.

`prepare/tests.rs`,
`given_no_aggregate_type_and_no_id_at_a_time_without_a_ulid_when_prepared_then_the_aggregate_type_is_refused`,
refuses both. It covers an empty aggregate type and an empty aggregate id at
a time before 1970.

## R1 (class (a)): still survives, as recorded

`prepare/id.rs`: `new_ulid` can pass `None` for the process-wide last ULID,
or not store it, and every test still passes:

```diff
-    let next = next_ulid(*last, millis, &mut fill_random)?;
+    let next = next_ulid(None, millis, &mut fill_random)?;
```

```diff
-    *last = Some(next);
+    let _ = &mut last;
```

Ids made in one millisecond then do not increase. `TIDY.md`, "2026-12-05,
slice A2c", item 8, records it with the reason its test is not added.

The reason is sound, and it corrects my round-2 report. In round 2 I wrote
that ids made by other threads cannot break the proposed test, because any
id made later in the same millisecond is greater. That is wrong. Under
`cargo test`, other tests in the same process make ids at other times
(`UNIX_EPOCH`, the year 9999, later milliseconds). Such an id replaces the
last id, and the next id at the test's time then starts from a new random
part. So `second > first` can fail through no fault of the code. The test
holds under `cargo nextest`, which runs each test in its own process, but
not under every runner.

A reliable test needs one of two things: a lock that every test making an id
shares, or the last id passed in by the caller. The second is a design
choice, and item 8 leaves it to slice E2b. Until then the survivor stands,
so the verdict stays `capped`.

## Class (c) survivors

None.

## Entries for TIDY.md

- `reviews/A2c/adversary.md`, R1, class (a): `new_ulid` can pass `None` for
  the process-wide last ULID, or not store it, and every test still passes.
  Ids of one millisecond then do not increase. The test that would refuse
  it: prepare three events without an id at one time and assert that their
  ids increase. It is reliable only when no other test in the process makes
  an id at another time in between: under `cargo nextest`, under a lock the
  tests share, or once the caller passes in the last id. Already recorded as
  `TIDY.md`, "2026-12-05, slice A2c", item 8.
- `reviews/A2c/adversary.md`, R2, class (b): the ULID could be made before
  the aggregate checks. Closed at `231ec81` by `prepare/tests.rs`,
  `given_no_aggregate_type_and_no_id_at_a_time_without_a_ulid_when_prepared_then_the_aggregate_type_is_refused`.
  Recorded as closed in `TIDY.md`, "2026-12-05, slice A2c", item 8.
