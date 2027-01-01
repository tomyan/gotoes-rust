Commit: 443ffd2620fa82f117b7bbe490c8626878e6cf7e
Verdict: pass

Cold review of slice T25, round 2 (confirmation), at 443ffd26. Round 1 was at ba604ec8 (verdict fail, three findings). This round is read only: I ran no gate. The gate output supplied, `/tmp/claude-0/s/336098285453/scratchpad/deep2.log` (`scripts/check deep`), ends "deep gate passed", and the caller reports exit 0.

## Round-1 findings

1. **`crates/gotoes-sqlite/src/reads_tests.rs` header, half-reflowed.** Fixed in 13f1a00b. Lines 1-6 are now one paragraph, filled to width with no short line in the middle. So the claim at `TIDY.md` "Done in slice T25", item 6 ("Entries 9, 10 and 11 (findings 182 to 184). Done outside `common/` and the Durable Object crate.") is now true for this item.
2. **`crates/gotoes-localstore/src/lib.rs:7-8`, half-reflowed.** Fixed in e3fa6f31. Lines 4-9 are one paragraph filled to width, and the wording has not changed.
3. **`FACTORY.md` cargo-mutants version wording.** Fixed in 443ffd26. The text now says "cargo-mutants (measured with 27.1.0 on 2027-01-01; CI installs the latest release)". That is true: `.github/workflows/ci.yml:55` and `:74` install `cargo-mutants` with no version.

## The merge resolution in FACTORY.md (e3efe176)

Against `origin/main` (cf11546e, an ancestor of HEAD), `git diff --word-diff origin/main HEAD -- FACTORY.md` changes only T25's parts of the mutation gate paragraph:
- the sentence that said own-package testing "was measured ... and was not adopted" is replaced by the finding-175 correction, with the old claim quoted for the record;
- the finding-176 measurement block and its table are added after the paragraph.

DO3's text in the same paragraph is unchanged, byte for byte:
- exclusions (a) and (b);
- "The functions in (b) run in workerd in the workers stage since slice DO3 ...";
- the 37-mutant measurement;
- the test Worker's `exclude_re` and its 209 mutants.

DO3's amended list of the gate's own files (`package.json`, `package-lock.json`) is kept. Nothing in DO3's text was lost or duplicated.

## The rest of the slice's own changes since round 1

- **`crates/gotoes-testkit/src/helpers/tests.rs:59-74`, the new self-waking test (13f1a00b).** The future calls `wake_by_ref` and returns `Pending` on its first poll, and `Ready` on any later poll. `ready_now` polls with `Waker::noop()`, so the wake does nothing and the expected panic comes. A `ready_now` that polled again after a wake would get `Ready` and not panic, so `#[should_panic]` would fail. The comment states what the test does.
- **`TIDY.md`, the new item 3 (the adversary's L6, 443ffd26) and the renumbering of the "done" items from 3-5 to 4-6.**
  - The description matches the code. `keep.rs:41-42` reads `connected_at` after `reconnect` returns, and no test moves the clock while an attempt is in progress.
  - The item is filed as a deferral, with no change to library code.
  - The renumbered items keep their text.
- **Files outside the slice.** The slice's own changes against the merged main (`git diff origin/main HEAD --stat`) touch no file under `crates/gotoes-durableobject`, `crates/gotoes-sqlite/src/common/`, `scripts/`, `.cargo/` or `.github/`.

Everything else found correct in round 1 is unchanged since ba604ec8, apart from the merged DO3 files:
- `ready_now` against its row, with `public-items.txt` and `public-surface.txt` updated;
- the `.now()` rewrites;
- the fixture move (finding 184);
- the deleted erasure tests (finding 183);
- the listener test (finding 174).

## Findings

None.
