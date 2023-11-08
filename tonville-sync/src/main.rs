use std::sync::Arc;

use sync_transaction_from_last_lt::sync_transaction_from_last_lt;
use sync_tribes::sync_tribes;
use tonville_utils::connection;
use tracing::Level;
use tracing_subscriber::FmtSubscriber;

mod sync_transaction_from_last_lt;
mod sync_tribes;

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();

    let subscriber = FmtSubscriber::builder()
        // all spans/events with a level higher than TRACE (e.g, debug, info, warn, etc.)
        // will be written to stdout.
        .with_max_level(Level::INFO)
        // completes the builder.
        .finish();

    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");
    let postgres_pool: Arc<sqlx::Pool<sqlx::Postgres>> =
        Arc::new(connection::connect_to_postgres().await);

    let redis_client = connection::connect_to_redis().await;
    
    sync_tribes(postgres_pool.clone(), redis_client.clone()).await;
    sync_transaction_from_last_lt(postgres_pool,redis_client).await;

    println!("Hello, world!");
}
