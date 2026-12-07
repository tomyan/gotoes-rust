Commit: b92c90468f503cdba0b785d8c4094580474d94fc
Verdict: pass

# Adversary review of slice T13, round 2

## Round 2: confirm pass at b92c904

Round 1 reviewed 34e420c and passed. Between 34e420c and b92c904 the only
change outside `reviews/` is b92c904, which edits two doc comments in
`crates/gotoes-testkit/src/contract/fault_tests.rs`: the comment on
`CASE_THREAD` and the comment on `quiet_case_panics`. It adds three lines.
`git diff 34e420c b92c904 -- crates` has no changed line that is not a
`///` comment, and `crates/gotoes` is identical between the two commits.
Neither comment holds a code block, and both are on private items in a
test module, so no doctest is added. The compiled code and the tests are
the same as at 34e420c.

How this was checked: each of the thirteen round-1 diffs below was taken
from this report and applied with `git apply --check` to a worktree at
b92c904. All thirteen apply. The six `equal_json` diffs apply unchanged.
The seven fault-test diffs apply three lines lower than their hunk headers
say, because of the three added comment lines; their content is
unchanged. Since the code each variant replaces is the same, and the tests
that ran against it are the same, the variants were not rebuilt or rerun:
the round-1 results below hold at b92c904. No new behaviour was added, so
no new variant was needed.

The round-1 text follows unchanged. Its line numbers in fault-test hunk
headers refer to 34e420c.

# Round 1, at 34e420c

Reviewed against base c5e285a in a separate worktree. Each variant was
applied to the commit, and `cargo nextest run` was run on the crate it
touches (`-p gotoes` for `equal_json`, `-p gotoes-testkit` for the fault
tests). The diffs are against the reviewed commit.

## 1. `equal_json`: the early return when the left text is refused

The tests assert every pair in both argument orders (`assert_equal_json`),
pair each refused text with itself and with `null`, and the table tests
compare every ordered pair of Go's texts. That covers each way the early
return can go wrong: left refused and right refused, left refused and right
accepted, and the reverse.

### E1: compare the raw bytes when the left is refused

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -170,10 +170,10 @@ pub fn idempotency_conflict_reason(
 ///   escapes that are not a pair, decode to U+FFFD.
 #[must_use]
 pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
-    let Some(left) = parse::document(left) else {
-        return false;
+    let Some(parsed) = parse::document(left) else {
+        return left == right;
     };
-    parse::document(right).is_some_and(|right| same_value(&left, &right))
+    parse::document(right).is_some_and(|right| same_value(&parsed, &right))
 }
 
 /// Compares two values node by node. `pending` holds the pairs of nodes
```

Caught by `idempotency::tests::given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself`,
`given_the_same_bytes_that_are_not_json_then_the_payload_differs`,
`given_values_nested_to_gos_limit_of_ten_thousand_then_one_level_more_is_refused`
and the table tests (16 failures).

### E2: true when both are refused

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -171,7 +171,7 @@ pub fn idempotency_conflict_reason(
 #[must_use]
 pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
     let Some(left) = parse::document(left) else {
-        return false;
+        return parse::document(right).is_none();
     };
     parse::document(right).is_some_and(|right| same_value(&left, &right))
 }
```

Caught by `given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself`,
`given_the_same_bytes_that_are_not_json_then_the_payload_differs` and the
table tests (16 failures).

### E3: true when only the left is refused

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -171,7 +171,7 @@ pub fn idempotency_conflict_reason(
 #[must_use]
 pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
     let Some(left) = parse::document(left) else {
-        return false;
+        return parse::document(right).is_some();
     };
     parse::document(right).is_some_and(|right| same_value(&left, &right))
 }
```

Caught by `given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself`,
`given_a_key_written_twice_then_the_last_value_is_the_one_compared` and the
table tests (13 failures).

### E4: check only the right; a refused left counts as equal

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -170,10 +170,10 @@ pub fn idempotency_conflict_reason(
 ///   escapes that are not a pair, decode to U+FFFD.
 #[must_use]
 pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
-    let Some(left) = parse::document(left) else {
+    let Some(right) = parse::document(right) else {
         return false;
     };
-    parse::document(right).is_some_and(|right| same_value(&left, &right))
+    parse::document(left).is_none_or(|left| same_value(&left, &right))
 }
 
 /// Compares two values node by node. `pending` holds the pairs of nodes
```

Caught by `given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself`
(the reversed order of `assert_equal_json(text, "null", false)`),
`given_a_key_written_twice_then_the_last_value_is_the_one_compared` and the
table tests (13 failures).

### E5: compare the bytes after trimming white space when the left is refused

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -170,10 +170,10 @@ pub fn idempotency_conflict_reason(
 ///   escapes that are not a pair, decode to U+FFFD.
 #[must_use]
 pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
-    let Some(left) = parse::document(left) else {
-        return false;
+    let Some(parsed) = parse::document(left) else {
+        return left.trim_ascii() == right.trim_ascii() && !left.trim_ascii().is_empty();
     };
-    parse::document(right).is_some_and(|right| same_value(&left, &right))
+    parse::document(right).is_some_and(|right| same_value(&parsed, &right))
 }
 
 /// Compares two values node by node. `pending` holds the pairs of nodes
```

Caught by `given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself`,
`given_the_same_bytes_that_are_not_json_then_the_payload_differs` and the
table tests (16 failures).

### E6: a refused right counts as equal once the left is accepted

```diff
--- a/crates/gotoes/src/idempotency.rs
+++ b/crates/gotoes/src/idempotency.rs
@@ -173,7 +173,7 @@ pub fn equal_json(left: &[u8], right: &[u8]) -> bool {
     let Some(left) = parse::document(left) else {
         return false;
     };
-    parse::document(right).is_some_and(|right| same_value(&left, &right))
+    parse::document(right).map_or(true, |right| same_value(&left, &right))
 }
 
 /// Compares two values node by node. `pending` holds the pairs of nodes
```

Caught by `given_a_text_that_is_not_one_json_value_then_it_is_unequal_to_everything_and_itself`,
`given_a_key_written_twice_then_the_last_value_is_the_one_compared` and the
table tests (15 failures).

### Not tried: a raw-byte comparison when only the right is refused

With the left accepted and the right refused, `left == right` on the bytes
is always false, because the same bytes would parse the same way. That
variant gives the same answer as the commit for every input, so it is not a
wrong implementation.

## 2. The fault tests: `failure()` and the panic hook

`fault_tests` is a `#[cfg(test)]` module of `gotoes-testkit`; nothing in it
ships to an application.

### F1: `failure()` returns `Some` for every case

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -70,12 +70,12 @@ fn failure<F: Send + 'static>(factory: F, run: Run<F>) -> Option<String> {
         })
         .expect("a thread for the case")
         .join();
