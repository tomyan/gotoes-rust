//! The open's options. Not in Go, which has no Durable Object store; the
//! seed is the `SQLite` store's `seeded_after` (founder decision 97). The
//! open itself needs a Durable Object's storage, which exists only on
//! Workers.

use gotoes_testkit::seq;

use crate::OpenOptions;

#[test]
fn given_new_options_then_they_have_no_seed_and_the_workers_clock() {
    assert_eq!(
        format!("{:?}", OpenOptions::new()),
        "OpenOptions { clock: WorkersClock, seed: None }"
    );
    assert_eq!(
        format!("{:?}", OpenOptions::default()),
        format!("{:?}", OpenOptions::new())
    );
}

#[test]
fn given_a_seed_then_the_options_hold_it_and_the_last_seed_given() {
    let seeded = OpenOptions::new().seeded_after(seq(41));

    assert_eq!(
        format!("{seeded:?}"),
        format!(
            "OpenOptions {{ clock: WorkersClock, seed: Some({:?}) }}",
            seq(41)
        )
    );
    assert_eq!(
        format!("{:?}", seeded.seeded_after(seq(7))),
        format!(
            "OpenOptions {{ clock: WorkersClock, seed: Some({:?}) }}",
            seq(7)
        )
    );
}
