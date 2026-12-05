Commit: 0fe3d73962bd66ad01b9c17b4a3652aea9a198ea
Verdict: pass

Rows-first review of slice D1b (founder decision 24). Base 0fe3d73~1. Go
reference gotoesdev/gotoes d9c89c7 (`projection/writer.go:117-131`, `RollupID`).
The only change is the notes column of the `RollupID` /
`gotoes_projection::rollup_id` row (MAPPING.md:907). The signature column is
unchanged, so no public item changes. The gate was not run, because no code
has been built.

## Claims checked

- Decision 51: PLAN.md:247 records that the founder chose `sha2` on 2026-12-05,
  that `gotoes-projection` depends on it, and that the private `sha256.rs` is
  deleted while the rollup-ID tests against Go are kept. The row says the same.
  TIDY.md:631 still lists item 1 as open. Close it when the slice is built.
- Go behaviour: `RollupID` is `"rollup-" + hex.EncodeToString(sha256.Sum256(json.Marshal(identity)))`.
  The choice of SHA-256 implementation changes no behaviour. Hex is lower case
  in Go too.
- Shortest identity is 61 bytes:
  `{"projection":"","version":1,"owner":"","through_sequence":0}`. `version`
  is a `NonZeroU32`, so at least one digit, and `None` is written as 0. I
  counted it and checked it with Python's compact `json.dumps`, which gives 61.
  So the 55/56 one-block padding boundary cannot be reached, as the row says.
- Padding boundaries: the block count of SHA-256 changes between message
  lengths 55/56, 119/120 and 183/184. The input fills whole blocks at 64, 128
  and 192. Every length the row lists is 61 or more. Each can be reached by
  lengthening `projection` or `owner`, one byte per ASCII character.
- Cargo.lock: there is one `sha2` package, version 0.11.3 (Cargo.lock:832-840),
  and `digest` is 0.11.3. `postgres-protocol` 0.6.12 depends on `sha2`
  (Cargo.lock:699). Its manifest requires `sha2 = "0.11"` with default
  features, and `cargo tree -i sha2` shows the path
  `gotoes-postgres -> tokio-postgres -> postgres-protocol -> sha2`.
  `tokio-postgres` is a dependency of `gotoes-postgres` that is not optional
  (crates/gotoes-postgres/Cargo.toml:29). So the workspace already builds
  `sha2` 0.11.3 with `cfg-if`, `cpufeatures` and `digest`.
- Items 2 and 3: the row settles no behaviour that Go leaves open, and adds no
  public item. Item 4 (idiom): no signature changes. The SHA-256 is private and
  is not exposed through the API.

## Observations (not findings)

1. "so it adds no new code to the build" holds for the workspace's build. It
   does not hold for a crate that depends on `gotoes-projection` without
   `gotoes-postgres`: that crate now compiles `sha2`, `digest`, `cpufeatures`
   and their dependencies. The crates are `publish = false`, so this does not
   change the verdict. "to the workspace's build" would be exact.
2. When building, declare `sha2 = "0.11"` (or `"0.11.3"`), keeping the
   default features as `postgres-protocol` does. That keeps the claim
   "at the version already in Cargo.lock" true and leaves one `sha2` in the
   lock.
