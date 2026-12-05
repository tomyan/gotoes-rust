Commit: b71e9fbbc717287de301dd1b723e94853ce3a4b4
Verdict: pass

Second confirm pass of the cold review of slice C2, at b71e9fb. Earlier passes:
- 2c14824: pass;
- 5c3fc20: fail, finding F1.

Go reference: gotoesdev/gotoes d9c89c7.

Since 5c3fc20, the only change outside `reviews/` is one line of `TIDY.md`, "2026-12-05, slice C2", item 3 (`git diff 5c3fc20 b71e9fb -- . ':!reviews'`). No crate file changed, so the conclusions of the passes at 2c14824 and 5c3fc20 about the code, the tests and the public items still hold.

## Gate

`CARGO_BUILD_JOBS=4 timeout 1500 scripts/check full` at b71e9fb exited 0 ("full gate passed").

## Findings of the earlier passes

- **F1 (5c3fc20; `TIDY.md:389` cited `filter_map.go:65-67` for the `continue` of `filterMapStream.Next`): resolved.** The text now cites `filter_map.go:67-69`. At d9c89c7, `grep -n "continue\|if !include" authorise/filter_map.go` gives line 67 (`if !include {`) and line 68 (`continue`), and line 69 closes the block. The rest of the line is unchanged and still true.
- **Note (2c14824; unused `Infallible` import in the first example of `EventFilterMap`): resolved at 5c3fc20,** and unchanged since.
- **Note (2c14824; the documentation of `WriteIntent.schema_type`): unchanged.** It was a note, not a finding, and is left to the client slice.

No new finding.
