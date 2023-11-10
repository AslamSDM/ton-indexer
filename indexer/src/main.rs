use futures_util::{SinkExt, StreamExt};
use operations::process_operation_on_tribe::process_operation_on_tribe;
use operations::process_tribe_mint::process_tribe_mint;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use std::vec;
use tokio::sync::mpsc;
use tokio::time::interval;
use tokio_tungstenite::tungstenite::Message;
use tonapi::client::TonWsClient;
use tonapi::types::WebSocketMessage;
use tonville_utils::connection;
use tonville_utils::constants::{
    GOD_CONTRACT, GOD_CONTRACT_ADDDRESS, OPERATIONS_TO_WATCH_FOR_TRIBE,
};
use tonville_utils::schema::Tribe;
use tracing::{info, Level};
use tracing_subscriber::FmtSubscriber;
mod operations;

#[derive(Deserialize, Serialize)]
enum ChannelMessageType {
    Ping,
    Pong,
    AccountSubscription,
}

#[derive(Deserialize, Serialize)]
pub struct ChannelMessage {
    msg_type: ChannelMessageType,
    message: String,
}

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

    //On Starting the Server
    // 1. Sync Tribes
    // 2. Sync Tribes Man
    // 3. Start the Cron
    //std::env::var("TONAPI_TOKEN").unwrap().as_ref()
    let token = std::env::var("TONAPI_TOKEN").expect("TONAPI_TOKEN Not Found in ENV");
    println!("{:?}",token);
    let url = format!("wss://testnet.tonapi.io/v2/websocket?token={}", token);

    let postgres_pool: Arc<sqlx::Pool<sqlx::Postgres>> =
        Arc::new(connection::connect_to_postgres().await);

    let redis_client = Arc::new(connection::connect_to_redis().await);

    let mut tribes: Vec<String> = Tribe::get_all(postgres_pool.clone())
        .await
        .iter()
        .map(|obj| obj.address.clone() + OPERATIONS_TO_WATCH_FOR_TRIBE) // or any method that returns a String
        .collect();

    let ton_api_client = TonWsClient::new(url.to_string());
    let (mut ton_ws_read_client, mut ton_ws_write_client) = ton_api_client.connect_to_ws().await;

    let (tx, mut rx) = mpsc::channel::<ChannelMessage>(100);

    tribes.push(GOD_CONTRACT.to_string());

    //Get all the tribes account to watch + GOD Contract (Already defined in Code)
    ton_ws_write_client.subscribe_accounts(tribes).await;

    //Sync transaction in every 2 min
    let postgres_pool_sync = postgres_pool.clone();
    let redis_client_sync = redis_client.clone();

    // tokio::spawn(async move {
    //     let mut interval = interval(Duration::from_secs(600));

    //     loop {
    //         interval.tick().await;
    //         info!("Syncing Tribes and Transactions");
    //         sync_tribes(postgres_pool_sync.clone(), redis_client_sync.clone()).await;
    //         crate::sync::sync_transaction_from_last_lt(postgres_pool_sync.clone()).await;
    //     }
    // });

    // //Channel to Send Socket Message to TonAPI
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            //Write a Condition to handle different situations
            let message: String = msg.message;
            match msg.msg_type {
                ChannelMessageType::AccountSubscription => {
                    ton_ws_write_client.subscribe_accounts(vec![message]).await;
                }
                ChannelMessageType::Ping => {
                    let res = ton_ws_write_client
                        .ws_write
                        .send(Message::Ping(vec![]))
                        .await;

                    if let Err(e) = res {
                        println!("{:?}", e);
                    }
                }
                ChannelMessageType::Pong => {
                    let res = ton_ws_write_client
                        .ws_write
                        .send(Message::Pong(vec![]))
                        .await;

                    if let Err(e) = res {
                        println!("{:?}", e);
                    }
                }
            }
        }
    });

    //Ping Every 10 second
    let ping_tx = tx.clone();
    tokio::spawn(async move {
        let mut interval = interval(Duration::from_secs(10));

        loop {
            interval.tick().await;
            let channel_message = ChannelMessage {
                message: String::new(),
                msg_type: ChannelMessageType::Ping,
            };
            let res = ping_tx.send(channel_message).await;

            if let Err(e) = res {
                println!("{:?}", e);
            }
        }
    });

    // // Receive messages in from TonAPI In Socket (Consider Moving this into a thread)
    while let Some(message) = ton_ws_read_client.ws_read.next().await {
        let tx = tx.clone();
        let pool = Arc::clone(&postgres_pool);
        let redis_client_connection = Arc::clone(&redis_client);

        tokio::spawn(async move {
            if let Err(msg) = message {
                println!("{:?}", msg);
            } else {
                match message.unwrap() {
                    Message::Text(text) => {
                        let value: Value = serde_json::from_str(&text).unwrap();
                        let ws_message = serde_json::from_value::<WebSocketMessage>(value.clone())
                            .expect("Got Method in WS that is not defined in Code");

                        match ws_message {
                            WebSocketMessage::SubscribeAccount(sub) => {
                                println!("{:?}", sub);
                            }
                            WebSocketMessage::AccountTransaction(message) => {
                                let hash = message.params.tx_hash;
                                if message.params.account_id == GOD_CONTRACT_ADDDRESS {
                                    let _ =
                                        process_tribe_mint(hash, tx, pool, redis_client_connection)
                                            .await;
                                } else {
                                    let _ = process_operation_on_tribe(
                                        hash,
                                        pool,
                                        redis_client_connection,
                                    )
                                    .await;
                                }
                            }
                        }
                    }
                    Message::Binary(data) => println!("Received binary message: {:?}", data),
                    Message::Ping(data) => {
                        println!("Received Ping message: {:?}", data);
                        let _ = tx
                            .send(ChannelMessage {
                                msg_type: ChannelMessageType::Pong,
                                message: String::new(),
                            })
                            .await;
                    }
                    Message::Pong(data) => println!("Received Pong message: {:?}", data),
                    Message::Close(data) => println!("Received Close message: {:?}", data),
                    Message::Frame(data) => println!("Received Frame message: {:?}", data),
                }
            }
        });
    }
}
