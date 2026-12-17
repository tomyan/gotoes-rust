Commit: b8c3f75804d5f67577510b82fb5f69d89db86bed
Verdict: pass

Second confirm pass of the rows-first review (founder decision 24) of slice Q1. Reviewed: `git diff 182b159 b8c3f75 -- MAPPING.md TIDY.md`, on top of the rows as confirmed at 182b159d6ae036e217f7dfe7bbb756ab73eebbbd. Line numbers are of `MAPPING.md` at b8c3f75. No code exists yet; `scripts/check` was not run.

## Earlier findings, checked at b8c3f75

First round (8eb8f1a551f546924693f83667609a3fe8fc0b8c), findings 1 to 5: fixed at 182b159, as the first confirm pass found. b8c3f75 changes nothing they rest on.

Confirm pass (182b159), finding A, a resumed `latest_n` query under a filter/map: **fixed.**
- Line 223 now claims that the client's count of what remains is the server's only "for a query with `limit`". It says that for `latest_n` under a filter/map the counts do not agree, and points to `TIDY.md` "2026-12-17, slice Q1" item 6.
- Item 6 now records the effect: the window is resolved before the filter/map, and the resume's n − r is counted after it, so the resumed query can yield appended events and more than the original. The rows follow decision 87's formula. Item 6 gives the founder two options, (a) accept or (b) count `latest_n` after the filter/map, which changes Go's reading, and recommends (a).
- The choice is left to the founder, not settled by the rows.

## Findings

None that changes behaviour, public API or the truth of a row.

One wording slip in `TIDY.md` item 6 (not a row, so it does not change the verdict): "though more than k events of the latest n did not pass the filter/map" should read "though n − k events of the latest n did not pass the filter/map". It is n − k events that are left out, not more than k. The author may correct it with the next edit to the entry.
