Commit: 42c96e801c9bc0446df92871df7895c149990f90
Verdict: fail

This is the fourth confirm pass of the rows-first review of slice DO2 (founder
decision 24). It covers the rows of `MAPPING.md` at 42c96e8; only the
`run_alarm` row changed (`git diff 2db064b7 42c96e80 -- MAPPING.md`). I checked
it against finding D of the third confirm pass (at e6403db) and against the
lead's reason for recording the time last set when the set is issued. No code
exists yet, so nothing was built or run. Findings 1 to 20, A, B and C were
settled in earlier passes, and the text that settled them has not changed.

## Finding D

- **Fix 1 is taken: resolved.** The time last set is now cleared whenever the
  store issues a read of the base. After the alarm fires, the handler's
  `run_alarm` therefore no longer compares against the fired time, and it sets
  the next time.
- **Fix 3 is taken: resolved.** `run_alarm` now does all of the following in
  one step under the lock, with no `await` between:
  - works out its next time;
  - forgets the times asked for;
  - clears the time last set;
  - issues the read.

  So no append can commit between those steps without being counted.
- **Fix 2 was changed: the reason given does not hold, and the change opens a
  gap.** See E.

## Findings at 42c96e8

E. **If the time last set is recorded when the set is issued, a call can rely
   on a pending set that then fails.** (The `run_alarm` row.)

   **The lead's reason.** Recording on success "would let a call made while a
   set is still pending issue a later time, which would win."

   **Why that reason does not hold.** Under the row's own rule, a call sets
   "the earliest of the base and every time asked for".
   - The pending call's time is already among the times asked for, because a
     call updates that state before it issues its set.
   - So a second call made while the first set is pending sets a time no later
     than the pending one: at most the earliest of both.
   - Its set is made after the pending one, and calls run in the order they
     are made, so it wins, and it is not later.
   - Recording on success costs at most one repeated, harmless set. It does not
     move the alarm later.

   **What recording on issue does instead.** Take append Y and append Z:
   1. Append Y issues `set_alarm(t1)`. With recording on issue, t1 is
      recorded at once as the time last set.
   2. Append Z, made while Y's set is pending, asks for T_Z, which is not
      earlier than t1. Z makes no storage call, runs its transaction, and
      returns `Ok`.
   3. Y's set then fails. Y returns `Err(Storage)` and stores nothing. The base
      is marked not read and the time last set is cleared.
   4. Z's event is committed, but no alarm covers it. The alarm Z relied on
      was never set, and Z has already returned `Ok`.
   5. T_Z is still among the times asked for, so it is covered only when some
      later call asks for a time and makes the read and set. On an idle object
      no such call comes, so the expired event is not erased.

   This contradicts two claims in the row:
   - "the last set carried out is never later than any time asked for";
   - that an append returns `Ok` only once its alarm is set ("the transaction
     runs only once the alarm is set").

   **Fix.** Either of these closes the gap:
   - Record the time last set only when `set_alarm` succeeds, as finding D
     asked. A call made while a set is pending then makes its own set, which
     is no later, by the argument above. If that set fails, the call returns
     `Err` and stores nothing.
   - Or a call that relies on a pending set awaits that set's outcome, and
     fails with `Error::Storage` if the set fails, before it runs its
     transaction.

   Either way, state the argument in the row.

## Rest of the changed text

- Clearing the state on failure or on a dropped call is safe under either
  rule. A dropped call's JavaScript promise still runs to completion. The next
  call reads the base again and sets the alarm again.
