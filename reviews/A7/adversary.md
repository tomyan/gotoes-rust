Commit: 61a8b96411b375075abcf85fadd036f170052cb2
Verdict: fail

# Test adversary, slice A7 (store health types, reserved-key rule)

Base f599af3dae74907e4470c46695df016bf6da28a6. Each attempt was applied in a
scratch work tree, formatted with `cargo fmt --all`, then judged by
`cargo nextest run --workspace --all-targets` and `scripts/check full`. An
attempt is caught when either refuses it. The unchanged commit passes both.
33 attempts: 15 caught, 2 were not wrong (noted), 1 falls under the bound
exception, 15 passed.

No class (a) implementation passed. The verdict is `fail` under the pass
rule because one class (b) and several class (c) implementations passed.

## Passed: class (b)

### B1. The unknown-name errors quote with `escape_default`, not `Debug`

    -        write!(formatter, "unknown health state {:?}", self.name)
    +        write!(formatter, "unknown health state \"{}\"", self.name.escape_default())
    -        write!(formatter, "unknown health condition {:?}", self.name)
    +        write!(formatter, "unknown health condition \"{}\"", self.name.escape_default())

Not caught. The tests' only names with anything to escape are `a"b\n`, for
which the two agree. They differ for an apostrophe (`d'accord` is written
`d\'accord`) and for every non-ASCII character (`défaut` is written
`d\u{e9}faut`). MAPPING.md says the string is quoted "as Rust's `Debug`
quotes it". Class (b): a plausible way to write the quoting, wrong only for
refused names holding an apostrophe or non-ASCII text.

Test needed: in both `given_an_unknown_..._then_the_error_names_the_string`
tests, a name with an apostrophe and a non-ASCII letter, for example
`UnknownHealthState { name: "d'été".into() }.to_string() ==
r#"unknown health state "d'été""#`.

## Passed: class (c)

### C1. `HealthReporter` gains a method with a default body

    +    /// Whether the store is serving correctly.
    +    fn is_healthy(&self) -> bool {
    +        self.health().reasons.is_empty()
    +    }

Not caught: `scripts/public-surface` records lines that hold `pub`, begin
`#[derive(` or begin `impl`; a trait's methods are none of these, so the
public surface grew with no change to `public-surface.txt`. Changes to the
existing method are caught by compilation of the tests (`&mut self`,
`where Self: Sized`, `where Self: Send + Sync`, `where Self: 'static` were
all refused). Needed: not a test; `scripts/public-surface` should record the
lines of a `pub trait`'s body (its `fn`, `type` and `const` lines).

