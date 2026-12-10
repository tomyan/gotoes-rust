//! The binary, run as a person runs it, with counts small enough for the
//! test run.

use std::process::{Command, Output};

/// The binary run with `args`, to its end.
fn output(args: &[&str]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_gotoes-bench"))
        .args(args)
        .output()
}

/// The binary run with `args`: its exit status, standard output and
/// standard error.
fn run(args: &[&str]) -> (Option<i32>, String, String) {
    match output(args) {
        Ok(output) => (
            output.status.code(),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ),
        Err(error) => (
            None,
            String::new(),
            format!("the binary did not run: {error}"),
        ),
    }
}

#[test]
fn given_small_counts_then_the_binary_writes_a_line_for_each_case_on_the_memory_store_and_succeeds()
{
    let (status, out, err) = run(&["--appends", "2", "--deliveries", "2", "--warmup", "0"]);
    assert_eq!(status, Some(0), "{err}");
    assert_eq!(err, "");
    let lines: Vec<serde_json::Value> = out
        .lines()
        .map(|line| serde_json::from_str(line).expect("a line of JSON"))
        .collect();
    assert_eq!(lines.len(), 12, "{out}");
    let cases: Vec<String> = lines
        .iter()
        .map(|line| {
            format!(
                "{} {} {} {}",
                line["store"], line["transport"], line["case"], line["count"]
            )
        })
        .collect();
    assert_eq!(cases[0], r#""memory" "embedded" "append-1" 2"#);
    assert_eq!(cases[10], r#""memory" "http" "live-10" 20"#);
    assert_eq!(cases[11], r#""memory" "http" "live-10-last" 2"#);
}

#[test]
fn given_a_bad_option_then_the_binary_says_so_and_exits_with_status_2() {
    let (status, out, err) = run(&["--appends", "0"]);
    assert_eq!(status, Some(2));
    assert_eq!(out, "");
    assert_eq!(err, "gotoes-bench: --appends 0: not a count\n");
}

#[test]
fn given_a_cluster_that_is_not_there_then_the_binary_says_so_and_exits_with_status_1() {
    let (status, out, err) = run(&[
        "--appends",
        "1",
        "--deliveries",
        "1",
        "--warmup",
        "0",
        "--postgres-host",
        "/nonexistent/gotoes-bench",
    ]);
    assert_eq!(status, Some(1), "{err}");
    assert_eq!(
        out.lines().count(),
        12,
        "the memory store's lines come first: {out}"
    );
    assert!(
        err.starts_with("gotoes-bench: cannot connect to PostgreSQL"),
        "{err}"
    );
}
