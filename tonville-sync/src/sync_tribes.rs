use std::sync::Arc;

use redis::aio::MultiplexedConnection;
use sqlx::{Pool, Postgres};
use tonville_utils::utils::sync::process_past_tribe_mint_transactions;
use tracing::info;

pub async fn sync_tribes(
    postgres_pool: Arc<Pool<Postgres>>,
    redis_client: MultiplexedConnection,
) {
    info!("Started Syncing Tribe Mint Transaction");

    process_past_tribe_mint_transactions(postgres_pool).await;

    info!("End of Syncing Tribe Mint Transaction");
}
