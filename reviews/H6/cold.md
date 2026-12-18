Commit: 7954ec1a1a93b851620244ca4651072a8cf5d186
Verdict: fail

Cold review of slice H6, round 1. Base 6807575; Go reference d9c89c7.

What was checked and holds:

- `scripts/check full`, run in a scratch worktree with its own target directory and CARGO_BUILD_JOBS=4, exited 0. The deep gate's log shows the commit rules passed.
- Every table cell of `docs/measurements/2026-12-18-latency.md`, lines 59-149, is the same as `bench/summarise` writes for the two `.jsonl` files. A `diff` of the table rows gives no difference.
- `bench/summarise` on the two files joined names no figure in the "slower" column, which supports line 160.
- `2026-12-18-latency-noise.py` on each file prints exactly the noise figures of line 51: 16%, 8/24%, 274%, 12%, 7/24%, 53%, 27%, 9/41%, 15%, 9/21%, 21/28 twice, 18/28, 26/28, and 26.13.
- Every value in shortfalls 1, 2 and 4 is in round order and matches the raw lines. So do the "Since H3" figures and the "How those changes show" ratios. Those ratios are 0.40/0.38, 0.31/0.35, 0.73/0.71, 0.74/0.65, 1.04/0.76 and 1.00/0.79, recomputed from `2026-12-10-latency.jsonl` and `2026-12-18-latency.jsonl`.
- These figures also match their sources: the PostgreSQL append-100 maxima (Go 230.5-296.4, Rust 239.0-349.3 embedded and 249.9-411.8 through HTTP), the medians of 2.7-3.7 ms, the p99s of 6.6-8.4 ms, T19's 230.5-382.7 ms and the "none above 104 ms".
- The logged run's figures hold. They are 318.4 and 242.5 ms; the statements start 5.6 and 2.5 ms after the end of the first vacuum and end 150 and 113 ms after the analysis; the harness maxima are 321.1 and 246.5 ms. No lock-wait line, and the checkpoint comes later.
- No failed case, and 12 long-poll cases in each run. H3's medians of 28.9 and 24.3 µs for the batch of 10 hold.
- The machine and version facts hold: 4 CPUs, Xeon 2.30GHz, kernel, Rust 1.97.0, Tokio 1.54.1, Go 1.24.7, PostgreSQL 16.15.
- Code paths, checked with `git diff 1bcc30e 0ab46dd`:
  - No non-test line changed in either store's append, in `routes/append.rs` or in the client's append.
  - Between 3271100 and 0ab46dd, `crates/gotoes-bench` changed only in comments (`append.rs`, `options.rs`) and in test files, and `bench/go/main.go` only in a comment.
  - `routes/stream/frames.rs` polls `ShutdownSignal`.
- `bench/start-postgres` adds only `-c autovacuum_naptime=1s` to the start command. Port, user, socket, `fsync=off`, trust and `--no-sync` are unchanged. Its claim that this is the one setting differing from `scripts/test-postgres` is true: that script also uses port 5432 and the postgres user.

Findings:

1. `docs/measurements/2026-12-18-latency.md:166`: the heading's figures contradict the text under it. The heading says the append "takes 250 to 320 ms". The same paragraph gives 230 to 412 ms over both runs, and the logged run's two statements were 242.5 and 318.4 ms. Neither range is 250 to 320, so the number traces to no file. Change it to "230 to 412 ms", the figure `TIDY.md` item 2 uses.

2. `docs/measurements/2026-12-18-latency.md:166` and `TIDY.md` "2026-12-18, slice H6" item 2 (line 1579): these claim more than the evidence shows.
   - The heading says the slow append overlaps the first vacuum and analysis "in both harnesses". The paragraph ends "It is the store's behaviour, Go's and the port's alike". TIDY's item title says the same.
   - The overlap was seen only in one logged Rust run (`2026-12-18-latency-postgres-log.txt` is "one Rust harness run").
   - For Go, the files show only maxima of 230.5-296.4 ms. Nothing shows when Go's slow append ran, or that it was one append a case.
   - Say what was observed: the overlap was seen in the Rust run; Go's maxima are in the same range, but Go's run was not logged.

