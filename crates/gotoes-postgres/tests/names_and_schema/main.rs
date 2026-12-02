//! Tests of the table name check, the derived names and the schema text.
//!
//! Nothing in the crate uses these modules until the store is added, so
//! `src/lib.rs` declares each with `#[expect(dead_code)]`. Tests inside the
//! crate would use every item, the lint would stop firing in the test build,
//! and the expectation would fail there. So this test target compiles the
//! source files itself, by path, and the tests reach the items as
//! `crate::table_name` and so on. When the store uses a module, its tests
//! can move beside it.

#[path = "../../src/go_quote.rs"]
mod go_quote;
#[path = "../../src/go_quote_table.rs"]
mod go_quote_table;
#[path = "../../src/schema.rs"]
mod schema;
#[path = "../../src/table_name.rs"]
mod table_name;

#[cfg(test)]
mod go_quote_tests;
#[cfg(test)]
mod golden_tests;
#[cfg(test)]
mod schema_tests;
#[cfg(test)]
mod table_name_tests;
