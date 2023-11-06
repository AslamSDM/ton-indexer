use std::{error::Error, str::FromStr, sync::Arc};

use redis::{aio::MultiplexedConnection, AsyncCommands};
use rocksdb::DB;
use rust_decimal::{prelude::FromPrimitive, Decimal};
use sqlx::{Pool, Postgres};
use tonapi::{
    client::TonHttpClient,
    transactions::{MsgType, Transaction},
};
use tonlib::address::TonAddress;
use tracing::{error, info, warn};

use crate::{
    constants::{BURN, MINT, NETWORK},
    kv::RedisKeys,
    schema::{Database, TransactionType, Transactions, Tribe, TribesMan, User, Wallet},
    types::TribeEvent,
    utils::decode_tribe_operation_events,
};

/// Fetches Past Transactions of a Tribe using  LT >= time in rocksdb else go to redis and get if that is null LT will be zero
/// Insert the transaction into database, it can fail due to unique constraint error and thats ok.
/// If error is different from this action needs to be taken
/// Redis or rocksdb Key will be the tribe Address with suffix BUY_SELL
pub async fn process_past_transactions_for_tribe(
    tribe: Tribe,
    postgres_pool: Arc<Pool<Postgres>>,
    db: Arc<DB>,
    mut redis_client: MultiplexedConnection,
) {
    let ton_api_client = TonHttpClient::new("https://testnet.tonapi.io".to_string());
    let tribe_address = TonAddress::from_str(&tribe.address);
    if tribe_address.is_err() {
        warn!("Tribe Address Stored in DB is in wrong format");
        return;
    }

    let metadata = ton_api_client
        .get_jetton_metadata(tribe_address.unwrap())
        .await;

    if metadata.is_err() {
        warn!("Tribe Doesn't Exist");
        return;
    }

    let metadata = metadata.unwrap();

    // Check if this total_supply is same the supply in our Database
    // If it is same skip this tribe it's already in sync and update the latest lt with the latest txn
    // If not sync all the remaining transaction from last lt
    // The only way to update the supply is through transaction
    // The transaction will update both tribe and tribesman atomically
    // So The tribe supply check is only needed to know whether its in sync or not
    let total_supply: i32 = metadata
        .total_supply
        .parse()
        .expect("Failed to Get Total supply from Metadata");

    info!("Total Supply In DB = {}", tribe.supply);
    info!("Tribe Total Supply = {}", total_supply);

    if total_supply == tribe.supply {
        // Get the latest transaction lt for this tribe from db
        let latest_lt = Transactions::get_latest_transaction_lt_of_a_tribe(
            tribe.address.to_string(),
            postgres_pool.clone(),
        )
        .await
        .expect("Failed to Get Latest Trxn")
        .expect("Cannot Be NULL");

        info!("Tribe Already In Sync");

        // Update the LT in cache
        let _ = db.put(tribe.address, latest_lt.to_string());
    } else {
        //Get the LT from cache if not available take from redis
        let lt = db.get(&tribe.address).unwrap();
        let mut latest_lt: i64 = 0;

        if let Some(lt) = lt {
            latest_lt = String::from_utf8(lt).unwrap().parse().unwrap()
        } else {
            //Fetch from Redis
            let key = tribe.address.to_string() + &RedisKeys::TribeLatestLT.to_string();

            let value = redis_client.get::<String, Option<String>>(key).await;

            if let Ok(val) = value {
                if let Some(lt) = val {
                    latest_lt = lt.parse().unwrap();
                }
            }
        }

        // Get the transaction that happened after the latest_lt
        // And update in database
        loop {
            let response = ton_api_client
                .get_accounts_transaction(
                    TonAddress::from_str(&tribe.address).unwrap(),
                    Some(latest_lt),
                    None,
                    true,
                    200,
                )
                .await;

            if response.is_err() {
                error!("Failed to Get Data from TonApi");
                return;
            }

            let response = response.unwrap();
            let txns = response.transactions;
            if txns.is_empty() {
                info!("No Transaction Found");
                break;
            } else {
                latest_lt = txns[0].lt;

                // Insert all the transaction to DB
                // Update the Balance
                sync_pending_transactions(txns, postgres_pool.clone()).await;
            }
        }

        //Update latest_lt
        let _ = db.put(tribe.address, latest_lt.to_string());
        info!("Latest LT = {:?}", latest_lt);
    }
}

