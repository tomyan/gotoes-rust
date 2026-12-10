Commit: 03cdcdaf826401288ad6a8afb1e53a646b7e0cd4
Verdict: fail

Rows-first review of slice TK2 (founder decision 73), third confirm pass. Earlier rounds: 80b581c49e69c459bedf6610ee062279560cd0ab (first), 2734ab90459db18a57699029524c6b65bb0a8c0f (first confirm, finding 6), c8c1c0c4936633daab29b64deddab55c7c1f7e3f (second confirm, finding 7). This pass covers the change 03cdcda makes to the `assert_all_stores` row (`git diff c8c1c0c 03cdcda -- MAPPING.md`, `MAPPING.md:1208`). The `next_within` row (`:1209`) and the dependency row (`:1210`) have not changed. Go reference: d9c89c7. The rows are judged as committed. The uncommitted code in the working tree is not under review, and `scripts/check` was not run, since nothing of the slice's code is committed.

## Earlier findings

### 1. `assert_all_stores`: the port of `TestStreaming` never had a reader waiting when an event arrives. Resolved (unchanged since 2734ab9).

### 2. `next_within`: a failure did not say which call failed. Resolved (unchanged since 2734ab9).

### 3. `assert_all_stores`: the row did not mention the deadline on the first wait. Resolved (unchanged since 2734ab9).

### 4. `assert_all_stores`: a failure did not name its Go test. Resolved (unchanged since 2734ab9).

### 5. `next_within`: "six crates … call it" was not true of `gotoes`. Resolved (unchanged since 2734ab9).

### 6. `assert_all_stores`, `TestStreaming`: the deadline was per read, the order of failures was not stated, and the join of the writer had no deadline. Resolved (unchanged since c8c1c0c).

### 7. `assert_all_stores`, `TestStreaming`: the row named only two ways for the reading to end. Resolved, apart from one sentence about Go (finding 8).

`MAPPING.md:1208` now says:
- The reading ends without failing when the three have come, after 2 s, when the stream yields an error, or when it ends. That matches Go's `break` on any error of `Next` (`internal/testutil/eventstore_test.go:278-282`) under its one 2 s context (`:274`). The end of a Rust stream (`None`) stands for the error Go's `Next` gives on a stream that has ended.
- The writer is joined next, within 2 s, and its refusal fails the case first. That matches `:290-292`, which come before the count check at `:295`, and the comment at `:246-248`.
- Then a stream error the reading ended on fails the case with its text. Only then are the sequences compared.

The order is now set by the row and not left to the port. It reports the writer's cause before anything else, which is what Go's ordering is for. Failing on the stream error is no stricter than the comparison that follows it: a reading that ended on an error has fewer than three events, and the port wants all three, a departure from Go that the row states and that was accepted under finding 1. So the step changes the message of a failure but not whether the case fails.

## New finding

### 8. `assert_all_stores`, `TestStreaming`: the parenthesis on Go's handling of a stream error is not true in every case (statement)

`MAPPING.md:1208` says: "then a stream error the reading ended on fails the case with its text (Go's loop drops it, and its check of the count then fails)".

Go's check is `require.NotEmpty(t, events, ...)` (`eventstore_test.go:295`). It fails only when no event was read. If `Next` gives one or two events and then an error, Go's loop breaks (`:279-282`), `events` is not empty, and Go's test passes. So "its check of the count then fails" holds only when the error came before any event. The row's outcome is correct, because the port wants all three. Only the sentence about Go is wrong, and a row must not say something about the reference that the reference does not do.

What the row needs: something like "(Go's loop drops it; its check then fails only if no event was read before it, and the port, which wants all three, fails in either case)", or the clause about Go's count check removed.

How I know: I read `eventstore_test.go:232-297` at d9c89c7 and compared it with `MAPPING.md:1208` at 03cdcda.

## Checked and found sound at 03cdcda

- The change adds no public item and changes no signature. `assert_all_stores<F: StoreFactory>(factory: &F)` keeps the TK1 suite shape.
- "as Go reports it first" is true: Go drains `appendErrs` (`:290-292`) before its count check (`:295`).
- The deadlines in the row are unchanged and are consistent with the new text. The reading as a whole has 2 s, and the join has its own 2 s, which starts after the reading ends.
- The `next_within` row (`:1209`) and the dependency row (`:1210`) have not changed since 2734ab9, and the findings recorded there still hold.

Outside the rows, and so not a finding of this review: the cold review of the built slice should check that the uncommitted code at `crates/gotoes-testkit/src/contract/all_stores.rs` follows the order the row now sets. In the working tree at c8c1c0c it panicked on `Some(Err(_))` and `None` before joining the writer. It should also check the doc comment there that said "no case runs a writer beside its reader".
