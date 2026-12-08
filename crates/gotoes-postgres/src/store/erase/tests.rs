//! Tests of the commit task's discard of its connection, on the run's
//! cluster. No Go test: Go's commit has no deadline.

mod database_tests {
    use std::sync::Arc;

    use deadpool_postgres::Pool;

    use super::super::discard;
    use crate::database_tests::{cluster_config, pool};

    // A connection the commit task held alone is closed and leaves the
    // pool; one that another holder still has is left to it.
    #[tokio::test]
    async fn given_a_connection_held_alone_then_it_is_discarded_and_otherwise_left() {
        let pool = pool(cluster_config(), 2);
        let alone = Arc::new(pool.get().await.expect("a connection"));
        let shared = Arc::new(pool.get().await.expect("a connection"));
        let other = Arc::clone(&shared);
        assert_eq!(pool.status().size, 2);

        discard::<Pool>(alone);
        discard::<Pool>(shared);

        assert_eq!(pool.status().size, 1, "the one held alone left the pool");
        drop(other);
        assert_eq!(pool.status().size, 1, "the shared one went back to it");
        assert_eq!(pool.status().available, 1);
    }
}
