use tokio_postgres::{Config, NoTls};

use super::cause_text;

// No Go test: lib/pq writes its own texts. An error the server did not send
// is written with every cause in its chain, as Go's wrapped errors read.
// A Unix socket directory that does not exist needs no database: the
// connection fails before anything is sent.
#[tokio::test]
async fn given_an_error_with_causes_then_the_text_holds_each_cause() {
    // Given
    let mut config = Config::new();
    config
        .host("/nonexistent-gotoes-socket-directory")
        .user("quotes")
        .dbname("quotes");

    // When
    let Err(error) = config.connect(NoTls).await else {
        panic!("nothing listens there");
    };

    // Then
    assert!(error.as_db_error().is_none());
    assert_eq!(
        cause_text(&error),
        "error connecting to server: No such file or directory (os error 2)"
    );
}
