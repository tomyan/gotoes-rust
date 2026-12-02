Commit: b99b9cedfb3ddfbec7d9aa2c437f17183890c1dd
Verdict: pass

# Test adversary, slice R1, round 2

Round 2 reviews b99b9cedfb3ddfbec7d9aa2c437f17183890c1dd. It is the round-1
commit 0834031da63b64110728dfaadc4dc210b25a14a1 with only the commit message
amended: `git diff 0834031 b99b9ce` is empty, both commits have tree
6b487a7c27428f625b399d7bec6fa5fef938c4e4, and both have parent
c2b67a70ef64ab7d33f7e7753df8bdff149af770. The code and tests are the same, so
the round-1 attempts and their results below apply to b99b9ce unchanged. I did
not rerun them.

## Round 1 findings (at 0834031, same tree)

I worked in a separate detached worktree at 0834031. Each wrong
implementation was applied by itself, then `cargo nextest run -p gotoes-postgres
--no-fail-fast` ran under `timeout 300`, then the tree was restored. The
baseline run was 311 tests, all passing. There were 27 attempts and the tests
refused every one. No variant of class (a), (b) or (c) passed.

Paths below are under `crates/gotoes-postgres/src/`. "Caught by" names one or
more of the failing tests, not all of them.

## The `%q` writer (`go_quote.rs`)

1. Range end made exclusive in the printability lookup.
   ```diff
   -  .any(|range| matches!(range, &[start, end] if start <= code && code <= end)),
   +  .any(|range| matches!(range, &[start, end] if start <= code && code < end)),
   ```
   Caught by `go_quote_tests::a_character_go_does_not_print_is_written_as_four_hex_digits_below_0x10000`, `checkpoint::tests::the_id_in_an_error_is_quoted_as_go_quotes_it`, `go_text::tests::every_golden_string_is_quoted_as_the_q_verb_quotes_it`.

2. Range start made exclusive (`start < code`).
   Caught by `schema_check::golden_tests::every_boundary_of_the_table_is_quoted_as_the_table_says`, `go_quote_tests::a_character_assigned_after_go_s_unicode_version_is_written_as_an_escape`.

3. `quote_char` uses `"` as its delimiter.
   ```diff
   -    push_escaped(&mut quoted, character, '\'');
   +    push_escaped(&mut quoted, character, '"');
   ```
   Caught by `go_quote_tests::a_single_quote_and_a_backslash_are_escaped_in_a_character_and_a_double_quote_is_not`, `golden_tests::every_byte_value_is_described_as_go_describes_it`.

4. Printable test placed before the delimiter test, so both quote marks are escaped in both forms.
   ```diff
   +  _ if is_print(code) && character != '\\' && character != '"' => quoted.push(character),
      _ if character == delimiter || character == '\\' => ...
   -  _ if is_print(code) => quoted.push(character),
   ```
   Caught by the same test as attempt 3, and by `table_name_tests::an_ascii_byte_is_described_as_its_character_and_any_other_as_its_hex_value`.

5. `quote` also escapes `'`.
   ```diff
   +  if character == '\'' { quoted.push_str("\\'"); continue; }
   ```
   Caught by `go_quote_tests::a_double_quote_and_a_backslash_are_escaped_in_a_string_and_a_single_quote_is_not`, `schema_check::golden_tests::a_string_is_quoted_as_go_s_percent_q_quotes_it`.

6. ASCII printable range made exclusive (`0x20..0x7e`), so `~` is escaped.
   Caught by `go_quote_tests::a_string_of_printable_characters_is_written_between_double_quotes`, `schema_check::golden_tests::a_string_is_quoted_as_go_s_percent_q_quotes_it`.

7. DEL (0x7F) counted as printable (`0x20..=0x7f`).
   Caught by `go_quote_tests::any_other_control_character_below_0x80_is_written_as_two_hex_digits`, `table_name_tests::an_ascii_byte_is_described_as_its_character_and_any_other_as_its_hex_value`.

8. The `\x` form extended to U+00FF (`'\u{00}'..='\u{ff}'`).
   Caught by `go_quote_tests::a_character_go_does_not_print_is_written_as_four_hex_digits_below_0x10000`, `checkpoint::tests::the_id_in_an_error_is_quoted_as_go_quotes_it`.

9. The `\u` form ends before U+FFFF (`'\u{80}'..'\u{ffff}'`).
   Caught by the four-hex-digit test above and `every_boundary_of_the_table_is_quoted_as_the_table_says`.

10. `\U` written with 6 digits, not 8.
    Caught by `go_quote_tests::a_character_go_does_not_print_is_written_as_eight_hex_digits_from_0x10000`, `every_boundary_of_the_table_is_quoted_as_the_table_says`.

