use redis::{aio::MultiplexedConnection, AsyncCommands};
use rust_decimal::{prelude::FromPrimitive, Decimal};
use sqlx::{Pool, Postgres};
use std::{ops::Deref, str::FromStr, sync::Arc};
use tokio::sync::mpsc::Sender;
use tonapi::{
    client::TonHttpClient,
    transactions::{MsgType, Transaction},
};
use tonlib::address::TonAddress;
use tonville_utils::{
    constants::NETWORK,
    kv::{RedisKeys, TransactionStatus},
    schema::*,
};
use tonville_utils::{
    constants::OPERATIONS_TO_WATCH_FOR_TRIBE,
    types::{GodContractInMessage, TribeMintEvent},
    utils::{decode_tribe_mint_events, parse_god_contract_in_message},
};

use crate::ChannelMessage;

pub async fn process_tribe_mint(
    transaction_hash: String,
    tx: Sender<ChannelMessage>,
    postgres_pool: Arc<Pool<Postgres>>,
    redis_client: Arc<MultiplexedConnection>,
) {
    let ton_api_client = TonHttpClient::new("https://testnet.tonapi.io".to_string());
    let transaction = ton_api_client
        .get_blockchain_transaction(transaction_hash.to_string())
        .await;

    if let Ok(transaction) = transaction {
        let in_msg_body = transaction.in_msg.raw_body.to_owned().unwrap();
        let user_wallet_address = transaction.in_msg.source.address.to_owned(); // The source of the transaction will be from user

        let user_wallet_address_in_base64 = TonAddress::from_str(&user_wallet_address)
            .expect("Address not in Correct Format")
            .to_base64_url_flags(true, false);

        // Insert Into Redis
        let transaction_for_cache = transaction.clone();
        tokio::spawn(async move {
            update_redis_cache_on_tribe_mint(transaction_for_cache, redis_client).await;
        });

        //If Transaction Failed Don't Process Anything
        if !transaction.success {
            return;
        }

        //Tribe Generation Transaction
        let out_msg = transaction.out_msgs;
        for ms in out_msg {
            if ms.msg_type == MsgType::ExtOutMsg {
                //Decode the RAW body to get the Wallet Address
                let raw_body = ms.raw_body;

                if let Some(raw_body) = raw_body {
                    let TribeMintEvent {
                        share_to_mint,
                        chief_tribe_address,
                    } = decode_tribe_mint_events(&raw_body);

                    let chief_tribe_address_in_base64 =
                        chief_tribe_address.to_base64_url_flags(false, false);

                    println!(" User Wallet Address = {}", user_wallet_address_in_base64);
                    println!(" Tribe Address = {}", chief_tribe_address);
                    println!(" Share To Mint = {}", share_to_mint);

                    // Send to Channel for watching events on this tribe (Mint,Burn)
                    // Its Ok If it fails due to some Reason
                    let channel_message = ChannelMessage {
                        message: chief_tribe_address.to_string() + OPERATIONS_TO_WATCH_FOR_TRIBE,
                        msg_type: crate::ChannelMessageType::AccountSubscription,
                    };

                    let _ = tx.send(channel_message).await.map_err(|e| {
                        println!("Failed to Send to Channel. {:?}", e);
                    });

                    //Insert into User Table, Transaction table and Tribe table in a transaction
                    let tx = postgres_pool.as_ref().begin().await;

                    if let Err(e) = &tx {
                        eprintln!("Failed to Connect to DB. Reason : {:?}", e.to_string());
                    }

                    let mut tx = tx.unwrap();

                    //Insert into Transactions Table
                    let transaction_db = Transactions {
                        id: transaction_hash.to_string(),
                        amount: share_to_mint as i32,
                        price: Decimal::from_f64(0f64).unwrap(),
                        timestamp: ms.created_lt,
                        tribe_address: chief_tribe_address_in_base64.to_string(),
                        tribe_network: NETWORK,
                        r#type: TransactionType::Mint,
                        wallet_public_key: user_wallet_address_in_base64.to_string(), //FXIME:
                        wallet_network: NETWORK,
                    };

                    let insert_transaction = transaction_db.insert(&mut tx).await;

                    if let Err(err) = insert_transaction {
                        eprintln!(
                            "Failed to Insert Into Transaction Table . Reason = {:?}",
                            err
                        );
                        let _ = tx.rollback().await;
                        return;
                    }

                    //Insert Into User Table
                    let user = Wallet {
                        network: NETWORK,
                        public_key: user_wallet_address_in_base64.to_string(), //FXIME: 
                    };

                    let insert_user = user.upsert(&mut tx).await;

                    if let Err(err) = insert_user {
                        eprintln!("Failed to Insert Into  User Table . Reason = {:?}", err);
                        let _ = tx.rollback().await;
                        return;
                    }

                    //Insert Into Tribe Table
                    let tribe = Tribe {
                        address: chief_tribe_address_in_base64.to_string(),
                        chief_public_key: user_wallet_address_in_base64.to_string(),
                        chief_network: NETWORK,
                        network: NETWORK,
                        price: Decimal::from_u32(0).unwrap(), //Safe to Unwrap
                        supply: 0,
                    };

                    let insert_tribe = tribe.upsert(&mut tx).await;

                    if let Err(err) = insert_tribe {
                        eprintln!("Failed to Insert into tribe table. Reason = {:?}", err);
                        let _ = tx.rollback().await;
                        return;
                    }

                    let commit_txn = tx.commit().await;
                    if let Err(err) = commit_txn {
                        eprintln!(
                            "Failed to Commit Tribe Insertion Transaction. Reason = {:?}",
                            err
                        );

                        return;
                    }
                }
            }
        }
    } else {
        //Failed to Get Transaction Details
        //TODO: DO something when this happens its critical
        println!("{:?}", transaction)
    }
}

