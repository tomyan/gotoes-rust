Commit: c8209b9b018675182e7b019d99d86a72e44b4885
Verdict: pass

Fourth confirm pass of the cold review of slice B1. The earlier passes:

- `c868a96`: fail, findings 1 to 8.
- `16eb9b1`, the same tree as `226ac44`: fail, findings 9 and 10.
- `8cae22d`: pass, once the rows review of the `store_error_kind` row passed.

This pass reviews `c8209b9`. Since `8cae22d` there are two commits. `6ed2e47` holds the review reports only. `c8209b9` changes one test file, `crates/gotoes-server/src/routes/support_tests.rs`: `git diff 8cae22d c8209b9 -- . ':!reviews'` touches no other file. No library code, `MAPPING.md` row or `TIDY.md` item has changed.

## What I ran

All of it was run in my own worktree at `c8209b9`, since removed.

- `cargo nextest run -p gotoes-server`: 110 tests passed.
- `scripts/check fast`: exit 0, 1630 tests passed and 0 skipped.
- The mutant the commit message names. I replaced the body of `line_for` in `crates/gotoes-server/src/routes/query.rs` with `(Default::default(), false)` and ran `cargo nextest run -p gotoes-server --no-fail-fast`. The query tests now fail within about 0.1 s each, for example `given_an_empty_store_then_the_only_line_is_done` and `given_an_event_that_cannot_be_written_then_its_internal_line_is_the_last`. Before this commit the mutation gate's run hung on that mutant. I then restored the file.

I did not run `scripts/check full` again. The only change is to test code, and the stages `full` adds to `fast` (docs, doc tests, dependencies) cannot be affected by a `#[cfg(test)]` module. The last full run, on `226ac44`, which has the same library code, exited 0.

## The change

`read_body` reads the response frame by frame and panics after `MOST_FRAMES` (1000) frames. The comment gives the reason: a body that is always ready never yields to the runtime, so the deadline at `RESPONSE_DEADLINE` cannot end it. That reason is true; the experiment above shows it. Every response in these tests has a few frames: the query tests write at most a handful of lines, and each line is one frame. So the bound changes no passing test. It adds no option, flag or timing knob to library code. Frames that are not data (trailers) are skipped, which matches what the previous `collect().to_bytes()` returned.

## Earlier findings

1 to 10. **Resolved**, as the earlier passes recorded. No library code has changed since `8cae22d`.

## Observations, not counted against the verdict

These are unchanged from the earlier passes.

- `crates/gotoes-dev-server/src/main.rs:47` reports the address it was given if `local_addr` fails.
- `error_body.rs` and `query.rs` have `unwrap_or_default()` fallbacks that cannot be reached.
- `TIDY.md` item 15 lists the adversary's capped survivors as tests still owed.

## New findings

None.
