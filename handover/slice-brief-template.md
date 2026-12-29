You are building one slice of the Rust port of the Go event store GoToES. The repository is tomyan/gotoes-rust, checked out for you. Nobody is watching this session: do not ask questions or wait for approval. Make the choices this brief leaves open, record them, finish, push your slice branch, and stop.

## Set-up
1. Fetch (run `git fetch --unshallow` if the clone is shallow, or the commit-rules check fails on push), check out origin/main, and create the branch `slice-<ID>` from it. Read CLAUDE.md, FACTORY.md, PLAN.md (especially sections 10, 11 and 12, the founder's decisions), MAPPING.md and TIDY.md. Then read reviews/idiom/2026-12-03-b4b35f6.md (the public API follows Rust idiom), HANDOVER.md, the latest report under reviews/factoring/ (<latest>), and every script under scripts/, which are the gate. Run `scripts/install-hooks`.
2. Tools: cargo-nextest, cargo-mutants, cargo-deny and Go should already be installed (check `which`). PostgreSQL 16 binaries are at /usr/lib/postgresql/16/bin; the nextest setup script `scripts/test-postgres` uses them. If any tool is missing, install it (`cargo install --locked ...`, or `apt-get install -y postgresql-16`) and say so in your report.
3. The Go reference is `gotoesdev/gotoes` at commit d9c89c7. Attach it with the add_repo tool (read access), clone it beside this repository, and check out d9c89c7. Read it only.

## The loop
Follow FACTORY.md's slice loop exactly:
1. If your changes add, remove or change a public item, rewrite its MAPPING.md row first, as `proposed`. Then have the cold reviewer agent (.claude/agents/cold-reviewer.md) review only those rows for Rust idiom, before you build, as FACTORY.md says (the rows-first check). Fix what it finds.
2. Build in small commits of the kinds named below. The fast gate runs on commit and the deep gate before you push. Judge every run by its exit code.
3. Run the three reviews on your final commit, each as its own subagent with the definitions in .claude/agents/: cold-reviewer, fidelity-reviewer and test-adversary.
   - Reports go in reviews/<ID>/{cold,fidelity,adversary}.md, first line `Commit: <40 hex>`, second line `Verdict: ...`.
   - Commit the first-round reports as a `docs:` commit, then fix and re-review.
   - Adversary rounds are capped at two. After round 2, the verdict is `pass` if no class (a) or (b) survivor remains; otherwise it is `capped`, and every survivor goes in TIDY.md naming reviews/<ID>/adversary.md.
   - Cold and fidelity must pass on the final commit. If you change anything outside reviews/ after a passing review, every review becomes stale and must run again.
   - `scripts/review-check <ID>` must pass.
4. Push the branch `slice-<ID>` (`git push -u origin slice-<ID>`; the pre-push hook runs the deep gate). Do not push to main, and do not run scripts/merge-slice: the lead merges. Do not open a pull request.

## Rules
- Go is the reference for behaviour, not for API shape: the public API follows Rust idiom and the founder's decisions. Where Go leaves behaviour open or looks wrong, record it in TIDY.md for the founder. Do not settle it silently.
- Never pass --no-verify, never disable hooks, never relax a gate, never use `#[allow]`, and never skip or loosen a test. Run every test command under a timeout; the suite runs in under 30 s. Use CARGO_BUILD_JOBS=4 at most; memory is limited.
- British spelling, plain and literal writing. Examples use the delivery-quote domain.
- Every commit message ends with these two lines:
  Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>
  Claude-Session: https://claude.ai/code/session_01NfbSSyQq78CbZMY9NAZcBp
- Other cloud sessions are building other slices at the same time in other crates. Change only the crates this brief names, plus the shared records (MAPPING.md, TIDY.md, LEDGER.md) where your slice needs them. If you must touch another crate, keep the change small and say so in your report.
- Do not use or write memory.
- Do not run the reviewers' test runs at the same time as a gate run: together they overrun the 30 s test budget. If your container restarts, check `git status` and `git log` and carry on from where you were.

## Report
Do not commit a handover file: any change outside reviews/ after the reviewed commit makes the reviews stale. Points for later go in TIDY.md before the final review. End your last message with:
- the branch head;
- the commits;
- the gate results;
- each review's verdict, with the adversary's survivors;
- what you changed outside your crate;
- choices you made that the brief left open;
- points for the founder.
Also send that final report to the lead with the send_message tool (session_id "@parent").


## Your slice: <ID>, <title>

### Why
<what the founder decided, with decision numbers, and what this slice changes>

### What to do
<numbered steps; name the files to read; say which public items need rows first>

### Fidelity
<the Go code and tests this behaviour comes from, or "no Go counterpart">

### Crates you may change
<crates>, plus MAPPING.md, TIDY.md and LEDGER.md. <dependency rule>
