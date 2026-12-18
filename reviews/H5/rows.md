Commit: 3b3c8bf981364c1032714e5ab8fc4e1a8925edb9
Verdict: fail

Confirm review (founder decision 24) of slice H5's proposed row:
`MAPPING.md` "### Off loopback with an explicit opt-in (slice H5)" at
`3b3c8bf`, with the B1 and C3 rows it amends and `TIDY.md` "2026-12-18,
slice H5" (`git diff e33617b 3b3c8bf -- MAPPING.md TIDY.md`). The first
round was at `e33617b`. No code exists; the gate was not run.

Earlier findings, checked against `3b3c8bf`:

1. The warning claimed to be listening before the bind: fixed. The warning
   is now written after the bind and before slice B1's `listening on` line.
   It names the bound address (the chosen port for port 0) and no longer
   says "listening on". A bind that fails writes no warning, only H4's
   failure (exit status 1). The new text, `gotoes-dev-server: warning: no
   caller is checked: <address> is not a loopback address, and
   GOTOES_DEV_SERVER_TRUST=every-caller is set`, is true when it is written.
   It says no caller is checked and names the address, as the brief asks.
2. The refusal of a wrong value was not given exactly: fixed, apart from
   one clause (new finding 1 below). The code span is now only the printed
   text. `<value>` is defined outside the code span as Rust's `Debug` form
   of a string, consistent with `address.rs:36`.
3. B1's row did not name the amendment: fixed. B1's row
   (`MAPPING.md:439`) and C3's write-timeout row (`MAPPING.md:488`) now say
   "unless `GOTOES_DEV_SERVER_TRUST=every-caller` is set (slice H5's row)".

Earlier notes: (a) the empty value is still refused. The row now gives a
reason that covers it ("does not say which of the two was meant"), and
`TIDY.md` "2026-12-18, slice H5" item 2 puts the choice to the lead. That
settles the note. (b) is recorded as `TIDY.md` item 3. (c) is for the cold
review of the built slice.

New finding:

1. The row says something untrue about bytes that are not UTF-8.
   `MAPPING.md:508` says `<value>` is written with "each byte that is not
   UTF-8 replaced by U+FFFD, as the refusal of an argument that is not a
   socket address writes it". That refusal uses `OsStr::to_string_lossy`
   (`address.rs:58`). It replaces each maximal ill-formed subsequence with
   one U+FFFD, not each byte. I checked with rustc:
   `String::from_utf8_lossy(b"a\xe2\x82b\xff\xff")` gives `"a\u{fffd}b\u{fffd}\u{fffd}"`,
   three replacements for four bytes, because the truncated sequence
   `\xe2\x82` becomes one U+FFFD. A test written from the row's words would
   expect four. The row's two clauses disagree, and the first one is untrue
   of the second. Fix: "each sequence of bytes that is not UTF-8 replaced by
   one U+FFFD (`to_string_lossy`)", or just "its bytes that are not UTF-8
   replaced, as the refusal of an argument that is not a socket address
   writes it" (B1's wording). This is item 7: a statement that does not
   match what the code it names does.

Everything else in the row is unchanged since the first round and still
holds: the form (one environment variable, with its reason), the name and
word value, the order of the checks, the exit statuses, and the refusal of
an address that is not loopback when the variable is unset.
