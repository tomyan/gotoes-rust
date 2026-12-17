//! The live start suite's own tests (slice T21): each case refuses a
//! store that breaks it, and the suite keeps the memory store. Not in Go.

use super::super::faulty_tests::Fault;
use super::super::live_start;
use super::{Plain, failure};

refused!(from_now_on_an_empty_store_refuses_a_start_reported: Plain(Fault::StartAboveByOne), live_start::from_now_on_an_empty_store);
refused!(from_now_on_an_empty_store_refuses_no_delivery: Plain(Fault::StopAfter(0)), live_start::from_now_on_an_empty_store);
refused!(after_a_sequence_refuses_another_sequence: Plain(Fault::StartAboveByOne), live_start::after_a_sequence);
refused!(after_a_sequence_refuses_no_start: Plain(Fault::StartAlwaysNone), live_start::after_a_sequence);
refused!(starts_with_no_sequence_refuses_a_start_reported: Plain(Fault::StartAboveByOne), live_start::starts_with_no_sequence);
refused!(not_started_refuses_a_start_reported: Plain(Fault::StartNeverRefused), live_start::not_started);
refused!(not_started_refuses_another_kind: Plain(Fault::ErrorsAsOther), live_start::not_started);
refused!(historical_refuses_a_start_reported: Plain(Fault::StartNeverRefused), live_start::historical);
refused!(historical_refuses_another_kind: Plain(Fault::ErrorsAsOther), live_start::historical);
refused!(historical_refuses_no_delivery: Plain(Fault::StopAfter(0)), live_start::historical);
kept!(live_start_keeps_the_memory_store: Plain(Fault::Nothing), crate::assert_live_start);
