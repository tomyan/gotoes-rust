Commit: b1514af2bfa83e904dc1a94979008db59549ef8d
Verdict: pass

Cold review, tenth confirm pass, of slice R1. I checked it against Go `d9c89c7`, founder decisions 92 to 94 and 103, and the founder's answers of 2026-12-26 as the lead relayed them (quoted in the eighth pass, at `e896927`). Outside `reviews/`, `git diff 7313cc7 b1514af` touches only `PLAN.md` (decision 92), `TIDY.md` ("2026-12-23, slice R1" item 1, lines 1780-1781) and `spec/README.md:245`. `git diff a54d943 b1514af -- crates golden scripts` is empty. `scripts/check full` passed at `a54d943` and no code has changed since, so I did not run the gate again.

## Earlier findings

1. Decision 103's open case was stated too narrowly in `spec/README.md:245`, `TIDY.md` item 1 and `PLAN.md` 92. **Fixed.** Each of the three places now states the case correctly:
   - `spec/README.md:245`: one sequence resumes the stream "when every filter's schema types are empty or hold the type". Otherwise, "when no filter that matches the boundary event accepts it with its schema types", the boundary event is delivered and a resume from one below it does not select it again. That case is open for the founder before LB1.
   - `TIDY.md:1781`: the same rule, with both examples (the single filter, and the mixed filters A and B with the latest `quote_requested_v1` event in `carrier_a`).
   - `PLAN.md` 92: "unless every filter's schema types are empty or hold the type, the boundary event can be one that no filter accepts with its schema types ... open for the founder before LB1". The earlier "addresses for a query of several filters" is now "replaces with one boundary for the whole stream; one case is still open (below)".
   - `TIDY.md:1780`: "Decided ... for several filters" is now "replaces the per-filter boundaries with one boundary for the whole stream", which makes no claim about resuming.

## New statements checked and true

- Sufficient condition. Under decision 103 the boundary is an event of type T that some filter F matches with its schema types left out. If F's schema types are empty or hold T, F accepts the event with its schema types too. A resume with `since_sequence` one below the boundary, using the same filters, therefore selects the boundary event and then every later event the list accepts. That is what decision 103's stream delivers.
- The otherwise case. A filter that does not match an event with its schema types left out does not match it with them either. So "no filter that matches the boundary event accepts it with its schema types" means that no filter accepts it at all, and a resume does not select it. `PLAN.md` and `TIDY.md` say "can be", which is true: in a mixed list the boundary event is sometimes accepted and sometimes not.
- Both examples in `TIDY.md:1781` are true instances. With filter A and filter B, A refuses the event on schema type and B refuses it on namespace.
- I searched the tree for the narrow wording ("leave the type out", "for several filters", "addresses for a query"). The other hits (`MAPPING.md:256`, `TIDY.md:1762`, `1766`, `1778`) describe R1's per-filter behaviour as built, or the text the founder did not add. None of them claims that decision 103 resumes with one sequence, so all of them are true.

## Earlier passes' checks of the whole slice

No file they rest on has changed since `a54d943`, so they still hold. They cover:
- the `LiveRead::start` doc;
- the `LatestN` row and `latest_n_live`'s doc;
- the PostgreSQL test that refuses `dc5b3bb`'s position, and the deadline on its wait;
- the module doc of `reported_start_tests.rs`;
- `GO-FINDINGS.md` 32 and 33, `PLAN.md` 94's record, `MAPPING.md:256`, and `TIDY.md` items 13 and 17;
- R1's start rule for `from_latest_schema_type` (`crates/gotoes-memorystore/src/latest_schema.rs:37-43, 77-80`, `crates/gotoes-postgres/src/ordered_reader/start.rs:213-228`).

The slice departs from Go in one way: a live `LatestN` stream reads on from its reported start. The rows record this, and the founder has kept it.

## Observations that change no behaviour

- The R1 rows in `MAPPING.md` are still `proposed`. The relayed answers approve the `PROTOCOL.md` text and settle items 1 and 13, but they do not say that the rows are approved. The lead should confirm this before merge.
- The `refused!` runner tests check only the first case each runner runs. `TIDY.md` item 17 records this for a later slice.