/// Function to Update the db with appropriate values from transaction in tribe contract (Buy/Sell)
/// Note - continue/break
async fn sync_pending_transactions(txns: Vec<Transaction>, postgres_pool: Arc<Pool<Postgres>>) {
    for transaction in txns {
        if !transaction.success {
            continue;
        }
        let transaction_hash = transaction.hash.to_owned();
        let op_code = transaction.in_msg.op_code.to_owned();

        //Op Code Only Should have MINT and BURN Event
        if op_code.is_none()
            || (op_code != Some(String::from(BURN)) && op_code != Some(String::from(MINT)))
        {
            continue;
        }

        let op_code = op_code.unwrap(); //SAFE unwrap

        let out_msg = transaction.out_msgs;

        for msg in out_msg {
            //Event (This will Decode Both the Mint and Burn events)
            if msg.msg_type == MsgType::ExtOutMsg {
                let TribeEvent {
                    amount,
                    price,
                    price_with_fee,
                    tribesman_address,
                    user_wallet_address,
                } = decode_tribe_operation_events(&msg.raw_body.unwrap());

                let tribesman_address_in_base64 =
                    tribesman_address.to_base64_url_flags(false, false);

                let user_wallet_address_in_base64 =
                    user_wallet_address.to_base64_url_flags(true, false);

                let transaction_type = if op_code == *BURN {
                    TransactionType::Sell
                } else {
                    TransactionType::Buy
                };

                let tribe_address = transaction.account.address.to_string(); // Will be In Hex

                let tribe_address_in_base64 = TonAddress::from_str(&tribe_address)
                    .expect("Tribe Address not in Correct Format")
                    .to_base64_url_flags(false, false);

                let tx = postgres_pool.as_ref().begin().await;
                if let Err(e) = &tx {
                    error!("Failed to Connect to DB. Reason : {:?}", e.to_string());
                    break;
                }

                let mut tx = tx.unwrap();

                //First Upsert the User
                let user = Wallet {
                    network: NETWORK,
                    public_key: user_wallet_address_in_base64.to_string(), //FIXME: 
                };

                let user_upsert = user.upsert(&mut tx).await;

                if let Err(err) = user_upsert {
                    error!("Failed to Upsert Into User Table . Reason = {:?}", err);
                    let _ = tx.rollback().await;
                    break;
                }

                // Insert the Transaction
                // If the insertion fail then rollback since we already computed this transaction
                let txn = Transactions {
                    amount: amount as i32,
                    price: Decimal::from_f64(price_with_fee).unwrap(),
                    timestamp: msg.created_lt,
                    tribe_address: tribe_address_in_base64.to_string(),
                    tribe_network: NETWORK,
                    wallet_public_key: user_wallet_address_in_base64.to_string(),  //FIXME
                    wallet_network: NETWORK,
                    id: transaction_hash.to_string(), //FIXME:
                    r#type: transaction_type,
                };

                let insert_transactions = txn.insert(&mut tx).await;

                if let Err(err) = insert_transactions {
                    error!(
                        "Failed to Insert Into Transaction Table . Reason = {:?}",
                        err
                    );
                    let _ = tx.rollback().await;
                    // If the returned error is conflict in constraint
                    // Safely continue the loop
                    // Else Break There's some problem, the LT shouldn't be updated in this case
                    println!("{:?}", err.as_database_error());

                    continue;
                }

                //Update Tribe Price and supply
                if transaction_type == TransactionType::Buy {
                    let tribe = Tribe::increase_total_supply_and_update_price(
                        &mut tx,
                        tribe_address_in_base64.to_string(),
                        amount as i32,
                        Decimal::from_f64(price_with_fee).unwrap(),
                    )
                    .await;

                    if let Err(err) = tribe {
                        error!(
                            "Failed to Insert Into Tribes Men Table . Reason = {:?}",
                            err
                        );
                        let _ = tx.rollback().await;
                        continue;
                    }
                } else {
                    let tribe = Tribe::decrease_total_supply_and_update_price(
                        &mut tx,
                        tribe_address_in_base64.to_string(),
                        amount as i32,
                        Decimal::from_f64(price_with_fee).unwrap(),
                    )
                    .await;

                    if let Err(err) = tribe {
                        error!(
                            "Failed to Insert Into Tribes Men Table . Reason = {:?}",
                            err
                        );
                        let _ = tx.rollback().await;
                        continue;
                    }
                }

                let tribes_man_creation = TribesMan {
                    address: tribesman_address_in_base64,
                    holdings: amount as i32,
                    network: NETWORK,
                    tribe_address: tribe_address_in_base64,
                    tribe_network: NETWORK,
                    wallet_public_key: user_wallet_address_in_base64,
                    wallet_network: NETWORK,
                };

                let insert_tribes_man = tribes_man_creation.upsert(&mut tx).await;

                if let Err(err) = insert_tribes_man {
                    error!(
                        "Failed to Insert Into Tribes Men Table . Reason = {:?}",
                        err
                    );
                    let _ = tx.rollback().await;
                    continue;
                }

                let commit_txn = tx.commit().await;
                if let Err(err) = commit_txn {
                    error!(
                        "Failed to Commit Tribe Insertion Transaction. Reason = {:?}",
                        err
                    );
                }
            }
        }
    }
}
