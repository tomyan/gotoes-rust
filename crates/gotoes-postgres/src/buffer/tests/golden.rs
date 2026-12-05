//! Replays `golden/postgres_buffer.json`: scripts of operations that
//! `golden/gen/postgres_buffer_gen_test.go.txt` ran on Go's buffer, with the
//! stats, the floor and every read's result recorded after each step.

use serde::Deserialize;

use gotoes::Seq;

use super::super::reader_buffer::{BufferRead, ReadOutcome, ReaderBuffer};
use super::{at, entry, floor_of, payload, set, stats};

const GOLDEN: &str = include_str!("../../../../../golden/postgres_buffer.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Golden {
    scripts: Vec<Script>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Script {
    name: String,
    bound: usize,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Step {
    op: Op,
    stats: Stats,
    floor: i64,
    read: Option<Read>,
    drained: Option<Drained>,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Op {
    BeginRead,
    EndRead,
    Take {
        seq: i64,
        size: usize,
    },
    Cover {
        watermark: i64,
    },
    Prefill {
        rows: Vec<Row>,
        stopped_early: bool,
    },
    Erase {
        seqs: Vec<i64>,
    },
    Read {
        position: i64,
        modulus: i64,
        remainder: i64,
    },
    Drain {
        position: i64,
        modulus: i64,
        remainder: i64,
    },
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Row {
    seq: i64,
    size: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stats {
    entries: usize,
    bytes: usize,
    oldest_seq: i64,
    newest_seq: i64,
    watermark: i64,
}

#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Read {
    outcome: String,
    seq: Option<i64>,
    size: Option<usize>,
    prefix: Option<String>,
    floor: i64,
    queued: usize,
    watermark: i64,
}

#[derive(Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Drained {
    seqs: Vec<i64>,
    last: Read,
}

/// Go's integer for a floor or watermark: 0 for `None`.
fn go_int(seq: Option<Seq>) -> i64 {
    seq.map_or(0, Seq::get)
}

/// One read, in the generator's form. A found entry must be the whole row
/// the script gave: its metadata and every byte of its payload.
fn read_at(reader: &ReaderBuffer, position: i64, modulus: i64, remainder: i64) -> Read {
    let BufferRead {
        outcome,
        floor,
        queued,
        watermark,
    } = reader.read(at(position), |metadata| {
        metadata.seq.get() % modulus == remainder
    });
    let mut read = Read {
        outcome: "nothing".to_owned(),
        seq: None,
        size: None,
        prefix: None,
        floor: go_int(floor),
        queued,
        watermark: go_int(watermark),
    };
    match outcome {
        ReadOutcome::Found(found) => {
            let (seq, size) = (found.metadata.seq.get(), found.data.len());
            assert_eq!(*found, entry(seq, size), "the entry found is the row given");
            let prefix = String::from_utf8(payload(seq, size.min(8))).expect("letters");
            "found".clone_into(&mut read.outcome);
            (read.seq, read.size, read.prefix) = (Some(seq), Some(size), Some(prefix));
        }
        ReadOutcome::BelowFloor => "below".clone_into(&mut read.outcome),
        ReadOutcome::Nothing => {}
    }
    read
}

/// Reads as a live stream does: from `position`, moving to each entry
/// found, until a read finds nothing.
fn drain(reader: &ReaderBuffer, position: i64, modulus: i64, remainder: i64) -> Drained {
    let mut seqs = Vec::new();
    let mut at = position;
    loop {
        let last = read_at(reader, at, modulus, remainder);
        let Some(seq) = last.seq else {
            return Drained { seqs, last };
        };
        assert!(
            seq > at,
            "a read from {at} found {seq}, which is not above it"
        );
        at = seq;
        seqs.push(seq);
    }
}

/// Runs one operation and returns what it read, if it was a read. A read
/// at a position below 0 has no Rust form (slice I5b): it is not made, and
/// it changes nothing, so the script goes on.
fn run(reader: &mut ReaderBuffer, op: &Op) -> (Option<Read>, Option<Drained>) {
    match *op {
        Op::Read { position, .. } | Op::Drain { position, .. } if position < 0 => {}
        Op::BeginRead => reader.begin_read(),
        Op::EndRead => reader.end_read(),
        Op::Take { seq, size } => reader.take(entry(seq, size)),
        Op::Cover { watermark } => reader.cover(at(watermark)),
        Op::Prefill {
            ref rows,
            stopped_early,
        } => reader.prefill(
            rows.iter().map(|row| entry(row.seq, row.size)).collect(),
            stopped_early,
        ),
        Op::Erase { ref seqs } => {
            // No entry is below 1, so erasing a sequence below 1 removes
            // nothing and no read could take it: it is left out.
            let erasable: Vec<i64> = seqs.iter().copied().filter(|&seq| seq >= 1).collect();
            reader.drop_erased(&set(&erasable));
        }
        Op::Read {
            position,
            modulus,
            remainder,
        } => return (Some(read_at(reader, position, modulus, remainder)), None),
        Op::Drain {
            position,
            modulus,
            remainder,
        } => return (None, Some(drain(reader, position, modulus, remainder))),
    }
    (None, None)
}

/// Runs one step and compares everything the generator recorded after it.
fn check(reader: &mut ReaderBuffer, step: &Step, at: &str) {
    let (read, drained) = run(reader, &step.op);

    let want = stats(
        step.stats.entries,
        step.stats.bytes,
        step.stats.oldest_seq,
        step.stats.newest_seq,
        step.stats.watermark,
    );
    assert_eq!(reader.stats(), want, "{at}");
    assert_eq!(go_int(floor_of(reader)), step.floor, "{at}");
    if !read_below_zero(&step.op) {
        assert_eq!(read, step.read, "{at}");
        assert_eq!(drained, step.drained, "{at}");
    }
}

/// Whether the operation is a read at a position below 0.
fn read_below_zero(op: &Op) -> bool {
    matches!(*op, Op::Read { position, .. } | Op::Drain { position, .. } if position < 0)
}

/// Whether every entry the script takes or prefills is at sequence 1 or
/// above, and every watermark it covers is at 0 or above.
fn has_rust_form(script: &Script) -> bool {
    script.steps.iter().all(|step| match &step.op {
        Op::Take { seq, .. } => *seq >= 1,
        Op::Prefill { rows, .. } => rows.iter().all(|row| row.seq >= 1),
        Op::Cover { watermark } => *watermark >= 0,
        _ => true,
    })
}

#[test]
fn every_script_with_a_rust_form_gives_the_stats_floor_and_reads_go_recorded_after_each_step() {
    let golden: Golden = serde_json::from_str(GOLDEN).expect("golden/postgres_buffer.json decodes");
    assert_eq!(
        golden.scripts.len(),
        101,
        "the scripts the generator writes"
    );
    let (mut scripts, mut steps, mut reads_left_out) = (0, 0, 0);

    // An entry's sequence is a `gotoes::Seq`, from 1 (slice I1), and a
    // watermark or position is an `Option<Seq>`, Go's 0 being `None`
    // (slice I5b): a script that puts an entry at 0 or below or covers a
    // watermark below 0 has no Rust form.
    for script in golden.scripts.iter().filter(|script| has_rust_form(script)) {
        scripts += 1;
        let mut reader = ReaderBuffer::new(script.bound);
        for (index, step) in script.steps.iter().enumerate() {
            let at = format!("script {:?}, step {index}: {:?}", script.name, step.op);
            check(&mut reader, step, &at);
            steps += 1;
            reads_left_out += usize::from(read_below_zero(&step.op));
        }
    }

    assert_eq!(scripts, 51, "the scripts with a Rust form");
    assert_eq!(steps, 1881, "the steps of those scripts");
    assert_eq!(reads_left_out, 21, "their reads at a position below 0");
}
