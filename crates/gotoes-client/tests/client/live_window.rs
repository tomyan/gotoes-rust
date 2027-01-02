//! The window a live stream's first start frame carries on its `data:`
//! line (`PROTOCOL.md` section 7; `MAPPING.md`, slice Q2): read and
//! checked when the request has `latest_n`, kept for `QueryStart::window`,
//! and not changed by a reconnect. No Go test: Go's `sse` handler writes
//! no start frame (`GO-FINDINGS.md` 31). Each case below is new.

use std::num::NonZeroU32;

use gotoes::{EventStore, QueryOptions, QueryStart, Start, StartWindow};
use gotoes_client::{Error, QueryStream};

use crate::live_support::{
    connection, event, live, read_to_error, send, start, start_with_window, stream_end,
};
use crate::seq;
use crate::support::{Piece, Server, Within, next_item, window_of};

fn latest(n: u32) -> QueryOptions {
    live().with_start(Start::LatestN(NonZeroU32::new(n).expect("not zero")))
}

async fn opened(server: &Server, options: QueryOptions) -> QueryStream {
    server
        .client()
        .query_events(Vec::new(), options)
        .within()
        .await
}

/// The error a stream whose first connection sends `pieces` opens with:
/// a malformed response, given by `window` and as the stream's item, after
/// which it does not connect again.
async fn opening_error(pieces: Vec<Piece>, options: QueryOptions) -> Error {
    let server = Server::start(vec![connection(pieces)]).await;
    let mut stream = opened(&server, options).await;
    let reported = stream.window().within().await.expect_err("no window");
    let error = read_to_error(&mut stream, &[]).await;
    assert_eq!(error.to_string(), reported.to_string());
    assert_malformed(&error);
    assert_eq!(server.received().len(), 1, "not connected again: {error}");
    error
}

fn assert_malformed(error: &Error) {
    assert!(matches!(error, Error::Response(_)), "{error:?}");
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_then_the_first_start_frames_window_is_kept_through_a_reconnect() {
    let server = Server::start(vec![
        connection(vec![start_with_window(4, &window_of(5, 6)), event(5)]),
        connection(vec![start(5), event(6), event(7), stream_end()]),
    ])
    .await;
    let mut stream = opened(&server, latest(2)).await;
    let expected = window_of_two(5, 6);
    assert_eq!(
        stream.window().within().await.expect("a window"),
        Some(expected)
    );
    for seq_of in [5, 6, 7] {
        let item = next_item(&mut stream)
            .await
            .expect("an item")
            .expect("an event");
        assert_eq!(item.event.metadata.seq, seq(seq_of));
    }
    assert_eq!(
        stream.window().within().await.expect("a window"),
        Some(expected)
    );
    assert_eq!(
        stream.start_after().within().await.expect("a start"),
        Some(seq(4))
    );
}

fn window_of_two(first: i64, last: i64) -> StartWindow {
    let created = time::macros::datetime!(2026-11-29 10:15:30 UTC);
    StartWindow::Events {
        count: NonZeroU32::new(2).expect("not zero"),
        first: gotoes::WindowEnd {
            seq: seq(first),
            created,
        },
        last: gotoes::WindowEnd {
            seq: seq(last),
            created,
        },
    }
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_and_an_empty_window_then_it_is_kept() {
    let server = Server::start(vec![connection(vec![
        start_with_window(0, r#"{"count":0}"#),
        Piece::Hold,
    ])])
    .await;
    let mut stream = opened(&server, latest(3)).await;
    assert_eq!(
        stream.window().within().await.expect("a window"),
        Some(StartWindow::Empty)
    );
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_and_a_first_start_frame_without_a_window_then_it_is_a_malformed_response() {
    for frame in [
        "id: 0\n\n",
        "id: 0\ndata: {}\n\n",
        "id: 0\ndata: {\"window\":null}\n\n",
    ] {
        let error = opening_error(vec![send(frame), Piece::Hold], latest(3)).await;
        assert!(
            error
                .to_string()
                .ends_with("the first start frame of a latest_n stream without a window"),
            "{frame:?}: {error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_latest_n_and_a_window_not_of_section_6_then_it_is_a_malformed_response() {
    let error = opening_error(
        vec![start_with_window(0, &window_of(1, 4)), Piece::Hold],
        latest(3),
    )
    .await;
    assert!(error.to_string().contains("above the 3"), "{error}");
}

#[tokio::test(start_paused = true)]
async fn given_start_frame_data_that_is_not_a_json_object_then_it_is_a_malformed_response() {
    for options in [live(), latest(3)] {
        let error = opening_error(vec![send("id: 0\ndata: 7\n\n"), Piece::Hold], options).await;
        assert!(
            error
                .to_string()
                .ends_with("a start frame whose data is not a JSON object"),
            "{error}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn given_a_query_without_latest_n_then_a_window_is_not_read() {
    for window in [r#""junk""#, &window_of(1, 3)] {
        let server = Server::start(vec![connection(vec![
            start_with_window(0, window),
            Piece::Hold,
        ])])
        .await;
        let mut stream = opened(&server, live()).await;
        assert_eq!(stream.window().within().await.expect("no window"), None);
    }
}

// A reconnect sends `Last-Event-ID` and so has no `latest_n`: its start
// frame's window is not read or checked.
#[tokio::test(start_paused = true)]
async fn given_a_reconnects_start_frame_with_a_window_then_it_is_not_read() {
    let server = Server::start(vec![
        connection(vec![start_with_window(0, &window_of(1, 1)), event(1)]),
        connection(vec![
            start_with_window(1, r#""junk""#),
            event(2),
            stream_end(),
        ]),
    ])
    .await;
    let mut stream = opened(
        &server,
        latest(1).with_limit(NonZeroU32::new(5).expect("not zero")),
    )
    .await;
    for seq_of in [1, 2] {
        let item = next_item(&mut stream)
            .await
            .expect("an item")
            .expect("an event");
        assert_eq!(item.event.metadata.seq, seq(seq_of));
    }
    assert!(next_item(&mut stream).await.is_none());
}

// New (adversary, slice SQ4, survivor 3): a reconnect's start frame is
// checked only for its data being an object (the `StartExpected` row),
// which it must be.
#[tokio::test(start_paused = true)]
async fn given_a_reconnects_start_frame_whose_data_is_not_an_object_then_it_is_a_malformed_response()
 {
    let server = Server::start(vec![
        connection(vec![start_with_window(0, &window_of(1, 1)), event(1)]),
        connection(vec![send("id: 1\ndata: 7\n\n"), Piece::Hold]),
    ])
    .await;
    let mut stream = opened(
        &server,
        latest(1).with_limit(NonZeroU32::new(5).expect("not zero")),
    )
    .await;
    let error = read_to_error(&mut stream, &[1]).await;
    assert_malformed(&error);
    assert!(
        error
            .to_string()
            .ends_with("a start frame whose data is not a JSON object"),
        "{error}"
    );
}

// A window above the request's limit, though within latest_n, is refused
// (adversary, slice Q2, V20).
#[tokio::test(start_paused = true)]
async fn given_latest_n_and_a_limit_then_a_window_above_the_limit_is_a_malformed_response() {
    let options = latest(5).with_limit(NonZeroU32::new(2).expect("not zero"));
    let error = opening_error(
        vec![start_with_window(0, &window_of(1, 3)), Piece::Hold],
        options,
    )
    .await;
    assert!(error.to_string().contains("above the 2"), "{error}");
}
