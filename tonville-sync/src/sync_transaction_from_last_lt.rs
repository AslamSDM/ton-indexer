use futures_util::future::join_all;
use redis::aio::MultiplexedConnection;
use rocksdb::DB;
use sqlx::{Pool, Postgres};
use std::sync::Arc;
use tonville_utils::{schema::*, utils::sync::process_past_transactions_for_tribe};
use tracing::info;

pub async fn sync_transaction_from_last_lt(
    postgres_pool: Arc<Pool<Postgres>>,
    redis_client: MultiplexedConnection,
) {
    info!("Started Syncing Tribe Contract Transactions");

    let tribes = Tribe::get_all(postgres_pool.clone()).await;

    info!("Total Tribe in DB = {:?}", tribes.len());

    let mut handlers = Vec::new();

    let project_root = env!("CARGO_MANIFEST_DIR");
    let path = project_root.to_string() + "/cache";
    let db = Arc::new(DB::open_default(path).unwrap());

    // Spawn different task for each tribe
    // We will Update the LT for each tribe as (K,V)
    for tribe in tribes {
        let postgres_pool = postgres_pool.clone();
        let db = db.clone();
        let redis_client = redis_client.clone();

        let handler = tokio::spawn(async move {
            process_past_transactions_for_tribe(tribe, postgres_pool, db, redis_client).await
        });

        handlers.push(handler);
    }

    let results: Vec<_> = join_all(handlers).await;

    info!("End Of Syncing Tribe Contract Transactions");
}
