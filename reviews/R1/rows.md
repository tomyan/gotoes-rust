Commit: 19c0868e3816dc91003c327e835a2fa35c081c70
Verdict: pass

Second confirm pass of the rows review of slice R1 (founder decision 24), at `19c0868`, on `git diff aebdd0f 19c0868 -- MAPPING.md TIDY.md`. I read the rows and `TIDY.md` from the commit and ran no build or tests, as asked. Earlier passes: `c90149394b79abe37245bb20cfdb696f143f7b20` (fail, four findings) and `aebdd0f0462f7bd1b18b32c2222d39518820ba0a` (fail, one finding; the four earlier findings dealt with).

## Earlier findings

- First pass, findings 1, 2 and 4 (the client's `start_time` for `Start::Time`; `start_after` of `LatestOfSchemaType` giving two answers; an interval reaching before year 0): fixed at `aebdd0f`, and unchanged by this commit apart from the clause below.
- First pass, finding 3 (`TIDY.md` "2026-12-23, slice R1" item 1, for the founder): still recorded and cited by the rows. One condition stands: the founder's answer on item 1, and the founder's approval of the proposed `PROTOCOL.md` text, are needed before the slice lands.
- Second pass, finding 1 (the proposed `PROTOCOL.md` text contradicted itself): fixed. The section 7 **Client** parenthesis is now one text and names `from_time` and `from_interval_ms` queries. It now agrees with the client's `from_time` row (the time read replaces the request's start in every request the stream sends after) and with the proposed section 6 cut-off text. The section 12 entry Q4 now says that the start frame and start line of both time starts carry the time the store compares with, and that a time before year 0 is written as `0000-01-01T00:00:00Z`.
- Second pass, not-blocking note (the client's year-0 time): fixed. The client row now says `start_time` is "year 0 where the store's time is earlier, which selects the same events". That agrees with the stream route row, the historical route row and `TIDY.md` item 5.

## Findings

None.