3. `docs/measurements/2026-12-18-latency.md:32`: the count is wrong. The text says "The live paths did, through four slices", then names five: B6, "B7 and B8", Q1 and H4. `git log 1bcc30e..0ab46dd` has `slice(B6)`, `slice(B7)`, `slice(B8)`, `slice(Q1)` and `slice(H4)` commits. Change it to "five slices".

4. `docs/measurements/2026-12-18-latency.md:155` and `TIDY.md` line 1578: "At 100 events the medians are equal" is untrue for the confirmation run. The report's own figures there are 239.1 against 255.9 µs, Rust 6.6% lower; the run medians are Rust 239.1/236.9/256.9 and Go 255.9/243.7/262.1. The first run's 255.1 against 257.8 is close but still not equal. The ranges overlap in both runs, so the true statement is "within the noise at 100 events (255.1 against 257.8 µs; 239.1 against 255.9 µs)". TIDY's "the medians are equal" needs the same change.

5. `docs/measurements/2026-12-18-latency.md:157`: shortfall 3 lists its values in a different order from the others. The section heading (line 153) promises "the rounds' values from the raw lines". Shortfalls 1, 2 and 4 give them in round order. Shortfall 3 gives them sorted:
   - "Go 344.6, 347.8, 370.7 µs; Rust 411.4, 419.0, 534.3 µs";
   - the rounds in `2026-12-18-latency.jsonl` are Go 347.8, 370.7, 344.6 and Rust 419.0, 411.4, 534.3.

   A reader comparing round with round across shortfalls is misled. Give them in round order, or say they are sorted.

6. `docs/measurements/2026-12-18-latency.md:162`: the sentence can be read as a claim the second run does not support. It says ten-stream HTTP live delivery is faster in Rust "on PostgreSQL in both runs, beyond the noise at the median and p90 ..., and on the memory store at the median". Read with "in both runs", that is not true of the memory store's `live-10-last`. Rust is faster beyond the noise there at the median in the first run only; the confirmation run's column is "-", with Go 33.6 (33.3 to 59.1) against Rust 31.4 (24.7 to 37.6). Only `live-10` is faster at the median in both runs. Say "and on the memory store at the median for `live-10` in both runs, `live-10-last` in the first".

7. `docs/measurements/2026-12-18-latency-postgres-log.txt:9`: "Main 8732b4b" misnames the commit. 8732b4b is slice H6's `tidy:` commit on top of main 0ab46dd, not main; the report (line 7) names it correctly. Write "main 0ab46dd with 8732b4b".

8. `docs/measurements/2026-12-18-latency.md:166`: the identifications cannot be checked from the kept file. The text says each slow statement is "one append of 100 events on each append-100 table (... on `_2`, ... on `_7`)". The header of `2026-12-18-latency-postgres-log.txt` says the statement text and the detail lines are left out, and the kept `DETAIL` lines are cut at 160 characters. So nothing in the file shows that `execute s20`/`s55` is the batch append, or which table it ran on; it follows only from the timing within each case. Say it is inferred from the timing, or keep enough of the statement to show the table.

9. Commit 8732b4b, `tidy: bench/start-postgres starts the measuring cluster with autovacuum_naptime at 1s`: the kind does not describe the change.
   - `scripts/commit-check` passes it, since `tidy:` must change no test file and `bench/` is not a gate file.
   - But the script's own header defines `tidy:` as "formatting, renames, comments". This commit changes how the measuring cluster runs, a change of method, which the report (line 25) calls "One change".
   - `factory:` ("the gate, CI, review agents, tooling") fits a bench script better.
   - The choice is disclosed in `TIDY.md` item 3(a) as left open by the brief, so this is for the lead. It does not by itself decide the verdict.

Not findings: British spelling holds; the only `ANALYZE` is PostgreSQL's command name. No harness code changed, and no public item changed.
