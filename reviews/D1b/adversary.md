Commit: ed1c94ca7edd80886b69f3631f9c1c6620a21626
Verdict: pass

# Slice D1b, test adversary, round 1

Base 758acdb6b28731cfc53da7a6bab90396564cab49. Go reference
`projection/writer.go` `RollupID` at d9c89c7: `json.Marshal` of the
identity struct, `sha256.Sum256`, `"rollup-" + hex.EncodeToString`.

What the slice changed: `rollup_id` takes its digest from `sha2::Sha256`
in place of the hand-written `sha256`, and the JSON identity moves into a
private `identity` function that the tests also call to check the input
length at each padding boundary.

Method: a detached worktree at the commit under the scratch directory;
each variant applied to `crates/gotoes-projection/src/rollup_id.rs` alone,
then `cargo nextest run --workspace --no-fail-fast` with
`CARGO_BUILD_JOBS=4` under `timeout 600`. Baseline: all tests pass. The
worktree has been removed and the original tree was not edited, apart from
writing this report.

## Attempts

Unless a line says otherwise, every edit is to `rollup_id`, and "all four"
means the four tests of `rollup_id::tests` (`ids_are_gos`,
`ids_of_strings_go_escapes_are_gos`, `ids_at_the_padding_boundaries_are_gos`,
`ids_at_the_padding_boundaries_with_escapes_are_gos`).

1. Upper-case hex. Killed by all four.
   ```diff
   -        let _ = write!(id, "{byte:02x}");
   +        let _ = write!(id, "{byte:02X}");
   ```
2. Hex without zero padding. Killed by all four.
   ```diff
   -        let _ = write!(id, "{byte:02x}");
   +        let _ = write!(id, "{byte:x}");
   ```
3. Digest of the JSON before Go's escapes (`identity` returns serde's
   output). Killed by `ids_of_strings_go_escapes_are_gos` and
   `ids_at_the_padding_boundaries_with_escapes_are_gos`.
   ```diff
   -    go_escaped(&json)
   +    json
   ```
4. `rollup_id` hashes serde's unescaped JSON while `identity` stays correct,
   so the length checks still pass. Killed by the same two tests as 3.
   ```diff
   -    let digest = Sha256::digest(identity(projection, version, owner, through_seq));
   +    let digest = Sha256::digest(serde_json::to_string(&Identity { projection, version, owner,
   +        through_sequence: through_seq.map_or(0, Seq::get) }).unwrap_or_default());
   ```
5. Last digest byte dropped. Killed by all four.
   ```diff
   -    for byte in digest {
   +    for byte in &digest[..31] {
   ```
6. Digest bytes in reverse order. Killed by all four.
   ```diff
   -    for byte in digest {
   +    for byte in digest.into_iter().rev() {
   ```
7. A newline after the identity, as `json.Encoder` writes it. Killed by
   all four.
   ```diff
   -    Sha256::digest(identity(projection, version, owner, through_seq))
   +    Sha256::digest(identity(projection, version, owner, through_seq) + "\n")
   ```
8. The wrong hash from the same crate, SHA-224. Killed by all four.
   ```diff
   -    Sha256::digest(
   +    sha2::Sha224::digest(
   ```
9. The wrong hash from the same crate, SHA-512/256 (same output length).
   Killed by all four.
   ```diff
   -    Sha256::digest(identity(...))
   +    sha2::Sha512_256::digest(identity(...))
   ```
10. Owner and projection swapped in the call to `identity`. Killed by all
    four.
    ```diff
    -    identity(projection, version, owner, through_seq)
    +    identity(owner, version, projection, through_seq)
    ```
11. Version ignored (always 1). Killed by `ids_are_gos`,
    `ids_of_strings_go_escapes_are_gos` and
    `writer::a_write_carries_the_configured_version`.
    ```diff
    -    identity(projection, version, owner, through_seq)
    +    identity(projection, NonZeroU32::MIN, owner, through_seq)
    ```
12. Sequence ignored in the call (`None` passed). Killed by all four and
    `loader::a_fast_load_starts_at_the_newer_rollup_and_both_are_kept`.
    ```diff
    -    identity(projection, version, owner, through_seq)
    +    identity(projection, version, owner, None)
    ```
13. Sequence ignored in `identity` (always 0). Killed by all four and the
    same loader test.
    ```diff
    -        through_sequence: through_seq.map_or(0, Seq::get),
    +        through_sequence: through_seq.map_or(0, |_| 0),
    ```
14. `None` written as -1 in place of Go's 0. Killed by `ids_are_gos`.
    ```diff
    -        through_sequence: through_seq.map_or(0, Seq::get),
    +        through_sequence: through_seq.map_or(-1, Seq::get),
    ```
15. Only the first 192 bytes of the identity hashed. Survived. Class (c);
    see below.
    ```diff
    -    let digest = Sha256::digest(identity(projection, version, owner, through_seq));
    +    let input = identity(projection, version, owner, through_seq);
    +    let digest = Sha256::digest(&input.as_bytes()[..input.len().min(192)]);
    ```

## Class (c) variants that passed

- Attempt 15, hashing only the first 192 bytes of the identity. With
  `Sha256::digest` taking the whole input, a cut-off requires a deliberate
  slice that has no counterpart in Go. Its only fault is also a bound
  beyond every size the tests use, and
  `ids_at_the_padding_boundaries_are_gos` covers a range of sizes (62 to
  192 bytes, either side of each block boundary), so the founder's rule of
  2026-11-29 does not count it against the slice. A test that would refuse it: one case
  with an identity longer than 192 bytes (for example, an owner of 200
  bytes, with Go's ID). The same edit at any larger cut-off would pass that
  test too.

## Result

No variant of class (a) or (b) passed. One class (c) variant passed
(attempt 15), and it is listed above.