-    joined.err().map(|payload| {
+    Some(joined.err().map_or_else(String::new, |payload| {
         payload
             .downcast_ref::<String>()
             .cloned()
             .unwrap_or_else(|| "a panic with no text".to_owned())
-    })
+    }))
 }
 
 /// A test that `$case` fails on a `$factory` store under `$fault`.
```

Caught by the three `kept!` tests:
`behind_consumer_keeps_a_buffered_store`,
`live_from_now_from_the_reader_position_keeps_a_store_that_starts_after_the_newest`
and `live_from_now_from_the_reader_position_keeps_the_newest_event_before_it`.

### F2: `failure()` catches the case's panic, so it returns `None`

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -66,7 +66,7 @@ fn failure<F: Send + 'static>(factory: F, run: Run<F>) -> Option<String> {
                 .enable_all()
                 .build()
                 .expect("a runtime");
-            runtime.block_on(run(&factory));
+            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| runtime.block_on(run(&factory))));
         })
         .expect("a thread for the case")
         .join();
```

Caught by every `refused!` test and by
`a_failed_case_names_itself_before_the_failure` (123 failures).

### F6: `failure()` reads only a `&str` payload

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -72,8 +72,8 @@ fn failure<F: Send + 'static>(factory: F, run: Run<F>) -> Option<String> {
         .join();
     joined.err().map(|payload| {
         payload
-            .downcast_ref::<String>()
-            .cloned()
+            .downcast_ref::<&str>()
+            .map(|text| (*text).to_owned())
             .unwrap_or_else(|| "a panic with no text".to_owned())
     })
 }
```

Caught by `a_failed_case_names_itself_before_the_failure` (the message
becomes "a panic with no text").

### F3: the hook ends the process with status 0 on a case thread (passed, class (c))

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -45,6 +45,7 @@ fn quiet_case_panics() {
             if thread::current().name() == Some(CASE_THREAD) {
                 // A failed write to standard error leaves the panic as it is.
                 let _ = writeln!(io::stderr(), "{CASE_THREAD} thread {info}");
+                std::process::exit(0);
             } else {
                 replaced(info);
             }
```

