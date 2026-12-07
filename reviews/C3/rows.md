Commit: 9e9287351cb06c4f3788599732c6fbeadfa121aa
Verdict: fail

Confirm pass, rows review (founder decision 24) of slice C3's proposed rows, at 9e92873. The earlier pass, at fbde8dc, failed with findings F1 to F6. In scope: `MAPPING.md` area S, the section "Authorisation, the observer and the write timeout (slice C3)" (`:438-462`); the area S rows that point to it (`:377-382`, `:418`, `:421-422`); area C's row of `WriteGrant::stamp` (`:303`); and `TIDY.md` "2026-12-07, slice C3" (`:885-901`). The changes are those of `git diff fbde8dc 9e92873 -- MAPPING.md TIDY.md`. Go reference: gotoesdev/gotoes d9c89c7. hyper 1.13.0 is read where a row states what `hyper` does. No code is reviewed, and the gate was not run. `PROTOCOL.md` is still unavailable, so the rows' statements about sections 3 and 9 are still unverified (`TIDY.md` C3 item 1).

## Earlier findings

- **F1 (the deadline restarts on progress; no cap at the maximum duration): resolved in part.**
  - `:458` now holds the deadline from the first write or flush that cannot complete until a flush completes. A trickling reader is therefore closed.
  - The missing cap at `max_connection_duration` is put to the founder in `TIDY.md` C3 item 9.
  - The row's new claim that this deadline "covers a frame's write and flush, as Go's does" is not true; see N1.
- **F2 (two values for one setting): resolved.**
  - `WriteTimeoutListener` has no public constructor. It is made by `Server::write_timeout_listener(&self, listener)` from `StreamSettings::write_timeout` (`:458`).
  - The close-reason row (`:457`), the development binary (`:459`) and `:418` read the same value.
  - The usage `axum::serve(server.write_timeout_listener(listener), server.into_router())` borrows and then moves in argument order, so it compiles.
- **F3 (when `EventSent` and `HeartbeatSent` are observed): resolved.** `TIDY.md` C3 item 12 puts it to the founder with options, and `:456` cites it.
- **F4 (`authorise` names a check it does not make): resolved.**
  - It is renamed `WriteGrant::stamp` (`:303`, `:446`; `TIDY.md` C3 item 13).
  - The one remaining `WriteGrant::authorise` in `TIDY.md` (`:419`) is in slice C2's dated entry, which records what C2 built.
- **F5 (I/O impl bounds): resolved.** `impl<T: AsyncRead + Unpin> AsyncRead` and `impl<T: AsyncWrite + Unpin> AsyncWrite` (`:458`).
- **F6 (stale rows): resolved.** `:378`, `:418` and `:422` now point to slice C3.

## New finding

### N1. The deadline covers everything `hyper` holds, not one frame. A reader that keeps up more slowly is closed where Go keeps it. (Behaviour differs from Go, and the statement is untrue: `:458`, `TIDY.md` C3 item 9)

The row says the deadline is cleared "only when a flush completes, which `hyper` asks for once everything it holds is written: so the deadline covers a frame's write and flush, as Go's does". `TIDY.md` C3 item 9 says the same ("so it covers a frame's write and flush, as Go's per-frame deadline does").

In hyper 1.13.0, these are the steps:
- The dispatcher polls the body while it can buffer more (`proto/h1/dispatch.rs:403-420`).
- When it cannot buffer more, it calls `poll_flush` (`:404`).
- `Buffered::poll_flush` loops until its whole buffer is written. Only then does it call the I/O's `poll_flush` (`proto/h1/io.rs:278-335`).
- The buffer holds up to `DEFAULT_MAX_BUFFER_SIZE`, 8192 + 4096 × 100 = 417,792 bytes (`:23`). With vectored writes it holds up to 16 buffers (`MAX_BUF_LIST_BUFFERS`, `:30`, `:603-607`).

So when a stream has a backlog, which is the case of a history replay or a fast producer, the deadline runs from the first blocked write until up to about 400 KB has been written. It does not cover one frame.

Go writes one frame at a time, with a fresh deadline for each (`sse/writer.go:12-38`). Go closes a reader only when a single frame, a few hundred bytes, takes longer than `WriteTimeout`. Under the row, a reader that receives less than about 400 KB per `write_timeout` (about 27 KB/s at the default 15 s) while hyper's buffer is full is closed with `TimedOut`, even though it is making progress. Go would keep it.

This choice replaces F1's difference (a trickle held with no bound) with its opposite. Neither matches Go, and the founder is told neither, since both the row and item 9 say the two match.

What to change:
- Correct the two statements: the deadline covers writing all that `hyper` has buffered, up to about 400 KB, not one frame.
- Put the difference to the founder in `TIDY.md` C3 item 9, with what each choice costs: closing a slow reader that keeps up (this row) against holding a trickling reader (fbde8dc's row).
- Alternatively, choose a rule that bounds both. `axum::serve` does not expose hyper's `max_buf_size`, so the buffer cannot simply be made smaller under `axum::serve`.

## Checked and not reported

- `Server::write_timeout_listener` is on slice B4's `impl<S: EventStore + HealthReporter + 'static>`, beside `into_router`. It needs no store bound of its own. A server whose store does not report health cannot make a router either, so the extra bound refuses nothing that could be served.
- `TIDY.md` items 12 and 13 are marked as the founder's and the lead's respectively, and give their reasons.