11. Upper-case hex digits (`.map(|c| c.to_ascii_uppercase())`).
    Caught by `go_quote_tests::any_other_control_character_below_0x80_is_written_as_two_hex_digits`, `checkpoint::tests::the_id_in_an_error_is_quoted_as_go_quotes_it`.

12. No zero padding (`format!("{code:x}")`).
    Caught by the two-, four- and eight-digit tests in `go_quote_tests`.

13. The `\v` arm removed, so U+000B is written as `\x0b`.
    Caught by `go_quote_tests::the_seven_control_characters_go_names_are_written_by_name`, `schema_check::golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text`.

14. The `\a` arm removed. Caught by the same tests as attempt 13.

15. Lookup rewritten as a binary search that treats an odd `partition_point` as inside a range. This misses a code point equal to a range start.
    ```diff
    -  _ => !NOT_PRINTABLE.chunks_exact(2).any(...),
    +  _ => NOT_PRINTABLE.partition_point(|&bound| bound < code) % 2 == 0,
    ```
    Caught by `every_boundary_of_the_table_is_quoted_as_the_table_says`, `go_quote_tests::a_character_assigned_after_go_s_unicode_version_is_written_as_an_escape`.

16. Printability from Rust's char predicates, with the table cut to its first 500 ranges.
    Caught by `go_quote_tests::a_character_go_does_not_print_is_written_as_eight_hex_digits_from_0x10000`, `schema_check::golden_tests::a_string_is_quoted_as_go_s_percent_q_quotes_it`.

## Callers' use of the writer

17. `checkpoint.rs` `malformed_checkpoint`: `quote(id)` replaced by `format!("{id:?}")`.
    Caught by `checkpoint::tests::every_golden_stored_checkpoint_is_read_as_go_reads_it`.

18. `malformed_checkpoint`: `quote(id)` replaced by `format!("\"{id}\"")`, with no escaping.
    Caught by the same test as attempt 17.

19. `mismatched_checkpoint`: `quote(id)` replaced by `format!("{id:?}")`.
    Caught by `checkpoint::tests::the_id_in_an_error_is_quoted_as_go_quotes_it` and the golden checkpoint test.

20. `table_name.rs` `InvalidByte`: `quote(table_name)` replaced by `format!("{table_name:?}")`.
    Caught by `golden_tests::validation_accepts_what_go_accepts_and_refuses_with_gos_text`.

21. `InvalidByte`: `quote(table_name)` replaced by `format!("\"{table_name}\"")`.
    Caught by the same test as attempt 20.

22. `schema_check.rs` default difference: `quote(..)` replaced by `format!("{:?}", ..)`.
    Caught by `schema_check::golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text`, `the_differences_are_the_sentences_of_go_s_error_in_its_order`.

I did not try replacing `quote(table_name)` or `quote(longest)` in
`DerivedNameTooLong` with plain wrapping. Validation refuses every non-identifier
byte before the length is checked, so that text is only reached with
`[a-z0-9_]` names, where plain wrapping gives the same output. Such a variant
is an equivalent program, not a wrong one.

## `schema_check` use of `crate::schema`

23. Constraints named with `index_name`.
    Caught by `schema_check::tests::given_a_table_that_differs_from_apply_schema_then_the_error_names_the_table_and_every_difference` and seven other tests.

24. Index names built for a fixed table name (`index_name("events", ..)`), ignoring the argument.
    Caught by `schema_check::catalogue_tests::given_the_rows_of_a_table_of_another_name_then_every_index_and_constraint_is_missing` and others.

25. Retired-column check moved after the index checks, so the sentences are out of Go's order.
    Caught by `schema_check::golden_tests::every_catalogue_gets_go_s_result_or_go_s_error_text`, `the_differences_are_the_sentences_of_go_s_error_in_its_order`.

26. Retired column reported only when the table has more columns than defined. The check is missed when a defined column is also missing.
    ```diff
    -  if self.columns.contains_key(name) {
    +  if self.columns.contains_key(name) && self.columns.len() > EVENT_COLUMNS.len() {
    ```
    Caught by `schema_check::tests::given_the_shapes_the_migrations_handle_then_the_table_is_refused` only.

27. `schema.rs` `constraint_name` drops `unique_` from the suffix.
    Caught by `golden_tests::the_schema_text_is_gos_byte_for_byte`, `table_name_tests::the_derived_identifiers_are_the_schema_index_and_constraint_names`, `schema_check::tests::given_a_table_of_the_old_sql_file_shape_then_the_error_names_every_difference`.

## Class (c) variants that passed

None.

## Notes

- `quote_char` has no golden cases outside ASCII. Its non-ASCII behaviour is
  pinned by the hand-written cases in `go_quote_tests` (U+0080 to U+10FFFF and
  U+1C89). It shares `push_escaped` with `quote`, which the golden boundary
  test covers, so no wrong variant of it got through.
- Attempt 26 is refused by a single hand-written test. The golden cases that
  name the retired column all have it next to a full set of defined columns.