No test caught it: all 165 tests of `gotoes-testkit` passed. nextest runs
each test in its own process, so a `refused!` test whose case panics exits
with status 0 and is counted as passed; under `cargo test` the whole binary
would stop at the first such panic with status 0. A panic hook cannot
otherwise stop the panic reaching `join()`, so this is the only way an edit
to the hook makes `failure()` miss a failed case. Class (c): calling
`process::exit` from a panic hook is a deliberate edit, not a slip. No test
inside the process can refuse it, since the process is gone before any
assertion runs; it would take a check outside the test binary (for example
that the number of tests nextest reports for the kit does not fall, or a
test that runs a refused case in a child process and reads its exit
status).

## 3. Variants that change only what is written to standard error

These three passed. None changes the result of any test or anything an
application uses: a panic still reaches `join()`, and a failed test still
fails. They fit none of the classes, which measure changed results, and they
do not bear on the verdict. They are listed so that the founder can see what
the hook's tests do not cover: what the hook writes is not asserted by any
test.

### F4: the condition inverted (passed)

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -42,7 +42,7 @@ fn quiet_case_panics() {
     INSTALLED.call_once(|| {
         let replaced = panic::take_hook();
         panic::set_hook(Box::new(move |info| {
-            if thread::current().name() == Some(CASE_THREAD) {
+            if thread::current().name() != Some(CASE_THREAD) {
                 // A failed write to standard error leaves the panic as it is.
                 let _ = writeln!(io::stderr(), "{CASE_THREAD} thread {info}");
             } else {
```

All 165 tests passed (the run took 5.6 s against about 2.6 s, as the
expected panics now print full backtraces). A case's panic gets a backtrace
and a failed test's own assertion loses it.

### F5: a case thread's panic writes nothing (passed)

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -44,7 +44,7 @@ fn quiet_case_panics() {
         panic::set_hook(Box::new(move |info| {
             if thread::current().name() == Some(CASE_THREAD) {
                 // A failed write to standard error leaves the panic as it is.
-                let _ = writeln!(io::stderr(), "{CASE_THREAD} thread {info}");
+                drop(info);
             } else {
                 replaced(info);
             }
```

All 165 tests passed. A real failure of a `kept!` test is still shown: its
assertion runs on the test's own thread, goes to the previous hook, and
prints `left: Some("<the case's message>")`, so the case's message is not
lost.

### F7: every other panic is passed to a hook that writes nothing (passed)

```diff
--- a/crates/gotoes-testkit/src/contract/fault_tests.rs
+++ b/crates/gotoes-testkit/src/contract/fault_tests.rs
@@ -41,6 +41,8 @@ fn quiet_case_panics() {
     static INSTALLED: Once = Once::new();
     INSTALLED.call_once(|| {
         let replaced = panic::take_hook();
+        let _ = &replaced;
+        let replaced = |_: &panic::PanicHookInfo<'_>| {};
         panic::set_hook(Box::new(move |info| {
             if thread::current().name() == Some(CASE_THREAD) {
                 // A failed write to standard error leaves the panic as it is.
```

All 165 tests passed. This is the one edit to the hook that hides a real
failure's message: with F7 and F1 applied together,
`behind_consumer_keeps_a_buffered_store` still fails, but nextest shows no
panic message for it, only `FAILED`. The failure is still reported by its
exit status, so no result changes. With the committed hook the same failure
prints the assertion's place and message with its backtrace (checked with
`RUST_BACKTRACE=1`).

## Whether the committed hook can hide a real `kept!` failure

It cannot. The hook decides only what is written: it never stops the
unwinding, so `join()` returns the payload and `failure()` returns its
message as before. A `kept!` test's assertion runs on the test's thread,
which is not named `contract-case`, so its panic goes to the previous hook
with its backtrace. A case's own panic is written with its place and
message. No other code in the workspace names a thread `contract-case`.

## Summary

| Variant | What it does wrong | Result |
| --- | --- | --- |
| E1 | raw bytes compared when the left is refused | caught |
| E2 | true when both are refused | caught |
| E3 | true when only the left is refused | caught |
| E4 | only the right checked | caught |
| E5 | trimmed bytes compared when the left is refused | caught |
| E6 | a refused right counts as equal | caught |
| F1 | `failure()` always `Some` | caught |
| F2 | `failure()` swallows the panic | caught |
| F6 | `failure()` reads only `&str` | caught |
| F3 | hook exits with status 0 | passed, class (c) |
| F4 | hook condition inverted | passed, output only |
| F5 | case panics written as nothing | passed, output only |
| F7 | other panics written as nothing | passed, output only |

No variant of class (a) or (b) passed.
