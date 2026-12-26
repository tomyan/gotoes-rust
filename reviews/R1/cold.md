Commit: 7313cc736502d1397b16e5939a89dccb087fe8e1
Verdict: fail

Cold review, ninth confirm pass, of slice R1, against Go `d9c89c7`, founder decisions 92 to 94 and 103, and the founder's answers of 2026-12-26 as the lead relayed them (quoted in the eighth pass, at `e896927`). Outside `reviews/`, `git diff e896927 7313cc7` touches only `PLAN.md` (decision 92), `TIDY.md` ("2026-12-23, slice R1" items 1 and 13) and `spec/README.md:245`. No file under `crates/` or `golden/` has changed since `a54d943`, where `scripts/check full` passed, so I did not run the gate.

## Earlier findings

1. `spec/README.md:245`, "one boundary for the whole stream, which one sequence resumes". **Not fixed; narrowed, and still false in one case.** See finding 1 below.
2. `TIDY.md` item 13 kept an answered "For the founder" question. **Fixed.** `TIDY.md:1793` now ends "**Decided** by the founder on 2026-12-26: kept; the store reads on from the start it reports, and the trait's guarantee stands", which agrees with the founder's answer (3) as relayed and with `PLAN.md` 94. The question is gone.

## Findings

1. `spec/README.md:245` now says decision 103's boundary is one "which one sequence resumes when a filter's schema types are empty or hold the type; when every filter's schema types leave the type out the boundary event is delivered and a resume from one below it does not select it again". The two cases do not cover every filter list, and the first is false for a mixed list. Under decision 103 as recorded (`PLAN.md` 92, `GO-FINDINGS.md` 32), the boundary is the latest event of the type that *any* filter matches with its schema types left out, and the boundary event is delivered. A resume sends `since_sequence` one below the boundary with the same filters. That selects the boundary event only if some filter accepts it *with* its schema types. The filter that matched it with schema types left out need not be one whose schema types admit the type. Example, `from_latest_schema_type` `quote_requested_v1`, with two filters: A, namespace `carrier_a`, `schema_types` `["quote_accepted_v1"]`; B, namespace `carrier_b`, `schema_types` `["quote_requested_v1"]`. If the latest `quote_requested_v1` event in either namespace is in `carrier_a`, it is the boundary and is delivered. On a resume from one below it, A refuses it on schema type and B refuses it on namespace, so it is not delivered again. Filter B's schema types hold the type, so the sentence says one sequence resumes this stream, and it does not. The open case in `TIDY.md:1781` ("even when every filter's schema types leave the type out") is just as narrow, so the mixed case is neither marked open for the founder nor described truly. The same reading sits behind `PLAN.md` 92 ("which decision 103 addresses for a query of several filters") and `TIDY.md:1780` ("Decided ... for several filters"). These are true only for lists in which every filter's schema types are empty or hold the type. A wording that holds is: one sequence resumes the stream when every filter's schema types are empty or hold the type (then the filter that matched the boundary accepts it). Otherwise, when the filters that match the boundary event leave the type out, the boundary event is delivered and a resume does not select it again, which is open for the founder. The open item in `TIDY.md` should name that case. It is a documents-only fix.

## Statements in 7313cc7 checked and true

- `PLAN.md` 92: "slices the lead named on 2026-12-26" for LB1 and SR1 agrees with the lead's message relaying the founder's answers. SR1 is still named nowhere else in the repository, but the text now says where the name comes from.
- `TIDY.md:1780`, R1 left as built (a start reported for a query of at most one filter whose schema types are empty or hold the type, and none otherwise) still agrees with `crates/gotoes-memorystore/src/latest_schema.rs:37-43, 77-80` and `crates/gotoes-postgres/src/ordered_reader/start.rs:213-228`, which have not changed.
- `TIDY.md:1781`'s example (one filter, `schema_types` `["quote_accepted_v1"]`, `from_latest_schema_type` `quote_requested_v1`) is a true instance of a stream one sequence does not resume under decision 103.

## Earlier passes' checks of the whole slice

None of the files they rest on changed in `git diff a54d943 7313cc7`, so they still hold. They cover the `LiveRead::start` doc; the `LatestN` row and `latest_n_live`'s doc, which name both cases (a clock set back; on PostgreSQL, a store clock behind the database's); the PostgreSQL test that refuses `dc5b3bb`'s position, and the deadline on its wait; and the module doc of `reported_start_tests.rs`, which agrees with `start_live`. The eighth pass checked these statements, and they are unchanged: `GO-FINDINGS.md` 32 and 33, `PLAN.md` 94's record, `MAPPING.md:256`, and `TIDY.md` item 17. The slice departs from Go in one way: a live `LatestN` stream reads on from its reported start. The rows record this, and the founder has kept it.

## Observations that change no behaviour

- The R1 rows in `MAPPING.md` are still `proposed`. The relayed answers approve the `PROTOCOL.md` text and settle items 1 and 13, but they do not say the rows are approved.
- The `refused!` runner tests check only the first case each runner runs. `TIDY.md` item 17 records this for a later slice.
