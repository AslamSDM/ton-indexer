use std::{ops::Deref, str::FromStr, sync::Arc};

use redis::{aio::MultiplexedConnection, AsyncCommands};
use rust_decimal::{prelude::FromPrimitive, Decimal};
use sqlx::{Pool, Postgres};
use tonapi::{
    client::TonHttpClient,
    transactions::{MsgType, Transaction},
};
use tonlib::address::TonAddress;
use tonville_utils::{
    constants::{BURN, INTERNAL_TRANSFER, MINT, NETWORK},
    kv::RedisKeys,
    types::TribeEvent,
    utils::{
        decode_tribe_operation_events, parse_buy_share_in_message, parse_sell_share_in_message,
    },
};
use tonville_utils::{kv::TransactionStatus, schema::*};

pub async fn process_operation_on_tribe(
    transaction_hash: String,
    postgres_pool: Arc<Pool<Postgres>>,
    redis_client: Arc<MultiplexedConnection>,
) {
    let ton_api_client = TonHttpClient::new("https://testnet.tonapi.io".to_string());
    let transaction = ton_api_client
        .get_blockchain_transaction(transaction_hash.to_string())
        .await;

    // Basic Rules
    // Address that will be in in_msg
    // 1. God Contract
    // 2. User Wallet
    // 3. Tirbes Man Contract
    // in_msg will have an op_code either MINT or BURN. Discard everything else
    // Transaction should be Successful
    // BURN = SELL
    // MINT  = BUY

    if let Ok(transaction) = transaction {
        let op_code = transaction.in_msg.op_code.to_owned();

        //Op Code Only Should have MINT and BURN Event
        if op_code.is_none()
            || (op_code != Some(String::from(BURN)) && op_code != Some(String::from(MINT)))
        {
            return;
        }

        let op_code = op_code.unwrap(); //SAFE unwrap

        let transaction_type = if op_code == BURN {
            TransactionType::Sell
        } else {
            TransactionType::Buy
        };

        // Insert Into redis
        let transaction_for_cache = transaction.clone();
        tokio::spawn(async move {
            update_redis_cache_on_transaction(
                transaction_type,
                transaction_for_cache,
                redis_client,
            )
            .await;
        });

        if !transaction.success {
            return;
        }

        let out_msg = transaction.out_msgs;

        for msg in out_msg {
            // Internal Transfer Message to Tribesman wallet
            // Out Message to Tribes Man Wallet
            if msg.op_code == Some(String::from(INTERNAL_TRANSFER)) {
                let boc = tonlib::cell::BagOfCells::parse_hex(
                    &msg.raw_body
                        .to_owned()
                        .expect("Raw Body Not Expected to be NULL"),
                )
                .expect("Message Raw Body Is Not a Valid Hex");

                let cell = boc.single_root().unwrap(); // SAFE to unwrap
                let mut parser = cell.parser();
                parser.skip_bits(96).expect("Failed to Skip the Bits"); // Skip query_id and op_code

                let _amount = parser.load_coins().expect("Failed to Load Amount");

                //This shoudn't be NULL safe to unwrap
                let destination = msg
                    .destination
                    .expect("Failed to Get Destination Contract on Internal Transfer");
                let _user_tribesman_address = destination.address;
            }

            //Event (This will Decode Both the Mint and Burn events)
            if msg.msg_type == MsgType::ExtOutMsg {
                let TribeEvent {
                    amount,
                    price,
                    price_with_fee,
                    tribesman_address,
                    user_wallet_address,
                } = decode_tribe_operation_events(
                    &msg.raw_body.expect("Raw Body Not Expected to be NULL"),
                );

                let tribesman_address_in_base64 =
                    tribesman_address.to_base64_url_flags(false, false);

                let user_wallet_address_in_base64 =
                    user_wallet_address.to_base64_url_flags(true, false);

                let tribe_address = transaction.account.address.to_string(); // Will be In Hex

                let tribe_address_in_base64 = TonAddress::from_str(&tribe_address)
                    .expect("Tribe Address is not in HEX format")
                    .to_base64_url_flags(false, false);

                let tx = postgres_pool.as_ref().begin().await;

                if let Err(e) = &tx {
                    eprintln!("Failed to Connect to DB. Reason : {:?}", e.to_string());
                    return;
                }

                let mut tx = tx.unwrap();

                // 1. Upsert into User Table
                // 2. Insert into Transaction Table
                // 3. Upsert into Tribesman Table
                // 4. Update tribe Table

                //First Upsert the User
                let user = Wallet {
                    network: NETWORK,
                    public_key: user_wallet_address_in_base64.to_string(), //FIXME :
                };

                let user_upsert = user.upsert(&mut tx).await;

                if let Err(err) = user_upsert {
                    eprintln!("Failed to Upsert Into User Table . Reason = {:?}", err);
                    let _ = tx.rollback().await;
                    break;
                }

                // Insert the Transaction
                // If the insertion fail then rollback since we already inserted this transaction
                let txn = Transactions {
                    amount: amount as i32,
                    price: Decimal::from_f64(price_with_fee).unwrap(),
                    timestamp: msg.created_lt,
                    tribe_address: tribe_address_in_base64.to_string(),
                    tribe_network: NETWORK,
                    wallet_public_key: user_wallet_address_in_base64.to_string(), //FIXME:
                    wallet_network: NETWORK,
                    id: transaction_hash.to_string(),
                    r#type: transaction_type,
                };

                let insert_transactions = txn.insert(&mut tx).await;

                if let Err(err) = insert_transactions {
                    eprintln!(
                        "Failed to Insert Into Transaction Table . Reason = {:?}",
                        err
                    );
                    let _ = tx.rollback().await;
                    continue;
                }

                // Insert into TribesMan Table
                // This should be upsert because a tribesman can already have existing share
                let tribes_man_creation = TribesMan {
                    address: tribesman_address_in_base64,
                    holdings: amount as i32,
                    network: NETWORK,
                    tribe_address: tribe_address_in_base64.to_string(),
                    tribe_network: NETWORK,
                    wallet_public_key: user_wallet_address_in_base64,
                    wallet_network: NETWORK,
                };

                let insert_tribes_man = tribes_man_creation.upsert(&mut tx).await;

                // Update Tribe supply and price
                if transaction_type == TransactionType::Buy {
                    let tribe = Tribe::increase_total_supply_and_update_price(
                        &mut tx,
                        tribe_address_in_base64.to_string(),
                        amount as i32,
                        Decimal::from_f64(price_with_fee).unwrap(),
                    )
                    .await;

                    if let Err(err) = tribe {
                        eprintln!(
                            "Failed to Insert Into Tribes Men Table . Reason = {:?}",
                            err
                        );
                        let _ = tx.rollback().await;
                        return;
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
                        eprintln!(
                            "Failed to Insert Into Tribes Men Table . Reason = {:?}",
                            err
                        );
                        let _ = tx.rollback().await;
                        return;
                    }
                }

                if let Err(err) = insert_tribes_man {
                    eprintln!(
                        "Failed to Insert Into Tribes Men Table . Reason = {:?}",
                        err
                    );
                    let _ = tx.rollback().await;
                    return;
                }

                let commit_txn = tx.commit().await;
                if let Err(err) = commit_txn {
                    eprintln!("Failed to Commit Tribes Operation. Reason = {:?}", err);
                }
            }
        }

        // These section is not required (Wrote this for future work)
        let in_msg = transaction.in_msg;

        // For Burning
        // 0x7bdd97de -> Burn Notification
        if op_code == BURN {
            let boc =
                tonlib::cell::BagOfCells::parse_hex(&in_msg.raw_body.to_owned().unwrap()).unwrap();
            let cell = boc.single_root().unwrap();
            let mut parser = cell.parser();
            parser.skip_bits(96).unwrap(); // Skip query_id and op_code
            let amount = parser.load_coins().unwrap();
            let user_tribes_man_address = in_msg.source.address;

            println!("Amount in Burn Notification {}", amount);
            println!(
                " Tribes Man Address Burn Notification {}",
                user_tribes_man_address
            );
        }
        // For Minting
        // 0x178d4519 -> Mint Op
        // This will have input from God contract or user wallet
        else if op_code == MINT {
            let boc =
                tonlib::cell::BagOfCells::parse_hex(&in_msg.raw_body.to_owned().unwrap()).unwrap();

            let cell = boc.single_root().unwrap();
            let mut parser = cell.parser();
            parser.skip_bits(96).unwrap(); // Skip query_id and op_code

            let _to_address = parser.load_address().unwrap(); // Wallet Address of Tribeman
            let _amount = parser.load_coins().unwrap(); // Amount of Share
            let _forwarded_ton_amount = parser.load_coins().unwrap();
        }
    } else {
        //Failed to Get Transaction Details
        //TODO: DO something when this happens its critical
        println!("{:?}", transaction)
    }
}