async fn update_redis_cache_on_tribe_mint(
    transaction: Transaction,
    redis_client: Arc<MultiplexedConnection>,
) {
    let GodContractInMessage {
        mint_amount,
        op,
        query_id,
        to_address,
    } = parse_god_contract_in_message(&transaction.in_msg.raw_body.unwrap());

    let from_address = TonAddress::from_hex_str(&transaction.in_msg.source.address)
        .unwrap()
        .to_base64_url_flags(true, false);

    let redis_transaction = TransactionStatus {
        transaction_type: RedisKeys::TribeMint.to_string(),
        status: transaction.success,
        query_id,
        chief_address: from_address.to_string(),
    };

    let mut redis_connection = redis_client.deref().clone();

    //If it fails don't panic
    let _ = redis_connection
        .set_ex::<String, String, String>(
            RedisKeys::TribeMint.to_string() + &query_id.to_string() + &from_address,
            serde_json::to_string(&redis_transaction).unwrap(),
            60,
        )
        .await;
}

#[cfg(test)]
mod tests {
    use futures_util::future::join_all;
    use reqwest::header::OccupiedEntry;
    use tokio::sync::mpsc::{self, channel};

    use super::*;

    #[tokio::test]
    async fn test_tribe_mint() {
        // let mut handles = Vec::new();
        // let transaction_hash = "d5ebcfa49ddee4a07af3a151b3470155c28ef438da7144259b4b28b2c40402d8";
        // let (tx, mut rx) = mpsc::channel::<String>(100);

        // let postgres_pool = Arc::new(database::connect_to_postgres().await);

        // for i in 1..=10000u32 {
        //     let tx = tx.clone();
        //     let postgres_pool = postgres_pool.clone();
        //     let handle = tokio::spawn(async move {
        //         // process_tribe_mint(transaction_hash.to_string(), tx, postgres_pool, i).await;
        //     });
        //     handles.push(handle);
        // }

        // // Wait for all tasks to complete
        // let results = join_all(handles).await;

        // // Optionally, handle results or errors
        // for result in results {
        //     match result {
        //         Ok(_) => println!("Task completed successfully"),
        //         Err(e) => println!("Task failed: {:?}", e),
        //     }
        // }
        return ();
    }

    #[test]
    fn address_converter() {
        let address =
            String::from("0:ba40a157384a9ccba65ec21b6869aca2af5d880724c29705a0f5419737a50527");
        let ton_addr = TonAddress::from_str(&address).unwrap();
        println!("{:?}", ton_addr.to_base64_url_flags(true, false));
    }
}
