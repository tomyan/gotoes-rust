Commit: bf79c438392b41a78e885ee88a190a6aee935aa6
Verdict: pass

This is the seventh confirm pass of the rows-first review of slice DO2 (founder
decision 24), on the rows of `MAPPING.md` at bf79c43. No code exists yet, so
nothing was built or run.

The diff since 89bcbe27 changes two rows: the `DurableObjectStore` row and the
`run_alarm` row. A word diff shows three changes, all of them additions to
those rows. No other row changed. Findings 1 to 20 and A to F were settled in
earlier passes, and the text that settled them has not changed.

## Finding G: resolved

- **The `DurableObjectStore` row.** It now says that a second `open` on the
  same storage keeps "alarm state [that] is its own". It also says that the
  `run_alarm` guarantee "holds only for one store per object", and that the
  docs say so.
- **The `run_alarm` row.** It now states the application's side of the
  contract:
  - the application sets its own time "only after `run_alarm` returns, keeping
    the earlier of the two";
  - if it deletes the alarm or sets a later time "at any other moment", it
    calls `run_alarm` afterwards, which reads the alarm again;
  - the row's guarantee "holds on these terms".

  This covers both gaps G named: a deleted alarm, and a later time set by the
  application. An earlier time set by the application at any moment is
  harmless, since the store only ever moves the alarm earlier.

With these terms stated, the row's claim, "the last set carried out is never
later than any time asked for, nor than the alarm the store read", holds under
the conditions the rows give. My trace of the whole mechanism in the sixth
pass still applies, because the decision rule did not change.

## Findings

None.

## For the founder, carried from the rows

The rows mark these as the lead's proposals, or as behaviour no decision
settles. They still need the founder's word under decision 112:

- the refusal order of an append, against `SEQ_LIMIT` and `EventTooLarge`;
- the alarm's failure rules:
  - an append whose alarm is refused stores nothing and returns `Err`;
  - a failed erasure is tried again one `INTERVAL` later;
- the store owning the alarm, and the terms it sets the application;
- the schema version brought forward, which changes the SQLite store's open
  approved with SQ2 (decision 111);
- the `gotoes_` table names.

## For the built review

The `TIDY.md` entry "2026-12-31, slice DO2", which the rows cite, is to be
added in the build. The built review will check that it is there.
