Commit: 4532e69c8b26e8501768c637ebcd20a6a9c1b10a
Verdict: pass

Rows review, slice T26 (founder decision 24). Base cf11546. The diff
(`git diff cf11546 4532e69`) changes one line of `MAPPING.md`, the
`gotoes::Instant` row (line 167), and only its note on the time origin. No
other row and no other file changes.

## What was checked

- Shape (item 4). Unchanged: `pub use web_time::Instant;`. A re-export of an
  external type at the crate root, beside `Clock` and `SystemClock`, does not
  stutter, and its traits and exhaustiveness belong to `web-time`, as the row
  says. No idiom finding.
- Items 2 and 3. The row adds no behaviour of its own. It describes what
  `web-time` and the JavaScript host do, and says plainly that deployed
  Workers are not checked, not assumed. No finding.
- Each statement, against `web-time` 1.1.0 (the version in `Cargo.lock`,
  `~/.cargo/registry/src/*/web-time-1.1.0`) and `TIDY.md` "2027-01-01, slice
  DO3", item 5 (line 1949):
  - "read from `performance.now()`, so it counts from the time origin the
    JavaScript host gives (`performance.timeOrigin`)": true.
    `src/time/instant.rs` `Instant::now` stores
    `time_stamp_to_duration(performance.now())` when `target_feature =
    "atomics"` is off. The repository does not turn on `atomics` anywhere
    (no match in `.cargo`, `scripts`, or the manifests). (With `atomics` on,
    `web-time` adds `timeOrigin` itself and the origin would be the epoch
    everywhere. That is not a configuration this repository builds, so it is
    not a finding; it is noted only in case the target ever gets threads.)
  - "In workerd under Miniflare ... `performance.timeOrigin` is 0 and
    `performance.now()` equals `Date.now()`, so an instant there counts from
    1970-01-01 00:00 UTC; whether deployed Workers give the same origin is
    not checked": matches TIDY item 5 word for word in substance, including
    the fact that nobody checked deployed Workers.
  - "`Instant - Duration` past it panics and `checked_sub` returns `None`":
    true. `Sub<Duration>` is `checked_sub(..).expect("overflow when
    subtracting duration from instant")`, and `checked_sub` is
    `Duration::checked_sub`, which gives `None` below zero.
  - "a clock set behind the system's, as `ManualClock::with_start_instant`
    allows, reaches it in a page when set back by more than the page's age,
    and in workerd under Miniflare only when set back by more than the time
    since 1970": follows from the two points above. It agrees with the
    `with_start_instant` row (line 1385) and with
    `crates/gotoes-testkit/src/clock.rs:94`.
  - The old claim ("the page's (the isolate's) time origin") is gone. That
    was the untrue part for workerd.

## Findings

None that change behaviour, public API or the truth of a statement.

One minor wording point, not a finding: "In a browser page that is the
page's start" is exact for a window. For a Web Worker the origin is the
worker's start. The row talks only about pages and workerd, so nothing in it
is false.
