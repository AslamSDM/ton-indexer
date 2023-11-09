use jsonrpsee::{
    core::{async_trait, RpcResult},
    proc_macros::rpc,
    server::Server,
    types::{ErrorCode, ErrorObjectOwned},
};
use redis::{aio::MultiplexedConnection, AsyncCommands};
use serde::{Deserialize, Serialize};
use std::{net::SocketAddr, sync::Arc};
use tonville_utils::{
    connection,
    kv::{RedisKeys, TransactionStatus},
};
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;

#[derive(Serialize, Deserialize, Debug)]
pub struct Status {
    query_id: u64,
    tribe_address: String,
    chief_address: String,
}

struct TonvilleRpcImpl {
    redis_pool: MultiplexedConnection,
}

#[rpc(server)]
pub trait TonvilleRpc {
    #[method(name = "tribe_mint_status")]
    async fn tribe_mint_status(&self, params: Status) -> RpcResult<String>;

    #[method(name = "tribe_buy_status")]
    async fn tribe_buy_status(&self, params: Status) -> RpcResult<String>;

    #[method(name = "tribe_sell_status")]
    async fn tribe_sell_status(&self, params: Status) -> RpcResult<String>;

    #[method(name = "health")]
    async fn health(&self) -> RpcResult<String>;
}

#[async_trait]
impl TonvilleRpcServer for TonvilleRpcImpl {
    
    async fn health(&self) -> RpcResult<String> {
        Ok("OK".to_string())
    }

    async fn tribe_mint_status(&self, params: Status) -> RpcResult<String> {
        let status = self
            .redis_pool
            .clone()
            .get::<String, Option<String>>(
                RedisKeys::TribeMint.to_string()
                    + &params.query_id.to_string()
                    + &params.chief_address,
            )
            .await;

        match status {
            Ok(txn) => {
                if let Some(txn) = txn {
                    return Ok(txn);
                } else {
                    let status = TransactionStatus {
                        chief_address: params.chief_address,
                        transaction_type: RedisKeys::TribeMint.to_string(),
                        query_id: params.query_id,
                        status: false,
                    };

                    return Ok(serde_json::to_string(&status).unwrap());
                }
            }
            Err(err) => {
                println!("Error {:?}", err);
                return Err(ErrorObjectOwned::from(ErrorCode::InternalError));
            }
        }
    }

    async fn tribe_buy_status(&self, params: Status) -> RpcResult<String> {
        let status = self
            .redis_pool
            .clone()
            .get::<String, Option<String>>(
                RedisKeys::TribeBuy.to_string()
                    + &params.query_id.to_string()
                    + &params.chief_address,
            )
            .await;

        match status {
            Ok(txn) => {
                if let Some(txn) = txn {
                    return Ok(txn);
                } else {
                    let status = TransactionStatus {
                        chief_address: params.chief_address,
                        transaction_type: RedisKeys::TribeBuy.to_string(),
                        query_id: params.query_id,
                        status: false,
                    };

                    return Ok(serde_json::to_string(&status).unwrap());
                }
            }
            Err(err) => {
                println!("Error {:?}", err);
                return Err(ErrorObjectOwned::from(ErrorCode::InternalError));
            }
        }
    }

    async fn tribe_sell_status(&self, params: Status) -> RpcResult<String> {
        let status = self
            .redis_pool
            .clone()
            .get::<String, Option<String>>(
                RedisKeys::TribeSell.to_string()
                    + &params.query_id.to_string()
                    + &params.chief_address,
            )
            .await;

        match status {
            Ok(txn) => {
                if let Some(txn) = txn {
                    return Ok(txn);
                } else {
                    let status = TransactionStatus {
                        chief_address: params.chief_address,
                        transaction_type: RedisKeys::TribeSell.to_string(),
                        query_id: params.query_id,
                        status: false,
                    };

                    return Ok(serde_json::to_string(&status).unwrap());
                }
            }
            Err(err) => {
                println!("Error {:?}", err);
                return Err(ErrorObjectOwned::from(ErrorCode::InternalError));
            }
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv::dotenv().ok();
    let subscriber = FmtSubscriber::builder()
        // all spans/events with a level higher than TRACE (e.g, debug, info, warn, etc.)
        // will be written to stdout.
        .with_max_level(Level::TRACE)
        // completes the builder.
        .finish();

    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");
    let postgres_pool: Arc<sqlx::Pool<sqlx::Postgres>> =
        Arc::new(connection::connect_to_postgres().await);

    let redis_pool = connection::connect_to_redis().await;

    let server = Server::builder()
        .build("0.0.0.0:80".parse::<SocketAddr>()?)
        .await
        .unwrap();

    info!("Started RPC Server");
    let rpc_server = TonvilleRpcImpl { redis_pool };

    let handle = server.start(rpc_server.into_rpc());

    handle.stopped().await;

    Ok(())
}
