Commit: e0ee9855bd1f9e37555072f5e0808175d098b8a1
Verdict: pass

Confirm pass of the rows review (founder decision 24) of slice A2c. The first round failed 57181874 with nine findings. This pass checks each finding against e0ee9855 (`git diff 57181874 e0ee9855 -- MAPPING.md TIDY.md`). No code was reviewed; the gate was not run.

## Earlier findings

1. **`Decoded<T>` deriving `PartialEq, Eq`: fixed.** The row now derives `Debug, Clone` only, and says why: `Event` with its stored JSON has no `PartialEq`, because `Box<RawValue>` has none. That matches `crates/gotoes/src/event.rs:21` and serde_json's `raw.rs`.
2. **`EventSeqRef` returning a sequence as `i64`: fixed.** It gains `seq(self) -> Option<Seq>`, `None` below 1 (decisions 18 and 25). The row gives the reason the type keeps one number: it is the payload's stored JSON, which Go writes. `get()` is documented as the number as written. On the saturation of `new(usize)`: the row now says no caller can write a position that an event comes after. That is true. A batch is a `Vec` of non-zero-sized `EventParams`, so its length is at most `isize::MAX`, below `i64::MAX`. Any larger position is refused as out of bounds, as before, so the refusal is not approximated in a way that changes its outcome.
3. **No preparation path for an encoded payload: recorded, as the finding asked.** `TIDY.md`, "2026-12-05, slice A2c", item 1, sends it to the lead with a recommendation (a second constructor sharing `prepare`'s checks, designed with the protocol slice), citing `memorystore/append.go:53` and `postgresstore/append_statement.go:130`. The `PreparedEvent` row no longer tells a server to build one by hand: it states that this path is owed, and that the public fields are for a store's tests.
4. **A missing `TIDY.md` entry and ids that do not increase: fixed.** The entry exists. Ids made in one process within a millisecond now increase, process-wide, as Go's `ulid.Make()` makes them with its locked monotonic entropy. Overflow of the 80 bits draws a new random part where Go's `MustNew` panics. That is recorded as a difference in `TIDY.md`, item 4. The other two differences are items 2 and 3, and the row cites those numbers.
5. **`getrandom::Error` in the public API: fixed.** `IdRandom` holds `Arc<dyn std::error::Error + Send + Sync>`, and the row says why. The dependency row says `getrandom` takes its `std` feature for its error's `std::error::Error`.
6. **The JSON form of `EventSeqRef` versus the protocol: fixed.** The row now separates the payload's stored JSON from the protocol's wire form, which is the marker and position list of `PLAN.md` section 5. It also records that Go decodes `{}` and `null` as position 0, and that Rust refuses both under the event model's rules.
7. **When markers are drawn: fixed.** The row states that no marker is drawn before the check encoding has succeeded, as in Go's `copyAndResolvePayload` (`internal/store/append.go:91-105`).
8. **The texts of the three causes with no Go form: fixed.** The row states the texts of `IdTimeOutOfRange`, `IdRandom` and `ExpiryOutOfRange`, and how `T` is written.
9. **"Decoded" for Go's `PreparedEvent.Payload`: fixed** in both rows (`MAPPING.md:154` and `:442`). Both now say "the resolved copy of the caller's payload".

## New findings

None.

## Notes (no change asked)

- `IdTimeOutOfRange` says every time after 1970 that `OffsetDateTime` holds fits a ULID's 48 bits. That holds while the `time` crate's `large-dates` feature is off: 9999-12-31 is about 2.53e14 ms, below 2^48. The workspace does not enable `large-dates`, but feature unification could. The code should check the conversion rather than rely on the range, so that the cause is returned in either case.
- The `EventParams` note from round 1 still stands: `Option<String>` with `Some("")` meaning the default, as the row records.