### C2. `#[doc(hidden)]` on `HealthReporter`

    +#[doc(hidden)]
     pub trait HealthReporter {

Not caught; the trait disappears from the documentation. The same gap in
`scripts/public-surface`: attributes other than `derive` on a public item
are not recorded. (`#[non_exhaustive]` on `HealthState`, `HealthCondition`,
`Health`, `HealthReason` and `UnknownHealthCondition` was caught, by
`tests/public_api.rs` failing to compile. On `ReservedKeyError` it changes
nothing, its fields being private.) Needed: record attribute lines of public
items in the surface file.

## Passed: class (c), faulty for one specific input only (three examples)

No finite list of examples refuses every variant of this kind. One property
test per rule would refuse the family: for any generated string that is not
one of the names, `parse` is `Err` whose `name` is that string; for any
generated pair other than the two reserved keys, `refuse_reserved_key` is
`Ok(())`, the generator weighted towards a reserved value with characters
added, removed or replaced.

### S1. Parsing accepts a name followed by CR LF

    -        let known = Self::ALL.into_iter().find(|state| state.as_str() == name);
    +        let known = Self::ALL.into_iter().find(|state| state.as_str() == name.trim_end_matches("\r\n"));
    (and the same for HealthCondition)

Not caught: the near misses hold a space before and after, `\n` and `\0`
after, and no `\r`, no tab, no `\n` before. Adding `"{name}\r\n"`,
`"{name}\t"`, `"\t{name}"` and `"\n{name}"` to `near_misses` refuses this
one and its relatives.

### S2. A tab around the namespace is still `system`

    -    if namespace != RESERVED_NAMESPACE {
    +    if namespace.trim_matches('\t') != RESERVED_NAMESPACE {

Not caught: neither Go's 26 values nor the near misses hold a tab. This one
refuses a key Go accepts. Adding `"\tsystem"`, `"system\t"`, `"system\r"`
(and the same for `watermark`) to the generator's values and to
`near_misses` refuses it.

### S3. A third reserved aggregate type

    -const RESERVED_AGGREGATE_TYPES: [&str; 2] = ["system", "watermark"];
    +const RESERVED_AGGREGATE_TYPES: [&str; 3] = ["system", "watermark", "checkpoint"];

Not caught: `checkpoint` is not among the 26 values. Only the property test
above refuses an arbitrary extra value.

Others of the same kind that passed and are not written out: a tab trimmed
from a name; a leading `\n` trimmed; double quotes stripped from a name;
`healthy` accepted for `ok`; dots accepted for underscores in a condition;
`\r` trimmed from the aggregate type; U+FF53 read as `s` in the namespace;
a namespace of six bytes beginning `sy` and ending `em` (`syntem`) taken for
`system` (the tests hold no value of the same length that differs other than
by case); `\r` removed from the name the error holds.

## Bound beyond every size the tests use (does not count)

    -            name: name.to_owned(),
    +            name: name.chars().take(64).collect(),

`UnknownHealthCondition.name` cut to 64 characters. The refused strings the
tests compare run from 0 to 60 characters, a range of sizes.

## Caught

| Attempt | Refused by |
|---|---|
| `name.trim()` before comparing a state | `given_a_string_near_a_state_when_parsed_then_it_is_refused_naming_it` |
| `eq_ignore_ascii_case` for conditions | `given_a_string_near_a_condition_...`, `given_a_name_that_is_not_a_conditions_string_...` |
| `Display` of a condition with `formatter.pad` | `given_each_condition_then_its_string_is_gos_and_parses_back_to_it` |
| strings of `PrimaryUnreachable` and `ReplicaUnreachable` swapped (display and parse both) | `given_each_condition_then_its_string_is_gos_...`, `given_the_strings_as_go_writes_them_...` |
| condition error says `unknown health state` | `given_an_unknown_condition_then_the_error_names_the_string` |
| `#[non_exhaustive]` on `HealthState`, `HealthCondition`, `Health`, `HealthReason`, `UnknownHealthCondition` (5 attempts) | compilation of `tests/public_api.rs` and the unit tests |
| `fn health(&self) -> Health where Self: 'static` / `Self: Sized` / `Self: Send + Sync` (3 attempts) | compilation of `tests/public_api.rs` (`health_of`, `&dyn HealthReporter`) |
| `ReservedKeyError::namespace` returns the aggregate type | `given_namespace_system_and_a_reserved_aggregate_type_...`, `public_api::given_a_reserved_key_...` |
| `#[must_use]` removed from `HealthCondition::as_str` | `scripts/check full`, lints stage (nextest alone passes) |

Read and not attempted because the gate refuses them by construction: a
changed field type, a changed derive, an added or removed `impl`, a changed
`pub fn` signature, a public field or constructor on `ReservedKeyError`
(each is a line of `public-surface.txt`); a missing or extra re-export
(`public-items.txt`, and `tests/public_api.rs` imports every item).

## Not wrong

- `ReservedKeyError`'s text written with `{:?}`: the same text for the two
  values the error can hold.
- `#[non_exhaustive]` on `ReservedKeyError`: no effect.

## Checked against the Go source

`golden/health.json` holds the seventeen constants of
`internal/health/health.go` with their strings, in declaration order.
`refuse_reserved_key` is the condition of `store.RefuseReservedKey`
(`internal/store/reserved_key.go`), and the error text is its format string.
