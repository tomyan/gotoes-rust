Commit: 437d921fef46f40ff222447497cdecfabcc9a5d1
Verdict: fail

This is the sixth confirm pass of the rows-first review of slice DO2 (founder
decision 24). It covers the rows of `MAPPING.md` at 437d921. Only the
`run_alarm` row changed (`git diff e70dd8f7 437d921f -- MAPPING.md`). No code
exists yet, so nothing was built or run.

I checked the row against finding F of the fifth confirm pass, at 6ea21ab. As
the coordinator asked, I then reviewed the whole alarm mechanism as one piece:

- the state the store holds;
- every way a call can end;
- every way two calls can overlap;
- what the platform does around the alarm.

Findings 1 to 20 and A to E were settled in earlier passes, and the text that
settled them has not changed. One gap remains, G below. It is in the
statements, not in the decision rule.

## Finding F: resolved

- When its read resolves, a call now decides with its own time included again.
- The value read becomes the base only when that read is still the latest one
  issued. Otherwise the call decides as if the base were none.
- The reason given for forgetting the times asked for now names the call that
  is waiting for its read.

## The mechanism as one piece

The store keeps four pieces of state:

- the earliest time asked for;
- the base, which is one of: not read, a read in progress, none, or a time;
- the time last set, recorded on success when no read has been issued since;
- a count of the reads it has issued.

Each decision is made under the lock, together with the one storage call it
needs, with no `await` between them. Storage calls are carried out in the order
they are made. I traced each of the following cases and found no way for the
alarm to end later than an erasure that is owed.

- **While a read is in progress.**
  - The time last set is clear. Any set issued after the read succeeds only
    after the read resolves, so every call that asks for a time makes its own
    set, the earliest of all times asked for.
  - The call that owns the read then sets the earliest of the value read, the
    times asked for and its own time, unless the read is stale.
  - Every set from that point on is no later than the one before it.
- **Successes and failures.**
  - Between reads, the times asked for only grow and the base stays fixed, so
    each set is no later than the last.
  - Successes arrive in the order the sets were made. So the recorded time is
    the time of the alarm.
  - A call that makes no storage call relies only on a recorded success.
  - A set that fails returns `Err` and stores nothing. It clears the state, so
    the next call reads the base again.
- **A dropped call.**
  - Its time stays among the times asked for, which is conservative.
  - The state is cleared, as for a failure.
  - Its storage call still runs to completion. If that call was a read, its
    value arrives stale and is ignored.
- **`run_alarm`.**
  - It works out its next time, forgets the times asked for, clears the time
    last set and issues its read, all in one step.
  - Any append whose transaction runs before that step is counted in the next
    time.
  - An append that issued its set before that step is seen by the read.
  - An append still waiting for its read adds its own time when the read
    resolves.
  - An append that needed no call runs its transaction in the same step as its
    decision.
- **The alarm firing.**
  - Before the handler's `run_alarm` runs, the store still holds the fired time
    as the time last set. An append that compares against it and makes no set
    commits in that same step. It is then counted in the next time that
    `run_alarm` works out.
  - While the handler runs, `get_alarm` returns none, so the read in the
    handler sees no alarm. An alarm the store sets during the handler stands.
  - A past time that is set fires at once, and the next run finds nothing due.
    That cannot repeat, because the read made in the handler returns none.
- **Hibernation and a restart.** The state is lost with the store. The alarm
  persists in storage, and the first call after `open` reads it.

## Findings at 437d921

G. **The guarantee holds only for one store per object, and only while the
   application neither deletes the alarm nor moves it later. The rows do not
   say so.** (The `DurableObjectStore` and `run_alarm` rows.)
   - The `run_alarm` row claims: "the last set carried out is never later than
     any time asked for". That claim rests on all of the store's calls
     deciding against one shared state.
   - **A second `open` on the same storage.** The `DurableObjectStore` row
     allows this, and says only that the second store's appends do not wake
     the first store's live streams. But a second store holds its own state:
     1. Store A sets t_A and records it.
     2. Store B, whose base was read before A's set, asks for a later time
        T_B.
     3. B sets T_B over A's alarm.
     4. A still believes t_A is set. A's events then have no alarm until T_B,
        or until A's next read.
   - **The application deleting the alarm (`deleteAlarm`).** If the
     application deletes the alarm between the store's reads, the store's
     recorded time is gone and no read follows. On an idle object the expired
     events are then never erased.
   - **The application setting a later time.** If the application sets a time
     later than the store's, the store's erasure waits for that time. The row
     covers this only as the store setting a later time over the
     application's.
   - Fix:
     - In the `DurableObjectStore` row, state that a second store's alarm
       settings can replace the first one's, so that the alarm guarantee holds
       only for one store per object. The docs should say so too.
     - In the `run_alarm` row, state the application's side of the contract:
       it sets the alarm only after `run_alarm` and keeps the earlier time, as
       the row already shows. If it deletes the alarm, or sets a later time at
       any other moment, it calls `run_alarm` afterwards, which reads the base
       again.
     - With these two sentences, the claim holds under the conditions the rows
       state.

## Nothing else found

I also checked these, and each agrees with the rest:

- the times compared and set are whole milliseconds on both sides;
- waits are only on the platform's storage calls, which the `WorkersClock` row
  states;
- the lock is not held across an `await`;
- an append refused after its alarm was set costs one run that erases nothing;
- erasure through `EraserStore` leaves the alarm as it is, and at worst it
  fires once with nothing due.
