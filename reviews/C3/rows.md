Commit: d2ddd358fa8aff463650d40325ac7508092a66e0
Verdict: pass

Second confirm pass, rows review (founder decision 24) of slice C3's proposed rows, at d2ddd35. Earlier passes:
- fbde8dc: fail, F1 to F6;
- 9e92873: fail, N1.

In scope: `MAPPING.md` area S, the section "Authorisation, the observer and the write timeout (slice C3)" (`:438-462`); the area S rows that point to it; area C's row of `WriteGrant::stamp` (`:303`); and `TIDY.md` "2026-12-07, slice C3". Between 9e92873 and d2ddd35 the only changes are to the row of `Server::write_timeout_listener`, `WriteTimeoutListener` and `WriteTimeoutIo` (`MAPPING.md:458`) and to `TIDY.md` C3 item 9 (`git diff 9e92873 d2ddd35 -- MAPPING.md TIDY.md`). Go reference: gotoesdev/gotoes d9c89c7. hyper 1.13.0 is read where a row states what `hyper` does. No code is reviewed, and the gate was not run.

`PROTOCOL.md` is still unavailable to this review. The rows' statements about sections 3 and 9 are unverified, and `TIDY.md` C3 item 1 asks the lead to check them.

## Earlier findings

- **F1 (the deadline restarted on progress; no cap at the maximum duration): resolved.**
  - The rule now holds the deadline from the first write or flush that cannot complete until a flush completes.
  - The missing cap at `max_connection_duration` is put to the founder in `TIDY.md` C3 item 9.
- **F2 (two values for one setting): resolved at 9e92873, unchanged.** The listener is made only by `Server::write_timeout_listener`, from `StreamSettings::write_timeout`.
- **F3 (when `EventSent` and `HeartbeatSent` are observed): resolved at 9e92873, unchanged.** It is `TIDY.md` C3 item 12, for the founder.
- **F4 (`authorise` named a check it did not make): resolved at 9e92873, unchanged.** The method is now `WriteGrant::stamp`, recorded in `TIDY.md` C3 item 13.
- **F5 (I/O impl bounds): resolved at 9e92873, unchanged.** Each impl is bounded only by its own trait and `Unpin`.
- **F6 (stale rows): resolved at 9e92873, unchanged.**
- **N1 (the deadline covers all that `hyper` holds, not one frame; the rows said it matched Go): resolved.**
  - `:458` now says the deadline covers all that `hyper` holds during a backlog, "not one frame as Go's does".
  - The row says a client reading more slowly than about 400 KB per timeout (about 27 KB/s at 15 s) is closed where Go keeps it, and cites item 9.
  - Item 9 states the trade-off between the two rules for the founder: closing a steady slow reader, against holding a byte-at-a-time reader for ever. It says which rule the slice takes and why.
  - The hyper figures hold against hyper 1.13.0: `proto/h1/io.rs:23` (8192 + 4096 × 100 bytes), `:30` (16 buffers), `:278-335` (`poll_flush` writes everything it holds before it flushes the I/O), and `proto/h1/dispatch.rs:403-420`. `axum::serve` exposes no setting for hyper's buffer size.

## New findings

None.