fn process_internal_transfer(raw_body: &str) {
    let boc = tonlib::cell::BagOfCells::parse_hex(raw_body).unwrap();
    let cell = boc.single_root().unwrap();
    let mut parser = cell.parser();
    parser.skip_bits(96).expect("Failed to Skip the Bits"); // Skip query_id and op_code

    let _amount = parser.load_coins().expect("Failed to Load Amount");
}

async fn update_redis_cache_on_transaction(
    transaction_type: TransactionType,
    transaction: Transaction,
    redis_client: Arc<MultiplexedConnection>,
) {
    if transaction_type == TransactionType::Sell {
        let tribe_sell_in_message =
            parse_sell_share_in_message(&transaction.in_msg.raw_body.to_owned().unwrap());

        let redis_transaction = TransactionStatus {
            transaction_type: RedisKeys::TribeSell.to_string(),
            status: transaction.success,
            query_id: tribe_sell_in_message.query_id,
            chief_address: tribe_sell_in_message.to_address.to_string(),
        };

        let mut redis_connection = redis_client.deref().clone();

        //If it fails don't panic
        let _ = redis_connection
            .set_ex::<String, String, String>(
                RedisKeys::TribeSell.to_string()
                    + &tribe_sell_in_message.query_id.to_string()
                    + &tribe_sell_in_message.to_address.to_string(),
                serde_json::to_string(&redis_transaction).unwrap(),
                60,
            )
            .await;
    } else {
        let tribe_buy_in_message =
            parse_buy_share_in_message(&transaction.in_msg.raw_body.to_owned().unwrap());

        let redis_transaction = TransactionStatus {
            transaction_type: RedisKeys::TribeBuy.to_string(),
            status: transaction.success,
            query_id: tribe_buy_in_message.query_id,
            chief_address: transaction.in_msg.source.address.to_string(),
        };

        let mut redis_connection = redis_client.deref().clone();

        //If it fails don't panic
        let _ = redis_connection
            .set_ex::<String, String, String>(
                RedisKeys::TribeSell.to_string()
                    + &tribe_buy_in_message.query_id.to_string()
                    + &tribe_buy_in_message.to_address.to_string(),
                serde_json::to_string(&redis_transaction).unwrap(),
                60,
            )
            .await;
    };
}
