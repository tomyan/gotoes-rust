Commit: a40e4cb353ed6987961ed167fdc5f1528cf1ee2d
Verdict: pass

Rows-first review of slice TK2 (founder decision 73), fourth confirm pass. Earlier rounds: 80b581c49e69c459bedf6610ee062279560cd0ab (first), 2734ab90459db18a57699029524c6b65bb0a8c0f (first confirm, finding 6), c8c1c0c4936633daab29b64deddab55c7c1f7e3f (second confirm, finding 7), 03cdcdaf826401288ad6a8afb1e53a646b7e0cd4 (third confirm, finding 8). This pass covers the change a40e4cb makes to the `assert_all_stores` row (`git diff 03cdcda a40e4cb -- MAPPING.md`, `MAPPING.md:1208`). The `next_within` row (`:1209`) and the dependency row (`:1210`) have not changed. Go reference: d9c89c7. The rows are judged as committed. The uncommitted code in the working tree is not under review, and `scripts/check` was not run, since nothing of the slice's code is committed.

## Findings

### 1. `assert_all_stores`: the port of `TestStreaming` never had a reader waiting when an event arrives. Resolved (unchanged since 2734ab9).

### 2. `next_within`: a failure did not say which call failed. Resolved (unchanged since 2734ab9).

### 3. `assert_all_stores`: the row did not mention the deadline on the first wait. Resolved (unchanged since 2734ab9).

### 4. `assert_all_stores`: a failure did not name its Go test. Resolved (unchanged since 2734ab9).

### 5. `next_within`: "six crates … call it" was not true of `gotoes`. Resolved (unchanged since 2734ab9).

### 6. `assert_all_stores`, `TestStreaming`: the deadline was per read, the order of failures was not stated, and the join of the writer had no deadline. Resolved (unchanged since c8c1c0c).

### 7. `assert_all_stores`, `TestStreaming`: the row named only two ways for the reading to end. Resolved (unchanged since 03cdcda).

### 8. `assert_all_stores`, `TestStreaming`: the parenthesis on Go's handling of a stream error was not true in every case. Resolved.

`MAPPING.md:1208` at 03cdcda said Go's "check of the count then fails" after a stream error. At a40e4cb it says: "(Go's loop drops it; its check, `require.NotEmpty`, then fails only if no event was read before it)".

That is now true of Go at d9c89c7: `internal/testutil/eventstore_test.go:279-282` breaks on any error of `Next` and keeps no record of it; `:295` is `require.NotEmpty(t, events, ...)`, which fails only when `events` is empty. `events` gains only events with `Seq > 0` (`:284-286`); every event the writer appends gets a positive sequence, so "no event was read" and "`events` is empty" coincide for this test. The row's own outcome is unchanged: the port fails on the stream error in either case, which is no stricter than its stated wish for all three events (accepted under finding 1).

How I know: I read `eventstore_test.go:232-297` at d9c89c7 and compared it with `MAPPING.md:1208` at a40e4cb.

## Checked and found sound at a40e4cb

- The change is one parenthesis in the Notes of the `assert_all_stores` row. It adds no public item and changes no signature, status or deadline.
- The rest of the row, the `next_within` row and the dependency row are as checked at 03cdcda, and the findings recorded there still hold.

No finding open. Outside the rows, and so not a finding of this review: the cold review of the built slice should check that `crates/gotoes-testkit/src/contract/all_stores.rs` follows the order the row sets (reading ends, writer joined within 2 s and its refusal reported first, then the stream error, then the comparison), and the doc comment there that once said "no case runs a writer beside its reader".
