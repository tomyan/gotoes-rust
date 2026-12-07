//! The write timeout: on its own over an in-memory pipe, and on a socket
//! whose client stops reading a stream (Go's
//! `TestHandler_GivenSlowReader_WhenWriteTimeoutElapses_ThenReadAheadRemainsBoundedAndConnectionCloses`).

use std::io;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};

use super::WriteTimeoutIo;
use crate::NonZeroDuration;

mod slow_reader;

/// Times out a write of a connection in the current task, as `hyper`'s
/// connection task does when its client stops reading.
pub(crate) async fn time_out_in_this_task() {
    let (near, _far) = duplex(PIPE);
    let mut near = timed(near);
    near.write_all(&[7; PIPE])
        .await
        .expect("the pipe holds these");
    let error = near.write_all(&[7; 1]).await.expect_err("the pipe is full");
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
}

/// The timeout of these tests.
const TIMEOUT: Duration = Duration::from_millis(20);

/// Bytes the pipe holds before a write waits.
const PIPE: usize = 64;

fn timed<T>(io: T) -> WriteTimeoutIo<T> {
    WriteTimeoutIo::new(io, NonZeroDuration::new(TIMEOUT).expect("not zero"))
}

#[tokio::test(start_paused = true)]
async fn given_a_write_that_cannot_complete_then_it_fails_with_timed_out_once_the_timeout_passes() {
    let (near, _far) = duplex(PIPE);
    let mut near = timed(near);
    near.write_all(&[7; PIPE])
        .await
        .expect("the pipe holds these");
    let started = tokio::time::Instant::now();
    let error = near.write_all(&[7; 1]).await.expect_err("the pipe is full");
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert_eq!(started.elapsed(), TIMEOUT);
}

#[tokio::test]
async fn given_a_timed_out_write_then_only_its_task_finds_it_and_only_once() {
    let found = tokio::spawn(async {
        time_out_in_this_task().await;
        let other = tokio::spawn(async { super::take_timed_out() })
            .await
            .expect("the task ends");
        (other, super::take_timed_out(), super::take_timed_out())
    })
    .await
    .expect("the task ends");
    assert_eq!(found, (false, true, false));
    assert!(!super::take_timed_out(), "outside a task nothing is found");
}

#[tokio::test(start_paused = true)]
async fn given_a_reader_that_takes_a_few_bytes_at_a_time_then_the_deadline_is_kept_until_a_flush_completes()
 {
    let (near, mut far) = duplex(PIPE);
    let mut near = timed(near);
    let trickle = tokio::spawn(async move { while take_a_byte(&mut far).await {} });
    let started = tokio::time::Instant::now();
    let error = near
        .write_all(&[7; PIPE * 4])
        .await
        .expect_err("too slow a reader");
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert_eq!(started.elapsed(), TIMEOUT);
    drop(near);
    trickle.await.expect("the reader ends");
}

/// Takes one byte after a quarter of the timeout; `false` once the pipe
/// is closed.
async fn take_a_byte(far: &mut tokio::io::DuplexStream) -> bool {
    tokio::time::sleep(TIMEOUT / 4).await;
    let mut byte = [0; 1];
    far.read(&mut byte).await.unwrap_or(0) != 0
}

#[tokio::test(start_paused = true)]
async fn given_a_flush_that_completes_then_the_next_wait_has_the_whole_timeout() {
    let (near, mut far) = duplex(PIPE);
    let mut near = timed(near);
    near.write_all(&[7; PIPE])
        .await
        .expect("the pipe holds these");
    tokio::time::sleep(TIMEOUT / 2).await;
    let blocked = near.write_all(&[7; PIPE]);
    let drain = async {
        tokio::time::sleep(TIMEOUT / 2).await;
        let mut taken = vec![0; PIPE];
        far.read_exact(&mut taken).await.expect("bytes");
    };
    let (written, ()) = tokio::join!(blocked, drain);
    written.expect("written once the reader took the first bytes");
    near.flush().await.expect("flushed");
    let started = tokio::time::Instant::now();
    let error = near
        .write_all(&[7; 1])
        .await
        .expect_err("the pipe is full again");
    assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    assert_eq!(started.elapsed(), TIMEOUT, "the deadline started again");
}

#[tokio::test(start_paused = true)]
async fn given_a_reader_that_keeps_up_then_no_write_times_out_and_reads_pass_through() {
    let (near, mut far) = duplex(PIPE);
    let mut near = timed(near);
    let reader = tokio::spawn(async move {
        let mut taken = vec![0; PIPE * 8];
        far.read_exact(&mut taken).await.expect("bytes");
        far.write_all(b"pong").await.expect("written");
        taken
    });
    near.write_all(&[7; PIPE * 8])
        .await
        .expect("a reader that keeps up");
    near.flush().await.expect("flushed");
    let mut answer = [0; 4];
    near.read_exact(&mut answer).await.expect("read through");
    assert_eq!(&answer, b"pong");
    assert_eq!(reader.await.expect("the reader ends"), vec![7; PIPE * 8]);
    assert_eq!(near.get_ref().type_id_name(), "DuplexStream");
}

/// The name of a type, for a check that `get_ref` returns the connection.
trait TypeName {
    fn type_id_name(&self) -> &'static str;
}

impl<T> TypeName for T {
    fn type_id_name(&self) -> &'static str {
        std::any::type_name::<T>()
            .rsplit("::")
            .next()
            .unwrap_or_default()
    }
}
