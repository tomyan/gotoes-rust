Commit: c8c1c0c4936633daab29b64deddab55c7c1f7e3f
Verdict: fail

Rows-first review of slice TK2 (founder decision 73), second confirm pass. Earlier rounds: 80b581c49e69c459bedf6610ee062279560cd0ab (first), 2734ab90459db18a57699029524c6b65bb0a8c0f (first confirm, finding 6). This pass covers the change c8c1c0c makes to the `assert_all_stores` row (`git diff 2734ab9 c8c1c0c -- MAPPING.md`, `MAPPING.md:1208`) and checks the `next_within` row (`:1209`) and the dependency row (`:1210`) again; neither changed. Go reference: d9c89c7. The rows are judged as committed. The working tree's uncommitted code is not under review, and `scripts/check` was not run, since nothing of the slice is committed.

## Earlier findings

### 1. `assert_all_stores`: the port of `TestStreaming` never had a reader waiting when an event arrives. Resolved (unchanged since 2734ab9).

### 2. `next_within`: a failure did not say which call failed. Resolved (unchanged since 2734ab9).

### 3. `assert_all_stores`: the row did not mention the deadline on the first wait. Resolved (unchanged since 2734ab9).

### 4. `assert_all_stores`: a failure did not name its Go test. Resolved (unchanged since 2734ab9).

### 5. `next_within`: "six crates … call it" was not true of `gotoes`. Resolved (unchanged since 2734ab9).

### 6. `assert_all_stores`, `TestStreaming`: the deadline was per read, the order of failures was not stated, and the join of the writer had no deadline. Resolved, apart from the gap in finding 7.

`MAPPING.md:1208` now says:
- The reading ends without failing when the three have come, or 2 s after the reading started. That matches Go's one `streamCtx` (`internal/testutil/eventstore_test.go:274`), made after the goroutine starts and just before the loop, and the `break` at `:279-282`.
- The writer is joined next, within 2 s, and a refusal fails the case with its cause. That matches `:286-288`.
- Only after that are the sequences compared. That matches `:290`.
- The "Deadlines:" sentence states that Go's join of the writer, like its wait for the appended sequence, has no deadline. It says these get one here because of `CLAUDE.md`.

The new text uses the row's own words and is plain and literal.

## New finding

### 7. `assert_all_stores`, `TestStreaming`: the row lists two ways for the reading to end, but Go's loop ends on any error from `Next` (behaviour where Go leaves no room; statement)

Go, `eventstore_test.go:278-282`:

    evt, _, err := stream.Next(streamCtx)
    if err != nil {
        // Context timeout is expected
        break
    }

Every error from `Next` ends the loop without failing. That includes the context's deadline, a failed stream and a closed stream. The append errors are then reported (`:286-288`) before the count is checked. The comment at `:246-248` says this order is deliberate.

`MAPPING.md:1208` says the reading ends "when the three have come or when 2 s from the start of the reading have passed, as Go's loop ends at its one 2 s context". The row does not say what happens when the stream yields an error item or ends before three events and before 2 s. So the port decides for itself:
- whether such an item ends the reading, as Go's `break` does;
- or whether it fails the case at once, before the writer is joined.

If it fails at once, a store whose stream fails because the append failed (or for any other reason while the writer is refused) reports the stream's failure, and the writer's cause is never reported. Go's ordering exists to prevent exactly that. The words "as Go's loop ends at its one 2 s context" also say something narrower than Go does: Go's loop ends at any error, not only at the context.

This is not hypothetical. The uncommitted code in the working tree, which is not under review, makes exactly that choice. At `crates/gotoes-testkit/src/contract/all_stores.rs:210-211` it panics on `Some(Err(_))` and on `None` before joining the writer at `:215`.

What the row needs: say that an error item, or the end of the stream, also ends the reading without failing, as Go's `break` does, and that the error is reported after the writer's refusal. Since the port wants all three, the comparison will then fail, and its message can carry the stream's error. If the port should fail at once instead, that is a departure from Go, and it goes to the founder.

How I know: I read `eventstore_test.go:232-295` at d9c89c7 and compared it with `MAPPING.md:1208` at c8c1c0c.

## Checked and found sound at c8c1c0c

- The `next_within` row (`:1209`) and the dependency row (`:1210`) have not changed since 2734ab9, and the findings recorded there still hold.
- `assert_all_stores<F: StoreFactory>(factory: &F)` keeps the TK1 suite shape. The changed text adds no public item and changes no signature.
- The text added on 2 s is consistent with itself. The reading as a whole, each historical read, the wait for the appended sequence and the join each have 2 s. The number comes from Go's `TestStreaming` deadline, and the row records that Go has no deadline on the latter two waits.

Outside the rows, and so not a finding of this review: the uncommitted doc comment at `crates/gotoes-testkit/src/contract/all_stores.rs:45-46` says "no case runs a writer beside its reader". The row and the code of `TestStreaming` contradict it. The cold review of the built slice should check it.
