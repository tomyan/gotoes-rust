Commit: 434a8ee22fafd02cb64761d83b17b2715669ff75
Verdict: pass

Confirm pass, rows review (founder decision 24) of slice I3's proposed `MAPPING.md` rows, at 434a8ee. The earlier pass was at 1c84f9e (fail, findings 1 to 9). I read `git diff 1c84f9e 434a8ee -- MAPPING.md TIDY.md` against Go at d9c89c7 (`sse/handler.go`, `sse/config.go`, `sse/query_options.go`, `internal/store/query_options.go`, `postgresstore/store.go`, `authorise/client.go`). No code is built at this commit, so the gate was not run. The uncommitted work in progress under `crates/gotoes-server` was not reviewed. As instructed, a finding counts as answered when it is recorded for the founder; it need not be settled.

## Earlier findings

1. **Answered.** The `StreamRequestError` row now calls 500 "the lead's proposal, for the founder to decide". `TIDY.md` "2026-12-05, slice I3" item 1 gives Go's behaviour: 200, then a close with `stream_error` (`sse/handler.go`, `postgresstore/store.go:184`). It lists the alternatives: 403 (Go's status for an error from `QueryEventsWithError`, `sse/handler.go:61-65`), 400, or a refusal when the settings are built.
2. **Answered.** The entry exists, and the rows now cite it by item number.
3. **Answered.** The row now says the type holds every refusal made before streaming, whether the request is at fault or the configuration is, and that `status` tells them apart. The name `StreamRequestError` (a refusal of a stream request) agrees with that statement.
4. **Answered.** The `stream_options` row now says the historical refusal comes before narrowing (Go: 400) and read authorisation (Go: 403, `sse/handler.go:50-65`), so a request Go answers 400 or 403 is answered 500. Item 2 of the `TIDY.md` entry puts the order to the founder.
5. **Answered.** The §9 wait row and the `RequestLimits` row both say that a cap below 5 s lowers the default, and that whether such a cap is allowed is open (`TIDY.md` item 3).
6. **Resolved.** The enum is `ObservationKind`, and `Observation::kind` is typed with it.
7. **Resolved.** `gotoes_server::Error` derives `Debug, Clone, PartialEq, Eq`. Both variant types derive all four (`StreamRequestError`, and `ZeroDurationError`, whose derives also include `Copy`), so the derive is possible.
8. **Answered.** The `event_frame` row records the departure from S-4 and the lead's reason. `TIDY.md` item 4 puts it to the founder, as decision 22 requires.
9. **Resolved.** `stream_options` takes `Option<&http::HeaderValue>`. A value that `to_str` refuses is `LastEventIdNotText`: 400, with Go's text `invalid Last-Event-ID`, which is what Go's `ParseInt` produces for such bytes. `HeaderValue::to_str` accepts a tab, which is not visible ASCII, but `Seq::from_str` then refuses it as `InvalidLastEventId`, with the same status and text, so the outcome matches Go. The row gives a sound reason for not carrying `ToStrError`: it is neither `Clone` nor `PartialEq`. It also states which golden cases a `HeaderValue` cannot hold (a line feed or a NUL).

## New findings

None. `TIDY.md` item 5, the Go finding that `NewHandler`'s `validateQueryOptions` runs before `Stream` is set, matches `sse/config.go:51` and `:98-103`.
