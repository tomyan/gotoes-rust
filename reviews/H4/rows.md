Commit: fc3c06a8f84f0b113f2f0a20d83f5ef7cc691c86
Verdict: pass

Second confirm review (founder decision 24) of slice H4's rows: `MAPPING.md`
"### Shutdown (slice H4)" at `fc3c06a`, with `TIDY.md` "2026-12-14, slice
H4" item 3 (h) and (i), which the binary's row relies on. `scripts/check`
was not run, as instructed: this is a review of text.

## Earlier findings

- **Rows-first round (`a6479cb`), findings 0 to 7.** All answered at
  `0c6b5cc`, as recorded in the round-2 report. The only change since
  `0c6b5cc` is the binary's row and `TIDY.md` item 3 (h) and (i) (`git diff
  0c6b5cc fc3c06a`). The row of `Server::end_streams_and_waits` is
  unchanged, so those answers still hold.
- **Round 2 (`0c6b5cc`), F1: the wait for the store's last reference had
  no stated deadline in one path.** Answered.
  - Step 3 now shuts the runtime down "whether or not the serve future
    returned", with `Runtime::shutdown_timeout` up to 5 s.
  - Step 4 "Checks once, with no wait, that it holds the only reference to
    the memory store (`Arc::strong_count` is 1) ... and closes the store,
    whatever the check found".
  - Exit status 1 is given "for a check in step 4 that finds another
    reference; the store is closed all the same".
  - Every wait in the shutdown now has a deadline: 15 s for the serve
    future, 5 s for the runtime, and none for the check.
  - `TIDY.md` item 3 (h) and (i) say the same, and name the finding.

## Findings

None.

The rows add one public method, `Server::end_streams_and_waits(&self)`. It
is idiomatic, and its behaviour is stated where Go leaves it open, with
each choice in `TIDY.md` for the lead or the founder. The binary's row
states each of its steps, deadlines and exit statuses, and each statement
is consistent with the others.
