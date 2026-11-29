Commit: 016e6c247a23e16ac122ed843daabd23e8c51548
Verdict: pass

This is the second confirm pass of the cold review of slice A7, at 016e6c2.
Base is 026bc3d (main). Go reference: gotoesdev/gotoes at 9bdd029. The
previous passes were at 7a98ba2 (fail) and 5e0a367 (pass).

`scripts/check full` (CARGO_TARGET_DIR unset) exited 0. It ran on the
checkout's HEAD, dd09226, which differs from 016e6c2 only under `reviews/A7/`.

## Earlier finding

### 1. Conflict markers in `golden/gen/main.go`: still fixed

`golden/gen/main.go` is unchanged since 5e0a367. At 5e0a367 I ran it as
committed against Go 9bdd029: it built, and all seven golden files it wrote
were byte-for-byte equal to the committed ones. `git diff 5e0a367 016e6c2`
touches nothing under `golden/`.

## Changes since 5e0a367 outside `reviews/`

Only `crates/gotoes/src/generated_tests.rs` changed, and it holds only tests.
No library code, public item, MAPPING.md row or record file changed.

- The alphabet gains seven characters: U+FEFF, U+00A0, U+00AD, U+200B,
  U+2028, U+0085 and U+0301. The comment above `alphabet()` names the same
  seven, as a byte-order mark, a no-break space, a soft hyphen, a zero-width
  space, a line separator, NEL and a combining acute accent. Seven are added
  and seven are named, and each name matches its code point.
- The generator test's separate `assert!`s become one list of samples. The
  list keeps every earlier sample: `ok`, `closed`, `failed\r`, `\tok`,
  `hole.open`, `"ok`, `o\u{1b}k`, `closed\u{7f}` and the empty string. The old
  `empty > 0` count over `first` is now `""` in `distinct`. `distinct` is
  built from `first`, so the condition is the same. Two samples are new:
  `\u{feff}ok` and `ok\u{a0}`. Nothing that was checked before is lost.

## Rechecked

Nothing in `crates/gotoes/src/` outside `generated_tests.rs` changed since
5e0a367, so the earlier conclusions stand:

- the behaviour against Go,
- the public items against the A7 rows of MAPPING.md and the two surface
  records,
- the merges with A6,
- the split of `tests/public_api.rs`.

No findings.
