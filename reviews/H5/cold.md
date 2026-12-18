Commit: a8b3909d7b659736e456f14b758f6215924a513d
Verdict: fail

Cold review of slice H5 (`git diff bb90c39 a8b3909 -- . ':!reviews'`),
against `PLAN.md` decision 89, `MAPPING.md` "Off loopback with an explicit
opt-in (slice H5)" and the amended B1 and C3 rows, and `TIDY.md`
"2026-12-18, slice H5". Go at `d9c89c7` has no server binary, so there is
no Go behaviour to compare; the behaviour is the port's own under decision
89, and the author's choices (the form, the empty value refused, a wrong
value refusing a loopback address too, the images) are recorded for the
lead in `TIDY.md` H5 items 1 to 5.

Gate: `scripts/check full` in a scratch worktree at `a8b3909` with its own
`CARGO_TARGET_DIR` and `CARGO_BUILD_JOBS=4`: exit 0 ("full gate passed").
No docker build was run (as instructed).

What I checked and found to hold:

- `crates/gotoes-dev-server/src/address.rs:73-104`: the order is arguments
  (count, then parse), then the variable, then the address, as the row
  says. `None` is not trusted; only the exact `OsString` `every-caller` is;
  any other value, the empty value and a value that is not UTF-8 among
  them, is `UnknownTrust` with the lossy text, whatever the address. The
  `Display` texts (`address.rs:53-60`) match the row's sentences byte for
  byte, and `main.rs:69-75` prefixes `gotoes-dev-server: ` and exits 2.
- `address.rs:110-116` and `main.rs:157-160`: the warning is written after
  the bind and before the `listening on` line, names the bound address
  (port 0 resolved), and only for an address that is not loopback; a
  failed bind writes none. A non-loopback bound address can only be reached
  through the opt-in, so the warning's "and ... is set" is true.
- Tests: unit tests cover the name and value, every rejected value against
  a loopback and a non-loopback address, argument-first order, a value that
  is not UTF-8, and the warning; the binary tests cover exit 2 for a wrong
  value, the warning then `listening on` then an answered append on
  `0.0.0.0:0`, and no warning on loopback with and without the opt-in. The
  existing binary tests now remove the variable, so an ambient value cannot
  change them.
- `deploy/`: two stages, both base images pinned by digest; build toolchain
  1.97.0 matches `rust-toolchain.toml`; `--locked`; runs as `nonroot`
  (uid 65532); `ENV GOTOES_DEV_SERVER_TRUST=every-caller`, `EXPOSE 8080`,
  `CMD ["0.0.0.0:8080"]`; no `HEALTHCHECK`, with the reason (distroless has
  no shell or HTTP client). The workspace is `members = ["crates/*"]` and no
  library code uses `include_str!`/`include_bytes!` from the excluded
  directories, so the ignore file does not break the build. `compose.yaml`
  publishes `127.0.0.1:8080:8080` and sets `stop_grace_period: 30s`, which
  covers H4's 15 s + 5 s. The README says development only, no caller
  checked, publish on 127.0.0.1 only, nothing pushed to a registry, and its
  sample standard error matches the code.
- Idiom: no public library item is added; the binary's interface is an
  environment variable with a word value, recorded in the row. Nothing to
  report under item 4.

Findings:

1. `MAPPING.md:508` (H5's row, "Set to any other value"): "each sequence
   of bytes that is not UTF-8 replaced by one U+FFFD (`to_string_lossy`)"
   is not what `to_string_lossy` does. It writes one U+FFFD for each
   maximal ill-formed subpart, not one per run of bad bytes. I checked with
   rustc 1.97.0: `String::from_utf8_lossy(b"a\xff\xffb")` gives `"a��b"`
   (two U+FFFD for one run of two bytes that are not UTF-8), while
   `b"a\xe2\x82b"` gives `"a�b"`. The rows review (round 2) checked only
   the truncated-sequence case. The code (`address.rs:36-39,94`) is right;
   the row's statement is false for a value like `every-caller\xff\xff`.
   Fix: say the value is replaced as `to_string_lossy` replaces it (one
   U+FFFD per maximal ill-formed subsequence), or just "its bytes that are
   not UTF-8 replaced (`to_string_lossy`)", as B1's row says for the
   argument.

2. `deploy/README.md:46` ("`deploy/Dockerfile.dockerignore` keeps the build
   context to what the build needs") and `deploy/Dockerfile.dockerignore:1-3`:
   the ignore file leaves out `.git`, `target`, `mutants.out*`, `reviews`,
   `handover`, `docs`, `bench` and `golden`, but the context still has
   `scripts/`, `.github/`, `.claude/`, `.config/`, `deploy/` and the
   top-level `*.md` files, none of which the build uses. A `COPY . .` of a
   developer's checkout also takes any untracked local file there (for
   example `.claude/settings.local.json` or a `.env`) into the build
   stage's layer. Either the sentence should say "leaves out the largest
   directories the build does not use", or the ignore file should list
   what the build needs (`*` then `!Cargo.toml`, `!Cargo.lock`,
   `!rust-toolchain.toml`, `!crates`, and `!.cargo` if needed), which makes
   the sentence true.

No finding changes the binary's behaviour; both are statements that are
not true as written.
