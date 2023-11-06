use std::{str::FromStr, sync::Arc};

use rust_decimal::{prelude::FromPrimitive, Decimal};
use sqlx::{Pool, Postgres};
use tonapi::{client::TonHttpClient, transactions::MsgType};
use tonlib::address::TonAddress;
use tracing::{error, info};

use crate::{
    constants::{GOD_CONTRACT_ADDDRESS, NETWORK},
    schema::{Database, TransactionType, Transactions, Tribe, User, Wallet},
    types::TribeMintEvent,
    utils::decode_tribe_mint_events,
};

/// Fetches Past Tribe Mint Transactions using  LT >= time in rocksdb else go to redis and get if that is null LT will be zero
/// Insert the transaction into database, it can fail due to unique constraint error and thats ok.
/// If error is different from this action needs to be taken
/// Redis or rocksdb Key will be the God Address With Suffix TRIBE_MINT
pub async fn process_past_tribe_mint_transactions(postgres_pool: Arc<Pool<Postgres>>) {
    let ton_api_client = TonHttpClient::new("https://testnet.tonapi.io".to_string());

    let tribe_mint_transactions = ton_api_client
        .get_accounts_transaction(
            TonAddress::from_str(GOD_CONTRACT_ADDDRESS).unwrap(),
            None,
            None,
            true,
            100,
        )
        .await
        .expect("Failed to Get Tribe Mint Transactions");

    for transaction in tribe_mint_transactions.transactions {
        let transaction_hash = transaction.hash;

        //If Transaction Failed Don't Process Anything
        if !transaction.success {
            continue;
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

                    let user_wallet_address = transaction.in_msg.source.address.to_owned(); // The source of the transaction will be from user

                    let user_wallet_address_in_base64 = TonAddress::from_str(&user_wallet_address)
                        .expect("Address not in Correct Format")
                        .to_base64_url_flags(true, false);

                    info!(" User Wallet Address = {}", user_wallet_address_in_base64);
                    info!(" Tribe Address = {}", chief_tribe_address);
                    info!(" Share To Mint = {}", share_to_mint);

                    //Insert into User Table and Tribe table in a transaction
                    // A User Can only have One Tribe
                    let mut tx = postgres_pool.as_ref().begin().await.unwrap();

                    //Insert into Wallet table
                    let user = Wallet {
                        network: NETWORK,
                        public_key: user_wallet_address_in_base64.to_string(), //FIXME:
                    };

                    let insert_user = user.upsert(&mut tx).await;

                    if let Err(_err) = insert_user {
                        let _ = tx.rollback().await;
                        continue;
                    }

                    //Insert into tribe table
                    let tribe = Tribe {
                        address: chief_tribe_address_in_base64.to_string(),
                        chief_public_key: user_wallet_address_in_base64.to_string(),
                        chief_network: NETWORK,
                        network: NETWORK,
                        price: Decimal::from_u32(0).unwrap(),
                        supply: 0,
                    };

                    let insert_tribe = tribe.upsert(&mut tx).await;

                    if let Err(err) = insert_tribe {
                        error!("Failed to Insert into tribe table. Reason = {:?}", err);
                        let _ = tx.rollback().await;
                        continue;
                    }

                    //Insert into Transactions Table
                    let transaction_db = Transactions {
                        id: transaction_hash.to_string(),
                        amount: share_to_mint as i32,
                        price: Decimal::from_f64(0f64).unwrap(),
                        timestamp: ms.created_lt,
                        tribe_address: chief_tribe_address_in_base64.to_string(),
                        tribe_network: NETWORK,
                        r#type: TransactionType::Mint,
                        wallet_public_key: user_wallet_address_in_base64.to_string(), //FIXME
                        wallet_network: NETWORK,
                    };

                    let insert_transaction = transaction_db.insert(&mut tx).await;

                    if let Err(err) = insert_transaction {
                        error!(
                            "Failed to Insert Into Transaction Table . Reason = {:?}",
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

                        continue;
                    }
                }
            }
        }
    }
}
