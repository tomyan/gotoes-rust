Commit: 25801fa37a2f4e24683aa866f091ec3725c7ce6a
Verdict: fail

Second confirm pass of the rows-first review of slice DO2 (founder decision
24). This pass covers the rows of `MAPPING.md` at 25801fa. I checked them
against findings A and B of the first confirm pass (at 24faa49), and looked for
new problems in the text that changed (`git diff 62dcfea4 25801fa3 --
MAPPING.md`). That diff changes four rows: `DurableObjectStore`, `Error`,
`run_alarm` and the trait impls. No code exists yet, so nothing was built or
run. Findings 1 to 20 of the first round were settled at 24faa49, and the text
that settled them has not changed since.

## Earlier findings

A. **The alarm's ordering claim: replaced, but the new argument does not hold.**
   The input-gate claim is gone, and the row now says that two readings and
   settings of the alarm can interleave. The argument it gives for why
   interleaving is safe is wrong; see C below.

B. **The health condition: resolved.**
   - `health` is now `Ok`, as the SQLite store's is.
   - A refused alarm is now the `Err` of the append or of `run_alarm`. An
     append whose alarm is refused stores nothing, because the alarm is set
     before the transaction. That keeps the contract that an append's `Err`
     means nothing was stored.
   - The `Error` row says that the alarm's `Storage` refusal comes before the
     other checks.
   - The cost of a commit that fails after the alarm was set is one alarm run
     that erases nothing, and the row states it. A batch refused inside the
     transaction (a duplicate, say) costs the same.
   - Both failure rules are marked for the founder.

## Findings at 25801fa

C. **Two interleaved readings and settings can leave the alarm later than an
   erasure that is owed.** (The `run_alarm` row.)

   **What the row claims.** "each reading and setting asks for a time no later
   than the earliest erasure it knows is owed, and only ever moves the alarm
   earlier, so of two that interleave the alarm ends at the earlier of their
   times or earlier, and an erasure owed is never left without an alarm at or
   before it."

   **Why that is not true.** "Only ever moves the alarm earlier" compares
   against the value `get_alarm` returned, and that value can be stale by the
   time the set is made. Storage calls run in the order they are made, so the
   value set last wins. Here is a counter-example within one event, with two
   appends A and B, where B's time T_B is earlier than A's time T_A:

   1. B calls `get_alarm`.
   2. A calls `get_alarm`.
   3. B's read resolves with no alarm set, so B calls `set_alarm(T_B)`.
   4. A's read resolves. It was made before B's set, so it also says no alarm
      is set, and A calls `set_alarm(T_A)`.
   5. A's set was made last, so the alarm ends at T_A, later than T_B.

   B's events are then not erased until T_A. They are hidden from reads once
   they expire (`is_expired`), so this delays erasure, not visibility. The same
   race occurs between `run_alarm` and an append.

   **Fix.** Make each decision against a current value, and make the call in
   the same step as the decision. Either of these works:
   - The store keeps the alarm time it last read or set in memory, for example
     in a `Cell` under its lock. On each call it compares against that value,
     updates it, and makes the `set_alarm` call in the same synchronous step,
     with no `await` between them. It reads `get_alarm` only when it holds no
     value: once after `open`, and again whenever a `run_alarm` call runs from
     the handler, since the alarm that fired is gone. Because storage calls run
     in order, the last call made is then the earliest time.
   - Or it serialises each read-and-set pair with a lock that is held across
     both awaits. That wait then needs the deadline argument `CLAUDE.md` asks
     for.

   Then state the argument that holds. Note that the application's own alarm,
   set outside the store, is only seen when the store next reads it, which the
   docs should say.

## Rest of the changed text

- The append now reads and sets the alarm before its transaction, using the
  earliest time among the batch's events: each event's expiry plus `MARGIN`,
  rounded up as `run_alarm` rounds.
  - Together with "only earlier", this covers every stored erasure, because
    the alarm already set covers the events stored before.
  - The `DurableObjectStore` row's "first awaits the reading and setting of
    the alarm" agrees with it.
- The `Error` row's added sentence agrees with the `run_alarm` row.
- The `TIDY.md` entry is to be added in the build. The built review will check
  that it exists.
