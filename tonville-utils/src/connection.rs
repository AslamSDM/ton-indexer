use redis::aio::MultiplexedConnection;
use sqlx::{postgres::PgPoolOptions, Pool, Postgres};

/// Connection to Postgres Database
/// Will Panic On Failure
pub async fn connect_to_postgres() -> Pool<Postgres> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .min_connections(2)
        .connect(std::env::var("DATABASE_URL").unwrap().as_ref())
        .await
        .expect("Failed to Initiate Connection to Database");

    println!("Succesfully Connected to Database");
    pool
}

/// Connection to Redis Instance
/// Will Panic On Failure
pub async fn connect_to_redis() -> MultiplexedConnection {
    let url = std::env::var("REDIS_URL").unwrap();
    let client = redis::Client::open(url).unwrap();

    client
        .get_multiplexed_tokio_connection()
        .await
        .expect("Failed to Connect to Redis")
}
