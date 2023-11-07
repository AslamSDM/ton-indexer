mod jetton_metadata;
pub use jetton_metadata::*;
use serde::{Deserialize, Serialize};

use crate::transactions::Transaction;

#[derive(Serialize, Deserialize, Debug)]
pub struct WsAccountTransactionResponseParams {
    pub account_id: String,
    pub lt: u64,
    pub tx_hash: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct WsAccountTransactionResponse {
    pub jsonrpc: String,
    pub params: WsAccountTransactionResponseParams,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct AccountTransactionResponse {
    pub transactions: Vec<Transaction>,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WsAccountSubscriptionResponse {
    pub id: i64,
    pub jsonrpc: String,
    pub result: String,
}

#[derive(Deserialize, Debug)]
#[serde(tag = "method", rename_all = "snake_case")]
pub enum WebSocketMessage {
    SubscribeAccount(WsAccountSubscriptionResponse),
    AccountTransaction(WsAccountTransactionResponse),
}
