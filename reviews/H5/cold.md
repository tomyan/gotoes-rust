Commit: 4164c50811eefd1a285e8bca74307c308f935c6a
Verdict: pass

Confirm pass of slice H5's cold review, at `4164c50` (changes since the
first round: `git diff a8b3909 4164c50 -- . ':!reviews'`, commits `92a85ac`
test and `4164c50` docs).

Gate: `scripts/check full` in a fresh scratch worktree at `4164c50`, with
its own `CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`: exit 0 ("full gate
passed"). No docker build was run.

Earlier findings (round 1, at `a8b3909`):

1. `MAPPING.md` H5's row said each sequence of bytes that is not UTF-8 is
   replaced by one U+FFFD. Fixed: `MAPPING.md:508` now says "its bytes that
   are not UTF-8 replaced by U+FFFD as `OsStr::to_string_lossy` replaces
   them". That is what `address.rs:94` does (`value.to_string_lossy()`),
   and it no longer states a count that is false for `\xff\xff`.
2. `deploy/README.md` said the ignore file keeps the build context to what
   the build needs, which was not true. Fixed:
   `deploy/Dockerfile.dockerignore` is now an allow-list (`*`, then
   `!Cargo.toml`, `!Cargo.lock`, `!rust-toolchain.toml`, `!crates`, and
   `crates/*/target` left out again). That is enough for the build:
   `Cargo.toml` has `members = ["crates/*"]`, `.cargo/` holds only
   `mutants.toml`, and no library code reads a file outside `crates/`. The
   README sentence (`deploy/README.md:47`) now names those four entries.
   `TIDY.md` H5 item 6 records a `--no-cache` rebuild and run with the new
   ignore file. I did not run it (as instructed).

New in `92a85ac` (`crates/gotoes-dev-server/tests/refusal.rs:65-127`):
binary tests for the empty value against a non-loopback and a loopback
address (exit 2, the refusal with `""`), for a value that is not UTF-8
(exit 2, `"every-caller\u{fffd}"`), and for `every-caller` with a
non-loopback address already in use (exit 1, one line, `cannot listen on`,
no warning). Each one checks a sentence of H5's row and matches the code
(`address.rs:88-96`, `main.rs:157-160`: the warning is written only after a
successful bind). They pass in the gate.

No finding remains open.
